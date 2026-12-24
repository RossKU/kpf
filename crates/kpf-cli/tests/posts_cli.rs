//! Form P at the command line (docs/RESEARCH-COMMITTEE-ONCHAIN.md, section 7.3, the tests that need no script change):
//! the members post their kept signed prices of a disputed price on chain, and a loop writes the committee's price note
//! from the posts; nobody is handed a file of signed prices, and no `--signed-prices` folder is given anywhere.
//!
//! The world is built at the command line (dry runs, as `either_watch_cli.rs` builds it): a committee of three members
//! (30, 22 and 15 KAS) rolled into the epoch [33,000, 36,000), its market, a library with a reserve on either side, A's
//! reserve behind a long leg against B in the position. Its transactions are the chain of a node of this test: a
//! websocket on this machine (`localhost`) that answers from them, and that takes what the commands send (`--submit`) as
//! waiting until the test puts it in a block. The commands run as the binary, so what they say is read as they say it.
//! Each chain block's header carries the sequencing commitment of its transactions, folded as `kpf_protocol::cite` folds
//! it with a lane proof of no step, so a note in a block is cited and a disputed price answered.

use std::collections::BTreeMap;
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, Mutex};

use kaspa_consensus_core::tx::Transaction;
use kaspa_consensus_core::Hash;
use kpf_protocol::cite;
use kpf_protocol::network::{spk_address, Network};
use kpf_protocol::post::{post_of, Ask, Post, Record};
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
    busy: bool,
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
            // (`busy`: a node whose floor waits, its normal bucket at 180 sompi a gram.)
            "getFeeEstimate" => {
                let (fast, mid, slow, wait) = if self.busy { (600.0, 180.0, 100.0, 90.0) } else { (100.0, 100.0, 100.0, 9.0) };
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

/// A lie on a position of 249 bytes (B closes at 7 KAS a unit; the market is at 10): A's loop disputes its price with
/// the hint in the dispute's payload; the three members' loops read the dispute at the node and post their kept
/// signatures of 33,500; A's loop, with no `--signed-prices` folder, reads the posts (two in a block, one waiting) and
/// writes the committee's note at 10 KAS, and once the note is in a block cites it and answers the lie WRONG within the
/// period. A member restarted after posting posts nothing new, its journal of posts
/// gone or not: the chain is its journal.
#[test]
fn a_lie_on_a_249_position_is_priced_from_posts_alone() {
    let w = world("lie", "7", 33_500);
    // A's loop, offline (a dry run): the lie is WRONG at its feed; the dispute names the committee, the market, the time.
    let wa = w.folder("a-offline", &w.stmt, 33_510);
    let feed = w.h.p("feed.log");
    std::fs::write(&feed, format!("{}\n", json!({"tick": 33500, "t": 1_700_000_000_000u64, "p": 10}))).unwrap();
    let feed_arg = format!("{}={feed}", w.market);
    let out = w.h.ok(&["executor", "run", "--dir", &wa, "--watch-for", &w.a, "--bond-max", "100", "--scripts", &w.lib.dir, "--daa", "33520", "--rounds", "1", "--funder", &w.funder, "--funding", &w.coins, "--out-dir", &wa, "--feed-log", &feed_arg]);
    assert!(out.contains("dispute: the point 2"), "{out}");
    let dtx = tx_in(&format!("{wa}/dry-run"));
    assert_eq!(Ask::read(&dtx.payload), Some(Ask { committee: w.committee_id(), market: w.market_id(), t0: 33_500 }), "the hint (item 5)");
    let pointed = files(&format!("{wa}/dry-run"), "-either-pointed.json").remove(0);
    w.block(33_530, vec![dtx]);
    // The members signed 33,500 at 33,520, as `member run` does every grid time; they answer at 33,540.
    for m in &w.members {
        w.sign(m, 33_520);
    }
    for (i, m) in w.members.iter().enumerate() {
        let out = w.answer(m, 33_540 + i as u64, &[]);
        assert!(out.contains("price post: 1 record(s), DAA 33500") && out.contains("SUBMITTED"), "member {i}: {out}");
        assert!(out.contains("read from the statement's legs (the dispute's own payload), held to its own transaction"), "the dispute's legs held to the statement: {out}");
        if i == 1 {
            w.mine(33_545);
        }
    }
    let sent = posts(&w.submitted());
    assert_eq!(sent.len(), 3, "one post a member");
    assert!(sent.iter().all(|p| p.records.len() == 1 && p.records[0].sp.t0 == 33_500 && p.records[0].sp.price == 10 * KAS as i64));
    // A's loop at the node: no folder of signed prices; the posts read (two in a block, one waiting), the note written.
    let wb = w.folder("a-online", &pointed, 33_530);
    let out = w.round(&w.a, &wb, 33_550, &["--submit"]);
    assert!(out.contains("posts: the market") && out.contains("at DAA 33500: 3 of the 3 member(s)"), "{out}");
    assert!(out.contains("price write: the committee's price of the market") && out.contains("at DAA 33500 is 10 KAS") && out.contains("from 3 member(s)' posts, read from the chain"), "{out}");
    let notes = files(&wb, "-note.json");
    assert_eq!(notes.len(), 1, "{out}");
    assert_eq!((read(&notes[0])["t0"].clone(), read(&notes[0])["price"].clone()), (json!(33_500), json!(1_000_000_000u64)));
    // The note in a block: the next round cites it and answers the lie WRONG, within the period.
    w.mine(33_552);
    let out = w.round(&w.a, &wb, 33_560, &["--submit"]);
    assert!(out.contains("answer: the price of") && out.contains("by the committee's price note of DAA 33500: WRONG: the position again"), "{out}");
    assert!(out.contains("== statement answer") && out.contains("SUBMITTED"), "{out}");
    // Restarted: member 0 posts nothing new, by its journal; with its journal gone, by the chain.
    w.mine(33_555);
    let before = w.submitted().len();
    let out = w.answer(&w.members[0], 33_560, &[]);
    assert!(out.contains("posted already: its price 10 KAS of DAA 33500"), "{out}");
    std::fs::remove_file(format!("{}.posted.jsonl", w.members[0])).unwrap();
    let out = w.answer(&w.members[0], 33_565, &[]);
    assert!(out.contains("posted already: its price 10 KAS of DAA 33500"), "the chain is its journal: {out}");
    assert_eq!(w.submitted().len(), before, "nothing new sent");
}

/// A right close disputed by a stranger: the stater's (B's) loop writes the note from the posts and answers it RIGHT.
#[test]
fn a_right_close_disputed_by_a_stranger_is_priced_from_posts() {
    let mut w = world("right", "10", 33_500);
    let stranger = w.stranger.clone();
    let (dtx, pointed) = w.disputed(&stranger);
    assert!(Ask::read(&dtx.payload).is_some(), "`statement dispute` writes the hint");
    for m in &w.members {
        w.sign(m, 33_520);
        w.answer(m, 33_540, &[]);
    }
    w.mine(33_545);
    let wb = w.folder("b-loop", &pointed, 33_530);
    let out = w.round(&w.b, &wb, 33_550, &["--submit"]);
    assert!(out.contains("price write: the committee's price of the market") && out.contains("is 10 KAS") && out.contains("posts, read from the chain"), "{out}");
    assert_eq!(files(&wb, "-note.json").len(), 1, "{out}");
    w.mine(33_552);
    // (Decision 352 of docs/DESIGN-STAKE-CAP.md: RIGHT no sooner than 1,200 DAA after the dispute landed, 33,530.)
    for daa in [33_560, 34_729] {
        let out = w.round(&w.b, &wb, daa, &["--submit"]);
        assert!(out.contains("an answer RIGHT may land from DAA 34730") && !out.contains("== statement answer"), "{out}");
    }
    let out = w.round(&w.b, &wb, 34_730, &["--submit"]);
    assert!(out.contains("by the committee's price note of DAA 33500: RIGHT: the statement stands again") && out.contains("== statement answer"), "{out}");
}

/// Review A24A-1 at the loops (decisions 352, 354 and 357 of docs/DESIGN-STAKE-CAP.md). B closes at 7 where the market is
/// at 10, and disputes its own row (point 1), right whatever the price. The members post upon it; A's loop writes the note
/// from the posts, and answers the price (point 2) WRONG within B's own dispute, long before B may answer RIGHT.
#[test]
fn a_lie_shielded_at_its_row_is_answered_wrong_at_its_price() {
    let mut w = world("shieldrow", "7", 33_500);
    let b = w.b.clone();
    let (_, pointed) = w.disputed_at(&b, "1");
    // B's own answer, by hand: refused before 34,730.
    let (row, coins) = (w.script("KpfStmtAnswerRow"), w.coins.clone());
    let early = w.h.run(&["statement", "answer", "--statement", &pointed, "--script", &row, "--daa", "33532", "--funder", &b, "--funding", &coins, "--out-dir", &w.h.p("early")]);
    assert!(!early.0 && early.2.contains("REFUSED: the point 1 is right, and an answer RIGHT may land from DAA 34730"), "{early:?}");
    for m in &w.members {
        w.sign(m, 33_520);
        let out = w.answer(m, 33_540, &[]);
        assert!(out.contains("price post: 1 record(s), DAA 33500"), "a row's dispute asks the price: {out}");
    }
    w.mine(33_545);
    let wa = w.folder("a-loop", &pointed, 33_530);
    let out = w.round(&w.a, &wa, 33_550, &["--submit"]);
    assert!(out.contains("a SHIELD: the point 1 of a wrong statement is disputed") && out.contains("price write: the committee's price of the market"), "{out}");
    w.mine(33_552);
    let out = w.round(&w.a, &wa, 33_560, &["--submit"]);
    assert!(out.contains("(point 2) by the committee's price note of DAA 33500: WRONG: the position again") && out.contains("== statement answer") && out.contains("SUBMITTED"), "{out}");
}

/// The same where no member posts: the shield is answered RIGHT at 1,200 DAA, and A's loop disputes the price of the
/// statement that stands again (point 2), which lapses unanswered 1,800 DAA later, sent by the loop.
#[test]
fn a_lie_shielded_in_a_silence_is_disputed_again_at_its_price() {
    let mut w = world("shieldquiet", "7", 33_500);
    let b = w.b.clone();
    let (_, pointed) = w.disputed_at(&b, "1");
    let (row, coins, o) = (w.script("KpfStmtAnswerRow"), w.coins.clone(), w.h.p("shield.out"));
    let out = w.h.ok(&["statement", "answer", "--statement", &pointed, "--script", &row, "--daa", "34730", "--funder", &b, "--funding", &coins, "--out-dir", &o]);
    assert!(out.contains("the point 1 is RIGHT: the statement stands again"), "{out}");
    let dry = format!("{o}/dry-run");
    w.block(34_735, vec![tx_in(&dry)]);
    let again = w.h.obj(&dry, "either-statement", 34_735);
    let wa = w.folder("a-loop", &again, 34_735);
    let out = w.round(&w.a, &wa, 34_750, &["--submit", "--jobs", "watch,keep,freeze"]);
    assert!(out.contains("dispute: the point 2") && out.contains("by DAA 35335") && out.contains("== statement dispute") && out.contains("SUBMITTED"), "{out}");
    assert!(!out.contains("== statement freeze"), "{out}");
    w.mine(34_760);
    let q = files(&wa, "-either-pointed.json").remove(0);
    let wb = w.folder("a-later", &q, 34_760);
    let out = w.round(&w.a, &wb, 36_559, &["--submit"]);
    assert!(!out.contains("== statement lapse"), "{out}");
    let out = w.round(&w.a, &wb, 36_560, &["--submit"]);
    assert!(out.contains("lapse: nobody answered the point 2") && out.contains("== statement lapse"), "{out}");
}

/// Decisions 357 and 358: B's right close disputed at its row by a stranger. B's loop has the note of its price written at
/// once, for a second dispute, and answers the row RIGHT when it is due.
#[test]
fn a_right_close_disputed_at_its_row_is_answered_when_due_and_its_note_written_before() {
    let mut w = world("rowright", "10", 33_500);
    let stranger = w.stranger.clone();
    let (_, pointed) = w.disputed_at(&stranger, "1");
    for m in &w.members {
        w.sign(m, 33_520);
        w.answer(m, 33_540, &[]);
    }
    w.mine(33_545);
    let wb = w.folder("b-loop", &pointed, 33_530);
    let out = w.round(&w.b, &wb, 33_550, &["--submit"]);
    assert!(out.contains("an answer RIGHT may land from DAA 34730") && out.contains("price write: the committee's price of the market") && !out.contains("== statement answer"), "{out}");
    assert_eq!(files(&wb, "-note.json").len(), 1, "{out}");
    w.mine(33_552);
    let out = w.round(&w.b, &wb, 34_729, &["--submit"]);
    assert!(!out.contains("== statement answer") && !out.contains("price write:"), "{out}");
    let out = w.round(&w.b, &wb, 34_730, &["--submit"]);
    assert!(out.contains("RIGHT: the statement stands again") && out.contains("== statement answer") && out.contains("SUBMITTED"), "{out}");
}

/// Item 6: a right close disputed by its own stater's key (B holds the position off): A's loop, the other side's,
/// answers it RIGHT from the posts (the note written, then cited).
#[test]
fn a_right_close_disputed_by_its_own_stater_is_priced_from_posts() {
    let mut w = world("self", "10", 33_500);
    let b = w.b.clone();
    let (_, pointed) = w.disputed(&b);
    for m in &w.members {
        w.sign(m, 33_520);
        w.answer(m, 33_540, &[]);
    }
    w.mine(33_545);
    let wa = w.folder("a-loop", &pointed, 33_530);
    let out = w.round(&w.a, &wa, 33_550, &["--submit"]);
    assert!(out.contains("the other side's own key disputes its price") && out.contains("answered by the committee's price note"), "{out}");
    assert!(out.contains("price write: the committee's price of the market") && out.contains("is 10 KAS"), "{out}");
    assert_eq!(files(&wa, "-note.json").len(), 1, "{out}");
    w.mine(33_552);
    let out = w.round(&w.a, &wa, 33_560, &["--submit"]);
    assert!(out.contains("an answer RIGHT may land from DAA 34730") && !out.contains("== statement answer"), "{out}");
    let out = w.round(&w.a, &wa, 34_730, &["--submit"]);
    assert!(out.contains("by the committee's price note of DAA 33500: RIGHT: the statement stands again"), "{out}");
}

/// Item 4: member 0 posts 10 KAS for 33,500 and, by another transaction of its key, 11: A's loop reads both, writes their
/// proof and sends `member forfeit`, the member emptied (the committee after holds 37 KAS of 67).
#[test]
fn two_posts_of_one_member_with_two_prices_are_forfeited() {
    let mut w = world("twice", "7", 33_500);
    let a = w.a.clone();
    let (_, pointed) = w.disputed(&a);
    for m in &w.members {
        w.sign(m, 33_520);
        w.answer(m, 33_540, &[]);
    }
    // (The second price, posted by the member's key on its other coin.)
    let k = kpf_cli::keys::load(std::path::Path::new(&w.members[0])).unwrap();
    let kp = secp256k1::Keypair::from_seckey_slice(&secp256k1::Secp256k1::new(), &k.secret).unwrap();
    let key = kp.x_only_public_key().0.serialize();
    let sp = kpf_protocol::committee::sign_price(&kp, &w.committee_id(), &w.market_id(), 33_500, 11 * KAS as i64);
    let coin = kpf_protocol::tx::KeyUtxo { outpoint: kaspa_consensus_core::tx::TransactionOutpoint { transaction_id: kaspa_consensus_core::tx::TransactionId::from_bytes(kpf_protocol::error::hex32(&format!("{:064x}", 0x7000)).unwrap()), index: 1 }, amount: 20 * KAS, daa: 30_000, key };
    let b = kpf_protocol::post::post_tx(&coin, &Post { committee: w.committee_id(), records: vec![Record { market: w.market_id(), sp }] }, kpf_protocol::tx::MIN_FEE_RATE).unwrap();
    let mut ks = kpf_protocol::tx::KeySet::new();
    ks.add_keypair(kp);
    w.mine(33_545);
    w.block(33_546, vec![b.sign(&ks).unwrap().tx]);
    let wa = w.folder("a-loop", &pointed, 33_530);
    let out = w.round(&w.a, &wa, 33_550, &["--committee", &w.committee, "--submit"]);
    assert!(out.contains("TWO PRICES: the key") && (out.contains("posted 10 and 11 KAS") || out.contains("posted 11 and 10 KAS")), "{out}");
    assert!(out.contains("member 0 of the committee") && out.contains("== member forfeit: a key that posted two prices for one time") && out.contains("SUBMITTED"), "{out}");
    assert_eq!(files(&wa, "-a.json").len() + files(&wa, "-b.json").len(), 2, "the proof's two signed prices");
    let after = files(&wa, "-committee.json");
    assert_eq!(after.len(), 1, "the committee after the forfeit: {out}");
    assert_eq!(read(&after[0])["amount"].as_u64().unwrap(), read(&w.committee)["amount"].as_u64().unwrap() - 30 * KAS, "member 0's 30 KAS gone");
    let out = w.round(&w.a, &wa, 33_551, &["--committee", &w.committee]);
    assert!(!out.contains("== member forfeit"), "sent once: {out}");
}

/// The founder's decision of build BAND (docs/DESIGN-PRICE-BAND.md, "As built, small"): a member's two prices of one
/// time are proof against it wherever they stand. (a) The three members post 10 KAS for 33,500 and, by another writer's
/// note in a block, member 0's attest carries a second price, 10.005 KAS (member 2's, 10, is the one it posted: the same
/// signature twice is no proof): A's loop reads the posts and the note and forfeits member 0, and only member 0.
#[test]
fn a_post_and_another_writers_note_with_two_prices_of_one_member_are_forfeited() {
    let mut w = world("notepost", "7", 33_500);
    let a = w.a.clone();
    let (_, pointed) = w.disputed(&a);
    for m in &w.members {
        w.sign(m, 33_520);
        w.answer(m, 33_540, &[]);
    }
    w.mine(33_545);
    // The posts alone: one price each, no proof (in a folder of its own: the note a dry round writes there would prove the
    // price, and the posts are not read where a note of the folder proves it).
    let first = w.folder("a-first", &pointed, 33_530);
    let out = w.round(&w.a, &first, 33_546, &["--committee", &w.committee]);
    assert!(out.contains("3 of the 3 member(s)") && !out.contains("TWO PRICES"), "{out}");
    let wa = w.folder("a-loop", &pointed, 33_530);
    // Another writer's note, in a block.
    let (note, _) = w.note(&w.table_copies()[0], &[(0, 1_000_500_000), (2, 1_000_000_000)], 0);
    w.block(33_548, vec![note]);
    let out = w.round(&w.a, &wa, 33_550, &["--committee", &w.committee, "--submit"]);
    assert!(out.contains("TWO PRICES: the key") && (out.contains("posted 10 and 10.005 KAS") || out.contains("posted 10.005 and 10 KAS")), "{out}");
    assert_eq!(out.matches("TWO PRICES").count(), 1, "member 0 alone: member 2 signed 10 twice, the same signature: {out}");
    assert!(out.contains("member 0 of the committee") && out.contains("== member forfeit: a key that posted two prices for one time") && out.contains("SUBMITTED"), "{out}");
    assert_eq!(files(&wa, "-a.json").len() + files(&wa, "-b.json").len(), 2, "the proof's two signed prices");
    let after = files(&wa, "-committee.json");
    assert_eq!(after.len(), 1, "the committee after the forfeit: {out}");
    assert_eq!(read(&after[0])["amount"].as_u64().unwrap(), read(&w.committee)["amount"].as_u64().unwrap() - 30 * KAS, "member 0's 30 KAS gone");
    let out = w.round(&w.a, &wa, 33_551, &["--committee", &w.committee]);
    assert!(!out.contains("== member forfeit"), "sent once: {out}");
}

/// As above with no post at all: two notes of two writers, the second written against the table output the first wrote
/// (the loop walks back along the table's spends), carry member 0's two prices (10.005 and 10 KAS); one note alone is no
/// proof. The loop forfeits member 0 from the notes' attests.
#[test]
fn two_notes_with_two_prices_of_one_member_are_forfeited() {
    let mut w = world("notes2", "7", 33_500);
    let a = w.a.clone();
    let (_, pointed) = w.disputed(&a);
    let wa = w.folder("a-loop", &pointed, 33_530);
    let (n1, next) = w.note(&w.table_copies()[0], &[(0, 1_000_500_000), (2, 1_000_000_000)], 0);
    w.block(33_546, vec![n1]);
    let out = w.round(&w.a, &wa, 33_547, &["--committee", &w.committee]);
    assert!(!out.contains("TWO PRICES"), "one note is no proof: {out}");
    let (n2, _) = w.note(&next, &[(0, 1_000_000_000), (1, 1_000_000_000), (2, 1_000_000_000)], 1);
    w.block(33_548, vec![n2]);
    let out = w.round(&w.a, &wa, 33_550, &["--committee", &w.committee, "--submit"]);
    assert!(posts(&w.submitted()).is_empty(), "no member posted");
    assert!(out.contains("TWO PRICES: the key") && (out.contains("posted 10 and 10.005 KAS") || out.contains("posted 10.005 and 10 KAS")), "{out}");
    assert_eq!(out.matches("TWO PRICES").count(), 1, "member 0 alone: {out}");
    assert!(out.contains("member 0 of the committee") && out.contains("== member forfeit: a key that posted two prices for one time") && out.contains("SUBMITTED"), "{out}");
    let after = files(&wa, "-committee.json");
    assert_eq!(after.len(), 1, "the committee after the forfeit: {out}");
    assert_eq!(read(&after[0])["amount"].as_u64().unwrap(), read(&w.committee)["amount"].as_u64().unwrap() - 30 * KAS, "member 0's 30 KAS gone");
    let out = w.round(&w.a, &wa, 33_551, &["--committee", &w.committee]);
    assert!(!out.contains("== member forfeit"), "sent once: {out}");
}

/// The loop's own note and another writer's: the loop writes its note from the posts (the three members' 10 KAS), which
/// proves the disputed price in its folder, so the posts are not read again; another writer's note in a block carries
/// member 0's second price. The loop still reads the notes against the table, its own and the other's, and forfeits.
#[test]
fn the_loops_own_note_and_another_writers_are_read_where_the_folder_proves_the_price() {
    let mut w = world("noteown", "7", 33_500);
    let a = w.a.clone();
    let (_, pointed) = w.disputed(&a);
    for m in &w.members {
        w.sign(m, 33_520);
        w.answer(m, 33_540, &[]);
    }
    w.mine(33_545);
    let wa = w.folder("a-loop", &pointed, 33_530);
    let out = w.round(&w.a, &wa, 33_550, &["--committee", &w.committee, "--submit"]);
    assert!(out.contains("price write: the committee's price of the market") && !out.contains("TWO PRICES"), "{out}");
    assert_eq!(files(&wa, "-note.json").len(), 1, "{out}");
    w.mine(33_552);
    let (note, _) = w.note(&w.table_copies()[3], &[(0, 1_000_500_000), (2, 1_000_000_000)], 0);
    w.block(33_554, vec![note]);
    let out = w.round(&w.a, &wa, 33_560, &["--committee", &w.committee, "--submit"]);
    assert!(!out.contains("posts: the market"), "the folder's note proves the price: the posts are not read again: {out}");
    assert!(out.contains("TWO PRICES: the key") && (out.contains("posted 10 and 10.005 KAS") || out.contains("posted 10.005 and 10 KAS")), "{out}");
    assert!(out.contains("member 0 of the committee") && out.contains("== member forfeit: a key that posted two prices for one time") && out.contains("SUBMITTED"), "{out}");
}

/// Members holding less than the quorum post (member 2's 15 KAS of the 45 a price needs): the loop says so, writes no
/// note, and the point lapses once its period is over; `committee show --seen` says who posted and who did not.
#[test]
fn members_below_the_quorum_make_no_note_and_the_point_lapses() {
    let mut w = world("quorum", "7", 33_500);
    let a = w.a.clone();
    let (_, pointed) = w.disputed(&a);
    w.sign(&w.members[2], 33_520);
    w.answer(&w.members[2], 33_540, &[]);
    w.mine(33_545);
    let wa = w.folder("a-loop", &pointed, 33_530);
    let out = w.round(&w.a, &wa, 33_550, &[]);
    assert!(out.contains("1 of the 3 member(s)") && out.contains("ALARM: the price of") && out.contains("reach no quorum"), "{out}");
    assert!(files(&wa, "-note.json").is_empty(), "{out}");
    // (Item 7: who posted for the disputed price, as the loop's folder read it.)
    let out = w.h.ok(&["committee", "show", "--committee", &w.committee, "--daa", "33560", "--seen", &wa]);
    assert!(out.contains("disputed prices of the last day, as the folders given read them: 1") && out.contains("member  0  posted for 0 of 1") && out.contains("member  1  posted for 0 of 1") && out.contains("member  2  posted for 1 of 1"), "{out}");
    // (A price point lapses P_PRICE after its dispute, 35,330, at a time of the loop's drawing within a period after.)
    let out = w.round(&w.a, &wa, 35_329, &[]);
    assert!(!out.contains("lapse: nobody answered"), "not before P_PRICE: {out}");
    let out = w.round(&w.a, &wa, 35_931, &[]);
    assert!(out.contains("lapse: nobody answered the point 2"), "{out}");
    assert!(files(&wa, "-note.json").is_empty(), "{out}");
}

/// A griefer disputes a right close (B's at 10 KAS) with no hint and no legs: the members read the market from the
/// statement's own transaction, which carries the position's legs (review IR13, IR13-3), hold them to it, and post at
/// once; B's loop writes nothing for them, writes the note from the posts and answers RIGHT. Nobody's hint is trusted.
#[test]
fn a_right_close_griefed_with_no_hint_is_answered_right_from_posts() {
    let mut w = world("nohint", "10", 33_500);
    assert!(kpf_protocol::post::legs_in(&w.stmt_tx.payload).is_some(), "the statement's own transaction carries the legs");
    let stranger = w.stranger.clone();
    let (dtx, pointed) = w.disputed_with(&stranger, vec![]);
    assert!(dtx.payload.is_empty());
    for m in &w.members {
        w.sign(m, 33_520);
        let out = w.answer(m, 33_540, &[]);
        assert!(out.contains("read from the statement's legs (the statement's own transaction), held to its own transaction") && out.contains("price post: 1 record(s), DAA 33500"), "{out}");
    }
    w.mine(33_545);
    let wb = w.folder("b-loop", &pointed, 33_530);
    let out = w.round(&w.b, &wb, 33_550, &["--submit"]);
    assert!(out.contains("price write: the committee's price of the market") && out.contains("is 10 KAS") && out.contains("from 3 member(s)' posts"), "{out}");
    assert!(!out.contains("== price legs"), "the loop writes no legs: {out}");
    w.mine(33_552);
    let out = w.round(&w.b, &wb, 34_730, &["--submit"]);
    assert!(out.contains("by the committee's price note of DAA 33500: RIGHT: the statement stands again"), "{out}");
}

/// A dispute whose hint names another market than its leg's (its legs as the tool writes them): the members take the
/// market of the statement's legs, held to its own transaction, and post for it.
#[test]
fn a_hint_naming_the_wrong_market_is_overridden_by_the_statements_legs() {
    let mut w = world("wronghint", "10", 33_500);
    let stranger = w.stranger.clone();
    let (t, _) = {
        let copy = w.script("KpfStmtDisputePoint");
        let stmt = w.stmt.clone();
        let (d, _) = w.h.build(&stranger, &["statement", "dispute", "--lib-unchecked", "--registry-unchecked", "--statement", &stmt, "--point", "2", "--script", &copy]);
        (tx_in(&d), d)
    };
    let mut payload = t.payload.clone();
    let at = kpf_protocol::post::ASK_TAG.len() + 32;
    payload[at..at + 32].copy_from_slice(&[0x77; 32]);
    let (_, pointed) = w.disputed_with(&stranger, payload);
    for m in &w.members {
        w.sign(m, 33_520);
        let out = w.answer(m, 33_540, &[]);
        assert!(out.contains("its hint names the market 7777777777777777 of DAA 33500; the statement's legs (read from the dispute's own payload, held to its own transaction) say the market") && out.contains("the statement's is taken"), "{out}");
        assert!(out.contains("price post: 1 record(s), DAA 33500"), "{out}");
    }
    w.mine(33_545);
    let wb = w.folder("b-loop", &pointed, 33_530);
    let out = w.round(&w.b, &wb, 33_550, &[]);
    assert!(out.contains("price write: the committee's price of the market") && out.contains("is 10 KAS"), "{out}");
}

/// The world's statement made again as of the time `t0` (its lock time, so another transaction; its legs as they
/// were), landed at `t0 + 10`: what `dispute_like` disputes at another time (no script runs it here).
fn restated(w: &W, t0: u64) -> Transaction {
    let mut t = w.stmt_tx.clone();
    t.lock_time = t0;
    t.finalize();
    w.block(t0 + 10, vec![t.clone()]);
    t
}

/// A dispute's transaction made again by the test with another time (its copy's argument and its hint; with `stmt`, of
/// that statement's own transaction, as a dispute of another time is), another point or another disputer: what a
/// member's loop reads of a dispute is its own transaction (no script runs it here).
fn dispute_like(base: &Transaction, prev: &Transaction, t0: Option<u64>, point: Option<i64>, dkey: Option<[u8; 32]>) -> Transaction {
    dispute_of_stmt(base, prev, t0, point, dkey, None)
}

fn dispute_of_stmt(base: &Transaction, prev: &Transaction, t0: Option<u64>, point: Option<i64>, dkey: Option<[u8; 32]>, stmt: Option<&Transaction>) -> Transaction {
    let code = kpf_protocol::bilateral_build::code_of("KpfStmtDisputeOpen").unwrap();
    let mut t = base.clone();
    let k = t.inputs.iter().position(|i| kpf_protocol::thin_read::pushes(&i.signature_script).and_then(|p| p.last().cloned()).is_some_and(|l| l == code)).expect("the copy's input");
    let mut p = kpf_protocol::thin_read::pushes(&t.inputs[k].signature_script).unwrap();
    let num = |v: i64| -> Vec<u8> {
        let mut b = vec![];
        let mut x = v.unsigned_abs();
        while x > 0 {
            b.push((x & 0xff) as u8);
            x >>= 8;
        }
        if b.last().is_some_and(|l| l & 0x80 != 0) {
            b.push(0);
        }
        if v < 0 {
            *b.last_mut().unwrap() |= 0x80;
        }
        b
    };
    if let Some(t0) = t0 {
        p[5] = num(t0 as i64);
    }
    if let Some(pt) = point {
        p[14] = num(pt);
    }
    if let Some(d) = dkey {
        p[13] = d.to_vec();
    }
    let mut s = vec![];
    for x in &p {
        if x.is_empty() {
            s.push(0x00);
        } else {
            s.extend(kpf_protocol::tx::push_data(x));
        }
    }
    t.inputs[k].signature_script = s;
    t.inputs[k].previous_outpoint = kaspa_consensus_core::tx::TransactionOutpoint { transaction_id: prev.id(), index: 1 };
    if let Some(st) = stmt {
        let o = t.inputs.iter().position(|i| kpf_protocol::thin_read::slot_of(&i.signature_script).is_some()).expect("the statement's input");
        t.inputs[o].previous_outpoint = kaspa_consensus_core::tx::TransactionOutpoint { transaction_id: st.id(), index: 0 };
    }
    if let (Some(t0), Some(a)) = (t0, Ask::read(&base.payload)) {
        t.payload = Ask { t0: t0 as i64, ..a }.payload();
    }
    t.finalize();
    t
}

/// K disputes at one time and at K times: one post a member a market and time a round (three records in one post), the
/// budget held (a member with --post-max below a post's fee posts nothing), and a round after it nothing again.
#[test]
fn many_disputes_make_one_post_a_round_within_the_budget() {
    let mut w = world("many", "7", 33_500);
    let a = w.a.clone();
    let (d1, _) = w.disputed(&a);
    let d2 = dispute_like(&d1, &d1, None, None, Some([0x5a; 32]));
    w.block(33_540, vec![d2.clone()]);
    let s3 = restated(&w, 33_600);
    let d3 = dispute_of_stmt(&d1, &d2, Some(33_600), None, None, Some(&s3));
    w.block(33_620, vec![d3.clone()]);
    let s4 = restated(&w, 33_700);
    let d4 = dispute_of_stmt(&d1, &d3, Some(33_700), None, None, Some(&s4));
    w.block(33_720, vec![d4]);
    for m in &w.members[..2] {
        for at in [33_520, 33_620, 33_720] {
            w.sign(m, at);
        }
    }
    let out = w.answer(&w.members[0], 33_730, &[]);
    assert_eq!(out.matches("== price post").count(), 1, "{out}");
    assert!(out.contains("price post: 3 record(s), DAA 33500, 33600, 33700"), "{out}");
    let p = posts(&w.submitted());
    assert_eq!((p.len(), p[0].records.len()), (1, 3), "one post of three records");
    let out = w.answer(&w.members[1], 33_731, &["--post-max", "0.0001"]);
    assert!(out.contains("NOT POSTED: the posts of the last day of the market") && out.contains("paid 0 KAS") && out.contains("beyond --post-max 0.0001 KAS a day a market"), "{out}");
    assert_eq!(posts(&w.submitted()).len(), 1, "the budget held");
    w.mine(33_735);
    let out = w.answer(&w.members[0], 33_740, &[]);
    assert_eq!(out.matches("posted already").count(), 3, "{out}");
    assert_eq!(posts(&w.submitted()).len(), 1, "nothing again");
}

/// A member outside the table of the time does not post; a post of a key outside the table and a post whose price was
/// changed are passed over by whoever reads them (`price posts`, `price write --from-chain`); a dispute of an end or a
/// row asks a post as a price's does (decision 357 of docs/DESIGN-STAKE-CAP.md), and a time posted is posted once.
#[test]
fn outsiders_bad_signatures_ends_and_rows_are_passed_over() {
    let mut w = world("outside", "7", 33_500);
    let a = w.a.clone();
    let (d1, _) = w.disputed(&a);
    w.sign(&w.outsider, 33_520);
    let out = w.answer(&w.outsider, 33_540, &[]);
    assert!(out.contains("not posted for DAA 33500: this key is not in the epoch table of its epoch [30000, 36000)"), "{out}");
    assert!(posts(&w.submitted()).is_empty());
    // Members 0 and 2 post from their loops, member 1 by hand (`price post`); a copy of member 0's post with its price
    // changed lands too, and a payment to member 0's address whose payload is the outsider's signed price.
    for m in &w.members {
        w.sign(m, 33_520);
    }
    w.answer(&w.members[0], 33_542, &[]);
    w.answer(&w.members[2], 33_542, &[]);
    let m1 = w.members[1].clone();
    let sp = files(&w.dir_of(&m1), ".json").into_iter().find(|f| f.contains("price-33500-")).unwrap();
    let out = w.h.ok(&["price", "post", "--signed-price", &sp, "--key", &m1, "--node", &w.url, "--dir", &w.dir_of(&m1), "--submit", "--out-dir", &w.h.p("m1.out")]);
    assert!(out.contains("post: 1 record(s)") && out.contains("SUBMITTED"), "{out}");
    let (ok, _, err) = w.h.run(&["price", "post", "--signed-price", &sp, "--key", &m1, "--node", &w.url, "--dir", &w.dir_of(&m1), "--submit", "--out-dir", &w.h.p("m1.out")]);
    assert!(!ok && err.contains("REFUSED: this key posted its price 10 KAS of DAA 33500"), "a time posted is refused by hand too: {err}");
    let ok_ = kpf_cli::keys::load(std::path::Path::new(&w.outsider)).unwrap();
    let okp = secp256k1::Keypair::from_seckey_slice(&secp256k1::Secp256k1::new(), &ok_.secret).unwrap();
    let okey = okp.x_only_public_key().0.serialize();
    let osp = kpf_protocol::committee::sign_price(&okp, &w.committee_id(), &w.market_id(), 33_500, 9 * KAS as i64);
    let ocoin = kpf_protocol::tx::KeyUtxo { outpoint: kaspa_consensus_core::tx::TransactionOutpoint { transaction_id: kaspa_consensus_core::tx::TransactionId::from_bytes(kpf_protocol::error::hex32(&format!("{:064x}", 0x7000 + 30)).unwrap()), index: 0 }, amount: 20 * KAS, daa: 30_000, key: okey };
    let m0 = kpf_cli::keys::party(&w.members[0], Network::Testnet10).unwrap();
    let gift = kpf_protocol::thin_build::send(&m0, KAS, Post { committee: w.committee_id(), records: vec![Record { market: w.market_id(), sp: osp }] }.payload(), kpf_protocol::thin_build::Payer { funds: &[ocoin], change_to: okey, rate: kpf_protocol::tx::MIN_FEE_RATE }).unwrap();
    let mut oks = kpf_protocol::tx::KeySet::new();
    oks.add_keypair(okp);
    let gift = gift.sign(&oks).unwrap().tx;
    let mine0 = w.submitted().into_iter().find(|t| post_of(t).is_some_and(|p| p.records[0].sp.key == kpf_cli::keys::party(&w.members[0], Network::Testnet10).unwrap())).unwrap();
    let mut bad = mine0.clone();
    bad.payload[kpf_protocol::post::POST_HEAD + 40] ^= 1;
    bad.finalize();
    w.mine(33_545);
    w.block(33_546, vec![bad, gift]);
    w.at(33_550);
    let out = w.h.ok(&["price", "posts", "--market", &w.market, "--t0", "33500", "--epoch-table", &w.table, "--node", &w.url, "--dir", &w.h.p("reader")]);
    assert!(out.contains("NOT A MEMBER of the table: passed over"), "{out}");
    assert!(out.contains("A BAD SIGNATURE: passed over"), "{out}");
    assert!(out.contains("attested: 10 KAS at DAA 33500, from 3 member(s)' posts"), "{out}");
    // (Item 3 by hand: `price write --from-chain`, the note from the same posts, a dry run.)
    let o = w.h.p("writer.out");
    let out = w.h.ok(&["price", "write", "--from-chain", "--market", &w.market, "--lib", &w.lib.genesis, "--t0", "33500", "--epoch-table", &w.table, "--node", &w.url, "--dir", &w.h.p("reader"), "--funder", &w.funder, "--funding", &w.coins, "--out-dir", &o]);
    assert!(out.contains("attested from the posts: 10 KAS at DAA 33500, 3 member(s)") && out.contains("== price write --from-chain"), "{out}");
    assert_eq!(files(&format!("{o}/dry-run"), "-note.json").len(), 1, "{out}");
    // An end and a row disputed: the post asked, made already.
    let end = dispute_like(&d1, &d1, None, Some(0), Some([0x61; 32]));
    let row = dispute_like(&d1, &end, None, Some(1), Some([0x62; 32]));
    w.block(33_560, vec![end, row]);
    let out = w.answer(&w.members[1], 33_570, &[]);
    assert!(!out.contains("it asks no post") && out.contains("posted already: its price 10 KAS of DAA 33500"), "{out}");
}

/// Recommendation 4: an epoch nobody rolled. B's close of 35,900 is disputed at 35,930; member 0 answers at 36,050, past
/// the epoch [33,000, 36,000): its loop rolls the committee first (no table covers the present), then posts its kept
/// signature of 35,900 (the old epoch's tables stand until 39,000).
#[test]
fn an_epoch_nobody_rolled_is_rolled_by_the_members_loop_before_it_posts() {
    let mut w = world("roll", "7", 35_900);
    let a = w.a.clone();
    let (_, _) = w.disputed(&a);
    w.sign(&w.members[0], 35_920);
    let out = w.answer(&w.members[0], 36_050, &["--committee", &w.committee]);
    let roll = out.find("roll: no epoch table covers the present DAA 3605").filter(|_| out.contains("the committee rolled by 1 epoch(s) to the epoch [36000, 39000), its 4 epoch tables (serving [33000, 39000))")).unwrap_or_else(|| panic!("{out}"));
    let post = out.find("price post: 1 record(s), DAA 35900").unwrap_or_else(|| panic!("{out}"));
    assert!(roll < post && out.contains("== committee roll (a member's loop)"), "{out}");
    assert_eq!(w.submitted().len(), 2, "the roll and the post");
    // The member's next round: the present is covered by the table its roll wrote; nothing rolled again.
    w.mine(36_055);
    let out = w.answer(&w.members[0], 36_060, &["--committee", &w.committee]);
    assert!(!out.contains("== committee roll"), "{out}");
}

/// docs/LIVE-61.md, finding 5: on a node whose relay floor waits a minute and a half, the roll and the post pay the
/// cheapest rate estimated to land within half a minute's half. Before: the floor, and no table and no price until then.
#[test]
fn a_roll_and_a_post_on_a_busy_node_pay_what_lands_soon() {
    let mut w = world("roll-busy", "7", 35_900);
    let a = w.a.clone();
    let (_, _) = w.disputed(&a);
    w.sign(&w.members[0], 35_920);
    w.node.lock().unwrap().busy = true;
    let out = w.answer(&w.members[0], 36_050, &["--committee", &w.committee]);
    let paid = |title: &str| -> (f64, f64) {
        let l = out.split(&format!("== {title}")).nth(1).and_then(|x| x.lines().find(|l| l.contains("fee ") && l.contains("compute mass"))).unwrap_or_else(|| panic!("{title}: {out}")).to_string();
        let n = |k: &str| l.split(k).nth(1).unwrap().split_whitespace().next().unwrap().parse::<f64>().unwrap();
        (n("fee ") * 1e8, n("compute mass ").max(n("storage mass ")))
    };
    for title in ["committee roll (a member's loop)", "price post"] {
        let (fee, mass) = paid(title);
        assert!((fee / mass - 180.0).abs() < 1.0, "{title}: {} sompi a gram: {out}", fee / mass);
    }
}

/// The kept signature of `key` of the time `t0` in its folder (`posts::kept_name`).
fn kept_file(w: &W, key: &str, t0: u64) -> Option<PathBuf> {
    let dir = w.dir_of(key);
    std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()).find(|p| p.file_name().unwrap().to_string_lossy().starts_with(&format!("price-{t0}-")) && p.to_string_lossy().ends_with(".json"))
}

/// Decision 137 (17 December 2026, market m-o3b: three members' answer rounds failed every round on a frame of 17 to 20
/// MB over the connection's limit of 16 MiB, and their day posts were never sent). The node's first answer under a
/// covenant id is over that limit: the connection is let go, the round runs again at once on a fresh one, and the day
/// is posted.
#[test]
fn a_reply_over_the_connections_limit_costs_a_connection_not_the_day_post() {
    let w = world("oversize", "10", 33_500);
    let hour = kpf_protocol::options::market_hour(&w.market_id());
    let d = 33_600 + 100 * hour as u64;
    let m0 = w.members[0].clone();
    w.sign(&m0, d + 20);
    w.node.lock().unwrap().oversize.push("getUtxosByCovenantIds".into());
    let out = w.answer(&m0, d + 40, &["--post-days", "--day-daa", "2400"]);
    assert!(out.contains("Message too long"), "the frame over the limit: {out}");
    assert!(out.contains("the answers' connection to the node failed: let go, and the round run again on a fresh one"), "{out}");
    assert!(out.contains(&format!("price post: 1 record(s), DAA {d}")) && out.contains("SUBMITTED"), "THE CORRECTION: {out}");
    assert_eq!(posts(&w.submitted()).len(), 1, "posted once");
    assert!(w.node.lock().unwrap().oversize.is_empty());
}

/// Decision 138 (17 December 2026, market m-o3b: the members' answer rounds failed through their market's day, and
/// once begun again their signature of the day was gone with the 200 grid times kept, and the day's ten minutes past).
/// A member's loop begun again 6,520 DAA after its market's day (beyond the ten minutes a round looks back), its
/// signatures kept ten grid times: the day's signature stays through the signer's clearing, and is posted; it stays in
/// the folder until the post is read in the chain (its mark), and leaves with the others at the next clearing after.
#[test]
fn a_day_missed_is_posted_by_the_next_loop_and_its_signature_kept_until_seen() {
    let w = world("dayback", "10", 33_500);
    let hour = kpf_protocol::options::market_hour(&w.market_id());
    let d = 33_600 + 100 * hour as u64;
    let m0 = w.members[0].clone();
    w.sign(&m0, d + 20);
    let day = kept_file(&w, &m0, d).expect("the day's signature kept");
    let args = ["--post-days", "--day-daa", "2400", "--keep", "10"];
    let out = w.answer(&m0, d + 6_520, &args);
    assert!(out.contains(&format!("the day of its market at DAA {d}: its kept signature posted unasked")) && out.contains(&format!("price post: 1 record(s), DAA {d}")) && out.contains("SUBMITTED"), "THE CORRECTION: {out}");
    assert!(day.is_file(), "kept until its post is seen in the chain");
    let sent = posts(&w.submitted());
    assert_eq!((sent.len(), sent[0].records[0].sp.t0), (1, d as i64));
    // (Its post landed: the next round reads it, marks the day, and posts nothing.)
    w.mine(d + 6_525);
    let out = w.answer(&m0, d + 6_530, &args);
    assert!(!out.contains("price post:"), "{out}");
    let mark = format!("{}/day-post-{d}-{}.seen", w.dir_of(&m0), &kpf_protocol::error::to_hex(&w.market_id())[..8]);
    assert!(std::path::Path::new(&mark).is_file(), "the day marked seen");
    // (Seen: the next signature's round lets it go with the others.)
    w.answer(&m0, d + 6_620, &args);
    assert!(!day.exists(), "the day's signature, seen, left the folder");
}

/// Options, step O0 (docs/DESIGN-OPTIONS.md 2.8, 1 and 8.2, 2): a member's loop with `--post-days` posts its kept
/// signature of a day of its market unasked, nothing disputed; here a shorter day of a measurement (`--day-daa 2400`: the
/// market's days at 100 h of every 2,400 DAA). Posted once: its next round posts nothing, by its journal. A loop without
/// `--post-days` posts nothing; `--post-days` is of `--answer`, and `--day-daa` of `--post-days`.
#[test]
fn a_member_posts_its_markets_day_unasked() {
    let w = world("days", "10", 33_500);
    let hour = kpf_protocol::options::market_hour(&w.market_id());
    let d = 33_600 + 100 * hour as u64;
    assert!(kpf_protocol::options::is_day_of(&w.market_id(), d as i64, 2_400));
    for m in &w.members {
        w.sign(m, d + 20);
    }
    let out = w.answer(&w.members[0], d + 40, &["--post-days", "--day-daa", "2400"]);
    assert!(out.contains("--post-days: at each grid time that is a day of this market") && out.contains("a SHORTER DAY of a measurement"), "{out}");
    assert!(out.contains(&format!("the day of its market at DAA {d}: its kept signature posted unasked")) && out.contains(&format!("price post: 1 record(s), DAA {d}")) && out.contains("SUBMITTED"), "{out}");
    let sent = posts(&w.submitted());
    assert_eq!(sent.len(), 1);
    assert_eq!((sent[0].records[0].sp.t0, sent[0].records[0].market), (d as i64, w.market_id()));
    // (Its next round: posted, by its journal. Another member's loop without --post-days: nothing asked of it.)
    w.mine(d + 45);
    let out = w.answer(&w.members[0], d + 50, &["--post-days", "--day-daa", "2400"]);
    assert!(!out.contains("price post:"), "{out}");
    let out = w.answer(&w.members[1], d + 55, &[]);
    assert!(!out.contains("price post:"), "{out}");
    assert_eq!(w.submitted().len(), 1, "nothing new sent");
    // (Its day posted by a second member: two posts of the day.)
    let out = w.answer(&w.members[1], d + 60, &["--post-days", "--day-daa", "2400"]);
    assert!(out.contains(&format!("price post: 1 record(s), DAA {d}")), "{out}");
    // (The flags' rules.)
    let m = w.market.clone();
    let (ok, out, err) = w.h.run(&["member", "run", "--once", "--daa", "33700", "--price", "10", "--market", &m, "--key", &w.members[2], "--post-days"]);
    assert!(!ok && format!("{out}{err}").contains("are of --answer"), "{out}{err}");
    let (ok, out, err) = w.h.run(&["member", "run", "--answer", "--once", "--daa", "33700", "--price", "10", "--market", &m, "--key", &w.members[2], "--day-daa", "2400", "--node", &w.url, "--lib", &w.lib.genesis]);
    assert!(!ok && format!("{out}{err}").contains("--day-daa N is the day of --post-days"), "{out}{err}");
    let (ok, out, err) = w.h.run(&["member", "run", "--answer", "--once", "--daa", "33700", "--price", "10", "--market", &m, "--key", &w.members[2], "--post-days", "--day-daa", "3000", "--node", &w.url, "--lib", &w.lib.genesis, "--dir", &w.dir_of(&w.members[2])]);
    assert!(!ok && format!("{out}{err}").contains("--day-daa is a multiple of 2400"), "{out}{err}");
}
