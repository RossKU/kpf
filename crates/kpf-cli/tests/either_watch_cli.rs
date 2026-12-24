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
            "getUtxosByCovenantIds" => kpf_cli::node::fake::under(&st.outputs.values().flatten().cloned().collect::<Vec<_>>(), &v["params"]),
            "getTransactionsByAcceptingBlock" => {
                let txs = kpf_cli::node::fake::txs_of_blocks(&st.blocks);
                let refs: Vec<(u64, &kaspa_consensus_core::tx::Transaction)> = txs.iter().map(|(d, t)| (*d, t)).collect();
                match kpf_cli::node::fake::accepted(&refs, &st.outputs.values().flatten().cloned().collect::<Vec<_>>(), &v["params"]) {
                    Ok(p) => p,
                    Err(x) => {
                        self.incoming.push_back(json!({"id": v["id"], "error": {"message": x}}).to_string());
                        return Ok(());
                    }
                }
            }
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
    let (d, _) = h.build(&a, &["order", "place", "--lib-unchecked", "--reserve", &ra, "--direction", "long", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlace")]);
    chain.push(tx_in(&d));
    let long = h.obj(&d, "either-order", 31_000);
    let place2 = h.obj(&d, "script-KpfOrderPlace", 31_000);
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
    // (Of the one book: A's order behind its reserve is this form's file, B's of a side in the position a bilateral order's: docs/DESIGN-ONE-BOOK.md.)
    assert_eq!(files(&format!("{d2}/spent"), "either-order").len(), 1);
    assert_eq!(files(&format!("{d2}/spent"), "bilateral-order").len(), 1);
    assert_eq!(files(&format!("{d2}/spent"), "either-position").len(), 1);
    assert_eq!(files(&format!("{d2}/spent"), "either-reserve").len(), 2, "the reserve as opened, and after its take (B's close shows it and writes it again as it was: review IR5-3)");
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
    // (Decision 260 of docs/DESIGN-STAKE-CAP.md: lapsed in the round it may be: a price point waits P_PRICE, 1,800 DAA,
    // so at 32,830. Not before: at 32,829 nothing.)
    let out = round(&h, &a, "32829", None);
    assert!(!out.contains("lapse: nobody answered"), "a price point lapses at P_PRICE, not at the period: {out}");
    let out = round(&h, &a, "32830", None);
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
    let pos2 = landed_at(&again[0], 33_440, &h.p(""));
    let (d, out) = h.build(&b, &["position", "close", "--position", &pos2, "--side", "b", "--price", "9", "--t0", "33700", "--script", &state_copy]);
    assert!(out.contains("the end at 9 KAS"), "{out}");
    let st2 = h.obj(&d, "either-statement", 33_710);
    std::fs::rename(&landed, format!("{w}/spent/lapsed-pointed.json")).unwrap();
    landed_at(&st2, 33_710, &w);
    std::fs::write(&feed, format!("{}\n{}\n", json!({"tick": 31000, "t": 1_700_000_000_000u64, "p": 10}), json!({"tick": 33700, "t": 1_700_000_270_000u64, "p": 9}))).unwrap();
    let out = round(&h, &a, "33800", None);
    assert!(!out.contains("WRONG"), "the close at the market's price is the rule's: {out}");
    // (Review IR3-7: another's statement is applied at a time of the loop's own drawing within a dispute period after
    // its period's end, 34,310: by 34,910.)
    let out = round(&h, &a, "34910", None);
    assert!(out.contains("apply: ") && out.contains("stood its dispute period: its note of reserve"), "{out}");
    let notes = files(&format!("{w}/dry-run"), "either-note");
    assert_eq!(notes.len(), 1, "the end's note: {out}");
    for f in files(&w, "either-statement") {
        std::fs::rename(&f, format!("{w}/spent/{}", PathBuf::from(&f).file_name().unwrap().to_string_lossy())).unwrap();
    }
    landed_at(&notes[0], 34_920, &w);
    let out = round(&h, &a, "35000", None);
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
    fn refused(&mut self, funder: &str, args: &[&str]) -> String {
        let fund = self.funding_at(100_000, 0);
        let mut a: Vec<&str> = args.to_vec();
        a.extend(["--funder", funder, "--funding", &fund]);
        let (ok, out, err) = self.run(&a);
        assert!(!ok, "kpf {a:?} should have failed:\n{out}");
        err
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
    /// `build` with the funder's coin landed at `daa`.
    fn build_at(&mut self, funder: &str, args: &[&str], daa: u64) -> (String, String) {
        let fund = self.funding_at(100_000, daa);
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

/// A chain kept for the Indexer: each block of transactions is read by `registry sync` into one folder, from which
/// every round of a loop begins (`--begin-from`), so that every object a loop meets is rebuilt from the chain alone.
struct Chain {
    dir: String,
    sync: Vec<String>,
    txs: Vec<(Transaction, u64)>,
    chain: BTreeMap<String, Value>,
    blocks: BTreeMap<String, Value>,
    k: usize,
}

impl Chain {
    fn new(h: &H, lib: &Lib, market: &str) -> Chain {
        let txs: Vec<(Transaction, u64)> = [&lib.genesis, &lib.registry].iter().map(|f| (kpf_protocol::tx::tx_from_rpc_json(&read(f)["transaction"]).unwrap(), 30_050)).collect();
        let dir = h.p("registry");
        let sync: Vec<String> = ["registry", "sync", "--dir", &dir, "--lib", &lib.genesis, "--registry", &lib.registry, "--market", market, "--node", "ws://fake:1"].iter().map(|s| s.to_string()).collect();
        let st = Rc::new(RefCell::new(Shared { daa: 30_900, end: 30_910, sink: "c0".into(), outputs: standing(&txs), chain: BTreeMap::new(), blocks: BTreeMap::new() }));
        run_args(sync.clone(), st).unwrap();
        Chain { dir, sync, txs, chain: BTreeMap::new(), blocks: BTreeMap::new(), k: 0 }
    }

    /// One block of `txs` at `daa`, read by the Indexer.
    fn block(&mut self, daa: u64, txs: Vec<Transaction>) {
        assert!(!txs.is_empty(), "a block of nothing");
        let (prev, next) = (format!("c{}", self.k), format!("c{}", self.k + 1));
        self.k += 1;
        block(&mut self.blocks, &next, daa, &txs);
        self.chain.insert(prev, answer(&[(next.as_str(), txs.as_slice())]));
        self.txs.extend(txs.iter().map(|t| (t.clone(), daa)));
        let st = Rc::new(RefCell::new(Shared { daa: daa + 10, end: daa + 20, sink: next, outputs: standing(&self.txs), chain: self.chain.clone(), blocks: self.blocks.clone() }));
        run_args(self.sync.clone(), st).unwrap();
    }

    fn one(&self, kind: &str) -> String {
        let v = files(&self.dir, kind);
        assert_eq!(v.len(), 1, "one {kind} in the Indexer's folder: {v:?}");
        v[0].clone()
    }
}

/// Rounds of a loop, each in a folder of its own begun from the Indexer's.
struct Rounds {
    scripts: String,
    funder: String,
    coins: String,
    feed: String,
    n: usize,
}

impl Rounds {
    /// One round of the delegate of `who` at `daa`: what it said, and the transactions it made.
    fn run(&mut self, h: &H, from: &str, who: &str, daa: u64) -> (String, Vec<Transaction>) {
        self.n += 1;
        let w = h.p(&format!("loop{}", self.n));
        std::fs::create_dir_all(&w).unwrap();
        let d = daa.to_string();
        let out = h.ok(&["executor", "run", "--dir", &w, "--watch-for", who, "--bond-max", "100", "--scripts", &self.scripts, "--daa", &d, "--rounds", "1", "--funder", &self.funder, "--funding", &self.coins, "--out-dir", &w, "--feed-log", &self.feed, "--begin-from", from]);
        let txs = files(&format!("{w}/dry-run"), "tx").iter().map(|f| kpf_protocol::tx::tx_from_rpc_json(&read(f)["transaction"]).unwrap()).collect();
        (out, txs)
    }
}

/// The loop's duties on a called reserve, from the transactions alone (docs/DESIGN-RESERVE-EITHER-SIDE.md, "The call,
/// written again"): every object a loop meets is the Indexer's, rebuilt from the chain, and every transaction a loop
/// makes is put in the chain before the next round. A's reserve of 25 KAS backs A short 10 at 10 against B, and short 10
/// at 10 against C, both long in the position with 20 KAS; the feed reads 13.
/// (1) B closes at 13 by its own key; B's delegate applies the close once it stood, then its note: 30 KAS asked of what
///     A's reserve holds free, so its leg's floor, 5 KAS, is paid at once, the rest, 25 KAS, a claim, and the reserve
///     CALLED.
/// (2) C's delegate closes C's position by anyone's close of A's side (the funder stating it, A's reserve shown), at the
///     newest grid reading; once it stood, applies it and its note: a claim too, A's rows empty.
/// (3) Each delegate pays its claim its share (8.3 KAS each, never first come). B's part left is below a note's least,
///     and C's claim may still raise its level: B's waits, and B's key ends it; C's delegate sweeps the last claim not
///     counted whole, which ends the call.
/// Rebuild D: claims are shared by floor and each note paid its floor at once (before: nothing paid at once, 13.3 KAS a
/// claim; now: 5 KAS at once and 8.3 KAS a claim, 13.3 KAS to each side in all).
#[test]
fn the_loop_on_a_call_from_the_chain() {
    let mut h = H::new("call");
    let (funder, a, b, c) = (h.key("funder"), h.key("a"), h.key("b"), h.key("c"));
    let market = h.market();
    let lib = h.lib(&funder, 6);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let mut ch = Chain::new(&h, &lib, &market);
    let mut first = vec![];
    let (d, _) = h.build(&a, &["reserve", "open", "--form", "bilateral", "--market", &market, "--held", "25", "--lib", &lib.genesis, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &s(&h, "KpfResOpenBilateral")]);
    first.push(tx_in(&d));
    let mut ra = h.obj(&d, "either-reserve", 31_000);
    let takes = h.objs(&lib.dir, "script-KpfResTakeLeg", 30_050);
    for (i, who) in [&b, &c].into_iter().enumerate() {
        let (d, _) = h.build(&a, &["order", "place", "--lib-unchecked", "--reserve", &ra, "--direction", "short", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[1 + 2 * i], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlace")]);
        first.push(tx_in(&d));
        let short = h.obj(&d, "either-order", 31_000);
        let (d, _) = h.build(who, &["order", "place", "--takes-behind", "--margin", "20", "--direction", "long", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[2 + 2 * i], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &s(&h, "KpfOrderPlace")]);
        first.push(tx_in(&d));
        let long = h.obj(&d, "either-order", 31_000);
        let (d, _) = h.build(&funder, &["order", "match", "--long", &long, "--short", &short, "--reserve", &ra, "--take", &takes[0], "--script", &s(&h, "KpfOrderMatchBehind")]);
        first.push(tx_in(&d));
        ra = h.obj(&d, "either-reserve", 31_000);
    }
    ch.block(31_000, first);
    let positions = files(&ch.dir, "either-position");
    assert_eq!(positions.len(), 2);
    let err = h.refused(&c, &["reserve", "call", "--reserve", &ch.one("either-reserve"), "--price", "13", "--t0", "31100"]);
    assert!(err.contains("called by the note it cannot pay"), "no call is stated on this form: {err}");
    let feed = h.p("feed.log");
    let line = |tick: u64, p: u64| json!({"tick": tick, "t": 1_700_000_000_000u64 + (tick - 31_000) * 100, "p": p}).to_string();
    std::fs::write(&feed, [31_100u64, 31_800].iter().map(|t| line(*t, 13)).collect::<Vec<_>>().join("\n") + "\n").unwrap();
    let mut rounds = Rounds { scripts: lib.dir.clone(), funder: funder.clone(), coins: h.funding_at(1_000, 30_000), feed: format!("{market}={feed}"), n: 0 };
    // (1) B's close at 13, by its own key (B's position is the one whose side A is B's key).
    let state_s = s(&h, "KpfBiStateBehind");
    let probe = h.p("probe");
    let mut b_pos = None;
    for p in &positions {
        let fund = h.funding_at(100_000, 0);
        let (ok, _, _) = h.run(&["position", "close", "--position", p, "--side", "a", "--price", "13", "--t0", "31100", "--script", &state_s, "--funder", &b, "--funding", &fund, "--out-dir", &probe]);
        if ok {
            b_pos = Some(p.clone());
        }
    }
    let b_pos = b_pos.expect("B's position: its side A is B's key");
    let (d, out) = h.build(&b, &["position", "close", "--position", &b_pos, "--side", "a", "--price", "13", "--t0", "31100", "--script", &s(&h, "KpfBiStateBehind")]);
    assert!(out.contains("asks 30 KAS"), "{out}");
    ch.block(31_110, vec![tx_in(&d)]);
    let (out, txs) = rounds.run(&h, &ch.dir, &b, 31_800);
    assert!(out.contains("apply: "), "B's close stood: applied: {out}");
    ch.block(31_810, txs);
    let (out, txs) = rounds.run(&h, &ch.dir, &b, 31_820);
    assert!(out.contains("apply-note: ") && out.contains("it pays 5 KAS; the rest, 25 KAS, a claim to the key"), "{out}");
    ch.block(31_830, txs);
    assert!(h.ok(&["show", "--object", &ch.one("either-reserve")]).contains("CALLED"), "A's reserve called by the note");
    // (2) C's delegate closes C's position by anyone's close of A's side; applies it once it stood, and its note.
    let (out, txs) = rounds.run(&h, &ch.dir, &c, 31_840);
    assert!(out.contains("call: ") && out.contains("by anyone's close"), "{out}");
    ch.block(31_850, txs);
    assert_eq!(files(&ch.dir, "either-statement").len(), 1, "the statement of anyone's close: {:?}", files(&ch.dir, "either-statement"));
    let (out, txs) = rounds.run(&h, &ch.dir, &c, 32_500);
    assert!(out.contains("apply: "), "{out}");
    ch.block(32_510, txs);
    let (out, txs) = rounds.run(&h, &ch.dir, &c, 32_520);
    assert!(out.contains("apply-note: ") && out.contains("a claim to the key"), "{out}");
    ch.block(32_530, txs);
    assert!(files(&ch.dir, "either-position").is_empty(), "both positions ended");
    // (3) Each claim its share, then swept; the last ends the call.
    let (out, txs) = rounds.run(&h, &ch.dir, &b, 32_540);
    // (C's position was closed by anyone's close, the funder stating it: neither side's key, so held to the committee's
    // spread on both sides and stated at the reading, 13, unmoved (rebuild C, review IR4-2; E5 and IR4-3 moved it 12 basis
    // points before): each note asked 30 KAS and was paid its floor, 5 KAS; the claims are 25 KAS each, and the 16.6 KAS R
    // holds are shared by their floors, 5 KAS each.)
    assert!(out.contains("call-pay: the claim") && out.contains("is paid 8.3 KAS, its share"), "{out}");
    ch.block(32_550, txs);
    let (out, txs) = rounds.run(&h, &ch.dir, &c, 32_560);
    assert!(out.contains("is paid 8.3 KAS"), "{out}");
    ch.block(32_570, txs);
    // (B's part is now nothing, and C's claim, not counted whole either, may still raise its level: B's waits, unswept.)
    let (out, txs) = rounds.run(&h, &ch.dir, &b, 32_580);
    assert!(!out.contains("call-pay") && txs.is_empty(), "B's claim waits: {out}");
    // B's key ends its claim, the rest written off; C's, then the last not counted whole, is swept.
    let kb = kpf_protocol::error::to_hex(&kpf_cli::keys::party(&b, Network::Testnet10).unwrap());
    let claim_b = files(&ch.dir, "either-note").into_iter().find(|f| read(f)["key"] == json!(kb)).expect("B's claim");
    let (d, out) = h.build(&b, &["reserve", "apply-note", "--note", &claim_b, "--reserve", &ch.one("either-reserve"), "--script", &s(&h, "KpfResCallPayBilateral"), "--end"]);
    assert!(out.contains("the claim is ended by its key: paid 0 KAS now") && out.contains("16.7 KAS of it written off"), "{out}");
    ch.block(32_590, vec![tx_in(&d)]);
    let (out, txs) = rounds.run(&h, &ch.dir, &c, 32_600);
    assert!(out.contains("swept") && out.contains("the last claim: the call ended"), "{out}");
    ch.block(32_610, txs);
    assert!(files(&ch.dir, "either-note").is_empty(), "every claim ended");
    assert!(h.ok(&["show", "--object", &ch.one("either-reserve")]).contains("not called"), "the call ended");
}

/// A hand-over read from the chain, and a note that waits on its reserve (docs/DESIGN-RESERVE-EITHER-SIDE.md, "A
/// hand-over and an offered side"): A long 10 at 10 behind its reserve, B short behind its own. A hands side A to D in
/// the position (D brings 20 KAS and pays A 3 KAS; B, the side that stays, signs). The Indexer rebuilds the position
/// after (D in the position) and A's note, which takes the leg out of A's reserve asking nothing and holds the 3 KAS.
/// A's delegate, begun from a folder that lacks A's reserve, says the note waits for it; begun from the whole folder,
/// it applies the note: A's rows empty, the 3 KAS in its reserve.
#[test]
fn a_hand_over_read_and_a_note_that_waits() {
    let mut h = H::new("hand");
    let (funder, a, b, d) = (h.key("funder"), h.key("a"), h.key("b"), h.key("d"));
    let market = h.market();
    let lib = h.lib(&funder, 4);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let mut ch = Chain::new(&h, &lib, &market);
    let mut first = vec![];
    let (dd, _) = h.build(&a, &["reserve", "open", "--form", "bilateral", "--market", &market, "--held", "300", "--lib", &lib.genesis, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &s(&h, "KpfResOpenBilateral")]);
    first.push(tx_in(&dd));
    let ra = h.obj(&dd, "either-reserve", 31_000);
    let open2 = h.obj(&dd, "script-KpfResOpenBilateral", 31_000);
    let (dd, _) = h.build(&b, &["reserve", "open", "--form", "bilateral", "--market", &market, "--held", "300", "--lib", &lib.genesis, "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &open2]);
    first.push(tx_in(&dd));
    let rb = h.obj(&dd, "either-reserve", 31_000);
    let (dd, _) = h.build(&a, &["order", "place", "--lib-unchecked", "--reserve", &ra, "--direction", "long", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[2], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlace")]);
    first.push(tx_in(&dd));
    let long = h.obj(&dd, "either-order", 31_000);
    let place2 = h.obj(&dd, "script-KpfOrderPlace", 31_000);
    let (dd, _) = h.build(&b, &["order", "place", "--lib-unchecked", "--reserve", &rb, "--direction", "short", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[3], "--registry", &lib.registry, "--script", &place2]);
    first.push(tx_in(&dd));
    let short = h.obj(&dd, "either-order", 31_000);
    let takes = h.objs(&lib.dir, "script-KpfResTakeLeg", 30_050);
    let (dd, _) = h.build(&funder, &["order", "match", "--long", &long, "--short", &short, "--reserve", &ra, "--reserve", &rb, "--take", &takes[0], "--take", &takes[1], "--script", &s(&h, "KpfOrderMatchBehind")]);
    first.push(tx_in(&dd));
    ch.block(31_000, first);
    assert_eq!(files(&ch.dir, "either-reserve").len(), 2, "both reserves after their takes");
    // A hands side A to D in the position; B, the side that stays, signs. A's reserve is shown (it keeps the long's
    // entry, 100 KAS of its 300).
    let ra_now = files(&ch.dir, "either-reserve").into_iter().find(|f| read(f)["sid"] == read(&ra)["sid"]).expect("A's reserve after its take");
    let (dd, out) = h.build(&a, &["position", "hand-over", "--position", &ch.one("either-position"), "--side", "a", "--to", &d, "--margin", "20", "--paid", "3", "--key", &d, "--key", &b, "--leaver-reserve", &ra_now, "--script", &s(&h, "KpfBiHandOverBehind")]);
    assert!(out.contains("THE SIDE THAT STAYS SIGNS"), "{out}");
    ch.block(31_100, vec![tx_in(&dd)]);
    let shown = h.ok(&["show", "--object", &ch.one("either-position")]);
    assert!(shown.contains("side A: in the position") && shown.contains("side B: behind reserve"), "the position after, rebuilt from the chain: {shown}");
    let note = ch.one("either-note");
    assert_eq!(read(&note)["asked"], json!(0), "the leaver's note asks nothing");
    // A's delegate begun from a folder without A's reserve: the note waits for it.
    let partial = h.p("partial");
    std::fs::create_dir_all(format!("{partial}/spent")).unwrap();
    let ra_sid = read(&ra)["sid"].clone();
    for f in std::fs::read_dir(&ch.dir).unwrap().map(|e| e.unwrap().path()) {
        if f.is_file() && f.extension().is_some_and(|x| x == "json") && !(f.to_string_lossy().ends_with("-either-reserve.json") && read(&f.display().to_string())["sid"] == ra_sid) {
            std::fs::copy(&f, format!("{partial}/{}", f.file_name().unwrap().to_string_lossy())).unwrap();
        }
    }
    let feed = h.p("feed.log");
    std::fs::write(&feed, format!("{}\n", json!({"tick": 31100, "t": 1_700_000_000_000u64, "p": 10}))).unwrap();
    let mut rounds = Rounds { scripts: lib.dir.clone(), funder: funder.clone(), coins: h.funding_at(1_000, 30_000), feed: format!("{market}={feed}"), n: 0 };
    let (out, txs) = rounds.run(&h, &partial, &a, 31_120);
    assert!(out.contains("whose file the folder does not hold") && txs.is_empty(), "the note waits for its reserve: {out}");
    // Begun from the whole folder, the note is applied: A's rows empty, the 3 KAS in its reserve.
    let (out, txs) = rounds.run(&h, &ch.dir, &a, 31_120);
    assert!(out.contains("apply-note: ") && out.contains("it pays 0 KAS"), "{out}");
    ch.block(31_130, txs);
    assert!(files(&ch.dir, "either-note").is_empty(), "the note applied");
    let after: Vec<Value> = files(&ch.dir, "either-reserve").iter().map(|f| read(f)).filter(|v| v["sid"] == ra_sid).collect();
    assert_eq!(after.len(), 1);
    assert_eq!(after[0]["held"], json!(30_380_000_000u64), "300 KAS, the 3 KAS paid and 0.8 KAS of the note's least");
}

/// The loop liquidates a position of two markets at a price a market (docs/DESIGN-RESERVE-EITHER-SIDE.md, "Legs of
/// several markets"): A long 10 at 10 in the first market and 5 at 20 in the second behind its reserve, B short in the
/// position with 20 KAS in each, merged into one position of 40 KAS. With a reading of the first market alone A's loop
/// states nothing (no price of the second at that grid time); with 13 KAS in the first and 20 in the second, B's margin
/// and its whole gain (30 KAS lost) stand below its maintenance, and A's loop states B's liquidation at both prices: a
/// step, the least cut that restores B (docs/DESIGN-LAYOUT-W3.md, "STEP-LEGS").
#[test]
fn the_loop_liquidates_at_a_price_a_market() {
    let mut h = H::new("liq2");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let m1 = h.market();
    let feed2 = h.p("feed2.txt");
    std::fs::write(&feed2, FEED.replace("example underlying", "a second underlying")).unwrap();
    let m2 = h.p("market2.json");
    h.ok(&["market", "create", "--committee", &h.p("committee.json"), "--feed", &feed2, "--out", &m2]);
    let lib = h.lib(&funder, 5);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (d, _) = h.build(&a, &["reserve", "open", "--form", "bilateral", "--market", &m1, "--held", "300", "--lib", &lib.genesis, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &s(&h, "KpfResOpenBilateral")]);
    let mut ra = h.obj(&d, "either-reserve", 30_100);
    let takes = h.objs(&lib.dir, "script-KpfResTakeLeg", 30_050);
    let mut pos = vec![];
    for (k, (m, units, price)) in [(&m1, "10", "10"), (&m2, "5", "20")].into_iter().enumerate() {
        let (d, _) = h.build(&a, &["order", "place", "--lib-unchecked", "--reserve", &ra, "--direction", "long", "--market", m, "--units", units, "--price", price, "--anchor", &lib.anchors[1 + 2 * k], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlace")]);
        let long = h.obj(&d, "either-order", 30_200);
        let (d, _) = h.build(&b, &["order", "place", "--takes-behind", "--margin", "20", "--direction", "short", "--market", m, "--units", units, "--price", price, "--anchor", &lib.anchors[2 + 2 * k], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &s(&h, "KpfOrderPlace")]);
        let short = h.obj(&d, "either-order", 30_200);
        let (d, _) = h.build(&funder, &["order", "match", "--long", &long, "--short", &short, "--reserve", &ra, "--take", &takes[0], "--script", &s(&h, "KpfOrderMatchBehind")]);
        ra = h.obj(&d, "either-reserve", 30_300);
        pos.push(h.obj(&d, "either-position", 30_300));
    }
    // (A merge's coin lands at or after every side's time, which the match stamps with its orders' later landing:
    // docs/DESIGN-EXIT-ONE.md 2.2 (E).)
    let (d, _) = h.build_at(&funder, &["position", "merge", "--position", &pos[0], "--with", &pos[1], "--script", &s(&h, "KpfBiMergeBehind")], 30_300);
    let one = h.obj(&d, "either-position", 30_400);
    let w = h.p("loop");
    std::fs::create_dir_all(&w).unwrap();
    std::fs::copy(&one, format!("{w}/{}", PathBuf::from(&one).file_name().unwrap().to_string_lossy())).unwrap();
    let (f1, f2) = (h.p("feed1.log"), h.p("feed2.log"));
    let (a1, a2) = (format!("{m1}={f1}"), format!("{m2}={f2}"));
    let coins = h.funding_at(1_000, 30_000);
    let round = |h: &H| h.ok(&["executor", "run", "--dir", &w, "--keys", &a, "--jobs", "liquidate", "--bond-max", "100", "--scripts", &lib.dir, "--daa", "31020", "--rounds", "1", "--funder", &a, "--funding", &coins, "--out-dir", &w, "--feed-log", &a1, "--feed-log", &a2]);
    std::fs::write(&f1, format!("{}\n", json!({"tick": 31000, "t": 1_700_000_000_000u64, "p": 13}))).unwrap();
    std::fs::write(&f2, "").unwrap();
    let out = round(&h);
    assert!(!out.contains("liquidate: side B"), "no price of the second market at that grid time: {out}");
    std::fs::write(&f2, format!("{}\n", json!({"tick": 31000, "t": 1_700_000_000_000u64, "p": 20}))).unwrap();
    let out = round(&h);
    assert!(out.contains("liquidate: side B of"), "{out}");
    let st = files(&format!("{w}/dry-run"), "either-statement");
    assert_eq!(st.len(), 1, "the liquidation stated: {out}");
    // (E5, review IR4-3: each reading moved 12 basis points against the liquidator, A, long in both: 13 and 20 less 0.12 %.)
    // (STEP-LEGS: a step by default, the least cut of one leg that restores B, at the shaded price of its market.)
    assert!(out.contains("a step of several legs") && out.contains("cut by") && out.contains("at 12.9844 KAS"), "stated at each market's price, shaded: {out}");
}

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
    let (d, _) = h.build(&a, &["order", "place", "--lib-unchecked", "--reserve", &ra, "--direction", "long", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlace")]);
    let long = h.obj(&d, "either-order", 30_200);
    let (d, _) = h.build(&b, &["order", "place", "--takes-behind", "--margin", "20", "--direction", "short", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[2], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &s(&h, "KpfOrderPlace")]);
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

// ------------------------------------------------------------------ a claimant's loop from its own folder (IR1-4)

/// The call's book of `the_loop_on_a_call_from_the_chain`, as far as the call: A's reserve R of 25 KAS backs A short 10
/// at 10 against B and against C, both long in the position with 20 KAS; the feed reads 13; B closes at 13 by its own
/// key, B's delegate applies the close and its note: R is called, pays the leg's floor (5 KAS) at once, and B holds a claim
/// of 25 KAS, which B's delegate pays its share at once, 7.9 KAS, while R's rows are open: R holds 12.9 KAS (rebuild D;
/// before, a claim of 30 KAS, paid nothing while a row was open, R holding 25.8 KAS).
struct Called {
    h: H,
    ch: Chain,
    lib: Lib,
    market: String,
    funder: String,
    b: String,
    c: String,
    c_pos: String,
    feed: String,
    coins: String,
}

fn called(tag: &str) -> Called {
    let mut h = H::new(tag);
    let (funder, a, b, c) = (h.key("funder"), h.key("a"), h.key("b"), h.key("c"));
    let market = h.market();
    let lib = h.lib(&funder, 6);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let mut ch = Chain::new(&h, &lib, &market);
    let mut first = vec![];
    let (d, _) = h.build(&a, &["reserve", "open", "--form", "bilateral", "--market", &market, "--held", "25", "--lib", &lib.genesis, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &s(&h, "KpfResOpenBilateral")]);
    first.push(tx_in(&d));
    let mut ra = h.obj(&d, "either-reserve", 31_000);
    let takes = h.objs(&lib.dir, "script-KpfResTakeLeg", 30_050);
    for (i, who) in [&b, &c].into_iter().enumerate() {
        let (d, _) = h.build(&a, &["order", "place", "--lib-unchecked", "--reserve", &ra, "--direction", "short", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[1 + 2 * i], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlace")]);
        first.push(tx_in(&d));
        let short = h.obj(&d, "either-order", 31_000);
        let (d, _) = h.build(who, &["order", "place", "--takes-behind", "--margin", "20", "--direction", "long", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[2 + 2 * i], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &s(&h, "KpfOrderPlace")]);
        first.push(tx_in(&d));
        let long = h.obj(&d, "either-order", 31_000);
        let (d, _) = h.build(&funder, &["order", "match", "--long", &long, "--short", &short, "--reserve", &ra, "--take", &takes[0], "--script", &s(&h, "KpfOrderMatchBehind")]);
        first.push(tx_in(&d));
        ra = h.obj(&d, "either-reserve", 31_000);
    }
    ch.block(31_000, first);
    let positions = files(&ch.dir, "either-position");
    let feed = h.p("feed.log");
    let line = |tick: u64| json!({"tick": tick, "t": 1_700_000_000_000u64 + (tick - 31_000) * 100, "p": 13}).to_string();
    std::fs::write(&feed, [31_100u64, 31_800].iter().map(|t| line(*t)).collect::<Vec<_>>().join("\n") + "\n").unwrap();
    let coins = h.funding_at(1_000, 30_000);
    let mut rounds = Rounds { scripts: lib.dir.clone(), funder: funder.clone(), coins: coins.clone(), feed: format!("{market}={feed}"), n: 0 };
    let state_s = s(&h, "KpfBiStateBehind");
    let probe = h.p("probe");
    let mut b_pos = None;
    for p in &positions {
        let fund = h.funding_at(100_000, 0);
        let (ok, _, _) = h.run(&["position", "close", "--position", p, "--side", "a", "--price", "13", "--t0", "31100", "--script", &state_s, "--funder", &b, "--funding", &fund, "--out-dir", &probe]);
        if ok {
            b_pos = Some(p.clone());
        }
    }
    let b_pos = b_pos.expect("B's position");
    let c_pos = positions.iter().find(|p| **p != b_pos).expect("C's position").clone();
    let (d, _) = h.build(&b, &["position", "close", "--position", &b_pos, "--side", "a", "--price", "13", "--t0", "31100", "--script", &state_s]);
    ch.block(31_110, vec![tx_in(&d)]);
    let (_, txs) = rounds.run(&h, &ch.dir, &b, 31_800);
    ch.block(31_810, txs);
    let (out, txs) = rounds.run(&h, &ch.dir, &b, 31_820);
    assert!(out.contains("it pays 5 KAS; the rest, 25 KAS, a claim to the key"), "{out}");
    ch.block(31_830, txs);
    // (Rebuild D: B's delegate pays B's claim its share at once, while R's rows are open: the level on its floor of 5 KAS,
    // (20.8 - 5) x 5 / (5 + 5) = 7.9 KAS. The same round closes C's position by anyone's close; only the share is put in
    // the chain, so that the tests below find C's position as entered.)
    let (out, _) = rounds.run(&h, &ch.dir, &b, 31_832);
    assert!(out.contains("call-pay: the claim") && out.contains("is paid 7.9 KAS, its share"), "{out}");
    let paid: Vec<Transaction> = files(&format!("{}/dry-run", h.p(&format!("loop{}", rounds.n))), "tx").iter().map(|f| read(f)).filter(|v| v["title"] == "reserve call-pay").map(|v| kpf_protocol::tx::tx_from_rpc_json(&v["transaction"]).unwrap()).collect();
    assert_eq!(paid.len(), 1, "the share: {out}");
    ch.block(31_834, paid);
    let c_pos = files(&ch.dir, "either-position").into_iter().find(|p| read(p)["redeem"] == read(&c_pos)["redeem"]).expect("C's position in the Indexer's folder");
    Called { h, ch, lib, market, funder, b, c, c_pos, feed, coins }
}

/// One round of the delegate of `who` from its own folder `w`, with the Indexer's folder as `--sync-dir`, against a node
/// of the chain `ch` at `daa` (in this process: its words are not read; what it sent is read from `out`'s dry run). The
/// copies of the scripts are found at the node, as they stand.
fn own_round(k: &Called, w: &str, out: &str, who: &str, daa: u64) -> Vec<(String, Transaction)> {
    let d = daa.to_string();
    let feed = format!("{}={}", k.market, k.feed);
    let args: Vec<String> = ["executor", "run", "--dir", w, "--watch-for", who, "--rounds", "1", "--funder", &k.funder, "--funding", &k.coins, "--out-dir", out, "--feed-log", &feed, "--node", "ws://fake:1", "--fee-rate", "100", "--sync-dir", &k.ch.dir, "--sync-registry", &k.lib.registry, "--lib", &k.lib.genesis].iter().map(|s| s.to_string()).collect();
    // (The funder's coin of `--funding` at the node too: the commands the loop runs hold it to the node.)
    let mut outputs = standing(&k.ch.txs);
    let key = kpf_cli::keys::party(&k.funder, Network::Testnet10).unwrap();
    let me = kpf_protocol::network::p2pk_address(&key, Network::Testnet10);
    let c = read(&k.coins)[0].clone();
    outputs.insert(me.clone(), vec![json!({"address": me, "outpoint": {"transactionId": c["txid"], "index": c["index"]}, "utxoEntry": {"amount": c["amount"], "blockDaaScore": c["daa"]}})]);
    let st = Rc::new(RefCell::new(Shared { daa, end: daa + 1, sink: format!("c{}", k.ch.k), outputs, chain: k.ch.chain.clone(), blocks: k.ch.blocks.clone() }));
    run_args(args, st).unwrap();
    let _ = d;
    files(&format!("{out}/dry-run"), "tx").iter().map(|f| (read(f)["title"].as_str().unwrap_or("").to_string(), kpf_protocol::tx::tx_from_rpc_json(&read(f)["transaction"]).unwrap())).collect()
}

/// B's folder as a participant keeps it: its claim and the called reserve, nothing of C's.
fn b_folder(k: &Called) -> String {
    let w = k.h.p("b-own");
    std::fs::create_dir_all(format!("{w}/spent")).unwrap();
    let mut n = 0;
    for f in files(&k.ch.dir, "either-note").into_iter().chain(files(&k.ch.dir, "either-reserve")) {
        std::fs::copy(&f, format!("{w}/{}", PathBuf::from(&f).file_name().unwrap().to_string_lossy())).unwrap();
        n += 1;
    }
    assert_eq!(n, 2, "B's claim and R");
    w
}

/// Review IR1-4, the claimant's loop disputes a close of a position it is no side of (docs/DESIGN-IR-CORRECTIONS.md,
/// "As built, the tool"). R is called, B holds a claim on it. C states its own close at 100 a unit while the reading is
/// 13 (its note asks R 900 KAS, which would take nearly all R holds from B). B's delegate runs from its own folder (its
/// claim and R alone) with the registry's folder as `--sync-dir`: its first round learns C's statement (a position
/// naming a called reserve B is owed by); its second disputes its price, with no `--bond-max` (the statement's bond of
/// 2.58 KAS: a fifth of its ask, E2, counted no further than R holds, as C's close shows R, review IR5-3). Before,
/// nothing of C's was ever learnt, and the lie stood. Rebuild D: R paid B's leg's floor, 5 KAS, at once and B's claim
/// its share, 7.9 KAS, so it holds 12.9 KAS, not 25.8, and the bond is 2.58 KAS, not 5.16.
#[test]
fn a_claimants_loop_from_its_own_folder_disputes_a_close() {
    let mut k = called("own-lie");
    let s = |k: &Called, name: &str| k.h.obj(&k.lib.dir, &format!("script-{name}"), 30_050);
    let (d, out) = k.h.build(&k.c, &["position", "close", "--position", &k.c_pos, "--side", "a", "--price", "100", "--t0", "31800", "--script", &s(&k, "KpfBiStateBehind")]);
    // (Review IR5-3: the close asks R more than the position holds, so it shows R, found beside the position's file: its
    // bond counts no more than R's 12.9 KAS, 2.58 KAS, where it staked 180 unshown.)
    assert!(out.contains("asks 900 KAS") && out.contains("its bond 2.58 KAS"), "the bond said before signing: {out}");
    k.ch.block(31_810, vec![tx_in(&d)]);
    let w = b_folder(&k);
    let out1 = k.h.p("b-out1");
    let sent = own_round(&k, &w, &out1, &k.b, 31_820);
    assert!(sent.is_empty(), "the first round learns: {:?}", sent.iter().map(|(t, _)| t).collect::<Vec<_>>());
    assert_eq!(files(&w, "either-statement").len(), 1, "C's statement learnt from the registry's folder");
    let out2 = k.h.p("b-out2");
    let sent = own_round(&k, &w, &out2, &k.b, 31_830);
    assert!(sent.iter().any(|(t, _)| t == "statement dispute"), "the lie disputed: {:?}", sent.iter().map(|(t, _)| t).collect::<Vec<_>>());
    assert_eq!(files(&format!("{out2}/dry-run"), "either-pointed").len(), 1);
    assert!(!sent.iter().any(|(t, _)| t == "statement apply"), "never applied");
}

/// Reviews IR1-4, IR1-6 and IR1-2 (the tool): B's delegate from its own folder closes the called reserve's other
/// position, answers the dispute of its own funder's close, applies it, applies the note it wrote into R, and pays B's
/// claim. R is called; C is idle. Round 1 learns C's position; round 2 states anyone's close of R's side at the reading
/// moved against it (the funder stating it); C disputes its end; B's loop answers it RIGHT (its funder's statement is its
/// own), applies it once it stood (at once: its own), applies the note of legs into R (a note into a called reserve B
/// is owed by, IR1-6), and pays B's claim the rest of its share. Rebuild D: B's claim was paid 7.9 KAS while R's rows were
/// open (the book of `called`); the note of C's leg pays its floor at once and the level rises to 8.3 KAS, so the rest is
/// 0.4 KAS (before: the whole share paid only once the rows were empty).
#[test]
fn a_claimants_loop_closes_answers_and_applies() {
    let mut k = called("own-close");
    let w = b_folder(&k);
    let step = |k: &Called, w: &str, n: u32, daa: u64| -> Vec<(String, Transaction)> {
        let out = k.h.p(&format!("b-out{n}"));
        own_round(k, w, &out, &k.b, daa)
    };
    let titles = |v: &[(String, Transaction)]| v.iter().map(|(t, _)| t.clone()).collect::<Vec<_>>();
    let sent = step(&k, &w, 1, 31_840);
    assert!(sent.is_empty(), "round 1 learns C's position: {:?}", titles(&sent));
    assert_eq!(files(&w, "either-position").len(), 1, "C's position learnt");
    let sent = step(&k, &w, 2, 31_850);
    assert_eq!(titles(&sent), vec!["statement (anyone's close)".to_string()], "R's side closed by anyone's close");
    k.ch.block(31_860, sent.into_iter().map(|(_, t)| t).collect());
    let stmt = files(&k.ch.dir, "either-statement").into_iter().next().expect("the funder's close");
    let copy = k.h.obj(&k.lib.dir, "script-KpfStmtDisputePoint", 30_050);
    let (d, _) = k.h.build(&k.c, &["statement", "dispute", "--lib-unchecked", "--registry-unchecked", "--statement", &stmt, "--point", "0", "--script", &copy]);
    k.ch.block(31_870, vec![tx_in(&d)]);
    let _ = step(&k, &w, 3, 31_880);
    // (RIGHT no sooner than 1,200 DAA after the dispute landed: decision 352 of docs/DESIGN-STAKE-CAP.md.)
    let sent = step(&k, &w, 4, 33_080);
    assert!(titles(&sent).contains(&"statement answer".to_string()), "the end of its funder's close answered: {:?}", titles(&sent));
    k.ch.block(33_090, sent.into_iter().filter(|(t, _)| t == "statement answer").map(|(_, t)| t).collect());
    let _ = step(&k, &w, 5, 33_690);
    let sent = step(&k, &w, 6, 33_700);
    assert!(titles(&sent).contains(&"statement apply".to_string()), "its own statement applied once it stood: {:?}", titles(&sent));
    k.ch.block(33_710, sent.into_iter().filter(|(t, _)| t == "statement apply").map(|(_, t)| t).collect());
    let _ = step(&k, &w, 7, 33_720);
    let sent = step(&k, &w, 8, 33_730);
    assert!(titles(&sent).contains(&"reserve apply-note".to_string()), "the note into R applied by B's loop (IR1-6): {:?}", titles(&sent));
    k.ch.block(33_740, sent.into_iter().filter(|(t, _)| t == "reserve apply-note").map(|(_, t)| t).collect());
    let _ = step(&k, &w, 9, 33_750);
    let sent = step(&k, &w, 10, 33_760);
    assert!(titles(&sent).contains(&"reserve call-pay".to_string()), "B's claim paid its share: {:?}", titles(&sent));
}

/// E1, the tool's part (docs/DESIGN-IR-CORRECTIONS.md, "As built, the tool"): the loop answers a disputed price of its
/// own statement with the committee's price note, written from the members' signed prices it is given. A committee of
/// three members (30, 22 and 15 KAS) rolled into the epoch [33,000, 36,000) prices the market. B (short, in the
/// position) closes at the market's 10 KAS at 33,500; A disputes its price (point 2). B's delegate, with no member's
/// signed price of 33,500 in `--signed-prices`, says so (the point lapses unanswered); once the members have signed
/// (`price sign`, as `member run` writes them), it writes the note (`KpfPriceWrite`) into its folder, to be cited once
/// in a block. No member runs on a network: the members sign files here.
#[test]
fn the_loop_writes_the_committees_price_note_for_a_disputed_price() {
    let mut h = H::new("e1");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let members: Vec<String> = (0..3).map(|i| h.key(&format!("member{i}"))).collect();
    let committee_file = h.p("committee.json");
    let (d, _) = h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &committee_file]);
    let mut committee = h.obj(&d, "committee", 30_000);
    for (i, kas) in [(0usize, "30"), (1, "22"), (2, "15")] {
        let (d, _) = h.build(&funder, &["member", "join", "--committee", &committee, "--genesis", &committee_file, "--member", &i.to_string(), "--amount", kas, "--owner", &members[i]]);
        committee = h.obj(&d, "committee", 30_100 + i as u64);
    }
    let (d, _) = h.build(&funder, &["committee", "roll", "--committee", &committee, "--daa", "33000"]);
    let epoch_table = h.obj(&d, "epoch table", 33_000);
    let feed_def = h.p("feed.txt");
    std::fs::write(&feed_def, FEED).unwrap();
    let market = h.p("market.json");
    h.ok(&["market", "create", "--committee", &committee_file, "--feed", &feed_def, "--out", &market]);
    let lib = h.lib(&funder, 4);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (d, _) = h.build(&a, &["reserve", "open", "--form", "bilateral", "--market", &market, "--held", "300", "--lib", &lib.genesis, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &s(&h, "KpfResOpenBilateral")]);
    let ra = h.obj(&d, "either-reserve", 33_100);
    let (d, _) = h.build(&a, &["order", "place", "--lib-unchecked", "--reserve", &ra, "--direction", "long", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlace")]);
    let long = h.obj(&d, "either-order", 33_200);
    let (d, _) = h.build(&b, &["order", "place", "--takes-behind", "--margin", "20", "--direction", "short", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[2], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &s(&h, "KpfOrderPlace")]);
    let short = h.obj(&d, "either-order", 33_200);
    let takes = h.objs(&lib.dir, "script-KpfResTakeLeg", 30_050);
    let (d, _) = h.build(&funder, &["order", "match", "--long", &long, "--short", &short, "--reserve", &ra, "--take", &takes[0], "--script", &s(&h, "KpfOrderMatchBehind")]);
    let pos = h.obj(&d, "either-position", 33_300);
    let (d, _) = h.build(&b, &["position", "close", "--position", &pos, "--side", "b", "--price", "10", "--t0", "33500", "--script", &s(&h, "KpfBiStateBehind")]);
    let stmt = h.obj(&d, "either-statement", 33_510);
    let (d, _) = h.build(&a, &["statement", "dispute", "--lib-unchecked", "--registry-unchecked", "--statement", &stmt, "--point", "2", "--script", &s(&h, "KpfStmtDisputePoint")]);
    let pointed = h.obj(&d, "either-pointed", 33_520);
    let w = h.p("b-loop");
    std::fs::create_dir_all(&w).unwrap();
    std::fs::copy(&pointed, format!("{w}/pointed.json")).unwrap();
    let feed = h.p("feed.log");
    std::fs::write(&feed, format!("{}\n", json!({"tick": 33500, "t": 1_700_000_000_000u64, "p": 10}))).unwrap();
    let feed_arg = format!("{market}={feed}");
    let sp = h.p("signed prices");
    std::fs::create_dir_all(&sp).unwrap();
    let coins = h.funding_at(1_000, 30_000);
    let round = |h: &H| h.ok(&["executor", "run", "--dir", &w, "--watch-for", &b, "--scripts", &lib.dir, "--daa", "33530", "--rounds", "1", "--funder", &funder, "--funding", &coins, "--out-dir", &w, "--feed-log", &feed_arg, "--signed-prices", &sp, "--epoch-table", &epoch_table]);
    let out = round(&h);
    assert!(out.contains("is disputed and not answered: no member's signed price of the market") && out.contains("at DAA 33500"), "no signature, said: {out}");
    for (i, k) in members.iter().enumerate() {
        h.ok(&["price", "sign", "--market", &market, "--t0", "33500", "--price", "10", "--key", k, "--out", &format!("{sp}/price-33500-{i}.json")]);
    }
    let out = round(&h);
    assert!(out.contains("price write: the committee's price of the market") && out.contains("at DAA 33500 is 10 KAS") && out.contains("from 3 member(s)' signed prices"), "{out}");
    let notes: Vec<String> = std::fs::read_dir(&w).unwrap().map(|e| e.unwrap().path().display().to_string()).filter(|p| p.ends_with("-note.json")).collect();
    assert_eq!(notes.len(), 1, "the note's file in the loop's folder: {out}");
    assert_eq!((read(&notes[0])["t0"].clone(), read(&notes[0])["price"].clone()), (json!(33_500), json!(1_000_000_000u64)));
    // With the note in its folder and no node, the loop says its citation reads the chain.
    let out = round(&h);
    assert!(out.contains("its citation reads the chain block that accepted it (give --node)"), "{out}");
}

/// Review IR1-3, the loop's part: a statement on a position of 249 bytes that landed beyond its max delay is voided by
/// the loop that holds the position (never applied, never disputed: no script takes either): before its stater may
/// state again, 0.1 KAS to the funder, a quarter of the rest of B's bond burned (A is behind its reserve), the rest
/// back to B (branch par/script, item 13); the position again. B's close of the time 31,000 lands at 31,200 (its max delay 100); A's delegate's
/// round at 31,210 voids it.
#[test]
fn the_loop_voids_a_late_close() {
    let mut h = H::new("void");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market();
    let lib = h.lib(&funder, 3);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (d, _) = h.build(&a, &["reserve", "open", "--form", "bilateral", "--market", &market, "--held", "300", "--lib", &lib.genesis, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &s(&h, "KpfResOpenBilateral")]);
    let ra = h.obj(&d, "either-reserve", 30_100);
    let (d, _) = h.build(&a, &["order", "place", "--lib-unchecked", "--reserve", &ra, "--direction", "long", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlace")]);
    let long = h.obj(&d, "either-order", 30_200);
    let (d, _) = h.build(&b, &["order", "place", "--takes-behind", "--margin", "20", "--direction", "short", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[2], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &s(&h, "KpfOrderPlace")]);
    let short = h.obj(&d, "either-order", 30_200);
    let takes = h.objs(&lib.dir, "script-KpfResTakeLeg", 30_050);
    let (d, _) = h.build(&funder, &["order", "match", "--long", &long, "--short", &short, "--reserve", &ra, "--take", &takes[0], "--script", &s(&h, "KpfOrderMatchBehind")]);
    let pos = h.obj(&d, "either-position", 30_300);
    let (d, _) = h.build(&b, &["position", "close", "--position", &pos, "--side", "b", "--price", "10", "--t0", "31000", "--script", &s(&h, "KpfBiStateBehind")]);
    let late = h.obj(&d, "either-statement", 31_200);
    let w = h.p("loop");
    std::fs::create_dir_all(&w).unwrap();
    std::fs::copy(&late, format!("{w}/late.json")).unwrap();
    let feed = h.p("feed.log");
    std::fs::write(&feed, format!("{}\n", json!({"tick": 31000, "t": 1_700_000_000_000u64, "p": 10}))).unwrap();
    let coins = h.funding_at(1_000, 30_000);
    let out = h.ok(&["executor", "run", "--dir", &w, "--watch-for", &a, "--scripts", &lib.dir, "--daa", "31210", "--rounds", "1", "--funder", &funder, "--funding", &coins, "--out-dir", &w, "--feed-log", &format!("{market}={feed}")]);
    assert!(out.contains("void: ") && out.contains("landed at DAA 31200, beyond its max delay") && out.contains("== statement void"), "{out}");
    assert!(!out.contains("== statement apply") && !out.contains("== statement dispute"), "never applied or disputed: {out}");
    assert_eq!(files(&format!("{w}/dry-run"), "either-position").len(), 1, "the position again: {out}");
}
