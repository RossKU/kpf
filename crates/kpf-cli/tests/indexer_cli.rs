//! The Indexer of a bilateral registry (docs/LIVE-36.md, "Corrected after the first part", its second and fifth notes):
//! `registry sync` of a library of the 89 and its registry of bilateral anchors, and a delegate's loop that listens on
//! one connection and learns the watched key's new positions from that folder. Run in this process against a node of a
//! script (`node::set_test_wire`): no socket is opened, no node is used. The transactions are built at the command line
//! (dry runs) as one consistent chain: each spends the copies and anchors the one before wrote.
//!
//! The chain, accepted in one block: A's and B's orders placed and matched (P1), again (P2); A offers its side of P1 by a
//! note, and C takes it (P1 becomes C's and B's). The Indexer reads all eight from the copies' walk and rebuilds every
//! object; the delegate of A, begun with no file at all, learns P2 and not P1 after the taking.

use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::process::Command;
use std::rc::Rc;
use std::time::Duration;

use kaspa_consensus_core::tx::Transaction;
use kpf_cli::files::ObjFile;
use kpf_cli::node::{load, load_reset, set_test_wire, Wire};
use kpf_protocol::network::{spk_address, Network};
use serde_json::{json, Value};

const KAS: u64 = 100_000_000;

/// The node: its DAA score goes up by one each time it is waited on, to `end`; it answers the outputs of a table by
/// address, the chain from `from` (one accepting block `c1` merging `m1`, which holds the bodies), and its blocks.
struct Shared {
    daa: u64,
    end: u64,
    sink: String,
    outputs: BTreeMap<String, Vec<Value>>,
    from: String,
    ids: Vec<String>,
    bodies: Vec<Value>,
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
            "getVirtualChainFromBlock" if v["params"]["startHash"] == st.from.as_str() => json!({"acceptedTransactionIds": [{"acceptingBlockHash": "c1", "acceptedTransactionIds": st.ids}], "addedChainBlockHashes": ["c1"]}),
            "getVirtualChainFromBlock" => json!({"acceptedTransactionIds": [], "addedChainBlockHashes": []}),
            "getBlock" => match v["params"]["hash"].as_str().unwrap() {
                "c1" => json!({"block": {"header": {"daaScore": 31_000}, "verboseData": {"mergeSetBluesHashes": ["m1"], "mergeSetRedsHashes": []}}}),
                "m1" => json!({"block": {"transactions": st.bodies}}),
                h => json!({"block": {"header": {"daaScore": 0}, "verboseData": {"mergeSetBluesHashes": [], "mergeSetRedsHashes": []}, "hash": h}}),
            },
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

/// The outputs under a covenant that stand after `txs`, in order, by address, as the node lists them (with their
/// script, their covenant id and their landing).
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
fn the_indexer_keeps_a_bilateral_registry_and_the_delegate_learns_from_it() {
    let mut h = H::new("idx");
    let (funder, a, b, c, m0) = (h.key("funder"), h.key("a"), h.key("b"), h.key("c"), h.key("member0"));
    let genesis = h.p("committee.json");
    let (cd, _) = h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &genesis]);
    let empty = h.obj(&cd, "committee", 30_000);
    let (cd, _) = h.build(&funder, &["member", "join", "--committee", &empty, "--genesis", &genesis, "--member", "0", "--amount", "5000", "--owner", &m0]);
    let staked = h.obj(&cd, "committee", 30_010);
    let market = h.market("1", FEED, &genesis, &[]);
    let lib = h.lib(&funder, 4);
    let script = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (mut place, mut mat, offer_place, offer_take) = (script(&h, "KpfOrderPlace"), script(&h, "KpfOrderMatch"), script(&h, "KpfOfferPlaceBilateral"), script(&h, "KpfOfferTakeBilateral"));
    let mut chain: Vec<Transaction> = vec![];
    // Two positions of A (long) and B (short), each spending the copies the one before wrote.
    let mut positions = vec![];
    let mut first_anchor = String::new();
    for k in 0..2 {
        let mut orders = vec![];
        for (j, (who, way)) in [(&a, "long"), (&b, "short")].into_iter().enumerate() {
            let (dd, _) = h.build(who, &["order", "place", "--direction", way, "--market", &market, "--units", "10", "--price", "10", "--margin", "20", "--anchor", &lib.anchors[2 * k + j], "--registry", &lib.registry, "--script", &place]);
            chain.push(tx_in(&dd));
            orders.push(h.obj(&dd, "bilateral-order", 31_000));
            place = h.obj(&dd, "script-KpfOrderPlace", 31_000);
            if k == 0 && j == 0 {
                first_anchor = h.obj(&dd, "bilateral-anchor", 31_000);
            }
        }
        let (dd, _) = h.build(&funder, &["order", "match", "--long", &orders[0], "--short", &orders[1], "--script", &mat, "--price", "10", "--daa", "30500"]);
        chain.push(tx_in(&dd));
        positions.push(h.obj(&dd, "bilateral-position", 31_000));
        mat = h.obj(&dd, "script-KpfOrderMatch", 31_000);
    }
    // A offers its side of P1 (through the anchor its first order wrote again); C takes it.
    let (dd, _) = h.build(&a, &["offer", "place", "--position", &positions[0], "--price", "3", "--anchor", &first_anchor, "--registry", &lib.registry, "--script", &offer_place, "--daa", "30700"]);
    chain.push(tx_in(&dd));
    let note = h.obj(&dd, "offered-side", 31_000);
    let (dd, _) = h.build(&c, &["offer", "take", "--offer", &note, "--position", &positions[0], "--committee", &staked, "--script", &offer_take, "--price", "10", "--delta", "20"]);
    chain.push(tx_in(&dd));
    let taken = h.obj(&dd, "bilateral-position", 31_000);
    // The node before the chain: the library's and the registry's genesis alone.
    let genesis_txs: Vec<(Transaction, u64)> = [&lib.genesis, &lib.registry].iter().map(|f| {
        let v: Value = serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap();
        (kpf_protocol::tx::tx_from_rpc_json(&v["transaction"]).unwrap(), 30_050)
    }).collect();
    let st = Rc::new(RefCell::new(Shared { daa: 30_900, end: 30_910, sink: "c0".into(), outputs: standing(&genesis_txs), from: "none".into(), ids: vec![], bodies: vec![] }));
    let d2 = h.p("registry");
    let sync = |d2: &str| -> Vec<String> { ["registry", "sync", "--dir", d2, "--lib", &lib.genesis, "--registry", &lib.registry, "--node", "ws://fake:1"].iter().map(|s| s.to_string()).collect() };
    run_args(sync(&d2), st.clone()).unwrap();
    let cursor: Value = serde_json::from_str(&std::fs::read_to_string(format!("{d2}/cursor.json")).unwrap()).unwrap();
    assert_eq!(cursor["hash"], "c0", "it begins at the present");
    assert_eq!(files(&d2, "bilateral-anchor").len(), 4, "the four anchors");
    assert_eq!(std::fs::read_dir(format!("{d2}/scripts")).unwrap().count(), 93, "a copy of each of the 92, two of KpfPriceCite");
    // The node after the chain, accepted in `c1`; a delegate of A, begun with no file, listening, with the Indexer on its
    // connection.
    let mut all = genesis_txs.clone();
    all.extend(chain.iter().map(|t| (t.clone(), 31_000)));
    let bodies: Vec<Value> = chain.iter().map(|t| {
        let mut v = kpf_protocol::tx::rpc_json(t);
        v["verboseData"] = json!({ "transactionId": t.id().to_string() });
        v
    }).collect();
    let feed = h.p("feed.log");
    std::fs::write(&feed, format!("{}\n", json!({"tick": 31000, "t": 1_700_000_000_000u64, "p": 10}))).unwrap();
    let w = h.p("watch");
    std::fs::create_dir_all(&w).unwrap();
    let coins = h.funding_at(1_000, 30_000);
    let st = Rc::new(RefCell::new(Shared { daa: 31_100, end: 31_160, sink: "c1".into(), outputs: standing(&all), from: "c0".into(), ids: chain.iter().map(|t| t.id().to_string()).collect(), bodies }));
    let feed_arg = format!("{market}={feed}");
    let args: Vec<String> = ["executor", "run", "--dir", &w, "--watch-for", &a, "--listen", "--node", "ws://fake:1", "--sync-dir", &d2, "--sync-registry", &lib.registry, "--lib", &lib.genesis, "--bond-max", "1", "--feed-log", &feed_arg, "--funder", &c, "--funding", &coins, "--out-dir", &w].iter().map(|s| s.to_string()).collect();
    run_args(args, st.clone()).unwrap();
    assert_eq!(load().connections, 1, "the loop and the Indexer on one connection");
    // The Indexer: every object rebuilt, the spent ones moved, the two matches as trades.
    let rebuilt = files(&d2, "bilateral-position");
    assert_eq!(rebuilt.len(), 2, "P1 as C took it, and P2: {rebuilt:?}");
    let redeem = |f: &str| ObjFile::load(f).unwrap().redeem;
    assert!(rebuilt.iter().any(|f| redeem(f) == redeem(&taken)), "the taking rebuilt: P1 in C's hands");
    assert!(rebuilt.iter().any(|f| redeem(f) == redeem(&positions[1])), "the second match rebuilt");
    assert_eq!(files(&d2, "bilateral-order").len(), 0, "the orders were used up");
    assert_eq!(files(&format!("{d2}/spent"), "bilateral-order").len(), 4);
    assert_eq!(files(&format!("{d2}/spent"), "offered-side").len(), 1, "the note, taken");
    assert_eq!(files(&format!("{d2}/spent"), "bilateral-position").len(), 1, "P1 before the taking");
    assert_eq!(files(&d2, "bilateral-anchor").len(), 4, "the four anchors as they stand, each written again by a placement");
    let trades = std::fs::read_to_string(format!("{d2}/trades.jsonl")).unwrap();
    assert_eq!(trades.lines().count(), 2, "{trades}");
    // The delegate: P2 learnt from the folder, P1 (now C's and B's) not.
    let learnt = files(&w, "bilateral-position");
    assert_eq!(learnt.len(), 1, "{learnt:?}");
    assert_eq!(redeem(&learnt[0]), redeem(&positions[1]), "the delegate of A watches P2, learnt from the chain");
    // The candles drawn from the Indexer's folder.
    h.ok(&["market", "candles", "--dir", &d2, "--market", &market, "--now-daa", "31200"]);
    let t: Value = serde_json::from_str(&std::fs::read_to_string(format!("{d2}/trades.json")).unwrap()).unwrap();
    assert_eq!(t.as_array().map(Vec::len), Some(2), "{t}");
    drop(h);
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
        let dir = std::env::temp_dir().join(format!("kpf-indexer-cli-{tag}-{}", std::process::id()));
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
        let txid = format!("{:064x}", 0x1d3_0000u64 + self.n as u64);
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
