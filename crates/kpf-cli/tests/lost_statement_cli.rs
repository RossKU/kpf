//! After live run 54 (docs/DESIGN-OPTIONS.md, "As built, after the lost statement", decisions 120 to 124): a loop
//! stopped between its submit and its files, the chain reader of a statement of the 249 form, and `registry read-tx`, on
//! a node of a chain run in this process (`node::set_test_wire`, as `live45_loop_cli.rs` runs one: no socket is opened,
//! no node is used). The world is `options_loop_cli.rs`'s P249-W: a call of 10 units at K 10 matched between A, the
//! holder in the position, and B, the writer behind its reserve; every transaction of it is a command's dry run, and the
//! node's outputs are what those transactions leave standing.
//!
//! - `a_mark_sent_by_a_stopped_loop_is_written_again_and_read_by_the_other`: A's mark sent, the process stopped before
//!   its files: its record resolved by A's loop started again, and the mark read from the chain by B's loop.
//! - `a_transaction_is_read_into_a_folder_by_hand`: the mark and its apply read into a folder by `registry read-tx`; a
//!   statement whose apply's position went to `gone/` moved to `spent/`, not applied again.

#![allow(dead_code)]

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::PathBuf;
use std::process::Command;
use std::rc::Rc;
use std::time::Duration;

use kaspa_consensus_core::tx::Transaction;
use kpf_cli::node::{load_reset, set_test_heard_fresh, set_test_wire, Wire};
use kpf_protocol::error::from_hex;
use kpf_protocol::network::{spk_address, Network};
use kpf_protocol::option_stmt::OptionObj;
use serde_json::{json, Value};

const KAS: u64 = 100_000_000;
// ------------------------------------------------------------------------------------------- the node

/// The node: its DAA score, to `end` (a loop that listens stops there); its chain (`Mini`); every request sent, and the
/// score at each.
#[derive(Default)]
struct Shared {
    daa: u64,
    end: u64,
    sent: Vec<Value>,
    sent_at: Vec<u64>,
    mini: Option<Mini>,
}

/// A node of a chain, as `listen_cli.rs`'s: its chain blocks, each with the DAA score it landed at and the transactions
/// it accepted; the outputs of a table before them (`base`), what stands being that less what they spent, with what they
/// made; a transaction sent waits, and is taken in a block at the next score; one that spends what a transaction of the
/// chain or one waiting spent is refused, as a node refuses it (an orphan). It answers the questions of waiting from
/// what waits: a transaction by its id, and by an address those that spend an output listed there.
struct Mini {
    chain: Vec<(String, u64, Vec<Transaction>)>,
    waiting: Vec<Transaction>,
    base: BTreeMap<String, Vec<Value>>,
    /// Transactions another key sends, taken in a block of their own at a score.
    sends: Vec<(u64, Transaction)>,
    made: usize,
}

impl Mini {
    fn new(first: &str, daa: u64, base: BTreeMap<String, Vec<Value>>) -> Mini {
        Mini { chain: vec![(first.to_string(), daa, vec![])], waiting: vec![], base, sends: vec![], made: 0 }
    }

    fn spent_before(&self, t: &Transaction) -> Option<String> {
        let ins: BTreeSet<(String, u32)> = t.inputs.iter().map(|i| (i.previous_outpoint.transaction_id.to_string(), i.previous_outpoint.index)).collect();
        self.chain.iter().flat_map(|(_, _, b)| b.iter()).chain(self.waiting.iter()).find(|x| x.id() != t.id() && x.inputs.iter().any(|i| ins.contains(&(i.previous_outpoint.transaction_id.to_string(), i.previous_outpoint.index)))).map(|x| x.id().to_string())
    }

    fn outputs(&self) -> BTreeMap<String, Vec<Value>> {
        let mut set: BTreeMap<(String, u32), (String, Value)> = BTreeMap::new();
        for (a, es) in &self.base {
            for e in es {
                set.insert((e["outpoint"]["transactionId"].as_str().unwrap().to_string(), e["outpoint"]["index"].as_u64().unwrap() as u32), (a.clone(), e.clone()));
            }
        }
        for (_, daa, txs) in &self.chain {
            for t in txs {
                for i in &t.inputs {
                    set.remove(&(i.previous_outpoint.transaction_id.to_string(), i.previous_outpoint.index));
                }
                for (k, o) in t.outputs.iter().enumerate() {
                    let at = spk_address(&o.script_public_key, Network::Testnet10).expect("an address");
                    let mut u = json!({"amount": o.value, "blockDaaScore": daa, "scriptPublicKey": kpf_protocol::tx::spk_hex(&o.script_public_key)});
                    if let Some(c) = o.covenant {
                        u["covenantId"] = json!(c.covenant_id.to_string());
                    }
                    set.insert((t.id().to_string(), k as u32), (at.clone(), json!({"address": at, "outpoint": {"transactionId": t.id().to_string(), "index": k}, "utxoEntry": u})));
                }
            }
        }
        let mut out: BTreeMap<String, Vec<Value>> = BTreeMap::new();
        for (_, (a, e)) in set {
            out.entry(a).or_default().push(e);
        }
        out
    }

    /// The score moved to `daa`: what waits is taken in a block, and what another key sends at it in one of its own.
    fn tick(&mut self, daa: u64) -> BTreeSet<String> {
        let before = self.outputs();
        if !self.waiting.is_empty() {
            self.made += 1;
            let txs = std::mem::take(&mut self.waiting);
            self.chain.push((format!("k{}", self.made), daa, txs));
        }
        let due: Vec<Transaction> = self.sends.iter().filter(|(at, _)| *at == daa).map(|(_, t)| t.clone()).collect();
        if !due.is_empty() {
            self.made += 1;
            self.chain.push((format!("k{}", self.made), daa, due));
        }
        let after = self.outputs();
        before.keys().chain(after.keys()).filter(|a| before.get(*a) != after.get(*a)).cloned().collect()
    }

    fn answer(&mut self, start: &str) -> Result<Value, String> {
        let from = self.chain.iter().position(|(h, _, _)| h == start).ok_or_else(|| format!("node rejected the request: cannot find header {start}"))?;
        let added: Vec<&(String, u64, Vec<Transaction>)> = self.chain[from + 1..].iter().collect();
        Ok(json!({
            "removedChainBlockHashes": [],
            "addedChainBlockHashes": added.iter().map(|(h, _, _)| h.clone()).collect::<Vec<_>>(),
            "acceptedTransactionIds": added.iter().map(|(h, _, t)| json!({"acceptingBlockHash": h, "acceptedTransactionIds": t.iter().map(|x| x.id().to_string()).collect::<Vec<_>>()})).collect::<Vec<_>>(),
        }))
    }

    fn block(&self, h: &str) -> Option<Value> {
        if let Some(c) = h.strip_prefix("m-") {
            let (_, _, txs) = self.chain.iter().find(|(x, _, _)| x == c)?;
            let bodies: Vec<Value> = txs
                .iter()
                .map(|t| {
                    let mut v = kpf_protocol::tx::rpc_json(t);
                    v["verboseData"] = json!({ "transactionId": t.id().to_string() });
                    v
                })
                .collect();
            return Some(json!({"block": {"transactions": bodies}}));
        }
        let (_, daa, _) = self.chain.iter().find(|(x, _, _)| x == h)?;
        Some(json!({"block": {"header": {"daaScore": daa, "blueScore": daa}, "verboseData": {"mergeSetBluesHashes": [format!("m-{h}")], "mergeSetRedsHashes": []}}}))
    }

    /// What waits that spends an output listed at each address.
    fn waiting_by(&self, addresses: &[Value]) -> Value {
        let outs = self.outputs();
        let entries: Vec<Value> = addresses
            .iter()
            .filter_map(Value::as_str)
            .map(|a| {
                let here: BTreeSet<(String, u64)> = outs.get(a).into_iter().flatten().map(|e| (e["outpoint"]["transactionId"].as_str().unwrap().to_string(), e["outpoint"]["index"].as_u64().unwrap())).collect();
                let sending: Vec<Value> = self.waiting.iter().filter(|t| t.inputs.iter().any(|i| here.contains(&(i.previous_outpoint.transaction_id.to_string(), i.previous_outpoint.index as u64)))).map(|t| json!({"transaction": kpf_protocol::tx::rpc_json(t)})).collect();
                json!({"address": a, "sending": sending, "receiving": []})
            })
            .collect();
        json!({ "entries": entries })
    }
}

struct FakeNode {
    st: Rc<RefCell<Shared>>,
    incoming: VecDeque<String>,
}

impl Wire for FakeNode {
    fn send(&mut self, text: &str) -> Result<(), String> {
        let v: Value = serde_json::from_str(text).unwrap();
        let mut st = self.st.borrow_mut();
        st.sent.push(v.clone());
        let d = st.daa;
        st.sent_at.push(d);
        let m = st.mini.as_mut().expect("a chain");
        let p = &v["params"];
        let got: Result<Value, String> = match v["method"].as_str().unwrap() {
            "getUtxosByAddresses" => {
                let outs = m.outputs();
                Ok(json!({ "entries": p["addresses"].as_array().unwrap().iter().flat_map(|a| outs.get(a.as_str().unwrap()).cloned().unwrap_or_default()).collect::<Vec<_>>() }))
            }
            "getBlockDagInfo" => Ok(json!({"network": "testnet-10", "virtualDaaScore": d, "sink": m.chain.last().unwrap().0})),
            "getSinkBlueScore" => Ok(json!({"blueScore": d})),
            "getUtxosByCovenantIds" => Ok(kpf_cli::node::fake::under(&m.outputs().into_values().flatten().collect::<Vec<_>>(), p)),
            "getTransactionsByAcceptingBlock" => {
                let txs: Vec<(u64, &kaspa_consensus_core::tx::Transaction)> = m.chain.iter().flat_map(|(_, d, b)| b.iter().map(move |t| (*d, t))).collect();
                kpf_cli::node::fake::accepted(&txs, &m.base.values().flatten().cloned().collect::<Vec<_>>(), p)
            }
            "getVirtualChainFromBlock" => m.answer(p["startHash"].as_str().unwrap()),
            "getBlock" => m.block(p["hash"].as_str().unwrap()).ok_or_else(|| format!("node rejected the request: block {} not found", p["hash"])),
            "getMempoolEntry" => {
                let id = p["transactionId"].as_str().unwrap_or("");
                if m.waiting.iter().any(|t| t.id().to_string() == id) {
                    Ok(json!({"mempoolEntry": {"transaction": {}}}))
                } else {
                    Err("transaction not found in the mempool".into())
                }
            }
            "getMempoolEntriesByAddresses" => Ok(m.waiting_by(p["addresses"].as_array().map(Vec::as_slice).unwrap_or(&[]))),
            "submitTransaction" => {
                let t = kpf_protocol::tx::tx_from_rpc_json(&p["transaction"]).unwrap();
                let id = t.id().to_string();
                match m.spent_before(&t) {
                    Some(by) => Err(format!("node rejected the request: transaction {id} is an orphan where orphan is disallowed (its input was spent by {by})")),
                    None => {
                        if !m.waiting.iter().any(|w| w.id() == t.id()) {
                            m.waiting.push(t);
                        }
                        Ok(json!({"transactionId": id}))
                    }
                }
            }
            "subscribe" | "unsubscribe" => Ok(json!({"id": 1})),
            "getFeeEstimate" => Ok(json!({"estimate": {"priorityBucket": {"feerate": 700.4, "estimatedSeconds": 0.9}, "normalBuckets": [{"feerate": 400.0, "estimatedSeconds": 4.0}], "lowBuckets": [{"feerate": 115.0, "estimatedSeconds": 900.0}]}})),
            x => Err(format!("the test's node answers no {x}")),
        };
        let f = match got {
            Ok(r) => json!({"id": v["id"], "method": v["method"], "params": r}),
            Err(x) => json!({"id": v["id"], "error": {"message": x}}),
        };
        self.incoming.push_back(f.to_string());
        Ok(())
    }

    fn recv(&mut self, wait: Duration) -> Result<Option<String>, String> {
        if let Some(f) = self.incoming.pop_front() {
            return Ok(Some(f));
        }
        if wait < Duration::from_millis(10) {
            return Ok(None);
        }
        let mut st = self.st.borrow_mut();
        if st.daa >= st.end {
            return Ok(None);
        }
        st.daa += 1;
        let d = st.daa;
        for a in st.mini.as_mut().unwrap().tick(d) {
            self.incoming.push_back(json!({"method": "utxosChangedNotification", "params": {"UtxosChanged": {"added": [], "removed": [{"address": a, "outpoint": {"transactionId": "00", "index": 0}, "utxoEntry": {"amount": 1}}]}}}).to_string());
        }
        Ok(Some(json!({"method": "virtualDaaScoreChangedNotification", "params": {"VirtualDaaScoreChanged": {"virtualDaaScore": d}}}).to_string()))
    }
}

/// The loop run in this process against the node of `st` (`args` after the command's name).
fn run_args(args: Vec<String>, st: Rc<RefCell<Shared>>) {
    load_reset();
    set_test_heard_fresh(Some(Duration::from_secs(3_600)));
    let s = st.clone();
    set_test_wire(Some(Box::new(move |_| Ok(Box::new(FakeNode { st: s.clone(), incoming: VecDeque::new() }) as Box<dyn Wire>))));
    let s = st.clone();
    kpf_cli::listen::set_test_stop(Some(Box::new(move || {
        let s = s.borrow();
        s.daa >= s.end
    })));
    let r = kpf_cli::run(&args);
    kpf_cli::listen::set_test_stop(None);
    set_test_wire(None);
    set_test_heard_fresh(None);
    kpf_cli::node::WsTransport::forget();
    r.unwrap();
}

/// The transactions the loop submitted, each with the score it was sent at (refused ones among them).
fn subs_of(st: &Rc<RefCell<Shared>>) -> Vec<(u64, Transaction)> {
    let s = st.borrow();
    s.sent.iter().zip(&s.sent_at).filter(|(v, _)| v["method"] == "submitTransaction").map(|(v, d)| (*d, kpf_protocol::tx::tx_from_rpc_json(&v["params"]["transaction"]).unwrap())).collect()
}

/// The outputs under a covenant that stand after `txs`, by address, as a node lists them (with their scripts).
fn standing(txs: &[(Transaction, u64)]) -> BTreeMap<String, Vec<Value>> {
    let mut set: BTreeMap<(String, u32), (String, Value)> = BTreeMap::new();
    for (t, daa) in txs {
        for i in &t.inputs {
            set.remove(&(i.previous_outpoint.transaction_id.to_string(), i.previous_outpoint.index));
        }
        for (k, o) in t.outputs.iter().enumerate() {
            let Some(c) = o.covenant else { continue };
            let at = spk_address(&o.script_public_key, Network::Testnet10).expect("an address");
            let e = json!({"address": at, "outpoint": {"transactionId": t.id().to_string(), "index": k}, "utxoEntry": {"amount": o.value, "blockDaaScore": daa, "covenantId": c.covenant_id.to_string(), "scriptPublicKey": kpf_protocol::tx::spk_hex(&o.script_public_key)}});
            set.insert((t.id().to_string(), k as u32), (at, e));
        }
    }
    let mut out: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    for (_, (at, e)) in set {
        out.entry(at).or_default().push(e);
    }
    out
}


// ------------------------------------------------------------------------------------------- the world

struct World {
    h: H,
    funder: String,
    a: String,
    b: String,
    lib: Lib,
    market: String,
    /// The position of P249-W after its match, and the writer's reserve after its take.
    pos: String,
    rb: String,
    /// The transactions that wrote what stands before the loop runs, each with its landing.
    base: Vec<(Transaction, u64)>,
}

/// `options_loop_cli.rs`'s P249-W: B, the writer, behind its reserve of 50 KAS (a writer's order of 10 calls at K 10, a
/// premium of 0.5 a unit), A, the holder, in the position at 0.2 KAS; every transaction kept.
fn world(tag: &str) -> World {
    let mut h = H::new(tag);
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let genesis = h.p("committee.json");
    h.build(&funder, &["committee", "create", "--days", "--daa", "30000", "--out", &genesis]);
    let feed = h.p("feed.txt");
    std::fs::write(&feed, FEED).unwrap();
    let market = h.p("market.json");
    h.ok(&["market", "create", "--committee", &genesis, "--feed", &feed, "--out", &market]);
    let lib = h.lib(&funder, 4, &["--no-copies"]);
    let sf = h.p("series.json");
    h.ok(&["series", "create", "--market", &market, "--kind", "call", "--strike", "10", "--next-day", "40000", "--out", &sf]);
    let day = read(&sf)["day"].as_i64().unwrap();
    let last = (day - 2_500).to_string();
    let open = h.obj(&lib.dir, "script-KpfResOpenBilateral", 30_050);
    let (d0, _) = h.build(&b, &["reserve", "open", "--form", "bilateral", "--market", &market, "--held", "50", "--lib", &lib.genesis, "--anchor", &lib.anchors[2], "--registry", &lib.registry, "--script", &open]);
    let rb = h.obj(&d0, "either-reserve", 30_100);
    let place = h.obj(&lib.dir, "script-KpfOrderPlace", 30_050);
    let (d1, _) = h.build(&b, &["order", "place", "--lib-unchecked", "--series", &sf, "--reserve", &rb, "--market", &market, "--direction", "short", "--units", "10", "--price", "0.5", "--margin", "1", "--expiry", &last, "--anchor", &lib.anchors[3], "--registry", &lib.registry, "--script", &place]);
    let short = h.obj(&d1, "series-order-behind", 30_100);
    let place2 = h.obj(&d1, "script-KpfOrderPlace", 30_100);
    let (d2, _) = h.build(&a, &["order", "place", "--lib-unchecked", "--series", &sf, "--market", &market, "--direction", "long", "--takes-behind", "--units", "10", "--price", "0.5", "--margin", "5.2", "--expiry", &last, "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &place2]);
    let long = h.obj(&d2, "series order", 30_100);
    let (m, t) = (h.obj(&lib.dir, "script-KpfOrderMatchBehindOption", 30_050), h.obj(&lib.dir, "script-KpfResTakeOption", 30_050));
    let (d3, out) = h.build(&funder, &["order", "match", "--series", &sf, "--long", &long, "--short", &short, "--reserve", &rb, "--script", &m, "--take-script", &t]);
    assert!(out.contains("A (the holder) in the position with 0.2 KAS"), "{out}");
    let pos = h.obj(&d3, "option position", 30_800);
    let rb = h.obj(&d3, "either-reserve", 30_800);
    let base = vec![(tx_at(&lib.genesis), 30_050), (tx_at(&lib.registry), 30_050), (tx_in(&d0), 30_100), (tx_in(&d1), 30_100), (tx_in(&d2), 30_100), (tx_in(&d3), 30_800)];
    World { h, funder, a, b, lib, market, pos, rb, base }
}

fn read(f: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap()
}

fn option_of(f: &str) -> OptionObj {
    OptionObj::decode(&from_hex(read(f)["option"].as_str().unwrap()).unwrap()).unwrap()
}

/// The transaction of a command's dry run in `dir` (its one transaction's file).
fn tx_in(dir: &str) -> Transaction {
    tx_at(&tx_file_in(dir))
}

fn tx_file_in(dir: &str) -> String {
    std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).find(|p| p.to_string_lossy().ends_with("-tx.json")).expect("a transaction's file").display().to_string()
}

fn tx_at(f: &str) -> Transaction {
    kpf_protocol::tx::tx_from_rpc_json(&read(f)["transaction"]).unwrap()
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64
}

/// A feed's log: one line a (tick, price).
fn log(h: &H, name: &str, lines: &[(i64, &str)]) -> String {
    let p = h.p(name);
    let t = now_ms();
    std::fs::write(&p, lines.iter().map(|(k, x)| format!("{}\n", json!({"tick": k, "t": t, "p": x.parse::<f64>().unwrap()}))).collect::<String>()).unwrap();
    p
}

/// A folder of the loop holding copies of `files`, each under its own name; those of `gone` in its `gone/`.
fn folder(h: &H, name: &str, files: &[&str], gone: &[&str]) -> String {
    let d = h.p(name);
    std::fs::create_dir_all(format!("{d}/gone")).unwrap();
    for f in files {
        std::fs::copy(f, format!("{d}/{}", name_of(f))).unwrap();
    }
    for f in gone {
        std::fs::copy(f, format!("{d}/gone/{}", name_of(f))).unwrap();
    }
    d
}

fn name_of(f: &str) -> String {
    std::path::Path::new(f).file_name().unwrap().to_string_lossy().into_owned()
}

fn is(dir: &str, sub: &str, f: &str) -> bool {
    let p = if sub.is_empty() { format!("{dir}/{}", name_of(f)) } else { format!("{dir}/{sub}/{}", name_of(f)) };
    std::path::Path::new(&p).is_file()
}

/// The file of `dir` (not below it) whose name ends with `-outI-KIND.json`.
fn made_at(dir: &str, i: usize, kind: &str) -> Option<String> {
    let want = format!("-out{i}-{}.json", kind.replace(' ', "-"));
    std::fs::read_dir(dir).ok()?.map(|e| e.unwrap().path()).filter(|p| p.is_file()).map(|p| p.display().to_string()).find(|p| p.ends_with(&want))
}

/// The records of sends in `dir`.
fn records(dir: &str) -> usize {
    std::fs::read_dir(format!("{dir}/sending")).map(|r| r.count()).unwrap_or(0)
}

/// The arguments of the loop of `key` (its own key held) over `dir`, on the test's node, sending.
fn loop_args(w: &mut World, dir: &str, key: &str, coin_daa: u64, more: &[&str]) -> Vec<String> {
    let coins = w.h.funding_at(1_000, coin_daa);
    let mut v: Vec<String> = ["executor", "run", "--dir", dir, "--keys", key, "--key", key, "--node", "ws://fake:1", "--funder", &w.funder, "--funding", &coins, "--out-dir", dir, "--submit"].iter().map(|s| s.to_string()).collect();
    v.extend(more.iter().map(|s| s.to_string()));
    v
}

/// One round of the loop of `key` over `dir` at `daa` with no node: a dry run, its transactions under `dir/dry-run`.
fn looped_dry(w: &mut World, key: &str, dir: &str, daa: i64, more: &[&str]) -> String {
    let coins = w.h.funding_at(1_000, 30_000);
    let d = daa.to_string();
    let mut args: Vec<&str> = vec!["executor", "run", "--dir", dir, "--keys", key, "--key", key, "--scripts", &w.lib.dir, "--daa", &d, "--rounds", "1", "--funder", &w.funder, "--funding", &coins, "--out-dir", dir];
    args.extend_from_slice(more);
    let out = w.h.ok(&args);
    assert!(!out.contains("FAILED:") && !out.contains("verification failed"), "a transaction of the loop was refused by the engine:\n{out}");
    out
}

/// The node of the world: what its transactions leave standing, then the chain blocks `blocks` (a name, a score, what
/// it accepted), the last the sink where a reading begins.
fn node_of(w: &World, blocks: Vec<(&str, u64, Vec<Transaction>)>) -> Mini {
    let mut m = Mini::new("c0", 30_800, standing(&w.base));
    for (h, d, t) in blocks {
        m.chain.push((h.to_string(), d, t));
    }
    m
}

/// The loop run in this process against the node of `st` for one round, each send the node took stopped there (a
/// panic, which the round's duties take as a failure) before anything of it is written: what a process killed between
/// its submit and its files leaves.
fn run_stopped(args: Vec<String>, st: Rc<RefCell<Shared>>) {
    let d = st.borrow().daa;
    st.borrow_mut().end = d + 1;
    kpf_cli::sending::set_test_stop(true);
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run_args(args, st)));
    kpf_cli::sending::set_test_stop(false);
    if r.is_err() {
        kpf_cli::listen::set_test_stop(None);
        set_test_wire(None);
        set_test_heard_fresh(None);
        kpf_cli::node::WsTransport::forget();
    }
}

/// A file of `dir` whose `daa` is `d`, else the DAA it says.
fn daa_of(f: &str) -> Option<u64> {
    read(f)["daa"].as_u64()
}

// ------------------------------------------------------------------------------------------- the tests

/// Live run 54 (decisions 120 and 121): A's loop (job keep, its key) marks its gain out of B's reserve at 12
/// (`KpfBiStateOptionBehind`, the position at output 0, the reserve shown and written again at output 2), the node takes
/// it, and the process stops before it wrote anything of it. Before: the restarted loops saw the position and the reserve
/// "spent by the transaction ... KpfBiStateOptionBehind made an object under the id at output 0 that is not rebuilt",
/// then "its spender was not found", and nobody held the statement.
///
/// 1. The send's record stands in the folder (`sending/`), with the files it planned; none of them is written.
/// 2. The node puts it in a block (31,035). A's loop started again reads the chain, finds the record's transaction there
///    (its statement listed), and writes its files landed at 31,035; the position and the reserve go to `spent/`, and no
///    second mark is sent.
/// 3. B's loop, whose folder held the position and the reserve alone, reads A's mark from the chain (the statement
///    rebuilt from the fifteen arguments of its copy, the reserve written again as it was): the statement and the reserve
///    written, landed at 31,035, the two spent ones in `spent/`.
#[test]
fn a_mark_sent_by_a_stopped_loop_is_written_again_and_read_by_the_other() {
    let mut w = world("lost-mark");
    let (a, b, market, pos, rb) = (w.a.clone(), w.b.clone(), w.market.clone(), w.pos.clone(), w.rb.clone());
    let fm = format!("{market}={}", log(&w.h, "m12.jsonl", &[(31_000, "12")]));
    let p_op = kpf_cli::files::ObjFile::load(&pos).unwrap().op;
    // B's folder first, its reading begun before the mark.
    let dir_b = folder(&w.h, "wb", &[&pos, &rb], &[]);
    let st_b = Rc::new(RefCell::new(Shared { daa: 31_010, end: 31_020, mini: Some(node_of(&w, vec![])), ..Default::default() }));
    run_args(loop_args(&mut w, &dir_b, &b, 30_000, &["--listen", "--jobs", "watch", "--feed-log", &fm]), st_b.clone());
    // 1. A's loop marks, and stops.
    let dir = folder(&w.h, "wa", &[&pos, &rb], &[]);
    let st = Rc::new(RefCell::new(Shared { daa: 31_030, end: 31_034, mini: Some(node_of(&w, vec![])), ..Default::default() }));
    run_stopped(loop_args(&mut w, &dir, &a, 30_000, &["--listen", "--jobs", "keep", "--feed-log", &fm]), st.clone());
    let subs = subs_of(&st);
    assert_eq!(subs.len(), 1, "one send, the mark");
    let mark = subs[0].1.clone();
    assert!(mark.inputs.iter().any(|i| i.previous_outpoint == p_op), "the mark spends the position");
    assert_eq!(records(&dir), 1, "its record stands");
    assert!(made_at(&dir, 0, "option statement").is_none(), "nothing of it written");
    // 2. In a block at 31,035; A's loop started again.
    st.borrow_mut().mini.as_mut().unwrap().tick(31_035);
    st.borrow_mut().daa = 31_100;
    st.borrow_mut().end = 31_140;
    run_args(loop_args(&mut w, &dir, &a, 30_000, &["--listen", "--jobs", "keep", "--feed-log", &fm]), st.clone());
    let stmt = made_at(&dir, 0, "option statement").expect("the mark's statement written from its record");
    assert_eq!(daa_of(&stmt), Some(31_035), "landed where the node lists it");
    let OptionObj::Statement { st: s, .. } = option_of(&stmt) else { panic!("a statement") };
    assert!(s.outs.is_mark());
    assert!(made_at(&dir, 2, "either-reserve").is_some(), "the reserve written again");
    assert_eq!(records(&dir), 0, "the record resolved");
    assert!(is(&dir, "spent", &pos) && is(&dir, "spent", &rb), "the position and the reserve spent by it");
    assert_eq!(subs_of(&st).len(), 1, "no second mark");
    // 3. B's loop reads it from the chain.
    let blocks = vec![("c1", 31_035, vec![mark.clone()])];
    let mut m = node_of(&w, vec![]);
    m.chain.extend(blocks.into_iter().map(|(h, d, t)| (h.to_string(), d, t)));
    st_b.borrow_mut().mini = Some(m);
    st_b.borrow_mut().daa = 31_100;
    st_b.borrow_mut().end = 31_140;
    run_args(loop_args(&mut w, &dir_b, &b, 30_000, &["--listen", "--jobs", "watch", "--feed-log", &fm]), st_b.clone());
    let stmt_b = made_at(&dir_b, 0, "option statement").expect("the mark read from the chain by B's loop");
    assert_eq!(daa_of(&stmt_b), Some(31_035));
    assert_eq!(option_of(&stmt_b), option_of(&stmt), "the statement A's loop sent");
    let rb_b = made_at(&dir_b, 2, "either-reserve").expect("the reserve written again, read by B's loop");
    assert_eq!(read(&rb_b)["bilateral"], read(&rb)["bilateral"], "as it was");
    assert!(is(&dir_b, "spent", &pos) && is(&dir_b, "spent", &rb), "both spent");
    drop(w.h);
}

/// Decision 124: `registry read-tx`, the by-hand reading of one transaction into a folder, as the operator reads live
/// run 54's lost mark.
///
/// 1. The mark (A's loop's dry run at 31,030), its file given with `--daa 31040`, into a folder holding the reserve and,
///    in `gone/`, the position (where a loop that found no spender put it): the statement and the reserve written again,
///    landed at 31,040; the position and the reserve in `spent/`.
/// 2. Its apply (A's loop's dry run at 31,800, `KpfBiApplyWithdrawOptionBehind`) read into that folder: the position the
///    mark leaves and the reserve after it, landed at 31,800; the statement and the reserve in `spent/`.
/// 3. Decision 123: a folder holding the statement, its apply's position in `gone/` (landed): the statement is spent by
///    what the folder's files say, to `spent/`, and no apply is sent (live run 54: "was not applied: the writer's
///    reserve's file is not in the folder", every round).
#[test]
fn a_transaction_is_read_into_a_folder_by_hand() {
    let mut w = world("read-tx");
    let (a, market, pos, rb) = (w.a.clone(), w.market.clone(), w.pos.clone(), w.rb.clone());
    let fm = format!("{market}={}", log(&w.h, "m12.jsonl", &[(31_000, "12")]));
    let x = folder(&w.h, "x-mark", &[&pos, &rb], &[]);
    let out = looped_dry(&mut w, &a, &x, 31_030, &["--jobs", "keep", "--feed-log", &fm]);
    assert!(out.contains("== position withdraw (the loop's, the holder's mark)"), "{out}");
    let mark_file = tx_file_in(&format!("{x}/dry-run"));
    // 1. The mark.
    let dir = folder(&w.h, "c", &[&rb], &[&pos]);
    let out = w.h.ok(&["registry", "read-tx", "--dir", &dir, "--tx", &mark_file, "--daa", "31040"]);
    assert!(out.contains("it spends 2 object(s)") && !out.contains("ALARM"), "{out}");
    let stmt = made_at(&dir, 0, "option statement").expect("the statement");
    let rb2 = made_at(&dir, 2, "either-reserve").expect("the reserve written again");
    assert_eq!((daa_of(&stmt), daa_of(&rb2)), (Some(31_040), Some(31_040)));
    assert!(is(&dir, "spent", &pos) && is(&dir, "spent", &rb) && !is(&dir, "gone", &pos), "both spent, the position from gone/");
    // 2. Its apply.
    let y = folder(&w.h, "x-apply", &[&stmt, &rb2], &[]);
    let out = looped_dry(&mut w, &a, &y, 31_800, &["--jobs", "keep"]);
    assert!(out.contains("== statement apply (the holder's mark)"), "{out}");
    let apply_file = tx_file_in(&format!("{y}/dry-run"));
    let out = w.h.ok(&["registry", "read-tx", "--dir", &dir, "--tx", &apply_file, "--daa", "31800"]);
    assert!(out.contains("it spends 2 object(s)") && !out.contains("ALARM"), "{out}");
    let pos2 = made_at(&dir, 0, "option position").expect("the position the mark leaves");
    let rb3 = made_at(&dir, 2, "either-reserve").expect("the reserve after it");
    assert_eq!(read(&pos2)["option"], read(&made_at(&format!("{y}/dry-run"), 0, "option position").unwrap())["option"], "the position the loop wrote");
    assert_eq!(read(&rb3)["bilateral"], read(&made_at(&format!("{y}/dry-run"), 2, "either-reserve").unwrap())["bilateral"], "the reserve the loop wrote");
    assert!(is(&dir, "spent", &stmt) && is(&dir, "spent", &rb2));
    // (Nothing of the folder is spent by a transaction read again: said, refused.)
    let (ok, out, _) = w.h.run(&["registry", "read-tx", "--dir", &dir, "--tx", &apply_file, "--daa", "31800"]);
    assert!(!ok && out.contains("it spends 0 object(s)"), "{out}");
    // 3. The statement and its apply's position in gone/.
    let apply = tx_at(&apply_file);
    let mark = tx_at(&mark_file);
    let (stmt, rb2) = (format!("{dir}/spent/{}", name_of(&stmt)), format!("{dir}/spent/{}", name_of(&rb2)));
    let z = folder(&w.h, "wz", &[&stmt, &rb2], &[&pos2]);
    let st = Rc::new(RefCell::new(Shared { daa: 31_900, end: 31_940, mini: Some(node_of(&w, vec![("c1", 31_040, vec![mark]), ("c2", 31_800, vec![apply])])), ..Default::default() }));
    run_args(loop_args(&mut w, &z, &a, 30_000, &["--listen", "--jobs", "keep"]), st.clone());
    assert!(is(&z, "spent", &stmt) && !is(&z, "gone", &stmt), "spent by its apply's position, whose file is in gone/");
    assert!(subs_of(&st).is_empty(), "no apply sent: {:?}", subs_of(&st).len());
    drop(w.h);
}

struct H {
    dir: PathBuf,
    n: usize,
}
impl Drop for H {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}
struct Lib {
    dir: String,
    genesis: String,
    registry: String,
    anchors: Vec<String>,
}
impl H {
    fn new(tag: &str) -> H {
        let dir = std::env::temp_dir().join(format!("kpf-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        H { dir, n: 0 }
    }
    fn p(&self, name: &str) -> String {
        self.dir.join(name).display().to_string()
    }
    fn run(&self, args: &[&str]) -> (bool, String, String) {
        let o = Command::new(env!("CARGO_BIN_EXE_kpf")).args(args).output().expect("run kpf");
        (o.status.success(), String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned())
    }
    fn ok(&self, args: &[&str]) -> String {
        let (ok, out, err) = self.run(args);
        assert!(ok, "kpf {args:?} failed:\n{err}\n{out}");
        out
    }
    fn key(&self, name: &str) -> String {
        let path = self.p(&format!("{name}.key.json"));
        self.ok(&["key", "create", "--out", &path]);
        path
    }
    fn lib(&mut self, funder: &str, anchors: usize, more: &[&str]) -> Lib {
        let n = anchors.to_string();
        let mut args = vec!["library", "create", "--form", "bilateral", "--anchors", &n];
        args.extend_from_slice(more);
        let (dir, out) = self.build(funder, &args);
        assert!(out.contains("132 scripts"), "{out}");
        let txs: Vec<String> = out.lines().filter_map(|l| l.strip_prefix("written: ")).filter(|f| f.ends_with("-tx.json")).map(String::from).collect();
        let anchors_files = self.objs(&dir, "bilateral-anchor", 30_050);
        Lib { dir, genesis: txs[0].clone(), registry: txs[1].clone(), anchors: anchors_files }
    }
    fn funding_at(&mut self, kas: u64, daa: u64) -> String {
        self.n += 1;
        let txid = format!("{:064x}", 0x745_0000u64 + self.n as u64);
        let path = self.p(&format!("funding-{}.json", self.n));
        std::fs::write(&path, serde_json::to_string(&json!([{ "txid": txid, "index": 0, "amount": kas * KAS, "daa": daa }])).unwrap()).unwrap();
        path
    }
    fn build(&mut self, funder: &str, args: &[&str]) -> (String, String) {
        let fund = self.funding_at(100_000, 0);
        self.n += 1;
        let out = self.p(&format!("out{}", self.n));
        let mut a: Vec<&str> = args.to_vec();
        a.extend(["--funder", funder, "--funding", &fund, "--out-dir", &out]);
        let stdout = self.ok(&a);
        assert!(stdout.contains("not submitted"), "{stdout}");
        (format!("{out}/dry-run"), stdout)
    }
    fn objs(&self, dir: &str, kind: &str, daa: u64) -> Vec<String> {
        let want = format!("-{}.json", kind.replace(' ', "-"));
        let mut all: Vec<PathBuf> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).filter(|p| p.to_string_lossy().ends_with(&want) && !p.file_name().unwrap().to_string_lossy().contains(&format!("-disputed{want}"))).collect();
        all.sort();
        for f in &all {
            let mut v: Value = serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap();
            v["daa"] = json!(daa);
            std::fs::write(f, serde_json::to_string_pretty(&v).unwrap()).unwrap();
        }
        all.iter().map(|f| f.display().to_string()).collect()
    }
    fn obj(&self, dir: &str, kind: &str, daa: u64) -> String {
        // (Of a source compiled into several scripts, a copy of each part there: `--script FILE,FILE`, docs/DESIGN-SPLIT.md.)
        if let Some(n) = kind.strip_prefix("script-").filter(|n| kpf_protocol::split::is_source(n)) {
            let there = |p: &str| std::fs::read_dir(dir).unwrap().any(|e| e.unwrap().path().to_string_lossy().ends_with(&format!("-script-{p}.json")));
            return kpf_protocol::split::PARTS.iter().filter(|p| p.source == n && there(p.name)).map(|p| self.obj(dir, &format!("script-{}", p.name), daa)).collect::<Vec<_>>().join(",");
        }
        self.objs(dir, kind, daa).first().unwrap_or_else(|| panic!("no {kind} in {dir}")).clone()
    }
}

const FEED: &str = "kpf feed definition v1\nquantity: example underlying\nunit: KAS per whole unit\nsources: median of three named public sources\ntime: the price at the DAA score t0, mapped to the accepting block's timestamp\nsessions: always open\n";
