//! Review T38a at the command line: the holding fee on a position with both margins in it (docs/DESIGN-SWITCHES.md,
//! "As built, Part B"). Run in this process against a node of a script (`node::set_test_wire`), as `indexer_cli.rs`
//! runs the Indexer: no socket is opened, no node is used. The transactions are built at the command line (dry runs)
//! as one consistent chain. A test that shows a fault asserts the fault as found and says "to turn when corrected".

use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::process::Command;
use std::rc::Rc;
use std::time::Duration;

use kaspa_consensus_core::tx::Transaction;
use kpf_cli::files::ObjFile;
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

fn answer(added: &[(&str, &[Transaction])], removed: &[&str]) -> Value {
    json!({
        "removedChainBlockHashes": removed,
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

/// What a merge of two positions of A and B came to at the Indexer: its folder's positions after the sync, the ones it
/// put in `spent/`, the merged position the tool wrote, and what `show` said of the first position.
struct Merged {
    standing: Vec<String>,
    spent: usize,
    written: String,
    shown: String,
    /// Whether `position merge --both --partial FILE` with A's key alone was written, and what the tool said.
    partial: (bool, String),
    /// With a net after the merge: what `leg net` and the loop's net job said.
    netted: (String, String),
}

/// Two positions of A (long) and B (short), each of two orders matched, then merged by both keys at the command line;
/// with `fee`, of the fee book where the short pays 1 bp a day (A's long orders `--fee-bps -1`, B's short `--fee-bps
/// 1`), matched by `KpfOrderMatch` and merged by `KpfBiMergeHoldingFee`; without, of no fee, by `KpfOrderMatch`
/// and `KpfBiMerge`. The Indexer, given the market's file, then reads the chain: the orders and their match in one
/// block each, the merge last.
fn merged_at_the_indexer(h: &mut H, fee: bool) -> Merged {
    merged_at_the_indexer_then(h, fee, false)
}

/// As `merged_at_the_indexer`; with `net`, the merged position's two legs are then netted by A's loop (`executor run
/// --dir DIR --jobs net`, one pass: `leg net` by nobody's signature) and the net lands in a block of its own before the
/// Indexer reads the chain. `leg net` itself is run first, as a dry run, for what it says.
fn merged_at_the_indexer_then(h: &mut H, fee: bool, net: bool) -> Merged {
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let tag = if fee { "fee" } else { "plain" };
    let committee = h.p(&format!("committee-{tag}.json"));
    h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &committee]);
    let market = h.market(tag, FEED, &committee);
    let lib = h.lib(&funder, 4);
    let script = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let mut place = script(h, "KpfOrderPlace");
    let mut mat = script(h, if fee { "KpfOrderMatch" } else { "KpfOrderMatch" });
    let merge = script(h, if fee { "KpfBiMergeHoldingFee" } else { "KpfBiMerge" });
    let genesis_txs: Vec<(Transaction, u64)> = [&lib.genesis, &lib.registry]
        .iter()
        .map(|f| {
            let v: Value = serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap();
            (kpf_protocol::tx::tx_from_rpc_json(&v["transaction"]).unwrap(), 30_050)
        })
        .collect();
    let mut chain: Vec<(String, u64, Vec<Transaction>)> = vec![];
    let mut positions = vec![];
    for k in 0..2u64 {
        let at = 31_000 + 100 * k;
        let mut orders = vec![];
        let mut txs = vec![];
        for (j, (who, way, bps)) in [(&a, "long", "-1"), (&b, "short", "1")].into_iter().enumerate() {
            let mut args = vec!["order", "place", "--lib-unchecked", "--direction", way, "--market", &market, "--units", "10", "--price", "10", "--margin", "20", "--anchor", &lib.anchors[2 * k as usize + j], "--registry", &lib.registry, "--script", &place];
            if fee {
                args.extend(["--fee-bps", bps]);
            }
            let (dd, _) = h.build(who, &args);
            txs.push(tx_in(&dd));
            orders.push(h.obj(&dd, "bilateral-order", at));
            place = h.obj(&dd, "script-KpfOrderPlace", at);
        }
        chain.push((format!("o{k}"), at, txs));
        let daa = (at + 50).to_string();
        let (dd, _) = h.build(&funder, &["order", "match", "--long", &orders[0], "--short", &orders[1], "--script", &mat, "--price", "10", "--daa", &daa]);
        chain.push((format!("m{k}"), at + 50, vec![tx_in(&dd)]));
        positions.push(h.obj(&dd, "bilateral-position", at + 50));
        mat = h.obj(&dd, if fee { "script-KpfOrderMatch" } else { "script-KpfOrderMatch" }, at + 50);
    }
    let shown = h.ok(&["show", "--object", &positions[0], "--daa", "31500"]);
    // A's key alone, the merge written for B to sign last (`--partial`), as two participants each holding one key would.
    let part = h.p(&format!("partial-{tag}.json"));
    let fund = h.funding_at(100_000, 0);
    let (partial_ok, o1, o2) = h.run(&["position", "merge", "--position", &positions[0], "--with", &positions[1], "--both", "--partial", &part, "--script", &merge, "--funder", &a, "--funding", &fund, "--out-dir", &h.p(&format!("partial-out-{tag}"))]);
    let partial = (partial_ok, format!("{o1}{o2}"));
    let (dd, out) = h.build(&a, &["position", "merge", "--position", &positions[0], "--with", &positions[1], "--both", "--key", &b, "--script", &merge]);
    assert!(out.contains("one bilateral position of 2 legs"), "{out}");
    chain.push(("g".into(), 31_300, vec![tx_in(&dd)]));
    let mut written = h.obj(&dd, "bilateral-position", 31_300);
    let mut netted = (String::new(), String::new());
    if net {
        let twin = script(h, "KpfBiNetHoldingFee");
        let fund = h.funding_at(100_000, 31_600);
        let (ok, o1, o2) = h.run(&["leg", "net", "--position", &written, "--script", &twin, "--funder", &a, "--funding", &fund, "--out-dir", &h.p("leg-net")]);
        assert!(ok, "leg net: {o2}{o1}");
        let dir = h.p("loop-net");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::copy(&written, format!("{dir}/merged.json")).unwrap();
        let fund = h.funding_at(100_000, 31_600);
        let (ok, l1, l2) = h.run(&["executor", "run", "--dir", &dir, "--jobs", "net", "--net-fee-script", &twin, "--funder", &a, "--funding", &fund, "--out-dir", &h.p("loop-net-out")]);
        assert!(ok, "the loop's net: {l2}{l1}");
        let dd = h.p("loop-net-out/dry-run");
        chain.push(("n".into(), 31_700, vec![tx_in(&dd)]));
        written = h.obj(&dd, "bilateral-position", 31_700);
        netted = (o1, l1);
    }
    // The Indexer: at the present first, then the chain.
    let d = h.p(if fee { "registry-fee" } else { "registry-plain" });
    let sync: Vec<String> = ["registry", "sync", "--dir", &d, "--lib", &lib.genesis, "--registry", &lib.registry, "--node", "ws://fake:1", "--market", &market].iter().map(|s| s.to_string()).collect();
    run_args(sync.clone(), Rc::new(RefCell::new(Shared { daa: 30_900, end: 30_910, sink: "c0".into(), outputs: standing(&genesis_txs), chain: BTreeMap::new(), blocks: BTreeMap::new() }))).unwrap();
    let mut all = genesis_txs.clone();
    let mut blocks = BTreeMap::new();
    for (c, daa, txs) in &chain {
        all.extend(txs.iter().map(|t| (t.clone(), *daa)));
        block(&mut blocks, c, *daa, txs);
    }
    let added: Vec<(&str, &[Transaction])> = chain.iter().map(|(c, _, t)| (c.as_str(), t.as_slice())).collect();
    let read = answer(&added, &[]);
    let (now, sink) = if net { (31_800, "n") } else { (31_400, "g") };
    run_args(sync, Rc::new(RefCell::new(Shared { daa: now, end: now + 10, sink: sink.into(), outputs: standing(&all), chain: [("c0".to_string(), read)].into_iter().collect(), blocks }))).unwrap();
    Merged { standing: files(&d, "bilateral-position"), spent: files(&format!("{d}/spent"), "bilateral-position").len(), written, shown, partial, netted }
}

/// T38a-1, the tool (brief point 6). Corrected: the chain's readers rebuild a merge by `KpfBiMergeHoldingFee` as they
/// rebuild one by `KpfBiMerge` (`bwatch::candidates`). Found: the Indexer read two fee positions matched and then merged
/// by the twin, put both in `spent/`, and did not rebuild the merged position, so a delegate that learns from it never
/// watched it. Now its folder holds the merged position, the very one the tool wrote, as of the same chain with no fee.
///
/// T38a-2, the tool (brief points 5 and 6). Corrected: `position merge --both --partial FILE` of fee positions with A's
/// key alone is written for B to sign last (`key sign`), as of positions of no fee. Found: refused, for it took both
/// secret keys in one run.
#[test]
fn t38a_1_and_2_a_fee_merge_is_rebuilt_by_the_indexer_and_written_for_the_other_key() {
    let mut h = H::new("t38a-merge");
    let plain = merged_at_the_indexer(&mut h, false);
    assert_eq!(plain.standing.len(), 1, "no fee: the merged position rebuilt: {:?}", plain.standing);
    assert_eq!(ObjFile::load(&plain.standing[0]).unwrap().redeem, ObjFile::load(&plain.written).unwrap().redeem, "no fee: the one the tool wrote");
    assert_eq!(plain.spent, 2);
    assert!(plain.partial.0, "no fee: written for B to sign last: {}", plain.partial.1);
    let fee = merged_at_the_indexer(&mut h, true);
    assert_eq!(fee.spent, 2, "the two fee positions read, then spent by the merge");
    assert_eq!(fee.standing.len(), 1, "the merged fee position rebuilt: {:?}", fee.standing);
    assert_eq!(ObjFile::load(&fee.standing[0]).unwrap().redeem, ObjFile::load(&fee.written).unwrap().redeem, "the one the tool wrote");
    assert!(fee.partial.0 && fee.partial.1.contains("waits for the signature of"), "written for B to sign last: {}", fee.partial.1);
    drop(h);
}

/// T38a-6, the tool's words (brief point 6). Corrected: `show` of a leg whose fee is below zero says who pays it ("B pays
/// A") and the constant rule "(the long pays where the fee is above zero, the short where it is below)". Found: "(the
/// short pays where the fee is above zero)", the payer of the leg's own sign in a sentence about the other sign.
#[test]
fn t38a_6_show_of_a_fee_below_zero_says_the_rule_of_both_signs() {
    let mut h = H::new("t38a-show");
    let fee = merged_at_the_indexer(&mut h, true);
    assert!(fee.shown.contains("B pays A"), "{}", fee.shown);
    assert!(fee.shown.contains("(the long pays where the fee is above zero, the short where it is below)") && !fee.shown.contains("(the short pays where the fee is above zero)"), "{}", fee.shown);
    drop(h);
}

/// The net's twin at the command line (docs/DESIGN-SWITCHES.md, its section on the net's twin): the two fee positions
/// merged by both keys, then their two legs (both A long, B paying 1 bp a day) netted by nobody's signature: `leg net`
/// says what the fees move and write, and A's loop (`executor run --dir DIR --jobs net`) sends the same net by
/// `KpfBiNetHoldingFee`; the Indexer reads the chain to it and rebuilds the netted position, the very one the loop wrote,
/// the matched and the merged positions in `spent/`.
#[test]
fn the_nets_twin_by_leg_net_and_the_loop_rebuilt_by_the_indexer() {
    let mut h = H::new("t38-net");
    let fee = merged_at_the_indexer_then(&mut h, true, true);
    let (said, looped) = &fee.netted;
    assert!(said.contains("KpfBiNetHoldingFee") && said.contains("signed by nobody") && said.contains("HOLDING FEE: the leg of the earlier clock pays") && said.contains("HOLDING FEE: the combined leg's fee is the two days summed") && said.contains("B pays A"), "{said}");
    assert!(looped.contains("net: the legs 0 and 1") && looped.contains("the position goes on with 1 legs"), "{looped}");
    assert_eq!(fee.spent, 3, "the two matched positions and the merged one");
    assert_eq!(fee.standing.len(), 1, "the netted position rebuilt: {:?}", fee.standing);
    assert_eq!(ObjFile::load(&fee.standing[0]).unwrap().redeem, ObjFile::load(&fee.written).unwrap().redeem, "the one the loop wrote");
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
        let dir = std::env::temp_dir().join(format!("kpf-t38a-cli-{tag}-{}", std::process::id()));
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
        if !std::path::Path::new(&path).exists() {
            self.ok(&["key", "create", "--out", &path]);
        }
        path
    }
    fn market(&mut self, tag: &str, feed_text: &str, genesis: &str) -> String {
        let feed = self.p(&format!("feed{tag}.txt"));
        std::fs::write(&feed, feed_text).unwrap();
        let market = self.p(&format!("market{tag}.json"));
        if !std::path::Path::new(&market).exists() {
            self.ok(&["market", "create", "--committee", genesis, "--feed", &feed, "--out", &market]);
        }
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
        let txid = format!("{:064x}", 0x38a_0000u64 + self.n as u64);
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
