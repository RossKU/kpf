//! The Indexer of a bilateral registry keeps the option objects (docs/DESIGN-OPTIONS.md, decisions 49 to 55): `registry
//! sync` reads a series' orders, their match, a statement on the option position, its dispute, the answer of its price
//! by the day note, a close at the day and its apply from the chain, as it reads the futures objects, and a
//! reorganization that takes the apply out undoes the close's line.
//!
//! The chain, built at the command line (dry runs), each transaction spending the copies the one before wrote: A's order
//! to hold a call (12 units at 0.5 KAS) and B's to write it (10 units), placed through two anchors; their match, A's
//! order resting with 2 units; at the day B closes stating 12 KAS, A disputes the price and the day note of 11 answers it
//! WRONG (the position again, the note written again); A closes at 11, applied after its period. Run in this process
//! against a node of a script (`node::set_test_wire`): no socket is opened, no node is used.

use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::process::Command;
use std::rc::Rc;
use std::time::Duration;

use kaspa_consensus_core::tx::{Transaction, TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_cli::node::{load_reset, set_test_wire, Wire};
use kpf_protocol::committee::DayNote;
use kpf_protocol::committee_build::CObj;
use kpf_protocol::error::{from_hex, to_hex};
use kpf_protocol::network::{spk_address, Network};
use kpf_protocol::option_stmt::OptionObj;
use kpf_protocol::options::Series;
use serde_json::{json, Value};

const KAS: u64 = 100_000_000;

struct Shared {
    daa: u64,
    end: u64,
    sink: String,
    outputs: BTreeMap<String, Vec<Value>>,
    chain: BTreeMap<String, Value>,
    blocks: BTreeMap<String, Value>,
}

struct FakeNode {
    st: Rc<RefCell<Shared>>,
    incoming: VecDeque<String>,
}

impl Wire for FakeNode {
    fn send(&mut self, text: &str) -> Result<(), String> {
        let v: Value = serde_json::from_str(text).unwrap();
        let st = self.st.borrow();
        let p = match v["method"].as_str().unwrap() {
            "getBlockDagInfo" => json!({"network": "testnet-10", "virtualDaaScore": st.daa, "sink": st.sink}),
            "getSinkBlueScore" => json!({"blueScore": st.daa}),
            "getUtxosByAddresses" => {
                let mut entries = vec![];
                for a in v["params"]["addresses"].as_array().unwrap() {
                    entries.extend(st.outputs.get(a.as_str().unwrap()).cloned().unwrap_or_default());
                }
                json!({ "entries": entries })
            }
            "subscribe" | "unsubscribe" => json!({"id": 1}),
            "getMempoolEntriesByAddresses" => json!({"entries": []}),
            "getUtxosByCovenantIds" => kpf_cli::node::fake::under(&st.outputs.values().flatten().cloned().collect::<Vec<_>>(), &v["params"]),
            "getTransactionsByAcceptingBlock" => {
                let txs = kpf_cli::node::fake::txs_of_blocks(&st.blocks);
                let refs: Vec<(u64, &kaspa_consensus_core::tx::Transaction)> = txs.iter().map(|(d, t)| (*d, t)).collect();
                match kpf_cli::node::fake::accepted(&refs, &st.outputs.values().flatten().cloned().collect::<Vec<_>>(), &v["params"]) {
                    Ok(p) => p,
                    Err(x) => {
                        self.incoming.push_back(json!({"id": v["id"], "error": {"message": x}}).to_string());
                        return Ok(());
                    }
                }
            }
            "getVirtualChainFromBlock" => st.chain.get(v["params"]["startHash"].as_str().unwrap()).cloned().unwrap_or_else(|| json!({"acceptedTransactionIds": [], "addedChainBlockHashes": [], "removedChainBlockHashes": []})),
            "getBlock" => {
                let h = v["params"]["hash"].as_str().unwrap();
                st.blocks.get(h).cloned().unwrap_or_else(|| json!({"block": {"header": {"daaScore": 0}, "verboseData": {"mergeSetBluesHashes": [], "mergeSetRedsHashes": []}, "hash": h}}))
            }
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
        Ok(Some(json!({"method": "virtualDaaScoreChangedNotification", "params": {"VirtualDaaScoreChanged": {"virtualDaaScore": st.daa}}}).to_string()))
    }
}

/// A chain answer: the blocks it added, each with the transactions it accepted, and the blocks it removed.
fn answer(added: &[(&str, &[Transaction])], removed: &[&str]) -> Value {
    json!({
        "removedChainBlockHashes": removed,
        "addedChainBlockHashes": added.iter().map(|(h, _)| *h).collect::<Vec<_>>(),
        "acceptedTransactionIds": added.iter().map(|(h, t)| json!({"acceptingBlockHash": h, "acceptedTransactionIds": t.iter().map(|x| x.id().to_string()).collect::<Vec<_>>()})).collect::<Vec<_>>(),
    })
}

fn block(blocks: &mut BTreeMap<String, Value>, c: &str, daa: u64, txs: &[Transaction]) {
    let bodies: Vec<Value> = txs
        .iter()
        .map(|t| {
            let mut v = kpf_protocol::tx::rpc_json(t);
            v["verboseData"] = json!({ "transactionId": t.id().to_string() });
            v
        })
        .collect();
    blocks.insert(c.to_string(), json!({"block": {"header": {"daaScore": daa}, "verboseData": {"mergeSetBluesHashes": [format!("m-{c}")], "mergeSetRedsHashes": []}}}));
    blocks.insert(format!("m-{c}"), json!({"block": {"transactions": bodies}}));
}

fn run_args(args: Vec<String>, st: Rc<RefCell<Shared>>) -> Result<(), String> {
    load_reset();
    let s = st.clone();
    set_test_wire(Some(Box::new(move |_| Ok(Box::new(FakeNode { st: s.clone(), incoming: VecDeque::new() }) as Box<dyn Wire>))));
    let r = kpf_cli::run(&args);
    set_test_wire(None);
    kpf_cli::node::WsTransport::forget();
    r
}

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

fn tx_in(dir: &str) -> Transaction {
    let f = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).find(|p| p.to_string_lossy().ends_with("-tx.json")).expect("a transaction's file");
    kpf_protocol::tx::tx_from_rpc_json(&read(&f.display().to_string())["transaction"]).unwrap()
}

fn files(dir: &str, kind: &str) -> Vec<String> {
    let want = format!("-{kind}.json");
    let mut v: Vec<String> = std::fs::read_dir(dir).map(|rd| rd.map(|e| e.unwrap().path().display().to_string()).filter(|p| p.ends_with(&want)).collect()).unwrap_or_default();
    v.sort();
    v
}

fn read(f: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap()
}

fn lines(f: &str) -> Vec<Value> {
    std::fs::read_to_string(f).unwrap_or_default().lines().map(|l| serde_json::from_str(l).unwrap()).collect()
}

/// The chain as the node holds it: its transactions with their landings, its chain blocks `c1`, `c2`, ... and, from
/// each, the answer that adds every block after it.
struct Chain {
    txs: Vec<(Transaction, u64)>,
    chain: BTreeMap<String, Value>,
    blocks: BTreeMap<String, Value>,
    accepted: Vec<Vec<Transaction>>,
    k: usize,
}

impl Chain {
    fn block(&mut self, daa: u64, txs: Vec<Transaction>) {
        self.k += 1;
        let next = format!("c{}", self.k);
        block(&mut self.blocks, &next, daa, &txs);
        self.txs.extend(txs.iter().map(|t| (t.clone(), daa)));
        self.accepted.push(txs);
        for from in 0..self.k {
            let names: Vec<String> = (from + 1..=self.k).map(|j| format!("c{j}")).collect();
            let added: Vec<(&str, &[Transaction])> = names.iter().zip(&self.accepted[from..]).map(|(n, t)| (n.as_str(), t.as_slice())).collect();
            self.chain.insert(format!("c{from}"), answer(&added, &[]));
        }
    }

    /// The node at `daa`, its sink the newest block, listing what stands.
    fn node(&self, daa: u64) -> Rc<RefCell<Shared>> {
        Rc::new(RefCell::new(Shared { daa, end: daa + 1, sink: format!("c{}", self.k), outputs: standing(&self.txs), chain: self.chain.clone(), blocks: self.blocks.clone() }))
    }
}

fn unrebuilt(d: &str) -> Vec<Value> {
    read(&format!("{d}/place.json")).get("unrebuilt").and_then(Value::as_array).cloned().unwrap_or_default()
}

/// The day note of the position's option leg at `price` (a band of that price alone, a spread of 10 bp), under the
/// committee's id, as `day write` writes its file (at an outpoint of no transaction the Indexer reads).
fn day_note(pos: &str, price: i64, path: &str, daa: u64) -> (String, DayNote) {
    let OptionObj::Position(p) = OptionObj::decode(&from_hex(read(pos)["option"].as_str().unwrap()).unwrap()).unwrap() else { panic!("an option position") };
    let l = p.legs[0];
    let note = DayNote { committee: l.committee, market: l.market, day: l.day, price, spread: 10, lo: price, hi: price };
    let mut b = [0u8; 32];
    b[..8].copy_from_slice(&(price as u64).to_le_bytes());
    b[31] = 0xd8;
    let f = kpf_cli::files::ObjFile { op: TransactionOutpoint { transaction_id: TransactionId::from_bytes(b), index: 0 }, amount: KAS, daa: Some(daa), covenant_id: Hash::from_bytes(l.committee), redeem: CObj::DayNote(note).redeem() };
    let mut v = f.to_json(Network::Testnet10);
    v["kind"] = json!("day note");
    v["dayNote"] = json!({ "committee": to_hex(&l.committee), "market": to_hex(&l.market), "day": l.day, "price": price, "spread": 10, "lo": price, "hi": price });
    std::fs::write(path, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    (path.to_string(), note)
}

#[test]
fn the_indexer_keeps_an_option_from_its_orders_to_its_close() {
    let mut h = H::new("opt-indexer");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let genesis = h.p("committee.json");
    h.build(&funder, &["committee", "create", "--days", "--daa", "30000", "--out", &genesis]);
    let feed = h.p("feed.txt");
    std::fs::write(&feed, FEED).unwrap();
    let market = h.p("market.json");
    h.ok(&["market", "create", "--committee", &genesis, "--feed", &feed, "--out", &market]);
    let lib = h.lib(&funder, 4, &["--no-copies"]);
    let sf = h.p("series.json");
    h.ok(&["series", "create", "--market", &market, "--kind", "call", "--strike", "10", "--next-day", "40000", "--out", &sf]);
    let series = kpf_cli::series_cmds::series_from(&sf).unwrap();
    let day = series.day as u64;
    let last = (day - 2_500).to_string();
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    // The orders and their match.
    let (d, _) = h.build(&a, &["order", "place", "--lib-unchecked", "--series", &sf, "--market", &market, "--direction", "long", "--units", "12", "--price", "0.5", "--margin", "6.24", "--expiry", &last, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlace")]);
    let place_a = tx_in(&d);
    let long = h.obj(&d, "series order", 30_100);
    let place = h.obj(&d, "script-KpfOrderPlace", 30_100);
    let (d, _) = h.build(&b, &["order", "place", "--lib-unchecked", "--series", &sf, "--market", &market, "--direction", "short", "--units", "10", "--price", "0.5", "--margin", "10", "--expiry", &last, "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &place]);
    let place_b = tx_in(&d);
    let short = h.obj(&d, "series order", 30_200);
    let (d, out) = h.build(&funder, &["order", "match", "--series", &sf, "--long", &long, "--short", &short, "--script", &s(&h, "KpfOrderMatchOption")]);
    assert!(out.contains("A (the holder) 0.2 KAS, B (the writer) 15 KAS"), "{out}");
    let matched = tx_in(&d);
    let pos = h.obj(&d, "option position", 30_600);
    let rest = h.obj(&d, "series order", 30_600);
    // The Indexer begun before the chain; then the orders and their match.
    let genesis_txs: Vec<(Transaction, u64)> = [&lib.genesis, &lib.registry].iter().map(|f| (kpf_protocol::tx::tx_from_rpc_json(&read(f)["transaction"]).unwrap(), 30_050)).collect();
    let mut ch = Chain { txs: genesis_txs, chain: BTreeMap::new(), blocks: BTreeMap::new(), accepted: vec![], k: 0 };
    let dir = h.p("registry");
    let sync: Vec<String> = ["registry", "sync", "--dir", &dir, "--lib", &lib.genesis, "--registry", &lib.registry, "--node", "ws://fake:1"].iter().map(|s| s.to_string()).collect();
    run_args(sync.clone(), ch.node(30_060)).unwrap();
    ch.block(30_100, vec![place_a]);
    ch.block(30_200, vec![place_b]);
    ch.block(30_600, vec![matched.clone()]);
    run_args(sync.clone(), ch.node(30_650)).unwrap();
    assert!(unrebuilt(&dir).is_empty(), "{:?}", unrebuilt(&dir));
    // (The position the match wrote, as its command wrote it; what rests of A's order with its series; both orders spent.)
    let made = files(&dir, "option-position");
    assert_eq!(made.len(), 1, "{made:?}");
    assert_eq!(read(&made[0])["redeem"], read(&pos)["redeem"], "the Indexer's position is the match's");
    assert_eq!(read(&made[0])["daa"], json!(30_600), "its landing the chain's");
    let orders = files(&dir, "series-order");
    assert_eq!(orders.len(), 1, "what rests of A's order: {orders:?}");
    assert_eq!(read(&orders[0])["redeem"], read(&rest)["redeem"]);
    assert_eq!(read(&orders[0])["series"], json!(to_hex(&series.bytes())), "its file keeps its series");
    assert_eq!(files(&format!("{dir}/spent"), "series-order").len(), 2, "both orders, placed and read from their payloads, spent by the match");
    let kept: Vec<Series> = std::fs::read_dir(format!("{dir}/series")).unwrap().map(|e| kpf_cli::series_cmds::series_from(&e.unwrap().path().display().to_string()).unwrap()).collect();
    assert_eq!(kept, vec![series], "the series learnt from the orders' payload, kept as `series create` writes it");
    let opts = lines(&format!("{dir}/options.jsonl"));
    assert_eq!(opts.len(), 1, "{opts:?}");
    assert_eq!((opts[0]["kind"].as_str(), opts[0]["series"].as_str(), opts[0]["price"].as_str(), opts[0]["units"].as_i64(), opts[0]["daa"].as_u64()), (Some("option match"), Some(to_hex(&series.hash()).as_str()), Some("50000000"), Some(1_000_000_000), Some(30_600)));
    assert_eq!((opts[0]["type"].as_str(), opts[0]["strike"].as_str(), opts[0]["day"].as_u64()), (Some("call"), Some("1000000000"), Some(day)));
    assert!(std::fs::read_to_string(format!("{dir}/trades.jsonl")).unwrap_or_default().is_empty(), "an option's match is no futures trade");
    let listing = read(&format!("{dir}/listing.json"));
    assert_eq!(listing["series"][0]["hash"], json!(to_hex(&series.hash())));
    // At the day B closes stating 12; A disputes its price.
    let ds = day.to_string();
    let (d, _) = h.build(&funder, &["position", "close", "--position", &pos, "--side", "b", "--price", "12", "--t0", &ds, "--key", &b, "--script", &s(&h, "KpfBiStateOption")]);
    let high = tx_in(&d);
    let stmt = h.obj(&d, "option statement", day + 10);
    let state2 = h.obj(&d, "script-KpfBiStateOption", day + 10);
    let (d, _) = h.build(&funder, &["statement", "dispute", "--lib-unchecked", "--registry-unchecked", "--statement", &stmt, "--point", "2", "--key", &a, "--script", &s(&h, "KpfStmtDisputePoint")]);
    let dispute = tx_in(&d);
    let q = h.obj(&d, "disputed option statement", day + 20);
    ch.block(day + 10, vec![high]);
    // (With the committee's file given, the notes of the day passed are looked for on chain, as the loop looks for them:
    // the test's node holds none, and it is said, not yet an alarm.)
    let mut with_committee = sync.clone();
    with_committee.extend(["--committee".to_string(), genesis.clone()]);
    run_args(with_committee, ch.node(day + 15)).unwrap();
    assert_eq!(files(&dir, "option-statement").len(), 1, "B's close");
    assert!(files(&dir, "day-note").is_empty());
    ch.block(day + 20, vec![dispute]);
    // The day note of 11 answers it WRONG: the position again, the note read and written again.
    let (note, n11) = day_note(&pos, 11 * KAS as i64, &h.p("day-note-11.json"), day + 5);
    let (d, out) = h.build(&funder, &["statement", "answer", "--statement", &q, "--day-note", &note, "--script", &s(&h, "KpfBiAnswerPriceOption")]);
    assert!(out.contains("WRONG"), "{out}");
    let answered = tx_in(&d);
    let again = h.obj(&d, "option position", day + 30);
    ch.block(day + 30, vec![answered.clone()]);
    run_args(sync.clone(), ch.node(day + 40)).unwrap();
    assert!(unrebuilt(&dir).is_empty(), "{:?}", unrebuilt(&dir));
    let made = files(&dir, "option-position");
    assert_eq!(made.len(), 1, "{made:?}");
    assert_eq!(read(&made[0])["redeem"], read(&again)["redeem"], "the position the answer wrote again");
    assert_eq!(files(&format!("{dir}/spent"), "disputed-option-statement").len(), 1);
    let notes = files(&dir, "day-note");
    assert_eq!(notes.len(), 1, "the day note the answer read, written again: {notes:?}");
    let v = read(&notes[0]);
    assert_eq!((v["outpoint"]["txid"].as_str(), v["daa"].as_u64(), v["dayNote"]["price"].as_i64()), (Some(answered.id().to_string().as_str()), Some(day + 30), Some(n11.price)));
    let listing = read(&format!("{dir}/listing.json"));
    assert_eq!((listing["dayNotes"][0]["day"].as_u64(), listing["dayNotes"][0]["price"].as_str()), (Some(day), Some("1100000000")));
    // A closes at 11; applied after its period: the position ends, a close at the day.
    let t0 = (day + 100).to_string();
    let (d, out) = h.build(&funder, &["position", "close", "--position", &again, "--side", "a", "--price", "11", "--t0", &t0, "--key", &a, "--script", &state2]);
    assert!(out.contains("the close at 11 KAS: 10.2 KAS to"), "{out}");
    let close = tx_in(&d);
    let stmt = h.obj(&d, "option statement", day + 110);
    let (d, out) = h.build(&funder, &["statement", "apply", "--statement", &stmt, "--script", &s(&h, "KpfStmtApply")]);
    assert!(out.contains("the position ends"), "{out}");
    let applied = tx_in(&d);
    ch.block(day + 110, vec![close]);
    ch.block(day + 800, vec![applied]);
    run_args(sync.clone(), ch.node(day + 810)).unwrap();
    assert!(unrebuilt(&dir).is_empty(), "{:?}", unrebuilt(&dir));
    assert!(files(&dir, "option-position").is_empty() && files(&dir, "option-statement").is_empty(), "the position ended");
    let opts = lines(&format!("{dir}/options.jsonl"));
    assert_eq!(opts.len(), 2, "{opts:?}");
    let c = &opts[1];
    assert_eq!((c["kind"].as_str(), c["series"].as_str(), c["price"].as_str(), c["units"].as_i64(), c["t0"].as_u64(), c["daa"].as_u64()), (Some("option close"), Some(to_hex(&series.hash()).as_str()), Some("1100000000"), Some(1_000_000_000), Some(day + 100), Some(day + 800)));
    // The market's options as the page reads them: the match, the close and the day note.
    let charts = h.p("charts");
    let said = h.ok(&["market", "candles", "--dir", &dir, "--market", &market, "--now-daa", &(day + 810).to_string(), "--now-ms", "1700000000000", "--out", &charts]);
    assert!(said.contains("options.json: 3 line(s)"), "{said}");
    let shown = read(&format!("{charts}/options.json"));
    let kinds: Vec<&str> = shown.as_array().unwrap().iter().map(|x| x["kind"].as_str().unwrap()).collect();
    assert_eq!(kinds, vec!["option close", "day note", "option match"], "the newest first");
    assert_eq!((shown[0]["price"].as_str(), shown[0]["strike"].as_str(), shown[0]["units"].as_str()), (Some("11"), Some("10"), Some("10")));
    // A reorganization takes the apply's block out: the close's line out, the statement stands again.
    let mut blocks = ch.blocks.clone();
    blocks.remove(&format!("c{}", ch.k));
    block(&mut blocks, "x8", day + 805, &[]);
    let mut chain = ch.chain.clone();
    chain.insert(format!("c{}", ch.k), answer(&[("x8", &[])], &[&format!("c{}", ch.k)]));
    let before: Vec<(Transaction, u64)> = ch.txs[..ch.txs.len() - 1].to_vec();
    let node = Rc::new(RefCell::new(Shared { daa: day + 820, end: day + 821, sink: "x8".into(), outputs: standing(&before), chain, blocks }));
    run_args(sync.clone(), node).unwrap();
    assert_eq!(lines(&format!("{dir}/options.jsonl")).len(), 1, "the close's line taken out, the match's kept");
    assert_eq!(files(&dir, "option-statement").len(), 1, "A's close stands again: back from spent/");
    drop(h);
}

/// Sides sold, in the Indexer (docs/GOAL-COVERAGE.md, H1): the writer's side of an option position offered and taken by C,
/// the holder's handed to D, the position closed by both; and a futures position whose A deposits tokens (a token position,
/// its vault and its tokens, from the deposit alone), A's side of it offered and taken by C. Each state after is the
/// command's own; a ticket on the token position is LIVE in the listing; nothing is left unrebuilt.
#[test]
fn the_indexer_keeps_the_sides_sold() {
    let mut h = H::new("sold-indexer");
    let (funder, a, b, c, dd) = (h.key("funder"), h.key("a"), h.key("b"), h.key("c"), h.key("d"));
    let m0 = h.key("member0");
    let genesis = h.p("committee.json");
    let (cd, _) = h.build(&funder, &["committee", "create", "--days", "--daa", "30000", "--out", &genesis]);
    let mut committee_txs = vec![(tx_in(&cd), 30_000)];
    let empty = h.obj(&cd, "committee", 30_000);
    let (cd, _) = h.build(&funder, &["member", "join", "--committee", &empty, "--genesis", &genesis, "--member", "0", "--amount", "5000", "--owner", &m0]);
    committee_txs.push((tx_in(&cd), 30_010));
    let staked = h.obj(&cd, "committee", 30_010);
    let feed = h.p("feed.txt");
    std::fs::write(&feed, FEED).unwrap();
    let market = h.p("market.json");
    h.ok(&["market", "create", "--committee", &genesis, "--feed", &feed, "--out", &market]);
    let lib = h.lib(&funder, 8, &["--no-copies"]);
    let sf = h.p("series.json");
    h.ok(&["series", "create", "--market", &market, "--kind", "call", "--strike", "10", "--next-day", "40000", "--out", &sf]);
    let genesis_txs: Vec<(Transaction, u64)> = [&lib.genesis, &lib.registry].iter().map(|f| (kpf_protocol::tx::tx_from_rpc_json(&read(f)["transaction"]).unwrap(), 30_050)).collect();
    let genesis_txs = genesis_txs.into_iter().chain(committee_txs).collect();
    let mut ch = Chain { txs: genesis_txs, chain: BTreeMap::new(), blocks: BTreeMap::new(), accepted: vec![], k: 0 };
    let dir = h.p("registry");
    let sync: Vec<String> = ["registry", "sync", "--dir", &dir, "--lib", &lib.genesis, "--registry", &lib.registry, "--node", "ws://fake:1"].iter().map(|s| s.to_string()).collect();
    run_args(sync.clone(), ch.node(30_060)).unwrap();
    // One transaction after the other, each on the copy the one before it left: its folder, its landing.
    let mut copies: BTreeMap<String, String> = BTreeMap::new();
    let mut daa = 30_050;
    let mut step = |h: &mut H, ch: &mut Chain, who: &str, script: &str, args: &[&str]| -> (String, u64) {
        daa += 200;
        let s = copies.get(script).cloned().unwrap_or_else(|| h.obj(&lib.dir, &format!("script-{script}"), 30_050));
        let mut v = args.to_vec();
        v.extend(["--script", &s]);
        let (d, _) = h.build(who, &v);
        copies.insert(script.to_string(), h.obj(&d, &format!("script-{script}"), daa));
        ch.block(daa, vec![tx_in(&d)]);
        (d, daa)
    };
    let mut anchors = lib.anchors.iter();
    let reg = lib.registry.clone();
    let mut order = |h: &mut H, ch: &mut Chain, who: &str, way: &str, more: &[&str]| -> String {
        let an = anchors.next().unwrap().clone();
        let mut v = vec!["order", "place", "--lib-unchecked", "--market", &market, "--direction", way, "--units", "10", "--anchor", &an, "--registry", &reg];
        v.extend_from_slice(more);
        let (d, at) = step(h, ch, who, "KpfOrderPlace", &v);
        h.obj(&d, if more.contains(&"--series") { "series order" } else { "bilateral-order" }, at)
    };
    let last = (read(&sf)["day"].as_i64().unwrap() - 2_500).to_string();
    let long = order(&mut h, &mut ch, &a, "long", &["--series", &sf, "--price", "0.5", "--margin", "5.2", "--expiry", &last]);
    let short = order(&mut h, &mut ch, &b, "short", &["--series", &sf, "--price", "0.5", "--margin", "10", "--expiry", &last]);
    let flong = order(&mut h, &mut ch, &a, "long", &["--price", "10", "--margin", "20"]);
    let fshort = order(&mut h, &mut ch, &b, "short", &["--price", "10", "--margin", "20"]);
    let (d, at) = step(&mut h, &mut ch, &funder, "KpfOrderMatchOption", &["order", "match", "--series", &sf, "--long", &long, "--short", &short]);
    let pos = h.obj(&d, "option position", at);
    let (d, at) = step(&mut h, &mut ch, &funder, "KpfOrderMatch", &["order", "match", "--long", &flong, "--short", &fshort, "--daa", "32000"]);
    let fpos = h.obj(&d, "bilateral-position", at);
    // The writer's side: offered, taken by C.
    let (an1, an2, an3) = (lib.anchors[4].clone(), lib.anchors[5].clone(), lib.anchors[6].clone());
    let (d, at) = step(&mut h, &mut ch, &b, "KpfOfferPlaceBilateral", &["offer", "place", "--position", &pos, "--price", "12", "--anchor", &an1, "--registry", &reg, "--daa", "32000"]);
    let note = h.obj(&d, "offered side", at);
    let buy = ["--daa", "33000", "--committee", &staked, "--lib", &lib.genesis, "--registry", &reg];
    let mut v = vec!["offer", "take", "--offer", &note, "--position", &pos, "--price", "9"];
    v.extend(buy);
    let (d, at) = step(&mut h, &mut ch, &c, "KpfOfferTakeBilateral", &v);
    let taken = h.obj(&d, "option position", at);
    // The token position, from A's deposit.
    let ka = kpf_cli::keys::load(std::path::Path::new(&a)).unwrap().public;
    let held = kpf_protocol::kob::TokenState::p2pk(150, ka, Hash::from_bytes([0; 32]));
    let f = kpf_cli::files::ObjFile { op: TransactionOutpoint { transaction_id: TransactionId::from_bytes([0x71; 32]), index: 0 }, amount: KAS, daa: Some(30_000), covenant_id: Hash::from_bytes([0x7c; 32]), redeem: held.redeem() };
    let toks = h.p("tokens.json");
    std::fs::write(&toks, serde_json::to_string_pretty(&f.to_json(Network::Testnet10)).unwrap()).unwrap();
    let (d, at) = step(&mut h, &mut ch, &funder, "KpfBiDepositToken", &["position", "deposit-token", "--position", &fpos, "--tokens", &toks, "--amount", "100", "--cap", "0.5", "--haircut", "3000", "--depth", "1000", "--key", &a, "--key", &b]);
    let tpos = h.obj(&d, "token-position", at);
    let (d, at) = step(&mut h, &mut ch, &b, "KpfOfferPlaceBilateral", &["position", "exit", "--position", &tpos, "--side", "b", "--stop", "12", "--anchor", &an3, "--registry", &reg, "--daa", "33000"]);
    h.obj(&d, "offered side", at);
    run_args(sync.clone(), ch.node(at + 10)).unwrap();
    assert!(unrebuilt(&dir).is_empty(), "{:?}", unrebuilt(&dir));
    let same = |dir: &str, kind: &str, f: &str| {
        let made = files(dir, kind);
        assert_eq!(made.len(), 1, "{kind}: {made:?}");
        assert_eq!(read(&made[0])["redeem"], read(f)["redeem"], "{kind}: as its command wrote it");
    };
    same(&dir, "option-position", &taken);
    same(&dir, "token-position", &tpos);
    assert_eq!((files(&dir, "vault").len(), files(&dir, "tokens").len()), (1, 1), "the vault born, and its tokens");
    let listing = read(&format!("{dir}/listing.json"));
    assert_eq!(listing["tickets"][0]["state"], json!("live"), "{listing}");
    // The token's side sold, the holder's handed on, the option ended by both.
    let (d, at) = step(&mut h, &mut ch, &a, "KpfOfferPlaceBilateral", &["offer", "place", "--position", &tpos, "--price", "20", "--anchor", &an2, "--registry", &reg, "--daa", "34000"]);
    let note = h.obj(&d, "offered side", at);
    let mut v = vec!["offer", "take", "--offer", &note, "--position", &tpos, "--price", "10", "--token-price", "0.5"];
    v.extend(buy);
    // (With a node the buyer's tool looks the vault up: tokens that are not there are not bought.)
    let fund = h.funding_at(1_000, at);
    let od = h.p("vault-out");
    let mut w: Vec<String> = v.iter().map(|x| x.to_string()).collect();
    w.extend(["--node", "ws://fake:1", "--funder", &c, "--funding", &fund, "--out-dir", &od].iter().map(|x| x.to_string()));
    let robbed = ch.node(at + 10);
    let own = to_hex(&[0x7c; 32]);
    for l in robbed.borrow_mut().outputs.values_mut() {
        l.retain(|e| e["utxoEntry"]["covenantId"].as_str() != Some(own.as_str()));
    }
    let err = run_args(w.clone(), robbed).unwrap_err();
    assert!(err.contains("does not hold 100 units of the leg's token at the node"), "{err}");
    run_args(w, ch.node(at + 10)).expect("the vault holds them");
    let (d, at) = step(&mut h, &mut ch, &c, "KpfOfferTakeBilateral", &v);
    let ttaken = h.obj(&d, "token-position", at);
    let (d, at) = step(&mut h, &mut ch, &dd, "KpfBiHandOver", &["position", "hand-over", "--position", &taken, "--side", "a", "--to", &dd, "--price", "1", "--key", &a, "--daa", "34000"]);
    let passed = h.obj(&d, "option position", at);
    run_args(sync.clone(), ch.node(at + 10)).unwrap();
    assert!(unrebuilt(&dir).is_empty(), "{:?}", unrebuilt(&dir));
    same(&dir, "option-position", &passed);
    same(&dir, "token-position", &ttaken);
    let (_, at) = step(&mut h, &mut ch, &c, "KpfBiCloseBoth", &["position", "close", "--both", "--position", &passed, "--to-a", "5", "--to-b", "10.2", "--key", &dd]);
    run_args(sync.clone(), ch.node(at + 10)).unwrap();
    assert!(unrebuilt(&dir).is_empty() && files(&dir, "option-position").is_empty(), "ended by both");
}

/// The committee's silence in the Indexer (docs/DESIGN-SILENCE.md, decisions 185 and 186): B's statement of no price
/// on an option position at 31,000, rebuilt from its state transaction, a line `no price stated`; answered by the day
/// note of the option's day, later than t0 + 1,800 (the silence ended), the position again, a line `no price answered`;
/// B's second at the day, "no day note of D", applied from Q, a line `fallback close`. `market candles` writes the
/// market's four lines, the newest first, for the page; an order placed with the registry's folder (`--dir`) counts the
/// committee's one answer from them. Nothing unrebuilt.
#[test]
fn the_indexer_keeps_the_committees_silence() {
    let mut h = H::new("silence-indexer");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let genesis = h.p("committee.json");
    h.build(&funder, &["committee", "create", "--days", "--daa", "30000", "--out", &genesis]);
    let feed = h.p("feed.txt");
    std::fs::write(&feed, FEED).unwrap();
    let market = h.p("market.json");
    h.ok(&["market", "create", "--committee", &genesis, "--feed", &feed, "--out", &market]);
    let lib = h.lib(&funder, 4, &["--no-copies"]);
    let sf = h.p("series.json");
    h.ok(&["series", "create", "--market", &market, "--kind", "call", "--strike", "10", "--next-day", "40000", "--out", &sf]);
    let day = kpf_cli::series_cmds::series_from(&sf).unwrap().day as u64;
    let last = (day - 2_500).to_string();
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (d, _) = h.build(&a, &["order", "place", "--lib-unchecked", "--series", &sf, "--market", &market, "--direction", "long", "--units", "10", "--price", "0.5", "--margin", "5.2", "--expiry", &last, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlace")]);
    let place_a = tx_in(&d);
    let long = h.obj(&d, "series order", 30_100);
    let place = h.obj(&d, "script-KpfOrderPlace", 30_100);
    let (d, _) = h.build(&b, &["order", "place", "--lib-unchecked", "--series", &sf, "--market", &market, "--direction", "short", "--units", "10", "--price", "0.5", "--margin", "10", "--expiry", &last, "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &place]);
    let place_b = tx_in(&d);
    let short = h.obj(&d, "series order", 30_200);
    let (d, _) = h.build(&funder, &["order", "match", "--series", &sf, "--long", &long, "--short", &short, "--script", &s(&h, "KpfOrderMatchOption")]);
    let matched = tx_in(&d);
    let pos = h.obj(&d, "option position", 30_600);
    let genesis_txs: Vec<(Transaction, u64)> = [&lib.genesis, &lib.registry].iter().map(|f| (kpf_protocol::tx::tx_from_rpc_json(&read(f)["transaction"]).unwrap(), 30_050)).collect();
    let mut ch = Chain { txs: genesis_txs, chain: BTreeMap::new(), blocks: BTreeMap::new(), accepted: vec![], k: 0 };
    let dir = h.p("registry");
    let sync: Vec<String> = ["registry", "sync", "--dir", &dir, "--lib", &lib.genesis, "--registry", &lib.registry, "--node", "ws://fake:1"].iter().map(|s| s.to_string()).collect();
    run_args(sync.clone(), ch.node(30_060)).unwrap();
    ch.block(30_100, vec![place_a]);
    ch.block(30_200, vec![place_b]);
    ch.block(30_600, vec![matched]);
    run_args(sync.clone(), ch.node(30_650)).unwrap();
    assert_eq!(files(&dir, "option-position").len(), 1);
    // B's statement of no price at 31,000: read from its state transaction.
    let state = s(&h, "KpfBiStateNoPrice");
    let (d, _) = h.build(&funder, &["position", "no-price", "--position", &pos, "--side", "b", "--t0", "31000", "--force", "--key", &b, "--script", &state]);
    let stated = tx_in(&d);
    let np = h.obj(&d, "statement of no price", 31_010);
    ch.block(31_010, vec![stated]);
    run_args(sync.clone(), ch.node(31_020)).unwrap();
    assert!(unrebuilt(&dir).is_empty(), "{:?}", unrebuilt(&dir));
    let made = files(&dir, "statement-of-no-price");
    assert_eq!(made.len(), 1, "the statement rebuilt: {made:?}");
    assert_eq!(read(&made[0])["redeem"], read(&np)["redeem"]);
    let quiet = lines(&format!("{dir}/silence.jsonl"));
    assert_eq!(quiet.len(), 1, "{quiet:?}");
    assert_eq!((quiet[0]["kind"].as_str(), quiet[0]["t0"].as_i64(), quiet[0]["side"].as_str(), quiet[0]["appliesFrom"].as_i64(), quiet[0]["day"].clone()), (Some("no price stated"), Some(31_000), Some("B"), Some(31_010 + 864_000), Value::Null));
    // Answered by the option's day note, later than t0 + 1,800: the silence ended, the position again.
    let (note, _) = day_note(&pos, 11 * KAS as i64, &h.p("day-note-11.json"), day + 5);
    let (d, out) = h.build(&funder, &["statement", "answer", "--statement", &np, "--day-note", &note, "--script", &s(&h, "KpfBiAnswerNoPrice")]);
    assert!(out.contains("the silence ended"), "{out}");
    let answered = tx_in(&d);
    let again = h.obj(&d, "option position", day + 20);
    ch.block(day + 20, vec![answered]);
    run_args(sync.clone(), ch.node(day + 30)).unwrap();
    assert!(unrebuilt(&dir).is_empty(), "{:?}", unrebuilt(&dir));
    let made = files(&dir, "option-position");
    assert_eq!(made.len(), 1, "{made:?}");
    assert_eq!(read(&made[0])["redeem"], read(&again)["redeem"], "the position the answer wrote again");
    let quiet = lines(&format!("{dir}/silence.jsonl"));
    assert_eq!(quiet.len(), 2, "{quiet:?}");
    assert_eq!(quiet[1]["kind"].as_str(), Some("no price answered"));
    assert!(quiet[1]["what"].as_str().unwrap().starts_with("ended: answered by a later price"), "{quiet:?}");
    // B's second at the day, "no day note of D", applied from Q: the fallback close.
    let t0 = (day + 100).to_string();
    let (d, out) = h.build(&funder, &["position", "no-price", "--position", &again, "--side", "b", "--t0", &t0, "--force", "--key", &b, "--script", &state]);
    assert!(out.contains(&format!("no day note of D {day}")), "{out}");
    let stated2 = tx_in(&d);
    let np2 = h.obj(&d, "statement of no price", day + 110);
    let (d, _) = h.build(&funder, &["statement", "apply", "--statement", &np2, "--script", &s(&h, "KpfStmtApply")]);
    let applied = tx_in(&d);
    ch.block(day + 110, vec![stated2]);
    ch.block(day + 110 + 864_000, vec![applied]);
    run_args(sync.clone(), ch.node(day + 120 + 864_000)).unwrap();
    assert!(unrebuilt(&dir).is_empty(), "{:?}", unrebuilt(&dir));
    assert!(files(&dir, "option-position").is_empty() && files(&dir, "statement-of-no-price").is_empty(), "the position ended at its last strike");
    let quiet = lines(&format!("{dir}/silence.jsonl"));
    let kinds: Vec<&str> = quiet.iter().map(|x| x["kind"].as_str().unwrap()).collect();
    assert_eq!(kinds, vec!["no price stated", "no price answered", "no price stated", "fallback close"]);
    assert_eq!((quiet[2]["day"].as_u64(), quiet[3]["what"].as_str().map(|w| w.starts_with("fallback close at the last strike"))), (Some(day), Some(true)));
    // The page's table: the market's four lines, the newest first.
    let charts = h.p("charts");
    let said = h.ok(&["market", "candles", "--dir", &dir, "--market", &market, "--now-daa", &(day + 200 + 864_000).to_string(), "--now-ms", "1700000000000", "--out", &charts]);
    assert!(said.contains("silence.json: 4 line(s)"), "{said}");
    let shown = read(&format!("{charts}/silence.json"));
    let kinds: Vec<&str> = shown.as_array().unwrap().iter().map(|x| x["kind"].as_str().unwrap()).collect();
    assert_eq!(kinds, vec!["fallback close", "no price stated", "no price answered", "no price stated"], "the newest first");
    assert_eq!((shown[3]["t0"].as_i64(), shown[3]["side"].as_str(), shown[3]["bond"].as_str()), (Some(31_000), Some("B"), Some("3")));
    // Decision 185: an order placed with the registry's folder reads the committee's one answer from its lines.
    let place = s(&h, "KpfOrderPlace");
    let (_, out) = h.build(&a, &["order", "place", "--lib-unchecked", "--direction", "long", "--market", &market, "--units", "1", "--price", "10", "--margin", "20", "--anchor", &lib.anchors[2], "--registry", &lib.registry, "--dir", &dir, "--script", &place]);
    assert!(out.contains("This committee has answered 1 statement(s) of no price on chain, 1 of this market (read in the Indexer's lines of"), "{out}");
    drop(h);
}

/// Step O3c (docs/DESIGN-OPTIONS.md, "As built, O3c", decision 115): the Indexer reads O3a and O3b. A's reserve, A's
/// order naming it (12 calls at 0.5, the holder behind) and B's in the position (10), matched by
/// `KpfOrderMatchBehindOption.match`: the position of 249 bytes, what rests of A's order (2 units, a series' order naming
/// a reserve, its series kept), a line of `options.jsonl`. B's reserve, B's writer's order naming it (12 calls) and A's
/// facing a reserve (10), matched by `write` beside `KpfResTakeOption`: the position, B's reserve after its take (the
/// premium in, the call's row), what rests of B's order; the book lists both rests. B's rest ended firm by its owner: the
/// rest spent, the reserve shown written again as it was. Nothing unrebuilt.
#[test]
fn the_indexer_keeps_the_options_behind_a_reserve() {
    let mut h = H::new("opt-indexer-behind");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let genesis = h.p("committee.json");
    h.build(&funder, &["committee", "create", "--days", "--daa", "30000", "--out", &genesis]);
    let feed = h.p("feed.txt");
    std::fs::write(&feed, FEED).unwrap();
    let market = h.p("market.json");
    h.ok(&["market", "create", "--committee", &genesis, "--feed", &feed, "--out", &market]);
    let lib = h.lib(&funder, 6, &["--no-copies"]);
    let sf = h.p("series.json");
    h.ok(&["series", "create", "--market", &market, "--kind", "call", "--strike", "10", "--next-day", "40000", "--out", &sf]);
    let series = kpf_cli::series_cmds::series_from(&sf).unwrap();
    let last = (series.day - 2_500).to_string();
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let genesis_txs: Vec<(Transaction, u64)> = [&lib.genesis, &lib.registry].iter().map(|f| (kpf_protocol::tx::tx_from_rpc_json(&read(f)["transaction"]).unwrap(), 30_050)).collect();
    let mut ch = Chain { txs: genesis_txs, chain: BTreeMap::new(), blocks: BTreeMap::new(), accepted: vec![], k: 0 };
    let dir = h.p("registry");
    let sync: Vec<String> = ["registry", "sync", "--dir", &dir, "--lib", &lib.genesis, "--registry", &lib.registry, "--node", "ws://fake:1"].iter().map(|s| s.to_string()).collect();
    run_args(sync.clone(), ch.node(30_060)).unwrap();
    // O3a: A's reserve, A's order naming it, B's in the position, their match.
    let (d, _) = h.build(&a, &["reserve", "open", "--form", "bilateral", "--market", &market, "--held", "50", "--lib", &lib.genesis, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &s(&h, "KpfResOpenBilateral")]);
    ch.block(30_100, vec![tx_in(&d)]);
    let ra = h.obj(&d, "either-reserve", 30_100);
    let open = h.obj(&d, "script-KpfResOpenBilateral", 30_100);
    let (d, _) = h.build(&a, &["order", "place", "--lib-unchecked", "--series", &sf, "--reserve", &ra, "--market", &market, "--direction", "long", "--units", "12", "--price", "0.5", "--margin", "7", "--expiry", &last, "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlace")]);
    ch.block(30_200, vec![tx_in(&d)]);
    let long = h.obj(&d, "series-order-behind", 30_200);
    let place = h.obj(&d, "script-KpfOrderPlace", 30_200);
    let (d, _) = h.build(&b, &["order", "place", "--lib-unchecked", "--series", &sf, "--market", &market, "--direction", "short", "--units", "10", "--price", "0.5", "--margin", "10", "--expiry", &last, "--anchor", &lib.anchors[2], "--registry", &lib.registry, "--script", &place]);
    ch.block(30_300, vec![tx_in(&d)]);
    let short = h.obj(&d, "series order", 30_300);
    let place = h.obj(&d, "script-KpfOrderPlace", 30_300);
    let (d, said) = h.build(&funder, &["order", "match", "--series", &sf, "--long", &long, "--short", &short, "--script", &s(&h, "KpfOrderMatchBehindOption")]);
    assert!(said.contains("B (the writer) 15 KAS"), "{said}");
    ch.block(30_400, vec![tx_in(&d)]);
    let pos_a = h.obj(&d, "option position", 30_400);
    let rest_a = h.obj(&d, "series-order-behind", 30_400);
    let mcopy = h.obj(&d, "script-KpfOrderMatchBehindOption", 30_400);
    run_args(sync.clone(), ch.node(30_450)).unwrap();
    assert!(unrebuilt(&dir).is_empty(), "{:?}", unrebuilt(&dir));
    let made = files(&dir, "option-position");
    assert_eq!(made.len(), 1, "{made:?}");
    assert_eq!(read(&made[0])["redeem"], read(&pos_a)["redeem"], "the Indexer's position is the match's (O3a)");
    let rests = files(&dir, "series-order-behind");
    assert_eq!(rests.len(), 1, "what rests of A's order: {rests:?}");
    assert_eq!((read(&rests[0])["redeem"].clone(), read(&rests[0])["series"].clone()), (read(&rest_a)["redeem"].clone(), json!(to_hex(&series.bytes()))));
    assert_eq!(files(&format!("{dir}/spent"), "series-order-behind").len() + files(&format!("{dir}/spent"), "series-order").len(), 2, "both orders, read from their placements, spent by the match");
    let opts = lines(&format!("{dir}/options.jsonl"));
    assert_eq!(opts.len(), 1, "{opts:?}");
    assert_eq!((opts[0]["kind"].as_str(), opts[0]["price"].as_str(), opts[0]["units"].as_i64(), opts[0]["daa"].as_u64()), (Some("option match"), Some("50000000"), Some(1_000_000_000), Some(30_400)));
    // O3b: B's reserve, B's writer's order naming it, A's facing a reserve, their match beside the take.
    let (d, _) = h.build(&b, &["reserve", "open", "--form", "bilateral", "--market", &market, "--held", "50", "--lib", &lib.genesis, "--anchor", &lib.anchors[3], "--registry", &lib.registry, "--script", &open]);
    ch.block(30_500, vec![tx_in(&d)]);
    let rb = h.obj(&d, "either-reserve", 30_500);
    let (d, _) = h.build(&b, &["order", "place", "--lib-unchecked", "--series", &sf, "--reserve", &rb, "--market", &market, "--direction", "short", "--units", "12", "--price", "0.5", "--margin", "2", "--expiry", &last, "--anchor", &lib.anchors[4], "--registry", &lib.registry, "--script", &place]);
    ch.block(30_600, vec![tx_in(&d)]);
    let writer = h.obj(&d, "series-order-behind", 30_600);
    let place = h.obj(&d, "script-KpfOrderPlace", 30_600);
    let (d, _) = h.build(&a, &["order", "place", "--lib-unchecked", "--series", &sf, "--market", &market, "--direction", "long", "--takes-behind", "--units", "10", "--price", "0.5", "--margin", "5.2", "--expiry", &last, "--anchor", &lib.anchors[5], "--registry", &lib.registry, "--script", &place]);
    ch.block(30_700, vec![tx_in(&d)]);
    let facing = h.obj(&d, "series order", 30_700);
    let (d, said) = h.build(&funder, &["order", "match", "--series", &sf, "--long", &facing, "--short", &writer, "--reserve", &rb, "--script", &format!("{mcopy},{}", s(&h, "KpfOrderMatchWrittenOption")), "--take-script", &s(&h, "KpfResTakeOption")]);
    assert!(said.contains("5 KAS out of the holder's order into the writer's reserve"), "{said}");
    ch.block(31_300, vec![tx_in(&d)]);
    let pos_b = h.obj(&d, "option position", 31_300);
    let rb2 = h.obj(&d, "either-reserve", 31_300);
    let rest_b = h.obj(&d, "series-order-behind", 31_300);
    let (mcopy, tcopy) = (h.obj(&d, "script-KpfOrderMatchBehindOption", 31_300), h.obj(&d, "script-KpfResTakeOption", 31_300));
    run_args(sync.clone(), ch.node(31_350)).unwrap();
    assert!(unrebuilt(&dir).is_empty(), "{:?}", unrebuilt(&dir));
    let made: Vec<Value> = files(&dir, "option-position").iter().map(|f| read(f)["redeem"].clone()).collect();
    assert!(made.len() == 2 && made.contains(&read(&pos_b)["redeem"]), "the Indexer's position is the write's (O3b): {made:?}");
    let reserves: Vec<Value> = files(&dir, "either-reserve").iter().map(|f| read(f)["redeem"].clone()).collect();
    assert!(reserves.contains(&read(&rb2)["redeem"]), "B's reserve after its take, as the match wrote it: {reserves:?}");
    let rests: Vec<Value> = files(&dir, "series-order-behind").iter().map(|f| read(f)["redeem"].clone()).collect();
    assert!(rests.len() == 2 && rests.contains(&read(&rest_b)["redeem"]), "what rests of B's order: {rests:?}");
    let opts = lines(&format!("{dir}/options.jsonl"));
    assert_eq!(opts.len(), 2, "{opts:?}");
    assert_eq!((opts[1]["kind"].as_str(), opts[1]["units"].as_i64(), opts[1]["daa"].as_u64()), (Some("option match"), Some(1_000_000_000), Some(31_300)));
    let shown = h.ok(&["book", "--series", &sf, "--dir", &dir]);
    assert!(shown.contains("1 buying (holders), 1 selling (writers)") && shown.contains("the writer behind its reserve") && shown.contains("the holder behind its reserve"), "{shown}");
    // Live run 54, its third finding: the copy of the take the match spent, given by hand (the library's own), gives way
    // to the one the match wrote, found at the node; with no --take-script, the same is found there. A copy of the match
    // spent likewise.
    let stale = (s(&h, "KpfResTakeOption"), s(&h, "KpfOrderMatchBehindOption"));
    let op = |f: &str| kpf_cli::files::ObjFile::load(f).unwrap().op;
    for given in [true, false] {
        let fund = h.funding_at(100_000, 0);
        let out = h.p(&format!("stale-{given}"));
        let mut args: Vec<String> = ["order", "cancel", "--order", &rest_b, "--reserve", &rb2, "--script", &stale.1, "--node", "ws://fake:1", "--funder", &b, "--funding", &fund, "--out-dir", &out].iter().map(|x| x.to_string()).collect();
        if given {
            args.extend(["--take-script".to_string(), stale.0.clone()]);
        }
        run_args(args, ch.node(32_600)).unwrap();
        let spent: Vec<TransactionOutpoint> = tx_in(&format!("{out}/dry-run")).inputs.iter().map(|i| i.previous_outpoint).collect();
        assert!(spent.contains(&op(&tcopy)) && spent.contains(&op(&mcopy)), "the copies the match wrote, found at the node: {spent:?}");
        assert!(!spent.contains(&op(&stale.0)) && !stale.1.split(',').any(|f| spent.contains(&op(f))), "not the copies the match spent");
    }
    // B's rest ended firm by its owner: its reserve shown and written again as it was.
    let (d, said) = h.build(&b, &["order", "cancel", "--order", &rest_b, "--reserve", &rb2, "--script", &format!("{mcopy},{}", s(&h, "KpfOrderEndFirmOption")), "--take-script", &tcopy]);
    assert!(said.contains("ended by its owner, firm"), "{said}");
    ch.block(32_600, vec![tx_in(&d)]);
    run_args(sync.clone(), ch.node(32_650)).unwrap();
    assert!(unrebuilt(&dir).is_empty(), "{:?}", unrebuilt(&dir));
    let rests: Vec<Value> = files(&dir, "series-order-behind").iter().map(|f| read(f)["redeem"].clone()).collect();
    assert!(rests.len() == 1 && !rests.contains(&read(&rest_b)["redeem"]), "B's rest ended: {rests:?}");
    let reserves: Vec<Value> = files(&dir, "either-reserve").iter().map(|f| read(f)["redeem"].clone()).collect();
    assert!(reserves.contains(&read(&rb2)["redeem"]), "B's reserve stands again as it was: {reserves:?}");
    drop(h);
}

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
    fn ok(&self, args: &[&str]) -> String {
        let o = Command::new(env!("CARGO_BIN_EXE_kpf")).args(args).output().expect("run kpf");
        let (out, err) = (String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned());
        assert!(o.status.success(), "kpf {args:?} failed:\n{err}\n{out}");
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
        let txid = format!("{:064x}", 0x0e1_0000u64 + self.n as u64);
        let path = self.p(&format!("funding-{}.json", self.n));
        std::fs::write(&path, serde_json::to_string(&json!([{ "txid": txid, "index": 0, "amount": kas * KAS, "daa": daa }])).unwrap()).unwrap();
        path
    }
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

const FEED: &str = "kpf feed definition v1\nquantity: example underlying\nunit: KAS per whole unit\nsources: median of three named public sources\ntime: the price at the DAA score t0, mapped to the accepting block's timestamp\nsessions: always open\n";
