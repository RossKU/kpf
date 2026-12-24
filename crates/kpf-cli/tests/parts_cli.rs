//! Parts on the 183 form at the command line (docs/DESIGN-PORTS-LIVE.md, 3.3 and "As built, parts on the 183 form (P1)"),
//! from files, with no node but the Indexer's of a script (`node::set_test_wire`, as `exit_rest_cli.rs` runs it: no socket
//! is opened, no node is used); every transaction is verified in the script engine before its files are written.
//!
//! - `a_part_by_position_withdraw_and_position_exit`: `position withdraw --cut N` and `position exit --units N` state
//!   the same part, told before it is signed what is taken out, the floor on what stays, the counter margins scaled and
//!   which tickets end; `--amount 0` takes nothing out; `statement apply` writes the position with the leg cut.
//! - `the_refusals`: a cut of all the units, of none, beyond what is above the floor, `--cut` of a close, `--units`
//!   beside another way out, and a flag of this form's given for a position with a side behind a reserve (whose parts,
//!   P2, `parts_behind_cli.rs` tests).
//! - `the_loop_applies_a_part_and_disputes_a_lied_one`: A's own loop applies its part once it stood; B's loop judges a
//!   part at a lied price (10.5 where the feed reads 10) WRONG at its price and sends its dispute (review IR16-6).
//! - `a_part_of_side_b_pays_a_what_it_freed`: a part of side B's (review IR16-6), whose tool and apply say what it pays
//!   A of its margin on the cut units at the apply, 7.2 KAS, and what a false close of B's then stakes against what stays
//!   (review IR19-2: IR16-2's protection with no statement of A's); A's loop, with job settle or without, sends nothing.
//! - `the_indexer_rebuilds_the_position_after_a_part`: `registry sync` reads the part's statement and its apply from the
//!   chain and writes the position after it, the leg cut and the counter margins scaled.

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
use kpf_protocol::exit::ExitNote;
use kpf_protocol::network::{spk_address, Network};
use serde_json::{json, Value};

const KAS: u64 = 100_000_000;
/// The scale of the market's units.
const UNIT: i64 = 100_000_000;

/// A pair of orders, A long 10 at 10 and B short, 20 KAS each, matched into a position of 183 bytes landed at 30,600 (as
/// `exit_rest_cli.rs`). With the transactions, in order.
fn one_183(h: &mut H, lib: &Lib, market: &str, a: &str, b: &str, funder: &str, k: usize) -> (String, Vec<Transaction>) {
    let mut txs = vec![];
    let place = h.obj(&lib.dir, "script-KpfOrderPlace", 30_050);
    let (d, _) = h.build(a, &["order", "place", "--lib-unchecked", "--direction", "long", "--market", market, "--units", "10", "--price", "10", "--margin", "20", "--dispute-period", "600", "--anchor", &lib.anchors[2 * k], "--registry", &lib.registry, "--script", &place]);
    txs.push(tx_in(&d));
    let long = h.obj(&d, "bilateral-order", 30_100);
    let place = h.obj(&d, "script-KpfOrderPlace", 30_100);
    let (d, _) = h.build(b, &["order", "place", "--lib-unchecked", "--direction", "short", "--market", market, "--units", "10", "--price", "10", "--margin", "20", "--dispute-period", "600", "--anchor", &lib.anchors[2 * k + 1], "--registry", &lib.registry, "--script", &place]);
    txs.push(tx_in(&d));
    let short = h.obj(&d, "bilateral-order", 30_200);
    let m = h.obj(&lib.dir, "script-KpfOrderMatch", 30_050);
    let (d, _) = h.build(funder, &["order", "match", "--long", &long, "--short", &short, "--script", &m, "--daa", "30500"]);
    txs.push(tx_in(&d));
    (h.obj(&d, "bilateral-position", 30_600), txs)
}

/// B's reserve facing A: B behind it short 10 at 10, A long in the position with 20 KAS (as `exit_rest_cli.rs`).
fn facing(h: &mut H, lib: &Lib, market: &str, b: &str, a: &str, funder: &str, held: &str) -> (String, String) {
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (d, _) = h.build(b, &["reserve", "open", "--form", "bilateral", "--market", market, "--held", held, "--lib", &lib.genesis, "--anchor", &lib.anchors[8], "--registry", &lib.registry, "--script", &s(h, "KpfResOpenBilateral")]);
    let r = h.obj(&d, "either-reserve", 30_100);
    let (d, _) = h.build(b, &["order", "place", "--lib-unchecked", "--reserve", &r, "--direction", "short", "--market", market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[9], "--registry", &lib.registry, "--script", &s(h, "KpfOrderPlace")]);
    let short = h.obj(&d, "either-order", 30_200);
    let (d, _) = h.build(a, &["order", "place", "--takes-behind", "--margin", "20", "--direction", "long", "--market", market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[10], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &s(h, "KpfOrderPlace")]);
    let long = h.obj(&d, "either-order", 30_200);
    let takes = h.objs(&lib.dir, "script-KpfResTakeLeg", 30_050);
    let (d, _) = h.build(funder, &["order", "match", "--long", &long, "--short", &short, "--reserve", &r, "--take", &takes[0], "--script", &s(h, "KpfOrderMatchBehind")]);
    (h.obj(&d, "either-position", 30_900), h.obj(&d, "either-reserve", 30_900))
}

/// The position of a file.
fn position_of(f: &str) -> kpf_protocol::bilateral::Bilateral {
    let BilateralObj::Position(x) = obj_of(f) else { panic!("{f} is not a position of 183 bytes") };
    x
}

fn feed_line(tick: u64, p: u64) -> String {
    format!("{}\n", json!({"tick": tick, "t": 1_700_000_000_000u64 + tick * 100, "p": p}))
}

/// `position withdraw --cut 4` and `position exit --units 4` of A's side at 10.2 state the same part. Told before it is
/// signed: 4 of the 10 units cut, 6 staying; A takes out all above its floor on what stays (A's due 22 KAS, its floor
/// 5.5 % of 61.2 KAS, 3.366: 18.634 KAS); the counter margins 5 to 3 KAS; B's margin, 18 KAS after A's gain, to 10.8,
/// 7.2 KAS paid to B's key at the apply (review IR19-2); both sides' tickets end; the least a part cuts (review IR19-3).
/// `--amount 0` takes nothing out (the position, then B's 7.2 KAS). `statement apply` writes the position with the leg
/// of 6 units from 10.2.
#[test]
fn a_part_by_position_withdraw_and_position_exit() {
    let mut h = H::new("p1-part");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12, &[]);
    let st = h.obj(&lib.dir, "script-KpfBiState", 30_050);
    let (pos, _) = one_183(&mut h, &lib, &market, &a, &b, &funder, 0);
    let x = position_of(&pos);
    assert_eq!((x.a_counter_margin, x.b_counter_margin), (5 * KAS as i64, 5 * KAS as i64));
    let (d, out) = h.build(&a, &["position", "withdraw", "--position", &pos, "--side", "a", "--cut", "4", "--price", "10.2", "--t0", "31000", "--force", "--script", &st]);
    assert!(out.contains("A PART") && out.contains("cuts leg 1 by 4 of its 10 units at 10.2 KAS; 6 units stay"), "{out}");
    assert!(out.contains("side A takes out 18.634 KAS (the most with this cut: 18.634 KAS); its floor on what stays: 3.366 KAS"), "{out}");
    assert!(out.contains("A's ask (B keeps) 5 to 3 KAS, B's ask (A keeps) 5 to 3 KAS"), "{out}");
    // (The statement layout retired EXIT-ONE's (D): side B's ticket stands through A's part, docs/DESIGN-LAYOUT-W3.md 4.1.)
    assert!(out.contains("TICKETS: a part of side A ends side A's own exit ticket") && out.contains("your own operation takes priority over your ticket") && out.contains("Side B's ticket stands") && out.contains("a level of side B's that keeps more units"), "{out}");
    assert!(out.contains("a part: the leg is cut by 4 of its 10 units, 6 stay"), "{out}");
    // Review IR16-4: the stater's own offer ends when the part is stated, the other side's when it is applied.
    assert!(out.contains("a standing offer of side A ends as its ticket does, when it is stated") && out.contains("one of side B when it is applied"), "{out}");
    // Review IR19-2: B's margin scales with the leg, the rest paid to B; A's false close then stakes against what stays.
    assert!(out.contains("THE OTHER SIDE'S MARGIN (review IR19-2): side B's margin scales with the leg as the counter margins do: 10.8 KAS stay and 7.2 KAS are paid to its key when the part is applied") && out.contains("so a false close of side A's stakes 0.6732 KAS against what stays, as before the part; side B states nothing for it"), "{out}");
    // (Of the notional since the statement layout, docs/DESIGN-LAYOUT-W3.md 3.1.)
    assert!(out.contains("THE LEAST A PART CUTS (review IR19-3): a piece worth the tolerance's share of the position's notional and 0.2 KAS at the price (this one: 40.8 KAS)"), "{out}");
    let s1 = h.obj(&d, "bilateral-statement", 31_010);
    // The one exit: the same part.
    let (d, out) = h.build(&a, &["position", "exit", "--position", &pos, "--side", "a", "--units", "4", "--price", "10.2", "--t0", "31000", "--force", "--script", &st]);
    assert!(out.contains("position exit: a part of side a") && out.contains("== position withdraw") && out.contains("A PART"), "{out}");
    let s2 = h.obj(&d, "bilateral-statement", 31_010);
    assert_eq!(read(&s1)["bilateral"], read(&s2)["bilateral"], "the same statement");
    // Nothing taken out.
    let (d, out) = h.build(&a, &["position", "exit", "--position", &pos, "--side", "a", "--units", "4", "--amount", "0", "--price", "10.2", "--t0", "31000", "--force", "--script", &st]);
    assert!(out.contains("side A takes out nothing (the most with this cut: 18.634 KAS)"), "{out}");
    assert!(out.contains("entry 0: the position goes on") && out.contains("entry 1: 7.2 KAS to B") && !out.contains("entry 2"), "{out}");
    let s0 = h.obj(&d, "bilateral-statement", 31_010);
    // Applied: the position after the part.
    let (d, out) = h.build(&funder, &["statement", "apply", "--statement", &s1, "--script", &h.obj(&lib.dir, "script-KpfStmtApply", 30_050)]);
    assert!(out.contains("applied as stated") && out.contains("a part: the leg goes on with 6 units from 10.2 KAS; the counter margins 3 and 3 KAS"), "{out}");
    assert!(out.contains("NOTE (review IR19-2): side B keeps 10.8 KAS on what stays, and 7.2 KAS were paid to its key at the apply (its margin a unit kept); a false close now stakes 0.6732 KAS by side A against it"), "{out}");
    let after = position_of(&h.obj(&d, "bilateral-position", 31_620));
    assert_eq!((after.legs[0].size, after.legs[0].entry), (6 * UNIT, 1_020_000_000));
    assert_eq!((after.a_margin, after.b_margin), (22 * KAS as i64 - 1_863_400_000, 1_080_000_000));
    assert_eq!((after.a_counter_margin, after.b_counter_margin), (3 * KAS as i64, 3 * KAS as i64));
    // B's ticket on the position stands through A's part (docs/DESIGN-LAYOUT-W3.md, 4.2: it binds B's time, the birth
    // and the leg's identity, none of which A's part writes); A's own ends, its part writing A's time.
    let hu_b = kpf_protocol::exit::hu_183(&x, 2).unwrap();
    assert_eq!(hu_b, kpf_protocol::exit::hu_183(&after, 2).unwrap(), "B's ticket binds nothing A's part changes");
    let n = ExitNote { hu: hu_b, key: x.b_key, side: 2, lo: 0, hi: 1_100_000_000, after: 0, expiry: 0, fee: 20_000_000, k: 1, keep_lo: 0, keep_hi: 0 };
    assert!(n.of_183(&x) && n.of_183(&after), "B's ticket stands after A's part");
    let n = ExitNote { hu: kpf_protocol::exit::hu_183(&x, 1).unwrap(), key: x.a_key, side: 1, lo: 960_000_000, hi: 0, after: 0, expiry: 0, fee: 20_000_000, k: 1, keep_lo: 0, keep_hi: 0 };
    assert!(n.of_183(&x) && !n.of_183(&after), "A's own ends: the part writes A's time");
    // The part with nothing out, applied: the margins settled at 10.2, nothing paid to A; B paid its margin on the cut
    // units, 7.2 KAS, and goes on with 10.8 (review IR19-2).
    let (d, out) = h.build(&funder, &["statement", "apply", "--statement", &s0, "--script", &h.obj(&lib.dir, "script-KpfStmtApply", 30_050)]);
    assert!(out.contains("applied as stated") && out.contains("7.2 KAS were paid to its key at the apply"), "{out}");
    let after0 = position_of(&h.obj(&d, "bilateral-position", 31_620));
    assert_eq!((after0.a_margin, after0.b_margin, after0.legs[0].size), (22 * KAS as i64, 1_080_000_000, 6 * UNIT));
    // Review IR16-5: with no --amount, where all above the floor on what stays is below the least payment, nothing is
    // taken out. A cuts 1 of 10 at 8.455: its due 4.55 KAS, its floor on 9 units 4.5 (B's ask scaled), its line on the
    // whole leg 3.80475.
    let (_, out) = h.build(&a, &["position", "exit", "--position", &pos, "--side", "a", "--units", "1", "--price", "8.455", "--t0", "31000", "--force", "--script", &st]);
    assert!(out.contains("side A takes out nothing: what it would take out, 0.05 KAS, is below the least payment (0.1 KAS), and a part may take nothing out (review IR16-5)"), "{out}");
    // (Review IR19-2: B, at 35.45 KAS after its gain, is paid its margin on the cut unit, 3.545 KAS, the one other entry.)
    assert!(out.contains("side A takes out nothing (the most with this cut: 0.05 KAS)") && out.contains("entry 1: 3.545 KAS to B") && !out.contains("entry 2"), "{out}");
}

/// What is refused before anything is signed: a cut of all 10 units (a close), of none, an amount above what is above the
/// floor on what stays, `--cut` of a close, `--units` beside another way out; of a position with a side behind a reserve
/// (P2, built: `parts_behind_cli.rs`), a flag of the 183 form.
#[test]
fn the_refusals() {
    let mut h = H::new("p1-refused");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12, &[]);
    let st = h.obj(&lib.dir, "script-KpfBiState", 30_050);
    let (pos, _) = one_183(&mut h, &lib, &market, &a, &b, &funder, 0);
    let err = h.refused(&a, &["position", "withdraw", "--position", &pos, "--side", "a", "--cut", "10", "--price", "10.2", "--t0", "31000", "--force", "--script", &st]);
    assert!(err.contains("a cut of all the leg's 10 units is a close"), "{err}");
    let err = h.refused(&a, &["position", "exit", "--position", &pos, "--side", "a", "--units", "0", "--price", "10.2", "--t0", "31000", "--force", "--script", &st]);
    assert!(err.contains("--cut is 1 unit"), "{err}");
    let err = h.refused(&a, &["position", "exit", "--position", &pos, "--side", "a", "--units", "4", "--amount", "18.635", "--price", "10.2", "--t0", "31000", "--force", "--script", &st]);
    assert!(err.contains("takes out at most 18.634 KAS with this cut"), "{err}");
    // Review IR16-1: A below its line on the whole leg at 8.3 (its due 3 KAS, its line 4.5 % of 83 KAS), by either command
    // and a plain withdrawal alike.
    for args in [&["position", "exit", "--position", &pos, "--side", "a", "--units", "4", "--amount", "0"][..], &["position", "withdraw", "--position", &pos, "--side", "a", "--cut", "9"][..], &["position", "withdraw", "--position", &pos, "--side", "a", "--amount", "0.1"][..]] {
        let mut v = args.to_vec();
        v.extend(["--price", "8.3", "--t0", "31000", "--force", "--script", &st]);
        let err = h.refused(&a, &v);
        assert!(err.contains("REFUSED: side A stands below its maintenance less the tolerance on the whole leg at 8.3 KAS (its due 3 KAS, its line 3.735 KAS): it is side B's to liquidate") && err.contains("IR16-1"), "{err}");
    }
    let err = h.refused(&a, &["position", "close", "--position", &pos, "--side", "a", "--cut", "4", "--price", "10.2", "--t0", "31000", "--force", "--script", &st]);
    assert!(err.contains("--cut is of `position withdraw`"), "{err}");
    let err = h.refused(&a, &["position", "exit", "--position", &pos, "--side", "a", "--units", "4", "--stop", "9"]);
    assert!(err.contains("one way out at a time") && err.contains("--units (a part)"), "{err}");
    let (p249, r2) = facing(&mut h, &lib, &market, &b, &a, &funder, "300");
    let err = h.refused(&a, &["position", "exit", "--position", &p249, "--side", "a", "--units", "4", "--price", "10.2", "--t0", "31000", "--force", "--reserve", &r2]);
    assert!(err.contains("--force is of a position with both margins in it"), "{err}");
    let err = h.refused(&a, &["position", "exit", "--position", &pos, "--side", "a", "--units", "4", "--price", "10.2", "--t0", "31000", "--force", "--reserve", &r2, "--script", &st]);
    assert!(err.contains("--reserve is of a position with a side behind a reserve"), "{err}");
}

/// The loop (`executor run`): A's own loop applies A's part once it stood; B's loop judges a part of A's at a lied price
/// (10.5 where the feed reads 10) WRONG at its price (point 2) and disputes it.
#[test]
fn the_loop_applies_a_part_and_disputes_a_lied_one() {
    let mut h = H::new("p1-loop");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12, &[]);
    let st = h.obj(&lib.dir, "script-KpfBiState", 30_050);
    let (pos, _) = one_183(&mut h, &lib, &market, &a, &b, &funder, 0);
    let (d, _) = h.build(&a, &["position", "exit", "--position", &pos, "--side", "a", "--units", "4", "--price", "10.2", "--t0", "31000", "--force", "--script", &st]);
    let part = h.obj(&d, "bilateral-statement", 31_010);
    let feed = h.p("feed.log");
    std::fs::write(&feed, feed_line(31_000, 10)).unwrap();
    let feed_arg = format!("{market}={feed}");
    let coins = h.funding_at(1_000, 30_000);
    let round = |h: &H, keys: &str, w: &str, daa: &str| -> String {
        h.ok(&["executor", "run", "--dir", w, "--keys", keys, "--key", keys, "--bond-max", "100", "--scripts", &lib.dir, "--daa", daa, "--rounds", "1", "--funder", &funder, "--funding", &coins, "--out-dir", w, "--feed-log", &feed_arg, "--anchor", &lib.anchors[11], "--registry", &lib.registry, "--jobs", "keep,watch"])
    };
    // A's loop: its own part, stood, applied.
    let wa = h.p("loop-a");
    std::fs::create_dir_all(&wa).unwrap();
    into(&wa, &part, 31_010);
    let out = round(&h, &a, &wa, "31620");
    assert!(out.contains("apply:") && out.contains("your own"), "{out}");
    // B's loop: a part of A's at 10.5 where the feed reads 10, WRONG at its price.
    let (d, _) = h.build(&a, &["position", "exit", "--position", &pos, "--side", "a", "--units", "5", "--price", "10.5", "--t0", "31000", "--force", "--script", &st]);
    let lie = h.obj(&d, "bilateral-statement", 31_010);
    let wb = h.p("loop-b");
    std::fs::create_dir_all(&wb).unwrap();
    into(&wb, &lie, 31_010);
    let out = round(&h, &b, &wb, "31100");
    assert!(out.contains("WRONG: a withdrawal (kind 2) by side A of DAA 31000") && out.contains("(point 2)"), "{out}");
    // Review IR16-6: the dispute is sent, not only judged: its transaction and the disputed statement are written.
    let sent = h.objs_if(&format!("{wb}/dry-run"), "disputed bilateral statement");
    assert_eq!(sent.len(), 1, "B's loop sends its dispute: {out}");
    let BilateralObj::Pointed { q, .. } = obj_of(&sent[0]) else { panic!("a disputed statement") };
    let BilateralObj::Statement { st: lied, .. } = obj_of(&lie) else { panic!("a statement") };
    assert_eq!((q.point, q.st.hash()), (2, lied.hash()), "point 2 of the lied part");
    assert!(!out.contains("not disputed:"), "{out}");
    // B's loop takes the right part of A's at 10.2 where the feed reads 10.2.
    std::fs::write(&feed, feed_line(31_000, 0)).unwrap();
    std::fs::write(&feed, format!("{}\n", json!({"tick": 31_000u64, "t": 1_700_000_000_000u64 + 3_100_000, "p": 10.2}))).unwrap();
    let wc = h.p("loop-c");
    std::fs::create_dir_all(&wc).unwrap();
    into(&wc, &part, 31_010);
    let out = round(&h, &b, &wc, "31100");
    assert!(!out.contains("WRONG:"), "a right part is not disputed: {out}");
}

/// Reviews IR16-6 and IR19-2. B's part of 4 at 9.8 (B short wins: its due 22 KAS, its floor on 6 units 5.5 % of 58.8 KAS,
/// 3.234): B takes out 18.766 KAS, both asks scale to 3 KAS, and A's margin, 18 KAS after B's gain, scales with the leg:
/// A keeps ceil(18 x 6/10) = 10.8 KAS and the part pays A's key 7.2 KAS at its apply (the statement's last entry). B's
/// next false close stakes 0.6468 KAS (twice 3.234 at 10 %) against A's 10.8: the break-even of IR16-2, with no statement
/// of A's, so A's own time and ticket are untouched. A's loop, with job settle or without, sends nothing.
#[test]
fn a_part_of_side_b_pays_a_what_it_freed() {
    let mut h = H::new("p1-b");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12, &[]);
    let st = h.obj(&lib.dir, "script-KpfBiState", 30_050);
    let (pos, _) = one_183(&mut h, &lib, &market, &a, &b, &funder, 0);
    let (d, out) = h.build(&b, &["position", "exit", "--position", &pos, "--side", "b", "--units", "4", "--price", "9.8", "--t0", "31000", "--force", "--script", &st]);
    assert!(out.contains("A PART") && out.contains("side B takes out 18.766 KAS (the most with this cut: 18.766 KAS); its floor on what stays: 3.234 KAS"), "{out}");
    assert!(out.contains("side A's margin scales with the leg as the counter margins do: 10.8 KAS stay and 7.2 KAS are paid to its key when the part is applied") && out.contains("so a false close of side B's stakes 0.6468 KAS against what stays"), "{out}");
    let part = h.obj(&d, "bilateral-statement", 31_010);
    let BilateralObj::Statement { st: pst, .. } = obj_of(&part) else { panic!("a statement") };
    let l = pst.outs.list();
    assert_eq!((l.len(), l[2].value, l[2].to), (3, 720_000_000, position_of(&pos).a_key), "the position, B's amount, A's 7.2 KAS the last entry");
    let (d, out) = h.build(&funder, &["statement", "apply", "--statement", &part, "--script", &h.obj(&lib.dir, "script-KpfStmtApply", 30_050)]);
    assert!(out.contains("NOTE (review IR19-2): side A keeps 10.8 KAS on what stays, and 7.2 KAS were paid to its key at the apply (its margin a unit kept); a false close now stakes 0.6468 KAS by side B against it"), "{out}");
    let after = h.obj(&d, "bilateral-position", 31_620);
    let y = position_of(&after);
    assert_eq!((y.a_margin, y.b_margin, y.legs[0].size), (1_080_000_000, 323_400_000, 6 * UNIT));
    assert_eq!(y.bond_of(2), 64_680_000, "B's next false close stakes 0.6468 KAS against A's 10.8: 0.833 break-even, as before the part");
    let feed = h.p("feed.log");
    // (A statement is made at a reading no older than 8 s of the wall's time: the reading of 31,700 is written anew
    // before each round that may state.)
    let line = |tick: u64, t: u64| format!("{}\n", json!({"tick": tick, "t": t, "p": 9.8}));
    let fresh = || {
        let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
        std::fs::write(&feed, format!("{}{}", line(31_000, ms - 70_000), line(31_700, ms))).unwrap();
    };
    fresh();
    let feed_arg = format!("{market}={feed}");
    let coins = h.funding_at(1_000, 30_000);
    let round = |h: &H, w: &str, daa: &str, jobs: &str| -> String {
        h.ok(&["executor", "run", "--dir", w, "--keys", &a, "--key", &a, "--bond-max", "100", "--scripts", &lib.dir, "--daa", daa, "--rounds", "1", "--funder", &funder, "--funding", &coins, "--out-dir", w, "--feed-log", &feed_arg, "--anchor", &lib.anchors[11], "--registry", &lib.registry, "--jobs", jobs])
    };
    for (k, jobs) in ["keep,watch,settle", "keep,watch"].into_iter().enumerate() {
        let wa = h.p(&format!("loop-a{k}"));
        std::fs::create_dir_all(&wa).unwrap();
        // The part stated: judged right, kept.
        let sp = into(&wa, &part, 31_010);
        let out = round(&h, &wa, "31100", jobs);
        assert!(!out.contains("WRONG:"), "B's part at the reading is right: {out}");
        // Applied (the chain read): the position after it, the statement spent.
        std::fs::remove_file(&sp).unwrap();
        into(&wa, &after, 31_620);
        fresh();
        let out = round(&h, &wa, "31700", jobs);
        // (Review IR19-2: the part paid A; A's loop states nothing for it, so A's own time is not written.)
        assert!(!out.contains("settle: a part") && !out.contains("what the part freed"), "{out}");
        assert!(h.objs_if(&format!("{wa}/dry-run"), "bilateral statement").is_empty(), "A's loop sends nothing ({jobs}): {out}");
    }
}

/// The Indexer (`registry sync`) of a folder that holds the position: a chain block with A's part, then one with its
/// apply. It writes the statement, then the position after the part: the leg of 6 units from 10.2, the counter margins 3.
#[test]
fn the_indexer_rebuilds_the_position_after_a_part() {
    let mut h = H::new("p1-idx");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    // (The copies of the exit's scripts are not on this test's node: the library is written without them.)
    let lib = h.lib(&funder, 12, &["--no-copies"]);
    let (pos, txs) = one_183(&mut h, &lib, &market, &a, &b, &funder, 0);
    let st = h.obj(&lib.dir, "script-KpfBiState", 30_050);
    let (d, _) = h.build(&a, &["position", "exit", "--position", &pos, "--side", "a", "--units", "4", "--price", "10.2", "--t0", "31000", "--force", "--script", &st]);
    let part_tx = tx_in(&d);
    let part = h.obj(&d, "bilateral-statement", 31_010);
    let (d, _) = h.build(&funder, &["statement", "apply", "--statement", &part, "--script", &h.obj(&lib.dir, "script-KpfStmtApply", 30_050)]);
    let apply_tx = tx_in(&d);
    let d2 = h.p("registry");
    std::fs::create_dir_all(&d2).unwrap();
    into(&d2, &pos, 30_600);
    let genesis_txs: Vec<(Transaction, u64)> = [&lib.genesis, &lib.registry].iter().map(|f| (kpf_protocol::tx::tx_from_rpc_json(&read(f)["transaction"]).unwrap(), 30_050)).collect();
    let mut all = genesis_txs.clone();
    all.extend(txs.iter().map(|t| (t.clone(), 30_600)));
    let sync: Vec<String> = ["registry", "sync", "--dir", &d2, "--lib", &lib.genesis, "--registry", &lib.registry, "--node", "ws://fake:1"].iter().map(|s| s.to_string()).collect();
    let st0 = Rc::new(RefCell::new(Shared { daa: 30_700, end: 30_710, sink: "c0".into(), outputs: standing(&all), chain: BTreeMap::new(), blocks: BTreeMap::new() }));
    run_args(sync.clone(), st0).unwrap();
    // The part, accepted in c1.
    all.push((part_tx.clone(), 31_010));
    let mut blocks = BTreeMap::new();
    block(&mut blocks, "c1", 31_010, std::slice::from_ref(&part_tx));
    let st1 = Rc::new(RefCell::new(Shared { daa: 31_100, end: 31_110, sink: "c1".into(), outputs: standing(&all), chain: [("c0".to_string(), answer(&[("c1", std::slice::from_ref(&part_tx))], &[]))].into_iter().collect(), blocks: blocks.clone() }));
    run_args(sync.clone(), st1).unwrap();
    let stmts = h.objs_if(&d2, "bilateral-statement");
    assert_eq!(stmts.len(), 1, "the part's statement is written: {stmts:?}");
    let BilateralObj::Statement { said, .. } = obj_of(&stmts[0]) else { panic!("a statement") };
    assert_eq!(kpf_protocol::bilateral::PosWithdraw::read(&said).unwrap().cut(), 4 * UNIT, "the cut read from the chain");
    // Its apply, accepted in c2.
    all.push((apply_tx.clone(), 31_620));
    block(&mut blocks, "c2", 31_620, std::slice::from_ref(&apply_tx));
    let st2 = Rc::new(RefCell::new(Shared { daa: 31_700, end: 31_710, sink: "c2".into(), outputs: standing(&all), chain: [("c1".to_string(), answer(&[("c2", std::slice::from_ref(&apply_tx))], &[]))].into_iter().collect(), blocks }));
    run_args(sync, st2).unwrap();
    let ps: Vec<kpf_protocol::bilateral::Bilateral> = h.objs_if(&d2, "bilateral-position").iter().map(|f| position_of(f)).collect();
    let after = ps.iter().find(|x| x.legs[0].size == 6 * UNIT).unwrap_or_else(|| panic!("the position after the part is written: {:?}", ps.iter().map(|x| x.legs[0].size).collect::<Vec<_>>()));
    assert_eq!(after.legs[0].entry, 1_020_000_000);
    assert_eq!((after.a_counter_margin, after.b_counter_margin), (3 * KAS as i64, 3 * KAS as i64));
    assert_eq!(after.a_margin, 22 * KAS as i64 - 1_863_400_000, "A's gain settled and its amount out");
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
        let txid = format!("{:064x}", 0xe31_0000u64 + self.n as u64);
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
