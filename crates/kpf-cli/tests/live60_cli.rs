//! Live run 60's findings in the loop and at the command line (docs/LIVE-60.md, "What the run found";
//! docs/DESIGN-STAKE-CAP.md, "As built, after live run 60", decisions 262 to 265). The loop runs as the command, one
//! round a run, on a node served on this machine (`live59_cli.rs`'s), or over its folder alone with no node, where every
//! transaction it builds is verified in the script engine before its files are written.
//!
//! - `the_other_sides_landing_is_a_plain_line` (finding 8, decision 262): B's close of A's position accepted by the
//!   virtual block alone, no chain block of its landing given yet: A's loop says its spender is not read yet in a plain
//!   line; the next round, the chain block given, reads it and disputes it. Before: an alarm.
//! - `a_new_committees_first_roll_is_said` (finding 9, decision 263): `committee create` and `committee show` say from
//!   which DAA the first roll is possible, and how to have it at once (`--from` an epoch earlier); so made, it rolls at
//!   once. (Finding 10, decision 264, is `bwatch.rs`'s `decision_264_an_answer_right_is_alarmed_once`.)
//! - `an_option_statement_is_frozen_voided_and_thawed` (decision 265; decision 231's options, both forms): B's lie on
//!   an option position of 183 bytes and on one of 249 (the holder behind its reserve), standing again: A's loop freezes
//!   it, voids it beside a record of the option leg's committee and market, and thaws it thirty days after; `statement
//!   freeze` by hand of an option file; `registry read-tx` reads the freeze and the void.
//! - `a_token_statement_is_frozen_voided_and_thawed` (decision 265; decision 231's tokens, both forms): B's liquidation
//!   of A stating A's token below its log, standing again: A's loop freezes it, voids it beside a record of the token
//!   leg's committee and market (183) or the futures leg's (249), and thaws it.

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
use kpf_protocol::hold::{Struck, W_MAX};
use kpf_protocol::kob::TokenState;
use kpf_protocol::network::{p2sh_address, spk_address, Network};
use kpf_protocol::option_stmt::OptionObj;
use kpf_protocol::token::TokenObj;
use serde_json::{json, Value};

const KAS: u64 = 100_000_000;
const ANSWER_PAY: i64 = 10_000_000;
const TOKEN_ID: [u8; 32] = [0x7c; 32];

// ------------------------------------------------------------------------------------------- the node (live59_cli.rs's)

struct Mini {
    daa: u64,
    chain: Vec<(String, u64, Vec<Transaction>)>,
    /// What the virtual block accepted, at its landing, that no chain block of that score gives yet.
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

    fn block(&mut self, daa: u64, txs: Vec<Transaction>) {
        self.made += 1;
        self.chain.push((format!("k{}", self.made), daa, txs));
    }

    /// What waits is accepted by the virtual block at `daa`, and no chain block of that score gives it yet.
    fn virt(&mut self, daa: u64) {
        self.daa = daa;
        let w = std::mem::take(&mut self.waiting);
        self.virt.push((daa, w));
    }

    /// What the virtual block accepted given at last by chain blocks of its landings.
    fn virt_given(&mut self) {
        for (daa, txs) in std::mem::take(&mut self.virt) {
            self.block(daa, txs);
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
    fn virt(&self, daa: u64) {
        self.st.lock().unwrap().virt(daa);
    }
    fn virt_given(&self) {
        self.st.lock().unwrap().virt_given();
    }
    fn send(&self, t: Transaction) {
        self.st.lock().unwrap().submit(t, false).expect("taken");
    }
}

/// The outputs that stand after `txs`, by address: those of an object (under a covenant, or of a script that is no
/// key's), not the plain coins of the dry runs' funders.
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

/// A coin of 1,000 KAS of the key `key` added to what stands, landed at 30,000.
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
fn tx_file(dir: &str) -> String {
    std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).find(|p| p.to_string_lossy().ends_with("-tx.json")).expect("a transaction's file").display().to_string()
}

fn tx_in(dir: &str) -> Transaction {
    kpf_protocol::tx::tx_from_rpc_json(&read(&tx_file(dir))["transaction"]).unwrap()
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

/// One round of the loop of `keys` over `dir` on the node, sending.
fn round(h: &H, node: &Node, daa: u64, dir: &str, keys: &str, funder: &str, more: &[&str]) -> String {
    node.at(daa);
    let mut v: Vec<&str> = vec!["executor", "run", "--dir", dir, "--keys", keys, "--node", &node.url, "--funder", funder, "--out-dir", dir, "--submit", "--rounds", "1"];
    v.extend(more);
    h.ok(&v)
}

/// One round of the loop of `key` over `dir` at `daa` with no node, its funder's coin landed at 30,000. Every
/// transaction it built ran in the script engine: none is refused there.
fn looped(h: &mut H, lib: &Lib, funder: &str, key: &str, dir: &str, daa: i64, more: &[&str]) -> String {
    let coins = h.funding_at(1_000, 30_000);
    let d = daa.to_string();
    let mut args: Vec<&str> = vec!["executor", "run", "--dir", dir, "--keys", key, "--scripts", &lib.dir, "--daa", &d, "--rounds", "1", "--funder", funder, "--funding", &coins, "--out-dir", dir];
    args.extend_from_slice(more);
    let (ok, out, err) = h.run(&args);
    assert!(ok, "{err}\n{out}");
    assert!(!out.contains("FAILED:") && !out.contains("verification failed"), "a transaction of the loop was refused by the engine:\n{out}");
    out
}

/// The sizes of the send `title` in a round's output, printed as `what` (the sizes docs/DESIGN-STAKE-CAP.md gives).
fn size_of(what: &str, out: &str, title: &str) {
    let mut lines = out.lines();
    while let Some(l) = lines.next() {
        if l == format!("== {title}") {
            if let Some(n) = lines.next() {
                println!("{what}: {}", n.split_once("  fee ").map(|x| x.1).unwrap_or(n));
            }
        }
    }
}

/// The ALARM lines of a round's output.
fn alarms(out: &str) -> Vec<&str> {
    out.lines().filter(|l| l.starts_with("ALARM:")).collect()
}

/// The file of the object of `kind` the loop (or a command) wrote at output 0 in its dry run of `dir`.
fn made(dir: &str, kind: &str) -> Option<String> {
    let want = format!("-out0-{}.json", kind.replace(' ', "-"));
    std::fs::read_dir(format!("{dir}/dry-run")).ok()?.map(|e| e.unwrap().path().display().to_string()).find(|p| p.ends_with(&want))
}

/// The file `path` with its landing `daa`.
fn landed(path: &str, daa: u64) {
    let mut v = read(path);
    v["daa"] = json!(daa);
    std::fs::write(path, serde_json::to_string_pretty(&v).unwrap()).unwrap();
}

/// A record of an emptied member of the committee `committee`, of the market `market` and a window holding 31,000, as
/// `charge settle` writes its file, landed at 30,900.
fn record(h: &H, name: &str, committee: [u8; 32], market: [u8; 32]) -> String {
    let r = Struck { committee, market, first: 30_000, end: 40_000 };
    let f = ObjFile { op: TransactionOutpoint { transaction_id: TransactionId::from_bytes([0x5e; 32]), index: 2 }, amount: KAS, daa: Some(30_900), covenant_id: Hash::from_bytes(committee), redeem: r.script() };
    let p = h.p(name);
    std::fs::write(&p, serde_json::to_string_pretty(&f.to_json(Network::Testnet10)).unwrap()).unwrap();
    p
}

// ------------------------------------------------------------------------------------------- the tests

/// Decision 262, finding 8 of docs/LIVE-60.md (17 alarms on 14 objects, each the other side's close or answer landed in
/// the round, read the next round). A and B of 10 units at 10 KAS; A's loop (job watch) has read the chain at 31,000.
/// B's close at 11 where the feed says 10 is accepted by the virtual block at 31,015, no chain block of its landing given
/// yet: the round at 31,020 says the position's spender is not read yet in a plain line, no alarm. The chain block
/// given, the round at 31,025 reads the close and disputes it. Before: an alarm at 31,020.
#[test]
fn the_other_sides_landing_is_a_plain_line() {
    let mut h = H::new("live60-ahead");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let genesis = h.p("committee.json");
    h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &genesis]);
    let feed = h.p("feed.txt");
    std::fs::write(&feed, FEED).unwrap();
    let market = h.p("market.json");
    h.ok(&["market", "create", "--committee", &genesis, "--feed", &feed, "--out", &market]);
    let lib = h.lib(&funder, 4, &["--no-copies"]);
    let x = p183(&mut h, &lib, &market, &a, &b, &funder, 0);
    let state = h.obj(&lib.dir, "script-KpfBiState", 30_050);
    let (d, _) = h.build_at(&b, 31_000, &["position", "close", "--position", &x, "--side", "b", "--t0", "31000", "--price", "11", "--force", "--script", &state]);
    let close = tx_in(&d);
    let dir = folder(&h, "wa", &[&x]);
    let fm = format!("{market}={}", log(&h, "m.jsonl", &[(31_000, "10")]));
    let mut base = standing(&[(tx_at(&lib.genesis), 30_050), (tx_at(&lib.registry), 30_050)]);
    add(&mut base, &ObjFile::load(&x).unwrap(), 30_600);
    coin(&mut base, &funder, 0xf0);
    let node = Node::start(31_000, base);
    let more = ["--jobs", "watch", "--feed-log", fm.as_str()];
    round(&h, &node, 31_000, &dir, &a, &funder, &more);
    node.send(close);
    node.virt(31_015);
    let out = round(&h, &node, 31_020, &dir, &a, &funder, &more);
    assert!(!alarms(&out).iter().any(|l| l.contains("spender is not read yet")), "THE CORRECTION: no alarm of the other side's landing: {out}");
    assert!(out.contains("spender is not read yet") && out.contains("(unread since DAA 31020, 1 reading(s)"), "said in a plain line: {out}");
    node.virt_given();
    let out = round(&h, &node, 31_025, &dir, &a, &funder, &more);
    assert!(out.contains("read: ") && out.contains("== statement dispute"), "read and disputed the next round: {out}");
    assert!(!alarms(&out).iter().any(|l| l.contains("spender is not read yet")), "{out}");
}

/// Decision 263, finding 9 of docs/LIVE-60.md (the first roll waited for the end of the epoch that held the creation,
/// an hour of the run). `committee create` at 31,000 (epochs of 3,000) says the first roll is possible from DAA 33,000 and
/// that `--from 27000` makes it possible at once; `committee show` of it says the same. So made, the committee says its
/// first roll is possible now and rolls at 31,000, three members of 10 KAS joined.
#[test]
fn a_new_committees_first_roll_is_said() {
    let mut h = H::new("live60-first-roll");
    let funder = h.key("funder");
    let genesis = h.p("committee.json");
    let (d, out) = h.build(&funder, &["committee", "create", "--daa", "31000", "--min-member-stake", "10", "--min-total", "30", "--out", &genesis]);
    assert!(out.contains("first epoch from DAA 30000; the first roll, and with it the first epoch table, is possible from DAA 33000, in 2000 DAA") && out.contains("`--from 27000`"), "THE CORRECTION: said when: {out}");
    let c = h.obj(&d, "committee", 31_000);
    let out = h.ok(&["committee", "show", "--committee", &c, "--daa", "31000"]);
    assert!(out.contains("never rolled: the first roll") && out.contains("possible from DAA 33000") && out.contains("the next roll is possible from DAA 33000"), "THE CORRECTION: {out}");
    // An epoch earlier: the first roll at once.
    let early = h.p("committee-early.json");
    let (d, out) = h.build(&funder, &["committee", "create", "--daa", "31000", "--from", "27000", "--min-member-stake", "10", "--min-total", "30", "--out", &early]);
    assert!(out.contains("first epoch from DAA 27000; the first roll, and with it the first epoch table, is possible now") && !out.contains("`--from"), "{out}");
    let mut c = h.obj(&d, "committee", 31_000);
    for i in 0..3 {
        let m = h.key(&format!("member{i}"));
        let (d, _) = h.build(&funder, &["member", "join", "--committee", &c, "--genesis", &early, "--member", &i.to_string(), "--amount", "10", "--owner", &m]);
        c = h.obj(&d, "committee", 31_000 + i as u64);
    }
    let out = h.ok(&["committee", "show", "--committee", &c, "--daa", "31000"]);
    assert!(out.contains("never rolled: the first roll, and with it the first epoch table, is possible now") && out.contains("the epoch has ended: `committee roll` moves it by 1 to DAA 30000"), "{out}");
    let (d, out) = h.build(&funder, &["committee", "roll", "--committee", &c, "--daa", "31000"]);
    assert!(out.contains("== committee roll") || out.contains("committee roll"), "{out}");
    let table = h.obj(&d, "epoch table", 31_000);
    assert!(!table.is_empty(), "the first epoch table at once");
}

/// The world of `options_loop_cli.rs`: a committee that writes day tables, a market of it, a library of 91, a call of 10
/// units at K 10 and a premium of 0.5 a unit; A the holder, B the writer. `behind`: A behind its own reserve (O3a), the
/// position of 249 bytes.
struct Opt {
    h: H,
    funder: String,
    a: String,
    b: String,
    c: String,
    lib: Lib,
    market: String,
    pos: String,
}

fn option_world(tag: &str, behind: bool) -> Opt {
    let mut h = H::new(tag);
    let (funder, a, b, c) = (h.key("funder"), h.key("a"), h.key("b"), h.key("c"));
    let genesis = h.p("committee.json");
    h.build(&funder, &["committee", "create", "--days", "--daa", "30000", "--out", &genesis]);
    let feed = h.p("feed.txt");
    std::fs::write(&feed, FEED).unwrap();
    let market = h.p("market.json");
    h.ok(&["market", "create", "--committee", &genesis, "--feed", &feed, "--out", &market]);
    let lib = h.lib(&funder, 4, &["--no-copies"]);
    let sf = h.p("series.json");
    h.ok(&["series", "create", "--market", &market, "--kind", "call", "--strike", "10", "--next-day", "40000", "--out", &sf]);
    let day = read(&sf)["day"].as_i64().unwrap();
    let last = (day - 2_500).to_string();
    let s = |h: &H, n: &str| h.obj(&lib.dir, &format!("script-{n}"), 30_050);
    let place = s(&h, "KpfOrderPlace");
    let pos = if behind {
        let (d0, _) = h.build(&a, &["reserve", "open", "--form", "bilateral", "--market", &market, "--held", "50", "--lib", &lib.genesis, "--anchor", &lib.anchors[2], "--registry", &lib.registry, "--script", &s(&h, "KpfResOpenBilateral")]);
        let ra = h.obj(&d0, "either-reserve", 30_100);
        let (d1, _) = h.build(&a, &["order", "place", "--lib-unchecked", "--series", &sf, "--reserve", &ra, "--market", &market, "--direction", "long", "--units", "10", "--price", "0.5", "--margin", "6", "--expiry", &last, "--anchor", &lib.anchors[3], "--registry", &lib.registry, "--script", &place]);
        let long = h.obj(&d1, "series-order-behind", 30_100);
        let place2 = h.obj(&d1, "script-KpfOrderPlace", 30_100);
        let (d2, _) = h.build(&b, &["order", "place", "--lib-unchecked", "--series", &sf, "--market", &market, "--direction", "short", "--units", "10", "--price", "0.5", "--margin", "10", "--expiry", &last, "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &place2]);
        let short = h.obj(&d2, "series order", 30_200);
        let (d3, _) = h.build(&funder, &["order", "match", "--series", &sf, "--long", &long, "--short", &short, "--script", &s(&h, "KpfOrderMatchBehindOption")]);
        h.obj(&d3, "option position", 30_600)
    } else {
        let (d, _) = h.build(&a, &["order", "place", "--lib-unchecked", "--series", &sf, "--market", &market, "--direction", "long", "--units", "10", "--price", "0.5", "--margin", "5.2", "--expiry", &last, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &place]);
        let long = h.obj(&d, "series order", 30_100);
        let place = h.obj(&d, "script-KpfOrderPlace", 30_100);
        let (d, _) = h.build(&b, &["order", "place", "--lib-unchecked", "--series", &sf, "--market", &market, "--direction", "short", "--units", "10", "--price", "0.5", "--margin", "10", "--expiry", &last, "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &place]);
        let short = h.obj(&d, "series order", 30_200);
        let (d, _) = h.build(&funder, &["order", "match", "--series", &sf, "--long", &long, "--short", &short, "--script", &s(&h, "KpfOrderMatchOption")]);
        h.obj(&d, "option position", 30_600)
    };
    Opt { h, funder, a, b, c, lib, market, pos }
}

fn option_of(f: &str) -> OptionObj {
    OptionObj::decode(&from_hex(read(f)["option"].as_str().unwrap()).unwrap()).unwrap()
}

/// The file `like` with the option object `o` in place of its own, holding `value`, landed at `daa`.
fn write_option(like: &str, o: &OptionObj, value: i64, daa: u64, path: &str) -> String {
    let mut v = read(like);
    let lib: [u8; 32] = from_hex(v["library"].as_str().unwrap()).unwrap().try_into().unwrap();
    v["option"] = json!(to_hex(&o.encode()));
    v["kind"] = json!(o.kind());
    v["redeem"] = json!(to_hex(&kpf_protocol::thin_artifacts::kit().object(&lib, &o.hash())));
    v["state"] = json!(format!("{o:?}"));
    v["amount"] = json!(value);
    v["daa"] = json!(daa);
    std::fs::write(path, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    path.to_string()
}

/// B's withdrawal of 1 KAS stated at 8 where the feed reads 9 (a lower price favours the writer of a call), its dispute
/// answered RIGHT: the statement that stands again (holding both bonds less the answerer's 0.1 KAS), landed at 31,100.
fn option_lie(w: &mut Opt, behind: bool) -> String {
    let st_script = w.h.obj(&w.lib.dir, if behind { "script-KpfBiStateOptionBehind" } else { "script-KpfBiStateOption" }, 30_050);
    let (d, _) = w.h.build(&w.funder.clone(), &["position", "withdraw", "--position", &w.pos.clone(), "--side", "b", "--amount", "1", "--price", "8", "--t0", "31000", "--key", &w.b.clone(), "--script", &st_script]);
    let low = w.h.obj(&d, "option statement", 31_010);
    let OptionObj::Statement { on, st, said } = option_of(&low) else { panic!("a statement") };
    write_option(&low, &OptionObj::Statement { on, st: st.marked(2), said }, st.held + 2 * st.bond - ANSWER_PAY, 31_100, &w.h.p("again-option.json"))
}

/// The hold's three jobs on an option statement that stands again, A's loop over folders alone: frozen at 31,150 (its
/// committee and market marked); voided beside a record of the option leg's committee and market at 36,000 (the option
/// position again); thawed `W_MAX` after its freeze (the statement again). The frozen statement is returned.
fn option_hold(w: &mut Opt, again: &str, tag: &str) -> String {
    let fm = format!("{}={}", w.market, log(&w.h, &format!("m-{tag}.jsonl"), &[(31_000, "9"), (31_100, "9")]));
    let (a, f) = (w.a.clone(), w.funder.clone());
    let lib = Lib { dir: w.lib.dir.clone(), genesis: w.lib.genesis.clone(), registry: w.lib.registry.clone(), anchors: w.lib.anchors.clone() };
    let dir = folder(&w.h, &format!("wa-{tag}"), &[again]);
    let out = looped(&mut w.h, &lib, &f, &a, &dir, 31_150, &["--jobs", "freeze", "--feed-log", &fm]);
    assert!(out.contains("LIE SEEN") && out.contains("freeze: ") && out.contains("of an option position") && out.contains("== statement freeze"), "THE CORRECTION: frozen by the loop: {out}");
    size_of(&format!("the freeze of an option ({tag})"), &out, "statement freeze");
    assert!(std::fs::read_dir(&dir).unwrap().any(|e| e.unwrap().file_name().to_string_lossy().starts_with("lie-seen-")), "the lie marked");
    let frozen = made(&dir, "frozen option statement").expect("the frozen statement's file");
    landed(&frozen, 31_160);
    let OptionObj::Frozen { of, f: fv, .. } = option_of(&frozen) else { panic!("a frozen option statement") };
    let OptionObj::Statement { on, st, .. } = *of else { panic!("of a statement") };
    assert!(st.stands_again() && fv == st.bond, "F of its bond");
    // The void beside a record of the option leg's committee and market.
    let leg = on.legs[0];
    let rec = record(&w.h, &format!("rec-{tag}-struck-record.json"), leg.committee, leg.market);
    let dir = folder(&w.h, &format!("wv-{tag}"), &[&frozen, &rec]);
    let out = looped(&mut w.h, &lib, &f, &a, &dir, 36_000, &["--jobs", "void"]);
    assert!(out.contains("void: ") && out.contains("== statement void-struck"), "THE CORRECTION: voided by the loop: {out}");
    size_of(&format!("the void of an option ({tag})"), &out, "statement void-struck");
    let OptionObj::Position(p) = option_of(&made(&dir, "option position").expect("the option position again")) else { panic!("a position") };
    assert_eq!(p.hash(), on.hash(), "the option position as the statement binds it");
    // The thaw, thirty days after the freeze.
    let dir = folder(&w.h, &format!("wt-{tag}"), &[&frozen]);
    let out = looped(&mut w.h, &lib, &f, &a, &dir, 31_160 + W_MAX, &["--jobs", "thaw"]);
    assert!(out.contains("thaw: ") && out.contains("== statement thaw"), "THE CORRECTION: thawed by the loop: {out}");
    size_of(&format!("the thaw of an option ({tag})"), &out, "statement thaw");
    let OptionObj::Statement { st: back, .. } = option_of(&made(&dir, "option statement").expect("the statement again")) else { panic!("a statement") };
    assert_eq!(back, st.thawed(), "frozen no more (decision 356)");
    frozen
}

/// Decision 265 (decision 231: "options and tokens are not frozen by the tool yet"), the 183 form: the loop's freeze,
/// void and thaw of an option statement; `statement freeze` by hand of an option file; `registry read-tx` reads the
/// freeze (the frozen statement written, the statement to `spent/`) and the void (the position written). Before: the
/// loop froze nothing of an option, and `statement freeze` refused the file ("not the file of a bilateral object").
#[test]
fn an_option_statement_is_frozen_voided_and_thawed() {
    let mut w = option_world("live60-opt", false);
    let again = option_lie(&mut w, false);
    let frozen = option_hold(&mut w, &again, "183");
    // By hand: `statement freeze` of the option file.
    let hold = w.h.obj(&w.lib.dir, "script-KpfStmtHold", 30_050);
    let c = w.c.clone();
    let (d, out) = w.h.build_at(&c, 31_120, &["statement", "freeze", "--lib-unchecked", "--registry-unchecked", "--statement", &again, "--script", &hold]);
    assert!(out.contains("frozen: a withdrawal") && out.contains("== statement freeze"), "THE CORRECTION: an option file frozen by hand: {out}");
    // `registry read-tx`: the freeze read into a folder that holds the statement.
    let dir = folder(&w.h, "wr", &[&again]);
    let out = w.h.ok(&["registry", "read-tx", "--dir", &dir, "--tx", &tx_file(&d), "--daa", "31130"]);
    assert!(out.contains("(KpfStmtHold, landed at DAA 31130): 1 object(s) made"), "the freeze read: {out}");
    assert!(std::fs::read_dir(&dir).unwrap().any(|e| e.unwrap().file_name().to_string_lossy().ends_with("-frozen-option-statement.json")), "the frozen statement written: {out}");
    // The void, by hand beside a record, read the same.
    let OptionObj::Frozen { of, .. } = option_of(&frozen) else { panic!("frozen") };
    let leg = of.position().legs[0];
    let rec = record(&w.h, "rec-hand-struck-record.json", leg.committee, leg.market);
    let (d, out) = w.h.build_at(&c, 36_000, &["statement", "void-struck", "--statement", &frozen, "--record", &rec, "--script", &hold]);
    assert!(out.contains("voided by the record") && out.contains("== statement void-struck"), "{out}");
    let dir = folder(&w.h, "wr2", &[&frozen]);
    let out = w.h.ok(&["registry", "read-tx", "--dir", &dir, "--tx", &tx_file(&d), "--daa", "36010"]);
    assert!(out.contains("(KpfStmtHold, landed at DAA 36010): 1 object(s) made") && std::fs::read_dir(&dir).unwrap().any(|e| e.unwrap().file_name().to_string_lossy().ends_with("-option-position.json")), "the void read: {out}");
    // The 249 form: A the holder behind its own reserve, B's lie as its writer in the position.
    let mut w = option_world("live60-opt249", true);
    let again = option_lie(&mut w, true);
    let OptionObj::Statement { on, .. } = option_of(&again) else { panic!("a statement") };
    assert!(on.behind() && on.shown().len() == 282, "of 249 bytes");
    option_hold(&mut w, &again, "249");
}

/// The token world of `token_loop_cli.rs` (183 bytes: A long 10 at 10 against B, margins 20 each) or of
/// `token249_cli.rs` (249: B behind its reserve of 300 KAS, A in the position with 20): 100 of A's tokens in A's margin
/// at a cap of 0.5 KAS and a haircut of 30 %. The token position's file and the token's market.
struct Tok {
    h: H,
    funder: String,
    a: String,
    b: String,
    lib: Lib,
    market: String,
    tp: String,
    tm: String,
}

fn token_world(tag: &str, behind: bool) -> Tok {
    let mut h = H::new(tag);
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 4, &[]);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let pos = if behind {
        let (d, _) = h.build(&b, &["reserve", "open", "--form", "bilateral", "--market", &market, "--held", "300", "--lib", &lib.genesis, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &s(&h, "KpfResOpenBilateral")]);
        let rb = h.obj(&d, "either-reserve", 30_100);
        let (d, _) = h.build(&b, &["order", "place", "--lib-unchecked", "--reserve", &rb, "--direction", "short", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlace")]);
        let short = h.obj(&d, "either-order", 30_200);
        let (d, _) = h.build(&a, &["order", "place", "--takes-behind", "--margin", "20", "--direction", "long", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[2], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &s(&h, "KpfOrderPlace")]);
        let long = h.obj(&d, "either-order", 30_200);
        let takes = h.objs(&lib.dir, "script-KpfResTakeLeg", 30_050);
        let (d, _) = h.build(&funder, &["order", "match", "--long", &long, "--short", &short, "--reserve", &rb, "--take", &takes[0], "--script", &s(&h, "KpfOrderMatchBehind")]);
        h.obj(&d, "either-position", 30_300)
    } else {
        let place = s(&h, "KpfOrderPlace");
        let (d, _) = h.build(&a, &["order", "place", "--lib-unchecked", "--direction", "long", "--market", &market, "--units", "10", "--price", "10", "--margin", "20", "--dispute-period", "600", "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &place]);
        let long = h.obj(&d, "bilateral-order", 30_100);
        let place = h.obj(&d, "script-KpfOrderPlace", 30_100);
        let (d, _) = h.build(&b, &["order", "place", "--lib-unchecked", "--direction", "short", "--market", &market, "--units", "10", "--price", "10", "--margin", "20", "--dispute-period", "600", "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &place]);
        let short = h.obj(&d, "bilateral-order", 30_200);
        let (d, _) = h.build(&funder, &["order", "match", "--long", &long, "--short", &short, "--script", &s(&h, "KpfOrderMatch"), "--daa", "30500"]);
        h.obj(&d, "bilateral-position", 30_600)
    };
    let tokens = tokens_file(&mut h, &a, 150);
    let dep = s(&h, if behind { "KpfBiDepositTokenBehind" } else { "KpfBiDepositToken" });
    let (d, _) = h.build(&funder, &["position", "deposit-token", "--position", &pos, "--tokens", &tokens, "--amount", "100", "--cap", "0.5", "--haircut", "3000", "--depth", "1000", "--key", &a, "--key", &b, "--script", &dep]);
    let tp = h.obj(&d, "token-position", 30_700);
    let TokenObj::Position(t) = token_of(&tp) else { panic!("a token position") };
    assert_eq!(t.on_249(), behind);
    let tm = to_hex(&t.tl.market);
    Tok { h, funder, a, b, lib, market, tp, tm }
}

fn tokens_file(h: &mut H, key_file: &str, amount: i64) -> String {
    let k = kpf_cli::keys::load(std::path::Path::new(key_file)).unwrap();
    h.n += 1;
    let s = TokenState::p2pk(amount, k.public, Hash::from_bytes([0; 32]));
    let mut b = [0u8; 32];
    b[..8].copy_from_slice(&(0x70c0_0000u64 + h.n as u64).to_le_bytes());
    let f = ObjFile { op: TransactionOutpoint { transaction_id: TransactionId::from_bytes(b), index: 0 }, amount: KAS, daa: Some(30_000), covenant_id: Hash::from_bytes(TOKEN_ID), redeem: s.redeem() };
    let p = h.p(&format!("tokens-{}.json", h.n));
    std::fs::write(&p, serde_json::to_string_pretty(&f.to_json(Network::Testnet10)).unwrap()).unwrap();
    p
}

fn token_of(f: &str) -> TokenObj {
    TokenObj::decode(&from_hex(read(f)["token"].as_str().unwrap()).unwrap()).unwrap()
}

/// The file `like` with the token object `o` in place of its own, holding `value`, landed at `daa`.
fn write_token(like: &str, o: &TokenObj, value: i64, daa: u64, path: &str) -> String {
    let mut v = read(like);
    let lib: [u8; 32] = from_hex(v["library"].as_str().unwrap()).unwrap().try_into().unwrap();
    v["token"] = json!(to_hex(&o.encode()));
    v["kind"] = json!(o.kind());
    v["redeem"] = json!(to_hex(&kpf_protocol::thin_artifacts::kit().object(&lib, &o.hash())));
    v["state"] = json!(format!("{o:?}"));
    v["amount"] = json!(value);
    v["daa"] = json!(daa);
    std::fs::write(path, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    path.to_string()
}

/// B liquidates A at 6 stating A's token at 0.1 KAS where its log reads 0.5, its dispute answered RIGHT: the end that
/// stands again, landed at 31,100. Then the hold's three jobs, A's loop over folders alone: frozen at 31,150; voided
/// beside a record of the leg of `on_token` (the token leg's committee and market, else the futures leg's) at 36,000, the
/// token position again; thawed `W_MAX` after the freeze.
fn token_hold(w: &mut Tok, behind: bool, on_token: bool, tag: &str) {
    let st_script = w.h.obj(&w.lib.dir, if behind { "script-KpfBiStateTokenBehind" } else { "script-KpfBiStateToken" }, 30_050);
    let (f, a, b) = (w.funder.clone(), w.a.clone(), w.b.clone());
    let (d, _) = w.h.build(&f, &["position", "liquidate", "--position", &w.tp.clone(), "--side", "a", "--price", "6", "--token-price", "0.1", "--t0", "31000", "--key", &b, "--script", &st_script]);
    let lie = w.h.obj(&d, "token-statement", 31_050);
    let TokenObj::Statement { on, st, said, u } = token_of(&lie) else { panic!("a statement") };
    let again = write_token(&lie, &TokenObj::Statement { on: on.clone(), st: st.marked(2), said, u }, st.held + 2 * st.bond - ANSWER_PAY, 31_100, &w.h.p(&format!("again-token-{tag}.json")));
    let fm = format!("{}={}", w.market, log(&w.h, &format!("m-{tag}.jsonl"), &[(31_000, "6"), (31_100, "6")]));
    let ft = format!("{}={}", w.tm, log(&w.h, &format!("t-{tag}.jsonl"), &[(31_000, "0.5"), (31_100, "0.5")]));
    let lib = Lib { dir: w.lib.dir.clone(), genesis: w.lib.genesis.clone(), registry: w.lib.registry.clone(), anchors: w.lib.anchors.clone() };
    let dir = folder(&w.h, &format!("wa-{tag}"), &[&again]);
    let out = looped(&mut w.h, &lib, &f, &a, &dir, 31_150, &["--jobs", "freeze", "--feed-log", &fm, "--feed-log", &ft]);
    assert!(out.contains("LIE SEEN") && out.contains("freeze: ") && out.contains("of a token position") && out.contains("== statement freeze"), "THE CORRECTION: frozen by the loop: {out}");
    size_of(&format!("the freeze of a token ({tag})"), &out, "statement freeze");
    let frozen = made(&dir, "frozen token statement").expect("the frozen statement's file");
    landed(&frozen, 31_160);
    assert!(matches!(token_of(&frozen), TokenObj::Frozen { .. }));
    let (committee, market) = if on_token { (on.tl.committee, on.tl.market) } else { (on.x.legs[0].committee, on.x.legs[0].market) };
    let rec = record(&w.h, &format!("rec-{tag}-struck-record.json"), committee, market);
    let dir = folder(&w.h, &format!("wv-{tag}"), &[&frozen, &rec]);
    let out = looped(&mut w.h, &lib, &f, &a, &dir, 36_000, &["--jobs", "void"]);
    assert!(out.contains("void: ") && out.contains("== statement void-struck"), "THE CORRECTION: voided by the loop: {out}");
    size_of(&format!("the void of a token ({tag})"), &out, "statement void-struck");
    let TokenObj::Position(p) = token_of(&made(&dir, "token position").expect("the token position again")) else { panic!("a position") };
    assert_eq!(p.hash(), on.hash(), "the token position as the end binds it, its token leg kept");
    let dir = folder(&w.h, &format!("wt-{tag}"), &[&frozen]);
    let out = looped(&mut w.h, &lib, &f, &a, &dir, 31_160 + W_MAX, &["--jobs", "thaw"]);
    assert!(out.contains("thaw: ") && out.contains("== statement thaw"), "THE CORRECTION: thawed by the loop: {out}");
    size_of(&format!("the thaw of a token ({tag})"), &out, "statement thaw");
    assert!(made(&dir, "token statement").is_some(), "the end again");
}

/// Decision 265 (decision 231's tokens), both forms: on 183 bytes the record of the token leg's committee and market (the
/// void shows the token leg, the last row); on 249, of the futures leg's. Before: the loop froze nothing of a token.
#[test]
fn a_token_statement_is_frozen_voided_and_thawed() {
    let mut w = token_world("live60-tok", false);
    token_hold(&mut w, false, true, "183");
    let mut w = token_world("live60-tok249", true);
    token_hold(&mut w, true, false, "249");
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

/// The file `like` with the object `o` in place of its own (its script, its state).
fn write_obj(like: &Value, o: &BilateralObj, path: &str) {
    let mut v = like.clone();
    let lib: [u8; 32] = from_hex(v["library"].as_str().unwrap()).unwrap().try_into().unwrap();
    v["bilateral"] = json!(to_hex(&o.encode()));
    v["redeem"] = json!(to_hex(&kpf_protocol::thin_artifacts::kit().object(&lib, &o.hash())));
    v["state"] = json!(format!("{o:?}"));
    std::fs::write(path, serde_json::to_string_pretty(&v).unwrap()).unwrap();
}

// ------------------------------------------------------------------------------------------- the harness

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
    fn market(&mut self, out: &str, feed_name: &str, def: &str) -> String {
        let funder = self.p("funder.key.json");
        let committee = self.p("committee.json");
        if !std::path::Path::new(&committee).exists() {
            self.build(&funder, &["committee", "create", "--daa", "30000", "--out", &committee]);
        }
        let feed = self.p(feed_name);
        std::fs::write(&feed, def).unwrap();
        let market = self.p(out);
        self.ok(&["market", "create", "--committee", &committee, "--feed", &feed, "--out", &market]);
        market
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
        let txid = format!("{:064x}", 0x760_0000u64 + self.n as u64);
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
        let mut all: Vec<PathBuf> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).filter(|p| p.to_string_lossy().ends_with(&want) && !p.file_name().unwrap().to_string_lossy().contains(&format!("-disputed{want}")) && !p.file_name().unwrap().to_string_lossy().contains(&format!("-frozen{want}"))).collect();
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
