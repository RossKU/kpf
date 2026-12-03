//! The watch's loop listening on one connection (docs/DESIGN-STEP3-OFFERED.md, "Listening on one connection"), run in
//! this process against a node of a script (`node::set_test_wire`): no socket is opened, no node is used. The folder is
//! made at the command line as `auditT35_cli.rs` makes it (its harness, copied): a bilateral position of A and B.
//!
//! What is measured: the requests of an idle hour (36,000 DAA scores notified, no output changed) by method, against
//! the loop that polls every two seconds; and that a notification of the position's output starts a round that reads
//! it at once.

use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::process::Command;
use std::rc::Rc;
use std::time::Duration;

use kpf_cli::files::ObjFile;
use kpf_cli::node::{load, load_line, load_reset, set_test_wire, Wire};
use kpf_protocol::network::{p2pk_address, p2sh_address, Network};
use serde_json::{json, Value};

const KAS: u64 = 100_000_000;

/// The node: its DAA score goes up by one each time the loop waits for a notification, to `end`; it answers from a
/// table of outputs by address. `touch` notifies a change of an address's outputs once, at a score.
struct Shared {
    daa: u64,
    end: u64,
    outputs: BTreeMap<String, Vec<Value>>,
    touch: Vec<(u64, String)>,
    sent: Vec<Value>,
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
            "getFeeEstimate" => json!({"estimate": {"priorityBucket": {"feerate": 700.4, "estimatedSeconds": 0.9}, "normalBuckets": [{"feerate": 400.0, "estimatedSeconds": 4.0}], "lowBuckets": [{"feerate": 115.0, "estimatedSeconds": 900.0}]}}),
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
        if let Some(k) = st.touch.iter().position(|(at, _)| *at == d) {
            let (_, a) = st.touch.remove(k);
            self.incoming.push_back(json!({"method": "utxosChangedNotification", "params": {"UtxosChanged": {"added": [], "removed": [{"address": a, "outpoint": {"transactionId": "00", "index": 0}, "utxoEntry": {"amount": 1}}]}}}).to_string());
        }
        Ok(Some(json!({"method": "virtualDaaScoreChangedNotification", "params": {"VirtualDaaScoreChanged": {"virtualDaaScore": d}}}).to_string()))
    }
}

/// A position of A (long) and B (short) in a folder, the funder C's key, a feed log, the library's folder.
struct Made {
    h: H,
    w: String,
    a: String,
    b: String,
    c: String,
    market: String,
    feed: String,
    lib: String,
    position: String,
}

fn made(tag: &str) -> Made {
    let mut h = H::new(tag);
    let (funder, a, b, c) = (h.key("funder"), h.key("a"), h.key("b"), h.key("c"));
    let genesis = h.p("committee.json");
    h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &genesis]);
    let market = h.market("1", FEED, &genesis, &[]);
    let lib = h.lib(&funder, 4);
    let place = h.obj(&lib.dir, "script-KpfOrderPlace", 30_050);
    let mat = h.obj(&lib.dir, "script-KpfOrderMatch", 30_050);
    let order = |h: &mut H, who: &str, way: &str, k: usize| -> String {
        let (dd, _) = h.build(who, &["order", "place", "--direction", way, "--market", &market, "--units", "1", "--price", "10", "--margin", "40", "--anchor", &lib.anchors[k], "--registry", &lib.registry, "--script", &place]);
        h.obj(&dd, "bilateral-order", 30_100 + 10 * k as u64)
    };
    let lo = order(&mut h, &a, "long", 0);
    let so = order(&mut h, &b, "short", 1);
    let (dd, _) = h.build(&funder, &["order", "match", "--long", &lo, "--short", &so, "--script", &mat, "--daa", "30500"]);
    let pos = h.obj(&dd, "bilateral-position", 30_600);
    let w = h.p("watch");
    std::fs::create_dir_all(&w).unwrap();
    let position = format!("{w}/position.json");
    std::fs::copy(&pos, &position).unwrap();
    let feed = h.p("feed.log");
    std::fs::write(&feed, format!("{}\n", json!({"tick": 31000, "t": 1_700_000_000_000u64, "p": 10}))).unwrap();
    Made { h, w, a, b, c, market, feed, lib: lib.dir, position }
}

/// The table of the node: the position's output at its address, and one coin of the funder's.
fn outputs(m: &Made) -> (BTreeMap<String, Vec<Value>>, String) {
    let o = ObjFile::load(&m.position).unwrap();
    let at = p2sh_address(&o.redeem, Network::Testnet10);
    let pos = json!({"address": at, "outpoint": {"transactionId": o.op.transaction_id.to_string(), "index": o.op.index}, "utxoEntry": {"amount": o.amount, "blockDaaScore": 30_600, "covenantId": o.covenant_id.to_string()}});
    let key = kpf_cli::keys::party(&m.c, Network::Testnet10).unwrap();
    let me = p2pk_address(&key, Network::Testnet10);
    let coin = json!({"address": me, "outpoint": {"transactionId": format!("{:064x}", 0x5151u64), "index": 0}, "utxoEntry": {"amount": 1_000 * KAS, "blockDaaScore": 30_000}});
    let mut t = BTreeMap::new();
    t.insert(at.clone(), vec![pos]);
    t.insert(me, vec![coin]);
    // (The library's copies, where the commands the loop runs find them.)
    for f in std::fs::read_dir(&m.lib).unwrap().map(|e| e.unwrap().path()) {
        if !f.to_string_lossy().contains("-script-") {
            continue;
        }
        let o = ObjFile::load(&f.display().to_string()).unwrap();
        let a = p2sh_address(&o.redeem, Network::Testnet10);
        t.entry(a.clone()).or_insert_with(Vec::new).push(json!({"address": a, "outpoint": {"transactionId": o.op.transaction_id.to_string(), "index": o.op.index}, "utxoEntry": {"amount": o.amount, "blockDaaScore": 30_050, "covenantId": o.covenant_id.to_string()}}));
    }
    (t, at)
}

fn listen_args(m: &Made, more: &[&str]) -> Vec<String> {
    let feed = format!("{}={}", m.market, m.feed);
    let mut v: Vec<String> = ["executor", "run", "--dir", &m.w, "--keys", &m.a, "--listen", "--node", "ws://fake:1", "--feed-log", &feed, "--bond-max", "1", "--scripts", &m.lib, "--funder", &m.c, "--out-dir", &m.w].iter().map(|s| s.to_string()).collect();
    v.extend(more.iter().map(|s| s.to_string()));
    v
}

fn run_on(m: &Made, st: Rc<RefCell<Shared>>, more: &[&str]) -> Result<(), String> {
    run_args(listen_args(m, more), st)
}

fn run_args(args: Vec<String>, st: Rc<RefCell<Shared>>) -> Result<(), String> {
    load_reset();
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
    kpf_cli::node::WsTransport::forget();
    r
}

/// An idle hour: 36,000 DAA scores notified and no output changed. The loop asks the node at its first round and at
/// each slow round of 600 DAA (60 in the hour), four calls each: the copies' outputs and the chain's newest block (the
/// cursor kept at the present, review T36-1), the watched outputs, the funder's coins; the present is the score
/// notified. Between rounds nothing is asked. The loop that polls every two seconds asked three calls a round, 1,800
/// rounds an hour.
#[test]
fn an_idle_hour_of_the_loop_listening_is_sixty_slow_rounds() {
    let m = made("idle");
    let (table, _) = outputs(&m);
    let st = Rc::new(RefCell::new(Shared { daa: 31_000, end: 31_000 + 36_000, outputs: table, touch: vec![], sent: vec![] }));
    run_on(&m, st.clone(), &[]).unwrap();
    let l = load();
    println!("an idle hour, listening: {}", load_line());
    let req = |k: &str| l.requests.get(k).copied().unwrap_or(0);
    assert_eq!(l.connections, 1, "one connection");
    assert_eq!(req("subscribe"), 2, "the DAA score, then the two addresses");
    assert_eq!(req("getBlockDagInfo"), 1 + 60, "the network checked once, and the chain's newest block each round");
    assert_eq!(req("getUtxosByAddresses"), 3 * 60, "the copies, the watched outputs, the funder's coins, each round");
    assert_eq!(l.requests.values().sum::<u64>(), 243, "{:?}", l.requests);
    assert_eq!(l.notes.get("virtualDaaScoreChanged"), Some(&36_000));
    // The cursor is at the present, and the load's line is in the folder.
    let cur: Value = serde_json::from_str(&std::fs::read_to_string(format!("{}/watch-cursor.json", m.w)).unwrap()).unwrap();
    assert!(cur["hash"].as_str().unwrap().starts_with("sink"), "the cursor kept at the present");
    assert!(std::fs::read_to_string(format!("{}/node-load.txt", m.w)).unwrap().starts_with("node load: 1 connection(s) opened"));
    drop(m.h);
}

/// The loop that polls (`--loop 1 --rounds 3`, no `--listen`), on the same node, for the table's "before": five calls a
/// round (the present, the copies' outputs and the chain's newest block for the cursor, the watched outputs, the
/// funder's coins), where it asked three before review T36-1 kept the cursor at the present.
#[test]
fn the_loop_that_polls_asks_five_calls_a_round() {
    let m = made("poll");
    let (table, _) = outputs(&m);
    let st = Rc::new(RefCell::new(Shared { daa: 31_000, end: 31_000, outputs: table, touch: vec![], sent: vec![] }));
    let mut args = listen_args(&m, &["--loop", "1", "--rounds", "3"]);
    args.retain(|x| x != "--listen");
    run_args(args, st).unwrap();
    let l = load();
    println!("three rounds, polling: {}", load_line());
    assert_eq!(l.requests.values().sum::<u64>(), 1 + 3 * 5, "{:?}", l.requests);
    assert_eq!(l.notes.values().sum::<u64>(), 0);
}

/// A change of the watched position's output, notified, starts a round at once (its DAA the one it came at), which
/// reads the chain; a change of an address it does not watch starts none.
#[test]
fn a_notified_change_of_the_watched_output_starts_a_round_at_once() {
    let m = made("touch");
    let (table, at) = outputs(&m);
    let st = Rc::new(RefCell::new(Shared { daa: 31_000, end: 31_300, outputs: table, touch: vec![(31_100, "kaspatest:qnobody".into()), (31_200, at)], sent: vec![] }));
    run_on(&m, st.clone(), &[]).unwrap();
    let l = load();
    // The first round and the one at 31,200: two readings of the chain (two calls of the chain's newest block and
    // three lists each), and none at 31,100.
    assert_eq!(l.requests.get("getBlockDagInfo"), Some(&(1 + 2)), "{:?}", l.requests);
    let sent = st.borrow().sent.clone();
    let lists = sent.iter().filter(|v| v["method"] == "getUtxosByAddresses").count();
    assert_eq!(lists, 3 + 2, "the first round's three lists, then the copies and the watched outputs (the coins not again)");
    drop(m.h);
}

/// B's close alone of the grid time 31,000 at 20 KAS a unit (the feed reads 10: a lie), landed at `landed`, in the
/// watch's folder in place of the position; the node's table lists it.
fn a_lie(m: &mut Made, landed: u64) -> (String, BTreeMap<String, Vec<Value>>) {
    let state = m.h.obj(&m.lib, "script-KpfBiState", 30_050);
    let (dd, _) = m.h.build_at(&m.b, 31_000, &["position", "close", "--position", &m.position, "--side", "b", "--t0", "31000", "--price", "20", "--force", "--script", &state]);
    let close = m.h.obj(&dd, "bilateral-statement", landed);
    let (mut table, pos_at) = outputs(m);
    table.remove(&pos_at);
    std::fs::remove_file(&m.position).unwrap();
    let path = format!("{}/close.json", m.w);
    std::fs::copy(&close, &path).unwrap();
    let o = ObjFile::load(&path).unwrap();
    let at = p2sh_address(&o.redeem, Network::Testnet10);
    table.insert(at.clone(), vec![json!({"address": at, "outpoint": {"transactionId": o.op.transaction_id.to_string(), "index": o.op.index}, "utxoEntry": {"amount": o.amount, "blockDaaScore": landed, "covenantId": o.covenant_id.to_string()}})]);
    (path, table)
}

fn watch_state(m: &Made) -> Value {
    serde_json::from_str(&std::fs::read_to_string(format!("{}/watch-state.json", m.w)).unwrap()).unwrap()
}

/// Review T36-6 b. The loop judges B's close WRONG at its grid time (its bond, 8 KAS, above `--bond-max 1`: not
/// disputed) and keeps the verdict in its state. The feed's log is rotated (no reading at 31,000 any more); a round
/// after the dispute period cannot judge it again, and does not apply it: "judged so in an earlier round". Before: the
/// verdict lived one round, and the second round applied the lie.
#[test]
fn t36_6_b_a_wrong_verdict_is_kept_across_rounds() {
    let mut m = made("wrong");
    a_lie(&mut m, 31_010);
    let coins = m.h.funding_at(1_000, 31_000);
    let feed = format!("{}={}", m.market, m.feed);
    let round = |m: &Made, daa: &str| m.h.ok(&["executor", "run", "--dir", &m.w, "--watch-for", &m.a, "--bond-max", "1", "--scripts", &m.lib, "--daa", daa, "--rounds", "1", "--funder", &m.c, "--funding", &coins, "--out-dir", &m.w, "--feed-log", &feed]);
    let first = round(&m, "31020");
    assert!(first.contains("WRONG: a close alone (kind 4) by side B of DAA 31000") && first.contains("not disputed: its bond is 8 KAS, above --bond-max 1 KAS"), "{first}");
    assert_eq!(watch_state(&m)["wrong"].as_array().map(Vec::len), Some(1), "the verdict kept");
    std::fs::write(&m.feed, format!("{}\n", json!({"tick": 31600, "t": 1_700_000_000_000u64, "p": 10}))).unwrap();
    let later = round(&m, "31700");
    assert!(later.contains("has no reading at the grid time 31000"), "{later}");
    assert!(later.contains("not applied: ") && later.contains("judged so in an earlier round, and kept (review T36-6)") && !later.contains("== statement apply"), "{later}");
}

/// Review T36-2. B's close landed late (its time 31,000, its max delay 100, landed at 31,200). The delegate's loop voids
/// it: the counterparty's late statement holds the position against the watched key, so the void asks the node's fee
/// estimate (priced on the mass a block counts, held to --fee-max). The node takes it but it never lands: after three
/// rounds the state counts them, and the round alarms.
#[test]
fn t36_2_the_void_of_a_counterpartys_late_statement_is_priced_and_one_that_does_not_land_is_said() {
    let mut m = made("void");
    let (_, table) = a_lie(&mut m, 31_200);
    let st = Rc::new(RefCell::new(Shared { daa: 31_300, end: 31_360, outputs: table, touch: vec![], sent: vec![] }));
    let feed = format!("{}={}", m.market, m.feed);
    let args: Vec<String> = ["executor", "run", "--dir", &m.w, "--watch-for", &m.a, "--listen", "--resync-daa", "10", "--node", "ws://fake:1", "--feed-log", &feed, "--bond-max", "1", "--scripts", &m.lib, "--funder", &m.c, "--out-dir", &m.w, "--submit"].iter().map(|s| s.to_string()).collect();
    run_args(args, st.clone()).unwrap();
    let sent = st.borrow().sent.clone();
    let asked: Vec<&str> = sent.iter().filter_map(|v| v["method"].as_str()).collect();
    let first_void = asked.iter().position(|x| *x == "submitTransaction").expect("a void sent");
    assert!(asked[..first_void].contains(&"getFeeEstimate"), "priced at the node's estimate: {asked:?}");
    let voided = watch_state(&m)["voided"].clone();
    assert!(voided[0]["rounds"].as_u64().unwrap() >= 3, "{voided}");
}

/// Review T36-7 (and T36-3's looking in later rounds). B's close at 20 KAS lands in time (31,010); the delegate's loop
/// disputes it (its bond 8 KAS, within --bond-max 20), and keeps the dispute in its state. The dispute never lands
/// (the node's table never lists it). Past the last time to dispute, a round kills it: the dispute's own coin spent back
/// to the funder, one input, at no less than the rate the dispute paid. Its state keeps nothing after.
#[test]
fn t36_7_a_dispute_that_did_not_land_by_the_last_time_to_dispute_is_killed() {
    let mut m = made("dispute");
    let (_, table) = a_lie(&mut m, 31_010);
    let key = kpf_cli::keys::party(&m.c, Network::Testnet10).unwrap();
    let coin = table[&p2pk_address(&key, Network::Testnet10)][0].clone();
    let st = Rc::new(RefCell::new(Shared { daa: 31_020, end: 31_800, outputs: table, touch: vec![], sent: vec![] }));
    let feed = format!("{}={}", m.market, m.feed);
    let args: Vec<String> = ["executor", "run", "--dir", &m.w, "--watch-for", &m.a, "--listen", "--node", "ws://fake:1", "--feed-log", &feed, "--bond-max", "20", "--scripts", &m.lib, "--funder", &m.c, "--out-dir", &m.w, "--submit"].iter().map(|s| s.to_string()).collect();
    run_args(args, st.clone()).unwrap();
    let sent = st.borrow().sent.clone();
    let subs: Vec<kaspa_consensus_core::tx::Transaction> = sent.iter().filter(|v| v["method"] == "submitTransaction").map(|v| kpf_protocol::tx::tx_from_rpc_json(&v["params"]["transaction"]).unwrap()).collect();
    assert!(subs.len() >= 2, "a dispute and its kill: {}", subs.len());
    let kill = subs.last().unwrap();
    let coin_txid = coin["outpoint"]["transactionId"].as_str().unwrap().to_string();
    assert_eq!((kill.inputs.len(), kill.inputs[0].previous_outpoint.transaction_id.to_string(), kill.outputs.len()), (1, coin_txid.clone(), 1), "the kill spends the dispute's coin alone, back to the funder");
    assert!(subs[0].inputs.iter().any(|i| i.previous_outpoint.transaction_id.to_string() == coin_txid), "the dispute was funded by that coin");
    assert_eq!(watch_state(&m)["unwaited"].as_array().map(Vec::len), Some(0), "nothing kept after the kill");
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
    registry: String,
    anchors: Vec<String>,
}
impl H {
    fn new(tag: &str) -> H {
        let dir = std::env::temp_dir().join(format!("kpf-listen-cli-{tag}-{}", std::process::id()));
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
        Lib { dir, registry: txs[1].clone(), anchors: anchors_files }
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
