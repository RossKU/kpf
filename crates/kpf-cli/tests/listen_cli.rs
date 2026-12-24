//! The watch's loop listening on one connection (docs/DESIGN-STEP3-OFFERED.md, "Listening on one connection"), run in
//! this process against a node of a script (`node::set_test_wire`): no socket is opened, no node is used. The folder is
//! made at the command line as `auditT35_cli.rs` makes it (its harness, copied): a bilateral position of A and B.
//!
//! What is measured: the requests of an idle hour (36,000 DAA scores notified, no output changed) by method, against
//! the loop that polls every two seconds; and that a notification of the position's output starts a round that reads
//! it at once.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::PathBuf;
use std::process::Command;
use std::rc::Rc;
use std::time::Duration;

use kaspa_consensus_core::tx::Transaction;
use kpf_cli::files::ObjFile;
use kpf_cli::node::{load, load_line, load_reset, set_test_heard_fresh, set_test_wire, Wire};
use kpf_protocol::network::{p2pk_address, p2sh_address, spk_address, Network};
use serde_json::{json, Value};

const KAS: u64 = 100_000_000;

/// The node: its DAA score goes up by one each time the loop waits for a notification, to `end`; it answers from a
/// table of outputs by address. `touch` notifies a change of an address's outputs once, at a score; `writes` appends a
/// line to a file once, at a score (the feed writing its log as the chain passes a time). `refuse`: the refusals of the
/// next submissions, in order; `submits`: the score at each submission. It holds no transaction waiting: asked of one,
/// it answers "not found". `mini`: a node of a chain, which answers the chain, the outputs, the blocks and the
/// submissions itself; `sent_at`: the score at each request.
#[derive(Default)]
struct Shared {
    daa: u64,
    end: u64,
    outputs: BTreeMap<String, Vec<Value>>,
    touch: Vec<(u64, String)>,
    sent: Vec<Value>,
    writes: Vec<(u64, String, String)>,
    refuse: VecDeque<String>,
    submits: Vec<u64>,
    mini: Option<Mini>,
    sent_at: Vec<u64>,
    /// Transactions the mempool still gives, by the address of what they spend, before a score.
    lingers: Vec<(u64, String, Transaction)>,
}

/// A node of a chain (`Shared::mini`): its chain blocks, each with the DAA score it landed at and the transactions it
/// accepted; the outputs of the test's table before them (`base`), what stands being that less what they spent and
/// with what they made; a transaction sent is taken in a block at the next score; a reorganization at a score sets the
/// newest blocks aside and puts one block in their place that accepts again what `again` keeps of theirs (the rest is
/// dropped: never in a block, never waiting). It lists the outputs under a covenant (`getUtxosByCovenantIds`) and gives
/// the transactions of a chain block by its DAA score (`getTransactionsByAcceptingBlock`), as `kpf_cli::node::fake`
/// answers them.
struct Mini {
    chain: Vec<(String, u64, Vec<Transaction>)>,
    waiting: Vec<Transaction>,
    base: BTreeMap<String, Vec<Value>>,
    reorgs: Vec<(u64, usize, Box<dyn Fn(&Transaction) -> bool>)>,
    /// Transactions another key sends, taken in a block of their own at a score.
    sends: Vec<(u64, Transaction)>,
    cap: usize,
    made: usize,
    /// Empty chain blocks, landed at these scores.
    empty: Vec<u64>,
    /// Transactions that land in a block of their own at the first list under more than one covenant id (the registry's
    /// folder's: the library's and the registry's) asked at this score or later: after the loop's own list of that round
    /// and before the folder's (live run 36, second part).
    between: Option<(u64, Vec<Transaction>)>,
    /// From the first score to before the second, the transactions of the blocks landed at the first or later are not
    /// given yet (`getTransactionsByAcceptingBlock`), and the sink stops before them: the list is ahead of what the node
    /// gives by those blocks.
    ahead: Option<(u64, u64)>,
    /// The method of the last request.
    last: String,
    /// A transaction sent that spends what a transaction of the chain or one waiting spent is refused, as a node refuses
    /// it (its input is no longer an output: an orphan).
    strict: bool,
}

impl Mini {
    fn new(first: &str, daa: u64, base: BTreeMap<String, Vec<Value>>) -> Mini {
        Mini { chain: vec![(first.to_string(), daa, vec![])], waiting: vec![], base, reorgs: vec![], sends: vec![], cap: 0, made: 0, empty: vec![], between: None, ahead: None, last: String::new(), strict: false }
    }

    /// The transaction of the chain or waiting, other than `t`, that spends an output `t` spends.
    fn spent_before(&self, t: &Transaction) -> Option<String> {
        let ins: BTreeSet<(String, u32)> = t.inputs.iter().map(|i| (i.previous_outpoint.transaction_id.to_string(), i.previous_outpoint.index)).collect();
        self.chain.iter().flat_map(|(_, _, b)| b.iter()).chain(self.waiting.iter()).find(|x| x.id() != t.id() && x.inputs.iter().any(|i| ins.contains(&(i.previous_outpoint.transaction_id.to_string(), i.previous_outpoint.index)))).map(|x| x.id().to_string())
    }

    /// The chain blocks the node gives the transactions of at the score `now` (`ahead`).
    fn shown(&self, now: u64) -> usize {
        match self.ahead {
            Some((from, to)) if now >= from && now < to => self.chain.iter().take_while(|(_, d, _)| *d < from).count().max(1),
            _ => self.chain.len(),
        }
    }

    /// What stands: the table less what the chain's transactions spent, with what they made.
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

    /// The score moved to `daa`: what waits is taken in a block, a reorganization due is made. The addresses whose
    /// outputs changed.
    fn tick(&mut self, daa: u64) -> BTreeSet<String> {
        let before = self.outputs();
        if !self.waiting.is_empty() {
            self.made += 1;
            let txs = std::mem::take(&mut self.waiting);
            self.chain.push((format!("k{}", self.made), daa, txs));
        }
        let due: Vec<Transaction> = self.sends.iter().filter(|(at, _)| *at == daa).map(|(_, t)| t.clone()).collect();
        if !due.is_empty() {
            self.made += 1;
            self.chain.push((format!("k{}", self.made), daa, due));
        }
        if self.empty.contains(&daa) {
            self.made += 1;
            self.chain.push((format!("e{}", self.made), daa, vec![]));
        }
        while let Some(k) = self.reorgs.iter().position(|(at, _, _)| *at == daa) {
            let (_, depth, again) = self.reorgs.remove(k);
            let keep = self.chain.len() - depth;
            let gone = self.chain.split_off(keep);
            let back: Vec<Transaction> = gone.into_iter().flat_map(|(_, _, t)| t).filter(|t| again(t)).collect();
            self.made += 1;
            self.chain.push((format!("x{}", self.made), daa, back));
        }
        let after = self.outputs();
        before.keys().chain(after.keys()).filter(|a| before.get(*a) != after.get(*a)).cloned().collect()
    }

    /// The transactions of the chain blocks the node gives at the score `now`, each with its block's score.
    fn given(&self, now: u64) -> Vec<(u64, &Transaction)> {
        self.chain[..self.shown(now)].iter().flat_map(|(_, d, b)| b.iter().map(move |t| (*d, t))).collect()
    }
}

/// The outputs of a table as the node lists them under a covenant: each with its script (the address's where the table
/// has none).
fn listed(outs: &BTreeMap<String, Vec<Value>>) -> Vec<Value> {
    outs.values()
        .flatten()
        .map(|e| {
            let mut e = e.clone();
            if e["utxoEntry"].get("scriptPublicKey").is_none() {
                if let Some(s) = e["address"].as_str().and_then(|a| kpf_protocol::network::address_spk(a, Network::Testnet10).ok()) {
                    e["utxoEntry"]["scriptPublicKey"] = json!(kpf_protocol::tx::spk_hex(&s));
                }
            }
            e
        })
        .collect()
}

struct FakeNode {
    st: Rc<RefCell<Shared>>,
    incoming: VecDeque<String>,
}

impl Wire for FakeNode {
    fn send(&mut self, text: &str) -> Result<(), String> {
        let v: Value = serde_json::from_str(text).unwrap();
        let mut st = self.st.borrow_mut();
        st.sent.push(v.clone());
        let d = st.daa;
        st.sent_at.push(d);
        if v["method"] == "submitTransaction" {
            let d = st.daa;
            st.submits.push(d);
            if let Some(no) = st.refuse.pop_front() {
                self.incoming.push_back(json!({"id": v["id"], "error": {"message": no}}).to_string());
                return Ok(());
            }
        }
        if let Some(m) = st.mini.as_mut() {
            let p = &v["params"];
            let method = v["method"].as_str().unwrap().to_string();
            // (A landing between the loop's list of a round and the registry's folder's.)
            if method == "getUtxosByCovenantIds" && p["covenantIds"].as_array().is_some_and(|a| a.len() > 1) && m.between.as_ref().is_some_and(|(at, _)| d >= *at) {
                let (_, txs) = m.between.take().unwrap();
                m.made += 1;
                let h = format!("k{}", m.made);
                m.chain.push((h, d, txs));
            }
            m.last = method;
            let got: Option<Result<Value, String>> = match v["method"].as_str().unwrap() {
                "getUtxosByAddresses" => {
                    let outs = m.outputs();
                    let entries: Vec<Value> = p["addresses"].as_array().unwrap().iter().flat_map(|a| outs.get(a.as_str().unwrap()).cloned().unwrap_or_default()).collect();
                    Some(Ok(json!({ "entries": entries })))
                }
                "getBlockDagInfo" => Some(Ok(json!({"network": "testnet-10", "virtualDaaScore": d, "sink": m.chain[m.shown(d) - 1].0}))),
                "getSinkBlueScore" => Some(Ok(json!({"blueScore": d}))),
                "getUtxosByCovenantIds" => Some(Ok(kpf_cli::node::fake::under(&listed(&m.outputs()), p))),
                "getTransactionsByAcceptingBlock" => Some(kpf_cli::node::fake::accepted(&m.given(d), &listed(&m.base), p)),
                "submitTransaction" => {
                    let t = kpf_protocol::tx::tx_from_rpc_json(&p["transaction"]).unwrap();
                    let id = t.id().to_string();
                    match m.spent_before(&t).filter(|_| m.strict) {
                        Some(by) => Some(Err(format!("node rejected the request: transaction {id} is an orphan where orphan is disallowed (its input was spent by {by})"))),
                        None => {
                            if !m.waiting.iter().any(|w| w.id() == t.id()) && !m.chain.iter().any(|(_, _, b)| b.iter().any(|x| x.id() == t.id())) {
                                m.waiting.push(t);
                            }
                            Some(Ok(json!({"transactionId": id})))
                        }
                    }
                }
                _ => None,
            };
            if let Some(r) = got {
                let f = match r {
                    Ok(p) => json!({"id": v["id"], "method": v["method"], "params": p}),
                    Err(x) => json!({"id": v["id"], "error": {"message": x}}),
                };
                self.incoming.push_back(f.to_string());
                return Ok(());
            }
        }
        if v["method"] == "getMempoolEntry" {
            self.incoming.push_back(json!({"id": v["id"], "error": {"message": "transaction not found in the mempool"}}).to_string());
            return Ok(());
        }
        let p = match v["method"].as_str().unwrap() {
            "getBlockDagInfo" => json!({"network": "testnet-10", "virtualDaaScore": st.daa, "sink": format!("sink{}", st.daa)}),
            "getUtxosByAddresses" => {
                let mut entries = vec![];
                for a in v["params"]["addresses"].as_array().unwrap() {
                    entries.extend(st.outputs.get(a.as_str().unwrap()).cloned().unwrap_or_default());
                }
                json!({ "entries": entries })
            }
            "subscribe" | "unsubscribe" => json!({"id": 1}),
            // (A transaction given as waiting before the score `until`, though the chain holds it: `lingers`.)
            "getMempoolEntriesByAddresses" => {
                let asked: Vec<String> = v["params"]["addresses"].as_array().unwrap().iter().map(|a| a.as_str().unwrap().to_string()).collect();
                let entries: Vec<Value> = st.lingers.iter().filter(|(until, a, _)| st.daa < *until && asked.contains(a)).map(|(_, a, t)| json!({"address": a, "sending": [{"fee": 1, "isOrphan": false, "transaction": kpf_protocol::tx::rpc_json(t)}], "receiving": []})).collect();
                json!({ "entries": entries })
            }
            "getFeeEstimate" => json!({"estimate": {"priorityBucket": {"feerate": 700.4, "estimatedSeconds": 0.9}, "normalBuckets": [{"feerate": 400.0, "estimatedSeconds": 4.0}], "lowBuckets": [{"feerate": 115.0, "estimatedSeconds": 900.0}]}}),
            "submitTransaction" => {
                let t = kpf_protocol::tx::tx_from_rpc_json(&v["params"]["transaction"]).unwrap();
                json!({"transactionId": t.id().to_string()})
            }
            "getUtxosByCovenantIds" => kpf_cli::node::fake::under(&listed(&st.outputs), &v["params"]),
            m => {
                self.incoming.push_back(json!({"id": v["id"], "error": {"message": format!("the test's node answers no {m}")}}).to_string());
                return Ok(());
            }
        };
        self.incoming.push_back(json!({"id": v["id"], "method": v["method"], "params": p}).to_string());
        Ok(())
    }

    fn recv(&mut self, wait: Duration) -> Result<Option<String>, String> {
        if let Some(f) = self.incoming.pop_front() {
            return Ok(Some(f));
        }
        if wait < Duration::from_millis(10) {
            return Ok(None);
        }
        let mut st = self.st.borrow_mut();
        if st.daa >= st.end {
            return Ok(None);
        }
        st.daa += 1;
        let d = st.daa;
        if let Some(m) = st.mini.as_mut() {
            for a in m.tick(d) {
                self.incoming.push_back(json!({"method": "utxosChangedNotification", "params": {"UtxosChanged": {"added": [], "removed": [{"address": a, "outpoint": {"transactionId": "00", "index": 0}, "utxoEntry": {"amount": 1}}]}}}).to_string());
            }
        }
        while let Some(k) = st.writes.iter().position(|(at, _, _)| *at == d) {
            let (_, f, line) = st.writes.remove(k);
            let text = std::fs::read_to_string(&f).unwrap_or_default();
            std::fs::write(&f, format!("{text}{line}\n")).unwrap();
        }
        if let Some(k) = st.touch.iter().position(|(at, _)| *at == d) {
            let (_, a) = st.touch.remove(k);
            self.incoming.push_back(json!({"method": "utxosChangedNotification", "params": {"UtxosChanged": {"added": [], "removed": [{"address": a, "outpoint": {"transactionId": "00", "index": 0}, "utxoEntry": {"amount": 1}}]}}}).to_string());
        }
        Ok(Some(json!({"method": "virtualDaaScoreChangedNotification", "params": {"VirtualDaaScoreChanged": {"virtualDaaScore": d}}}).to_string()))
    }
}

/// A position of A (long) and B (short) in a folder, the funder C's key, a feed log, the library's folder.
struct Made {
    h: H,
    w: String,
    a: String,
    b: String,
    c: String,
    market: String,
    feed: String,
    lib: String,
    genesis: String,
    registry: String,
    position: String,
}

fn made(tag: &str) -> Made {
    let mut h = H::new(tag);
    let (funder, a, b, c) = (h.key("funder"), h.key("a"), h.key("b"), h.key("c"));
    let genesis = h.p("committee.json");
    h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &genesis]);
    let market = h.market("1", FEED, &genesis, &[]);
    let lib = h.lib(&funder, 4);
    let place = h.obj(&lib.dir, "script-KpfOrderPlace", 30_050);
    let mat = h.obj(&lib.dir, "script-KpfOrderMatch", 30_050);
    let order = |h: &mut H, who: &str, way: &str, k: usize| -> String {
        let (dd, _) = h.build(who, &["order", "place", "--lib-unchecked", "--direction", way, "--market", &market, "--units", "1", "--price", "10", "--margin", "40", "--anchor", &lib.anchors[k], "--registry", &lib.registry, "--script", &place]);
        h.obj(&dd, "bilateral-order", 30_100 + 10 * k as u64)
    };
    let lo = order(&mut h, &a, "long", 0);
    let so = order(&mut h, &b, "short", 1);
    let (dd, _) = h.build(&funder, &["order", "match", "--long", &lo, "--short", &so, "--script", &mat, "--daa", "30500"]);
    let pos = h.obj(&dd, "bilateral-position", 30_600);
    let w = h.p("watch");
    std::fs::create_dir_all(&w).unwrap();
    let position = format!("{w}/position.json");
    std::fs::copy(&pos, &position).unwrap();
    let feed = h.p("feed.log");
    std::fs::write(&feed, format!("{}\n", json!({"tick": 31000, "t": 1_700_000_000_000u64, "p": 10}))).unwrap();
    Made { h, w, a, b, c, market, feed, lib: lib.dir, genesis: lib.genesis, registry: lib.registry, position }
}

/// The table of the node: the position's output at its address, and one coin of the funder's.
fn outputs(m: &Made) -> (BTreeMap<String, Vec<Value>>, String) {
    let o = ObjFile::load(&m.position).unwrap();
    let at = p2sh_address(&o.redeem, Network::Testnet10);
    let pos = json!({"address": at, "outpoint": {"transactionId": o.op.transaction_id.to_string(), "index": o.op.index}, "utxoEntry": {"amount": o.amount, "blockDaaScore": 30_600, "covenantId": o.covenant_id.to_string()}});
    let key = kpf_cli::keys::party(&m.c, Network::Testnet10).unwrap();
    let me = p2pk_address(&key, Network::Testnet10);
    let coin = json!({"address": me, "outpoint": {"transactionId": format!("{:064x}", 0x5151u64), "index": 0}, "utxoEntry": {"amount": 1_000 * KAS, "blockDaaScore": 30_000}});
    let mut t = BTreeMap::new();
    t.insert(at.clone(), vec![pos]);
    t.insert(me, vec![coin]);
    // (The library's copies, where the commands the loop runs find them.)
    for f in std::fs::read_dir(&m.lib).unwrap().map(|e| e.unwrap().path()) {
        if !f.to_string_lossy().contains("-script-") {
            continue;
        }
        let o = ObjFile::load(&f.display().to_string()).unwrap();
        let a = p2sh_address(&o.redeem, Network::Testnet10);
        t.entry(a.clone()).or_insert_with(Vec::new).push(json!({"address": a, "outpoint": {"transactionId": o.op.transaction_id.to_string(), "index": o.op.index}, "utxoEntry": {"amount": o.amount, "blockDaaScore": 30_050, "covenantId": o.covenant_id.to_string()}}));
    }
    (t, at)
}

fn listen_args(m: &Made, more: &[&str]) -> Vec<String> {
    let feed = format!("{}={}", m.market, m.feed);
    let mut v: Vec<String> = ["executor", "run", "--dir", &m.w, "--keys", &m.a, "--listen", "--node", "ws://fake:1", "--feed-log", &feed, "--bond-max", "1", "--scripts", &m.lib, "--funder", &m.c, "--out-dir", &m.w].iter().map(|s| s.to_string()).collect();
    v.extend(more.iter().map(|s| s.to_string()));
    v
}

fn run_on(m: &Made, st: Rc<RefCell<Shared>>, more: &[&str]) -> Result<(), String> {
    run_args(listen_args(m, more), st)
}

fn run_args(args: Vec<String>, st: Rc<RefCell<Shared>>) -> Result<(), String> {
    load_reset();
    // (The calls are counted: a heard score stays the present however long this machine takes over a round, as it
    // does on a machine that is not loaded. On a real node a score older than `HEARD_FRESH` is asked again.)
    set_test_heard_fresh(Some(Duration::from_secs(3_600)));
    let s = st.clone();
    set_test_wire(Some(Box::new(move |_| Ok(Box::new(FakeNode { st: s.clone(), incoming: VecDeque::new() }) as Box<dyn Wire>))));
    let s = st.clone();
    kpf_cli::listen::set_test_stop(Some(Box::new(move || {
        let s = s.borrow();
        s.daa >= s.end
    })));
    let r = kpf_cli::run(&args);
    kpf_cli::listen::set_test_stop(None);
    set_test_wire(None);
    set_test_heard_fresh(None);
    kpf_cli::node::WsTransport::forget();
    r
}

/// An idle hour: 36,000 DAA scores notified and no output changed. The loop asks the node at its first round and at
/// each slow round, three calls each: the watched outputs, the copies under the library's id (one listing: decision
/// 129), the funder's coins; the present is the score notified, and nothing of the chain is read where no watched
/// object is gone. The slow round comes 200 DAA after the last round that read the chain, a third of the position's
/// dispute period of 600 (review T37-1; it was every 600 DAA, 60 in the hour): 180 rounds. Between rounds nothing is
/// asked. The loop that polls every two seconds asked three calls a round, 1,800 rounds an hour; the chain reading of
/// before (to 16 December 2026) asked four, the first round five.
#[test]
fn an_idle_hour_of_the_loop_listening_is_180_slow_rounds() {
    let m = made("idle");
    let (table, _) = outputs(&m);
    let st = Rc::new(RefCell::new(Shared { daa: 31_000, end: 31_000 + 36_000, outputs: table, touch: vec![], sent: vec![], writes: vec![], ..Default::default() }));
    run_on(&m, st.clone(), &[]).unwrap();
    let l = load();
    println!("an idle hour, listening: {}", load_line());
    let req = |k: &str| l.requests.get(k).copied().unwrap_or(0);
    assert_eq!(l.connections, 1, "one connection");
    assert_eq!(req("subscribe"), 2, "the DAA score, then the two addresses");
    assert_eq!(req("getBlockDagInfo"), 1, "the network checked once");
    assert_eq!(req("getUtxosByCovenantIds"), 180, "the copies under the library's id, each round");
    assert_eq!(req("getUtxosByAddresses"), 2 * 180, "the watched outputs and the funder's coins, each round");
    assert_eq!(l.requests.values().sum::<u64>(), 2 + 1 + 3 * 180, "{:?}", l.requests);
    assert_eq!(l.notes.get("virtualDaaScoreChanged"), Some(&36_000));
    // The cursor is at the present, and the load's line is in the folder.
    let cur: Value = serde_json::from_str(&std::fs::read_to_string(format!("{}/watch-place.json", m.w)).unwrap()).unwrap();
    assert!(cur["seen"].as_u64().is_some_and(|d| d > 31_000 + 35_000), "the place kept at the present: {cur}");
    assert!(std::fs::read_to_string(format!("{}/node-load.txt", m.w)).unwrap().starts_with("node load: 1 connection(s) opened"));
    drop(m.h);
}

/// The loop that polls (`--loop 1 --rounds 3`, no `--listen`), on the same node, for the table's "before": four calls a
/// round (the present, the watched outputs, the copies under the library's id, the funder's coins) after the network
/// checked once. The chain reading of before asked five.
#[test]
fn the_loop_that_polls_asks_four_calls_a_round() {
    let m = made("poll");
    let (table, _) = outputs(&m);
    let st = Rc::new(RefCell::new(Shared { daa: 31_000, end: 31_000, outputs: table, touch: vec![], sent: vec![], writes: vec![], ..Default::default() }));
    let mut args = listen_args(&m, &["--loop", "1", "--rounds", "3"]);
    args.retain(|x| x != "--listen");
    run_args(args, st).unwrap();
    let l = load();
    println!("three rounds, polling: {}", load_line());
    assert_eq!(l.requests.values().sum::<u64>(), 1 + 3 * 4, "{:?}", l.requests);
    assert_eq!(l.notes.values().sum::<u64>(), 0);
}

/// A change of the watched position's output, notified, starts a round at once (its DAA the one it came at), which
/// lists the watched outputs and the copies; a change of an address it does not watch starts none.
#[test]
fn a_notified_change_of_the_watched_output_starts_a_round_at_once() {
    let m = made("touch");
    let (table, at) = outputs(&m);
    let st = Rc::new(RefCell::new(Shared { daa: 31_000, end: 31_300, outputs: table, touch: vec![(31_100, "kaspatest:qnobody".into()), (31_200, at)], sent: vec![], writes: vec![], ..Default::default() }));
    run_on(&m, st.clone(), &[]).unwrap();
    let l = load();
    // The first round and the one at 31,200: two listings of the copies, and none at 31,100.
    assert_eq!((l.requests.get("getBlockDagInfo"), l.requests.get("getUtxosByCovenantIds")), (Some(&1), Some(&2)), "{:?}", l.requests);
    let sent = st.borrow().sent.clone();
    let lists = sent.iter().filter(|v| v["method"] == "getUtxosByAddresses").count();
    assert_eq!(lists, 2 + 1, "the first round's two lists by address, then the watched outputs (the coins not again)");
    drop(m.h);
}

/// B's close alone of the grid time 31,000 at 20 KAS a unit (the feed reads 10: a lie), landed at `landed`, in the
/// watch's folder in place of the position; the node's table lists it.
fn a_lie(m: &mut Made, landed: u64) -> (String, BTreeMap<String, Vec<Value>>) {
    let state = m.h.obj(&m.lib, "script-KpfBiState", 30_050);
    let (dd, _) = m.h.build_at(&m.b, 31_000, &["position", "close", "--position", &m.position, "--side", "b", "--t0", "31000", "--price", "20", "--force", "--script", &state]);
    let close = m.h.obj(&dd, "bilateral-statement", landed);
    let (mut table, pos_at) = outputs(m);
    table.remove(&pos_at);
    std::fs::remove_file(&m.position).unwrap();
    let path = format!("{}/close.json", m.w);
    std::fs::copy(&close, &path).unwrap();
    let o = ObjFile::load(&path).unwrap();
    let at = p2sh_address(&o.redeem, Network::Testnet10);
    table.insert(at.clone(), vec![json!({"address": at, "outpoint": {"transactionId": o.op.transaction_id.to_string(), "index": o.op.index}, "utxoEntry": {"amount": o.amount, "blockDaaScore": landed, "covenantId": o.covenant_id.to_string()}})]);
    (path, table)
}

fn watch_state(m: &Made) -> Value {
    serde_json::from_str(&std::fs::read_to_string(format!("{}/watch-state.json", m.w)).unwrap()).unwrap()
}

/// Review T36-6 b. The loop judges B's close WRONG at its grid time (its bond, 8 KAS, above `--bond-max 1`: not
/// disputed) and keeps the verdict in its state. The feed's log is rotated (no reading at 31,000 any more); a round
/// after the dispute period cannot judge it again, and does not apply it: "judged so in an earlier round". Before: the
/// verdict lived one round, and the second round applied the lie.
#[test]
fn t36_6_b_a_wrong_verdict_is_kept_across_rounds() {
    let mut m = made("wrong");
    a_lie(&mut m, 31_010);
    let coins = m.h.funding_at(1_000, 31_000);
    let feed = format!("{}={}", m.market, m.feed);
    let round = |m: &Made, daa: &str| m.h.ok(&["executor", "run", "--dir", &m.w, "--watch-for", &m.a, "--bond-max", "1", "--scripts", &m.lib, "--daa", daa, "--rounds", "1", "--funder", &m.c, "--funding", &coins, "--out-dir", &m.w, "--feed-log", &feed]);
    let first = round(&m, "31020");
    assert!(first.contains("WRONG: a close alone (kind 4) by side B of DAA 31000") && first.contains("not disputed: a price point's bond of 8 KAS is above --bond-max 1 KAS"), "{first}");
    assert_eq!(watch_state(&m)["wrong"].as_array().map(Vec::len), Some(1), "the verdict kept");
    std::fs::write(&m.feed, format!("{}\n", json!({"tick": 31600, "t": 1_700_000_000_000u64, "p": 10}))).unwrap();
    let later = round(&m, "31700");
    assert!(later.contains("has no reading at the grid time 31000"), "{later}");
    assert!(later.contains("not applied: ") && later.contains("judged so in an earlier round, and kept (review T36-6)") && !later.contains("== statement apply"), "{later}");
}

/// Review T36-2. B's close landed late (its time 31,000, its max delay 100, landed at 31,200). The delegate's loop voids
/// it: the counterparty's late statement holds the position against the watched key, so the void asks the node's fee
/// estimate (priced on the mass a block counts, held to --fee-max). The node takes it but it never lands: after three
/// rounds the state counts them, and the round alarms.
#[test]
fn t36_2_the_void_of_a_counterpartys_late_statement_is_priced_and_one_that_does_not_land_is_said() {
    let mut m = made("void");
    let (_, table) = a_lie(&mut m, 31_200);
    let st = Rc::new(RefCell::new(Shared { daa: 31_300, end: 31_360, outputs: table, touch: vec![], sent: vec![], writes: vec![], ..Default::default() }));
    let feed = format!("{}={}", m.market, m.feed);
    let args: Vec<String> = ["executor", "run", "--dir", &m.w, "--watch-for", &m.a, "--listen", "--resync-daa", "10", "--node", "ws://fake:1", "--feed-log", &feed, "--bond-max", "1", "--scripts", &m.lib, "--funder", &m.c, "--out-dir", &m.w, "--submit"].iter().map(|s| s.to_string()).collect();
    run_args(args, st.clone()).unwrap();
    let sent = st.borrow().sent.clone();
    let asked: Vec<&str> = sent.iter().filter_map(|v| v["method"].as_str()).collect();
    let first_void = asked.iter().position(|x| *x == "submitTransaction").expect("a void sent");
    assert!(asked[..first_void].contains(&"getFeeEstimate"), "priced at the node's estimate: {asked:?}");
    let voided = watch_state(&m)["voided"].clone();
    assert!(voided[0]["rounds"].as_u64().unwrap() >= 3, "{voided}");
}

/// Review T36-7 (and T36-3's looking in later rounds). B's close at 20 KAS lands in time (31,010); the delegate's loop
/// disputes it (its bond 8 KAS, within --bond-max 20), and keeps the dispute in its state. The dispute never lands
/// (the node's table never lists it). Past the last time to dispute, a round kills it: the dispute's own coin spent back
/// to the funder, one input, at no less than the rate the dispute paid. Its state keeps nothing after.
#[test]
fn t36_7_a_dispute_that_did_not_land_by_the_last_time_to_dispute_is_killed() {
    let mut m = made("dispute");
    let (_, table) = a_lie(&mut m, 31_010);
    let key = kpf_cli::keys::party(&m.c, Network::Testnet10).unwrap();
    let coin = table[&p2pk_address(&key, Network::Testnet10)][0].clone();
    let st = Rc::new(RefCell::new(Shared { daa: 31_020, end: 31_800, outputs: table, touch: vec![], sent: vec![], writes: vec![], ..Default::default() }));
    let feed = format!("{}={}", m.market, m.feed);
    let args: Vec<String> = ["executor", "run", "--dir", &m.w, "--watch-for", &m.a, "--listen", "--node", "ws://fake:1", "--feed-log", &feed, "--bond-max", "20", "--scripts", &m.lib, "--funder", &m.c, "--out-dir", &m.w, "--submit"].iter().map(|s| s.to_string()).collect();
    run_args(args, st.clone()).unwrap();
    let sent = st.borrow().sent.clone();
    let subs: Vec<kaspa_consensus_core::tx::Transaction> = sent.iter().filter(|v| v["method"] == "submitTransaction").map(|v| kpf_protocol::tx::tx_from_rpc_json(&v["params"]["transaction"]).unwrap()).collect();
    assert!(subs.len() >= 2, "a dispute and its kill: {}", subs.len());
    let kill = subs.last().unwrap();
    let coin_txid = coin["outpoint"]["transactionId"].as_str().unwrap().to_string();
    assert_eq!((kill.inputs.len(), kill.inputs[0].previous_outpoint.transaction_id.to_string(), kill.outputs.len()), (1, coin_txid.clone(), 1), "the kill spends the dispute's coin alone, back to the funder");
    assert!(subs[0].inputs.iter().any(|i| i.previous_outpoint.transaction_id.to_string() == coin_txid), "the dispute was funded by that coin");
    assert_eq!(watch_state(&m)["unwaited"].as_array().map(Vec::len), Some(0), "nothing kept after the kill");
    // Review T37-6: the node holds no dispute waiting (it answers "not found"): while its time lasts, it is sent again.
    let again = subs.iter().filter(|t| t.id() == subs[0].id()).count();
    assert!(again > 1, "the dispute the node does not hold is sent again: {again}");
}

/// Review T37-1: `--resync-daa` above a third of the shortest dispute period watched (600 DAA: 200) is refused, with
/// the number.
#[test]
fn t37_1_a_slow_round_too_rare_for_the_period_is_refused() {
    let m = made("resync");
    let (table, _) = outputs(&m);
    let st = Rc::new(RefCell::new(Shared { daa: 31_000, end: 31_010, outputs: table, ..Default::default() }));
    let err = run_on(&m, st, &["--resync-daa", "600"]).unwrap_err();
    assert!(err.contains("REFUSED: --resync-daa 600 is more than a third of the shortest dispute period watched (600 DAA)") && err.contains("At most 200"), "{err}");
}

/// Review T37-2. B's close at 20 KAS lands in time (31,010); the delegate disputes it. (a) The node refuses the
/// dispute once for its copy of KpfStmtDisputePoint, taken by a transaction waiting there: since review IR3-4 that one
/// is not waited for; the dispute goes at once on another of the library's four copies (rebuild C), or, with one copy,
/// as its replacement and (this node takes no replacement) again in a round soon. (b) The node refuses it once for
/// another cause: the round says so, and a round 5 DAA later reads the chain and sends it. Before: the next try came at
/// the next event, the slow round, after the last time to dispute where the lie landed late in its max delay.
#[test]
fn t37_2_a_dispute_that_failed_is_sent_again_soon() {
    for (tag, no) in [("busy", format!("node rejected the request: output (x, 1) already spent by transaction {} in the mempool", "ab".repeat(32))), ("other", "node rejected the request: something went wrong".to_string())] {
        let mut m = made(&format!("t37-2-{tag}"));
        let (_, table) = a_lie(&mut m, 31_010);
        let st = Rc::new(RefCell::new(Shared { daa: 31_020, end: 31_100, outputs: table, refuse: [no.clone()].into(), ..Default::default() }));
        let feed = format!("{}={}", m.market, m.feed);
        let args: Vec<String> = ["executor", "run", "--dir", &m.w, "--watch-for", &m.a, "--listen", "--node", "ws://fake:1", "--feed-log", &feed, "--bond-max", "20", "--scripts", &m.lib, "--funder", &m.c, "--out-dir", &m.w, "--submit"].iter().map(|s| s.to_string()).collect();
        run_args(args, st.clone()).unwrap();
        let s = st.borrow();
        let subs: Vec<kaspa_consensus_core::tx::Transaction> = s.sent.iter().filter(|v| v["method"] == "submitTransaction").map(|v| kpf_protocol::tx::tx_from_rpc_json(&v["params"]["transaction"]).unwrap()).collect();
        assert!(s.submits.len() >= 2, "{tag}: refused, then sent: {:?}", s.submits);
        if tag == "busy" {
            // (Review IR3-4, which T37-2's wait gives way to: the busy copy's spender is not waited for inside the round.
            // Since rebuild C a library's genesis writes four copies of KpfStmtDisputePoint: the dispute goes at once on
            // another copy, in the same round. With one copy it is sent as the replacement of the transaction that holds
            // it, and (a node that takes none) again in a round soon.)
            let second = s.sent.iter().enumerate().filter(|(_, v)| v["method"] == "submitTransaction").nth(1).map(|(i, _)| i).unwrap_or(s.sent.len());
            assert!(!s.sent[..second].iter().any(|v| v["method"] == "getMempoolEntry"), "no wait for the spender");
            let gap = s.submits[1] - s.submits[0];
            match s.sent.iter().position(|v| v["method"] == "submitTransactionReplacement") {
                Some(r) => {
                    assert_eq!(s.sent_at[r], s.submits[0], "in the same round as the refusal");
                    assert!((1..=10).contains(&gap), "sent again in a round soon: {gap} DAA");
                }
                None => {
                    assert_eq!(gap, 0, "on another copy, in the same round as the refusal");
                    let spent = |t: &kaspa_consensus_core::tx::Transaction| t.inputs.iter().map(|i| i.previous_outpoint).collect::<Vec<_>>();
                    assert_ne!(spent(&subs[0]), spent(&subs[1]), "another copy");
                }
            }
        } else {
            let gap = s.submits[1] - s.submits[0];
            assert!((1..=10).contains(&gap), "a round again soon: {gap} DAA");
        }
        assert!(subs[1].inputs.len() >= 2, "a dispute");
    }
}

/// docs/LIVE-61.md, finding 2. A's ticket of the time, its loop's first round at 31,091: nine DAA of the grid time
/// 31,000's max delay are left, and the execution is refused. A round soon executes it at the next reading (31,100, written
/// at 31,112). Before: the next round was the slow one, 200 DAA later, as late in its own grid time, and so on for good.
#[test]
fn a_ticket_refused_late_in_a_grid_time_is_executed_at_the_next_reading() {
    let mut m = made("late-ticket");
    let place = m.h.obj(&m.lib, "script-KpfOfferPlaceBilateral", 30_050);
    let anchor = m.h.objs(&m.lib, "bilateral-anchor", 30_050).pop().unwrap();
    let (dd, _) = m.h.build_at(&m.a, 30_900, &["position", "exit", "--position", &m.position, "--side", "a", "--after", "31000", "--anchor", &anchor, "--registry", &m.registry, "--script", &place]);
    let ticket = m.h.obj(&dd, "offered-side", 30_910);
    let (mut table, _) = outputs(&m);
    let o = ObjFile::load(&ticket).unwrap();
    let at = p2sh_address(&o.redeem, Network::Testnet10);
    table.insert(at.clone(), vec![json!({"address": at, "outpoint": {"transactionId": o.op.transaction_id.to_string(), "index": o.op.index}, "utxoEntry": {"amount": o.amount, "blockDaaScore": 30_910, "covenantId": o.covenant_id.to_string()}})]);
    std::fs::copy(&ticket, format!("{}/ticket.json", m.w)).unwrap();
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
    std::fs::write(&m.feed, format!("{}\n", json!({"tick": 31_000, "t": ms, "p": 10}))).unwrap();
    let next = json!({"tick": 31_100, "t": ms, "p": 10}).to_string();
    let st = Rc::new(RefCell::new(Shared { daa: 31_091, end: 31_500, outputs: table, writes: vec![(31_112, m.feed.clone(), next)], ..Default::default() }));
    let feed = format!("{}={}", m.market, m.feed);
    let args: Vec<String> = ["executor", "run", "--dir", &m.w, "--watch-for", &m.a, "--jobs", "keep,exits", "--exit-bonds", "100", "--listen", "--node", "ws://fake:1", "--feed-log", &feed, "--bond-max", "100", "--scripts", &m.lib, "--funder", &m.c, "--out-dir", &m.w, "--submit"].iter().map(|s| s.to_string()).collect();
    run_args(args, st.clone()).unwrap();
    let s = st.borrow();
    let first = s.submits.first().copied().expect("the ticket executed");
    assert!((31_112..=31_170).contains(&first), "at the next reading of the grid: {:?}", s.submits);
}

/// Review T37-13. The dispute is funded by a coin of a funding file that says no landing (DAA 0) and that the node does
/// not list: past the last time to dispute its kill is not sent now ("kill it once that transaction lands"), and the
/// loop keeps it to look at again. Before: it was forgotten, and the later kill never came.
#[test]
fn t37_13_a_kill_not_sent_now_is_kept() {
    let mut m = made("t37-13");
    let (_, table) = a_lie(&mut m, 31_010);
    let coins = m.h.funding_at(1_000, 0);
    let st = Rc::new(RefCell::new(Shared { daa: 31_020, end: 31_800, outputs: table, ..Default::default() }));
    let feed = format!("{}={}", m.market, m.feed);
    let args: Vec<String> = ["executor", "run", "--dir", &m.w, "--watch-for", &m.a, "--listen", "--node", "ws://fake:1", "--feed-log", &feed, "--bond-max", "20", "--scripts", &m.lib, "--funder", &m.c, "--funding", &coins, "--out-dir", &m.w, "--submit"].iter().map(|s| s.to_string()).collect();
    run_args(args, st.clone()).unwrap();
    assert_eq!(watch_state(&m)["unwaited"].as_array().map(Vec::len), Some(1), "kept: its kill waits for its coin's transaction");
}

/// docs/LIVE-36.md, its first note. A close with `--feed-log` and a node, the feed's newest reading (31,000) 90 DAA old at
/// the node: the command waits on the DAA score's notifications, reading the log again at each and asking nothing; the
/// feed writes 31,100 at 31,112, and the close is of 31,100. With the feed stopped it waits two of the feed's intervals
/// (the log's two newest readings are 100 apart: 200 DAA) and refuses, asking whether the feed runs. With `--no-wait` it
/// refuses at once, as before.
#[test]
fn a_statement_waits_for_the_feeds_next_reading() {
    let mut m = made("feedwait");
    let (table, _) = outputs(&m);
    let reading = |tick: u64| json!({"tick": tick, "t": 1_700_000_000_000u64, "p": 10}).to_string();
    let state = m.h.obj(&m.lib, "script-KpfBiState", 30_050);
    let coins = m.h.funding_at(1_000, 30_000);
    let close = |m: &Made, out: &str, more: &[&str]| -> Vec<String> {
        let mut v: Vec<String> = ["position", "close", "--position", &m.position, "--side", "a", "--feed-log", &m.feed, "--script", &state, "--node", "ws://fake:1", "--funder", &m.a, "--funding", &coins, "--out-dir", out].iter().map(|s| s.to_string()).collect();
        v.extend(more.iter().map(|s| s.to_string()));
        v
    };
    let asked = |st: &Rc<RefCell<Shared>>, k: &str| st.borrow().sent.iter().filter(|v| v["method"] == k).count();
    // The next reading comes: the close is of it.
    std::fs::write(&m.feed, format!("{}\n{}\n", reading(30_900), reading(31_000))).unwrap();
    let out = m.h.p("feedwait-1");
    let st = Rc::new(RefCell::new(Shared { daa: 31_090, end: 31_400, outputs: table.clone(), touch: vec![], sent: vec![], writes: vec![(31_112, m.feed.clone(), reading(31_100))], ..Default::default() }));
    run_args(close(&m, &out, &[]), st.clone()).unwrap();
    let stated = std::fs::read_dir(format!("{out}/dry-run")).unwrap().map(|e| e.unwrap().path()).find(|p| p.to_string_lossy().ends_with("-bilateral-statement.json")).expect("the close's file");
    let v: Value = serde_json::from_str(&std::fs::read_to_string(&stated).unwrap()).unwrap();
    assert!(v["state"].as_str().unwrap().contains("t0: 31100"), "the close is of the reading that came: {}", v["state"]);
    assert!(st.borrow().daa >= 31_112, "it waited for the reading");
    assert!(asked(&st, "getBlockDagInfo") <= 4, "the wait asks nothing: {:?}", load().requests);
    // The feed stopped: two intervals, then refused.
    std::fs::write(&m.feed, format!("{}\n{}\n", reading(30_900), reading(31_000))).unwrap();
    let st = Rc::new(RefCell::new(Shared { daa: 31_090, end: 31_600, outputs: table.clone(), touch: vec![], sent: vec![], writes: vec![], ..Default::default() }));
    let err = run_args(close(&m, &m.h.p("feedwait-2"), &[]), st.clone()).unwrap_err();
    assert!(err.contains("REFUSED: the feed's last reading (31000) is 290 DAA old at the node: nothing is stated at a price of the past") && err.contains("the feed wrote no reading for 290 DAA: is it running?"), "{err}");
    assert_eq!(st.borrow().daa, 31_290, "two of the feed's intervals from 31,090");
    assert!(asked(&st, "getBlockDagInfo") <= 3 && st.borrow().sent.len() < 10, "200 DAA waited, nothing asked a wait: {:?}", load().requests);
    // --no-wait: at once.
    let st = Rc::new(RefCell::new(Shared { daa: 31_090, end: 31_600, outputs: table, touch: vec![], sent: vec![], writes: vec![], ..Default::default() }));
    let err = run_args(close(&m, &m.h.p("feedwait-3"), &["--no-wait"]), st.clone()).unwrap_err();
    assert!(err.contains("is 90 DAA old at the node: nothing is stated at a price of the past") && !err.contains("is it running"), "{err}");
    assert_eq!(st.borrow().daa, 31_090, "no wait");
    drop(m.h);
}

/// The transaction of a command's dry run in `dir`.
fn tx_in(dir: &str) -> Transaction {
    let f = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).find(|p| p.to_string_lossy().ends_with("-tx.json")).expect("a transaction's file");
    let v: Value = serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap();
    kpf_protocol::tx::tx_from_rpc_json(&v["transaction"]).unwrap()
}

/// B's close of the position at 20 KAS a unit, the grid time 31,000 (the feed reads 10: a lie): its transaction, and the
/// address its statement stands at.
fn the_lie(m: &mut Made) -> (Transaction, String) {
    let state = m.h.obj(&m.lib, "script-KpfBiState", 30_050);
    let (dd, _) = m.h.build_at(&m.b, 31_000, &["position", "close", "--position", &m.position, "--side", "b", "--t0", "31000", "--price", "20", "--force", "--script", &state]);
    let o = ObjFile::load(&m.h.obj(&dd, "bilateral-statement", 0)).unwrap();
    (tx_in(&dd), p2sh_address(&o.redeem, Network::Testnet10))
}

fn subs_of(st: &Rc<RefCell<Shared>>) -> Vec<(u64, Transaction)> {
    let s = st.borrow();
    s.sent.iter().zip(&s.sent_at).filter(|(v, _)| v["method"] == "submitTransaction").map(|(v, d)| (*d, kpf_protocol::tx::tx_from_rpc_json(&v["params"]["transaction"]).unwrap())).collect()
}

/// A reorganization read by the outputs (decision 131). On a node of a chain: B's lie lands at 31,010 in a block of its
/// own; the delegate of A reads it (the position gone, its spender walked) and disputes it, and the dispute lands at
/// 31,011. At 31,060 the node sets both blocks aside: the lie is accepted again in the block that takes their place, at
/// 31,060, and the dispute is not (it is dropped). The copy the dispute spent stands again and the node gives the
/// dispute no more: its act is undone (its object to `undone/`, the lie's statement back from `spent/`). The lie stands
/// as it stood; its statement's landing is written the new block's, 31,060 (every deadline of the plan counted from
/// it), and it is disputed again: on the coin the first dispute spent, which stands again with the first dispute out of
/// the chain.
#[test]
fn a_reorganization_undoes_the_lie_and_the_loops_dispute_and_reads_them_again() {
    let mut m = made("reorg");
    let (lie, lie_at) = the_lie(&mut m);
    let (table, _) = outputs(&m);
    let mut mini = Mini::new("c0", 31_000, table);
    mini.cap = 9;
    mini.sends.push((31_010, lie.clone()));
    let id = lie.id();
    mini.reorgs.push((31_060, 2, Box::new(move |t: &Transaction| t.id() == id)));
    let st = Rc::new(RefCell::new(Shared { daa: 31_000, end: 31_200, mini: Some(mini), ..Default::default() }));
    let feed = format!("{}={}", m.market, m.feed);
    let args: Vec<String> = ["executor", "run", "--dir", &m.w, "--watch-for", &m.a, "--listen", "--node", "ws://fake:1", "--feed-log", &feed, "--bond-max", "20", "--scripts", &m.lib, "--funder", &m.c, "--out-dir", &m.w, "--submit"].iter().map(|s| s.to_string()).collect();
    run_args(args, st.clone()).unwrap();
    let subs = subs_of(&st);
    let stmt_op = |t: &Transaction| t.inputs.iter().any(|i| i.previous_outpoint.transaction_id == id);
    let disputes: Vec<&(u64, Transaction)> = subs.iter().filter(|(_, t)| stmt_op(t)).collect();
    assert!(disputes.len() >= 2, "disputed, then disputed again after the reorganization: {:?}", disputes.iter().map(|(d, _)| d).collect::<Vec<_>>());
    let (first, again) = (disputes[0], disputes.iter().find(|(d, _)| *d >= 31_060).expect("a dispute after the reorganization"));
    assert!(first.0 >= 31_010 && first.0 < 31_060, "the lie disputed when it was read: {}", first.0);
    let coin = |t: &Transaction| t.inputs.iter().map(|i| i.previous_outpoint).find(|o| o.transaction_id.to_string() == format!("{:064x}", 0x5151u64));
    assert!(coin(&first.1).is_some() && coin(&again.1) == coin(&first.1), "the first dispute's coin stands again, and the second is on it");
    // The lie's statement, read again: its landing the new block's.
    let w = std::path::Path::new(&m.w);
    let stmt: Vec<PathBuf> = std::fs::read_dir(w).unwrap().map(|e| e.unwrap().path()).filter(|p| p.to_string_lossy().ends_with("-bilateral-statement.json") && !p.to_string_lossy().contains("-disputed-")).collect();
    let spent_stmt: Vec<PathBuf> = std::fs::read_dir(w.join("spent")).unwrap().map(|e| e.unwrap().path()).filter(|p| p.to_string_lossy().ends_with("-bilateral-statement.json") && !p.to_string_lossy().contains("-disputed-")).collect();
    let landed: Vec<u64> = stmt.iter().chain(&spent_stmt).map(|p| ObjFile::load(&p.display().to_string()).unwrap().daa.unwrap()).collect();
    assert_eq!(landed, vec![31_060], "the statement's file, landed at the new block: {stmt:?} {spent_stmt:?}");
    let undone: Vec<String> = std::fs::read_dir(w.join("undone")).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    assert!(undone.iter().any(|n| n.ends_with("-disputed-bilateral-statement.json")), "the dropped dispute's object, in undone/: {undone:?}");
    assert!(!undone.iter().any(|n| n.ends_with("-bilateral-statement.json") && !n.contains("-disputed-")), "the lie, accepted again, not undone: {undone:?}");
    let _ = &lie_at;
    drop(m.h);
}

/// docs/LIVE-61.md, finding 4. B's lie lands at 31,010 and the node's mempool still gives it as waiting to the round that
/// its landing wakes: the position is gone, the lie's copy listed. The next rounds read it from the chain and dispute it.
/// Before: the loop's place had moved past the copy, its spender was found by no walk, and nothing was disputed.
#[test]
fn a_lie_that_landed_while_the_mempool_still_gives_it_is_disputed() {
    let mut m = made("lingers");
    let (lie, _) = the_lie(&mut m);
    let (table, at) = outputs(&m);
    let mut mini = Mini::new("c0", 31_000, table);
    mini.sends.push((31_010, lie.clone()));
    let st = Rc::new(RefCell::new(Shared { daa: 31_000, end: 31_300, mini: Some(mini), lingers: vec![(31_012, at, lie.clone())], ..Default::default() }));
    let feed = format!("{}={}", m.market, m.feed);
    let args: Vec<String> = ["executor", "run", "--dir", &m.w, "--watch-for", &m.a, "--listen", "--node", "ws://fake:1", "--feed-log", &feed, "--bond-max", "20", "--scripts", &m.lib, "--funder", &m.c, "--out-dir", &m.w, "--submit"].iter().map(|s| s.to_string()).collect();
    run_args(args, st.clone()).unwrap();
    let id = lie.id();
    let disputes: Vec<u64> = subs_of(&st).iter().filter(|(_, t)| t.inputs.iter().any(|i| i.previous_outpoint.transaction_id == id)).map(|(d, _)| *d).collect();
    assert!(disputes.first().is_some_and(|d| *d < 31_060), "read from the chain and disputed soon: {disputes:?}");
}

/// Live run 44: as the test before, the loop sharing its folder with another loop. Both read the dispute in the same
/// moment; the other moved the lie's statement's file to `spent/` first, so the act the shared place kept names no file
/// there (here: the loop runs to 31,030, and its place's act of the dispute is then written as the other's save left
/// it). At 31,060 the node sets the two blocks aside and accepts the lie alone again. The undo of the dispute brings the
/// statement back by the outpoint the dispute spent; it is disputed again. Before: the statement stayed in `spent/`, and
/// nothing of it was watched again.
#[test]
fn a_reorganization_reads_the_lie_again_where_its_act_named_no_file_spent() {
    let mut m = made("reorg-shared");
    let (lie, _) = the_lie(&mut m);
    let (table, _) = outputs(&m);
    let mut mini = Mini::new("c0", 31_000, table);
    mini.cap = 9;
    mini.sends.push((31_010, lie.clone()));
    let id = lie.id();
    mini.reorgs.push((31_060, 2, Box::new(move |t: &Transaction| t.id() == id)));
    let st = Rc::new(RefCell::new(Shared { daa: 31_000, end: 31_030, mini: Some(mini), ..Default::default() }));
    let feed = format!("{}={}", m.market, m.feed);
    let args: Vec<String> = ["executor", "run", "--dir", &m.w, "--watch-for", &m.a, "--listen", "--node", "ws://fake:1", "--feed-log", &feed, "--bond-max", "20", "--scripts", &m.lib, "--funder", &m.c, "--out-dir", &m.w, "--submit"].iter().map(|s| s.to_string()).collect();
    run_args(args.clone(), st.clone()).unwrap();
    let w = std::path::Path::new(&m.w);
    assert!(w.join("spent").join("position.json").is_file(), "the lie read: the position spent");
    let cur = w.join("watch-place.json");
    let mut v: Value = serde_json::from_str(&std::fs::read_to_string(&cur).unwrap()).unwrap();
    let mut named = 0;
    for a in v["acts"].as_array_mut().unwrap() {
        if a["ins"].as_array().is_some_and(|i| i.iter().any(|o| o["txid"] == id.to_string() && o["index"] == 0)) {
            named += a["spent"].as_array().map_or(0, Vec::len);
            a["spent"] = json!([]);
        }
    }
    assert_eq!(named, 1, "the dispute's act named the lie's statement");
    std::fs::write(&cur, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    st.borrow_mut().end = 31_200;
    run_args(args, st.clone()).unwrap();
    let disputes: Vec<u64> = subs_of(&st).iter().filter(|(_, t)| t.inputs.iter().any(|i| i.previous_outpoint.transaction_id == id)).map(|(d, _)| *d).collect();
    assert!(disputes.iter().any(|d| *d < 31_060) && disputes.iter().any(|d| *d >= 31_060), "disputed, then disputed again after the reorganization: {disputes:?}");
    let stmt: Vec<PathBuf> = [w.to_path_buf(), w.join("spent")].iter().flat_map(|d| std::fs::read_dir(d).unwrap().map(|e| e.unwrap().path())).filter(|p| p.to_string_lossy().ends_with("-bilateral-statement.json") && !p.to_string_lossy().contains("-disputed-")).collect();
    let landed: Vec<u64> = stmt.iter().map(|p| ObjFile::load(&p.display().to_string()).unwrap().daa.unwrap()).collect();
    assert_eq!(landed, vec![31_060], "the lie's statement back, its landing the new block's: {stmt:?}");
    assert!(w.join("spent").join("position.json").is_file() && !w.join("position.json").exists(), "the position spent by the lie, which stands");
    drop(m.h);
}

/// As the test before, but the new chain accepts neither the lie nor the dispute (the lie's block set aside and the lie
/// not accepted again: another spend of the position won, or the liar's own transaction was dropped). The dispute's
/// input is gone: it cannot land, and the loop sends no other (there is no lie to dispute); its coin stands again at the
/// funder's. The position stands again (its file back from `spent/`), the lie's statement and the dispute's object are
/// in `undone/`.
#[test]
fn a_reorganization_that_drops_the_lie_leaves_the_position_and_the_disputes_coin_standing() {
    let mut m = made("reorg-drop");
    let (lie, _) = the_lie(&mut m);
    let (table, _) = outputs(&m);
    let mut mini = Mini::new("c0", 31_000, table);
    mini.cap = 9;
    mini.sends.push((31_010, lie.clone()));
    mini.reorgs.push((31_060, 2, Box::new(|_: &Transaction| false)));
    let st = Rc::new(RefCell::new(Shared { daa: 31_000, end: 31_200, mini: Some(mini), ..Default::default() }));
    let feed = format!("{}={}", m.market, m.feed);
    let args: Vec<String> = ["executor", "run", "--dir", &m.w, "--watch-for", &m.a, "--listen", "--node", "ws://fake:1", "--feed-log", &feed, "--bond-max", "20", "--scripts", &m.lib, "--funder", &m.c, "--out-dir", &m.w, "--submit"].iter().map(|s| s.to_string()).collect();
    run_args(args, st.clone()).unwrap();
    let subs = subs_of(&st);
    let disputes: Vec<u64> = subs.iter().filter(|(_, t)| t.inputs.iter().any(|i| i.previous_outpoint.transaction_id == lie.id())).map(|(d, _)| *d).collect();
    assert!(!disputes.is_empty() && disputes.iter().all(|d| *d < 31_060), "disputed when read, and not after the lie was dropped: {disputes:?}");
    let w = std::path::Path::new(&m.w);
    assert!(w.join("position.json").is_file(), "the position stands again: back from spent/");
    let undone: Vec<String> = std::fs::read_dir(w.join("undone")).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    assert!(undone.iter().any(|n| n.ends_with("-bilateral-statement.json") && !n.contains("-disputed-")) && undone.iter().any(|n| n.ends_with("-disputed-bilateral-statement.json")), "{undone:?}");
    let left: Vec<String> = std::fs::read_dir(w).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).filter(|n| n.ends_with("-bilateral-statement.json")).collect();
    assert!(left.is_empty(), "nothing of the lie or its dispute stands in the folder: {left:?}");
    let s = st.borrow();
    let funder = p2pk_address(&kpf_cli::keys::party(&m.c, Network::Testnet10).unwrap(), Network::Testnet10);
    let coins = s.mini.as_ref().unwrap().outputs().get(&funder).cloned().unwrap_or_default();
    assert!(coins.iter().any(|e| e["outpoint"]["transactionId"] == format!("{:064x}", 0x5151u64)), "the dispute's coin stands again: {coins:?}");
    drop(s);
    drop(m.h);
}

/// The sequence of live run W3 (side B's loop, a token statement), on a node of a chain that refuses a transaction whose
/// input another spent. The lie lands at 31,010 in a block of its own; the loop reads it and disputes it in that round
/// (31,010). At `at` the node sets the lie's block and the dispute's aside and accepts both again in one block: at 31,011
/// before any round read the dispute's block (the run's case), at 31,060 after the dispute was read too. Every output
/// stands as it stood, at a new landing: nothing is undone (decision 131). The statement is spent by the dispute, read
/// at its landing (to `spent/`, the dispute's object written with the new block's landing), never disputed a second
/// time, and the rounds after owe nothing. Before the covenant index: the statement was written again and left
/// standing, its spender behind the cursor where no walk went again; it was disputed a second time (refused: its output
/// spent) and every round after alarmed and was not finished.
fn the_lie_and_the_dispute_read_again_in_one_round(m: &Made, lie: &Transaction, args: Vec<String>, stmt: &str, disputed: &str, at: u64) {
    let (table, _) = outputs(m);
    let mut mini = Mini::new("c0", 31_000, table);
    mini.cap = 9;
    mini.strict = true;
    mini.sends.push((31_010, lie.clone()));
    mini.reorgs.push((at, 2, Box::new(|_: &Transaction| true)));
    let st = Rc::new(RefCell::new(Shared { daa: 31_000, end: 31_200, mini: Some(mini), ..Default::default() }));
    run_args(args, st.clone()).unwrap();
    let id = lie.id();
    let mut disputes: Vec<(u64, String)> = subs_of(&st).iter().filter(|(_, t)| t.inputs.iter().any(|i| i.previous_outpoint.transaction_id == id && i.previous_outpoint.index == 0)).map(|(d, t)| (*d, t.id().to_string())).collect();
    disputes.dedup_by(|a, b| a.1 == b.1);
    assert_eq!(disputes.iter().map(|(d, _)| *d).collect::<Vec<_>>(), vec![31_010], "one dispute, sent in the round that read the lie (and sent again as it is while the node holds it not)");
    let live: Vec<String> = names(&m.w, stmt).into_iter().filter(|n| !n.ends_with(disputed)).collect();
    assert!(live.is_empty(), "the lie's statement read again does not stand: {live:?}");
    let s = st.borrow();
    let m2 = s.mini.as_ref().unwrap();
    assert!(m2.chain.iter().any(|(h, d, txs)| h.starts_with('x') && *d == at && txs.len() == 2), "the lie and the dispute accepted again in one block: {:?}", m2.chain.iter().map(|(h, d, t)| (h, d, t.len())).collect::<Vec<_>>());
    // (A round that finds a watched object spent asks the node for the transactions waiting at its address; one whose
    // spender it does not read asks it every round.)
    let asked: Vec<u64> = s.sent.iter().zip(&s.sent_at).filter(|(v, d)| v["method"] == "getMempoolEntriesByAddresses" && **d > at).map(|(_, d)| *d).collect();
    assert!(asked.is_empty(), "the rounds after owe nothing: a watched object spent and unread at {asked:?}");
    drop(s);
    let landing = |f: String| ObjFile::load(&f).unwrap().daa;
    let spent: Vec<String> = names(&format!("{}/spent", m.w), stmt).into_iter().filter(|n| !n.ends_with(disputed)).collect();
    assert_eq!(spent.len(), 1, "the lie's statement, spent by the dispute: {spent:?}");
    let undone: Vec<String> = names(&format!("{}/undone", m.w), stmt);
    assert!(undone.is_empty(), "nothing undone: {undone:?}");
    let pointed = names(&m.w, disputed);
    assert_eq!(pointed.len(), 1, "the loop's dispute stands: {pointed:?}");
    assert_eq!(landing(format!("{}/{}", m.w, pointed[0])), Some(at), "with the new block's landing");
}

/// `the_lie_and_the_dispute_read_again_in_one_round`, of the 183 form's statement (`made`'s world, the delegate of A).
#[test]
fn a_reorganization_that_accepts_the_lie_and_the_loops_dispute_again_reads_both_in_one_round() {
    let mut m = made("reorg-both");
    let (lie, _) = the_lie(&mut m);
    let feed = format!("{}={}", m.market, m.feed);
    let args: Vec<String> = ["executor", "run", "--dir", &m.w, "--watch-for", &m.a, "--listen", "--node", "ws://fake:1", "--feed-log", &feed, "--bond-max", "20", "--scripts", &m.lib, "--funder", &m.c, "--out-dir", &m.w, "--submit"].iter().map(|s| s.to_string()).collect();
    the_lie_and_the_dispute_read_again_in_one_round(&m, &lie, args, "-bilateral-statement.json", "-disputed-bilateral-statement.json", 31_011);
    drop(m.h);
}

/// As the test before, the two blocks set aside at 31,060, after the loop read the dispute: the dispute's object, which
/// stands, is written its new landing.
#[test]
fn a_reorganization_of_the_lie_and_the_loops_dispute_read_reads_both_again_in_one_round() {
    let mut m = made("reorg-both-read");
    let (lie, _) = the_lie(&mut m);
    let feed = format!("{}={}", m.market, m.feed);
    let args: Vec<String> = ["executor", "run", "--dir", &m.w, "--watch-for", &m.a, "--listen", "--node", "ws://fake:1", "--feed-log", &feed, "--bond-max", "20", "--scripts", &m.lib, "--funder", &m.c, "--out-dir", &m.w, "--submit"].iter().map(|s| s.to_string()).collect();
    the_lie_and_the_dispute_read_again_in_one_round(&m, &lie, args, "-bilateral-statement.json", "-disputed-bilateral-statement.json", 31_060);
    drop(m.h);
}

/// `the_lie_and_the_dispute_read_again_in_one_round`, of a token statement, as live run W3 had it: B's liquidation of A
/// stating A's tokens at 0.1 KAS where their log reads 0.5, judged and disputed by A's loop (`--keys`, `--jobs
/// keep,watch`) at its token price (point 4).
#[test]
fn a_reorganization_that_accepts_a_token_lie_and_the_loops_dispute_again_reads_both_in_one_round() {
    let (mut m, tm, tfeed) = token_made("reorg-both-token");
    let st = m.h.obj(&m.lib, "script-KpfBiStateToken", 30_050);
    let funder = m.h.p("funder.key.json");
    let (dd, out) = m.h.build_at(&funder, 31_000, &["position", "liquidate", "--position", &m.position, "--side", "a", "--price", "6", "--token-price", "0.1", "--t0", "31000", "--key", &m.b, "--script", &st]);
    assert!(out.contains("the token counts 7 KAS"), "{out}");
    let lie = tx_in(&dd);
    let (fm, ft) = (format!("{}={}", m.market, m.feed), format!("{tm}={tfeed}"));
    let args: Vec<String> = ["executor", "run", "--dir", &m.w, "--keys", &m.a, "--jobs", "keep,watch", "--listen", "--node", "ws://fake:1", "--feed-log", &fm, "--feed-log", &ft, "--bond-max", "1000", "--scripts", &m.lib, "--funder", &m.c, "--out-dir", &m.w, "--submit"].iter().map(|s| s.to_string()).collect();
    the_lie_and_the_dispute_read_again_in_one_round(&m, &lie, args, "-token-statement.json", "-disputed-token-statement.json", 31_011);
    drop(m.h);
}

/// As the test before, but the block that takes the two blocks' place accepts the lie alone: the loop's dispute, sent at
/// 31,010 and never read, is dropped (in no block, and not waiting at the node). The round of 31,011 reads the lie again;
/// nothing spends its statement. The loop's dispute is not lost: what it spends stands again, so it is sent again as it
/// is (the same transaction), lands, and is read as the statement's spender in the round its landing wakes; the
/// statement is disputed by no other transaction, and nothing is owed after.
#[test]
fn a_reorganization_that_drops_the_loops_dispute_alone_sends_it_again() {
    let (mut m, tm, tfeed) = token_made("reorg-drop-dispute");
    let st = m.h.obj(&m.lib, "script-KpfBiStateToken", 30_050);
    let funder = m.h.p("funder.key.json");
    let (dd, _) = m.h.build_at(&funder, 31_000, &["position", "liquidate", "--position", &m.position, "--side", "a", "--price", "6", "--token-price", "0.1", "--t0", "31000", "--key", &m.b, "--script", &st]);
    let lie = tx_in(&dd);
    let (fm, ft) = (format!("{}={}", m.market, m.feed), format!("{tm}={tfeed}"));
    let args: Vec<String> = ["executor", "run", "--dir", &m.w, "--keys", &m.a, "--jobs", "keep,watch", "--listen", "--node", "ws://fake:1", "--feed-log", &fm, "--feed-log", &ft, "--bond-max", "1000", "--scripts", &m.lib, "--funder", &m.c, "--out-dir", &m.w, "--submit"].iter().map(|s| s.to_string()).collect();
    let (table, _) = outputs(&m);
    let mut mini = Mini::new("c0", 31_000, table);
    mini.cap = 9;
    mini.strict = true;
    mini.sends.push((31_010, lie.clone()));
    let id = lie.id();
    mini.reorgs.push((31_011, 2, Box::new(move |t: &Transaction| t.id() == id)));
    let st = Rc::new(RefCell::new(Shared { daa: 31_000, end: 31_200, mini: Some(mini), ..Default::default() }));
    run_args(args, st.clone()).unwrap();
    let mut disputes: Vec<String> = subs_of(&st).iter().filter(|(_, t)| t.inputs.iter().any(|i| i.previous_outpoint.transaction_id == id && i.previous_outpoint.index == 0)).map(|(_, t)| t.id().to_string()).collect();
    disputes.dedup();
    assert_eq!(disputes.len(), 1, "one dispute, sent again as it is: {disputes:?}");
    let s = st.borrow();
    let m2 = s.mini.as_ref().unwrap();
    let landed: Vec<u64> = m2.chain.iter().filter(|(_, _, txs)| txs.iter().any(|t| t.id().to_string() == disputes[0])).map(|(_, d, _)| *d).collect();
    assert!(landed.len() == 1 && landed[0] > 31_011, "the dispute lands after the reorganization: {landed:?}");
    let asked: Vec<u64> = s.sent.iter().zip(&s.sent_at).filter(|(v, d)| v["method"] == "getMempoolEntriesByAddresses" && **d > landed[0] + 1).map(|(_, d)| *d).collect();
    assert!(asked.is_empty(), "nothing owed once its landing was read: {asked:?}");
    drop(s);
    let (stmt, disputed) = ("-token-statement.json", "-disputed-token-statement.json");
    assert!(names(&m.w, stmt).iter().all(|n| n.ends_with(disputed)), "the statement does not stand: {:?}", names(&m.w, stmt));
    let pointed = names(&m.w, disputed);
    assert_eq!(pointed.len(), 1, "the dispute stands: {pointed:?}");
    assert_eq!(ObjFile::load(&format!("{}/{}", m.w, pointed[0])).unwrap().daa, Some(landed[0]), "with its landing");
    drop(m.h);
}

/// A position of A (long 10 at 10) and B, margins of 20 KAS and a dispute period of 600 (`token_loop_cli.rs`'s world),
/// with 100 of A's tokens in A's margin (a cap of 0.5 KAS, a haircut of 30 %): the token position in the watch's folder
/// (`position`), the market's log reading 6 at 31,000 (`feed`), the funder C's. Also the token's market and its log,
/// reading 0.5 at 31,000.
fn token_made(tag: &str) -> (Made, String, String) {
    let mut h = H::new(tag);
    let (funder, a, b, c) = (h.key("funder"), h.key("a"), h.key("b"), h.key("c"));
    let genesis = h.p("committee.json");
    h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &genesis]);
    let market = h.market("1", FEED, &genesis, &[]);
    let lib = h.lib(&funder, 4);
    let place = h.obj(&lib.dir, "script-KpfOrderPlace", 30_050);
    let (d, _) = h.build(&a, &["order", "place", "--lib-unchecked", "--direction", "long", "--market", &market, "--units", "10", "--price", "10", "--margin", "20", "--dispute-period", "600", "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &place]);
    let long = h.obj(&d, "bilateral-order", 30_100);
    let place = h.obj(&d, "script-KpfOrderPlace", 30_100);
    let (d, _) = h.build(&b, &["order", "place", "--lib-unchecked", "--direction", "short", "--market", &market, "--units", "10", "--price", "10", "--margin", "20", "--dispute-period", "600", "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &place]);
    let short = h.obj(&d, "bilateral-order", 30_200);
    let mat = h.obj(&lib.dir, "script-KpfOrderMatch", 30_050);
    let (d, _) = h.build(&funder, &["order", "match", "--long", &long, "--short", &short, "--script", &mat, "--daa", "30500"]);
    let pos = h.obj(&d, "bilateral-position", 30_600);
    // (A's tokens: an output of KOB's reference program, 150 units to A's key.)
    let k = kpf_cli::keys::load(std::path::Path::new(&a)).unwrap();
    let tokens = h.p("tokens.json");
    let f = ObjFile { op: kaspa_consensus_core::tx::TransactionOutpoint { transaction_id: kaspa_consensus_core::tx::TransactionId::from_bytes([0x7d; 32]), index: 0 }, amount: KAS, daa: Some(30_000), covenant_id: kaspa_consensus_core::Hash::from_bytes([0x7c; 32]), redeem: kpf_protocol::kob::TokenState::p2pk(150, k.public, kaspa_consensus_core::Hash::from_bytes([0; 32])).redeem() };
    std::fs::write(&tokens, serde_json::to_string_pretty(&f.to_json(Network::Testnet10)).unwrap()).unwrap();
    let s = h.obj(&lib.dir, "script-KpfBiDepositToken", 30_050);
    let (d, _) = h.build(&funder, &["position", "deposit-token", "--position", &pos, "--tokens", &tokens, "--amount", "100", "--cap", "0.5", "--haircut", "3000", "--depth", "1000", "--key", &a, "--key", &b, "--script", &s]);
    let tp = h.obj(&d, "token-position", 30_700);
    let v: Value = serde_json::from_str(&std::fs::read_to_string(&tp).unwrap()).unwrap();
    let kpf_protocol::token::TokenObj::Position(t) = kpf_protocol::token::TokenObj::decode(&kpf_protocol::error::from_hex(v["token"].as_str().unwrap()).unwrap()).unwrap() else { panic!("a token position") };
    let tm = kpf_protocol::error::to_hex(&t.tl.market);
    let w = h.p("watch");
    std::fs::create_dir_all(&w).unwrap();
    let position = format!("{w}/token-position.json");
    std::fs::copy(&tp, &position).unwrap();
    let feed = h.p("feed.log");
    std::fs::write(&feed, format!("{}\n", json!({"tick": 31000, "t": 1_700_000_000_000u64, "p": 6}))).unwrap();
    let tfeed = h.p("token.log");
    std::fs::write(&tfeed, format!("{}\n", json!({"tick": 31000, "t": 1_700_000_000_000u64, "p": 0.5}))).unwrap();
    (Made { h, w, a, b, c, market, feed, lib: lib.dir, genesis: lib.genesis, registry: lib.registry, position }, tm, tfeed)
}

/// The registry's folder kept on the loop's connection (`--sync-dir`) is read after the watched keys' duties
/// (docs/LIVE-36.md, "The chain followed as the reference follows it", the third point): B's lie lands at 31,030, and
/// the round its notification wakes disputes it before that round's listing of the registry (`getUtxosByCovenantIds`
/// of the library's and the registry's ids). The folder is read at the node's present each round (decision 129).
#[test]
fn the_registrys_folder_is_read_after_the_duties() {
    let mut m = made("backlog");
    let (lie, _) = the_lie(&mut m);
    let (table, _) = outputs(&m);
    let mut mini = Mini::new("r0", 31_000, table);
    mini.cap = 9;
    mini.sends.push((31_030, lie.clone()));
    let d2 = m.h.p("registry");
    std::fs::create_dir_all(&d2).unwrap();
    let st = Rc::new(RefCell::new(Shared { daa: 31_000, end: 31_200, mini: Some(mini), ..Default::default() }));
    let feed = format!("{}={}", m.market, m.feed);
    let args: Vec<String> = ["executor", "run", "--dir", &m.w, "--watch-for", &m.a, "--listen", "--node", "ws://fake:1", "--feed-log", &feed, "--bond-max", "20", "--scripts", &m.lib, "--funder", &m.c, "--out-dir", &m.w, "--submit", "--sync-dir", &d2, "--sync-registry", &m.registry, "--lib", &m.genesis].iter().map(|s| s.to_string()).collect();
    run_args(args, st.clone()).unwrap();
    let s = st.borrow();
    let registry: Vec<(usize, u64)> = s.sent.iter().zip(&s.sent_at).enumerate().filter(|(_, (v, _))| v["method"] == "getUtxosByCovenantIds" && v["params"]["covenantIds"].as_array().is_some_and(|a| a.len() == 2)).map(|(i, (_, d))| (i, *d)).collect();
    assert!(!registry.is_empty(), "the registry's folder read on the loop's connection");
    let dispute = s.sent.iter().position(|v| v["method"] == "submitTransaction" && kpf_protocol::tx::tx_from_rpc_json(&v["params"]["transaction"]).unwrap().inputs.iter().any(|i| i.previous_outpoint.transaction_id == lie.id())).expect("the lie disputed");
    let at = s.sent_at[dispute];
    assert!(at >= 31_030 && at < 31_040, "disputed in the round its landing woke: {at}");
    let first_after = registry.iter().find(|(_, d)| *d >= at).map(|(i, _)| *i).expect("the registry read after");
    assert!(dispute < first_after, "the dispute before the registry's listing of that round");
    let place: Value = serde_json::from_str(&std::fs::read_to_string(format!("{d2}/place.json")).unwrap()).unwrap();
    assert!(place["seen"].as_u64().is_some_and(|d| d >= 31_030), "the registry's folder read at the present: {place}");
    drop(s);
    drop(m.h);
}

/// Live run 36, second part: A's resting short order, B's crossing long order and the match of the two, built at the
/// command line as one chain (each spends the copies and anchors the one before wrote); the node's outputs before them
/// (the library's and the registry's genesis, with their scripts); a delegate of A that keeps the Indexer's folder on
/// its connection, with the market's file in its `--feed-log`.
struct Crossing {
    h: H,
    w: String,
    d2: String,
    a: String,
    c: String,
    market: String,
    feed: String,
    genesis: String,
    registry: String,
    resting: Transaction,
    crossing: Transaction,
    matched: Transaction,
    position: String,
    base: BTreeMap<String, Vec<Value>>,
    /// An address the Indexer's folder lists (the copy of `KpfOrderMatch`): a change of it wakes a round.
    wake: String,
}

fn tx_at(f: &str) -> Transaction {
    let v: Value = serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap();
    kpf_protocol::tx::tx_from_rpc_json(&v["transaction"]).unwrap()
}

/// The outputs under a covenant that stand after `txs`, by address, as a node lists them (with their scripts).
fn standing(txs: &[(Transaction, u64)]) -> BTreeMap<String, Vec<Value>> {
    let mut set: BTreeMap<(String, u32), (String, Value)> = BTreeMap::new();
    for (t, daa) in txs {
        for i in &t.inputs {
            set.remove(&(i.previous_outpoint.transaction_id.to_string(), i.previous_outpoint.index));
        }
        for (k, o) in t.outputs.iter().enumerate() {
            let Some(c) = o.covenant else { continue };
            let at = spk_address(&o.script_public_key, Network::Testnet10).expect("an address");
            let e = json!({"address": at, "outpoint": {"transactionId": t.id().to_string(), "index": k}, "utxoEntry": {"amount": o.value, "blockDaaScore": daa, "covenantId": c.covenant_id.to_string(), "scriptPublicKey": kpf_protocol::tx::spk_hex(&o.script_public_key)}});
            set.insert((t.id().to_string(), k as u32), (at, e));
        }
    }
    let mut out: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    for (_, (at, e)) in set {
        out.entry(at).or_default().push(e);
    }
    out
}

fn crossing(tag: &str) -> Crossing {
    let mut h = H::new(tag);
    let (funder, a, b, c) = (h.key("funder"), h.key("a"), h.key("b"), h.key("c"));
    let committee = h.p("committee.json");
    h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &committee]);
    let market = h.market("1", FEED, &committee, &[]);
    let lib = h.lib(&funder, 4);
    let place = h.obj(&lib.dir, "script-KpfOrderPlace", 30_050);
    let mat = h.obj(&lib.dir, "script-KpfOrderMatch", 30_050);
    let (dd, _) = h.build(&a, &["order", "place", "--lib-unchecked", "--direction", "short", "--market", &market, "--units", "10", "--price", "10", "--margin", "20", "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &place]);
    let resting = tx_in(&dd);
    let rest_file = h.obj(&dd, "bilateral-order", 31_010);
    let place2 = h.obj(&dd, "script-KpfOrderPlace", 31_010);
    let (dd, _) = h.build(&b, &["order", "place", "--lib-unchecked", "--direction", "long", "--market", &market, "--units", "10", "--price", "10", "--margin", "20", "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &place2]);
    let crossing = tx_in(&dd);
    let cross_file = h.obj(&dd, "bilateral-order", 31_050);
    let (dd, _) = h.build(&funder, &["order", "match", "--long", &cross_file, "--short", &rest_file, "--script", &mat, "--price", "10", "--daa", "30500"]);
    let matched = tx_in(&dd);
    let position = h.obj(&dd, "bilateral-position", 31_050);
    let base = standing(&[(tx_at(&lib.genesis), 30_050), (tx_at(&lib.registry), 30_050)]);
    let wake = p2sh_address(&ObjFile::load(&mat).unwrap().redeem, Network::Testnet10);
    let w = h.p("watch");
    std::fs::create_dir_all(&w).unwrap();
    let feed = h.p("feed.log");
    std::fs::write(&feed, format!("{}\n", json!({"tick": 31000, "t": 1_700_000_000_000u64, "p": 10}))).unwrap();
    let d2 = h.p("registry");
    Crossing { h, w, d2, a, c, market, feed, genesis: lib.genesis, registry: lib.registry, resting, crossing, matched, position, base, wake }
}

/// The delegate of A, listening, with the Indexer's folder on its connection.
fn delegate_args(x: &mut Crossing) -> Vec<String> {
    let coins = x.h.funding_at(1_000, 30_000);
    let feed = format!("{}={}", x.market, x.feed);
    ["executor", "run", "--dir", &x.w, "--watch-for", &x.a, "--listen", "--node", "ws://fake:1", "--sync-dir", &x.d2, "--sync-registry", &x.registry, "--lib", &x.genesis, "--bond-max", "1", "--feed-log", &feed, "--funder", &x.c, "--funding", &coins, "--out-dir", &x.w].iter().map(|s| s.to_string()).collect()
}

fn names(dir: &str, end: &str) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir).map(|rd| rd.map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).filter(|n| n.ends_with(end)).collect()).unwrap_or_default();
    v.sort();
    v
}

/// What both tests below end with: the match read, its position made in the Indexer's folder (both orders spent, one
/// trade), nothing in `gone/`, the resting order's file with its terms (the market of `--feed-log`), and the position
/// learnt by the delegate (its "newly watched").
fn the_match_is_read_and_learnt(x: &Crossing) {
    let d2 = &x.d2;
    let made: Vec<String> = names(d2, "-bilateral-position.json");
    assert_eq!(made.len(), 1, "the match's position made in the Indexer's folder: {made:?}");
    let redeem = |f: &str| ObjFile::load(f).unwrap().redeem;
    assert_eq!(redeem(&format!("{d2}/{}", made[0])), redeem(&x.position), "the match's own position");
    assert!(names(&format!("{d2}/gone"), ".json").is_empty(), "nothing put aside: {:?}", names(&format!("{d2}/gone"), ".json"));
    assert!(names(d2, "-bilateral-order.json").is_empty(), "both orders used up");
    let spent = names(&format!("{d2}/spent"), "-bilateral-order.json");
    assert_eq!(spent.len(), 2, "both orders spent: {spent:?}");
    let resting = spent.iter().find(|n| n.starts_with(&x.resting.id().to_string()[..8])).expect("the resting order read");
    let v: Value = serde_json::from_str(&std::fs::read_to_string(format!("{d2}/spent/{resting}")).unwrap()).unwrap();
    assert!(v.get("template").is_some(), "the resting order's terms, of the market of --feed-log");
    let trades = std::fs::read_to_string(format!("{d2}/trades.jsonl")).unwrap();
    assert_eq!(trades.lines().count(), 1, "{trades}");
    let learnt = names(&x.w, "-bilateral-position.json");
    assert_eq!(learnt.len(), 1, "the delegate of A learnt the position: {learnt:?}");
    assert_eq!(redeem(&format!("{}/{}", x.w, learnt[0])), redeem(&x.position));
    let cur: Value = serde_json::from_str(&std::fs::read_to_string(format!("{d2}/place.json")).unwrap()).unwrap();
    assert!(cur.get("owed").is_none(), "nothing owed at the end: {}", cur["owed"]);
}

/// Live run 36, second part, its own sequence, on the covenant index. A's resting order lands at 31,010 and the Indexer
/// reads it. At 31,050 B's crossing order and the match land between two lists of one round (the loop's own and the
/// registry's folder's). At 31,053 the node sets the four newest blocks aside (three empty ones and the
/// match's) and accepts both again in one block: the outputs stand as they stood at a new landing, nothing is undone,
/// the match is read at its landing and makes the position; the delegate learns it.
#[test]
fn a_match_that_lands_between_the_chain_and_the_list_is_read_and_learnt() {
    let mut x = crossing("between");
    let args = delegate_args(&mut x);
    let mut mini = Mini::new("c0", 31_000, x.base.clone());
    mini.sends.push((31_010, x.resting.clone()));
    mini.empty = vec![31_030, 31_040, 31_045];
    mini.between = Some((31_050, vec![x.crossing.clone(), x.matched.clone()]));
    mini.reorgs.push((31_053, 4, Box::new(|_: &Transaction| true)));
    let st = Rc::new(RefCell::new(Shared { daa: 31_000, end: 31_150, mini: Some(mini), touch: vec![(31_050, x.wake.clone())], ..Default::default() }));
    run_args(args, st.clone()).unwrap();
    let s = st.borrow();
    let m = s.mini.as_ref().unwrap();
    assert!(m.between.is_none(), "the two landed between two lists");
    drop(s);
    the_match_is_read_and_learnt(&x);
    drop(x.h);
}

/// As the test before, with the list ahead of what the node gives by several blocks: from 31,040 to 31,090 the node
/// gives no transaction of the blocks landed from 31,040 (five: two empty, the crossing order's, the match's, one
/// empty), and its list shows their outputs. The rounds the landings and the retries wake (at least three) owe the
/// match and read on; nothing goes to `gone/`; the first round after 31,090 reads all and makes the position.
#[test]
fn a_list_ahead_of_the_chain_for_rounds_in_a_row_puts_nothing_aside() {
    let mut x = crossing("ahead");
    let args = delegate_args(&mut x);
    let mut mini = Mini::new("c0", 31_000, x.base.clone());
    mini.sends.push((31_010, x.resting.clone()));
    mini.sends.push((31_045, x.crossing.clone()));
    mini.sends.push((31_048, x.matched.clone()));
    mini.empty = vec![31_041, 31_042, 31_060];
    mini.ahead = Some((31_040, 31_090));
    let st = Rc::new(RefCell::new(Shared { daa: 31_000, end: 31_250, mini: Some(mini), ..Default::default() }));
    run_args(args, st.clone()).unwrap();
    let s = st.borrow();
    let hidden = s.sent.iter().zip(&s.sent_at).filter(|(v, d)| v["method"] == "getTransactionsByAcceptingBlock" && **d >= 31_045 && **d < 31_090).count();
    assert!(hidden >= 3, "three readings or more while the list was ahead: {hidden}");
    drop(s);
    the_match_is_read_and_learnt(&x);
    drop(x.h);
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
        let dir = std::env::temp_dir().join(format!("kpf-listen-cli-{tag}-{}", std::process::id()));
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
    fn market(&mut self, tag: &str, feed_text: &str, genesis: &str, more: &[&str]) -> String {
        let feed = self.p(&format!("feed{tag}.txt"));
        std::fs::write(&feed, feed_text).unwrap();
        let market = self.p(&format!("market{tag}.json"));
        let mut args = vec!["market", "create", "--committee", genesis, "--feed", &feed, "--out", &market];
        args.extend_from_slice(more);
        self.ok(&args);
        market
    }
    fn lib(&mut self, funder: &str, anchors: usize) -> Lib {
        let n = anchors.to_string();
        let (dir, out) = self.build(funder, &["library", "create", "--form", "bilateral", "--anchors", &n]);
        let txs: Vec<String> = out.lines().filter_map(|l| l.strip_prefix("written: ")).filter(|f| f.ends_with("-tx.json")).map(String::from).collect();
        let anchors_files = self.objs(&dir, "bilateral-anchor", 30_050);
        assert_eq!(anchors_files.len(), anchors);
        Lib { dir, genesis: txs[0].clone(), registry: txs[1].clone(), anchors: anchors_files }
    }
    fn funding_at(&mut self, kas: u64, daa: u64) -> String {
        self.n += 1;
        let txid = format!("{:064x}", 0x736_0000u64 + self.n as u64);
        let path = self.p(&format!("funding-{}.json", self.n));
        std::fs::write(&path, serde_json::to_string(&json!([{ "txid": txid, "index": 0, "amount": kas * KAS, "daa": daa }])).unwrap()).unwrap();
        path
    }
    fn build(&mut self, funder: &str, args: &[&str]) -> (String, String) {
        self.build_at(funder, 0, args)
    }
    fn build_at(&mut self, funder: &str, daa: u64, args: &[&str]) -> (String, String) {
        let fund = self.funding_at(100_000, daa);
        self.n += 1;
        let out = self.p(&format!("out{}", self.n));
        let mut a: Vec<&str> = args.to_vec();
        a.extend(["--funder", funder, "--funding", &fund, "--out-dir", &out]);
        let (ok, stdout, stderr) = self.run(&a);
        assert!(ok, "kpf {args:?} failed:\n{stderr}\n{stdout}");
        (format!("{out}/dry-run"), stdout)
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
