//! Live run 49's finding in the loop's drop of a merged position's ended option (docs/DESIGN-OPTIONS.md decision 59) and
//! at the command line (decisions 67 to 69), on a node of a chain run in this process (`node::set_test_wire`, as
//! `live45_loop_cli.rs` runs one: no socket is opened, no node is used). The world is `live45_loop_cli.rs`'s P183-O; two
//! positions merged of its call (settled at the day note's 11 KAS: its entry the note's price) and a futures leg of the
//! same market and committee (10 units in one, 20 in the other), each standing at the node, and one day note of 11 KAS.
//!
//! - `two_drops_on_one_day_note_are_sent_one_after_the_other`: the first folder's loop drops its call: the drop reads the
//!   note and writes it again, and the loop writes the note written again into its folder. The second folder's loop,
//!   that drop waiting, sends nothing on the note; once it landed, its old note file is followed to the note written
//!   again (the old file to `spent/`) and its drop reads that one. The first folder's old note file goes to `spent/`.
//!   Before: the first loop wrote the note's file to its out dir alone, the second built its drop on the old note and
//!   the node refused it as an orphan every round (84 refusals in the run).
//! - `position_drop_reads_the_note_where_it_stands_now`: `position drop --day-note OLD --dir DIR` after the first drop
//!   landed: the note read where it stands, the files of the position left and of the note written again in DIR. While
//!   another drop waits on it: refused, nothing sent.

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
#[derive(Clone)]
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
    run_result(args, st).unwrap();
}

/// `run_args`, its error returned.
fn run_result(args: Vec<String>, st: Rc<RefCell<Shared>>) -> Result<(), String> {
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

/// The file of the option object `o` (a forgery, as `options_loop_cli.rs` writes one) from the file `like`, at the
/// outpoint `op`, its value `value` and its landing `daa`.
fn write_option(like: &str, o: &OptionObj, op: &TransactionOutpoint, value: u64, daa: u64, path: &str) -> String {
    let mut v = read(like);
    let lib: [u8; 32] = from_hex(v["library"].as_str().unwrap()).unwrap().try_into().unwrap();
    v["option"] = json!(to_hex(&o.encode()));
    v["kind"] = json!(o.kind());
    v["redeem"] = json!(to_hex(&kpf_protocol::thin_artifacts::kit().object(&lib, &o.hash())));
    v["state"] = json!(format!("{o:?}"));
    v["amount"] = json!(value);
    v["daa"] = json!(daa);
    v["outpoint"] = kpf_cli::files::outpoint_json(op);
    std::fs::write(path, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    path.to_string()
}

/// The output of the object file `f` as the node lists it at its address.
fn listed(f: &str) -> (String, Value) {
    let o = ObjFile::load(f).unwrap();
    let at = kpf_protocol::network::p2sh_address(&o.redeem, Network::Testnet10);
    let e = json!({"address": at, "outpoint": {"transactionId": o.op.transaction_id.to_string(), "index": o.op.index}, "utxoEntry": {"amount": o.amount, "blockDaaScore": o.daa.unwrap(), "covenantId": o.covenant_id.to_string(), "scriptPublicKey": kpf_protocol::tx::spk_hex(&kpf_protocol::tx::p2sh_spk(&o.redeem))}});
    (at, e)
}

fn fake_op(n: u8) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[0] = n;
    b[31] = 0x49;
    TransactionOutpoint { transaction_id: kaspa_consensus_core::tx::TransactionId::from_bytes(b), index: 0 }
}

/// The two merged positions (the call settled at 11 KAS beside 10 and 20 units of futures) and the day note of 11 KAS,
/// their files, and the node on which the three stand.
fn merged(w: &World) -> (String, String, String, Mini) {
    let p = position(w);
    let mut call = p.legs[0];
    (call.entry, call.line) = (11 * KAS as i64, kpf_protocol::options::ENTERED);
    let one = |units: i64, path: &str, n: u8| {
        let fut = kpf_protocol::options::Leg::futures(call.market, call.committee, call.scale, units * call.scale, false, 10 * KAS as i64).with_limit(call.price_max);
        let mut x = p.x.clone();
        (x.a_margin, x.b_margin, x.count) = (x.a_margin + units * KAS as i64, x.b_margin + units * KAS as i64, x.count + 1);
        let m = OptionBilateral { x, legs: vec![call, fut], base: p.base, sid_a: [0; 32], sid_b: [0; 32] };
        write_option(&w.pos, &OptionObj::Position(m.clone()), &fake_op(n), m.pot() as u64, 30_700, &w.h.p(path))
    };
    let (p1, p2) = (one(10, "covered-position.json", 1), one(20, "other-position.json", 2));
    let note = day_note(w, 11 * KAS as i64, &w.h.p("0559ba7b-out1-day-note.json"));
    let mut m = node_of(w, &[], vec![]);
    for f in [&p1, &p2, &note] {
        let (at, e) = listed(f);
        m.base.entry(at).or_default().push(e);
    }
    (p1, p2, note, m)
}

/// `loop_args` with the out dir apart from the folder (`DIR-out`), as in the run: what the loop writes into its folder is
/// only what it writes there itself.
fn args_apart(w: &mut World, dir: &str, key: &str, more: &[&str]) -> Vec<String> {
    let mut v = loop_args(w, dir, key, 30_000, more);
    let k = v.iter().position(|x| x == "--out-dir").unwrap();
    v[k + 1] = format!("{dir}-out");
    v
}

/// The drops the node was sent: each with the outpoints it spent.
fn drops(st: &Rc<RefCell<Shared>>, positions: &[&str]) -> Vec<(usize, Transaction)> {
    let ops: Vec<TransactionOutpoint> = positions.iter().map(|f| ObjFile::load(f).unwrap().op).collect();
    subs_of(st).into_iter().filter_map(|(_, t)| ops.iter().position(|o| t.inputs.iter().any(|i| i.previous_outpoint == *o)).map(|k| (k, t))).collect()
}

fn note_file(dir: &str, t: &Transaction) -> String {
    format!("{dir}/{}-out1-day-note.json", &t.id().to_string()[..8])
}

/// Decisions 67 to 69 (live run 49). Two merged positions of one market and day, their call settled at the day note's
/// price, in two folders that each hold the note's file; B's loops (job keep), each over its own folder, one round each.
///
/// 1. The first folder's loop drops its call: the drop reads the note (input 1) and writes it again (its output 1); the
///    file of the note written again is in the folder (no landing yet), the old one still there.
/// 2. The second folder's loop, the first drop waiting at the node: nothing sent, said (the note is spent by a waiting
///    transaction). Before: its drop was built on the old note and refused, an orphan.
/// 3. The first drop lands. The second folder's loop: its old note file is followed to the note written again (written
///    into the folder, the old file moved to `spent/`), and its drop reads that one.
/// 4. The first folder's loop: its old note file goes to `spent/`, the file of the note written again read (its landing
///    written).
#[test]
fn two_drops_on_one_day_note_are_sent_one_after_the_other() {
    let mut w = world("live49-drops");
    let (p1, p2, note, mini) = merged(&w);
    let b = w.b.clone();
    let wa = folder(&w.h, "wa", &[&p1, &note]);
    let wb = folder(&w.h, "wb", &[&p2, &note]);
    let n0 = ObjFile::load(&note).unwrap().op;
    let at = w.day as u64 + 10;
    let st = Rc::new(RefCell::new(Shared { daa: at, end: at, mini: Some(mini), ..Default::default() }));
    // 1. The first drop.
    run_args(args_apart(&mut w, &wa, &b, &["--rounds", "1", "--jobs", "keep"]), st.clone());
    let d = drops(&st, &[&p1, &p2]);
    assert!(d.len() == 1 && d[0].0 == 0, "the first folder's call dropped: {:?}", d.iter().map(|x| x.0).collect::<Vec<_>>());
    let t1 = d[0].1.clone();
    assert_eq!(t1.inputs[1].previous_outpoint, n0, "the drop reads the note");
    let again = note_file(&wa, &t1);
    assert!(std::path::Path::new(&again).is_file(), "the note written again is in the folder: {again}");
    assert!(read(&again)["daa"].is_null() && read(&again)["dayNote"]["price"].as_i64() == Some(11 * KAS as i64));
    assert!(is(&wa, "", &note), "the old file stays while the drop waits");
    // 2. The second folder, the first drop waiting.
    run_args(args_apart(&mut w, &wb, &b, &["--rounds", "1", "--jobs", "keep"]), st.clone());
    assert_eq!(drops(&st, &[&p1, &p2]).len(), 1, "no drop sent on the note a waiting drop spends");
    assert!(subs_of(&st).len() == 1, "nothing sent");
    // 3. The first drop lands; the second folder's drop reads the note written again.
    {
        let mut s = st.borrow_mut();
        s.mini.as_mut().unwrap().tick(at + 5);
        s.daa = at + 20;
        s.end = at + 20;
    }
    run_args(args_apart(&mut w, &wb, &b, &["--rounds", "1", "--jobs", "keep"]), st.clone());
    let d = drops(&st, &[&p1, &p2]);
    assert!(d.len() == 2 && d[1].0 == 1, "the second folder's call dropped: {:?}", d.iter().map(|x| x.0).collect::<Vec<_>>());
    let t2 = d[1].1.clone();
    assert_eq!(t2.inputs[1].previous_outpoint, TransactionOutpoint { transaction_id: t1.id(), index: 1 }, "the second drop reads the note the first wrote again");
    assert!(is(&wb, "spent", &note) && !is(&wb, "", &note), "the second folder's old note file followed: to spent/");
    assert_eq!(read(&note_file(&wb, &t1))["daa"].as_u64(), Some(at + 5), "the note written again by the first drop, in the second folder");
    assert!(read(&note_file(&wb, &t2))["daa"].is_null(), "and the one its own drop writes again");
    // 4. The first folder.
    run_args(args_apart(&mut w, &wa, &b, &["--rounds", "1", "--jobs", "keep"]), st.clone());
    assert!(is(&wa, "spent", &note) && !is(&wa, "", &note), "the first folder's old note file: to spent/");
    assert_eq!(read(&again)["daa"].as_u64(), Some(at + 5), "the note written again, its landing from the node");
    assert_eq!(drops(&st, &[&p1, &p2]).len(), 2, "nothing more sent");
    drop(w.h);
}

/// Decisions 68 and 69 at the command line. `position drop` of the second position, given the old note's file, after
/// the first folder's loop dropped its call: while that drop waits, refused (the note is spent by a waiting
/// transaction), nothing sent; once it landed, the drop reads the note written again, and with `--dir` the files of the
/// position it leaves and of the note it writes again are in that folder. Before: refused, the note given not at the
/// node.
#[test]
fn position_drop_reads_the_note_where_it_stands_now() {
    let mut w = world("live49-cmd");
    let (p1, p2, note, mini) = merged(&w);
    let b = w.b.clone();
    let wa = folder(&w.h, "wa", &[&p1, &note]);
    let wc = folder(&w.h, "wc", &[]);
    let at = w.day as u64 + 10;
    let st = Rc::new(RefCell::new(Shared { daa: at, end: at, mini: Some(mini), ..Default::default() }));
    run_args(args_apart(&mut w, &wa, &b, &["--rounds", "1", "--jobs", "keep"]), st.clone());
    let t1 = drops(&st, &[&p1]).first().expect("the first drop").1.clone();
    let coins = w.h.funding_at(1_000, 30_000);
    let out = w.h.p("cmd-out");
    let cmd: Vec<String> = ["position", "drop", "--position", &p2, "--leg", "1", "--day-note", &note, "--dir", &wc, "--node", "ws://fake:1", "--submit", "--funder", &w.funder, "--funding", &coins, "--out-dir", &out].iter().map(|s| s.to_string()).collect();
    let refused = run_result(cmd.clone(), st.clone());
    assert!(refused.as_ref().is_err_and(|x| x.contains("REFUSED: the day note stands at") && x.contains("decision 69")), "refused while the first drop waits on the note: {refused:?}");
    assert_eq!(subs_of(&st).len(), 1, "nothing sent");
    {
        let mut s = st.borrow_mut();
        s.mini.as_mut().unwrap().tick(at + 5);
        s.daa = at + 20;
        s.end = at + 20;
    }
    run_args(cmd, st.clone());
    let d = drops(&st, &[&p2]);
    assert_eq!(d.len(), 1, "the drop sent");
    let t2 = d[0].1.clone();
    assert_eq!(t2.inputs[1].previous_outpoint, TransactionOutpoint { transaction_id: t1.id(), index: 1 }, "it reads the note the first drop wrote again");
    let again = note_file(&wc, &t2);
    assert!(read(&again)["daa"].is_null() && read(&again)["spends"].as_array().is_some_and(|s| s.len() == t2.inputs.len()), "the note written again in the folder: {again}");
    let left = format!("{wc}/{}-out0-option-position.json", &t2.id().to_string()[..8]);
    let OptionObj::Position(p) = option_of(&left) else { panic!("the position left") };
    assert_eq!(p.legs.len(), 1, "the futures leg alone left");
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
