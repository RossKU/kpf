//! Review IR14 of the exit build (docs/audit/REVIEW-IR14-exit-build.md) at the command line, from files, with no node,
//! as `exit_cli.rs` runs them: every transaction is verified in the script engine before its files are written. As
//! corrected (docs/DESIGN-EXIT-ONE.md, "As built, the corrections of review IR14"): each test that showed a defect as
//! built now shows the corrected behaviour.
//!
//! - `ir14_1_a_small_sides_ticket_and_its_renewals` (IR14-1): on a position whose bond is 0.4 KAS, `position exit`
//!   writes a ticket whose fee is what a late execution costs a stranger there (0.1 KAS), says so, refuses 0.2, and
//!   holds 1 KAS of the user's coins; the loop places none while the ticket stands, renews a side's ticket three times
//!   in a row at the most, then alarms and places none.
//! - `ir14_2_a_ticket_on_twins_takes_the_markets_levels` (IR14-2, closed by the birth: docs/DESIGN-LAYOUT-W3.md, "As
//!   built, build BIRTH"): two positions of the folder stamped at one DAA have two births of A, which A's ticket's `h`
//!   binds; the tool's guard of twins is
//!   gone, so a ticket of either at any levels is placed with nothing said of the other.
//! - `ir14_3_a_ticket_under_the_counterpartys_statement_is_kept` (IR14-3): B's own close stands on the position; A's
//!   loop keeps A's ticket (it fits the position that statement binds) and places none beside it.
//! - `ir14_4_a_rebuild_reads_the_previous_partial_back` (IR14-4): a second `--ask-counterparty` with neither `--previous`
//!   nor `--dir` spends the previous partial's coin, read back from the out folder.
//! - `ir14_6_the_creator_is_told_and_the_loop_alarms` (IR14-6): `library create --no-copies` names the three `library
//!   copy` transactions (without the flag it runs them itself: `exit_rest_cli.rs`); the loop's job exits alarms while
//!   the library holds fewer than four copies of each.
//! - `ir14_7_the_defaults` (IR14-7): a delegate's loop runs `exits` by default; without `--epoch-table` the loop disputes
//!   the counterparty's exit 27 basis points in its own favour (the committee's spread and the margin, 26); the job's
//!   budget of bonds counts the funder's exits not yet applied.

#![allow(dead_code)]

use std::path::PathBuf;
use std::process::Command;

use kpf_protocol::bilateral::BilateralObj;
use kpf_protocol::exit::ExitNote;
use serde_json::{json, Value};

const KAS: u64 = 100_000_000;

/// A long `units` at 10 against B, `margin` KAS each, one position of 183 bytes landed at 30,600.
fn one_183(h: &mut H, lib: &Lib, market: &str, a: &str, b: &str, funder: &str, units: &str, margin: &str) -> String {
    let mut place = h.obj(&lib.dir, "script-KpfOrderPlace", 30_050);
    let mut orders = vec![];
    for (i, (who, way)) in [(a, "long"), (b, "short")].into_iter().enumerate() {
        let mut args: Vec<&str> = vec!["order", "place", "--lib-unchecked", "--direction", way, "--market", market, "--units", units, "--price", "10", "--margin", margin, "--dispute-period", "600", "--anchor", &lib.anchors[i], "--registry", &lib.registry, "--script", &place];
        if margin.parse::<f64>().unwrap_or(0.0) < 5.0 {
            // (The tool writes no order below 5 KAS of margin without --small; a side also comes there by the other
            // side's withdrawal, or a net that scales the counter margins down: review T32-5.)
            args.push("--small");
        }
        let (d, _) = h.build(who, &args);
        orders.push(h.obj(&d, "bilateral-order", 30_100 + 100 * i as u64));
        place = h.obj(&d, "script-KpfOrderPlace", 30_100 + 100 * i as u64);
    }
    let m = h.obj(&lib.dir, "script-KpfOrderMatch", 30_050);
    let mut args: Vec<&str> = vec!["order", "match", "--long", &orders[0], "--short", &orders[1], "--script", &m, "--daa", "30500"];
    if margin.parse::<f64>().unwrap_or(0.0) < 5.0 {
        args.push("--small");
    }
    let (d, _) = h.build(funder, &args);
    h.obj(&d, "bilateral-position", 30_600)
}

fn obj_of(f: &str) -> BilateralObj {
    BilateralObj::decode(&kpf_protocol::error::from_hex(read(f)["bilateral"].as_str().unwrap()).unwrap()).unwrap()
}

fn note_of(f: &str) -> ExitNote {
    let BilateralObj::Offer(o) = obj_of(f) else { panic!("{f} is not an offer note") };
    ExitNote::of_offer(&o).unwrap_or_else(|| panic!("{f} is an offered side, not a ticket"))
}

/// The tickets' files of a folder and its dry-run folder, taken off (as a failure of the side's own execution ends a
/// ticket: its time written).
fn tickets_off(w: &str) {
    for d in [w.to_string(), format!("{w}/dry-run")] {
        if let Ok(rd) = std::fs::read_dir(&d) {
            for f in rd.flatten() {
                if f.path().to_string_lossy().ends_with("-offered-side.json") {
                    std::fs::remove_file(f.path()).unwrap();
                }
            }
        }
    }
}

/// IR14-1 corrected at the command line.
#[test]
fn ir14_1_a_small_sides_ticket_and_its_renewals() {
    let mut h = H::new("ir14-small");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let p = one_183(&mut h, &lib, &market, &a, &b, &funder, "2", "2");
    let BilateralObj::Position(x) = obj_of(&p) else { panic!("a position") };
    assert_eq!(x.bond_of(1), 40_000_000, "the bond of A's close: 0.4 KAS");
    let w = h.p("loop-a");
    std::fs::create_dir_all(&w).unwrap();
    let pw = into(&w, &p, 30_600);
    let place = s(&h, "KpfOfferPlaceBilateral");
    // A fee of 0.2 KAS is above what a late execution costs a stranger on this bond: refused.
    let err = h.refused(&a, &["position", "exit", "--position", &pw, "--side", "a", "--stop", "9.6", "--fee", "0.2", "--dir", &w, "--daa", "31000", "--anchor", &lib.anchors[7], "--registry", &lib.registry, "--script", &place]);
    assert!(err.contains("above what a late execution costs a stranger on this position, 0.1 KAS"), "{err}");
    let (d, out) = h.build(&a, &["position", "exit", "--position", &pw, "--side", "a", "--stop", "9.6", "--dir", &w, "--daa", "31000", "--anchor", &lib.anchors[7], "--registry", &lib.registry, "--script", &place]);
    assert!(out.contains("THE FEE: 0.1 KAS") && out.contains("on no other end: a void, a wrong answer or a lapse pays it to nobody and moves nothing of yours") && out.contains("this position's bond, 0.1 KAS (review IR14-1)"), "{out}");
    assert!(out.contains("THE TICKET'S COINS: 1 KAS, yours: an execution writes the ticket again"), "{out}");
    let t = into(&w, &h.obj(&d, "offered-side", 31_010), 31_010);
    assert_eq!(read(&t)["amount"].as_u64(), Some(KAS), "the ticket holds 1 KAS");
    assert_eq!(note_of(&t).fee, 10_000_000, "its fee, the gift: 0.1 KAS");
    let feed = h.p("feed.log");
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
    std::fs::write(&feed, format!("{}\n", json!({"tick": 31_100, "t": ms - 1_000, "p": 10.0}))).unwrap();
    let feed_arg = format!("{market}={feed}");
    let coins = h.funding_at(1_000, 30_000);
    let run = |h: &H, daa: u64| h.ok(&["executor", "run", "--dir", &w, "--keys", &a, "--key", &a, "--bond-max", "100", "--scripts", &lib.dir, "--daa", &daa.to_string(), "--rounds", "1", "--funder", &funder, "--funding", &coins, "--out-dir", &w, "--feed-log", &feed_arg, "--anchor", &lib.anchors[11], "--registry", &lib.registry, "--jobs", "exits"]);
    // The ticket stands: the loop places none.
    let out = run(&h, 31_120);
    assert!(!out.contains("has no live ticket") && !out.contains("ticket(s) placed"), "{out}");
    // Each round the side's ticket is gone (taken off the folder, as a failure of the user's own execution ends it):
    // renewed three times in a row, then an alarm, and none placed.
    for k in 0..4u64 {
        tickets_off(&w);
        let out = run(&h, 31_220 + 100 * k);
        if k < 3 {
            assert!(out.contains(&format!("(renewal {} of 3 in a row)", k + 1)) && out.contains("ticket(s) placed in one transaction"), "round {k}: {out}");
        } else {
            assert!(out.contains("ALARM") && out.contains("was renewed 3 times in a row and is gone again") && !out.contains("ticket(s) placed in one transaction"), "round {k}: {out}");
        }
    }
    // A ticket of the side standing again (the user's own `position exit`) starts the count again.
    let (d, _) = h.build(&a, &["position", "exit", "--position", &pw, "--side", "a", "--stop", "9.6", "--dir", &w, "--daa", "31700", "--anchor", &lib.anchors[8], "--registry", &lib.registry, "--script", &place]);
    into(&w, &h.obj(&d, "offered-side", 31_710), 31_710);
    let out = run(&h, 31_720);
    assert!(!out.contains("ticket(s) placed"), "{out}");
    tickets_off(&w);
    let out = run(&h, 31_820);
    assert!(out.contains("(renewal 1 of 3 in a row)"), "the count starts again: {out}");
}

/// IR14-2 at the command line, closed by the birth (docs/DESIGN-LAYOUT-W3.md, "As built, build BIRTH"): A against B and A against C, both
/// matches stamped 30,200, alike terms and legs, have two births of A (each of its order's seed and landing). The tool's guard of
/// twins (`position exit --dir` refusing other levels than the market's on a twin) is gone: each position's ticket at its
/// own levels is placed, and nothing is said of the other.
#[test]
fn ir14_2_a_ticket_on_twins_takes_the_markets_levels() {
    let mut h = H::new("ir14-twins");
    let (funder, a, b, c) = (h.key("funder"), h.key("a"), h.key("b"), h.key("c"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12);
    let place = h.obj(&lib.dir, "script-KpfOfferPlaceBilateral", 30_050);
    let p1 = one_183(&mut h, &lib, &market, &a, &b, &funder, "10", "20");
    let p2 = one_183(&mut h, &lib, &market, &a, &c, &funder, "10", "20");
    let w = h.p("loop-a");
    std::fs::create_dir_all(&w).unwrap();
    let (p1, p2) = (into(&w, &p1, 30_600), into(&w, &p2, 30_600));
    let (BilateralObj::Position(x1), BilateralObj::Position(x2)) = (obj_of(&p1), obj_of(&p2)) else { panic!("positions") };
    assert_eq!((x1.a_cooldown, x2.a_cooldown, x1.fixed_hash()), (x2.a_cooldown, x1.a_cooldown, x2.fixed_hash()), "one stamp, one fixed part");
    assert_ne!(x1.birth[0], x2.birth[0], "A's two births: the chain tells the two apart");
    let shown = h.ok(&["show", "--object", &p1]);
    assert!(shown.contains(&format!("its births: {}", kpf_protocol::bilateral::births_hex(&x1.birth))), "the position's births shown: {shown}");
    let ticket = |h: &mut H, pos: &str, stop: &str, k: usize| -> (bool, String) {
        let fund = h.funding_at(100_000, 0);
        let od = h.p(&format!("twin{k}"));
        let args: Vec<&str> = vec!["position", "exit", "--position", pos, "--side", "a", "--stop", stop, "--dir", &w, "--daa", "31000", "--anchor", &lib.anchors[k], "--registry", &lib.registry, "--script", &place, "--funder", &a, "--funding", &fund, "--out-dir", &od];
        let (ok, out, err) = h.run(&args);
        (ok, format!("{out}{err}"))
    };
    let (ok, out) = ticket(&mut h, &p1, "9.3", 6);
    assert!(ok && !out.contains("IR14-2") && !out.contains("bytes alike"), "{out}");
    // Other levels on the other: placed, nothing said of the first (it was refused without --force before the birth).
    let (ok, out) = ticket(&mut h, &p2, "9.6", 7);
    assert!(ok && !out.contains("REFUSED") && !out.contains("IR14-2") && !out.contains("would close the other position"), "{out}");
}

/// IR14-3 corrected.
#[test]
fn ir14_3_a_ticket_under_the_counterpartys_statement_is_kept() {
    let mut h = H::new("ir14-busy");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let p = one_183(&mut h, &lib, &market, &a, &b, &funder, "10", "20");
    let w = h.p("loop-a");
    std::fs::create_dir_all(&w).unwrap();
    let place = s(&h, "KpfOfferPlaceBilateral");
    let (d, _) = h.build(&a, &["position", "exit", "--position", &p, "--side", "a", "--stop", "9.6", "--dir", &w, "--daa", "31000", "--anchor", &lib.anchors[7], "--registry", &lib.registry, "--script", &place]);
    let t = into(&w, &h.obj(&d, "offered-side", 31_010), 31_010);
    // B's own close stands on the position: the folder holds the statement in the position's place.
    let (d, out) = h.build(&b, &["position", "close", "--position", &p, "--side", "b", "--price", "10", "--force", "--t0", "31100", "--no-wait", "--script", &s(&h, "KpfBiState")]);
    assert!(out.contains("not submitted"), "{out}");
    let stf = into(&w, &h.obj(&d, "bilateral-statement", 31_110), 31_110);
    let BilateralObj::Statement { on, .. } = obj_of(&stf) else { panic!("a statement") };
    assert!(note_of(&t).of_183(&on), "A's ticket fits the position B's statement binds");
    let feed = h.p("feed.log");
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
    std::fs::write(&feed, format!("{}\n", json!({"tick": 31_100, "t": ms - 1_000, "p": 10.0}))).unwrap();
    let feed_arg = format!("{market}={feed}");
    let coins = h.funding_at(1_000, 30_000);
    let out = h.ok(&["executor", "run", "--dir", &w, "--keys", &a, "--key", &a, "--bond-max", "100", "--scripts", &lib.dir, "--daa", "31120", "--rounds", "1", "--funder", &funder, "--funding", &coins, "--out-dir", &w, "--feed-log", &feed_arg, "--anchor", &lib.anchors[11], "--registry", &lib.registry, "--jobs", "exits"]);
    let tn = name_of(&t);
    assert!(out.lines().any(|l| l.contains(&tn) && l.contains("stands: it fits the position the statement") && l.contains("kept")), "A's live ticket is kept while B's statement stands: {out}");
    assert!(!out.lines().any(|l| l.contains(&tn) && l.contains("is dead")), "{out}");
    assert!(!out.contains("== position exit: tickets replaced in one transaction") && !out.contains("has no live ticket"), "nothing spent, nothing placed: {out}");
}

/// IR14-4 corrected.
#[test]
fn ir14_4_a_rebuild_reads_the_previous_partial_back() {
    let mut h = H::new("ir14-ask");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12);
    let both = h.obj(&lib.dir, "script-KpfBiCloseBoth", 30_050);
    let p = one_183(&mut h, &lib, &market, &a, &b, &funder, "10", "20");
    let od = h.p("asks");
    let ask = |h: &mut H| {
        let fund = h.funding_at(1_000, 0);
        h.ok(&["position", "exit", "--position", &p, "--side", "a", "--ask-counterparty", "--price", "10.2", "--script", &both, "--funder", &a, "--funding", &fund, "--out-dir", &od])
    };
    let out = ask(&mut h);
    assert!(out.contains("partly signed") && !out.contains("the previous partial"), "{out}");
    // Again, with neither --previous nor --dir: the partial written in the out folder is read back and its coin spent.
    let out = ask(&mut h);
    assert!(out.contains("the previous partial") && out.contains("== position exit --ask-counterparty: the previous partial's coin spent") && out.contains("partly signed"), "{out}");
}

/// IR14-6 corrected.
#[test]
fn ir14_6_the_creator_is_told_and_the_loop_alarms() {
    let mut h = H::new("ir14-copies");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    // (`library create` runs the three copies itself since the exit's leftovers: --no-copies leaves them to the
    // creator's hand, as IR14-6 corrected it, and the loop alarms while fewer than four stand.)
    let (_, out) = h.build(&funder, &["library", "create", "--form", "bilateral", "--anchors", "2", "--no-copies"]);
    for name in ["KpfBiStateMarkBehind", "KpfBiStateCloseLegsBehind", "KpfOfferPlaceOne"] {
        assert!(out.contains(&format!("kpf library copy --lib GENESIS-tx.json --copy {name} --count 3")), "{name}: {out}");
    }
    let lib = h.lib_with(&funder, 12, &["--no-copies"]);
    let p = one_183(&mut h, &lib, &market, &a, &b, &funder, "10", "20");
    let w = h.p("loop-a");
    std::fs::create_dir_all(&w).unwrap();
    into(&w, &p, 30_600);
    let feed = h.p("feed.log");
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
    std::fs::write(&feed, format!("{}\n", json!({"tick": 31_100, "t": ms - 1_000, "p": 10.0}))).unwrap();
    let feed_arg = format!("{market}={feed}");
    let coins = h.funding_at(1_000, 30_000);
    let out = h.ok(&["executor", "run", "--registry", &lib.registry, "--dir", &w, "--keys", &a, "--key", &a, "--bond-max", "100", "--scripts", &lib.dir, "--daa", "31120", "--rounds", "1", "--funder", &funder, "--funding", &coins, "--out-dir", &w, "--feed-log", &feed_arg, "--jobs", "exits"]);
    assert!(out.contains("ALARM: the library has fewer than 4 copies of KpfBiStateWithdraw (1), KpfBiStateTicketClose (1)") && out.contains("KpfBiStateMarkBehind (1)") && out.contains("KpfOfferPlaceOne (1)") && out.contains("review IR14-6"), "{out}");
}

/// IR14-7 corrected.
#[test]
fn ir14_7_the_defaults() {
    let mut h = H::new("ir14-defaults");
    let (funder, a, b, c) = (h.key("funder"), h.key("a"), h.key("b"), h.key("c"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let p = one_183(&mut h, &lib, &market, &a, &b, &funder, "10", "20");
    let feed = h.p("feed.log");
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
    std::fs::write(&feed, format!("{}\n", json!({"tick": 31_100, "t": ms - 1_000, "p": 9.6}))).unwrap();
    let feed_arg = format!("{market}={feed}");
    let coins = h.funding_at(1_000, 30_000);
    // (a) A delegate's loop (--watch-for) runs the job exits where --jobs is not said.
    let wd = h.p("loop-delegate");
    std::fs::create_dir_all(&wd).unwrap();
    into(&wd, &p, 30_600);
    let out = h.ok(&["executor", "run", "--dir", &wd, "--watch-for", &a, "--bond-max", "100", "--scripts", &lib.dir, "--daa", "31120", "--rounds", "1", "--funder", &c, "--funding", &coins, "--out-dir", &wd, "--feed-log", &feed_arg]);
    assert!(out.contains("jobs keep,watch,exits"), "{out}");
    // (b) Without --epoch-table, B's execution of A's stop 27 basis points below A's loop's reading, in B's own favour, is
    // disputed: beyond the testnet committee's spread and the margin, 26 (it stood under 28 as built).
    let w = h.p("loop-a");
    std::fs::create_dir_all(&w).unwrap();
    let p0 = into(&w, &p, 30_600);
    let (d, _) = h.build(&a, &["position", "exit", "--position", &p0, "--side", "a", "--stop", "9.6", "--daa", "31000", "--anchor", &lib.anchors[7], "--registry", &lib.registry, "--script", &s(&h, "KpfOfferPlaceBilateral")]);
    let t = h.obj(&d, "offered-side", 31_010);
    let (d, _) = h.build(&b, &["position", "exit", "--execute", "--lib-unchecked", "--registry-unchecked", "--ticket", &t, "--position", &p0, "--price", "9.57408", "--t0", "31100", "--script", &s(&h, "KpfBiState")]);
    into(&w, &h.obj(&d, "bilateral-statement", 31_110), 31_110);
    let out = h.ok(&["executor", "run", "--dir", &w, "--keys", &a, "--key", &a, "--bond-max", "100", "--scripts", &lib.dir, "--daa", "31120", "--rounds", "1", "--funder", &funder, "--funding", &coins, "--out-dir", &w, "--feed-log", &feed_arg, "--jobs", "watch"]);
    assert!(out.contains("== statement dispute") && out.contains("in its stater's favour"), "27 basis points disputed: {out}");
    // (c) The budget of bonds counts the funder's exits not yet applied: C's loop holds its own execution of A's ticket
    // (4 KAS of bond) standing; with --exit-bonds 6 it executes no other ticket (4 + 4 > 6; as built a round counted 4).
    let p2 = one_183(&mut h, &lib, &market, &a, &b, &funder, "9", "20");
    let wc = h.p("loop-c");
    std::fs::create_dir_all(&wc).unwrap();
    let q0 = into(&wc, &p, 30_600);
    let q1 = into(&wc, &p2, 30_600);
    let (d, _) = h.build(&a, &["position", "exit", "--position", &q0, "--side", "a", "--stop", "9.6", "--daa", "31000", "--anchor", &lib.anchors[8], "--registry", &lib.registry, "--script", &s(&h, "KpfOfferPlaceBilateral")]);
    let t0 = h.obj(&d, "offered-side", 31_010);
    let (d, _) = h.build(&c, &["position", "exit", "--execute", "--lib-unchecked", "--registry-unchecked", "--ticket", &t0, "--position", &q0, "--price", "9.5", "--t0", "31100", "--script", &s(&h, "KpfBiState")]);
    into(&wc, &h.obj(&d, "bilateral-statement", 31_110), 31_110);
    std::fs::remove_file(&q0).unwrap();
    let (d, _) = h.build(&a, &["position", "exit", "--position", &q1, "--side", "a", "--stop", "9.6", "--daa", "31000", "--anchor", &lib.anchors[9], "--registry", &lib.registry, "--script", &s(&h, "KpfOfferPlaceBilateral")]);
    into(&wc, &h.obj(&d, "offered-side", 31_010), 31_010);
    std::fs::write(&feed, format!("{}\n", json!({"tick": 31_100, "t": ms - 1_000, "p": 9.5}))).unwrap();
    let out = h.ok(&["executor", "run", "--registry", &lib.registry, "--dir", &wc, "--keys", &c, "--key", &c, "--bond-max", "100", "--scripts", &lib.dir, "--daa", "31120", "--rounds", "1", "--funder", &c, "--funding", &coins, "--out-dir", &wc, "--feed-log", &feed_arg, "--jobs", "exits", "--exit-bonds", "6"]);
    assert!(out.contains("not executed this round") && out.contains("staked on exits not yet applied") && !out.contains("== position exit --execute"), "{out}");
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
    fn refused(&mut self, funder: &str, args: &[&str]) -> String {
        let fund = self.funding_at(100_000, 0);
        let mut a: Vec<&str> = args.to_vec();
        a.extend(["--funder", funder, "--funding", &fund]);
        let (ok, out, err) = self.run(&a);
        assert!(!ok, "kpf {a:?} should have failed:
{out}");
        err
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
    fn lib(&mut self, funder: &str, anchors: usize) -> Lib {
        self.lib_with(funder, anchors, &[])
    }
    fn lib_with(&mut self, funder: &str, anchors: usize, more: &[&str]) -> Lib {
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
        let txid = format!("{:064x}", 0xe1e_0000u64 + self.n as u64);
        let path = self.p(&format!("funding-{}.json", self.n));
        std::fs::write(&path, serde_json::to_string(&json!([{ "txid": txid, "index": 0, "amount": kas * KAS, "daa": daa }])).unwrap()).unwrap();
        path
    }
    fn build(&mut self, funder: &str, args: &[&str]) -> (String, String) {
        let (out, stdout) = self.build_in(funder, args);
        assert!(stdout.contains("not submitted"), "{stdout}");
        (format!("{out}/dry-run"), stdout)
    }
    fn build_in(&mut self, funder: &str, args: &[&str]) -> (String, String) {
        let fund = self.funding_at(100_000, 0);
        self.n += 1;
        let out = self.p(&format!("out{}", self.n));
        let mut a: Vec<&str> = args.to_vec();
        a.extend(["--funder", funder, "--funding", &fund, "--out-dir", &out]);
        let stdout = self.ok(&a);
        (out, stdout)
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
