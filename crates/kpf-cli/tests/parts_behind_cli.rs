//! Parts on the 249 form at the command line (docs/DESIGN-PORTS-LIVE.md, "As built, parts on the 249 form (P2)"), from
//! files, with no node but the Indexer's of a script (`node::set_test_wire`: no socket is opened); every transaction is
//! verified in the script engine before its files are written.
//!
//! - `a_part_by_either_side_with_one_behind`: `position exit --units N` and `position withdraw --cut N` of a side in the
//!   position, `position mark --cut N` of the side behind (`position exit --units N` routes to it), told before they are
//!   signed what moves, the floor on what stays, the counter margins scaled, the reserve's floors after it, the tickets
//!   it ends, the least a part cuts (review IR19-3), and (a side behind's part) what it pays the other side of its margin
//!   at the apply (review IR19-2); `statement apply` writing the position and the reserve after it.
//! - `the_refusals`: a cut of all the units, of none, an amount beyond what is above the floor on what stays, a side
//!   below its own line (review IR16-1: a part and a plain mark), an amount by a side behind, a reserve that would not
//!   pay, a flag of the 183 form.
//! - `a_part_of_both_behind`: `position mark --side a --cut N` with both reserves and the companion's copy, told both
//!   reserves' floors after it; applied with both; a side that lost parts too, its own reserve paying.
//! - `the_loop_applies_and_disputes_a_part_and_the_part_pays_the_other_side`: A's own loop applies its part once it
//!   stood; B's loop disputes a part of A's at a lied price and sends the dispute of point 2 (review IR19-5); a part of
//!   the side behind pays the side in the position its margin on the cut units at the apply (review IR19-2), and that
//!   side's loop, with job settle or without, states nothing for it.
//! - `the_indexer_rebuilds_the_position_and_the_reserve_after_a_part`: `registry sync` reads the part's statement and
//!   its apply from the chain and writes the position after it (the leg cut, the counter margins scaled) and the
//!   reserve after it (the piece out).
//! - `a_step_of_two_markets_and_the_indexer` (build STEP-LEGS, docs/DESIGN-LAYOUT-W3.md): `position liquidate` of a
//!   position of two markets behind a reserve states the step of its largest leg (`--leg K` another), applied with the
//!   reserve; where no cut restores, the whole naming its largest leg; `registry sync` writes the step's position and
//!   reserve.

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
/// The scale of the market's units.
const UNIT: i64 = 100_000_000;

/// B's reserve R (`held` KAS) facing A: B behind R short 10 at 10, A long in the position with 20 KAS; the position and R
/// after its take, landed at 30,900; and the transactions, in order.
fn facing(h: &mut H, lib: &Lib, market: &str, b: &str, a: &str, funder: &str, held: &str, k: usize) -> (String, String, Vec<Transaction>) {
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let mut txs = vec![];
    let (d, _) = h.build(b, &["reserve", "open", "--form", "bilateral", "--market", market, "--held", held, "--lib", &lib.genesis, "--anchor", &lib.anchors[3 * k], "--registry", &lib.registry, "--script", &s(h, "KpfResOpenBilateral")]);
    txs.push(tx_in(&d));
    let r = h.obj(&d, "either-reserve", 30_100);
    let (d, _) = h.build(b, &["order", "place", "--reserve", &r, "--direction", "short", "--market", market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[3 * k + 1], "--registry", &lib.registry, "--script", &s(h, "KpfOrderPlace")]);
    txs.push(tx_in(&d));
    let short = h.obj(&d, "either-order", 30_200);
    let (d, _) = h.build(a, &["order", "place", "--takes-behind", "--margin", "20", "--direction", "long", "--market", market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[3 * k + 2], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &s(h, "KpfOrderPlace")]);
    txs.push(tx_in(&d));
    let long = h.obj(&d, "either-order", 30_200);
    let takes = h.objs(&lib.dir, "script-KpfResTakeLeg", 30_050);
    let (d, _) = h.build(funder, &["order", "match", "--long", &long, "--short", &short, "--reserve", &r, "--take", &takes[0], "--script", &s(h, "KpfOrderMatchBehind")]);
    txs.push(tx_in(&d));
    (h.obj(&d, "either-position", 30_900), h.obj(&d, "either-reserve", 30_900), txs)
}

/// A long behind RA, B short behind RB, 10 at 10, of `ha` and `hb` KAS: the position and both reserves after their takes.
fn both(h: &mut H, lib: &Lib, market: &str, a: &str, b: &str, funder: &str, ha: &str, hb: &str) -> (String, String, String) {
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (d, _) = h.build(a, &["reserve", "open", "--form", "bilateral", "--market", market, "--held", ha, "--lib", &lib.genesis, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &s(h, "KpfResOpenBilateral")]);
    let ra = h.obj(&d, "either-reserve", 30_100);
    let open2 = h.obj(&d, "script-KpfResOpenBilateral", 30_050);
    let (d, _) = h.build(b, &["reserve", "open", "--form", "bilateral", "--market", market, "--held", hb, "--lib", &lib.genesis, "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &open2]);
    let rb = h.obj(&d, "either-reserve", 30_100);
    let place = s(h, "KpfOrderPlace");
    let (d, _) = h.build(a, &["order", "place", "--reserve", &ra, "--direction", "long", "--market", market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[2], "--registry", &lib.registry, "--script", &place]);
    let long = h.obj(&d, "either-order", 30_200);
    let place2 = h.obj(&d, "script-KpfOrderPlace", 30_050);
    let (d, _) = h.build(b, &["order", "place", "--reserve", &rb, "--direction", "short", "--market", market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[3], "--registry", &lib.registry, "--script", &place2]);
    let short = h.obj(&d, "either-order", 30_200);
    let takes = h.objs(&lib.dir, "script-KpfResTakeLeg", 30_050);
    let (d, _) = h.build(funder, &["order", "match", "--long", &long, "--short", &short, "--reserve", &ra, "--reserve", &rb, "--take", &takes[0], "--take", &takes[1], "--script", &s(h, "KpfOrderMatchBehind"), "--daa", "30900"]);
    let pos = h.obj(&d, "either-position", 30_900);
    let rs = h.objs(&d, "either-reserve", 30_900);
    let sid_a = read(&ra)["sid"].clone();
    let (ra2, rb2) = if read(&rs[0])["sid"] == sid_a { (rs[0].clone(), rs[1].clone()) } else { (rs[1].clone(), rs[0].clone()) };
    (pos, ra2, rb2)
}

/// The position of a file of this form.
fn position_of(f: &str) -> Either {
    let BilateralObj::Either(EitherObj::Position(p)) = obj_of(f) else { panic!("{f} is not a position with a side behind") };
    p
}

/// The reserve of a file of this form.
fn reserve_of(f: &str) -> Reserve {
    let BilateralObj::Either(EitherObj::Reserve { r, .. }) = obj_of(f) else { panic!("{f} is not a reserve of a bilateral registry") };
    r
}

fn feed_line(tick: u64, p: f64) -> String {
    format!("{}\n", json!({"tick": tick, "t": 1_700_000_000_000u64 + tick * 100, "p": p}))
}

/// Cell (a) and (b): A long 10 at 10 in the position with 20 KAS against B behind R (300 KAS). A's part of 4 at 12 by
/// `position exit --units 4`: told before it is signed that 6 units stay at 12, A takes out 36.04 KAS (its due 40 less
/// its floor on 6 units at 12, 3.96), B's ask scaled 5 to 3, R's floors 5 to 3.6 and its row 10 to 6 units, and which
/// tickets end. `position withdraw --cut 4 --amount 0` states it taking nothing out; `statement apply` with R writes the
/// position (6 units from 12, A's margin 40) and R (its floors 3.6, 6 units). B's part of 4 at 9 by `position mark --cut
/// 4`: B takes nothing out; told that A's margin, 10 KAS after B's gain, scales with the leg to 6 and 4 KAS are paid to
/// A's key at the apply, and what a false close of B's then stakes (0.6 KAS) against what stays (review IR19-2); the least
/// a part cuts (0.05 of a unit: review IR19-3); `position exit --units 4 --side b` routes to it.
#[test]
fn a_part_by_either_side_with_one_behind() {
    let mut h = H::new("p2-one");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12, &[]);
    let st = h.obj(&lib.dir, "script-KpfBiStateBehind", 30_050);
    let (pos, r2, _) = facing(&mut h, &lib, &market, &b, &a, &funder, "300", 0);
    let (_, out) = h.build(&a, &["position", "exit", "--position", &pos, "--side", "a", "--units", "4", "--price", "12", "--t0", "31000", "--reserve", &r2, "--script", &st]);
    assert!(out.contains("position exit: a part of side a") && out.contains("`position withdraw --cut`"), "{out}");
    assert!(out.contains("A PART") && out.contains("side A cuts the leg by 4 of its 10 units at 12 KAS; 6 units stay"), "{out}");
    assert!(out.contains("side A takes out 36.04 KAS (the most with this cut: 36.04 KAS); its floor on what stays: 3.96 KAS"), "{out}");
    assert!(out.contains("B's ask (A keeps) 5 to 3 KAS"), "{out}");
    assert!(out.contains("its floors 5 to 3.6 KAS; its row of the leg 10 to 6 units, entered at 100 to 72 KAS"), "{out}");
    assert!(out.contains("TICKETS:") && out.contains("A MARK"), "{out}");
    let (d, out) = h.build(&a, &["position", "withdraw", "--position", &pos, "--side", "a", "--cut", "4", "--amount", "0", "--price", "12", "--t0", "31000", "--reserve", &r2, "--script", &st]);
    assert!(out.contains("side A takes nothing out"), "{out}");
    let part = h.obj(&d, "either-statement", 31_010);
    let (d, out) = h.build(&funder, &["statement", "apply", "--statement", &part, "--reserve", &r2, "--script", &h.obj(&lib.dir, "script-KpfBiApplyWithdrawBehind", 30_050)]);
    assert!(out.contains("applied: the leg from 12 KAS") && out.contains("a part: the leg goes on with 6 units at 12 KAS (cut by 4)") && out.contains("its floors 5 to 3.6 KAS, its gross units 10 to 6"), "{out}");
    let p2 = position_of(&h.obj(&d, "either-position", 31_620));
    assert_eq!((p2.x.legs[0].size, p2.x.legs[0].entry, p2.x.a_margin), (6 * UNIT, 1_200_000_000, 40 * KAS as i64));
    assert_eq!((p2.x.a_counter_margin, p2.x.b_counter_margin), (3 * KAS as i64, 3 * KAS as i64));
    let r3 = reserve_of(&h.obj(&d, "either-reserve", 31_620));
    assert_eq!((r3.rows[0].gross, r3.floors(), r3.held), (6 * UNIT, 360_000_000, reserve_of(&r2).held - 20 * KAS as i64));
    // B's part: nothing out; what it frees of A's margin.
    let (_, out) = h.build(&b, &["position", "mark", "--position", &pos, "--cut", "4", "--price", "9", "--t0", "31000", "--reserve", &r2, "--script", &st]);
    assert!(out.contains("side B is behind its reserve: it takes nothing out"), "{out}");
    assert!(out.contains("THE OTHER SIDE'S MARGIN (review IR19-2): side A's margin scales with the leg as the counter margins do: 6 KAS stay and 4 KAS are paid to its key when the part is applied") && out.contains("so a false close of side B's stakes 0.6 KAS against what stays, as before the part; side A states nothing for it"), "{out}");
    assert!(out.contains("THE LEAST A PART CUTS (docs/DESIGN-LAYOUT-W3.md, 3.1): the tolerance's share of the position's notional at the price (0.45 KAS) and a piece worth 0.2 KAS at the price"), "{out}");
    let (_, out) = h.build(&b, &["position", "exit", "--position", &pos, "--side", "b", "--units", "4", "--price", "9", "--t0", "31000", "--reserve", &r2, "--script", &st]);
    assert!(out.contains("`position mark --cut`") && out.contains("side B cuts the leg by 4"), "{out}");
}

/// Refused before anything is signed: a cut of all 10 units (a close), of none, an amount beyond what is above A's floor
/// on what stays; A below its own line on the whole leg at 8.2 (its due 2 KAS, its line 3.69: review IR16-1), by a part
/// and by a plain mark alike; an amount by the side behind; a part R would not pay (R of 22 KAS: 20 to pay and 3.6 of
/// floors kept); `--force` (a flag of the 183 form).
#[test]
fn the_refusals() {
    let mut h = H::new("p2-refused");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12, &[]);
    let st = h.obj(&lib.dir, "script-KpfBiStateBehind", 30_050);
    let (pos, r2, _) = facing(&mut h, &lib, &market, &b, &a, &funder, "300", 0);
    let base = |more: &[&str]| -> Vec<String> { ["position", "exit", "--position", pos.as_str(), "--side", "a", "--t0", "31000", "--reserve", r2.as_str(), "--script", st.as_str()].iter().chain(more.iter()).map(|x| x.to_string()).collect() };
    let refused = |h: &mut H, who: &str, v: Vec<String>| -> String {
        let r: Vec<&str> = v.iter().map(|x| x.as_str()).collect();
        h.refused(who, &r)
    };
    let err = refused(&mut h, &a, base(&["--units", "10", "--price", "12"]));
    assert!(err.contains("a cut of all the leg's 10 units is a close"), "{err}");
    let err = refused(&mut h, &a, base(&["--units", "0", "--price", "12"]));
    assert!(err.contains("--cut is 1 unit"), "{err}");
    let err = refused(&mut h, &a, base(&["--units", "4", "--amount", "36.05", "--price", "12"]));
    assert!(err.contains("takes out at most 36.04 KAS with this cut"), "{err}");
    let err = refused(&mut h, &a, base(&["--units", "4", "--amount", "0", "--price", "8.2"]));
    assert!(err.contains("REFUSED: side A stands below its maintenance less the tolerance on the whole leg at 8.2 KAS (its due 2 KAS, its line 3.69 KAS): it is side B's to liquidate, and its part is answered wrong (review IR16-1)"), "{err}");
    let err = h.refused(&a, &["position", "withdraw", "--position", &pos, "--side", "a", "--amount", "0.1", "--price", "8.2", "--t0", "31000", "--reserve", &r2, "--script", &st]);
    assert!(err.contains("its mark is answered wrong (review IR16-1)"), "{err}");
    let err = h.refused(&b, &["position", "mark", "--position", &pos, "--cut", "4", "--amount", "1", "--price", "9", "--t0", "31000", "--reserve", &r2, "--script", &st]);
    assert!(err.contains("a side behind takes nothing out"), "{err}");
    let err = refused(&mut h, &a, base(&["--units", "4", "--price", "12", "--force"]));
    assert!(err.contains("--force is of a position with both margins in it"), "{err}");
    let (pos, r2, _) = facing(&mut h, &lib, &market, &b, &a, &funder, "22", 1);
    let err = h.refused(&a, &["position", "exit", "--position", &pos, "--side", "a", "--units", "4", "--amount", "0", "--price", "12", "--t0", "31000", "--reserve", &r2, "--script", &st]);
    assert!(err.contains("the reserve behind does not pay this part now") && err.contains("close instead"), "{err}");
}

/// Cell (c): A long behind RA, B short behind RB, 300 KAS each. A's part of 4 at 12 by `position mark --side a --cut 4`:
/// told both reserves after it (RB pays 20 into RA; each its floors 5 to 3.6, its row 10 to 6 units); applied with both
/// (the apply beside the companion). B, which lost at 12, parts too: its own reserve RB pays RA 20.
#[test]
fn a_part_of_both_behind() {
    let mut h = H::new("p2-both");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 4, &[]);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (pos, ra, rb) = both(&mut h, &lib, &market, &a, &b, &funder, "300", "300");
    let (st, ss) = (s(&h, "KpfBiStateBehind"), s(&h, "KpfResSettleBilateral"));
    let (d, out) = h.build(&a, &["position", "mark", "--position", &pos, "--side", "a", "--cut", "4", "--price", "12", "--t0", "31000", "--reserve", &ra, "--reserve", &rb, "--script", &st, "--settle-script", &ss]);
    assert!(out.contains("A PART") && out.contains("BOTH SIDES BEHIND") && out.contains("the part at 12 KAS: side A takes nothing out; reserve") && out.contains("(side B) pays 20 KAS into reserve"), "{out}");
    assert_eq!(out.matches("its floors 5 to 3.6 KAS; its row of the leg 10 to 6 units").count(), 2, "both reserves told: {out}");
    let part = h.obj(&d, "either-statement", 31_010);
    let rb_now = h.objs(&d, "either-reserve", 30_900).into_iter().find(|f| read(f)["sid"] == read(&rb)["sid"]).unwrap_or(rb.clone());
    let (d, out) = h.build(&funder, &["statement", "apply", "--statement", &part, "--reserve", &ra, "--reserve", &rb_now, "--script", &s(&h, "KpfBiApplyWithdrawBehind"), "--settle-script", &ss]);
    assert!(out.contains("a part: the leg goes on with 6 units at 12 KAS (cut by 4)"), "{out}");
    let after: Vec<Reserve> = h.objs(&d, "either-reserve", 31_620).iter().map(|f| reserve_of(f)).collect();
    assert_eq!(after.len(), 2);
    for r in &after {
        assert_eq!((r.rows[0].gross, r.floors()), (6 * UNIT, 360_000_000), "both reserves lose the piece");
    }
    assert_eq!(position_of(&h.obj(&d, "either-position", 31_620)).x.legs[0].size, 6 * UNIT);
    // B, which lost at 12, parts: its own reserve pays.
    let (_, out) = h.build(&b, &["position", "mark", "--position", &pos, "--side", "b", "--cut", "4", "--price", "12", "--t0", "31000", "--reserve", &ra, "--reserve", &rb, "--script", &st, "--settle-script", &ss]);
    assert!(out.contains("the part at 12 KAS: side B takes nothing out; reserve") && out.contains("(side B) pays 20 KAS into reserve"), "{out}");
}

/// The loop: A's own loop applies its part once it stood (R in its folder); B's loop judges a part of A's at 13 where
/// the feed reads 10 WRONG at its price (point 2) and sends the dispute of point 2 (review IR19-5). B's part of 4 at 9
/// applied: A's margin, 10 KAS after B's gain, goes on at 6 on the 6 units that stay, and the apply pays A's key 4 KAS
/// (review IR19-2). A's own loop, with job settle or without, states nothing for it, so A's own time is not written.
#[test]
fn the_loop_applies_and_disputes_a_part_and_the_part_pays_the_other_side() {
    let mut h = H::new("p2-loop");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12, &[]);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (pos, r2, _) = facing(&mut h, &lib, &market, &b, &a, &funder, "300", 0);
    let st = s(&h, "KpfBiStateBehind");
    let feed = h.p("feed.log");
    std::fs::write(&feed, feed_line(31_000, 12.0)).unwrap();
    let feed_arg = format!("{market}={feed}");
    let coins = h.funding_at(1_000, 30_000);
    let round = |h: &H, keys: &str, w: &str, daa: &str, jobs: &str| -> String {
        h.ok(&["executor", "run", "--dir", w, "--keys", keys, "--key", keys, "--bond-max", "100", "--scripts", &lib.dir, "--daa", daa, "--rounds", "1", "--funder", &funder, "--funding", &coins, "--out-dir", w, "--feed-log", &feed_arg, "--anchor", &lib.anchors[11], "--registry", &lib.registry, "--jobs", jobs])
    };
    // A's own part, stood: applied by its loop.
    let (d, _) = h.build(&a, &["position", "withdraw", "--position", &pos, "--side", "a", "--cut", "4", "--amount", "0", "--price", "12", "--t0", "31000", "--reserve", &r2, "--script", &st]);
    let part = h.obj(&d, "either-statement", 31_010);
    let wa = h.p("loop-a");
    std::fs::create_dir_all(&wa).unwrap();
    into(&wa, &r2, 30_900);
    into(&wa, &part, 31_010);
    let out = round(&h, &a, &wa, "31620", "keep,watch");
    assert!(out.contains("apply: the mark") && out.contains("applied with reserve"), "{out}");
    let made = h.objs_if(&format!("{wa}/dry-run"), "either-position");
    assert!(made.iter().any(|f| position_of(f).x.legs[0].size == 6 * UNIT), "the loop's apply writes the leg cut: {made:?}");
    // A part at 13 where the feed reads 10: B's loop disputes its price.
    std::fs::write(&feed, feed_line(31_000, 10.0)).unwrap();
    let (d, _) = h.build(&a, &["position", "withdraw", "--position", &pos, "--side", "a", "--cut", "4", "--amount", "0", "--price", "13", "--t0", "31000", "--reserve", &r2, "--script", &st]);
    let lie = h.obj(&d, "either-statement", 31_010);
    let wb = h.p("loop-b");
    std::fs::create_dir_all(&wb).unwrap();
    into(&wb, &r2, 30_900);
    into(&wb, &lie, 31_010);
    let out = round(&h, &b, &wb, "31100", "keep,watch");
    assert!(out.contains("WRONG:") && out.contains("point 2"), "{out}");
    // (Review IR19-5: the dispute is sent, point 2 of the lied part.)
    let sent = h.objs_if(&format!("{wb}/dry-run"), "either-pointed");
    assert_eq!(sent.len(), 1, "B's loop sends the dispute: {out}");
    let BilateralObj::Either(EitherObj::Pointed { q, .. }) = obj_of(&sent[0]) else { panic!("a disputed statement") };
    let BilateralObj::Either(EitherObj::Statement { st: lied, .. }) = obj_of(&lie) else { panic!("a statement") };
    assert_eq!((q.point, q.st.hash()), (2, lied.hash()), "point 2 of the lied part");
    // B's part of 4 at 9, applied: A's margin 10 after B's gain, 6 on the 6 units that stay; 4 KAS paid to A's key.
    let (d, _) = h.build(&b, &["position", "mark", "--position", &pos, "--cut", "4", "--price", "9", "--t0", "31000", "--reserve", &r2, "--script", &st]);
    let bpart = h.obj(&d, "either-statement", 31_010);
    let BilateralObj::Either(EitherObj::Statement { st: bst, .. }) = obj_of(&bpart) else { panic!("a statement") };
    let l = bst.outs.list();
    assert_eq!((l.len(), l[1].value, l[1].to), (2, 4 * KAS as i64, position_of(&pos).x.a_key), "the position (flag 3), then A's 4 KAS");
    let (d, out) = h.build(&funder, &["statement", "apply", "--statement", &bpart, "--reserve", &r2, "--script", &s(&h, "KpfBiApplyWithdrawBehind")]);
    assert!(out.contains("THE OTHER SIDE'S MARGIN (review IR19-2): side A keeps 6 KAS on what stays, and 4 KAS were paid to its key at the apply"), "{out}");
    let applied = tx_in(&d);
    let a_key = position_of(&pos).x.a_key;
    assert!(applied.outputs.iter().any(|o| o.value == 4 * KAS && o.script_public_key == kpf_protocol::tx::p2pk_spk(&a_key)), "the apply pays A's key 4 KAS");
    let after = h.obj(&d, "either-position", 31_620);
    let r3 = h.obj(&d, "either-reserve", 31_620);
    assert_eq!((position_of(&after).x.a_margin, position_of(&after).x.legs[0].size), (6 * KAS as i64, 6 * UNIT));
    std::fs::write(&feed, [feed_line(31_000, 9.0), feed_line(31_700, 9.0)].concat()).unwrap();
    for (k, jobs) in ["keep,watch,settle", "keep,watch"].into_iter().enumerate() {
        let w = h.p(&format!("loop-s{k}"));
        std::fs::create_dir_all(&w).unwrap();
        // The part stated: judged right, kept.
        let sp = into(&w, &bpart, 31_010);
        into(&w, &r2, 30_900);
        let out = round(&h, &a, &w, "31100", jobs);
        assert!(!out.contains("WRONG:"), "B's part at the reading is right: {out}");
        // Applied (the chain read): the position and the reserve after it, the statement spent.
        std::fs::remove_file(&sp).unwrap();
        for f in std::fs::read_dir(&w).unwrap().flatten() {
            if f.path().to_string_lossy().ends_with("-either-reserve.json") {
                std::fs::remove_file(f.path()).unwrap();
            }
        }
        into(&w, &after, 31_620);
        into(&w, &r3, 31_620);
        let out = round(&h, &a, &w, "31700", jobs);
        // (Review IR19-2: the part paid A; A's loop states nothing for it, so A's own time is not written.)
        assert!(!out.contains("settle: a part") && !out.contains("what the part freed"), "{out}");
        assert!(h.objs_if(&format!("{w}/dry-run"), "either-statement").is_empty(), "A's loop sends nothing ({jobs}): {out}");
        let _ = k;
    }
}

/// The Indexer (`registry sync`) of a folder that holds the position and R: a chain block with A's part of 4 at 12, then
/// one with its apply. It writes the statement (the cut read from the chain), then the position after it (6 units from
/// 12, the counter margins 3) and R after it (6 units, its floors 3.6).
#[test]
fn the_indexer_rebuilds_the_position_and_the_reserve_after_a_part() {
    let mut h = H::new("p2-idx");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    // (The copies of the exit's scripts are not on this test's node: the library is written without them.)
    let lib = h.lib(&funder, 12, &["--no-copies"]);
    let (pos, r2, txs) = facing(&mut h, &lib, &market, &b, &a, &funder, "300", 0);
    let st = h.obj(&lib.dir, "script-KpfBiStateBehind", 30_050);
    let (d, _) = h.build(&a, &["position", "exit", "--position", &pos, "--side", "a", "--units", "4", "--amount", "0", "--price", "12", "--t0", "31000", "--reserve", &r2, "--script", &st]);
    let part_tx = tx_in(&d);
    let part = h.obj(&d, "either-statement", 31_010);
    let (d, _) = h.build(&funder, &["statement", "apply", "--statement", &part, "--reserve", &r2, "--script", &h.obj(&lib.dir, "script-KpfBiApplyWithdrawBehind", 30_050)]);
    let apply_tx = tx_in(&d);
    let d2 = h.p("registry");
    std::fs::create_dir_all(&d2).unwrap();
    into(&d2, &pos, 30_900);
    into(&d2, &r2, 30_900);
    let genesis_txs: Vec<(Transaction, u64)> = [&lib.genesis, &lib.registry].iter().map(|f| (kpf_protocol::tx::tx_from_rpc_json(&read(f)["transaction"]).unwrap(), 30_050)).collect();
    let mut all = genesis_txs.clone();
    all.extend(txs.iter().map(|t| (t.clone(), 30_900)));
    let sync: Vec<String> = ["registry", "sync", "--dir", &d2, "--lib", &lib.genesis, "--registry", &lib.registry, "--node", "ws://fake:1"].iter().map(|s| s.to_string()).collect();
    let st0 = Rc::new(RefCell::new(Shared { daa: 30_950, end: 30_960, sink: "c0".into(), outputs: standing(&all), chain: BTreeMap::new(), blocks: BTreeMap::new() }));
    run_args(sync.clone(), st0).unwrap();
    all.push((part_tx.clone(), 31_010));
    let mut blocks = BTreeMap::new();
    block(&mut blocks, "c1", 31_010, std::slice::from_ref(&part_tx));
    let st1 = Rc::new(RefCell::new(Shared { daa: 31_100, end: 31_110, sink: "c1".into(), outputs: standing(&all), chain: [("c0".to_string(), answer(&[("c1", std::slice::from_ref(&part_tx))], &[]))].into_iter().collect(), blocks: blocks.clone() }));
    run_args(sync.clone(), st1).unwrap();
    let stmts = h.objs_if(&d2, "either-statement");
    assert_eq!(stmts.len(), 1, "the part's statement is written: {stmts:?}");
    let BilateralObj::Either(EitherObj::Statement { said, .. }) = obj_of(&stmts[0]) else { panic!("a statement") };
    assert_eq!(kpf_protocol::bilateral::PosWithdraw::read(&said).unwrap().cut(), 4 * UNIT, "the cut read from the chain");
    all.push((apply_tx.clone(), 31_620));
    block(&mut blocks, "c2", 31_620, std::slice::from_ref(&apply_tx));
    let st2 = Rc::new(RefCell::new(Shared { daa: 31_700, end: 31_710, sink: "c2".into(), outputs: standing(&all), chain: [("c1".to_string(), answer(&[("c2", std::slice::from_ref(&apply_tx))], &[]))].into_iter().collect(), blocks }));
    run_args(sync, st2).unwrap();
    let ps: Vec<Either> = h.objs_if(&d2, "either-position").iter().map(|f| position_of(f)).collect();
    let after = ps.iter().find(|p| p.x.legs[0].size == 6 * UNIT).unwrap_or_else(|| panic!("the position after the part is written: {:?}", ps.iter().map(|p| p.x.legs[0].size).collect::<Vec<_>>()));
    assert_eq!((after.x.legs[0].entry, after.x.a_margin), (1_200_000_000, 40 * KAS as i64));
    assert_eq!((after.x.a_counter_margin, after.x.b_counter_margin), (3 * KAS as i64, 3 * KAS as i64));
    let rs: Vec<Reserve> = h.objs_if(&d2, "either-reserve").iter().map(|f| reserve_of(f)).collect();
    assert!(rs.iter().any(|r| r.rows[0].gross == 6 * UNIT && r.floors() == 360_000_000), "the reserve after the part is written: {:?}", rs.iter().map(|r| (r.rows[0].gross, r.floors())).collect::<Vec<_>>());
}

/// Several legs behind a reserve at the command line (docs/DESIGN-LAYOUT-W3.md, "As built, build LEGS"): B behind its
/// reserve R short 10 at 10 in a first market and long 5 at 20 in a second, A in the position with 20 KAS in each,
/// merged into one position of two markets. A's part of the second market's leg (`position exit --units 2 --leg 2` of
/// leg 2, `--prices` one a leg; a single `--price` refused, a leg not there refused) is told and stated by
/// `KpfBiStateLegsBehind`; `statement apply` applies it with R (`KpfBiApplyWithdrawLegsBehind`): the leg cut, both legs
/// entered again at their own prices, R's row of that market losing the piece. `registry sync` reads the part and its
/// apply from the chain and writes the position and the reserve after it.
#[test]
fn a_part_of_two_markets_and_the_indexer() {
    let mut h = H::new("legs-idx");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let m1 = h.market("market.json", "feed.txt", FEED);
    let m2 = h.market("market2.json", "feed2.txt", &FEED.replace("example underlying", "another underlying"));
    let lib = h.lib(&funder, 12, &["--no-copies"]);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let mut txs = vec![];
    let (d, _) = h.build(&b, &["reserve", "open", "--form", "bilateral", "--market", &m1, "--held", "300", "--lib", &lib.genesis, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &s(&h, "KpfResOpenBilateral")]);
    txs.push(tx_in(&d));
    let mut r = h.obj(&d, "either-reserve", 30_100);
    let takes = h.objs(&lib.dir, "script-KpfResTakeLeg", 30_050);
    let mut pos = vec![];
    for (k, (market, way_b, units, price)) in [(&m1, "short", "10", "10"), (&m2, "long", "5", "20")].into_iter().enumerate() {
        let way_a = if way_b == "long" { "short" } else { "long" };
        let (d, _) = h.build(&b, &["order", "place", "--reserve", &r, "--direction", way_b, "--market", market, "--units", units, "--price", price, "--anchor", &lib.anchors[1 + 2 * k], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlace")]);
        txs.push(tx_in(&d));
        let ob = h.obj(&d, "either-order", 30_200);
        let (d, _) = h.build(&a, &["order", "place", "--takes-behind", "--margin", "20", "--direction", way_a, "--market", market, "--units", units, "--price", price, "--anchor", &lib.anchors[2 + 2 * k], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &s(&h, "KpfOrderPlace")]);
        txs.push(tx_in(&d));
        let oa = h.obj(&d, "either-order", 30_200);
        let (l, sh) = if way_a == "long" { (oa, ob) } else { (ob, oa) };
        let (d, _) = h.build(&funder, &["order", "match", "--long", &l, "--short", &sh, "--reserve", &r, "--take", &takes[0], "--script", &s(&h, "KpfOrderMatchBehind")]);
        txs.push(tx_in(&d));
        r = h.obj(&d, "either-reserve", 31_000);
        pos.push(h.obj(&d, "either-position", 31_000));
    }
    let (d, out) = h.build_at(&funder, &["position", "merge", "--position", &pos[0], "--with", &pos[1], "--script", &s(&h, "KpfBiMergeBehind")], 31_100);
    assert!(out.contains("one position of 2 legs"), "{out}");
    txs.push(tx_in(&d));
    let p12 = h.obj(&d, "either-position", 31_200);
    let x = position_of(&p12);
    // (A gains in both markets: its long leg's price up 5 %, its short leg's down 5 %; the leg of 5 units is cut by 2.)
    let prices: Vec<String> = x.x.legs.iter().map(|l| if l.dir == 1 { l.entry * 105 / 100 } else { l.entry * 95 / 100 } / 1_000_000).map(|c| format!("{}.{:02}", c / 100, c % 100)).collect();
    let k = x.x.legs.iter().position(|l| l.size == 5 * UNIT).unwrap() + 1;
    let (kk, ps) = (k.to_string(), prices.join(","));
    let script = s(&h, "KpfBiStateLegsBehind");
    let err = h.refused(&a, &["position", "exit", "--position", &p12, "--side", "a", "--units", "2", "--leg", &kk, "--amount", "0", "--price", "10", "--t0", "31500", "--reserve", &r, "--script", &script]);
    assert!(err.contains("--prices"), "{err}");
    let err = h.refused(&a, &["position", "exit", "--position", &p12, "--side", "a", "--units", "2", "--leg", "3", "--amount", "0", "--prices", &ps, "--t0", "31500", "--reserve", &r, "--script", &script]);
    assert!(err.contains("2 leg(s)"), "{err}");
    let (d, out) = h.build(&a, &["position", "exit", "--position", &p12, "--side", "a", "--units", "2", "--leg", &kk, "--amount", "0", "--prices", &ps, "--t0", "31500", "--reserve", &r, "--script", &script]);
    assert!(out.contains(&format!("A PART of leg {k}")) && out.contains("the part of 2 legs at") && out.contains("the reserve") && out.contains("pays 10 KAS"), "{out}");
    let part_tx = tx_in(&d);
    let part = h.obj(&d, "either-statement", 31_510);
    let (d, out) = h.build(&funder, &["statement", "apply", "--statement", &part, "--reserve", &r, "--script", &h.obj(&lib.dir, "script-KpfBiApplyWithdrawLegsBehind", 30_050)]);
    assert!(out.contains("applied: 2 legs entered again at their rows' prices") && out.contains("pays 10 KAS"), "{out}");
    let apply_tx = tx_in(&d);
    let after = position_of(&h.obj(&d, "either-position", 32_200));
    assert_eq!(after.x.legs[k - 1].size, 3 * UNIT, "the leg cut");
    assert_eq!(after.x.a_margin, 50 * KAS as i64, "A's gain kept as margin");
    let ra = reserve_of(&h.obj(&d, "either-reserve", 32_200));
    assert_eq!((ra.rows[0].gross, ra.rows[1].gross), (10 * UNIT, 3 * UNIT), "R's row of the second market loses the piece");
    // The Indexer.
    let d2 = h.p("registry");
    std::fs::create_dir_all(&d2).unwrap();
    into(&d2, &p12, 31_200);
    into(&d2, &r, 31_000);
    let genesis_txs: Vec<(Transaction, u64)> = [&lib.genesis, &lib.registry].iter().map(|f| (kpf_protocol::tx::tx_from_rpc_json(&read(f)["transaction"]).unwrap(), 30_050)).collect();
    let mut all = genesis_txs.clone();
    all.extend(txs.iter().map(|t| (t.clone(), 31_200)));
    let sync: Vec<String> = ["registry", "sync", "--dir", &d2, "--lib", &lib.genesis, "--registry", &lib.registry, "--node", "ws://fake:1"].iter().map(|s| s.to_string()).collect();
    let st0 = Rc::new(RefCell::new(Shared { daa: 31_250, end: 31_260, sink: "c0".into(), outputs: standing(&all), chain: BTreeMap::new(), blocks: BTreeMap::new() }));
    run_args(sync.clone(), st0).unwrap();
    all.push((part_tx.clone(), 31_510));
    let mut blocks = BTreeMap::new();
    block(&mut blocks, "c1", 31_510, std::slice::from_ref(&part_tx));
    let st1 = Rc::new(RefCell::new(Shared { daa: 31_600, end: 31_610, sink: "c1".into(), outputs: standing(&all), chain: [("c0".to_string(), answer(&[("c1", std::slice::from_ref(&part_tx))], &[]))].into_iter().collect(), blocks: blocks.clone() }));
    run_args(sync.clone(), st1).unwrap();
    assert_eq!(h.objs_if(&d2, "either-statement").len(), 1, "the part's statement is written");
    all.push((apply_tx.clone(), 32_120));
    block(&mut blocks, "c2", 32_120, std::slice::from_ref(&apply_tx));
    let st2 = Rc::new(RefCell::new(Shared { daa: 32_200, end: 32_210, sink: "c2".into(), outputs: standing(&all), chain: [("c1".to_string(), answer(&[("c2", std::slice::from_ref(&apply_tx))], &[]))].into_iter().collect(), blocks }));
    run_args(sync, st2).unwrap();
    let ps: Vec<Either> = h.objs_if(&d2, "either-position").iter().map(|f| position_of(f)).collect();
    assert!(ps.iter().any(|p| *p == after), "the position after the part is written: {:?}", ps.iter().map(|p| p.x.legs.iter().map(|l| l.size).collect::<Vec<_>>()).collect::<Vec<_>>());
    let rs: Vec<Reserve> = h.objs_if(&d2, "either-reserve").iter().map(|f| reserve_of(f)).collect();
    assert!(rs.iter().any(|x| *x == ra), "the reserve after the part is written: {:?}", rs.iter().map(|x| (x.rows[0].gross, x.rows[1].gross, x.floors())).collect::<Vec<_>>());
}

/// A step of several legs behind a reserve at the command line (docs/DESIGN-LAYOUT-W3.md, "As built, build STEP-LEGS"):
/// the position of two markets of `a_part_of_two_markets_and_the_indexer` (B behind R short 10 at 10 and long 5 at 20,
/// A in the position with 40 KAS), the first market at 7.50 and the second at 21.60: A stands below its line on the
/// whole, and a cut of the second market's leg, the largest, brings it to its floor. `position liquidate` by B's key
/// states the step of that leg (told: the leg, the cut, the fee, the stater's time), by `KpfBiStateLegsBehind`, and
/// with `--leg K` the step of the other leg, the stater's choice;
/// `statement apply` applies it with R: the leg cut by the least, A's loss into R, R's row of that market less the
/// piece, B's time `t0 + 701`. At 6.00 and 21.60 no cut restores A: `position liquidate` states the whole, naming its
/// largest leg. `registry sync` reads the step and its apply from the chain and writes the position and the reserve
/// after it.
#[test]
fn a_step_of_two_markets_and_the_indexer() {
    let mut h = H::new("step-legs");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let m1 = h.market("market.json", "feed.txt", FEED);
    let m2 = h.market("market2.json", "feed2.txt", &FEED.replace("example underlying", "another underlying"));
    let lib = h.lib(&funder, 12, &["--no-copies"]);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let mut txs = vec![];
    let (d, _) = h.build(&b, &["reserve", "open", "--form", "bilateral", "--market", &m1, "--held", "300", "--lib", &lib.genesis, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &s(&h, "KpfResOpenBilateral")]);
    txs.push(tx_in(&d));
    let mut r = h.obj(&d, "either-reserve", 30_100);
    let takes = h.objs(&lib.dir, "script-KpfResTakeLeg", 30_050);
    let mut pos = vec![];
    for (k, (market, way_b, units, price)) in [(&m1, "short", "10", "10"), (&m2, "long", "5", "20")].into_iter().enumerate() {
        let way_a = if way_b == "long" { "short" } else { "long" };
        let (d, _) = h.build(&b, &["order", "place", "--reserve", &r, "--direction", way_b, "--market", market, "--units", units, "--price", price, "--anchor", &lib.anchors[1 + 2 * k], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlace")]);
        txs.push(tx_in(&d));
        let ob = h.obj(&d, "either-order", 30_200);
        let (d, _) = h.build(&a, &["order", "place", "--takes-behind", "--margin", "20", "--direction", way_a, "--market", market, "--units", units, "--price", price, "--anchor", &lib.anchors[2 + 2 * k], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &s(&h, "KpfOrderPlace")]);
        txs.push(tx_in(&d));
        let oa = h.obj(&d, "either-order", 30_200);
        let (l, sh) = if way_a == "long" { (oa, ob) } else { (ob, oa) };
        let (d, _) = h.build(&funder, &["order", "match", "--long", &l, "--short", &sh, "--reserve", &r, "--take", &takes[0], "--script", &s(&h, "KpfOrderMatchBehind")]);
        txs.push(tx_in(&d));
        r = h.obj(&d, "either-reserve", 31_000);
        pos.push(h.obj(&d, "either-position", 31_000));
    }
    let (d, _) = h.build_at(&funder, &["position", "merge", "--position", &pos[0], "--with", &pos[1], "--script", &s(&h, "KpfBiMergeBehind")], 31_100);
    txs.push(tx_in(&d));
    let p12 = h.obj(&d, "either-position", 31_200);
    let x = position_of(&p12);
    let r0 = reserve_of(&r);
    // (A long 10 at 10 falls to 7.50; A short 5 at 20 rises to 21.60: A's loss 33 KAS of its 40.)
    let price_of = |x: &Either, long: &str, short: &str| x.x.legs.iter().map(|l| if l.size == 10 * UNIT { long.to_string() } else { short.to_string() }).collect::<Vec<_>>().join(",");
    let k = x.x.legs.iter().position(|l| l.size == 5 * UNIT).unwrap() + 1;
    let script = s(&h, "KpfBiStateLegsBehind");
    let ps = price_of(&x, "7.50", "21.60");
    let (d, out) = h.build(&b, &["position", "liquidate", "--position", &p12, "--side", "a", "--prices", &ps, "--t0", "31500", "--script", &script]);
    assert!(out.contains("A STEP") && out.contains(&format!("leg {k} of 2, the largest")), "{out}");
    let step_tx = tx_in(&d);
    let step = h.obj(&d, "either-statement", 31_510);
    let (d, out) = h.build(&funder, &["statement", "apply", "--statement", &step, "--reserve", &r, "--script", &h.obj(&lib.dir, "script-KpfBiApplyWithdrawLegsBehind", 30_050)]);
    assert!(out.contains("applied: 2 legs entered again at their rows' prices") && out.contains("is paid 33 KAS"), "{out}");
    let apply_tx = tx_in(&d);
    let after = position_of(&h.obj(&d, "either-position", 32_200));
    let a_px: Vec<i64> = x.x.legs.iter().map(|l| if l.size == 10 * UNIT { 750_000_000 } else { 2_160_000_000 }).collect();
    let u = x.x.legs[k - 1].size - after.x.legs[k - 1].size;
    assert_eq!(Some(u), x.step_least_leg(1, k as i64, &x.x.trace_at(&a_px, 31_500)), "the leg cut by the least");
    assert!(u > 0 && u < 5 * UNIT, "a part of the leg: {u}");
    let fee = kpf_protocol::bilateral::liq_of(x.x.cut_k(k as i64, u).worth_at(a_px[k - 1]).unwrap(), x.x.t.liq_fee_bps);
    assert_eq!(after.x.a_margin, 7 * KAS as i64 - fee, "A keeps its margin less its loss and the fee");
    assert_eq!(after.x.b_cooldown, kpf_protocol::bilateral::step_time(31_500, x.x.t.late_daa, x.x.dispute_period), "B's time t0 + the max delay + a period + 1, made odd");
    let ra = reserve_of(&h.obj(&d, "either-reserve", 32_200));
    let row = |rs: &Reserve, size: i64| rs.rows.iter().position(|w| w.gross == size).unwrap();
    assert_eq!(ra.rows[row(&r0, 5 * UNIT)].gross, 5 * UNIT - u, "R's row of the second market less the piece");
    assert_eq!(ra.held, r0.held + 33 * KAS as i64, "A's loss into R");
    // The step of the other leg, the stater's choice (`--leg K`), told; a leg not there refused.
    let ko = (3 - k).to_string();
    let (_, out) = h.build(&b, &["position", "liquidate", "--position", &p12, "--side", "a", "--prices", &ps, "--t0", "31500", "--leg", &ko, "--script", &script]);
    assert!(out.contains("A STEP") && out.contains(&format!("leg {ko} of 2 by")), "{out}");
    let err = h.refused(&b, &["position", "liquidate", "--position", &p12, "--side", "a", "--prices", &ps, "--t0", "31500", "--leg", "3", "--script", &script]);
    assert!(err.contains("no step of leg 3"), "{err}");
    // The whole where no cut restores A: named its largest leg.
    let (d, out) = h.build(&b, &["position", "liquidate", "--position", &p12, "--side", "a", "--prices", &price_of(&x, "6.00", "21.60"), "--t0", "31500", "--script", &script]);
    assert!(!out.contains("A STEP") && out.contains("the end at"), "{out}");
    let BilateralObj::Either(EitherObj::Statement { said, .. }) = obj_of(&h.obj(&d, "either-statement", 31_510)) else { panic!("a statement") };
    assert_eq!(kpf_protocol::bilateral::PosWithdraw::read(&said).unwrap().skip, k as i64, "the whole names its largest leg");
    // The Indexer.
    let d2 = h.p("registry");
    std::fs::create_dir_all(&d2).unwrap();
    into(&d2, &p12, 31_200);
    into(&d2, &r, 31_000);
    let genesis_txs: Vec<(Transaction, u64)> = [&lib.genesis, &lib.registry].iter().map(|f| (kpf_protocol::tx::tx_from_rpc_json(&read(f)["transaction"]).unwrap(), 30_050)).collect();
    let mut all = genesis_txs.clone();
    all.extend(txs.iter().map(|t| (t.clone(), 31_200)));
    let sync: Vec<String> = ["registry", "sync", "--dir", &d2, "--lib", &lib.genesis, "--registry", &lib.registry, "--node", "ws://fake:1"].iter().map(|s| s.to_string()).collect();
    let st0 = Rc::new(RefCell::new(Shared { daa: 31_250, end: 31_260, sink: "c0".into(), outputs: standing(&all), chain: BTreeMap::new(), blocks: BTreeMap::new() }));
    run_args(sync.clone(), st0).unwrap();
    all.push((step_tx.clone(), 31_510));
    let mut blocks = BTreeMap::new();
    block(&mut blocks, "c1", 31_510, std::slice::from_ref(&step_tx));
    let st1 = Rc::new(RefCell::new(Shared { daa: 31_600, end: 31_610, sink: "c1".into(), outputs: standing(&all), chain: [("c0".to_string(), answer(&[("c1", std::slice::from_ref(&step_tx))], &[]))].into_iter().collect(), blocks: blocks.clone() }));
    run_args(sync.clone(), st1).unwrap();
    assert_eq!(h.objs_if(&d2, "either-statement").len(), 1, "the step's statement is written");
    all.push((apply_tx.clone(), 32_120));
    block(&mut blocks, "c2", 32_120, std::slice::from_ref(&apply_tx));
    let st2 = Rc::new(RefCell::new(Shared { daa: 32_200, end: 32_210, sink: "c2".into(), outputs: standing(&all), chain: [("c1".to_string(), answer(&[("c2", std::slice::from_ref(&apply_tx))], &[]))].into_iter().collect(), blocks }));
    run_args(sync, st2).unwrap();
    let ps: Vec<Either> = h.objs_if(&d2, "either-position").iter().map(|f| position_of(f)).collect();
    assert!(ps.iter().any(|p| *p == after), "the position after the step is written: {:?}", ps.iter().map(|p| p.x.legs.iter().map(|l| l.size).collect::<Vec<_>>()).collect::<Vec<_>>());
    let rs: Vec<Reserve> = h.objs_if(&d2, "either-reserve").iter().map(|f| reserve_of(f)).collect();
    assert!(rs.iter().any(|x| *x == ra), "the reserve after the step is written: {:?}", rs.iter().map(|x| (x.rows[0].gross, x.rows[1].gross, x.floors())).collect::<Vec<_>>());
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
        let txid = format!("{:064x}", 0xe32_0000u64 + self.n as u64);
        let path = self.p(&format!("funding-{}.json", self.n));
        std::fs::write(&path, serde_json::to_string(&json!([{ "txid": txid, "index": 0, "amount": kas * KAS, "daa": daa }])).unwrap()).unwrap();
        path
    }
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
        self.objs(dir, kind, daa).first().unwrap_or_else(|| panic!("no {kind} in {dir}")).clone()
    }
}

fn read(f: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap()
}

const FEED: &str = "kpf feed definition v1\nquantity: example underlying\nunit: KAS per whole unit\nsources: median of three named public sources\ntime: the price at the DAA score t0, mapped to the accepting block's timestamp\nsessions: always open\n";
