//! Live run 56's findings in the loop's duties of the hold and of the committee family (docs/LIVE-56.md, "What the run
//! found"; docs/DESIGN-STAKE-CAP.md, "As built, after live run 56", decisions 236 to 245). The loop runs on a node of a
//! chain run in this process (`node::set_test_wire`, as `live45_loop_cli.rs` runs one: no socket is opened, no node is
//! used), or over its folder alone; every transaction of the world is a command's dry run, and the node's outputs are
//! what those transactions leave standing. The node does not run scripts.
//!
//! - `the_loop_reads_its_own_freeze_and_voids_it` (decision 236, finding 1): A's loop freezes B's lie that stood again;
//!   the freeze lands; beside the record of an emptied member in its folder, the loop voids it. Before: the frozen
//!   statement's file never got its landing and the loop passed it over every round.
//! - `the_loop_thaws_its_own_freeze_after_w_max` (decision 236): the same freeze, no record; thirty days later the loop
//!   thaws it.
//! - `the_settle_binds_a_deep_landing_and_replaces_a_stuck_one` (decisions 237 and 238, finding 2): the decided charge
//!   listed one DAA late; the loop settles it only once its landing is a minute deep. Listed late still past that (a
//!   reorganization deeper than the depth), the settle the node took is never put in a block; once the landing is
//!   listed where it is, the loop's settle is refused as a double spend of its own, and a minute after that one was
//!   sent it is sent as its replacement and lands. Before: the settle at once, of the landing one DAA late, never
//!   replaced.
//! - `a_charge_nobody_contested_is_settled_lapsed` (decision 245, finding 5): the loop's own charge, uncontested past its
//!   window, settled (its bond burned, the member's hold ended). Before: it held the member for good.
//! - `the_loops_sends_go_to_its_folder` (decision 241, finding 6): the loop given no `--out-dir` contests its charge,
//!   and the contest's files are in its folder, not in `kpf-out` where it runs.
//! - `the_feed_is_read_back_to_the_time_judged` (decision 242, finding 7): a lie's reading behind 300 newer lines of the
//!   log is read, and the lie frozen.
//! - `market_risk_says_the_judges_age_and_the_records_that_stand` (decision 243, finding 8).

#![allow(dead_code)]

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashSet, VecDeque};
use std::path::PathBuf;
use std::process::Command;
use std::rc::Rc;
use std::time::Duration;

use kaspa_consensus_core::tx::{Transaction, TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_cli::files::ObjFile;
use kpf_cli::node::{load_reset, set_test_heard_fresh, set_test_wire, Wire};
use kpf_protocol::bilateral::BilateralObj;
use kpf_protocol::error::{from_hex, to_hex};
use kpf_protocol::hold::{Struck, W_MAX};
use kpf_protocol::network::{p2sh_address, spk_address, Network};
use serde_json::{json, Value};

const KAS: u64 = 100_000_000;

// ------------------------------------------------------------------------------------------- the node

/// The node: its DAA score, to `end` (a loop that listens stops there); its chain (`Mini`); every request sent, and the
/// score at each; `jump`: at the first score, the score moves to the second (thirty days of nothing, said at once).
#[derive(Default)]
struct Shared {
    daa: u64,
    end: u64,
    jump: Option<(u64, u64)>,
    sent: Vec<Value>,
    sent_at: Vec<u64>,
    mini: Option<Mini>,
}

/// A node of a chain, as `live45_loop_cli.rs`'s: its chain blocks, each with the DAA score it landed at and the
/// transactions it accepted; the outputs of a table before them (`base`); a transaction sent waits, and is taken in a
/// block at the next score, but one held `stuck` (a transaction bound to a landing that moved, which no block takes). One
/// that spends what a waiting one spends is refused as the node refuses it ("already spent by transaction ... in the
/// memory pool"), unless sent as its replacement (`submitTransactionReplacement`); one that spends what the chain spent,
/// as an orphan. `moves`: at a score, the landing listed of an output of `base` moves (a reorganization of the tip);
/// `stick`: the first transaction sent before a score that spends an output is held stuck.
struct Mini {
    chain: Vec<(String, u64, Vec<Transaction>)>,
    waiting: Vec<Transaction>,
    base: BTreeMap<String, Vec<Value>>,
    made: usize,
    stuck: HashSet<TransactionId>,
    moves: Vec<(u64, TransactionOutpoint, u64)>,
    stick: Option<(u64, TransactionOutpoint)>,
}

impl Mini {
    fn new(first: &str, daa: u64, base: BTreeMap<String, Vec<Value>>) -> Mini {
        Mini { chain: vec![(first.to_string(), daa, vec![])], waiting: vec![], base, made: 0, stuck: HashSet::new(), moves: vec![], stick: None }
    }

    fn ins(t: &Transaction) -> BTreeSet<(String, u32)> {
        t.inputs.iter().map(|i| (i.previous_outpoint.transaction_id.to_string(), i.previous_outpoint.index)).collect()
    }

    fn in_chain(&self, t: &Transaction) -> Option<String> {
        let ins = Mini::ins(t);
        self.chain.iter().flat_map(|(_, _, b)| b.iter()).find(|x| x.id() != t.id() && x.inputs.iter().any(|i| ins.contains(&(i.previous_outpoint.transaction_id.to_string(), i.previous_outpoint.index)))).map(|x| x.id().to_string())
    }

    fn waiting_on(&self, t: &Transaction) -> Vec<TransactionId> {
        let ins = Mini::ins(t);
        self.waiting.iter().filter(|x| x.id() != t.id() && x.inputs.iter().any(|i| ins.contains(&(i.previous_outpoint.transaction_id.to_string(), i.previous_outpoint.index)))).map(|x| x.id()).collect()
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

    /// The score moved to `daa`: the landings that move then moved; what waits (but what is stuck) taken in a block.
    fn tick(&mut self, daa: u64) -> BTreeSet<String> {
        let before = self.outputs();
        for (at, op, to) in self.moves.clone() {
            if at == daa {
                for es in self.base.values_mut() {
                    for e in es.iter_mut().filter(|e| e["outpoint"]["transactionId"].as_str() == Some(&op.transaction_id.to_string()) && e["outpoint"]["index"].as_u64() == Some(op.index as u64)) {
                        e["utxoEntry"]["blockDaaScore"] = json!(to);
                    }
                }
            }
        }
        let (take, keep): (Vec<Transaction>, Vec<Transaction>) = std::mem::take(&mut self.waiting).into_iter().partition(|t| !self.stuck.contains(&t.id()));
        self.waiting = keep;
        if !take.is_empty() {
            self.made += 1;
            self.chain.push((format!("k{}", self.made), daa, take));
        }
        let after = self.outputs();
        before.keys().chain(after.keys()).filter(|a| before.get(*a) != after.get(*a)).cloned().collect()
    }

    fn submit(&mut self, t: Transaction, daa: u64, replace: bool) -> Result<Value, String> {
        let id = t.id().to_string();
        if let Some(by) = self.in_chain(&t) {
            return Err(format!("node rejected the request: transaction {id} is an orphan where orphan is disallowed (its input was spent by {by})"));
        }
        let on = self.waiting_on(&t);
        match (on.first(), replace) {
            (Some(by), false) => return Err(format!("node rejected the request: Rejected transaction {id}: output of it already spent by transaction {by} in the memory pool")),
            (None, true) => return Err(format!("node rejected the request: Rejected transaction {id}: a replacement replaces no transaction")),
            (Some(_), true) => {
                self.waiting.retain(|x| !on.contains(&x.id()));
                self.stuck.retain(|x| !on.contains(x));
            }
            (None, false) => {}
        }
        // (Every input stands, or is an output of a transaction that waits.)
        let outs = self.outputs();
        let standing: BTreeSet<(String, u64)> = outs.values().flatten().map(|e| (e["outpoint"]["transactionId"].as_str().unwrap().to_string(), e["outpoint"]["index"].as_u64().unwrap())).collect();
        for i in &t.inputs {
            let o = (i.previous_outpoint.transaction_id.to_string(), i.previous_outpoint.index as u64);
            if !standing.contains(&o) && !self.waiting.iter().any(|w| w.id() == i.previous_outpoint.transaction_id && (i.previous_outpoint.index as usize) < w.outputs.len()) {
                return Err(format!("node rejected the request: transaction {id} is an orphan where orphan is disallowed (its input {}:{} is not there)", o.0, o.1));
            }
        }
        if let Some((before, op)) = self.stick {
            if daa < before && t.inputs.iter().any(|i| i.previous_outpoint == op) {
                self.stuck.insert(t.id());
                self.stick = None;
            }
        }
        if !self.waiting.iter().any(|w| w.id() == t.id()) {
            self.waiting.push(t);
        }
        Ok(json!({"transactionId": id}))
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
                let txs: Vec<(u64, &Transaction)> = m.chain.iter().flat_map(|(_, d, b)| b.iter().map(move |t| (*d, t))).collect();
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
            "submitTransaction" => m.submit(kpf_protocol::tx::tx_from_rpc_json(&p["transaction"]).unwrap(), d, false),
            "submitTransactionReplacement" => m.submit(kpf_protocol::tx::tx_from_rpc_json(&p["transaction"]).unwrap(), d, true),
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
        if let Some((at, to)) = st.jump {
            if st.daa == at {
                st.daa = to;
            }
        }
        let d = st.daa;
        for a in st.mini.as_mut().unwrap().tick(d) {
            self.incoming.push_back(json!({"method": "utxosChangedNotification", "params": {"UtxosChanged": {"added": [], "removed": [{"address": a, "outpoint": {"transactionId": "00", "index": 0}, "utxoEntry": {"amount": 1}}]}}}).to_string());
        }
        Ok(Some(json!({"method": "virtualDaaScoreChangedNotification", "params": {"VirtualDaaScoreChanged": {"virtualDaaScore": d}}}).to_string()))
    }
}

/// A command run in this process against the node of `st` (`args` after the command's name).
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

/// The transactions sent by `method`, each with the score it was sent at (refused ones among them).
fn sent_by(st: &Rc<RefCell<Shared>>, method: &str) -> Vec<(u64, Transaction)> {
    let s = st.borrow();
    s.sent.iter().zip(&s.sent_at).filter(|(v, _)| v["method"] == method).map(|(v, d)| (*d, kpf_protocol::tx::tx_from_rpc_json(&v["params"]["transaction"]).unwrap())).collect()
}

/// Whether a chain block of the node holds `t`.
fn landed(st: &Rc<RefCell<Shared>>, t: &Transaction) -> bool {
    st.borrow().mini.as_ref().unwrap().chain.iter().any(|(_, _, b)| b.iter().any(|x| x.id() == t.id()))
}

fn spends(t: &Transaction, op: &TransactionOutpoint) -> bool {
    t.inputs.iter().any(|i| i.previous_outpoint == *op)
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

/// The object of a file added to what stands, landed at `daa`.
fn add(base: &mut BTreeMap<String, Vec<Value>>, f: &ObjFile, daa: u64) {
    let at = p2sh_address(&f.redeem, Network::Testnet10);
    let spk = kpf_protocol::tx::p2sh_spk(&f.redeem);
    let e = json!({"address": at, "outpoint": {"transactionId": f.op.transaction_id.to_string(), "index": f.op.index}, "utxoEntry": {"amount": f.amount, "blockDaaScore": daa, "covenantId": f.covenant_id.to_string(), "scriptPublicKey": kpf_protocol::tx::spk_hex(&spk)}});
    base.entry(at).or_default().push(e);
}

/// The landing listed of the output `op` in `base` set to `daa`.
fn listed_at(base: &mut BTreeMap<String, Vec<Value>>, op: &TransactionOutpoint, daa: u64) {
    for es in base.values_mut() {
        for e in es.iter_mut().filter(|e| e["outpoint"]["transactionId"].as_str() == Some(&op.transaction_id.to_string()) && e["outpoint"]["index"].as_u64() == Some(op.index as u64)) {
            e["utxoEntry"]["blockDaaScore"] = json!(daa);
        }
    }
}

// ------------------------------------------------------------------------------------------- the worlds

fn read(f: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap()
}

/// The transaction of a command's dry run in `dir` (its one transaction's file).
fn tx_in(dir: &str) -> Transaction {
    let f = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).find(|p| p.to_string_lossy().ends_with("-tx.json")).expect("a transaction's file");
    tx_at(&f.display().to_string())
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

/// A folder of the loop holding copies of `files`, each under its own name.
fn folder(h: &H, name: &str, files: &[&str]) -> String {
    let d = h.p(name);
    std::fs::create_dir_all(&d).unwrap();
    for f in files {
        std::fs::copy(f, format!("{d}/{}", std::path::Path::new(f).file_name().unwrap().to_string_lossy())).unwrap();
    }
    d
}

/// The file `like` with the object `o` in place of its own (its script, its state).
fn write_obj(like: &Value, o: &BilateralObj, path: &str) {
    let mut v = like.clone();
    let lib: [u8; 32] = from_hex(v["library"].as_str().unwrap()).unwrap().try_into().unwrap();
    v["bilateral"] = json!(to_hex(&o.encode()));
    v["redeem"] = json!(to_hex(&kpf_protocol::thin_artifacts::kit().object(&lib, &o.hash())));
    v["state"] = json!(format!("{o:?}"));
    std::fs::write(path, serde_json::to_string_pretty(&v).unwrap()).unwrap();
}

/// The hold's world (`bilateral5_cli.rs`'s, every transaction kept): A long and B short of 10 units at 10 KAS, margins
/// 20 and 20 (P183); B's close at 11 where the feed says 10, of the time 31,000, disputed and answered RIGHT: the
/// statement stands again (`again`, landed at 31,100).
struct Hold {
    h: H,
    funder: String,
    a: String,
    b: String,
    lib: Lib,
    market: String,
    again: String,
    cid: [u8; 32],
    mid: [u8; 32],
    base: Vec<(Transaction, u64)>,
}

fn hold_world(tag: &str) -> Hold {
    let mut h = H::new(tag);
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let genesis = h.p("committee.json");
    h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &genesis]);
    let feed = h.p("feed.txt");
    std::fs::write(&feed, FEED).unwrap();
    let market = h.p("market.json");
    h.ok(&["market", "create", "--committee", &genesis, "--feed", &feed, "--out", &market]);
    let lib = h.lib(&funder, 4, &["--no-copies"]);
    let place = h.obj(&lib.dir, "script-KpfOrderPlace", 30_050);
    let (d1, _) = h.build(&a, &["order", "place", "--lib-unchecked", "--direction", "long", "--market", &market, "--units", "10", "--price", "10", "--margin", "20", "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &place]);
    let lo = h.obj(&d1, "bilateral-order", 30_100);
    let place = h.obj(&d1, "script-KpfOrderPlace", 30_100);
    let (d2, _) = h.build(&b, &["order", "place", "--lib-unchecked", "--direction", "short", "--market", &market, "--units", "10", "--price", "10", "--margin", "20", "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &place]);
    let so = h.obj(&d2, "bilateral-order", 30_110);
    let mat = h.obj(&lib.dir, "script-KpfOrderMatch", 30_050);
    let (d3, _) = h.build(&funder, &["order", "match", "--long", &lo, "--short", &so, "--script", &mat, "--daa", "30500"]);
    let x = h.obj(&d3, "bilateral-position", 30_600);
    let state = h.obj(&lib.dir, "script-KpfBiState", 30_050);
    let (d4, _) = h.build_at(&b, 31_000, &["position", "close", "--position", &x, "--side", "b", "--t0", "31000", "--price", "11", "--force", "--script", &state]);
    let lie = h.obj(&d4, "bilateral-statement", 31_010);
    let v = read(&lie);
    let BilateralObj::Statement { on, st, said } = BilateralObj::decode(&from_hex(v["bilateral"].as_str().unwrap()).unwrap()).unwrap() else { panic!("a statement") };
    let again = h.p("again-bilateral-statement.json");
    let mut va = v.clone();
    va["daa"] = json!(31_100);
    write_obj(&va, &BilateralObj::Statement { on, st: st.marked(2), said }, &again);
    let cid: [u8; 32] = from_hex(read(&genesis)["committeeId"].as_str().unwrap()).unwrap().try_into().unwrap();
    let mid: [u8; 32] = from_hex(read(&market)["id"].as_str().unwrap()).unwrap().try_into().unwrap();
    let base = vec![(tx_at(&lib.genesis), 30_050), (tx_at(&lib.registry), 30_050), (tx_in(&d1), 30_100), (tx_in(&d2), 30_110), (tx_in(&d3), 30_600)];
    Hold { h, funder, a, b, lib, market, again, cid, mid, base }
}

/// A record of an emptied member of the committee of `w`, of its market and a window holding 31,000, as `charge settle`
/// writes its file, landed at 35,000: written into `dir`.
fn record_in(w: &Hold, dir: &str, name: &str) -> ObjFile {
    let r = Struck { committee: w.cid, market: w.mid, first: 30_000, end: 40_000 };
    let f = ObjFile { op: TransactionOutpoint { transaction_id: TransactionId::from_bytes([0x5e; 32]), index: 2 }, amount: KAS, daa: Some(35_000), covenant_id: Hash::from_bytes(w.cid), redeem: r.script() };
    std::fs::write(format!("{dir}/{name}"), serde_json::to_string_pretty(&f.to_json(Network::Testnet10)).unwrap()).unwrap();
    f
}

/// The arguments of the loop of `keys` over `dir`, on the test's node, sending; the funder's coins are the node's
/// (`coin`).
fn loop_args(dir: &str, keys: &str, funder: &str, more: &[&str]) -> Vec<String> {
    let mut v: Vec<String> = ["executor", "run", "--dir", dir, "--keys", keys, "--node", "ws://fake:1", "--funder", funder, "--out-dir", dir, "--submit"].iter().map(|s| s.to_string()).collect();
    v.extend(more.iter().map(|s| s.to_string()));
    v
}

/// A coin of 1,000 KAS of the key `key` (a key file) added to what stands, landed at 30,000.
fn coin(base: &mut BTreeMap<String, Vec<Value>>, key: &str, n: u8) {
    let k = kpf_cli::keys::party(key, Network::Testnet10).unwrap();
    let spk = kpf_protocol::tx::p2pk_spk(&k);
    let at = spk_address(&spk, Network::Testnet10).unwrap();
    let e = json!({"address": at, "outpoint": {"transactionId": to_hex(&[n; 32]), "index": 0}, "utxoEntry": {"amount": 1_000 * KAS, "blockDaaScore": 30_000, "scriptPublicKey": kpf_protocol::tx::spk_hex(&spk)}});
    base.entry(at).or_default().push(e);
}

/// The committee whose slash writes the record of an emptied member (`committee create --struck`), its charges of 5 KAS
/// waiting 300 DAA, judged by stakes of 20 KAS aged 200 DAA in rounds of 100; four members of 10 KAS; a judge stake of
/// 20 KAS of the funder's (30,000), as the run's was its victim's loop's funder's; member 1's signed price of 20 KAS for the time 30,500 (the feed 10) charged by the funder (landed at
/// 30,600); with `contested`, contested with the judge stake on NO (30,650) and decided refuted (30,760).
struct Charged {
    h: H,
    funder: String,
    judge: String,
    genesis: String,
    market: String,
    /// The committee as the charge left it (held for it).
    held: String,
    /// The judge stake, free.
    stake: String,
    /// The charge: pending, or decided refuted with `contested`.
    charge: String,
    cid: [u8; 32],
    mid: [u8; 32],
    epoch: i64,
    base: Vec<(Transaction, u64)>,
}

fn charged(tag: &str, contested: bool) -> Charged {
    let mut h = H::new(tag);
    let (funder, judge) = (h.key("funder"), h.key("judge"));
    let members: Vec<String> = (0..4).map(|i| h.key(&format!("member{i}"))).collect();
    let genesis = h.p("committee.json");
    let (d, _) = h.build(&funder, &["committee", "create", "--struck", "--daa", "30000", "--out", &genesis, "--charge-bond", "5", "--charge-daa", "300", "--judge-age-daa", "200", "--judge-unbond-daa", "200", "--judge-round-daa", "100", "--judge-min-stake", "20", "--min-member-stake", "10", "--min-total", "30"]);
    let mut base = vec![(tx_in(&d), 30_000)];
    let mut committee = h.obj(&d, "committee", 30_000);
    for (i, m) in members.iter().enumerate() {
        let (d, _) = h.build(&funder, &["member", "join", "--committee", &committee, "--genesis", &genesis, "--member", &i.to_string(), "--amount", "10", "--owner", m]);
        base.push((tx_in(&d), 30_100 + i as u64));
        committee = h.obj(&d, "committee", 30_100 + i as u64);
    }
    let feed = h.p("feed.txt");
    std::fs::write(&feed, FEED).unwrap();
    let market = h.p("market.json");
    h.ok(&["market", "create", "--committee", &genesis, "--feed", &feed, "--out", &market]);
    let (d, _) = h.build(&funder, &["charge", "stake", "--committee", &genesis, "--value", "20", "--owner", &funder]);
    base.push((tx_in(&d), 30_000));
    let stake = h.obj(&d, "judge stake", 30_000);
    let sp = h.p("false.json");
    h.ok(&["price", "sign", "--market", &market, "--t0", "30500", "--price", "20", "--key", &members[1], "--out", &sp]);
    let (d, _) = h.build(&funder, &["charge", "create", "--committee", &committee, "--signed-price", &sp]);
    base.push((tx_in(&d), 30_600));
    let (held, mut charge) = (h.obj(&d, "committee", 30_600), h.obj(&d, "charge", 30_600));
    if contested {
        let (d, out) = h.build(&funder, &["charge", "contest", "--charge", &charge, "--stake", &stake, "--key", &funder, "--daa", "30640"]);
        assert!(out.contains("contested: 20 KAS on NO"), "{out}");
        base.push((tx_in(&d), 30_650));
        let (contested, dispute) = (h.obj(&d, "charge", 30_650), h.obj(&d, "out2-judge-stake", 30_650));
        let (d, out) = h.build(&funder, &["charge", "decide", "--charge", &contested, "--dispute", &dispute]);
        assert!(out.contains("the signed price is refuted"), "{out}");
        base.push((tx_in(&d), 30_760));
        charge = h.obj(&d, "charge", 30_760);
    }
    let g = read(&genesis);
    let cid: [u8; 32] = from_hex(g["committeeId"].as_str().unwrap()).unwrap().try_into().unwrap();
    let mid: [u8; 32] = from_hex(read(&market)["id"].as_str().unwrap()).unwrap().try_into().unwrap();
    let epoch = g["params"]["epochDaa"].as_i64().unwrap();
    Charged { h, funder, judge, genesis, market, held, stake, charge, cid, mid, epoch, base }
}

/// The script of the record a slash of `w`'s charged member writes: its window from the charged price's time to the end
/// of the epoch tables of the committee's last roll (decision 261 of docs/DESIGN-STAKE-CAP.md), whatever the decided
/// charge's landing.
fn record_spk(w: &Charged) -> kaspa_consensus_core::tx::ScriptPublicKey {
    let from = match kpf_protocol::oracle_build::OObj::decode(&ObjFile::load(&w.held).unwrap().redeem).unwrap() {
        kpf_protocol::oracle_build::OObj::C(kpf_protocol::committee_build::CObj::Committee(c)) => c.from,
        o => panic!("{} is a {}", w.held, o.kind()),
    };
    kpf_protocol::tx::p2sh_spk(&Struck { committee: w.cid, market: w.mid, first: 30_500, end: from + w.epoch - 1 }.script())
}

// ------------------------------------------------------------------------------------------- the tests

/// Decision 236 (live run 56, finding 1). A's loop (jobs freeze, void and thaw) over a folder holding B's lie that stood
/// again and a record of an emptied member of the committee and the market, whose window holds the lie's time, at the
/// node. The loop freezes the lie (sent at once, landed at the next score); its frozen statement's file, written at the
/// send, gets its landing from the node, the statement goes to `spent/`, and the loop voids the frozen statement beside
/// the record. Before: the file got no landing (the frozen statement was not among the objects the loop watches, and the
/// hold's script among those it walks), the statement's spender "was not found" every round, and nothing was voided.
#[test]
fn the_loop_reads_its_own_freeze_and_voids_it() {
    let w = hold_world("live56-void");
    let dir = folder(&w.h, "wa", &[&w.again]);
    let rec = record_in(&w, &dir, "rec-struck-record.json");
    let fm = format!("{}={}", w.market, log(&w.h, "m.jsonl", &[(31_000, "10"), (31_100, "10")]));
    let mut base = standing(&w.base);
    let again = ObjFile::load(&w.again).unwrap();
    add(&mut base, &again, 31_100);
    add(&mut base, &rec, 35_000);
    coin(&mut base, &w.funder, 0xf0);
    let st = Rc::new(RefCell::new(Shared { daa: 31_150, end: 31_400, mini: Some(Mini::new("c0", 31_150, base)), ..Default::default() }));
    let (a, f) = (w.a.clone(), w.funder.clone());
    run_args(loop_args(&dir, &a, &f, &["--listen", "--jobs", "freeze,void,thaw", "--feed-log", &fm]), st.clone());
    let subs = sent_by(&st, "submitTransaction");
    let (_, freeze) = subs.iter().find(|(_, t)| spends(t, &again.op)).cloned().expect("the freeze sent");
    assert!(landed(&st, &freeze), "the freeze landed");
    let frozen = TransactionOutpoint { transaction_id: freeze.id(), index: 0 };
    let void = subs.iter().find(|(_, t)| spends(t, &frozen)).map(|(_, t)| t.clone());
    assert!(void.as_ref().is_some_and(|v| spends(v, &rec.op)), "THE CORRECTION: the frozen statement voided beside the folder's record");
    assert!(landed(&st, void.as_ref().unwrap()), "the void landed");
    assert!(std::path::Path::new(&format!("{dir}/spent/{}", std::path::Path::new(&w.again).file_name().unwrap().to_string_lossy())).is_file(), "the statement the freeze spent moved to spent/");
    drop(w.h);
}

/// Decision 236, the thaw. The same freeze with no record in the folder: once the loop has read the freeze's landing,
/// the chain passes thirty days at once; the loop thaws the frozen statement at `W_MAX` after its freeze. Before: the
/// frozen statement's file had no landing, and the loop thawed nothing.
#[test]
fn the_loop_thaws_its_own_freeze_after_w_max() {
    let w = hold_world("live56-thaw");
    let dir = folder(&w.h, "wa", &[&w.again]);
    let fm = format!("{}={}", w.market, log(&w.h, "m.jsonl", &[(31_000, "10"), (31_100, "10")]));
    let mut base = standing(&w.base);
    let again = ObjFile::load(&w.again).unwrap();
    add(&mut base, &again, 31_100);
    coin(&mut base, &w.funder, 0xf0);
    let later = 31_300 + W_MAX as u64;
    let st = Rc::new(RefCell::new(Shared { daa: 31_150, end: later + 100, jump: Some((31_300, later)), mini: Some(Mini::new("c0", 31_150, base)), ..Default::default() }));
    let (a, f) = (w.a.clone(), w.funder.clone());
    run_args(loop_args(&dir, &a, &f, &["--listen", "--jobs", "freeze,thaw", "--feed-log", &fm]), st.clone());
    let subs = sent_by(&st, "submitTransaction");
    let (_, freeze) = subs.iter().find(|(_, t)| spends(t, &again.op)).cloned().expect("the freeze sent");
    let frozen = TransactionOutpoint { transaction_id: freeze.id(), index: 0 };
    let thaw = subs.iter().find(|(_, t)| spends(t, &frozen));
    assert!(thaw.is_some_and(|(at, _)| *at >= later), "THE CORRECTION: the frozen statement thawed thirty days after its freeze: {:?}", thaw.map(|(at, _)| at));
    drop(w.h);
}

/// Decisions 237 and 238 (live run 56, finding 2). The loop (job decide) over a folder holding its decided charge,
/// refuted; the node lists the charge's landing one DAA late (30,761 for 30,760) until 31,400.
///
/// 1. The loop settles it only once its landing is `LANDED_DEPTH` (600 DAA) deep: at 31,361, of 30,761. Before: at once.
/// 2. That settle, of the landing listed then, is taken by the node and never put in a block (its landing moved: a
///    reorganization deeper than the depth). From 31,400 the landing is listed at 30,760; the loop's settle of it is
///    refused as a double spend of the waiting one, its own; a minute after that one was sent, it is sent as its
///    replacement (`submitTransactionReplacement`), at more than twice its rate, and lands (its record's window the
///    committee's since decision 261, the same in both). Before: refused every round, never replaced (the run replaced
///    it by hand).
#[test]
fn the_settle_binds_a_deep_landing_and_replaces_a_stuck_one() {
    let w = charged("live56-settle", true);
    let dir = folder(&w.h, "wa", &[&w.charge]);
    let op = ObjFile::load(&w.charge).unwrap().op;
    let mut base = standing(&w.base);
    listed_at(&mut base, &op, 30_761);
    coin(&mut base, &w.funder, 0xf0);
    let mut mini = Mini::new("c0", 30_770, base);
    mini.moves.push((31_400, op, 30_760));
    mini.stick = Some((31_400, op));
    let st = Rc::new(RefCell::new(Shared { daa: 30_770, end: 32_300, mini: Some(mini), ..Default::default() }));
    let (f, held) = (w.funder.clone(), w.held.clone());
    run_args(loop_args(&dir, &f, &f, &["--listen", "--jobs", "decide", "--committee", &held]), st.clone());
    let first = sent_by(&st, "submitTransaction").into_iter().find(|(_, t)| spends(t, &op));
    let (at, s1) = first.expect("the settle sent");
    assert!(at >= 30_761 + 600, "THE CORRECTION: the settle waits until the charge's landing is a minute deep: sent at {at}");
    assert_eq!(s1.outputs[3].script_public_key, record_spk(&w), "the record: its window is the committee's, not the landing's (decision 261)");
    let replaced: Vec<(u64, Transaction)> = sent_by(&st, "submitTransactionReplacement").into_iter().filter(|(_, t)| spends(t, &op)).collect();
    let (rat, s2) = replaced.first().cloned().expect("THE CORRECTION: the stuck settle replaced");
    assert!(rat >= at + 600, "replaced a minute after the stuck one was sent: {rat}");
    assert_eq!(s2.outputs[3].script_public_key, record_spk(&w), "the same record");
    assert!(landed(&st, &s2) && !landed(&st, &s1), "the replacement landed, the stuck one never");
    drop(w.h);
}

/// Decision 245 (live run 56, finding 5). The loop's own charge, which nobody contested (one judge stake for three
/// charges, in the run), lapses 300 DAA after it landed; the loop settles it, lapsed, once that landing is a minute deep:
/// its bond burned, the member's hold for it ended. Before: the loop left it, and it held the member for good.
#[test]
fn a_charge_nobody_contested_is_settled_lapsed() {
    let w = charged("live56-lapse", false);
    let dir = folder(&w.h, "wa", &[&w.charge]);
    let op = ObjFile::load(&w.charge).unwrap().op;
    let mut base = standing(&w.base);
    coin(&mut base, &w.funder, 0xf0);
    let st = Rc::new(RefCell::new(Shared { daa: 30_620, end: 31_400, mini: Some(Mini::new("c0", 30_620, base)), ..Default::default() }));
    let (f, held) = (w.funder.clone(), w.held.clone());
    run_args(loop_args(&dir, &f, &f, &["--listen", "--jobs", "decide", "--committee", &held]), st.clone());
    let settle = sent_by(&st, "submitTransaction").into_iter().find(|(_, t)| spends(t, &op));
    assert!(settle.as_ref().is_some_and(|(at, _)| *at >= 30_600 + 600), "THE CORRECTION: the lapsed charge settled: {:?}", settle.as_ref().map(|(at, _)| at));
    let (_, t) = settle.unwrap();
    let burn = kpf_protocol::tx::p2sh_spk(&[0x6a]);
    assert!(t.outputs.iter().any(|o| o.script_public_key == burn && o.value == 6 * KAS), "its bond of 5 KAS and its seal's coin burned");
    assert!(landed(&st, &t), "landed");
    drop(w.h);
}

/// Decision 241 (live run 56, finding 6). The loop given no `--out-dir`, as the runbook gives it, contests its pending
/// charge with the judge stake of `--judge-stake` (over its folder alone, a dry run): the contest's files are under its
/// folder (`DIR/dry-run`), where its jobs read, and nothing is written into `kpf-out` where it runs. Before: they went to
/// `kpf-out`, and the charge was neither contested, decided nor settled by the loop.
#[test]
fn the_loops_sends_go_to_its_folder() {
    let mut w = charged("live56-outdir", false);
    let dir = folder(&w.h, "wa", &[&w.charge]);
    let coins = w.h.funding_at(1_000, 30_000);
    let (f, stake) = (w.funder.clone(), w.stake.clone());
    let o = Command::new(env!("CARGO_BIN_EXE_kpf")).current_dir(&w.h.dir).args(["executor", "run", "--dir", &dir, "--keys", &f, "--jobs", "charge", "--judge-stake", &stake, "--funder", &f, "--funding", &coins, "--daa", "30650", "--rounds", "1"]).output().expect("run kpf");
    let out = String::from_utf8_lossy(&o.stdout).into_owned();
    assert!(o.status.success() && out.contains("contest: ") && out.contains("== charge contest (the loop's job charge)"), "{out}{}", String::from_utf8_lossy(&o.stderr));
    let made: Vec<String> = std::fs::read_dir(format!("{dir}/dry-run")).map(|rd| rd.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
    assert!(made.iter().any(|n| n.ends_with("-charge.json")), "THE CORRECTION: the contested charge's file in the loop's folder: {made:?}");
    assert!(!w.h.dir.join("kpf-out").exists(), "nothing in kpf-out where the loop runs");
    drop(w.h);
}

/// Decision 242 (live run 56, finding 7). A's loop over its folder alone at 31,150, B's lie that stood again in it; the
/// feed's log holds the reading of the lie's time and, after it, 300 lines of later readings (the feed writes several a
/// grid time). The loop reads the log back to the lie's time, judges it WRONG and freezes it. Before: it read the log's
/// newest 200 lines alone, found no reading of the time, and froze nothing (the run: "no reading at the grid time" thirty
/// minutes after the lie, line 424 of 772).
#[test]
fn the_feed_is_read_back_to_the_time_judged() {
    let mut w = hold_world("live56-feed");
    let dir = folder(&w.h, "wa", &[&w.again]);
    let mut lines: Vec<(i64, &str)> = vec![(31_000, "10"), (31_100, "10")];
    lines.extend((0..300).map(|k| (31_101 + (k % 49) as i64, "10")));
    let fm = format!("{}={}", w.market, log(&w.h, "m.jsonl", &lines));
    let coins = w.h.funding_at(1_000, 31_000);
    let (a, f) = (w.a.clone(), w.funder.clone());
    let out = w.h.ok(&["executor", "run", "--dir", &dir, "--keys", &a, "--jobs", "freeze", "--feed-log", &fm, "--scripts", &w.lib.dir.clone(), "--daa", "31150", "--rounds", "1", "--funder", &f, "--funding", &coins, "--out-dir", &dir]);
    assert!(out.contains("LIE SEEN") && out.contains("freeze: ") && out.contains("== statement freeze"), "THE CORRECTION: {out}");
    drop(w.h);
}

/// Decision 243 (live run 56, finding 8). `market risk` of the committee whose judge counts stakes aged 200 DAA says that
/// age, not "a week"; of the folder's two records it lists the one whose file says its landing and passes over the one
/// that says none (over the folder alone; with a node, the records the node lists). Before: "aged a week", and every
/// record file listed.
#[test]
fn market_risk_says_the_judges_age_and_the_records_that_stand() {
    let w = charged("live56-risk", false);
    let dir = folder(&w.h, "wr", &[]);
    for (name, daa, end) in [("a-struck-record.json", Some(35_000), 40_000), ("b-struck-record.json", None, 41_000)] {
        let r = Struck { committee: w.cid, market: w.mid, first: 30_000, end };
        let f = ObjFile { op: TransactionOutpoint { transaction_id: TransactionId::from_bytes([end as u8; 32]), index: 2 }, amount: KAS, daa, covenant_id: Hash::from_bytes(w.cid), redeem: r.script() };
        std::fs::write(format!("{dir}/{name}"), serde_json::to_string_pretty(&f.to_json(Network::Testnet10)).unwrap()).unwrap();
    }
    let out = w.h.ok(&["market", "risk", "--market", &w.market, "--committee", &w.held, "--dir", &dir, "--daa", "31000"]);
    assert!(out.contains("aged 200 DAA (0.0 days) before the charge") && !out.contains("aged a week"), "THE CORRECTION: {out}");
    assert!(out.contains("DAA 30000 to 40000") && !out.contains("DAA 30000 to 41000") && out.contains("1 record file(s)"), "THE CORRECTION: {out}");
    drop(w.h);
}

// ------------------------------------------------------------------------------------------- the harness (copied)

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
        let txid = format!("{:064x}", 0x756_0000u64 + self.n as u64);
        let path = self.p(&format!("funding-{}.json", self.n));
        std::fs::write(&path, serde_json::to_string(&json!([{ "txid": txid, "index": 0, "amount": kas * KAS, "daa": daa }])).unwrap()).unwrap();
        path
    }
    fn build_at(&mut self, funder: &str, daa: u64, args: &[&str]) -> (String, String) {
        let fund = self.funding_at(100_000, daa);
        self.n += 1;
        let out = self.p(&format!("out{}", self.n));
        let mut a: Vec<&str> = args.to_vec();
        a.extend(["--funder", funder, "--funding", &fund, "--out-dir", &out]);
        let stdout = self.ok(&a);
        assert!(stdout.contains("not submitted"), "{stdout}");
        (format!("{out}/dry-run"), stdout)
    }
    fn build(&mut self, funder: &str, args: &[&str]) -> (String, String) {
        self.build_at(funder, 0, args)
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
