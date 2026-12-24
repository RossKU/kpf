//! Options with the holder behind its reserve at the command line, step O3a (docs/DESIGN-OPTIONS.md 4.2, "As built,
//! O3a"), offline: every transaction is verified in the script engine before its files are written.
//!
//! `an_option_with_the_holder_behind_its_reserve`: a library of the live forms (83 scripts), a committee that writes day
//! tables and a market of it, A's reserve; A's order of the series naming it (`order place --series --reserve`, its
//! premium and a least of 1 KAS out of the order) and B's in the position; the book lists the holder behind; their match
//! (`order match --series`, `KpfOrderMatchBehindOption`): P249-O, B at 15, the reserve not spent. B withdraws at 9 the
//! most above its floor (9.75 KAS), disputed at point 0 and answered RIGHT beside O1's companion; A's withdrawal refused.
//! At the day A closes at 11: a note of 11 KAS to A's reserve and 5 KAS to B; applied, the note's file written, and
//! applied to A's reserve (`reserve apply-note`), 10.8 KAS in. A holder's order naming its reserve ended by its owner
//! (`order cancel`) and by anyone at its expiry (`order refund`), both by `KpfOrderMatchBehindOption.end`.
//!
//! `an_option_with_the_writer_behind_its_reserve` (step O3b, 4.3, "As built, O3b"): B's reserve of 50 KAS; B's order of
//! the series naming it (a least of 1 KAS, the exposure rule) and A's facing a reserve (`--takes-behind`); the book lists
//! the writer behind; their match (`KpfOrderMatchBehindOption.write` beside `KpfResTakeOption`): A at 0.2 in the
//! position, the premium of 5 into B's reserve, its call row taken. A marks at 12 (the reserve shown: the ask of 20 above
//! the bond's other parts), applied with the reserve (`KpfBiApplyWithdrawOptionBehind`): A at 20.2, the reserve at 35. At
//! the day A closes at 13: a note asking B's reserve 10 KAS, A paid its 20.2; applied, the note's file written, and
//! applied to B's reserve (`KpfResApplyLeftOptionBilateral`): 10 KAS to A. A writer's order ended firm by its owner
//! (`order cancel --reserve`).

#![allow(dead_code)]

use std::path::PathBuf;
use std::process::Command;

use serde_json::{json, Value};

const KAS: u64 = 100_000_000;

#[test]
fn an_option_with_the_holder_behind_its_reserve() {
    let mut h = H::new("o3a");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    // A committee that writes day tables, a market of it, and a library of the live forms with its registry.
    let genesis = h.p("committee.json");
    h.build(&funder, &["committee", "create", "--days", "--daa", "30000", "--out", &genesis]);
    let feed = h.p("feed.txt");
    std::fs::write(&feed, FEED).unwrap();
    let market = h.p("market.json");
    h.ok(&["market", "create", "--committee", &genesis, "--feed", &feed, "--out", &market]);
    let (lib, out) = h.build(&funder, &["library", "create", "--form", "bilateral", "--anchors", "5", "--no-copies"]);
    assert!(out.contains("132 scripts") && out.contains("KpfOrderMatchBehindOption") && out.contains("KpfBiAnswerWithdrawOptionBehind"), "{out}");
    let txs: Vec<String> = out.lines().filter_map(|l| l.strip_prefix("written: ")).filter(|f| f.ends_with("-tx.json")).map(String::from).collect();
    let (lib_tx, registry) = (txs[0].clone(), txs[1].clone());
    let anchors = h.objs(&lib, "bilateral-anchor", 30_050);
    let s = |h: &H, name: &str| h.obj(&lib, &format!("script-{name}"), 30_050);
    // A's reserve.
    let (d, _) = h.build(&a, &["reserve", "open", "--form", "bilateral", "--market", &market, "--held", "50", "--lib", &lib_tx, "--anchor", &anchors[0], "--registry", &registry, "--script", &s(&h, "KpfResOpenBilateral")]);
    let ra = h.obj(&d, "either-reserve", 30_100);
    // The series: a call at 10, its day the market's first after 40,000.
    let sf = h.p("series.json");
    h.ok(&["series", "create", "--market", &market, "--kind", "call", "--strike", "10", "--next-day", "40000", "--out", &sf]);
    let day = read(&sf)["day"].as_i64().unwrap();
    let last = (day - 2_500).to_string();
    let place = s(&h, "KpfOrderPlace");
    // A writer's order naming another's reserve: refused (step O3b). A holder's whose margin lacks the least: refused.
    let said = h.refused(&b, &["order", "place", "--lib-unchecked", "--series", &sf, "--reserve", &ra, "--market", &market, "--direction", "short", "--units", "10", "--price", "0.5", "--margin", "1", "--expiry", &last, "--anchor", &anchors[1], "--registry", &registry, "--script", &place]);
    assert!(said.contains("is not the order owner's reserve"), "{said}");
    let said = h.refused(&a, &["order", "place", "--lib-unchecked", "--series", &sf, "--reserve", &ra, "--market", &market, "--direction", "long", "--units", "10", "--price", "0.5", "--margin", "5.5", "--expiry", &last, "--anchor", &anchors[1], "--registry", &registry, "--script", &place]);
    assert!(said.contains("a least of 1 KAS a match") && said.contains("--margin 6 or more"), "{said}");
    // A's order behind its reserve, and B's in the position.
    let (d, said) = h.build(&a, &["order", "place", "--lib-unchecked", "--series", &sf, "--reserve", &ra, "--market", &market, "--direction", "long", "--units", "10", "--price", "0.5", "--margin", "6", "--expiry", &last, "--anchor", &anchors[1], "--registry", &registry, "--script", &place]);
    assert!(said.contains("the holder's order behind its reserve") && said.contains("the reserve is not spent"), "{said}");
    let long = h.obj(&d, "series-order-behind", 30_100);
    let (d, _) = h.build(&b, &["order", "place", "--lib-unchecked", "--series", &sf, "--market", &market, "--direction", "short", "--units", "10", "--price", "0.5", "--margin", "10", "--expiry", &last, "--anchor", &anchors[2], "--registry", &registry, "--script", &place]);
    let short = h.obj(&d, "series order", 30_200);
    let book = h.p("book");
    std::fs::create_dir_all(&book).unwrap();
    for f in [&long, &short] {
        std::fs::copy(f, format!("{book}/{}", std::path::Path::new(f).file_name().unwrap().to_string_lossy())).unwrap();
    }
    let shown = h.ok(&["book", "--series", &sf, "--dir", &book]);
    assert!(shown.contains("1 buying (holders), 1 selling (writers)") && shown.contains("the holder behind its reserve"), "{shown}");
    // The match: the 249 form, the reserve not spent.
    let (d, said) = h.build(&funder, &["order", "match", "--series", &sf, "--long", &long, "--short", &short, "--script", &s(&h, "KpfOrderMatchBehindOption")]);
    assert!(said.contains("5 KAS out of the holder's order into the writer's margin") && said.contains("behind its reserve") && said.contains("B (the writer) 15 KAS") && said.contains("the base of every bond 15 KAS (3 KAS a statement)"), "{said}");
    let pos = h.obj(&d, "option position", 30_600);
    assert_eq!(read(&pos)["amount"].as_u64(), Some(16 * KAS), "B's 15 and A's least");
    let state = s(&h, "KpfBiStateOptionBehind");
    // B withdraws at 9 the most above its floor; A disputes point 0; the end answers it RIGHT beside O1's companion.
    let (d, said) = h.build(&funder, &["position", "withdraw", "--position", &pos, "--side", "b", "--price", "9", "--t0", "31000", "--key", &b, "--script", &state]);
    assert!(said.contains("side B withdraws 9.75 KAS at 9 KAS") && said.contains("the bond 3 KAS"), "{said}");
    let stmt = h.obj(&d, "option statement", 31_010);
    // Undisputed it is applied by hand: the position goes on (docs/LIVE-61.md, finding 3: refused before, "the note to
    // the holder's reserve is not written").
    let (d, _) = h.build(&funder, &["statement", "apply", "--statement", &stmt, "--script", &s(&h, "KpfStmtApply")]);
    assert_eq!(read(&h.obj(&d, "option position", 31_700))["amount"].as_u64(), Some(16 * KAS - 975_000_000), "9.75 KAS out of B's margin");
    let (d, _) = h.build(&funder, &["statement", "dispute", "--lib-unchecked", "--registry-unchecked", "--statement", &stmt, "--point", "0", "--key", &a, "--script", &s(&h, "KpfStmtDisputePoint")]);
    let q = h.obj(&d, "disputed option statement", 31_020);
    let (_, said) = h.build(&funder, &["statement", "answer", "--statement", &q, "--script", &s(&h, "KpfBiAnswerWithdrawOptionBehind"), "--risk-script", &s(&h, "KpfBiRiskOption")]);
    assert!(said.contains("the point 0 is RIGHT"), "{said}");
    // H3 (docs/DESIGN-H3-H4.md, 2): the writer's side handed to C, who reads the reserve it would face; the holder's, behind,
    // not; and the option closed by both, the note applied to A's reserve.
    let c = h.key("c");
    let hand = s(&h, "KpfBiHandOver");
    let args = |side: &'static str, more: &[&str]| -> Vec<String> { [&["position", "hand-over", "--position", &pos, "--side", side, "--to", &c, "--price", "3", "--key", &b, "--key", &c, "--daa", "31000", "--script", &hand][..], more].concat().iter().map(|x| x.to_string()).collect() };
    let v = args("b", &["--reserve", &ra]);
    let (d, said) = h.build(&funder, &v.iter().map(String::as_str).collect::<Vec<_>>());
    assert!(said.contains("side B to") && said.contains("which pays the leaver"), "{said}");
    let sold = h.obj(&d, "option position", 31_100);
    assert_eq!(read(&sold)["amount"].as_u64(), Some(16 * KAS));
    assert_ne!(read(&sold)["option"], read(&pos)["option"]);
    let v = args("a", &["--reserve", &ra]);
    let said = h.refused(&funder, &v.iter().map(String::as_str).collect::<Vec<_>>());
    assert!(said.contains("is behind its reserve: that side is not sold"), "{said}");
    let both = s(&h, "KpfBiCloseBothBehind");
    let said = h.refused(&funder, &["position", "close", "--both", "--position", &pos, "--to-b", "15.9", "--key", &a, "--key", &b, "--script", &both]);
    assert!(said.contains("--to-b is 15.8 KAS at the most"), "{said}");
    let (d, said) = h.build(&funder, &["position", "close", "--both", "--position", &pos, "--to-b", "12", "--key", &a, "--key", &b, "--script", &both]);
    assert!(said.contains("side B (") && said.contains("is paid 12 KAS, and a note brings side A's reserve 4 KAS"), "{said}");
    let note = h.obj(&d, "either-note", 31_200);
    let (_, said) = h.build(&funder, &["reserve", "apply-note", "--note", &note, "--reserve", &ra, "--script", &s(&h, "KpfResApplyLeftBilateral")]);
    assert!(said.contains("the reserve pays 0 KAS") && said.contains("takes in 3.8 KAS"), "{said}");
    // The holder behind takes nothing out.
    let said = h.refused(&funder, &["position", "withdraw", "--position", &pos, "--side", "a", "--amount", "1", "--price", "9", "--t0", "31000", "--key", &a, "--script", &state]);
    assert!(said.contains("the writer alone withdraws"), "{said}");
    // At the day A closes at 11: a note of 11 KAS to A's reserve, 5 KAS to B; applied; the note into A's reserve.
    let t0 = day.to_string();
    let (d, said) = h.build(&funder, &["position", "close", "--position", &pos, "--side", "a", "--price", "11", "--t0", &t0, "--key", &a, "--script", &state]);
    assert!(said.contains("the close at 11 KAS: 11 KAS in a note to the holder's reserve, 5 KAS to"), "{said}");
    let stmt = h.obj(&d, "option statement", day as u64 + 10);
    let (d, said) = h.build(&funder, &["statement", "apply", "--statement", &stmt, "--script", &s(&h, "KpfStmtApply")]);
    assert!(said.contains("the position ends") && said.contains("reserve apply-note"), "{said}");
    let note = h.obj(&d, "either-note", day as u64 + 20);
    let (_, said) = h.build(&funder, &["reserve", "apply-note", "--note", &note, "--reserve", &ra, "--script", &s(&h, "KpfResApplyLeftBilateral")]);
    assert!(said.contains("the reserve pays 0 KAS") && said.contains("takes in 10.8 KAS"), "{said}");
    // A holder's order that holds more than its premium and its least: the rest goes back to its owner at output 0, and
    // the position's file names the output that holds it (docs/LIVE-61.md, finding 1: it named output 0).
    let (d, _) = h.build(&a, &["order", "place", "--lib-unchecked", "--series", &sf, "--reserve", &ra, "--market", &market, "--direction", "long", "--units", "10", "--price", "0.5", "--margin", "8", "--expiry", &last, "--anchor", &anchors[3], "--registry", &registry, "--script", &place]);
    let more = h.obj(&d, "series-order-behind", 30_100);
    let (d, _) = h.build(&funder, &["order", "match", "--series", &sf, "--long", &more, "--short", &short, "--script", &s(&h, "KpfOrderMatchBehindOption")]);
    let pos = read(&h.obj(&d, "option position", 30_600));
    assert_eq!(pos["outpoint"]["index"].as_u64(), Some(1), "{pos}");
    assert_eq!(pos["amount"].as_u64(), Some(16 * KAS), "B's 15 and A's least, 2 KAS back to A");
    // A holder's order naming its reserve ended by its owner at any time, and by anyone at its expiry.
    let (d, _) = h.build(&a, &["order", "place", "--lib-unchecked", "--series", &sf, "--reserve", &ra, "--market", &market, "--direction", "long", "--units", "10", "--price", "0.5", "--margin", "6", "--expiry", &last, "--anchor", &anchors[3], "--registry", &registry, "--script", &place]);
    let other = h.obj(&d, "series-order-behind", 30_700);
    let end = ["KpfOrderMatchBehindOption", "KpfOrderEndHeldOption", "KpfOrderEndFirmOption"].map(|n| s(&h, n)).join(",");
    let (_, said) = h.build(&a, &["order", "cancel", "--order", &other, "--script", &end]);
    assert!(said.contains("a holder's order of the series' book naming reserve") && said.contains("ended by its owner: 6 KAS back to its owner"), "{said}");
    let (_, said) = h.build(&funder, &["order", "refund", "--order", &other, "--script", &end]);
    assert!(said.contains("ended by anyone at its expiry"), "{said}");
    let said = h.refused(&funder, &["order", "cancel", "--order", &other, "--script", &end]);
    assert!(said.contains("cancelled by its owner's key"), "{said}");
}

#[test]
fn an_option_with_the_writer_behind_its_reserve() {
    let mut h = H::new("o3b");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let genesis = h.p("committee.json");
    let (cd, _) = h.build(&funder, &["committee", "create", "--days", "--daa", "30000", "--out", &genesis]);
    let empty = h.obj(&cd, "committee", 30_000);
    let m = h.key("member0");
    let (cd, _) = h.build(&funder, &["member", "join", "--committee", &empty, "--genesis", &genesis, "--member", "0", "--amount", "5000", "--owner", &m]);
    let committee = h.obj(&cd, "committee", 30_010);
    let feed = h.p("feed.txt");
    std::fs::write(&feed, FEED).unwrap();
    let market = h.p("market.json");
    h.ok(&["market", "create", "--committee", &genesis, "--feed", &feed, "--out", &market]);
    let (lib, out) = h.build(&funder, &["library", "create", "--form", "bilateral", "--anchors", "6", "--no-copies"]);
    assert!(out.contains("132 scripts") && out.contains("KpfResTakeOption") && out.contains("KpfResApplyLeftOptionBilateral"), "{out}");
    let txs: Vec<String> = out.lines().filter_map(|l| l.strip_prefix("written: ")).filter(|f| f.ends_with("-tx.json")).map(String::from).collect();
    let (lib_tx, registry) = (txs[0].clone(), txs[1].clone());
    let anchors = h.objs(&lib, "bilateral-anchor", 30_050);
    let s = |h: &H, name: &str| h.obj(&lib, &format!("script-{name}"), 30_050);
    // B's reserve of 50 KAS.
    let (d, _) = h.build(&b, &["reserve", "open", "--form", "bilateral", "--market", &market, "--held", "50", "--lib", &lib_tx, "--anchor", &anchors[0], "--registry", &registry, "--script", &s(&h, "KpfResOpenBilateral")]);
    let rb = h.obj(&d, "either-reserve", 30_100);
    let sf = h.p("series.json");
    h.ok(&["series", "create", "--market", &market, "--kind", "call", "--strike", "10", "--next-day", "40000", "--out", &sf]);
    let day = read(&sf)["day"].as_i64().unwrap();
    let last = (day - 2_500).to_string();
    let place = s(&h, "KpfOrderPlace");
    // B's order behind its reserve, and A's facing a reserve.
    let (d, said) = h.build(&b, &["order", "place", "--lib-unchecked", "--series", &sf, "--reserve", &rb, "--market", &market, "--direction", "short", "--units", "10", "--price", "0.5", "--margin", "1", "--expiry", &last, "--anchor", &anchors[1], "--registry", &registry, "--script", &place]);
    assert!(said.contains("the writer's order behind its reserve") && said.contains("its reserve takes the call as it stands"), "{said}");
    let short = h.obj(&d, "series-order-behind", 30_100);
    let (d, _) = h.build(&a, &["order", "place", "--lib-unchecked", "--series", &sf, "--market", &market, "--direction", "long", "--takes-behind", "--units", "10", "--price", "0.5", "--margin", "5.2", "--expiry", &last, "--anchor", &anchors[2], "--registry", &registry, "--script", &place]);
    let long = h.obj(&d, "series order", 30_100);
    assert_eq!(read(&long)["state"].as_str().map(|x| x.contains("direction: 31")), Some(true), "the holder's order faces a reserve, marked");
    let book = h.p("book");
    std::fs::create_dir_all(&book).unwrap();
    for f in [&long, &short] {
        std::fs::copy(f, format!("{book}/{}", std::path::Path::new(f).file_name().unwrap().to_string_lossy())).unwrap();
    }
    let shown = h.ok(&["book", "--series", &sf, "--dir", &book]);
    assert!(shown.contains("1 buying (holders), 1 selling (writers)") && shown.contains("the writer behind its reserve"), "{shown}");
    // The match: the writer's reserve takes the call's row, the premium into it.
    let (d, said) = h.build(&funder, &["order", "match", "--series", &sf, "--long", &long, "--short", &short, "--reserve", &rb, "--script", &s(&h, "KpfOrderMatchBehindOption"), "--take-script", &s(&h, "KpfResTakeOption")]);
    assert!(said.contains("5 KAS out of the holder's order into the writer's reserve") && said.contains("its floors 5.25 KAS") && said.contains("A (the holder) in the position with 0.2 KAS") && said.contains("the base of every bond 15.75 KAS"), "{said}");
    let pos = h.obj(&d, "option position", 30_800);
    assert_eq!(read(&pos)["amount"].as_u64(), Some(12 * KAS / 10), "A's 0.2 and B's least");
    let rb = h.obj(&d, "either-reserve", 30_800);
    let state = s(&h, "KpfBiStateOptionBehind");
    // H3: the holder's side offered and taken facing B's reserve, and the option closed by both, its row out of the reserve.
    let c = h.key("c");
    let (d, said) = h.build(&a, &["offer", "place", "--position", &pos, "--price", "4", "--gift", "1", "--anchor", &anchors[4], "--registry", &registry, "--script", &s(&h, "KpfOfferPlaceBilateral"), "--daa", "30900"]);
    assert!(said.contains("offered: side A for 4 KAS"), "{said}");
    let offer = h.obj(&d, "offered side", 30_900);
    let genesis_tx = lib_tx.clone();
    let take = s(&h, "KpfOfferTakeBilateral");
    let base = ["offer", "take", "--offer", &offer, "--position", &pos, "--script", &take, "--daa", "31000", "--committee", &committee, "--lib", &genesis_tx, "--registry", &registry, "--price", "11", "--force"];
    let (d, said) = h.build(&c, &[&base[..], &["--reserve", &rb]].concat());
    assert!(said.contains("you HOLD 10 units of a call") && said.contains("THE PRICE ASKED: 4 KAS"), "{said}");
    assert_eq!(read(&h.obj(&d, "option position", 31_100))["amount"].as_u64(), Some(12 * KAS / 10));
    let both = s(&h, "KpfBiCloseBothBehind");
    let (d, said) = h.build(&funder, &["position", "close", "--both", "--position", &pos, "--to-a", "0.2", "--key", &a, "--key", &b, "--script", &both]);
    assert!(said.contains("is given up by this"), "{said}");
    let note = h.obj(&d, "written-note", 31_200);
    let (_, said) = h.build(&funder, &["reserve", "apply-note", "--note", &note, "--reserve", &rb, "--script", &s(&h, "KpfResApplyLeftOptionBilateral")]);
    assert!(said.contains("its floors 0 KAS"), "{said}");
    // A marks at 12: its gain of 20 asks the reserve more than the bond's other parts, so the reserve is shown.
    let said = h.refused(&funder, &["position", "withdraw", "--position", &pos, "--side", "a", "--price", "12", "--t0", "31000", "--key", &a, "--script", &state]);
    assert!(said.contains("shows the writer's reserve"), "{said}");
    let said = h.refused(&funder, &["position", "withdraw", "--position", &pos, "--side", "b", "--price", "12", "--t0", "31000", "--key", &b, "--script", &state]);
    assert!(said.contains("the holder alone marks"), "{said}");
    let (d, said) = h.build(&funder, &["position", "withdraw", "--position", &pos, "--side", "a", "--price", "12", "--t0", "31000", "--reserve", &rb, "--key", &a, "--script", &state]);
    assert!(said.contains("its gain of 20 KAS moves out of the writer's reserve") && said.contains("the bond 4 KAS"), "{said}");
    let stmt = h.obj(&d, "option statement", 31_010);
    let rb = h.obj(&d, "either-reserve", 31_010);
    let (d, said) = h.build(&funder, &["statement", "apply", "--statement", &stmt, "--reserve", &rb, "--script", &s(&h, "KpfBiApplyWithdrawOptionBehind")]);
    assert!(said.contains("applied: the holder's margin 20.2 KAS, the leg entered again at 12 KAS") && said.contains("the writer's reserve holds 35 KAS, its floors 6.25 KAS"), "{said}");
    let pos = h.obj(&d, "option position", 31_700);
    let rb = h.obj(&d, "either-reserve", 31_700);
    // At the day A closes at 13: a note asking B's reserve 10 KAS, A paid its margin of 20.2.
    let t0 = day.to_string();
    let (d, said) = h.build(&funder, &["position", "close", "--position", &pos, "--side", "a", "--price", "13", "--t0", &t0, "--key", &a, "--script", &state]);
    assert!(said.contains("a note of 1 KAS to the writer's reserve asking it 10 KAS for the holder") && said.contains("20.2 KAS to"), "{said}");
    let stmt = h.obj(&d, "option statement", day as u64 + 10);
    let (d, said) = h.build(&funder, &["statement", "apply", "--statement", &stmt, "--script", &s(&h, "KpfStmtApply")]);
    assert!(said.contains("the position ends"), "{said}");
    let note = h.obj(&d, "written-note", day as u64 + 20);
    let (_, said) = h.build(&funder, &["reserve", "apply-note", "--note", &note, "--reserve", &rb, "--script", &s(&h, "KpfResApplyLeftOptionBilateral")]);
    assert!(said.contains("10 KAS paid to the holder's key") && said.contains("its floors 0 KAS"), "{said}");
    // A writer's order naming its reserve ends firm: its reserve shown and a copy of the take beside.
    let (d, _) = h.build(&b, &["order", "place", "--lib-unchecked", "--series", &sf, "--reserve", &rb, "--market", &market, "--direction", "short", "--units", "10", "--price", "0.5", "--margin", "1", "--expiry", &last, "--anchor", &anchors[3], "--registry", &registry, "--script", &place]);
    let other = h.obj(&d, "series-order-behind", 32_000);
    let end = ["KpfOrderMatchBehindOption", "KpfOrderEndHeldOption", "KpfOrderEndFirmOption"].map(|n| s(&h, n)).join(",");
    let said = h.refused(&b, &["order", "cancel", "--order", &other, "--script", &end]);
    assert!(said.contains("its end is firm"), "{said}");
    let (_, said) = h.build(&b, &["order", "cancel", "--order", &other, "--reserve", &rb, "--script", &end, "--take-script", &s(&h, "KpfResTakeOption")]);
    assert!(said.contains("ended by its owner, firm") && said.contains("from DAA 33200"), "{said}");
}
/// Step O3c (docs/DESIGN-OPTIONS.md, "As built, O3c", decisions 107 to 109): `buy --series` facing B's writer's order
/// behind its reserve (10 calls at K 10 for 0.5 a unit; it landed at 30,100, its rest ends at 30,700), the book's folder
/// holding the order and the reserve. Before its rest's end, with no volatility given, with the log's line of another
/// sampling or two hours old: passed over, said, A's order resting. At the market's 10, hours before the day at 67.6 % a
/// year, its value is below its premium: passed over. At 10.6 its worth exercised alone is 0.1 KAS a unit above the
/// premium: taken, A's order placed facing a reserve (direction 31), its match waiting for its landing; once landed, the
/// match the buy names (`KpfOrderMatchBehindOption.write` beside the take).
#[test]
fn a_buy_takes_a_writers_order_behind_its_reserve_below_its_value() {
    let mut h = H::new("o3c-buy");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let genesis = h.p("committee.json");
    h.build(&funder, &["committee", "create", "--days", "--daa", "30000", "--out", &genesis]);
    let feed = h.p("feed.txt");
    std::fs::write(&feed, FEED).unwrap();
    let market = h.p("market.json");
    h.ok(&["market", "create", "--committee", &genesis, "--feed", &feed, "--out", &market]);
    let (lib, out) = h.build(&funder, &["library", "create", "--form", "bilateral", "--anchors", "4", "--no-copies"]);
    assert!(out.contains("132 scripts"), "{out}");
    let txs: Vec<String> = out.lines().filter_map(|l| l.strip_prefix("written: ")).filter(|f| f.ends_with("-tx.json")).map(String::from).collect();
    let (lib_tx, registry) = (txs[0].clone(), txs[1].clone());
    let anchors = h.objs(&lib, "bilateral-anchor", 30_050);
    let s = |h: &H, name: &str| h.obj(&lib, &format!("script-{name}"), 30_050);
    let (d, _) = h.build(&b, &["reserve", "open", "--form", "bilateral", "--market", &market, "--held", "50", "--lib", &lib_tx, "--anchor", &anchors[0], "--registry", &registry, "--script", &s(&h, "KpfResOpenBilateral")]);
    let rb = h.obj(&d, "either-reserve", 30_100);
    let sf = h.p("series.json");
    h.ok(&["series", "create", "--market", &market, "--kind", "call", "--strike", "10", "--next-day", "40000", "--out", &sf]);
    let day = read(&sf)["day"].as_i64().unwrap();
    let last = (day - 2_500).to_string();
    let place = s(&h, "KpfOrderPlace");
    let (d, _) = h.build(&b, &["order", "place", "--lib-unchecked", "--series", &sf, "--reserve", &rb, "--market", &market, "--direction", "short", "--units", "10", "--price", "0.5", "--margin", "1", "--expiry", &last, "--anchor", &anchors[1], "--registry", &registry, "--script", &place]);
    let short = h.obj(&d, "series-order-behind", 30_100);
    let book = h.p("book");
    std::fs::create_dir_all(&book).unwrap();
    for f in [&short, &rb] {
        std::fs::copy(f, format!("{book}/{}", std::path::Path::new(f).file_name().unwrap().to_string_lossy())).unwrap();
    }
    let line = |tick: i64, sample: i64| json!({"market": "m", "t": 1_700_000_000_000u64, "tick": tick, "window": 86_400, "returns": 288, "gaps": 0, "span": 86_400.0, "sigmaYear": 0.676, "sigmaDay": 0.0354, "sigmaGrid": 0.0004, "sample": sample, "grid": false}).to_string();
    let vol = h.p("vol.jsonl");
    std::fs::write(&vol, format!("{}\n", line(30_900, 300))).unwrap();
    let feed_at = |h: &H, name: &str, p: &str| {
        let f = h.p(name);
        std::fs::write(&f, format!("{}\n", json!({"tick": 30_900, "t": 1_700_000_000_000u64, "p": p.parse::<f64>().unwrap()}))).unwrap();
        f
    };
    let (f10, f106) = (feed_at(&h, "m10.jsonl", "10"), feed_at(&h, "m106.jsonl", "10.6"));
    let take = s(&h, "KpfResTakeOption");
    let buy = |h: &mut H, daa: &str, feed: &str, vol: Option<&str>| -> (String, String) {
        let mut args = vec!["buy", "--lib-unchecked", "--series", &sf, "--market", &market, "--dir", &book, "--units", "10", "--price", "0.5", "--margin", "5.2", "--expiry", &last, "--anchor", &anchors[2], "--registry", &registry, "--script", &place, "--feed-log", feed, "--daa", daa, "--take-script", &take];
        if let Some(v) = vol {
            args.extend(["--vol-log", v]);
        }
        h.build(&a, &args)
    };
    let (_, said) = buy(&mut h, "30500", &f106, Some(&vol));
    assert!(said.contains("passed over: the writer's order") && said.contains("it rests until DAA 30700") && said.contains("the order rests"), "{said}");
    let (_, said) = buy(&mut h, "31000", &f106, None);
    assert!(said.contains("passed over:") && said.contains("no volatility of its market is given"), "{said}");
    let minute = h.p("vol-60.jsonl");
    std::fs::write(&minute, format!("{}\n", line(30_900, 60))).unwrap();
    let (_, said) = buy(&mut h, "31000", &f106, Some(&minute));
    assert!(said.contains("passed over:") && said.contains("sampled at 60 s") && said.contains("the five-minute sampling"), "{said}");
    let (_, said) = buy(&mut h, "103000", &f106, Some(&vol));
    assert!(said.contains("passed over:") && said.contains("two hours"), "{said}");
    let (_, said) = buy(&mut h, "31000", &f10, Some(&vol));
    assert!(said.contains("passed over:") && said.contains("its premium is not below that value by more than 0.1 KAS for 10 units") && said.contains("the order rests"), "{said}");
    let (d, said) = buy(&mut h, "31000", &f106, Some(&vol));
    assert!(said.contains("taken: the writer's order") && said.contains("below it by 1") && said.contains("the match waits for your order's landing") && said.contains("--node URL` (the copies of the match and of the take found at the node)") && !said.contains("--take-script FILE"), "{said}");
    let long = h.obj(&d, "series order", 31_100);
    assert_eq!(read(&long)["state"].as_str().map(|x| x.contains("direction: 31")), Some(true), "the buy's order faces a reserve");
    // Once landed, the match the buy names.
    let (_, said) = h.build(&funder, &["order", "match", "--series", &sf, "--long", &long, "--short", &short, "--reserve", &rb, "--script", &s(&h, "KpfOrderMatchBehindOption"), "--take-script", &take]);
    assert!(said.contains("5 KAS out of the holder's order into the writer's reserve") && said.contains("A (the holder) in the position with 0.2 KAS"), "{said}");
}

/// Live run 54, its second finding: a writer behind its reserve that wants more room adds to that reserve (`reserve
/// deposit`, `KpfBackedDeposit`, one of the library's shared scripts), not by opening another. B's reserve of 1 KAS
/// does not take its writer's order of 12 calls at K 10 (a WARNING at its placing; the match of 10 refused). With the
/// order resting on it B adds 49 KAS (A's key refused: the owner alone), its id as it was; the match then takes 10 with
/// the reserve as the addition wrote it, the premium into it, 2 units resting. A second addition after the take leaves
/// the call's row and the floors as they were, and the rest's firm end counts from the reserve's new landing (an
/// addition ends no order sooner). `position deposit` of B's side, behind, points to `reserve deposit`.
#[test]
fn a_writers_reserve_is_added_to_by_its_owner() {
    let mut h = H::new("o3-deposit");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let genesis = h.p("committee.json");
    h.build(&funder, &["committee", "create", "--days", "--daa", "30000", "--out", &genesis]);
    let feed = h.p("feed.txt");
    std::fs::write(&feed, FEED).unwrap();
    let market = h.p("market.json");
    h.ok(&["market", "create", "--committee", &genesis, "--feed", &feed, "--out", &market]);
    let (lib, out) = h.build(&funder, &["library", "create", "--form", "bilateral", "--anchors", "4", "--no-copies"]);
    assert!(out.contains("132 scripts") && out.contains("KpfBackedDeposit"), "{out}");
    let txs: Vec<String> = out.lines().filter_map(|l| l.strip_prefix("written: ")).filter(|f| f.ends_with("-tx.json")).map(String::from).collect();
    let (lib_tx, registry) = (txs[0].clone(), txs[1].clone());
    let anchors = h.objs(&lib, "bilateral-anchor", 30_050);
    let s = |h: &H, name: &str| h.obj(&lib, &format!("script-{name}"), 30_050);
    let (d, _) = h.build(&b, &["reserve", "open", "--form", "bilateral", "--market", &market, "--held", "1", "--lib", &lib_tx, "--anchor", &anchors[0], "--registry", &registry, "--script", &s(&h, "KpfResOpenBilateral")]);
    let rb = h.obj(&d, "either-reserve", 30_050);
    let sf = h.p("series.json");
    h.ok(&["series", "create", "--market", &market, "--kind", "call", "--strike", "10", "--next-day", "40000", "--out", &sf]);
    let day = read(&sf)["day"].as_i64().unwrap();
    let last = (day - 2_500).to_string();
    let place = s(&h, "KpfOrderPlace");
    let (d, said) = h.build(&b, &["order", "place", "--lib-unchecked", "--series", &sf, "--reserve", &rb, "--market", &market, "--direction", "short", "--units", "12", "--price", "0.5", "--margin", "2", "--expiry", &last, "--anchor", &anchors[1], "--registry", &registry, "--script", &place]);
    assert!(said.contains("WARNING: its reserve does not take the whole order as it stands") && said.contains("coins added to the reserve"), "{said}");
    let short = h.obj(&d, "series-order-behind", 30_100);
    let (d, _) = h.build(&a, &["order", "place", "--lib-unchecked", "--series", &sf, "--market", &market, "--direction", "long", "--takes-behind", "--units", "10", "--price", "0.5", "--margin", "5.2", "--expiry", &last, "--anchor", &anchors[2], "--registry", &registry, "--script", &place]);
    let long = h.obj(&d, "series order", 30_100);
    let (mscript, take) = (s(&h, "KpfOrderMatchBehindOption"), s(&h, "KpfResTakeOption"));
    let said = h.refused(&funder, &["order", "match", "--series", &sf, "--long", &long, "--short", &short, "--reserve", &rb, "--script", &mscript, "--take-script", &take]);
    assert!(said.contains("the reserve does not take the option"), "{said}");
    // B adds 49 KAS with its order resting on the reserve; A's key adds nothing to B's reserve.
    let add = s(&h, "KpfBackedDeposit");
    let said = h.refused(&a, &["reserve", "deposit", "--lib-unchecked", "--registry-unchecked", "--reserve", &rb, "--amount", "49", "--script", &add]);
    assert!(said.contains("by its owner alone"), "{said}");
    let said = h.refused(&b, &["reserve", "deposit", "--lib-unchecked", "--registry-unchecked", "--reserve", &rb, "--amount", "0.1", "--script", &add]);
    assert!(said.contains("0.2 KAS at the least"), "{said}");
    let (d, said) = h.build(&b, &["reserve", "deposit", "--lib-unchecked", "--registry-unchecked", "--reserve", &rb, "--amount", "49", "--script", &add]);
    assert!(said.contains("the owner adds 49 KAS; the reserve holds 50 KAS") && said.contains("KpfBackedDeposit"), "{said}");
    let rb2 = h.obj(&d, "either-reserve", 30_150);
    assert_eq!((read(&rb2)["sid"].clone(), read(&rb2)["held"].as_u64()), (read(&rb)["sid"].clone(), Some(50 * KAS)), "the same reserve, 49 KAS more");
    let add = h.obj(&d, "script-KpfBackedDeposit", 30_150);
    // The match takes the order with the reserve the addition wrote.
    let (d, said) = h.build(&funder, &["order", "match", "--series", &sf, "--long", &long, "--short", &short, "--reserve", &rb2, "--script", &mscript, "--take-script", &take]);
    assert!(said.contains("5 KAS out of the holder's order into the writer's reserve") && said.contains("its floors 5.25 KAS"), "{said}");
    let rb3 = h.obj(&d, "either-reserve", 30_800);
    let rest = h.obj(&d, "series-order-behind", 30_800);
    let pos = h.obj(&d, "option position", 30_800);
    let (mscript, take) = (h.obj(&d, "script-KpfOrderMatchBehindOption", 30_800), h.obj(&d, "script-KpfResTakeOption", 30_800));
    let before = h.ok(&["show", "--object", &rb3]);
    // A second addition: the call's row and the floors as they were; the rest's firm end from the new landing.
    let (d, said) = h.build(&b, &["reserve", "deposit", "--lib-unchecked", "--registry-unchecked", "--reserve", &rb3, "--amount", "10", "--script", &add]);
    assert!(said.contains("the reserve holds 65 KAS"), "{said}");
    let rb4 = h.obj(&d, "either-reserve", 32_100);
    let after = h.ok(&["show", "--object", &rb4]);
    let kept = |x: &str| x.lines().filter(|l| l.starts_with("  row ") || l.starts_with("its rows require")).map(String::from).chain(x.lines().filter_map(|l| l.strip_prefix("its floors: ")).map(|l| l.split(';').next().unwrap_or("").to_string())).collect::<Vec<_>>();
    assert!(!kept(&before).is_empty() && kept(&before) == kept(&after), "the rows and floors as they were:\n{before}\n{after}");
    let (_, said) = h.build(&b, &["order", "cancel", "--order", &rest, "--reserve", &rb4, "--script", &format!("{mscript},{}", s(&h, "KpfOrderEndFirmOption")), "--take-script", &take]);
    assert!(said.contains("ended by its owner, firm") && said.contains("from DAA 32140"), "{said}");
    // A side behind its reserve keeps nothing in the position: its addition is the reserve's.
    let said = h.refused(&b, &["position", "deposit", "--lib-unchecked", "--registry-unchecked", "--position", &pos, "--side", "b", "--amount", "1"]);
    assert!(said.contains("reserve deposit --reserve R.json --amount KAS"), "{said}");
}

fn read(f: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap()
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
impl H {
    fn new(tag: &str) -> H {
        let dir = std::env::temp_dir().join(format!("kpf-options-behind-{tag}-{}", std::process::id()));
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
        format!("{err}{out}")
    }
    fn key(&self, name: &str) -> String {
        let path = self.p(&format!("{name}.key.json"));
        self.ok(&["key", "create", "--out", &path]);
        path
    }
    fn funding_at(&mut self, kas: u64, daa: u64) -> String {
        self.n += 1;
        let txid = format!("{:064x}", 0xb3a_0000u64 + self.n as u64);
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
