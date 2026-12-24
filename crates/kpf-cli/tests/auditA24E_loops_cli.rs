//! Review A24E, the fixes of the statement path (docs/audit/REVIEW-A24E-statement-fixes.md), with the loops as they run,
//! on a test's node that runs no scripts. The world and the node are `posts_cli.rs`'s, copied; this node refuses what
//! spends what a waiting transaction spends, unless it is sent as its replacement, as rusty-kaspa does, and its fee
//! estimate is the test's.
//!
//! - `a24e_1_*`: the copy of an answer's script held by a waiting transaction: a dispute replaces it, an answer does not.
//! - `a24e_2_*`: an answer WRONG is priced to land before the lapse, not before the answer RIGHT it races, and is never
//!   sent again at more.
//! - `a24e_3_*`: a second dispute is priced to land before the apply, not before the freeze.
//! - `a24e_4_*`: on 183 bytes a price with no reading hides a lie at a later leg.

#![allow(dead_code)]

use std::collections::BTreeMap;
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, Mutex};

use kaspa_consensus_core::tx::Transaction;
use kaspa_consensus_core::Hash;
use kpf_protocol::cite;
use kpf_protocol::network::{spk_address, Network};
use kpf_protocol::post::{post_of, Post};
use serde_json::{json, Value};

const KAS: u64 = 100_000_000;

// ---------------------------------------------------------------- the node

/// The hash of the chain block `k` of the test's node.
fn hash_of(k: u64) -> String {
    format!("{:064x}", 0xb10c_0000u64 + k)
}

/// A node of a chain: its chain blocks (the first an empty root), each with its DAA score and the transactions it
/// accepted; the plain coins the test gives (`base`); what the commands sent, waiting until `mine`.
#[derive(Default)]
struct Fake {
    daa: u64,
    chain: Vec<(String, u64, Vec<Transaction>)>,
    waiting: Vec<Transaction>,
    base: Vec<Value>,
    submitted: Vec<Transaction>,
    k: usize,
    /// Methods whose next answer is a frame over the client's limit (16 MiB), once each: a reply too long, as a node of
    /// v2.1.0 sent three members of market m-o3b on 17 December 2026 (decision 137).
    oversize: Vec<String>,
    /// The estimate: the feerates of its three buckets (0.9 s, 4 s) and the seconds of the third.
    est: Option<(f64, f64, f64, f64)>,
}

impl Fake {
    fn new() -> Fake {
        Fake { chain: vec![(hash_of(0), 30_000, vec![])], ..Default::default() }
    }

    fn block(&mut self, daa: u64, txs: Vec<Transaction>) {
        self.k += 1;
        self.chain.push((hash_of(self.k as u64), daa, txs));
    }

    /// A chain block's lane tip, and the commitment its header carries: the native lane of its transactions, as a node's
    /// sequencing commitment folds them (`kpf_protocol::cite`), with a lane proof of no step (one lane in the tree).
    fn tip(i: usize) -> Hash {
        Hash::from_bytes(kpf_protocol::committee::blake2b(&[b"tip".as_slice(), &(i as u64).to_le_bytes()].concat()))
    }
    fn extra(i: usize, k: u8) -> Hash {
        Hash::from_bytes(kpf_protocol::committee::blake2b(&[b"extra".as_slice(), &(i as u64).to_le_bytes(), &[k]].concat()))
    }
    fn stamp(daa: u64) -> u64 {
        1_700_000_000_000u64 + daa * 100
    }
    fn commitment(&self, i: usize) -> Hash {
        let (_, daa, txs) = &self.chain[i];
        if txs.is_empty() || i == 0 {
            return Hash::from_bytes([0; 32]);
        }
        let lane: Vec<(Hash, u16, u32)> = txs.iter().enumerate().map(|(k, t)| (t.id(), t.version, k as u32)).collect();
        let (_, activity_path) = cite::merkle(&cite::activity_leaves(&lane), 0);
        let w = cite::Witness { block: Hash::from_bytes(kpf_protocol::error::hex32(&self.chain[i].0).unwrap()), merge_idx: lane[0].2, activity_path, lane_key: cite::native_lane_key(), parent_ref: Fake::tip(i - 1), context: cite::context(Fake::stamp(self.chain[i - 1].1), *daa, *daa), blue_score: *daa, lanes_path: vec![], inactivity_shortcut: Fake::extra(i, 3), payload_and_ctx: Fake::extra(i, 1), parent_commitment: Fake::extra(i, 2) };
        w.commitment(&lane[0].0, lane[0].1)
    }

    /// What waits goes into a block at `daa`.
    fn mine(&mut self, daa: u64) {
        let w = std::mem::take(&mut self.waiting);
        if !w.is_empty() {
            self.block(daa, w);
        }
    }

    fn entry(t: &Transaction, k: usize, daa: u64) -> (String, Value) {
        let o = &t.outputs[k];
        let at = spk_address(&o.script_public_key, Network::Testnet10).expect("an address");
        let mut u = json!({"amount": o.value, "blockDaaScore": daa, "scriptPublicKey": kpf_protocol::tx::spk_hex(&o.script_public_key)});
        if let Some(c) = o.covenant {
            u["covenantId"] = json!(c.covenant_id.to_string());
        }
        (at.clone(), json!({"address": at, "outpoint": {"transactionId": t.id().to_string(), "index": k}, "utxoEntry": u}))
    }

    /// What stands: the coins given less what the chain spent, with what it made.
    fn outputs(&self) -> BTreeMap<(String, u32), (String, Value)> {
        let mut set: BTreeMap<(String, u32), (String, Value)> = BTreeMap::new();
        for e in &self.base {
            set.insert((e["outpoint"]["transactionId"].as_str().unwrap().to_string(), e["outpoint"]["index"].as_u64().unwrap() as u32), (e["address"].as_str().unwrap().to_string(), e.clone()));
        }
        for (_, daa, txs) in &self.chain {
            for t in txs {
                for i in &t.inputs {
                    set.remove(&(i.previous_outpoint.transaction_id.to_string(), i.previous_outpoint.index));
                }
                for k in 0..t.outputs.len() {
                    let (at, e) = Fake::entry(t, k, *daa);
                    set.insert((t.id().to_string(), k as u32), (at, e));
                }
            }
        }
        set
    }

    /// The address of the output an input spends, among what stands and what waits.
    fn spent_address(&self, op: &kaspa_consensus_core::tx::TransactionOutpoint, outs: &BTreeMap<(String, u32), (String, Value)>) -> Option<String> {
        if let Some((a, _)) = outs.get(&(op.transaction_id.to_string(), op.index)) {
            return Some(a.clone());
        }
        let all = self.chain.iter().flat_map(|(_, _, t)| t.iter()).chain(self.waiting.iter());
        for t in all {
            if t.id() == op.transaction_id {
                return t.outputs.get(op.index as usize).and_then(|o| spk_address(&o.script_public_key, Network::Testnet10));
            }
        }
        None
    }

    fn body(t: &Transaction) -> Value {
        let mut v = kpf_protocol::tx::rpc_json(t);
        v["verboseData"] = json!({ "transactionId": t.id().to_string() });
        v
    }

    fn answer(&mut self, method: &str, p: &Value) -> Result<Value, String> {
        match method {
            "getBlockDagInfo" => Ok(json!({"network": "testnet-10", "virtualDaaScore": self.daa, "sink": self.chain.last().unwrap().0})),
            "getSinkBlueScore" => Ok(json!({"blueScore": self.daa})),
            "subscribe" | "unsubscribe" => Ok(json!({"id": 1})),
            // (`est`.)
            "getFeeEstimate" => {
let (fast, mid, slow, wait) = self.est.unwrap_or((100.0, 100.0, 100.0, 9.0));
                Ok(json!({"estimate": {"priorityBucket": {"feerate": fast, "estimatedSeconds": 0.9}, "normalBuckets": [{"feerate": mid, "estimatedSeconds": 4.0}], "lowBuckets": [{"feerate": slow, "estimatedSeconds": wait}]}}))
            }
            "getUtxosByAddresses" => {
                let want: Vec<&str> = p["addresses"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
                Ok(json!({"entries": self.outputs().into_values().filter(|(a, _)| want.contains(&a.as_str())).map(|(_, e)| e).collect::<Vec<_>>()}))
            }
            "getMempoolEntriesByAddresses" => {
                let outs = self.outputs();
                let mut entries = vec![];
                for a in p["addresses"].as_array().unwrap().iter().filter_map(Value::as_str) {
                    let sending: Vec<Value> = self.waiting.iter().filter(|t| t.inputs.iter().any(|i| self.spent_address(&i.previous_outpoint, &outs).as_deref() == Some(a))).map(|t| json!({"fee": 0, "transaction": Fake::body(t), "isOrphan": false})).collect();
                    let receiving: Vec<Value> = self.waiting.iter().filter(|t| t.outputs.iter().any(|o| spk_address(&o.script_public_key, Network::Testnet10).as_deref() == Some(a))).map(|t| json!({"fee": 0, "transaction": Fake::body(t), "isOrphan": false})).collect();
                    if !sending.is_empty() || !receiving.is_empty() {
                        entries.push(json!({"address": a, "sending": sending, "receiving": receiving}));
                    }
                }
                Ok(json!({"entries": entries}))
            }
            "getMempoolEntry" => {
                let id = p["transactionId"].as_str().unwrap_or("");
                match self.waiting.iter().find(|t| t.id().to_string() == id) {
                    Some(t) => Ok(json!({"entry": {"fee": 0, "transaction": Fake::body(t), "isOrphan": false}})),
                    None => Err("transaction not found in the mempool".into()),
                }
            }
            "getUtxosByCovenantIds" => Ok(kpf_cli::node::fake::under(&self.outputs().into_values().map(|(_, e)| e).collect::<Vec<_>>(), p)),
            "getTransactionsByAcceptingBlock" => {
                let txs: Vec<(u64, &Transaction)> = self.chain.iter().flat_map(|(_, d, b)| b.iter().map(move |t| (*d, t))).collect();
                kpf_cli::node::fake::accepted(&txs, &self.base, p)
            }
            "getVirtualChainFromBlock" => {
                let start = p["startHash"].as_str().unwrap_or("");
                let i = self.chain.iter().position(|(h, _, _)| h == start).ok_or_else(|| format!("node rejected the request: cannot find header {start}"))?;
                let added = &self.chain[i + 1..];
                Ok(json!({
                    "removedChainBlockHashes": [],
                    "addedChainBlockHashes": added.iter().map(|(h, _, _)| h.clone()).collect::<Vec<_>>(),
                    "acceptedTransactionIds": added.iter().map(|(h, _, t)| json!({"acceptingBlockHash": h, "acceptedTransactionIds": t.iter().map(|x| x.id().to_string()).collect::<Vec<_>>()})).collect::<Vec<_>>(),
                }))
            }
            "getBlock" => {
                let h = p["hash"].as_str().unwrap_or("");
                if let Some(c) = h.strip_prefix("m-") {
                    let (_, _, txs) = self.chain.iter().find(|(x, _, _)| x == c).ok_or("block not found")?;
                    return Ok(json!({"block": {"transactions": txs.iter().map(Fake::body).collect::<Vec<_>>()}}));
                }
                let i = self.chain.iter().position(|(x, _, _)| x == h).ok_or_else(|| format!("block {h} not found"))?;
                let (_, daa, _) = &self.chain[i];
                let mut vd = json!({"mergeSetBluesHashes": [format!("m-{h}")], "mergeSetRedsHashes": []});
                // (The root's selected parent is itself: a walk back stops there.)
                vd["selectedParentHash"] = json!(self.chain[i.saturating_sub(1)].0);
                Ok(json!({"block": {"header": {"daaScore": daa, "blueScore": daa, "timestamp": Fake::stamp(*daa), "acceptedIdMerkleRoot": self.commitment(i).to_string()}, "verboseData": vd}}))
            }
            "getSeqCommitLaneProof" => {
                let h = p["blockHash"].as_str().unwrap_or("");
                let i = self.chain.iter().position(|(x, _, _)| x == h).ok_or_else(|| format!("block {h} not found"))?;
                // (A proof of no step: the lane alone in the tree, collapsed at depth 0.)
                let smt: Vec<u8> = [vec![0u8; 32], vec![1, 0]].concat();
                Ok(json!({"lane": {"tip": Fake::tip(i).to_string(), "blueScore": self.chain[i].1}, "smtProof": smt, "payloadAndCtxDigest": Fake::extra(i, 1).to_string(), "parentSeqCommit": Fake::extra(i, 2).to_string(), "inactivityShortcut": Fake::extra(i, 3).to_string()}))
            }
            "submitTransaction" | "submitTransactionReplacement" => {
                let t = kpf_protocol::tx::tx_from_rpc_json(&p["transaction"]).map_err(|e| e.to_string())?;
                let id = t.id().to_string();
                let by: Vec<_> = self.waiting.iter().filter(|x| x.id() != t.id() && x.inputs.iter().any(|i| t.inputs.iter().any(|j| j.previous_outpoint == i.previous_outpoint))).map(|x| x.id()).collect();
                if let (Some(b), "submitTransaction") = (by.first(), method) {
                    return Err(format!("node rejected the request: Rejected transaction {id}: output of it already spent by transaction {b} in the memory pool"));
                }
                self.waiting.retain(|x| !by.contains(&x.id()));
                if !self.waiting.iter().any(|w| w.id() == t.id()) && !self.chain.iter().any(|(_, _, b)| b.iter().any(|x| x.id() == t.id())) {
                    self.waiting.push(t.clone());
                    self.submitted.push(t);
                }
                Ok(json!({"transactionId": id}))
            }
            m => Err(format!("the test's node answers no {m}")),
        }
    }
}

/// The node of this test, at `localhost`, on a port of its own.
fn serve(st: Arc<Mutex<Fake>>) -> String {
    let l = TcpListener::bind("localhost:0").expect("a port");
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let Ok(s) = s else { continue };
            let st = st.clone();
            std::thread::spawn(move || {
                let Ok(mut ws) = tungstenite::accept(s) else { return };
                loop {
                    match ws.read() {
                        Ok(tungstenite::Message::Text(t)) => {
                            let v: Value = serde_json::from_str(&t).unwrap();
                            let method = v["method"].as_str().unwrap_or("").to_string();
                            let (r, big) = {
                                let mut f = st.lock().unwrap();
                                let big = f.oversize.iter().position(|m| *m == method).map(|k| f.oversize.remove(k)).is_some();
                                (f.answer(&method, &v["params"]), big)
                            };
                            if big {
                                let pad = "x".repeat(17 << 20);
                                let _ = ws.send(tungstenite::Message::Text(json!({"id": v["id"], "method": method, "params": {"pad": pad}}).to_string()));
                                return;
                            }
                            let f = match r {
                                Ok(p) => json!({"id": v["id"], "method": v["method"], "params": p}),
                                Err(x) => json!({"id": v["id"], "error": {"message": x}}),
                            };
                            if ws.send(tungstenite::Message::Text(f.to_string())).is_err() {
                                return;
                            }
                        }
                        Ok(tungstenite::Message::Close(_)) | Err(_) => return,
                        _ => {}
                    }
                }
            });
        }
    });
    format!("ws://localhost:{port}")
}

// ---------------------------------------------------------------- the world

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
        let dir = std::env::temp_dir().join(format!("kpf-posts-{tag}-{}", std::process::id()));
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
    fn lib(&mut self, funder: &str, anchors: usize) -> Lib {
        let n = anchors.to_string();
        let (dir, out) = self.build(funder, &["library", "create", "--form", "bilateral", "--anchors", &n]);
        let txs: Vec<String> = out.lines().filter_map(|l| l.strip_prefix("written: ")).filter(|f| f.ends_with("-tx.json")).map(String::from).collect();
        let anchors_files = self.objs(&dir, "bilateral-anchor", 30_050);
        Lib { dir, genesis: txs[0].clone(), registry: txs[1].clone(), anchors: anchors_files }
    }
    fn funding_at(&mut self, kas: u64, daa: u64) -> String {
        self.n += 1;
        let txid = format!("{:064x}", 0xe19_0000u64 + self.n as u64);
        let path = self.p(&format!("funding-{}.json", self.n));
        std::fs::write(&path, serde_json::to_string(&json!([{ "txid": txid, "index": 0, "amount": kas * KAS, "daa": daa }])).unwrap()).unwrap();
        path
    }
    /// A dry run of a command paid by `funder`: its folder, its output, and its transaction (the one the folder holds
    /// first).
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

fn tx_file(f: &str) -> Transaction {
    kpf_protocol::tx::tx_from_rpc_json(&read(f)["transaction"]).unwrap()
}

/// The transaction a dry run's folder holds (its one `-tx.json`).
fn tx_in(dir: &str) -> Transaction {
    let mut fs: Vec<PathBuf> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).filter(|p| p.to_string_lossy().ends_with("-tx.json")).collect();
    fs.sort();
    assert_eq!(fs.len(), 1, "one transaction in {dir}");
    tx_file(&fs[0].display().to_string())
}

fn files(dir: &str, end: &str) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir).map(|rd| rd.map(|e| e.unwrap().path().display().to_string()).filter(|p| p.ends_with(end)).collect()).unwrap_or_default();
    v.sort();
    v
}

const FEED: &str = "kpf feed definition v1\nquantity: example underlying\nunit: KAS per whole unit\nsources: median of three named public sources\ntime: the price at the DAA score t0, mapped to the accepting block's timestamp\nsessions: always open\n";

/// The world: a committee of three members rolled into [33,000, 36,000), its market, a library, A's reserve behind a
/// long leg of 10 units at 10 KAS against B in the position, and B's close at `price` KAS of the time `t0` (landed
/// `t0 + 10`); every transaction of it in the node's chain, and two coins of 20 KAS at each member's key.
struct W {
    h: H,
    node: Arc<Mutex<Fake>>,
    url: String,
    funder: String,
    a: String,
    b: String,
    stranger: String,
    members: Vec<String>,
    outsider: String,
    committee: String,
    table: String,
    market: String,
    lib: Lib,
    stmt: String,
    /// The statement's own transaction (it carries the position's legs in its payload).
    stmt_tx: Transaction,
    t0: u64,
    coins: String,
}

fn world(tag: &str, price: &str, t0: u64) -> W {
    let mut h = H::new(tag);
    let (funder, a, b, stranger) = (h.key("funder"), h.key("a"), h.key("b"), h.key("stranger"));
    let members: Vec<String> = (0..3).map(|i| h.key(&format!("member{i}"))).collect();
    let outsider = h.key("outsider");
    let mut fake = Fake::new();
    let committee_file = h.p("committee.json");
    let (d, _) = h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &committee_file]);
    fake.block(30_000, vec![tx_in(&d)]);
    let mut committee = h.obj(&d, "committee", 30_000);
    for (i, kas) in [(0usize, "30"), (1, "22"), (2, "15")] {
        let (d, _) = h.build(&funder, &["member", "join", "--committee", &committee, "--genesis", &committee_file, "--member", &i.to_string(), "--amount", kas, "--owner", &members[i]]);
        fake.block(30_010 + i as u64, vec![tx_in(&d)]);
        committee = h.obj(&d, "committee", 30_010 + i as u64);
    }
    let (d, _) = h.build(&funder, &["committee", "roll", "--committee", &committee, "--daa", "33000"]);
    fake.block(33_000, vec![tx_in(&d)]);
    let table = h.obj(&d, "epoch table", 33_000);
    let committee = h.obj(&d, "committee", 33_000);
    let feed_def = h.p("feed.txt");
    std::fs::write(&feed_def, FEED).unwrap();
    let market = h.p("market.json");
    h.ok(&["market", "create", "--committee", &committee_file, "--feed", &feed_def, "--out", &market]);
    let lib = h.lib(&funder, 4);
    fake.block(30_050, vec![tx_file(&lib.genesis), tx_file(&lib.registry)]);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (d, _) = h.build(&a, &["reserve", "open", "--form", "bilateral", "--market", &market, "--held", "300", "--lib", &lib.genesis, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &s(&h, "KpfResOpenBilateral")]);
    fake.block(33_100, vec![tx_in(&d)]);
    let ra = h.obj(&d, "either-reserve", 33_100);
    let (d, _) = h.build(&a, &["order", "place", "--lib-unchecked", "--reserve", &ra, "--direction", "long", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlace")]);
    let mut txs = vec![tx_in(&d)];
    let long = h.obj(&d, "either-order", 33_200);
    let (d, _) = h.build(&b, &["order", "place", "--takes-behind", "--margin", "20", "--direction", "short", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[2], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &s(&h, "KpfOrderPlace")]);
    txs.push(tx_in(&d));
    fake.block(33_200, txs);
    let short = h.obj(&d, "either-order", 33_200);
    let takes = h.objs(&lib.dir, "script-KpfResTakeLeg", 30_050);
    let (d, _) = h.build(&funder, &["order", "match", "--long", &long, "--short", &short, "--reserve", &ra, "--take", &takes[0], "--script", &s(&h, "KpfOrderMatchBehind")]);
    fake.block(33_300, vec![tx_in(&d)]);
    let pos = h.obj(&d, "either-position", 33_300);
    let t = t0.to_string();
    let (d, _) = h.build(&b, &["position", "close", "--position", &pos, "--side", "b", "--price", price, "--t0", &t, "--script", &s(&h, "KpfBiStateBehind")]);
    let stmt_tx = tx_in(&d);
    fake.block(t0 + 10, vec![stmt_tx.clone()]);
    let stmt = h.obj(&d, "either-statement", t0 + 10);
    for (i, m) in members.iter().chain(std::iter::once(&outsider)).enumerate() {
        let key = kpf_cli::keys::party(m, Network::Testnet10).unwrap();
        let spk = kpf_protocol::tx::p2pk_spk(&key);
        let at = spk_address(&spk, Network::Testnet10).unwrap();
        for k in 0..2u32 {
            fake.base.push(json!({"address": at, "outpoint": {"transactionId": format!("{:064x}", 0x7000 + 10 * i as u64), "index": k}, "utxoEntry": {"amount": 20 * KAS, "blockDaaScore": 30_000, "scriptPublicKey": kpf_protocol::tx::spk_hex(&spk)}}));
        }
    }
    fake.daa = t0 + 20;
    let node = Arc::new(Mutex::new(fake));
    let url = serve(node.clone());
    let coins = h.funding_at(1_000, 30_000);
    W { h, node, url, funder, a, b, stranger, members, outsider, committee, table, market, lib, stmt, stmt_tx, t0, coins }
}

impl W {
    fn at(&self, daa: u64) {
        self.node.lock().unwrap().daa = daa;
    }
    fn mine(&self, daa: u64) {
        self.node.lock().unwrap().mine(daa);
    }
    fn block(&self, daa: u64, txs: Vec<Transaction>) {
        self.node.lock().unwrap().block(daa, txs);
    }
    fn submitted(&self) -> Vec<Transaction> {
        self.node.lock().unwrap().submitted.clone()
    }
    fn script(&self, name: &str) -> String {
        self.h.obj(&self.lib.dir, &format!("script-{name}"), 30_050)
    }
    fn dir_of(&self, key: &str) -> String {
        let d = format!("{key}.dir");
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    /// `member run --once` of `key` at `daa` (offline): it signs the grid time of `daa` at 10 KAS and keeps it.
    fn sign(&self, key: &str, daa: u64) {
        let d = daa.to_string();
        let out = self.h.ok(&["member", "run", "--once", "--daa", &d, "--price", "10", "--market", &self.market, "--key", key, "--dir", &self.dir_of(key)]);
        assert!(out.contains("signed: 10 KAS at DAA"), "{out}");
    }
    /// `member run --answer --once` of `key` at `daa`, at the node, sent.
    fn answer(&self, key: &str, daa: u64, more: &[&str]) -> String {
        self.at(daa);
        let d = daa.to_string();
        let o = format!("{key}.out");
        let dir = self.dir_of(key);
        let mut v = vec!["member", "run", "--answer", "--once", "--daa", &d, "--node", &self.url, "--lib", &self.lib.genesis, "--epoch-table", &self.table, "--price", "10", "--market", &self.market, "--key", key, "--dir", &dir, "--submit", "--out-dir", &o];
        v.extend(more);
        self.h.ok(&v)
    }
    /// A loop of `who` over `folder` at `daa`, at the node.
    fn round(&self, who: &str, folder: &str, daa: u64, more: &[&str]) -> String {
        self.at(daa);
        let feed = self.h.p("feed.log");
        std::fs::write(&feed, format!("{}\n", json!({"tick": self.t0, "t": 1_700_000_000_000u64, "p": 10}))).unwrap();
        let feed_arg = format!("{}={feed}", self.market);
        let mut v = vec!["executor", "run", "--dir", folder, "--watch-for", who, "--bond-max", "100", "--scripts", &self.lib.dir, "--node", &self.url, "--rounds", "1", "--funder", &self.funder, "--funding", &self.coins, "--out-dir", folder, "--feed-log", &feed_arg, "--epoch-table", &self.table];
        v.extend(more);
        self.h.ok(&v)
    }
    /// A folder holding the file `f` landed at `daa` alone.
    fn folder(&self, name: &str, f: &str, daa: u64) -> String {
        let w = self.h.p(name);
        std::fs::create_dir_all(&w).unwrap();
        let mut v = read(f);
        v["daa"] = json!(daa);
        std::fs::write(format!("{w}/{}", PathBuf::from(f).file_name().unwrap().to_string_lossy()), serde_json::to_string_pretty(&v).unwrap()).unwrap();
        w
    }
    /// The dispute of the price of B's close (point 2) by `who` at the command line, in the chain at `t0 + 30`: its
    /// transaction and the file of the disputed point.
    fn disputed(&mut self, who: &str) -> (Transaction, String) {
        self.disputed_at(who, "2")
    }
    /// The same of the point `point`.
    fn disputed_at(&mut self, who: &str, point: &str) -> (Transaction, String) {
        let copy = self.script("KpfStmtDisputePoint");
        let stmt = self.stmt.clone();
        let (d, _) = self.h.build(who, &["statement", "dispute", "--lib-unchecked", "--registry-unchecked", "--statement", &stmt, "--point", point, "--script", &copy]);
        let t = tx_in(&d);
        self.block(self.t0 + 30, vec![t.clone()]);
        (t, self.h.obj(&d, "either-pointed", self.t0 + 30))
    }
    /// `disputed`, its payload replaced by `payload` (what another tool or a griefer writes; the test's node does not run
    /// the disputer's signature, which a real dispute signs with its own payload), the file of the disputed point named by
    /// the transaction it is then.
    fn disputed_with(&mut self, who: &str, payload: Vec<u8>) -> (Transaction, String) {
        let copy = self.script("KpfStmtDisputePoint");
        let stmt = self.stmt.clone();
        let (d, _) = self.h.build(who, &["statement", "dispute", "--lib-unchecked", "--registry-unchecked", "--statement", &stmt, "--point", "2", "--script", &copy]);
        let mut t = tx_in(&d);
        t.payload = payload;
        t.finalize();
        self.block(self.t0 + 30, vec![t.clone()]);
        let f = self.h.obj(&d, "either-pointed", self.t0 + 30);
        let mut v = read(&f);
        // (The file's outpoint is the transaction's as it landed, its payload changed: `txid`, the key a file's outpoint
        // is read by. Live run 45: a loop's first reading puts an object the node does not list in `gone/`.)
        v["outpoint"]["txid"] = json!(t.id().to_string());
        std::fs::write(&f, serde_json::to_string_pretty(&v).unwrap()).unwrap();
        (t, f)
    }
    fn committee_id(&self) -> [u8; 32] {
        kpf_protocol::error::hex32(read(&self.market)["committeeId"].as_str().unwrap()).unwrap()
    }
    fn market_id(&self) -> [u8; 32] {
        kpf_protocol::error::hex32(read(&self.market)["id"].as_str().unwrap()).unwrap()
    }
    /// The four copies of the epoch table the roll wrote, as live outputs.
    fn table_copies(&self) -> Vec<kpf_protocol::oracle_build::OLive<kpf_protocol::committee::EpochTable>> {
        let dir = std::path::Path::new(&self.table).parent().unwrap().display().to_string();
        files(&dir, "-epoch-table.json")
            .iter()
            .map(|f| {
                let o = kpf_cli::files::ObjFile::load(f).unwrap();
                let kpf_protocol::committee_build::CObj::EpochTable(s) = kpf_protocol::committee_build::CObj::decode(&o.redeem).unwrap() else { panic!("an epoch table") };
                kpf_protocol::oracle_build::OLive { s, value: o.amount, id: Some(o.covenant_id), op: o.op, daa: o.daa.unwrap_or(33_000) }
            })
            .collect()
    }
    /// A note of the committee's price of the market at 33,500 written by the outsider (another writer than any loop of
    /// the test) against the table output `from`, from the members' signed prices `prices` (member, price in sompi),
    /// paid by the outsider's coin `coin` (0 or 1): the note's transaction, and the table output it writes again.
    fn note(&self, from: &kpf_protocol::oracle_build::OLive<kpf_protocol::committee::EpochTable>, prices: &[(usize, i64)], coin: u32) -> (Transaction, kpf_protocol::oracle_build::OLive<kpf_protocol::committee::EpochTable>) {
        let (cid, market) = (self.committee_id(), self.market_id());
        let signed: Vec<kpf_protocol::committee::SignedPrice> = prices
            .iter()
            .map(|(i, price)| {
                let k = kpf_cli::keys::load(std::path::Path::new(&self.members[*i])).unwrap();
                let kp = secp256k1::Keypair::from_seckey_slice(&secp256k1::Secp256k1::new(), &k.secret).unwrap();
                kpf_protocol::committee::sign_price(&kp, &cid, &market, 33_500, *price)
            })
            .collect();
        let att = kpf_protocol::committee::Attestation::collect(&from.s, &cid, &market, 33_500, &signed).expect("a quorum within the spread");
        let o = kpf_cli::files::ObjFile::load(&self.script("KpfPriceWrite")).unwrap();
        let script: kpf_protocol::thin_build::LibScript = kpf_protocol::oracle_build::OLive { s: "KpfPriceWrite", value: o.amount, id: Some(o.covenant_id), op: o.op, daa: 30_050 };
        let k = kpf_cli::keys::load(std::path::Path::new(&self.outsider)).unwrap();
        let kp = secp256k1::Keypair::from_seckey_slice(&secp256k1::Secp256k1::new(), &k.secret).unwrap();
        let key = kp.x_only_public_key().0.serialize();
        // (The outsider's two coins of 20 KAS, the last two of the world's: `world` gave the fourth key 0x701e.)
        let funds = kpf_protocol::tx::KeyUtxo { outpoint: kaspa_consensus_core::tx::TransactionOutpoint { transaction_id: kaspa_consensus_core::tx::TransactionId::from_bytes(kpf_protocol::error::hex32(&format!("{:064x}", 0x7000 + 30)).unwrap()), index: coin }, amount: 20 * KAS, daa: 30_000, key };
        let (b, _) = kpf_protocol::thin_build::price_write(&o.covenant_id.as_bytes(), &script, (from, &att), key, kpf_protocol::thin_build::Payer { funds: std::slice::from_ref(&funds), change_to: key, rate: kpf_protocol::tx::MIN_FEE_RATE }).expect("a note");
        let mut ks = kpf_protocol::tx::KeySet::new();
        ks.add_keypair(kp);
        let tx = b.sign(&ks).unwrap().tx;
        let again = kpf_protocol::oracle_build::OLive { s: from.s, value: tx.outputs[2].value, id: from.id, op: kaspa_consensus_core::tx::TransactionOutpoint { transaction_id: tx.id(), index: 2 }, daa: 33_550 };
        (tx, again)
    }
}

/// The posts among the transactions the node was sent.
fn posts(v: &[Transaction]) -> Vec<Post> {
    v.iter().filter_map(post_of).collect()
}

// ---------------------------------------------------------------- the tests


// ---------------------------------------------------------------- the tests

use kpf_protocol::bilateral::BilateralObj;
use kpf_protocol::either::EitherObj;
use kpf_protocol::thin::{Out, Outs, Statement};

impl W {
    /// The object of the file `base` made another by `f`, written by a transaction of the test (that of `base`'s
    /// statement, its output paying to the new state) in a block at `daa`, holding `value`: its file.
    fn made(&self, base: &str, name: &str, value: Option<u64>, daa: u64, f: &dyn Fn(BilateralObj) -> BilateralObj) -> String {
        let mut v = read(base);
        let hex = |x: &str| (0..x.len() / 2).map(|i| u8::from_str_radix(&x[2 * i..2 * i + 2], 16).unwrap()).collect::<Vec<u8>>();
        let lib: [u8; 32] = hex(v["library"].as_str().unwrap()).try_into().unwrap();
        let o = f(BilateralObj::decode(&hex(v["bilateral"].as_str().unwrap())).unwrap());
        let mut t = self.stmt_tx.clone();
        let at = t.outputs.iter().position(|x| x.covenant.is_some()).unwrap();
        t.outputs[at].script_public_key = kpf_protocol::thin_build::hash_spk(&lib, &o.hash());
        let value = value.unwrap_or(v["amount"].as_u64().unwrap());
        t.outputs[at].value = value;
        t.finalize();
        let to = |b: Vec<u8>| b.iter().map(|x| format!("{x:02x}")).collect::<String>();
        let redeem = kpf_protocol::thin_artifacts::kit().object(&lib, &o.hash());
        v["outpoint"]["txid"] = json!(t.id().to_string());
        v["outpoint"]["index"] = json!(at);
        v["amount"] = json!(value);
        v["covenantId"] = json!(t.outputs[at].covenant.unwrap().covenant_id.to_string());
        v["redeem"] = json!(to(redeem));
        v["address"] = json!(spk_address(&t.outputs[at].script_public_key, Network::Testnet10).unwrap());
        v["bilateral"] = json!(to(o.encode()));
        v["kind"] = json!(o.kind());
        v["daa"] = json!(daa);
        // (Nothing of the chain before it is asked.)
        v["spends"] = json!([]);
        self.block(daa, vec![t]);
        let p = self.h.p(&format!("{name}-{}.json", o.kind().replace(' ', "-")));
        std::fs::write(&p, serde_json::to_string_pretty(&v).unwrap()).unwrap();
        p
    }
    /// B's close at 10, the true price, whose note asks A's reserve for 19 KAS nobody lost: false at its end alone.
    fn false_end(&self) -> String {
        self.made(&self.stmt, "lie", None, self.t0 + 10, &|o| {
            let BilateralObj::Either(EitherObj::Statement { on, st, said, mut note }) = o else { panic!("a statement") };
            note.asked = 19 * KAS as i64;
            let was = st.outs.bytes();
            let mut outs: Vec<Out> = was.chunks(41).map(|e| Out { key: e[0] == 1, to: e[1..33].try_into().unwrap(), value: i64::from_le_bytes(e[33..41].try_into().unwrap()) }).collect();
            outs[0].to = note.hash();
            let st = Statement { outs: Outs::of(&outs).unwrap(), ..st };
            assert!(!on.end_right(st.kind, &kpf_protocol::thin::PosWithdraw::read(&said).unwrap(), &st.stater_key, &st.outs, st.held), "the end is false");
            BilateralObj::Either(EitherObj::Statement { on, st, said, note })
        })
    }
    /// `lie` with its price (point 2) disputed by B's own key at `t0 + 30`.
    fn shielded(&self, lie: &str) -> String {
        let dkey = kpf_cli::keys::party(&self.b, Network::Testnet10).unwrap();
        self.made(lie, "shield", Some(read(lie)["amount"].as_u64().unwrap() + KAS), self.t0 + 30, &|o| {
            let BilateralObj::Either(EitherObj::Statement { on, st, said, note }) = o else { panic!("a statement") };
            let q = kpf_protocol::thin::Pointed { st, disputer: dkey, point: 2 };
            BilateralObj::Either(EitherObj::Pointed { on, q, said, note })
        })
    }
    /// The same answered RIGHT at `daa`: the statement stands again.
    fn answered_right(&self, pointed: &str, daa: u64) -> String {
        self.made(pointed, "again", None, daa, &|o| {
            let BilateralObj::Either(EitherObj::Pointed { on, q, said, note }) = o else { panic!("a point") };
            BilateralObj::Either(EitherObj::Statement { on, st: q.stood(), said, note })
        })
    }
    fn est(&self, e: (f64, f64, f64, f64)) {
        self.node.lock().unwrap().est = Some(e);
    }
}

/// B shields the price of a close whose end is false, and holds the one copy of the end's answer by a waiting `library
/// copy` at the relay floor. A's loop, every round of the 1,200 DAA, has its answer WRONG refused and sends no
/// replacement; B's price is answered RIGHT, and the statement is disputed no more: only a freeze is left.
#[test]
fn a24e_1_a_held_copy_of_the_answer_makes_the_lie_final() {
    let w = world("held", "10", 33_500);
    let q = w.shielded(&w.false_end());
    let name = "KpfBiAnswerCloseBehind";
    let o = w.h.p("hold");
    w.h.ok(&["library", "copy", "--lib", &w.lib.genesis, "--copy", name, "--scripts", &w.lib.dir, "--funder", &w.b, "--funding", &w.coins, "--out-dir", &o]);
    let hold = tx_in(&format!("{o}/dry-run"));
    // (The control: with nobody holding it, the loop answers at once.)
    let free = w.folder("a-free", &q, 33_530);
    let out = w.round(&w.a, &free, 33_540, &[]);
    assert!(out.contains("a SHIELD: the point 2 of a wrong statement") && out.contains("the wrong point 0 of the statement is WRONG") && !out.contains("was not countered"), "{out}");
    w.node.lock().unwrap().waiting.push(hold.clone());
    let wa = w.folder("a-loop", &q, 33_530);
    for daa in [33_540, 33_840, 34_140, 34_440, 34_700] {
        let out = w.round(&w.a, &wa, daa, &["--submit"]);
        assert!(out.contains("the shield of") && out.contains("was not countered"), "DAA {daa}: {out}");
        println!("DAA {daa}: {}", out.lines().find(|l| l.contains("was not countered")).unwrap());
        assert!(w.submitted().is_empty(), "DAA {daa}: nothing got in");
        assert!(w.node.lock().unwrap().waiting.iter().any(|t| t.id() == hold.id()), "DAA {daa}: the hold was not replaced");
    }
    let again = w.answered_right(&q, 34_735);
    let wa = w.folder("a-again", &again, 34_735);
    let out = w.round(&w.a, &wa, 34_745, &["--submit"]);
    println!("{}", out.lines().filter(|l| l.contains("WRONG") || l.contains("disputed")).collect::<Vec<_>>().join("\n"));
    assert!(out.contains("it stands again, and each price is disputed once") && !out.contains("== statement dispute"), "{out}");
}

/// The dispute of the same lie, all four copies of its own script held the same way, goes out as the hold's replacement.
#[test]
fn a24e_1_held_copies_of_the_dispute_are_replaced() {
    let w = world("heldopen", "10", 33_500);
    let lie = w.false_end();
    let o = w.h.p("hold");
    w.h.ok(&["library", "copy", "--lib", &w.lib.genesis, "--copy", "KpfStmtDisputeOpen", "--scripts", &w.lib.dir, "--funder", &w.b, "--funding", &w.coins, "--out-dir", &o]);
    let mut hold = tx_in(&format!("{o}/dry-run"));
    // (The test's node runs no script: one transaction stands for a hold of each copy.)
    let spare = hold.inputs[1].clone();
    for f in w.h.objs(&w.lib.dir, "script-KpfStmtDisputeOpen", 30_050) {
        let op = kpf_cli::files::ObjFile::load(&f).unwrap().op;
        if !hold.inputs.iter().any(|i| i.previous_outpoint == op) {
            hold.inputs.push(kaspa_consensus_core::tx::TransactionInput { previous_outpoint: op, ..spare.clone() });
        }
    }
    assert_eq!(hold.inputs.len(), 6, "the copier, four copies and a coin");
    hold.finalize();
    w.node.lock().unwrap().waiting.push(hold);
    let wa = w.folder("a-loop", &lie, 33_510);
    let out = w.round(&w.a, &wa, 33_540, &["--submit"]);
    assert!(out.contains("the dispute is sent as its replacement") && out.contains("== statement dispute") && !w.submitted().is_empty(), "{out}");
}

/// The answer WRONG of the shield races an answer RIGHT due 1,200 DAA after the dispute (DAA 34,730). The loop prices it
/// against the lapse (DAA 35,330): of a node whose floor is estimated at 80 s it pays the floor. Fees rise; the
/// answer waits on, and no round sends it again.
#[test]
fn a24e_2_an_answer_wrong_is_priced_for_the_lapse_and_never_raised() {
    let w = world("priced", "10", 33_500);
    let q = w.shielded(&w.false_end());
    let wa = w.folder("a-loop", &q, 33_530);
    w.est((900.0, 400.0, 100.0, 80.0));
    let out = w.round(&w.a, &wa, 33_540, &["--submit"]);
    assert!(out.contains("after DAA 35330 another may come first") && out.contains("is 100 sompi a gram") && out.contains("== statement answer"), "{out}");
    assert_eq!(w.submitted().len(), 1);
    w.est((2_000.0, 1_500.0, 1_000.0, 60.0));
    for daa in [33_900, 34_300, 34_600, 34_700] {
        let out = w.round(&w.a, &wa, daa, &["--submit"]);
        assert!(out.contains("was not countered") && out.contains("waiting at the node: left to it"), "DAA {daa}: {out}");
        assert_eq!(w.submitted().len(), 1, "DAA {daa}: not sent again");
    }
}

/// A lie at a silent price that stands again since DAA 34,735 is frozen by its stater from 35,035. The loop's second
/// dispute, 65 DAA later on a node whose floor is estimated at 25 s, is priced against the apply (35,335): it pays the
/// floor and lands about 35,050.
#[test]
fn a24e_3_a_second_dispute_is_priced_past_the_freeze() {
    let w = world("second", "7", 33_500);
    let dkey = kpf_cli::keys::party(&w.b, Network::Testnet10).unwrap();
    let row = w.made(&w.stmt, "row", Some(read(&w.stmt)["amount"].as_u64().unwrap() + KAS), 33_530, &|o| {
        let BilateralObj::Either(EitherObj::Statement { on, st, said, note }) = o else { panic!("a statement") };
        BilateralObj::Either(EitherObj::Pointed { on, q: kpf_protocol::thin::Pointed { st, disputer: dkey, point: 1 }, said, note })
    });
    let again = w.answered_right(&row, 34_735);
    let wa = w.folder("a-loop", &again, 34_735);
    w.est((900.0, 400.0, 100.0, 25.0));
    let out = w.round(&w.a, &wa, 34_800, &["--submit", "--jobs", "watch,keep,freeze"]);
    assert!(out.contains("dispute: the point 2") && out.contains("by DAA 35335") && out.contains("is 100 sompi a gram (its bucket: 25.0 s"), "{out}");
}

/// B's close of a position of both margins, two markets: the first leg at 10, the second a lie at 7. The log of the first
/// market stops before the statement's time: the loop judges nothing of the statement, though its log of the second
/// market shows the lie. With the first market's reading, the same loop disputes the second price.
#[test]
fn a24e_4_a_price_with_no_reading_hides_a_lie_at_a_later_leg() {
    let w = world("hidden", "10", 33_500);
    let m2 = [0xd2u8; 32];
    let lie = w.made(&w.stmt, "two", Some(48 * KAS), 33_510, &|o| {
        let BilateralObj::Either(EitherObj::Statement { on, .. }) = o else { panic!("a statement") };
        let mut x = on.x.clone();
        (x.a_margin, x.b_margin, x.a_cooldown, x.b_cooldown) = (20 * KAS as i64, 20 * KAS as i64, 0, 0);
        x.legs.push(kpf_protocol::cross::XLeg { market: m2, ..x.legs[0] });
        x.count = 2 + kpf_protocol::bilateral::MARK;
        x.check().unwrap();
        let (st, tk, _) = x.leave(kpf_protocol::cross::SIDE_B, &[10 * KAS as i64, 7 * KAS as i64], 33_500, x.pot()).unwrap();
        BilateralObj::Statement { on: x.bound(st.kind, kpf_protocol::cross::SIDE_B, 33_500), st, said: tk.said() }
    });
    let log = |name: &str, tick: u64| {
        let f = w.h.p(name);
        std::fs::write(&f, format!("{}\n", json!({"tick": tick, "t": 1_700_000_000_000u64, "p": 10}))).unwrap();
        f
    };
    let m2_hex = m2.iter().map(|x| format!("{x:02x}")).collect::<String>();
    let run = |folder: &str, first: &str, daa: u64| {
        w.at(daa);
        let (f1, f2) = (format!("{}={first}", w.market), format!("{m2_hex}={}", log("m2.log", 33_500)));
        w.h.ok(&["executor", "run", "--dir", folder, "--watch-for", &w.a, "--bond-max", "100", "--scripts", &w.lib.dir, "--node", &w.url, "--rounds", "1", "--funder", &w.funder, "--funding", &w.coins, "--out-dir", folder, "--feed-log", &f1, "--feed-log", &f2, "--epoch-table", &w.table])
    };
    let read = w.folder("a-read", &lie, 33_510);
    let out = run(&read, &log("m1.log", 33_500), 33_540);
    assert!(out.contains("dispute: the point 4"), "{out}");
    let wa = w.folder("a-loop", &lie, 33_510);
    let stopped = log("m1-stopped.log", 33_300);
    for daa in [33_540, 33_900, 34_190] {
        let out = run(&wa, &stopped, daa);
        assert!(!out.contains("dispute: the point"), "DAA {daa}: {out}");
        assert!(out.contains("has no reading at the grid time 33500"), "DAA {daa}: {out}");
    }
}

/// B's true close disputed at its price by a stranger, and the one copy of `KpfPriceWrite`, which every market of the
/// library writes its notes through, held the same way: no loop writes the committee's price till the point lapses.
#[test]
fn a24e_1_a_held_copy_of_the_price_write_lapses_every_disputed_price() {
    let mut w = world("heldnote", "10", 33_500);
    let stranger = w.stranger.clone();
    let (_, pointed) = w.disputed(&stranger);
    for m in &w.members {
        w.sign(m, 33_520);
        w.answer(m, 33_540, &[]);
    }
    w.mine(33_545);
    let o = w.h.p("hold");
    w.h.ok(&["library", "copy", "--lib", &w.lib.genesis, "--copy", "KpfPriceWrite", "--scripts", &w.lib.dir, "--funder", &stranger, "--funding", &w.coins, "--out-dir", &o]);
    let hold = tx_in(&format!("{o}/dry-run"));
    w.node.lock().unwrap().waiting.push(hold.clone());
    let sent = w.submitted().len();
    let wb = w.folder("b-loop", &pointed, 33_530);
    for daa in [33_550, 34_200, 34_730, 35_300] {
        let out = w.round(&w.b, &wb, daa, &["--submit"]);
        assert!(out.contains("already spent by transaction") && !out.contains("RIGHT: the statement stands again"), "DAA {daa}: {out}");
        assert_eq!(w.submitted().len(), sent, "DAA {daa}: no note, no replacement");
    }
    let out = w.round(&w.b, &wb, 35_330, &["--submit"]);
    assert!(out.contains("lapse: nobody answered the point 2"), "the stranger's bond comes back, the close is undone: {out}");
}
