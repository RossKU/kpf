//! Live run 37: the Indexer of a bilateral registry in a folder that a participant's loop keeps too (`executor run
//! --dir D --sync-dir D`). In each round the loop reads its own objects first: where it reads a spender before the
//! registry does, it moves what was spent to `D/spent/` and writes what the spender made. The Indexer then met that
//! transaction with nothing of the folder spent, rebuilt nothing ("made []; NOT rebuilt: output(s) [0, 2]"), and owed
//! those outputs for as long as they stood. Now it reads what the transaction spent from `spent/` and rebuilds as the
//! loop did.
//!
//! The chain, built at the command line (dry runs), each transaction spending the copies the one before wrote: A opens
//! a reserve and places an order behind it, B places an order in the position taking a side behind, they are matched.
//! B closes at 7 KAS a unit while the market is at 10: a lie whose note asks A's reserve more than the position holds,
//! so it shows that reserve and writes it again as it was (outputs 0 and 2). A's delegate, in the Indexer's folder,
//! disputes it; nobody answers, and the point lapses: the position again. Each of the loop's transactions is put in the
//! chain before its next round. After each round the Indexer owes nothing, and holds what the loop holds.
//! Run in this process against a node of a script (`node::set_test_wire`): no socket is opened, no node is used.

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
    kpf_protocol::tx::tx_from_rpc_json(&read(&f.display().to_string())["transaction"]).unwrap()
}

fn files(dir: &str, kind: &str) -> Vec<String> {
    let want = format!("-{kind}.json");
    let mut v: Vec<String> = std::fs::read_dir(dir).map(|rd| rd.map(|e| e.unwrap().path().display().to_string()).filter(|p| p.ends_with(&want)).collect()).unwrap_or_default();
    v.sort();
    v
}

fn read(f: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap()
}

/// The chain as the node holds it: its transactions with their landings, its chain blocks `c1`, `c2`, ... and the
/// answers that lead from each to the next.
struct Chain {
    txs: Vec<(Transaction, u64)>,
    chain: BTreeMap<String, Value>,
    blocks: BTreeMap<String, Value>,
    k: usize,
}

impl Chain {
    /// One block of `txs` at `daa`, accepted by the node; nobody reads it yet.
    fn block(&mut self, daa: u64, txs: Vec<Transaction>) {
        assert!(!txs.is_empty(), "a block of nothing");
        let (prev, next) = (format!("c{}", self.k), format!("c{}", self.k + 1));
        self.k += 1;
        block(&mut self.blocks, &next, daa, &txs);
        self.chain.insert(prev, answer(&[(next.as_str(), txs.as_slice())]));
        self.txs.extend(txs.iter().map(|t| (t.clone(), daa)));
    }

    /// The node at `daa`, its sink the newest block, listing what stands and the funder's coin `coin` of `key`.
    fn node(&self, daa: u64, funder: &str, coins: &str) -> Rc<RefCell<Shared>> {
        let mut outputs = standing(&self.txs);
        let key = kpf_cli::keys::party(funder, Network::Testnet10).unwrap();
        let me = kpf_protocol::network::p2pk_address(&key, Network::Testnet10);
        let c = read(coins)[0].clone();
        outputs.insert(me.clone(), vec![json!({"address": me, "outpoint": {"transactionId": c["txid"], "index": c["index"]}, "utxoEntry": {"amount": c["amount"], "blockDaaScore": c["daa"]}})]);
        Rc::new(RefCell::new(Shared { daa, end: daa + 1, sink: format!("c{}", self.k), outputs, chain: self.chain.clone(), blocks: self.blocks.clone() }))
    }
}

/// What the Indexer's store says it owes: the outputs under the registry it did not rebuild.
fn unrebuilt(d: &str) -> Vec<Value> {
    read(&format!("{d}/place.json")).get("unrebuilt").and_then(Value::as_array).cloned().unwrap_or_default()
}

#[test]
fn the_indexer_rebuilds_what_a_loop_in_its_folder_read_first() {
    let mut h = H::new("shared");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market();
    let lib = h.lib(&funder, 4);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    // A's reserve, its order behind it, B's order in the position taking a side behind, the match with A's take.
    let mut first: Vec<Transaction> = vec![];
    let (d, _) = h.build(&a, &["reserve", "open", "--form", "bilateral", "--market", &market, "--held", "300", "--lib", &lib.genesis, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &s(&h, "KpfResOpenBilateral")]);
    first.push(tx_in(&d));
    let ra = h.obj(&d, "either-reserve", 31_000);
    let (d, _) = h.build(&a, &["order", "place", "--lib-unchecked", "--reserve", &ra, "--direction", "long", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlace")]);
    first.push(tx_in(&d));
    let long = h.obj(&d, "either-order", 31_000);
    let place2 = h.obj(&d, "script-KpfOrderPlace", 31_000);
    let (d, _) = h.build(&b, &["order", "place", "--takes-behind", "--margin", "20", "--direction", "short", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[2], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &place2]);
    first.push(tx_in(&d));
    let short = h.obj(&d, "either-order", 31_000);
    let takes = h.objs(&lib.dir, "script-KpfResTakeLeg", 30_050);
    let (d, _) = h.build(&funder, &["order", "match", "--long", &long, "--short", &short, "--reserve", &ra, "--take", &takes[0], "--script", &s(&h, "KpfOrderMatchBehind")]);
    first.push(tx_in(&d));
    let pos = h.obj(&d, "either-position", 31_000);
    h.objs(&d, "either-reserve", 31_000);
    // B's close at 7 while the market is at 10: its note asks A's reserve more than the position holds, so it shows that
    // reserve (its file beside the position's) and writes it again as it was.
    let (d, out) = h.build(&b, &["position", "close", "--position", &pos, "--side", "b", "--price", "7", "--t0", "31000", "--script", &s(&h, "KpfBiStateBehind")]);
    assert!(out.contains("it shows that reserve"), "{out}");
    let lie = tx_in(&d);
    assert_eq!(lie.outputs.len(), 4, "the statement, the copy, the reserve again, the change");
    let copy = h.obj(&d, "script-KpfBiStateBehind", 31_010);
    // The Indexer begun before the chain, then reading the first block: the folder holds A's position and reserve.
    let genesis_txs: Vec<(Transaction, u64)> = [&lib.genesis, &lib.registry].iter().map(|f| (kpf_protocol::tx::tx_from_rpc_json(&read(f)["transaction"]).unwrap(), 30_050)).collect();
    let mut ch = Chain { txs: genesis_txs, chain: BTreeMap::new(), blocks: BTreeMap::new(), k: 0 };
    let dir = h.p("registry");
    let sync: Vec<String> = ["registry", "sync", "--dir", &dir, "--lib", &lib.genesis, "--registry", &lib.registry, "--market", &market, "--node", "ws://fake:1"].iter().map(|s| s.to_string()).collect();
    let coins = h.funding_at(1_000, 30_000);
    run_args(sync.clone(), ch.node(30_900, &funder, &coins)).unwrap();
    ch.block(31_000, first);
    run_args(sync, ch.node(31_005, &funder, &coins)).unwrap();
    assert_eq!(files(&dir, "either-position").len(), 1, "the match's position");
    assert_eq!(files(&dir, "either-reserve").len(), 1, "A's reserve after its take");
    // A's delegate keeps the same folder as the registry's.
    let feed = h.p("feed.log");
    std::fs::write(&feed, format!("{}\n", json!({"tick": 31000, "t": 1_700_000_000_000u64, "p": 10}))).unwrap();
    let feed_arg = format!("{market}={feed}");
    let mut n = 0;
    let mut round = |h: &H, ch: &Chain, daa: u64| -> Vec<(String, Transaction)> {
        n += 1;
        let out = h.p(&format!("loop-out{n}"));
        let args: Vec<String> = ["executor", "run", "--dir", &dir, "--watch-for", &a, "--rounds", "1", "--bond-max", "100", "--funder", &funder, "--funding", &coins, "--out-dir", &out, "--feed-log", &feed_arg, "--node", "ws://fake:1", "--fee-rate", "100", "--sync-dir", &dir, "--sync-registry", &lib.registry, "--lib", &lib.genesis].iter().map(|s| s.to_string()).collect();
        run_args(args, ch.node(daa, &funder, &coins)).unwrap();
        files(&format!("{out}/dry-run"), "tx").iter().map(|f| (read(f)["title"].as_str().unwrap_or("").to_string(), kpf_protocol::tx::tx_from_rpc_json(&read(f)["transaction"]).unwrap())).collect()
    };
    let titles = |v: &[(String, Transaction)]| v.iter().map(|(t, _)| t.clone()).collect::<Vec<_>>();
    round(&h, &ch, 31_008);
    assert!(unrebuilt(&dir).is_empty(), "{:?}", unrebuilt(&dir));
    // The lie lands. The loop reads its position and its reserve spent by it first, and moves them to `spent/`; then the
    // Indexer reads the same transaction. As built: "made []; NOT rebuilt: output(s) [0, 2]", owed.
    ch.block(31_010, vec![lie.clone()]);
    let sent = round(&h, &ch, 31_020);
    let dispute: Vec<Transaction> = sent.iter().filter(|(t, _)| t == "statement dispute").map(|(_, x)| x.clone()).collect();
    assert_eq!(dispute.len(), 1, "the lie disputed: {:?}", titles(&sent));
    assert_eq!(files(&format!("{dir}/spent"), "either-position").len(), 1, "the position, read spent by the loop");
    assert!(unrebuilt(&dir).is_empty(), "the statement and the reserve shown again are rebuilt by the Indexer too, not owed: {:?}", unrebuilt(&dir));
    let stated = files(&dir, "either-statement");
    assert_eq!(stated.len(), 1, "{stated:?}");
    let reserves = files(&dir, "either-reserve");
    assert_eq!(reserves.len(), 1, "{reserves:?}");
    for (f, i) in [(&stated[0], 0), (&reserves[0], 2)] {
        let v = read(f);
        assert_eq!((v["outpoint"]["txid"].as_str(), v["outpoint"]["index"].as_u64()), (Some(lie.id().to_string().as_str()), Some(i)), "{f}");
        assert_eq!(v["daa"], json!(31_010), "{f}: the landing the chain's");
    }
    // The dispute lands: the loop reads the statement spent first; the Indexer rebuilds the disputed point.
    ch.block(31_030, dispute.clone());
    round(&h, &ch, 31_040);
    assert!(unrebuilt(&dir).is_empty(), "{:?}", unrebuilt(&dir));
    assert_eq!(files(&dir, "either-pointed").len(), 1, "the disputed point");
    // Nobody answers: the point lapses (a price point at 1,800 DAA, at a time of the loop's drawing by 33,430). The loop
    // reads the point spent first; the Indexer rebuilds the position again. As built: "made []; NOT rebuilt: output(s) [0]".
    let sent = round(&h, &ch, 33_430);
    let lapse: Vec<Transaction> = sent.iter().filter(|(t, _)| t.contains("lapse")).map(|(_, x)| x.clone()).collect();
    assert_eq!(lapse.len(), 1, "the lapse: {:?}", titles(&sent));
    ch.block(33_440, lapse.clone());
    round(&h, &ch, 33_450);
    assert!(unrebuilt(&dir).is_empty(), "the position again is rebuilt by the Indexer too, not owed: {:?}", unrebuilt(&dir));
    assert_eq!(files(&dir, "either-pointed").len(), 0);
    let again = files(&dir, "either-position");
    assert_eq!(again.len(), 1, "{again:?}");
    assert_eq!(read(&again[0])["outpoint"]["txid"].as_str(), Some(lapse[0].id().to_string().as_str()), "the position the lapse wrote");
    let own = files(&format!("{}/dry-run", h.p("loop-out4")), "either-position");
    assert_eq!(own.len(), 1, "the position the loop's lapse wrote: {own:?}");
    assert_eq!(read(&again[0])["redeem"], read(&own[0])["redeem"], "the Indexer's position again is the loop's");
    // B closes at the market's price, 9 KAS a unit at 33,700 (its time after the lie), on the copy the lie wrote. The loop
    // reads the position spent first; the Indexer rebuilds the statement.
    std::fs::write(&feed, format!("{}\n{}\n", json!({"tick": 31000, "t": 1_700_000_000_000u64, "p": 10}), json!({"tick": 33700, "t": 1_700_000_270_000u64, "p": 9}))).unwrap();
    let (d, out) = h.build(&b, &["position", "close", "--position", &again[0], "--side", "b", "--price", "9", "--t0", "33700", "--script", &copy]);
    assert!(out.contains("the end at 9 KAS"), "{out}");
    ch.block(33_710, vec![tx_in(&d)]);
    let sent = round(&h, &ch, 33_800);
    assert!(sent.is_empty(), "the close at the market's price is the rule's: {:?}", titles(&sent));
    assert!(unrebuilt(&dir).is_empty(), "{:?}", unrebuilt(&dir));
    assert_eq!(files(&dir, "either-statement").len(), 1, "B's close");
    // It stands its dispute period; the loop applies it. The loop reads the statement spent first; the Indexer rebuilds
    // the end's note.
    let sent = round(&h, &ch, 34_910);
    let apply: Vec<Transaction> = sent.iter().filter(|(t, _)| t == "statement apply").map(|(_, x)| x.clone()).collect();
    assert_eq!(apply.len(), 1, "the apply: {:?}", titles(&sent));
    ch.block(34_920, apply);
    let sent = round(&h, &ch, 35_000);
    assert!(unrebuilt(&dir).is_empty(), "{:?}", unrebuilt(&dir));
    assert_eq!(files(&dir, "either-note").len(), 1, "the end's note");
    // The same round applies the note to A's reserve. The loop reads the note and the reserve spent first; the Indexer
    // rebuilds the reserve after it.
    let paid: Vec<Transaction> = sent.iter().filter(|(t, _)| t.contains("note")).map(|(_, x)| x.clone()).collect();
    assert_eq!(paid.len(), 1, "the note applied: {:?}", titles(&sent));
    ch.block(35_010, paid.clone());
    round(&h, &ch, 35_020);
    assert!(unrebuilt(&dir).is_empty(), "{:?}", unrebuilt(&dir));
    let reserves = files(&dir, "either-reserve");
    assert_eq!(reserves.len(), 1, "{reserves:?}");
    assert_eq!(read(&reserves[0])["outpoint"]["txid"].as_str(), Some(paid[0].id().to_string().as_str()), "A's reserve after the note");
    assert_eq!(read(&reserves[0])["held"], json!(29_080_000_000u64), "300 KAS held, 0.8 KAS of the note in, 10 KAS paid to B");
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
        let dir = std::env::temp_dir().join(format!("kpf-live37-{tag}-{}", std::process::id()));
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
        let txid = format!("{:064x}", 0x137_0000u64 + self.n as u64);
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

const FEED: &str = "kpf feed definition v1\nquantity: example underlying\nunit: KAS per whole unit\nsources: median of three named public sources\ntime: the price at the DAA score t0, mapped to the accepting block's timestamp\nsessions: always open\n";
