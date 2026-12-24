//! Review A24D (24 December 2026), the loops and the command line: what the members' loops and a side's loop do of the
//! transactions of crates/kpf-protocol/tests/auditA24D_committee.rs. Findings: docs/audit/REVIEW-A24D-committee.md. A
//! test named `a24d_N_...` holds finding N closed.
//!
//! The world and the node are those of `auditIR13_posts_cli.rs` (copied: a test file is its own crate). The node runs no
//! scripts and checks no signature: that the engine takes the transactions made here is shown in the other file.

use std::collections::BTreeMap;
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, Mutex};

use kaspa_consensus_core::tx::Transaction;
use kaspa_consensus_core::Hash;
use kpf_protocol::cite;
use kpf_protocol::network::{spk_address, Network};
use kpf_protocol::post::{post_of, Ask, Post};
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
    /// The blocks asked for (`getBlock`), headers and bodies.
    blocks_asked: usize,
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
            "getFeeEstimate" => Ok(json!({"estimate": {"priorityBucket": {"feerate": 100.0, "estimatedSeconds": 0.9}, "normalBuckets": [{"feerate": 100.0, "estimatedSeconds": 4.0}], "lowBuckets": [{"feerate": 100.0, "estimatedSeconds": 9.0}]}})),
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
                self.blocks_asked += 1;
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
            "submitTransaction" => {
                let t = kpf_protocol::tx::tx_from_rpc_json(&p["transaction"]).map_err(|e| e.to_string())?;
                let id = t.id().to_string();
                // (One in a block already spent its own inputs: a node takes it for an orphan.)
                if self.chain.iter().any(|(_, _, b)| b.iter().any(|x| x.id() == t.id())) {
                    return Err(format!("Rejected transaction {id}: transaction {id} is an orphan where orphan is disallowed"));
                }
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
                            let r = st.lock().unwrap().answer(v["method"].as_str().unwrap_or(""), &v["params"]);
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
        let dir = std::env::temp_dir().join(format!("kpf-a24d-{tag}-{}", std::process::id()));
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
/// `t0 + 10`); every transaction of it in the node's chain, and two coins of 20 KAS at each member's key. With `topped`:
/// after the roll to 33,000, a stranger tops member 2 up by 1 KAS at 33,400 (`member top-up`: anyone may,
/// `KpfCommittee.topUp`) and the committee is rolled to 36,000; the table changed since the last roll, so its tables serve
/// [36,000, 39,000) alone, with member 2 at 16 KAS. The files the members and the loops are given (`committee`, `table`)
/// stay those of the roll to 33,000; the newer are `newer`.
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
    pos: String,
    stmt: String,
    /// The statement's own transaction (it carries the position's legs in its payload).
    stmt_tx: Transaction,
    t0: u64,
    coins: String,
    /// With `topped`: the committee and the epoch table the roll to 36,000 wrote. With `far`: those of the roll by many
    /// epochs.
    newer: Option<(String, String)>,
}

fn world(tag: &str, price: &str, t0: u64) -> W {
    world_with(tag, price, t0, false)
}

fn world_with(tag: &str, price: &str, t0: u64, topped: bool) -> W {
    world_all(tag, price, t0, topped, None)
}

/// `world_with`, and with `far` (not with `topped`): the committee of the roll to 33,000 rolled again, at once, to the
/// epoch that holds the DAA `far` (seventy epochs and more later), in a block at `far` after the position's; the files
/// the members and the loops are given stay those of the roll to 33,000.
fn world_all(tag: &str, price: &str, t0: u64, topped: bool, far: Option<u64>) -> W {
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
    // (The top-up and the roll after it are put in blocks after the position's, in the order of their DAA scores, as a
    // node's chain holds them.)
    let mut later: Vec<(u64, Transaction)> = vec![];
    let newer = if topped {
        let (d, _) = h.build(&stranger, &["member", "top-up", "--committee", &committee, "--genesis", &committee_file, "--member", "2", "--amount", "1"]);
        later.push((33_400, tx_in(&d)));
        let c2 = h.obj(&d, "committee", 33_400);
        let (d, _) = h.build(&funder, &["committee", "roll", "--committee", &c2, "--daa", "36000"]);
        later.push((36_000, tx_in(&d)));
        Some((h.obj(&d, "committee", 36_000), h.obj(&d, "epoch table", 36_000)))
    } else if let Some(far) = far {
        let at = far.to_string();
        let (d, _) = h.build(&funder, &["committee", "roll", "--committee", &committee, "--daa", &at]);
        later.push((far, tx_in(&d)));
        Some((h.obj(&d, "committee", far), h.obj(&d, "epoch table", far)))
    } else {
        None
    };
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
    let (d, _) = h.build(&a, &["order", "place", "--lib", &lib.genesis, "--reserve", &ra, "--direction", "long", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlace")]);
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
    for (daa, t) in later {
        fake.block(daa, vec![t]);
    }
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
    W { h, node, url, funder, a, b, stranger, members, outsider, committee, table, market, lib, pos, stmt, stmt_tx, t0, coins, newer }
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
        let mut v = vec!["--epoch-table", self.table.as_str()];
        v.extend(more);
        self.round_bare(who, folder, daa, &v)
    }
    /// `round` given no epoch table.
    fn round_bare(&self, who: &str, folder: &str, daa: u64, more: &[&str]) -> String {
        self.at(daa);
        let feed = self.h.p("feed.log");
        std::fs::write(&feed, format!("{}\n", json!({"tick": self.t0, "t": 1_700_000_000_000u64, "p": 10}))).unwrap();
        let feed_arg = format!("{}={feed}", self.market);
        let mut v = vec!["executor", "run", "--dir", folder, "--watch-for", who, "--bond-max", "100", "--scripts", &self.lib.dir, "--node", &self.url, "--rounds", "1", "--funder", &self.funder, "--funding", &self.coins, "--out-dir", folder, "--feed-log", &feed_arg];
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
        let copy = self.script("KpfStmtDisputePoint");
        let stmt = self.stmt.clone();
        let (d, _) = self.h.build(who, &["statement", "dispute", "--lib-unchecked", "--registry-unchecked", "--statement", &stmt, "--point", "2", "--script", &copy]);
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
}

/// The posts among the transactions the node was sent.
fn posts(v: &[Transaction]) -> Vec<Post> {
    v.iter().filter_map(post_of).collect()
}


/// `n` chain blocks of no transaction from `daa` on, a DAA apart: the chain a node adds while nothing of the world
/// happens (testnet-10 adds about ten blocks a second; a reader's log once began thirty selected parents behind the sink,
/// and now begins `KEEP_DAA` behind the present).
fn empty_blocks(w: &W, daa: u64, n: u64) {
    for k in 0..n {
        w.block(daa + k, vec![]);
    }
}

/// The secret key of a key file of the world.
fn keypair(path: &str) -> secp256k1::Keypair {
    let k = kpf_cli::keys::load(std::path::Path::new(path)).unwrap();
    secp256k1::Keypair::from_seckey_slice(&secp256k1::Secp256k1::new(), &k.secret).unwrap()
}

// ---------------------------------------------------------------- the tests

/// IR13-1 (high), corrected. A reader's log begins `KEEP_DAA` behind the present (by the headers' DAA scores), however
/// late it begins, so the loop that writes the note reads every post of a dispute still answerable.
///
/// B's right close is disputed by a stranger; the three members post (in a block at 33,545). The chain then grows by 31
/// blocks (a few seconds on testnet-10). B's loop begun before the posts reads them and writes the note; the same loop
/// begun after them (a fresh folder at 33,580) reads the three as well and writes the note; it writes no legs (the
/// dispute and the statement carry them). `price posts` and `price write --from-chain` with fresh folders read the three
// ---------------------------------------------------------------- the attacks

use kaspa_consensus_core::tx::{CovenantBinding, TransactionOutpoint, TransactionOutput};
use kpf_protocol::bilateral::{bilateral_match, match_stamp, Bilateral, BilateralOrder, BilateralTerms};
use kpf_protocol::bilateral_build as tb;
use kpf_protocol::no_price::{self as np, Silent};
use kpf_protocol::oracle_build::OLive;
use kpf_protocol::thin_build::{LibScript, Payer};
use kpf_protocol::tx::{KeySet, KeyUtxo, MIN_FEE_RATE};

const SC: i64 = 100_000_000;

/// The attacker's own position: both sides are keys of its own (seeds 41 and 42), of a market and a committee of its own.
struct Own {
    keys: KeySet,
    me: [u8; 32],
    x: Bilateral,
    n: u32,
}

impl Own {
    fn new() -> Own {
        let kp = |s: u8| secp256k1::Keypair::from_seckey_slice(&secp256k1::Secp256k1::new(), &[s; 32]).unwrap();
        let (p, q) = (kp(41), kp(42));
        let mut keys = KeySet::new();
        keys.add_keypair(p);
        keys.add_keypair(q);
        let (pk, qk) = (p.x_only_public_key().0.serialize(), q.x_only_public_key().0.serialize());
        let m = kpf_protocol::cmarket::CMarket::testnet([0x53; 32], [0xc0; 32]);
        let t = BilateralTerms { t: kpf_protocol::cross::XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 }, market: m.id(), committee: m.committee_id, scale: SC, price_max: m.p.price_max, dispute_period: 600, bond_bps: 1_000 };
        let lo = BilateralOrder { tpl: t.hash(), owner: pk, direction: 1, left: SC, price: 1_000_000_000, margin: 100_000_000, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
        let sh = BilateralOrder { owner: qk, direction: 2, ..lo };
        let x = bilateral_match(&t, &lo, lo.value(), &sh, sh.value(), SC, 1_000_000_000).expect("a match").position.stamped(match_stamp(31_000, 31_000));
        Own { keys, me: pk, x, n: 0 }
    }
    fn op(&mut self) -> TransactionOutpoint {
        self.n += 1;
        TransactionOutpoint { transaction_id: Hash::from_bytes(kpf_protocol::committee::blake2b(&self.n.to_le_bytes())), index: 0 }
    }
    fn coin(&mut self) -> Vec<KeyUtxo> {
        vec![KeyUtxo { outpoint: self.op(), amount: 1_000 * KAS, daa: 31_000, key: self.me }]
    }
    /// One more position of its own, standing.
    fn pos(&mut self) -> OLive<Bilateral> {
        let op = self.op();
        OLive { s: self.x.clone(), value: self.x.pot() as u64, id: Some(op.transaction_id), op, daa: 31_000 }
    }
    /// Its statement of no price of the time `t0` on one more position of its own, through `copy`.
    fn no_price(&mut self, w: &W, copy: &LibScript, t0: i64) -> Transaction {
        let p = self.pos();
        let s = Silent::of_bilateral(&p.s);
        let f = self.coin();
        let (b, ..) = np::no_price_state(&w.lib_id(), &OLive { s, value: p.value, id: p.id, op: p.op, daa: p.daa }, copy, 1, 1, t0, Payer { funds: &f, change_to: self.me, rate: MIN_FEE_RATE }).expect("a statement");
        b.sign(&self.keys).expect("signed").tx
    }
}

impl W {
    fn lib_id(&self) -> [u8; 32] {
        tb::bilateral_lib_check(&tx_file(&self.lib.genesis)).unwrap()
    }
    fn copy(&self, name: &str) -> LibScript {
        let v = tb::bilateral_lib_scripts(&tx_file(&self.lib.genesis), 30_050);
        kpf_protocol::split::any(&v, name).unwrap_or_else(|| panic!("no {name}"))
    }
    /// The chain without B's close: the position stands.
    fn standing(&self) {
        self.node.lock().unwrap().chain.pop();
    }
    /// B's statement of no price of `t0` on the position: its transaction and its folder.
    fn no_price(&mut self, t0: u64) -> (Transaction, String) {
        let (t, b, pos, s) = (t0.to_string(), self.b.clone(), self.pos.clone(), self.script("KpfBiStateNoPriceBehind"));
        let (d, _) = self.h.build(&b, &["position", "no-price", "--position", &pos, "--side", "b", "--t0", &t, "--script", &s, "--daa", &t, "--force"]);
        (tx_in(&d), d)
    }
    /// A's loop over `folder` at `daa`, sending, the registry's folder `reg` kept beside.
    fn synced(&self, folder: &str, reg: &str, daa: u64) -> String {
        self.synced_as(&self.a, folder, reg, daa)
    }
    fn synced_as(&self, who: &str, folder: &str, reg: &str, daa: u64) -> String {
        if !std::path::Path::new(reg).exists() {
            // (The registry's folder holds the position, as one kept since before the match does.)
            std::fs::create_dir_all(reg).unwrap();
            for f in files(folder, "-either-position.json") {
                std::fs::copy(&f, format!("{reg}/{}", PathBuf::from(&f).file_name().unwrap().to_string_lossy())).unwrap();
            }
        }
        self.round(who, folder, daa, &["--sync-dir", reg, "--sync-registry", &self.lib.registry, "--lib", &self.lib.genesis, "--submit"])
    }
    /// The loop of a stranger, an Executor's, over the registry's folder itself: it watches no key of the position, so it
    /// does not put it aside, and it answers whatever statement of no price the folder holds.
    fn executor(&self, folder: &str, daa: u64) -> String {
        self.synced_as(&self.stranger, folder, folder, daa)
    }
}

/// `b`'s operation (its object at input 0, its copy at 1) put behind `a`'s in one transaction, at the places 2 and 3.
fn beside(a: &Transaction, b: &Transaction) -> Transaction {
    let mut t = a.clone();
    for i in 0..2 {
        let mut x = b.inputs[i].clone();
        if i == 1 {
            assert_eq!(x.signature_script[0], 24, "a copy's first push is its places");
            let at = kpf_protocol::state::sm8(2);
            for k in 0..3 {
                x.signature_script[1 + 8 * k..9 + 8 * k].copy_from_slice(&at);
            }
        }
        t.inputs.insert(2 + i, x);
        let mut o = b.outputs[i].clone();
        o.covenant.as_mut().unwrap().authorizing_input = 2 + i as u16;
        t.outputs.insert(2 + i, o);
    }
    t.lock_time = a.lock_time.max(b.lock_time);
    t.finalize();
    t
}

impl W {
    /// Every member signs the grid time 33,500 and posts what the disputes and the statements ask, its posts in a block.
    fn spoken(&self) {
        for m in &self.members {
            self.sign(m, 33_520);
            self.answer(m, 33_530, &[]);
        }
        self.mine(33_540);
        empty_blocks(self, 33_541, 31);
    }
    /// Rounds of `run` (at a DAA) until one says a statement of no price is answered by a price of its time, each round's
    /// transactions in a block after it: that round's output.
    fn until_answered(&self, what: &str, run: &dyn Fn(u64) -> String) -> String {
        let mut out = String::new();
        for k in 0..8 {
            out = run(33_580 + 40 * k);
            self.mine(33_590 + 40 * k);
            empty_blocks(self, 33_591 + 40 * k, 31);
            if out.contains("answered by a price of its time") {
                return out;
            }
        }
        panic!("{what}: no answer in eight rounds: {out}");
    }
    fn party(&self, key: &str) -> [u8; 32] {
        kpf_cli::keys::party(key, Network::Testnet10).unwrap()
    }
    /// An object of the state `h` standing at the node since DAA 33,300, holding `value`, and its file with `fields`.
    fn stands(&self, name: &str, h: &[u8; 32], value: u64, fields: Value) -> (TransactionOutpoint, String) {
        let id = Hash::from_bytes(kpf_protocol::committee::blake2b(name.as_bytes()));
        let op = TransactionOutpoint { transaction_id: id, index: 0 };
        let redeem = kpf_protocol::thin_artifacts::kit().object(&self.lib_id(), h);
        let spk = kpf_protocol::tx::p2sh_spk(&redeem);
        let at = spk_address(&spk, Network::Testnet10).unwrap();
        self.node.lock().unwrap().base.push(json!({"address": at, "outpoint": {"transactionId": id.to_string(), "index": 0}, "utxoEntry": {"amount": value, "blockDaaScore": 33_300, "scriptPublicKey": kpf_protocol::tx::spk_hex(&spk), "covenantId": id.to_string()}}));
        let mut v = kpf_cli::files::ObjFile { op, amount: value, daa: Some(33_300), covenant_id: id, redeem }.to_json(Network::Testnet10);
        v["library"] = json!(kpf_protocol::error::to_hex(&self.lib_id()));
        for (k, x) in fields.as_object().unwrap() {
            v[k] = x.clone();
        }
        let f = self.h.p(name);
        std::fs::write(&f, serde_json::to_string_pretty(&v).unwrap()).unwrap();
        (op, f)
    }
    /// The other side's (B's) statement of no price of 33,500 on `on`, standing at `op` and holding `value`.
    fn silent_on(&self, on: Silent, op: TransactionOutpoint, value: u64) -> Transaction {
        let mut keys = KeySet::new();
        keys.add_keypair(keypair(&self.b));
        let me = self.party(&self.b);
        let f = [KeyUtxo { outpoint: TransactionOutpoint { transaction_id: op.transaction_id, index: 7 }, amount: 1_000 * KAS, daa: 31_000, key: me }];
        let copy = self.copy(on.script());
        let (b, ..) = np::no_price_state(&self.lib_id(), &OLive { s: on, value, id: Some(op.transaction_id), op, daa: 33_300 }, &copy, 2, 1, 33_500, Payer { funds: &f, change_to: me, rate: MIN_FEE_RATE }).expect("B's statement");
        b.sign(&keys).expect("signed").tx
    }
}

/// **A24D-1, closed.** A's loop holds A's position (249 bytes: A behind its reserve) in its folder and reads the chain, as
/// RUNBOOK says, in each of the three ways it is run: its own folder; with the registry's folder beside; one folder for
/// both. B's false statement of no price lands on the position. The loop follows it, writes the note from the members'
/// posts and answers it, half the bond to its funder; and it holds the position again.
#[test]
fn a24d_1_a_loop_follows_a_statement_of_no_price_and_answers_it() {
    for way in ["alone", "beside", "same"] {
        let mut w = world(&format!("follow-{way}"), "10", 33_500);
        w.standing();
        let folder = w.folder("a-loop", &w.pos.clone(), 33_300);
        let reg = if way == "same" { folder.clone() } else { w.h.p("registry") };
        let (t, _) = w.no_price(33_500);
        let a = w.a.clone();
        let run = |daa: u64| if way == "alone" { w.round(&a, &folder, daa, &["--submit"]) } else { w.synced(&folder, &reg, daa) };
        run(33_480);
        w.block(33_510, vec![t]);
        w.spoken();
        let out = w.until_answered(way, &run);
        assert!(!out.contains("moved to gone/"), "{way}: {out}");
        assert!(files(&format!("{folder}/gone"), ".json").is_empty(), "{way}: nothing given up");
        run(33_900);
        assert_eq!(files(&folder, "-either-position.json").len(), 1, "{way}: the position again: {:?}", files(&folder, ".json"));
        assert!(!files(&folder, ".json").iter().any(|f| f.contains("no-price")), "{way}: the statement ended");
    }
    // The control: the same loop follows B's close, through a script it walked before.
    let w = world("walked", "10", 33_500);
    let close = w.node.lock().unwrap().chain.pop().unwrap();
    let folder = w.folder("a-loop", &w.pos.clone(), 33_300);
    let a = w.a.clone();
    w.round(&a, &folder, 33_480, &[]);
    w.node.lock().unwrap().chain.push(close);
    empty_blocks(&w, 33_541, 31);
    let out = w.round(&a, &folder, 33_580, &[]);
    assert!(files(&folder, "-either-statement.json").len() == 1, "the control: B's close is in the folder: {out}");
}

/// A24D-1 on the other families: a position of both margins (183 bytes) and one of an option, each in the folder of A's
/// loop, B's false statement of no price on it followed and answered, and the position's own file written again.
#[test]
fn a24d_1_a_loop_follows_it_on_183_bytes_and_on_options() {
    for family in ["bilateral", "option"] {
        let w = world(&format!("follow-{family}"), "10", 33_500);
        w.standing();
        let (a, b) = (w.party(&w.a), w.party(&w.b));
        let m = kpf_protocol::cmarket::CMarket::decode(&kpf_protocol::error::from_hex(read(&w.market)["block"].as_str().unwrap()).unwrap()).unwrap();
        let t = BilateralTerms { t: kpf_protocol::cross::XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 }, market: m.id(), committee: m.committee_id, scale: SC, price_max: m.p.price_max, dispute_period: 600, bond_bps: 1_000 };
        let lo = BilateralOrder { tpl: t.hash(), owner: a, direction: 1, left: 10 * SC, price: 1_000_000_000, margin: 2_000_000_000, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
        let (on, hash, value, fields, kind) = if family == "bilateral" {
            let sh = BilateralOrder { owner: b, direction: 2, ..lo };
            let x = bilateral_match(&t, &lo, lo.value(), &sh, sh.value(), 10 * SC, 1_000_000_000).expect("a match").position.stamped(match_stamp(33_300, 33_300));
            let o = kpf_protocol::bilateral::BilateralObj::Position(x.clone());
            (Silent::of_bilateral(&x), o.hash(), x.pot() as u64, json!({ "kind": o.kind(), "bilateral": kpf_protocol::error::to_hex(&o.encode()) }), "bilateral-position")
        } else {
            let day = kpf_protocol::options::next_day_of(&m.id(), 40_000, kpf_protocol::options::DAY_DAA);
            let s = kpf_protocol::options::Series { terms: t, code: kpf_protocol::options::CALL, strike: 1_000_000_000, day };
            let lo = BilateralOrder { tpl: s.hash(), price: 50_000_000, margin: 520_000_000, ..lo };
            let sh = BilateralOrder { owner: b, direction: 2, margin: 1_000_000_000, ..lo };
            let x = kpf_protocol::options::option_match(&s, &lo, lo.value(), &sh, sh.value(), 10 * SC, 50_000_000, [33_300, 33_299]).expect("a match").position;
            let o = kpf_protocol::option_stmt::OptionObj::Position(x.clone());
            (Silent::of_option(&x), o.hash(), x.x.pot() as u64, json!({ "kind": o.kind(), "option": kpf_protocol::error::to_hex(&o.encode()) }), "option-position")
        };
        let (op, f) = w.stands(&format!("pos-{kind}.json"), &hash, value, fields);
        let folder = w.folder("a-loop", &f, 33_300);
        let who = w.a.clone();
        let run = |daa: u64| w.round(&who, &folder, daa, &["--submit"]);
        run(33_480);
        w.block(33_510, vec![w.silent_on(on, op, value)]);
        w.spoken();
        let out = w.until_answered(family, &run);
        assert!(!out.contains("moved to gone/"), "{family}: {out}");
        run(33_900);
        assert_eq!(files(&folder, &format!("{kind}.json")).len(), 1, "{family}: its position again: {:?}", files(&folder, ".json"));
    }
}

/// **A24D-2, closed.** B's false statement beside one of the attacker's own in one transaction, behind it and before it:
/// the members post for it, and the Executor's loop over the registry's folder rebuilds it, writes the note and answers.
#[test]
fn a24d_2_a_statement_of_no_price_beside_another_is_answered() {
    for way in ["behind", "before"] {
        let mut w = world(&format!("hidden-{way}"), "10", 33_500);
        w.standing();
        let folder = w.folder("registry", &w.pos.clone(), 33_300);
        w.executor(&folder, 33_480);
        let (t, _) = w.no_price(33_500);
        let decoy = Own::new().no_price(&w, &w.copy("KpfBiStateNoPrice"), 33_400);
        let z = if way == "behind" { beside(&decoy, &t) } else { beside(&t, &decoy) };
        assert_eq!(np::stated_in(&z).len(), 2);
        w.block(33_510, vec![z]);
        w.spoken();
        assert_eq!(posts(&w.submitted()).len(), 3, "{way}: each member posts once");
        assert!(posts(&w.submitted()).iter().all(|p| p.records.iter().all(|r| r.sp.t0 == 33_500)), "{way}: for B's time; the decoy names another market");
        w.until_answered(way, &|daa| w.executor(&folder, daa));
    }
}

/// **A24D-3, closed.** A disputes the price of B's right close, and in the same transaction the end of a statement of its
/// own, first or after: every member posts, as for the dispute alone.
#[test]
fn a24d_3_a_dispute_beside_another_is_posted_for() {
    let mut w = world("behind", "10", 33_500);
    let (a, copy, stmt) = (w.a.clone(), w.script("KpfStmtDisputePoint"), w.stmt.clone());
    let (d, _) = w.h.build(&a, &["statement", "dispute", "--lib-unchecked", "--registry-unchecked", "--statement", &stmt, "--point", "2", "--script", &copy]);
    let t = tx_in(&d);
    // The decoy: a close between keys of A's own, of another time, its end disputed. (Since decision 357 of
    // docs/DESIGN-STAKE-CAP.md a dispute of an end is posted for too, at the decoy's own time.)
    let mut own = Own::new();
    let (p, f) = (own.pos(), own.coin());
    let lib = w.lib_id();
    let (b, st, ..) = tb::bilateral_close(&lib, &p, &w.copy("KpfBiState"), 1, &[1_000_000_000], 33_400, Payer { funds: &f, change_to: own.me, rate: MIN_FEE_RATE }).expect("a close");
    let so = b.sign(&own.keys).unwrap().tx;
    let obj = OLive { s: st, value: so.outputs[0].value, id: so.outputs[0].covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: so.id(), index: 0 }, daa: 33_410 };
    let f = own.coin();
    let (b, _) = tb::bilateral_point(&lib, &obj, &w.copy("KpfStmtDisputePoint"), own.me, 0, Payer { funds: &f, change_to: own.me, rate: MIN_FEE_RATE }).expect("a dispute");
    let decoy = b.sign(&own.keys).unwrap().tx;
    for m in &w.members {
        w.sign(m, 33_520);
    }
    for (m, z) in w.members.iter().zip([beside(&decoy, &t), beside(&t, &decoy), t.clone()]) {
        w.block(33_530, vec![z]);
        let out = w.answer(m, 33_540, &[]);
        assert!(out.contains("price post: 1 record(s), DAA 33500"), "it is posted for: {out}");
        w.node.lock().unwrap().chain.pop();
    }
}

/// **A24D-4, closed.** A statement of no price is posted for while it stands, once; answered, never again; one that stands
/// though the members' posts answer it is posted for no more; and one whose quorum's posts did not come is posted for
/// again at the next time every member takes, not at every grid time.
#[test]
fn a24d_4_a_statement_of_no_price_is_posted_for_once_while_it_stands() {
    let mut w = world("budget", "10", 33_500);
    w.standing();
    let folder = w.folder("registry", &w.pos.clone(), 33_300);
    w.executor(&folder, 33_480);
    let (t, _) = w.no_price(33_500);
    w.block(33_510, vec![t.clone()]);
    let m0 = w.members[0].clone();
    let count = |w: &W| posts(&w.submitted()).len();
    // One member's post alone is no quorum. In the statement's time it is not repeated; past it, once a stretch of 1,800
    // DAA (the epoch table of 33,000 to 36,000 serves).
    w.sign(&m0, 33_520);
    assert!(w.answer(&m0, 33_530, &[]).contains("price post: 1 record(s), DAA 33500"));
    w.mine(33_535);
    for daa in [33_620, 33_720, 34_000] {
        w.sign(&m0, daa);
        let out = w.answer(&m0, daa + 5, &[]);
        assert!(out.contains("posted already"), "at {daa}: {out}");
    }
    assert_eq!(count(&w), 1);
    // The others speak: the quorum's posts answer it, and nobody posts more, though it stands still.
    for m in &w.members[1..] {
        w.sign(m, 33_520);
        assert!(w.answer(m, 34_020, &[]).contains("price post: 1 record(s), DAA 33500"));
    }
    w.mine(34_030);
    assert_eq!(count(&w), 3);
    for m in &w.members {
        w.sign(m, 35_420);
        let out = w.answer(m, 35_430, &[]);
        assert!(out.contains("reach the quorum and answer it: no post more for it") && !out.contains("price post"), "{out}");
    }
    // Answered (the test puts the answer's place: the statement's output spent): it is gone from what the member reads.
    let copy = w.copy("KpfBiAnswerNoPrice");
    let mut spend = t.clone();
    spend.inputs.truncate(1);
    spend.outputs.truncate(1);
    spend.inputs[0].previous_outpoint = TransactionOutpoint { transaction_id: t.id(), index: 0 };
    spend.outputs[0] = TransactionOutput { value: 1, script_public_key: kpf_protocol::tx::p2pk_spk(&w.party(&w.a)), covenant: None };
    spend.finalize();
    w.block(35_435, vec![spend]);
    for k in 0..5u64 {
        w.sign(&m0, 35_520 + 100 * k);
        let out = w.answer(&m0, 35_525 + 100 * k, &[]);
        assert!(!out.contains("statement of no price") && !out.contains("price post"), "ended, it asks nothing: {out}");
    }
    assert_eq!(count(&w), 3);
    let _ = copy;
}

/// A24D-4: the quorum's posts did not come: the same member posts again at the next multiple of 1,800 DAA it keeps, and in
/// the stretch after it at the next, never in between.
#[test]
fn a24d_4_without_a_quorum_it_is_posted_for_again_at_the_next_common_time() {
    let mut w = world("again", "10", 33_500);
    w.standing();
    let (t, _) = w.no_price(33_500);
    w.block(33_510, vec![t]);
    let m0 = w.members[0].clone();
    let mut said = vec![];
    // (Signing 34,200 and 36,000, multiples of 1,800, among other grid times.)
    for daa in [33_520, 34_220, 35_320, 35_420, 35_920] {
        w.sign(&m0, daa);
        let out = w.answer(&m0, daa + 5, &[]);
        w.mine(daa + 8);
        said.extend(out.lines().filter(|l| l.contains("== price post")).map(|l| l.rsplit(' ').next().unwrap().to_string()));
    }
    assert_eq!(said, ["33500", "34200"], "its own time, then the common one, and none in between");
}

/// A24D-4: the two purses. The silence's spent, a statement of no price is not posted for, and a dispute's price is, as
/// if nothing had been spent; and a post for a dispute takes nothing of the silence's.
#[test]
fn a24d_4_statements_of_no_price_spend_nothing_of_the_disputes_share() {
    let mut w = world("purses", "10", 33_500);
    let close = w.node.lock().unwrap().chain.pop().unwrap();
    let (t, _) = w.no_price(33_500);
    w.block(33_510, vec![t]);
    let m0 = w.members[0].clone();
    w.sign(&m0, 33_520);
    w.answer(&m0, 33_530, &[]);
    let j = std::fs::read_to_string(format!("{m0}.posted.jsonl")).unwrap();
    let one: Value = serde_json::from_str(j.lines().next().unwrap()).unwrap();
    assert_eq!(one["for"], json!("silence"));
    let fee = one["fee"].as_u64().unwrap();
    // A second member, whose quarter of the budget holds no post, and whose three quarters hold one.
    let m1 = w.members[1].clone();
    let max = format!("{:.8}", (fee * 2) as f64 / 1e8);
    w.sign(&m1, 33_520);
    let out = w.answer(&m1, 33_530, &["--post-max", &max]);
    assert!(out.contains("NOT POSTED") && out.contains("for the statements of no price") && out.contains("beyond --post-max"), "{out}");
    // The world with B's close in its place: a dispute of it, posted for out of the disputes' purse.
    w.node.lock().unwrap().chain.pop();
    w.node.lock().unwrap().chain.push(close);
    let a = w.a.clone();
    w.disputed(&a);
    let out = w.answer(&m1, 33_540, &["--post-max", &max]);
    assert!(out.contains("price post: 1 record(s), DAA 33500"), "{out}");
}

/// Found in closing these: a stranger pays a member a coin with a post's payload that says another price of the member's
/// key at the disputed time, its signature nobody's. The member took it for its own, and held its price back as a second
/// one ("proof against the member"): a dispute answered by nobody for the price of a coin. It reads the signature now.
#[test]
fn a_forged_post_paid_to_a_member_silences_nobody() {
    let mut w = world("forged", "10", 33_500);
    let a = w.a.clone();
    w.disputed(&a);
    let m = w.members[0].clone();
    let key = w.party(&m);
    let sp = kpf_protocol::committee::SignedPrice { key, t0: 33_500, price: 900_000_000, sig: [7; 64] };
    let forged = Post { committee: w.committee_id(), records: vec![kpf_protocol::post::Record { market: w.market_id(), sp }] };
    let mut t = w.stmt_tx.clone();
    t.inputs.truncate(1);
    t.inputs[0].previous_outpoint = TransactionOutpoint { transaction_id: Hash::from_bytes([0x9a; 32]), index: 0 };
    t.outputs = vec![TransactionOutput { value: KAS / 5, script_public_key: kpf_protocol::tx::p2pk_spk(&key), covenant: None }];
    t.payload = forged.payload();
    t.finalize();
    w.block(33_531, vec![t]);
    w.sign(&m, 33_520);
    let out = w.answer(&m, 33_540, &[]);
    assert!(out.contains("price post: 1 record(s), DAA 33500") && !out.contains("this key published"), "{out}");
}

/// **A24D-5, closed.** Six hundred statements of anybody's on other positions, through a copy of the same script, after
/// B's: more than a round reads. The member says it is behind, keeps its place (each round here is a process of its
/// own), reads on, the oldest first, and posts for B's.
#[test]
fn a24d_5_no_number_of_transactions_hides_a_statement() {
    let mut w = world("flood", "10", 33_500);
    w.standing();
    let (t, _) = w.no_price(33_500);
    let mut own = Own::new();
    // (B's on one copy, the others on another, and more of them before it than a round reads: the oldest first.)
    let (mut copy, mut all) = (w.copy("KpfBiStateNoPrice"), vec![]);
    for k in 0..600 {
        let x = own.no_price(&w, &copy, 33_400);
        copy = LibScript { op: TransactionOutpoint { transaction_id: x.id(), index: 1 }, value: x.outputs[1].value, daa: 33_405, ..copy };
        assert!(k > 0 || x.outputs[1].covenant.is_some());
        all.push(x);
    }
    w.block(33_405, all);
    w.block(33_510, vec![t.clone()]);
    let m = w.members[1].clone();
    w.sign(&m, 33_520);
    let (mut rounds, mut out) = (0, String::new());
    while rounds < 12 {
        rounds += 1;
        out = w.answer(&m, 33_530 + 10 * rounds, &[]);
        if out.contains("price post") {
            break;
        }
        assert!(out.contains("BEHIND:") && out.contains("read on next round, the oldest first"), "round {rounds}: behind, and says so: {out}");
    }
    println!("read and posted for in round {rounds}");
    assert!(rounds > 1, "more than a round reads");
    assert!(out.contains(&format!("the statement of no price {} (t0 33500): its post is of DAA 33500", &t.id().to_string()[..16])) && out.contains("price post: 1 record(s), DAA 33500"), "{out}");
    assert!(!out.contains("BEHIND:"), "caught up: {out}");
}

/// The covenant id of the outputs of `t` that carry one, all by the input `auth`, written into them.
fn bound_again(t: &mut Transaction, auth: u16) -> Hash {
    let bare: Vec<(u32, TransactionOutput)> = t.outputs.iter().enumerate().filter(|(_, o)| o.covenant.is_some()).map(|(i, o)| (i as u32, TransactionOutput { covenant: None, ..o.clone() })).collect();
    let id = kaspa_consensus_core::hashing::covenant_id::covenant_id(t.inputs[auth as usize].previous_outpoint, bare.iter().map(|(i, o)| (*i, o)).collect::<Vec<_>>().into_iter());
    for o in t.outputs.iter_mut().filter(|o| o.covenant.is_some()) {
        o.covenant = Some(CovenantBinding { authorizing_input: auth, covenant_id: id });
    }
    t.finalize();
    id
}

/// **A24D-6, closed.** A library whose genesis also wrote a coin of the attacker's under its id: whoever spends it can take
/// every object of the library. `order place --anchor FILE --registry FILE` with no `--lib` took the library's id from
/// the anchor's file; it is refused, as is that library's genesis given to `--lib`. And a market's file that says nothing
/// of how its committee began is refused by an order and by a reserve. Each is taken only where its flag says that the
/// user checked it, with a warning.
#[test]
fn a24d_6_no_order_goes_into_a_false_library_or_a_market_of_an_unproved_committee() {
    let mut w = world("falselib", "10", 33_500);
    let thief = kpf_cli::keys::party(&w.outsider, Network::Testnet10).unwrap();
    let (g0, r0) = (tx_file(&w.lib.genesis), tx_file(&w.lib.registry));
    let old = w.lib_id();
    let auth = g0.outputs.iter().find_map(|o| o.covenant).unwrap();
    let mut g = g0.clone();
    g.outputs.push(TransactionOutput { value: 100 * KAS, script_public_key: kpf_protocol::tx::p2pk_spk(&thief), covenant: Some(auth) });
    let lib = bound_again(&mut g, auth.authorizing_input).as_bytes();
    let gf = w.h.p("false-genesis-tx.json");
    std::fs::write(&gf, json!({ "transaction": kpf_protocol::tx::rpc_json(&g) }).to_string()).unwrap();
    // Its registry, of anchors of it alone.
    let mut r = r0.clone();
    let ra = r0.outputs.iter().find_map(|o| o.covenant).unwrap();
    for o in r.outputs.iter_mut().filter(|o| o.covenant.is_some()) {
        o.script_public_key = tb::anchor_bilateral_spk(&lib);
    }
    let rid = bound_again(&mut r, ra.authorizing_input);
    let rf = w.h.p("false-registry-tx.json");
    std::fs::write(&rf, json!({ "transaction": kpf_protocol::tx::rpc_json(&r) }).to_string()).unwrap();
    // The files of an anchor and of a copy, as the tool writes them, of the false library.
    let hx = |b: &[u8; 32]| kpf_protocol::error::to_hex(b);
    let turned = |from: &str, to: &str| {
        let s = std::fs::read_to_string(from).unwrap().replace(&hx(&old), &hx(&lib)).replace(&ra.covenant_id.to_string(), &rid.to_string()).replace(&g0.id().to_string(), &g.id().to_string()).replace(&r0.id().to_string(), &r.id().to_string());
        std::fs::write(to, s).unwrap();
    };
    let (af, sf) = (w.h.p("false-anchor.json"), w.h.p("false-script.json"));
    turned(&w.lib.anchors[3], &af);
    turned(&w.script("KpfOrderPlace"), &sf);
    // A market's file without its committee's genesis facts.
    let mut m = read(&w.market);
    m.as_object_mut().unwrap().remove("committee");
    let mf = w.h.p("market-bare.json");
    std::fs::write(&mf, m.to_string()).unwrap();
    assert!(!w.h.run(&["market", "check", "--market", &mf]).0, "`market check` refuses the market");
    let (ok, _, err) = w.h.run(&["library", "check", "--lib", &gf]);
    assert!(!ok && err.contains("Either whoever can spend it can take every object of this library"), "`library check` refuses the library: {err}");
    let b = w.b.clone();
    let good = w.market.clone();
    let place = |market: &str, more: &[&str]| -> Vec<String> {
        let mut v: Vec<String> = ["order", "place", "--direction", "short", "--market", market, "--units", "10", "--price", "10", "--margin", "20", "--anchor", &af, "--registry", &rf, "--script", &sf, "--funder", &b].iter().map(|x| x.to_string()).collect();
        v.extend(more.iter().map(|x| x.to_string()));
        v
    };
    let fund = w.h.funding_at(100_000, 0);
    let out_dir = w.h.p("refused");
    let run = |v: &[String]| {
        let mut a: Vec<&str> = v.iter().map(String::as_str).collect();
        a.extend(["--funding", &fund, "--out-dir", &out_dir]);
        w.h.run(&a)
    };
    let (ok, _, err) = run(&place(&good, &[]));
    assert!(!ok && err.contains("REFUSED: your margin goes into the library the anchor's file names, and nobody read its genesis") && err.contains("--lib GENESIS-tx.json"), "{err}");
    let (ok, _, err) = run(&place(&good, &["--lib", &gf]));
    assert!(!ok && err.contains("can take every object of this library"), "{err}");
    let (ok, _, err) = run(&place(&mf, &["--lib-unchecked"]));
    assert!(!ok && err.contains("carries no genesis facts of its committee") && err.contains("--market-unchecked"), "{err}");
    let (ok, _, err) = run(&["reserve", "open", "--form", "bilateral", "--market", &mf, "--held", "300", "--lib", &w.lib.genesis, "--anchor", &w.lib.anchors[3], "--registry", &w.lib.registry, "--script", &w.script("KpfResOpenBilateral"), "--funder", &b].map(String::from));
    assert!(!ok && err.contains("carries no genesis facts of its committee"), "{err}");
    assert!(files(&format!("{out_dir}/dry-run"), "-tx.json").is_empty(), "nothing built");
    // Said by the user to be checked: taken, and said.
    let (ok, out, err) = run(&place(&mf, &["--lib-unchecked", "--market-unchecked"]));
    assert!(ok && out.contains("of the anchor's file was NOT checked (--lib-unchecked)") && out.contains("(--market-unchecked)"), "{err}{out}");
}

/// docs/LIVE-61.md, finding 7: the same command sent twice builds the same transaction. The second says that it was sent
/// already, waiting or landed, and sends nothing.
#[test]
fn the_same_command_twice_says_that_it_was_already_sent() {
    let w = world("twice", "10", 33_500);
    w.standing();
    w.at(33_502);
    let (b, s, out) = (w.b.clone(), w.script("KpfBiStateNoPriceBehind"), w.h.p("sent"));
    let args = ["position", "no-price", "--position", &w.pos, "--side", "b", "--t0", "33500", "--script", &s, "--force", "--funder", &b, "--funding", &w.coins, "--out-dir", &out, "--node", &w.url, "--submit"];
    let first = w.h.ok(&args);
    assert!(first.contains("SUBMITTED: node accepted"), "{first}");
    let again = w.h.ok(&args);
    assert!(again.contains("ALREADY SENT: the transaction") && again.contains("nothing new was sent") && !again.contains("SUBMITTED"), "{again}");
    assert_eq!(w.submitted().len(), 1);
    let t = w.submitted()[0].clone();
    w.mine(33_505);
    // Landed: the transaction itself, sent by hand from its file.
    let f = files(&out, "-tx.json").pop().expect("its file");
    let (ok, o, err) = w.h.run(&["node", "submit", "--tx", &f, "--node", &w.url]);
    assert!(!ok && err.contains("ALREADY SENT: the transaction") && err.contains("landed at DAA 33505") && !o.contains("SUBMITTED"), "{o}{err}");
    assert!(w.submitted().iter().all(|x| x.id() == t.id()));
}
