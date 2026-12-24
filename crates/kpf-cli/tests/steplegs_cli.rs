//! Steps of several legs behind a reserve at the command line (build STEP-LEGS, docs/DESIGN-LAYOUT-W3.md, "STEP-LEGS"),
//! from files, with no node: every transaction is verified in the script engine before its files are written.
//!
//! - `position_liquidate_steps_several_legs`: A behind its reserve R, B in the position with 10 KAS a market, long 5 at 20
//!   in one market and short 10 at 10 in another (merged). At 10.6 and 18.8 B is below its line: A's `position
//!   liquidate` states the least step of the largest leg that restores, told before it is signed; `--whole` is refused
//!   there; `--leg` steps the other leg; `statement apply` with R writes the leg cut, A's time t0 + 701, R the piece out.
//!   Far below (13 and 16) no step restores, and the tool states the whole.
//! - `the_loop_steps_several_legs`: A's loop (job liquidate) at those readings states the step.
//! - `a_merge_of_one_market_and_one_direction_is_refused`: `position merge` of two fills of one market and one
//!   direction behind a reserve says why and sends nothing.

#![allow(dead_code)]

use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::process::Command;
use std::rc::Rc;
use std::time::Duration;

use kaspa_consensus_core::tx::Transaction;
use kpf_cli::node::{load_reset, set_test_wire, Wire};
use kpf_protocol::bilateral::BilateralObj;
use kpf_protocol::either::{Either, EitherObj};
use kpf_protocol::exit::ExitNote;
use kpf_protocol::network::{spk_address, Network};
use kpf_protocol::reserve::Reserve;
use serde_json::{json, Value};

const KAS: u64 = 100_000_000;
/// The scale of the markets' units.
const UNIT: i64 = 100_000_000;

/// A behind its reserve R (300 KAS), B in the position with `margin` KAS a market: A long 10 at 10 in the first market,
/// short 5 at 20 in the second, merged into one position of two legs. The merged position (landed at 30,400) and R
/// after the two takes.
fn two_legs(h: &mut H, lib: &Lib, m1: &str, m2: &str, a: &str, b: &str, funder: &str, margin: &str) -> (String, String) {
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (d, _) = h.build(a, &["reserve", "open", "--form", "bilateral", "--market", m1, "--held", "300", "--lib", &lib.genesis, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &s(h, "KpfResOpenBilateral")]);
    let mut r = h.obj(&d, "either-reserve", 30_100);
    let takes = h.objs(&lib.dir, "script-KpfResTakeLeg", 30_050);
    let mut pos = vec![];
    for (k, (market, way_a, units, price)) in [(m1, "long", "10", "10"), (m2, "short", "5", "20")].into_iter().enumerate() {
        let way_b = if way_a == "long" { "short" } else { "long" };
        let (d, _) = h.build(a, &["order", "place", "--lib-unchecked", "--reserve", &r, "--direction", way_a, "--market", market, "--units", units, "--price", price, "--anchor", &lib.anchors[1 + 2 * k], "--registry", &lib.registry, "--script", &s(h, "KpfOrderPlace")]);
        let oa = h.obj(&d, "either-order", 30_200);
        let (d, _) = h.build(b, &["order", "place", "--takes-behind", "--margin", margin, "--direction", way_b, "--market", market, "--units", units, "--price", price, "--anchor", &lib.anchors[2 + 2 * k], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &s(h, "KpfOrderPlace")]);
        let ob = h.obj(&d, "either-order", 30_200);
        let (l, sh) = if way_a == "long" { (oa, ob) } else { (ob, oa) };
        let (d, _) = h.build(funder, &["order", "match", "--long", &l, "--short", &sh, "--reserve", &r, "--take", &takes[0], "--script", &s(h, "KpfOrderMatchBehind")]);
        r = h.obj(&d, "either-reserve", 30_300);
        pos.push(h.obj(&d, "either-position", 30_300));
    }
    let (d, out) = h.build_at(funder, &["position", "merge", "--position", &pos[0], "--with", &pos[1], "--script", &s(h, "KpfBiMergeBehind")], 30_300);
    assert!(out.contains("one position of 2 legs"), "{out}");
    (h.obj(&d, "either-position", 30_400), r)
}

/// The prices of `p`'s legs: `x1` for the first market's (entered at 10) and `x2` for the second's, in the legs' order.
fn prices(p: &Either, x1: &str, x2: &str) -> String {
    p.x.legs.iter().map(|l| if l.entry == 10 * UNIT { x1 } else { x2 }).collect::<Vec<_>>().join(",")
}

/// The place (1 or 2) of the leg of `p` entered at `entry`.
fn leg_at(p: &Either, entry: i64) -> usize {
    p.x.legs.iter().position(|l| l.entry == entry).expect("the leg") + 1
}

/// B in the position with 10 KAS a market (20 on 200 KAS of notional): at 10.6 and 18.8 B loses 12 KAS, its due 8 below
/// its line of 9. A's `position liquidate --side b` states a step by default (the largest leg that restores), told
/// before it is signed; the statement is the model's; `--whole` is refused there; `--leg` steps the other leg;
/// applied with R: the leg cut, A's time t0 + 701, B's as it was, R's row of the leg the piece less. At 13 and 16 no
/// step restores: the whole.
#[test]
fn position_liquidate_steps_several_legs() {
    let mut h = H::new("steplegs-cli");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let m1 = h.market("market.json", "feed.txt", FEED);
    let m2 = h.market("market2.json", "feed2.txt", &FEED.replace("example underlying", "a second underlying"));
    let lib = h.lib(&funder, 12, &[]);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (pos, r) = two_legs(&mut h, &lib, &m1, &m2, &a, &b, &funder, "10");
    let p = position_of(&pos);
    assert!(p.legs_markable());
    let st = s(&h, "KpfBiStateLegsBehind");
    let xs = prices(&p, "10.6", "18.8");
    let a_ = p.x.legs.iter().map(|l| if l.entry == 10 * UNIT { 1_060_000_000 } else { 1_880_000_000 }).collect::<Vec<i64>>();
    let held = p.pot();
    let (st0, tk0, e0) = p.legs_liq_or_step(kpf_protocol::cross::SIDE_B, &a_, 31_000, held, None).unwrap().expect("below its line");
    assert!(e0.is_none(), "the model steps");
    let (d, out) = h.build(&a, &["position", "liquidate", "--position", &pos, "--side", "b", "--prices", &xs, "--t0", "31000", "--script", &st]);
    assert!(out.contains(&format!("a step of several legs (docs/DESIGN-LAYOUT-W3.md, 2 and \"STEP-LEGS\"): leg {} cut by", tk0.cut_k())) && out.contains("the least that leaves side B at its floor on what stays after the fee"), "{out}");
    assert!(out.contains("paid to side A's key with its bond at the apply") && out.contains("side A steps again from DAA 31701 (t0 + 701)") && out.contains("TICKETS: a step writes the stepping side's time alone"), "{out}");
    let s1 = h.obj(&d, "either-statement", 31_010);
    let BilateralObj::Either(EitherObj::Statement { st: got, .. }) = obj_of(&s1) else { panic!("a statement") };
    assert_eq!(got, st0, "the tool states the model's step");
    let err = h.refused(&a, &["position", "liquidate", "--position", &pos, "--side", "b", "--prices", &xs, "--t0", "31000", "--whole", "--script", &st]);
    assert!(err.contains("REFUSED: a step of leg") && err.contains("the whole is answered WRONG there"), "{err}");
    let other = 3 - tk0.cut_k();
    let (_, out) = h.build(&a, &["position", "liquidate", "--position", &pos, "--side", "b", "--prices", &xs, "--t0", "31000", "--leg", &other.to_string(), "--script", &st]);
    assert!(out.contains(&format!("leg {other} cut by")), "--leg {other}: {out}");
    let err = h.refused(&a, &["position", "liquidate", "--position", &pos, "--side", "b", "--prices", &prices(&p, "10.2", "19.6"), "--t0", "31000", "--script", &st]);
    assert!(err.contains("below its maintenance less the tolerance") && !err.contains("no step restores"), "{err}");
    // Applied with R.
    let (d, out) = h.build(&funder, &["statement", "apply", "--statement", &s1, "--reserve", &r, "--script", &s(&h, "KpfBiApplyWithdrawLegsBehind")]);
    assert!(out.contains("applied: every leg from its price"), "{out}");
    let after = position_of(&h.obj(&d, "either-position", 31_620));
    let k = tk0.cut_k() as usize;
    assert_eq!(after.x.legs[k - 1].size, p.x.legs[k - 1].size - tk0.cut(), "leg {k} cut");
    assert_eq!((after.x.a_cooldown, after.x.b_cooldown), (31_701, p.x.b_cooldown), "A's time t0 + 701, B's as it was");
    let r2 = reserve_of(&h.obj(&d, "either-reserve", 31_620));
    assert_eq!(reserve_of(&r).rows.iter().map(|x| x.gross).sum::<i64>() - r2.rows.iter().map(|x| x.gross).sum::<i64>(), tk0.cut(), "R's row the piece less");
    assert!(r2.held - r2.owed >= r2.floors());
    // Far below: the whole.
    let (_, out) = h.build(&a, &["position", "liquidate", "--position", &pos, "--side", "b", "--prices", &prices(&p, "13", "16"), "--t0", "31000", "--script", &st]);
    assert!(out.contains("no step restores side B at these prices: the whole") && out.contains("the end at"), "{out}");
}

/// A's loop (job liquidate) reads 10.6 and 18.8 in the two markets: B below its line, the loop states the step of
/// several legs (`position liquidate`), not the whole.
#[test]
fn the_loop_steps_several_legs() {
    let mut h = H::new("steplegs-loop");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let m1 = h.market("market.json", "feed.txt", FEED);
    let m2 = h.market("market2.json", "feed2.txt", &FEED.replace("example underlying", "a second underlying"));
    let lib = h.lib(&funder, 12, &[]);
    let (pos, r) = two_legs(&mut h, &lib, &m1, &m2, &a, &b, &funder, "10");
    let (f1, f2) = (h.p("feed1.log"), h.p("feed2.log"));
    std::fs::write(&f1, feed_line(31_000, 10.6)).unwrap();
    std::fs::write(&f2, feed_line(31_000, 18.8)).unwrap();
    let (fa1, fa2) = (format!("{m1}={f1}"), format!("{m2}={f2}"));
    let coins = h.funding_at(1_000, 30_000);
    let wa = h.p("loop-a");
    std::fs::create_dir_all(&wa).unwrap();
    into(&wa, &pos, 30_400);
    into(&wa, &r, 30_400);
    let out = h.ok(&["executor", "run", "--dir", &wa, "--keys", &a, "--key", &a, "--bond-max", "100", "--scripts", &lib.dir, "--daa", "31050", "--rounds", "1", "--funder", &funder, "--funding", &coins, "--out-dir", &wa, "--feed-log", &fa1, "--feed-log", &fa2, "--anchor", &lib.anchors[11], "--registry", &lib.registry, "--jobs", "liquidate"]);
    assert!(out.contains("liquidate: side B of") && out.contains("a step of several legs"), "{out}");
    let made = h.objs_if(&format!("{wa}/dry-run"), "either-statement");
    assert!(made.iter().any(|f| matches!(obj_of(f), BilateralObj::Either(EitherObj::Statement { said, .. }) if kpf_protocol::thin::PosWithdraw::read(&said).is_some_and(|tk| tk.cut() != 0 && tk.skip == 0))), "the loop states a step: {made:?}");
}

/// Two fills of one market and one direction (B long 10 at 10 and 5 at 11, A behind R): `position merge` says why and
/// sends nothing (docs/DESIGN-LAYOUT-W3.md, "STEP-LEGS", SL.4).
#[test]
fn a_merge_of_one_market_and_one_direction_is_refused() {
    let mut h = H::new("steplegs-merge");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let m1 = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12, &[]);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (d, _) = h.build(&a, &["reserve", "open", "--form", "bilateral", "--market", &m1, "--held", "300", "--lib", &lib.genesis, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &s(&h, "KpfResOpenBilateral")]);
    let mut r = h.obj(&d, "either-reserve", 30_100);
    let takes = h.objs(&lib.dir, "script-KpfResTakeLeg", 30_050);
    let mut pos = vec![];
    for (k, (units, price)) in [("10", "10"), ("5", "11")].into_iter().enumerate() {
        let (d, _) = h.build(&a, &["order", "place", "--lib-unchecked", "--reserve", &r, "--direction", "short", "--market", &m1, "--units", units, "--price", price, "--anchor", &lib.anchors[1 + 2 * k], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlace")]);
        let oa = h.obj(&d, "either-order", 30_200);
        let (d, _) = h.build(&b, &["order", "place", "--takes-behind", "--margin", "20", "--direction", "long", "--market", &m1, "--units", units, "--price", price, "--anchor", &lib.anchors[2 + 2 * k], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &s(&h, "KpfOrderPlace")]);
        let ob = h.obj(&d, "either-order", 30_200);
        let (d, _) = h.build(&funder, &["order", "match", "--long", &ob, "--short", &oa, "--reserve", &r, "--take", &takes[0], "--script", &s(&h, "KpfOrderMatchBehind")]);
        r = h.obj(&d, "either-reserve", 30_300);
        pos.push(h.obj(&d, "either-position", 30_300));
    }
    let err = h.refused(&funder, &["position", "merge", "--position", &pos[0], "--with", &pos[1], "--script", &s(&h, "KpfBiMergeBehind")]);
    assert!(err.contains("two legs of one market and one direction") && err.contains("keep the two apart"), "{err}");
}

// ------------------------------------------------------------------------------------------- the Indexer's node
// ------------------------------------------------------------------------------------------- the Indexer's node

/// The node: its DAA score goes up by one each time it is waited on, to `end`; it answers the outputs of a table by
/// address, the chain by the block asked from, and its blocks (as `indexer_cli.rs`).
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

/// `kpf` run in this process against the node of `st`.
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

/// The outputs under a covenant that stand after `txs`, in order, by address, as the node lists them.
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

// ------------------------------------------------------------------------------------------- the harness

fn obj_of(f: &str) -> BilateralObj {
    BilateralObj::decode(&kpf_protocol::error::from_hex(read(f)["bilateral"].as_str().unwrap()).unwrap()).unwrap()
}

fn note_of(f: &str) -> ExitNote {
    let BilateralObj::Offer(o) = obj_of(f) else { panic!("{f} is not an offer note") };
    ExitNote::of_offer(&o).unwrap_or_else(|| panic!("{f} is an offered side, not a ticket"))
}

fn name_of(f: &str) -> String {
    PathBuf::from(f).file_name().unwrap().to_string_lossy().into_owned()
}

/// `f` copied into the folder `dir`, landed at `daa`.
fn into(dir: &str, f: &str, daa: u64) -> String {
    let mut v = read(f);
    v["daa"] = json!(daa);
    let p = format!("{dir}/{}", PathBuf::from(f).file_name().unwrap().to_string_lossy());
    std::fs::write(&p, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    p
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
    fn run(&self, args: &[&str]) -> (bool, String, String) {
        let o = Command::new(env!("CARGO_BIN_EXE_kpf")).args(args).output().expect("run kpf");
        (o.status.success(), String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned())
    }
    fn ok(&self, args: &[&str]) -> String {
        let (ok, out, err) = self.run(args);
        assert!(ok, "kpf {args:?} failed:\n{err}\n{out}");
        out
    }
    fn refused(&mut self, funder: &str, args: &[&str]) -> String {
        let fund = self.funding_at(100_000, 0);
        let mut a: Vec<&str> = args.to_vec();
        a.extend(["--funder", funder, "--funding", &fund]);
        let (ok, out, err) = self.run(&a);
        assert!(!ok, "kpf {a:?} should have failed:
{out}");
        err
    }
    /// The files of `kind` in `dir`, none where `dir` is not there.
    fn objs_if(&self, dir: &str, kind: &str) -> Vec<String> {
        if !std::path::Path::new(dir).exists() {
            return vec![];
        }
        let want = format!("-{}.json", kind.replace(' ', "-"));
        let mut all: Vec<String> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).filter(|p| p.to_string_lossy().ends_with(&want)).map(|p| p.display().to_string()).collect();
        all.sort();
        all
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
        let txs: Vec<String> = out.lines().filter_map(|l| l.strip_prefix("written: ")).filter(|f| f.ends_with("-tx.json")).map(String::from).collect();
        let anchors_files = self.objs(&dir, "bilateral-anchor", 30_050);
        Lib { dir, genesis: txs[0].clone(), registry: txs[1].clone(), anchors: anchors_files }
    }
    fn funding_at(&mut self, kas: u64, daa: u64) -> String {
        self.n += 1;
        let txid = format!("{:064x}", 0xe34_0000u64 + self.n as u64);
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

fn read(f: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap()
}

const FEED: &str = "kpf feed definition v1\nquantity: example underlying\nunit: KAS per whole unit\nsources: median of three named public sources\ntime: the price at the DAA score t0, mapped to the accepting block's timestamp\nsessions: always open\n";

fn position_of(f: &str) -> Either {
    let BilateralObj::Either(EitherObj::Position(p)) = obj_of(f) else { panic!("{f} is not a position with a side behind") };
    p
}

fn reserve_of(f: &str) -> Reserve {
    let BilateralObj::Either(EitherObj::Reserve { r, .. }) = obj_of(f) else { panic!("{f} is not a reserve of a bilateral registry") };
    r
}

impl H {
    fn build_at(&mut self, funder: &str, args: &[&str], daa: u64) -> (String, String) {
        let fund = self.funding_at(100_000, daa);
        self.n += 1;
        let out = self.p(&format!("out{}", self.n));
        let mut a: Vec<&str> = args.to_vec();
        a.extend(["--funder", funder, "--funding", &fund, "--out-dir", &out]);
        let stdout = self.ok(&a);
        assert!(stdout.contains("not submitted"), "{stdout}");
        (format!("{out}/dry-run"), stdout)
    }
}

/// The ticket a file keeps, its leg and keeps among it (the file's `ticket`: build L).
fn ticket_of(f: &str) -> ExitNote {
    let t = &read(f)["ticket"];
    ExitNote { k: t["k"].as_i64().unwrap(), keep_lo: t["keep_lo"].as_i64().unwrap(), keep_hi: t["keep_hi"].as_i64().unwrap(), ..note_of(f) }
}

fn feed_line(tick: u64, p: f64) -> String {
    format!("{}
", json!({"tick": tick, "t": 1_700_000_000_000u64 + tick * 100, "p": p}))
}
