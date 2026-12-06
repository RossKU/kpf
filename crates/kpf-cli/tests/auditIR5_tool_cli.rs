//! Review IR5 at the command line (docs/audit/REVIEW-IR5-rebuild-C-and-tool.md): the tool's corrections of commit
//! `5ab6beb` and rebuild C's tool parts, the watch's loop (`executor run`) as the target. The folders and the chain are
//! built from files as `auditIR3_watch_cli.rs` builds them (dry runs, `--funding FILE`), and the loop is run either a
//! round at a time over a folder (no node) or listening in this process against a node of a script
//! (`node::set_test_wire`): no socket is opened, no node is used. The harness is `auditIR3_watch_cli.rs`'s, copied, with
//! one change to its node of a chain: like a node, it refuses a transaction whose inputs it does not hold (an orphan) or
//! that spends what a waiting transaction spends, and a block takes a waiting transaction only where its inputs still
//! stand (one that lost a race, and every transaction chained on it, leave the node).
//!
//! A test `ir5_<n>_...` builds the attack of finding IR5-n and passes where the attack succeeds; it prints what it
//! measured (`cargo test ... -- --nocapture`).

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashSet, VecDeque};
use std::path::PathBuf;
use std::process::Command;
use std::rc::Rc;
use std::time::Duration;

use kaspa_consensus_core::tx::{Transaction, TransactionOutpoint};
use kpf_cli::files::ObjFile;
use kpf_cli::node::{load_reset, set_test_heard_fresh, set_test_wire, Wire};
use kpf_protocol::network::{p2pk_address, p2sh_address, spk_address, Network};
use serde_json::{json, Value};

const KAS: u64 = 100_000_000;

// ------------------------------------------------------------------------------------------------- the node of a script

#[derive(Default)]
struct Shared {
    daa: u64,
    end: u64,
    outputs: BTreeMap<String, Vec<Value>>,
    sent: Vec<Value>,
    sent_at: Vec<u64>,
    mini: Option<Mini>,
}

/// A node of a chain (as `auditIR3_watch_cli.rs`'s), that holds what a node holds: a transaction sent waits until the
/// next score, and a block then takes it only where every output it spends still stands; it is refused at once where
/// an output it spends is neither standing nor written by a waiting transaction (an orphan), or is spent by a waiting
/// transaction. `sends` are another key's transactions, each taken in a block of its own at its score. `first`: another
/// key's transaction taken in a block before the waiting ones, at the first score at which a waiting transaction spends
/// one of the outpoints named: the first such waiting transaction loses its race (another watcher's transaction through
/// another node, or a replacement), once.
struct Mini {
    chain: Vec<(String, u64, Vec<Transaction>)>,
    waiting: Vec<Transaction>,
    base: BTreeMap<String, Vec<Value>>,
    sends: Vec<(u64, Transaction)>,
    first: Vec<(TransactionOutpoint, Transaction)>,
    /// What the node refused, by transaction id, and why.
    refused: Vec<(String, String)>,
    /// What left the node unlanded, by transaction id.
    dropped: Vec<String>,
    made: usize,
}

fn key_of(o: &TransactionOutpoint) -> (String, u32) {
    (o.transaction_id.to_string(), o.index)
}

impl Mini {
    fn new(first: &str, daa: u64, base: BTreeMap<String, Vec<Value>>) -> Mini {
        Mini { chain: vec![(first.to_string(), daa, vec![])], waiting: vec![], base, sends: vec![], first: vec![], refused: vec![], dropped: vec![], made: 0 }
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
                    set.remove(&key_of(&i.previous_outpoint));
                }
                for (k, o) in t.outputs.iter().enumerate() {
                    let at = spk_address(&o.script_public_key, Network::Testnet10).expect("an address");
                    let mut u = json!({"amount": o.value, "blockDaaScore": daa});
                    if let Some(c) = o.covenant {
                        u["covenantId"] = json!(c.covenant_id.to_string());
                    }
                    u["scriptPublicKey"] = json!(kpf_protocol::tx::spk_hex(&o.script_public_key));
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

    /// The outpoints that stand in the chain.
    fn standing(&self) -> HashSet<(String, u32)> {
        self.outputs().values().flatten().map(|e| (e["outpoint"]["transactionId"].as_str().unwrap().to_string(), e["outpoint"]["index"].as_u64().unwrap() as u32)).collect()
    }

    fn in_chain(&self, id: &str) -> bool {
        self.chain.iter().any(|(_, _, b)| b.iter().any(|x| x.id().to_string() == id))
    }

    /// A submission, as a node takes it.
    fn submit(&mut self, t: Transaction) -> Result<String, String> {
        let id = t.id().to_string();
        if self.waiting.iter().any(|w| w.id() == t.id()) || self.in_chain(&id) {
            return Ok(id);
        }
        let standing = self.standing();
        for i in &t.inputs {
            let k = key_of(&i.previous_outpoint);
            if let Some(w) = self.waiting.iter().find(|w| w.inputs.iter().any(|x| key_of(&x.previous_outpoint) == k)) {
                let why = format!("node rejected the request: output ({}, {}) already spent by transaction {} in the mempool", k.0, k.1, w.id());
                self.refused.push((id, why.clone()));
                return Err(why);
            }
            let by_waiting = self.waiting.iter().any(|w| w.id().to_string() == k.0 && (k.1 as usize) < w.outputs.len());
            if !standing.contains(&k) && !by_waiting {
                let why = format!("node rejected the request: transaction {id} is an orphan where orphan is disallowed");
                self.refused.push((id, why.clone()));
                return Err(why);
            }
        }
        self.waiting.push(t);
        Ok(id)
    }

    fn tick(&mut self, daa: u64) -> BTreeSet<String> {
        let before = self.outputs();
        let mut block: Vec<Transaction> = vec![];
        // (A race lost: the first waiting transaction that spends an outpoint of `first` loses it to the other key's
        // transaction named with that outpoint, taken first; once.)
        let lost = self.waiting.iter().find_map(|w| self.first.iter().find(|(o, _)| w.inputs.iter().any(|i| i.previous_outpoint == *o)).cloned());
        if let Some((_, t)) = lost {
            block.push(t);
            self.first.clear();
        }
        block.extend(self.sends.iter().filter(|(at, _)| *at == daa).map(|(_, t)| t.clone()));
        let mut stand = self.standing();
        for t in &block {
            for i in &t.inputs {
                stand.remove(&key_of(&i.previous_outpoint));
            }
            for k in 0..t.outputs.len() {
                stand.insert((t.id().to_string(), k as u32));
            }
        }
        for t in std::mem::take(&mut self.waiting) {
            if t.inputs.iter().all(|i| stand.contains(&key_of(&i.previous_outpoint))) {
                for i in &t.inputs {
                    stand.remove(&key_of(&i.previous_outpoint));
                }
                for k in 0..t.outputs.len() {
                    stand.insert((t.id().to_string(), k as u32));
                }
                block.push(t);
            } else {
                self.dropped.push(t.id().to_string());
            }
        }
        if !block.is_empty() {
            self.made += 1;
            self.chain.push((format!("k{}", self.made), daa, block));
        }
        let after = self.outputs();
        before.keys().chain(after.keys()).filter(|a| before.get(*a) != after.get(*a)).cloned().collect()
    }

    fn answer(&mut self, start: &str) -> Result<Value, String> {
        let Some(from) = self.chain.iter().position(|(h, _, _)| h == start) else {
            return Err(format!("node rejected the request: cannot find header {start}"));
        };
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
        Some(json!({"block": {"header": {"daaScore": daa, "blueScore": daa}, "verboseData": {"mergeSetBluesHashes": [format!("m-{h}")], "mergeSetRedsHashes": [], "selectedParentHash": "c0"}}}))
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
        if let Some(m) = st.mini.as_mut() {
            let p = &v["params"];
            let got: Option<Result<Value, String>> = match v["method"].as_str().unwrap() {
                "getUtxosByAddresses" => {
                    let outs = m.outputs();
                    let entries: Vec<Value> = p["addresses"].as_array().unwrap().iter().flat_map(|a| outs.get(a.as_str().unwrap()).cloned().unwrap_or_default()).collect();
                    Some(Ok(json!({ "entries": entries })))
                }
                "getBlockDagInfo" => Some(Ok(json!({"network": "testnet-10", "virtualDaaScore": d, "sink": m.chain.last().unwrap().0}))),
                "getSinkBlueScore" => Some(Ok(json!({"blueScore": d}))),
                "getVirtualChainFromBlock" => Some(m.answer(p["startHash"].as_str().unwrap())),
                "getBlock" => Some(m.block(p["hash"].as_str().unwrap()).ok_or_else(|| format!("node rejected the request: block {} not found", p["hash"]))),
                "getMempoolEntry" => {
                    let id = p["transactionId"].as_str().unwrap_or("");
                    Some(if m.waiting.iter().any(|w| w.id().to_string() == id) { Ok(json!({"mempoolEntry": {"fee": 1, "isOrphan": false}})) } else { Err("transaction not found in the mempool".to_string()) })
                }
                "submitTransaction" => {
                    let t = kpf_protocol::tx::tx_from_rpc_json(&p["transaction"]).unwrap();
                    Some(m.submit(t).map(|id| json!({"transactionId": id})))
                }
                "submitTransactionReplacement" => {
                    // (A replacement: the waiting transactions that spend what it spends leave, and every one chained
                    // on them.)
                    let t = kpf_protocol::tx::tx_from_rpc_json(&p["transaction"]).unwrap();
                    let ins: HashSet<(String, u32)> = t.inputs.iter().map(|i| key_of(&i.previous_outpoint)).collect();
                    let mut gone: HashSet<String> = HashSet::new();
                    loop {
                        let before = gone.len();
                        for w in &m.waiting {
                            if w.inputs.iter().any(|i| ins.contains(&key_of(&i.previous_outpoint)) || gone.contains(&i.previous_outpoint.transaction_id.to_string())) {
                                gone.insert(w.id().to_string());
                            }
                        }
                        if gone.len() == before {
                            break;
                        }
                    }
                    m.waiting.retain(|w| !gone.contains(&w.id().to_string()));
                    m.dropped.extend(gone);
                    Some(m.submit(t).map(|id| json!({"transactionId": id})))
                }
                _ => None,
            };
            if let Some(r) = got {
                let f = match r {
                    Ok(p) => json!({"id": v["id"], "method": v["method"], "params": p}),
                    Err(x) => json!({"id": v["id"], "error": {"message": x}}),
                };
                self.incoming.push_back(f.to_string());
                return Ok(());
            }
        }
        let p = match v["method"].as_str().unwrap() {
            "getBlockDagInfo" => json!({"network": "testnet-10", "virtualDaaScore": st.daa, "sink": format!("sink{}", st.daa)}),
            "getUtxosByAddresses" => {
                let mut entries = vec![];
                for a in v["params"]["addresses"].as_array().unwrap() {
                    entries.extend(st.outputs.get(a.as_str().unwrap()).cloned().unwrap_or_default());
                }
                json!({ "entries": entries })
            }
            "subscribe" | "unsubscribe" => json!({"id": 1}),
            "getMempoolEntriesByAddresses" => json!({"entries": []}),
            "getFeeEstimate" => json!({"estimate": {"priorityBucket": {"feerate": 1.0, "estimatedSeconds": 0.9}, "normalBuckets": [{"feerate": 1.0, "estimatedSeconds": 1.0}], "lowBuckets": [{"feerate": 1.0, "estimatedSeconds": 1.0}]}}),
            "submitTransaction" => {
                let t = kpf_protocol::tx::tx_from_rpc_json(&v["params"]["transaction"]).unwrap();
                json!({"transactionId": t.id().to_string()})
            }
            "getVirtualChainFromBlock" => json!({"acceptedTransactionIds": [], "addedChainBlockHashes": []}),
            m => {
                self.incoming.push_back(json!({"id": v["id"], "error": {"message": format!("the test's node answers no {m}")}}).to_string());
                return Ok(());
            }
        };
        self.incoming.push_back(json!({"id": v["id"], "method": v["method"], "params": p}).to_string());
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
        if let Some(m) = st.mini.as_mut() {
            for a in m.tick(d) {
                self.incoming.push_back(json!({"method": "utxosChangedNotification", "params": {"UtxosChanged": {"added": [], "removed": [{"address": a, "outpoint": {"transactionId": "00", "index": 0}, "utxoEntry": {"amount": 1}}]}}}).to_string());
            }
        }
        Ok(Some(json!({"method": "virtualDaaScoreChangedNotification", "params": {"VirtualDaaScoreChanged": {"virtualDaaScore": d}}}).to_string()))
    }
}

fn run_args(args: Vec<String>, st: Rc<RefCell<Shared>>) -> Result<(), String> {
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
    r
}

fn subs_of(st: &Rc<RefCell<Shared>>) -> Vec<(u64, Transaction)> {
    let s = st.borrow();
    s.sent.iter().zip(&s.sent_at).filter(|(v, _)| v["method"] == "submitTransaction" || v["method"] == "submitTransactionReplacement").map(|(v, d)| (*d, kpf_protocol::tx::tx_from_rpc_json(&v["params"]["transaction"]).unwrap())).collect()
}

fn spends(t: &Transaction, op: &TransactionOutpoint) -> bool {
    t.inputs.iter().any(|i| i.previous_outpoint == *op)
}

fn tx_in(dir: &str) -> Transaction {
    let f = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).find(|p| p.to_string_lossy().ends_with("-tx.json")).expect("a transaction's file");
    let v: Value = serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap();
    kpf_protocol::tx::tx_from_rpc_json(&v["transaction"]).unwrap()
}

fn files(dir: &str, end: &str) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir).map(|rd| rd.map(|e| e.unwrap().path().display().to_string()).filter(|p| p.ends_with(end)).collect()).unwrap_or_default();
    v.sort();
    v
}

fn read(f: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap()
}

// ------------------------------------------------------------------------------- a folder of positions of A and B (183)

/// `n` positions of A (long) and B (short), 1 unit at 10 KAS, 40 KAS a side (a statement's bond 8 KAS), each in the
/// watch's folder as `positionK.json`; the funder C's key, a feed log reading 10 at 31,000 and at 31,300, the library's
/// folder.
struct Made {
    h: H,
    w: String,
    a: String,
    b: String,
    c: String,
    market: String,
    feed: String,
    lib: String,
    positions: Vec<String>,
}

fn made_n(tag: &str, n: usize) -> Made {
    let mut h = H::new(tag);
    let (funder, a, b, c) = (h.key("funder"), h.key("a"), h.key("b"), h.key("c"));
    let genesis = h.p("committee.json");
    h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &genesis]);
    let market = h.market("1", FEED, &genesis, &[]);
    let lib = h.lib(&funder, 2 * n);
    let place = h.obj(&lib.dir, "script-KpfOrderPlace", 30_050);
    let mat = h.obj(&lib.dir, "script-KpfOrderMatch", 30_050);
    let order = |h: &mut H, who: &str, way: &str, k: usize| -> String {
        let (dd, _) = h.build(who, &["order", "place", "--direction", way, "--market", &market, "--units", "1", "--price", "10", "--margin", "40", "--anchor", &lib.anchors[k], "--registry", &lib.registry, "--script", &place]);
        h.obj(&dd, "bilateral-order", 30_100 + 10 * k as u64)
    };
    let w = h.p("watch");
    std::fs::create_dir_all(&w).unwrap();
    let mut positions = vec![];
    for i in 0..n {
        let lo = order(&mut h, &a, "long", 2 * i);
        let so = order(&mut h, &b, "short", 2 * i + 1);
        let (dd, _) = h.build(&funder, &["order", "match", "--long", &lo, "--short", &so, "--script", &mat, "--daa", "30500"]);
        let pos = h.obj(&dd, "bilateral-position", 30_600);
        let p = format!("{w}/position{}.json", i + 1);
        std::fs::copy(&pos, &p).unwrap();
        positions.push(p);
    }
    let feed = h.p("feed.log");
    std::fs::write(&feed, format!("{}\n{}\n", json!({"tick": 31000, "t": 1_700_000_000_000u64, "p": 10}), json!({"tick": 31300, "t": 1_700_000_030_000u64, "p": 10}))).unwrap();
    Made { h, w, a, b, c, market, feed, lib: lib.dir, positions }
}

/// B's close alone of `position` at the grid time `t0` at 20 KAS a unit (the feed reads 10: a lie): its dry run's
/// folder.
fn lie_dir(m: &mut Made, position: &str, t0: u64) -> String {
    let state = m.h.obj(&m.lib, "script-KpfBiState", 30_050);
    let t = t0.to_string();
    let (dd, _) = m.h.build_at(&m.b, t0, &["position", "close", "--position", position, "--side", "b", "--t0", &t, "--price", "20", "--force", "--script", &state]);
    dd
}

/// The node's table: every bilateral object of the watch's folder at its address and landing, `coins` coins of 1,000
/// KAS of the funder C, and the library's copies.
fn table_of(m: &Made, coins: u32) -> BTreeMap<String, Vec<Value>> {
    let mut t: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    let mut put = |f: &str, daa: u64| {
        let o = ObjFile::load(f).unwrap();
        let a = p2sh_address(&o.redeem, Network::Testnet10);
        t.entry(a.clone()).or_default().push(json!({"address": a, "outpoint": {"transactionId": o.op.transaction_id.to_string(), "index": o.op.index}, "utxoEntry": {"amount": o.amount, "blockDaaScore": o.daa.unwrap_or(daa), "covenantId": o.covenant_id.to_string(), "scriptPublicKey": kpf_protocol::tx::spk_hex(&kpf_protocol::tx::p2sh_spk(&o.redeem))}}));
    };
    for f in files(&m.w, ".json") {
        if read(&f).get("bilateral").is_some() {
            put(&f, 30_600);
        }
    }
    for f in std::fs::read_dir(&m.lib).unwrap().map(|e| e.unwrap().path().display().to_string()) {
        if f.contains("-script-") {
            put(&f, 30_050);
        }
    }
    let key = kpf_cli::keys::party(&m.c, Network::Testnet10).unwrap();
    let me = p2pk_address(&key, Network::Testnet10);
    for k in 0..coins {
        t.entry(me.clone()).or_default().push(json!({"address": me, "outpoint": {"transactionId": format!("{:064x}", 0x5151u64 + k as u64), "index": 0}, "utxoEntry": {"amount": 1_000 * KAS, "blockDaaScore": 30_000}}));
    }
    t
}

// ================================================================================================== the findings

/// IR5-1 (high): one dispute of a round taken first drops every dispute chained on it, and the loop never rebuilds them.
///
/// Two lies of B (closes at 20 while the feed reads 10) land at 31,010 on two positions of A and B; a third lands at
/// 31,300. A's delegate, listening, finds the copies of the scripts at the node (no `--scripts`) and holds one coin of
/// 1,000 KAS. Since review IR3-2 every dispute of a round goes on the change and on the copy the one before wrote. The
/// round's first dispute loses its race: another watcher's dispute of the same lie (through another node) is taken in
/// the block before it. The loop's first dispute cannot land, and its second, chained on it, is an orphan; both leave the
/// node. What follows, read from the loop's code (`bwatch.rs`, round step 0, `coin_of`, `send_with`):
/// - the second dispute is kept in the loop's state (`unwaited`) and sent again unchanged each round (an orphan: refused),
///   and its lie is skipped as "its dispute was sent" (`disputing`): it is never disputed again;
/// - the funder's coin, spent only by the dropped transaction, stays in `Runtime::spent` while the node lists it, so it
///   is never taken again in this process; the two changes that never stood stay in `Runtime::change` and are offered
///   first, so every later send of the loop is built on an output that does not exist.
/// The attack succeeds where the second lie passes its last time to dispute (31,700) undisputed, and the third lie's
/// disputes are each built on a change that never stood, while the funder's 1,000 KAS coin stands unspent.
#[test]
fn ir5_1_one_dispute_taken_first_drops_the_chain_and_strands_the_coin() {
    let mut m = made_n("ir5-1", 3);
    let (p1, p2, p3) = (m.positions[0].clone(), m.positions[1].clone(), m.positions[2].clone());
    let d1 = lie_dir(&mut m, &p1, 31_000);
    let d2 = lie_dir(&mut m, &p2, 31_000);
    let d3 = lie_dir(&mut m, &p3, 31_300);
    let (l1, l2, l3) = (tx_in(&d1), tx_in(&d2), tx_in(&d3));
    // Another watcher D's dispute of each of the first two lies, built from the lie's file at the command line: the one
    // of the lie the loop disputes first wins its race.
    let d = m.h.key("d");
    let copies = m.h.objs(&m.lib, "script-KpfStmtDisputePoint", 30_050);
    let mut theirs = vec![];
    for (k, dir) in [&d1, &d2].into_iter().enumerate() {
        let file = m.h.obj(dir, "bilateral-statement", 31_010);
        let (dd, said) = m.h.build(&d, &["statement", "dispute", "--statement", &file, "--price", "10", "--force", "--script", &copies[k]]);
        assert!(said.contains("the point 2 is disputed"), "{said}");
        theirs.push(tx_in(&dd));
    }
    let base = table_of(&m, 1);
    let coin = TransactionOutpoint { transaction_id: format!("{:064x}", 0x5151u64).parse().unwrap(), index: 0 };
    let mut mini = Mini::new("c0", 31_000, base);
    mini.sends.push((31_010, l1.clone()));
    mini.sends.push((31_010, l2.clone()));
    mini.sends.push((31_300, l3.clone()));
    let (s1, s2, s3) = (TransactionOutpoint { transaction_id: l1.id(), index: 0 }, TransactionOutpoint { transaction_id: l2.id(), index: 0 }, TransactionOutpoint { transaction_id: l3.id(), index: 0 });
    mini.first.push((s1, theirs[0].clone()));
    mini.first.push((s2, theirs[1].clone()));
    let st = Rc::new(RefCell::new(Shared { daa: 31_000, end: 31_720, mini: Some(mini), ..Default::default() }));
    let feed = format!("{}={}", m.market, m.feed);
    let args: Vec<String> = ["executor", "run", "--dir", &m.w, "--watch-for", &m.a, "--listen", "--node", "ws://fake:1", "--feed-log", &feed, "--bond-max", "20", "--funder", &m.c, "--out-dir", &m.w, "--submit"].iter().map(|s| s.to_string()).collect();
    if let Err(x) = run_args(args, st.clone()) {
        println!("the loop ended: {x}");
    }
    let subs = subs_of(&st);
    let s = st.borrow();
    let mini = s.mini.as_ref().unwrap();
    let chain: Vec<&Transaction> = mini.chain.iter().flat_map(|(_, _, b)| b.iter()).collect();
    let in_chain = |t: &Transaction| chain.iter().any(|x| x.id() == t.id());
    // The loop's first round: a dispute of each lie, the second chained on the first.
    let disputes: Vec<&(u64, Transaction)> = subs.iter().filter(|(_, t)| spends(t, &s1) || spends(t, &s2)).collect();
    assert!(disputes.len() >= 2, "both lies disputed in the first round");
    let f = disputes[0].1.clone();
    let (sa, sb, won) = if spends(&f, &s1) { (s1, s2, &theirs[0]) } else { (s2, s1, &theirs[1]) };
    let g = disputes.iter().find(|(_, t)| spends(t, &sb)).map(|(_, t)| t.clone()).expect("the other lie's dispute");
    assert_eq!(disputes[0].0, disputes.iter().find(|(_, t)| t.id() == g.id()).unwrap().0, "both in one round");
    assert!(g.inputs.iter().filter(|i| i.previous_outpoint.transaction_id == f.id()).count() >= 1, "the second dispute is chained on the first (its change, its copy)");
    assert!(in_chain(won), "the other watcher's dispute of the first lie was taken first");
    assert!(chain.iter().any(|t| spends(t, &sa)), "the first lie is disputed (by the other watcher)");
    assert!(!in_chain(&f) && !in_chain(&g), "the loop's two disputes never landed");
    // The second lie: never disputed in a block by its last time (31,700); its dispute sent again unchanged, refused.
    assert!(!chain.iter().any(|t| spends(t, &sb)), "the second lie stands undisputed past 31,700");
    let again = subs.iter().filter(|(_, t)| t.id() == g.id()).count();
    let rebuilt = subs.iter().filter(|(_, t)| spends(t, &sb) && t.id() != g.id()).count();
    assert!(again >= 2, "the dropped dispute is sent again unchanged: {again}");
    assert_eq!(rebuilt, 0, "no new dispute of the second lie is ever built");
    // The third lie: each dispute of it is built on an output of a transaction that never stood; none lands.
    let third: Vec<&(u64, Transaction)> = subs.iter().filter(|(_, t)| spends(t, &s3)).collect();
    let never: HashSet<String> = subs.iter().map(|(_, t)| t.id().to_string()).filter(|id| !chain.iter().any(|x| x.id().to_string() == *id)).collect();
    let on_phantom = third.iter().filter(|(_, t)| t.inputs.iter().any(|i| never.contains(&i.previous_outpoint.transaction_id.to_string()))).count();
    assert!(!third.is_empty(), "the third lie is judged wrong and its dispute sent");
    assert_eq!(on_phantom, third.len(), "every dispute of the third lie spends a change that never stood");
    assert!(!chain.iter().any(|t| spends(t, &s3)), "the third lie is not disputed in a block");
    assert!(!chain.iter().any(|t| spends(t, &coin)), "the funder's 1,000 KAS coin stands unspent");
    let orphans = mini.refused.iter().filter(|(_, why)| why.contains("orphan")).count();
    println!(
        "IR5-1: the loop sent {} transaction(s); {} refused as orphans, {} dropped; the second lie (last time 31,700) and the third stand undisputed at DAA {} while the funder's coin of 1,000 KAS was never spent again (the third lie's {} dispute(s) each on a change that never stood)",
        subs.len(),
        orphans,
        mini.dropped.len(),
        s.daa,
        third.len()
    );
}

/// IR5-3 (medium), the tool's part. With no `--bond-max`, the loop's limit is counted each round from what it watches,
/// a standing statement's own bond among them (`bwatch::bonds_of`), so a statement's bond is never above it: the loop
/// posts whatever bond a liar chose. A market listed at ten times its index (a limit of 100 KAS); A's reserve RA of 20
/// KAS backs A short 10 at 10; B is long in the position. B's close at the limit asks RA 900 KAS, RA unshown: a bond of
/// 180 KAS (RA shown: 4). A's delegate with 1,000 KAS posts a dispute of 180 KAS for a lie that can take RA's 20 KAS; with
/// 100 KAS it cannot dispute at all. The attack (a bond the defender must match, chosen by the liar) succeeds.
#[test]
fn ir5_3_the_loop_posts_the_bond_a_liar_chose() {
    let mut h = H::new("ir5-3");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let genesis = h.p("committee.json");
    h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &genesis]);
    let market = h.market("1", FEED, &genesis, &["--index", "10"]);
    assert_eq!(read(&market)["pair"]["priceMax"].as_u64(), Some(10_000_000_000), "a limit of 100 KAS a unit: {}", read(&market));
    let lib = h.lib(&funder, 3);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (d, _) = h.build(&a, &["reserve", "open", "--form", "bilateral", "--market", &market, "--held", "20", "--lib", &lib.genesis, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &s(&h, "KpfResOpenBilateral")]);
    let ra = h.obj(&d, "either-reserve", 30_100);
    let (d, _) = h.build(&a, &["order", "place", "--reserve", &ra, "--direction", "short", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlaceBehind")]);
    let short = h.obj(&d, "either-order", 30_200);
    let (d, _) = h.build(&b, &["order", "place", "--takes-behind", "--margin", "20", "--direction", "long", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[2], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &s(&h, "KpfOrderPlaceBehind")]);
    let long = h.obj(&d, "either-order", 30_200);
    let takes = h.objs(&lib.dir, "script-KpfResTakeLeg", 30_050);
    let (d, _) = h.build(&funder, &["order", "match", "--long", &long, "--short", &short, "--reserve", &ra, "--take", &takes[0], "--script", &s(&h, "KpfOrderMatchBehind")]);
    let pos = h.obj(&d, "either-position", 30_300);
    let ra2 = h.objs(&d, "either-reserve", 30_300).first().cloned().unwrap_or(ra.clone());
    let (d, said) = h.build(&b, &["position", "close", "--position", &pos, "--side", "a", "--price", "100", "--t0", "31000", "--script", &s(&h, "KpfBiStateBehind")]);
    let lie = h.obj(&d, "either-statement", 31_010);
    println!("B's close at the limit, as the tool says it:\n{said}");
    let w = h.p("loop");
    std::fs::create_dir_all(&w).unwrap();
    std::fs::copy(&lie, format!("{w}/lie.json")).unwrap();
    std::fs::copy(&ra2, format!("{w}/reserve.json")).unwrap();
    let feed = h.p("feed.log");
    std::fs::write(&feed, format!("{}\n", json!({"tick": 31000, "t": 1_700_000_000_000u64, "p": 10}))).unwrap();
    let round = |h: &mut H, kas: u64| {
        let coins = h.funding_at(kas, 30_000);
        h.ok(&["executor", "run", "--dir", &w, "--watch-for", &a, "--scripts", &lib.dir, "--daa", "31020", "--rounds", "1", "--funder", &funder, "--funding", &coins, "--out-dir", &w, "--feed-log", &format!("{market}={feed}")])
    };
    let out = round(&mut h, 1_000);
    println!("A's delegate, 1,000 KAS, no --bond-max:\n{out}");
    assert!(out.contains("dispute: the point 2, a bond of 180 KAS"), "the loop posts the bond the liar chose: {out}");
    let _ = std::fs::remove_dir_all(format!("{w}/dry-run"));
    let out = round(&mut h, 100);
    println!("A's delegate, 100 KAS, no --bond-max:\n{out}");
    assert!(!out.contains("== statement dispute"), "with 100 KAS nothing is disputed: {out}");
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
        let dir = std::env::temp_dir().join(format!("kpf-ir5-cli-{tag}-{}", std::process::id()));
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
    fn market(&mut self, tag: &str, feed_text: &str, genesis: &str, more: &[&str]) -> String {
        let feed = self.p(&format!("feed{tag}.txt"));
        std::fs::write(&feed, feed_text).unwrap();
        let market = self.p(&format!("market{tag}.json"));
        let mut args = vec!["market", "create", "--committee", genesis, "--feed", &feed, "--out", &market];
        args.extend_from_slice(more);
        self.ok(&args);
        market
    }
    fn lib(&mut self, funder: &str, anchors: usize) -> Lib {
        let n = anchors.to_string();
        let (dir, out) = self.build(funder, &["library", "create", "--form", "bilateral", "--anchors", &n]);
        let txs: Vec<String> = out.lines().filter_map(|l| l.strip_prefix("written: ")).filter(|f| f.ends_with("-tx.json")).map(String::from).collect();
        let anchors_files = self.objs(&dir, "bilateral-anchor", 30_050);
        assert_eq!(anchors_files.len(), anchors);
        Lib { dir, genesis: txs[0].clone(), registry: txs[1].clone(), anchors: anchors_files }
    }
    fn funding_at(&mut self, kas: u64, daa: u64) -> String {
        self.n += 1;
        let txid = format!("{:064x}", 0x736_0000u64 + self.n as u64);
        let path = self.p(&format!("funding-{}.json", self.n));
        std::fs::write(&path, serde_json::to_string(&json!([{ "txid": txid, "index": 0, "amount": kas * KAS, "daa": daa }])).unwrap()).unwrap();
        path
    }
    fn build(&mut self, funder: &str, args: &[&str]) -> (String, String) {
        self.build_at(funder, 0, args)
    }
    fn build_at(&mut self, funder: &str, daa: u64, args: &[&str]) -> (String, String) {
        let fund = self.funding_at(100_000, daa);
        self.n += 1;
        let out = self.p(&format!("out{}", self.n));
        let mut a: Vec<&str> = args.to_vec();
        a.extend(["--funder", funder, "--funding", &fund, "--out-dir", &out]);
        let (ok, stdout, stderr) = self.run(&a);
        assert!(ok, "kpf {args:?} failed:\n{stderr}\n{stdout}");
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
        self.objs(dir, kind, daa).first().unwrap_or_else(|| panic!("no {kind} in {dir}")).clone()
    }
}

const FEED: &str = "kpf feed definition v1\nquantity: example underlying\nunit: KAS per whole unit\nsources: median of three named public sources\ntime: the price at the DAA score t0, mapped to the accepting block's timestamp\nsessions: always open\n";
