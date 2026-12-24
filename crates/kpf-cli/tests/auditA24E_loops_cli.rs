//! Review A24E, the fixes of the statement path (docs/audit/REVIEW-A24E-statement-fixes.md), with the loops as they run,
//! on a test's node that runs no scripts: the review's tests, turned by its fixes (decisions 370 to 377 of
//! docs/DESIGN-STAKE-CAP.md). The world and the node are `posts_cli.rs`'s, copied; this node refuses what spends what a
//! waiting transaction spends, unless it is sent as its replacement: of one transaction alone, at a higher rate, as
//! rusty-kaspa does (`RbfPolicy::Mandatory`). It says each waiting transaction's fee; its estimate is the test's.
//!
//! - `a24e_1_*`: what a send with a deadline spends, held by a waiting transaction, does not stop it.
//! - `a24e_2_*`: an answer WRONG is priced to land before the answer RIGHT it races, and raised while it waits.
//! - `a24e_3_*`: a second dispute is priced to land before the freeze.
//! - `a24e_4_*`: on 183 bytes a price with no reading hides no lie at a later leg.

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
    /// The fee of a hold the test made (its coin is of no transaction).
    fees: BTreeMap<String, u64>,
}

impl Fake {
    fn new() -> Fake {
        Fake { chain: vec![(hash_of(0), 30_000, vec![])], ..Default::default() }
    }

    /// The fee of a waiting transaction: what its inputs hold less what it writes; 0 where an input is not known.
    fn fee_of(&self, t: &Transaction) -> u64 {
        if let Some(f) = self.fees.get(&t.id().to_string()) {
            return *f;
        }
        let outs = self.outputs();
        let value = |op: &kaspa_consensus_core::tx::TransactionOutpoint| {
            let all = self.chain.iter().flat_map(|(_, _, t)| t.iter()).chain(self.submitted.iter());
            let made = all.filter(|x| x.id() == op.transaction_id).find_map(|x| x.outputs.get(op.index as usize)).map(|o| o.value);
            // (The funding file's coins, 1,000 KAS each, are of no transaction of the chain.)
            made.or_else(|| outs.get(&(op.transaction_id.to_string(), op.index)).and_then(|(_, e)| e["utxoEntry"]["amount"].as_u64())).unwrap_or(1_000 * KAS)
        };
        let have: u64 = t.inputs.iter().map(|i| value(&i.previous_outpoint)).sum();
        have.saturating_sub(t.outputs.iter().map(|o| o.value).sum())
    }
    /// Sompi a gram of the mass a block counts, rounded down.
    fn rate_of(&self, t: &Transaction) -> u64 {
        self.fee_of(t) / kpf_protocol::tx::masses(t, &[]).fee_mass.max(t.storage_mass()).max(1)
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
                    Some(t) => Ok(json!({"mempoolEntry": {"fee": self.fee_of(t), "transaction": Fake::body(t), "isOrphan": false}})),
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
                if method == "submitTransactionReplacement" {
                    if by.len() != 1 {
                        return Err(format!("node rejected the request: Rejected transaction {id}: replace by fee found {} double spending transactions in the mempool", by.len()));
                    }
                    let (new, old) = (self.rate_of(&t), self.waiting.iter().find(|x| x.id() == by[0]).map(|x| self.rate_of(x)).unwrap_or(0));
                    if new <= old {
                        return Err(format!("node rejected the request: Rejected transaction {id}: its feerate {new} is not above the {old} of what it replaces"));
                    }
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
    /// The `library copy` transactions after them.
    more: Vec<String>,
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
        Lib { dir, genesis: txs[0].clone(), registry: txs[1].clone(), anchors: anchors_files, more: txs[2..].to_vec() }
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
    fake.block(30_051, lib.more.iter().map(|f| tx_file(f)).collect());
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
        let mut v = vec!["executor", "run", "--dir", folder, "--watch-for", who, "--bond-max", "100", "--scripts", &self.lib.dir, "--node", &self.url, "--rounds", "1", "--funder", &self.funder, "--out-dir", folder, "--feed-log", &feed_arg, "--epoch-table", &self.table];
        if !more.contains(&"--funding") {
            v.extend(["--funding", &self.coins]);
        }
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

fn unhex(x: &str) -> Vec<u8> {
    (0..x.len() / 2).map(|i| u8::from_str_radix(&x[2 * i..2 * i + 2], 16).unwrap()).collect()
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
        let o = f(BilateralObj::decode(&unhex(read(base)["bilateral"].as_str().unwrap())).unwrap());
        self.stands(base, name, "bilateral", o.kind(), o.hash(), o.encode(), value.unwrap_or(read(base)["amount"].as_u64().unwrap()), daa)
    }
    /// The object of the hash `hash` standing at an output of a transaction of its own in a block at `daa`, holding
    /// `value`, under the library and the id of the file `base`: its file, its bytes in the field `field`.
    #[allow(clippy::too_many_arguments)]
    fn stands(&self, base: &str, name: &str, field: &str, kind: &str, hash: [u8; 32], bytes: Vec<u8>, value: u64, daa: u64) -> String {
        let mut v = read(base);
        let lib: [u8; 32] = unhex(v["library"].as_str().unwrap()).try_into().unwrap();
        let mut t = self.stmt_tx.clone();
        let at = t.outputs.iter().position(|x| x.covenant.is_some()).unwrap();
        t.outputs[at].script_public_key = kpf_protocol::thin_build::hash_spk(&lib, &hash);
        t.outputs[at].value = value;
        t.finalize();
        let to = |b: Vec<u8>| b.iter().map(|x| format!("{x:02x}")).collect::<String>();
        let redeem = kpf_protocol::thin_artifacts::kit().object(&lib, &hash);
        v["outpoint"]["txid"] = json!(t.id().to_string());
        v["outpoint"]["index"] = json!(at);
        v["amount"] = json!(value);
        v["covenantId"] = json!(t.outputs[at].covenant.unwrap().covenant_id.to_string());
        v["redeem"] = json!(to(redeem));
        v["address"] = json!(spk_address(&t.outputs[at].script_public_key, Network::Testnet10).unwrap());
        v.as_object_mut().unwrap().remove("bilateral");
        v[field] = json!(to(bytes));
        v["kind"] = json!(kind);
        v["daa"] = json!(daa);
        // (Nothing of the chain before it is asked.)
        v["spends"] = json!([]);
        self.block(daa, vec![t]);
        let p = self.h.p(&format!("{name}-{}.json", kind.replace(' ', "-")));
        std::fs::write(&p, serde_json::to_string_pretty(&v).unwrap()).unwrap();
        p
    }
    /// The position of the world's statement, as one of both margins.
    fn position(&self) -> kpf_protocol::bilateral::Bilateral {
        let BilateralObj::Either(EitherObj::Statement { on, .. }) = BilateralObj::decode(&unhex(read(&self.stmt)["bilateral"].as_str().unwrap())).unwrap() else { panic!("a statement") };
        on.x
    }
    /// Each copy of the scripts `names` that stands held by a waiting transaction of its own that pays `rate` sompi a
    /// gram: those transactions, in the order of the copies' files.
    fn hold(&self, names: &[&str], rate: u64) -> Vec<Transaction> {
        let mut out = vec![];
        for n in names {
            let mut fs = files(&self.lib.dir, &format!("-script-{n}.json"));
            // (The files of the copies that stand: the genesis' copy is spent by the `library copy` that wrote three.)
            let live = self.node.lock().unwrap().outputs();
            fs.retain(|f| kpf_cli::files::ObjFile::load(f).is_ok_and(|o| live.contains_key(&(o.op.transaction_id.to_string(), o.op.index))));
            out.extend(fs.iter().map(|f| self.hold_file(f, rate)));
        }
        out
    }
    /// What the file `f` names held the same way.
    fn hold_file(&self, f: &str, rate: u64) -> Transaction {
        let o = kpf_cli::files::ObjFile::load(f).unwrap();
        let mut n = self.node.lock().unwrap();
        let mut t = self.stmt_tx.clone();
        let of = t.inputs[0].clone();
        let mine = kaspa_consensus_core::tx::TransactionOutpoint { transaction_id: Hash::from_bytes(kpf_protocol::committee::blake2b(o.op.transaction_id.to_string().as_bytes())), index: o.op.index };
        t.inputs = [o.op, mine].into_iter().map(|previous_outpoint| kaspa_consensus_core::tx::TransactionInput { previous_outpoint, ..of.clone() }).collect();
        t.outputs.truncate(1);
        t.set_storage_mass(0);
        t.finalize();
        let fee = rate * kpf_protocol::tx::masses(&t, &[]).fee_mass;
        n.fees.insert(t.id().to_string(), fee);
        n.waiting.push(t.clone());
        t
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
    /// A funding file of one coin of `kas` KAS.
    fn funds(&self, kas: u64) -> String {
        let p = self.h.p(&format!("funds-{kas}.json"));
        std::fs::write(&p, json!([{ "txid": format!("{:064x}", 0xf00d), "index": 0, "amount": kas * KAS, "daa": 30_000 }]).to_string()).unwrap();
        p
    }
    fn est(&self, e: (f64, f64, f64, f64)) {
        self.node.lock().unwrap().est = Some(e);
    }
}

/// The rate a transaction paid of the mass a block counts, rounded down, as the test's node counts it.
fn rate(w: &W, t: &Transaction) -> u64 {
    w.node.lock().unwrap().rate_of(t)
}

/// The one answer (or other send) of `v` that spends `op` last.
fn last(v: &[Transaction]) -> &Transaction {
    v.last().expect("a send")
}

/// Review A24E-1, TURNED (decision 370). B shields the price of a close whose end is false, and holds the one copy of the
/// end's answer by a waiting `library copy` at the relay floor. Before, A's loop was refused each round of the 1,200 DAA and
/// the lie was final; now its first round's answer WRONG replaces the hold. The control: a hold that pays more than the
/// node's estimate asks is outbid too, by its own rate.
#[test]
fn a24e_1_a_held_copy_of_the_answer_is_replaced() {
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
    let out = w.round(&w.a, &wa, 33_540, &["--submit"]);
    assert!(out.contains("the answer is sent as its replacement") && out.contains("as a replacement of the waiting transaction") && !out.contains("was not countered"), "{out}");
    assert!(!w.node.lock().unwrap().waiting.iter().any(|t| t.id() == hold.id()), "the hold is out");
    assert_eq!(w.submitted().len(), 1, "the answer is in");

    let w = world("heldhigh", "10", 33_500);
    let q = w.shielded(&w.false_end());
    let holds = w.hold(&[name], 350);
    assert_eq!(holds.len(), 1, "one copy, as the library is created");
    let wa = w.folder("a-loop", &q, 33_530);
    let out = w.round(&w.a, &wa, 33_540, &["--submit"]);
    let sent = w.submitted();
    assert!(!out.contains("was not countered") && sent.len() == 1 && rate(&w, &sent[0]) > 350, "{out}");
}

/// The dispute of the same lie, all four copies of its own script held, each by a transaction of its own (a node replaces
/// one at a time), goes out as the replacement of one of them; with one held, on another copy.
#[test]
fn a24e_1_held_copies_of_the_dispute_are_replaced() {
    let w = world("heldopen", "10", 33_500);
    let lie = w.false_end();
    let holds = w.hold(&["KpfStmtDisputeOpen"], 100);
    assert_eq!(holds.len(), 4);
    let wa = w.folder("a-loop", &lie, 33_510);
    let out = w.round(&w.a, &wa, 33_540, &["--submit"]);
    assert!(out.contains("the dispute is sent as its replacement") && out.contains("== statement dispute") && !w.submitted().is_empty(), "{out}");
}

/// Beyond the review's E1 (decision 371): the statement itself, or the disputed point, held the same way, by a transaction
/// of the liar's own that pays the floor on a busy node (its own dispute, or its own answer WRONG, never meant to land: at
/// 1,200 DAA it replaces it by the answer RIGHT). The loop left it to land; now it is replaced. One that pays what the
/// estimate asks is left to land, as before (decision 256).
#[test]
fn a24e_1_a_slow_transaction_on_the_point_is_replaced() {
    for (tag, est, taken) in [("slow", (900.0, 400.0, 300.0, 8.0), true), ("quick", (100.0, 100.0, 100.0, 1.0), false)] {
        let w = world(&format!("point{tag}"), "10", 33_500);
        let q = w.shielded(&w.false_end());
        let hold = w.hold_file(&q, 100);
        w.est(est);
        let wa = w.folder("a-loop", &q, 33_530);
        let out = w.round(&w.a, &wa, 33_540, &["--submit"]);
        assert_eq!(!w.node.lock().unwrap().waiting.iter().any(|t| t.id() == hold.id()), taken, "{tag}: {out}");
        assert_eq!(w.submitted().len(), taken as usize, "{tag}: {out}");
        assert_eq!(out.contains("left to it"), !taken, "{tag}: {out}");
    }
}

/// Review A24E-2, TURNED (decisions 372 and 373). The answer WRONG of the shield races an answer RIGHT due 1,200 DAA after
/// the dispute (DAA 34,730). Before, it was priced against the lapse (35,330), paid the floor of a node whose floor is
/// estimated at 80 s, and was never sent again. Now it is priced against 34,730; fees rise, and each round that finds
/// it below the estimate replaces it, in the folder's files too; one that finds it enough leaves it.
#[test]
fn a24e_2_an_answer_wrong_is_priced_for_the_right_and_raised() {
    let w = world("priced", "10", 33_500);
    let q = w.shielded(&w.false_end());
    let wa = w.folder("a-loop", &q, 33_530);
    w.est((900.0, 400.0, 100.0, 80.0));
    let out = w.round(&w.a, &wa, 33_540, &["--submit"]);
    assert!(out.contains("after DAA 34730 another may come first") && out.contains("is 400 sompi a gram") && out.contains("== statement answer"), "{out}");
    assert_eq!(w.submitted().len(), 1);
    let named = |id: String| files(&wa, ".json").iter().filter(|f| read(f)["outpoint"]["txid"] == json!(id)).count();
    assert_eq!(named(w.submitted()[0].id().to_string()), 2, "the position and the copy it wrote");
    for (daa, est, sends) in [(33_900, (2_000.0, 1_500.0, 1_000.0, 60.0), 2), (34_300, (2_000.0, 1_500.0, 1_000.0, 60.0), 2), (34_725, (2_000.0, 1_500.0, 1_000.0, 60.0), 3), (34_800, (2_000.0, 1_500.0, 1_000.0, 60.0), 3)] {
        w.est(est);
        let out = w.round(&w.a, &wa, daa, &["--submit"]);
        assert_eq!(w.submitted().len(), sends, "DAA {daa}: {out}");
        assert!(!out.contains("not raised") && !out.contains("was not countered"), "DAA {daa}: {out}");
    }
    let sent = w.submitted();
    let rates: Vec<u64> = sent.iter().map(|t| rate(&w, t)).collect();
    println!("the answer's rates: {rates:?}");
    assert!((400..=401).contains(&rates[0]) && (1_500..=1_502).contains(&rates[1]) && (2_000..=2_002).contains(&rates[2]), "{rates:?}");
    assert_eq!(w.node.lock().unwrap().waiting.iter().map(|t| t.id()).collect::<Vec<_>>(), vec![last(&sent).id()], "the last alone waits");
    assert_eq!((named(sent[0].id().to_string()), named(sent[1].id().to_string()), named(sent[2].id().to_string())), (0, 0, 2), "the folder's files are those of the one that waits");
    // (It lands, and the next round keeps nothing of it.)
    w.mine(34_810);
    w.round(&w.a, &wa, 34_820, &["--submit"]);
    assert_eq!(read(&format!("{wa}/watch-state.json"))["raised"], json!([]));
}

/// Review A24E-3, TURNED (decision 374). A lie at a silent price that stands again since DAA 34,735 is frozen by its stater
/// from 35,035. Before, the loop's second dispute was priced against the apply (35,335) and landed past the freeze. Now it
/// is priced against the freeze while that is ahead, raised against it while it waits, and against the apply after it.
#[test]
fn a24e_3_a_second_dispute_is_priced_before_the_freeze() {
    let w = world("second", "7", 33_500);
    let dkey = kpf_cli::keys::party(&w.b, Network::Testnet10).unwrap();
    let row = w.made(&w.stmt, "row", Some(read(&w.stmt)["amount"].as_u64().unwrap() + KAS), 33_530, &|o| {
        let BilateralObj::Either(EitherObj::Statement { on, st, said, note }) = o else { panic!("a statement") };
        BilateralObj::Either(EitherObj::Pointed { on, q: kpf_protocol::thin::Pointed { st, disputer: dkey, point: 1 }, said, note })
    });
    let again = w.answered_right(&row, 34_735);
    w.est((900.0, 400.0, 100.0, 25.0));
    let late = w.folder("a-late", &again, 34_735);
    let out = w.round(&w.a, &late, 35_040, &["--jobs", "watch,keep"]);
    assert!(out.contains("dispute: the point 2") && out.contains("it must land by DAA 35335, now 35040"), "past the freeze: {out}");
    let wa = w.folder("a-loop", &again, 34_735);
    let out = w.round(&w.a, &wa, 34_800, &["--submit", "--jobs", "watch,keep,freeze"]);
    assert!(out.contains("dispute: the point 2") && out.contains("by DAA 35335") && out.contains("after DAA 35035 a freeze may come first") && out.contains("is 400 sompi a gram (its bucket: 4.0 s"), "{out}");
    w.est((2_000.0, 1_500.0, 1_000.0, 25.0));
    let out = w.round(&w.a, &wa, 34_900, &["--submit", "--jobs", "watch,keep,freeze"]);
    let sent = w.submitted();
    assert!(sent.len() == 2 && out.contains("replaced: the loop's dispute") && rate(&w, &sent[1]) >= 1_500, "{out}");
}

/// Review A24E-4, TURNED (decision 375). B's close of a position of both margins, two markets: the first leg at 10, the
/// second a lie at 7. The log of the first market stops before the statement's time. Before, the loop judged nothing of the
/// statement; now it disputes the second price. The controls: with the first market's reading it does the same; with the
/// second market's log stopped too, it disputes nothing and says why.
#[test]
fn a24e_4_a_price_with_no_reading_hides_no_lie_at_a_later_leg() {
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
    let run = |folder: &str, first: &str, second: &str, daa: u64| {
        w.at(daa);
        let (f1, f2) = (format!("{}={first}", w.market), format!("{m2_hex}={second}"));
        w.h.ok(&["executor", "run", "--dir", folder, "--watch-for", &w.a, "--bond-max", "100", "--scripts", &w.lib.dir, "--node", &w.url, "--rounds", "1", "--funder", &w.funder, "--funding", &w.coins, "--out-dir", folder, "--feed-log", &f1, "--feed-log", &f2, "--epoch-table", &w.table])
    };
    let (read1, read2, stopped) = (log("m1.log", 33_500), log("m2.log", 33_500), log("stopped.log", 33_300));
    let out = run(&w.folder("a-read", &lie, 33_510), &read1, &read2, 33_540);
    assert!(out.contains("dispute: the point 4"), "{out}");
    let out = run(&w.folder("a-loop", &lie, 33_510), &stopped, &read2, 33_540);
    assert!(out.contains("dispute: the point 4"), "THE FIX: {out}");
    let out = run(&w.folder("a-none", &lie, 33_510), &stopped, &stopped, 33_540);
    assert!(!out.contains("dispute: the point") && out.contains("has no reading at the grid time 33500"), "{out}");
}

/// Review A24E-1, TURNED (decisions 370 and 376). B's true close disputed at its price by a stranger. `library create`
/// writes four copies of `KpfPriceWrite`, which every market of the library writes its notes through (one before): with one
/// held, the note goes on another; with all four held, it replaces one. Then the note's answer RIGHT, at 34,730, waits as
/// fees rise, and is raised by a process that never read the note's citation.
#[test]
fn a24e_1_held_copies_of_the_price_write_stop_no_note() {
    for held in [1, 4] {
        let mut w = world(&format!("heldnote{held}"), "10", 33_500);
        let stranger = w.stranger.clone();
        let (_, pointed) = w.disputed(&stranger);
        for m in &w.members {
            w.sign(m, 33_520);
            w.answer(m, 33_540, &[]);
        }
        w.mine(33_545);
        let mut holds = w.hold(&["KpfPriceWrite"], 100);
        assert_eq!(holds.len(), 4, "four copies stand once the library is created");
        if held == 1 {
            w.node.lock().unwrap().waiting.retain(|t| holds[..3].iter().all(|h| h.id() != t.id()));
            holds.drain(..3);
        }
        let sent = w.submitted().len();
        let wb = w.folder("b-loop", &pointed, 33_530);
        let out = w.round(&w.b, &wb, 33_550, &["--submit"]);
        assert_eq!(out.contains("the price write is sent as its replacement"), held == 4, "{held}: {out}");
        assert_eq!(w.submitted().len(), sent + 1, "{held}: the note is in");
        w.node.lock().unwrap().waiting.retain(|t| holds.iter().all(|h| h.id() != t.id()));
        w.mine(33_560);
        let out = w.round(&w.b, &wb, 34_730, &["--submit"]);
        assert!(out.contains("RIGHT: the statement stands again") && w.submitted().len() == sent + 2, "{held}: {out}");
        w.est((2_000.0, 1_500.0, 1_000.0, 60.0));
        let out = w.round(&w.b, &wb, 34_800, &["--submit"]);
        let all = w.submitted();
        assert!(all.len() == sent + 3 && rate(&w, last(&all)) > 2 * rate(&w, &all[all.len() - 2]), "{held}: {out}");
    }
}

/// A price note that waits as fees rise is raised, and the folder's file names the one that waits: its citation reads it.
#[test]
fn a24e_2_a_price_note_that_waits_is_raised() {
    let mut w = world("slownote", "10", 33_500);
    let stranger = w.stranger.clone();
    let (_, pointed) = w.disputed(&stranger);
    for m in &w.members {
        w.sign(m, 33_520);
        w.answer(m, 33_540, &[]);
    }
    w.mine(33_545);
    let sent = w.submitted().len();
    let wb = w.folder("b-loop", &pointed, 33_530);
    w.round(&w.b, &wb, 33_550, &["--submit"]);
    w.est((2_000.0, 1_500.0, 1_000.0, 60.0));
    let out = w.round(&w.b, &wb, 33_600, &["--submit"]);
    let all = w.submitted();
    assert!(all.len() == sent + 2 && out.contains("replaced: the loop's price write") && rate(&w, last(&all)) > 1_000, "{out}");
    let notes = files(&wb, "-note.json");
    assert_eq!(notes.iter().map(|f| read(f)["txid"].clone()).collect::<Vec<_>>(), vec![json!(last(&all).id().to_string())]);
    w.mine(33_610);
    let out = w.round(&w.b, &wb, 34_730, &["--submit"]);
    assert!(out.contains("RIGHT: the statement stands again") && w.submitted().len() == sent + 3, "{out}");
}

/// The freeze (its one copy held) and the lapse (all four held) are sent as the replacement of a hold.
#[test]
fn a24e_1_held_copies_of_the_freeze_and_the_lapse_are_replaced() {
    let w = world("heldfreeze", "10", 33_500);
    let q = w.shielded(&w.false_end());
    let again = w.answered_right(&q, 34_735);
    assert_eq!(w.hold(&["KpfStmtHold"], 100).len(), 1);
    let wa = w.folder("a-loop", &again, 34_735);
    let out = w.round(&w.a, &wa, 35_040, &["--submit", "--jobs", "watch,keep,freeze"]);
    assert!(out.contains("the freeze is sent as its replacement") && w.submitted().len() == 1, "{out}");
    let w = world("heldlapse", "10", 33_500);
    let q = w.shielded(&w.false_end());
    assert_eq!(w.hold(&["KpfStmtDisputeLapse"], 100).len(), 4);
    let wa = w.folder("a-loop", &q, 33_530);
    let out = w.round(&w.a, &wa, 35_330, &["--submit"]);
    assert!(out.contains("the lapse is sent as its replacement") && w.submitted().len() == 1, "{out}");
}

/// B's withdrawal of an option position (a call A holds and B wrote), stated right but for its end, a sompi off, its
/// row 1 disputed by B's own key at `t0 + 30`; and B's close of a position with a token leg, the same.
fn option_shield(w: &W) -> String {
    use kpf_protocol::option_stmt::OptionObj;
    use kpf_protocol::options::{next_day_of, option_match, Series, CALL, DAY_DAA};
    let (a, b) = (kpf_cli::keys::party(&w.a, Network::Testnet10).unwrap(), kpf_cli::keys::party(&w.b, Network::Testnet10).unwrap());
    let kas = KAS as i64;
    let x = w.position();
    let terms = kpf_protocol::bilateral::BilateralTerms { t: x.t, market: x.legs[0].market, committee: x.legs[0].committee, scale: KAS as i64, price_max: x.legs[0].price_max, dispute_period: x.dispute_period, bond_bps: x.bond_bps };
    let s = Series { terms, code: CALL, strike: 10 * kas, day: next_day_of(&terms.market, 40_000, DAY_DAA) };
    let n = 10 * kas;
    let order = |owner: [u8; 32], way: i64, margin: i64, cap: i64, seed: u8| kpf_protocol::bilateral::BilateralOrder { tpl: s.hash(), owner, direction: way, left: n, price: kas / 2, margin, tip: 0, counter_margin: 0, margin_cap: cap, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [seed; 8] };
    let (l, r) = (order(a, 1, 520_000_000, 1_500, 1), order(b, 2, 10 * kas, 0, 2));
    let p = option_match(&s, &l, l.value(), &r, r.value(), n, kas / 2, [30_000; 2]).expect("the match").position;
    let w9 = p.take(2, 875_000_000, &[9 * kas], w.t0 as i64, p.pot(), (0, 0), None).expect("B's withdrawal");
    let st = Statement { outs: more_out(&w9.st.outs), ..w9.st };
    let on = p.bound_by(st.kind, 2, w.t0 as i64, &b);
    let o = OptionObj::Pointed { on, q: kpf_protocol::thin::Pointed { st, disputer: b, point: 1 }, said: w9.tk.said() };
    w.stands(&w.stmt, "option", "option", o.kind(), o.hash(), o.encode(), (p.pot() + 2 * st.bond) as u64, w.t0 + 30)
}

fn token_shield(w: &W) -> String {
    use kpf_protocol::token::{deposited, TokenLeg, TokenObj, VAULT_VALUE};
    let b = kpf_cli::keys::party(&w.b, Network::Testnet10).unwrap();
    let kas = KAS as i64;
    let mut x = w.position();
    (x.a_margin, x.b_margin, x.a_cooldown, x.b_cooldown, x.count) = (20 * kas, 20 * kas, 0, 0, 1);
    let tl = TokenLeg { market: [0xd3; 32], committee: x.legs[0].committee, scale: kas, cap: 2 * kas, amount: 100 * kas, side: 1, h: 2_000, vault: [0x77; 32] };
    let p = deposited(&x, tl, 30_000, i64::MAX).expect("a token position");
    let held = p.pot() + VAULT_VALUE;
    let (st, tk, e) = p.close(2, &[10 * kas], kas / 2, w.t0 as i64, held).expect("B's close");
    let st = Statement { outs: more_out(&st.outs), ..st };
    let on = p.bound_by(st.kind, 2, w.t0 as i64, &b);
    let o = TokenObj::Pointed { on, q: kpf_protocol::thin::Pointed { st, disputer: b, point: 1 }, said: tk.said(), u: e.u };
    w.stands(&w.stmt, "token", "token", o.kind(), o.hash(), o.encode(), (held + 2 * st.bond) as u64, w.t0 + 30)
}

/// The outputs `o`, the first of them a sompi more, the second, where there is one, a sompi less.
fn more_out(o: &Outs) -> Outs {
    // (A second or later output of no key is a note.)
    let mut v: Vec<(Out, bool)> = o.list().iter().enumerate().map(|(i, x)| (*x, i > 0 && !x.key)).collect();
    v[0].0.value += 1;
    if let Some((x, _)) = v.get_mut(1) {
        x.value -= 1;
    }
    Outs::with_notes(&v).unwrap()
}

/// The script the loop answers with, as a dry round says it.
fn answered_by(w: &W, folder: &str) -> Vec<String> {
    let t = tx_in(&format!("{folder}/dry-run"));
    let ins: Vec<_> = t.inputs.iter().map(|i| i.previous_outpoint).collect();
    let mut v: Vec<String> = std::fs::read_dir(&w.lib.dir)
        .unwrap()
        .map(|e| e.unwrap().path().display().to_string())
        .filter(|p| p.contains("-script-") && kpf_cli::files::ObjFile::load(p).is_ok_and(|o| ins.contains(&o.op)))
        .map(|p| p.rsplit("-script-").next().unwrap().trim_end_matches(".json").to_string())
        .collect();
    v.sort();
    v
}

/// Reviews A24E-1 and A24E-2 on the option and the token loops, which the review read and did not run: the answer WRONG of
/// a shield, its script held by a transaction at the floor, replaces it; it is priced against the answer RIGHT
/// (DAA 34,730), and raised as fees rise.
#[test]
fn a24e_1_and_2_on_the_option_and_token_loops() {
    for (tag, make) in [("option", option_shield as fn(&W) -> String), ("token", token_shield)] {
        let w = world(&format!("loops{tag}"), "10", 33_500);
        let q = make(&w);
        w.est((900.0, 400.0, 100.0, 80.0));
        let dry = w.folder("a-dry", &q, 33_530);
        let out = w.round(&w.a, &dry, 33_540, &[]);
        assert!(out.contains("a SHIELD: the point 1 of a wrong") && !out.contains("was not countered"), "{tag}: {out}");
        assert!(out.contains("after DAA 34730 another may come first") && out.contains("is 400 sompi a gram"), "{tag}: {out}");
        let scripts = answered_by(&w, &dry);
        println!("{tag}: the end's answer spends copies of {scripts:?}");
        assert_eq!(scripts.len(), if tag == "option" { 2 } else { 1 });
        let holds = w.hold(&[&scripts[0]], 100);
        let wa = w.folder("a-loop", &q, 33_530);
        let out = w.round(&w.a, &wa, 33_540, &["--submit"]);
        assert!(out.contains("the answer is sent as its replacement") && w.submitted().len() == 1, "{tag}: {out}");
        assert!(!w.node.lock().unwrap().waiting.iter().any(|t| t.id() == holds[0].id()), "{tag}: the hold is out");
        w.est((2_000.0, 1_500.0, 1_000.0, 60.0));
        let out = w.round(&w.a, &wa, 33_900, &["--submit"]);
        let sent = w.submitted();
        assert!(sent.len() == 2 && rate(&w, &sent[1]) >= 1_500 && out.contains("replaced: the loop's statement answer"), "{tag}: {out}");
    }
}

/// Review A24E-1, its rest CLOSED (decision 378). An option's end is answered beside its companion, one copy of each in the
/// library, each held by a transaction of its own; a node replaces one waiting transaction at a time. Before, nothing got
/// in. Now one copy is taken from its holder and let go, and the answer replaces the other hold, in the same round; the
/// one copy of `KpfLibCopy` held too, by a third, is let go first. Nothing of the loop's puts a copy more into the
/// library, and what the letting go costs is said. The control: a funder that does not hold a copy's worth for a moment.
#[test]
fn a24e_1_two_scripts_held_by_two_transactions_are_let_go() {
    for (tag, copier) in [("two", false), ("three", true)] {
        let w = world(&format!("{tag}held"), "10", 33_500);
        let q = option_shield(&w);
        let dry = w.folder("a-dry", &q, 33_530);
        w.round(&w.a, &dry, 33_540, &[]);
        let scripts = answered_by(&w, &dry);
        let mut names: Vec<&str> = scripts.iter().map(String::as_str).collect();
        if copier {
            names.push("KpfLibCopy");
        }
        let holds = w.hold(&names, 100);
        assert_eq!(holds.len(), names.len());
        // The control.
        let poor = w.funds(6);
        let out = w.round(&w.a, &w.folder("a-poor", &q, 33_530), 33_540, &["--submit", "--funding", &poor]);
        assert!(out.contains("is held by 2 transactions waiting at the node") && out.contains("give the funder more") && w.submitted().is_empty(), "{tag}: {out}");
        let wa = w.folder("a-loop", &q, 33_530);
        let out = w.round(&w.a, &wa, 33_540, &["--submit"]);
        assert!(out.contains("the answer is sent as its replacement") && !out.contains("was not countered"), "{tag}: {out}");
        let waiting = w.node.lock().unwrap().waiting.clone();
        assert!(holds.iter().all(|h| waiting.iter().all(|t| t.id() != h.id())), "{tag}: every hold is out");
        let answer = waiting.iter().find(|t| t.inputs.len() > 2).expect("the answer waits");
        for h in &holds[..2] {
            assert!(answer.inputs.iter().any(|i| i.previous_outpoint == h.inputs[0].previous_outpoint), "{tag}: the answer spends the copy that was held");
        }
        let let_go: Vec<&Transaction> = waiting.iter().filter(|t| t.id() != answer.id()).collect();
        assert_eq!(let_go.len(), if copier { 2 } else { 1 }, "{tag}");
        let node = w.node.lock().unwrap();
        for t in &let_go {
            assert!(t.outputs.len() == 1 && t.outputs[0].covenant.is_none(), "{tag}: a payment to the funder alone");
        }
        println!("{tag}: the letting go costs {} sompi, the answer {}", let_go.iter().map(|t| node.fee_of(t)).sum::<u64>(), node.fee_of(answer));
    }
}

/// The same for a price's answer by a citation (its script and the two copies of `KpfPriceCite`, three holders) and for
/// the price note (four copies of `KpfPriceWrite` and the four epoch tables, eight holders: one copy is let go, and one
/// table's holder replaced, since one of each is all a note spends).
#[test]
fn a24e_1_a_citation_and_a_note_held_whole_get_in() {
    let mut w = world("wholenote", "10", 33_500);
    let stranger = w.stranger.clone();
    let (_, pointed) = w.disputed(&stranger);
    for m in &w.members {
        w.sign(m, 33_520);
        w.answer(m, 33_540, &[]);
    }
    w.mine(33_545);
    let mut holds = w.hold(&["KpfPriceWrite"], 100);
    let tables = std::path::Path::new(&w.table).parent().unwrap().display().to_string();
    holds.extend(files(&tables, "-epoch-table.json").iter().map(|f| w.hold_file(f, 100)));
    assert_eq!(holds.len(), 8);
    let wb = w.folder("b-loop", &pointed, 33_530);
    let out = w.round(&w.b, &wb, 33_550, &["--submit"]);
    assert!(out.contains("let go: the copy of KpfPriceWrite") && out.contains("the price write is sent as its replacement"), "{out}");
    let left = holds.iter().filter(|h| w.node.lock().unwrap().waiting.iter().any(|t| t.id() == h.id())).count();
    assert_eq!(left, 6, "one copy's holder and one table's are out");
    w.node.lock().unwrap().waiting.retain(|t| holds.iter().all(|h| h.id() != t.id()));
    w.mine(33_560);
    let name = read(&wb_answer(&w, &wb))["name"].as_str().unwrap().to_string();
    let holds = w.hold(&[&name, "KpfPriceCite"], 100);
    assert_eq!(holds.len(), 3);
    let before = w.submitted().len();
    let out = w.round(&w.b, &wb, 34_730, &["--submit"]);
    assert!(out.contains("RIGHT: the statement stands again") && out.contains("the answer is sent as its replacement"), "{out}");
    let sent = w.submitted()[before..].to_vec();
    let answer = last(&sent);
    assert!(out.contains(&format!("let go: the copy of {name}")) && answer.inputs.iter().any(|i| i.previous_outpoint == holds[0].inputs[0].previous_outpoint), "{out}");
    let waiting = w.node.lock().unwrap().waiting.clone();
    assert_eq!(holds.iter().filter(|h| waiting.iter().any(|t| t.id() == h.id())).count(), 1, "the other citation's holder alone waits on");
    assert!(waiting.iter().any(|t| t.id() == answer.id()), "the answer waits");
}

/// The script the loop answers the disputed price with, written to a file of the world by a dry round of a copy of `folder`.
fn wb_answer(w: &W, folder: &str) -> String {
    let dry = w.h.p("dry-answer");
    std::fs::create_dir_all(&dry).unwrap();
    for f in files(folder, ".json").iter().filter(|f| !f.ends_with("watch-state.json")) {
        std::fs::copy(f, format!("{dry}/{}", PathBuf::from(f).file_name().unwrap().to_string_lossy())).unwrap();
    }
    w.round(&w.b, &dry, 34_730, &[]);
    let name = answered_by(w, &dry).into_iter().find(|n| n != "KpfPriceCite").expect("the answer's script");
    let p = w.h.p("answer-name.json");
    std::fs::write(&p, json!({ "name": name }).to_string()).unwrap();
    p
}

/// Decision 379: a holder that takes its place again, by a transaction that pays more than the answer, is outbid the next
/// round at twice what the answer paid, and so on: what it asks of the holder doubles each round, `--fee-max` the most.
#[test]
fn a24e_1_a_holder_that_comes_back_is_outbid_at_twice_the_rate() {
    let w = world("back", "10", 33_500);
    let q = w.shielded(&w.false_end());
    let name = "KpfBiAnswerCloseBehind";
    let wa = w.folder("a-loop", &q, 33_530);
    let mut rates = vec![];
    for (k, daa) in [33_540u64, 33_560, 33_580, 33_600].into_iter().enumerate() {
        let out = w.round(&w.a, &wa, daa, &["--submit"]);
        let sent = w.submitted();
        assert_eq!(sent.len(), k + 1, "DAA {daa}: {out}");
        rates.push(rate(&w, last(&sent)));
        // (The holder's replacement: the answer out, the copy held again a tenth over it.)
        let r = rates[k] + rates[k] / 10;
        w.node.lock().unwrap().waiting.clear();
        w.hold(&[name], r);
    }
    println!("the answer's rates, a holder coming back each round: {rates:?}");
    assert!(rates.windows(2).all(|p| p[1] >= 2 * p[0]), "{rates:?}");
}

/// Review A24E-5 (decision 377): a member's posts pay at most 30 KAS a day a market unless said; a post that leaves a tenth
/// or less of its purse is followed by an alarm, and one its purse does not hold by another.
#[test]
fn a24e_5_the_members_purse_is_thirty_and_says_when_a_tenth_is_left() {
    let mut w = world("purse", "10", 33_500);
    let a = w.a.clone();
    w.disputed(&a);
    for m in &w.members {
        w.sign(m, 33_520);
    }
    let out = w.answer(&w.members[0], 33_540, &[]);
    assert!(out.contains("at most 30 KAS of posts a day") && out.contains("price post: 1 record(s)") && !out.contains("a tenth or less is left"), "{out}");
    let j = std::fs::read_to_string(format!("{}.posted.jsonl", w.members[0])).unwrap();
    let fee = serde_json::from_str::<Value>(j.lines().next().unwrap()).unwrap()["fee"].as_u64().unwrap();
    let max = |x: f64| format!("{:.8}", fee as f64 * x / 1e8);
    // (Three quarters of 1.4 fees: one post and a twentieth more.)
    let out = w.answer(&w.members[1], 33_540, &["--post-max", &max(1.4)]);
    assert!(out.contains("price post: 1 record(s)") && out.contains("ALARM: a tenth or less is left of what the member posts for the disputes"), "{out}");
    let out = w.answer(&w.members[2], 33_540, &["--post-max", &max(1.3)]);
    assert!(!out.contains("price post: 1 record(s)") && out.contains("ALARM: NOT POSTED"), "{out}");
}
