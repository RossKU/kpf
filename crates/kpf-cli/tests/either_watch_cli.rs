//! A reserve on either side, followed (docs/DESIGN-RESERVE-EITHER-SIDE.md, section 9; its "As built", next: the loop,
//! the watch and the Indexer). The chain is built at the command line (dry runs) as one consistent chain, each
//! transaction spending the copies and anchors the one before wrote: A opens a reserve, places an order behind it; B
//! places an order in the position taking a side behind; they are matched, A's reserve taking the leg; B closes at 7
//! KAS a unit while the market is at 10 (a lie: undisputed, A's reserve pays B what it does not owe).
//!
//! The Indexer (`registry sync`, against a node of a script: `node::set_test_wire`) rebuilds every object from the
//! chain: the reserve opened and after its take, the two orders, the position, the statement. A's delegate, begun from
//! that folder, judges the close WRONG at its price and disputes it; nobody answers, and the point lapses: the position
//! again. Then B closes at the market's price, once its time after the lie came: A's delegate finds it the rule's,
//! applies it once it stood (one left unapplied holds the position), and applies its note to A's reserve, which pays
//! B's gain of 10 KAS.

use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::process::Command;
use std::rc::Rc;
use std::time::Duration;

use kaspa_consensus_core::tx::Transaction;
use kpf_cli::node::{load_reset, set_test_wire, Wire};
use kpf_protocol::network::{spk_address, Network};
use serde_json::{json, Value};

const KAS: u64 = 100_000_000;

struct Shared {
    daa: u64,
    end: u64,
    sink: String,
    outputs: BTreeMap<String, Vec<Value>>,
    chain: BTreeMap<String, Value>,
    blocks: BTreeMap<String, Value>,
}

struct FakeNode {
    st: Rc<RefCell<Shared>>,
    incoming: VecDeque<String>,
}

impl Wire for FakeNode {
    fn send(&mut self, text: &str) -> Result<(), String> {
        let v: Value = serde_json::from_str(text).unwrap();
        let st = self.st.borrow();
        let p = match v["method"].as_str().unwrap() {
            "getBlockDagInfo" => json!({"network": "testnet-10", "virtualDaaScore": st.daa, "sink": st.sink}),
            "getSinkBlueScore" => json!({"blueScore": st.daa}),
            "getUtxosByAddresses" => {
                let mut entries = vec![];
                for a in v["params"]["addresses"].as_array().unwrap() {
                    entries.extend(st.outputs.get(a.as_str().unwrap()).cloned().unwrap_or_default());
                }
                json!({ "entries": entries })
            }
            "subscribe" | "unsubscribe" => json!({"id": 1}),
            "getMempoolEntriesByAddresses" => json!({"entries": []}),
            "getVirtualChainFromBlock" => st.chain.get(v["params"]["startHash"].as_str().unwrap()).cloned().unwrap_or_else(|| json!({"acceptedTransactionIds": [], "addedChainBlockHashes": []})),
            "getBlock" => {
                let h = v["params"]["hash"].as_str().unwrap();
                st.blocks.get(h).cloned().unwrap_or_else(|| json!({"block": {"header": {"daaScore": 0}, "verboseData": {"mergeSetBluesHashes": [], "mergeSetRedsHashes": []}, "hash": h}}))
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

fn answer(added: &[(&str, &[Transaction])]) -> Value {
    json!({
        "removedChainBlockHashes": [],
        "addedChainBlockHashes": added.iter().map(|(h, _)| *h).collect::<Vec<_>>(),
        "acceptedTransactionIds": added.iter().map(|(h, t)| json!({"acceptingBlockHash": h, "acceptedTransactionIds": t.iter().map(|x| x.id().to_string()).collect::<Vec<_>>()})).collect::<Vec<_>>(),
    })
}

fn block(blocks: &mut BTreeMap<String, Value>, c: &str, daa: u64, txs: &[Transaction]) {
    let bodies: Vec<Value> = txs
        .iter()
        .map(|t| {
            let mut v = kpf_protocol::tx::rpc_json(t);
            v["verboseData"] = json!({ "transactionId": t.id().to_string() });
            v
        })
        .collect();
    blocks.insert(c.to_string(), json!({"block": {"header": {"daaScore": daa}, "verboseData": {"mergeSetBluesHashes": [format!("m-{c}")], "mergeSetRedsHashes": []}}}));
    blocks.insert(format!("m-{c}"), json!({"block": {"transactions": bodies}}));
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

fn files(dir: &str, kind: &str) -> Vec<String> {
    let want = format!("-{kind}.json");
    let mut v: Vec<String> = std::fs::read_dir(dir).map(|rd| rd.map(|e| e.unwrap().path().display().to_string()).filter(|p| p.ends_with(&want)).collect()).unwrap_or_default();
    v.sort();
    v
}

#[test]
fn a_lie_on_a_position_with_a_side_behind_is_read_from_the_chain_and_disputed() {
    let mut h = H::new("watch");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market();
    let lib = h.lib(&funder, 4);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let mut chain: Vec<Transaction> = vec![];
    // A's reserve, its order behind it, B's order in the position taking a side behind, the match with A's take.
    let (d, _) = h.build(&a, &["reserve", "open", "--form", "bilateral", "--market", &market, "--held", "300", "--lib", &lib.genesis, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &s(&h, "KpfResOpenBilateral")]);
    chain.push(tx_in(&d));
    let ra = h.obj(&d, "either-reserve", 31_000);
    let (d, _) = h.build(&a, &["order", "place", "--reserve", &ra, "--direction", "long", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlaceBehind")]);
    chain.push(tx_in(&d));
    let long = h.obj(&d, "either-order", 31_000);
    let place2 = h.obj(&d, "script-KpfOrderPlaceBehind", 31_000);
    let (d, _) = h.build(&b, &["order", "place", "--takes-behind", "--margin", "20", "--direction", "short", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[2], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &place2]);
    chain.push(tx_in(&d));
    let short = h.obj(&d, "either-order", 31_000);
    let takes = h.objs(&lib.dir, "script-KpfResTakeLeg", 30_050);
    let (d, out) = h.build(&funder, &["order", "match", "--long", &long, "--short", &short, "--reserve", &ra, "--take", &takes[0], "--script", &s(&h, "KpfOrderMatchBehind")]);
    assert!(out.contains("a position of 249 bytes"), "{out}");
    chain.push(tx_in(&d));
    let pos = h.obj(&d, "either-position", 31_000);
    let ra2 = h.obj(&d, "either-reserve", 31_000);
    // B closes at 7 KAS a unit: the market is at 10.
    let (d, out) = h.build(&b, &["position", "close", "--position", &pos, "--side", "b", "--price", "7", "--t0", "31000", "--script", &s(&h, "KpfBiStateBehind")]);
    assert!(out.contains("the end at 7 KAS"), "{out}");
    chain.push(tx_in(&d));
    let state_copy = h.obj(&d, "script-KpfBiStateBehind", 31_000);
    // The Indexer, begun at the present before the chain, then reading it in one block.
    let genesis_txs: Vec<(Transaction, u64)> = [&lib.genesis, &lib.registry].iter().map(|f| {
        let v: Value = serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap();
        (kpf_protocol::tx::tx_from_rpc_json(&v["transaction"]).unwrap(), 30_050)
    }).collect();
    let d2 = h.p("registry");
    let sync: Vec<String> = ["registry", "sync", "--dir", &d2, "--lib", &lib.genesis, "--registry", &lib.registry, "--market", &market, "--node", "ws://fake:1"].iter().map(|s| s.to_string()).collect();
    let st = Rc::new(RefCell::new(Shared { daa: 30_900, end: 30_910, sink: "c0".into(), outputs: standing(&genesis_txs), chain: BTreeMap::new(), blocks: BTreeMap::new() }));
    run_args(sync.clone(), st).unwrap();
    let mut all = genesis_txs.clone();
    all.extend(chain.iter().map(|t| (t.clone(), 31_000)));
    let mut blocks = BTreeMap::new();
    block(&mut blocks, "c1", 31_000, &chain);
    let st = Rc::new(RefCell::new(Shared { daa: 31_010, end: 31_020, sink: "c1".into(), outputs: standing(&all), chain: [("c0".to_string(), answer(&[("c1", chain.as_slice())]))].into_iter().collect(), blocks }));
    run_args(sync, st).unwrap();
    let redeem = |f: &str| read(f)["redeem"].clone();
    // Every object rebuilt from the chain: the reserve after its take, the statement; the orders, the position and the
    // reserve as opened spent; the match a trade.
    let reserves = files(&d2, "either-reserve");
    assert_eq!(reserves.len(), 1, "{reserves:?}");
    assert_eq!(redeem(&reserves[0]), redeem(&ra2), "the reserve after its take, as the match wrote it");
    let stated = files(&d2, "either-statement");
    assert_eq!(stated.len(), 1, "the lie, rebuilt: {stated:?}");
    assert_eq!(files(&format!("{d2}/spent"), "either-order").len(), 2);
    assert_eq!(files(&format!("{d2}/spent"), "either-position").len(), 1);
    assert_eq!(files(&format!("{d2}/spent"), "either-reserve").len(), 1, "the reserve as opened");
    let trades = std::fs::read_to_string(format!("{d2}/trades.jsonl")).unwrap();
    assert_eq!(trades.lines().count(), 1, "{trades}");
    // A's delegate, begun from the Indexer's folder, at DAA 31,020: the close is WRONG at its price; disputed.
    let w = h.p("watch");
    std::fs::create_dir_all(&w).unwrap();
    let feed = h.p("feed.log");
    std::fs::write(&feed, format!("{}\n", json!({"tick": 31000, "t": 1_700_000_000_000u64, "p": 10}))).unwrap();
    let feed_arg = format!("{market}={feed}");
    let coins = h.funding_at(1_000, 30_000);
    let round = |h: &H, who: &str, daa: &str, from: Option<&str>| -> String {
        let mut v = vec!["executor", "run", "--dir", &w, "--watch-for", who, "--bond-max", "100", "--scripts", &lib.dir, "--daa", daa, "--rounds", "1", "--funder", &funder, "--funding", &coins, "--out-dir", &w, "--feed-log", &feed_arg];
        if let Some(f) = from {
            v.extend(["--begin-from", f]);
        }
        h.ok(&v)
    };
    let out = round(&h, &a, "31020", Some(&d2));
    assert!(out.contains("WRONG: a close alone (kind 4) by side B of DAA 31000 on a position with a side behind") && out.contains("dispute: the point 2"), "{out}");
    let pointed = files(&format!("{w}/dry-run"), "either-pointed");
    assert_eq!(pointed.len(), 1, "the dispute's file: {out}");
    // Nobody answers its price: past the dispute period the point lapses, the position again.
    let landed = format!("{w}/{}", PathBuf::from(&pointed[0]).file_name().unwrap().to_string_lossy());
    let mut v = read(&pointed[0]);
    v["daa"] = json!(31_030);
    std::fs::write(&landed, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    for f in files(&w, "either-statement") {
        std::fs::rename(&f, format!("{w}/spent/{}", PathBuf::from(&f).file_name().unwrap().to_string_lossy())).unwrap();
    }
    let out = round(&h, &a, "31700", None);
    assert!(out.contains("lapse: nobody answered the point 2"), "{out}");
    let again = files(&format!("{w}/dry-run"), "either-position");
    assert_eq!(again.len(), 1, "the position again: {out}");
    // B closes at the market's price, 9 KAS a unit at 33,700 (its time after the lie: 33,601): it stands its dispute period, and A's own loop applies
    // it (the counterparty's too: one left unapplied holds the position), then applies its note to A's reserve.
    let landed_at = |src: &str, daa: u64, to: &str| -> String {
        let mut v = read(src);
        v["daa"] = json!(daa);
        let p = format!("{to}/{}", PathBuf::from(src).file_name().unwrap().to_string_lossy());
        std::fs::write(&p, serde_json::to_string_pretty(&v).unwrap()).unwrap();
        p
    };
    let pos2 = landed_at(&again[0], 31_710, &h.p(""));
    let (d, out) = h.build(&b, &["position", "close", "--position", &pos2, "--side", "b", "--price", "9", "--t0", "33700", "--script", &state_copy]);
    assert!(out.contains("the end at 9 KAS"), "{out}");
    let st2 = h.obj(&d, "either-statement", 33_710);
    std::fs::rename(&landed, format!("{w}/spent/lapsed-pointed.json")).unwrap();
    landed_at(&st2, 33_710, &w);
    std::fs::write(&feed, format!("{}\n{}\n", json!({"tick": 31000, "t": 1_700_000_000_000u64, "p": 10}), json!({"tick": 33700, "t": 1_700_000_270_000u64, "p": 9}))).unwrap();
    let out = round(&h, &a, "33800", None);
    assert!(!out.contains("WRONG"), "the close at the market's price is the rule's: {out}");
    let out = round(&h, &a, "34400", None);
    assert!(out.contains("apply: ") && out.contains("stood its dispute period: its note of reserve"), "{out}");
    let notes = files(&format!("{w}/dry-run"), "either-note");
    assert_eq!(notes.len(), 1, "the end's note: {out}");
    for f in files(&w, "either-statement") {
        std::fs::rename(&f, format!("{w}/spent/{}", PathBuf::from(&f).file_name().unwrap().to_string_lossy())).unwrap();
    }
    landed_at(&notes[0], 34_410, &w);
    let out = round(&h, &a, "34500", None);
    assert!(out.contains("apply-note: ") && out.contains("it pays 10 KAS"), "B's gain, 1 KAS a unit of 10, paid from A's reserve: {out}");
    let after = files(&format!("{w}/dry-run"), "either-reserve");
    assert_eq!(after.len(), 1, "A's reserve after the note: {out}");
    assert_eq!(read(&after[0])["held"], json!(29_080_000_000u64), "300 KAS held, 0.8 KAS of the note in (its least less the applier's), 10 KAS paid to B");
    drop(h);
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
        let dir = std::env::temp_dir().join(format!("kpf-either-watch-{tag}-{}", std::process::id()));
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
    fn market(&mut self) -> String {
        let funder = self.p("funder.key.json");
        let committee = self.p("committee.json");
        self.build(&funder, &["committee", "create", "--daa", "30000", "--out", &committee]);
        let feed = self.p("feed.txt");
        std::fs::write(&feed, FEED).unwrap();
        let market = self.p("market.json");
        self.ok(&["market", "create", "--committee", &committee, "--feed", &feed, "--out", &market]);
        market
    }
    fn lib(&mut self, funder: &str, anchors: usize) -> Lib {
        let n = anchors.to_string();
        let (dir, out) = self.build(funder, &["library", "create", "--form", "bilateral", "--anchors", &n]);
        let txs: Vec<String> = out.lines().filter_map(|l| l.strip_prefix("written: ")).filter(|f| f.ends_with("-tx.json")).map(String::from).collect();
        let anchors_files = self.objs(&dir, "bilateral-anchor", 30_050);
        Lib { dir, genesis: txs[0].clone(), registry: txs[1].clone(), anchors: anchors_files }
    }
    fn funding_at(&mut self, kas: u64, daa: u64) -> String {
        self.n += 1;
        let txid = format!("{:064x}", 0xe18_0000u64 + self.n as u64);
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
        self.objs(dir, kind, daa).first().unwrap_or_else(|| panic!("no {kind} in {dir}")).clone()
    }
}

fn read(f: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap()
}

const FEED: &str = "kpf feed definition v1\nquantity: example underlying\nunit: KAS per whole unit\nsources: median of three named public sources\ntime: the price at the DAA score t0, mapped to the accepting block's timestamp\nsessions: always open\n";

/// The loop liquidates on this form (kind 3) as on a bilateral position: A long 10 at 10 behind its reserve, B short in
/// the position with 20 KAS; the feed reads 13 KAS a unit at 31,000, where B's margin and its whole gain (30 KAS lost)
/// stand below its maintenance less the tolerance. A's own loop states B's liquidation by A's key; at 10 KAS it states
/// nothing.
#[test]
fn the_loop_liquidates_a_side_in_the_position() {
    let mut h = H::new("liq");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market();
    let lib = h.lib(&funder, 3);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (d, _) = h.build(&a, &["reserve", "open", "--form", "bilateral", "--market", &market, "--held", "300", "--lib", &lib.genesis, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &s(&h, "KpfResOpenBilateral")]);
    let ra = h.obj(&d, "either-reserve", 30_100);
    let (d, _) = h.build(&a, &["order", "place", "--reserve", &ra, "--direction", "long", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlaceBehind")]);
    let long = h.obj(&d, "either-order", 30_200);
    let (d, _) = h.build(&b, &["order", "place", "--takes-behind", "--margin", "20", "--direction", "short", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[2], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &s(&h, "KpfOrderPlaceBehind")]);
    let short = h.obj(&d, "either-order", 30_200);
    let takes = h.objs(&lib.dir, "script-KpfResTakeLeg", 30_050);
    let (d, _) = h.build(&funder, &["order", "match", "--long", &long, "--short", &short, "--reserve", &ra, "--take", &takes[0], "--script", &s(&h, "KpfOrderMatchBehind")]);
    let pos = h.obj(&d, "either-position", 30_300);
    let w = h.p("loop");
    std::fs::create_dir_all(&w).unwrap();
    std::fs::copy(&pos, format!("{w}/{}", PathBuf::from(&pos).file_name().unwrap().to_string_lossy())).unwrap();
    let feed = h.p("feed.log");
    let feed_arg = format!("{market}={feed}");
    let coins = h.funding_at(1_000, 30_000);
    let round = |h: &H| h.ok(&["executor", "run", "--dir", &w, "--keys", &a, "--jobs", "liquidate", "--bond-max", "100", "--scripts", &lib.dir, "--daa", "31020", "--rounds", "1", "--funder", &a, "--funding", &coins, "--out-dir", &w, "--feed-log", &feed_arg]);
    std::fs::write(&feed, format!("{}\n", json!({"tick": 31000, "t": 1_700_000_000_000u64, "p": 10}))).unwrap();
    let out = round(&h);
    assert!(!out.contains("liquidate: side B"), "B stands above its line at 10 KAS: {out}");
    std::fs::write(&feed, format!("{}\n", json!({"tick": 31000, "t": 1_700_000_000_000u64, "p": 13}))).unwrap();
    let out = round(&h);
    assert!(out.contains("liquidate: side B of") && out.contains("at 13 KAS, its whole gain counted"), "{out}");
    assert_eq!(files(&format!("{w}/dry-run"), "either-statement").len(), 1, "the liquidation stated: {out}");
}
