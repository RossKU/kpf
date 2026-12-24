//! Review IR3 at the command line: the watch's loop (`executor run`) as the target. The folders and the chain are built
//! from files as `listen_cli.rs` and `either_watch_cli.rs` build them (dry runs, `--funding FILE`), and the loop is run
//! either a round at a time over a folder (no node) or listening in this process against a node of a script
//! (`node::set_test_wire`): no socket is opened, no node is used. The harness is `listen_cli.rs`'s, copied.
//!
//! A test `ir3_<n>_..._refused` keeps the attack of finding IR3-n and shows it fails since the tool's corrections
//! (docs/DESIGN-IR-CORRECTIONS.md, "As built, the tool"), and prints what it measured (`cargo test ... -- --nocapture`);
//! `ir3_6_...` and `ir4_6_...` show two corrections that have no attack of their own here.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::PathBuf;
use std::process::Command;
use std::rc::Rc;
use std::time::{Duration, Instant};

use kaspa_consensus_core::subnets::SUBNETWORK_ID_NATIVE;
use kaspa_consensus_core::tx::{CovenantBinding, Transaction, TransactionInput, TransactionOutpoint, TransactionOutput};
use kpf_cli::files::ObjFile;
use kpf_cli::node::{load_reset, set_test_heard_fresh, set_test_wire, Wire};
use kpf_protocol::network::{p2pk_address, p2sh_address, spk_address, Network};
use serde_json::{json, Value};

const KAS: u64 = 100_000_000;

// ------------------------------------------------------------------------------------------------- the node of a script

/// The node (as `listen_cli.rs`'s): its DAA score goes up by one each time the loop waits for a notification, to `end`;
/// it answers from a table of outputs by address, or from a chain (`mini`). `refuse`: the refusals of the next
/// submissions, in order. `busy`: the transactions it says it holds waiting (`getMempoolEntry` answers them; every other
/// is "not found"). `submit_at`: this machine's clock at each submission.
#[derive(Default)]
struct Shared {
    daa: u64,
    end: u64,
    outputs: BTreeMap<String, Vec<Value>>,
    sent: Vec<Value>,
    sent_at: Vec<u64>,
    refuse: VecDeque<String>,
    submits: Vec<u64>,
    submit_at: Vec<Instant>,
    busy: BTreeSet<String>,
    mini: Option<Mini>,
}

/// A node of a chain: its chain blocks, each with the DAA score it landed at and the transactions it accepted; the
/// outputs of the table before them (`base`), what stands being that less what they spent and with what they made; a
/// transaction sent is taken in a block at the next score; `sends` are another key's transactions, each taken in a
/// block of its own at its score. No reorganization (the reference's `listen_cli.rs` has them).
struct Mini {
    chain: Vec<(String, u64, Vec<Transaction>)>,
    waiting: Vec<Transaction>,
    base: BTreeMap<String, Vec<Value>>,
    sends: Vec<(u64, Transaction)>,
    made: usize,
    spk: bool,
}

impl Mini {
    fn new(first: &str, daa: u64, base: BTreeMap<String, Vec<Value>>) -> Mini {
        Mini { chain: vec![(first.to_string(), daa, vec![])], waiting: vec![], base, sends: vec![], made: 0, spk: false }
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
                    let mut u = json!({"amount": o.value, "blockDaaScore": daa});
                    if let Some(c) = o.covenant {
                        u["covenantId"] = json!(c.covenant_id.to_string());
                    }
                    if self.spk {
                        u["scriptPublicKey"] = json!(kpf_protocol::tx::spk_hex(&o.script_public_key));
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
        Some(json!({"block": {"header": {"daaScore": daa, "blueScore": daa}, "verboseData": {"mergeSetBluesHashes": [format!("m-{h}")], "mergeSetRedsHashes": []}}}))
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
        if v["method"] == "submitTransactionReplacement" {
            // (Review IR3-4: a replacement of a waiting transaction, taken.)
            st.submits.push(d);
            st.submit_at.push(Instant::now());
            let t = kpf_protocol::tx::tx_from_rpc_json(&v["params"]["transaction"]).unwrap();
            self.incoming.push_back(json!({"id": v["id"], "method": v["method"], "params": {"transactionId": t.id().to_string()}}).to_string());
            return Ok(());
        }
        if v["method"] == "submitTransaction" {
            st.submits.push(d);
            st.submit_at.push(Instant::now());
            if let Some(no) = st.refuse.pop_front() {
                self.incoming.push_back(json!({"id": v["id"], "error": {"message": no}}).to_string());
                return Ok(());
            }
        }
        if v["method"] == "getMempoolEntry" {
            let id = v["params"]["transactionId"].as_str().unwrap_or("").to_string();
            let f = if st.busy.contains(&id) { json!({"id": v["id"], "method": v["method"], "params": {"mempoolEntry": {"fee": 1, "isOrphan": false}}}) } else { json!({"id": v["id"], "error": {"message": "transaction not found in the mempool"}}) };
            self.incoming.push_back(f.to_string());
            return Ok(());
        }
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
                "getUtxosByCovenantIds" => Some(Ok(kpf_cli::node::fake::under(&m.outputs().into_values().flatten().collect::<Vec<_>>(), p))),
                "getTransactionsByAcceptingBlock" => {
                    let txs: Vec<(u64, &kaspa_consensus_core::tx::Transaction)> = m.chain.iter().flat_map(|(_, d, b)| b.iter().map(move |t| (*d, t))).collect();
                    Some(kpf_cli::node::fake::accepted(&txs, &m.base.values().flatten().cloned().collect::<Vec<_>>(), p))
                }
                "getVirtualChainFromBlock" => Some(m.answer(p["startHash"].as_str().unwrap())),
                "getBlock" => Some(m.block(p["hash"].as_str().unwrap()).ok_or_else(|| format!("node rejected the request: block {} not found", p["hash"]))),
                "submitTransaction" => {
                    let t = kpf_protocol::tx::tx_from_rpc_json(&p["transaction"]).unwrap();
                    let id = t.id().to_string();
                    if !m.waiting.iter().any(|w| w.id() == t.id()) && !m.chain.iter().any(|(_, _, b)| b.iter().any(|x| x.id() == t.id())) {
                        m.waiting.push(t);
                    }
                    Some(Ok(json!({"transactionId": id})))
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
            "getUtxosByCovenantIds" => kpf_cli::node::fake::under(&st.outputs.values().flatten().cloned().collect::<Vec<_>>(), &v["params"]),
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
    s.sent.iter().zip(&s.sent_at).filter(|(v, _)| v["method"] == "submitTransaction").map(|(v, d)| (*d, kpf_protocol::tx::tx_from_rpc_json(&v["params"]["transaction"]).unwrap())).collect()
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

/// `src` written to `to` with its landing set to `daa`.
fn landed_at(src: &str, daa: u64, to: &str) {
    let mut v = read(src);
    v["daa"] = json!(daa);
    std::fs::write(to, serde_json::to_string_pretty(&v).unwrap()).unwrap();
}

// ------------------------------------------------------------------------------- a folder of positions of A and B (183)

/// `n` positions of A (long) and B (short), 1 unit at 10 KAS, 40 KAS a side (a statement's bond 8 KAS), each in the
/// watch's folder as `positionK.json`; the funder C's key, a feed log reading 10 at 31,000, the library's folder.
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
        let (dd, _) = h.build(who, &["order", "place", "--lib-unchecked", "--direction", way, "--market", &market, "--units", "1", "--price", "10", "--margin", "40", "--anchor", &lib.anchors[k], "--registry", &lib.registry, "--script", &place]);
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
    std::fs::write(&feed, format!("{}\n", json!({"tick": 31000, "t": 1_700_000_000_000u64, "p": 10}))).unwrap();
    Made { h, w, a, b, c, market, feed, lib: lib.dir, positions }
}

/// B's close alone of `position` at the grid time 31,000 at 20 KAS a unit (the feed reads 10: a lie): its dry run's
/// folder.
fn lie_dir(m: &mut Made, position: &str) -> String {
    let state = m.h.obj(&m.lib, "script-KpfBiState", 30_050);
    let (dd, _) = m.h.build_at(&m.b, 31_000, &["position", "close", "--position", position, "--side", "b", "--t0", "31000", "--price", "20", "--force", "--script", &state]);
    dd
}

/// The lie on `position` landed at `landed`, in the watch's folder as `name` in the position's place.
fn lie_in_folder(m: &mut Made, k: usize, name: &str, landed: u64) -> String {
    let pos = m.positions[k].clone();
    let dd = lie_dir(m, &pos);
    let close = m.h.obj(&dd, "bilateral-statement", landed);
    std::fs::remove_file(&pos).unwrap();
    let path = format!("{}/{name}", m.w);
    std::fs::copy(&close, &path).unwrap();
    path
}

/// The node's table: every bilateral object of the watch's folder at its address and landing, `coins` coins of 1,000
/// KAS of the funder C, and the library's copies.
fn table_of(m: &Made, coins: u32) -> BTreeMap<String, Vec<Value>> {
    let mut t: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    let mut put = |f: &str, daa: u64| {
        let o = ObjFile::load(f).unwrap();
        let a = p2sh_address(&o.redeem, Network::Testnet10);
        t.entry(a.clone()).or_default().push(json!({"address": a, "outpoint": {"transactionId": o.op.transaction_id.to_string(), "index": o.op.index}, "utxoEntry": {"amount": o.amount, "blockDaaScore": o.daa.unwrap_or(daa), "covenantId": o.covenant_id.to_string()}}));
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

/// A delegate of A listening on the node of a script, with C's coins, submitting.
fn delegate_args(m: &Made, more: &[&str]) -> Vec<String> {
    let feed = format!("{}={}", m.market, m.feed);
    let mut v: Vec<String> = ["executor", "run", "--dir", &m.w, "--watch-for", &m.a, "--listen", "--node", "ws://fake:1", "--feed-log", &feed, "--bond-max", "20", "--scripts", &m.lib, "--funder", &m.c, "--out-dir", &m.w, "--submit"].iter().map(|s| s.to_string()).collect();
    v.extend(more.iter().map(|s| s.to_string()));
    v
}

/// One round of a delegate of A over the folder alone (no node), at `daa`, on the funding file `coins`.
fn folder_round(m: &Made, daa: &str, coins: &str, bond_max: &str) -> String {
    let feed = format!("{}={}", m.market, m.feed);
    m.h.ok(&["executor", "run", "--dir", &m.w, "--watch-for", &m.a, "--bond-max", bond_max, "--scripts", &m.lib, "--daa", daa, "--rounds", "1", "--funder", &m.c, "--funding", coins, "--out-dir", &m.w, "--feed-log", &feed])
}

// ================================================================================================== the findings

/// IR3-1 (high), TURNED by the tool (docs/DESIGN-IR-CORRECTIONS.md, "As built, the tool"). A position with a side behind
/// a reserve (the 249 form): A behind its reserve R, B in the position. B closes at 7 KAS a unit while the market is at
/// 10 (a lie: A's reserve pays B what it does not owe). A's delegate runs from its own folder (the position's file),
/// listening, with no `--sync-dir`. The lie lands at 31,010; the delegate is woken by the position's output and reads
/// the chain. The attack: its walk followed only the copies of the nineteen scripts of the 183 form, so the lie's
/// spender was never found and nothing was disputed. Now the walk follows every script of the 249 form that spends a
/// watched object (`WALKED`, `KpfBiStateBehind` among them): the lie is read, rebuilt and disputed in the round it lands,
/// well before the last time to dispute (31,700).
#[test]
fn ir3_1_a_loop_without_the_registrys_folder_reads_a_lie_on_the_249_form_refused() {
    let mut h = H::new("ir3-1");
    let (funder, a, b, c) = (h.key("funder"), h.key("a"), h.key("b"), h.key("c"));
    let genesis_c = h.p("committee.json");
    h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &genesis_c]);
    let market = h.market("1", FEED, &genesis_c, &[]);
    let lib = h.lib(&funder, 4);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let mut chain: Vec<Transaction> = vec![];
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
    let (d, out) = h.build(&b, &["position", "close", "--position", &pos, "--side", "b", "--price", "7", "--t0", "31000", "--script", &s(&h, "KpfBiStateBehind")]);
    assert!(out.contains("the end at 7 KAS"), "{out}");
    let lie = tx_in(&d);
    // The node: the library's genesis, the registry, the chain to the match; C's coin. The lie lands at 31,010.
    let mut all: Vec<(Transaction, u64)> = [&lib.genesis, &lib.registry].iter().map(|f| (kpf_protocol::tx::tx_from_rpc_json(&read(f)["transaction"]).unwrap(), 30_050)).collect();
    all.extend(chain.iter().map(|t| (t.clone(), 31_000)));
    let mut base = standing(&all);
    let key = kpf_cli::keys::party(&c, Network::Testnet10).unwrap();
    let me = p2pk_address(&key, Network::Testnet10);
    base.insert(me.clone(), vec![json!({"address": me, "outpoint": {"transactionId": format!("{:064x}", 0x5151u64), "index": 0}, "utxoEntry": {"amount": 1_000 * KAS, "blockDaaScore": 30_000}})]);
    let mut mini = Mini::new("c0", 31_000, base);
    mini.spk = true;
    mini.sends.push((31_010, lie.clone()));
    // A's delegate: its own folder, the position alone.
    let w = h.p("watch");
    std::fs::create_dir_all(&w).unwrap();
    std::fs::copy(&pos, format!("{w}/position.json")).unwrap();
    let feed = h.p("feed.log");
    std::fs::write(&feed, format!("{}\n", json!({"tick": 31000, "t": 1_700_000_000_000u64, "p": 10}))).unwrap();
    let feed_arg = format!("{market}={feed}");
    let st = Rc::new(RefCell::new(Shared { daa: 31_000, end: 31_100, mini: Some(mini), ..Default::default() }));
    let args: Vec<String> = ["executor", "run", "--dir", &w, "--watch-for", &a, "--listen", "--node", "ws://fake:1", "--feed-log", &feed_arg, "--bond-max", "100", "--scripts", &lib.dir, "--funder", &c, "--out-dir", &w, "--submit"].iter().map(|s| s.to_string()).collect();
    run_args(args, st.clone()).unwrap();
    let stmt = TransactionOutpoint { transaction_id: lie.id(), index: 0 };
    let subs = subs_of(&st);
    let mut ids = std::collections::HashSet::new();
    let disputes: Vec<u64> = subs.iter().filter(|(_, t)| spends(t, &stmt) && ids.insert(t.id())).map(|(d, _)| *d).collect();
    println!("IR3-1 turned: the 249 lie landed at 31,010; disputed at DAA {disputes:?} (the last time to dispute is 31,700)");
    assert_eq!(disputes.len(), 1, "the lie disputed once");
    assert!(disputes[0] <= 31_020, "in the round it landed: {disputes:?}");
    assert!(!std::path::Path::new(&format!("{w}/position.json")).is_file(), "the position read spent");
    assert!(files(&format!("{w}/spent"), ".json").iter().any(|f| f.ends_with("position.json")), "the position moved to spent/");
    drop(h);
}

/// IR3-2 (high), TURNED by the tool. Two lies of B land together on two positions of A and B (bond 8 KAS each). A's
/// delegate holds one coin of 1,000 KAS. The attack: each send of a round took a coin of its own, so the second lie
/// waited ("no coin of the funder is left this round"). Now each dispute of a round goes on the change of the one before
/// (and on the copy it wrote): both lies are disputed in the round, the second chained on the first. A funder that
/// holds less than a lie on every watched position would ask is told so.
#[test]
fn ir3_2_one_coin_disputes_every_lie_of_a_round_refused() {
    let mut m = made_n("ir3-2", 2);
    lie_in_folder(&mut m, 0, "close1.json", 31_010);
    lie_in_folder(&mut m, 1, "close2.json", 31_010);
    let coins = m.h.funding_at(1_000, 31_000);
    let out = folder_round(&m, "31020", &coins, "20");
    println!("IR3-2 turned, one round with one coin of 1,000 KAS:\n{out}");
    assert_eq!(out.matches("WRONG: a close alone (kind 4) by side B of DAA 31000").count(), 2, "both lies judged wrong: {out}");
    assert_eq!(out.matches("dispute: the point 2, a bond of 8 KAS").count(), 2, "both disputed in the round: {out}");
    assert!(!out.contains("no coin of the funder is left"), "{out}");
    let txs: Vec<Transaction> = files(&format!("{}/dry-run", m.w), "-tx.json").iter().filter(|f| read(f)["title"] == "statement dispute").map(|f| kpf_protocol::tx::tx_from_rpc_json(&read(f)["transaction"]).unwrap()).collect();
    assert_eq!(txs.len(), 2);
    let chained = |x: &Transaction, y: &Transaction| y.inputs.iter().filter(|i| i.previous_outpoint.transaction_id == x.id()).count();
    assert!(chained(&txs[0], &txs[1]) == 2 || chained(&txs[1], &txs[0]) == 2, "the second on the first's change and on the copy it wrote");
    assert!(!out.contains("the funder holds"), "a funder that holds every bond is not told: {out}");
    // A funder of 10 KAS: a lie on each of the two positions asks 16 KAS of bonds; said.
    let small = m.h.funding_at(10, 31_000);
    let out = folder_round(&m, "31020", &small, "20");
    assert!(out.contains("the funder holds 10 KAS, and a lie landing on each of the 2 watched position(s) at once asks 16.06 KAS of disputes' bonds and fees"), "{out}");
}

/// IR3-3 (medium), TURNED by the tool. B's close at 20 (the feed reads 10) lands at 31,010; A's delegate disputes its
/// price (round 1). The attack: the dispute lands after the last time to dispute (31,700: here 31,701) and B dismisses it;
/// the statement stands again, the same object a right answer writes, and the loop read it as a right answer and stopped
/// the position for good. Now what wrote the statement is read from its file (the copies its transaction spent: a
/// dismiss spends `KpfStmtDisputePoint`, an answer an answer's script): the dismissal is said, the bond lost, and the
/// position is not stopped.
#[test]
fn ir3_3_a_dismissed_dispute_does_not_stop_the_watch_refused() {
    let mut m = made_n("ir3-3", 1);
    let close = lie_in_folder(&mut m, 0, "close.json", 31_010);
    let coins = m.h.funding_at(1_000, 31_000);
    let out = folder_round(&m, "31020", &coins, "20");
    assert!(out.contains("dispute: the point 2, a bond of 8 KAS, by DAA 31700"), "{out}");
    let pointed = files(&format!("{}/dry-run", m.w), "-disputed-bilateral-statement.json");
    assert_eq!(pointed.len(), 1, "the dispute's object: {out}");
    // The dispute lands one DAA after the last time to dispute; B dismisses it.
    let late = m.h.p("late-dispute.json");
    landed_at(&pointed[0], 31_701, &late);
    let copy = m.h.obj(&m.lib, "script-KpfStmtDisputePoint", 30_050);
    let (dd, said) = m.h.build(&m.b, &["statement", "dismiss", "--statement", &late, "--script", &copy]);
    assert!(said.contains("dismissed: the dispute landed after the last time to dispute; the statement stands again"), "{said}");
    let again = m.h.obj(&dd, "bilateral-statement", 31_705);
    assert!(read(&again)["by"].as_array().is_some_and(|v| v.iter().any(|x| x == "KpfStmtDisputeDismiss")), "the file says what wrote it");
    std::fs::create_dir_all(format!("{}/spent", m.w)).unwrap();
    std::fs::rename(&close, format!("{}/spent/close.json", m.w)).unwrap();
    std::fs::copy(&again, format!("{}/again.json", m.w)).unwrap();
    let out = folder_round(&m, "31720", &coins, "20");
    println!("IR3-3 turned, the round after the dismissal:\n{out}");
    assert!(out.contains("landed after the last time to dispute and was dismissed: its bond is lost"), "the dismissal said: {out}");
    assert!(!out.contains("is disputed no more"), "the position not stopped: {out}");
    let state = read(&format!("{}/watch-state.json", m.w));
    // (Decision 246 of docs/DESIGN-STAKE-CAP.md: an answer right stops nothing either; a dismissal is not one.)
    assert!(state.get("stopped").is_none() && state["answeredRight"].as_array().map(Vec::len) == Some(0), "nothing stopped or marked in the loop's state: {state}");
}

/// IR3-4 (medium), TURNED by the tool. Two lies of B, landed at 31,010, are read at 31,620 (the last time to dispute is
/// 31,700). The node refuses each first dispute: its copy of `KpfStmtDisputePoint` is taken by a transaction it holds
/// waiting. The attack: the loop waited for that transaction three times, a minute at the most each, the round's every
/// other duty behind it. Now the loop never waits inside the round: the first dispute, no other copy at hand, is sent at
/// once as a replacement of the waiting transaction (the node's `submitTransactionReplacement`, at the estimate); the
/// second, refused on the copy that replacement wrote, goes on another copy at once; both in the same round, within
/// two seconds.
#[test]
fn ir3_4_a_busy_copy_is_met_at_once_refused() {
    let mut m = made_n("ir3-4", 2);
    let l1 = lie_in_folder(&mut m, 0, "close1.json", 31_010);
    let l2 = lie_in_folder(&mut m, 1, "close2.json", 31_010);
    let (op1, op2) = (ObjFile::load(&l1).unwrap().op, ObjFile::load(&l2).unwrap().op);
    let table = table_of(&m, 2);
    let busy = "ab".repeat(32);
    let no = format!("node rejected the request: output (x, 1) already spent by transaction {busy} in the mempool");
    let st = Rc::new(RefCell::new(Shared { daa: 31_610, end: 31_630, outputs: table, refuse: vec![no; 2].into(), busy: [busy.clone()].into(), ..Default::default() }));
    let began = Instant::now();
    run_args(delegate_args(&m, &[]), st.clone()).unwrap();
    let s = st.borrow();
    let repl: Vec<(usize, Transaction)> = s.sent.iter().enumerate().filter(|(_, v)| v["method"] == "submitTransactionReplacement").map(|(i, v)| (i, kpf_protocol::tx::tx_from_rpc_json(&v["params"]["transaction"]).unwrap())).collect();
    let waits = s.sent.iter().take(repl.last().map(|(i, _)| *i).unwrap_or(0)).filter(|v| v["method"] == "getMempoolEntry").count();
    println!("IR3-4 turned: {} replacement(s), {waits} look(s) at the busy transaction before them, {:.1} s for the run", repl.len(), began.elapsed().as_secs_f64());
    assert!(repl.iter().any(|(_, t)| spends(t, &op1)), "the first lie's dispute sent as a replacement");
    // (The second lie's dispute goes on the copy the replacement wrote, which the node also says is held: then on
    // another copy, the one of `--scripts`, which the node takes.)
    let second = s.sent.iter().filter(|v| v["method"] == "submitTransaction" || v["method"] == "submitTransactionReplacement").filter(|v| spends(&kpf_protocol::tx::tx_from_rpc_json(&v["params"]["transaction"]).unwrap(), &op2)).count();
    assert!(second >= 2, "the second lie's dispute sent again at once, on another copy or as a replacement: {second}");
    assert_eq!(waits, 0, "no wait for the busy transaction");
    // (The submissions of the round: the first lie's dispute refused, its replacement, the second's refused, its replacement.)
    assert!(s.submits.len() >= 4, "{:?}", s.submits);
    let held = s.submit_at[3].duration_since(s.submit_at[0]);
    assert!(held < Duration::from_secs(2) && s.submits[3] == s.submits[0], "the second lie's dispute in the same round, within two seconds: {held:?}");
}

/// IR3-5 (medium), TURNED by the tool. After a gap, a lie behind newer traffic of the library's copies. A's delegate
/// read the chain at 31,000 and stopped. B's lie lands at 31,010; then 60 transactions, each spending and writing again
/// a copy of `KpfBiDeposit`, one a chain block. The attack: the walk took the copies' traffic the newest first and read
/// every one of the 60 before the lie, two answers each, no bound while the spender was unread. Now the walk reads the
/// copies of a statement's or a dispute's script first (the window's deadline first), and owes the other traffic to a
/// round soon: the lie is read and disputed after two answers.
#[test]
fn ir3_5_a_lie_is_read_before_newer_copy_traffic_refused() {
    const N: usize = 60;
    let mut m = made_n("ir3-5", 1);
    let pos = m.positions[0].clone();
    let lie = tx_in(&lie_dir(&mut m, &pos));
    let base = table_of(&m, 1);
    let dep = ObjFile::load(&m.h.obj(&m.lib, "script-KpfBiDeposit", 30_050)).unwrap();
    let spk = kpf_protocol::tx::p2sh_spk(&dep.redeem);
    let mut prev = dep.op;
    let mut flood = vec![];
    for k in 0..N {
        let inputs = vec![TransactionInput::new_with_compute_budget(prev, push(&dep.redeem), 0, 0)];
        let outputs = vec![TransactionOutput { value: dep.amount + k as u64, script_public_key: spk.clone(), covenant: Some(CovenantBinding { authorizing_input: 0, covenant_id: dep.covenant_id }) }];
        let t = Transaction::new(kpf_protocol::tx::TX_VERSION, inputs, outputs, 0, SUBNETWORK_ID_NATIVE, 0, vec![]);
        prev = TransactionOutpoint { transaction_id: t.id(), index: 0 };
        flood.push(t);
    }
    let mut first = Mini::new("c0", 31_000, base.clone());
    first.spk = true;
    let st = Rc::new(RefCell::new(Shared { daa: 31_000, end: 31_003, mini: Some(first), ..Default::default() }));
    run_args(delegate_args(&m, &[]), st).unwrap();
    let mut mini = Mini::new("c0", 31_000, base);
    mini.spk = true;
    mini.chain.push(("k-lie".into(), 31_010, vec![lie.clone()]));
    for (k, t) in flood.iter().enumerate() {
        mini.chain.push((format!("f{k}"), 31_011 + k as u64, vec![t.clone()]));
    }
    let st = Rc::new(RefCell::new(Shared { daa: 31_200, end: 31_205, mini: Some(mini), ..Default::default() }));
    run_args(delegate_args(&m, &[]), st.clone()).unwrap();
    let stmt = TransactionOutpoint { transaction_id: lie.id(), index: 0 };
    let s = st.borrow();
    let dispute = s.sent.iter().position(|v| v["method"] == "submitTransaction" && spends(&kpf_protocol::tx::tx_from_rpc_json(&v["params"]["transaction"]).unwrap(), &stmt)).expect("the lie disputed");
    let blocks = s.sent[..dispute].iter().filter(|v| v["method"] == "getBlock").count();
    println!("IR3-5 turned: {N} copy spends after the lie; the first round asked {blocks} getBlock before its dispute");
    assert!(blocks <= 4, "the lie's copy walked first, the traffic owed: {blocks}");
}

/// IR3-6 (medium), TURNED by the tool (its engine half, `auditIR3_watch::ir3_6_...`, stays: anyone's merge doubles a
/// bond). A watch run with `--bond-max 4` over a position whose statement's bond is 8 KAS says so before any statement
/// lands; a price lie of bond 8 is not disputed and says why (a price point alone is bounded: an end or a row is
/// disputed whatever its bond, `bwatch::tests::ir3_6_bond_max_bounds_a_price_point_alone`).
#[test]
fn ir3_6_a_bond_above_bond_max_is_said_before_any_statement() {
    let mut m = made_n("ir3-6", 1);
    let coins = m.h.funding_at(1_000, 31_000);
    let out = folder_round(&m, "31000", &coins, "4");
    assert!(out.contains("position1.json: a statement on it may carry a bond of 8 KAS") && out.contains("above --bond-max 4 KAS"), "said when the position is learnt: {out}");
    lie_in_folder(&mut m, 0, "close.json", 31_010);
    let out = folder_round(&m, "31020", &coins, "4");
    assert!(out.contains("not disputed: a price point's bond of 8 KAS is above --bond-max 4 KAS"), "{out}");
}

/// IR4-6 (low), corrected in the tool. At a tolerance of 50 basis points the model allowed 12 in the stater's favour
/// where the testnet's committee signs at a spread of 10. B (short) closes at 9.989 KAS, 11 basis points in its favour
/// below the committee's 10: `statement dispute --price 10` judged at the most spread a citation may carry refuses it;
/// with the committee's price note at hand (price 10, spread 10) the dispute is built, as the citation answers WRONG.
#[test]
fn ir4_6_a_dispute_eleven_bp_in_the_staters_favour_is_built() {
    let mut m = made_n("ir4-6", 1);
    let pos = m.positions[0].clone();
    let state = m.h.obj(&m.lib, "script-KpfBiState", 30_050);
    let (dd, _) = m.h.build_at(&m.b, 31_000, &["position", "close", "--position", &pos, "--side", "b", "--t0", "31000", "--price", "9.989", "--force", "--script", &state]);
    let stated = m.h.obj(&dd, "bilateral-statement", 31_010);
    let copy = m.h.obj(&m.lib, "script-KpfStmtDisputePoint", 30_050);
    let fund = m.h.funding_at(1_000, 31_000);
    let (ok, out, err) = m.h.run(&["statement", "dispute", "--lib-unchecked", "--registry-unchecked", "--statement", &stated, "--price", "10", "--force", "--script", &copy, "--funder", &m.c, "--funding", &fund]);
    assert!(!ok && err.contains("within 12 basis points in its favour"), "at the most a citation carries: refused: {out}{err}");
    let note = m.h.p("note.json");
    let market_id = read(&m.market)["id"].as_str().unwrap().to_string();
    std::fs::write(&note, serde_json::to_string(&json!({"kind": "price note", "market": market_id, "t0": 31000, "price": 1_000_000_000u64, "spreadBps": 10, "least": 1_000_000_000u64, "most": 1_000_000_000u64})).unwrap()).unwrap();
    let (dd, out) = m.h.build(&m.c, &["statement", "dispute", "--lib-unchecked", "--registry-unchecked", "--statement", &stated, "--price-note", &note, "--script", &copy]);
    assert!(out.contains("the point 2 is disputed"), "at the committee's own spread: built: {out}");
    assert_eq!(files(&dd, "-disputed-bilateral-statement.json").len(), 1);
}

// ------------------------------------------------------------------------------------------------------ helpers

fn push(b: &[u8]) -> Vec<u8> {
    let n = b.len();
    let mut v = if n <= 0x4b { vec![n as u8] } else if n <= 0xff { vec![0x4c, n as u8] } else { vec![0x4d, (n & 0xff) as u8, (n >> 8) as u8] };
    v.extend_from_slice(b);
    v
}

/// What stands after `txs` (their covenant outputs, with their scripts), by address.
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
        let dir = std::env::temp_dir().join(format!("kpf-ir3-cli-{tag}-{}", std::process::id()));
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
        // (Of a source compiled into several scripts, a copy of each part there: `--script FILE,FILE`, docs/DESIGN-SPLIT.md.)
        if let Some(n) = kind.strip_prefix("script-").filter(|n| kpf_protocol::split::is_source(n)) {
            let there = |p: &str| std::fs::read_dir(dir).unwrap().any(|e| e.unwrap().path().to_string_lossy().ends_with(&format!("-script-{p}.json")));
            return kpf_protocol::split::PARTS.iter().filter(|p| p.source == n && there(p.name)).map(|p| self.obj(dir, &format!("script-{}", p.name), daa)).collect::<Vec<_>>().join(",");
        }
        self.objs(dir, kind, daa).first().unwrap_or_else(|| panic!("no {kind} in {dir}")).clone()
    }
}

const FEED: &str = "kpf feed definition v1\nquantity: example underlying\nunit: KAS per whole unit\nsources: median of three named public sources\ntime: the price at the DAA score t0, mapped to the accepting block's timestamp\nsessions: always open\n";
