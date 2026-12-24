//! Review IR13 (docs/audit/REVIEW-IR13-posts-and-price-lapse.md): form P and P_PRICE at the command line, the attacks.
//!
//! The review's tests showed the defects; the tool corrected (docs/RESEARCH-COMMITTEE-ONCHAIN.md, "As built, the
//! corrections of review IR13"), each now holds the corrected behaviour, at the assertions marked "THE CORRECTION".
//!
//! The world and the node are those of `posts_cli.rs` (copied: a test file is its own crate): a committee of three
//! members (30, 22 and 15 KAS) rolled into [33,000, 36,000), its market, a library, A's reserve behind a long leg against
//! B in the position, B's close at a price of the time `t0`; a websocket node on this machine that answers from the
//! world's transactions and holds what the commands send as waiting until the test puts it in a block. The node does not
//! run scripts or check signatures: a transaction the test makes stands for one its sender signs. The tests of live run
//! W3's token statement add a token position of 183 bytes in the same library and market (`token_close`).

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
    W { h, node, url, funder, a, b, stranger, members, outsider, committee, table, market, lib, stmt, stmt_tx, t0, coins, newer }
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
/// and attest the price.
#[test]
fn ir13_1_a_reader_begun_after_the_posts_landed_reads_them() {
    let mut w = world("late", "10", 33_500);
    let stranger = w.stranger.clone();
    let (_, pointed) = w.disputed(&stranger);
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
    let out = w.round(&w.b, &early, 33_580, &["--submit"]);
    assert!(out.contains("3 of the 3 member(s)") && out.contains("price write: the committee's price of the market"), "{out}");
    assert_eq!(files(&early, "-note.json").len(), 1, "{out}");
    // THE CORRECTION: the same loop begun after the posts landed (a fresh folder) reads all three and writes the note.
    let late = w.folder("b-late", &pointed, 33_530);
    let out = w.round(&w.b, &late, 33_580, &[]);
    assert!(out.contains("3 of the 3 member(s)") && out.contains("price write: the committee's price of the market"), "THE CORRECTION: {out}");
    assert_eq!(files(&late, "-note.json").len(), 1, "{out}");
    assert!(!out.contains("== price legs"), "no legs written: {out}");
    // THE CORRECTION, by hand: `price posts` and `price write --from-chain` with fresh folders.
    let out = w.h.ok(&["price", "posts", "--market", &w.market, "--t0", "33500", "--epoch-table", &w.table, "--node", &w.url, "--dir", &w.h.p("reader-late")]);
    assert!(out.contains("3 post(s) of them read") && out.contains("attested: 10 KAS at DAA 33500, from 3 member(s)' posts"), "THE CORRECTION: {out}");
    let o = w.h.p("writer-late.out");
    let out = w.h.ok(&["price", "write", "--from-chain", "--market", &w.market, "--lib", &w.lib.genesis, "--t0", "33500", "--epoch-table", &w.table, "--node", &w.url, "--dir", &w.h.p("writer-late"), "--funder", &w.funder, "--funding", &w.coins, "--out-dir", &o]);
    assert!(out.contains("attested from the posts: 10 KAS at DAA 33500, 3 member(s)"), "THE CORRECTION: {out}");
}

/// IR13-1 (high), the member's side, corrected. A member whose `--answer` loop begins after a dispute landed reads it
/// (its log reaches `KEEP_DAA` back). Members 1 and 2 post (37 KAS of the 45 a price needs); member 0, which kept its
/// signature of 33,500, starts its answer loop 31 blocks after the dispute landed, too late in the grid time to sign it
/// anew (it says so), and posts its kept signature; A's loop reads three posts and writes the note.
#[test]
fn ir13_1_a_member_started_after_the_dispute_landed_answers_it() {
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
    // THE CORRECTION: member 0's loop, begun at 33,580, reads the dispute and posts its kept signature of 33,500.
    let out = w.answer(&w.members[0], 33_580, &[]);
    assert!(out.contains("NOT SIGNED for DAA 33500: the present is "), "a late start signs no past time (IR13-9): {out}");
    assert!(out.contains("price post: 1 record(s), DAA 33500") && out.contains("SUBMITTED"), "THE CORRECTION: {out}");
    assert_eq!(posts(&w.submitted()).len(), 3);
    w.mine(33_585);
    let out = w.round(&w.a, &wa, 33_590, &[]);
    assert!(out.contains("3 of the 3 member(s)") && out.contains("price write: the committee's price of the market"), "{out}");
}

/// IR13-2 (high), corrected. Anyone tops a member up by 1 KAS; the committee is rolled to 36,000 (its table changed, so
/// its tables serve [36,000, 39,000) alone, IR13-5). Every member's loop and B's loop, given the files of before the
/// top-up, follow the committee on chain by its id: they read the roll in their log, take its tables (member 2 at 16 KAS,
/// the roller's key named), and post and write the note as before. Nobody restarts with new files.
#[test]
fn ir13_2_a_top_up_by_anyone_is_followed_and_the_posts_go_on() {
    let mut w = world_with("topup", "10", 36_100, true);
    let (_, newer_table) = w.newer.clone().expect("the roll after the top-up");
    let nt = read(&newer_table);
    let stranger = w.stranger.clone();
    let (_, pointed) = w.disputed(&stranger);
    for m in &w.members {
        w.sign(m, 36_120);
    }
    // THE CORRECTION: each member's loop with the files it was started with.
    for (i, m) in w.members.iter().enumerate() {
        let out = w.answer(m, 36_140 + i as u64, &["--committee", &w.committee]);
        assert!(out.contains("followed on chain by its id") && out.contains("the step `roll` read from the chain"), "THE CORRECTION: {out}");
        assert!(out.contains("price post: 1 record(s), DAA 36100") && out.contains("SUBMITTED"), "THE CORRECTION: {out}");
        assert!(!out.contains("NOT ROLLED") && !out.contains("== committee roll"), "{out}");
    }
    assert_eq!(posts(&w.submitted()).len(), 3);
    w.mine(36_145);
    // The writer's side: B's loop with the table it was given follows the committee too, and writes the note.
    let wb = w.folder("b-loop", &pointed, 36_130);
    let out = w.round(&w.b, &wb, 36_150, &["--submit"]);
    assert!(out.contains("3 of the 3 member(s) of the epoch table [36000, 39000)") && out.contains("price write: the committee's price of the market"), "THE CORRECTION: {out}");
    let note = files(&wb, "-note.json");
    assert_eq!(note.len(), 1, "{out}");
    // (The table the loops found is the one the roll wrote: the newer file's.)
    let kept: Value = read(&files(&wb, ".json").into_iter().find(|f| f.contains("committee-")).expect("the loop's record of the committee"));
    assert!(kept["tables"].as_array().unwrap().iter().any(|t| t["txid"] == nt["outpoint"]["txid"]), "{kept}");
}

/// IR13-3 (high), corrected. The members read a hint-less dispute's market from the statement's own transaction, which
/// carries the position's legs (every statement the tool writes does), found from the dispute by the object's own
/// lineage: no address a side writes to is walked. Side A disputes B's right close with an empty payload; members 0 and 2
/// post at once; A lands 96 self-transfers at its own address, the last one's id above any; member 1, begun only after
/// them, reads the legs all the same and posts; B's loop writes no legs, writes the note and answers RIGHT; no lapse.
#[test]
fn ir13_3_a_side_filling_its_own_address_hides_nothing() {
    let mut w = world("pad", "10", 33_500);
    let a = w.a.clone();
    let (dtx, pointed) = w.disputed_with(&a, vec![]);
    assert!(dtx.payload.is_empty(), "no hint, no legs");
    for m in [&w.members[0], &w.members[2]] {
        w.sign(m, 33_520);
        let out = w.answer(m, 33_540, &[]);
        assert!(out.contains("read from the statement's legs (the statement's own transaction), held to its own transaction") && out.contains("price post: 1 record(s), DAA 33500"), "THE CORRECTION: {out}");
    }
    w.sign(&w.members[1], 33_520);
    w.mine(33_545);
    // A's chain: a self-transfer of A's key (one input, its change back to A), then 95 more, each in a block of its own.
    let akp = keypair(&a);
    let akey = akp.x_only_public_key().0.serialize();
    let coin = kpf_protocol::tx::KeyUtxo { outpoint: kaspa_consensus_core::tx::TransactionOutpoint { transaction_id: kaspa_consensus_core::tx::TransactionId::from_bytes([0xa7; 32]), index: 0 }, amount: 10 * KAS, daa: 33_500, key: akey };
    let pad = |n: u64| kpf_protocol::post::Legs { fixed: [0x11; 32], legs: vec![n.to_le_bytes().to_vec()] };
    let mut ks = kpf_protocol::tx::KeySet::new();
    ks.add_keypair(akp);
    let one = kpf_protocol::post::legs_tx(&coin, &akey, &pad(0), kpf_protocol::tx::MIN_FEE_RATE).unwrap().sign(&ks).unwrap();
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
    for (k, t) in chain.iter().enumerate() {
        w.block(33_560 + k as u64, vec![t.clone()]);
    }
    // THE CORRECTION: member 1, begun after A's chain, reads the legs from the statement's own transaction and posts.
    let out = w.answer(&w.members[1], 33_700, &[]);
    assert!(out.contains("read from the statement's legs (the statement's own transaction), held to its own transaction") && out.contains("price post: 1 record(s), DAA 33500"), "THE CORRECTION: {out}");
    w.mine(33_702);
    let wb = w.folder("b-loop", &pointed, 33_530);
    let out = w.round(&w.b, &wb, 33_710, &["--submit"]);
    assert!(out.contains("3 of the 3 member(s)") && out.contains("price write: the committee's price of the market") && !out.contains("== price legs"), "{out}");
    w.mine(33_712);
    let out = w.round(&w.b, &wb, 34_730, &["--submit"]);
    assert!(out.contains("by the committee's price note of DAA 33500: RIGHT: the statement stands again"), "THE CORRECTION: the right close is answered: {out}");
}

/// IR13-4 (medium), corrected. A hint names nothing a member believes: the market is read from the statement's legs, or
/// nothing is posted. A griefer's dispute of B's close (market X) hinting market Y: Y's member posts nothing; X's member
/// posts for X. A dispute of a statement whose own transaction carries no legs (another tool's), hinting the statement's
/// own market and time: nobody posts, on a hint alone. The budget is a market's: what one market's disputes spend is
/// counted against that market alone (`posts_cli`, the budget test). What one post costs a member is read from its
/// journal.
#[test]
fn ir13_4_a_hint_alone_makes_no_member_post() {
    let mut w = world("hint", "10", 33_500);
    let feed2 = w.h.p("feed2.txt");
    std::fs::write(&feed2, FEED.replace("example underlying", "another underlying")).unwrap();
    let y = w.h.p("market-y.json");
    w.h.ok(&["market", "create", "--committee", &w.h.p("committee.json"), "--feed", &feed2, "--out", &y]);
    let yid = kpf_protocol::error::hex32(read(&y)["id"].as_str().unwrap()).unwrap();
    assert_ne!(yid, w.market_id());
    let stranger = w.stranger.clone();
    let (dtx, _) = w.disputed_with(&stranger, Ask { committee: w.committee_id(), market: yid, t0: 33_500 }.payload());
    let m0 = w.members[0].clone();
    let dy = format!("{m0}.y.dir");
    std::fs::create_dir_all(&dy).unwrap();
    w.h.ok(&["member", "run", "--once", "--daa", "33520", "--price", "7", "--market", &y, "--key", &m0, "--dir", &dy]);
    w.at(33_540);
    let o = format!("{m0}.y.out");
    let out = w.h.ok(&["member", "run", "--answer", "--once", "--daa", "33540", "--node", &w.url, "--lib", &w.lib.genesis, "--epoch-table", &w.table, "--price", "7", "--market", &y, "--key", &m0, "--dir", &dy, "--submit", "--out-dir", &o]);
    // THE CORRECTION: Y's member posts nothing for a dispute of a statement of X.
    assert!(!out.contains("== price post"), "THE CORRECTION: {out}");
    assert!(posts(&w.submitted()).is_empty());
    // X's member (the statement's market) posts for it, the hint overridden.
    w.sign(&w.members[1], 33_520);
    let out = w.answer(&w.members[1], 33_541, &[]);
    assert!(out.contains("the statement's legs (read from the statement's own transaction, held to its own transaction) say the market") && out.contains("price post: 1 record(s), DAA 33500"), "{out}");
    // A statement another tool wrote (no legs in its own transaction), disputed with a hint of its own market and time:
    // no post on the hint alone.
    let mut bare = w.stmt_tx.clone();
    bare.payload = vec![];
    bare.lock_time = 33_600;
    bare.finalize();
    w.block(33_610, vec![bare.clone()]);
    let mut d = dtx.clone();
    let k = d.inputs.iter().position(|i| kpf_protocol::thin_read::slot_of(&i.signature_script).is_some()).unwrap();
    d.inputs[k].previous_outpoint = kaspa_consensus_core::tx::TransactionOutpoint { transaction_id: bare.id(), index: 0 };
    d.payload = Ask { committee: w.committee_id(), market: w.market_id(), t0: 33_500 }.payload();
    d.finalize();
    w.block(33_620, vec![d]);
    w.sign(&w.members[2], 33_520);
    let out = w.answer(&w.members[2], 33_630, &[]);
    assert!(out.contains("is of a statement whose market is not read (its hint names the market") && out.contains("a hint alone is not believed, and no post is paid on it"), "THE CORRECTION: {out}");
    // (m) What the post cost member 1, from its journal; the posts its default budget of 1 KAS a day a market pays.
    let j = std::fs::read_to_string(format!("{}.posted.jsonl", w.members[1])).unwrap();
    let fee: u64 = j.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).filter_map(|v| v["fee"].as_u64()).sum();
    println!("a post of one record: {fee} sompi; the default budget pays {} a day a market", KAS / fee);
    assert!(fee > 0 && KAS / fee >= 250, "{fee}");
}

// ---------------------------------------------------------------- live run W3: members that never saw a dispute

/// The coins of `key` at the node become `n` coins of 1 KAS (live run W3: the members' keys held some fifty coins of 1 KAS
/// each).
fn small_coins(w: &W, key: &str, n: u32) {
    let k = kpf_cli::keys::party(key, Network::Testnet10).unwrap();
    let spk = kpf_protocol::tx::p2pk_spk(&k);
    let at = spk_address(&spk, Network::Testnet10).unwrap();
    let mut f = w.node.lock().unwrap();
    f.base.retain(|e| e["address"].as_str() != Some(at.as_str()));
    for i in 0..n {
        f.base.push(json!({"address": at, "outpoint": {"transactionId": format!("{:064x}", 0x5_0000 + i as u64), "index": 0}, "utxoEntry": {"amount": KAS, "blockDaaScore": 30_000, "scriptPublicKey": kpf_protocol::tx::spk_hex(&spk)}}));
    }
}

fn blocks_asked(w: &W) -> usize {
    w.node.lock().unwrap().blocks_asked
}

/// Live run W3, corrected: the members were given a committee file 182 epochs older than the committee's newest roll,
/// whose tables had long expired. Its rolls were looked for in the first 64 epochs alone; every block of the log was read
/// for it instead (27 minutes a round over a remote link), and no table was rolled: a token position's price disputed
/// meanwhile was never seen by any member. Here the committee of the roll to 33,000 (the file every member is given) was
/// rolled at once by seventy epochs to 243,000, long before the log; nothing covers the present, 249,540. Member 0's key
/// holds eight coins of 1 KAS (four tables of 1 KAS and the fee need five). Its loop follows the committee to the roll to
/// 243,000 by that roll's address, rolls it by two epochs (spending it, with five coins), and says the disputed time has
/// no table at the node yet; once its roll lands, it follows the committee to its own roll, takes that roll's tables and
/// posts its kept signature.
#[test]
fn w3_a_member_given_a_file_many_rolls_old_rolls_the_newest_and_answers() {
    let mut w = world_all("w3far", "7", 249_500, false, Some(243_000));
    let far_dir = PathBuf::from(&w.newer.as_ref().unwrap().0).parent().unwrap().display().to_string();
    let far_roll = tx_in(&far_dir);
    let stranger = w.stranger.clone();
    w.disputed(&stranger);
    let m0 = w.members[0].clone();
    small_coins(&w, &m0, 8);
    w.sign(&m0, 249_520);
    let out = w.answer(&m0, 249_540, &["--committee", &w.committee]);
    assert!(out.contains("followed on chain by its id to its roll to DAA 243000"), "THE CORRECTION: {out}");
    assert!(out.contains("roll: no epoch table covers the present DAA 249540: the committee rolled by 2 epoch(s) to the epoch [249000, 252000)"), "THE CORRECTION: {out}");
    assert!(!out.contains("NOT ROLLED") && !out.contains("is not followed this round"), "{out}");
    assert!(out.contains("read from the statement's legs"), "the dispute is read: {out}");
    let roll = w.submitted().into_iter().find(|t| t.inputs.first().is_some_and(|i| i.previous_outpoint.transaction_id == far_roll.id())).expect("the roll spends the newest roll's output");
    assert!(roll.inputs.len() >= 6, "the committee and five coins of 1 KAS: {}", roll.inputs.len());
    // (Decision 240 of docs/DESIGN-STAKE-CAP.md, live run 56: while its roll waits at the node, the member's next round
    // rolls nothing; before, it followed the committee back to the output its waiting roll spends and sent the roll
    // again every round, 25 times, each refused.)
    let out = w.answer(&m0, 249_542, &["--committee", &w.committee]);
    assert!(out.contains("not rolled again while it waits") && !out.contains("== committee roll"), "THE CORRECTION (decision 240): {out}");
    w.mine(249_545);
    let out = w.answer(&m0, 249_550, &["--committee", &w.committee]);
    assert!(out.contains("price post: 1 record(s), DAA 249500") && out.contains("SUBMITTED"), "THE CORRECTION: {out}");
    assert!(!out.contains("NOT ROLLED") && !out.contains("roll: no epoch table"), "{out}");
}

/// Decision 244 of docs/DESIGN-STAKE-CAP.md (live run 56): the files of the tables a member's roll wrote, written before
/// it landed (of no DAA), say its landing at the member's next round once the node lists them, so that `price write
/// --from-chain --epoch-table FILE` takes them with no `node status --update`. The world of the test before: member 0
/// rolls the committee by two epochs at 249,540; the roll lands at 249,545; its round at 249,550 writes the landing.
#[test]
fn live56_a_members_roll_writes_its_tables_landing() {
    let mut w = world_all("l56tables", "7", 249_500, false, Some(243_000));
    let far_dir = PathBuf::from(&w.newer.as_ref().unwrap().0).parent().unwrap().display().to_string();
    let far_roll = tx_in(&far_dir);
    let stranger = w.stranger.clone();
    w.disputed(&stranger);
    let m0 = w.members[0].clone();
    small_coins(&w, &m0, 8);
    w.sign(&m0, 249_520);
    w.answer(&m0, 249_540, &["--committee", &w.committee]);
    let roll = w.submitted().into_iter().find(|t| t.inputs.first().is_some_and(|i| i.previous_outpoint.transaction_id == far_roll.id())).expect("the roll");
    let tag: String = roll.id().to_string().chars().take(8).collect();
    let tables: Vec<String> = files(&format!("{m0}.out"), "-epoch-table.json").into_iter().filter(|f| PathBuf::from(f).file_name().unwrap().to_string_lossy().starts_with(&tag)).collect();
    assert!(!tables.is_empty() && tables.iter().all(|f| read(f)["daa"].is_null()), "written at the send, of no DAA");
    w.mine(249_545);
    w.answer(&m0, 249_550, &["--committee", &w.committee]);
    for f in &tables {
        assert_eq!(read(f)["daa"].as_u64(), Some(249_545), "THE CORRECTION: {f} says its landing");
    }
}

/// Live run W3, corrected, then on the covenant index (decision 135): where the committee's output was spent and no
/// roll of it stands (here a top-up by a stranger and a roll after it, both landed long before), a member's round
/// follows the committee by one listing under its id and the transaction of what stands there, asked by its landing; no
/// chain block is read, and 300 blocks after cost nothing. Before: the newest 100 chain blocks of a log each round, and
/// the committee not followed where its steps were older than the log.
#[test]
fn w3_a_lost_committee_is_followed_under_its_id() {
    let w = world_with("w3lost", "10", 36_100, true);
    let m0 = w.members[0].clone();
    let out = w.answer(&m0, 39_650, &["--committee", &w.committee]);
    assert!(out.contains("followed on chain by its id") && !out.contains("is not followed this round"), "THE CORRECTION: {out}");
    empty_blocks(&w, 39_700, 300);
    let before = blocks_asked(&w);
    let out = w.answer(&m0, 40_000, &["--committee", &w.committee]);
    assert!(!out.contains("is not followed this round"), "{out}");
    assert_eq!(blocks_asked(&w) - before, 0, "no chain block read");
}

/// The token object of a token file (`token_loop_cli.rs`).
fn token_of(f: &str) -> kpf_protocol::token::TokenObj {
    kpf_protocol::token::TokenObj::decode(&kpf_protocol::error::from_hex(read(f)["token"].as_str().unwrap()).unwrap()).unwrap()
}

/// A token position of 183 bytes in the world's library and market (`token_loop_cli.rs`'s): A long 10 at 10 against B,
/// margins of 20 KAS each, 100 of A's tokens in A's margin at a cap of 0.5 KAS and a haircut of 30 %, placed through a
/// registry of two anchors of its own; then A's close at `price` KAS of `t0`, the token at `token` KAS, landed `t0 + 10`.
/// Every transaction of it in the node's chain, from 33,520 on. The statement's file, and the token's market.
fn token_close(w: &mut W, price: &str, token: &str, t0: u64) -> (String, String) {
    let (funder, a, b) = (w.funder.clone(), w.a.clone(), w.b.clone());
    let genesis = w.lib.genesis.clone();
    let (d, _) = w.h.build(&funder, &["library", "create", "--form", "bilateral", "--lib", &genesis, "--anchors", "2"]);
    w.block(33_520, vec![tx_in(&d)]);
    let anchors = w.h.objs(&d, "bilateral-anchor", 33_520);
    let registry = files(&d, "-tx.json")[0].clone();
    let market = w.market.clone();
    let place = w.script("KpfOrderPlace");
    let (d, _) = w.h.build(&a, &["order", "place", "--lib-unchecked", "--direction", "long", "--market", &market, "--units", "10", "--price", "10", "--margin", "20", "--dispute-period", "600", "--anchor", &anchors[0], "--registry", &registry, "--script", &place]);
    w.block(33_530, vec![tx_in(&d)]);
    let long = w.h.obj(&d, "bilateral-order", 33_530);
    let place = w.h.obj(&d, "script-KpfOrderPlace", 33_530);
    let (d, _) = w.h.build(&b, &["order", "place", "--lib-unchecked", "--direction", "short", "--market", &market, "--units", "10", "--price", "10", "--margin", "20", "--dispute-period", "600", "--anchor", &anchors[1], "--registry", &registry, "--script", &place]);
    w.block(33_531, vec![tx_in(&d)]);
    let short = w.h.obj(&d, "bilateral-order", 33_531);
    let m = w.script("KpfOrderMatch");
    let (d, _) = w.h.build(&funder, &["order", "match", "--long", &long, "--short", &short, "--script", &m, "--daa", "33540"]);
    w.block(33_540, vec![tx_in(&d)]);
    let pos = w.h.obj(&d, "bilateral-position", 33_540);
    // (A's tokens: an output of KOB's reference program of a token id of the test's, not in the chain: the node does not
    // run the deposit's scripts.)
    let k = kpf_cli::keys::load(std::path::Path::new(&a)).unwrap();
    let s = kpf_protocol::kob::TokenState::p2pk(150, k.public, Hash::from_bytes([0; 32]));
    let f = kpf_cli::files::ObjFile { op: kaspa_consensus_core::tx::TransactionOutpoint { transaction_id: kaspa_consensus_core::tx::TransactionId::from_bytes([0x7c; 32]), index: 0 }, amount: KAS, daa: Some(30_000), covenant_id: Hash::from_bytes([0x7c; 32]), redeem: s.redeem() };
    let tokens = w.h.p("tokens.json");
    std::fs::write(&tokens, serde_json::to_string_pretty(&f.to_json(Network::Testnet10)).unwrap()).unwrap();
    let s = w.script("KpfBiDepositToken");
    let (d, _) = w.h.build(&funder, &["position", "deposit-token", "--position", &pos, "--tokens", &tokens, "--amount", "100", "--cap", "0.5", "--haircut", "3000", "--depth", "1000", "--key", &a, "--key", &b, "--script", &s]);
    w.block(33_550, vec![tx_in(&d)]);
    let tp = w.h.obj(&d, "token-position", 33_550);
    let kpf_protocol::token::TokenObj::Position(t) = token_of(&tp) else { panic!("a token position") };
    let s = w.script("KpfBiStateToken");
    let at = t0.to_string();
    let (d, _) = w.h.build(&funder, &["position", "close", "--position", &tp, "--side", "a", "--price", price, "--token-price", token, "--t0", &at, "--key", &a, "--script", &s]);
    w.block(t0 + 10, vec![tx_in(&d)]);
    (w.h.obj(&d, "token-statement", t0 + 10), kpf_protocol::error::to_hex(&t.tl.market))
}

/// Live run W3, corrected: side B's loop disputed the price of the futures leg (point 2) of A's close of a token position,
/// and the members posted their prices of that market and time; but the loop read the members' posts only of the
/// disputed prices of the bilateral forms, never of a token statement's: it wrote no note, never answered, and said
/// every round that no committee's price note proves the price; the dispute lapsed. Here A closes at 11 KAS where the
/// members sign 10, and B disputes the point 2; the three members post; B's loop reads their posts and writes the note,
/// and once the note is in a block answers WRONG: the token position again, half the stater's bond to the funder.
#[test]
fn w3_a_token_statements_disputed_futures_price_is_answered_from_the_posts() {
    let mut w = world("w3token", "10", 33_500);
    let t0 = 33_800u64;
    let (stmt, _) = token_close(&mut w, "11", "0.5", t0);
    // (The loops' feed reads 10 KAS at `t0`, as the run's did: the loop judges the point 2 wrong and would answer it.)
    w.t0 = t0;
    let b = w.b.clone();
    let copy = w.script("KpfStmtDisputePoint");
    let (d, _) = w.h.build(&b, &["statement", "dispute", "--lib-unchecked", "--registry-unchecked", "--statement", &stmt, "--point", "2", "--script", &copy]);
    let dtx = tx_in(&d);
    w.block(t0 + 30, vec![dtx.clone()]);
    let pointed = w.h.obj(&d, "disputed-token-statement", t0 + 30);
    let kpf_protocol::token::TokenObj::Pointed { on, q, .. } = token_of(&pointed) else { panic!("a disputed token statement") };
    assert_eq!(q.point, 2);
    for m in &w.members {
        w.sign(m, t0 + 20);
        let out = w.answer(m, t0 + 40, &[]);
        assert!(out.contains(&format!("price post: 1 record(s), DAA {t0}")) && out.contains("SUBMITTED"), "{out}");
    }
    w.mine(t0 + 45);
    // A loop given no table of the time follows the committee under the id the leg names (decision 135): given nothing of
    // it, or only the committee's file whose output still stands, it reads the roll that wrote that output, takes its
    // tables and reads the posts.
    let committee = w.committee.clone();
    for (name, more) in [("b-none", vec![]), ("b-committee", vec!["--committee", committee.as_str()])] {
        let out = w.round_bare(&w.b, &w.folder(name, &pointed, t0 + 30), t0 + 50, &more);
        assert!(out.contains("3 of the 3 member(s)") && !out.contains("no epoch table of the committee"), "{name}: {out}");
    }
    let wb = w.folder("b-token", &pointed, t0 + 30);
    // THE CORRECTION: the posts of the leg's market and time are read for the token statement, and the note written.
    let out = w.round(&w.b, &wb, t0 + 50, &["--submit"]);
    assert!(out.contains("3 of the 3 member(s)") && out.contains("price write: the committee's price of the market"), "THE CORRECTION: {out}");
    assert!(!out.contains("no committee's price note of the leg's market at its time proves the price either way"), "{out}");
    assert_eq!(files(&wb, "-note.json").len(), 1, "{out}");
    w.mine(t0 + 52);
    let out = w.round(&w.b, &wb, t0 + 60, &["--submit"]);
    assert!(out.contains(&format!("(point 2) by the committee's price note of DAA {t0}: WRONG: the token position again; half the stater's bond to the funder")), "THE CORRECTION: {out}");
    // The answer: the token position again (its file written into the folder), and half the stater's bond to the funder.
    let back = files(&wb, "-token-position.json");
    assert_eq!(back.len(), 1, "{out}");
    assert_eq!(token_of(&back[0]), kpf_protocol::token::TokenObj::Position(on), "{out}");
    let fspk = kpf_protocol::tx::p2pk_spk(&kpf_cli::keys::party(&w.funder, Network::Testnet10).unwrap());
    let answer = w.submitted().into_iter().find(|t| t.inputs.iter().any(|i| i.previous_outpoint.transaction_id == dtx.id())).expect("the answer spends the dispute");
    assert!(answer.outputs.iter().any(|o| o.script_public_key == fspk && o.value as i64 >= q.st.bond / 2), "half the stater's bond ({} KAS) to the funder", q.st.bond / 2);
}

/// Live run W3, the token's own price: the members sign the token's market under the position's committee (`member run
/// --token-market`, "As built, T0"), so a disputed token price is read from their posts as a futures leg's is. A closes
/// with its token at its cap of 0.5 KAS where the members sign 0.3; B disputes the point 4; the three members post the
/// token's market; B's loop reads their posts, writes the note of the token's market, and answers WRONG.
#[test]
fn w3_a_token_statements_disputed_token_price_is_answered_from_the_posts() {
    let mut w = world("w3tokenprice", "10", 33_500);
    let t0 = 33_800u64;
    let (stmt, tm) = token_close(&mut w, "10", "0.5", t0);
    w.t0 = t0;
    let b = w.b.clone();
    let copy = w.script("KpfStmtDisputePoint");
    let (d, _) = w.h.build(&b, &["statement", "dispute", "--lib-unchecked", "--registry-unchecked", "--statement", &stmt, "--point", "4", "--script", &copy]);
    w.block(t0 + 30, vec![tx_in(&d)]);
    let pointed = w.h.obj(&d, "disputed-token-statement", t0 + 30);
    let (sign_at, answer_at) = ((t0 + 20).to_string(), (t0 + 40).to_string());
    w.at(t0 + 40);
    for m in &w.members {
        let dir = format!("{m}.token.dir");
        w.h.ok(&["member", "run", "--once", "--daa", &sign_at, "--price", "0.3", "--market", &w.market, "--token-market", &tm, "--key", m, "--dir", &dir]);
        let o = format!("{m}.token.out");
        let out = w.h.ok(&["member", "run", "--answer", "--once", "--daa", &answer_at, "--node", &w.url, "--lib", &w.lib.genesis, "--epoch-table", &w.table, "--price", "0.3", "--market", &w.market, "--token-market", &tm, "--key", m, "--dir", &dir, "--submit", "--out-dir", &o]);
        assert!(out.contains(&format!("price post: 1 record(s), DAA {t0}")) && out.contains("SUBMITTED"), "{out}");
    }
    w.mine(t0 + 45);
    let wb = w.folder("b-token", &pointed, t0 + 30);
    let out = w.round(&w.b, &wb, t0 + 50, &["--submit"]);
    assert!(out.contains(&format!("posts: the market {} at DAA {t0}: 3 of the 3 member(s)", &tm[..16])) && out.contains("price write: the committee's price of the market"), "{out}");
    w.mine(t0 + 52);
    let out = w.round(&w.b, &wb, t0 + 60, &["--submit"]);
    assert!(out.contains("answer: the token's price of") && out.contains(&format!("(point 4) by the committee's price note of DAA {t0}: WRONG: the token position again")), "{out}");
}
