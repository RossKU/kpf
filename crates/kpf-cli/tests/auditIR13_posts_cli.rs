//! Review IR13 (docs/audit/REVIEW-IR13-posts-and-price-lapse.md): form P and P_PRICE at the command line, the attacks.
//!
//! Each test PASSES BY SHOWING THE DEFECT: it asserts what the tool does today, which is the finding. Where the tool is
//! corrected, the assertions marked "THE DEFECT" turn.
//!
//! The world and the node are those of `posts_cli.rs` (copied: a test file is its own crate): a committee of three
//! members (30, 22 and 15 KAS) rolled into [33,000, 36,000), its market, a library, A's reserve behind a long leg against
//! B in the position, B's close at a price of the time `t0`; a websocket node on this machine that answers from the
//! world's transactions and holds what the commands send as waiting until the test puts it in a block. The node does not
//! run scripts or check signatures: a transaction the test makes stands for one its sender signs.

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
            "submitTransaction" => {
                let t = kpf_protocol::tx::tx_from_rpc_json(&p["transaction"]).map_err(|e| e.to_string())?;
                let id = t.id().to_string();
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
        let dir = std::env::temp_dir().join(format!("kpf-ir13-{tag}-{}", std::process::id()));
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
/// after the roll to 33,000, a stranger tops member 2 up by 1 KAS (`member top-up`: anyone may, `KpfCommittee.topUp`)
/// and the committee is rolled to 36,000; its tables then serve [33,000, 39,000) with member 2 at 16 KAS. The files the
/// members and the loops are given (`committee`, `table`) stay those of the roll to 33,000; the newer are `newer`.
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
    t0: u64,
    coins: String,
    /// With `topped`: the committee and the epoch table the roll to 36,000 wrote.
    newer: Option<(String, String)>,
}

fn world(tag: &str, price: &str, t0: u64) -> W {
    world_with(tag, price, t0, false)
}

fn world_with(tag: &str, price: &str, t0: u64, topped: bool) -> W {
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
    let newer = if topped {
        let (d, _) = h.build(&stranger, &["member", "top-up", "--committee", &committee, "--genesis", &committee_file, "--member", "2", "--amount", "1"]);
        fake.block(33_060, vec![tx_in(&d)]);
        let c2 = h.obj(&d, "committee", 33_060);
        let (d, _) = h.build(&funder, &["committee", "roll", "--committee", &c2, "--daa", "36000"]);
        fake.block(36_000, vec![tx_in(&d)]);
        Some((h.obj(&d, "committee", 36_000), h.obj(&d, "epoch table", 36_000)))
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
    let (d, _) = h.build(&a, &["order", "place", "--reserve", &ra, "--direction", "long", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlaceBehind")]);
    let mut txs = vec![tx_in(&d)];
    let long = h.obj(&d, "either-order", 33_200);
    let (d, _) = h.build(&b, &["order", "place", "--takes-behind", "--margin", "20", "--direction", "short", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[2], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &s(&h, "KpfOrderPlaceBehind")]);
    txs.push(tx_in(&d));
    fake.block(33_200, txs);
    let short = h.obj(&d, "either-order", 33_200);
    let takes = h.objs(&lib.dir, "script-KpfResTakeLeg", 30_050);
    let (d, _) = h.build(&funder, &["order", "match", "--long", &long, "--short", &short, "--reserve", &ra, "--take", &takes[0], "--script", &s(&h, "KpfOrderMatchBehind")]);
    fake.block(33_300, vec![tx_in(&d)]);
    let pos = h.obj(&d, "either-position", 33_300);
    let t = t0.to_string();
    let (d, _) = h.build(&b, &["position", "close", "--position", &pos, "--side", "b", "--price", price, "--t0", &t, "--script", &s(&h, "KpfBiStateBehind")]);
    fake.block(t0 + 10, vec![tx_in(&d)]);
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
    W { h, node, url, funder, a, b, stranger, members, outsider, committee, table, market, lib, stmt, t0, coins, newer }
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
        let copy = self.script("KpfStmtDisputePoint");
        let stmt = self.stmt.clone();
        let (d, _) = self.h.build(who, &["statement", "dispute", "--statement", &stmt, "--point", "2", "--script", &copy]);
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
        let (d, _) = self.h.build(who, &["statement", "dispute", "--statement", &stmt, "--point", "2", "--script", &copy]);
        let mut t = tx_in(&d);
        t.payload = payload;
        t.finalize();
        self.block(self.t0 + 30, vec![t.clone()]);
        let f = self.h.obj(&d, "either-pointed", self.t0 + 30);
        let mut v = read(&f);
        v["outpoint"]["transactionId"] = json!(t.id().to_string());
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
/// happens (testnet-10 adds about ten blocks a second; a reader's log begins `BEGIN_BACK`, thirty, selected parents
/// behind the sink).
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

/// IR13-1 (high). A reader's log of the chain begins thirty selected parents behind the node's sink the first time it
/// is needed (`ChainLog::begin`), and a transaction is read only from a block of that log (`posts::body`), even where its
/// output still stands at the address read. A loop reads posts only while a price is disputed in its folder
/// (`posts_pass`), so the log of the loop that should write the note begins when that loop first sees the dispute.
///
/// B's right close is disputed by a stranger; the three members post (in a block at 33,545). The chain then grows by 31
/// blocks (a few seconds on testnet-10). B's loop begun before the posts (a round at 33,535) reads them and writes the
/// note; the same loop begun after them (a fresh folder at 33,580) reads none of the three, writes no note, and writes
/// the legs again for a dispute that carries them (it cannot read the dispute either); `price posts` by hand reads none,
/// though every post's change still stands at its member's address (docs/RESEARCH-COMMITTEE-ONCHAIN.md 9.2 b says a
/// reader "reads it only where its coin still stands at its address": it does not).
#[test]
fn ir13_1_a_reader_begun_after_the_posts_landed_reads_none() {
    let mut w = world("late", "10", 33_500);
    let stranger = w.stranger.clone();
    let (_, pointed) = w.disputed(&stranger);
    // B's loop that saw the dispute early: its log begins at 33,535.
    let early = w.folder("b-early", &pointed, 33_530);
    let out = w.round(&w.b, &early, 33_535, &[]);
    assert!(out.contains("0 of the 3 member(s)"), "nothing posted yet: {out}");
    for m in &w.members {
        w.sign(m, 33_520);
        let out = w.answer(m, 33_540, &[]);
        assert!(out.contains("price post: 1 record(s), DAA 33500") && out.contains("SUBMITTED"), "{out}");
    }
    w.mine(33_545);
    let sent: Vec<Transaction> = w.submitted().into_iter().filter(|t| post_of(t).is_some()).collect();
    assert_eq!(sent.len(), 3);
    empty_blocks(&w, 33_546, 31);
    // The posts' changes stand at the members' addresses (nothing spent them).
    let outs = w.node.lock().unwrap().outputs();
    assert!(sent.iter().all(|t| outs.contains_key(&(t.id().to_string(), 0))), "every post's coin still stands");
    // The loop begun early reads them on from its log, and writes the note.
    let out = w.round(&w.b, &early, 33_580, &["--submit"]);
    assert!(out.contains("3 of the 3 member(s)") && out.contains("price write: the committee's price of the market"), "{out}");
    assert_eq!(files(&early, "-note.json").len(), 1, "{out}");
    // THE DEFECT: the same loop begun after the posts landed (a fresh folder) reads none of them and writes no note.
    let late = w.folder("b-late", &pointed, 33_530);
    let out = w.round(&w.b, &late, 33_580, &[]);
    assert!(out.contains("0 of the 3 member(s)"), "THE DEFECT: the posts landed before its log began are not read: {out}");
    assert!(files(&late, "-note.json").is_empty(), "{out}");
    // (It cannot read the dispute's own transaction either, and writes the position's legs again, though the dispute
    // carries them.)
    assert!(out.contains("carries no legs of its position: they are written at the address of side B"), "{out}");
    // THE DEFECT, by hand: `price posts` and `price write --from-chain` with a fresh folder read no post.
    let out = w.h.ok(&["price", "posts", "--market", &w.market, "--t0", "33500", "--epoch-table", &w.table, "--node", &w.url, "--dir", &w.h.p("reader-late")]);
    assert!(out.contains("0 post(s) of them read") && out.contains("no price:"), "THE DEFECT: {out}");
    let (ok, _, err) = w.h.run(&["price", "write", "--from-chain", "--market", &w.market, "--lib", &w.lib.genesis, "--t0", "33500", "--epoch-table", &w.table, "--node", &w.url, "--dir", &w.h.p("writer-late"), "--funder", &w.funder, "--funding", &w.coins, "--out-dir", &w.h.p("writer-late.out")]);
    assert!(!ok && err.contains("no price from the posts"), "THE DEFECT: {err}");
}

/// IR13-1 (high), the member's side. A member whose `--answer` loop begins (or begins again with a log older than
/// `KEEP_DAA`) after a dispute landed never sees that dispute: `disputes_of` reads a dispute only from a block of its
/// log. Members 1 and 2 post (37 KAS of the 45 a price needs); member 0, which kept its signature of 33,500, starts its
/// answer loop 31 blocks after the dispute landed and says nothing of it; A's loop reads two posts and no quorum.
#[test]
fn ir13_1_a_member_started_after_the_dispute_landed_never_sees_it() {
    let mut w = world("latemember", "7", 33_500);
    let a = w.a.clone();
    let (_, pointed) = w.disputed(&a);
    let wa = w.folder("a-loop", &pointed, 33_530);
    w.round(&w.a, &wa, 33_535, &[]);
    for m in &w.members {
        w.sign(m, 33_520);
    }
    for m in &w.members[1..] {
        let out = w.answer(m, 33_540, &[]);
        assert!(out.contains("price post: 1 record(s), DAA 33500"), "{out}");
    }
    w.mine(33_545);
    empty_blocks(&w, 33_546, 31);
    // THE DEFECT: member 0's loop, begun at 33,580, holds its kept signature of 33,500 and reads no dispute.
    let out = w.answer(&w.members[0], 33_580, &[]);
    assert!(!out.contains("price post") && !out.contains("the dispute "), "THE DEFECT: the dispute landed before its log began is not seen: {out}");
    assert_eq!(posts(&w.submitted()).len(), 2);
    let out = w.round(&w.a, &wa, 33_590, &[]);
    assert!(out.contains("2 of the 3 member(s)") && out.contains("reach no quorum"), "{out}");
}

/// IR13-2 (high). Anyone tops a member up by 1 KAS (`member top-up`, `KpfCommittee.topUp`: no key, at least 1 KAS);
/// from the next roll the epoch tables carry the new weights. A member's loop and a writer's loop find the epoch table
/// of a time only among the tables given and the tables of the same member table at the node (`posts::table_for`), and
/// a member's roll only from the committee's file or rolls of it (`committee_live`). So after the stranger's top-up and
/// the roll to 36,000, every member's loop given the files it began with posts nothing for 36,100 and cannot roll,
/// and B's loop reads no post; given the newer table, the same member posts.
#[test]
fn ir13_2_a_top_up_by_anyone_stops_the_posts_until_every_loop_is_given_new_files() {
    let mut w = world_with("topup", "10", 36_100, true);
    let (_, newer_table) = w.newer.clone().expect("the roll after the top-up");
    let stranger = w.stranger.clone();
    let (_, pointed) = w.disputed(&stranger);
    for m in &w.members {
        w.sign(m, 36_120);
    }
    // THE DEFECT: each member's loop with the files it was started with.
    for m in &w.members {
        let out = w.answer(m, 36_140, &["--committee", &w.committee]);
        assert!(out.contains("not posted for DAA 36100: no epoch table of the committee covers DAA 36100 at the node"), "THE DEFECT: {out}");
        assert!(out.contains("NOT ROLLED") && out.contains("give its newest file"), "{out}");
        assert!(!out.contains("== price post"), "{out}");
    }
    assert!(posts(&w.submitted()).is_empty());
    // The writer's side: B's loop with the table it was given reads nothing.
    let wb = w.folder("b-loop", &pointed, 36_130);
    let out = w.round(&w.b, &wb, 36_150, &[]);
    assert!(out.contains("the members' posts of the market") && out.contains("were not read: no epoch table of the committee covers DAA 36100 at the node"), "THE DEFECT: {out}");
    // Given the newer table, member 0 posts at once: the files, not the members, were the gap.
    let out = w.answer(&w.members[0], 36_160, &["--epoch-table", &newer_table]);
    assert!(out.contains("price post: 1 record(s), DAA 36100"), "{out}");
}

/// IR13-3 (high). The members read a hint-less dispute's market from the position's legs at a side's address, found by
/// a walk from the coins at the two sides' addresses that reads `WALK_MAX` (48) transactions a key at the most, 96 for
/// the two, the largest id first and each coin's spends depth first (`posts::txs_at`). Side A, the griefer, disputes
/// B's right close with no hint; B's loop writes the legs at B's address, as built. A then lands 96 transactions of its
/// own at its own address, a chain whose last id sorts above the legs' transaction: the walk spends its 96 steps on A's
/// chain and never reads B's legs. The members post nothing; no note is written; the right close lapses at P_PRICE.
/// What A's chain costs: 96 times the fee of a self-transfer of one input and one output (measured below).
#[test]
fn ir13_3_a_side_fills_the_walk_with_its_own_transactions_and_the_legs_are_never_read() {
    let mut w = world("pad", "10", 33_500);
    let a = w.a.clone();
    let (dtx, pointed) = w.disputed_with(&a, vec![]);
    assert!(dtx.payload.is_empty(), "no hint, no legs");
    // The members' loops run from before (their logs begin here): no legs yet, no post, as built.
    for m in &w.members {
        w.sign(m, 33_520);
        let out = w.answer(m, 33_540, &[]);
        assert!(out.contains("carries no hint, and its market is not read yet: no legs of the position are published yet") && !out.contains("== price post"), "{out}");
    }
    let wb = w.folder("b-loop", &pointed, 33_530);
    let out = w.round(&w.b, &wb, 33_550, &["--submit"]);
    assert!(out.contains("== price legs: a position's legs for the members"), "B's loop writes the legs, as built: {out}");
    w.mine(33_552);
    let legs_tx = w.submitted().into_iter().find(|t| t.payload.starts_with(kpf_protocol::post::LEGS_TAG)).expect("the legs' transaction");
    let legs_id = legs_tx.id().to_string();
    // A's chain: a self-transfer of A's key (one input, its change back to A), as A signs it; then 95 more, each
    // spending the one before, each in a block of its own; the last one's id made to sort above the legs' (A varies
    // its payload until it does: a few tries; a griefer that builds the chain first aims at an id beginning ffff).
    let akp = keypair(&a);
    let akey = akp.x_only_public_key().0.serialize();
    let coin = kpf_protocol::tx::KeyUtxo { outpoint: kaspa_consensus_core::tx::TransactionOutpoint { transaction_id: kaspa_consensus_core::tx::TransactionId::from_bytes([0xa7; 32]), index: 0 }, amount: 10 * KAS, daa: 33_500, key: akey };
    let pad = |n: u64| kpf_protocol::post::Legs { fixed: [0x11; 32], legs: vec![n.to_le_bytes().to_vec()] };
    let mut ks = kpf_protocol::tx::KeySet::new();
    ks.add_keypair(akp);
    let one = kpf_protocol::post::legs_tx(&coin, &akey, &pad(0), kpf_protocol::tx::MIN_FEE_RATE).unwrap().sign(&ks).unwrap();
    assert_eq!((one.tx.inputs.len(), one.tx.outputs.len()), (1, 1));
    assert_eq!(one.tx.outputs[0].script_public_key, kpf_protocol::tx::p2pk_spk(&akey), "its change at A's address");
    let fee = one.fee;
    let mut chain: Vec<Transaction> = vec![];
    for k in 0..96u64 {
        let mut t = one.tx.clone();
        if let Some(p) = chain.last() {
            t.inputs[0].previous_outpoint = kaspa_consensus_core::tx::TransactionOutpoint { transaction_id: p.id(), index: 0 };
        }
        t.payload = pad(k).payload();
        t.finalize();
        chain.push(t);
    }
    let mut nonce = 1_000u64;
    while chain[95].id().to_string() <= legs_id {
        nonce += 1;
        let mut t = chain[95].clone();
        t.payload = pad(nonce).payload();
        t.finalize();
        chain[95] = t;
    }
    for (k, t) in chain.iter().enumerate() {
        w.block(33_560 + k as u64, vec![t.clone()]);
    }
    // (m) What the chain cost A: 96 fees of a self-transfer at the relay floor.
    println!("a self-transfer of A: {fee} sompi; 96 of them: {} sompi", 96 * fee);
    assert!(96 * fee < 20_000_000, "under 0.2 KAS: {}", 96 * fee);
    // THE DEFECT: the members read no legs and post nothing.
    for m in &w.members {
        let out = w.answer(m, 33_700, &[]);
        assert!(out.contains("carries no hint, and its market is not read yet: no legs of the position are published yet") && !out.contains("== price post"), "THE DEFECT: {out}");
    }
    let out = w.round(&w.b, &wb, 33_710, &["--submit"]);
    assert!(out.contains("0 of the 3 member(s)") && !out.contains("== price legs"), "no note, and the legs are not written again: {out}");
    // The right close lapses P_PRICE after the dispute: its position again, the close undone.
    let out = w.round(&w.b, &wb, 35_931, &[]);
    assert!(out.contains("lapse: nobody answered the point 2"), "{out}");
}

/// IR13-4 (medium). Where the statement's legs are not read (no legs published: a hint-less or wrongly hinted dispute
/// on a position whose sides publish nothing), the members take the market of the dispute's hint, believed only of the
/// dispute's own time. A griefer's dispute of B's close, a statement of market X, carries a hint naming market Y of the
/// same committee: Y's members post their prices of Y at 33,500, from the budget of their key (`--post-max`, one for all
/// the markets a key serves); X's members post nothing. What one such post costs a member is read from its journal.
#[test]
fn ir13_4_a_hint_naming_another_market_makes_its_members_post() {
    let mut w = world("hint", "10", 33_500);
    let feed2 = w.h.p("feed2.txt");
    std::fs::write(&feed2, FEED.replace("example underlying", "another underlying")).unwrap();
    let y = w.h.p("market-y.json");
    w.h.ok(&["market", "create", "--committee", &w.h.p("committee.json"), "--feed", &feed2, "--out", &y]);
    let yid = kpf_protocol::error::hex32(read(&y)["id"].as_str().unwrap()).unwrap();
    assert_ne!(yid, w.market_id());
    let stranger = w.stranger.clone();
    let (_, _) = w.disputed_with(&stranger, Ask { committee: w.committee_id(), market: yid, t0: 33_500 }.payload());
    let m0 = w.members[0].clone();
    let dy = format!("{m0}.y.dir");
    std::fs::create_dir_all(&dy).unwrap();
    w.h.ok(&["member", "run", "--once", "--daa", "33520", "--price", "7", "--market", &y, "--key", &m0, "--dir", &dy]);
    w.at(33_540);
    let o = format!("{m0}.y.out");
    let out = w.h.ok(&["member", "run", "--answer", "--once", "--daa", "33540", "--node", &w.url, "--lib", &w.lib.genesis, "--epoch-table", &w.table, "--price", "7", "--market", &y, "--key", &m0, "--dir", &dy, "--submit", "--out-dir", &o]);
    // THE DEFECT: Y's member posts its price of Y for a dispute of a statement of X.
    assert!(out.contains("is taken from its hint alone: the statement's legs are not read (no legs of the position are published yet"), "{out}");
    assert!(out.contains("price post: 1 record(s), DAA 33500") && out.contains("SUBMITTED"), "THE DEFECT: {out}");
    let p = posts(&w.submitted());
    assert_eq!((p.len(), p[0].records[0].market), (1, yid), "a post of market Y");
    // X's members (the statement's market) post nothing for it.
    w.sign(&w.members[1], 33_520);
    let out = w.answer(&w.members[1], 33_541, &[]);
    assert!(!out.contains("== price post"), "{out}");
    // (m) What the post cost member 0, from its journal; the posts its default budget of 1 KAS a day pays.
    let j = std::fs::read_to_string(format!("{m0}.posted.jsonl")).unwrap();
    let fee: u64 = j.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).filter_map(|v| v["fee"].as_u64()).sum();
    println!("a post of one record: {fee} sompi; the default budget pays {} a day", KAS / fee);
    assert!(fee > 0 && KAS / fee >= 250, "{fee}");
}
