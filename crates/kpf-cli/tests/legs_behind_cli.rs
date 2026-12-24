//! Several legs behind a reserve at the command line (build LEGS, docs/DESIGN-LAYOUT-W3.md 3.3, 4.1 and "As built, build
//! LEGS"), from files, with no node but the Indexer's of a script (`node::set_test_wire`: no socket is opened); every
//! transaction is verified in the script engine before its files are written.
//!
//! - `a_mark_and_a_part_of_two_legs`: A behind its reserve R and B in the position enter a position in each of two
//!   markets, merged; A (behind) marks the two at a price each (`position mark --prices`), told the mark of 2 legs and R
//!   before and after; `statement apply` with R (`KpfBiApplyWithdrawLegsBehind`) writes the position (each leg from its
//!   price) and R; B (in the position) parts leg 1 (`position withdraw --cut 4 --leg 1`), applied. Refused: one price for
//!   two markets, a leg that is not there, a cut of all of a leg's units.
//! - `a_tickets_part_of_leg_2`: B's ticket on leg 2 keeping units, refused before build LEGS, is placed; a key of
//!   neither side (C) executes it at a price each (`position exit --execute --prices`): a part of leg 2 to the keep, the
//!   fee out of B's margin, the ticket written again; applied with R.
//! - `the_indexer_rebuilds_a_mark_of_two_legs`: `registry sync` reads the mark's statement and its apply from the chain
//!   and writes the position after it (each leg at its price) and R after it.
//! - `the_loop_applies_a_mark_of_two_legs`: A's loop applies A's mark of two legs once it stood; B's loop judges it right
//!   at the readings of the two markets.
//! - `both_behind_keeps_one_market_a_position`: both sides behind their reserves, a position in each of two markets:
//!   `position merge` refuses to join them (the founder's decision 5).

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

/// A behind its reserve R (300 KAS), B in the position with 40 KAS a market: A long 10 at 10 in the first market, short
/// 5 at 20 in the second, merged into one position of two legs. The merged position (landed at 30,400), R after the two
/// takes, the two markets, and every transaction in order.
fn two_legs(h: &mut H, lib: &Lib, m1: &str, m2: &str, a: &str, b: &str, funder: &str) -> (String, String, Vec<Transaction>) {
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let mut txs = vec![];
    let (d, _) = h.build(a, &["reserve", "open", "--form", "bilateral", "--market", m1, "--held", "300", "--lib", &lib.genesis, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &s(h, "KpfResOpenBilateral")]);
    txs.push(tx_in(&d));
    let mut r = h.obj(&d, "either-reserve", 30_100);
    let takes = h.objs(&lib.dir, "script-KpfResTakeLeg", 30_050);
    let mut pos = vec![];
    for (k, (market, way_a, units, price)) in [(m1, "long", "10", "10"), (m2, "short", "5", "20")].into_iter().enumerate() {
        let way_b = if way_a == "long" { "short" } else { "long" };
        let (d, out) = h.build(a, &["order", "place", "--lib-unchecked", "--reserve", &r, "--direction", way_a, "--market", market, "--units", units, "--price", price, "--anchor", &lib.anchors[1 + 2 * k], "--registry", &lib.registry, "--script", &s(h, "KpfOrderPlace")]);
        assert!(out.contains("MARKED"), "{out}");
        txs.push(tx_in(&d));
        let oa = h.obj(&d, "either-order", 30_200);
        let (d, _) = h.build(b, &["order", "place", "--takes-behind", "--margin", "40", "--direction", way_b, "--market", market, "--units", units, "--price", price, "--anchor", &lib.anchors[2 + 2 * k], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &s(h, "KpfOrderPlace")]);
        txs.push(tx_in(&d));
        let ob = h.obj(&d, "either-order", 30_200);
        let (l, sh) = if way_a == "long" { (oa, ob) } else { (ob, oa) };
        let (d, _) = h.build(funder, &["order", "match", "--long", &l, "--short", &sh, "--reserve", &r, "--take", &takes[0], "--script", &s(h, "KpfOrderMatchBehind")]);
        txs.push(tx_in(&d));
        r = h.obj(&d, "either-reserve", 30_300);
        pos.push(h.obj(&d, "either-position", 30_300));
    }
    let (d, out) = h.build_at(funder, &["position", "merge", "--position", &pos[0], "--with", &pos[1], "--script", &s(h, "KpfBiMergeBehind")], 30_300);
    assert!(out.contains("one position of 2 legs"), "{out}");
    txs.push(tx_in(&d));
    (h.obj(&d, "either-position", 30_400), r, txs)
}

/// The prices of `p`'s legs: `x1` for the first market's (entered at 10) and `x2` for the second's, in the legs' order.
fn prices(p: &Either, x1: &str, x2: &str) -> String {
    p.x.legs.iter().map(|l| if l.entry == 10 * UNIT { x1 } else { x2 }).collect::<Vec<_>>().join(",")
}

/// The place (1 or 2) of the leg of `p` entered at `entry`.
fn leg_at(p: &Either, entry: i64) -> usize {
    p.x.legs.iter().position(|l| l.entry == entry).expect("the leg") + 1
}

#[test]
fn a_mark_and_a_part_of_two_legs() {
    let mut h = H::new("legs-cli");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let m1 = h.market("market.json", "feed.txt", FEED);
    let m2 = h.market("market2.json", "feed2.txt", &FEED.replace("example underlying", "a second underlying"));
    let lib = h.lib(&funder, 12, &[]);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (pos, r, _) = two_legs(&mut h, &lib, &m1, &m2, &a, &b, &funder);
    let p = position_of(&pos);
    assert_eq!(p.x.legs.len(), 2);
    assert!(p.legs_markable());
    let st = s(&h, "KpfBiStateLegsBehind");
    // One price for two markets, a leg that is not there, a cut of all of a leg's units: refused (all of them is the leg
    // out, `position close --leg`: docs/DESIGN-LEG-OUT.md).
    let err = h.refused(&a, &["position", "mark", "--position", &pos, "--price", "12", "--t0", "31400", "--reserve", &r, "--script", &st]);
    assert!(err.contains("--prices"), "{err}");
    let xs = prices(&p, "12", "18");
    let err = h.refused(&a, &["position", "mark", "--position", &pos, "--prices", &xs, "--cut", "1", "--leg", "3", "--t0", "31400", "--reserve", &r, "--script", &st]);
    assert!(err.contains("--leg 3: the position has 2 legs"), "{err}");
    let err = h.refused(&b, &["position", "withdraw", "--position", &pos, "--side", "b", "--prices", &xs, "--cut", "10", "--leg", &leg_at(&p, 10 * UNIT).to_string(), "--amount", "0", "--t0", "31400", "--reserve", &r, "--script", &st]);
    assert!(err.contains("all of them is the leg out"), "{err}");
    // A (behind) marks a gain of 20 + 10 KAS at 12 and 18: R is paid it at the apply.
    let (d, out) = h.build(&a, &["position", "mark", "--position", &pos, "--prices", &xs, "--t0", "31400", "--reserve", &r, "--script", &st]);
    assert!(out.contains("A MARK OF 2 LEGS") && out.contains("side A takes nothing out; the reserve is paid 30 KAS"), "{out}");
    assert!(out.contains("several legs (build LEGS"), "{out}");
    let mark = h.obj(&d, "either-statement", 31_410);
    let apply = s(&h, "KpfBiApplyWithdrawLegsBehind");
    let (d, out) = h.build(&funder, &["statement", "apply", "--statement", &mark, "--reserve", &r, "--script", &apply]);
    assert!(out.contains("applied: every leg from its price") && out.contains("the reserve is paid 30 KAS") && out.contains("KpfBiApplyWithdrawLegsBehind"), "{out}");
    let after = position_of(&h.obj(&d, "either-position", 32_020));
    for l in &after.x.legs {
        assert_eq!(l.entry, if l.dir == kpf_protocol::state::LONG { 12 * UNIT } else { 18 * UNIT }, "each leg from its price");
    }
    assert_eq!(after.x.b_margin, 50 * KAS as i64, "B's margin 80 less the 30 it lost");
    let r2 = reserve_of(&h.obj(&d, "either-reserve", 32_020));
    assert_eq!(r2.held, reserve_of(&r).held + 30 * KAS as i64, "R holds A's gain more");
    // B (in the position) parts the first market's leg by 4 at 9 and 21: B gains 15, takes nothing out.
    let k1 = leg_at(&p, 10 * UNIT).to_string();
    let xs = prices(&p, "9", "21");
    let (d, out) = h.build(&b, &["position", "withdraw", "--position", &pos, "--side", "b", "--prices", &xs, "--cut", "4", "--leg", &k1, "--amount", "0", "--t0", "31400", "--reserve", &r, "--script", &st]);
    assert!(out.contains(&format!("a part: leg {k1} cut by 4 of its 10 units at 9 KAS (6 stay)")), "{out}");
    let part = h.obj(&d, "either-statement", 31_410);
    let (d, out) = h.build(&funder, &["statement", "apply", "--statement", &part, "--reserve", &r, "--script", &apply]);
    assert!(out.contains("applied: every leg from its price"), "{out}");
    let after = position_of(&h.obj(&d, "either-position", 32_020));
    assert_eq!(after.x.legs[leg_at(&p, 10 * UNIT) - 1].size, 6 * UNIT, "the leg cut to 6");
    let r3 = reserve_of(&h.obj(&d, "either-reserve", 32_020));
    assert_eq!(r3.rows.iter().map(|x| x.gross).sum::<i64>(), 11 * UNIT, "R's rows lose the 4 units cut");
    assert!(r3.held - r3.owed >= r3.floors());
}

/// B's ticket on leg 2 (the second market's: B long 5 at 20, its stop the low level) keeps 2 units at 19; a key of
/// neither side (C) executes it at 18.9 (and 10 in the first market): a part of leg 2 by 3 units, the fee out of B's
/// margin, the ticket written again; applied with R, the leg goes on with 2 units and the ticket stands.
#[test]
fn a_tickets_part_of_leg_2() {
    let mut h = H::new("legs-cli-ticket");
    let (funder, a, b, c) = (h.key("funder"), h.key("a"), h.key("b"), h.key("c"));
    let m1 = h.market("market.json", "feed.txt", FEED);
    let m2 = h.market("market2.json", "feed2.txt", &FEED.replace("example underlying", "a second underlying"));
    let lib = h.lib(&funder, 12, &[]);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (pos, r, _) = two_legs(&mut h, &lib, &m1, &m2, &a, &b, &funder);
    let p = position_of(&pos);
    let k2 = leg_at(&p, 20 * UNIT).to_string();
    let place = s(&h, "KpfOfferPlaceBilateral");
    let (d, out) = h.build(&b, &["position", "exit", "--position", &pos, "--side", "b", "--stop", "19", "--stop-keep", "2", "--leg", &k2, "--daa", "31000", "--anchor", &lib.anchors[7], "--registry", &lib.registry, "--script", &place]);
    assert!(out.contains(&format!("THE LEG: {k2}")), "{out}");
    let t = h.obj(&d, "offered-side", 31_010);
    let n = ticket_of(&t);
    assert_eq!((n.k, n.keep_lo), (k2.parse::<i64>().unwrap(), 2 * UNIT), "the file keeps the leg and the keep");
    let xs = prices(&p, "10", "18.9");
    let (d, out) = h.build(&c, &["position", "exit", "--execute", "--lib-unchecked", "--registry-unchecked", "--ticket", &t, "--position", &pos, "--prices", &xs, "--t0", "31100", "--reserve", &r, "--script", &s(&h, "KpfBiStateLegsBehind")]);
    assert!(out.contains("a part of side B through its ticket") && out.contains("a key of neither side: it writes no time; the ticket stands") && out.contains("out of side B's margin"), "{out}");
    let stf = h.obj(&d, "either-statement", 31_110);
    let BilateralObj::Either(EitherObj::Statement { said, .. }) = obj_of(&stf) else { panic!("a statement") };
    let tk = kpf_protocol::thin::PosWithdraw::read(&said).unwrap();
    assert_eq!((tk.amount, tk.cut_k(), tk.cut()), (20_000_000, k2.parse::<i64>().unwrap(), 3 * UNIT), "the fee the amount, leg 2 cut to the keep");
    let t2 = h.obj(&d, "offered-side", 31_110);
    assert_eq!(ticket_of(&t2), n, "the ticket written again as it was");
    let (d, out) = h.build(&funder, &["statement", "apply", "--statement", &stf, "--reserve", &r, "--script", &s(&h, "KpfBiApplyWithdrawLegsBehind")]);
    assert!(out.contains("applied: every leg from its price"), "{out}");
    let after = position_of(&h.obj(&d, "either-position", 31_720));
    assert_eq!(after.x.legs[k2.parse::<usize>().unwrap() - 1].size, 2 * UNIT, "leg 2 keeps 2");
    assert!(n.of_249(&after), "the ticket stands after another key's part");
}

/// The Indexer (`registry sync`) of a folder that holds the merged position and R: a chain block with A's mark of the
/// two legs at 12 and 18, then one with its apply. It writes the statement, then the position after it (each leg at its
/// price) and R after it (A's gain of 30 KAS in it).
#[test]
fn the_indexer_rebuilds_a_mark_of_two_legs() {
    let mut h = H::new("legs-idx");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let m1 = h.market("market.json", "feed.txt", FEED);
    let m2 = h.market("market2.json", "feed2.txt", &FEED.replace("example underlying", "a second underlying"));
    // (The copies of the exit's scripts are not on this test's node: the library is written without them.)
    let lib = h.lib(&funder, 12, &["--no-copies"]);
    let (pos, r, txs) = two_legs(&mut h, &lib, &m1, &m2, &a, &b, &funder);
    let p = position_of(&pos);
    let st = h.obj(&lib.dir, "script-KpfBiStateLegsBehind", 30_050);
    let (d, _) = h.build(&a, &["position", "mark", "--position", &pos, "--prices", &prices(&p, "12", "18"), "--t0", "31400", "--reserve", &r, "--script", &st]);
    let mark_tx = tx_in(&d);
    let mark = h.obj(&d, "either-statement", 31_410);
    let (d, _) = h.build(&funder, &["statement", "apply", "--statement", &mark, "--reserve", &r, "--script", &h.obj(&lib.dir, "script-KpfBiApplyWithdrawLegsBehind", 30_050)]);
    let apply_tx = tx_in(&d);
    let d2 = h.p("registry");
    std::fs::create_dir_all(&d2).unwrap();
    into(&d2, &pos, 30_400);
    into(&d2, &r, 30_400);
    let genesis_txs: Vec<(Transaction, u64)> = [&lib.genesis, &lib.registry].iter().map(|f| (kpf_protocol::tx::tx_from_rpc_json(&read(f)["transaction"]).unwrap(), 30_050)).collect();
    let mut all = genesis_txs.clone();
    all.extend(txs.iter().map(|t| (t.clone(), 30_400)));
    let sync: Vec<String> = ["registry", "sync", "--dir", &d2, "--lib", &lib.genesis, "--registry", &lib.registry, "--node", "ws://fake:1"].iter().map(|s| s.to_string()).collect();
    let st0 = Rc::new(RefCell::new(Shared { daa: 30_950, end: 30_960, sink: "c0".into(), outputs: standing(&all), chain: BTreeMap::new(), blocks: BTreeMap::new() }));
    run_args(sync.clone(), st0).unwrap();
    all.push((mark_tx.clone(), 31_410));
    let mut blocks = BTreeMap::new();
    block(&mut blocks, "c1", 31_410, std::slice::from_ref(&mark_tx));
    let st1 = Rc::new(RefCell::new(Shared { daa: 31_500, end: 31_510, sink: "c1".into(), outputs: standing(&all), chain: [("c0".to_string(), answer(&[("c1", std::slice::from_ref(&mark_tx))], &[]))].into_iter().collect(), blocks: blocks.clone() }));
    run_args(sync.clone(), st1).unwrap();
    assert_eq!(h.objs_if(&d2, "either-statement").len(), 1, "the mark's statement is written");
    all.push((apply_tx.clone(), 32_020));
    block(&mut blocks, "c2", 32_020, std::slice::from_ref(&apply_tx));
    let st2 = Rc::new(RefCell::new(Shared { daa: 32_100, end: 32_110, sink: "c2".into(), outputs: standing(&all), chain: [("c1".to_string(), answer(&[("c2", std::slice::from_ref(&apply_tx))], &[]))].into_iter().collect(), blocks }));
    run_args(sync, st2).unwrap();
    let ps: Vec<Either> = h.objs_if(&d2, "either-position").iter().map(|f| position_of(f)).collect();
    assert!(ps.iter().any(|q| q.x.legs.len() == 2 && q.x.legs.iter().all(|l| l.entry == 12 * UNIT || l.entry == 18 * UNIT)), "the position after the mark is written: {:?}", ps.iter().map(|q| q.x.legs.iter().map(|l| l.entry).collect::<Vec<_>>()).collect::<Vec<_>>());
    let held = reserve_of(&r).held;
    let rs: Vec<Reserve> = h.objs_if(&d2, "either-reserve").iter().map(|f| reserve_of(f)).collect();
    assert!(rs.iter().any(|x| x.held == held + 30 * KAS as i64), "R after the mark is written: {:?}", rs.iter().map(|x| x.held).collect::<Vec<_>>());
}

/// The loop (build LEGS): A's own mark of the two legs at 12 and 18, stood, is applied by A's loop with R
/// (`KpfBiApplyWithdrawLegsBehind`), the position written with each leg from its price; B's loop, reading 12 and 18 in
/// the two markets, judges it right and disputes nothing.
#[test]
fn the_loop_applies_a_mark_of_two_legs() {
    let mut h = H::new("legs-loop");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let m1 = h.market("market.json", "feed.txt", FEED);
    let m2 = h.market("market2.json", "feed2.txt", &FEED.replace("example underlying", "a second underlying"));
    let lib = h.lib(&funder, 12, &[]);
    let (pos, r, _) = two_legs(&mut h, &lib, &m1, &m2, &a, &b, &funder);
    let p = position_of(&pos);
    let (f1, f2) = (h.p("feed1.log"), h.p("feed2.log"));
    std::fs::write(&f1, feed_line(31_400, 12.0)).unwrap();
    std::fs::write(&f2, feed_line(31_400, 18.0)).unwrap();
    let (fa1, fa2) = (format!("{m1}={f1}"), format!("{m2}={f2}"));
    let coins = h.funding_at(1_000, 30_000);
    let round = |h: &H, keys: &str, w: &str, daa: &str| -> String {
        h.ok(&["executor", "run", "--dir", w, "--keys", keys, "--key", keys, "--bond-max", "100", "--scripts", &lib.dir, "--daa", daa, "--rounds", "1", "--funder", &funder, "--funding", &coins, "--out-dir", w, "--feed-log", &fa1, "--feed-log", &fa2, "--anchor", &lib.anchors[11], "--registry", &lib.registry, "--jobs", "keep,watch"])
    };
    let st = h.obj(&lib.dir, "script-KpfBiStateLegsBehind", 30_050);
    let (d, _) = h.build(&a, &["position", "mark", "--position", &pos, "--prices", &prices(&p, "12", "18"), "--t0", "31400", "--reserve", &r, "--script", &st]);
    let mark = h.obj(&d, "either-statement", 31_410);
    let wb = h.p("loop-b");
    std::fs::create_dir_all(&wb).unwrap();
    into(&wb, &r, 30_400);
    into(&wb, &mark, 31_410);
    let out = round(&h, &b, &wb, "31500");
    assert!(!out.contains("WRONG:"), "A's mark at the readings is right: {out}");
    assert!(h.objs_if(&format!("{wb}/dry-run"), "either-pointed").is_empty(), "B's loop disputes nothing: {out}");
    let wa = h.p("loop-a");
    std::fs::create_dir_all(&wa).unwrap();
    into(&wa, &r, 30_400);
    into(&wa, &mark, 31_410);
    let out = round(&h, &a, &wa, "32020");
    assert!(out.contains("apply: the mark") && out.contains("applied with reserve"), "{out}");
    let made = h.objs_if(&format!("{wa}/dry-run"), "either-position");
    assert!(made.iter().any(|f| position_of(f).x.legs.iter().all(|l| l.entry == 12 * UNIT || l.entry == 18 * UNIT)), "the loop's apply writes each leg from its price: {made:?}");
}

/// Both sides behind (cell c): A long behind RA and B short behind RB, a position in each of two markets. `position
/// merge` refuses to join them: the tool keeps one market a position there (the founder's decision 5).
#[test]
fn both_behind_keeps_one_market_a_position() {
    let mut h = H::new("legs-cell-c");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let m1 = h.market("market.json", "feed.txt", FEED);
    let m2 = h.market("market2.json", "feed2.txt", &FEED.replace("example underlying", "a second underlying"));
    let lib = h.lib(&funder, 12, &[]);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (d, _) = h.build(&a, &["reserve", "open", "--form", "bilateral", "--market", &m1, "--held", "300", "--lib", &lib.genesis, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &s(&h, "KpfResOpenBilateral")]);
    let mut ra = h.obj(&d, "either-reserve", 30_100);
    let open2 = h.obj(&d, "script-KpfResOpenBilateral", 30_050);
    let (d, _) = h.build(&b, &["reserve", "open", "--form", "bilateral", "--market", &m1, "--held", "300", "--lib", &lib.genesis, "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &open2]);
    let mut rb = h.obj(&d, "either-reserve", 30_100);
    let takes = h.objs(&lib.dir, "script-KpfResTakeLeg", 30_050);
    let mut pos = vec![];
    for (k, market) in [&m1, &m2].into_iter().enumerate() {
        let (d, _) = h.build(&a, &["order", "place", "--lib-unchecked", "--reserve", &ra, "--direction", "long", "--market", market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[2 + 2 * k], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlace")]);
        let long = h.obj(&d, "either-order", 30_200);
        let (d, _) = h.build(&b, &["order", "place", "--lib-unchecked", "--reserve", &rb, "--direction", "short", "--market", market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[3 + 2 * k], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlace")]);
        let short = h.obj(&d, "either-order", 30_200);
        let (d, _) = h.build(&funder, &["order", "match", "--long", &long, "--short", &short, "--reserve", &ra, "--reserve", &rb, "--take", &takes[0], "--take", &takes[1], "--script", &s(&h, "KpfOrderMatchBehind"), "--daa", &(31_000 + 100 * k).to_string()]);
        pos.push(h.obj(&d, "either-position", 31_000 + 100 * k as u64));
        let rs = h.objs(&d, "either-reserve", 31_000 + 100 * k as u64);
        let sid_a = read(&ra)["sid"].clone();
        (ra, rb) = if read(&rs[0])["sid"] == sid_a { (rs[0].clone(), rs[1].clone()) } else { (rs[1].clone(), rs[0].clone()) };
    }
    let err = h.refused(&funder, &["position", "merge", "--position", &pos[0], "--with", &pos[1], "--script", &s(&h, "KpfBiMergeBehind")]);
    assert!(err.contains("both sides are behind their reserves: the tool keeps one market a position there"), "{err}");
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
