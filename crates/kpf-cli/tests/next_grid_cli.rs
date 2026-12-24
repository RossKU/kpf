//! `--next-grid` at the command line (docs/LIVE-38.md, "What the run found" 3 and 5): a statement of the next reading of
//! the price grid, what it reads at the node read before that reading, sent over the connection already open. Against
//! the tests' node (`node::set_test_wire`, as `parts_cli.rs` runs it: no socket is opened, no node is used); the
//! position is built from files, every transaction verified in the script engine first.
//!
//! - `a_close_is_sent_at_the_next_grid_reading_its_reads_done_before`: `position close --next-grid LOG` of side A's
//!   own: the connection opened and checked, the position's output, the funder's coins, the copies of KpfBiState and
//!   the fee estimate read before the reading; the reading of DAA 31,100 at 10.2 KAS appended to the log while it
//!   waits (the log's older reading of 31,000 is not new); then nothing asked of the node but which copy of the script
//!   a waiting transaction spends and the transaction sent, of that time (its lock time) at that price.
//! - `the_refusals`: `--next-grid` beside a time or a price of its own, without a node, of a command that makes no
//!   statement or a way out that is none, and with a count of logs that is not the position's count of markets.

#![allow(dead_code)]

use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use std::io::Write;
use std::path::PathBuf;
use std::process::Command;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use kaspa_consensus_core::tx::Transaction;
use kpf_cli::node::{load, load_reset, set_test_wire, Wire};
use kpf_protocol::bilateral::{BilateralObj, PosWithdraw};
use kpf_protocol::network::{spk_address, Network};
use serde_json::{json, Value};

const KAS: u64 = 100_000_000;

/// A pair of orders, A long 10 at 10 and B short, 20 KAS each, matched into a position of 183 bytes landed at 30,600 (as
/// `parts_cli.rs`). With the transactions, in order.
fn one_183(h: &mut H, lib: &Lib, market: &str, a: &str, b: &str, funder: &str, k: usize) -> (String, Vec<Transaction>) {
    let mut txs = vec![];
    let place = h.obj(&lib.dir, "script-KpfOrderPlace", 30_050);
    let (d, _) = h.build(a, &["order", "place", "--lib-unchecked", "--direction", "long", "--market", market, "--units", "10", "--price", "10", "--margin", "20", "--dispute-period", "600", "--anchor", &lib.anchors[2 * k], "--registry", &lib.registry, "--script", &place]);
    txs.push(tx_in(&d));
    let long = h.obj(&d, "bilateral-order", 30_100);
    let place = h.obj(&d, "script-KpfOrderPlace", 30_100);
    let (d, _) = h.build(b, &["order", "place", "--lib-unchecked", "--direction", "short", "--market", market, "--units", "10", "--price", "10", "--margin", "20", "--dispute-period", "600", "--anchor", &lib.anchors[2 * k + 1], "--registry", &lib.registry, "--script", &place]);
    txs.push(tx_in(&d));
    let short = h.obj(&d, "bilateral-order", 30_200);
    let m = h.obj(&lib.dir, "script-KpfOrderMatch", 30_050);
    let (d, _) = h.build(funder, &["order", "match", "--long", &long, "--short", &short, "--script", &m, "--daa", "30500"]);
    txs.push(tx_in(&d));
    (h.obj(&d, "bilateral-position", 30_600), txs)
}

fn feed_line(tick: u64, p: &str) -> String {
    format!("{}\n", json!({"tick": tick, "t": 1_700_000_000_000u64 + tick * 100, "p": p.parse::<f64>().unwrap()}))
}

/// Side A closes its position alone at the next reading of the grid. The log holds the reading of 31,000 when the
/// command begins (not new: a statement of it is not made); the reading of 31,100 at 10.2 KAS is appended once the
/// command has read ahead. Before it: the network checked, the outputs of the position, of the funder (A) and of the
/// copies of KpfBiState read, the fee estimate read. After it: which copy a waiting transaction spends asked, the
/// transaction sent, and nothing else (its reads answered from what was read ahead), of DAA 31,100 (its lock time and
/// the statement's time) at 10.2 KAS.
#[test]
fn a_close_is_sent_at_the_next_grid_reading_its_reads_done_before() {
    let mut h = H::new("ng-close");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12, &[]);
    let (pos, txs) = one_183(&mut h, &lib, &market, &a, &b, &funder, 0);
    // The node: the library's and the registry's outputs, the position's, and A's coins.
    let mut all: Vec<(Transaction, u64)> = [&lib.genesis, &lib.registry].iter().map(|f| (kpf_protocol::tx::tx_from_rpc_json(&read(f)["transaction"]).unwrap(), 30_050)).collect();
    all.extend(txs.iter().map(|t| (t.clone(), 30_600)));
    let mut outputs = standing(&all);
    let ka = kpf_cli::keys::load(std::path::Path::new(&a)).unwrap().public;
    let spk = kpf_protocol::tx::p2pk_spk(&ka);
    let at = spk_address(&spk, Network::Testnet10).unwrap();
    outputs.insert(at.clone(), vec![json!({"address": at, "outpoint": {"transactionId": format!("{:064x}", 0xf00du64), "index": 0}, "utxoEntry": {"amount": 1_000 * KAS, "blockDaaScore": 30_000, "covenantId": null, "scriptPublicKey": kpf_protocol::tx::spk_hex(&spk)}})]);
    let st = Rc::new(RefCell::new(Shared { daa: 31_090, end: 31_190, outputs, sent: vec![] }));
    let asked: Arc<Mutex<Vec<(String, bool)>>> = Arc::new(Mutex::new(vec![]));
    let line = Arc::new(AtomicBool::new(false));
    // The feed's log: the reading of 31,000 stands; that of 31,100 comes once the command has read ahead (its fee
    // estimate, the last of what it reads ahead, asked), a little after.
    let log = h.p("oracle.jsonl");
    std::fs::write(&log, feed_line(31_000, "10")).unwrap();
    let writer = {
        let (asked, line, log) = (asked.clone(), line.clone(), log.clone());
        std::thread::spawn(move || {
            for _ in 0..1_000 {
                if asked.lock().unwrap().iter().any(|(m, _)| m == "getFeeEstimate") {
                    break;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            std::thread::sleep(Duration::from_millis(200));
            line.store(true, Ordering::SeqCst);
            let mut f = std::fs::OpenOptions::new().append(true).open(&log).unwrap();
            f.write_all(feed_line(31_100, "10.2").as_bytes()).unwrap();
        })
    };
    let out = h.p("sent");
    let args: Vec<String> = ["position", "close", "--position", &pos, "--side", "a", "--next-grid", &log, "--node", "ws://fake:1", "--submit", "--no-wait", "--funder", &a, "--out-dir", &out].iter().map(|s| s.to_string()).collect();
    let r = run_args(args, st.clone(), asked.clone(), line.clone());
    writer.join().unwrap();
    r.unwrap();
    let asked = asked.lock().unwrap().clone();
    let before: Vec<&str> = asked.iter().filter(|(_, l)| !l).map(|(m, _)| m.as_str()).collect();
    let after: Vec<&str> = asked.iter().filter(|(m, l)| *l && !["subscribe", "unsubscribe"].contains(&m.as_str())).map(|(m, _)| m.as_str()).collect();
    assert_eq!(before.iter().filter(|m| **m == "getUtxosByAddresses").count(), 3, "the position, the funder's coins, the copies of KpfBiState: {before:?}");
    assert!(before.contains(&"getBlockDagInfo") && before.contains(&"getFeeEstimate"), "{before:?}");
    // (Which of the copies of KpfBiState a transaction waiting at the node spends is asked at the moment, where more
    // than one stands, as here: no notification tells it, and a read of it kept would pick a copy taken meanwhile.)
    assert_eq!(after, vec!["getMempoolEntriesByAddresses", "submitTransaction"], "after the reading, nothing asked but which copy is free and the transaction sent: {asked:?}");
    assert!(load().kept >= 4, "the command's reads answered from what was read ahead: {:?}", load());
    // Sent: of DAA 31,100 at 10.2 KAS.
    let sent = st.borrow().sent.clone();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].lock_time, 31_100, "its time, the reading's");
    let stmt = h.objs(&out, "bilateral-statement", 31_110);
    assert_eq!(stmt.len(), 1, "written at the top of the out-dir: the node accepted it");
    let BilateralObj::Statement { st: s, said, .. } = obj_of(&stmt[0]) else { panic!("a statement") };
    assert_eq!(s.t0, 31_100);
    assert_eq!(PosWithdraw::read(&said).unwrap().rows.last().unwrap().a, 1_020_000_000, "at the reading's price");
}

/// What `--next-grid` refuses before it opens anything: a time or a price beside it, no node, a command that makes no
/// statement, a way out that is none, a close by both, a count of logs that is not one a market.
#[test]
fn the_refusals() {
    let mut h = H::new("ng-refused");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12, &["--no-copies"]);
    let (pos, _) = one_183(&mut h, &lib, &market, &a, &b, &funder, 0);
    let log = h.p("oracle.jsonl");
    std::fs::write(&log, feed_line(31_000, "10")).unwrap();
    let run = |w: &[&str]| -> String {
        let mut v: Vec<String> = w.iter().map(|s| s.to_string()).collect();
        v.extend(["--funder", &a].iter().map(|s| s.to_string()));
        kpf_cli::run(&v).expect_err(&w.join(" "))
    };
    for f in [&["--t0", "31100"][..], &["--price", "10"], &["--prices", "10,11"], &["--feed-log", &log]] {
        let mut w = vec!["position", "close", "--position", &pos, "--side", "a", "--next-grid", &log, "--node", "ws://fake:1"];
        w.extend_from_slice(f);
        let err = run(&w);
        assert!(err.starts_with("REFUSED: --next-grid gives the statement its time and its prices") && err.contains(&format!("not with {}", f[0])), "{err}");
    }
    let err = run(&["position", "liquidate", "--position", &pos, "--side", "b", "--next-grid", &log]);
    assert!(err.contains("give --node URL"), "{err}");
    let err = run(&["position", "deposit", "--lib-unchecked", "--registry-unchecked", "--position", &pos, "--side", "a", "--amount", "1", "--next-grid", &log, "--node", "ws://fake:1"]);
    assert!(err.contains("unknown option --next-grid for `position deposit`"), "{err}");
    let err = run(&["position", "exit", "--position", &pos, "--side", "a", "--stop", "9", "--next-grid", &log, "--node", "ws://fake:1"]);
    assert!(err.contains("REFUSED: --next-grid is of a statement") && err.contains("not --stop"), "{err}");
    let err = run(&["position", "close", "--both", "--position", &pos, "--next-grid", &log, "--node", "ws://fake:1"]);
    assert!(err.contains("a close by both"), "{err}");
    let err = run(&["position", "close", "--position", &pos, "--side", "a", "--next-grid", &format!("{log},{log}"), "--node", "ws://fake:1"]);
    assert!(err.contains("REFUSED: --next-grid takes one log a market") && err.contains("its legs are of 1 market(s), and 2 log(s) are given"), "{err}");
    let err = run(&["position", "close", "--position", &pos, "--side", "a", "--next-grid", &h.p("none.jsonl"), "--node", "ws://fake:1"]);
    assert!(err.starts_with("--next-grid ") && err.contains("none.jsonl"), "{err}");
}

// ------------------------------------------------------------------------------------------- the node

/// The node: its DAA score goes up by one each time it is waited on, to `end`; it answers the outputs of a table by
/// address, a fee estimate, and keeps what is sent to it.
struct Shared {
    daa: u64,
    end: u64,
    outputs: BTreeMap<String, Vec<Value>>,
    sent: Vec<Transaction>,
}

struct FakeNode {
    st: Rc<RefCell<Shared>>,
    incoming: VecDeque<String>,
    /// What it was asked, each with whether the feed's new reading was written by then.
    asked: Arc<Mutex<Vec<(String, bool)>>>,
    line: Arc<AtomicBool>,
}

impl Wire for FakeNode {
    fn send(&mut self, text: &str) -> Result<(), String> {
        let v: Value = serde_json::from_str(text).unwrap();
        let m = v["method"].as_str().unwrap().to_string();
        self.asked.lock().unwrap().push((m.clone(), self.line.load(Ordering::SeqCst)));
        let mut st = self.st.borrow_mut();
        let p = match m.as_str() {
            "getBlockDagInfo" => json!({"network": "testnet-10", "virtualDaaScore": st.daa, "sink": "c0"}),
            "getUtxosByAddresses" => {
                let mut entries = vec![];
                for a in v["params"]["addresses"].as_array().unwrap() {
                    entries.extend(st.outputs.get(a.as_str().unwrap()).cloned().unwrap_or_default());
                }
                json!({ "entries": entries })
            }
            "subscribe" | "unsubscribe" => json!({"id": 1}),
            "getMempoolEntriesByAddresses" => json!({"entries": []}),
            "getFeeEstimate" => json!({"estimate": {"priorityBucket": {"feerate": 1.0, "estimatedSeconds": 0.5}, "normalBuckets": [], "lowBuckets": []}}),
            "submitTransaction" => {
                let tx = kpf_protocol::tx::tx_from_rpc_json(&v["params"]["transaction"]).unwrap();
                let id = tx.id().to_string();
                st.sent.push(tx);
                json!({ "transactionId": id })
            }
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
        Ok(Some(json!({"method": "virtualDaaScoreChangedNotification", "params": {"VirtualDaaScoreChanged": {"virtualDaaScore": st.daa}}}).to_string()))
    }
}

/// `kpf` run in this process against the node of `st`.
fn run_args(args: Vec<String>, st: Rc<RefCell<Shared>>, asked: Arc<Mutex<Vec<(String, bool)>>>, line: Arc<AtomicBool>) -> Result<(), String> {
    load_reset();
    set_test_wire(Some(Box::new(move |_| Ok(Box::new(FakeNode { st: st.clone(), incoming: VecDeque::new(), asked: asked.clone(), line: line.clone() }) as Box<dyn Wire>))));
    let r = kpf_cli::run(&args);
    set_test_wire(None);
    kpf_cli::node::WsTransport::forget();
    r
}

/// The outputs under a covenant that stand after `txs`, in order, by address, as the node lists them.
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

fn tx_in(dir: &str) -> Transaction {
    let f = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).find(|p| p.to_string_lossy().ends_with("-tx.json")).expect("a transaction's file");
    let v: Value = serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap();
    kpf_protocol::tx::tx_from_rpc_json(&v["transaction"]).unwrap()
}

// ------------------------------------------------------------------------------------------- the harness

fn obj_of(f: &str) -> BilateralObj {
    BilateralObj::decode(&kpf_protocol::error::from_hex(read(f)["bilateral"].as_str().unwrap()).unwrap()).unwrap()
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
    fn market(&mut self, out: &str, feed_name: &str, def: &str) -> String {
        let funder = self.p("funder.key.json");
        let committee = self.p("committee.json");
        if !std::path::Path::new(&committee).exists() {
            self.build(&funder, &["committee", "create", "--daa", "30000", "--out", &committee]);
        }
        let feed = self.p(feed_name);
        std::fs::write(&feed, def).unwrap();
        let market = self.p(out);
        self.ok(&["market", "create", "--committee", &committee, "--feed", &feed, "--out", &market]);
        market
    }
    fn lib(&mut self, funder: &str, anchors: usize, more: &[&str]) -> Lib {
        let n = anchors.to_string();
        let mut args = vec!["library", "create", "--form", "bilateral", "--anchors", &n];
        args.extend_from_slice(more);
        let (dir, out) = self.build(funder, &args);
        let txs: Vec<String> = out.lines().filter_map(|l| l.strip_prefix("written: ")).filter(|f| f.ends_with("-tx.json")).map(String::from).collect();
        let anchors_files = self.objs(&dir, "bilateral-anchor", 30_050);
        Lib { dir, genesis: txs[0].clone(), registry: txs[1].clone(), anchors: anchors_files }
    }
    fn funding_at(&mut self, kas: u64, daa: u64) -> String {
        self.n += 1;
        let txid = format!("{:064x}", 0xe31_0000u64 + self.n as u64);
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
        let mut all: Vec<PathBuf> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).filter(|p| p.to_string_lossy().ends_with(&want)).collect();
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

fn read(f: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap()
}

const FEED: &str = "kpf feed definition v1\nquantity: example underlying\nunit: KAS per whole unit\nsources: median of three named public sources\ntime: the price at the DAA score t0, mapped to the accepting block's timestamp\nsessions: always open\n";
