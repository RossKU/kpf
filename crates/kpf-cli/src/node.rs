//! A minimal blocking Kaspa wRPC client (JSON encoding over a plain websocket): `getBlockDagInfo`,
//! `getUtxosByAddresses`, `submitTransaction`.
//!
//! The node URL is always given explicitly (`--node ws://host:18210`; 18210 is the JSON wRPC port of a testnet node).
//! There is no default node and no public resolver. Only `ws://` is supported: no TLS code is linked, so reach a remote
//! node through a tunnel you control. All logic is behind the [`Transport`] trait, so it is unit-tested offline with a
//! mock; the websocket transport is the only code that touches a socket and it is reached only with `--node`.
//!
//! Framing (workflow-rpc JSON, rusty-kaspa v2.1.0): `-> {"id":1,"method":"getUtxosByAddresses","params":{...}}`,
//! `<- {"id":1,"method":"getUtxosByAddresses","params":{...}}` or `<- {"id":1,"error":{"message":"..."}}`.
//! `getUtxosByAddresses` needs a node started with `--utxoindex`.

use std::cell::RefCell;
use std::net::TcpStream;
use std::rc::Rc;
use std::time::{Duration, Instant};

use kpf_protocol::network::Network;
use serde_json::{json, Value};
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{Message, WebSocket};

use crate::files::{parse_utxos, ListedUtxo};
use kaspa_consensus_core::tx::{Transaction, TransactionId};

pub const TIMEOUT: Duration = Duration::from_secs(30);
/// A connection this process keeps is taken again only if it answered within this long: one left idle longer may
/// have been closed by the node, and a new one costs a second.
pub const KEPT_FOR: Duration = Duration::from_secs(15);
/// Addresses per `getUtxosByAddresses` request.
pub const ADDRESS_CHUNK: usize = 50;

/// One request/response exchange.
pub trait Transport {
    fn call(&mut self, method: &str, params: Value) -> Result<Value, String>;
}

/// Checks a node URL: explicit, `ws://`, no credentials in the clear in messages.
pub fn check_url(url: &str) -> Result<(), String> {
    let u = url.trim();
    if u.is_empty() {
        return Err("--node needs a ws:// URL (there is no default node)".into());
    }
    if u.starts_with("wss://") || u.starts_with("https://") {
        return Err("only ws:// node URLs are supported (no TLS is linked); reach a remote node through a tunnel you control".into());
    }
    if !u.starts_with("ws://") {
        return Err(format!("`{}` is not a ws:// URL", shown(u)));
    }
    Ok(())
}

/// A URL as messages show it: scheme, host and port only.
pub fn shown(url: &str) -> String {
    let (scheme, rest) = url.split_once("://").unwrap_or(("", url));
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = host.rsplit('@').next().unwrap_or(host);
    if scheme.is_empty() {
        host.to_string()
    } else {
        format!("{scheme}://{host}")
    }
}

/// What one incoming frame means for the awaited request.
#[derive(Debug, PartialEq)]
pub enum Reply {
    Other,
    Ok(Value),
}

pub fn request(id: u64, method: &str, params: Value) -> Value {
    json!({ "id": id, "method": method, "params": params })
}

pub fn parse_reply(text: &str, id: u64) -> Result<Reply, String> {
    let v: Value = serde_json::from_str(text).map_err(|e| format!("unexpected reply (not JSON: {e})"))?;
    if v.get("id").and_then(Value::as_u64) != Some(id) {
        return Ok(Reply::Other);
    }
    if let Some(err) = v.get("error").filter(|e| !e.is_null()) {
        let msg = err.get("message").and_then(Value::as_str).map(str::to_owned).unwrap_or_else(|| err.to_string());
        return Err(format!("node rejected the request: {msg}"));
    }
    match v.get("params") {
        Some(p) => Ok(Reply::Ok(p.clone())),
        None => Err(format!("unexpected reply: no params or error in {text}")),
    }
}

struct Socket {
    ws: WebSocket<MaybeTlsStream<TcpStream>>,
    next: u64,
    /// When it last answered; `None` once it failed or was closed.
    answered: Option<Instant>,
}

thread_local! {
    /// The one connection this thread keeps (docs 15.22 (a)): a command sent again after a collision, and the rounds
    /// of a loop, do not connect anew. Kept only once its node was checked to run testnet-10.
    static KEPT: RefCell<Option<(String, Rc<RefCell<Socket>>)>> = const { RefCell::new(None) };
}

/// The websocket transport.
pub struct WsTransport {
    s: Rc<RefCell<Socket>>,
    url: String,
}

impl WsTransport {
    pub fn connect(url: &str) -> Result<WsTransport, String> {
        check_url(url)?;
        let (mut ws, _) = tungstenite::connect(url.trim()).map_err(|e| format!("cannot connect to the node {}: {e}", shown(url)))?;
        if let MaybeTlsStream::Plain(s) = ws.get_mut() {
            let _ = s.set_read_timeout(Some(TIMEOUT));
            let _ = s.set_write_timeout(Some(TIMEOUT));
        }
        Ok(WsTransport { s: Rc::new(RefCell::new(Socket { ws, next: 1, answered: None })), url: url.to_string() })
    }

    /// The connection to this URL that was kept and has not failed, and whether it answered within `KEPT_FOR`
    /// (where it did not, whoever takes it asks the node something first: `Node::check_network`).
    pub fn kept(url: &str) -> Option<(WsTransport, bool)> {
        KEPT.with(|k| {
            let mut k = k.borrow_mut();
            let age = k.as_ref().filter(|(u, _)| u == url.trim()).and_then(|(_, s)| s.borrow().answered.map(|t| t.elapsed()));
            let Some(age) = age else {
                *k = None;
                return None;
            };
            k.as_ref().map(|(u, s)| (WsTransport { s: s.clone(), url: u.clone() }, age < KEPT_FOR))
        })
    }

    /// Lets go of the kept connection.
    pub fn forget() {
        KEPT.with(|k| *k.borrow_mut() = None);
    }

    /// Keeps this connection for whoever connects to its URL next in this thread. Call it only after
    /// `Node::check_network` passed on it.
    pub fn keep(&self) {
        KEPT.with(|k| *k.borrow_mut() = Some((self.url.trim().to_string(), self.s.clone())));
    }
}

impl Transport for WsTransport {
    fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        let mut s = self.s.borrow_mut();
        let id = s.next;
        s.next += 1;
        s.answered = None;
        s.ws.send(Message::text(request(id, method, params).to_string())).map_err(|e| format!("node {}: {e}", shown(&self.url)))?;
        loop {
            match s.ws.read().map_err(|e| format!("node {}: {e}", shown(&self.url)))? {
                // (A refusal by the node is an answer: the connection is as good as it was.)
                Message::Text(t) => {
                    let r = parse_reply(t.as_str(), id);
                    if !matches!(r, Ok(Reply::Other)) {
                        s.answered = Some(Instant::now());
                    }
                    match r? {
                        Reply::Other => continue,
                        Reply::Ok(p) => return Ok(p),
                    }
                }
                Message::Close(_) => return Err(format!("node {} closed the connection before answering", shown(&self.url))),
                _ => continue,
            }
        }
    }
}

/// Which of `len` things alike a command takes, from the clock's nanoseconds and the process's number: every
/// bit of the two reaches the answer. (They were XORed and taken modulo `len`: a Windows clock counts in hundreds
/// of nanoseconds and its process numbers are multiples of four, so the answer was a multiple of four, and sixteen
/// copies were four. Found after live run 30: four commands over sixteen copies, two met.)
/// The transactions this process had a node accept. A command that is run again for a refusal (a copy another
/// transaction took, a coin that landed too early) is run again only where it sent nothing: an order of several
/// transactions that is run again whole buys twice. Review T26, A.
pub static SENT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

pub fn pick_of(nanos: u64, pid: u32, len: usize) -> usize {
    let mut z = nanos ^ ((pid as u64) << 32) ^ 0x9e37_79b9_7f4a_7c15;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^= z >> 31;
    (z % len.max(1) as u64) as usize
}

/// `pick_of` at this moment, in this process.
pub fn pick(len: usize) -> usize {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0);
    pick_of(nanos, std::process::id(), len)
}

/// How long a command waits for the transaction that took a copy of a script it took too to be in a block, and how
/// often it asks (docs/LIVE-35.md, its second note: on a busy node a copy is taken for as long as its last spender
/// waits).
pub const SPENT_WAIT: Duration = Duration::from_secs(60);
pub const SPENT_ASK: Duration = Duration::from_secs(2);

/// The waiting transaction a refusal for an output another transaction spent names (rusty-kaspa v2.1.0
/// `RejectDoubleSpendInMempool`: "output (TXID, INDEX) already spent by transaction ID in the mempool").
pub fn spender_named(refusal: &str) -> Option<String> {
    let rest = refusal.split("already spent by transaction ").nth(1)?;
    let id: String = rest.chars().take_while(|c| c.is_ascii_hexdigit()).collect();
    (id.len() == 64).then_some(id)
}

/// Node operations on any transport.
pub struct Node<T: Transport> {
    pub t: T,
}

impl<T: Transport> Node<T> {
    pub fn new(t: T) -> Node<T> {
        Node { t }
    }

    /// The node must run testnet-10; anything else (mainnet above all) is refused before anything is signed or sent.
    pub fn check_network(&mut self) -> Result<u64, String> {
        let p = self.t.call("getBlockDagInfo", json!({}))?;
        let n = p.get("network").and_then(Value::as_str).ok_or("getBlockDagInfo names no network")?;
        Network::parse(n).map_err(|e| format!("the node runs `{n}`: {e}"))?;
        present_of(&p)
    }

    /// A parameterless call, for `node daa`.
    pub fn t_call(&mut self, method: &str) -> Result<Value, String> {
        self.t.call(method, json!({}))
    }

    pub fn utxos(&mut self, addresses: &[String]) -> Result<Vec<ListedUtxo>, String> {
        let mut out = vec![];
        for chunk in addresses.chunks(ADDRESS_CHUNK) {
            let p = self.t.call("getUtxosByAddresses", json!({ "addresses": chunk }))?;
            let entries = p.get("entries").cloned().unwrap_or(Value::Array(vec![]));
            out.extend(parse_utxos(&entries)?);
        }
        Ok(out)
    }

    /// The outpoints ("txid:index") that transactions waiting at the node spend from `addresses`. The node's list
    /// of unspent outputs shows such an output until its spender is in a block, and a second transaction that
    /// spends it is refused (live run 28: commands that picked the same copy of a script). What the answer does
    /// not show in the form read here is no outpoint.
    pub fn waiting_spends(&mut self, addresses: &[String]) -> Result<std::collections::HashSet<String>, String> {
        let p = self.t.call("getMempoolEntriesByAddresses", json!({ "addresses": addresses, "includeOrphanPool": true, "filterTransactionPool": false }))?;
        let mut out = std::collections::HashSet::new();
        for e in p.get("entries").and_then(Value::as_array).into_iter().flatten() {
            for s in e.get("sending").and_then(Value::as_array).into_iter().flatten() {
                for i in s.pointer("/transaction/inputs").and_then(Value::as_array).into_iter().flatten() {
                    let id = i.pointer("/previousOutpoint/transactionId").and_then(Value::as_str);
                    let ix = i.pointer("/previousOutpoint/index").and_then(|v| v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok())));
                    if let (Some(id), Some(ix)) = (id, ix) {
                        out.insert(format!("{id}:{ix}"));
                    }
                }
            }
        }
        Ok(out)
    }

    /// Whether the node holds the transaction `id` waiting (`getMempoolEntry`, the orphans with it); its refusal
    /// "not found" is a no.
    pub fn waiting(&mut self, id: &str) -> Result<bool, String> {
        match self.t.call("getMempoolEntry", json!({ "transactionId": id, "includeOrphanPool": true, "filterTransactionPool": false })) {
            Ok(_) => Ok(true),
            Err(x) if x.contains("not found") => Ok(false),
            Err(x) => Err(x),
        }
    }

    /// Waits until the node holds `id` waiting no more (it is in a block, or it was dropped), asking every `every`,
    /// `bound` at the most (`sleep` sleeps): how long it waited, or `None` where it still waits.
    pub fn wait_out(&mut self, id: &str, every: Duration, bound: Duration, sleep: &dyn Fn(Duration)) -> Result<Option<Duration>, String> {
        let mut waited = Duration::ZERO;
        loop {
            if !self.waiting(id)? {
                return Ok(Some(waited));
            }
            if waited >= bound {
                return Ok(None);
            }
            sleep(every);
            waited += every;
        }
    }

    /// The virtual DAA score and the sink (the chain's newest block), after the check of the network.
    pub fn dag(&mut self) -> Result<(u64, String), String> {
        let p = self.t.call("getBlockDagInfo", json!({}))?;
        let n = p.get("network").and_then(Value::as_str).ok_or("getBlockDagInfo names no network")?;
        Network::parse(n).map_err(|e| format!("the node runs `{n}`: {e}"))?;
        let daa = present_of(&p)?;
        let sink = p.get("sink").and_then(Value::as_str).ok_or("getBlockDagInfo names no sink")?.to_string();
        Ok((daa, sink))
    }

    /// Any call of the node, by its name and parameters (research probes read what no command reads yet).
    pub fn raw(&mut self, method: &str, params: Value) -> Result<Value, String> {
        self.t.call(method, params)
    }

    pub fn sink_blue(&mut self) -> Result<u64, String> {
        let p = self.t.call("getSinkBlueScore", json!({}))?;
        num(p.get("blueScore")).ok_or_else(|| format!("no blueScore in {p}"))
    }

    /// Which chain block accepted which transaction, from the block `start` on: `getVirtualChainFromBlock` with the
    /// accepted ids and nothing else of the transactions (about 70 bytes each, of every user of the chain; the whole
    /// transactions, which `getVirtualChainFromBlockV2` gives, are thirty times that). The node answers a batch of
    /// chain blocks at a time.
    pub fn chain_ids(&mut self, start: &str) -> Result<IdStep, String> {
        let p = self.t.call("getVirtualChainFromBlock", json!({ "startHash": start, "includeAcceptedTransactionIds": true, "minConfirmationCount": null }))?;
        let bytes = p.to_string().len();
        let none = vec![];
        let text = |v: &Value| v.as_str().map(str::to_owned);
        let groups = p
            .get("acceptedTransactionIds")
            .and_then(Value::as_array)
            .unwrap_or(&none)
            .iter()
            .filter_map(|g| Some((text(g.get("acceptingBlockHash")?)?, g.get("acceptedTransactionIds")?.as_array()?.iter().filter_map(text).collect::<Vec<_>>())))
            .collect();
        let added = p.get("addedChainBlockHashes").and_then(Value::as_array).unwrap_or(&none);
        Ok(IdStep { groups, tip: added.last().and_then(text), added: added.len(), bytes })
    }

    /// A block: its header and merge set, and with `bodies` its transactions. Returns it with the answer's size.
    pub fn block(&mut self, hash: &str, bodies: bool) -> Result<(Value, usize), String> {
        let p = self.t.call("getBlock", json!({ "hash": hash, "includeTransactions": bodies }))?;
        let bytes = p.to_string().len();
        Ok((p.get("block").cloned().ok_or_else(|| format!("no block in the answer for {hash}"))?, bytes))
    }

    /// Submits a transaction (`RpcTransaction` JSON) and returns the id the node reports.
    pub fn submit(&mut self, rpc_tx: &Value) -> Result<String, String> {
        let p = self.t.call("submitTransaction", json!({ "transaction": rpc_tx, "allowOrphan": false }))?;
        let id = p.get("transactionId").and_then(Value::as_str).map(str::to_owned).ok_or_else(|| format!("no transactionId in {p}"))?;
        SENT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Ok(id)
    }
}

/// The present a `getBlockDagInfo` answer gives (review T35-5): its `virtualDaaScore`, a number or a string of digits; an
/// answer without it, or with one that does not parse, is an error and never DAA 0 (which priced a statement for years
/// and never refused a time past).
fn present_of(p: &Value) -> Result<u64, String> {
    let v = p.get("virtualDaaScore").ok_or("getBlockDagInfo gives no virtualDaaScore: the present is not known, and nothing is priced or sent by it")?;
    v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok())).ok_or_else(|| format!("getBlockDagInfo's virtualDaaScore {v} is not a DAA score: the present is not known, and nothing is priced or sent by it"))
}

fn num(v: Option<&Value>) -> Option<u64> {
    match v? {
        Value::Number(n) => n.as_u64(),
        Value::String(s) => s.parse().ok(),
        _ => None,
    }
}

/// A place in the chain: a chain block's hash, its blue score and its DAA score.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cursor {
    pub hash: String,
    pub blue: u64,
    pub daa: u64,
}

/// A transaction the chain accepted, as the node shows it.
#[derive(Clone, Debug)]
pub struct ChainTx {
    /// The id the node gives (whoever asked for a transaction by its id holds it to the id of what came).
    pub id: TransactionId,
    pub tx: Transaction,
    /// What each input held.
    pub amounts: Vec<Option<u64>>,
    /// The DAA score of the chain block that accepted it.
    pub daa: u64,
}

/// One answer of `chain_ids`.
#[derive(Clone, Debug)]
pub struct IdStep {
    /// (the accepting chain block, the ids it accepted), in the chain's order.
    pub groups: Vec<(String, Vec<String>)>,
    /// The last chain block of the answer: where the next call starts. None: nothing new.
    pub tip: Option<String>,
    pub added: usize,
    pub bytes: usize,
}

/// A transaction as the node shows it (in a block, or in a chain answer).
pub fn chain_tx(v: &Value, daa: u64) -> Result<ChainTx, String> {
    let id = v.get("verboseData").and_then(|d| d.get("transactionId")).and_then(Value::as_str).ok_or("an accepted transaction without its id")?;
    let id = TransactionId::from_bytes(kpf_protocol::error::hex32(id).map_err(|e| e.to_string())?);
    // What this verbosity leaves out is filled in: nothing that is read of the transaction depends on it.
    let mut w = v.clone();
    for (k, d) in [("version", 1), ("lockTime", 0), ("gas", 0), ("storageMass", 0)] {
        if w.get(k).is_none_or(Value::is_null) {
            w[k] = json!(d);
        }
    }
    let tx = kpf_protocol::tx::tx_from_rpc_json(&w).map_err(|e| format!("transaction {id}: {e}"))?;
    let none = vec![];
    let amounts = v.get("inputs").and_then(Value::as_array).unwrap_or(&none).iter().map(|i| num(i.get("verboseData").and_then(|d| d.get("utxoEntry")).and_then(|u| u.get("amount")))).collect();
    Ok(ChainTx { id, tx, amounts, daa })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    /// A node that answers from a table and records what it was asked.
    #[derive(Default)]
    pub struct Mock {
        pub answers: BTreeMap<String, Value>,
        pub asked: Vec<(String, Value)>,
    }
    impl Transport for Mock {
        fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
            self.asked.push((method.to_string(), params));
            self.answers.get(method).cloned().ok_or_else(|| format!("no answer for {method}"))
        }
    }

    #[test]
    fn urls_are_explicit_and_plain() {
        assert!(check_url("ws://127.0.0.1:18210").is_ok());
        assert!(check_url("").unwrap_err().contains("no default node"));
        assert!(check_url("wss://node.example").unwrap_err().contains("tunnel"));
        assert!(check_url("http://x").is_err());
        assert_eq!(shown("ws://user:secret@10.0.0.1:18210/path?k=v"), "ws://10.0.0.1:18210");
        assert!(WsTransport::connect("wss://x").is_err(), "refused before any socket is opened");
    }

    #[test]
    fn frames_parse() {
        let r = request(3, "getBlockDagInfo", json!({}));
        assert_eq!(r["id"], 3);
        assert_eq!(parse_reply(r#"{"id":9,"method":"x","params":{}}"#, 3).unwrap(), Reply::Other);
        assert_eq!(parse_reply(r#"{"id":3,"method":"x","params":{"a":1}}"#, 3).unwrap(), Reply::Ok(json!({"a": 1})));
        assert!(parse_reply(r#"{"id":3,"error":{"code":0,"message":"orphan"}}"#, 3).unwrap_err().contains("orphan"));
        assert!(parse_reply("nope", 3).is_err());
        assert!(parse_reply(r#"{"id":3}"#, 3).is_err());
    }

    #[test]
    fn network_must_be_testnet_10() {
        let mut m = Mock::default();
        m.answers.insert("getBlockDagInfo".into(), json!({"network": "testnet-10", "virtualDaaScore": "1234"}));
        let mut n = Node::new(m);
        assert_eq!(n.check_network().unwrap(), 1234);
        for bad in ["mainnet", "testnet-11", "simnet"] {
            let mut m = Mock::default();
            m.answers.insert("getBlockDagInfo".into(), json!({ "network": bad }));
            let e = Node::new(m).check_network().unwrap_err();
            assert!(e.contains("testnet-only"), "{bad}: {e}");
        }
    }

    #[test]
    fn the_outpoints_waiting_transactions_spend_are_read_from_the_mempool() {
        let mut m = Mock::default();
        m.answers.insert(
            "getMempoolEntriesByAddresses".into(),
            json!({"entries": [{"address": "kaspatest:x", "receiving": [], "sending": [
                {"fee": 1, "isOrphan": false, "transaction": {"inputs": [{"previousOutpoint": {"transactionId": "ab".repeat(32), "index": 3}}, {"previousOutpoint": {"transactionId": "cd".repeat(32), "index": "0"}}]}},
                {"transaction": {"inputs": [{"previousOutpoint": {"index": 1}}]}}]}]}),
        );
        let mut n = Node::new(m);
        let got = n.waiting_spends(&["kaspatest:x".to_string()]).unwrap();
        assert_eq!(got, [format!("{}:3", "ab".repeat(32)), format!("{}:0", "cd".repeat(32))].into_iter().collect());
        let mut none = Node::new(Mock::default());
        none.t.answers.insert("getMempoolEntriesByAddresses".into(), json!({}));
        assert!(none.waiting_spends(&["kaspatest:x".to_string()]).unwrap().is_empty());
    }

    #[test]
    fn utxos_and_submit_use_the_expected_calls() {
        let mut m = Mock::default();
        m.answers.insert(
            "getUtxosByAddresses".into(),
            json!({"entries": [{"address": "kaspatest:x", "outpoint": {"transactionId": "ab".repeat(32), "index": 1},
                                 "utxoEntry": {"amount": 900, "scriptPublicKey": "0000aa", "blockDaaScore": 7, "isCoinbase": false, "covenantId": null}}]}),
        );
        m.answers.insert("submitTransaction".into(), json!({"transactionId": "cd".repeat(32)}));
        let mut n = Node::new(m);
        let u = n.utxos(&["kaspatest:x".to_string()]).unwrap();
        assert_eq!((u.len(), u[0].amount, u[0].daa), (1, 900, 7));
        let id = n.submit(&json!({"version": 1})).unwrap();
        assert_eq!(id, "cd".repeat(32));
        assert_eq!(n.t.asked[0].0, "getUtxosByAddresses");
        assert_eq!(n.t.asked[1].0, "submitTransaction");
        assert_eq!(n.t.asked[1].1["allowOrphan"], false);
    }

    #[test]
    fn a_pick_among_sixteen_reaches_each_of_them_from_a_clock_of_hundreds_and_process_numbers_of_fours() {
        let mut seen = [0u32; 16];
        for t in 0..400u64 {
            for p in 1..40u32 {
                seen[pick_of(1_795_997_829_000_000_000 + t * 100, p * 4, 16)] += 1;
            }
        }
        let n = 400 * 39;
        assert!(seen.iter().all(|c| *c > n / 16 * 8 / 10 && *c < n / 16 * 12 / 10), "each of sixteen about as often as another: {seen:?}");
        // What it was: the two XORed, modulo the count. Four of sixteen.
        let old: std::collections::HashSet<usize> = (0..400u64).flat_map(|t| (1..40usize).map(move |p| (((t * 100) as usize) ^ (p * 4).wrapping_mul(2_654_435_761)) % 16)).collect();
        assert_eq!(old.len(), 4);
        assert_eq!(pick_of(7, 7, 0), 0);
    }

    /// A node that answers `getMempoolEntry` "found" `n` times, then "not found".
    struct Waits {
        n: usize,
    }
    impl Transport for Waits {
        fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
            assert_eq!(method, "getMempoolEntry");
            assert_eq!(params["includeOrphanPool"], true);
            if self.n == 0 {
                return Err(format!("node rejected the request: Transaction {} not found", params["transactionId"].as_str().unwrap_or("")));
            }
            self.n -= 1;
            Ok(json!({"entry": {}}))
        }
    }

    #[test]
    fn a_copy_taken_by_a_waiting_transaction_is_waited_for_in_a_block() {
        let refusal = format!("the node refused the transaction (its files, if any, are under x): node rejected the request: output ({}, 1) already spent by transaction {} in the mempool", "ab".repeat(32), "cd".repeat(32));
        assert_eq!(spender_named(&refusal), Some("cd".repeat(32)));
        assert_eq!(spender_named("transaction x is an orphan where orphan is disallowed"), None);
        let slept = std::cell::Cell::new(0u32);
        let sleep = |d: Duration| {
            assert_eq!(d, SPENT_ASK, "no more often than every 2 s");
            slept.set(slept.get() + 1);
        };
        // In a block after three asks: 4 s waited.
        let mut n = Node::new(Waits { n: 2 });
        assert_eq!(n.wait_out(&"cd".repeat(32), SPENT_ASK, SPENT_WAIT, &sleep).unwrap(), Some(Duration::from_secs(4)));
        assert_eq!(slept.get(), 2);
        // Still waiting after the bound: said, not waited longer.
        slept.set(0);
        let mut n = Node::new(Waits { n: 1_000 });
        assert_eq!(n.wait_out(&"cd".repeat(32), SPENT_ASK, SPENT_WAIT, &sleep).unwrap(), None);
        assert_eq!(slept.get(), 30, "60 s at 2 s an ask");
    }

    #[test]
    fn addresses_go_in_chunks() {
        let mut m = Mock::default();
        m.answers.insert("getUtxosByAddresses".into(), json!({"entries": []}));
        let addrs: Vec<String> = (0..120).map(|i| format!("kaspatest:{i}")).collect();
        let mut n = Node::new(m);
        n.utxos(&addrs).unwrap();
        assert_eq!(n.t.asked.len(), 3);
    }
}
