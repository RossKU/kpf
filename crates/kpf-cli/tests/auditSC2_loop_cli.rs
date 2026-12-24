//! Review SC2 of the record on the verdict, the loop's side (docs/DESIGN-STAKE-CAP.md, "Review SC2"): what the loop that
//! holds a side's rights does when a liar acts against it. The harness is `record_cli.rs`'s, copied: the loop runs as the
//! command, one round a run, on a node served on this machine; the node does not run scripts.
//!
//! Each test runs the attack of a finding and holds what closes it (decisions 341 to 351 there; a test that fails here
//! says that a finding is open again):
//! - SC2-1: `the_loop_delivers_the_verdict_of_a_contest_of_dust`.
//! - SC2-2: `a_charge_the_committees_next_spend_drops_is_sent_again`, `a_contest_the_node_drops_is_sent_again`,
//!   `a_loop_that_goes_on_sends_the_dropped_charges_again_on_its_coin`.
//! - SC2-3: `a_lie_on_two_markets_at_one_time_is_charged_on_both`.
//! - SC2-4: `every_loop_retires_a_day_table_it_knows_whoever_rolled_it`.
//! - SC2-8: `a_lie_outlives_a_charge_of_it_that_was_upheld`.
//! - The one suspected: `a_lying_key_is_charged_in_every_place_it_holds`.
//! - The loops answer (decision 349): `the_loop_raises_a_charge_answered_on_yes_until_its_cap`,
//!   `a_members_loop_answers_the_charge_of_a_true_price`, `a_members_loop_answers_nothing_its_feed_does_not_agree_with`.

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
use kpf_protocol::judge::{NO, STATUS_DISPUTE, YES};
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
    liars_with(tag, stakes, None)
}

/// `liars`, member 0 joined in a second place with `second` KAS before the roll where that is said: it alone lies then.
fn liars_with(tag: &str, stakes: usize, second: Option<&str>) -> Liars {
    let mut b = committee_world(tag);
    if let Some(kas) = second {
        let (funder, committee, genesis, m) = (b.funder.clone(), b.committee.clone(), b.genesis.clone(), b.members[0].clone());
        let (d, _) = b.h.build(&funder, &["member", "join", "--committee", &committee, "--genesis", &genesis, "--member", "7", "--amount", kas, "--owner", &m]);
        b.base.push((tx_in(&d), 30_130));
        b.committee = b.h.obj(&d, "committee", 30_130);
    }
    let (d, _) = b.h.build(&b.funder, &["committee", "roll", "--committee", &b.committee, "--daa", "33000"]);
    b.base.push((tx_in(&d), 33_000));
    let (table, rolled) = (b.h.obj(&d, "epoch table", 33_000), b.h.obj(&d, "committee", 33_000));
    let funder = b.funder.clone();
    let files = (0..stakes).map(|_| b.stake(&funder, "20")).collect();
    let mut posts = vec![];
    for i in 0..if second.is_some() { 1 } else { 3 } {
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

/// The charges among the submissions of `node` from the `k`th on: the market each names, by the files of `dir`.
fn charges(node: &Node, k: usize, dir: &str) -> Vec<(Transaction, String)> {
    let mut v = vec![];
    for (_, t, refused) in node.submits_from(k) {
        assert!(refused.is_none(), "{refused:?}");
        for e in std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path().display().to_string()).filter(|p| p.ends_with("-charge.json")) {
            let f = ObjFile::load(&e).unwrap();
            if f.op.transaction_id == t.id() {
                if let OObj::C(kpf_protocol::committee_build::CObj::Charge(c)) = OObj::decode(&f.redeem).unwrap() {
                    if c.status == kpf_protocol::committee::CHARGE_PENDING {
                        v.push((t.clone(), to_hex(&c.market)));
                    }
                }
            }
        }
    }
    v
}

/// SC2-2. The loop charges the three liars of one lie, each charge on the committee's output the one before wrote, all
/// waiting. One top-up of 1 KAS to a liar's own stake (its own coin) lands on the committee's output first: a node drops
/// the three charges. The mark of each ends where nothing stands under its id and nothing of it waits (decision 343):
/// the next round sends the three again on the committee as the top-up left it, with the judge stakes held for them.
/// Dropped once more, they are sent once more, and that is an alarm. A charge that landed is never sent again.
#[test]
fn a_charge_the_committees_next_spend_drops_is_sent_again() {
    let mut w = liars("sc2-dropped", 3);
    let node = w.node();
    let k = node.submits();
    let out = w.round(&node, 33_600);
    assert_eq!(charges(&node, k, &w.dir).len(), 3, "three liars charged: {out}");
    // While they wait, nothing is sent again.
    let k = node.submits();
    let out = w.round(&node, 33_652);
    assert_eq!(node.submits(), k, "{out}");
    let (m0, genesis) = (w.b.members[0].clone(), w.b.genesis.clone());
    let mut committee = w.rolled.clone();
    for (n, daa) in [(1, 33_660), (2, 33_760)] {
        // The liar's top-up, in a block; the charges conflict with it and are dropped.
        let (d, _) = w.b.h.build(&m0, &["member", "top-up", "--committee", &committee, "--genesis", &genesis, "--member", "0", "--amount", "1"]);
        committee = w.b.h.obj(&d, "committee", daa);
        node.st.lock().unwrap().waiting.clear();
        node.block(daa, vec![tx_in(&d)]);
        let k = node.submits();
        let out = w.round(&node, daa + 10);
        assert_eq!(charges(&node, k, &w.dir).len(), 3, "dropped {n} time(s) and sent again: {out}");
        let said = alarms(&out).iter().filter(|l| l.contains("dropped 2 time(s), sent again")).count();
        assert_eq!(said, if n == 2 { 3 } else { 0 }, "dropped again is an alarm: {out}");
    }
    node.mine(33_800);
    let k = node.submits();
    let out = w.round(&node, 33_860) + &w.round(&node, 33_920);
    assert!(charges(&node, k, &w.dir).is_empty(), "a charge that landed is sent once: {out}");
    assert_eq!(node.submits_from(k).len(), 3, "each contested: {out}");
}

/// SC2-2 in one process of several rounds. The funder holds one coin, so the second and the third charge spend the change
/// of the one before. All three are dropped: their changes stand nowhere, and the coin is the funder's again. The next
/// round builds on the coin, not on a change that is no more (which a node refuses as an orphan).
#[test]
fn a_loop_that_goes_on_sends_the_dropped_charges_again_on_its_coin() {
    let mut w = liars("sc2-goes-on", 3);
    let node = w.node();
    let (m0, genesis, rolled) = (w.b.members[0].clone(), w.b.genesis.clone(), w.rolled.clone());
    let (d, _) = w.b.h.build(&m0, &["member", "top-up", "--committee", &rolled, "--genesis", &genesis, "--member", "0", "--amount", "1"]);
    let top = tx_in(&d);
    let mut v: Vec<&str> = vec!["executor", "run", "--dir", &w.dir, "--keys", &w.b.funder, "--node", &node.url, "--funder", &w.b.funder, "--out-dir", &w.dir, "--submit", "--rounds", "6", "--loop", "1", "--jobs", "charge,decide", "--committee", &w.rolled, "--epoch-table", &w.table, "--feed-log", &w.feed];
    for s in &w.stakes {
        v.extend(["--judge-stake", s.as_str()]);
    }
    let child = Command::new(env!("CARGO_BIN_EXE_kpf")).args(&v).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn().unwrap();
    let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while node.waiting().len() < 3 && std::time::Instant::now() < until {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let k = {
        let mut st = node.st.lock().unwrap();
        assert_eq!(st.waiting.len(), 3, "three charges");
        st.waiting.clear();
        st.block(33_650, vec![top]);
        st.daa = 33_660;
        st.submits.len()
    };
    let o = child.wait_with_output().unwrap();
    let out = String::from_utf8_lossy(&o.stdout).into_owned();
    let taken = node.submits_from(k).into_iter().filter(|(_, _, r)| r.is_none()).count();
    assert_eq!((taken, node.waiting().len()), (3, 3), "sent again, once: {out}");
    assert!(!alarms(&out).iter().any(|l| l.contains("orphan")), "{out}");
}

/// SC2-2 of a contest. The loop's contest leaves the node and its charge stands: it is sent again, with the same judge
/// stake, and the charge does not lapse.
#[test]
fn a_contest_the_node_drops_is_sent_again() {
    let w = liars("sc2-contest", 1);
    let node = w.node();
    w.round(&node, 33_600);
    node.mine(33_650);
    let k = node.submits();
    let out = w.round(&node, 33_660);
    let first = sent(&node, k, &out);
    node.st.lock().unwrap().waiting.clear();
    let k = node.submits();
    let out = w.round(&node, 33_720);
    let again = sent(&node, k, &out);
    assert_eq!((&first.inputs[0].previous_outpoint, &first.inputs[1].previous_outpoint), (&again.inputs[0].previous_outpoint, &again.inputs[1].previous_outpoint), "the same charge and stake: {out}");
    assert!(out.contains("the contest of the charge") && out.contains("dropped 1 time(s), sent again"), "{out}");
}

/// SC2-3. The quorum lies on two markets of the committee at one grid time. The loop holds six judge stakes, enough for
/// three liars on each, and charges each liar on both: the mark of a charge names its committee and its market too
/// (decision 344).
#[test]
fn a_lie_on_two_markets_at_one_time_is_charged_on_both() {
    let mut w = liars("sc2-markets", 6);
    // A second market of the committee, the same three liars at the same time.
    let feed = w.b.h.p("feed2.txt");
    std::fs::write(&feed, FEED.replace("example underlying", "another underlying")).unwrap();
    let market2 = w.b.h.p("market2.json");
    let genesis = w.b.genesis.clone();
    w.b.h.ok(&["market", "create", "--committee", &genesis, "--feed", &feed, "--out", &market2]);
    let mid2 = read(&market2)["id"].as_str().unwrap().to_string();
    let first = std::mem::replace(&mut w.b.market, market2.clone());
    let mut posts = vec![];
    for i in 0..3 {
        let p = w.b.h.p(&format!("second-market-{i}.json"));
        w.b.h.ok(&["price", "sign", "--market", &market2, "--t0", "33500", "--price", "20", "--key", &w.b.members[i], "--out", &p]);
        let m = w.b.members[i].clone();
        let (d, _) = w.b.h.build(&m, &["price", "post", "--signed-price", &p, "--key", &m]);
        posts.push(tx_in(&d));
    }
    w.b.market = first;
    let (cid, mid) = (w.b.cid(), w.b.mid());
    assert_ne!(mid, mid2);
    std::fs::write(format!("{}/lie-seen-{}-{}-33500.json", w.dir, &cid[..8], &mid2[..8]), json!({"kind": "lie seen", "committee": cid, "market": mid2, "t0": 33_500, "gBps": 50, "until": 33_500 + 864_000, "why": "the same quorum on another market"}).to_string()).unwrap();
    let node = w.node();
    node.block(33_521, posts);
    let feed2 = format!("{market2}={}", log(&w.b.h, "m2.jsonl", &[(33_500, "10")]));
    let go = |daa: u64| {
        let mut more = vec!["--jobs", "charge,decide", "--committee", w.rolled.as_str(), "--epoch-table", w.table.as_str(), "--feed-log", w.feed.as_str(), "--feed-log", feed2.as_str()];
        for s in &w.stakes {
            more.extend(["--judge-stake", s.as_str()]);
        }
        round(&w.b.h, &node, daa, &w.dir, &w.b.funder, &w.b.funder, &more)
    };
    let k = node.submits();
    let mut said = go(33_600);
    node.mine(33_650);
    said.push_str(&go(33_660));
    let v = charges(&node, k, &w.dir);
    let on = |m: &str| v.iter().filter(|(_, x)| x == m).count();
    println!("charges on the first market {}, on the second {}; the alarms: {:#?}", on(&mid), on(&mid2), alarms(&said));
    assert_eq!((on(&mid), on(&mid2)), (3, 3), "each liar on each market: {said}");
}

/// The file of the loop's folder of the charge that `t` wrote.
fn charge_file(dir: &str, t: &Transaction) -> String {
    std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path().display().to_string()).find(|p| p.ends_with("-charge.json") && ObjFile::load(p).unwrap().op.transaction_id == t.id()).expect("the charge's file")
}

/// SC2-1 in the loop. The liars contest the loop's charge first, its dispute holding 0.037 KAS. (The struck family's
/// charge refuses such a contest: `auditSC2_struck.rs`; this node runs no scripts, and the other families' take it.) The
/// loop reads the contest from the chain, delivers the verdict with 0.5 KAS in the pool, its own, and settles: the slash
/// and the record.
#[test]
fn the_loop_delivers_the_verdict_of_a_contest_of_dust() {
    let mut w = liars("sc2-dust", 1);
    let m0 = w.b.members[0].clone();
    let theirs = w.b.stake(&m0, "20");
    let node = w.node();
    let k = node.submits();
    let out = w.round(&node, 33_600);
    let v = charges(&node, k, &w.dir);
    assert_eq!((v.len(), node.submits() - k), (1, 1), "one charge and nothing else: {out}");
    node.mine(33_650);
    let cf = landed_at(&charge_file(&w.dir, &v[0].0), 33_650);
    let (d, _) = w.b.h.build(&m0, &["charge", "contest", "--charge", &cf, "--stake", &theirs, "--key", &m0, "--daa", "33655"]);
    let mut t = tx_in(&d);
    t.outputs[2].value = 3_700_000;
    t.finalize();
    node.block(33_655, vec![t]);
    let mut said = w.round(&node, 33_660);
    let k = node.submits();
    said.push_str(&w.round(&node, 33_780));
    let verdict = sent(&node, k, &said);
    assert_eq!(verdict.outputs[0].value, 50_000_000, "0.5 KAS in the pool");
    node.mine(33_790);
    said.push_str(&w.round(&node, 34_400));
    node.mine(34_410);
    assert!(said.contains("read from the chain") && !said.contains("was not delivered"), "{said}");
    let rec = ObjFile::load(&w.newest("-struck-record.json")).unwrap();
    assert!(Struck::of_script(&rec.redeem).is_some_and(|r| r.first == 33_500), "the record");
}

/// What the loop's folder holds of a transaction it sent, its file landed at `daa`.
fn file_of(dir: &str, t: &Transaction, name: &str, daa: u64) -> String {
    let tag: String = t.id().to_string().chars().take(8).collect();
    let all: Vec<String> = std::fs::read_dir(dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.starts_with(&tag)).collect();
    let f = all.iter().find(|n| n.contains(name)).unwrap_or_else(|| panic!("no {name} among {all:?}"));
    landed_at(&format!("{dir}/{f}"), daa)
}

/// The dispute that stands at the node under the charge that `charge` wrote, by the newest file of `dir` that is one.
fn dispute_in(node: &Node, dir: &str) -> kpf_protocol::judge::Js {
    let outs = node.st.lock().unwrap().outputs();
    let standing: BTreeSet<String> = outs.into_values().flatten().map(|e| format!("{}:{}", e["outpoint"]["transactionId"].as_str().unwrap(), e["outpoint"]["index"])).collect();
    std::fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|e| e.path().display().to_string())
        .filter(|p| p.ends_with("-stake.json"))
        .filter_map(|p| Some((ObjFile::load(&p).ok()?, stake_of(&p))))
        .find(|(f, s)| s.status == STATUS_DISPUTE && standing.contains(&format!("{}:{}", f.op.transaction_id, f.op.index)))
        .expect("a dispute that stands")
        .1
}

/// The loop's charge of a liar and its contest, both landed (33,650 and 33,670): the committee's file after the charge,
/// the seal's, the contested charge's and the dispute's.
fn contested(w: &Liars, node: &Node) -> [String; 4] {
    let k = node.submits();
    let out = w.round(node, 33_600);
    let v = charges(node, k, &w.dir);
    assert_eq!(v.len(), 1, "one charge: {out}");
    node.mine(33_650);
    let (held, seal) = (file_of(&w.dir, &v[0].0, "out0-committee", 33_650), file_of(&w.dir, &v[0].0, "out2-charge-seal", 33_650));
    let k = node.submits();
    let out = w.round(node, 33_660);
    let contest = sent(node, k, &out);
    node.mine(33_670);
    [held, seal, file_of(&w.dir, &contest, "out0-charge", 33_670), file_of(&w.dir, &contest, "out2-judge-stake", 33_670)]
}

/// SC2-8. One of three liars answers the contest of its charge on YES with 25 KAS against the loop's 20, the loop's one
/// stake; the verdict upholds the price, and the loop settles the charge as cleared. The lie's mark stands (decision 346: no
/// record holds the lie): given a second judge stake after it, the loop charges the next of the signers, and not the
/// first again.
#[test]
fn a_lie_outlives_a_charge_of_it_that_was_upheld() {
    let mut w = liars("sc2-upheld", 1);
    let m0 = w.b.members[0].clone();
    let theirs = w.b.stake(&m0, "25");
    let funder = w.b.funder.clone();
    let second = w.b.stake(&funder, "20");
    let node = w.node();
    let [held, seal, charge, dispute] = contested(&w, &node);
    let (d, _) = w.b.h.build(&m0, &["charge", "answer", "--dispute", &dispute, "--charge", &charge, "--side", "yes", "--stake", &theirs, "--key", &m0, "--committee", &held, "--seal", &seal]);
    node.block(33_680, vec![tx_in(&d)]);
    let mut said = w.round(&node, 33_690);
    assert!(alarms(&said).iter().any(|l| l.contains("YES leads with 25 KAS against 20 on NO") && l.contains("11.25 KAS more of aged judge stake") && l.contains("the loop holds 0 KAS")), "no stake left to raise with, an alarm: {said}");
    said.push_str(&w.round(&node, 33_790));
    node.mine(33_800);
    said.push_str(&w.round(&node, 34_410));
    node.mine(34_420);
    assert!(said.contains("upheld (YES led)") && said.contains("the bond"), "{said}");
    w.stakes.push(second);
    let k = node.submits();
    let out = w.round(&node, 35_100);
    let v = charges(&node, k, &w.dir);
    assert_eq!(v.len(), 1, "another signer charged: {out}");
    let OObj::C(kpf_protocol::committee_build::CObj::Charge(c)) = OObj::decode(&ObjFile::load(&charge_file(&w.dir, &v[0].0)).unwrap().redeem).unwrap() else { panic!("a charge") };
    assert_ne!(c.stake_key, kpf_cli::keys::party(&m0, Network::Testnet10).unwrap(), "not the one whose charge was upheld");
}

/// The one suspected (decision 348). A liar holds two places, one of the least stake and one of 40 KAS. The loop charged
/// its lowest bar alone; it charges both, the heavier first, each with a stake that opens its contest.
#[test]
fn a_lying_key_is_charged_in_every_place_it_holds() {
    let mut w = liars_with("sc2-places", 1, Some("40"));
    let funder = w.b.funder.clone();
    let large = w.b.stake(&funder, "40");
    w.stakes.push(large);
    let node = w.node();
    let k = node.submits();
    let out = w.round(&node, 33_600);
    let v = charges(&node, k, &w.dir);
    let m0 = kpf_cli::keys::party(&w.b.members[0], Network::Testnet10).unwrap();
    let bars: Vec<i64> = v
        .iter()
        .map(|(t, _)| match OObj::decode(&ObjFile::load(&charge_file(&w.dir, t)).unwrap().redeem).unwrap() {
            OObj::C(kpf_protocol::committee_build::CObj::Charge(c)) => {
                assert_eq!(c.stake_key, m0, "{out}");
                c.at_stake
            }
            _ => panic!("a charge"),
        })
        .collect();
    assert_eq!(bars, vec![40 * KAS as i64, 10 * KAS as i64], "both places of the key, the heavier first: {out}");
}

/// Decision 349. A liar answers the loop's charge on YES with 25 KAS against 20. The loop's feed still says that the price
/// was a lie: it raises NO with 20 KAS more, which leads; the round begins again, and the verdict refutes the price. With
/// `--answer-max` below what it takes, it raises nothing and says so.
#[test]
fn the_loop_raises_a_charge_answered_on_yes_until_its_cap() {
    for (cap, raises) in [("10", false), ("20", true)] {
        let mut w = liars(&format!("sc2-raise-{cap}"), 1);
        let m0 = w.b.members[0].clone();
        let theirs = w.b.stake(&m0, "25");
        let funder = w.b.funder.clone();
        let second = w.b.stake(&funder, "20");
        let node = w.node();
        let [held, seal, charge, dispute] = contested(&w, &node);
        w.stakes.push(second);
        let (d, _) = w.b.h.build(&m0, &["charge", "answer", "--dispute", &dispute, "--charge", &charge, "--side", "yes", "--stake", &theirs, "--key", &m0, "--committee", &held, "--seal", &seal]);
        node.block(33_680, vec![tx_in(&d)]);
        // (A lie of the other signers is charged with the free stake where it is not raised with: the job decide alone.)
        let go = |daa: u64, jobs: &str| {
            let mut more = vec!["--jobs", jobs, "--answer-max", cap, "--committee", w.rolled.as_str(), "--epoch-table", w.table.as_str(), "--feed-log", w.feed.as_str()];
            for s in &w.stakes {
                more.extend(["--judge-stake", s.as_str()]);
            }
            round(&w.b.h, &node, daa, &w.dir, &w.b.funder, &w.b.funder, &more)
        };
        let k = node.submits();
        std::fs::rename(lie_file(&w.dir), format!("{}/kept.txt", w.dir)).unwrap();
        let out = go(33_690, "charge,decide");
        if !raises {
            assert_eq!(node.submits(), k, "{out}");
            assert!(alarms(&out).iter().any(|l| l.contains("--answer-max 10 KAS stops the loop") && l.contains("this one takes 20 KAS")), "{out}");
            continue;
        }
        let t = sent(&node, k, &out);
        assert!(out.contains("still says that it was a lie") && t.outputs[1].value == 20 * KAS, "{out}");
        // Waiting, and once it landed: nothing more.
        let k = node.submits();
        let out = go(33_695, "charge,decide");
        assert_eq!(node.submits(), k, "never twice: {out}");
        node.mine(33_700);
        let d = dispute_in(&node, &w.dir);
        assert_eq!((d.side, d.no, d.yes), (NO, 40 * KAS as i64, 25 * KAS as i64));
        let out = go(33_710, "charge,decide");
        assert_eq!(node.submits(), k, "its side leads: {out}");
        let out = go(33_810, "charge,decide");
        assert!(out.contains("refuted (NO led"), "{out}");
        node.mine(33_820);
        // The pool: the liar's receipt forfeited, both of the loop's paid with their share, and the answer counts no more.
        let out = go(33_830, "charge,decide");
        assert!(out.contains("pays the loop's receipt(s) that won (20, 20 KAS)"), "{out}");
        node.mine(33_840);
        let out = go(33_850, "charge,decide");
        assert!(out.contains("free again: it counts against --answer-max no more"), "{out}");
        let k = node.submits();
        let out = go(34_430, "charge,decide");
        assert!(node.submits() > k && w.newest("-struck-record.json").len() > 1, "settled: {out}");
    }
}

/// The lie seen of the folder.
fn lie_file(dir: &str) -> PathBuf {
    std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path()).find(|p| p.file_name().unwrap().to_string_lossy().starts_with("lie-seen-")).expect("a lie seen")
}

/// A charge of member 3's true price (10 KAS at 33,500) filed by a griefer (33,610) and contested by it on NO with 20 KAS
/// (33,620): the node, the member's market lib, its folder and its judge stakes.
struct Griefed {
    w: Liars,
    node: Node,
    lib: String,
    griefer: String,
    stakes: Vec<String>,
    feed: String,
}

fn griefed(tag: &str, feed: &str, stakes: &[&str]) -> Griefed {
    let mut w = liars(tag, 0);
    let m3 = w.b.members[3].clone();
    let griefer = w.b.h.key("griefer");
    let theirs = w.b.stake(&griefer, "20");
    let stakes: Vec<String> = stakes.iter().map(|k| w.b.stake(&m3, k)).collect();
    let funder = w.b.funder.clone();
    let lib = w.b.h.lib(&funder, 1, &["--no-copies"]).genesis;
    let sp = w.b.signed(3, 33_500, "10");
    let (d, _) = w.b.h.build(&griefer, &["charge", "create", "--committee", &w.rolled, "--signed-price", &sp]);
    let charge = w.b.h.obj(&d, "charge", 33_610);
    let (d2, _) = w.b.h.build(&griefer, &["charge", "contest", "--charge", &charge, "--stake", &theirs, "--key", &griefer, "--daa", "33615"]);
    let mut base = standing(&w.b.base);
    coin(&mut base, &m3, 0xf3);
    let node = Node::start(33_600, base);
    node.block(33_610, vec![tx_in(&d)]);
    node.block(33_620, vec![tx_in(&d2)]);
    let feed = log(&w.b.h, "member.jsonl", &[(33_500, feed)]);
    Griefed { w, node, lib, griefer, stakes, feed }
}

impl Griefed {
    /// A round of member 3's loop in its folder `dir`.
    fn round(&self, dir: &str, daa: u64, more: &[&str]) -> String {
        self.node.at(daa);
        let (d, dir) = (daa.to_string(), self.w.b.h.p(dir));
        std::fs::create_dir_all(&dir).unwrap();
        let mut v = vec!["member", "run", "--answer", "--once", "--daa", &d, "--node", &self.node.url, "--lib", &self.lib, "--epoch-table", &self.w.table, "--committee", &self.w.rolled, "--price", "10", "--market", &self.w.b.market, "--key", &self.w.b.members[3], "--dir", &dir, "--submit", "--feed-log", &self.feed];
        for s in &self.stakes {
            v.extend(["--judge-stake", s.as_str()]);
        }
        v.extend(more);
        self.w.b.h.ok(&v)
    }
}

/// Decision 349, a member's. A griefer charges member 3 with the true price it signed and contests that itself. The
/// member's loop finds the charge by its seal under the committee's id, answers on YES with 25 KAS, and no second loop of
/// the same key adds to it, waiting or landed. The griefer raises NO; the loop answers with 40 more, within its cap. The
/// round closes, the loop delivers the verdict, settles the charge (the bond and the coin to the member's key) and pays
/// both its stakes back with the griefer's.
#[test]
fn a_members_loop_answers_the_charge_of_a_true_price() {
    let mut g = griefed("sc2-member", "10", &["25", "40"]);
    let more = g.w.b.stake(&g.griefer.clone(), "20");
    // (The griefer's second stake stands too: landed at 30,000 as the others.)
    let extra = ObjFile::load(&more).unwrap();
    add(&mut g.node.st.lock().unwrap().base, &extra, 30_000);
    let k = g.node.submits();
    let out = g.round("m3", 33_630, &[]);
    assert!(out.contains("CHARGED: a charge says that the 10 KAS your key signed for DAA 33500 was false"), "{out}");
    let t = sent(&g.node, k, &out);
    assert!(out.contains("agrees with what the key signed") && t.outputs[1].value == 25 * KAS, "{out}");
    // The same loop again, and another of the same key in a folder of its own, while the answer waits and once it landed:
    // where the other loop's answer replaces the one that waits, one of the two is in the pool of what waits.
    g.round("m3", 33_632, &[]);
    g.round("other", 33_634, &[]);
    assert_eq!(g.node.waiting().len(), 1, "one answer waits");
    g.node.mine(33_640);
    let dir = g.w.b.h.p("m3");
    let k = g.node.submits();
    let out = g.round("m3", 33_650, &[]) + &g.round("other", 33_652, &[]);
    assert_eq!(g.node.submits(), k, "YES leads: {out}");
    let d = dispute_in(&g.node, &dir);
    assert_eq!((d.side, d.yes, d.no), (YES, 25 * KAS as i64, 20 * KAS as i64), "never two of one key");
    // The griefer raises NO with 20 more: 40 against 25.
    let dispute = standing_file(&g.node, &dir, "-stake.json", |o| matches!(o, OObj::Stake(s) if s.status == STATUS_DISPUTE));
    let griefer = g.griefer.clone();
    let raise = kpf_protocol::oracle_build::deposit(&live(&dispute), NO, &[live(&more)], &[funding(&griefer)], &kpf_cli::keys::party(&griefer, Network::Testnet10).unwrap(), 1, &kpf_protocol::oracle_build::Trust::Untraced).unwrap().0;
    coin_of(&g.node, &griefer);
    let mut ks = kpf_protocol::tx::KeySet::new();
    let secret = kpf_cli::keys::load(std::path::Path::new(&griefer)).unwrap().secret;
    ks.add_keypair(secp256k1::Keypair::from_seckey_slice(&secp256k1::Secp256k1::new(), &secret).unwrap());
    g.node.block(33_660, vec![raise.sign(&ks).unwrap().tx]);
    let k = g.node.submits();
    let out = g.round("m3", 33_670, &["--answer-max", "60"]);
    assert_eq!(g.node.submits(), k, "{out}");
    assert!(alarms(&out).iter().any(|l| l.contains("--answer-max 60 KAS stops the loop: 25 KAS of its judge stake went into answers") && l.contains("takes 40 KAS")), "{out}");
    let k = g.node.submits();
    let out = g.round("m3", 33_680, &[]);
    let t = sent(&g.node, k, &out);
    assert_eq!(t.outputs[1].value, 40 * KAS, "{out}");
    g.node.mine(33_690);
    // The round closes: the verdict, the settle and the pool.
    let out = g.round("m3", 33_800, &[]);
    assert!(out.contains("upheld (YES led)"), "{out}");
    g.node.mine(33_810);
    let mut out = g.round("m3", 33_820, &[]);
    assert!(out.contains("pays the loop's receipt(s) that won"), "{out}");
    g.node.mine(33_830);
    let k = g.node.submits();
    out.push_str(&g.round("m3", 34_420, &[]));
    let m3 = kpf_cli::keys::party(&g.w.b.members[3], Network::Testnet10).unwrap();
    let paid = g.node.submits_from(k).iter().flat_map(|(_, t, _)| t.outputs.clone()).any(|o| o.script_public_key == kpf_protocol::tx::p2pk_spk(&m3) && o.value == 6 * KAS);
    assert!(paid, "the griefer's bond of 5 KAS and its coin of 1 to the member: {out}");
    assert!(out.contains("free again: it counts against --answer-max no more"), "{out}");
}

/// Decision 349: a member's loop whose feed does not agree with what its key signed, or holds no reading of that time,
/// answers nothing; nor does one with no judge stake, or a cap of none: each an alarm that says what is left to do.
#[test]
fn a_members_loop_answers_nothing_its_feed_does_not_agree_with() {
    for (tag, feed, stakes, cap, why) in [("sc2-m-lied", "9", &["25"][..], "500", "does not agree with the 10 KAS the key signed"), ("sc2-m-none", "10", &[][..], "500", "the loop holds 0 KAS of judge stake free for it"), ("sc2-m-cap", "10", &["25"][..], "0", "--answer-max 0 KAS stops the loop")] {
        let g = griefed(tag, feed, stakes);
        let k = g.node.submits();
        let out = g.round("m3", 33_630, &["--answer-max", cap]);
        // (Nor the verdict against its own member, once the round closed.)
        let out = out + &g.round("m3", 33_760, &["--answer-max", cap]);
        assert_eq!(g.node.submits(), k, "{out}");
        assert!(alarms(&out).iter().any(|l| l.contains(why) && l.contains("on your member's key was contested: NO leads with 20 KAS against 0 on YES")), "{why}: {out}");
    }
}

/// SC2-4 in the loops (decision 345). A stranger rolled the committee at the hour and wrote the day table of 36,000. A
/// participant's loop and a member's, each in a folder of its own, read that roll from the chain; once the table's thirty
/// days are over each retires it, its value to the stranger's key, and once it is gone forgets it.
#[test]
fn every_loop_retires_a_day_table_it_knows_whoever_rolled_it() {
    let mut g = griefed("sc2-days", "10", &[]);
    let stranger = g.w.b.h.key("stranger");
    let (d, _) = g.w.b.h.build(&stranger, &["committee", "roll", "--committee", &g.w.rolled, "--daa", "36010"]);
    let t = tx_in(&d);
    let table = g.w.b.h.obj(&d, "day-table", 36_010);
    let table = ObjFile::load(&table).unwrap();
    // (Of the griefer's charge nothing here: the roll spends the committee as it was rolled.)
    let mut base = standing(&g.w.b.base);
    coin(&mut base, &g.w.b.members[3], 0xf3);
    coin(&mut base, &g.w.b.funder, 0xf0);
    g.node = Node::start(36_000, base);
    g.node.block(36_010, vec![t]);
    let due = 36_000 + 25_920_000;
    let (dir, rolled) = (g.w.b.h.p("days"), g.w.rolled.clone());
    std::fs::create_dir_all(&dir).unwrap();
    let mid = g.w.b.mid();
    let cid = g.w.b.cid();
    std::fs::write(format!("{dir}/lie-seen-x.json"), json!({"kind": "lie seen", "committee": cid, "market": mid, "t0": 33_500, "gBps": 50, "until": 40_000, "why": "so that the loop follows the committee"}).to_string()).unwrap();
    let feed = g.w.feed.clone();
    let go = |g: &Griefed, daa: u64| round(&g.w.b.h, &g.node, daa, &dir, &g.w.b.funder, &g.w.b.funder, &["--jobs", "charge,decide", "--committee", &rolled, "--epoch-table", &g.w.table, "--feed-log", &feed]);
    go(&g, 36_020);
    g.round("m3", 36_020, &[]);
    let retires = |g: &Griefed, k: usize| g.node.submits_from(k).into_iter().filter(|(_, t, _)| spends(t, &table.op)).collect::<Vec<_>>();
    let k = g.node.submits();
    go(&g, due - 10);
    assert!(retires(&g, k).is_empty(), "not before its time");
    let pay = kpf_protocol::tx::p2pk_spk(&kpf_cli::keys::party(&stranger, Network::Testnet10).unwrap());
    let out = go(&g, due + 1);
    let v = retires(&g, k);
    assert!(v.len() == 1 && v[0].1.outputs.iter().any(|o| o.script_public_key == pay && o.value == table.amount), "retired, its value to the roller: {out}");
    // The member's loop, that one not landed: left to it; dropped, its own.
    let k = g.node.submits();
    g.round("m3", due + 2, &[]);
    assert!(retires(&g, k).is_empty(), "one waits");
    g.node.st.lock().unwrap().waiting.clear();
    let out = g.round("m3", due + 3, &[]);
    assert_eq!(retires(&g, k).len(), 1, "a member's loop: {out}");
    g.node.mine(due + 10);
    let k = g.node.submits();
    let out = go(&g, due + 20);
    assert!(retires(&g, k).is_empty() && !out.contains("retire: the day table"), "gone: {out}");
}

/// The file of `dir` ending with `name` whose object `is` and stands at the node.
fn standing_file(node: &Node, dir: &str, name: &str, is: impl Fn(&OObj) -> bool) -> String {
    let outs = node.st.lock().unwrap().outputs();
    let there: BTreeSet<String> = outs.into_values().flatten().map(|e| format!("{}:{}", e["outpoint"]["transactionId"].as_str().unwrap(), e["outpoint"]["index"])).collect();
    std::fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|e| e.path().display().to_string())
        .filter(|p| p.ends_with(name))
        .find(|p| {
            let f = ObjFile::load(p).unwrap();
            there.contains(&format!("{}:{}", f.op.transaction_id, f.op.index)) && is(&OObj::decode(&f.redeem).unwrap())
        })
        .unwrap_or_else(|| panic!("no {name} that stands"))
}

/// The judge's object of a file, live.
fn live(f: &str) -> kpf_protocol::oracle_build::OLive<kpf_protocol::judge::Js> {
    let o = ObjFile::load(f).unwrap();
    kpf_protocol::oracle_build::OLive { s: stake_of(f), value: o.amount, id: (o.covenant_id != Hash::default()).then_some(o.covenant_id), op: o.op, daa: o.daa.unwrap_or(30_000) }
}

/// The coin of 1,000 KAS of `key` that `coin_of` puts at the node.
fn funding(key: &str) -> kpf_protocol::tx::KeyUtxo {
    kpf_protocol::tx::KeyUtxo { outpoint: TransactionOutpoint { transaction_id: TransactionId::from_bytes([0xe7; 32]), index: 0 }, amount: 1_000 * KAS, daa: 30_000, key: kpf_cli::keys::party(key, Network::Testnet10).unwrap() }
}

fn coin_of(node: &Node, key: &str) {
    coin(&mut node.st.lock().unwrap().base, key, 0xe7);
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
        self.objs(dir, kind, daa).first().unwrap_or_else(|| panic!("no {kind} in {dir}")).clone()
    }
}

const FEED: &str = "kpf feed definition v1\nquantity: example underlying\nunit: KAS per whole unit\nsources: median of three named public sources\ntime: the price at the DAA score t0, mapped to the accepting block's timestamp\nsessions: always open\n";
