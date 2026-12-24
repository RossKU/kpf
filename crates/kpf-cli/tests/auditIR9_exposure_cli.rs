//! Review IR9 of the exposure rule at the command line, as corrected (docs/RESEARCH-RESERVE-EXPOSURE.md, "As built, the
//! corrections of review IR9"). Each test shows the loop's taker (`executor run`, job `take`, on by default) or a command
//! doing what the review asked. From files, with no node, as `exposure_cli.rs` runs them.
//!
//! - `ir9_1_*`: an order behind a reserve is firm at the command line: `order cancel` refused before 1,200 DAA after it
//!   landed, built at it with its reserve written again as it was; a counter margin above the maintenance refused at
//!   `order place`.
//! - `ir9_2_*`: the four kinds the loop passed over are taken: an order with a fee (one book a market); a market of the reserve's it holds no
//!   feed of is named, and taken once a feed is given; an order taken whole only, above the budget at its limit, taken
//!   short of its limit; `ir2_3`'s P4 taken, not only traded at the market.
//! - `ir9_3_*`: `order match` of an order whose take needs a sompi brought into the reserve: refused with the amount,
//!   built with `--add-max`; the loop takes the same order at a price that needs nothing brought.
//! - `ir9_4_*`: the loop's crossing order, placed 100 DAA before the rest's end, is cancelled the round the market moves
//!   through the reserve's limit.
//! - `ir9_5_*`: a reading 30,100 DAA old is refused as the market's present; a fresh one is judged.
//! - `ir9_6_*`: one budget for all the loop's takes, beyond the coins its disputes may ask; the match sent again 20 DAA
//!   on; the position taken closed at the next time of the grid.

use std::path::PathBuf;
use std::process::Command;

use serde_json::{json, Value};

const KAS: u64 = 100_000_000;

/// B's reserve R facing A: B behind R short 10 at 10, A long in the position with 20 KAS; the position, R after its take
/// (both landed at 30,900), and the files of the world. (As `exposure_cli.rs`.)
fn facing(h: &mut H, lib: &Lib, market: &str, b: &str, a: &str, funder: &str) -> (String, String, String) {
    facing_at(h, lib, market, b, a, funder, "10", "10", "300", [0, 1, 2])
}

/// The same of `units` at `price`, R holding `held`, through the anchors `k`.
#[allow(clippy::too_many_arguments)]
fn facing_at(h: &mut H, lib: &Lib, market: &str, b: &str, a: &str, funder: &str, units: &str, price: &str, held: &str, k: [usize; 3]) -> (String, String, String) {
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (d, _) = h.build(b, &["reserve", "open", "--form", "bilateral", "--market", market, "--held", held, "--lib", &lib.genesis, "--anchor", &lib.anchors[k[0]], "--registry", &lib.registry, "--script", &s(h, "KpfResOpenBilateral")]);
    let r = h.obj(&d, "either-reserve", 30_100);
    let (d, _) = h.build(b, &["order", "place", "--lib-unchecked", "--reserve", &r, "--direction", "short", "--market", market, "--units", units, "--price", price, "--anchor", &lib.anchors[k[1]], "--registry", &lib.registry, "--script", &s(h, "KpfOrderPlace")]);
    let short = h.obj(&d, "either-order", 30_200);
    let (d, _) = h.build(a, &["order", "place", "--takes-behind", "--margin", "20", "--direction", "long", "--market", market, "--units", units, "--price", price, "--anchor", &lib.anchors[k[2]], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &s(h, "KpfOrderPlace")]);
    let long = h.obj(&d, "either-order", 30_200);
    let takes = h.objs(&lib.dir, "script-KpfResTakeLeg", 30_050);
    let (d, out) = h.build(funder, &["order", "match", "--long", &long, "--short", &short, "--reserve", &r, "--take", &takes[0], "--script", &s(h, "KpfOrderMatchBehind")]);
    assert!(out.contains("takeable from DAA 30800"), "the match's lock time: {out}");
    let pos = h.obj(&d, "either-position", 30_900);
    let r2 = h.obj(&d, "either-reserve", 30_900);
    (r, pos, r2)
}

/// `f` copied into the loop's folder `dir`, landed at `daa`.
fn into(dir: &str, f: &str, daa: u64) -> String {
    let mut v = read(f);
    v["daa"] = json!(daa);
    let p = format!("{dir}/{}", PathBuf::from(f).file_name().unwrap().to_string_lossy());
    std::fs::write(&p, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    p
}

/// A folder of the loop holding A's position, R and the orders given (landed at 31,000).
fn folder(h: &H, name: &str, pos: &str, r2: &str, orders: &[&str]) -> String {
    let w = h.p(name);
    std::fs::create_dir_all(&w).unwrap();
    into(&w, pos, 30_900);
    into(&w, r2, 30_900);
    for o in orders {
        into(&w, o, 31_000);
    }
    w
}

/// One round of A's own loop (`--keys`): its default jobs, the taker among them.
#[allow(clippy::too_many_arguments)]
fn round(h: &H, lib: &Lib, a: &str, funder: &str, coins: &str, feed_arg: &str, w: &str, daa: &str, extra: &[&str]) -> String {
    let mut v = vec!["executor", "run", "--dir", w, "--keys", a, "--key", a, "--bond-max", "100", "--scripts", &lib.dir, "--daa", daa, "--rounds", "1", "--funder", funder, "--funding", coins, "--out-dir", w, "--feed-log", feed_arg, "--anchor", &lib.anchors[11], "--registry", &lib.registry];
    v.extend(extra);
    h.ok(&v)
}

fn feed_line(tick: u64, p: u64) -> String {
    format!("{}\n", json!({"tick": tick, "t": 1_700_000_000_000u64 + tick * 100, "p": p}))
}

/// What the round sent, of `kind`, in its dry run; the dry run then cleared.
fn sent(h: &H, w: &str, kind: &str, daa: u64) -> Vec<String> {
    let d = format!("{w}/dry-run");
    let v = h.objs_if(&d, kind);
    for f in &v {
        into(w, f, daa);
    }
    let _ = std::fs::remove_dir_all(&d);
    v.iter().map(|f| format!("{w}/{}", PathBuf::from(f).file_name().unwrap().to_string_lossy())).collect()
}

// ---------------------------------------------------------------- IR9-1: the firm order at the command line

/// B's order behind R lands at 31,000. `order cancel --daa 32199` is refused (firm until 32,200, 1,200 DAA after it
/// landed); at 32,200 it is built, the reserve shown beside it and written again as it was. Without `--reserve` the
/// reserve's file beside the order's is found. A counter margin of 501 basis points, one above the maintenance, is
/// refused at `order place`; `show` says from when the order is firm no more.
#[test]
fn ir9_1_the_order_is_firm_at_the_command_line() {
    let mut h = H::new("ir9-firm");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (_, _, r2) = facing(&mut h, &lib, &market, &b, &a, &funder);
    let err = h.refused(&b, &["order", "place", "--lib-unchecked", "--reserve", &r2, "--direction", "long", "--market", &market, "--units", "10", "--price", "20", "--counter-margin-bps", "501", "--anchor", &lib.anchors[3], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlace")]);
    assert!(err.contains("at most 500 basis points of counter margin, the maintenance"), "{err}");
    let (d, out) = h.build(&b, &["order", "place", "--lib-unchecked", "--reserve", &r2, "--direction", "long", "--market", &market, "--units", "10", "--price", "20", "--anchor", &lib.anchors[3], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlace")]);
    assert!(out.contains("IT IS FIRM: you cannot cancel it, or change its price, until two minutes (1,200 DAA) after it lands"), "{out}");
    let o = h.obj(&d, "either-order", 31_000);
    let shown = h.ok(&["show", "--object", &o]);
    assert!(shown.contains("takeable by anyone from DAA 31600") && shown.contains("firm until DAA 32200"), "{shown}");
    // (Review IR10-1: in a copy of its book's match, beside a copy of the take.)
    let cs = format!("{},{}", s(&h, "KpfOrderMatchBehind"), s(&h, "KpfOrderEndFirmBehind"));
    let ct = s(&h, "KpfResTakeLeg");
    let err = h.refused(&b, &["order", "cancel", "--order", &o, "--reserve", &r2, "--script", &cs, "--take", &ct, "--daa", "32199"]);
    assert!(err.contains("the order is firm until DAA 32200") && err.contains("now is 32199"), "{err}");
    let (d, out) = h.build(&b, &["order", "cancel", "--order", &o, "--reserve", &r2, "--script", &cs, "--take", &ct, "--daa", "32200"]);
    assert!(out.contains("an order behind a reserve is firm") && out.contains("this one from DAA 32200") && out.contains("the order is cancelled"), "{out}");
    let again = h.obj(&d, "either-reserve", 32_210);
    assert_eq!(read(&again)["state"], read(&r2)["state"], "the reserve written again as it was");
    // (Its reserve's file found beside the order's.)
    let beside = h.p("beside");
    std::fs::create_dir_all(&beside).unwrap();
    let ob = into(&beside, &o, 31_000);
    into(&beside, &r2, 30_900);
    let (_, out) = h.build(&b, &["order", "cancel", "--order", &ob, "--script", &cs, "--take", &ct, "--daa", "32200"]);
    assert!(out.contains("the order is cancelled"), "{out}");
}

// ---------------------------------------------------------------- IR9-2: the four kinds taken

/// A faces B's reserve R (300 KAS; A long 10 at 10, R's side short). A's loop runs with its defaults (job `take`, a budget
/// of 100 KAS). Four orders of B behind R, each off the market, each in a folder of its own, are each judged:
///
/// 1. long 10 at 20 paying 1 bp a day: a crossing order carrying that fee turned (the reserve's order rests, its fee
///    written), and at the rest's end the match (`KpfOrderMatchBehind`, `KpfResTakeLeg`).
/// 2. long 10 at 20 on a second market of the same committee and terms: the loop names the reserve's market it holds no
///    feed of, and the order is not judged; given a feed of that market too, it is taken.
/// 3. on a book at 100 KAS a unit, long 12 at 200 taken whole only: its take at its limit asks 144 KAS of counter margin
///    and 240 of bond, beyond the budget; every match of it writes its limit (review IR20), so it is not taken, and said.
/// 4. `ir2_3`'s P4, long 1 at 1,900: at its limit beyond the budget too: not taken, and said (taken at 305.3125, short
///    of its limit, before review IR20).
#[test]
fn ir9_2_the_loop_takes_the_four_kinds() {
    let mut h = H::new("ir9-four");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    let market2 = h.market("market2.json", "feed2.txt", FEED2);
    let lib = h.lib(&funder, 12);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (_, pos, r2) = facing(&mut h, &lib, &market, &b, &a, &funder);
    let feed = h.p("feed.log");
    std::fs::write(&feed, feed_line(31_500, 10)).unwrap();
    let feed_arg = format!("{market}={feed}");
    let coins = h.funding_at(1_000, 30_000);

    // 1. An order paying 1 bp a day.
    let (d, _) = h.build(&b, &["order", "place", "--lib-unchecked", "--reserve", &r2, "--direction", "long", "--market", &market, "--units", "10", "--price", "20", "--fee-bps", "1", "--positions", "2", "--anchor", &lib.anchors[3], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlace")]);
    let fee_order = h.obj(&d, "either-order", 31_000);
    let w1 = folder(&h, "w1", &pos, &r2, &[&fee_order]);
    let out = round(&h, &lib, &a, &funder, &coins, &feed_arg, &w1, "31500", &[]);
    assert!(out.contains("with its fee number 1.00 bp a day (what its side pays; resting, it is written) is 100.0 % off the market's 10 KAS") && out.contains("your crossing order short 10 at 20 KAS is placed at its own limit, to take it"), "{out}");
    let mine = sent(&h, &w1, "either-order", 31_510);
    assert_eq!(mine.len(), 1, "{out}");
    let out = round(&h, &lib, &a, &funder, &coins, &feed_arg, &w1, "31600", &[]);
    assert!(out.contains("took: ") && out.contains("your side short 10 at 20 KAS against it, from DAA 31600"), "{out}");
    assert!(out.contains("KpfOrderMatchBehind"), "the match: {out}");
    assert_eq!(sent(&h, &w1, "either-position", 31_610).len(), 1, "{out}");
    println!("1. an order with a fee: taken at its limit, its own fee written");

    // 2. A second market of the same committee and terms, of which the loop holds no feed; then given one.
    let (d, _) = h.build(&b, &["order", "place", "--lib-unchecked", "--reserve", &r2, "--direction", "long", "--market", &market2, "--units", "10", "--price", "20", "--positions", "2", "--anchor", &lib.anchors[5], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlace")]);
    let other = h.obj(&d, "either-order", 31_000);
    let w2 = folder(&h, "w2", &pos, &r2, &[&other]);
    let out = round(&h, &lib, &a, &funder, &coins, &feed_arg, &w2, "31500", &[]);
    assert!(out.contains("which backs legs or rests orders on the market") && out.contains("of which your loop holds no feed"), "the market named: {out}");
    assert!(out.contains("is not judged: your loop holds no feed of its market") && !out.contains("your crossing order"), "{out}");
    let feed2 = h.p("feed2.log");
    std::fs::write(&feed2, feed_line(31_500, 10)).unwrap();
    let feed2_arg = format!("{market2}={feed2}");
    let out = round(&h, &lib, &a, &funder, &coins, &feed_arg, &w2, "31500", &["--feed-log", &feed2_arg]);
    assert!(out.contains("your crossing order short 10 at 20 KAS is placed at its own limit, to take it") && !out.contains("of which your loop holds no feed"), "{out}");
    println!("2. a market of the reserve's with no feed: named; with a feed, taken");

    // 3. Whole only, above the budget at its limit, on a book at 100 KAS a unit: not taken (review IR20-1 and IR20-3: every
    // match of it writes its limit, so no take short of it is placed), said.
    let (_, pos3, r3) = facing_at(&mut h, &lib, &market, &b, &a, &funder, "2", "100", "300", [7, 8, 9]);
    let (d, _) = h.build(&b, &["order", "place", "--lib-unchecked", "--reserve", &r3, "--direction", "long", "--market", &market, "--units", "12", "--price", "200", "--min-fill", "12", "--anchor", &lib.anchors[10], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlace")]);
    let whole = h.obj(&d, "either-order", 31_000);
    let feed100 = h.p("feed100.log");
    std::fs::write(&feed100, feed_line(31_500, 100)).unwrap();
    let feed100_arg = format!("{market}={feed100}");
    let w3 = folder(&h, "w3", &pos3, &r3, &[&whole]);
    let out = round(&h, &lib, &a, &funder, &coins, &feed100_arg, &w3, "31500", &[]);
    assert!(out.contains("is 100.0 % off the market's 100 KAS") && out.contains("not taken: what is left of --take-budget, 100 KAS") && out.contains("covers no take of it at its limit, the price every match of it writes") && !out.contains("your crossing order"), "{out}");
    println!("3. whole only above the budget at its limit: not taken, said");

    // 4. P4 at the default budget: at its limit, 1,900 KAS, its counter margin alone is 95 KAS and the bond of the close
    // beside it passes the budget: not taken, said (it was taken short of its limit, at 305.3125, before review IR20).
    let (d, _) = h.build(&b, &["order", "place", "--lib-unchecked", "--reserve", &r2, "--direction", "long", "--market", &market, "--units", "1", "--price", "1900", "--anchor", &lib.anchors[4], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlace")]);
    let p4 = h.obj(&d, "either-order", 31_000);
    let w4 = folder(&h, "w4", &pos, &r2, &[&p4]);
    let out = round(&h, &lib, &a, &funder, &coins, &feed_arg, &w4, "31500", &[]);
    assert!(out.contains("not taken: what is left of --take-budget, 100 KAS") && !out.contains("your crossing order"), "{out}");
    println!("4. P4 at the default budget: not taken at its limit, said");
}

// ---------------------------------------------------------------- IR9-3: the shortfall brought

/// R holds 100 KAS and A's floor of 5: 95 free. B's order long 1 at 1,900.0000002 KAS: its floor is a sompi more than R
/// holds free. `order match` of it with C's crossing order is refused, saying the sompi and `--add-max`; with
/// `--add-max 0.00000001` it is built, the sompi brought into R. A's loop takes no take short of its limit (review IR20:
/// every match of it writes its limit), and at its limit its default budget covers no take of it: said.
#[test]
fn ir9_3_the_shortfall_is_brought_or_needed_not() {
    let mut h = H::new("ir9-short");
    let (funder, a, b, c) = (h.key("funder"), h.key("a"), h.key("b"), h.key("c"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (_, pos, r2) = facing_at(&mut h, &lib, &market, &b, &a, &funder, "10", "10", "100", [0, 1, 2]);
    let (d, _) = h.build(&b, &["order", "place", "--lib-unchecked", "--reserve", &r2, "--direction", "long", "--market", &market, "--units", "1", "--price", "1900.0000002", "--anchor", &lib.anchors[3], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlace")]);
    let bo = h.obj(&d, "either-order", 31_000);
    let (d, _) = h.build(&c, &["order", "place", "--takes-behind", "--margin", "96", "--direction", "short", "--market", &market, "--units", "1", "--price", "1900.0000002", "--anchor", &lib.anchors[4], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &s(&h, "KpfOrderPlace")]);
    let co = h.obj(&d, "either-order", 31_000);
    let takes = h.objs(&lib.dir, "script-KpfResTakeLeg", 30_050);
    let ms = s(&h, "KpfOrderMatchBehind");
    let args = |extra: &[&str]| -> Vec<String> {
        let mut v: Vec<String> = ["order", "match", "--long", &bo, "--short", &co, "--reserve", &r2, "--take", &takes[0], "--script", &ms, "--daa", "31600"].iter().map(|x| x.to_string()).collect();
        v.extend(extra.iter().map(|x| x.to_string()));
        v
    };
    let v = args(&[]);
    let err = h.refused(&funder, &v.iter().map(String::as_str).collect::<Vec<_>>());
    assert!(err.contains("holds 0.00000001 KAS too little free for this take") && err.contains("--add-max 0.00000001"), "{err}");
    // (A stranger pays here: whose object it is is read first, `origin_cli.rs`.)
    let v = args(&["--add-max", "0.00000001"]);
    let err = h.refused(&funder, &v.iter().map(String::as_str).collect::<Vec<_>>());
    assert!(err.contains("give --lib GENESIS-tx.json"), "{err}");
    let v = args(&["--lib-unchecked", "--registry-unchecked", "--add-max", "0.00000001"]);
    let (d, out) = h.build(&funder, &v.iter().map(String::as_str).collect::<Vec<_>>());
    assert!(out.contains("the match brings 0.00000001 KAS into the reserve behind the order") && out.contains("a position of 249 bytes"), "{out}");
    let after = h.obj(&d, "either-reserve", 31_610);
    assert!(read(&after)["state"].as_str().unwrap_or("").contains("held: 10000000001"), "R holds the sompi brought: {}", read(&after)["state"]);
    // A's loop: the same order taken at a price whose floor R holds.
    let feed = h.p("feed.log");
    std::fs::write(&feed, feed_line(31_500, 10)).unwrap();
    let feed_arg = format!("{market}={feed}");
    let coins = h.funding_at(1_000, 30_000);
    let w = folder(&h, "w", &pos, &r2, &[&bo]);
    let out = round(&h, &lib, &a, &funder, &coins, &feed_arg, &w, "31500", &[]);
    assert!(out.contains("not taken: what is left of --take-budget") && out.contains("covers no take of it at its limit") && !out.contains("your crossing order"), "{out}");
    println!("an order a sompi short: `order match` brings the sompi with --add-max; the loop, at its limit, takes it not within its budget, and says so");
}

// ---------------------------------------------------------------- IR9-4: the crossing order taken off

/// B's order behind R, long 10 at 20, lands at 31,000 while A's feed reads 10. A's loop places its crossing order, short
/// 10 at 20, at 31,500, 100 DAA before the rest's end. The market moves to 25 at 31,550: at the round of 31,560 the loop
/// finds B's order no longer off the market and cancels its crossing order, all it holds back to A; it places none
/// again while the market stands there.
#[test]
fn ir9_4_the_crossing_order_is_cancelled_when_the_market_moves_through_it() {
    let mut h = H::new("ir9-moves");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (_, pos, r2) = facing(&mut h, &lib, &market, &b, &a, &funder);
    let (d, _) = h.build(&b, &["order", "place", "--lib-unchecked", "--reserve", &r2, "--direction", "long", "--market", &market, "--units", "10", "--price", "20", "--positions", "2", "--anchor", &lib.anchors[3], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlace")]);
    let off = h.obj(&d, "either-order", 31_000);
    let feed = h.p("feed.log");
    std::fs::write(&feed, feed_line(31_000, 10)).unwrap();
    let feed_arg = format!("{market}={feed}");
    let coins = h.funding_at(1_000, 30_000);
    let w = folder(&h, "w", &pos, &r2, &[&off]);
    let out = round(&h, &lib, &a, &funder, &coins, &feed_arg, &w, "31100", &[]);
    assert!(out.contains("your crossing order is placed from DAA 31500, 100 DAA before the rest's end at 31600") && !std::path::Path::new(&format!("{w}/dry-run")).exists(), "{out}");
    std::fs::write(&feed, feed_line(31_000, 10) + &feed_line(31_500, 10)).unwrap();
    let out = round(&h, &lib, &a, &funder, &coins, &feed_arg, &w, "31500", &[]);
    assert!(out.contains("your crossing order short 10 at 20 KAS is placed at its own limit, to take it, with 10 KAS of margin"), "{out}");
    let mine = sent(&h, &w, "either-order", 31_510);
    assert_eq!(mine.len(), 1);
    // The market moves through the reserve's limit.
    std::fs::write(&feed, feed_line(31_500, 10) + &feed_line(31_550, 25)).unwrap();
    let out = round(&h, &lib, &a, &funder, &coins, &feed_arg, &w, "31560", &[]);
    assert!(out.contains("take: your crossing order") && out.contains("is cancelled, all it holds back to its key: the reserve's order it aimed at is no longer worth taking at the market's 25 KAS (your feed at DAA 31550)"), "{out}");
    assert!(!out.contains("took:"), "no match: {out}");
    assert!(h.objs_if(&format!("{w}/dry-run"), "either-position").is_empty() && std::path::Path::new(&format!("{w}/dry-run")).exists(), "the cancel sent, no position: {out}");
    // (The cancel landed: A's crossing order is gone.)
    std::fs::remove_file(&mine[0]).unwrap();
    std::fs::remove_dir_all(format!("{w}/dry-run")).unwrap();
    let out = round(&h, &lib, &a, &funder, &coins, &feed_arg, &w, "31600", &[]);
    assert!(!out.contains("your crossing order") && !std::path::Path::new(&format!("{w}/dry-run")).exists(), "nothing placed again while the market stands at 25: {out}");
    println!("A's crossing order, placed 100 DAA before the rest's end, is cancelled the round the market moves to 25");
}

// ---------------------------------------------------------------- IR9-5: a stale reading refused

/// A's feed log's newest reading is of DAA 1,000, 30,100 DAA (50 minutes) before the round. The loop does not judge B's
/// order against it: it says the reading's age and the bound (150 DAA), and places nothing. With a reading of 31,050 the
/// order is judged.
#[test]
fn ir9_5_a_stale_reading_is_refused() {
    let mut h = H::new("ir9-stale");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (_, pos, r2) = facing(&mut h, &lib, &market, &b, &a, &funder);
    let (d, _) = h.build(&b, &["order", "place", "--lib-unchecked", "--reserve", &r2, "--direction", "long", "--market", &market, "--units", "10", "--price", "20", "--positions", "2", "--anchor", &lib.anchors[3], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlace")]);
    let off = h.obj(&d, "either-order", 31_000);
    let feed = h.p("feed.log");
    std::fs::write(&feed, feed_line(1_000, 10)).unwrap();
    let feed_arg = format!("{market}={feed}");
    let coins = h.funding_at(1_000, 30_000);
    let w = folder(&h, "w", &pos, &r2, &[&off]);
    let out = round(&h, &lib, &a, &funder, &coins, &feed_arg, &w, "31500", &[]);
    assert!(out.contains("is not judged: the newest reading of its market's feed is of DAA 1000, 30500 DAA old: the loop takes no reading older than 150 DAA as the market's present"), "{out}");
    assert!(!out.contains("your crossing order") && !std::path::Path::new(&format!("{w}/dry-run")).exists(), "nothing placed: {out}");
    std::fs::write(&feed, feed_line(1_000, 10) + &feed_line(31_400, 10)).unwrap();
    let out = round(&h, &lib, &a, &funder, &coins, &feed_arg, &w, "31500", &[]);
    assert!(out.contains("is 100.0 % off the market's 10 KAS (your feed at DAA 31400)") && out.contains("your crossing order short 10 at 20 KAS is placed"), "{out}");
}

// ---------------------------------------------------------------- IR9-6: one budget, the resend, the close

/// The loop's numbers. Two off-market orders of R, each long 10 at 20 (each a take of 10 KAS of counter margin and 20 of
/// bond): with `--take-budget 30` the first is taken and the second is not, the budget being one for all. A funder of
/// 120 KAS with `--bond-max 100` keeps the bond and fees of a dispute (100.03 KAS): its take is of the 19.97 left. The match sent at
/// 31,600 is not sent again at 31,610, and is at 31,620 (the reserve's quiet). The position the take made is closed at
/// the next time of the grid, by A's own statement.
#[test]
fn ir9_6_one_budget_the_resend_and_the_close() {
    let mut h = H::new("ir9-budget");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (_, pos, r2) = facing(&mut h, &lib, &market, &b, &a, &funder);
    let order = |h: &mut H, k: usize, positions: &str| -> String {
        let (d, _) = h.build(&b, &["order", "place", "--lib-unchecked", "--reserve", &r2, "--direction", "long", "--market", &market, "--units", "10", "--price", "20", "--positions", positions, "--anchor", &lib.anchors[k], "--registry", &lib.registry, "--script", &s(h, "KpfOrderPlace")]);
        h.obj(&d, "either-order", 31_000)
    };
    let (o1, o2) = (order(&mut h, 3, "2"), order(&mut h, 4, "3"));
    let feed = h.p("feed.log");
    std::fs::write(&feed, feed_line(31_500, 10)).unwrap();
    let feed_arg = format!("{market}={feed}");
    let coins = h.funding_at(1_000, 30_000);
    // One budget for both.
    let w = folder(&h, "w", &pos, &r2, &[&o1, &o2]);
    let out = round(&h, &lib, &a, &funder, &coins, &feed_arg, &w, "31500", &["--take-budget", "30"]);
    assert_eq!(out.matches("your crossing order short 10 at 20 KAS is placed at its own limit").count(), 1, "{out}");
    assert!(out.contains("it asks 30 KAS of --take-budget in all, 0 KAS left of it") && out.contains("not taken: what is left of --take-budget, 0 KAS (of 30 KAS"), "{out}");
    // The bonds kept: a funder of 120 KAS and --bond-max 100.
    let small = h.funding_at(120, 30_000);
    let wb = folder(&h, "wb", &pos, &r2, &[&o1]);
    let out = round(&h, &lib, &a, &funder, &small, &feed_arg, &wb, "31500", &[]);
    assert!(out.contains("your crossing order short 6.65666666 at 20 KAS is placed at its own limit") && out.contains("it asks 19.96999998 KAS of --take-budget in all"), "only what the disputes' coins leave (100.03 KAS kept of 120): {out}");
    // The resend and the close.
    let wt = folder(&h, "wt", &pos, &r2, &[&o1]);
    round(&h, &lib, &a, &funder, &coins, &feed_arg, &wt, "31500", &[]);
    assert_eq!(sent(&h, &wt, "either-order", 31_510).len(), 1);
    let out = round(&h, &lib, &a, &funder, &coins, &feed_arg, &wt, "31600", &[]);
    assert!(out.contains("took: "), "{out}");
    let _ = std::fs::remove_dir_all(format!("{wt}/dry-run"));
    let out = round(&h, &lib, &a, &funder, &coins, &feed_arg, &wt, "31610", &[]);
    assert!(out.contains("the match sent at DAA 31600 waits to land") && !out.contains("took: "), "{out}");
    let out = round(&h, &lib, &a, &funder, &coins, &feed_arg, &wt, "31620", &[]);
    assert!(out.contains("took: "), "sent again once the reserve's quiet passed: {out}");
    // (The reserve the match shows and writes again lands with it: its file is the folder's reserve from then on. Live
    // run 45: the match's position says its transaction spent R's output, so the loop moves R's old file to spent/.)
    for f in h.objs_if(&format!("{wt}/dry-run"), "either-reserve") {
        into(&wt, &f, 31_630);
    }
    let taken = sent(&h, &wt, "either-position", 31_630);
    assert_eq!(taken.len(), 1, "{out}");
    // (The match landed: B's order is spent.)
    std::fs::remove_file(format!("{wt}/{}", PathBuf::from(&o1).file_name().unwrap().to_string_lossy())).unwrap();
    std::fs::write(&feed, feed_line(31_700, 10)).unwrap();
    let out = round(&h, &lib, &a, &funder, &coins, &feed_arg, &wt, "31710", &[]);
    assert!(out.contains("take: the position your loop took: ") && out.contains("closed by that side's own key at its prices of DAA 31700"), "{out}");
    assert_eq!(h.objs_if(&format!("{wt}/dry-run"), "either-statement").len(), 1, "A's close stated: {out}");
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
    fn key(&self, name: &str) -> String {
        let path = self.p(&format!("{name}.key.json"));
        self.ok(&["key", "create", "--out", &path]);
        path
    }
    /// A market of the one committee (made once), of the feed definition `def`.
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
        let n = anchors.to_string();
        let (dir, out) = self.build(funder, &["library", "create", "--form", "bilateral", "--anchors", &n]);
        let txs: Vec<String> = out.lines().filter_map(|l| l.strip_prefix("written: ")).filter(|f| f.ends_with("-tx.json")).map(String::from).collect();
        let anchors_files = self.objs(&dir, "bilateral-anchor", 30_050);
        Lib { dir, genesis: txs[0].clone(), registry: txs[1].clone(), anchors: anchors_files }
    }
    fn funding_at(&mut self, kas: u64, daa: u64) -> String {
        self.n += 1;
        let txid = format!("{:064x}", 0xe19_0000u64 + self.n as u64);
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
    /// The files of `kind` in `dir`, none where `dir` is not there.
    fn objs_if(&self, dir: &str, kind: &str) -> Vec<String> {
        if !std::path::Path::new(dir).exists() {
            return vec![];
        }
        let want = format!("-{}.json", kind.replace(' ', "-"));
        std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).filter(|p| p.to_string_lossy().ends_with(&want)).map(|p| p.display().to_string()).collect()
    }
    fn obj(&self, dir: &str, kind: &str, daa: u64) -> String {
        self.objs(dir, kind, daa).first().unwrap_or_else(|| panic!("no {kind} in {dir}")).clone()
    }
}

fn read(f: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap()
}

const FEED: &str = "kpf feed definition v1\nquantity: example underlying\nunit: KAS per whole unit\nsources: median of three named public sources\ntime: the price at the DAA score t0, mapped to the accepting block's timestamp\nsessions: always open\n";
const FEED2: &str = "kpf feed definition v1\nquantity: a second example underlying\nunit: KAS per whole unit\nsources: median of three named public sources\ntime: the price at the DAA score t0, mapped to the accepting block's timestamp\nsessions: always open\n";
