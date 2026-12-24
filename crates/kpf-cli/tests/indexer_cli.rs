//! The Indexer of a bilateral registry (docs/LIVE-36.md, "Corrected after the first part", its second and fifth notes):
//! `registry sync` of a library of the 93 and its registry of bilateral anchors, and a delegate's loop that listens on
//! one connection and learns the watched key's new positions from that folder. Run in this process against a node of a
//! script (`node::set_test_wire`): no socket is opened, no node is used. The transactions are built at the command line
//! (dry runs) as one consistent chain: each spends the copies and anchors the one before wrote.
//!
//! `the_indexer_rebuilds_births_of_matches_and_a_merge`: births rebuilt from a chain of matches and a merge
//! (docs/DESIGN-LAYOUT-W3.md, "As built, build BIRTH").
//!
//! The chain, accepted in one block: A's and B's orders placed and matched (P1), again (P2); A offers its side of P1 by a
//! note, and C takes it (P1 becomes C's and B's). The Indexer reads all eight from the copies' walk and rebuilds every
//! object; the delegate of A, begun with no file at all, learns P2 and not P1 after the taking.
#![cfg_attr(not(feature = "legacy-cli"), allow(dead_code, unused_imports, unused_variables, unused_macros))]

use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::process::Command;
use std::rc::Rc;
use std::time::Duration;

use kaspa_consensus_core::tx::Transaction;
use kpf_cli::files::ObjFile;
use kpf_cli::node::{load, load_reset, set_test_wire, Wire};
use kpf_protocol::network::{spk_address, Network};
use serde_json::{json, Value};

const KAS: u64 = 100_000_000;

/// The node: its DAA score goes up by one each time it is waited on, to `end`; it answers the outputs of a table by
/// address, the chain by the block asked from (`chain`; any other: nothing added), and its blocks (`blocks`).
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
            "getVirtualChainFromBlock" => st.chain.get(v["params"]["startHash"].as_str().unwrap()).cloned().unwrap_or_else(|| json!({"acceptedTransactionIds": [], "addedChainBlockHashes": []})),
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

/// The chain block `c` at the DAA score `daa`, merging `m-c`, which holds the bodies of `txs`.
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
    let s = st.clone();
    kpf_cli::listen::set_test_stop(Some(Box::new(move || {
        let s = s.borrow();
        s.daa >= s.end
    })));
    let r = kpf_cli::run(&args);
    kpf_cli::listen::set_test_stop(None);
    set_test_wire(None);
    kpf_cli::node::WsTransport::forget();
    r
}

/// The outputs under a covenant that stand after `txs`, in order, by address, as the node lists them (with their
/// script, their covenant id and their landing).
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
    let v: Value = serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap();
    kpf_protocol::tx::tx_from_rpc_json(&v["transaction"]).unwrap()
}

fn files(dir: &str, kind: &str) -> Vec<String> {
    let want = format!("-{kind}.json");
    let mut v: Vec<String> = std::fs::read_dir(dir).map(|rd| rd.map(|e| e.unwrap().path().display().to_string()).filter(|p| p.ends_with(&want)).collect()).unwrap_or_default();
    v.sort();
    v
}

/// The chain of the module's documentation, built at the command line: the eight transactions in order, the two
/// positions the matches wrote, the taking's position, the library, the market, and the keys.
struct Built {
    lib: Lib,
    market: String,
    chain: Vec<Transaction>,
    positions: Vec<String>,
    taken: String,
    genesis_txs: Vec<(Transaction, u64)>,
    a: String,
    c: String,
}

fn built(h: &mut H) -> Built {
    let (funder, a, b, c, m0) = (h.key("funder"), h.key("a"), h.key("b"), h.key("c"), h.key("member0"));
    let genesis = h.p("committee.json");
    let (cd, _) = h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &genesis]);
    let empty = h.obj(&cd, "committee", 30_000);
    let (cd, _) = h.build(&funder, &["member", "join", "--committee", &empty, "--genesis", &genesis, "--member", "0", "--amount", "5000", "--owner", &m0]);
    let staked = h.obj(&cd, "committee", 30_010);
    let market = h.market("1", FEED, &genesis, &[]);
    let lib = h.lib(&funder, 4);
    let script = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (mut place, mut mat, offer_place, offer_take) = (script(h, "KpfOrderPlace"), script(h, "KpfOrderMatch"), script(h, "KpfOfferPlaceBilateral"), script(h, "KpfOfferTakeBilateral"));
    let mut chain: Vec<Transaction> = vec![];
    // Two positions of A (long) and B (short), each spending the copies the one before wrote.
    let mut positions = vec![];
    let mut first_anchor = String::new();
    for k in 0..2 {
        let mut orders = vec![];
        for (j, (who, way)) in [(&a, "long"), (&b, "short")].into_iter().enumerate() {
            let (dd, _) = h.build(who, &["order", "place", "--lib-unchecked", "--direction", way, "--market", &market, "--units", "10", "--price", "10", "--margin", "20", "--anchor", &lib.anchors[2 * k + j], "--registry", &lib.registry, "--script", &place]);
            chain.push(tx_in(&dd));
            orders.push(h.obj(&dd, "bilateral-order", 31_000));
            place = h.obj(&dd, "script-KpfOrderPlace", 31_000);
            if k == 0 && j == 0 {
                first_anchor = h.obj(&dd, "bilateral-anchor", 31_000);
            }
        }
        let (dd, _) = h.build(&funder, &["order", "match", "--long", &orders[0], "--short", &orders[1], "--script", &mat, "--price", "10", "--daa", "30500"]);
        chain.push(tx_in(&dd));
        positions.push(h.obj(&dd, "bilateral-position", 31_000));
        mat = h.obj(&dd, "script-KpfOrderMatch", 31_000);
    }
    // A offers its side of P1 (through the anchor its first order wrote again); C takes it.
    // (At or after A's time, which the match stamps with its orders' later landing, 31,000: docs/DESIGN-EXIT-ONE.md 2.2 (E).)
    let (dd, _) = h.build(&a, &["offer", "place", "--position", &positions[0], "--price", "3", "--anchor", &first_anchor, "--registry", &lib.registry, "--script", &offer_place, "--daa", "31000"]);
    chain.push(tx_in(&dd));
    let note = h.obj(&dd, "offered-side", 31_000);
    let (dd, _) = h.build(&c, &["offer", "take", "--lib-unchecked", "--registry-unchecked", "--offer", &note, "--position", &positions[0], "--committee", &staked, "--script", &offer_take, "--price", "10", "--delta", "20"]);
    chain.push(tx_in(&dd));
    let taken = h.obj(&dd, "bilateral-position", 31_000);
    // The node before the chain: the library's and the registry's genesis alone.
    let genesis_txs: Vec<(Transaction, u64)> = [&lib.genesis, &lib.registry].iter().map(|f| {
        let v: Value = serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap();
        (kpf_protocol::tx::tx_from_rpc_json(&v["transaction"]).unwrap(), 30_050)
    }).collect();
    Built { lib, market, chain, positions, taken, genesis_txs, a, c }
}

#[test]
fn the_indexer_keeps_a_bilateral_registry_and_the_delegate_learns_from_it() {
    let mut h = H::new("idx");
    let x = built(&mut h);
    let (lib, market, chain, positions, taken, genesis_txs, a, c) = (&x.lib, &x.market, &x.chain, &x.positions, &x.taken, &x.genesis_txs, &x.a, &x.c);
    let st = Rc::new(RefCell::new(Shared { daa: 30_900, end: 30_910, sink: "c0".into(), outputs: standing(genesis_txs), chain: BTreeMap::new(), blocks: BTreeMap::new() }));
    let d2 = h.p("registry");
    let sync = |d2: &str| -> Vec<String> { ["registry", "sync", "--dir", d2, "--lib", &lib.genesis, "--registry", &lib.registry, "--node", "ws://fake:1"].iter().map(|s| s.to_string()).collect() };
    run_args(sync(&d2), st.clone()).unwrap();
    let place: Value = serde_json::from_str(&std::fs::read_to_string(format!("{d2}/place.json")).unwrap()).unwrap();
    assert_eq!(place["seen"], 30_900, "it begins at the present");
    assert_eq!(files(&d2, "bilateral-anchor").len(), 4, "the four anchors");
    assert_eq!(std::fs::read_dir(format!("{d2}/scripts")).unwrap().count(), 144, "a copy of each of the 132, a second of KpfPriceCite and of the two of a match behind, three more of each of FOUR_COPIES");
    // The node after the chain, accepted in `c1`; a delegate of A, begun with no file, listening, with the Indexer on its
    // connection.
    let mut all = genesis_txs.clone();
    all.extend(chain.iter().map(|t| (t.clone(), 31_000)));
    let mut blocks = BTreeMap::new();
    block(&mut blocks, "c1", 31_000, chain);
    let feed = h.p("feed.log");
    std::fs::write(&feed, format!("{}\n", json!({"tick": 31000, "t": 1_700_000_000_000u64, "p": 10}))).unwrap();
    let w = h.p("watch");
    std::fs::create_dir_all(&w).unwrap();
    let coins = h.funding_at(1_000, 30_000);
    let st = Rc::new(RefCell::new(Shared { daa: 31_100, end: 31_160, sink: "c1".into(), outputs: standing(&all), chain: [("c0".to_string(), answer(&[("c1", chain.as_slice())], &[]))].into_iter().collect(), blocks }));
    let feed_arg = format!("{market}={feed}");
    let args: Vec<String> = ["executor", "run", "--dir", &w, "--watch-for", &a, "--listen", "--node", "ws://fake:1", "--sync-dir", &d2, "--sync-registry", &lib.registry, "--lib", &lib.genesis, "--bond-max", "1", "--feed-log", &feed_arg, "--funder", &c, "--funding", &coins, "--out-dir", &w].iter().map(|s| s.to_string()).collect();
    run_args(args, st.clone()).unwrap();
    assert_eq!(load().connections, 1, "the loop and the Indexer on one connection");
    // The Indexer: every object rebuilt, the spent ones moved, the two matches as trades.
    let rebuilt = files(&d2, "bilateral-position");
    assert_eq!(rebuilt.len(), 2, "P1 as C took it, and P2: {rebuilt:?}");
    let redeem = |f: &str| ObjFile::load(f).unwrap().redeem;
    assert!(rebuilt.iter().any(|f| redeem(f) == redeem(&taken)), "the taking rebuilt: P1 in C's hands");
    assert!(rebuilt.iter().any(|f| redeem(f) == redeem(&positions[1])), "the second match rebuilt");
    assert_eq!(files(&d2, "bilateral-order").len(), 0, "the orders were used up");
    assert_eq!(files(&format!("{d2}/spent"), "bilateral-order").len(), 4);
    assert_eq!(files(&format!("{d2}/spent"), "offered-side").len(), 1, "the note, taken");
    assert_eq!(files(&format!("{d2}/spent"), "bilateral-position").len(), 1, "P1 before the taking");
    assert_eq!(files(&d2, "bilateral-anchor").len(), 4, "the four anchors as they stand, each written again by a placement");
    let trades = std::fs::read_to_string(format!("{d2}/trades.jsonl")).unwrap();
    assert_eq!(trades.lines().count(), 2, "{trades}");
    // The delegate: P2 learnt from the folder, P1 (now C's and B's) not.
    let learnt = files(&w, "bilateral-position");
    assert_eq!(learnt.len(), 1, "{learnt:?}");
    assert_eq!(redeem(&learnt[0]), redeem(&positions[1]), "the delegate of A watches P2, learnt from the chain");
    // The candles drawn from the Indexer's folder.
    h.ok(&["market", "candles", "--dir", &d2, "--market", &market, "--now-daa", "31200"]);
    let t: Value = serde_json::from_str(&std::fs::read_to_string(format!("{d2}/trades.json")).unwrap()).unwrap();
    assert_eq!(t.as_array().map(Vec::len), Some(2), "{t}");
    drop(h);
}

/// A reorganization read by the outputs (decision 131). The Indexer reads the eight transactions in three chain blocks:
/// `c1` (the first match's three), `c2` (the second match's three), `c3` (the note placed and taken). Then (a) `c3` is set
/// aside and its two transactions accepted again in `x3`, 30 DAA later: their outputs stand as they stood, nothing is
/// undone, and the taken position's file is written its new landing, `x3`'s; (b) `c3` is set aside and only the note's
/// placement accepted again: what the taking spent stands again and the node gives the taking no more, so it is undone
/// (its file in `undone/`), the position it took stands again (its file back from `spent/`), and the note with it; (c)
/// `c3` and the block before it, `c2`, are set aside and all accepted again in `x2` and `x3`: nothing undone, the second
/// match's position written `x2`'s landing, two trades in all. Each ends with the place read at the present.
#[test]
fn the_indexer_follows_a_reorganization_of_the_newest_block_and_of_the_one_before() {
    let mut h = H::new("idx-reorg");
    let x = built(&mut h);
    let (p1, p2, take) = (&x.chain[0..3], &x.chain[3..6], &x.chain[6..8]);
    let outputs_of = |parts: &[(&[Transaction], u64)]| {
        let mut all = x.genesis_txs.clone();
        for (t, d) in parts {
            all.extend(t.iter().map(|t| (t.clone(), *d)));
        }
        standing(&all)
    };
    let mut first = BTreeMap::new();
    block(&mut first, "c1", 31_000, p1);
    block(&mut first, "c2", 31_010, p2);
    block(&mut first, "c3", 31_020, take);
    let read = answer(&[("c1", p1), ("c2", p2), ("c3", take)], &[]);
    let sync = |d: &str| -> Vec<String> { ["registry", "sync", "--dir", d, "--lib", &x.lib.genesis, "--registry", &x.lib.registry, "--node", "ws://fake:1"].iter().map(|s| s.to_string()).collect() };
    let redeem = |f: &str| ObjFile::load(f).unwrap().redeem;
    let daa_of = |f: &str| ObjFile::load(f).unwrap().daa;
    for case in ["a", "b", "c"] {
        let d = h.p(&format!("registry-{case}"));
        run_args(sync(&d), Rc::new(RefCell::new(Shared { daa: 30_900, end: 30_910, sink: "c0".into(), outputs: standing(&x.genesis_txs), chain: BTreeMap::new(), blocks: BTreeMap::new() }))).unwrap();
        run_args(sync(&d), Rc::new(RefCell::new(Shared { daa: 31_030, end: 31_040, sink: "c3".into(), outputs: outputs_of(&[(p1, 31_000), (p2, 31_010), (take, 31_020)]), chain: [("c0".to_string(), read.clone())].into_iter().collect(), blocks: first.clone() }))).unwrap();
        assert_eq!(files(&d, "bilateral-position").len(), 2, "{case}: P1 as C took it, and P2");
        let mut blocks = first.clone();
        let (chain, outs) = match case {
            "a" => {
                blocks.retain(|h, _| !h.ends_with("c3"));
                block(&mut blocks, "x3", 31_050, take);
                (answer(&[("x3", take)], &["c3"]), outputs_of(&[(p1, 31_000), (p2, 31_010), (take, 31_050)]))
            }
            "b" => {
                blocks.retain(|h, _| !h.ends_with("c3"));
                block(&mut blocks, "x3", 31_050, &take[..1]);
                (answer(&[("x3", &take[..1])], &["c3"]), outputs_of(&[(p1, 31_000), (p2, 31_010), (&take[..1], 31_050)]))
            }
            _ => {
                blocks.retain(|h, _| !h.ends_with("c3") && !h.ends_with("c2"));
                block(&mut blocks, "x2", 31_060, p2);
                block(&mut blocks, "x3", 31_061, take);
                (answer(&[("x2", p2), ("x3", take)], &["c3", "c2"]), outputs_of(&[(p1, 31_000), (p2, 31_060), (take, 31_061)]))
            }
        };
        run_args(sync(&d), Rc::new(RefCell::new(Shared { daa: 31_070, end: 31_080, sink: "x3".into(), outputs: outs, chain: [("c3".to_string(), chain)].into_iter().collect(), blocks }))).unwrap();
        let positions = files(&d, "bilateral-position");
        let undone = files(&format!("{d}/undone"), "bilateral-position");
        match case {
            "a" => {
                let t = positions.iter().find(|f| redeem(f) == redeem(&x.taken)).expect("the taken position made");
                assert_eq!(daa_of(t), Some(31_050), "its landing the new block's");
                assert!(undone.is_empty(), "its outputs stand as they stood: nothing undone: {undone:?}");
            }
            "b" => {
                assert!(!positions.iter().any(|f| redeem(f) == redeem(&x.taken)), "the taking not made");
                assert!(undone.iter().any(|f| redeem(f) == redeem(&x.taken)), "its file in undone/");
                assert!(positions.iter().any(|f| redeem(f) == redeem(&x.positions[0])), "the position it took stands again: back from spent/");
                assert_eq!(files(&d, "offered-side").len(), 1, "the note stands, placed and not taken");
            }
            _ => {
                let p = positions.iter().find(|f| redeem(f) == redeem(&x.positions[1])).expect("the second match made");
                assert_eq!(daa_of(p), Some(31_060), "its landing x2's");
            }
        }
        let trades = std::fs::read_to_string(format!("{d}/trades.jsonl")).unwrap();
        assert_eq!(trades.lines().count(), 2, "{case}: {trades}");
        let place: Value = serde_json::from_str(&std::fs::read_to_string(format!("{d}/place.json")).unwrap()).unwrap();
        assert_eq!(place["seen"], 31_070, "{case}");
    }
    drop(h);
}

/// Live run 36, second part, its second defect: an order read from the chain shows its terms' hash alone, and its file
/// had no `template`, so `book` and `buy` did not see it. A's two resting short orders, one of the tool's terms and one
/// of a dispute period of 700 DAA, read by an Indexer that is given the market's file (`--market`) and holds no key: the
/// first's file gets its terms; the second's cannot (no terms known here hash to it). From the Indexer's folder alone,
/// `book` shows the first and says the second beside the book, of terms not known here; B's `buy` passes the second
/// over, says why, and meets the first (B's crossing order and the match, as dry runs).
#[test]
fn an_order_the_indexer_read_is_on_the_book_and_met_by_buy() {
    let mut h = H::new("idx-terms");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let committee = h.p("committee.json");
    h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &committee]);
    let market = h.market("1", FEED, &committee, &[]);
    let lib = h.lib(&funder, 4);
    let place = h.obj(&lib.dir, "script-KpfOrderPlace", 30_050);
    let short = |h: &mut H, anchor: &str, script: &str, more: &[&str]| {
        let mut args: Vec<&str> = vec!["order", "place", "--lib-unchecked", "--direction", "short", "--market", &market, "--units", "10", "--price", "10", "--margin", "20", "--anchor", anchor, "--registry", &lib.registry, "--script", script];
        args.extend_from_slice(more);
        h.build(&a, &args).0
    };
    let dd = short(&mut h, &lib.anchors[0], &place, &[]);
    let (r1, place2) = (tx_in(&dd), h.obj(&dd, "script-KpfOrderPlace", 31_000));
    let dd = short(&mut h, &lib.anchors[1], &place2, &["--dispute-period", "700"]);
    let r2 = tx_in(&dd);
    let genesis_txs: Vec<(Transaction, u64)> = [&lib.genesis, &lib.registry].iter().map(|f| {
        let v: Value = serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap();
        (kpf_protocol::tx::tx_from_rpc_json(&v["transaction"]).unwrap(), 30_050)
    }).collect();
    let d = h.p("registry");
    let sync: Vec<String> = ["registry", "sync", "--dir", &d, "--lib", &lib.genesis, "--registry", &lib.registry, "--node", "ws://fake:1", "--market", &market].iter().map(|s| s.to_string()).collect();
    run_args(sync.clone(), Rc::new(RefCell::new(Shared { daa: 30_900, end: 30_910, sink: "c0".into(), outputs: standing(&genesis_txs), chain: BTreeMap::new(), blocks: BTreeMap::new() }))).unwrap();
    let both = vec![r1.clone(), r2.clone()];
    let mut all = genesis_txs.clone();
    all.extend(both.iter().map(|t| (t.clone(), 31_000)));
    let mut blocks = BTreeMap::new();
    block(&mut blocks, "c1", 31_000, &both);
    run_args(sync, Rc::new(RefCell::new(Shared { daa: 31_100, end: 31_110, sink: "c1".into(), outputs: standing(&all), chain: [("c0".to_string(), answer(&[("c1", both.as_slice())], &[]))].into_iter().collect(), blocks }))).unwrap();
    let orders = files(&d, "bilateral-order");
    assert_eq!(orders.len(), 2, "both orders read: {orders:?}");
    let template = |f: &str| serde_json::from_str::<Value>(&std::fs::read_to_string(f).unwrap()).unwrap().get("template").is_some();
    let of = |t: &Transaction| orders.iter().find(|f| f.contains(&t.id().to_string()[..8])).expect("its file").clone();
    assert!(template(&of(&r1)), "the first order's file has its terms: the market given, at the tool's dispute period");
    assert!(!template(&of(&r2)), "no terms known here hash to the second's");
    // `book` from the Indexer's folder alone.
    let out = h.ok(&["book", "--dir", &d, "--market", &market, "--daa", "31100"]);
    assert!(out.contains("an order of a side in the position, short"), "{out}");
    assert!(out.contains("beside the book: a short order at 10 KAS a unit") && out.contains("of terms not known here"), "{out}");
    // B's `buy` from the same folder: the first met, the second passed over and said.
    let (_, out) = h.build(&b, &["buy", "--dir", &d, "--market", &market, "--units", "10", "--price", "10", "--margin", "20", "--lib", &lib.genesis, "--anchor", &lib.anchors[2], "--registry", &lib.registry, "--scripts", &lib.dir, "--daa", "31100"]);
    assert!(out.contains("passed over: a short order at 10 KAS a unit") && out.contains("it is met only by an order of its terms"), "{out}");
    assert!(out.contains("bought 10 unit(s) at 10 KAS a unit"), "{out}");
    drop(h);
}

/// One book a market (docs/DESIGN-ONE-BOOK.md) and docs/DESIGN-SWITCHES.md, B.6, with the chain followed: two orders of
/// fee numbers read from the chain, each showing its terms' hash alone, and their match. A's long order asking 1 bp a
/// day (its number -1) lands in `c1` (DAA 31,000), B's short willing to pay 1 bp in `c2` (31,010): the Indexer, given
/// the market's file, gives each order's file the market's 201 bytes, and `book` from its folder says each number. The
/// match lands in `c3` (31,020): the Indexer rebuilds its position at the two landings as the chain read shows them (the
/// long rests, its fee written, counted from 31,010), the very position the match wrote, and its trade with the fee.
#[test]
fn a_fee_book_the_indexer_read_its_orders_and_its_match_at_its_clock() {
    let mut h = H::new("idx-fee");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let committee = h.p("committee.json");
    h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &committee]);
    let market = h.market("1", FEED, &committee, &[]);
    let lib = h.lib(&funder, 4);
    let place = h.obj(&lib.dir, "script-KpfOrderPlace", 30_050);
    let fee_match = h.obj(&lib.dir, "script-KpfOrderMatch", 30_050);
    let order = |h: &mut H, who: &str, way: &str, fee: &str, anchor: &str, script: &str| {
        h.build(who, &["order", "place", "--lib-unchecked", "--direction", way, "--market", &market, "--units", "10", "--price", "10", "--margin", "20", "--fee-bps", fee, "--anchor", anchor, "--registry", &lib.registry, "--script", script]).0
    };
    let dd = order(&mut h, &a, "long", "-1", &lib.anchors[0], &place);
    let (r1, long, place2) = (tx_in(&dd), h.obj(&dd, "bilateral-order", 31_000), h.obj(&dd, "script-KpfOrderPlace", 31_000));
    let dd = order(&mut h, &b, "short", "1", &lib.anchors[1], &place2);
    let (r2, short) = (tx_in(&dd), h.obj(&dd, "bilateral-order", 31_010));
    let (dd, out) = h.build(&funder, &["order", "match", "--long", &long, "--short", &short, "--script", &fee_match, "--price", "10", "--daa", "31020"]);
    assert!(out.contains("the short (B) pays the long (A); counted from DAA 31010"), "{out}");
    let (m, written) = (tx_in(&dd), h.obj(&dd, "bilateral-position", 31_020));
    let genesis_txs: Vec<(Transaction, u64)> = [&lib.genesis, &lib.registry].iter().map(|f| {
        let v: Value = serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap();
        (kpf_protocol::tx::tx_from_rpc_json(&v["transaction"]).unwrap(), 30_050)
    }).collect();
    let d = h.p("registry");
    let sync: Vec<String> = ["registry", "sync", "--dir", &d, "--lib", &lib.genesis, "--registry", &lib.registry, "--node", "ws://fake:1", "--market", &market].iter().map(|s| s.to_string()).collect();
    run_args(sync.clone(), Rc::new(RefCell::new(Shared { daa: 30_900, end: 30_910, sink: "c0".into(), outputs: standing(&genesis_txs), chain: BTreeMap::new(), blocks: BTreeMap::new() }))).unwrap();
    // The two orders.
    let mut all = genesis_txs.clone();
    all.extend([(r1.clone(), 31_000), (r2.clone(), 31_010)]);
    let mut blocks = BTreeMap::new();
    block(&mut blocks, "c1", 31_000, std::slice::from_ref(&r1));
    block(&mut blocks, "c2", 31_010, std::slice::from_ref(&r2));
    let read = answer(&[("c1", std::slice::from_ref(&r1)), ("c2", std::slice::from_ref(&r2))], &[]);
    run_args(sync.clone(), Rc::new(RefCell::new(Shared { daa: 31_015, end: 31_025, sink: "c2".into(), outputs: standing(&all), chain: [("c0".to_string(), read)].into_iter().collect(), blocks: blocks.clone() }))).unwrap();
    let orders = files(&d, "bilateral-order");
    assert_eq!(orders.len(), 2, "both orders read: {orders:?}");
    for f in &orders {
        let v: Value = serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap();
        assert_eq!(v["template"].as_str().map(str::len), Some(402), "{f}: the market's 201 bytes, one book");
    }
    let out = h.ok(&["book", "--dir", &d, "--market", &market, "--daa", "31015", "--fee-bps", "1"]);
    assert!(out.contains("its fee number -1.00 bp a day") && out.contains("its fee number 1.00 bp a day"), "{out}");
    assert!(!out.contains("of terms not known here"), "{out}");
    // The match.
    all.push((m.clone(), 31_020));
    block(&mut blocks, "c3", 31_020, std::slice::from_ref(&m));
    let read = answer(&[("c3", std::slice::from_ref(&m))], &[]);
    run_args(sync, Rc::new(RefCell::new(Shared { daa: 31_030, end: 31_040, sink: "c3".into(), outputs: standing(&all), chain: [("c2".to_string(), read)].into_iter().collect(), blocks }))).unwrap();
    let positions = files(&d, "bilateral-position");
    assert_eq!(positions.len(), 1, "the match's position: {positions:?}");
    let redeem = |f: &str| ObjFile::load(f).unwrap().redeem;
    assert_eq!(redeem(&positions[0]), redeem(&written), "the position the match wrote, at its clock");
    assert_eq!(ObjFile::load(&positions[0]).unwrap().daa, Some(31_020), "its landing the match's");
    let out = h.ok(&["show", "--object", &positions[0]]);
    assert!(out.contains("counted from DAA 31010"), "{out}");
    let trades = std::fs::read_to_string(format!("{d}/trades.jsonl")).unwrap();
    assert!(trades.lines().count() == 1 && trades.contains("\"fee\":-100000"), "{trades}");
    drop(h);
}

/// Rule 1 of live run 36, second part, its other side: only a spender older than the stored chain puts an object aside.
/// A's first order is on the node and its file given when the folder begins; A's second order's file is given too, and
/// the node never listed it: it goes to `gone/` at once (nothing the node lists is ahead of the reading). Then the first
/// is spent by a transaction the chain read does not hold, with no copy or anchor ahead: it is owed (in the store,
/// read on) for three readings to the present and a hundred DAA, and only then goes to `gone/`.
#[test]
fn an_object_whose_spender_is_older_than_the_chain_read_goes_to_gone_only_then() {
    let mut h = H::new("idx-gone");
    let (funder, a) = (h.key("funder"), h.key("a"));
    let committee = h.p("committee.json");
    h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &committee]);
    let market = h.market("1", FEED, &committee, &[]);
    let lib = h.lib(&funder, 4);
    let place = h.obj(&lib.dir, "script-KpfOrderPlace", 30_050);
    let order = |h: &mut H, anchor: &str, script: &str| h.build(&a, &["order", "place", "--lib-unchecked", "--direction", "short", "--market", &market, "--units", "10", "--price", "10", "--margin", "20", "--anchor", anchor, "--registry", &lib.registry, "--script", script]).0;
    let dd = order(&mut h, &lib.anchors[0], &place);
    let (r1, f1, place2) = (tx_in(&dd), h.obj(&dd, "bilateral-order", 30_800), h.obj(&dd, "script-KpfOrderPlace", 30_800));
    let dd = order(&mut h, &lib.anchors[1], &place2);
    let f2 = h.obj(&dd, "bilateral-order", 30_800);
    let mut on: Vec<(Transaction, u64)> = [&lib.genesis, &lib.registry].iter().map(|f| {
        let v: Value = serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap();
        (kpf_protocol::tx::tx_from_rpc_json(&v["transaction"]).unwrap(), 30_050)
    }).collect();
    on.push((r1.clone(), 30_800));
    let d = h.p("registry");
    std::fs::create_dir_all(&d).unwrap();
    for f in [&f1, &f2] {
        std::fs::copy(f, format!("{d}/{}", std::path::Path::new(f).file_name().unwrap().to_string_lossy())).unwrap();
    }
    let sync: Vec<String> = ["registry", "sync", "--dir", &d, "--lib", &lib.genesis, "--registry", &lib.registry, "--node", "ws://fake:1"].iter().map(|s| s.to_string()).collect();
    let node = |daa: u64, outputs: BTreeMap<String, Vec<Value>>| Rc::new(RefCell::new(Shared { daa, end: daa + 5, sink: "c0".into(), outputs, chain: BTreeMap::new(), blocks: BTreeMap::new() }));
    let listed = standing(&on);
    run_args(sync.clone(), node(30_900, listed.clone())).unwrap();
    let gone = || files(&format!("{d}/gone"), "bilateral-order").len();
    assert_eq!((files(&d, "bilateral-order").len(), gone()), (1, 1), "the file the node never listed is put aside at once");
    // The first order spent by what the chain read does not hold; no copy or anchor moved.
    let r1_at = spk_address(&r1.outputs[0].script_public_key, Network::Testnet10).unwrap();
    let mut spent = listed.clone();
    spent.remove(&r1_at);
    let owed = || -> Value { serde_json::from_str::<Value>(&std::fs::read_to_string(format!("{d}/place.json")).unwrap()).unwrap()["owed"].clone() };
    for (k, daa) in [(1u64, 31_000u64), (2, 31_050)] {
        run_args(sync.clone(), node(daa, spent.clone())).unwrap();
        assert_eq!((files(&d, "bilateral-order").len(), gone()), (1, 1), "reading {k}: owed, not put aside");
        assert_eq!(owed()[0]["rounds"], json!(k), "reading {k}: {}", owed());
        assert_eq!(owed()[0]["since"], json!(31_000));
    }
    run_args(sync, node(31_110, spent)).unwrap();
    assert_eq!((files(&d, "bilateral-order").len(), gone()), (0, 2), "three readings and a hundred DAA: its spender is older than the chain read");
    assert!(owed().is_null(), "owed no more: {}", owed());
    drop(h);
}

/// The path of the transaction's file of a command's dry run in `dir`.
fn tx_path(dir: &str) -> String {
    std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).find(|p| p.to_string_lossy().ends_with("-tx.json")).expect("a transaction's file").display().to_string()
}

/// The reserve-backed registry's reader (`xcmds::sync_read`) follows a reorganization as the Indexer does: a reserve
/// opened in `c1` and a position on it in `c2`, read. Then (a) `c2` is set aside and its transaction not accepted again:
/// the position's file goes to `undone/`, what it spent comes back; (b) `c2` and the block before it, `c1`, are set
/// aside and both transactions accepted again in `x1`, 40 DAA later: the position's file ends with `x1`'s landing.
// (Of the 171-byte family, moved to contracts/legacy/ on 7 December 2026.)
// (Its library is of the 171 family: `library create` with no --form is refused, so it runs with the feature `legacy-cli` alone.)
#[cfg(feature = "legacy-cli")]
#[test]
fn the_reserve_backed_reader_follows_a_reorganization_of_the_newest_block_and_of_the_one_before() {
    let mut h = H::new("idx-backed");
    let (funder, exec, me) = (h.key("funder"), h.key("exec"), h.key("me"));
    let committee = h.p("committee.json");
    h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &committee]);
    let market = h.market("1", FEED, &committee, &[]);
    let (lib_dir, _) = h.build(&funder, &["library", "create", "--copies", "1"]);
    let genesis = tx_path(&lib_dir);
    let (bd, _) = h.build(&funder, &["registry", "create", "--lib", &genesis, "--copies", "2"]);
    let (registry, anchors) = (tx_path(&bd), h.objs(&bd, "anchor", 30_060));
    let script = |h: &H, name: &str| h.obj(&lib_dir, &format!("script-{name}"), 30_050);
    let (d, out) = h.build(&exec, &["reserve", "open", "--lib", &genesis, "--anchor", &anchors[0], "--script", &script(&h, "KpfResOpen"), "--registry", &registry, "--market1", &market, "--held", "50", "--dispute-period", "600"]);
    let open = tx_in(&d);
    let reserve0 = h.obj(&d, "reserve", 31_000);
    let seed = out.split("seed ").nth(1).and_then(|s| s.get(..64)).expect("the reserve's seed").to_string();
    let (d, _) = h.build(&me, &["position", "open", "--reserve", &reserve0, "--anchor", &anchors[1], "--script", &script(&h, "KpfBackedOpen"), "--registry", &registry, "--seed", &seed, "--market1", &market, "--key", &exec, "--a", &me, "--b", &exec, "--a-margin", "20", "--dispute-period", "600"]);
    let pos = tx_in(&d);
    let tx_at = |f: &str| -> Transaction {
        let v: Value = serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap();
        kpf_protocol::tx::tx_from_rpc_json(&v["transaction"]).unwrap()
    };
    let base: Vec<(Transaction, u64)> = vec![(tx_at(&genesis), 30_050), (tx_at(&registry), 30_060)];
    let (none, both): (Vec<Transaction>, Vec<Transaction>) = (vec![], vec![open.clone(), pos.clone()]);
    let outputs_of = |parts: &[(&Transaction, u64)]| {
        let mut all = base.clone();
        all.extend(parts.iter().map(|(t, d)| ((*t).clone(), *d)));
        standing(&all)
    };
    let mut first = BTreeMap::new();
    block(&mut first, "c1", 31_000, std::slice::from_ref(&open));
    block(&mut first, "c2", 31_010, std::slice::from_ref(&pos));
    let read = answer(&[("c1", std::slice::from_ref(&open)), ("c2", std::slice::from_ref(&pos))], &[]);
    let sync = |d: &str| -> Vec<String> { ["registry", "sync", "--dir", d, "--lib", &genesis, "--registry", &registry, "--node", "ws://fake:1"].iter().map(|s| s.to_string()).collect() };
    for case in ["a", "b"] {
        let d = h.p(&format!("backed-{case}"));
        run_args(sync(&d), Rc::new(RefCell::new(Shared { daa: 30_900, end: 30_910, sink: "c0".into(), outputs: outputs_of(&[]), chain: BTreeMap::new(), blocks: BTreeMap::new() }))).unwrap();
        run_args(sync(&d), Rc::new(RefCell::new(Shared { daa: 31_030, end: 31_040, sink: "c2".into(), outputs: outputs_of(&[(&open, 31_000), (&pos, 31_010)]), chain: [("c0".to_string(), read.clone())].into_iter().collect(), blocks: first.clone() }))).unwrap();
        assert_eq!(files(&d, "reserve-backed-position").len(), 1, "{case}: the position read");
        let mut blocks = first.clone();
        let (chain, outs) = if case == "a" {
            block(&mut blocks, "x2", 31_050, &none);
            (answer(&[("x2", none.as_slice())], &["c2"]), outputs_of(&[(&open, 31_000)]))
        } else {
            block(&mut blocks, "x1", 31_040, &both);
            (answer(&[("x1", both.as_slice())], &["c2", "c1"]), outputs_of(&[(&open, 31_040), (&pos, 31_040)]))
        };
        run_args(sync(&d), Rc::new(RefCell::new(Shared { daa: 31_060, end: 31_070, sink: "x".into(), outputs: outs, chain: [("c2".to_string(), chain)].into_iter().collect(), blocks }))).unwrap();
        let positions = files(&d, "reserve-backed-position");
        if case == "a" {
            assert!(positions.is_empty(), "not made: {positions:?}");
            assert_eq!(files(&format!("{d}/undone"), "reserve-backed-position").len(), 1, "its file in undone/");
            assert!(!files(&d, "reserve").is_empty(), "the reserve stands");
        } else {
            assert_eq!(positions.len(), 1);
            assert_eq!(ObjFile::load(&positions[0]).unwrap().daa, Some(31_040), "its landing the new block's");
        }
        let cur: Value = serde_json::from_str(&std::fs::read_to_string(format!("{d}/cursor.json")).unwrap()).unwrap();
        assert_eq!(cur["hash"], if case == "a" { "x2" } else { "x1" }, "{case}");
    }
    drop(h);
}

/// The Indexer rebuilds births (docs/DESIGN-LAYOUT-W3.md, "As built, build BIRTH"): of a match, each side's of its order's
/// seed, which the placement and the match show, and of its order's landing; of a merge, each side's of the position
/// where that side's time is later, the first's on a tie. The chain, accepted in one block: A's and B's orders placed
/// (each with a seed the tool drew) and matched twice (P1, P2), and the two merged by nobody. Every position rebuilt holds
/// the births the command line wrote; P1's and P2's are of their orders, and the merged one's are P1's (one stamp: a tie).
#[test]
fn the_indexer_rebuilds_births_of_matches_and_a_merge() {
    let mut h = H::new("idx-birth");
    let (funder, a, b, m0) = (h.key("funder"), h.key("a"), h.key("b"), h.key("member0"));
    let genesis = h.p("committee.json");
    let (cd, _) = h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &genesis]);
    let empty = h.obj(&cd, "committee", 30_000);
    h.build(&funder, &["member", "join", "--committee", &empty, "--genesis", &genesis, "--member", "0", "--amount", "5000", "--owner", &m0]);
    let market = h.market("1", FEED, &genesis, &[]);
    let lib = h.lib(&funder, 4);
    let script = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (mut place, mut mat, merge) = (script(&h, "KpfOrderPlace"), script(&h, "KpfOrderMatch"), script(&h, "KpfBiMerge"));
    let mut chain: Vec<Transaction> = vec![];
    let mut positions = vec![];
    let mut orders_of = vec![];
    let seed_of = |f: &str| match kpf_protocol::bilateral::BilateralObj::decode(&kpf_protocol::error::from_hex(serde_json::from_str::<Value>(&std::fs::read_to_string(f).unwrap()).unwrap()["bilateral"].as_str().expect("a bilateral object")).unwrap()).unwrap() {
        kpf_protocol::bilateral::BilateralObj::Order(o) => o.seed,
        o => panic!("{f}: not an order: {o:?}"),
    };
    for k in 0..2 {
        let mut orders = vec![];
        for (j, (who, way)) in [(&a, "long"), (&b, "short")].into_iter().enumerate() {
            let (dd, _) = h.build(who, &["order", "place", "--lib-unchecked", "--direction", way, "--market", &market, "--units", "10", "--price", "10", "--margin", "20", "--anchor", &lib.anchors[2 * k + j], "--registry", &lib.registry, "--script", &place]);
            chain.push(tx_in(&dd));
            orders.push(h.obj(&dd, "bilateral-order", 31_000));
            place = h.obj(&dd, "script-KpfOrderPlace", 31_000);
        }
        let (dd, _) = h.build(&funder, &["order", "match", "--long", &orders[0], "--short", &orders[1], "--script", &mat, "--price", "10", "--daa", "30500"]);
        orders_of.push([seed_of(&orders[0]), seed_of(&orders[1])]);
        chain.push(tx_in(&dd));
        positions.push(h.obj(&dd, "bilateral-position", 31_000));
        mat = h.obj(&dd, "script-KpfOrderMatch", 31_000);
    }
    let (dd, out) = h.build_at(&funder, 31_000, &["position", "merge", "--position", &positions[0], "--with", &positions[1], "--script", &merge]);
    assert!(out.contains("its births") && out.contains("where its time is later"), "{out}");
    chain.push(tx_in(&dd));
    let merged = h.obj(&dd, "bilateral-position", 31_000);
    let birth_of = |f: &str| match kpf_protocol::bilateral::BilateralObj::decode(&kpf_protocol::error::from_hex(serde_json::from_str::<Value>(&std::fs::read_to_string(f).unwrap()).unwrap()["bilateral"].as_str().expect("a bilateral object")).unwrap()).unwrap() {
        kpf_protocol::bilateral::BilateralObj::Position(x) => x.birth,
        o => panic!("{f}: not a position: {o:?}"),
    };
    let (b1, b2, bm) = (birth_of(&positions[0]), birth_of(&positions[1]), birth_of(&merged));
    assert_ne!(orders_of[0], orders_of[1], "the tool draws each order's seed");
    for (k, b) in [b1, b2].into_iter().enumerate() {
        assert_eq!(b, [kpf_protocol::bilateral::side_birth(&orders_of[k][0], 31_000), kpf_protocol::bilateral::side_birth(&orders_of[k][1], 31_000)], "P{}: each side's birth of its order's seed and landing", k + 1);
    }
    assert_ne!(b1, b2, "two matches of one block, two births");
    assert_eq!(bm, b1, "the merge: each side's birth the first's, one stamp (a tie)");
    // The Indexer: at the present, then the chain in one block.
    let mut all = {
        let v: Vec<(Transaction, u64)> = [&lib.genesis, &lib.registry].iter().map(|f| {
            let v: Value = serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap();
            (kpf_protocol::tx::tx_from_rpc_json(&v["transaction"]).unwrap(), 30_050)
        }).collect();
        v
    };
    let d = h.p("registry");
    let sync = |d: &str| -> Vec<String> { ["registry", "sync", "--dir", d, "--lib", &lib.genesis, "--registry", &lib.registry, "--node", "ws://fake:1"].iter().map(|s| s.to_string()).collect() };
    run_args(sync(&d), Rc::new(RefCell::new(Shared { daa: 30_900, end: 30_910, sink: "c0".into(), outputs: standing(&all), chain: BTreeMap::new(), blocks: BTreeMap::new() }))).unwrap();
    all.extend(chain.iter().map(|t| (t.clone(), 31_000)));
    let mut blocks = BTreeMap::new();
    block(&mut blocks, "c1", 31_000, &chain);
    run_args(sync(&d), Rc::new(RefCell::new(Shared { daa: 31_010, end: 31_020, sink: "c1".into(), outputs: standing(&all), chain: [("c0".to_string(), answer(&[("c1", chain.as_slice())], &[]))].into_iter().collect(), blocks }))).unwrap();
    let redeem = |f: &str| ObjFile::load(f).unwrap().redeem;
    let rebuilt = files(&d, "bilateral-position");
    assert_eq!(rebuilt.len(), 1, "the merged position stands: {rebuilt:?}");
    assert_eq!(redeem(&rebuilt[0]), redeem(&merged), "the merge rebuilt from the chain");
    assert_eq!(birth_of(&rebuilt[0]), bm, "its births: the first's");
    let spent = files(&format!("{d}/spent"), "bilateral-position");
    assert_eq!(spent.len(), 2, "P1 and P2, spent by the merge");
    let mut got: Vec<_> = spent.iter().map(|f| birth_of(f)).collect();
    got.sort();
    let mut want = vec![b1, b2];
    want.sort();
    assert_eq!(got, want, "P1's and P2's births rebuilt from their orders' seeds and landings");
    drop(h);
}

/// The sort's out (docs/DESIGN-SORT-LIVE.md, "As built, S1"): K long 10 against X and short 20 against Y, then
/// `position out` (K's key); the Indexer reads the chain and rebuilds R (X and Y) and Q' (K and Y) from the two
/// positions the out spent, each the dry run's to its script, and puts P and Q in spent.
#[test]
fn the_indexer_rebuilds_an_out() {
    let mut h = H::new("idx-out");
    let (funder, k, x, y, m0) = (h.key("funder"), h.key("k"), h.key("x"), h.key("y"), h.key("member0"));
    let genesis = h.p("committee.json");
    let (cd, _) = h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &genesis]);
    let empty = h.obj(&cd, "committee", 30_000);
    h.build(&funder, &["member", "join", "--committee", &empty, "--genesis", &genesis, "--member", "0", "--amount", "5000", "--owner", &m0]);
    let market = h.market("1", FEED, &genesis, &[]);
    let lib = h.lib(&funder, 4);
    let script = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (mut place, mut mat, out_s) = (script(&h, "KpfOrderPlace"), script(&h, "KpfOrderMatch"), script(&h, "KpfBiOut"));
    let mut chain: Vec<Transaction> = vec![];
    let mut positions = vec![];
    for (k2, (long, short, units, margin)) in [(&k, &x, "10", "20"), (&y, &k, "20", "40")].into_iter().enumerate() {
        let mut orders = vec![];
        for (j, (who, way)) in [(long, "long"), (short, "short")].into_iter().enumerate() {
            let (dd, _) = h.build(who, &["order", "place", "--lib-unchecked", "--direction", way, "--market", &market, "--units", units, "--price", "10", "--margin", margin, "--anchor", &lib.anchors[2 * k2 + j], "--registry", &lib.registry, "--script", &place]);
            chain.push(tx_in(&dd));
            orders.push(h.obj(&dd, "bilateral-order", 31_000));
            place = h.obj(&dd, "script-KpfOrderPlace", 31_000);
        }
        let (dd, _) = h.build(&funder, &["order", "match", "--long", &orders[0], "--short", &orders[1], "--script", &mat, "--price", "10", "--daa", "30500"]);
        chain.push(tx_in(&dd));
        positions.push(h.obj(&dd, "bilateral-position", 31_000));
        mat = h.obj(&dd, "script-KpfOrderMatch", 31_000);
    }
    let (dd, out) = h.build(&k, &["position", "out", "--long", &positions[0], "--short", &positions[1], "--price", "10", "--script", &out_s]);
    assert!(out.contains("the out: the middle") && out.contains("no node takes it before DAA 31600"), "{out}");
    let out_tx = tx_in(&dd);
    let made = files(&dd, "bilateral-position");
    assert_eq!(made.len(), 2, "R and Q'");
    // The Indexer: at the present, then the matches in one block and the out in a later one.
    let mut all: Vec<(Transaction, u64)> = [&lib.genesis, &lib.registry].iter().map(|f| {
        let v: Value = serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap();
        (kpf_protocol::tx::tx_from_rpc_json(&v["transaction"]).unwrap(), 30_050)
    }).collect();
    let d = h.p("registry");
    let sync = |d: &str| -> Vec<String> { ["registry", "sync", "--dir", d, "--lib", &lib.genesis, "--registry", &lib.registry, "--node", "ws://fake:1"].iter().map(|s| s.to_string()).collect() };
    run_args(sync(&d), Rc::new(RefCell::new(Shared { daa: 30_900, end: 30_910, sink: "c0".into(), outputs: standing(&all), chain: BTreeMap::new(), blocks: BTreeMap::new() }))).unwrap();
    all.extend(chain.iter().map(|t| (t.clone(), 31_000)));
    all.push((out_tx.clone(), 31_700));
    let mut blocks = BTreeMap::new();
    block(&mut blocks, "c1", 31_000, &chain);
    block(&mut blocks, "c2", 31_700, std::slice::from_ref(&out_tx));
    let outs = [out_tx.clone()];
    run_args(sync(&d), Rc::new(RefCell::new(Shared { daa: 31_710, end: 31_720, sink: "c2".into(), outputs: standing(&all), chain: [("c0".to_string(), answer(&[("c1", chain.as_slice()), ("c2", &outs)], &[]))].into_iter().collect(), blocks }))).unwrap();
    let redeem = |f: &str| ObjFile::load(f).unwrap().redeem;
    let rebuilt = files(&d, "bilateral-position");
    assert_eq!(rebuilt.len(), 2, "R and Q' stand: {rebuilt:?}");
    let mut got: Vec<_> = rebuilt.iter().map(|f| redeem(f)).collect();
    got.sort();
    let mut want: Vec<_> = made.iter().map(|f| redeem(f)).collect();
    want.sort();
    assert_eq!(got, want, "R and Q' rebuilt from the chain, each to its script");
    let spent = files(&format!("{d}/spent"), "bilateral-position");
    assert_eq!(spent.len(), 2, "P and Q, spent by the out");
    drop(h);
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
        let dir = std::env::temp_dir().join(format!("kpf-indexer-cli-{tag}-{}", std::process::id()));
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
        let txid = format!("{:064x}", 0x1d3_0000u64 + self.n as u64);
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
