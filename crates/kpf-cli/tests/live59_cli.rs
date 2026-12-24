//! Live run 59's findings in the loop and at the command line (docs/LIVE-59.md, "What the run found"; docs/DESIGN-STAKE-CAP.md,
//! "As built, after live run 59", decisions 255 to 260). The loop runs as the command, one round a run, on a node served
//! on this machine (`live58_cli.rs`'s: its chain the world's transactions, a transaction spending what a waiting one
//! spends refused, what waits put into a block where the test says, and here into the virtual block alone, accepted
//! before any chain block of its landing is given); or over its folder alone. The node does not run scripts.
//!
//! - `decision_255_the_loops_own_freeze_that_landed_is_read_from_its_file` (finding 3 (a)): the round after the loop's
//!   own freeze landed, no chain block of its landing given yet, the statement it spent is read from the frozen
//!   statement's file, said. Before: an alarm "its spender is not read yet".
//! - `decision_256_what_a_waiting_send_spends_is_left_to_it` (finding 3 (b), and decision 260): a lapse and an apply sent
//!   in one round; the next round, while they wait, neither is built again, each said in a plain line. Before: the
//!   apply built again, refused, an alarm (and the lapse not sent in the round it could be).
//! - `decision_257_a_verdict_is_built_once_its_lock_time_has_passed` (finding 3 (c)): at the score of the round's close
//!   no verdict is built; at the next it is sent. Before: built a DAA early, refused, an alarm.
//! - `decision_258_an_emptied_liar_is_said_once` (finding 8): a key that signed the lie and holds no member, a record of
//!   the folder holding the lie's time: said once in two rounds, no alarm; with no record, one alarm in two rounds.
//!   Before: "charge its exit by hand" alarmed every round.
//! - `decision_259_a_second_close_takes_another_copy` (finding 6): two closes of one key pair at one grid time, each a
//!   command of its own: the second passes over the copy of KpfBiState the first took. Before: either took any copy.

#![allow(dead_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, Mutex};

use kaspa_consensus_core::tx::{Transaction, TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_cli::files::ObjFile;
use kpf_protocol::bilateral::BilateralObj;
use kpf_protocol::error::{from_hex, to_hex};
use kpf_protocol::hold::Struck;
use kpf_protocol::network::{p2sh_address, spk_address, Network};
use kpf_protocol::oracle_build::OObj;
use serde_json::{json, Value};

const KAS: u64 = 100_000_000;

// ------------------------------------------------------------------------------------------- the node

/// The node: its DAA score; its chain blocks, each with the DAA score it landed at and the transactions it accepted; the
/// outputs of a table before them (`base`); what waits, put into a block by `mine`. A transaction that spends what a
/// waiting one spends is refused ("already spent by transaction ... in the memory pool"), unless it is sent as its
/// replacement; one that spends what is not there, as an orphan. Every submission is kept with the score it came at and
/// whether it was refused.
struct Mini {
    daa: u64,
    chain: Vec<(String, u64, Vec<Transaction>)>,
    /// What the virtual block accepted, at its landing, that no chain block of that score gives yet (`virt`).
    virt: Vec<(u64, Vec<Transaction>)>,
    waiting: Vec<Transaction>,
    base: BTreeMap<String, Vec<Value>>,
    made: usize,
    submits: Vec<(u64, Transaction, Option<String>)>,
}

impl Mini {
    fn new(daa: u64, base: BTreeMap<String, Vec<Value>>) -> Mini {
        Mini { daa, chain: vec![("c0".to_string(), 30_000, vec![])], virt: vec![], waiting: vec![], base, made: 0, submits: vec![] }
    }

    fn ins(t: &Transaction) -> BTreeSet<(String, u32)> {
        t.inputs.iter().map(|i| (i.previous_outpoint.transaction_id.to_string(), i.previous_outpoint.index)).collect()
    }

    fn in_chain(&self, t: &Transaction) -> Option<String> {
        let ins = Mini::ins(t);
        self.chain.iter().flat_map(|(_, _, b)| b.iter()).chain(self.virt.iter().flat_map(|(_, b)| b.iter())).find(|x| x.id() != t.id() && x.inputs.iter().any(|i| ins.contains(&(i.previous_outpoint.transaction_id.to_string(), i.previous_outpoint.index)))).map(|x| x.id().to_string())
    }

    fn waiting_on(&self, t: &Transaction) -> Vec<TransactionId> {
        let ins = Mini::ins(t);
        self.waiting.iter().filter(|x| x.id() != t.id() && x.inputs.iter().any(|i| ins.contains(&(i.previous_outpoint.transaction_id.to_string(), i.previous_outpoint.index)))).map(|x| x.id()).collect()
    }

    fn outputs(&self) -> BTreeMap<String, Vec<Value>> {
        let mut set: BTreeMap<(String, u32), (String, Value)> = BTreeMap::new();
        for (a, es) in &self.base {
            for e in es {
                set.insert((e["outpoint"]["transactionId"].as_str().unwrap().to_string(), e["outpoint"]["index"].as_u64().unwrap() as u32), (a.clone(), e.clone()));
            }
        }
        for (daa, txs) in self.chain.iter().map(|(_, d, b)| (d, b)).chain(self.virt.iter().map(|(d, b)| (d, b))) {
            for t in txs {
                for i in &t.inputs {
                    set.remove(&(i.previous_outpoint.transaction_id.to_string(), i.previous_outpoint.index));
                }
                for (k, o) in t.outputs.iter().enumerate() {
                    let at = spk_address(&o.script_public_key, Network::Testnet10).expect("an address");
                    let mut u = json!({"amount": o.value, "blockDaaScore": daa, "scriptPublicKey": kpf_protocol::tx::spk_hex(&o.script_public_key)});
                    if let Some(c) = o.covenant {
                        u["covenantId"] = json!(c.covenant_id.to_string());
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

    /// A chain block at `daa` of `txs`.
    fn block(&mut self, daa: u64, txs: Vec<Transaction>) {
        self.made += 1;
        self.chain.push((format!("k{}", self.made), daa, txs));
    }

    /// What waits is accepted by the virtual block at `daa` (its outputs listed, its inputs spent), and no chain block of
    /// that score gives it yet; the score is `daa`.
    fn virt(&mut self, daa: u64) {
        self.daa = daa;
        let w = std::mem::take(&mut self.waiting);
        self.virt.push((daa, w));
    }

    /// What waits goes into a block at `daa`, and the score is `daa`.
    fn mine(&mut self, daa: u64) {
        self.daa = daa;
        let w = std::mem::take(&mut self.waiting);
        if !w.is_empty() {
            self.block(daa, w);
        }
    }

    fn submit(&mut self, t: Transaction, replace: bool) -> Result<Value, String> {
        let id = t.id().to_string();
        if let Some(by) = self.in_chain(&t) {
            return Err(format!("node rejected the request: transaction {id} is an orphan where orphan is disallowed (its input was spent by {by})"));
        }
        let on = self.waiting_on(&t);
        match (on.first(), replace) {
            (Some(by), false) => return Err(format!("node rejected the request: Rejected transaction {id}: output of it already spent by transaction {by} in the memory pool")),
            (None, true) => return Err(format!("node rejected the request: Rejected transaction {id}: a replacement replaces no transaction")),
            (Some(_), true) => self.waiting.retain(|x| !on.contains(&x.id())),
            (None, false) => {}
        }
        let outs = self.outputs();
        let standing: BTreeSet<(String, u64)> = outs.values().flatten().map(|e| (e["outpoint"]["transactionId"].as_str().unwrap().to_string(), e["outpoint"]["index"].as_u64().unwrap())).collect();
        for i in &t.inputs {
            let o = (i.previous_outpoint.transaction_id.to_string(), i.previous_outpoint.index as u64);
            if !standing.contains(&o) && !self.waiting.iter().any(|w| w.id() == i.previous_outpoint.transaction_id && (i.previous_outpoint.index as usize) < w.outputs.len()) {
                return Err(format!("node rejected the request: transaction {id} is an orphan where orphan is disallowed (its input {}:{} is not there)", o.0, o.1));
            }
        }
        if !self.waiting.iter().any(|w| w.id() == t.id()) {
            self.waiting.push(t);
        }
        Ok(json!({"transactionId": id}))
    }

    fn virtual_chain(&self, start: &str) -> Result<Value, String> {
        let from = self.chain.iter().position(|(h, _, _)| h == start).ok_or_else(|| format!("node rejected the request: cannot find header {start}"))?;
        let added: Vec<&(String, u64, Vec<Transaction>)> = self.chain[from + 1..].iter().collect();
        Ok(json!({
            "removedChainBlockHashes": [],
            "addedChainBlockHashes": added.iter().map(|(h, _, _)| h.clone()).collect::<Vec<_>>(),
            "acceptedTransactionIds": added.iter().map(|(h, _, t)| json!({"acceptingBlockHash": h, "acceptedTransactionIds": t.iter().map(|x| x.id().to_string()).collect::<Vec<_>>()})).collect::<Vec<_>>(),
        }))
    }

    fn get_block(&self, h: &str) -> Option<Value> {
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

    /// What waits that spends an output listed at each address.
    fn waiting_by(&self, addresses: &[Value]) -> Value {
        let outs = self.outputs();
        let entries: Vec<Value> = addresses
            .iter()
            .filter_map(Value::as_str)
            .map(|a| {
                let here: BTreeSet<(String, u64)> = outs.get(a).into_iter().flatten().map(|e| (e["outpoint"]["transactionId"].as_str().unwrap().to_string(), e["outpoint"]["index"].as_u64().unwrap())).collect();
                let sending: Vec<Value> = self.waiting.iter().filter(|t| t.inputs.iter().any(|i| here.contains(&(i.previous_outpoint.transaction_id.to_string(), i.previous_outpoint.index as u64)))).map(|t| json!({"transaction": kpf_protocol::tx::rpc_json(t)})).collect();
                json!({"address": a, "sending": sending, "receiving": []})
            })
            .collect();
        json!({ "entries": entries })
    }

    fn answer(&mut self, method: &str, p: &Value) -> Result<Value, String> {
        let d = self.daa;
        match method {
            "getUtxosByAddresses" => {
                let outs = self.outputs();
                Ok(json!({ "entries": p["addresses"].as_array().unwrap().iter().flat_map(|a| outs.get(a.as_str().unwrap()).cloned().unwrap_or_default()).collect::<Vec<_>>() }))
            }
            "getBlockDagInfo" => Ok(json!({"network": "testnet-10", "virtualDaaScore": d, "sink": self.chain.last().unwrap().0})),
            "getSinkBlueScore" => Ok(json!({"blueScore": d})),
            "getUtxosByCovenantIds" => Ok(kpf_cli::node::fake::under(&self.outputs().into_values().flatten().collect::<Vec<_>>(), p)),
            "getTransactionsByAcceptingBlock" => {
                let txs: Vec<(u64, &Transaction)> = self.chain.iter().flat_map(|(_, d, b)| b.iter().map(move |t| (*d, t))).collect();
                kpf_cli::node::fake::accepted(&txs, &self.base.values().flatten().cloned().collect::<Vec<_>>(), p)
            }
            "getVirtualChainFromBlock" => self.virtual_chain(p["startHash"].as_str().unwrap_or("")),
            "getBlock" => self.get_block(p["hash"].as_str().unwrap_or("")).ok_or_else(|| format!("node rejected the request: block {} not found", p["hash"])),
            "getMempoolEntry" => {
                let id = p["transactionId"].as_str().unwrap_or("");
                if self.waiting.iter().any(|t| t.id().to_string() == id) {
                    Ok(json!({"mempoolEntry": {"transaction": {}}}))
                } else {
                    Err("transaction not found in the mempool".into())
                }
            }
            "getMempoolEntriesByAddresses" => Ok(self.waiting_by(p["addresses"].as_array().map(Vec::as_slice).unwrap_or(&[]))),
            "submitTransaction" | "submitTransactionReplacement" => {
                let t = kpf_protocol::tx::tx_from_rpc_json(&p["transaction"]).unwrap();
                let r = self.submit(t.clone(), method == "submitTransactionReplacement");
                self.submits.push((d, t, r.as_ref().err().cloned()));
                r
            }
            "subscribe" | "unsubscribe" => Ok(json!({"id": 1})),
            "getFeeEstimate" => Ok(json!({"estimate": {"priorityBucket": {"feerate": 100.0, "estimatedSeconds": 0.9}, "normalBuckets": [{"feerate": 100.0, "estimatedSeconds": 4.0}], "lowBuckets": [{"feerate": 100.0, "estimatedSeconds": 9.0}]}})),
            x => Err(format!("the test's node answers no {x}")),
        }
    }
}

/// The node of this test at `localhost`, on a port of its own.
fn serve(st: Arc<Mutex<Mini>>) -> String {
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

/// The node of a test and its address.
struct Node {
    st: Arc<Mutex<Mini>>,
    url: String,
}

impl Node {
    fn start(daa: u64, base: BTreeMap<String, Vec<Value>>) -> Node {
        let st = Arc::new(Mutex::new(Mini::new(daa, base)));
        let url = serve(st.clone());
        Node { st, url }
    }
    fn at(&self, daa: u64) {
        self.st.lock().unwrap().daa = daa;
    }
    fn mine(&self, daa: u64) {
        self.st.lock().unwrap().mine(daa);
    }
    fn virt(&self, daa: u64) {
        self.st.lock().unwrap().virt(daa);
    }
    fn block(&self, daa: u64, txs: Vec<Transaction>) {
        self.st.lock().unwrap().block(daa, txs);
    }
    /// The submissions from the `k`th on: the score, the transaction, and the refusal where it was refused.
    fn submits_from(&self, k: usize) -> Vec<(u64, Transaction, Option<String>)> {
        self.st.lock().unwrap().submits[k..].to_vec()
    }
    fn submits(&self) -> usize {
        self.st.lock().unwrap().submits.len()
    }
    fn waiting(&self) -> Vec<Transaction> {
        self.st.lock().unwrap().waiting.clone()
    }
    fn landed(&self, t: &Transaction) -> bool {
        self.st.lock().unwrap().chain.iter().any(|(_, _, b)| b.iter().any(|x| x.id() == t.id()))
    }
}

/// The outputs that stand after `txs`, by address, as a node lists them: those of an object (under a covenant, or of a
/// script that is no key's: a judge stake), not the plain coins of the dry runs' funders.
fn standing(txs: &[(Transaction, u64)]) -> BTreeMap<String, Vec<Value>> {
    let mut set: BTreeMap<(String, u32), (String, Value)> = BTreeMap::new();
    for (t, daa) in txs {
        for i in &t.inputs {
            set.remove(&(i.previous_outpoint.transaction_id.to_string(), i.previous_outpoint.index));
        }
        for (k, o) in t.outputs.iter().enumerate() {
            if o.covenant.is_none() && o.script_public_key.script().len() == 34 {
                continue;
            }
            let at = spk_address(&o.script_public_key, Network::Testnet10).expect("an address");
            let mut u = json!({"amount": o.value, "blockDaaScore": daa, "scriptPublicKey": kpf_protocol::tx::spk_hex(&o.script_public_key)});
            if let Some(c) = o.covenant {
                u["covenantId"] = json!(c.covenant_id.to_string());
            }
            set.insert((t.id().to_string(), k as u32), (at.clone(), json!({"address": at, "outpoint": {"transactionId": t.id().to_string(), "index": k}, "utxoEntry": u})));
        }
    }
    let mut out: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    for (_, (at, e)) in set {
        out.entry(at).or_default().push(e);
    }
    out
}

/// The object of a file added to what stands, landed at `daa`.
fn add(base: &mut BTreeMap<String, Vec<Value>>, f: &ObjFile, daa: u64) {
    let at = p2sh_address(&f.redeem, Network::Testnet10);
    let spk = kpf_protocol::tx::p2sh_spk(&f.redeem);
    let mut u = json!({"amount": f.amount, "blockDaaScore": daa, "scriptPublicKey": kpf_protocol::tx::spk_hex(&spk)});
    if f.covenant_id != Hash::default() {
        u["covenantId"] = json!(f.covenant_id.to_string());
    }
    base.entry(at.clone()).or_default().push(json!({"address": at, "outpoint": {"transactionId": f.op.transaction_id.to_string(), "index": f.op.index}, "utxoEntry": u}));
}

/// A coin of 1,000 KAS of the key `key` (a key file) added to what stands, landed at 30,000.
fn coin(base: &mut BTreeMap<String, Vec<Value>>, key: &str, n: u8) {
    let k = kpf_cli::keys::party(key, Network::Testnet10).unwrap();
    let spk = kpf_protocol::tx::p2pk_spk(&k);
    let at = spk_address(&spk, Network::Testnet10).unwrap();
    let e = json!({"address": at, "outpoint": {"transactionId": to_hex(&[n; 32]), "index": 0}, "utxoEntry": {"amount": 1_000 * KAS, "blockDaaScore": 30_000, "scriptPublicKey": kpf_protocol::tx::spk_hex(&spk)}});
    base.entry(at).or_default().push(e);
}

fn read(f: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap()
}

/// The transaction of a command's dry run in `dir` (its one transaction's file).
fn tx_in(dir: &str) -> Transaction {
    let f = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).find(|p| p.to_string_lossy().ends_with("-tx.json")).expect("a transaction's file");
    tx_at(&f.display().to_string())
}

fn tx_at(f: &str) -> Transaction {
    kpf_protocol::tx::tx_from_rpc_json(&read(f)["transaction"]).unwrap()
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64
}

/// A feed's log: one line a (tick, price).
fn log(h: &H, name: &str, lines: &[(i64, &str)]) -> String {
    let p = h.p(name);
    let t = now_ms();
    std::fs::write(&p, lines.iter().map(|(k, x)| format!("{}\n", json!({"tick": k, "t": t, "p": x.parse::<f64>().unwrap()}))).collect::<String>()).unwrap();
    p
}

/// A folder of the loop holding copies of `files`, each under its own name.
fn folder(h: &H, name: &str, files: &[&str]) -> String {
    let d = h.p(name);
    std::fs::create_dir_all(&d).unwrap();
    for f in files {
        std::fs::copy(f, format!("{d}/{}", std::path::Path::new(f).file_name().unwrap().to_string_lossy())).unwrap();
    }
    d
}

/// The file `like` with the object `o` in place of its own (its script, its state).
fn write_obj(like: &Value, o: &BilateralObj, path: &str) {
    let mut v = like.clone();
    let lib: [u8; 32] = from_hex(v["library"].as_str().unwrap()).unwrap().try_into().unwrap();
    v["bilateral"] = json!(to_hex(&o.encode()));
    v["redeem"] = json!(to_hex(&kpf_protocol::thin_artifacts::kit().object(&lib, &o.hash())));
    v["state"] = json!(format!("{o:?}"));
    std::fs::write(path, serde_json::to_string_pretty(&v).unwrap()).unwrap();
}

/// One round of the loop of `keys` over `dir` on the node, sending, its funder's coins the node's: what it printed.
fn round(h: &H, node: &Node, daa: u64, dir: &str, keys: &str, funder: &str, more: &[&str]) -> String {
    node.at(daa);
    let mut v: Vec<&str> = vec!["executor", "run", "--dir", dir, "--keys", keys, "--node", &node.url, "--funder", funder, "--out-dir", dir, "--submit", "--rounds", "1"];
    v.extend(more);
    h.ok(&v)
}

/// The judge stake object of a file: its status and owner.
fn stake_of(f: &str) -> kpf_protocol::judge::Js {
    match OObj::decode(&ObjFile::load(f).unwrap().redeem).unwrap() {
        OObj::Stake(s) => s,
        o => panic!("{f} is a {}", o.kind()),
    }
}

/// The ALARM lines of a round's output.
fn alarms(out: &str) -> Vec<&str> {
    out.lines().filter(|l| l.starts_with("ALARM:")).collect()
}

// ------------------------------------------------------------------------------------------- the worlds

/// The flags of a committee whose charges of 5 KAS wait 300 DAA, judged by stakes of 20 KAS aged 200 DAA in rounds of
/// 100 (`live56_cli.rs`'s), four members of 10 KAS at the least.
const FAST: [&str; 16] = ["--charge-bond", "5", "--charge-daa", "300", "--judge-age-daa", "200", "--judge-unbond-daa", "200", "--judge-round-daa", "100", "--judge-min-stake", "20", "--min-member-stake", "10", "--min-total", "30"];

/// Three liars of four: the committee of `FAST` (not struck), four members of 10 KAS, rolled to 33,000 (its epoch table
/// [33,000, 36,000)); `stakes` judge stakes of 20 KAS of the funder's (30,000); members 0, 1 and 2 sign 20 KAS for the
/// time 33,500 of its market (the feed 10) and post it (`posts`, a block at 33,520); the loop's folder holds the lie
/// seen of that time (as its job freeze writes it) and a log of the feed.
struct Liars {
    h: H,
    funder: String,
    members: Vec<String>,
    rolled: String,
    table: String,
    market: String,
    stakes: Vec<String>,
    posts: Vec<Transaction>,
    dir: String,
    feed: String,
    base: Vec<(Transaction, u64)>,
}

fn liars(tag: &str, stakes: usize) -> Liars {
    let mut h = H::new(tag);
    let funder = h.key("funder");
    let members: Vec<String> = (0..4).map(|i| h.key(&format!("member{i}"))).collect();
    let genesis = h.p("committee.json");
    let mut args = vec!["committee", "create", "--daa", "30000", "--out", &genesis];
    args.extend(FAST);
    let (d, _) = h.build(&funder, &args);
    let mut base = vec![(tx_in(&d), 30_000)];
    let mut committee = h.obj(&d, "committee", 30_000);
    for (i, m) in members.iter().enumerate() {
        let (d, _) = h.build(&funder, &["member", "join", "--committee", &committee, "--genesis", &genesis, "--member", &i.to_string(), "--amount", "10", "--owner", m]);
        base.push((tx_in(&d), 30_100 + i as u64));
        committee = h.obj(&d, "committee", 30_100 + i as u64);
    }
    let (d, _) = h.build(&funder, &["committee", "roll", "--committee", &committee, "--daa", "33000"]);
    base.push((tx_in(&d), 33_000));
    let table = h.obj(&d, "epoch table", 33_000);
    let rolled = h.obj(&d, "committee", 33_000);
    let feed_def = h.p("feed.txt");
    std::fs::write(&feed_def, FEED).unwrap();
    let market = h.p("market.json");
    h.ok(&["market", "create", "--committee", &genesis, "--feed", &feed_def, "--out", &market]);
    let mut files = vec![];
    for _ in 0..stakes {
        let (d, _) = h.build(&funder, &["charge", "stake", "--committee", &genesis, "--value", "20", "--owner", &funder]);
        base.push((tx_in(&d), 30_000));
        files.push(h.obj(&d, "judge stake", 30_000));
    }
    let mut posts = vec![];
    for (i, m) in members.iter().enumerate().take(3) {
        let sp = h.p(&format!("false{i}.json"));
        h.ok(&["price", "sign", "--market", &market, "--t0", "33500", "--price", "20", "--key", m, "--out", &sp]);
        let (d, _) = h.build(m, &["price", "post", "--signed-price", &sp, "--key", m]);
        posts.push(tx_in(&d));
    }
    let dir = h.p("wa");
    std::fs::create_dir_all(&dir).unwrap();
    let cid = read(&genesis)["committeeId"].as_str().unwrap().to_string();
    let mid = read(&market)["id"].as_str().unwrap().to_string();
    std::fs::write(format!("{dir}/lie-seen-{}-{}-33500.json", &cid[..8], &mid[..8]), json!({"kind": "lie seen", "committee": cid, "market": mid, "t0": 33_500, "gBps": 50, "until": 33_500 + 864_000, "why": "a statement that stood again at 20 KAS where the feed says 10"}).to_string()).unwrap();
    let feed = format!("{market}={}", log(&h, "m.jsonl", &[(33_500, "10")]));
    Liars { h, funder, members, rolled, table, market, stakes: files, posts, dir, feed, base }
}

impl Liars {
    /// The node of the world: what its transactions leave standing, the stakes, a coin of the funder's, and the posts in a
    /// block at 33,520.
    fn node(&self) -> Node {
        let mut base = standing(&self.base);
        coin(&mut base, &self.funder, 0xf0);
        let n = Node::start(33_600, base);
        n.block(33_520, self.posts.clone());
        n
    }
    /// A round of the loop's jobs charge and decide at `daa`, every stake given.
    fn round(&self, node: &Node, daa: u64) -> String {
        let mut more = vec!["--jobs", "charge,decide", "--committee", self.rolled.as_str(), "--epoch-table", self.table.as_str(), "--feed-log", self.feed.as_str()];
        for s in &self.stakes {
            more.extend(["--judge-stake", s.as_str()]);
        }
        round(&self.h, node, daa, &self.dir, &self.funder, &self.funder, &more)
    }
    /// The marks of the members the loop charged.
    fn charged(&self) -> usize {
        std::fs::read_dir(&self.dir).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("charge-")).count()
    }
}

/// The committee's outputs in the chain of transactions `txs` from the output `first`: each transaction that spends the
/// committee, in order.
fn committee_steps(txs: &[(u64, Transaction, Option<String>)], first: TransactionOutpoint) -> Vec<(u64, Transaction, Option<String>)> {
    let mut at = first;
    let mut out = vec![];
    loop {
        let Some(s) = txs.iter().find(|(_, t, r)| r.is_none() && t.inputs.iter().any(|i| i.previous_outpoint == at)).cloned() else { break };
        at = TransactionOutpoint { transaction_id: s.1.id(), index: 0 };
        out.push(s);
    }
    out
}

/// The hold's world (`live57_cli.rs`'s, two positions): A long and B short of 10 units at 10 KAS, margins 20 and 20, twice
/// (the anchors 0 and 1, and 2 and 3); on each B's close at 11 where the feed says 10, of the time 31,000, disputed and
/// answered RIGHT: each statement stands again (`again`, landed at 31,100).
struct Hold {
    h: H,
    funder: String,
    a: String,
    b: String,
    lib: Lib,
    market: String,
    again: Vec<String>,
    cid: [u8; 32],
    mid: [u8; 32],
    base: Vec<(Transaction, u64)>,
}

/// A position of A long and B short of 10 units at 10 KAS, margins 20 and 20, of the anchors `k` and `k + 1`, matched
/// at 30,500 (landed 30,600).
fn p183(h: &mut H, lib: &Lib, market: &str, a: &str, b: &str, funder: &str, k: usize) -> String {
    let place = h.obj(&lib.dir, "script-KpfOrderPlace", 30_050);
    let (d1, _) = h.build(a, &["order", "place", "--lib-unchecked", "--direction", "long", "--market", market, "--units", "10", "--price", "10", "--margin", "20", "--anchor", &lib.anchors[k], "--registry", &lib.registry, "--script", &place]);
    let lo = h.obj(&d1, "bilateral-order", 30_100);
    let place = h.obj(&d1, "script-KpfOrderPlace", 30_100);
    let (d2, _) = h.build(b, &["order", "place", "--lib-unchecked", "--direction", "short", "--market", market, "--units", "10", "--price", "10", "--margin", "20", "--anchor", &lib.anchors[k + 1], "--registry", &lib.registry, "--script", &place]);
    let so = h.obj(&d2, "bilateral-order", 30_110);
    let mat = h.obj(&lib.dir, "script-KpfOrderMatch", 30_050);
    let (d3, _) = h.build(funder, &["order", "match", "--long", &lo, "--short", &so, "--script", &mat, "--daa", "30500"]);
    h.obj(&d3, "bilateral-position", 30_600)
}

fn hold_world(tag: &str) -> Hold {
    let mut h = H::new(tag);
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let genesis = h.p("committee.json");
    h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &genesis]);
    let feed = h.p("feed.txt");
    std::fs::write(&feed, FEED).unwrap();
    let market = h.p("market.json");
    h.ok(&["market", "create", "--committee", &genesis, "--feed", &feed, "--out", &market]);
    let lib = h.lib(&funder, 4, &["--no-copies"]);
    let state = h.obj(&lib.dir, "script-KpfBiState", 30_050);
    let mut again = vec![];
    for k in [0, 2] {
        let x = p183(&mut h, &lib, &market, &a, &b, &funder, k);
        let (d4, _) = h.build_at(&b, 31_000, &["position", "close", "--position", &x, "--side", "b", "--t0", "31000", "--price", "11", "--force", "--script", &state]);
        let lie = h.obj(&d4, "bilateral-statement", 31_010);
        let v = read(&lie);
        let BilateralObj::Statement { on, st, said } = BilateralObj::decode(&from_hex(v["bilateral"].as_str().unwrap()).unwrap()).unwrap() else { panic!("a statement") };
        let p = h.p(&format!("again{k}-bilateral-statement.json"));
        let mut va = v.clone();
        va["daa"] = json!(31_100);
        write_obj(&va, &BilateralObj::Statement { on, st: st.marked(2), said }, &p);
        again.push(p);
    }
    let cid: [u8; 32] = from_hex(read(&genesis)["committeeId"].as_str().unwrap()).unwrap().try_into().unwrap();
    let mid: [u8; 32] = from_hex(read(&market)["id"].as_str().unwrap()).unwrap().try_into().unwrap();
    let base = vec![(tx_at(&lib.genesis), 30_050), (tx_at(&lib.registry), 30_050)];
    Hold { h, funder, a, b, lib, market, again, cid, mid, base }
}

/// A record of an emptied member of the committee of `w`, of its market and a window holding 31,000, as `charge settle`
/// writes its file, landed at 30,900: written into `dir`.
fn record_in(w: &Hold, dir: &str) -> ObjFile {
    let r = Struck { committee: w.cid, market: w.mid, first: 30_000, end: 40_000 };
    let f = ObjFile { op: TransactionOutpoint { transaction_id: TransactionId::from_bytes([0x5e; 32]), index: 2 }, amount: KAS, daa: Some(30_900), covenant_id: Hash::from_bytes(w.cid), redeem: r.script() };
    std::fs::write(format!("{dir}/rec-struck-record.json"), serde_json::to_string_pretty(&f.to_json(Network::Testnet10)).unwrap()).unwrap();
    f
}

// ------------------------------------------------------------------------------------------- the tests

/// Decision 255 (live run 59, finding 3 (a)). B's lie that stood again on A's position, at the node; A's loop (job
/// freeze) freezes it. The freeze is accepted by the virtual block at 31,151 and no chain block of that score gives it
/// yet. The next round lists the frozen statement (the freeze's output) and not the statement: the statement's spender
/// is read from the frozen statement's file, the loop's own send, said, and the statement goes to `spent/`. Before: an
/// alarm "its spender is not read yet: 1 copy or anchor output(s) the node lists were written by transactions no chain
/// block gives at their landing yet".
#[test]
fn decision_255_the_loops_own_freeze_that_landed_is_read_from_its_file() {
    let w = hold_world("live59-ahead");
    let dir = folder(&w.h, "wa", &[&w.again[0]]);
    let fm = format!("{}={}", w.market, log(&w.h, "m.jsonl", &[(31_000, "10"), (31_400, "10")]));
    let mut base = standing(&w.base);
    add(&mut base, &ObjFile::load(&w.again[0]).unwrap(), 31_100);
    coin(&mut base, &w.funder, 0xf0);
    let node = Node::start(31_450, base);
    let (a, f) = (w.a.clone(), w.funder.clone());
    let more = ["--jobs", "freeze", "--feed-log", fm.as_str()];
    let out = round(&w.h, &node, 31_450, &dir, &a, &f, &more);
    assert!(out.contains("== statement freeze"), "frozen: {out}");
    node.virt(31_451);
    let out = round(&w.h, &node, 31_460, &dir, &a, &f, &more);
    assert!(!alarms(&out).iter().any(|l| l.contains("spender is not read yet")), "THE CORRECTION: no alarm of the loop's own freeze: {out}");
    assert!(out.contains("which landed (the loop's own send, or a file given): read from that file"), "said: {out}");
    let name = std::path::Path::new(&w.again[0]).file_name().unwrap().to_string_lossy().to_string();
    assert!(std::path::Path::new(&format!("{dir}/spent/{name}")).is_file(), "the statement to spent/: {out}");
}

/// A world of two positions of A and B (`hold_world`'s, 183 bytes): on the first B's lie of 31,000 (11 KAS where the
/// feed says 10) disputed by A at its price, nobody answering (`pointed`, landed at 31,030: it may lapse from 32,830);
/// on the second A's own close of 31,000 at 10 KAS (`own`, landed at 31,010: it may be applied from 31,610).
struct Lapse {
    w: Hold,
    pointed: String,
    own: String,
}

fn lapse_world(tag: &str) -> Lapse {
    let mut w = hold_world(tag);
    let (a, b, f, lib, market) = (w.a.clone(), w.b.clone(), w.funder.clone(), Lib { dir: w.lib.dir.clone(), genesis: w.lib.genesis.clone(), registry: w.lib.registry.clone(), anchors: w.lib.anchors.clone() }, w.market.clone());
    let state = w.h.obj(&lib.dir, "script-KpfBiState", 30_050);
    let p1 = p183(&mut w.h, &lib, &market, &a, &b, &f, 0);
    let (d, _) = w.h.build_at(&b, 31_000, &["position", "close", "--position", &p1, "--side", "b", "--t0", "31000", "--price", "11", "--force", "--script", &state]);
    let lie = w.h.obj(&d, "bilateral-statement", 31_010);
    let copy = w.h.obj(&lib.dir, "script-KpfStmtDisputePoint", 30_050);
    let (d, _) = w.h.build_at(&a, 31_020, &["statement", "dispute", "--lib-unchecked", "--registry-unchecked", "--statement", &lie, "--point", "2", "--script", &copy]);
    let pointed = w.h.obj(&d, "disputed-bilateral-statement", 31_030);
    let p2 = p183(&mut w.h, &lib, &market, &a, &b, &f, 2);
    let (d, _) = w.h.build_at(&a, 31_000, &["position", "close", "--position", &p2, "--side", "a", "--t0", "31000", "--price", "10", "--force", "--script", &state]);
    let own = w.h.obj(&d, "bilateral-statement", 31_010);
    Lapse { w, pointed, own }
}

/// Decisions 256 and 260 (live run 59, findings 3 (b) and 7). A's loop (job keep), two rounds of one process at
/// 32,830: in the first the disputed price nobody answered lapses in the round it may be, and A's own close that stood
/// its period is applied; in the second, while both wait, neither is built again: each said in a plain line ("is spent
/// by the loop's own transaction"), nothing sent. A process begun again (32,840) knows them from the node alone: the
/// lapse is not built (the node says a transaction waiting there spends it), the apply refused by the node and said,
/// and no alarm of either. Before: at 32,830 no lapse (a time of the loop's own drawing within the next period); the
/// apply built again in every later round, refused as spending what a waiting transaction spends, and alarmed.
#[test]
fn decision_256_what_a_waiting_send_spends_is_left_to_it() {
    let l = lapse_world("live59-waits");
    let w = &l.w;
    let dir = folder(&w.h, "wa", &[&l.pointed, &l.own]);
    let mut base = standing(&w.base);
    add(&mut base, &ObjFile::load(&l.pointed).unwrap(), 31_030);
    add(&mut base, &ObjFile::load(&l.own).unwrap(), 31_010);
    coin(&mut base, &w.funder, 0xf0);
    let node = Node::start(32_830, base);
    let (a, f) = (w.a.clone(), w.funder.clone());
    let k = node.submits();
    let out = w.h.ok(&["executor", "run", "--dir", &dir, "--keys", &a, "--node", &node.url, "--funder", &f, "--out-dir", &dir, "--submit", "--rounds", "2", "--loop", "1", "--jobs", "keep"]);
    assert_eq!(out.matches("== statement lapse").count(), 1, "THE CORRECTION (decision 260): lapsed in the round it may be, once: {out}");
    assert_eq!(out.matches("== statement apply").count(), 1, "applied once: {out}");
    let sent = node.submits_from(k);
    assert!(sent.len() == 2 && sent.iter().all(|(_, _, r)| r.is_none()), "THE CORRECTION: two sends, nothing built again in the second round: {:?}\n{out}", sent.iter().map(|(_, _, r)| r.clone()).collect::<Vec<_>>());
    assert_eq!(out.matches("is spent by the loop's own transaction waiting at the node: no duty builds on it this round").count(), 2, "the disputed statement and the statement, each said: {out}");
    assert!(!alarms(&out).iter().any(|l| l.contains("already spent") || l.contains("was not kept") || l.contains("was not sent")), "THE CORRECTION: no alarm of them: {out}");
    // A process begun again.
    let out = round(&w.h, &node, 32_840, &dir, &a, &f, &["--jobs", "keep"]);
    assert!(!out.contains("== statement lapse"), "the lapse not built: {out}");
    assert!(out.contains("is spent by a transaction waiting at the node (a lapse, or an answer)") && out.contains("is spent by the transaction") && out.contains("left to it"), "said: {out}");
    assert!(!alarms(&out).iter().any(|l| l.contains("already spent") || l.contains("was not kept") || l.contains("was not sent")), "THE CORRECTION: no alarm of them: {out}");
}

/// Decision 257 (live run 59, finding 3 (c)). Three liars and two judge stakes (`live58_cli.rs`'s world): the loop
/// charges two, contests both (landed at 33,611); the verdicts' lock time is the round's close, 33,711, which passes
/// at 33,712. A round at 33,711 builds no verdict, and says nothing; the round at 33,712 sends both. Before: at 33,711
/// both were built and refused ("not submitted, the node would refuse it: usable from DAA 33712 (now 33711"), alarmed.
#[test]
fn decision_257_a_verdict_is_built_once_its_lock_time_has_passed() {
    let w = liars("live59-lock", 2);
    let node = w.node();
    w.round(&node, 33_600);
    node.mine(33_601);
    let out = w.round(&node, 33_610);
    assert_eq!(out.matches("== charge contest (the loop's job charge)").count(), 2, "{out}");
    node.mine(33_611);
    let k = node.submits();
    let out = w.round(&node, 33_711);
    assert!(!out.contains("== charge decide"), "THE CORRECTION: no verdict built before its lock time passed: {out}");
    assert!(!alarms(&out).iter().any(|l| l.contains("not delivered")), "THE CORRECTION: nothing alarmed: {out}");
    assert!(node.submits_from(k).iter().all(|(_, _, r)| r.is_none()), "nothing refused: {out}");
    let out = w.round(&node, 33_712);
    assert_eq!(out.matches("== charge decide (the loop's job decide)").count(), 2, "both verdicts at 33,712: {out}");
}

/// Decision 258 (live run 59, finding 8). The world of three liars, member 1 having left after the roll (its post of
/// the lie read, its key no member of the committee followed). With a record of the folder of the committee and the
/// market whose window holds the lie's time, two rounds of one process say once, in a plain line, that the record holds
/// it and there is nothing more to take; with none, one alarm in the two rounds. Before: "charge its exit by hand"
/// alarmed in every round, the record or not.
#[test]
fn decision_258_an_emptied_liar_is_said_once() {
    let mut w = liars("live59-gone", 1);
    let m1 = w.members[1].clone();
    let (d, _) = w.h.build(&m1, &["member", "leave", "--committee", &w.rolled, "--member", "1"]);
    w.base.push((tx_in(&d), 33_050));
    let left = w.h.obj(&d, "committee", 33_050);
    let cid: [u8; 32] = ObjFile::load(&w.rolled).unwrap().covenant_id.as_bytes();
    let mid: [u8; 32] = from_hex(read(&w.market)["id"].as_str().unwrap()).unwrap().try_into().unwrap();
    let r = Struck { committee: cid, market: mid, first: 33_000, end: 35_999 };
    let rec = ObjFile { op: TransactionOutpoint { transaction_id: TransactionId::from_bytes([0x5e; 32]), index: 2 }, amount: KAS, daa: Some(33_100), covenant_id: Hash::from_bytes(cid), redeem: r.script() };
    let gone = |node: &Node, dir: &str| -> String {
        node.at(33_600);
        let mut v: Vec<&str> = vec!["executor", "run", "--dir", dir, "--keys", &w.funder, "--node", &node.url, "--funder", &w.funder, "--out-dir", dir, "--submit", "--rounds", "2", "--loop", "1", "--jobs", "charge,decide", "--committee", &left, "--epoch-table", &w.table, "--feed-log", &w.feed];
        for s in &w.stakes {
            v.extend(["--judge-stake", s.as_str()]);
        }
        w.h.ok(&v)
    };
    let key = |f: &str| to_hex(&kpf_cli::keys::party(f, Network::Testnet10).unwrap())[..16].to_string();
    let k1 = key(&m1);
    // With the record.
    std::fs::write(format!("{}/rec-struck-record.json", w.dir), serde_json::to_string_pretty(&rec.to_json(Network::Testnet10)).unwrap()).unwrap();
    let mut base = standing(&w.base);
    coin(&mut base, &w.funder, 0xf0);
    add(&mut base, &rec, 33_100);
    let node = Node::start(33_600, base);
    node.block(33_520, w.posts.clone());
    let out = gone(&node, &w.dir);
    assert!(!out.contains("charge its exit by hand (`charge create --exit FILE --signed-price FILE`)\n") && !alarms(&out).iter().any(|l| l.contains(&k1)), "THE CORRECTION: no alarm of the key that left: {out}");
    assert_eq!(out.matches(&format!("charge: the key {k1} signed the lie of DAA 33500 and holds no member now: the record")).count(), 1, "THE CORRECTION: said once in two rounds: {out}");
    // With none.
    let dir2 = w.h.p("wb");
    std::fs::create_dir_all(&dir2).unwrap();
    for e in std::fs::read_dir(&w.dir).unwrap().flatten() {
        let n = e.file_name().to_string_lossy().to_string();
        if n.starts_with("lie-seen-") {
            std::fs::copy(e.path(), format!("{dir2}/{n}")).unwrap();
        }
    }
    let mut base = standing(&w.base);
    coin(&mut base, &w.funder, 0xf1);
    let node = Node::start(33_600, base);
    node.block(33_520, w.posts.clone());
    let out = gone(&node, &dir2);
    assert_eq!(alarms(&out).iter().filter(|l| l.contains(&k1)).count(), 1, "THE CORRECTION: one alarm in two rounds: {out}");
    assert!(alarms(&out).iter().any(|l| l.contains(&k1) && l.contains("no record of the folder holds that time") && l.contains("no exit of it whose signature counted then is known to the loop")), "{out}");
}

/// Decision 259 (live run 59, finding 6). Two positions of A and B and three copies of KpfBiState at the node. B's close
/// of the first, a command of its own, takes a copy; B's close of the second, another command a moment later, passes
/// that one over and takes another. Before: each took any copy (in the run, lie 4's second close the first's, refused).
#[test]
fn decision_259_a_second_close_takes_another_copy() {
    let mut w = hold_world("live59-copies");
    let (a, b, f, market) = (w.a.clone(), w.b.clone(), w.funder.clone(), w.market.clone());
    let lib = Lib { dir: w.lib.dir.clone(), genesis: w.lib.genesis.clone(), registry: w.lib.registry.clone(), anchors: w.lib.anchors.clone() };
    let (d, _) = w.h.build(&f, &["library", "copy", "--lib", &lib.genesis, "--copy", "KpfBiStateClose", "--count", "2", "--scripts", &lib.dir]);
    let copies = tx_in(&d);
    let p1 = p183(&mut w.h, &lib, &market, &a, &b, &f, 0);
    let p2 = p183(&mut w.h, &lib, &market, &a, &b, &f, 2);
    let mut all: Vec<(Transaction, u64)> = w.base.clone();
    all.push((copies, 30_060));
    let mut base = standing(&all);
    add(&mut base, &ObjFile::load(&p1).unwrap(), 30_600);
    add(&mut base, &ObjFile::load(&p2).unwrap(), 30_600);
    let node = Node::start(31_010, base);
    let at = |out: &str| -> String { out.lines().find_map(|l| l.strip_prefix("script KpfBiStateClose: the copy at ")).map(|l| l.split(',').next().unwrap().to_string()).unwrap_or_else(|| panic!("no copy found at the node: {out}")) };
    let (_, out1) = w.h.build_at(&b, 31_000, &["position", "close", "--position", &p1, "--side", "b", "--t0", "31000", "--price", "10", "--force", "--node", &node.url]);
    let (_, out2) = w.h.build_at(&b, 31_000, &["position", "close", "--position", &p2, "--side", "b", "--t0", "31000", "--price", "10", "--force", "--node", &node.url]);
    assert!(out2.contains("taken by another command of this machine within 30 s: one of the others is taken"), "THE CORRECTION: said: {out2}");
    assert_ne!(at(&out1), at(&out2), "THE CORRECTION: another copy:\n{out1}\n{out2}");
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
        let dir = std::env::temp_dir().join(format!("kpf-{tag}-{}", std::process::id()));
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
    fn lib(&mut self, funder: &str, anchors: usize, more: &[&str]) -> Lib {
        let n = anchors.to_string();
        let mut args = vec!["library", "create", "--form", "bilateral", "--anchors", &n];
        args.extend_from_slice(more);
        let (dir, out) = self.build(funder, &args);
        assert!(out.contains("132 scripts"), "{out}");
        let txs: Vec<String> = out.lines().filter_map(|l| l.strip_prefix("written: ")).filter(|f| f.ends_with("-tx.json")).map(String::from).collect();
        let anchors_files = self.objs(&dir, "bilateral-anchor", 30_050);
        Lib { dir, genesis: txs[0].clone(), registry: txs[1].clone(), anchors: anchors_files }
    }
    fn funding_at(&mut self, kas: u64, daa: u64) -> String {
        self.n += 1;
        let txid = format!("{:064x}", 0x758_0000u64 + self.n as u64);
        let path = self.p(&format!("funding-{}.json", self.n));
        std::fs::write(&path, serde_json::to_string(&json!([{ "txid": txid, "index": 0, "amount": kas * KAS, "daa": daa }])).unwrap()).unwrap();
        path
    }
    fn build_at(&mut self, funder: &str, daa: u64, args: &[&str]) -> (String, String) {
        let fund = self.funding_at(100_000, daa);
        self.n += 1;
        let out = self.p(&format!("out{}", self.n));
        let mut a: Vec<&str> = args.to_vec();
        a.extend(["--funder", funder, "--funding", &fund, "--out-dir", &out]);
        let stdout = self.ok(&a);
        assert!(stdout.contains("not submitted"), "{stdout}");
        (format!("{out}/dry-run"), stdout)
    }
    fn build(&mut self, funder: &str, args: &[&str]) -> (String, String) {
        self.build_at(funder, 0, args)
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
