//! Live run 45's three findings in the loop's duties on an option position (docs/DESIGN-OPTIONS.md decisions 41 to 44),
//! each on a node of a chain run in this process (`node::set_test_wire`, as `listen_cli.rs` runs one: no socket is
//! opened, no node is used). The world is `options_loop_cli.rs`'s P183-O: a call of 10 units at K 10 matched between A,
//! the holder, and B, the writer; every transaction of it is a command's dry run, and the node's outputs are what those
//! transactions leave standing.
//!
//! - `a_position_spent_before_the_loop_began_is_not_acted_on`: B's withdrawal spent the position before the loop's
//!   reading of the chain began. Its file given by hand (one that says nothing of what it spent, as the run's): the
//!   position goes to `spent/`. Not given, at the day: the position goes to `gone/` at the first reading, and no close
//!   is sent. Spent while the loop runs by a transaction the loop does not read: the close at the day is refused by the
//!   node once, the position goes to `gone/`, and no close is sent again.
//! - `a_statement_given_with_no_landing_is_confirmed_at_the_node`: B's withdrawal given with no landing, applied before
//!   the reading began: with the file of the position its apply made, it goes to `spent/`; without it, to `gone/`.
//! - `a_series_order_cancelled_by_its_owners_loop_goes_to_spent`: A's order of the series at its expiry, in A's folder
//!   and in B's: A's loop cancels it; B's loop, the cancel waiting at the node, refunds nothing; once the cancel landed
//!   both loops read it from the chain and move the order to `spent/`.

#![allow(dead_code)]

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::PathBuf;
use std::process::Command;
use std::rc::Rc;
use std::time::Duration;

use kaspa_consensus_core::tx::{Transaction, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_cli::files::ObjFile;
use kpf_cli::node::{load_reset, set_test_heard_fresh, set_test_wire, Wire};
use kpf_protocol::committee::DayNote;
use kpf_protocol::committee_build::CObj;
use kpf_protocol::error::{from_hex, to_hex};
use kpf_protocol::network::{spk_address, Network};
use kpf_protocol::option_stmt::OptionObj;
use kpf_protocol::options::OptionBilateral;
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
    pos: String,
    day: i64,
    series: String,
    last: i64,
    /// The transactions that wrote what stands before the loop runs, each with its landing.
    base: Vec<(Transaction, u64)>,
    /// The copy of `KpfOrderPlace` the last order wrote.
    place: String,
}

/// `options_loop_cli.rs`'s P183-O, every transaction kept: A, the holder, at 0.2 KAS, B, the writer, at 15.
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
    let place = h.obj(&lib.dir, "script-KpfOrderPlace", 30_050);
    let (d1, _) = h.build(&a, &["order", "place", "--lib-unchecked", "--series", &sf, "--market", &market, "--direction", "long", "--units", "10", "--price", "0.5", "--margin", "5.2", "--expiry", &last, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &place]);
    let long = h.obj(&d1, "series order", 30_100);
    let place = h.obj(&d1, "script-KpfOrderPlace", 30_100);
    let (d2, _) = h.build(&b, &["order", "place", "--lib-unchecked", "--series", &sf, "--market", &market, "--direction", "short", "--units", "10", "--price", "0.5", "--margin", "10", "--expiry", &last, "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &place]);
    let short = h.obj(&d2, "series order", 30_200);
    let place = h.obj(&d2, "script-KpfOrderPlace", 30_200);
    let m = h.obj(&lib.dir, "script-KpfOrderMatchOption", 30_050);
    let (d3, _) = h.build(&funder, &["order", "match", "--series", &sf, "--long", &long, "--short", &short, "--script", &m]);
    let pos = h.obj(&d3, "option position", 30_600);
    let base = vec![(tx_at(&lib.genesis), 30_050), (tx_at(&lib.registry), 30_050), (tx_in(&d1), 30_100), (tx_in(&d2), 30_200), (tx_in(&d3), 30_600)];
    World { h, funder, a, b, lib, market, pos, day, series: sf, last: day - 2_500, base, place }
}

fn read(f: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap()
}

fn option_of(f: &str) -> OptionObj {
    OptionObj::decode(&from_hex(read(f)["option"].as_str().unwrap()).unwrap()).unwrap()
}

fn position(w: &World) -> OptionBilateral {
    let OptionObj::Position(p) = option_of(&w.pos) else { panic!("an option position") };
    p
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

/// A day note of the series' market and day at `price`, as `day write` writes its file.
fn day_note(w: &World, price: i64, path: &str) -> String {
    let l = position(w).legs[0];
    let note = DayNote { committee: l.committee, market: l.market, day: l.day, price, spread: 10, lo: price, hi: price };
    let mut b = [0u8; 32];
    b[..8].copy_from_slice(&(price as u64).to_le_bytes());
    b[31] = 0xd7;
    let f = ObjFile { op: TransactionOutpoint { transaction_id: kaspa_consensus_core::tx::TransactionId::from_bytes(b), index: 0 }, amount: KAS, daa: Some(l.day as u64 + 900), covenant_id: Hash::from_bytes(l.committee), redeem: CObj::DayNote(note).redeem() };
    let mut v = f.to_json(Network::Testnet10);
    v["kind"] = json!("day note");
    v["dayNote"] = json!({ "committee": to_hex(&l.committee), "market": to_hex(&l.market), "day": l.day, "price": price, "spread": 10, "lo": price, "hi": price });
    std::fs::write(path, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    path.to_string()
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

fn name_of(f: &str) -> String {
    std::path::Path::new(f).file_name().unwrap().to_string_lossy().into_owned()
}

fn is(dir: &str, sub: &str, f: &str) -> bool {
    let p = if sub.is_empty() { format!("{dir}/{}", name_of(f)) } else { format!("{dir}/{sub}/{}", name_of(f)) };
    std::path::Path::new(&p).is_file()
}

/// The arguments of the loop of `key` (its own key held) over `dir`, on the test's node, sending.
fn loop_args(w: &mut World, dir: &str, key: &str, coin_daa: u64, more: &[&str]) -> Vec<String> {
    let coins = w.h.funding_at(1_000, coin_daa);
    let mut v: Vec<String> = ["executor", "run", "--dir", dir, "--keys", key, "--key", key, "--node", "ws://fake:1", "--funder", &w.funder, "--funding", &coins, "--out-dir", dir, "--submit"].iter().map(|s| s.to_string()).collect();
    v.extend(more.iter().map(|s| s.to_string()));
    v
}

/// The node of the world: what its transactions leave standing, then the chain blocks `blocks` (a name, a score, what
/// it accepted), the last the sink where a reading begins.
fn node_of(w: &World, more: &[(Transaction, u64)], blocks: Vec<(&str, u64, Vec<Transaction>)>) -> Mini {
    let mut all = w.base.clone();
    all.extend(more.iter().cloned());
    let mut m = Mini::new("c0", 30_600, standing(&all));
    for (h, d, t) in blocks {
        m.chain.push((h.to_string(), d, t));
    }
    m
}

/// B's withdrawal at 9 of the most above its floor (9.75 KAS) at the grid time 31,000: its dry run's folder.
fn b_withdraws(w: &mut World) -> String {
    let st_script = w.h.obj(&w.lib.dir, "script-KpfBiStateOption", 30_050);
    let (d, out) = w.h.build(&w.funder.clone(), &["position", "withdraw", "--position", &w.pos.clone(), "--side", "b", "--price", "9", "--t0", "31000", "--key", &w.b.clone(), "--script", &st_script]);
    assert!(out.contains("side B withdraws 9.75 KAS at 9 KAS"), "{out}");
    d
}

/// The statement's file of `d` as given by hand in the run: no landing, and (`spends`: false) nothing said of what its
/// transaction spent, as a file written before live run 45.
fn given(w: &World, d: &str, spends: bool, path: &str) -> String {
    let f = w.h.obj(d, "option statement", 0);
    let mut v = read(&f);
    v["daa"] = Value::Null;
    if !spends {
        v.as_object_mut().unwrap().remove("spends");
    }
    std::fs::write(path, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    path.to_string()
}

// ------------------------------------------------------------------------------------------- the tests

/// Live run 45, its first finding (decisions 41 and 42). B's withdrawal (9.75 KAS at 9) landed at 31,010, before the
/// loop's reading of the chain began (its first round at 31,100 reads from the node's present).
///
/// 1. Its file given by hand with no landing and nothing of what it spent (a file of the build before): A's loop finds
///    it at the node (its landing written, 31,010) and, by what it binds, that it spent the position: the position goes
///    to `spent/`, and nothing is sent on it. Before: the position stayed in the folder, spent at the node, its spender
///    "found neither waiting nor in the chain", and every duty was tried on it.
/// 2. Not given, at the day, a day note of 11 in the folder: the position goes to `gone/` at the first reading, and no
///    close is sent. Before: the close at the day was sent every round and refused, "an orphan" (255 refusals in the
///    run).
/// 3. The position stands at the loop's first reading; a transaction the loop does not read (it spends no copy of a
///    script the loop walks) spends it before the day: at the day the close is refused by the node once, the position
///    goes to `gone/` (its output not listed, nothing waiting), and no close is sent again.
#[test]
fn a_position_spent_before_the_loop_began_is_not_acted_on() {
    let mut w = world("live45-spent");
    let d = b_withdraws(&mut w);
    let s_tx = tx_in(&d);
    let p_op = ObjFile::load(&w.pos).unwrap().op;
    assert!(s_tx.inputs.iter().any(|i| i.previous_outpoint == p_op), "the withdrawal spends the position");
    let spends_p = |t: &Transaction| t.inputs.iter().any(|i| i.previous_outpoint == p_op);
    let (a, market, pos, day) = (w.a.clone(), w.market.clone(), w.pos.clone(), w.day);
    let fm = format!("{market}={}", log(&w.h, "m9.jsonl", &[(31_000, "9")]));
    // 1. The statement given.
    let stmt = given(&w, &d, false, &w.h.p("130e3d84-given-option-statement.json"));
    let dir = folder(&w.h, "wa", &[&pos, &stmt]);
    let st = Rc::new(RefCell::new(Shared { daa: 31_100, end: 31_140, mini: Some(node_of(&w, &[], vec![("c1", 31_010, vec![s_tx.clone()])])), ..Default::default() }));
    let mut args = loop_args(&mut w, &dir, &a, 30_000, &["--listen", "--jobs", "watch,keep", "--feed-log", &fm]);
    args.push("--bond-max".into());
    args.push("20".into());
    run_args(args, st.clone());
    assert!(is(&dir, "spent", &pos) && !is(&dir, "", &pos), "the position spent by the statement given: to spent/");
    assert_eq!(read(&format!("{dir}/{}", name_of(&stmt)))["daa"].as_u64(), Some(31_010), "the statement's landing, from the node");
    assert!(!subs_of(&st).iter().any(|(_, t)| spends_p(t)), "nothing sent on the position");
    // 2. Not given, at the day.
    let note = day_note(&w, 11 * KAS as i64, &w.h.p("day-note-11.json"));
    let dir = folder(&w.h, "wa-day", &[&pos, &note]);
    let at = day as u64 + 10;
    let st = Rc::new(RefCell::new(Shared { daa: at, end: at + 60, mini: Some(node_of(&w, &[], vec![("c1", 31_010, vec![s_tx.clone()])])), ..Default::default() }));
    run_args(loop_args(&mut w, &dir, &a, 30_000, &["--listen", "--jobs", "keep"]), st.clone());
    assert!(is(&dir, "gone", &pos) && !is(&dir, "", &pos), "spent before the reading, its spender unknown: to gone/ at the first reading");
    assert!(!subs_of(&st).iter().any(|(_, t)| spends_p(t)), "no close sent on it");
    // 3. Spent while the loop runs, by a transaction it does not read.
    let mut other = s_tx.clone();
    other.inputs.retain(|i| i.previous_outpoint == p_op);
    other.outputs.clear();
    other.finalize();
    let dir = folder(&w.h, "wa-orphan", &[&pos, &note]);
    let mut mini = node_of(&w, &[], vec![]);
    mini.sends.push((day as u64 - 50, other));
    let st = Rc::new(RefCell::new(Shared { daa: day as u64 - 100, end: day as u64 + 300, mini: Some(mini), ..Default::default() }));
    run_args(loop_args(&mut w, &dir, &a, 30_000, &["--listen", "--jobs", "keep"]), st.clone());
    let closes: Vec<u64> = subs_of(&st).iter().filter(|(_, t)| spends_p(t)).map(|(at, _)| *at).collect();
    assert_eq!(closes.len(), 1, "the close at the day refused once, and not sent again: {closes:?}");
    assert!(closes[0] >= day as u64, "at the day");
    assert!(is(&dir, "gone", &pos) && !is(&dir, "", &pos), "refused as an orphan, not at the node: to gone/");
    drop(w.h);
}

/// Live run 45, its second finding (decision 43). B's withdrawal given with no landing (`daa` null), applied at 31,620
/// (the position goes on, B at 5.25), both before the loop's reading began. Before: the file stayed, "an option
/// statement on your position has no landing in its file: give --node, or its DAA", every round (473 times in the run),
/// though the loop had a node.
///
/// 1. With the file of the position its apply made (no landing either, written as the loop writes it): the node lists
///    that position (its landing written, 31,620), its file says its transaction spent the statement, and the statement
///    goes to `spent/`.
/// 2. Without it: the statement is not at the node (not listed, its transaction and nothing spending it waiting), and
///    goes to `gone/` at the first reading, said once.
#[test]
fn a_statement_given_with_no_landing_is_confirmed_at_the_node() {
    let mut w = world("live45-landing");
    let d = b_withdraws(&mut w);
    let s_tx = tx_in(&d);
    let (a, b, market, lib_dir, funder) = (w.a.clone(), w.b.clone(), w.market.clone(), w.lib.dir.clone(), w.funder.clone());
    // The apply, by B's loop at 31,620 with no node (the dry run of a round over the statement landed at 31,010).
    let landed = w.h.obj(&d, "option statement", 31_010);
    let x = folder(&w.h, "apply", &[&landed]);
    let coins = w.h.funding_at(1_000, 30_000);
    let out = w.h.ok(&["executor", "run", "--dir", &x, "--keys", &b, "--scripts", &lib_dir, "--daa", "31620", "--rounds", "1", "--funder", &funder, "--funding", &coins, "--out-dir", &x, "--jobs", "keep"]);
    assert!(out.contains("apply:") && out.contains("== statement apply"), "{out}");
    let apply_tx = tx_in(&format!("{x}/dry-run"));
    let after = std::fs::read_dir(format!("{x}/dry-run")).unwrap().map(|e| e.unwrap().path().display().to_string()).find(|p| p.ends_with("-out0-option-position.json")).expect("the position the apply leaves");
    let fm = format!("{market}={}", log(&w.h, "m9.jsonl", &[(31_000, "9")]));
    let chain = || vec![("c1", 31_010, vec![s_tx.clone()]), ("c2", 31_620, vec![apply_tx.clone()])];
    // 1. With the apply's position.
    let stmt = given(&w, &d, true, &w.h.p("130e3d84-given-option-statement.json"));
    let dir = folder(&w.h, "wa", &[&stmt, &after]);
    let st = Rc::new(RefCell::new(Shared { daa: 31_700, end: 31_740, mini: Some(node_of(&w, &[], chain())), ..Default::default() }));
    run_args(loop_args(&mut w, &dir, &a, 30_000, &["--listen", "--jobs", "watch", "--feed-log", &fm, "--bond-max", "20"]), st.clone());
    assert!(is(&dir, "spent", &stmt) && !is(&dir, "", &stmt), "the statement spent by the apply whose file the folder holds: to spent/");
    assert_eq!(read(&format!("{dir}/{}", name_of(&after)))["daa"].as_u64(), Some(31_620), "the apply's position confirmed at the node");
    // 2. Without it.
    let dir = folder(&w.h, "wa2", &[&stmt]);
    let st = Rc::new(RefCell::new(Shared { daa: 31_700, end: 31_740, mini: Some(node_of(&w, &[], chain())), ..Default::default() }));
    run_args(loop_args(&mut w, &dir, &a, 30_000, &["--listen", "--jobs", "watch", "--feed-log", &fm, "--bond-max", "20"]), st.clone());
    assert!(is(&dir, "gone", &stmt) && !is(&dir, "", &stmt), "not at the node: to gone/");
    drop(w.h);
}

/// Live run 45, its third finding (decision 44). A's order of the series (2 units at 0.4, expiring at the day less
/// 2,500), its file with no landing as `order place` writes it, in A's folder and in B's.
///
/// At its expiry A's loop (job days, A's key) cancels it; B's loop, the cancel waiting at the node, sends nothing (a
/// coin of its funder landed after the expiry: before, it sent a refund, which the node refused, and said the order was
/// not refunded). Once the cancel landed, each loop reads it from the chain and moves the order to `spent/`. Before: the
/// order stayed in A's folder (A's loop looked at it again only 600 DAA later, and moved nothing of no landing).
#[test]
fn a_series_order_cancelled_by_its_owners_loop_goes_to_spent() {
    let mut w = world("live45-order");
    let (a, b, series, market, anchor, registry, place) = (w.a.clone(), w.b.clone(), w.series.clone(), w.market.clone(), w.lib.anchors[2].clone(), w.lib.registry.clone(), w.place.clone());
    let last = w.last;
    let ls = last.to_string();
    let (d, _) = w.h.build(&a, &["order", "place", "--lib-unchecked", "--series", &series, "--market", &market, "--direction", "long", "--units", "2", "--price", "0.4", "--margin", "1", "--expiry", &ls, "--anchor", &anchor, "--registry", &registry, "--script", &place]);
    let o_tx = tx_in(&d);
    let order = w.h.obj(&d, "series order", 0);
    let mut v = read(&order);
    v["daa"] = Value::Null;
    std::fs::write(&order, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    let o_op = ObjFile::load(&order).unwrap().op;
    let spends_o = |t: &Transaction| t.inputs.iter().any(|i| i.previous_outpoint == o_op);
    let wa = folder(&w.h, "wa", &[&order]);
    let wb = folder(&w.h, "wb", &[&order]);
    let at = last as u64 + 10;
    let st = Rc::new(RefCell::new(Shared { daa: at, end: at, mini: Some(node_of(&w, &[(o_tx, 30_700)], vec![])), ..Default::default() }));
    // A's loop: cancelled.
    run_args(loop_args(&mut w, &wa, &a, 30_000, &["--rounds", "1", "--jobs", "days"]), st.clone());
    let subs = subs_of(&st);
    assert!(subs.len() == 1 && spends_o(&subs[0].1), "A's loop cancels its order at its expiry: {}", subs.len());
    assert_eq!(read(&format!("{wa}/{}", name_of(&order)))["daa"].as_u64(), Some(30_700), "the order's landing, from the node");
    // B's loop, the cancel waiting: nothing sent.
    run_args(loop_args(&mut w, &wb, &b, last as u64 + 5, &["--rounds", "1", "--jobs", "days"]), st.clone());
    assert_eq!(subs_of(&st).len(), 1, "B's loop sends no refund of an order a waiting cancel ends");
    // The cancel lands; each loop reads it from the chain.
    {
        let mut s = st.borrow_mut();
        s.mini.as_mut().unwrap().tick(at + 5);
        s.daa = at + 20;
        s.end = at + 20;
    }
    for (dir, key) in [(&wa, &a), (&wb, &b)] {
        run_args(loop_args(&mut w, dir, key, 30_000, &["--rounds", "1", "--jobs", "days"]), st.clone());
        assert!(is(dir, "spent", &order) && !is(dir, "", &order), "the order's cancel read from the chain: to spent/ ({dir})");
    }
    assert_eq!(subs_of(&st).len(), 1, "nothing more sent");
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
