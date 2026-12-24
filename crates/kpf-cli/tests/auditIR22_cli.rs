//! Review IR22 (docs/audit/REVIEW-IR22-cross-feature.md), its corrections at the command line. The folders are built from
//! files (dry runs) as `merge_default_cli.rs` builds them; the loop runs a round over a folder with `--funding FILE`, or
//! against a node of a script (`node::set_test_wire`: no socket is opened, no node is used) that holds what a node holds:
//! a transaction sent waits, and one that spends what a waiting transaction spends, or what neither stands nor a waiting
//! transaction writes, is refused.
//!
//! - IR22-1: the 183 loop steps a position of two markets at a price a market of one grid time; the other side's loop
//!   judges the step at its own readings and finds nothing wrong.
//! - IR22-2: every job of a round funds from a coin of its own or chained on the change of the send before, and no two
//!   sends collide: an apply, two steps, a ticket executed and a merge in one round; `--withdraw-first` states both
//!   withdrawals at one grid time.
//! - IR22-3: the loop executes its participant's own ticket by its own key of no side, drawn once into the folder.
//! - IR22-5: a step of a position holding opposite legs of one market states each row moved against the stater by its own
//!   leg's direction.
//! - IR22-7: an execution of the participant's own ticket that the committee's band proves neither way is not disputed by
//!   the participant's loop, and is by the counterparty's.
//! - IR22-1's remainder (docs/DESIGN-LAYOUT-W3.md, "As built, a ticket a market"): the loop merges across markets and
//!   keeps one ticket a market on the merged position, each firing at its own market's price; a part through one market's
//!   ticket leaves the other's standing; the tool's tickets a market by hand; the merge leaves a position whose ticket
//!   the loop would not place again.

#![allow(dead_code)]

use std::cell::RefCell;
use std::collections::{BTreeMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::process::Command;
use std::rc::Rc;
use std::time::Duration;

use kaspa_consensus_core::tx::{Transaction, TransactionOutpoint};
use kpf_cli::files::ObjFile;
use kpf_cli::node::{load_reset, set_test_wire, Wire};
use kpf_protocol::bilateral::{Bilateral, BilateralObj};
use kpf_protocol::error::{from_hex, to_hex};
use kpf_protocol::network::{p2pk_address, p2sh_address, Network};
use serde_json::{json, Value};

const KAS: u64 = 100_000_000;

/// The positions' landing.
const LANDED: u64 = 30_600;

fn position_of(f: &str) -> Bilateral {
    match BilateralObj::decode(&from_hex(read(f)["bilateral"].as_str().expect("a bilateral object")).unwrap()).unwrap() {
        BilateralObj::Position(x) => x,
        o => panic!("{f}: not a position: {o:?}"),
    }
}
fn statement_of(f: &str) -> kpf_protocol::bilateral::Statement {
    match BilateralObj::decode(&from_hex(read(f)["bilateral"].as_str().expect("a bilateral object")).unwrap()).unwrap() {
        BilateralObj::Statement { st, .. } => st,
        o => panic!("{f}: not a statement: {o:?}"),
    }
}
fn into(dir: &str, f: &str, daa: u64) -> String {
    let mut v = read(f);
    v["daa"] = json!(daa);
    let p = format!("{dir}/{}", PathBuf::from(f).file_name().unwrap().to_string_lossy());
    std::fs::write(&p, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    p
}
/// A line of the feed's log: a reading of the grid time `tick`, read now.
fn feed_line(tick: u64, p: f64) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |x| x.as_millis() as u64);
    format!("{}\n", json!({"tick": tick, "t": now, "p": p}))
}

/// What a story needs: a funder of the dry runs, two markets, a library.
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
        let market = h.market("1", FEED);
        let market2 = h.market("2", FEED2);
        let lib = h.lib(&funder, 12);
        Story { h, funder, market, market2, lib, anchor: 0, coin_daa: 30_000 }
    }

    /// The position of `long` against `short` in `market`: `units` at 10, `margin` KAS a side, landed at `LANDED`.
    fn position_in(&mut self, market: &str, long: &str, short: &str, units: &str, margin: &str) -> String {
        let place = self.h.obj(&self.lib.dir, "script-KpfOrderPlace", 30_050);
        let mat = self.h.obj(&self.lib.dir, "script-KpfOrderMatch", 30_050);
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

    fn position(&mut self, long: &str, short: &str, units: &str, margin: &str) -> String {
        let m = self.market.clone();
        self.position_in(&m, long, short, units, margin)
    }

    /// `a` and `b` merged by hand (`position merge`, by nobody's signature), landed at `daa`.
    fn merged(&mut self, by: &str, a: &str, b: &str, daa: u64) -> String {
        let merge = self.h.obj(&self.lib.dir, "script-KpfBiMerge", 30_050);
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

    /// One round of the participant `who`'s own loop over `w` at `daa`, its key the funder, `feeds` one a market, `more`
    /// flags after; offline (`--funding`).
    fn round(&mut self, w: &str, who: &str, daa: &str, feeds: &[String], more: &[&str]) -> String {
        let lib_dir = self.lib.dir.clone();
        self.round_with(w, who, daa, feeds, more, &lib_dir)
    }

    /// `round` with the copies of `scripts` in place of the library's folder.
    fn round_with(&mut self, w: &str, who: &str, daa: &str, feeds: &[String], more: &[&str], scripts: &str) -> String {
        let coins = self.h.funding_at(1_000, self.coin_daa);
        let lib_dir = scripts.to_string();
        let mut v: Vec<&str> = vec!["executor", "run", "--dir", w, "--keys", who, "--key", who, "--funder", who, "--scripts", &lib_dir, "--daa", daa, "--rounds", "1", "--funding", &coins, "--out-dir", w];
        for f in feeds {
            v.extend(["--feed-log", f.as_str()]);
        }
        v.extend_from_slice(more);
        self.h.ok(&v)
    }
}

/// A folder of the library's copies that stands for a library written before the leg out (docs/DESIGN-LEG-OUT.md, 13,
/// question 10): each copy of `KpfBiStateCut` of other bytes than this tool's (a library written before holds its own
/// `KpfBiState`, which this tool does not take: review IR17-2), every other copy as it is.
fn lib_before(s: &Story) -> String {
    let d = s.h.p("lib-before");
    std::fs::create_dir_all(&d).unwrap();
    for f in std::fs::read_dir(&s.lib.dir).unwrap().map(|e| e.unwrap().path()) {
        let mut v: Value = match std::fs::read_to_string(&f).ok().and_then(|t| serde_json::from_str(&t).ok()) {
            Some(v) => v,
            None => continue,
        };
        if f.to_string_lossy().ends_with("script-KpfBiStateCut.json") {
            let r = format!("{}51", v["redeem"].as_str().unwrap());
            v["redeem"] = json!(r);
        }
        std::fs::write(format!("{d}/{}", f.file_name().unwrap().to_string_lossy()), serde_json::to_string_pretty(&v).unwrap()).unwrap();
    }
    d
}

/// The 32 bytes of a market's id, in hex: the market of the first leg of the position of `f`.
fn market_hex(f: &str) -> String {
    to_hex(&position_of(f).legs[0].market)
}

// ================================================================================================== IR22-1, IR22-5

/// IR22-1: A long 10 of market 1 at 10 and long 5 of market 2 at 10 against B, 10 KAS a side each, merged by A (marked:
/// by nobody's signature, as anyone may). Market 1 at 8.5 and market 2 at 10 at the grid time 31,300: A stands below its
/// line on the merged position (its due about 5.2 KAS, its line about 6.1). B's loop with the job `liquidate` steps it
/// at a price a market of that time, each moved 12 basis points against B (8.5102 and 10.012 KAS), by `position
/// liquidate --prices`. As built it refused the position ("by hand") every round and A's loss past its margin was B's.
/// A's loop, reading the same two markets, finds nothing wrong in B's step.
#[test]
fn ir22_1_the_loop_steps_a_position_of_two_markets_at_a_price_a_market() {
    let mut s = Story::new("ir22-1");
    let (a, b) = (s.h.key("a"), s.h.key("b"));
    let (m1, m2) = (s.market.clone(), s.market2.clone());
    let p1 = s.position_in(&m1, &a, &b, "10", "10");
    let p2 = s.position_in(&m2, &a, &b, "5", "10");
    let one = s.merged(&a, &p1, &p2, 31_000);
    assert_eq!(position_of(&one).legs.len(), 2);
    let feeds = [format!("{m1}={}", s.feed("f1.log", 31_300, 8.5)), format!("{m2}={}", s.feed("f2.log", 31_300, 10.0))];
    let wb = s.folder("wb", &[(&one, 31_000)]);
    let out = s.round(&wb, &b, "31320", &feeds, &["--jobs", "keep,watch,liquidate"]);
    assert!(!out.contains("by hand"), "{out}");
    assert!(out.contains("liquidate: side A of") && out.contains("at 8.5102 KAS, 10.012 KAS (grid time 31300"), "a price a market, each moved against B: {out}");
    assert!(out.contains("a price a leg (--prices, held to nothing: --force): 8.5102 KAS, 10.012 KAS") && out.contains("== position liquidate"), "{out}");
    let st = s.h.obj(&format!("{wb}/dry-run"), "bilateral-statement", 31_330);
    assert_eq!(statement_of(&st).t0, 31_300);
    // A's loop, at the same readings of both markets: the step is the rule's.
    let wa = s.folder("wa", &[(&st, 31_330)]);
    let out = s.round(&wa, &a, "31340", &feeds, &["--jobs", "keep,watch"]);
    assert!(!out.contains("WRONG"), "{out}");
}

/// IR22-5: A long 10 at 10 against B and B long 5 at 10 against A (A short 5), merged, not netted: two legs of one market
/// in opposite directions. At 6.5 A stands below its line (due 2.5 KAS, line 4.39). B's loop steps it with each row moved
/// against B by its own leg's direction: the row of A's long leg up to 6.5078, the row of A's short leg down to 6.4922.
/// As built both rows said 6.5078, 12 basis points in B's favour on the short leg, beyond the 10 a price answer allows.
#[test]
fn ir22_5_a_step_shades_each_row_by_its_own_leg() {
    let mut s = Story::new("ir22-5");
    let (a, b) = (s.h.key("a"), s.h.key("b"));
    let long10 = s.position(&a, &b, "10", "10");
    let short5 = s.position(&b, &a, "5", "10");
    let one = s.merged(&a, &long10, &short5, 31_000);
    let x = position_of(&one);
    assert!(x.legs.len() == 2 && x.legs[0].dir != x.legs[1].dir, "two legs of one market, opposite");
    let feeds = [format!("{}={}", s.market, s.feed("f.log", 31_300, 6.5))];
    let wb = s.folder("wb", &[(&one, 31_000)]);
    let out = s.round(&wb, &b, "31320", &feeds, &["--jobs", "keep,watch,liquidate"]);
    // (In the order of the merged position's legs, whichever comes first.)
    let line = "a price a leg (--prices, held to nothing: --force): ";
    assert!(out.contains(&format!("{line}6.5078 KAS, 6.4922 KAS")) || out.contains(&format!("{line}6.4922 KAS, 6.5078 KAS")), "each row against B by its own leg, two prices: {out}");
    assert!(!out.contains("6.5078 KAS, 6.5078 KAS"), "{out}");
    assert!(out.contains("== position liquidate"), "{out}");
}

// ========================================================================================================= IR22-3, IR22-7

/// A's position (long 10 at 10 against B, 20 KAS a side) and A's ticket on it (`ticket` the flags of its levels), in the
/// folder `w`: the position's file, the ticket's file.
fn with_ticket(s: &mut Story, a: &str, b: &str, ticket: &[&str], w: &str) -> (String, String) {
    let p = s.position(a, b, "10", "20");
    let place = s.h.obj(&s.lib.dir, "script-KpfOfferPlaceBilateral", 30_050);
    let mut v = vec!["position", "exit", "--position", p.as_str(), "--side", "a"];
    v.extend_from_slice(ticket);
    let (anchor, registry) = (s.lib.anchors[11].clone(), s.lib.registry.clone());
    v.extend(["--daa", "31000", "--anchor", &anchor, "--registry", &registry, "--script", &place]);
    let (d, _) = s.h.build(a, &v);
    let t = s.h.obj(&d, "offered-side", 31_010);
    std::fs::create_dir_all(w).unwrap();
    (into(w, &p, LANDED), into(w, &t, 31_010))
}

/// IR22-3: A's own loop, its funder A's own key, executes A's ticket (keeping 5 of 10 units above 10.5) where the reading
/// passes its line: by the loop's own key of no side, drawn once into the folder, so that the part writes no time and A's
/// stop stands on what stays. As built A's own key stated it, writing A's time t0 + 2,601.
#[test]
fn ir22_3_the_loop_executes_its_own_ticket_by_a_key_of_no_side() {
    let mut s = Story::new("ir22-3");
    let (a, b) = (s.h.key("a"), s.h.key("b"));
    let w = s.h.p("wa");
    with_ticket(&mut s, &a, &b, &["--take", "10.5", "--take-keep", "5"], &w);
    let feeds = [format!("{}={}", s.market, s.feed("f.log", 31_100, 10.6))];
    let out = s.round(&w, &a, "31120", &feeds, &["--jobs", "keep,watch,exits", "--bond-max", "100"]);
    let key = read(&format!("{w}/executor.key.json"));
    let addr = key["address"].as_str().expect("the loop's own key's address").to_string();
    assert!(out.contains("a key of the loop's own, of no side, was drawn into"), "{out}");
    assert!(out.contains("closed through it at 10.6 KAS, one transaction, by the loop's own key"), "{out}");
    assert!(out.contains(&format!("stated by {addr} (a key of neither side: it writes no time; the ticket stands)")), "{out}");
    let st = s.h.obj(&format!("{w}/dry-run"), "bilateral-statement", 31_110);
    assert_eq!(to_hex(&statement_of(&st).stater_key), key["publicKey"].as_str().unwrap(), "the statement's stater: the loop's own key");
    // The same loop again: the key is kept, not drawn again.
    let out = s.round(&w, &a, "31120", &feeds, &["--jobs", "keep"]);
    assert!(!out.contains("was drawn into"), "{out}");
}

/// IR22-7: A's stop at 9.6 (keeping nothing) on A's position against B, executed by a stranger C at its line, 9.576, at
/// the grid time 31,100; the committee's price note of that time held in both folders, its band 9.57 to 9.588 (members
/// 19 basis points apart) and spread 10: a stater of no side is RIGHT within 9.5784 to 9.5796 and WRONG outside 9.5604 to
/// 9.5976, so 9.576 is proved neither way. A's loop, whose ticket it is, does not dispute it (its level its consent); B's
/// loop, the counterparty's, does. As built A's loop disputed it too, and the lapse undid A's own stop for 1,800 DAA.
#[test]
fn ir22_7_an_unproven_execution_of_ones_own_ticket_is_not_disputed() {
    let mut s = Story::new("ir22-7");
    let (a, b, c) = (s.h.key("a"), s.h.key("b"), s.h.key("c"));
    let wa = s.h.p("wa");
    let (p, t) = with_ticket(&mut s, &a, &b, &["--stop", "9.6"], &wa);
    let state = s.h.obj(&s.lib.dir, "script-KpfBiState", 30_050);
    let (d, out) = s.h.build(&c, &["position", "exit", "--execute", "--lib-unchecked", "--registry-unchecked", "--ticket", &t, "--position", &p, "--price", "9.576", "--t0", "31100", "--script", &state]);
    assert!(out.contains("a key of neither side: it writes no time"), "{out}");
    let st = s.h.obj(&d, "bilateral-statement", 31_110);
    let note = json!({"kind": "price note", "market": market_hex(&p), "t0": 31_100, "least": 957_000_000i64, "most": 958_800_000i64, "price": 957_900_000i64, "spreadBps": 10});
    let feeds = [format!("{}={}", s.market, s.feed("f.log", 31_100, 9.58))];
    std::fs::remove_file(&p).unwrap();
    into(&wa, &st, 31_110);
    std::fs::write(format!("{wa}/zz-price-note.json"), note.to_string()).unwrap();
    let out = s.round(&wa, &a, "31120", &feeds, &["--jobs", "keep,watch", "--bond-max", "100"]);
    assert!(!out.contains("WRONG"), "A's loop leaves the execution of its own stop that nothing proves wrong: {out}");
    let wb = s.folder("wb", &[(&st, 31_110)]);
    std::fs::write(format!("{wb}/zz-price-note.json"), note.to_string()).unwrap();
    let out = s.round(&wb, &b, "31120", &feeds, &["--jobs", "keep,watch", "--bond-max", "100"]);
    assert!(out.contains("WRONG"), "B's loop disputes what the band does not prove right: {out}");
}

// ====================================================================== IR22-1's remainder: one ticket a market, merged

/// A ticket of `who`'s side A of the position `p` (`flags` its levels and leg), with `--dir w`: placed, its file put in the
/// folder `w` (the folder keeps the market's levels in `exits.json`). The ticket's file in `w`, and what the tool said.
fn ticket_in(s: &mut Story, who: &str, p: &str, flags: &[&str], w: &str) -> (String, String) {
    let place = s.h.obj(&s.lib.dir, "script-KpfOfferPlaceBilateral", 30_050);
    let mut v = vec!["position", "exit", "--position", p, "--side", "a", "--dir", w];
    v.extend_from_slice(flags);
    let (anchor, registry) = (s.lib.anchors[11].clone(), s.lib.registry.clone());
    v.extend(["--daa", "31000", "--anchor", &anchor, "--registry", &registry, "--script", &place]);
    let (d, out) = s.h.build(who, &v);
    let t = s.h.obj(&d, "offered-side", 31_010);
    (into(w, &t, 31_010), out)
}

/// A ticket's file: its note, and the leg and keeps the file keeps beside it.
fn ticket_of(f: &str) -> (kpf_protocol::bilateral::BilateralOffer, i64, i64, i64) {
    let v = read(f);
    let o = match BilateralObj::decode(&from_hex(v["bilateral"].as_str().expect("a bilateral object")).unwrap()).unwrap() {
        BilateralObj::Offer(o) => o,
        o => panic!("{f}: not a ticket: {o:?}"),
    };
    let t = &v["ticket"];
    (o, t["k"].as_i64().unwrap_or(1), t["keep_lo"].as_i64().unwrap_or(0), t["keep_hi"].as_i64().unwrap_or(0))
}

/// A file's name (a folder's files are named by the tool with the folder's own separator).
fn name(f: &str) -> String {
    PathBuf::from(f).file_name().unwrap().to_string_lossy().into_owned()
}

/// The place of the leg of `x` in the market of the position `of` (its first leg's).
fn leg_in(x: &Bilateral, of: &str) -> i64 {
    let m = position_of(of).legs[0].market;
    x.legs.iter().position(|l| l.market == m).expect("a leg of that market") as i64 + 1
}

/// The anchor and registry a loop that places a ticket is given.
fn placing(s: &Story) -> Vec<String> {
    vec!["--anchor".into(), s.lib.anchors[11].clone(), "--registry".into(), s.lib.registry.clone()]
}

/// IR22-1's remainder (docs/DESIGN-LAYOUT-W3.md, "As built, a ticket a market"). A long 10 of market 1 and long 5 of market
/// 2 at 10 against B, 20 KAS a side each; A's stops kept a market in its folder, each a part that keeps units of its own
/// market's leg (9.6 keeping 4 of market 1's 10, 9 keeping 2 of market 2's 5: a stop that keeps nothing would close the
/// whole merged position, and the loop makes no such merge, `ir22_1_a_stop_that_keeps_nothing_holds_a_merge_across_markets`),
/// each with its ticket on its position. A's own loop, its jobs the default, merges the two across markets (it merged one
/// market alone). A keeps the birth and time of the input whose time is later, so that input's ticket stands on its
/// market's leg of the merged position and the other's ends (build BIRTH, rule 3): over the merged position the job exits
/// spends the dead one and places one on its market's leg, at that market's stop, in one transaction (as built it saw
/// the side covered by the one that stood and placed none: one market's leg had no stop). Market 1 at 9.8 and market 2 at
/// 8.9: market 2's stop parts its own leg, and market 1's, whose leg is past nothing, stands; market 1 at 9.5 and market
/// 2 at 10: market 1's parts its leg.
#[test]
fn ir22_1_a_merge_across_markets_keeps_a_stop_a_market() {
    let mut s = Story::new("ir22-1-mkt");
    s.coin_daa = 31_050;
    let (a, b) = (s.h.key("a"), s.h.key("b"));
    let (m1, m2) = (s.market.clone(), s.market2.clone());
    let p1 = s.position_in(&m1, &a, &b, "10", "20");
    let p2 = s.position_in(&m2, &a, &b, "5", "20");
    let w = s.h.p("wa");
    std::fs::create_dir_all(&w).unwrap();
    let (t1, _) = ticket_in(&mut s, &a, &p1, &["--stop", "9.6", "--stop-keep", "4"], &w);
    let (t2, _) = ticket_in(&mut s, &a, &p2, &["--stop", "9", "--stop-keep", "2"], &w);
    let levels = read(&format!("{w}/exits.json"));
    assert_eq!(levels["levels"].as_array().map(Vec::len), Some(2), "a stop a market kept: {levels}");
    into(&w, &p1, LANDED);
    into(&w, &p2, LANDED);
    // The loop with its default jobs merges across markets; the tickets stand until the merge lands.
    let feeds = [format!("{m1}={}", s.feed("f1.log", 31_100, 10.0)), format!("{m2}={}", s.feed("f2.log", 31_100, 10.0))];
    let out = s.round(&w, &a, "31120", &feeds, &[]);
    assert!(out.contains("(one counterparty, signed by nobody)") && out.contains("== position merge"), "merged across markets: {out}");
    assert!(!out.contains("are left as they are"), "{out}");
    let one = s.h.obj(&format!("{w}/dry-run"), "bilateral-position", 31_200);
    let x = position_of(&one);
    assert_eq!(x.legs.len(), 2);
    let (k1, k2) = (leg_in(&x, &p1), leg_in(&x, &p2));
    // Which ticket the merge kept: the one whose `h` fits a leg of the merged position (its input's birth and time).
    let fits = |t: &str| {
        let (o, _, lo, hi) = ticket_of(t);
        (1..=2).find(|k| o.h == kpf_protocol::exit::ticket_h_183(&x, 1, *k, lo, hi).unwrap())
    };
    let (f1, f2) = (fits(&t1), fits(&t2));
    assert!(f1.is_none() != f2.is_none(), "one input's ticket stands, the other's ends: {f1:?} {f2:?}");
    let (kept, dead, k_dead) = if f1.is_some() { (t1.clone(), t2.clone(), k2) } else { (t2.clone(), t1.clone(), k1) };
    assert_eq!(f1.or(f2), Some(if f1.is_some() { k1 } else { k2 }), "the ticket that stands, on its own market's leg");
    // The job exits over the merged position: the dead ticket spent, one placed on its market's leg; the other stands.
    let w2 = s.folder("w2", &[(&one, 31_200), (&t1, 31_010), (&t2, 31_010)]);
    std::fs::copy(format!("{w}/exits.json"), format!("{w2}/exits.json")).unwrap();
    let place: Vec<String> = [vec!["--jobs".to_string(), "keep,watch,exits".into()], placing(&s)].concat();
    let place: Vec<&str> = place.iter().map(String::as_str).collect();
    let feeds = [format!("{m1}={}", s.feed("g1.log", 31_200, 10.0)), format!("{m2}={}", s.feed("g2.log", 31_200, 10.0))];
    let out = s.round(&w2, &a, "31220", &feeds, &place);
    assert!(out.lines().any(|l| l.contains(&name(&dead)) && l.contains("is dead (of no live position side")) && out.matches("is dead").count() == 1, "{out}");
    assert!(out.contains(&format!("has no live ticket on leg {k_dead} (market ")) && out.contains("one ticket a market): one at the market's long levels kept in exits.json") && out.matches("has no live ticket").count() == 1, "{out}");
    assert_eq!(out.matches("== position exit: tickets replaced in one transaction").count(), 1, "one in, one out, one transaction: {out}");
    let placed = s.h.objs(&format!("{w2}/dry-run"), "offered-side", 31_210);
    assert_eq!(placed.len(), 1);
    let mut by_leg = BTreeMap::new();
    for f in [placed[0].clone(), kept.clone()] {
        let (o, k, lo, hi) = ticket_of(&f);
        let k = fits(&f).unwrap_or(k);
        assert!(lo > 0 && lo < x.legs[k as usize - 1].size && hi == 0, "a stop that keeps units of its leg");
        assert_eq!(o.h, kpf_protocol::exit::ticket_h_183(&x, 1, k, lo, hi).unwrap(), "the ticket binds leg {k} of the merged position");
        by_leg.insert(k, (o.base, f.clone()));
    }
    assert_eq!(by_leg.get(&k1).map(|t| t.0), Some(960_000_000), "market 1's leg at market 1's stop");
    assert_eq!(by_leg.get(&k2).map(|t| t.0), Some(900_000_000), "market 2's leg at market 2's stop");
    let (n1, n2) = (by_leg[&k1].1.clone(), by_leg[&k2].1.clone());
    // Market 2 past its stop, market 1 not past its own (and past market 2's): market 2's ticket fires on its leg.
    let run = |s: &mut Story, tag: &str, p1x: f64, p2x: f64| -> String {
        let w3 = s.folder(tag, &[(&one, 31_200), (&n1, 31_210), (&n2, 31_210)]);
        std::fs::copy(format!("{w}/exits.json"), format!("{w3}/exits.json")).unwrap();
        let feeds = [format!("{m1}={}", s.feed(&format!("{tag}-1.log"), 31_300, p1x)), format!("{m2}={}", s.feed(&format!("{tag}-2.log"), 31_300, p2x))];
        let out = s.round(&w3, &a, "31320", &feeds, &["--jobs", "keep,watch,exits", "--bond-max", "100"]);
        let st = s.h.obj(&format!("{w3}/dry-run"), "bilateral-statement", 31_330);
        assert_eq!(statement_of(&st).kind, 2, "a part through the ticket: {out}");
        out
    };
    let out = run(&mut s, "w3", 9.8, 8.9);
    assert!(out.contains("is crossed at 8.9 KAS (grid time 31300)") && out.contains(&name(&n2)), "{out}");
    assert!(out.contains(&format!("a part of side A through its ticket at 8.9 KAS (leg {k2})")), "market 2's stop, at market 2's price: {out}");
    assert!(!out.contains(&format!("KAS (leg {k1}), stated by")) && !out.contains("is crossed at 9.8 KAS"), "market 1's stands: {out}");
    // Market 1 past its stop, market 2 at 10: market 1's fires on its leg.
    let out = run(&mut s, "w4", 9.5, 10.0);
    assert!(out.contains(&format!("a part of side A through its ticket at 9.5 KAS (leg {k1})")), "market 1's stop, at market 1's price: {out}");
    assert!(!out.contains(&format!("KAS (leg {k2}), stated by")), "{out}");
}

/// A part on one market's leg of a merged position. A long 10 of market 1 and long 5 of market 2, merged by hand; A's
/// tickets placed by hand a market (`--market`): a stop at 9.6 of market 1's leg, and a take-profit at 10.5 keeping 2 of
/// market 2's 5 units. Market 2 at 10.6 and market 1 at 10: A's loop parts market 2's leg through its ticket, down to 2,
/// at market 2's price (a key of no side: no time written), and market 1's ticket stands: the job spends a side's other
/// tickets on a position a close of the round takes, not on one a part takes.
#[test]
fn ir22_1_a_part_on_one_markets_leg_of_a_merged_position() {
    let mut s = Story::new("ir22-1-part");
    let (a, b) = (s.h.key("a"), s.h.key("b"));
    let (m1, m2) = (s.market.clone(), s.market2.clone());
    let p1 = s.position_in(&m1, &a, &b, "10", "20");
    let p2 = s.position_in(&m2, &a, &b, "5", "20");
    let one = s.merged(&a, &p1, &p2, 31_000);
    let x = position_of(&one);
    let (k1, k2) = (leg_in(&x, &p1), leg_in(&x, &p2));
    let w = s.h.p("wa");
    std::fs::create_dir_all(&w).unwrap();
    let pw = into(&w, &one, 31_000);
    let (t1, out) = ticket_in(&mut s, &a, &pw, &["--market", &m1, "--stop", "9.6"], &w);
    // (Build OUT, docs/DESIGN-LEG-OUT.md 2.3: a stop that keeps nothing takes its own market's leg out of a position of
    // several legs, where it closed every leg of every market.)
    assert!(out.contains(&format!("THE LEG: {k1}")) && out.contains("ONE TICKET A MARKET") && out.contains(&format!("takes leg {k1}'s market's leg out whole")), "{out}");
    let (t2, out) = ticket_in(&mut s, &a, &pw, &["--market", &m2, "--take", "10.5", "--take-keep", "2"], &w);
    assert!(out.lines().any(|l| l.contains(&name(&t1)) && l.contains("of side A stands on another market's leg of this position: it stays (one ticket a market)")), "a second ticket, of another market's leg: {out}");
    let (_, k, _, keep_hi) = ticket_of(&t2);
    assert_eq!(k, k2);
    let feeds = [format!("{m1}={}", s.feed("f1.log", 31_100, 10.0)), format!("{m2}={}", s.feed("f2.log", 31_100, 10.6))];
    let out = s.round(&w, &a, "31120", &feeds, &["--jobs", "keep,watch,exits", "--bond-max", "100"]);
    assert!(out.contains(&format!("a part of side A through its ticket at 10.6 KAS (leg {k2})")) && out.contains("a key of neither side: it writes no time; the ticket stands"), "{out}");
    assert!(!out.lines().any(|l| l.contains(&name(&t1)) && l.contains("is dead")), "market 1's stop stands through market 2's part: {out}");
    assert!(!out.contains("has no live ticket"), "{out}");
    let st = s.h.obj(&format!("{w}/dry-run"), "bilateral-statement", 31_130);
    let BilateralObj::Statement { st, said, .. } = BilateralObj::decode(&from_hex(read(&st)["bilateral"].as_str().unwrap()).unwrap()).unwrap() else { panic!("a statement") };
    let at = |i: usize| i64::from_le_bytes(said[i..i + 8].try_into().unwrap());
    assert_eq!((st.kind, at(100), at(108)), (2, k2, x.legs[k2 as usize - 1].size - keep_hi), "a part of market 2's leg down to its keep");
}

/// The tool's tickets a market, and the merge's one guard. On a merged position of two markets: a second ticket of
/// market 1's leg is refused (one ticket a market), a market the position holds no leg of and `--leg` with `--market` are
/// refused, `--replace` of market 2's ticket replaces it alone, and `--cancel --market` cancels that market's alone and
/// takes its levels off. Two positions of two markets, A's ticket on market 2's placed by hand without `--dir` (no
/// levels of market 2 kept): A's loop leaves them unmerged, saying why (a merge would end it and leave that leg without a
/// stop); with market 2's levels kept, it merges them.
#[test]
fn ir22_1_tickets_a_market_by_hand_and_the_merges_guard() {
    let mut s = Story::new("ir22-1-hand");
    s.coin_daa = 31_050;
    let (a, b) = (s.h.key("a"), s.h.key("b"));
    let (m1, m2) = (s.market.clone(), s.market2.clone());
    let p1 = s.position_in(&m1, &a, &b, "10", "20");
    let p2 = s.position_in(&m2, &a, &b, "5", "20");
    let one = s.merged(&a, &p1, &p2, 31_000);
    let w = s.h.p("wa");
    std::fs::create_dir_all(&w).unwrap();
    let pw = into(&w, &one, 31_000);
    let (t1, _) = ticket_in(&mut s, &a, &pw, &["--market", &m1, "--stop", "9.6"], &w);
    let (t2, _) = ticket_in(&mut s, &a, &pw, &["--market", &m2, "--stop", "9"], &w);
    let place = s.h.obj(&s.lib.dir, "script-KpfOfferPlaceBilateral", 30_050);
    let x = position_of(&one);
    let k1 = leg_in(&x, &p1);
    let err = s.h.refused(&a, &["position", "exit", "--position", &pw, "--side", "a", "--market", &m1, "--stop", "9.5", "--dir", &w, "--daa", "31000", "--anchor", &s.lib.anchors[10].clone(), "--registry", &s.lib.registry.clone(), "--script", &place]);
    assert!(err.contains("a ticket of side A stands on this position") && err.contains(&format!("on leg {k1}'s market and direction")) && err.contains("one ticket a position side and market"), "{err}");
    let err = s.h.refused(&a, &["position", "exit", "--position", &pw, "--side", "a", "--market", &"ab".repeat(32), "--stop", "9.5", "--daa", "31000", "--script", &place]);
    assert!(err.contains("the position holds no leg of that market"), "{err}");
    let err = s.h.refused(&a, &["position", "exit", "--position", &pw, "--side", "a", "--market", &m1, "--leg", "1", "--stop", "9.5", "--daa", "31000", "--script", &place]);
    assert!(err.contains("not both"), "{err}");
    // --replace of market 2's ticket: it alone in, the new one out; market 1's stays.
    let (d, out) = s.h.build(&a, &["position", "exit", "--position", &pw, "--side", "a", "--market", &m2, "--stop", "8.8", "--replace", "--dir", &w, "--daa", "31000", "--anchor", &s.lib.anchors[10].clone(), "--registry", &s.lib.registry.clone(), "--script", &place]);
    assert!(out.contains("1 standing ticket(s) in") && out.lines().any(|l| l.contains(&name(&t1)) && l.contains("stands on another market's leg")) && out.lines().any(|l| l.contains(&name(&t2)) && l.contains("spent by the replace")), "{out}");
    assert_eq!(ticket_of(&s.h.obj(&d, "offered-side", 31_010)).0.base, 880_000_000);
    // --cancel --market of market 2: its ticket alone, and its levels off; market 1's kept.
    let (_, out) = s.h.build(&a, &["position", "exit", "--position", &pw, "--side", "a", "--cancel", "--market", &m2, "--dir", &w, "--script", &place]);
    assert_eq!(out.matches("(live on this position): cancelled").count(), 1, "{out}");
    assert!(out.lines().any(|l| l.contains(&name(&t2)) && l.contains("(live on this position)")) && !out.lines().any(|l| l.contains(&name(&t1))), "{out}");
    let levels = read(&format!("{w}/exits.json"));
    let kept: Vec<String> = levels["levels"].as_array().unwrap().iter().map(|l| l["market"].as_str().unwrap().to_string()).collect();
    assert_eq!(kept, vec![market_hex(&p1)], "market 2's levels off, market 1's kept");
    // The merge's guard: two positions of two markets, A's ticket on each placed without --dir (no levels kept), each a
    // part that keeps units. The merge would end one of them (A keeps one input's birth and time), whose leg would have
    // no stop: not made, said.
    let (q1, q2) = (s.position_in(&m1, &a, &b, "10", "20"), s.position_in(&m2, &a, &b, "5", "20"));
    let wm = s.h.p("wm");
    std::fs::create_dir_all(&wm).unwrap();
    let mut us = vec![];
    for (q, stop, keep) in [(&q1, "9.6", "4"), (&q2, "9", "2")] {
        let (d, _) = s.h.build(&a, &["position", "exit", "--position", q, "--side", "a", "--stop", stop, "--stop-keep", keep, "--daa", "31000", "--anchor", &s.lib.anchors[11].clone(), "--registry", &s.lib.registry.clone(), "--script", &place]);
        us.push(into(&wm, &s.h.obj(&d, "offered-side", 31_010), 31_010));
        into(&wm, q, LANDED);
    }
    assert!(!std::path::Path::new(&format!("{wm}/exits.json")).exists());
    let feeds = [format!("{m1}={}", s.feed("f1.log", 31_100, 10.0)), format!("{m2}={}", s.feed("f2.log", 31_100, 10.0))];
    let out = s.round(&wm, &a, "31120", &feeds, &[]);
    assert!(out.lines().any(|l| l.starts_with("merge: ") && l.contains("are left as they are: your ticket") && us.iter().any(|u| l.contains(&name(u))) && l.contains("(no levels of its market and direction are kept in exits.json")) && !out.contains("(one counterparty"), "{out}");
    // Both markets' levels kept in the folder: the loop places the ended ticket again, so it merges.
    let lv = |m: &str, stop: i64, keep: i64| json!({"market": market_hex(m), "long": true, "stop": stop, "take": 0, "fee": 20_000_000, "coins": KAS, "stop_keep": keep * position_of(m).legs[0].scale, "take_keep": 0});
    std::fs::write(format!("{wm}/exits.json"), json!({"format": "kpf-exits/1", "levels": [lv(&q1, 960_000_000, 4), lv(&q2, 900_000_000, 2)]}).to_string()).unwrap();
    let out = s.round(&wm, &a, "31120", &feeds, &[]);
    assert!(out.contains("(one counterparty, signed by nobody)") && !out.contains("are left as they are"), "{out}");
}

/// The second merge guard, held for a library written before the leg out and lifted for this tool's (build OUT,
/// docs/DESIGN-LEG-OUT.md, 4.5 and 13, question 10). A long 10 of market 1 and long 5 of market 2 against B; A's stop of
/// market 1 keeps nothing, kept in A's folder with its ticket; market 2's keeps 2 of 5. With this tool's library (a copy
/// of its `KpfBiState` among the loop's `--scripts`) the stop takes its own market's leg out, whoever merges, and the
/// loop merges across markets. The rest runs with a scripts folder that stands for a library written before the leg out:
/// its copies of `KpfBiState` are of other bytes, which this tool does not take, so the loop cannot tell the library holds
/// the leg out and keeps the guard as built. There it makes no merge across markets: merged, market 1's stop would close
/// market 2's leg too, which it was never set for; it says why. With that ticket gone and only the levels kept, still
/// none. Two positions of market 1 with that stop merge, as before. Where A's levels all keep units, a ticket of B's on
/// market 2's position that keeps nothing holds the merge too.
#[test]
fn ir22_1_a_stop_that_keeps_nothing_holds_a_merge_across_markets() {
    let mut s = Story::new("ir22-1-whole");
    s.coin_daa = 31_050;
    let (a, b) = (s.h.key("a"), s.h.key("b"));
    let (m1, m2) = (s.market.clone(), s.market2.clone());
    let p1 = s.position_in(&m1, &a, &b, "10", "20");
    let p2 = s.position_in(&m2, &a, &b, "5", "20");
    let w = s.h.p("wa");
    std::fs::create_dir_all(&w).unwrap();
    let (t1, _) = ticket_in(&mut s, &a, &p1, &["--stop", "9.6"], &w);
    let (t2, _) = ticket_in(&mut s, &a, &p2, &["--stop", "9", "--stop-keep", "2"], &w);
    into(&w, &p1, LANDED);
    into(&w, &p2, LANDED);
    let more: Vec<String> = placing(&s);
    let more: Vec<&str> = more.iter().map(String::as_str).collect();
    let feeds = [format!("{m1}={}", s.feed("f1.log", 31_100, 10.0)), format!("{m2}={}", s.feed("f2.log", 31_100, 10.0))];
    // This tool's library (a folder of its own, the same files): merged across markets, the stop that keeps nothing
    // taking its own market's leg out.
    let w0 = s.folder("w0", &[(&p1, LANDED), (&p2, LANDED), (&t1, 31_010), (&t2, 31_010)]);
    std::fs::copy(format!("{w}/exits.json"), format!("{w0}/exits.json")).unwrap();
    let out = s.round(&w0, &a, "31120", &feeds, &more);
    assert!(out.contains("(one counterparty, signed by nobody)") && !out.contains("are left as they are"), "this tool's library holds the leg out: {out}");
    // A library written before: the guard as built.
    let before = lib_before(&s);
    let out = s.round_with(&w, &a, "31120", &feeds, &more, &before);
    let held = |out: &str, what: &str| out.lines().any(|l| l.starts_with("merge: ") && l.contains("are left as they are: ") && l.contains(what) && l.contains("the whole position") && l.contains("it would close that market's legs too"));
    assert!(!out.contains("(one counterparty") && held(&out, &name(&t1)), "a ticket that keeps nothing: {out}");
    // That ticket gone (as after a cancel by hand), its levels kept: still none.
    std::fs::remove_file(&t1).unwrap();
    let out = s.round_with(&w, &a, "31120", &feeds, &more, &before);
    assert!(!out.contains("(one counterparty") && held(&out, &format!("the levels of market {}", &market_hex(&p1)[..16])), "levels that keep nothing: {out}");
    // Within one market: two positions of market 1, that stop kept: merged, as before.
    let p3 = s.position_in(&m1, &a, &b, "3", "10");
    let w1 = s.folder("w1", &[(&p1, LANDED), (&p3, LANDED)]);
    std::fs::copy(format!("{w}/exits.json"), format!("{w1}/exits.json")).unwrap();
    let out = s.round_with(&w1, &a, "31120", &feeds, &more, &before);
    assert!(out.contains("(one counterparty, signed by nobody)"), "one market: {out}");
    // A's levels all keep units; B's ticket on market 2's position keeps nothing (B short: its stop the high level).
    let wb = s.folder("wb", &[(&p1, LANDED), (&p2, LANDED)]);
    let lv = |m: &str, stop: i64, keep: i64| json!({"market": market_hex(m), "long": true, "stop": stop, "take": 0, "fee": 20_000_000, "coins": KAS, "stop_keep": keep * position_of(m).legs[0].scale, "take_keep": 0});
    std::fs::write(format!("{wb}/exits.json"), json!({"format": "kpf-exits/1", "levels": [lv(&p1, 960_000_000, 4), lv(&p2, 900_000_000, 2)]}).to_string()).unwrap();
    let place = s.h.obj(&s.lib.dir, "script-KpfOfferPlaceBilateral", 30_050);
    let (d, _) = s.h.build(&b, &["position", "exit", "--position", &p2, "--side", "b", "--stop", "10.4", "--daa", "31000", "--anchor", &s.lib.anchors[11].clone(), "--registry", &s.lib.registry.clone(), "--script", &place]);
    let tb = into(&wb, &s.h.obj(&d, "offered-side", 31_010), 31_010);
    let out = s.round_with(&wb, &a, "31120", &feeds, &more, &before);
    assert!(!out.contains("(one counterparty") && held(&out, "the counterparty's ticket") && out.contains(&name(&tb)), "the counterparty's stop that keeps nothing: {out}");
    // Without it: merged across markets.
    std::fs::remove_file(&tb).unwrap();
    let out = s.round_with(&wb, &a, "31120", &feeds, &more, &before);
    assert!(out.contains("(one counterparty, signed by nobody)"), "{out}");
}

// ================================================================================================================ IR22-2

/// The node's table: every bilateral object of `files` at its address and landing, the library's copies, and the coins
/// `coins` (each of 1,000 KAS) of the key `key`.
fn table_of(files: &[(&str, u64)], lib: &str, key: &str, coins: &[u64]) -> BTreeMap<String, Vec<Value>> {
    let net = Network::Testnet10;
    let mut t: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    let mut put = |f: &str, daa: u64| {
        let o = ObjFile::load(f).unwrap();
        let a = p2sh_address(&o.redeem, net);
        t.entry(a.clone()).or_default().push(json!({"address": a, "outpoint": {"transactionId": o.op.transaction_id.to_string(), "index": o.op.index}, "utxoEntry": {"amount": o.amount, "blockDaaScore": daa, "covenantId": o.covenant_id.to_string()}}));
    };
    for (f, daa) in files {
        put(f, *daa);
    }
    for f in std::fs::read_dir(lib).unwrap().map(|e| e.unwrap().path().display().to_string()) {
        if f.contains("-script-") {
            put(&f, 30_050);
        }
    }
    let k = kpf_cli::keys::party(key, net).unwrap();
    let me = p2pk_address(&k, net);
    for n in coins {
        t.entry(me.clone()).or_default().push(json!({"address": me, "outpoint": {"transactionId": format!("{:064x}", 0x0522_0000u64 + n), "index": 0}, "utxoEntry": {"amount": 1_000 * KAS, "blockDaaScore": 30_000}}));
    }
    t
}

/// What the node took and refused, the loop run in this process against it at the DAA `daa`, and what it printed is
/// not kept (the loop's lines go to this process's output).
fn against_node(args: &[&str], table: BTreeMap<String, Vec<Value>>, daa: u64) -> (Vec<Transaction>, Vec<String>) {
    let st = Rc::new(RefCell::new(Shared { daa, outputs: table, ..Default::default() }));
    let args: Vec<String> = args.iter().map(|v| v.to_string()).collect();
    run_args(args, st.clone()).unwrap();
    let s = st.borrow();
    (s.waiting.clone(), s.refused.clone())
}

/// IR22-2: K's loop, its funder K's own key, against a node that refuses a double spend; one round at 31,330, the reading
/// of 31,300 at 11 KAS, two coins of K's. Due in it: the apply of K's withdrawal that stood (a statement of the loop's
/// own, on the largest coin), two steps (Y and Z short against K, each below its line at 11), the execution of V's
/// crossed take on V's position with U (another key's ticket, an Executor's duty), and the merge of two fresh positions
/// of K's with W. All five are sent, each on a coin of its own or chained on the change of the send before, none
/// refused; no two spend one output. As built every job that runs as a command funded itself from the four largest
/// coins the node lists, which the round's apply had taken: the steps, the execution and the merge were refused.
#[test]
fn ir22_2_every_job_of_a_round_goes_on_its_own_coin() {
    let mut s = Story::new("ir22-2");
    let (k, x, y, z, ww, u, v) = (s.h.key("k"), s.h.key("x"), s.h.key("y"), s.h.key("z"), s.h.key("w"), s.h.key("u"), s.h.key("v"));
    // K's withdrawal on P0, stated at 30,700, landed 30,710: it stood by 31,310.
    let p0 = s.position(&k, &x, "10", "20");
    let state = s.h.obj(&s.lib.dir, "script-KpfBiState", 30_050);
    let (d, _) = s.h.build(&k, &["position", "withdraw", "--position", &p0, "--side", "a", "--amount", "1", "--t0", "30700", "--price", "10", "--force", "--script", &state]);
    let stood = s.h.obj(&d, "bilateral-statement", 30_710);
    // Y and Z short 10 at 10 against K with 11 KAS: below their lines at 11.
    let (p1, p2) = (s.position(&k, &y, "10", "11"), s.position(&k, &z, "10", "11"));
    // Two fresh positions of K's with W: merged.
    let (p3, p4) = (s.position(&k, &ww, "3", "6"), s.position(&k, &ww, "2", "5"));
    // V's take at 10.5 on V's position with U, crossed at 11.
    let wdir = s.h.p("w");
    let (p5, t5) = with_ticket(&mut s, &v, &u, &["--take", "10.5"], &wdir);
    let od = s.h.p("od");
    std::fs::create_dir_all(&od).unwrap();
    let mut listed: Vec<(String, u64)> = vec![(p5.clone(), LANDED), (t5.clone(), 31_010)];
    for (f, daa) in [(&stood, 30_710), (&p1, LANDED), (&p2, LANDED), (&p3, LANDED), (&p4, LANDED)] {
        listed.push((into(&wdir, f, daa), daa));
    }
    let refs: Vec<(&str, u64)> = listed.iter().map(|(f, d)| (f.as_str(), *d)).collect();
    let table = table_of(&refs, &s.lib.dir, &k, &[1, 2]);
    let feed = format!("{}={}", s.market, s.feed("f.log", 31_300, 11.0));
    let (sent, refused) = against_node(&["executor", "run", "--dir", &wdir, "--keys", &k, "--key", &k, "--funder", &k, "--rounds", "1", "--node", "ws://fake:1", "--submit", "--out-dir", &od, "--feed-log", &feed, "--bond-max", "100", "--jobs", "keep,liquidate,exits,merge"], table, 31_330);
    assert!(refused.is_empty(), "nothing refused: {refused:?}");
    assert_eq!(sent.len(), 5, "the apply, two steps, the execution and the merge, in one round");
    let mut ins: HashSet<TransactionOutpoint> = HashSet::new();
    for t in &sent {
        for i in &t.inputs {
            assert!(ins.insert(i.previous_outpoint), "no two sends spend one output");
        }
    }
    for (f, _) in &listed {
        if f.ends_with("-offered-side.json") {
            continue;
        }
        let op = ObjFile::load(f).unwrap().op;
        assert_eq!(sent.iter().filter(|t| t.inputs.iter().any(|i| i.previous_outpoint == op)).count(), 1, "{f} spent once");
    }
}

/// IR22-2: `--withdraw-first` against a node that refuses a double spend: K in the middle of P (long 10 against X) and Q
/// (short 20 against Y), never stated on, one coin. Both withdrawals are sent in one round at the grid time 31,300, the
/// second on the change of the first. As built the second was refused (the first held the coin) and the job stopped
/// there; it went a round later, at another reading.
#[test]
fn ir22_2_withdraw_first_states_every_withdrawal_at_one_time() {
    let mut s = Story::new("ir22-2w");
    let (k, x, y) = (s.h.key("k"), s.h.key("x"), s.h.key("y"));
    let p = s.position(&k, &x, "10", "20");
    let q = s.position(&y, &k, "20", "40");
    let w = s.folder("w", &[(&p, LANDED), (&q, LANDED)]);
    let here = |f: &str| format!("{w}/{}", PathBuf::from(f).file_name().unwrap().to_string_lossy());
    let od = s.h.p("od");
    std::fs::create_dir_all(&od).unwrap();
    let table = table_of(&[(&here(&p), LANDED), (&here(&q), LANDED)], &s.lib.dir, &k, &[7]);
    let feed = format!("{}={}", s.market, s.feed("f.log", 31_300, 10.0));
    let (sent, refused) = against_node(&["executor", "run", "--dir", &w, "--keys", &k, "--key", &k, "--funder", &k, "--rounds", "1", "--node", "ws://fake:1", "--submit", "--out-dir", &od, "--feed-log", &feed, "--jobs", "keep,sort", "--withdraw-first"], table, 31_350);
    assert!(refused.is_empty(), "nothing refused: {refused:?}");
    assert_eq!(sent.len(), 2, "both withdrawals in one round");
    let (pf, qf) = (ObjFile::load(&here(&p)).unwrap(), ObjFile::load(&here(&q)).unwrap());
    assert!(sent.iter().any(|t| t.inputs.iter().any(|i| i.previous_outpoint == pf.op)) && sent.iter().any(|t| t.inputs.iter().any(|i| i.previous_outpoint == qf.op)));
    assert!(sent[1].inputs.iter().any(|i| i.previous_outpoint.transaction_id == sent[0].id()), "the second on the change of the first (one coin)");
    for t in &sent {
        assert_eq!(t.lock_time, 31_300, "both of the grid time 31,300");
    }
}

// ------------------------------------------------------------------------------------------- the node of a script

/// The node: a table of outputs by address, the transactions sent and waiting, what it refused, every request kept.
/// Like a node it refuses a transaction that spends what a waiting one spends ("already spent by transaction ... in the
/// mempool") or what neither stands nor a waiting one writes (an orphan). Its DAA score is set by the test; nothing
/// lands.
#[derive(Default)]
struct Shared {
    daa: u64,
    outputs: BTreeMap<String, Vec<Value>>,
    sent: Vec<Value>,
    waiting: Vec<Transaction>,
    refused: Vec<String>,
}

impl Shared {
    fn submit(&mut self, t: Transaction) -> Result<String, String> {
        let id = t.id().to_string();
        if self.waiting.iter().any(|w| w.id() == t.id()) {
            return Ok(id);
        }
        let stands: HashSet<(String, u64)> = self.outputs.values().flatten().map(|e| (e["outpoint"]["transactionId"].as_str().unwrap().to_string(), e["outpoint"]["index"].as_u64().unwrap())).collect();
        for i in &t.inputs {
            let o = (i.previous_outpoint.transaction_id.to_string(), i.previous_outpoint.index as u64);
            if let Some(w) = self.waiting.iter().find(|w| w.inputs.iter().any(|x| x.previous_outpoint == i.previous_outpoint)) {
                let why = format!("node rejected the request: output ({}, {}) already spent by transaction {} in the mempool", o.0, o.1, w.id());
                self.refused.push(why.clone());
                return Err(why);
            }
            let by_waiting = self.waiting.iter().any(|w| w.id() == i.previous_outpoint.transaction_id && (i.previous_outpoint.index as usize) < w.outputs.len());
            if !stands.contains(&o) && !by_waiting {
                let why = format!("node rejected the request: transaction {id} is an orphan where orphan is disallowed");
                self.refused.push(why.clone());
                return Err(why);
            }
        }
        self.waiting.push(t);
        Ok(id)
    }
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
        let p = match v["method"].as_str().unwrap() {
            "getBlockDagInfo" => json!({"network": "testnet-10", "virtualDaaScore": st.daa, "sink": format!("sink{}", st.daa)}),
            "getSinkBlueScore" => json!({"blueScore": st.daa}),
            "getUtxosByAddresses" => {
                let mut entries = vec![];
                for a in v["params"]["addresses"].as_array().unwrap() {
                    entries.extend(st.outputs.get(a.as_str().unwrap()).cloned().unwrap_or_default());
                }
                json!({ "entries": entries })
            }
            "getMempoolEntry" => {
                let id = v["params"]["transactionId"].as_str().unwrap_or("").to_string();
                let f = if st.waiting.iter().any(|w| w.id().to_string() == id) { json!({"id": v["id"], "method": v["method"], "params": {"mempoolEntry": {"fee": 1, "isOrphan": false}}}) } else { json!({"id": v["id"], "error": {"message": "transaction not found in the mempool"}}) };
                self.incoming.push_back(f.to_string());
                return Ok(());
            }
            "submitTransaction" | "submitTransactionReplacement" => {
                let t = kpf_protocol::tx::tx_from_rpc_json(&v["params"]["transaction"]).unwrap();
                match st.submit(t) {
                    Ok(id) => json!({"transactionId": id}),
                    Err(x) => {
                        self.incoming.push_back(json!({"id": v["id"], "error": {"message": x}}).to_string());
                        return Ok(());
                    }
                }
            }
            "subscribe" | "unsubscribe" => json!({"id": 1}),
            "getMempoolEntriesByAddresses" => json!({"entries": []}),
            "getFeeEstimate" => json!({"estimate": {"priorityBucket": {"feerate": 1.0, "estimatedSeconds": 0.9}, "normalBuckets": [{"feerate": 1.0, "estimatedSeconds": 1.0}], "lowBuckets": [{"feerate": 1.0, "estimatedSeconds": 1.0}]}}),
            "getUtxosByCovenantIds" => kpf_cli::node::fake::under(&st.outputs.values().flatten().cloned().collect::<Vec<_>>(), &v["params"]),
            "getVirtualChainFromBlock" => json!({"acceptedTransactionIds": [], "addedChainBlockHashes": []}),
            m => {
                self.incoming.push_back(json!({"id": v["id"], "error": {"message": format!("the test's node answers no {m}")}}).to_string());
                return Ok(());
            }
        };
        self.incoming.push_back(json!({"id": v["id"], "method": v["method"], "params": p}).to_string());
        Ok(())
    }

    fn recv(&mut self, _wait: Duration) -> Result<Option<String>, String> {
        Ok(self.incoming.pop_front())
    }
}

/// `kpf` run in this process against the node of `st`.
fn run_args(args: Vec<String>, st: Rc<RefCell<Shared>>) -> Result<(), String> {
    load_reset();
    let s = st.clone();
    set_test_wire(Some(Box::new(move |_| Ok(Box::new(FakeNode { st: s.clone(), incoming: VecDeque::new() }) as Box<dyn Wire>))));
    let r = kpf_cli::run(&args);
    set_test_wire(None);
    kpf_cli::node::WsTransport::forget();
    r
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
        let dir = std::env::temp_dir().join(format!("kpf-ir22-cli-{tag}-{}", std::process::id()));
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
    fn fail(&self, args: &[&str]) -> String {
        let (ok, out, err) = self.run(args);
        assert!(!ok, "kpf {args:?} should have failed:\n{out}");
        err
    }
    fn key(&self, name: &str) -> String {
        let path = self.p(&format!("{name}.key.json"));
        self.ok(&["key", "create", "--out", &path]);
        path
    }
    fn market(&mut self, tag: &str, feed_text: &str) -> String {
        let funder = self.p("funder.key.json");
        let committee = self.p("committee.json");
        if !std::path::Path::new(&committee).exists() {
            self.build(&funder, &["committee", "create", "--daa", "30000", "--out", &committee]);
        }
        let feed = self.p(&format!("feed{tag}.txt"));
        std::fs::write(&feed, feed_text).unwrap();
        let market = self.p(&format!("market{tag}.json"));
        self.ok(&["market", "create", "--committee", &committee, "--feed", &feed, "--out", &market]);
        market
    }
    fn lib(&mut self, funder: &str, anchors: usize) -> Lib {
        let n = anchors.to_string();
        let (dir, out) = self.build(funder, &["library", "create", "--form", "bilateral", "--anchors", &n]);
        assert!(out.contains("132 scripts") && out.contains("KpfBiOut"), "{out}");
        assert!(out.contains("3 more copies of KpfBiOut"), "library create writes three more copies of the out: {out}");
        let txs: Vec<String> = out.lines().filter_map(|l| l.strip_prefix("written: ")).filter(|f| f.ends_with("-tx.json")).map(String::from).collect();
        let anchors_files = self.objs(&dir, "bilateral-anchor", 30_050);
        assert_eq!(anchors_files.len(), anchors);
        Lib { dir, genesis: txs[0].clone(), registry: txs[1].clone(), anchors: anchors_files }
    }
    fn funding_at(&mut self, kas: u64, daa: u64) -> String {
        self.n += 1;
        let txid = format!("{:064x}", 0x8f1_0000u64 + self.n as u64);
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
    fn refused(&mut self, funder: &str, args: &[&str]) -> String {
        let fund = self.funding_at(100_000, 0);
        let mut a: Vec<&str> = args.to_vec();
        a.extend(["--funder", funder, "--funding", &fund]);
        self.fail(&a)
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

fn read(f: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap()
}

const FEED2: &str = "kpf feed definition v1\nquantity: another example underlying\nunit: KAS per whole unit\nsources: median of three named public sources\ntime: the price at the DAA score t0, mapped to the accepting block's timestamp\nsessions: always open\n";
const FEED: &str = "kpf feed definition v1\nquantity: example underlying\nunit: KAS per whole unit\nsources: median of three named public sources\ntime: the price at the DAA score t0, mapped to the accepting block's timestamp\nsessions: always open\n";
