//! The record on the verdict in the loop and at the command line (docs/DESIGN-PQ.md 3.7, decisions 330 to 340). The loop
//! runs as the command, one round a run, on a node served on this machine (`live59_cli.rs`'s), its transactions built by
//! the builders and verified by the tool in the engine before they are sent. The node does not run scripts.
//!
//! - `the_loop_charges_a_liar_that_forfeited_itself_in_its_exit`: the three liars sent proofs against themselves; their
//!   exits are read from the chain, one is charged, contested, decided and settled, and the record's file written.
//! - `the_loop_follows_a_charge_the_liar_contested_first`: a liar contests the loop's charge first, delivers the verdict
//!   nowhere, and files a charge of its own after it; the loop reads the contest from the chain, decides, and settles its
//!   charge beside its seal with the other one open. Before: the charge was not at its address and nothing was done.
//! - `a_record_another_wrote_is_read_and_voids`: a frozen lie, and a slash another key sent: its record is read from the
//!   chain and voids the lie. Before: its file had to be given.
//! - `the_command_line_of_a_committee_of_struck`: the bar of a contest, a top-up beyond twice, a charge of a time before
//!   the join, the seal found at the node and given as a file, what `committee show`, `show` and `market risk` say.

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
/// 100, four members of 10 KAS at the least.
const FAST: [&str; 16] = ["--charge-bond", "5", "--charge-daa", "300", "--judge-age-daa", "200", "--judge-unbond-daa", "200", "--judge-round-daa", "100", "--judge-min-stake", "20", "--min-member-stake", "10", "--min-total", "30"];

/// The committee of `--struck` and `FAST` with four members of 10 KAS (joined at 30,100 to 30,103) and its market, never
/// rolled: its first epoch [30,000, 33,000).
struct Base {
    h: H,
    funder: String,
    members: Vec<String>,
    genesis: String,
    committee: String,
    market: String,
    base: Vec<(Transaction, u64)>,
}

fn committee_world(tag: &str) -> Base {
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
    Base { h, funder, members, genesis, committee, market, base }
}

impl Base {
    /// A judge stake of `kas` of `owner`'s, landed at 30,000.
    fn stake(&mut self, owner: &str, kas: &str) -> String {
        let (d, _) = self.h.build(&self.funder, &["charge", "stake", "--committee", &self.genesis, "--value", kas, "--owner", owner]);
        self.base.push((tx_in(&d), 30_000));
        self.h.obj(&d, "judge stake", 30_000)
    }
    /// The signed price of member `i` for `t0`.
    fn signed(&self, i: usize, t0: i64, price: &str) -> String {
        let p = self.h.p(&format!("price-{i}-{t0}-{price}.json"));
        self.h.ok(&["price", "sign", "--market", &self.market, "--t0", &t0.to_string(), "--price", price, "--key", &self.members[i], "--out", &p]);
        p
    }
    /// The proof of member `i` against itself: a second price of one time, signed where its journal does not look.
    fn proof(&self, i: usize) -> [String; 2] {
        let a = self.signed(i, 30_400, "10");
        let twin = self.h.p(&format!("twin{i}.key.json"));
        std::fs::copy(&self.members[i], &twin).unwrap();
        let b = self.h.p(&format!("second-{i}.json"));
        self.h.ok(&["price", "sign", "--market", &self.market, "--t0", "30400", "--price", "11", "--key", &twin, "--out", &b]);
        [a, b]
    }
    fn cid(&self) -> String {
        read(&self.genesis)["committeeId"].as_str().unwrap().to_string()
    }
    fn mid(&self) -> String {
        read(&self.market)["id"].as_str().unwrap().to_string()
    }
}

/// Three liars of four: `committee_world` rolled to 33,000 (its epoch table [30,000, 36,000)); `stakes` judge stakes of 20
/// KAS of the funder's; members 0, 1 and 2 sign 20 KAS for the time 33,500 of its market (the feed 10) and post it (a
/// block at 33,520); the loop's folder holds the lie seen of that time and a log of the feed.
struct Liars {
    b: Base,
    rolled: String,
    table: String,
    stakes: Vec<String>,
    posts: Vec<Transaction>,
    dir: String,
    feed: String,
}

fn liars(tag: &str, stakes: usize) -> Liars {
    let mut b = committee_world(tag);
    let (d, _) = b.h.build(&b.funder, &["committee", "roll", "--committee", &b.committee, "--daa", "33000"]);
    b.base.push((tx_in(&d), 33_000));
    let (table, rolled) = (b.h.obj(&d, "epoch table", 33_000), b.h.obj(&d, "committee", 33_000));
    let funder = b.funder.clone();
    let files = (0..stakes).map(|_| b.stake(&funder, "20")).collect();
    let mut posts = vec![];
    for i in 0..3 {
        let sp = b.signed(i, 33_500, "20");
        let m = b.members[i].clone();
        let (d, _) = b.h.build(&m, &["price", "post", "--signed-price", &sp, "--key", &m]);
        posts.push(tx_in(&d));
    }
    let dir = b.h.p("wa");
    std::fs::create_dir_all(&dir).unwrap();
    let (cid, mid) = (b.cid(), b.mid());
    std::fs::write(format!("{dir}/lie-seen-{}-{}-33500.json", &cid[..8], &mid[..8]), json!({"kind": "lie seen", "committee": cid, "market": mid, "t0": 33_500, "gBps": 50, "until": 33_500 + 864_000, "why": "a statement that stood again at 20 KAS where the feed says 10"}).to_string()).unwrap();
    let feed = format!("{}={}", b.market, log(&b.h, "m.jsonl", &[(33_500, "10")]));
    Liars { b, rolled, table, stakes: files, posts, dir, feed }
}

impl Liars {
    fn node(&self) -> Node {
        let mut base = standing(&self.b.base);
        coin(&mut base, &self.b.funder, 0xf0);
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
        round(&self.b.h, node, daa, &self.dir, &self.b.funder, &self.b.funder, &more)
    }
    /// The newest file of the loop's folder that ends with `name`.
    fn newest(&self, name: &str) -> String {
        let mut v: Vec<_> = std::fs::read_dir(&self.dir).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().ends_with(name)).map(|e| (e.metadata().unwrap().modified().unwrap(), e.path().display().to_string())).collect();
        v.sort();
        v.pop().unwrap_or_else(|| panic!("no {name} in {}", self.dir)).1
    }
}

/// The file `f` with the landing `daa` written.
fn landed_at(f: &str, daa: u64) -> String {
    let mut v = read(f);
    v["daa"] = json!(daa);
    std::fs::write(f, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    f.to_string()
}

/// Whether `t` spends the output `op`.
fn spends(t: &Transaction, op: &TransactionOutpoint) -> bool {
    t.inputs.iter().any(|i| i.previous_outpoint == *op)
}

/// The one accepted transaction of `node` from the `k`th submission on.
fn sent(node: &Node, k: usize, out: &str) -> Transaction {
    let v = node.submits_from(k);
    assert!(v.len() == 1 && v[0].2.is_none(), "one send, taken: {:?}\n{out}", v.iter().map(|x| &x.2).collect::<Vec<_>>());
    v[0].1.clone()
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

// ------------------------------------------------------------------------------------------- the tests

/// Decisions 333 and 339. The three liars sent proofs against themselves in the block after their posts: none holds a
/// member, and each has 1 KAS in its exit. The loop reads the exits from the chain and charges one of them, with its one
/// judge stake; contests it, delivers the verdict, settles it in the exit, and writes the file of the record, which holds
/// the lie. The next round says nothing of the others: one record voids the lie.
#[test]
fn the_loop_charges_a_liar_that_forfeited_itself_in_its_exit() {
    let mut w = liars("pq309-forfeit", 1);
    let node = w.node();
    let mut committee = w.rolled.clone();
    let mut txs = vec![];
    let mut exits = vec![];
    for i in 0..3 {
        let [a, b] = w.b.proof(i);
        let m = w.b.members[i].clone();
        let (d, out) = w.b.h.build(&m, &["member", "forfeit", "--committee", &committee, "--signed-price", &a, "--signed-price", &b]);
        assert!(out.contains("its place is empty, 9 KAS of its 10 KAS are burned, 0 KAS go to the sender of this proof, and 1 KAS stay in its exit"), "{out}");
        committee = w.b.h.obj(&d, "committee", 33_540);
        exits.push(ObjFile::load(&w.b.h.obj(&d, "exit", 33_540)).unwrap().op);
        txs.push(tx_in(&d));
    }
    node.block(33_540, txs);
    let k = node.submits();
    let out = w.round(&node, 33_600);
    let charge = sent(&node, k, &out);
    assert!(exits.iter().any(|x| spends(&charge, x)), "an exit is charged: {out}");
    assert!(out.contains("charge: the exit "), "{out}");
    node.mine(33_650);
    let k = node.submits();
    let out = w.round(&node, 33_660);
    sent(&node, k, &out);
    assert!(out.contains("contest: the charge"), "{out}");
    node.mine(33_670);
    let k = node.submits();
    let out = w.round(&node, 33_780);
    sent(&node, k, &out);
    assert!(out.contains("refuted (NO led"), "{out}");
    node.mine(33_790);
    let k = node.submits();
    let out = w.round(&node, 34_400);
    assert!(out.contains("in the member's exit: the price was refuted"), "{out}");
    assert!(node.submits_from(k).iter().all(|(_, _, r)| r.is_none()), "{out}");
    let rec = ObjFile::load(&w.newest("-struck-record.json")).unwrap();
    let r = Struck::of_script(&rec.redeem).expect("the record");
    assert_eq!((to_hex(&r.market), r.first, r.end), (w.b.mid(), 33_500, 35_999), "from the lie to the end of the last table");
    node.mine(34_410);
    let k = node.submits();
    let out = w.round(&node, 34_420);
    assert!(!node.submits_from(k).iter().any(|(_, t, _)| exits.iter().any(|x| spends(t, x))), "no other exit charged: {out}");
}

/// Decisions 330 and 339. The loop charges member 0; the liar contests that charge at once with a judge stake of its own (at
/// least what it joined with), and files two charges on itself after it. The loop reads the contest from the chain, decides
/// it once its round has closed, and settles it beside its seal with the other two open: the record written, the exit
/// carrying the liar's own charges.
#[test]
fn the_loop_follows_a_charge_the_liar_contested_first() {
    let mut w = liars("pq309-contest", 1);
    let m0 = w.b.members[0].clone();
    let theirs = w.b.stake(&m0, "20");
    let node = w.node();
    let k = node.submits();
    let out = w.round(&node, 33_600);
    let charge = sent(&node, k, &out);
    assert!(out.contains("charge: member 0 ("), "{out}");
    node.mine(33_650);
    let cf = landed_at(&w.newest("-charge.json"), 33_650);
    let (d, _) = w.b.h.build(&m0, &["charge", "contest", "--charge", &cf, "--stake", &theirs, "--key", &m0, "--daa", "33655"]);
    let mut txs = vec![tx_in(&d)];
    let mut committee = landed_at(&w.newest("-committee.json"), 33_650);
    for p in ["1", "2"] {
        let own = w.b.signed(0, if p == "1" { 33_100 } else { 33_200 }, p);
        let (d, _) = w.b.h.build(&m0, &["charge", "create", "--committee", &committee, "--signed-price", &own]);
        committee = w.b.h.obj(&d, "committee", 33_655);
        txs.push(tx_in(&d));
    }
    node.block(33_655, txs);
    let out = w.round(&node, 33_660);
    assert!(out.contains("which another's transaction") && out.contains("read from the chain"), "the contest is read: {out}");
    let k = node.submits();
    let out = w.round(&node, 33_780);
    let v = sent(&node, k, &out);
    assert!(out.contains("refuted (NO led"), "{out}");
    let _ = v;
    node.mine(33_790);
    let k = node.submits();
    let out = w.round(&node, 34_400);
    let slash = node.submits_from(k).into_iter().find(|(_, t, _)| t.inputs.len() >= 4).expect("the settle");
    assert!(slash.2.is_none(), "{out}");
    assert!(out.contains("settle: the charge") && out.contains("of member 0: the price was refuted"), "{out}");
    assert!(spends(&slash.1, &TransactionOutpoint { transaction_id: charge.id(), index: 2 }), "beside its seal, whatever was filed after it");
    let x = OObj::decode(&ObjFile::load(&w.newest("-exit.json")).unwrap().redeem).unwrap();
    let OObj::C(kpf_protocol::committee_build::CObj::Exit(x)) = x else { panic!("an exit") };
    assert_eq!((x.amount, x.terms().open), (KAS as i64, 2), "1 KAS, its own two charges open on it");
    assert!(Struck::of_script(&ObjFile::load(&w.newest("-struck-record.json")).unwrap().redeem).is_some());
}

/// Decision 339, which closes decision 232's gap. B's lie stood again on A's position and A's loop froze it; another key
/// charged a member for that time, contested it, delivered the verdict and sent the slash. A's loop, given no file of it,
/// reads the record from the chain and voids the lie beside it.
#[test]
fn a_record_another_wrote_is_read_and_voids() {
    let mut w = committee_world("pq309-void");
    let (funder, market) = (w.funder.clone(), w.market.clone());
    let (a, b) = (w.h.key("a"), w.h.key("b"));
    let stake = w.stake(&funder, "20");
    let lib = w.h.lib(&funder, 2, &["--no-copies"]);
    let state = w.h.obj(&lib.dir, "script-KpfBiState", 30_050);
    let x = p183(&mut w.h, &lib, &market, &a, &b, &funder, 0);
    let (d4, _) = w.h.build_at(&b, 31_000, &["position", "close", "--position", &x, "--side", "b", "--t0", "31000", "--price", "11", "--force", "--script", &state]);
    let v = read(&w.h.obj(&d4, "bilateral-statement", 31_010));
    let BilateralObj::Statement { on, st, said } = BilateralObj::decode(&from_hex(v["bilateral"].as_str().unwrap()).unwrap()).unwrap() else { panic!("a statement") };
    let again = w.h.p("again-bilateral-statement.json");
    let mut va = v.clone();
    va["daa"] = json!(31_100);
    write_obj(&va, &BilateralObj::Statement { on, st: st.marked(2), said }, &again);
    // Another key's work, every transaction of it: the charge of member 1 for 31,000, its contest, verdict and slash.
    let other = w.h.key("other");
    let sp = w.signed(1, 31_000, "11");
    let (d, _) = w.h.build(&other, &["charge", "create", "--committee", &w.committee, "--signed-price", &sp]);
    let mut txs = vec![(tx_in(&d), 31_100)];
    let (held, charge, seal) = (w.h.obj(&d, "committee", 31_100), w.h.obj(&d, "charge", 31_100), w.h.obj(&d, "charge seal", 31_100));
    let (d, _) = w.h.build(&other, &["charge", "contest", "--charge", &charge, "--stake", &stake, "--key", &funder, "--daa", "31110"]);
    txs.push((tx_in(&d), 31_110));
    let (contested, dispute) = (w.h.obj(&d, "charge", 31_110), w.h.obj(&d, "out2-judge-stake", 31_110));
    let (d, _) = w.h.build(&other, &["charge", "decide", "--charge", &contested, "--dispute", &dispute]);
    txs.push((tx_in(&d), 31_220));
    let decided = w.h.obj(&d, "charge", 31_220);
    let (d, out) = w.h.build(&other, &["charge", "settle", "--charge", &decided, "--committee", &held, "--seal", &seal, "--daa", "31230"]);
    assert!(out.contains("The committee's record is written: the market"), "{out}");
    txs.push((tx_in(&d), 31_230));
    // A's loop: the freeze in one round, and in the next the void beside the record it reads.
    let dir = folder(&w.h, "wa", &[&again]);
    let fm = format!("{market}={}", log(&w.h, "m.jsonl", &[(31_000, "10"), (31_400, "10")]));
    let mut all = w.base.clone();
    all.extend([(tx_at(&lib.genesis), 30_050), (tx_at(&lib.registry), 30_050)]);
    let mut base = standing(&all);
    add(&mut base, &ObjFile::load(&again).unwrap(), 31_100);
    coin(&mut base, &funder, 0xf0);
    let node = Node::start(31_450, base);
    let go = |daa: u64| round(&w.h, &node, daa, &dir, &a, &funder, &["--jobs", "freeze,void,thaw", "--feed-log", &fm]);
    let k = node.submits();
    let out = go(31_450);
    let freeze = sent(&node, k, &out);
    node.mine(31_460);
    for (t, daa) in txs {
        node.block(daa, vec![t]);
    }
    let k = node.submits();
    let out = go(31_600);
    assert!(out.contains("void: a record of the committee") && out.contains("read from the chain"), "{out}");
    let void = sent(&node, k, &out);
    assert!(spends(&void, &TransactionOutpoint { transaction_id: freeze.id(), index: 0 }), "the frozen lie voided: {out}");
}

/// The command line of a committee of `--struck`.
#[test]
fn the_command_line_of_a_committee_of_struck() {
    let mut w = committee_world("pq309-cli");
    let (funder, m0) = (w.funder.clone(), w.members[0].clone());
    // The terms are said: what a member joined with, since when, its charges.
    let out = w.h.ok(&["committee", "show", "--committee", &w.committee]);
    assert!(out.contains("joined with 10 KAS (what a contest of a charge of it brings at the least; topped up to twice that at the most); its signature counts from DAA 30000; 0 charge(s) open"), "{out}");
    // A top-up to twice what it joined with, no further.
    let fund = w.h.funding_at(100, 0);
    let (ok, _, err) = w.h.run(&["member", "top-up", "--committee", &w.committee, "--genesis", &w.genesis, "--member", "0", "--amount", "11", "--funder", &funder, "--funding", &fund]);
    assert!(!ok && err.contains("above twice what the member joined with"), "{err}");
    let (d, _) = w.h.build(&funder, &["member", "top-up", "--committee", &w.committee, "--genesis", &w.genesis, "--member", "0", "--amount", "10"]);
    let topped = w.h.obj(&d, "committee", 30_200);
    let topped_tx = tx_in(&d);
    // A charge of a time its signature counts at; none before, none no table serves yet.
    for t0 in [29_900, 33_000] {
        let sp = w.signed(0, t0, "20");
        let (ok, _, err) = w.h.run(&["charge", "create", "--committee", &topped, "--signed-price", &sp, "--funder", &funder, "--funding", &fund]);
        assert!(!ok && err.contains(if t0 < 30_000 { "before the member's first" } else { "after the tables of the last roll" }), "{err}");
    }
    let sp = w.signed(0, 30_500, "20");
    let (d, out) = w.h.build(&funder, &["charge", "create", "--committee", &topped, "--signed-price", &sp]);
    assert!(out.contains("Contest it with one judge stake of at least 10 KAS") && out.contains("the charge's seal, 1 KAS of yours"), "{out}");
    let charge_tx = tx_in(&d);
    let (held, charge, seal) = (w.h.obj(&d, "committee", 30_600), w.h.obj(&d, "charge", 30_600), w.h.obj(&d, "charge seal", 30_600));
    let out = w.h.ok(&["legacy", "inspect", &seal]);
    assert!(out.contains("the committee's seal of the charge"), "{out}");
    let out = w.h.ok(&["committee", "show", "--committee", &held]);
    assert!(out.contains("1 charge(s) open"), "{out}");
    // The judge: a contest, and the verdict.
    let stake = w.stake(&funder, "20");
    let (d, _) = w.h.build(&funder, &["charge", "contest", "--charge", &charge, "--stake", &stake, "--key", &funder, "--daa", "30640"]);
    let (contested, dispute) = (w.h.obj(&d, "charge", 30_650), w.h.obj(&d, "out2-judge-stake", 30_650));
    let (d, _) = w.h.build(&funder, &["charge", "decide", "--charge", &contested, "--dispute", &dispute]);
    let decided = w.h.obj(&d, "charge", 30_760);
    // The settle: its seal asked for, refused as another's, found at the node, or given.
    let settle = ["charge", "settle", "--charge", &decided, "--committee", &held, "--funder", &funder, "--funding", &fund];
    let (ok, _, err) = w.h.run(&settle);
    assert!(!ok && err.contains("the charge's seal is found at the node (--node URL), or give its file"), "{err}");
    let (ok, _, err) = w.h.run(&[&settle[..], &["--before", &"0".repeat(64)]].concat());
    assert!(!ok && err.contains("a charge of this committee is shown by its seal"), "{err}");
    let sp3 = w.signed(3, 30_500, "20");
    let (d, _) = w.h.build(&funder, &["charge", "create", "--committee", &held, "--signed-price", &sp3]);
    let wrong = w.h.obj(&d, "charge seal", 30_700);
    let (ok, _, err) = w.h.run(&[&settle[..], &["--seal", &wrong]].concat());
    assert!(!ok && err.contains("--seal is not the seal of this charge of this stake"), "{err}");
    let mut txs = w.base.clone();
    txs.extend([(topped_tx, 30_200), (charge_tx, 30_600)]);
    let mut base = standing(&txs);
    add(&mut base, &ObjFile::load(&decided).unwrap(), 30_760);
    coin(&mut base, &funder, 0xf0);
    let node = Node::start(30_800, base);
    let out = w.h.ok(&["charge", "settle", "--charge", &decided, "--committee", &held, "--funder", &funder, "--node", &node.url]);
    assert!(out.contains("Of the stake of 20 KAS 19 KAS are taken") && out.contains("1 KAS stay in its exit") && out.contains("from DAA 30500 to DAA 32999"), "{out}");
    let (d, _) = w.h.build(&funder, &["charge", "settle", "--charge", &decided, "--committee", &held, "--seal", &seal]);
    let exit = w.h.obj(&d, "exit", 30_800);
    let out = w.h.ok(&["legacy", "inspect", &exit]);
    assert!(out.contains("it can be charged for prices of DAA 30000 to 32999, a contest of at least 1 KAS; 0 charge(s) open"), "{out}");
    // The exit forfeits nothing more; the emptied member's stake is charged in it, and settled there.
    let [pa, pb] = w.proof(0);
    let (ok, _, err) = w.h.run(&["member", "forfeit", "--exit", &exit, "--signed-price", &pa, "--signed-price", &pb, "--funder", &m0, "--funding", &fund]);
    assert!(!ok && err.contains("1 KAS of it is left"), "{err}");
    let sp = w.signed(0, 31_000, "30");
    let (d, _) = w.h.build(&funder, &["charge", "create", "--exit", &exit, "--signed-price", &sp]);
    let (exit, charge, seal) = (w.h.obj(&d, "exit", 30_900), w.h.obj(&d, "charge", 30_900), w.h.obj(&d, "charge seal", 30_900));
    let (d, out) = w.h.build(&funder, &["charge", "settle", "--charge", &charge, "--exit", &exit, "--seal", &seal, "--daa", "31201"]);
    assert!(out.contains("the charge lapsed") && tx_in(&d).inputs.len() >= 4, "{out}");
    // `market risk`: the bar, the price of a record, and a judge stake too small for a member.
    let out = w.h.ok(&["market", "risk", "--market", &w.market, "--committee", &w.committee, "--judge-stake", &stake, "--daa", "31000"]);
    assert!(out.contains("one refuted charge of any liar voids the lie's frozen statements: a contest of it is one judge stake of at least what that member joined with, 10 to 10 KAS here"), "{out}");
    assert!(out.contains("a record can be bought: a member that joined with the least stake, 10 KAS") && !out.contains("WARNING: "), "{out}");
    let fifth = w.h.key("fifth");
    let big = {
        let (d, _) = w.h.build(&funder, &["member", "join", "--committee", &w.committee, "--genesis", &w.genesis, "--member", "4", "--amount", "50", "--owner", &fifth]);
        w.h.obj(&d, "committee", 30_150)
    };
    let out = w.h.ok(&["market", "risk", "--market", &w.market, "--committee", &big, "--judge-stake", &stake, "--daa", "31000"]);
    assert!(out.contains("WARNING: 1 of the 5 member(s) joined with more than the largest aged judge stake given (20 KAS)"), "{out}");
    // A contest below the bar is refused.
    let sp = w.signed(0, 30_500, "20");
    let (d, _) = w.h.build(&funder, &["member", "join", "--committee", &w.committee, "--genesis", &w.genesis, "--member", "5", "--amount", "50", "--owner", &m0]);
    let two = w.h.obj(&d, "committee", 30_150);
    let (d, _) = w.h.build(&funder, &["charge", "create", "--committee", &two, "--member", "5", "--signed-price", &sp]);
    let heavy = w.h.obj(&d, "charge", 30_600);
    let (ok, _, err) = w.h.run(&["charge", "contest", "--charge", &heavy, "--stake", &stake, "--key", &funder, "--daa", "30640", "--funder", &funder, "--funding", &fund]);
    assert!(!ok && err.contains("a contest of this charge brings at least the stake charged"), "{err}");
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
