//! A leg out at the command line (build OUT, docs/DESIGN-LEG-OUT.md, 11 "At the command line"): a withdrawal (kind 2)
//! that names one leg of a position of several at said's 16..24 and takes it out whole, the position going on with the
//! others. From files, with no node but a script's (`node::set_test_wire`: no socket is opened, no node is used); every
//! transaction is verified in the script engine before its files are written.
//!
//! - `the_loop_merges_across_markets_and_a_stop_takes_its_leg_out`: A's stop of market 1 keeps nothing, market 2's keeps
//!   units; A's loop of this tool's library merges the two positions across markets (the second merge guard lifted).
//!   Market 1 past the stop: the loop states market 1's leg out through the ticket by its own key of no side; just past
//!   the level and short of the ticket's line, A's own leg out (`position close --leg K --take 0`). Applied, the position
//!   of one leg; the loop reads it, market 1's ticket dead and market 2's standing after a leg out of no time.
//! - `a_strangers_merge_and_a_stop_that_keeps_nothing`: two marked positions of two markets merged by a stranger's
//!   transaction, by nobody's signature; A's stop of market 1 that keeps nothing, executed by another key, takes market 1's
//!   leg out alone (`position exit --execute`).
//! - `position_close_takes_one_markets_leg_out`: `position close --market M` and `--leg K` by the side: its leg out, by
//!   default the most above its floor on what stays, `--take KAS` honoured and beyond the most refused, a position of one
//!   leg refused; applied, the position of the other leg.
//! - `the_leg_out_waits_while_the_other_side_is_below_its_line`: E2 of the paper, refused and said; at a price where the
//!   other side stands at its line again, taken.
//! - `a_leg_out_behind_a_reserve`: B in the position, A behind R, two markets: B's stop of market 1 executed through its
//!   ticket by a stranger takes market 1's leg out; applied with R, the position of one leg goes on under
//!   `KpfBiStateBehind` (a close of it taken by the tool); `position close --leg` by the side in the position and by the
//!   side behind.
//! - `two_legs_of_one_market_behind_a_reserve_take_no_leg_out`: two legs of one market of opposite directions behind a
//!   reserve: the ticket says its stop closes the whole by its side's own key, and a stranger's execution is refused
//!   (the apply holds one leg a row: the two legs are netted first).
//! - `the_indexer_reads_a_leg_out_of_both_forms`: `registry sync` reads a leg out and its apply from the chain and writes
//!   the position of one leg, on the 183 form and behind a reserve (R after it too).

#![allow(dead_code)]

use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::process::Command;
use std::rc::Rc;
use std::time::Duration;

use kaspa_consensus_core::tx::Transaction;
use kpf_cli::node::{load_reset, set_test_wire, Wire};
use kpf_protocol::bilateral::{Bilateral, BilateralObj, PosWithdraw};
use kpf_protocol::cross::SIDE_A;
use kpf_protocol::either::{Either, EitherObj};
use kpf_protocol::error::from_hex;
use kpf_protocol::exit::ExitNote;
use kpf_protocol::network::{spk_address, Network};
use kpf_protocol::reserve::Reserve;
use serde_json::{json, Value};

const KAS: u64 = 100_000_000;
/// The scale of the markets' units.
const UNIT: i64 = 100_000_000;
/// The positions' landing.
const LANDED: u64 = 30_600;

// ------------------------------------------------------------------------------------------- the files

fn read(f: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap()
}
fn obj_of(f: &str) -> BilateralObj {
    BilateralObj::decode(&from_hex(read(f)["bilateral"].as_str().expect("a bilateral object")).unwrap()).unwrap()
}
fn position_of(f: &str) -> Bilateral {
    let BilateralObj::Position(x) = obj_of(f) else { panic!("{f} is not a position of 183 bytes") };
    x
}
fn either_of(f: &str) -> Either {
    let BilateralObj::Either(EitherObj::Position(p)) = obj_of(f) else { panic!("{f} is not a position with a side behind") };
    p
}
fn reserve_of(f: &str) -> Reserve {
    let BilateralObj::Either(EitherObj::Reserve { r, .. }) = obj_of(f) else { panic!("{f} is not a reserve of a bilateral registry") };
    r
}
/// A statement's kind and what it says, of either form.
fn said_of(f: &str) -> (i64, Vec<u8>) {
    match obj_of(f) {
        BilateralObj::Statement { st, said, .. } => (st.kind, said),
        BilateralObj::Either(EitherObj::Statement { st, said, .. }) => (st.kind, said),
        o => panic!("{f}: not a statement: {o:?}"),
    }
}
/// The number of 8 bytes at `i` of `said`, as the scripts write it (sign and magnitude).
fn at(said: &[u8], i: usize) -> i64 {
    kpf_protocol::state::int8(&said[i..i + 8])
}
fn note_of(f: &str) -> ExitNote {
    let BilateralObj::Offer(o) = obj_of(f) else { panic!("{f} is not an offer note") };
    let t = &read(f)["ticket"];
    let n = ExitNote::of_offer(&o).unwrap_or_else(|| panic!("{f} is an offered side, not a ticket"));
    ExitNote { k: t["k"].as_i64().unwrap_or(1), keep_lo: t["keep_lo"].as_i64().unwrap_or(0), keep_hi: t["keep_hi"].as_i64().unwrap_or(0), ..n }
}
fn name(f: &str) -> String {
    PathBuf::from(f).file_name().unwrap().to_string_lossy().into_owned()
}
/// `f` copied into the folder `dir`, landed at `daa`.
fn into(dir: &str, f: &str, daa: u64) -> String {
    let mut v = read(f);
    v["daa"] = json!(daa);
    let p = format!("{dir}/{}", name(f));
    std::fs::write(&p, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    p
}
/// A line of the feed's log: a reading of the grid time `tick`, read now.
fn feed_line(tick: u64, p: f64) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |x| x.as_millis() as u64);
    format!("{}\n", json!({"tick": tick, "t": now, "p": p}))
}
/// The place of the leg of `x` in the market of the position `of` (its first leg's).
fn leg_in(x: &Bilateral, of: &str) -> i64 {
    let m = position_of(of).legs[0].market;
    x.legs.iter().position(|l| l.market == m).expect("a leg of that market") as i64 + 1
}
fn tx_in(dir: &str) -> Transaction {
    let f = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).find(|p| p.to_string_lossy().ends_with("-tx.json")).expect("a transaction's file");
    kpf_protocol::tx::tx_from_rpc_json(&read(&f.display().to_string())["transaction"]).unwrap()
}

// ------------------------------------------------------------------------------------------- the 183 form

/// A story of the 183 form: a funder of the dry runs, two markets, a library of this tool.
struct Story {
    h: H,
    funder: String,
    market: String,
    market2: String,
    lib: Lib,
    anchor: usize,
    /// Where the funder's coin of a loop's round landed.
    coin_daa: u64,
}

impl Story {
    fn new(tag: &str) -> Story {
        let mut h = H::new(tag);
        let funder = h.key("funder");
        let market = h.market("market.json", "feed.txt", FEED);
        let market2 = h.market("market2.json", "feed2.txt", FEED2);
        let lib = h.lib(&funder, 12, &[]);
        Story { h, funder, market, market2, lib, anchor: 0, coin_daa: 31_050 }
    }

    fn script(&self, name: &str) -> String {
        self.h.obj(&self.lib.dir, &format!("script-{name}"), 30_050)
    }

    /// The position of `long` against `short` in `market`: `units` at 10, `margin` KAS a side, landed at `LANDED`; marked
    /// (its orders let it be merged across markets).
    fn position_in(&mut self, market: &str, long: &str, short: &str, units: &str, margin: &str) -> String {
        let (place, mat) = (self.script("KpfOrderPlace"), self.script("KpfOrderMatch"));
        let order = |s: &mut Story, who: &str, way: &str| -> String {
            let (d, _) = s.h.build(who, &["order", "place", "--lib-unchecked", "--direction", way, "--market", market, "--units", units, "--price", "10", "--margin", margin, "--anchor", &s.lib.anchors[s.anchor % 11].clone(), "--registry", &s.lib.registry.clone(), "--script", &place]);
            s.anchor += 1;
            s.h.obj(&d, "bilateral-order", 30_100 + s.anchor as u64)
        };
        let (lo, so) = (order(self, long, "long"), order(self, short, "short"));
        let funder = self.funder.clone();
        let (d, _) = self.h.build(&funder, &["order", "match", "--long", &lo, "--short", &so, "--script", &mat, "--daa", "30500"]);
        self.h.obj(&d, "bilateral-position", LANDED)
    }

    /// `a` and `b` merged by `by`'s transaction (`position merge`, by nobody's signature), landed at `daa`.
    fn merged(&mut self, by: &str, a: &str, b: &str, daa: u64) -> String {
        let merge = self.script("KpfBiMerge");
        let (d, out) = self.h.build(by, &["position", "merge", "--position", a, "--with", b, "--script", &merge]);
        assert!(out.contains("one bilateral position of 2 legs"), "{out}");
        self.h.obj(&d, "bilateral-position", daa)
    }

    /// A folder `name` holding `files` as landed at the DAA each names.
    fn folder(&self, name: &str, files: &[(&str, u64)]) -> String {
        let w = self.h.p(name);
        std::fs::create_dir_all(&w).unwrap();
        for (f, daa) in files {
            into(&w, f, *daa);
        }
        w
    }

    /// A log of the feed `name` of one reading.
    fn feed(&self, name: &str, tick: u64, p: f64) -> String {
        let f = self.h.p(name);
        std::fs::write(&f, feed_line(tick, p)).unwrap();
        f
    }

    /// A ticket of `who`'s side A of `p` (`flags` its levels and leg), placed, with `--dir w` where given: its file in `w`.
    fn ticket_in(&mut self, who: &str, p: &str, flags: &[&str], w: &str, dir: bool) -> String {
        let place = self.script("KpfOfferPlaceBilateral");
        let mut v = vec!["position", "exit", "--position", p, "--side", "a"];
        if dir {
            v.extend(["--dir", w]);
        }
        v.extend_from_slice(flags);
        let (anchor, registry) = (self.lib.anchors[11].clone(), self.lib.registry.clone());
        v.extend(["--daa", "31000", "--anchor", &anchor, "--registry", &registry, "--script", &place]);
        let (d, _) = self.h.build(who, &v);
        into(w, &self.h.obj(&d, "offered-side", 31_010), 31_010)
    }

    /// One round of `who`'s own loop over `w` at `daa`, its key the funder, `feeds` one a market, `more` flags after;
    /// offline (`--funding`), the copies of the library of `scripts` (this tool's library where `None`).
    fn round_with(&mut self, w: &str, who: &str, daa: &str, feeds: &[String], more: &[&str], scripts: Option<&str>) -> String {
        let coins = self.h.funding_at(1_000, self.coin_daa);
        let lib_dir = scripts.map(String::from).unwrap_or_else(|| self.lib.dir.clone());
        let mut v: Vec<&str> = vec!["executor", "run", "--dir", w, "--keys", who, "--key", who, "--funder", who, "--scripts", &lib_dir, "--daa", daa, "--rounds", "1", "--funding", &coins, "--out-dir", w];
        for f in feeds {
            v.extend(["--feed-log", f.as_str()]);
        }
        v.extend_from_slice(more);
        self.h.ok(&v)
    }

    fn round(&mut self, w: &str, who: &str, daa: &str, feeds: &[String], more: &[&str]) -> String {
        self.round_with(w, who, daa, feeds, more, None)
    }

    /// The anchor and registry a loop that places a ticket is given.
    fn placing(&self) -> Vec<String> {
        vec!["--anchor".into(), self.lib.anchors[11].clone(), "--registry".into(), self.lib.registry.clone()]
    }
}

/// A long 10 of market 1 and long 5 of market 2 at 10 against B, 20 KAS a side each. A's stop of market 1 at 9.6 keeps
/// nothing (the default), market 2's at 9 keeps 2 of 5, each placed with `--dir` (the levels kept in A's folder). A's own
/// loop with its default jobs merges the two across markets: the library holds the leg out, so a stop that keeps nothing
/// takes its own market's leg out and the second merge guard is lifted (docs/DESIGN-LEG-OUT.md, 4.5; as built before it,
/// `auditIR22_cli`'s guard held this merge back). On the merged position, a ticket a market placed by hand: market 1 at
/// 9.5 (past its line, 9.576) and market 2 at 10: the loop states market 1's leg out through the ticket by its own key of
/// no side (kind 2 naming the leg, the ticket's fee its amount, no time written); market 2's ticket stands. Market 1 at
/// 9.59 (past the level, short of what the loop executes): A's own leg out of market 1's leg, taking nothing out. The
/// ticket's leg out applied: the position of one leg (market 2's); the loop reads it, market 1's ticket dead and market
/// 2's standing.
#[test]
fn the_loop_merges_across_markets_and_a_stop_takes_its_leg_out() {
    let mut s = Story::new("legout-loop");
    let (a, b) = (s.h.key("a"), s.h.key("b"));
    let (m1, m2) = (s.market.clone(), s.market2.clone());
    let p1 = s.position_in(&m1, &a, &b, "10", "20");
    let p2 = s.position_in(&m2, &a, &b, "5", "20");
    let w = s.h.p("wa");
    std::fs::create_dir_all(&w).unwrap();
    s.ticket_in(&a, &p1, &["--stop", "9.6"], &w, true);
    s.ticket_in(&a, &p2, &["--stop", "9", "--stop-keep", "2"], &w, true);
    into(&w, &p1, LANDED);
    into(&w, &p2, LANDED);
    let feeds = [format!("{m1}={}", s.feed("f1.log", 31_100, 10.0)), format!("{m2}={}", s.feed("f2.log", 31_100, 10.0))];
    let out = s.round(&w, &a, "31120", &feeds, &[]);
    assert!(out.contains("(one counterparty, signed by nobody)") && out.contains("== position merge"), "merged across markets, a stop that keeps nothing beside: {out}");
    assert!(!out.contains("are left as they are"), "{out}");
    let one = s.h.obj(&format!("{w}/dry-run"), "bilateral-position", 31_200);
    let x = position_of(&one);
    assert_eq!(x.legs.len(), 2);
    let (k1, k2) = (leg_in(&x, &p1), leg_in(&x, &p2));
    // A ticket a market on the merged position, placed by hand, the levels kept.
    let w2 = s.h.p("w2");
    std::fs::create_dir_all(&w2).unwrap();
    let pw = into(&w2, &one, 31_200);
    let n1 = s.ticket_in(&a, &pw, &["--market", &m1, "--stop", "9.6"], &w2, true);
    let n2 = s.ticket_in(&a, &pw, &["--market", &m2, "--stop", "9", "--stop-keep", "2"], &w2, true);
    assert_eq!((note_of(&n1).k, note_of(&n2).k), (k1, k2));
    // Market 1 past its stop's line: its leg out through the ticket, by the loop's own key of no side.
    let feeds = [format!("{m1}={}", s.feed("g1.log", 31_300, 9.5)), format!("{m2}={}", s.feed("g2.log", 31_300, 10.0))];
    let out = s.round(&w2, &a, "31320", &feeds, &["--jobs", "keep,watch,exits", "--bond-max", "100"]);
    assert!(out.contains("is crossed at 9.5 KAS (grid time 31300)") && out.contains(&name(&n1)), "{out}");
    assert!(out.contains(&format!("a leg out of side A through its ticket at 9.5 KAS (leg {k1})")) && out.contains("a key of neither side: it writes no time; the side's tickets on the other legs stand"), "market 1's stop takes market 1's leg out: {out}");
    assert!(!out.lines().any(|l| l.contains(&name(&n2)) && l.contains("is dead")) && !out.contains("has no live ticket"), "market 2's ticket stands: {out}");
    let st = s.h.obj(&format!("{w2}/dry-run"), "bilateral-statement", 31_330);
    let (kind, said) = said_of(&st);
    assert_eq!((kind, at(&said, 16), at(&said, 8)), (2, k1, 20_000_000), "a leg out of market 1's leg, the ticket's fee its amount");
    assert_eq!(at(&said, 108), -10 * UNIT, "B's units in the leg: A long 10");
    // Market 1 just past the level, short of what the loop executes through the ticket: A's own leg out.
    let w3 = s.folder("w3", &[(&one, 31_200), (&n1, 31_010), (&n2, 31_010)]);
    std::fs::copy(format!("{w2}/exits.json"), format!("{w3}/exits.json")).unwrap();
    let feeds3 = [format!("{m1}={}", s.feed("h1.log", 31_300, 9.59)), format!("{m2}={}", s.feed("h2.log", 31_300, 10.0))];
    let out = s.round(&w3, &a, "31320", &feeds3, &["--jobs", "keep,watch,exits", "--bond-max", "100"]);
    assert!(out.contains(&format!("your own leg out of leg {k1}, at once, the position going on")) && out.contains("A LEG OUT") && out.contains("side A takes out nothing") && out.contains("== position close (a leg out)"), "A's own leg out: {out}");
    let own = s.h.obj(&format!("{w3}/dry-run"), "bilateral-statement", 31_330);
    let (kind, said) = said_of(&own);
    assert_eq!((kind, at(&said, 16), at(&said, 8)), (2, k1, 0), "A's own leg out, nothing taken out");
    // The ticket's leg out applied: the position of market 2's one leg.
    let (funder, apply) = (s.funder.clone(), s.script("KpfStmtApply"));
    let (d, out) = s.h.build(&funder, &["statement", "apply", "--statement", &st, "--script", &apply]);
    assert!(out.contains("applied as stated") && out.contains(&format!("a leg out (docs/DESIGN-LEG-OUT.md): leg {k1} leaves whole; the position goes on with 1 leg(s)")), "{out}");
    let after = s.h.obj(&d, "bilateral-position", 31_950);
    let y = position_of(&after);
    assert_eq!((y.legs.len(), y.legs_n(), y.legs[0].market), (1, 1, position_of(&p2).legs[0].market), "market 2's leg alone, the count one less");
    assert_eq!(y.a_cooldown, x.a_cooldown, "a key of no side writes no time of A's");
    // The loop over the position of one leg: market 1's ticket dead, market 2's standing.
    let w4 = s.folder("w4", &[(&after, 31_950), (&n1, 31_010), (&n2, 31_010)]);
    std::fs::copy(format!("{w2}/exits.json"), format!("{w4}/exits.json")).unwrap();
    let feeds4 = [format!("{m1}={}", s.feed("k1.log", 32_000, 9.5)), format!("{m2}={}", s.feed("k2.log", 32_000, 10.0))];
    let place: Vec<String> = [vec!["--jobs".to_string(), "keep,watch,exits".into()], s.placing()].concat();
    let place: Vec<&str> = place.iter().map(String::as_str).collect();
    let out = s.round(&w4, &a, "32020", &feeds4, &place);
    assert!(out.lines().any(|l| l.contains(&name(&n1)) && l.contains("is dead")), "market 1's ticket, its leg gone: {out}");
    assert!(!out.lines().any(|l| l.contains(&name(&n2)) && l.contains("is dead")), "market 2's ticket stands on the position of one leg: {out}");
}

/// Two marked positions of two markets (A long 10 of market 1 and long 5 of market 2 at 10 against B), A's stop of market
/// 1 at 9.6 placed on the first, keeping nothing. A stranger C merges them by nobody's signature, as anyone may: A's ticket
/// stands on market 1's leg of the merged position (the merge keeps the birth and time of the later input, its). C
/// executes it at 9.5 and 10: market 1's leg out alone (kind 2 naming the leg), market 2's leg going on; refused where
/// market 1 is not past the level.
#[test]
fn a_strangers_merge_and_a_stop_that_keeps_nothing() {
    let mut s = Story::new("legout-stranger");
    let (a, b, c) = (s.h.key("a"), s.h.key("b"), s.h.key("c"));
    let (m1, m2) = (s.market.clone(), s.market2.clone());
    // (Market 2's first: market 1's position lands later, so the merge keeps its birth and time for A, and A's ticket on
    // it stands: build BIRTH, rule 3.)
    let p2 = s.position_in(&m2, &a, &b, "5", "20");
    let p1 = s.position_in(&m1, &a, &b, "10", "20");
    let wt = s.h.p("tickets");
    std::fs::create_dir_all(&wt).unwrap();
    let t = s.ticket_in(&a, &p1, &["--stop", "9.6"], &wt, false);
    let one = s.merged(&c, &p1, &p2, 31_000);
    let x = position_of(&one);
    let k1 = leg_in(&x, &p1);
    assert_eq!(note_of(&t).on_183(&x).map(|n| n.k), Some(k1), "A's ticket stands on market 1's leg of the merged position");
    let state = s.script("KpfBiState");
    let prices = |p1x: &str, p2x: &str| if k1 == 1 { format!("{p1x},{p2x}") } else { format!("{p2x},{p1x}") };
    let (d, out) = s.h.build(&c, &["position", "exit", "--execute", "--lib-unchecked", "--registry-unchecked", "--ticket", &t, "--position", &one, "--prices", &prices("9.5", "10"), "--t0", "31100", "--script", &state]);
    assert!(out.contains(&format!("a leg out of side A through its ticket at 9.5 KAS (leg {k1})")) && out.contains("a key of neither side: it writes no time") && out.contains("the other 1 leg(s) going on"), "{out}");
    let st = s.h.obj(&d, "bilateral-statement", 31_110);
    let (kind, said) = said_of(&st);
    assert_eq!((kind, at(&said, 16)), (2, k1), "a leg out of market 1's leg, not a close of the whole");
    let BilateralObj::Statement { on, .. } = obj_of(&st) else { panic!("a statement") };
    let tk = PosWithdraw::read(&said).unwrap();
    let after = on.after_of_kind(2, &tk, 31_100).expect("the position after the leg out");
    assert_eq!((after.legs.len(), after.legs[0].market), (1, position_of(&p2).legs[0].market), "market 2's leg goes on");
    let err = s.h.refused(&c, &["position", "exit", "--execute", "--lib-unchecked", "--registry-unchecked", "--ticket", &t, "--position", &one, "--prices", &prices("9.7", "10"), "--t0", "31100", "--script", &state]);
    assert!(err.contains("the ticket's trigger does not hold"), "{err}");
}

/// A long 10 of market 1 and long 5 of market 2 at 10 against B, 20 KAS a side each, merged. `position close --market
/// M2 --side a` at 10.5 and 10.2: A's leg out of market 2's leg, told before it is signed, taking out by default all above
/// its floor on what stays (the model's most); `--leg K --take 1` takes out 1 KAS; `--take` beyond the most is refused,
/// and so are `--take` without a leg and a leg out of a position of one leg. Applied: the position of market 1's leg.
#[test]
fn position_close_takes_one_markets_leg_out() {
    let mut s = Story::new("legout-close");
    let (a, b) = (s.h.key("a"), s.h.key("b"));
    let (m1, m2) = (s.market.clone(), s.market2.clone());
    let p1 = s.position_in(&m1, &a, &b, "10", "20");
    let p2 = s.position_in(&m2, &a, &b, "5", "20");
    let one = s.merged(&a, &p1, &p2, 31_000);
    let x = position_of(&one);
    let (k1, k2) = (leg_in(&x, &p1), leg_in(&x, &p2));
    let state = s.script("KpfBiState");
    let px: Vec<i64> = (1..=2).map(|k| if k == k1 { 1_050_000_000 } else { 1_020_000_000 }).collect();
    let prices = px.iter().map(|p| format!("{}", *p as f64 / 1e8)).collect::<Vec<_>>().join(",");
    let most = x.take_max_out_at(SIDE_A, &px, 31_100, k2);
    assert!(most > 0);
    let (d, out) = s.h.build(&a, &["position", "close", "--position", &one, "--side", "a", "--market", &m2, "--prices", &prices, "--t0", "31100", "--force", "--script", &state]);
    assert!(out.contains(&format!("A LEG OUT (docs/DESIGN-LEG-OUT.md): side A takes leg {k2} out whole")) && out.contains("The position goes on with 1 leg(s)"), "{out}");
    assert!(out.contains(&format!("(the most with leg {k2} out: ")) && out.contains("TICKETS: a leg out by side A's own key writes its time, so it ends side A's own tickets"), "{out}");
    assert!(out.contains("== position close (a leg out)"), "{out}");
    let st = s.h.obj(&d, "bilateral-statement", 31_110);
    let (kind, said) = said_of(&st);
    assert_eq!((kind, at(&said, 16), at(&said, 8)), (2, k2, most), "A's leg out of market 2, the most taken out");
    // --leg K --take 1.
    let (d, _) = s.h.build(&a, &["position", "close", "--position", &one, "--side", "a", "--leg", &k2.to_string(), "--take", "1", "--prices", &prices, "--t0", "31100", "--force", "--script", &state]);
    let (_, said1) = said_of(&s.h.obj(&d, "bilateral-statement", 31_110));
    assert_eq!((at(&said1, 16), at(&said1, 8)), (k2, KAS as i64), "--take 1: 1 KAS out");
    // Refused: beyond the most, --take without a leg, a position of one leg.
    let err = s.h.refused(&a, &["position", "close", "--position", &one, "--side", "a", "--market", &m2, "--take", "1000", "--prices", &prices, "--t0", "31100", "--force", "--script", &state]);
    assert!(err.contains("takes out at most") && err.contains("Nothing is sent"), "{err}");
    let err = s.h.refused(&a, &["position", "close", "--position", &one, "--side", "a", "--take", "1", "--prices", &prices, "--t0", "31100", "--force", "--script", &state]);
    assert!(err.contains("--take KAS is of a leg out"), "{err}");
    let err = s.h.refused(&a, &["position", "close", "--position", &p1, "--side", "a", "--leg", "1", "--price", "10", "--t0", "31100", "--script", &state]);
    assert!(err.contains("the position has one leg: a leg out is of a position of two legs or more"), "{err}");
    // Applied: market 1's leg alone, A's margin less what it took out.
    let (funder, apply) = (s.funder.clone(), s.script("KpfStmtApply"));
    let (d, out) = s.h.build(&funder, &["statement", "apply", "--statement", &st, "--script", &apply]);
    assert!(out.contains("applied as stated") && out.contains(&format!("leg {k2} leaves whole")), "{out}");
    let y = position_of(&s.h.obj(&d, "bilateral-position", 31_750));
    assert_eq!((y.legs.len(), y.legs[0].market, y.legs[0].entry), (1, position_of(&p1).legs[0].market, 1_050_000_000), "market 1's leg from its price");
}

/// E2 of the paper (docs/DESIGN-LEG-OUT.md, 6 and 13, question 5). A long 10 of market 1 and 5 of market 2 at 10 against
/// B, 10 KAS a side each, merged (20 a side). Market 1 at 11.4 and market 2 at 10: A gains 14, B's due 6 KAS below its
/// line on 164 KAS of notional (7.38): A's leg out of market 2 is refused and said why (B is to be stepped first). Market 1
/// at 11: B's due 10 above its line (7.2): taken.
#[test]
fn the_leg_out_waits_while_the_other_side_is_below_its_line() {
    let mut s = Story::new("legout-e2");
    let (a, b) = (s.h.key("a"), s.h.key("b"));
    let (m1, m2) = (s.market.clone(), s.market2.clone());
    let p1 = s.position_in(&m1, &a, &b, "10", "10");
    let p2 = s.position_in(&m2, &a, &b, "5", "10");
    let one = s.merged(&a, &p1, &p2, 31_000);
    let x = position_of(&one);
    let k1 = leg_in(&x, &p1);
    let state = s.script("KpfBiState");
    let prices = |p1x: &str| if k1 == 1 { format!("{p1x},10") } else { format!("10,{p1x}") };
    let err = s.h.refused(&a, &["position", "close", "--position", &one, "--side", "a", "--market", &m2, "--prices", &prices("11.4"), "--t0", "31100", "--force", "--script", &state]);
    assert!(err.contains("REFUSED") && err.contains("the other side stands below its maintenance less the tolerance") && err.contains("step it (`position liquidate`)"), "{err}");
    let (d, out) = s.h.build(&a, &["position", "close", "--position", &one, "--side", "a", "--market", &m2, "--prices", &prices("11"), "--t0", "31100", "--force", "--script", &state]);
    assert!(out.contains("A LEG OUT"), "{out}");
    let (kind, said) = said_of(&s.h.obj(&d, "bilateral-statement", 31_110));
    assert_eq!((kind, at(&said, 16)), (2, 3 - k1));
}

// ------------------------------------------------------------------------------------------- behind a reserve

/// A behind its reserve R (300 KAS), B in the position with `margin` KAS a market: A long 10 at 10 in the first market,
/// short 5 at 20 in the second, merged into one position of two legs (as `steplegs_cli.rs`). The merged position (landed
/// at 30,400), R after the two takes, and the transactions in order.
#[allow(clippy::too_many_arguments)]
fn two_legs(h: &mut H, lib: &Lib, m1: &str, m2: &str, a: &str, b: &str, funder: &str, margin: &str) -> (String, String, Vec<Transaction>) {
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let mut txs = vec![];
    let (d, _) = h.build(a, &["reserve", "open", "--form", "bilateral", "--market", m1, "--held", "300", "--lib", &lib.genesis, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &s(h, "KpfResOpenBilateral")]);
    txs.push(tx_in(&d));
    let mut r = h.obj(&d, "either-reserve", 30_100);
    let takes = h.objs(&lib.dir, "script-KpfResTakeLeg", 30_050);
    let mut pos = vec![];
    for (k, (market, way_a, units, price)) in [(m1, "long", "10", "10"), (m2, "short", "5", "20")].into_iter().enumerate() {
        let way_b = if way_a == "long" { "short" } else { "long" };
        let (d, _) = h.build(a, &["order", "place", "--lib-unchecked", "--reserve", &r, "--direction", way_a, "--market", market, "--units", units, "--price", price, "--anchor", &lib.anchors[1 + 2 * k], "--registry", &lib.registry, "--script", &s(h, "KpfOrderPlace")]);
        txs.push(tx_in(&d));
        let oa = h.obj(&d, "either-order", 30_200);
        let (d, _) = h.build(b, &["order", "place", "--takes-behind", "--margin", margin, "--direction", way_b, "--market", market, "--units", units, "--price", price, "--anchor", &lib.anchors[2 + 2 * k], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &s(h, "KpfOrderPlace")]);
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
fn prices_of(p: &Either, x1: &str, x2: &str) -> String {
    p.x.legs.iter().map(|l| if l.entry == 10 * UNIT { x1 } else { x2 }).collect::<Vec<_>>().join(",")
}

/// The place (1 or 2) of the leg of `p` entered at `entry`.
fn leg_at(p: &Either, entry: i64) -> i64 {
    p.x.legs.iter().position(|l| l.entry == entry).expect("the leg") as i64 + 1
}

/// Cell a: A behind R, B in the position with 10 KAS a market, B short 10 of market 1 at 10 and long 5 of market 2 at 20.
/// B's stop of market 1 at 10.4 (keeping nothing) executed by a stranger C at 10.5 and 20: market 1's leg out through the
/// ticket, the fee out of B's margin; applied with R, the position of market 2's one leg (its fixed part of one leg) and
/// R's market 1 row emptied. The position goes on under `KpfBiStateBehind`: B's own close of it is taken by the tool. By
/// hand on the two legs: `position close --leg K` by B (in the position, the most by default) and by A (behind, nothing
/// out; `--take` refused).
#[test]
fn a_leg_out_behind_a_reserve() {
    let mut h = H::new("legout-249");
    let (funder, a, b, c) = (h.key("funder"), h.key("a"), h.key("b"), h.key("c"));
    let m1 = h.market("market.json", "feed.txt", FEED);
    let m2 = h.market("market2.json", "feed2.txt", FEED2);
    let lib = h.lib(&funder, 12, &[]);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (pos, r, _) = two_legs(&mut h, &lib, &m1, &m2, &a, &b, &funder, "10");
    let p = either_of(&pos);
    assert!(p.legs_out_built(), "two legs, one side behind: a leg out is built");
    let (k1, k2) = (leg_at(&p, 10 * UNIT), leg_at(&p, 20 * UNIT));
    // B's stop of market 1 (B short: the high level), keeping nothing.
    let (d, out) = h.build(&b, &["position", "exit", "--position", &pos, "--side", "b", "--market", &m1, "--stop", "10.4", "--daa", "31000", "--anchor", &lib.anchors[11], "--registry", &lib.registry, "--script", &s(&h, "KpfOfferPlaceBilateral")]);
    assert!(out.contains(&format!("takes leg {k1}'s market's leg out whole")), "the ticket says what its stop does: {out}");
    let t = h.obj(&d, "offered-side", 31_010);
    let st_script = s(&h, "KpfBiStateLegsBehind");
    let (d, out) = h.build(&c, &["position", "exit", "--execute", "--lib-unchecked", "--registry-unchecked", "--ticket", &t, "--position", &pos, "--prices", &prices_of(&p, "10.5", "20"), "--t0", "31100", "--script", &st_script]);
    assert!(out.contains(&format!("a leg out of side B through its ticket at 10.5 KAS (leg {k1})")) && out.contains("a key of neither side") && out.contains("out of side B's margin"), "{out}");
    let st = h.obj(&d, "either-statement", 31_110);
    let (kind, said) = said_of(&st);
    assert_eq!((kind, at(&said, 16), at(&said, 8)), (2, k1, 20_000_000), "market 1's leg out, the ticket's fee its amount");
    // Applied with R: the position of one leg.
    let (d, out) = h.build(&funder, &["statement", "apply", "--statement", &st, "--reserve", &r, "--script", &s(&h, "KpfBiApplyWithdrawLegsBehind")]);
    assert!(out.contains("applied"), "{out}");
    let after = h.obj(&d, "either-position", 31_750);
    let y = either_of(&after);
    assert_eq!((y.x.legs.len(), y.x.count % 1000, y.x.legs[0].entry), (1, 1, 20 * UNIT), "market 2's leg alone, the count one less");
    let BilateralObj::Either(EitherObj::Statement { st: stated, .. }) = obj_of(&st) else { panic!("a statement") };
    assert_eq!(y.hash(), stated.outs.list()[0].to, "the position the leg out names, its fixed part of one leg (without the mark of several legs)");
    let r2 = reserve_of(&h.obj(&d, "either-reserve", 31_750));
    let r0 = reserve_of(&r);
    assert_eq!(r0.rows.iter().map(|x| x.gross).sum::<i64>() - r2.rows.iter().map(|x| x.gross).sum::<i64>(), 10 * UNIT, "R's market 1 row: the leg out");
    assert!(r2.held - r2.owed >= r2.floors());
    // It goes on under KpfBiStateBehind: B's own close of it.
    let (_, out) = h.build(&b, &["position", "close", "--position", &after, "--side", "b", "--price", "20", "--t0", "31800", "--script", &s(&h, "KpfBiStateBehind")]);
    assert!(out.contains("not submitted"), "{out}");
    // By hand on the two legs: B's leg out of market 2 (the most by default), A's of market 1 (nothing out).
    let (d, out) = h.build(&b, &["position", "close", "--lib-unchecked", "--registry-unchecked", "--position", &pos, "--side", "b", "--leg", &k2.to_string(), "--prices", &prices_of(&p, "10", "20"), "--t0", "31100", "--reserve", &r, "--script", &st_script]);
    assert!(out.contains(&format!("A LEG OUT (docs/DESIGN-LEG-OUT.md): side B takes leg {k2} out whole")) && out.contains("== position close (a leg out of several legs)"), "{out}");
    let (kind, said) = said_of(&h.obj(&d, "either-statement", 31_110));
    assert_eq!((kind, at(&said, 16)), (2, k2));
    assert!(at(&said, 8) > 0, "B takes out the most above its floor on what stays");
    let (d, out) = h.build(&a, &["position", "close", "--lib-unchecked", "--registry-unchecked", "--position", &pos, "--side", "a", "--market", &m1, "--prices", &prices_of(&p, "10", "20"), "--t0", "31100", "--reserve", &r, "--script", &st_script]);
    assert!(out.contains("side A takes nothing out") && out.contains(&format!("side A takes leg {k1} out whole")), "{out}");
    let (_, said) = said_of(&h.obj(&d, "either-statement", 31_110));
    assert_eq!((at(&said, 16), at(&said, 8)), (k1, 0));
    let err = h.refused(&a, &["position", "close", "--lib-unchecked", "--registry-unchecked", "--position", &pos, "--side", "a", "--leg", &k1.to_string(), "--take", "1", "--prices", &prices_of(&p, "10", "20"), "--t0", "31100", "--reserve", &r, "--script", &st_script]);
    assert!(err.contains("a side behind takes nothing out of the position"), "{err}");
}

/// Behind a reserve, two legs of one market (A long 10 at 10 and short 5 at 20 of market 1, opposite directions, which a
/// merge may make): the script takes a leg out and refuses a ticket's close there, and the apply holds one leg a row, so
/// no leg out applies. B's ticket says its stop closes the whole (the side's own close, by its key); a stranger's
/// execution of it is refused by the tool, which says to net the two legs first (docs/DESIGN-LEG-OUT.md, 13, question 4).
#[test]
fn two_legs_of_one_market_behind_a_reserve_take_no_leg_out() {
    let mut h = H::new("legout-249-one");
    let (funder, a, b, c) = (h.key("funder"), h.key("a"), h.key("b"), h.key("c"));
    let m1 = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12, &[]);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (pos, _, _) = two_legs(&mut h, &lib, &m1, &m1, &a, &b, &funder, "40");
    let p = either_of(&pos);
    assert!(p.legs_out_built() && !p.legs_markable(), "the script's leg out, and no apply of it");
    let (d, out) = h.build(&b, &["position", "exit", "--position", &pos, "--side", "b", "--leg", &leg_at(&p, 10 * UNIT).to_string(), "--stop", "10.4", "--daa", "31000", "--anchor", &lib.anchors[11], "--registry", &lib.registry, "--script", &s(&h, "KpfOfferPlaceBilateral")]);
    assert!(out.contains("closes the whole (every leg): your side's close") && !out.contains("market's leg out whole"), "{out}");
    let t = h.obj(&d, "offered-side", 31_010);
    let err = h.refused(&c, &["position", "exit", "--execute", "--lib-unchecked", "--registry-unchecked", "--ticket", &t, "--position", &pos, "--prices", "10.5,10.5", "--t0", "31100", "--script", &s(&h, "KpfBiStateLegsBehind")]);
    assert!(err.contains("REFUSED") && err.contains("net two legs of one market and opposite directions first"), "{err}");
}

// ------------------------------------------------------------------------------------------- the Indexer

/// A pair of orders, A long `units` at 10 and B short, 20 KAS each, of `market`, matched into a position of 183 bytes
/// landed at 30,600; with the transactions, in order.
#[allow(clippy::too_many_arguments)]
fn one_183(h: &mut H, lib: &Lib, market: &str, a: &str, b: &str, funder: &str, units: &str, k: usize) -> (String, Vec<Transaction>) {
    let mut txs = vec![];
    let place = h.obj(&lib.dir, "script-KpfOrderPlace", 30_050);
    let (d, _) = h.build(a, &["order", "place", "--lib-unchecked", "--direction", "long", "--market", market, "--units", units, "--price", "10", "--margin", "20", "--dispute-period", "600", "--anchor", &lib.anchors[2 * k], "--registry", &lib.registry, "--script", &place]);
    txs.push(tx_in(&d));
    let long = h.obj(&d, "bilateral-order", 30_100);
    let place = h.obj(&d, "script-KpfOrderPlace", 30_100);
    let (d, _) = h.build(b, &["order", "place", "--lib-unchecked", "--direction", "short", "--market", market, "--units", units, "--price", "10", "--margin", "20", "--dispute-period", "600", "--anchor", &lib.anchors[2 * k + 1], "--registry", &lib.registry, "--script", &place]);
    txs.push(tx_in(&d));
    let short = h.obj(&d, "bilateral-order", 30_200);
    let m = h.obj(&lib.dir, "script-KpfOrderMatch", 30_050);
    let (d, _) = h.build(funder, &["order", "match", "--long", &long, "--short", &short, "--script", &m, "--daa", "30500"]);
    txs.push(tx_in(&d));
    (h.obj(&d, "bilateral-position", LANDED), txs)
}

/// `registry sync` of the folder `d2` against a node of the transactions `all` standing (in order) and the chain blocks
/// `c1` (the leg out) and `c2` (its apply): three readings.
fn synced(lib: &Lib, d2: &str, all: &mut Vec<(Transaction, u64)>, out_tx: &Transaction, apply_tx: &Transaction, base: u64, read_out: &dyn Fn()) {
    let sync: Vec<String> = ["registry", "sync", "--dir", d2, "--lib", &lib.genesis, "--registry", &lib.registry, "--node", "ws://fake:1"].iter().map(|s| s.to_string()).collect();
    let st0 = Rc::new(RefCell::new(Shared { daa: base, end: base + 10, sink: "c0".into(), outputs: standing(all), chain: BTreeMap::new(), blocks: BTreeMap::new() }));
    run_args(sync.clone(), st0).unwrap();
    all.push((out_tx.clone(), 31_110));
    let mut blocks = BTreeMap::new();
    block(&mut blocks, "c1", 31_110, std::slice::from_ref(out_tx));
    let st1 = Rc::new(RefCell::new(Shared { daa: 31_200, end: 31_210, sink: "c1".into(), outputs: standing(all), chain: [("c0".to_string(), answer(&[("c1", std::slice::from_ref(out_tx))], &[]))].into_iter().collect(), blocks: blocks.clone() }));
    run_args(sync.clone(), st1).unwrap();
    read_out();
    all.push((apply_tx.clone(), 31_750));
    block(&mut blocks, "c2", 31_750, std::slice::from_ref(apply_tx));
    let st2 = Rc::new(RefCell::new(Shared { daa: 31_800, end: 31_810, sink: "c2".into(), outputs: standing(all), chain: [("c1".to_string(), answer(&[("c2", std::slice::from_ref(apply_tx))], &[]))].into_iter().collect(), blocks }));
    run_args(sync, st2).unwrap();
}

/// The Indexer (`registry sync`) reads a leg out and its apply from the chain. On the 183 form: A long 10 of market 1 and
/// long 5 of market 2 merged, A's leg out of market 2 (`position close --market`), applied: it writes the statement (the
/// leg named at 16..24) and the position of market 1's one leg after it. Behind a reserve: B's leg out of market 1 of the
/// two legs against A behind R, applied with R: the position of market 2's one leg and R after it.
#[test]
fn the_indexer_reads_a_leg_out_of_both_forms() {
    let mut h = H::new("legout-idx");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let m1 = h.market("market.json", "feed.txt", FEED);
    let m2 = h.market("market2.json", "feed2.txt", FEED2);
    // (The copies of the exit's scripts are not on this test's node: the library is written without them.)
    let lib = h.lib(&funder, 12, &["--no-copies"]);
    let genesis_txs: Vec<(Transaction, u64)> = [&lib.genesis, &lib.registry].iter().map(|f| (kpf_protocol::tx::tx_from_rpc_json(&read(f)["transaction"]).unwrap(), 30_050)).collect();
    // The 183 form.
    let (p1, t1) = one_183(&mut h, &lib, &m1, &a, &b, &funder, "10", 0);
    let (p2, t2) = one_183(&mut h, &lib, &m2, &a, &b, &funder, "5", 1);
    let (d, _) = h.build(&a, &["position", "merge", "--position", &p1, "--with", &p2, "--script", &h.obj(&lib.dir, "script-KpfBiMerge", 30_050)]);
    let merge_tx = tx_in(&d);
    let one = h.obj(&d, "bilateral-position", 30_700);
    let x = position_of(&one);
    let k2 = leg_in(&x, &p2);
    let (d, _) = h.build(&a, &["position", "close", "--position", &one, "--side", "a", "--market", &m2, "--prices", "10.2,10.2", "--t0", "31100", "--force", "--script", &h.obj(&lib.dir, "script-KpfBiState", 30_050)]);
    let out_tx = tx_in(&d);
    let st = h.obj(&d, "bilateral-statement", 31_110);
    let (d, _) = h.build(&funder, &["statement", "apply", "--statement", &st, "--script", &h.obj(&lib.dir, "script-KpfStmtApply", 30_050)]);
    let apply_tx = tx_in(&d);
    let d2 = h.p("registry");
    std::fs::create_dir_all(&d2).unwrap();
    into(&d2, &one, 30_700);
    let mut all = genesis_txs.clone();
    all.extend(t1.iter().chain(&t2).map(|t| (t.clone(), LANDED)));
    all.push((merge_tx, 30_700));
    synced(&lib, &d2, &mut all, &out_tx, &apply_tx, 30_800, &|| {
        let stmts = h.objs_if(&d2, "bilateral-statement");
        assert_eq!(stmts.len(), 1, "the leg out's statement is written: {stmts:?}");
        let (kind, said) = said_of(&stmts[0]);
        assert_eq!((kind, at(&said, 16)), (2, k2), "the leg named, read from the chain");
    });
    let ps: Vec<Bilateral> = h.objs_if(&d2, "bilateral-position").iter().map(|f| position_of(f)).collect();
    let after = ps.iter().find(|y| y.legs.len() == 1).unwrap_or_else(|| panic!("the position of one leg is written: {:?}", ps.iter().map(|y| y.legs.len()).collect::<Vec<_>>()));
    assert_eq!((after.legs[0].market, after.legs[0].entry, after.legs_n()), (position_of(&p1).legs[0].market, 1_020_000_000, 1));
    // Behind a reserve.
    let lib2 = h.lib(&funder, 12, &["--no-copies"]);
    let genesis2: Vec<(Transaction, u64)> = [&lib2.genesis, &lib2.registry].iter().map(|f| (kpf_protocol::tx::tx_from_rpc_json(&read(f)["transaction"]).unwrap(), 30_050)).collect();
    let (pos, r, txs) = two_legs(&mut h, &lib2, &m1, &m2, &a, &b, &funder, "10");
    let p = either_of(&pos);
    let k1 = leg_at(&p, 10 * UNIT);
    let st_script = h.obj(&lib2.dir, "script-KpfBiStateLegsBehind", 30_050);
    let (d, _) = h.build(&b, &["position", "close", "--lib-unchecked", "--registry-unchecked", "--position", &pos, "--side", "b", "--leg", &k1.to_string(), "--take", "0", "--prices", &prices_of(&p, "10.2", "20"), "--t0", "31100", "--reserve", &r, "--script", &st_script]);
    let out_tx = tx_in(&d);
    let st = h.obj(&d, "either-statement", 31_110);
    let (d, _) = h.build(&funder, &["statement", "apply", "--statement", &st, "--reserve", &r, "--script", &h.obj(&lib2.dir, "script-KpfBiApplyWithdrawLegsBehind", 30_050)]);
    let apply_tx = tx_in(&d);
    let d3 = h.p("registry2");
    std::fs::create_dir_all(&d3).unwrap();
    into(&d3, &pos, 30_400);
    into(&d3, &r, 30_300);
    let mut all = genesis2;
    all.extend(txs.iter().enumerate().map(|(i, t)| (t.clone(), if i + 1 == txs.len() { 30_400 } else { 30_300 })));
    synced(&lib2, &d3, &mut all, &out_tx, &apply_tx, 30_500, &|| {
        let stmts = h.objs_if(&d3, "either-statement");
        assert_eq!(stmts.len(), 1, "the leg out's statement is written: {stmts:?}");
        assert_eq!(at(&said_of(&stmts[0]).1, 16), k1);
    });
    let ps: Vec<Either> = h.objs_if(&d3, "either-position").iter().map(|f| either_of(f)).collect();
    assert!(ps.iter().any(|y| y.x.legs.len() == 1 && y.x.legs[0].entry == 20 * UNIT && y.x.count % 1000 == 1), "the position of market 2's one leg is written: {:?}", ps.iter().map(|y| y.x.legs.len()).collect::<Vec<_>>());
    let rs: Vec<Reserve> = h.objs_if(&d3, "either-reserve").iter().map(|f| reserve_of(f)).collect();
    let r0 = reserve_of(&r);
    assert!(rs.iter().any(|y| r0.rows.iter().map(|x| x.gross).sum::<i64>() - y.rows.iter().map(|x| x.gross).sum::<i64>() == 10 * UNIT), "R after the leg out is written");
}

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
    fn refused(&mut self, funder: &str, args: &[&str]) -> String {
        let fund = self.funding_at(100_000, 0);
        let mut a: Vec<&str> = args.to_vec();
        a.extend(["--funder", funder, "--funding", &fund]);
        let (ok, out, err) = self.run(&a);
        assert!(!ok, "kpf {a:?} should have failed:\n{out}");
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
        let txid = format!("{:064x}", 0xe0e_0000u64 + self.n as u64);
        let path = self.p(&format!("funding-{}.json", self.n));
        std::fs::write(&path, serde_json::to_string(&json!([{ "txid": txid, "index": 0, "amount": kas * KAS, "daa": daa }])).unwrap()).unwrap();
        path
    }
    fn build(&mut self, funder: &str, args: &[&str]) -> (String, String) {
        self.build_at(funder, args, 0)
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
const FEED2: &str = "kpf feed definition v1\nquantity: another example underlying\nunit: KAS per whole unit\nsources: median of three named public sources\ntime: the price at the DAA score t0, mapped to the accepting block's timestamp\nsessions: always open\n";
