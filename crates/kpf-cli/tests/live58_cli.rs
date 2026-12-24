//! Live run 58's findings in the loop, in `market risk` and at the command line (docs/LIVE-58.md, "What the run found";
//! docs/DESIGN-STAKE-CAP.md, "As built, after live run 58", decisions 250 to 254). The loop runs as the command, one
//! round a run (`--rounds 1`), on a node served on this machine (a websocket, as `auditIR13_posts_cli.rs`'s) whose chain
//! is the world's transactions, that refuses a transaction spending what a waiting one spends (as a node does) and puts
//! what waits into a block where the test says; or over its folder alone. The node does not run scripts.
//!
//! - `market_risk_counts_a_receipt_as_none` (decision 250, finding 2): a contest's receipt given to `market risk
//!   --judge-stake` is said and counted as none. Before: counted as 20 KAS of aged judge stake.
//! - `a_pool_pays_a_receipt_back_at_the_command_line` (decision 251, finding 3): `charge settle-pool` pays the receipt
//!   back as a free stake, then closes the pool. Before: no such command (`legacy settle-pool` alone).
//! - `the_loop_pays_its_receipt_back_and_contests_the_next_charge_with_it` (decision 251): after the verdict the loop's
//!   job decide pays its receipt back and closes the pool; the next charge is contested with that stake, no
//!   `--judge-stake` given. Before: the receipt stayed one, and the next charge went uncontested.
//! - `the_loop_charges_only_what_it_can_contest` (decision 252, finding 2's lapsed charges): three liars, one judge
//!   stake: one charge, the stake's, contested; the two others said. Before: three charges, two lapsing.
//! - `a_rounds_charges_and_settles_go_one_on_another` (decisions 252 and 253, finding 6): three liars, two stakes: two
//!   charges in one round, the second on the committee the first wrote, each contested with its own stake, decided, the
//!   pools paid and closed, and the two settles of one round one on another. Before: the round's second and third
//!   charges refused, sent rounds later; the second settle refused.
//! - `a_rounds_voids_go_one_on_another_and_a_waiting_void_is_quiet` (decision 253, finding 6): two frozen statements
//!   voided in one round beside one record, the second beside the record the first wrote again; a round while they
//!   wait says so in a plain line. Before: the second void refused, and an alarm each round they waited.
//! - `a_lie_that_stands_again_is_frozen_whatever_the_committee_said` (decision 254, finding 7): a lie that stood again,
//!   the folder holding the committee's note of its time (the lie's price), frozen at once. Before: judged right at
//!   the note, and not frozen while the loop held it.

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
    waiting: Vec<Transaction>,
    base: BTreeMap<String, Vec<Value>>,
    made: usize,
    submits: Vec<(u64, Transaction, Option<String>)>,
}

impl Mini {
    fn new(daa: u64, base: BTreeMap<String, Vec<Value>>) -> Mini {
        Mini { daa, chain: vec![("c0".to_string(), 30_000, vec![])], waiting: vec![], base, made: 0, submits: vec![] }
    }

    fn ins(t: &Transaction) -> BTreeSet<(String, u32)> {
        t.inputs.iter().map(|i| (i.previous_outpoint.transaction_id.to_string(), i.previous_outpoint.index)).collect()
    }

    fn in_chain(&self, t: &Transaction) -> Option<String> {
        let ins = Mini::ins(t);
        self.chain.iter().flat_map(|(_, _, b)| b.iter()).find(|x| x.id() != t.id() && x.inputs.iter().any(|i| ins.contains(&(i.previous_outpoint.transaction_id.to_string(), i.previous_outpoint.index)))).map(|x| x.id().to_string())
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
        for (_, daa, txs) in &self.chain {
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

/// `live56_cli.rs`'s charged world with every file kept: the committee of `--struck` and `FAST`, four members of 10 KAS;
/// a judge stake of 20 KAS of the funder's (30,000); member 1's signed price of 20 KAS for the time 30,500 (the feed 10)
/// charged by the funder (landed at 30,600), contested with the judge stake on NO (30,650: the receipt and the dispute),
/// decided refuted (30,760: the pool and the decided charge).
struct Judged {
    h: H,
    funder: String,
    members: Vec<String>,
    genesis: String,
    market: String,
    /// The committee as the charge left it (held for it).
    held: String,
    stake: String,
    receipt: String,
    pool: String,
    decided: String,
    base: Vec<(Transaction, u64)>,
}

fn judged(tag: &str) -> Judged {
    let mut h = H::new(tag);
    let funder = h.key("funder");
    let members: Vec<String> = (0..4).map(|i| h.key(&format!("member{i}"))).collect();
    let genesis = h.p("committee.json");
    let mut args = vec!["committee", "create", "--struck", "--daa", "30000", "--out", &genesis];
    args.extend(FAST);
    let (d, _) = h.build(&funder, &args);
    let mut base = vec![(tx_in(&d), 30_000)];
    let mut committee = h.obj(&d, "committee", 30_000);
    for (i, m) in members.iter().enumerate() {
        let (d, _) = h.build(&funder, &["member", "join", "--committee", &committee, "--genesis", &genesis, "--member", &i.to_string(), "--amount", "10", "--owner", m]);
        base.push((tx_in(&d), 30_100 + i as u64));
        committee = h.obj(&d, "committee", 30_100 + i as u64);
    }
    let feed = h.p("feed.txt");
    std::fs::write(&feed, FEED).unwrap();
    let market = h.p("market.json");
    h.ok(&["market", "create", "--committee", &genesis, "--feed", &feed, "--out", &market]);
    let (d, _) = h.build(&funder, &["charge", "stake", "--committee", &genesis, "--value", "20", "--owner", &funder]);
    base.push((tx_in(&d), 30_000));
    let stake = h.obj(&d, "judge stake", 30_000);
    let sp = h.p("false.json");
    h.ok(&["price", "sign", "--market", &market, "--t0", "30500", "--price", "20", "--key", &members[1], "--out", &sp]);
    let (d, _) = h.build(&funder, &["charge", "create", "--committee", &committee, "--signed-price", &sp]);
    base.push((tx_in(&d), 30_600));
    let (held, charge) = (h.obj(&d, "committee", 30_600), h.obj(&d, "charge", 30_600));
    let (d, out) = h.build(&funder, &["charge", "contest", "--charge", &charge, "--stake", &stake, "--key", &funder, "--daa", "30640"]);
    assert!(out.contains("contested: 20 KAS on NO"), "{out}");
    base.push((tx_in(&d), 30_650));
    let (contested, receipt, dispute) = (h.obj(&d, "charge", 30_650), h.obj(&d, "out1-judge-stake", 30_650), h.obj(&d, "out2-judge-stake", 30_650));
    let (d, out) = h.build(&funder, &["charge", "decide", "--charge", &contested, "--dispute", &dispute]);
    assert!(out.contains("the signed price is refuted"), "{out}");
    base.push((tx_in(&d), 30_760));
    let (pool, decided) = (h.obj(&d, "out0-judge-stake", 30_760), h.obj(&d, "charge", 30_760));
    Judged { h, funder, members, genesis, market, held, stake, receipt, pool, decided, base }
}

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

/// Decision 250 (live run 58, finding 2). `market risk --judge-stake` given a contest's receipt (status 6): it is said,
/// "a receipt of a contest", counted as none and summed apart; a free stake beside it is counted. Before: the receipt
/// was counted as 20 KAS of aged judge stake, as the loop, which contests with a free stake alone, never could.
#[test]
fn market_risk_counts_a_receipt_as_none() {
    let w = judged("live58-risk");
    let out = w.h.ok(&["market", "risk", "--market", &w.market, "--committee", &w.held, "--judge-stake", &w.receipt, "--daa", "31000"]);
    assert!(out.contains("is a receipt of a contest (20 KAS on NO)") && out.contains("held by keys that are not members): 0 KAS"), "THE CORRECTION: {out}");
    assert!(out.contains("receipts of contests (not free, counted as none above): 20 KAS"), "the receipt summed apart: {out}");
    let out = w.h.ok(&["market", "risk", "--market", &w.market, "--committee", &w.held, "--judge-stake", &w.stake, "--judge-stake", &w.receipt, "--daa", "31000"]);
    assert!(out.contains("held by keys that are not members): 20 KAS, the largest 20 KAS"), "the free stake counted: {out}");
}

/// Decision 251 (live run 58, finding 3). `charge settle-pool --pool P --receipt R`: the decided charge's pool pays the
/// receipt that won back as a free stake of its owner (its output at the receipt's index), and says the pool is paid;
/// `charge settle-pool --pool P` closes the paid pool, its base back. A receipt given as the pool is refused. Before: no
/// such command; only `legacy settle-pool`.
#[test]
fn a_pool_pays_a_receipt_back_at_the_command_line() {
    let mut w = judged("live58-pool");
    let f = w.funder.clone();
    let (ok, out, err) = w.h.run(&["charge", "settle-pool", "--pool", &w.receipt, "--receipt", &w.receipt]);
    assert!(!ok && (out.contains("the pool is the decided charge's resolved dispute") || err.contains("the pool is the decided charge's resolved dispute")), "a receipt is no pool: {out}{err}");
    let (pool, receipt) = (w.pool.clone(), w.receipt.clone());
    let (d, out) = w.h.build(&f, &["charge", "settle-pool", "--pool", &pool, "--receipt", &receipt]);
    assert!(out.contains("paid: the receipt of 20 KAS of") && out.contains("every receipt paid"), "THE CORRECTION: {out}");
    let freed = w.h.obj(&d, "out1-judge-stake", 31_000);
    let s = stake_of(&freed);
    assert_eq!((s.status, s.owner), (kpf_protocol::judge::STATUS_FREE, kpf_cli::keys::party(&f, Network::Testnet10).unwrap()), "a free stake of its owner again");
    assert_eq!(ObjFile::load(&freed).unwrap().amount, 20 * KAS, "its 20 KAS");
    let paid = w.h.obj(&d, "out0-judge-stake", 31_000);
    let (_, out) = w.h.build(&f, &["charge", "settle-pool", "--pool", &paid]);
    assert!(out.contains("closed: every receipt of the pool is paid"), "{out}");
}

/// Decision 251 (live run 58, finding 3). The loop (jobs charge and decide) over a folder holding its decided charge,
/// the charge's pool and its contest's receipt: in its first round the pool pays the receipt back as a free stake of the
/// funder's, in the next the paid pool is closed (its base back). Then a new charge of the loop's (member 2's false
/// price, landed at 31,000) is contested with that stake, aged since, no `--judge-stake` given. Before: the receipt
/// stayed one until `legacy settle-pool` by hand, and the next charge was "not contested".
#[test]
fn the_loop_pays_its_receipt_back_and_contests_the_next_charge_with_it() {
    let mut w = judged("live58-loop-pool");
    let f = w.funder.clone();
    let sp2 = w.h.p("false2.json");
    w.h.ok(&["price", "sign", "--market", &w.market, "--t0", "30500", "--price", "21", "--key", &w.members[2], "--out", &sp2]);
    let held = w.held.clone();
    let (d, _) = w.h.build(&f, &["charge", "create", "--committee", &held, "--signed-price", &sp2]);
    let (charge2_tx, charge2) = (tx_in(&d), w.h.obj(&d, "charge", 31_000));
    let dir = folder(&w.h, "wa", &[&w.decided, &w.pool, &w.receipt]);
    let mut base = standing(&w.base);
    coin(&mut base, &f, 0xf0);
    let node = Node::start(30_770, base);
    let jobs = ["--jobs", "charge,decide", "--committee", held.as_str()];
    let receipt = ObjFile::load(&w.receipt).unwrap().op;
    let k = node.submits();
    let out = round(&w.h, &node, 30_770, &dir, &f, &f, &jobs);
    assert!(out.contains("pays the loop's receipt(s) that won (20 KAS)") && out.contains("== charge settle-pool (the loop's job decide)"), "THE CORRECTION: {out}");
    let paid: Vec<_> = node.submits_from(k).into_iter().filter(|(_, t, r)| r.is_none() && t.inputs.iter().any(|i| i.previous_outpoint == receipt)).collect();
    assert_eq!(paid.len(), 1, "the receipt paid back: {out}");
    let freed = TransactionOutpoint { transaction_id: paid[0].1.id(), index: 1 };
    node.mine(30_771);
    let out = round(&w.h, &node, 30_780, &dir, &f, &f, &jobs);
    assert!(out.contains("paid every receipt: closed") && out.contains("== charge settle-pool: the pool closed"), "the paid pool closed: {out}");
    node.mine(30_781);
    node.block(31_000, vec![charge2_tx]);
    std::fs::copy(&charge2, format!("{dir}/{}", std::path::Path::new(&charge2).file_name().unwrap().to_string_lossy())).unwrap();
    let k = node.submits();
    let out = round(&w.h, &node, 31_010, &dir, &f, &f, &jobs);
    let contest = node.submits_from(k).into_iter().find(|(_, t, r)| r.is_none() && t.inputs.iter().any(|i| i.previous_outpoint == freed));
    assert!(contest.is_some() && out.contains("== charge contest (the loop's job charge)"), "THE CORRECTION: the next charge contested with the stake paid back: {out}");
}

/// Decision 252 (live run 58: three charges of one lie and no free judge stake, 3 KAS of bonds burned). Three members of
/// four sign 20 KAS for a time the feed says 10, and post it; the loop holds the lie seen and one judge stake of 20 KAS.
/// It charges one member, the heaviest liar (all of 10 KAS: member 0), holds the stake for it and contests it with that
/// stake a round later; members 1 and 2 are said, not charged ("no free judge stake ... is left to contest it", "1
/// member(s) emptied end the lie"). Before: three charges, two of which no stake could contest.
#[test]
fn the_loop_charges_only_what_it_can_contest() {
    let w = liars("live58-few", 1);
    let node = w.node();
    let k = node.submits();
    let out = w.round(&node, 33_600);
    assert!(out.contains("charge: member 0 ") && !out.contains("charge: member 1 ") && !out.contains("charge: member 2 "), "{out}");
    assert!(out.contains("member 1 (10 KAS), member 2 (10 KAS) not charged: no free judge stake") && out.contains("1 member(s) emptied end the lie"), "THE CORRECTION: said: {out}");
    node.mine(33_601);
    let out = w.round(&node, 33_610);
    assert!(out.contains("== charge contest (the loop's job charge)"), "the one charge contested with its stake: {out}");
    node.mine(33_611);
    let out = w.round(&node, 33_620);
    assert_eq!(w.charged(), 1, "THE CORRECTION: one member charged, the one a stake contests: {out}");
    let stake = ObjFile::load(&w.stakes[0]).unwrap().op;
    let sent = node.submits_from(k);
    assert_eq!(sent.iter().filter(|(_, t, r)| r.is_none() && t.inputs.iter().any(|i| i.previous_outpoint == stake)).count(), 1, "the stake in one contest");
}

/// Decisions 252 and 253 (live runs 56 to 58: the charges of one round each spent the committee's output; all but one were
/// refused and sent rounds later; the round's second settle too). Three liars, two judge stakes. The loop's first round
/// charges members 0 and 1, the second on the committee the first wrote, both taken by the node and landed in one block;
/// member 2 is said. Each is contested with its own stake, decided after its round; the pools pay the receipts back and
/// are closed; the two settles of one round go one on another and land. Before: the round's second and third charges
/// refused, the third sent once the second landed; the second settle refused.
#[test]
fn a_rounds_charges_and_settles_go_one_on_another() {
    let w = liars("live58-chain", 2);
    let node = w.node();
    let first = ObjFile::load(&w.rolled).unwrap().op;
    let k = node.submits();
    let out = w.round(&node, 33_600);
    let sent = node.submits_from(k);
    assert!(sent.iter().all(|(_, _, r)| r.is_none()), "THE CORRECTION: nothing refused: {sent:?}\n{out}");
    let charges = committee_steps(&sent, first);
    assert_eq!(charges.len(), 2, "THE CORRECTION: two charges in the round, one on another: {out}");
    assert!(out.contains("member 2 (10 KAS) not charged"), "{out}");
    node.mine(33_601);
    assert!(charges.iter().all(|(_, t, _)| node.landed(t)), "both landed in one block");
    let k = node.submits();
    let out = w.round(&node, 33_610);
    let contests: Vec<_> = node.submits_from(k).into_iter().filter(|(_, t, r)| r.is_none() && charges.iter().any(|(_, c, _)| t.inputs.iter().any(|i| i.previous_outpoint.transaction_id == c.id() && i.previous_outpoint.index == 1))).collect();
    assert_eq!(contests.len(), 2, "both contested: {out}");
    let stakes: Vec<TransactionOutpoint> = w.stakes.iter().map(|s| ObjFile::load(s).unwrap().op).collect();
    for s in &stakes {
        assert_eq!(contests.iter().filter(|(_, t, _)| t.inputs.iter().any(|i| i.previous_outpoint == *s)).count(), 1, "each stake in one contest: {out}");
    }
    node.mine(33_611);
    let out = w.round(&node, 33_720);
    assert_eq!(out.matches("== charge decide (the loop's job decide)").count(), 2, "both decided: {out}");
    node.mine(33_721);
    let out = w.round(&node, 33_730);
    assert_eq!(out.matches("== charge settle-pool (the loop's job decide)").count(), 2, "both pools pay their receipts back: {out}");
    node.mine(33_731);
    let out = w.round(&node, 33_740);
    assert_eq!(out.matches("== charge settle-pool: the pool closed").count(), 2, "both pools closed: {out}");
    node.mine(33_741);
    let last = committee_steps(&node.submits_from(0), first).last().map(|(_, t, _)| TransactionOutpoint { transaction_id: t.id(), index: 0 }).unwrap();
    let k = node.submits();
    let out = w.round(&node, 34_330);
    let sent = node.submits_from(k);
    assert!(sent.iter().all(|(_, _, r)| r.is_none()), "THE CORRECTION: nothing refused: {sent:?}\n{out}");
    let steps = committee_steps(&sent, last);
    assert!(out.matches("== charge settle (the loop's job decide)").count() == 2 && steps.len() >= 2, "THE CORRECTION: the round's settles, one on another: {out}");
    node.mine(34_331);
    assert!(steps.iter().all(|(_, t, _)| node.landed(t)), "they landed");
}

/// Decision 253 (live runs 57 and 58, finding 4). Two of B's lies that stood again, on two positions of the same keys,
/// and a record of an emptied member whose window holds their time. The loop (jobs freeze and void) freezes both in one
/// round; in the next it voids both, the second beside the record the first wrote again, both taken by the node. A round
/// while they wait says each "is spent by a transaction waiting at the node", and no alarm of them. Before: the second
/// void refused for the record the first spent; and each round while a void waited, its void built again and alarmed.
#[test]
fn a_rounds_voids_go_one_on_another_and_a_waiting_void_is_quiet() {
    let w = hold_world("live58-voids");
    let dir = folder(&w.h, "wa", &[&w.again[0], &w.again[1]]);
    let rec = record_in(&w, &dir);
    let fm = format!("{}={}", w.market, log(&w.h, "m.jsonl", &[(31_000, "10"), (31_100, "10")]));
    let mut base = standing(&w.base);
    for a in &w.again {
        add(&mut base, &ObjFile::load(a).unwrap(), 31_100);
    }
    add(&mut base, &rec, 30_900);
    coin(&mut base, &w.funder, 0xf0);
    let node = Node::start(31_150, base);
    let (a, f) = (w.a.clone(), w.funder.clone());
    let more = ["--jobs", "freeze,void", "--feed-log", fm.as_str()];
    let k = node.submits();
    let out = round(&w.h, &node, 31_150, &dir, &a, &f, &more);
    assert_eq!(out.matches("== statement freeze").count(), 2, "both frozen: {out}");
    assert!(node.submits_from(k).iter().all(|(_, _, r)| r.is_none()), "{out}");
    node.mine(31_151);
    let k = node.submits();
    let out = round(&w.h, &node, 31_160, &dir, &a, &f, &more);
    let sent = node.submits_from(k);
    assert!(sent.iter().all(|(_, _, r)| r.is_none()), "THE CORRECTION: nothing refused: {:?}\n{out}", sent.iter().map(|(_, _, r)| r.clone()).collect::<Vec<_>>());
    let voids: Vec<Transaction> = sent.iter().filter(|(_, t, _)| t.inputs.iter().any(|i| i.previous_outpoint.transaction_id == rec.op.transaction_id || sent.iter().any(|(_, u, _)| u.id() == i.previous_outpoint.transaction_id && u.inputs.iter().any(|j| j.previous_outpoint == rec.op)))).map(|(_, t, _)| t.clone()).collect();
    assert_eq!(voids.len(), 2, "THE CORRECTION: both voided in the round, the second beside the record the first wrote again: {out}");
    // (Waiting: a round says so, and alarms nothing of them.)
    let out = round(&w.h, &node, 31_170, &dir, &a, &f, &more);
    assert_eq!(out.matches("is spent by a transaction waiting at the node (a void, or a thaw)").count(), 2, "THE CORRECTION: said in a plain line: {out}");
    assert!(!alarms(&out).iter().any(|l| l.contains("void")), "THE CORRECTION: no alarm of the waiting voids: {out}");
    node.mine(31_171);
    assert!(voids.iter().all(|t| node.landed(t)), "both voids landed");
}

/// Decision 254 (live run 58, finding 7). B's lie that stood again on A's position, over A's folder alone, which holds
/// the committee's price note of the lie's time at the lie's own price (11 KAS; the feed 10): the loop freezes it in the
/// round that reads it. Before: the statement was judged at the committee's price the loop held, right, and not frozen
/// until that price was no more held (in the run, P183c's freeze 189 DAA after its answer: the members' posts of the
/// time read for P249b's dispute).
#[test]
fn a_lie_that_stands_again_is_frozen_whatever_the_committee_said() {
    let mut w = hold_world("live58-feed-alone");
    let dir = folder(&w.h, "wa", &[&w.again[0]]);
    let note = json!({"kind": "price note", "market": to_hex(&w.mid), "committee": to_hex(&w.cid), "t0": 31_000, "least": 11 * KAS, "most": 11 * KAS, "price": 11 * KAS, "spreadBps": 10});
    std::fs::write(format!("{dir}/n-note.json"), serde_json::to_string_pretty(&note).unwrap()).unwrap();
    let fm = format!("{}={}", w.market, log(&w.h, "m.jsonl", &[(31_000, "10"), (31_100, "10")]));
    let coins = w.h.funding_at(1_000, 31_000);
    let (a, f, lib) = (w.a.clone(), w.funder.clone(), w.lib.dir.clone());
    let out = w.h.ok(&["executor", "run", "--dir", &dir, "--keys", &a, "--jobs", "freeze", "--feed-log", &fm, "--scripts", &lib, "--daa", "31150", "--rounds", "1", "--funder", &f, "--funding", &coins, "--out-dir", &dir]);
    assert!(out.contains("LIE SEEN") && out.contains("freeze: ") && out.contains("== statement freeze"), "THE CORRECTION: {out}");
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
