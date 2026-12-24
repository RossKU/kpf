//! The commands of a position and of the reserve (`shard-*`, `acct-*`, `stated-*`, `statement end-by-note`), offline: every
//! transaction is a dry run on files, built and verified by the tool. One story: a clearing party opens a reserve, a
//! user opens a reserve-backed position against it and goes long, the price rises, the user's leg leaves by its statement
//! (disputed at its end and answered right on the way), the notes are applied and the reserve pays what the pot could
//! not; then the clearing party withdraws, and a withdrawal stated over a note that is not applied is ended.

use std::path::PathBuf;
use std::process::Command;

use serde_json::{json, Value};

// (Review T20's test of the command line: a file of its own, run as a part of this one, since every test file of
// this crate is listed in its Cargo.toml and the review adds none there.)

/// The book at the command line (docs 15.14, 15.16). A clearing party opens a bid for longs at 12; a user offers
/// its long of ten at 13 a unit; the book shows the ask and the bid; the user sells at once into the bid and is
/// paid its coins and what the leg gained at 12; the bid goes on with five units, and is spent.
#[test]
fn a_book_of_an_offer_and_a_bid_at_the_command_line() {
    let mut h = H::new("board");
    let funder = h.key("funder");
    let (me, exec, watch) = (h.key("me"), h.key("exec"), h.key("watch"));
    let committee_file = h.p("committee.json");
    h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &committee_file]);
    let feed = h.p("feed.txt");
    std::fs::write(&feed, FEED).unwrap();
    let market = h.p("market.json");
    h.ok(&["market", "create", "--committee", &committee_file, "--feed", &feed, "--out", &market]);
    let (lib_dir, _) = h.build(&funder, &["library", "create", "--copies", "1"]);
    let genesis = tx_file(&lib_dir);
    let (bd, _) = h.build(&funder, &["registry", "create", "--lib", &genesis, "--copies", "3"]);
    let (registry, anchors) = (tx_file(&bd), h.objs(&bd, "anchor", 33_060));
    let script = |h: &H, name: &str| h.obj(&lib_dir, &format!("script-{name}"), 33_050);
    let (d, out) = h.build(&exec, &["reserve", "open", "--lib", &genesis, "--anchor", &anchors[0], "--script", &script(&h, "KpfResOpen"), "--registry", &registry, "--market1", &market, "--held", "50", "--dispute-period", "600"]);
    let reserve0 = h.obj(&d, "reserve", 33_100);
    let seed = out.split("seed ").nth(1).and_then(|s| s.get(..64)).expect("the reserve's seed").to_string();
    let (d, _) = h.build(&me, &["position", "open", "--reserve", &reserve0, "--anchor", &anchors[1], "--script", &script(&h, "KpfBackedOpen"), "--registry", &registry, "--seed", &seed, "--market1", &market, "--key", &exec, "--a", &me, "--b", &exec, "--a-margin", "20", "--dispute-period", "600"]);
    let position0 = h.obj(&d, "reserve-backed position", 33_110);
    let coin = |h: &H, name: &str, daa: u64| -> String {
        let p = h.p(&format!("funding-{name}.json"));
        std::fs::write(&p, serde_json::to_string(&json!([{ "txid": format!("{:064x}", 0x5eed_9000u64 + daa), "index": 0, "amount": 100_000u64 * 100_000_000, "daa": daa }])).unwrap()).unwrap();
        p
    };
    let outd = h.p("out-entry");
    h.ok(&["leg", "open", "--position", &position0, "--reserve", &reserve0, "--seed", &seed, "--market", &market, "--direction", "long", "--units", "10", "--price", "10", "--more", "5", "--t0", "33150", "--script", &script(&h, "KpfBackedOpenLeg"), "--key", &exec, "--funder", &me, "--funding", &coin(&h, "entry", 33_155), "--out-dir", &outd]);
    let d = format!("{outd}/dry-run");
    let (entry, reserve1) = (h.obj(&d, "statement", 33_160), h.obj(&d, "reserve", 33_160));
    let (d, _) = h.build(&watch, &["statement", "apply", "--statement", &entry, "--script", &script(&h, "KpfStmtApply"), "--daa", "33300"]);
    let position1 = h.obj(&d, "reserve-backed position", 33_310);
    // The clearing party's bid: longs, fifteen units at 12, a hundred KAS in it.
    let (d, out) = h.build(&exec, &["bid", "place", "--reserve", &reserve1, "--market", &market, "--direction", "long", "--price", "12", "--units", "15", "--coins", "100", "--coins-a-unit", "3", "--anchor", &anchors[2], "--registry", &registry, "--script", &script(&h, "KpfBidPlace")]);
    assert!(out.contains("takes positions of one long leg"), "{out}");
    let bid = h.obj(&d, "bid", 40_000);
    // The user offers its long at 13 a unit: its coins, 25, and what the leg gained there, 30.
    let outd = h.p("out-offer");
    let out = h.ok(&["offer", "place", "--position", &position1, "--unit-price", "13", "--script", &script(&h, "KpfOfferPlace"), "--funder", &me, "--funding", &coin(&h, "offer", 50_000), "--out-dir", &outd]);
    assert!(out.contains("offered for 55 KAS"), "{out}");
    let d = format!("{outd}/dry-run");
    let (offered, note) = (h.obj(&d, "reserve-backed position", 50_010), h.obj(&d, "offer", 50_010));
    // The book: the files of one folder.
    let book = h.p("board");
    std::fs::create_dir_all(&book).unwrap();
    let put = |f: &str, name: &str| std::fs::copy(f, format!("{book}/{name}.json")).unwrap();
    put(&offered, "offered");
    put(&note, "note");
    put(&bid, "bid");
    let out = h.ok(&["book", "--dir", &book, "--reserve", &reserve1, "--market", &market]);
    let (asks, bids) = out.split_once("BIDS").expect("two sides");
    assert!(asks.contains("13 KAS") && asks.contains("10 unit(s)") && asks.contains("have the long"), "{out}");
    assert!(bids.contains("12 KAS") && bids.contains("15 unit(s)") && bids.contains("be out"), "{out}");
    // Beside an index of 12.5 KAS: the ask 4 % over it, the bid 4 % under, their middle at it.
    let out = h.ok(&["book", "--dir", &book, "--reserve", &reserve1, "--market", &market, "--price", "12.5"]);
    // (The index the book is of: the feed's definition, shown where it is the market's, refused where it is not.)
    let said = h.ok(&["book", "--dir", &book, "--reserve", &reserve1, "--market", &market, "--feed", &feed]);
    assert!(said.contains("HELD TO (the feed's definition") && said.contains(FEED.lines().next().unwrap()), "{said}");
    let other = h.p("other-feed.txt");
    std::fs::write(&other, format!("{FEED}x")).unwrap();
    let err = h.fail(&["book", "--dir", &book, "--reserve", &reserve1, "--market", &market, "--feed", &other]);
    assert!(err.contains("not the one this market hashes"), "{err}");
    assert!(out.contains("13 KAS  +4.00 %") && out.contains("12 KAS  -4.00 %"), "{out}");
    assert!(out.contains("INDEX 12.5 KAS: the best ask  +4.00 %, the best bid  -4.00 %, their middle  +0.00 %"), "{out}");
    // `buy` and `sell`, an order of units at a limit: nothing crosses 12.5; four units are bought at 13 (a part of
    // the offered ten), and the same position would be sold into the bid at 12.
    let order = |h: &H, cmd: &str, units: &str, limit: &str, more: &[&str], tag: &str, scripts: &str| -> String {
        let (f, o) = (coin(h, &format!("order{tag}"), 60_000), h.p(&format!("out-order{tag}")));
        let mut v = vec![cmd, "--dir", &book, "--reserve", &reserve1, "--market", &market, "--registry", &registry, "--units", units, "--price", limit, "--scripts", scripts, "--funding", &f, "--out-dir", &o];
        v.extend(more);
        h.ok(&v)
    };
    let out = order(&h, "buy", "4", "12.5", &["--funder", &watch], "a", &lib_dir);
    assert!(out.contains("no offer on the book crosses 12.5 KAS a unit"), "{out}");
    let out = order(&h, "buy", "4", "13", &["--funder", &watch], "b", &lib_dir);
    assert!(out.contains("bought 4 unit(s) at 13 KAS a unit") && out.contains("the rest stays offered"), "{out}");
    // (`--into FILE`, docs 15.25: without a node the order says what it would then merge, and merges nothing.)
    let out = order(&h, "buy", "4", "13", &["--funder", &watch, "--into", &position1], "into", &lib_dir);
    assert!(out.contains("bought 4 unit(s) at 13 KAS a unit") && out.contains("into: with --submit and --node what the order was handed would then be brought into"), "{out}");
    // (`--at-market`: no limit a unit: the best row, at 13, and no row more than the slippage beyond it.)
    let at_market = |h: &H, more: &[&str], tag: &str| {
        let (f, o) = (coin(h, &format!("mkt{tag}"), 60_000), h.p(&format!("out-mkt{tag}")));
        let mut v = vec!["buy", "--lib-unchecked", "--dir", &book, "--reserve", &reserve1, "--market", &market, "--registry", &registry, "--units", "4", "--at-market", "--scripts", &lib_dir, "--funding", &f, "--out-dir", &o, "--funder", &watch];
        v.extend(more);
        h.run(&v)
    };
    let (ok, out, err) = at_market(&h, &[], "a");
    assert!(ok && out.contains("at the market: the best row is at 13 KAS a unit; no row beyond 13.39 KAS a unit is taken (3 %)") && out.contains("bought 4 unit(s) at 13 KAS a unit"), "{out}{err}");
    let (ok, out, err) = at_market(&h, &["--price", "13"], "c");
    assert!(!ok && err.contains("not with --price"), "{out}{err}");
    let (ok, out, err) = at_market(&h, &["--slippage", "60"], "d");
    assert!(!ok && err.contains("from 0 to 50"), "{out}{err}");
    let out = order(&h, "buy", "14", "13", &["--funder", &watch], "c", &lib_dir);
    assert!(out.contains("bought 10 unit(s) at 13 KAS a unit") && out.contains("4 unit(s) of the order are left"), "{out}");
    let out = order(&h, "sell", "10", "12", &["--funder", &me, "--position", &offered], "d", &lib_dir);
    assert!(out.contains("sold 10 unit(s) at 12 KAS a unit") && out.contains("its user is paid 45 KAS"), "{out}");
    let out = order(&h, "sell", "3", "12", &["--funder", &me, "--position", &offered], "e", &lib_dir);
    assert!(out.contains("sold 3 unit(s) at 12 KAS a unit") && out.contains("keeps 7 unit(s)"), "{out}");
    let out = order(&h, "sell", "3", "12.5", &["--funder", &me, "--position", &offered], "f", &lib_dir);
    assert!(out.contains("no bid on the book crosses 12.5 KAS a unit"), "{out}");
    // Another user takes three units of the ten (a part): 7.5 KAS of its coins go with them, and 16.5 KAS are paid.
    let outd = h.p("out-part");
    let out = h.ok(&["offer", "take", "--lib-unchecked", "--registry-unchecked", "--position", &offered, "--offer", &note, "--units", "3", "--reserve", &reserve1, "--registry", &registry, "--script", &script(&h, "KpfOfferTakePart"), "--funder", &watch, "--funding", &coin(&h, "part", 60_000), "--out-dir", &outd]);
    assert!(out.contains("3 unit(s) of it taken for 16.5 KAS") && out.contains("the rest stays offered for 38.5 KAS"), "{out}");
    let d = format!("{outd}/dry-run");
    // (The part is output 0 and the rest, which stays its user's, output 2.)
    let mine = |h: &H, d: &str, _key: &str, daa: u64| -> String { h.objs(d, "reserve-backed position", daa).into_iter().find(|f| f.contains("-out2-")).expect("the rest") };
    let (rest, note2) = (mine(&h, &d, &me, 60_010), h.obj(&d, "offer", 60_010));
    std::fs::remove_file(format!("{book}/offered.json")).unwrap();
    put(&rest, "rest");
    put(&note2, "note");
    let out = h.ok(&["book", "--dir", &book, "--reserve", &reserve1, "--market", &market]);
    let (asks, _) = out.split_once("BIDS").expect("two sides");
    assert!(asks.contains("13 KAS") && asks.contains("7 unit(s)"), "{out}");
    // The user sells five of its seven at once into the bid: 12.5 KAS of coins and the 10 they gained at 12.
    let outd = h.p("out-fill");
    let out = h.ok(&["bid", "hit", "--position", &rest, "--bid", &bid, "--units", "5", "--script", &script(&h, "KpfBidHitPart"), "--funder", &me, "--funding", &coin(&h, "fill", 70_000), "--out-dir", &outd]);
    assert!(out.contains("its user is paid 22.5 KAS and keeps 2 unit(s); the bid still takes 10 unit(s)"), "{out}");
    let d = format!("{outd}/dry-run");
    let (rest2, bid1) = (mine(&h, &d, &me, 70_010), h.obj(&d, "bid", 70_010));
    // (The indexer: a folder that has the bid's file and not the position's writes the trade all the same.)
    let seen = h.p("seen");
    std::fs::create_dir_all(&seen).unwrap();
    std::fs::copy(&bid, format!("{seen}/bid.json")).unwrap();
    let out = h.ok(&["registry", "read", "--tx", &tx_file(&d), "--dir", &seen, "--lib", &genesis, "--registry", &registry, "--daa", "70010"]);
    assert!(out.contains("trade: sell 5 unit(s) at 12 KAS a unit (part)"), "{out}");
    // And the last two, whole: 5 KAS of coins and the 4 they gained.
    let outd = h.p("out-fill2");
    let out = h.ok(&["bid", "hit", "--position", &rest2, "--bid", &bid1, "--script", &script(&h, "KpfBidHit"), "--funder", &me, "--funding", &coin(&h, "fill2", 80_000), "--out-dir", &outd]);
    assert!(out.contains("its user is paid 9 KAS; the bid still takes 8 unit(s)"), "{out}");
    let d = format!("{outd}/dry-run");
    let (handed, bid2) = (h.obj(&d, "reserve-backed position", 80_010), h.obj(&d, "bid", 80_010));
    assert!(h.ok(&["show", "--object", &handed]).contains("5 KAS"));
    // The book after: the offer's position is no more as its note says; the bid has eight units.
    std::fs::remove_file(format!("{book}/rest.json")).unwrap();
    put(&handed, "handed");
    put(&bid2, "bid");
    let out = h.ok(&["book", "--dir", &book, "--reserve", &reserve1, "--market", &market]);
    let (asks, bids) = out.split_once("BIDS").expect("two sides");
    assert!(!asks.contains("unit(s)") && bids.contains("12 KAS") && bids.contains("8 unit(s)"), "{out}");
    // The same position fills no bid twice, and the bidder alone spends the bid.
    h.fail(&["bid", "hit", "--position", &rest2, "--bid", &bid2, "--script", &script(&h, "KpfBidHit"), "--funder", &watch, "--funding", &coin(&h, "again", 90_000), "--out-dir", &h.p("out-again")]);
    h.fail(&["bid", "cancel", "--bid", &bid2, "--script", &script(&h, "KpfBidCancel"), "--funder", &watch, "--funding", &coin(&h, "notmine", 90_001), "--out-dir", &h.p("out-notmine")]);
    let (_, out) = h.build(&exec, &["bid", "cancel", "--bid", &bid2, "--script", &script(&h, "KpfBidCancel")]);
    assert!(out.contains("the bid is spent"), "{out}");
}
/// Docs 15.24, a part: a bid that takes six units and an offered position of ten are met by a third key
/// (`bid match`, which takes the script of a part by itself): six units to the bidder, the user paid six tenths of what
/// it asked and keeping four units offered for the rest.
#[test]
fn a_bid_for_fewer_units_is_met_by_a_part_of_an_offered_position_at_the_command_line() {
    let mut h = H::new("meetpart");
    let funder = h.key("funder");
    let (me, exec, watch) = (h.key("me"), h.key("exec"), h.key("watch"));
    let committee_file = h.p("committee.json");
    h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &committee_file]);
    let feed = h.p("feed.txt");
    std::fs::write(&feed, FEED).unwrap();
    let market = h.p("market.json");
    h.ok(&["market", "create", "--committee", &committee_file, "--feed", &feed, "--out", &market]);
    let (lib_dir, _) = h.build(&funder, &["library", "create", "--copies", "1"]);
    let genesis = tx_file(&lib_dir);
    let (bd, _) = h.build(&funder, &["registry", "create", "--lib", &genesis, "--copies", "3"]);
    let (registry, anchors) = (tx_file(&bd), h.objs(&bd, "anchor", 33_060));
    let script = |h: &H, name: &str| h.obj(&lib_dir, &format!("script-{name}"), 33_050);
    let (d, out) = h.build(&exec, &["reserve", "open", "--lib", &genesis, "--anchor", &anchors[0], "--script", &script(&h, "KpfResOpen"), "--registry", &registry, "--market1", &market, "--held", "50", "--dispute-period", "600"]);
    let reserve0 = h.obj(&d, "reserve", 33_100);
    let seed = out.split("seed ").nth(1).and_then(|s| s.get(..64)).expect("the reserve's seed").to_string();
    let (d, _) = h.build(&me, &["position", "open", "--reserve", &reserve0, "--anchor", &anchors[1], "--script", &script(&h, "KpfBackedOpen"), "--registry", &registry, "--seed", &seed, "--market1", &market, "--key", &exec, "--a", &me, "--b", &exec, "--a-margin", "20", "--dispute-period", "600"]);
    let position0 = h.obj(&d, "reserve-backed position", 33_110);
    let coin = |h: &H, name: &str, daa: u64| -> String {
        let p = h.p(&format!("funding-{name}.json"));
        std::fs::write(&p, serde_json::to_string(&json!([{ "txid": format!("{:064x}", 0x5eed_9000u64 + daa), "index": 0, "amount": 100_000u64 * 100_000_000, "daa": daa }])).unwrap()).unwrap();
        p
    };
    let outd = h.p("out-entry");
    h.ok(&["leg", "open", "--position", &position0, "--reserve", &reserve0, "--seed", &seed, "--market", &market, "--direction", "long", "--units", "10", "--price", "10", "--more", "5", "--t0", "33150", "--script", &script(&h, "KpfBackedOpenLeg"), "--key", &exec, "--funder", &me, "--funding", &coin(&h, "entry", 33_155), "--out-dir", &outd]);
    let d = format!("{outd}/dry-run");
    let (entry, reserve1) = (h.obj(&d, "statement", 33_160), h.obj(&d, "reserve", 33_160));
    let (d, _) = h.build(&watch, &["statement", "apply", "--statement", &entry, "--script", &script(&h, "KpfStmtApply"), "--daa", "33300"]);
    let position1 = h.obj(&d, "reserve-backed position", 33_310);
    // The clearing party's bid: longs, six units at 12, a hundred KAS in it.
    let (d, out) = h.build(&exec, &["bid", "place", "--reserve", &reserve1, "--market", &market, "--direction", "long", "--price", "12", "--units", "6", "--coins", "100", "--coins-a-unit", "3", "--anchor", &anchors[2], "--registry", &registry, "--script", &script(&h, "KpfBidPlace")]);
    assert!(out.contains("takes positions of one long leg"), "{out}");
    let bid = h.obj(&d, "bid", 40_000);
    // The user offers its ten units at 11.5 a unit: 40 KAS asked. The bid takes six: it pays 27 for them.
    let outd = h.p("out-offer");
    let out = h.ok(&["offer", "place", "--position", &position1, "--unit-price", "11.5", "--script", &script(&h, "KpfOfferPlace"), "--funder", &me, "--funding", &coin(&h, "offer", 50_000), "--out-dir", &outd]);
    assert!(out.contains("offered for 40 KAS"), "{out}");
    let d = format!("{outd}/dry-run");
    let (offered, note) = (h.obj(&d, "reserve-backed position", 50_010), h.obj(&d, "offer", 50_010));
    let outd = h.p("out-meetpart");
    let out = h.ok(&["bid", "match", "--position", &offered, "--offer", &note, "--bid", &bid, "--script", &script(&h, "KpfBidMatchPart"), "--funder", &watch, "--funding", &coin(&h, "meet", 60_000), "--out-dir", &outd]);
    assert!(out.contains("a part of the offer matches the bid: 6 unit(s) go to the bidder") && out.contains("is paid 24 KAS, the part of what it asked, and keeps 4 unit(s), offered for 16 KAS") && out.contains("where it bid 27") && out.contains("the bid takes no more"), "{out}");
    // (The indexer: a meeting's trade is at what its user was paid a unit, the offer's 11.5, and not at the bid's
    // price. Review T25, P5.)
    let seen = h.p("seen-meet");
    std::fs::create_dir_all(&seen).unwrap();
    for (f, n) in [(&offered, "a"), (&note, "n"), (&bid, "b")] {
        std::fs::copy(f, format!("{seen}/{n}.json")).unwrap();
    }
    let out = h.ok(&["registry", "read", "--tx", &tx_file(&format!("{outd}/dry-run")), "--dir", &seen, "--lib", &genesis, "--registry", &registry, "--daa", "60010"]);
    assert!(out.contains("trade: sell 6 unit(s) at 11.5 KAS a unit (part)"), "{out}");
}

/// Docs 15.24: a position offered below what a standing bid pays for it is met by a third key (`bid match`: the funder
/// signs for its own coin and nobody else does). The user is paid what it asked, the bid pays that and a keeper's
/// fee, and the position is the bidder's. The same by a key that is not the user's as `bid hit` is refused.
#[test]
fn an_offer_and_a_bid_that_cross_are_met_by_anyone_at_the_command_line() {
    let mut h = H::new("meet");
    let funder = h.key("funder");
    let (me, exec, watch) = (h.key("me"), h.key("exec"), h.key("watch"));
    let committee_file = h.p("committee.json");
    let (cd, _) = h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &committee_file]);
    let committee_obj = h.obj(&cd, "committee", 30_010);
    let feed = h.p("feed.txt");
    std::fs::write(&feed, FEED).unwrap();
    let market = h.p("market.json");
    h.ok(&["market", "create", "--committee", &committee_file, "--feed", &feed, "--out", &market]);
    let (lib_dir, _) = h.build(&funder, &["library", "create", "--copies", "1"]);
    let genesis = tx_file(&lib_dir);
    let (bd, _) = h.build(&funder, &["registry", "create", "--lib", &genesis, "--copies", "3"]);
    let (registry, anchors) = (tx_file(&bd), h.objs(&bd, "anchor", 33_060));
    let script = |h: &H, name: &str| h.obj(&lib_dir, &format!("script-{name}"), 33_050);
    let (d, out) = h.build(&exec, &["reserve", "open", "--lib", &genesis, "--anchor", &anchors[0], "--script", &script(&h, "KpfResOpen"), "--registry", &registry, "--market1", &market, "--held", "50", "--dispute-period", "600"]);
    let reserve0 = h.obj(&d, "reserve", 33_100);
    let seed = out.split("seed ").nth(1).and_then(|s| s.get(..64)).expect("the reserve's seed").to_string();
    let (d, _) = h.build(&me, &["position", "open", "--reserve", &reserve0, "--anchor", &anchors[1], "--script", &script(&h, "KpfBackedOpen"), "--registry", &registry, "--seed", &seed, "--market1", &market, "--key", &exec, "--a", &me, "--b", &exec, "--a-margin", "20", "--dispute-period", "600"]);
    let position0 = h.obj(&d, "reserve-backed position", 33_110);
    let coin = |h: &H, name: &str, daa: u64| -> String {
        let p = h.p(&format!("funding-{name}.json"));
        std::fs::write(&p, serde_json::to_string(&json!([{ "txid": format!("{:064x}", 0x5eed_9000u64 + daa), "index": 0, "amount": 100_000u64 * 100_000_000, "daa": daa }])).unwrap()).unwrap();
        p
    };
    let outd = h.p("out-entry");
    h.ok(&["leg", "open", "--position", &position0, "--reserve", &reserve0, "--seed", &seed, "--market", &market, "--direction", "long", "--units", "10", "--price", "10", "--more", "5", "--t0", "33150", "--script", &script(&h, "KpfBackedOpenLeg"), "--key", &exec, "--funder", &me, "--funding", &coin(&h, "entry", 33_155), "--out-dir", &outd]);
    let d = format!("{outd}/dry-run");
    let (entry, reserve1) = (h.obj(&d, "statement", 33_160), h.obj(&d, "reserve", 33_160));
    let (d, _) = h.build(&watch, &["statement", "apply", "--statement", &entry, "--script", &script(&h, "KpfStmtApply"), "--daa", "33300"]);
    let position1 = h.obj(&d, "reserve-backed position", 33_310);
    // The clearing party's bid: longs, fifteen units at 12, a hundred KAS in it.
    let (d, out) = h.build(&exec, &["bid", "place", "--reserve", &reserve1, "--market", &market, "--direction", "long", "--price", "12", "--units", "15", "--coins", "100", "--coins-a-unit", "3", "--anchor", &anchors[2], "--registry", &registry, "--script", &script(&h, "KpfBidPlace")]);
    assert!(out.contains("takes positions of one long leg"), "{out}");
    let bid = h.obj(&d, "bid", 40_000);
    // The user offers its long at 11.5 a unit: its coins, 25, and what the leg gained there, 15. The bid at 12
    // pays 45 for it.
    let outd = h.p("out-offer");
    let out = h.ok(&["offer", "place", "--position", &position1, "--unit-price", "11.5", "--script", &script(&h, "KpfOfferPlace"), "--funder", &me, "--funding", &coin(&h, "offer", 50_000), "--out-dir", &outd]);
    assert!(out.contains("offered for 40 KAS"), "{out}");
    let d = format!("{outd}/dry-run");
    let (offered, note) = (h.obj(&d, "reserve-backed position", 50_010), h.obj(&d, "offer", 50_010));
    // (Docs 15.27: what a user reads before it enters. The committee of these tests has no member: nothing is at
    // stake behind its prices, and the command says so beside the 120 KAS of legs the reserve's book has at 12.)
    let risk = h.ok(&["market", "risk", "--reserve", &reserve1, "--market", &market, "--committee", &committee_obj, "--price", "12"]);
    assert!(risk.contains("a committee of 0 member(s)") && risk.contains("holds 120 KAS of legs at 12") && risk.contains("nothing is at stake behind a price of this committee"), "{risk}");
    // The loop: an Executor's round over a folder that has the offered position, its note and the bid meets them
    // (docs 15.24: `--jobs match`). Nothing is sent here (a dry run): the three stand for the command below.
    let folder = h.p("xmeet");
    std::fs::create_dir_all(&folder).unwrap();
    for f in [&offered, &note, &bid, &reserve1] {
        std::fs::copy(f, std::path::Path::new(&folder).join(std::path::Path::new(f).file_name().unwrap())).unwrap();
    }
    // (`--dir`: every reserve of the market a folder holds, a reserve once: the folder has this reserve's file alone.)
    let risk = h.ok(&["market", "risk", "--reserve", &reserve1, "--market", &market, "--committee", &committee_obj, "--price", "12", "--dir", &folder]);
    assert!(risk.contains("1 reserve(s), 120 KAS of legs at the price: with nothing at stake behind a price"), "{risk}");
    let kept = h.ok(&["executor", "run", "--jobs", "match", "--dir", &folder, "--reserve", &reserve1, "--market", &market, "--rounds", "1", "--now", "60000", "--daa", "60000", "--scripts", &lib_dir, "--funder", &watch, "--funding", &coin(&h, "loop", 60_000), "--out-dir", &h.p("out-loop")]);
    assert!(kept.contains("KEPT: meet of") && kept.contains("the bid pays 45 KAS for it"), "{kept}");
    // Anyone: the key `watch`, which is neither the user's nor the bidder's.
    let outd = h.p("out-meet");
    h.fail(&["bid", "hit", "--position", &offered, "--offer", &note, "--bid", &bid, "--script", &script(&h, "KpfBidHitOffered"), "--funder", &watch, "--funding", &coin(&h, "hit", 60_000), "--out-dir", &h.p("out-hit")]);
    let out = h.ok(&["bid", "match", "--position", &offered, "--offer", &note, "--bid", &bid, "--script", &script(&h, "KpfBidMatch"), "--funder", &watch, "--funding", &coin(&h, "meet", 60_000), "--out-dir", &outd]);
    assert!(out.contains("the position's user is paid 40 KAS, what it asked") && out.contains("where it bid 45") && out.contains("the bid still takes 5 unit(s)"), "{out}");
    let d = format!("{outd}/dry-run");
    let (met, bid1) = (h.obj(&d, "reserve-backed position", 60_010), h.obj(&d, "bid", 60_010));
    let show = h.ok(&["show", "--object", &bid1]);
    assert!(show.contains("5"), "{show}");
    // The position is the bidder's: the user it was offered by offers it no more.
    h.fail(&["offer", "place", "--position", &met, "--unit-price", "12", "--script", &script(&h, "KpfOfferPlace"), "--funder", &me, "--funding", &coin(&h, "again", 70_000), "--out-dir", &h.p("out-again")]);
}


/// Review T21, Z2 (open, medium; the command line). `sell --position` (and `buy --position`) hands the position to the
/// bid of the best price that crosses the limit, and where that bid does not take the position the command fails:
/// it does not go on to the next bid. A bid costs 0.4 KAS to open, at any price, for any units, by anyone
/// (`KpfBidPlace.place` asks no signature and its coins return by `bid cancel`), and its file is in every folder that
/// reads the chain. Here a third key's bid for longs at 13, holding 0.4 KAS, stands above the clearing party's bid
/// at 12 that holds 100: `book` lists it first, and the user's `sell` at a limit of 12 fails for as long as it
/// stands; with its file out of the folder the same order sells at 12. (`trade_cmd` does not ask the bid's
/// template either, as `book_cmd` does: a bid of another market or of other terms does the same.)
#[test]
fn t21_z2_a_bid_that_takes_nothing_stands_first_on_the_book_and_sell_fails_on_it() {
    let mut h = H::new("t21board");
    let funder = h.key("funder");
    let (me, exec, watch) = (h.key("me"), h.key("exec"), h.key("watch"));
    let committee_file = h.p("committee.json");
    h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &committee_file]);
    let feed = h.p("feed.txt");
    std::fs::write(&feed, FEED).unwrap();
    let market = h.p("market.json");
    h.ok(&["market", "create", "--committee", &committee_file, "--feed", &feed, "--out", &market]);
    let (lib_dir, _) = h.build(&funder, &["library", "create", "--copies", "1"]);
    let genesis = tx_file(&lib_dir);
    let (bd, _) = h.build(&funder, &["registry", "create", "--lib", &genesis, "--copies", "4"]);
    let (registry, anchors) = (tx_file(&bd), h.objs(&bd, "anchor", 33_060));
    let script = |h: &H, name: &str| h.obj(&lib_dir, &format!("script-{name}"), 33_050);
    let (d, out) = h.build(&exec, &["reserve", "open", "--lib", &genesis, "--anchor", &anchors[0], "--script", &script(&h, "KpfResOpen"), "--registry", &registry, "--market1", &market, "--held", "50", "--dispute-period", "600"]);
    let reserve0 = h.obj(&d, "reserve", 33_100);
    let seed = out.split("seed ").nth(1).and_then(|s| s.get(..64)).expect("the reserve's seed").to_string();
    let (d, _) = h.build(&me, &["position", "open", "--reserve", &reserve0, "--anchor", &anchors[1], "--script", &script(&h, "KpfBackedOpen"), "--registry", &registry, "--seed", &seed, "--market1", &market, "--key", &exec, "--a", &me, "--b", &exec, "--a-margin", "20", "--dispute-period", "600"]);
    let position0 = h.obj(&d, "reserve-backed position", 33_110);
    let coin = |h: &H, name: &str, daa: u64| -> String {
        let p = h.p(&format!("funding-{name}.json"));
        std::fs::write(&p, serde_json::to_string(&json!([{ "txid": format!("{:064x}", 0x5eed_9000u64 + daa), "index": 0, "amount": 100_000u64 * 100_000_000, "daa": daa }])).unwrap()).unwrap();
        p
    };
    let outd = h.p("out-entry");
    h.ok(&["leg", "open", "--position", &position0, "--reserve", &reserve0, "--seed", &seed, "--market", &market, "--direction", "long", "--units", "10", "--price", "10", "--more", "5", "--t0", "33150", "--script", &script(&h, "KpfBackedOpenLeg"), "--key", &exec, "--funder", &me, "--funding", &coin(&h, "entry", 33_155), "--out-dir", &outd]);
    let d = format!("{outd}/dry-run");
    let (entry, reserve1) = (h.obj(&d, "statement", 33_160), h.obj(&d, "reserve", 33_160));
    let (d, _) = h.build(&watch, &["statement", "apply", "--statement", &entry, "--script", &script(&h, "KpfStmtApply"), "--daa", "33300"]);
    let position1 = h.obj(&d, "reserve-backed position", 33_310);
    // The clearing party's bid: longs, fifteen units at 12, a hundred KAS in it. And a third key's: a thousand
    // units at 13, 0.4 KAS in it.
    let (d, _) = h.build(&exec, &["bid", "place", "--reserve", &reserve1, "--market", &market, "--direction", "long", "--price", "12", "--units", "15", "--coins", "100", "--coins-a-unit", "3", "--anchor", &anchors[2], "--registry", &registry, "--script", &script(&h, "KpfBidPlace")]);
    let bid = h.obj(&d, "bid", 40_000);
    // (Docs 15.21: the tool writes no bid that holds less than 10 KAS, twice its least of an output under an id,
    // unless it is told `--small`.)
    let err = h.refused(&watch, &["bid", "place", "--reserve", &reserve1, "--market", &market, "--direction", "long", "--price", "13", "--units", "1000", "--coins", "0.4", "--anchor", &anchors[3], "--registry", &registry, "--script", &script(&h, "KpfBidPlace")]);
    assert!(err.contains("the tool writes none under 10 KAS") && err.contains("--small"), "{err}");
    let (d, _) = h.build(&watch, &["bid", "place", "--reserve", &reserve1, "--market", &market, "--direction", "long", "--price", "13", "--units", "1000", "--coins", "0.4", "--small", "--anchor", &anchors[3], "--registry", &registry, "--script", &script(&h, "KpfBidPlace")]);
    let empty = h.obj(&d, "bid", 40_000);
    let book = h.p("board");
    std::fs::create_dir_all(&book).unwrap();
    std::fs::copy(&bid, format!("{book}/bid.json")).unwrap();
    std::fs::copy(&empty, format!("{book}/empty.json")).unwrap();
    let out = h.ok(&["book", "--dir", &book, "--reserve", &reserve1, "--market", &market]);
    let (_, bids) = out.split_once("BIDS").expect("two sides");
    let (first, second) = (bids.find("13 KAS").expect("the bid at 13"), bids.find("12 KAS").expect("the bid at 12"));
    assert!(first < second && bids.contains("1000 unit(s)") && bids.contains("a bid holding 0.4 KAS"), "{out}");
    let sell = |h: &H, tag: &str| {
        let (f, o, bs) = (coin(h, &format!("order{tag}"), 60_000), h.p(&format!("out-order{tag}")), script(h, "KpfBidHit"));
        h.run(&["sell", "--lib-unchecked", "--dir", &book, "--reserve", &reserve1, "--market", &market, "--registry", &registry, "--units", "10", "--price", "12", "--script", &bs, "--funding", &f, "--out-dir", &o, "--funder", &me, "--position", &position1])
    };
    let (ok, out, err) = sell(&h, "a");
    // (Turned round by the author after `s619`; not read by the reviewer.)
    assert!(ok && out.contains("the bid at 13 KAS a unit is passed over") && out.contains("sold 10 unit(s) at 12 KAS a unit"), "Z2 is closed: the bid that takes nothing is passed over, and the order reaches the bid at 12:\n{out}\n{err}");
    std::fs::remove_file(format!("{book}/empty.json")).unwrap();
    let (ok, out, err) = sell(&h, "b");
    assert!(ok && out.contains("sold 10 unit(s) at 12 KAS a unit"), "without that bid's file the same order sells:\n{out}\n{err}");
}

/// Review T21, Z5 (open, medium; the command line, the reading of a node not run: `registry read` reads a transaction
/// as `registry sync` does). `executor run` without `--reserve` takes "the one shard in the folder", and the folder
/// holds the file of every reserve that is published under the registry. A reserve is opened through an anchor by
/// whoever signs as its owner: a second clearing party's, or anyone's of 1 KAS. From the transaction that opens
/// it on, every round of the loop takes nothing. (`--reserve FILE` names a file, and the reserve's file is another
/// after every transaction that writes the reserve: the loop follows its reserve only by the folder.)
#[test]
fn t21_z5_a_second_reserve_under_the_registry_stops_the_executors_loop() {
    let mut h = H::new("t21loop");
    let funder = h.key("funder");
    let (exec, watch) = (h.key("exec"), h.key("watch"));
    let committee_file = h.p("committee.json");
    h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &committee_file]);
    let feed = h.p("feed.txt");
    std::fs::write(&feed, FEED).unwrap();
    let market = h.p("market.json");
    h.ok(&["market", "create", "--committee", &committee_file, "--feed", &feed, "--out", &market]);
    let (lib_dir, _) = h.build(&funder, &["library", "create", "--copies", "1"]);
    let genesis = tx_file(&lib_dir);
    let (bd, _) = h.build(&funder, &["registry", "create", "--lib", &genesis, "--copies", "2"]);
    let (registry, anchors) = (tx_file(&bd), h.objs(&bd, "anchor", 33_060));
    let open = h.obj(&lib_dir, "script-KpfResOpen", 33_050);
    let (d1, _) = h.build(&exec, &["reserve", "open", "--lib", &genesis, "--anchor", &anchors[0], "--script", &open, "--registry", &registry, "--market1", &market, "--held", "50", "--dispute-period", "600"]);
    let (d2, _) = h.build(&watch, &["reserve", "open", "--lib", &genesis, "--anchor", &anchors[1], "--script", &open, "--registry", &registry, "--market1", &market, "--held", "1", "--dispute-period", "600"]);
    let dir = h.p("folder");
    std::fs::create_dir_all(&dir).unwrap();
    let reserves = |dir: &str| std::fs::read_dir(dir).unwrap().filter(|e| e.as_ref().unwrap().path().to_string_lossy().ends_with("-reserve.json")).count();
    let round = |h: &H, tag: &str| {
        let f = h.p(&format!("funding-loop{tag}.json"));
        std::fs::write(&f, serde_json::to_string(&json!([{ "txid": format!("{:064x}", 0x5eed_a000u64), "index": 0, "amount": 100_000u64 * 100_000_000, "daa": 60_000 }])).unwrap()).unwrap();
        h.run(&["executor", "run", "--dir", &dir, "--registry", &registry, "--reserve", &h.obj(&d1, "reserve", 33_100), "--market", &market, "--price", "12", "--take-max", "1", "--rounds", "1", "--funder", &exec, "--funding", &f, "--out-dir", &h.p(&format!("out-loop{tag}"))])
    };
    h.ok(&["registry", "read", "--tx", &tx_file(&d1), "--dir", &dir, "--lib", &genesis, "--registry", &registry, "--daa", "33100"]);
    assert_eq!(reserves(&dir), 1);
    let (_, out, err) = round(&h, "a");
    assert!(!out.contains("more than one reserve's file"), "with its own reserve alone the round has its reserve:\n{out}\n{err}");
    h.ok(&["registry", "read", "--tx", &tx_file(&d2), "--dir", &dir, "--lib", &genesis, "--registry", &registry, "--daa", "33200"]);
    assert_eq!(reserves(&dir), 2, "the file of another key's reserve is written into the folder");
    let (_, out, err) = round(&h, "b");
    // (Turned round by the author after `s619` and `s620`; not read by the reviewer. The loop is told its reserve:
    // another's reserve in the folder stops nothing.)
    assert!(out.contains("nothing is taken this round") && !out.contains("the round takes nothing"), "Z5 is closed: a reserve that another key opens under the registry stops no round of the loop:\n{out}\n{err}");
}

/// Legs made one at the command line (docs 15.15): a position that entered a long of ten from 10 and then a long of
/// three from 13 makes them one leg of thirteen, by its user alone and at once.
#[test]
fn two_legs_are_made_one_at_the_command_line() {
    let mut h = H::new("legmerge");
    let funder = h.key("funder");
    let (me, exec, watch) = (h.key("me"), h.key("exec"), h.key("watch"));
    let committee_file = h.p("committee.json");
    h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &committee_file]);
    let feed = h.p("feed.txt");
    std::fs::write(&feed, FEED).unwrap();
    let market = h.p("market.json");
    h.ok(&["market", "create", "--committee", &committee_file, "--feed", &feed, "--out", &market]);
    let (lib_dir, _) = h.build(&funder, &["library", "create", "--copies", "1"]);
    let genesis = tx_file(&lib_dir);
    let (bd, _) = h.build(&funder, &["registry", "create", "--lib", &genesis, "--copies", "2"]);
    let (registry, anchors) = (tx_file(&bd), h.objs(&bd, "anchor", 33_060));
    let script = |h: &H, name: &str| h.obj(&lib_dir, &format!("script-{name}"), 33_050);
    let (d, out) = h.build(&exec, &["reserve", "open", "--lib", &genesis, "--anchor", &anchors[0], "--script", &script(&h, "KpfResOpen"), "--registry", &registry, "--market1", &market, "--held", "50", "--dispute-period", "600"]);
    let reserve0 = h.obj(&d, "reserve", 33_100);
    let seed = out.split("seed ").nth(1).and_then(|s| s.get(..64)).expect("the reserve's seed").to_string();
    let (d, _) = h.build(&me, &["position", "open", "--reserve", &reserve0, "--anchor", &anchors[1], "--script", &script(&h, "KpfBackedOpen"), "--registry", &registry, "--seed", &seed, "--market1", &market, "--key", &exec, "--a", &me, "--b", &exec, "--a-margin", "40", "--dispute-period", "600"]);
    let position0 = h.obj(&d, "reserve-backed position", 33_110);
    let coin = |h: &H, name: &str, daa: u64| -> String {
        let p = h.p(&format!("funding-{name}.json"));
        std::fs::write(&p, serde_json::to_string(&json!([{ "txid": format!("{:064x}", 0x5eed_8000u64 + daa), "index": 0, "amount": 100_000u64 * 100_000_000, "daa": daa }])).unwrap()).unwrap();
        p
    };
    let outd = h.p("out-entry1");
    h.ok(&["leg", "open", "--position", &position0, "--reserve", &reserve0, "--seed", &seed, "--market", &market, "--direction", "long", "--units", "10", "--price", "10", "--more", "0", "--t0", "33150", "--script", &script(&h, "KpfBackedOpenLeg"), "--key", &exec, "--funder", &me, "--funding", &coin(&h, "e1", 33_155), "--out-dir", &outd]);
    let d = format!("{outd}/dry-run");
    let (entry, reserve1) = (h.obj(&d, "statement", 33_160), h.obj(&d, "reserve", 33_160));
    let (d, _) = h.build(&watch, &["statement", "apply", "--statement", &entry, "--script", &script(&h, "KpfStmtApply"), "--daa", "33300"]);
    let position1 = h.obj(&d, "reserve-backed position", 33_310);
    let outd = h.p("out-entry2");
    h.ok(&["leg", "open", "--position", &position1, "--reserve", &reserve1, "--seed", &seed, "--market", &market, "--direction", "long", "--units", "3", "--price", "13", "--more", "0", "--prices", "13", "--t0", "39900", "--script", &script(&h, "KpfBackedOpenLeg"), "--key", &exec, "--funder", &me, "--funding", &coin(&h, "e2", 39_905), "--out-dir", &outd]);
    let entry = h.obj(&format!("{outd}/dry-run"), "statement", 39_910);
    let (d, _) = h.build(&watch, &["statement", "apply", "--statement", &entry, "--script", &script(&h, "KpfStmtApply"), "--daa", "40100"]);
    let position2 = h.obj(&d, "reserve-backed position", 40_110);
    assert!(h.ok(&["show", "--object", &position2]).contains("leg 2"));
    // The two legs become one: thirteen units, from 139 KAS over thirteen, rounded up.
    let outd = h.p("out-merge");
    let out = h.ok(&["leg", "net", "--position", &position2, "--legs", "1,2", "--script", &script(&h, "KpfBackedNet"), "--funder", &me, "--funding", &coin(&h, "merge", 50_000), "--out-dir", &outd]);
    assert!(out.contains("made one: the position has 1 leg(s)") && out.contains("long 13 units") && out.contains("from 10.6923077 KAS") && !out.contains("leg 2"), "{out}");
    let one = h.obj(&format!("{outd}/dry-run"), "reserve-backed position", 50_010);
    assert!(h.ok(&["show", "--object", &one]).contains("40 KAS"));
    // Its user alone: another key makes nothing one.
    h.fail(&["leg", "net", "--position", &position2, "--legs", "1,2", "--script", &script(&h, "KpfBackedNet"), "--funder", &watch, "--funding", &coin(&h, "not", 50_001), "--out-dir", &h.p("out-not")]);
}

/// The goal's rows at the command line: a gain is taken out of a leg that stays (a mark: its note is applied to the
/// reserve, which pays the gain), and a leg leaves for a position of its own (a split), each by a statement of the
/// position's user.
#[test]
fn a_gain_is_marked_and_a_leg_is_split_off_at_the_command_line() {
    let mut h = H::new("marksplit");
    let funder = h.key("funder");
    let (me, exec, watch) = (h.key("me"), h.key("exec"), h.key("watch"));
    let committee_file = h.p("committee.json");
    h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &committee_file]);
    let feed = h.p("feed.txt");
    std::fs::write(&feed, FEED).unwrap();
    let market = h.p("market.json");
    h.ok(&["market", "create", "--committee", &committee_file, "--feed", &feed, "--out", &market]);
    let (lib_dir, _) = h.build(&funder, &["library", "create", "--copies", "1"]);
    let genesis = tx_file(&lib_dir);
    let (bd, _) = h.build(&funder, &["registry", "create", "--lib", &genesis, "--copies", "2"]);
    let (registry, anchors) = (tx_file(&bd), h.objs(&bd, "anchor", 33_060));
    let script = |h: &H, name: &str| h.obj(&lib_dir, &format!("script-{name}"), 33_050);
    let (d, out) = h.build(&exec, &["reserve", "open", "--lib", &genesis, "--anchor", &anchors[0], "--script", &script(&h, "KpfResOpen"), "--registry", &registry, "--market1", &market, "--held", "50", "--dispute-period", "600"]);
    let reserve0 = h.obj(&d, "reserve", 33_100);
    let seed = out.split("seed ").nth(1).and_then(|s| s.get(..64)).expect("the reserve's seed").to_string();
    let (d, _) = h.build(&me, &["position", "open", "--reserve", &reserve0, "--anchor", &anchors[1], "--script", &script(&h, "KpfBackedOpen"), "--registry", &registry, "--seed", &seed, "--market1", &market, "--key", &exec, "--a", &me, "--b", &exec, "--a-margin", "40", "--dispute-period", "600"]);
    let position0 = h.obj(&d, "reserve-backed position", 33_110);
    let coin = |h: &H, name: &str, daa: u64| -> String {
        let p = h.p(&format!("funding-{name}.json"));
        std::fs::write(&p, serde_json::to_string(&json!([{ "txid": format!("{:064x}", 0x5eed_7000u64 + daa), "index": 0, "amount": 100_000u64 * 100_000_000, "daa": daa }])).unwrap()).unwrap();
        p
    };
    let outd = h.p("out-entry1");
    h.ok(&["leg", "open", "--position", &position0, "--reserve", &reserve0, "--seed", &seed, "--market", &market, "--direction", "long", "--units", "10", "--price", "10", "--more", "0", "--t0", "33150", "--script", &script(&h, "KpfBackedOpenLeg"), "--key", &exec, "--funder", &me, "--funding", &coin(&h, "e1", 33_155), "--out-dir", &outd]);
    let d = format!("{outd}/dry-run");
    let (entry, reserve1) = (h.obj(&d, "statement", 33_160), h.obj(&d, "reserve", 33_160));
    let (d, _) = h.build(&watch, &["statement", "apply", "--statement", &entry, "--script", &script(&h, "KpfStmtApply"), "--daa", "33300"]);
    let position1 = h.obj(&d, "reserve-backed position", 33_310);
    let outd = h.p("out-entry2");
    h.ok(&["leg", "open", "--position", &position1, "--reserve", &reserve1, "--seed", &seed, "--market", &market, "--direction", "long", "--units", "3", "--price", "12", "--more", "0", "--prices", "12", "--t0", "39900", "--script", &script(&h, "KpfBackedOpenLeg"), "--key", &exec, "--funder", &me, "--funding", &coin(&h, "e2", 39_905), "--out-dir", &outd]);
    let d = format!("{outd}/dry-run");
    let (entry, reserve2) = (h.obj(&d, "statement", 39_910), h.obj(&d, "reserve", 39_910));
    let (d, _) = h.build(&watch, &["statement", "apply", "--statement", &entry, "--script", &script(&h, "KpfStmtApply"), "--daa", "40100"]);
    let position2 = h.obj(&d, "reserve-backed position", 40_110);
    // A mark: the long of ten from 10 is entered anew near 12, and what it gained is asked of the reserve. (Step 1: of
    // the position's time after the entry of 39,900, twice a statement's life later at periods of 600: 42,500.)
    let (d, out) = h.build(&me, &["position", "mark", "--position", &position2, "--leg", "1", "--prices", "12,12", "--t0", "42500", "--script", &script(&h, "KpfStmtState")]);
    assert!(out.contains("statement"), "{out}");
    let marking = h.obj(&d, "statement", 42_510);
    let (d, out) = h.build(&watch, &["statement", "apply", "--statement", &marking, "--script", &script(&h, "KpfStmtApply"), "--daa", "43200"]);
    assert!(out.contains("applied as stated"), "{out}");
    let (position3, mark) = (h.obj(&d, "reserve-backed position", 43_210), h.obj(&d, "ledger note that a leg was marked", 43_210));
    let shown = h.ok(&["show", "--object", &mark]);
    assert!(shown.contains("a leg marked"), "{shown}");
    let (d, out) = h.build(&watch, &["reserve", "apply-note", "--reserve", &reserve2, "--ledger-note", &mark, "--script", &script(&h, "KpfResApplyMark")]);
    assert!(out.contains("reserve"), "{out}");
    let _shard3 = h.obj(&d, "reserve", 43_220);
    // A split: the second leg leaves for a position of its own, with 10 KAS of the coins (at the position's time after
    // the mark: 45,100).
    let (d, _) = h.build(&me, &["position", "split", "--position", &position3, "--leg", "2", "--amount", "10", "--prices", "12,12", "--t0", "45100", "--script", &script(&h, "KpfStmtState")]);
    let splitting = h.obj(&d, "statement", 45_110);
    let (d, _) = h.build(&watch, &["statement", "apply", "--statement", &splitting, "--script", &script(&h, "KpfStmtApply"), "--daa", "45800"]);
    let two = h.objs(&d, "reserve-backed position", 45_810);
    assert_eq!(two.len(), 2, "the position, and the position of the leg that left it");
    let shown: Vec<String> = two.iter().map(|f| h.ok(&["show", "--object", f])).collect();
    assert!(shown.iter().any(|s| s.contains("long 3 units") && !s.contains("leg 2")) && shown.iter().any(|s| s.contains("long 10 units") && !s.contains("leg 2")), "{shown:?}");
}

/// Under a call, an entry that was not settled is ended at the command line: the marked position is left, the entry
/// is undone, its note takes the leg out of the called reserve's books, and the position is liquidated.
#[test]
fn an_entry_that_was_not_settled_is_ended_under_a_call_at_the_command_line() {
    let mut h = H::new("callenter");
    let funder = h.key("funder");
    let (me, exec, watch) = (h.key("me"), h.key("exec"), h.key("watch"));
    let committee_file = h.p("committee.json");
    h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &committee_file]);
    let feed = h.p("feed.txt");
    std::fs::write(&feed, FEED).unwrap();
    let market = h.p("market.json");
    h.ok(&["market", "create", "--committee", &committee_file, "--feed", &feed, "--out", &market]);
    let (lib_dir, _) = h.build(&funder, &["library", "create", "--copies", "1"]);
    let genesis = tx_file(&lib_dir);
    let (bd, _) = h.build(&funder, &["registry", "create", "--lib", &genesis, "--copies", "2"]);
    let (registry, anchors) = (tx_file(&bd), h.objs(&bd, "anchor", 33_060));
    let script = |h: &H, name: &str| h.obj(&lib_dir, &format!("script-{name}"), 33_050);
    let (d, out) = h.build(&exec, &["reserve", "open", "--lib", &genesis, "--anchor", &anchors[0], "--script", &script(&h, "KpfResOpen"), "--registry", &registry, "--market1", &market, "--held", "50", "--dispute-period", "600"]);
    let reserve0 = h.obj(&d, "reserve", 33_100);
    let seed = out.split("seed ").nth(1).and_then(|s| s.get(..64)).expect("the reserve's seed").to_string();
    let (d, _) = h.build(&me, &["position", "open", "--reserve", &reserve0, "--anchor", &anchors[1], "--script", &script(&h, "KpfBackedOpen"), "--registry", &registry, "--seed", &seed, "--market1", &market, "--key", &exec, "--a", &me, "--b", &exec, "--a-margin", "30", "--dispute-period", "600"]);
    let position0 = h.obj(&d, "reserve-backed position", 33_110);
    let coin = |h: &H, name: &str, daa: u64| -> String {
        let p = h.p(&format!("funding-{name}.json"));
        std::fs::write(&p, serde_json::to_string(&json!([{ "txid": format!("{:064x}", 0x5eed_6000u64 + daa), "index": 0, "amount": 100_000u64 * 100_000_000, "daa": daa }])).unwrap()).unwrap();
        p
    };
    let outd = h.p("out-entry1");
    h.ok(&["leg", "open", "--position", &position0, "--reserve", &reserve0, "--seed", &seed, "--market", &market, "--direction", "long", "--units", "10", "--price", "10", "--more", "0", "--t0", "33150", "--script", &script(&h, "KpfBackedOpenLeg"), "--key", &exec, "--funder", &me, "--funding", &coin(&h, "e1", 33_155), "--out-dir", &outd]);
    let d = format!("{outd}/dry-run");
    let (entry, reserve1) = (h.obj(&d, "statement", 33_160), h.obj(&d, "reserve", 33_160));
    let (d, _) = h.build(&watch, &["statement", "apply", "--statement", &entry, "--script", &script(&h, "KpfStmtApply"), "--daa", "33300"]);
    let position1 = h.obj(&d, "reserve-backed position", 33_310);
    // A second entry, stated and not settled when the reserve is called. (Step 1: of the position's time after the
    // first entry, twice a statement's life at periods of 600, 35,750; the call of the grid's time before it, 35,700,
    // landed after it.)
    let outd = h.p("out-entry2");
    h.ok(&["leg", "open", "--position", &position1, "--reserve", &reserve1, "--seed", &seed, "--market", &market, "--direction", "long", "--units", "3", "--price", "10", "--more", "0", "--prices", "10", "--t0", "35785", "--script", &script(&h, "KpfBackedOpenLeg"), "--key", &exec, "--funder", &me, "--funding", &coin(&h, "e2", 35_790), "--out-dir", &outd]);
    let d = format!("{outd}/dry-run");
    let (entry2, reserve2) = (h.obj(&d, "statement", 35_795), h.obj(&d, "reserve", 35_795));
    let (d, _) = h.build(&watch, &["reserve", "call", "--reserve", &reserve2, "--prices", "14.5,0,0,0", "--t0", "35700", "--script", &script(&h, "KpfStmtState")]);
    let stated = h.obj(&d, "stated call", 35_798);
    let (d, _) = h.build(&watch, &["statement", "apply", "--statement", &stated, "--reserve", &reserve2, "--script", &script(&h, "KpfStmtApply"), "--daa", "36500"]);
    let (called, call) = (h.obj(&d, "reserve", 36_510), h.obj(&d, "call", 36_510));
    // The entry is ended under the call; the marked position is undone; its note takes the leg out of the books.
    let (d, out) = h.build(&watch, &["reserve", "call-close", "--position", &entry2, "--call", &call, "--script", &script(&h, "KpfResCallVoidOpenLeg")]);
    assert!(out.contains("the leg opening is ended under the call"), "{out}");
    let (marked, call) = (h.obj(&d, "marked position", 36_520), h.obj(&d, "call", 36_520));
    let (d, out) = h.build(&watch, &["leg", "cancel", "--position", &marked, "--script", &script(&h, "KpfBackedCancelLeg")]);
    assert!(out.contains("the position has 1 leg(s) again"), "{out}");
    let (position2, note) = (h.obj(&d, "reserve-backed position", 36_530), h.obj(&d, "ledger note that a leg did not open", 36_530));
    let (d, _) = h.build(&watch, &["reserve", "apply-note", "--reserve", &called, "--ledger-note", &note, "--script", &script(&h, "KpfResApplyLeftCalled")]);
    let called2 = h.obj(&d, "reserve", 36_540);
    // The position is liquidated under the call, and its note applied: the ten units gained 45 KAS. (It has one leg:
    // by the script of one leg, `KpfResCallCloseOneLeg`; the other tests of this file give the script of six, which steps an
    // position of one leg as well.)
    let (d, out) = h.build(&watch, &["reserve", "call-close", "--position", &position2, "--call", &call, "--script", &script(&h, "KpfResCallCloseOneLeg")]);
    assert!(out.contains("its legs gained 45 KAS"), "{out}");
    let step = h.obj(&d, "ledger note of a call close", 36_550);
    let (_, out) = h.build(&watch, &["reserve", "apply-note", "--reserve", &called2, "--ledger-note", &step, "--script", &script(&h, "KpfResApplyLeftCalled")]);
    assert!(out.contains("a claim on the called reserve: 45 KAS of the first class"), "{out}");
}

/// Spot as margin at the command line (docs 16.12): a user's tokens enter its reserve-backed position as a token leg, a
/// vault born for them; they leave by the user's statement, whose ticket the vault pays.
#[test]
fn tokens_enter_a_position_and_leave_by_a_vault_note_at_the_command_line() {
    let mut h = H::new("spot");
    let funder = h.key("funder");
    let (me, exec, watch) = (h.key("me"), h.key("exec"), h.key("watch"));
    let committee_file = h.p("committee.json");
    h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &committee_file]);
    let feed = h.p("feed.txt");
    std::fs::write(&feed, FEED).unwrap();
    let market = h.p("market.json");
    h.ok(&["market", "create", "--committee", &committee_file, "--feed", &feed, "--out", &market]);
    let (lib_dir, _) = h.build(&funder, &["library", "create", "--copies", "1"]);
    let genesis = tx_file(&lib_dir);
    let (bd, _) = h.build(&funder, &["registry", "create", "--lib", &genesis, "--copies", "2"]);
    let (registry, anchors) = (tx_file(&bd), h.objs(&bd, "anchor", 33_060));
    let script = |h: &H, name: &str| h.obj(&lib_dir, &format!("script-{name}"), 33_050);
    let (d, out) = h.build(&exec, &["reserve", "open", "--lib", &genesis, "--anchor", &anchors[0], "--script", &script(&h, "KpfResOpen"), "--registry", &registry, "--market1", &market, "--held", "50", "--dispute-period", "600"]);
    let reserve0 = h.obj(&d, "reserve", 33_100);
    let seed = out.split("seed ").nth(1).and_then(|s| s.get(..64)).expect("the reserve's seed").to_string();
    let (d, _) = h.build(&me, &["position", "open", "--reserve", &reserve0, "--anchor", &anchors[1], "--script", &script(&h, "KpfBackedOpen"), "--registry", &registry, "--seed", &seed, "--market1", &market, "--key", &exec, "--a", &me, "--b", &exec, "--a-margin", "30", "--dispute-period", "600"]);
    let position0 = h.obj(&d, "reserve-backed position", 33_110);
    let coin = |h: &H, name: &str, daa: u64| -> String {
        let p = h.p(&format!("funding-{name}.json"));
        std::fs::write(&p, serde_json::to_string(&json!([{ "txid": format!("{:064x}", 0x5eed_5000u64 + daa), "index": 0, "amount": 100_000u64 * 100_000_000, "daa": daa }])).unwrap()).unwrap();
        p
    };
    let outd = h.p("out-entry1");
    h.ok(&["leg", "open", "--position", &position0, "--reserve", &reserve0, "--seed", &seed, "--market", &market, "--direction", "long", "--units", "10", "--price", "10", "--more", "0", "--t0", "33150", "--script", &script(&h, "KpfBackedOpenLeg"), "--key", &exec, "--funder", &me, "--funding", &coin(&h, "e1", 33_155), "--out-dir", &outd]);
    let entry = h.obj(&format!("{outd}/dry-run"), "statement", 33_160);
    let (d, _) = h.build(&watch, &["statement", "apply", "--statement", &entry, "--script", &script(&h, "KpfStmtApply"), "--daa", "33300"]);
    let position1 = h.obj(&d, "reserve-backed position", 33_310);
    // The user's tokens: 150 of a token (a file of the token's UTXO, as `kob` writes one).
    let scale = 100_000_000i64;
    let key = kpf_protocol::error::hex32(read(&me)["publicKey"].as_str().expect("the key file's public key")).unwrap();
    let state = kpf_protocol::kob::TokenState::p2pk(150 * scale, key, Default::default());
    let tokens = h.p("tokens.json");
    let mut v = read(&position1);
    for k in ["backed", "library", "state", "kind", "address"] {
        v.as_object_mut().unwrap().remove(k);
    }
    v["outpoint"]["index"] = json!(9);
    v["amount"] = json!(100_000_000u64);
    v["covenantId"] = json!("7c".repeat(32));
    v["redeem"] = json!(kpf_protocol::error::to_hex(&state.redeem()));
    std::fs::write(&tokens, serde_json::to_string(&v).unwrap()).unwrap();
    // A hundred of them enter the position at a discount of 20 %: its second leg, and a vault born for them.
    let (d, out) = h.build(&me, &["leg", "token-in", "--position", &position1, "--tokens", &tokens, "--amount", &(100 * scale).to_string(), "--disc", "2000", "--scale", &scale.to_string(), "--price-max", "1000000", "--key", &exec, "--script", &script(&h, "KpfBackedDepositToken")]);
    assert!(out.contains("enter the position as its leg 2"), "{out}");
    let (position2, vault) = (h.obj(&d, "reserve-backed position", 40_000), h.obj(&d, "vault", 40_000));
    let custody = h.objs(&d, "tokens", 40_000).into_iter().find(|f| f.contains("-out3-")).expect("the vault's tokens");
    assert!(h.ok(&["show", "--object", &vault]).contains("the vault of"));
    // They leave by the user's statement: a ticket, which the vault pays.
    let (d, _) = h.build(&me, &["leg", "token-out", "--position", &position2, "--leg", "2", "--prices", "10,10", "--t0", "41000", "--script", &script(&h, "KpfStmtState")]);
    let leaving = h.obj(&d, "statement", 41_010);
    let (d, _) = h.build(&watch, &["statement", "apply", "--statement", &leaving, "--script", &script(&h, "KpfStmtApply"), "--daa", "41200"]);
    let vault_note = h.obj(&d, "vault note of a token leg", 41_210);
    assert!(h.ok(&["show", "--object", &h.obj(&d, "reserve-backed position", 41_210)]).contains("long 10 units"));
    let (d, out) = h.build(&watch, &["leg", "vault-pay", "--vault", &vault, "--vault-note", &vault_note, "--tokens", &custody, "--position", &position2, "--leg", "2", "--script", &script(&h, "KpfBackedPayVaultNote")]);
    assert!(out.contains(&format!("the vault pays the vault note: {} of the token", 100 * scale)), "{out}");
    assert_eq!(h.objs(&d, "tokens", 41_220).len(), 1, "the tokens, in the hands of the ticket's key");
}

#[path = "auditT20_cli.rs"]
mod audit_t20;
#[path = "review_t22_exec.rs"]
mod review_t22;
#[path = "review_t22b.rs"]
mod review_t22b;
#[path = "auditT26_orders.rs"]
mod audit_t26;
#[path = "auditT27_cli.rs"]
mod audit_t27;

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
        let dir = std::env::temp_dir().join(format!("kpf-clearing-cli-{tag}-{}", std::process::id()));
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
    fn funding(&mut self, kas: u64) -> String {
        self.n += 1;
        let txid = format!("{:064x}", 0x5eed_0000u64 + self.n as u64);
        let path = self.p(&format!("funding-{}.json", self.n));
        std::fs::write(&path, serde_json::to_string(&json!([{ "txid": txid, "index": 0, "amount": kas * 100_000_000, "daa": 0 }])).unwrap()).unwrap();
        path
    }
    /// A builder funded by `funder` (100,000 KAS, fresh) into a fresh out-dir: the out-dir of its dry run, and what
    /// it printed.
    fn build(&mut self, funder: &str, args: &[&str]) -> (String, String) {
        let fund = self.funding(100_000);
        self.n += 1;
        let out = self.p(&format!("out{}", self.n));
        let mut a: Vec<&str> = args.to_vec();
        a.extend(["--funder", funder, "--funding", &fund, "--out-dir", &out]);
        let stdout = self.ok(&a);
        assert!(stdout.contains("not submitted"), "{stdout}");
        (format!("{out}/dry-run"), stdout)
    }
    fn refused(&mut self, funder: &str, args: &[&str]) -> String {
        let fund = self.funding(100_000);
        let mut a: Vec<&str> = args.to_vec();
        a.extend(["--funder", funder, "--funding", &fund]);
        self.fail(&a)
    }
    /// The files of `dir` whose names end with `kind`, their DAA set to `node daa`.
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

fn tx_file(dir: &str) -> String {
    std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).find(|p| p.to_string_lossy().ends_with("-tx.json")).unwrap_or_else(|| panic!("no transaction in {dir}")).display().to_string()
}
fn read(f: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap()
}
fn outputs(v: &Value) -> &Vec<Value> {
    let at = if v.get("outputs").is_some() { "" } else if v.get("tx").is_some_and(|t| t.get("outputs").is_some()) { "tx" } else { "transaction" };
    let t = if at.is_empty() { v } else { &v[at] };
    t["outputs"].as_array().unwrap_or_else(|| panic!("the file has no outputs"))
}
/// What the transaction of a dry run pays to a key, over all its outputs (sompi).
fn paid(dir: &str, key_file: &str) -> u64 {
    let v = read(&tx_file(dir));
    let k = read(key_file)["publicKey"].as_str().expect("a key file's publicKey").to_string();
    outputs(&v).iter().filter(|o| o["scriptPublicKey"].as_str().is_some_and(|s| s.contains(&k))).map(|o| o["value"].as_u64().unwrap()).sum()
}
const FEED: &str = "kpf feed definition v1\nquantity: example underlying\nunit: KAS per whole unit\nsources: median of three named public sources\ntime: the price at the DAA score t0, mapped to the accepting block's timestamp\nsessions: always open\n";
const KAS: u64 = 100_000_000;

#[test]
fn a_reserve_a_reserve_backed_position_that_is_added_to_and_ended_and_a_withdrawal() {
    let mut h = H::new("story");
    let funder = h.key("funder");
    let (me, exec, watch) = (h.key("me"), h.key("exec"), h.key("watch"));
    let committee_file = h.p("committee.json");
    h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &committee_file]);
    let feed = h.p("feed.txt");
    std::fs::write(&feed, FEED).unwrap();
    let market = h.p("market.json");
    h.ok(&["market", "create", "--committee", &committee_file, "--feed", &feed, "--out", &market]);
    let (lib_dir, _) = h.build(&funder, &["library", "create", "--copies", "1"]);
    let genesis = tx_file(&lib_dir);
    let (bd, _) = h.build(&funder, &["registry", "create", "--lib", &genesis, "--copies", "2"]);
    let (registry, anchors) = (tx_file(&bd), h.objs(&bd, "anchor", 33_060));
    let script = |h: &H, name: &str| h.obj(&lib_dir, &format!("script-{name}"), 33_050);

    // The clearing party opens a reserve of 50 KAS.
    let (d, out) = h.build(&exec, &["reserve", "open", "--lib", &genesis, "--anchor", &anchors[0], "--script", &script(&h, "KpfResOpen"), "--registry", &registry, "--market1", &market, "--held", "50", "--dispute-period", "600"]);
    assert!(out.contains("holds 50 KAS in it"), "{out}");
    let reserve0 = h.obj(&d, "reserve", 33_100);
    let seed = out.split("seed ").nth(1).and_then(|s| s.get(..64)).expect("the reserve's seed").to_string();
    // A user opens a reserve-backed position against it with 20 KAS of its own. Another key than the reserve's holder as side
    // B is refused; and a reserve-backed position has nothing of a second party's.
    let open_c = script(&h, "KpfBackedOpen");
    let open = |b: &str, more: &[&str]| -> Vec<String> {
        let mut v = vec!["position", "open", "--reserve", &reserve0, "--anchor", &anchors[1], "--script", &open_c, "--registry", &registry, "--seed", &seed, "--market1", &market, "--key", b, "--a", &me, "--b", b, "--a-margin", "20", "--dispute-period", "600"];
        v.extend(more);
        v.into_iter().map(String::from).collect()
    };
    fn strs(v: &[String]) -> Vec<&str> {
        v.iter().map(String::as_str).collect()
    }
    let v = open(&watch, &[]);
    let err = h.refused(&me, &strs(&v));
    assert!(err.contains("is not the holder of --reserve"), "{err}");
    let v = open(&exec, &["--b-margin", "2"]);
    let err = h.refused(&me, &strs(&v));
    assert!(err.contains("b-margin"), "{err}");
    let v = open(&exec, &[]);
    let (d, _) = h.build(&me, &strs(&v));
    let position0 = h.obj(&d, "reserve-backed position", 33_110);
    // The user adds 3 KAS; the clearing party adds to its reserve, not to the position.
    let err = h.refused(&exec, &["position", "deposit", "--lib-unchecked", "--registry-unchecked", "--position", &position0, "--script", &script(&h, "KpfBackedDeposit"), "--side", "b", "--amount", "3"]);
    assert!(err.contains("nothing of a second party's"), "{err}");
    let (d, out) = h.build(&me, &["position", "deposit", "--lib-unchecked", "--registry-unchecked", "--position", &position0, "--script", &script(&h, "KpfBackedDeposit"), "--amount", "3"]);
    assert!(out.contains("23 KAS"), "{out}");
    let position = h.obj(&d, "reserve-backed position", 33_120);
    // (The statements of the old form are not made on a reserve-backed position: it has kinds of its own, whose commands
    // are not here yet. docs/ARCHITECTURE.md 14.8.)
    // (Review T31: of 33,100, a time of the members' grid, where it was 33,150: refused for what it is, not its time.)
    let err = h.refused(&me, &["position", "withdraw", "--position", &position, "--script", &script(&h, "KpfStmtState"), "--side", "a", "--prices", "13", "--t0", "33100", "--amount", "1"]);
    // (Step E1: a reserve-backed position takes its own kinds here now; one with no leg has nothing to take.)
    assert!(!err.is_empty() && !err.contains("off the members' grid"), "{err}");
    // The user ends the position, which has no leg: its 23 KAS.
    let (d, out) = h.build(&me, &["position", "close", "--position", &position, "--script", &script(&h, "KpfBackedCloseEmpty"), "--side", "a"]);
    assert!(out.contains("ended: 23 KAS to its user"), "{out}");
    assert!(paid(&d, &me) >= 23 * KAS);

    // The clearing party withdraws what the reserve holds above its requirement (no leg is in its books: all of its 50
    // KAS), by a statement that is applied after the dispute period.
    // (Step 1: of a time of the members' grid; one off it is refused.)
    let err = h.refused(&exec, &["reserve", "withdraw", "--reserve", &reserve0, "--script", &script(&h, "KpfStmtState"), "--prices", "0,0,0,0", "--t0", "33330"]);
    assert!(err.contains("off the members' grid"), "{err}");
    let (d, out) = h.build(&exec, &["reserve", "withdraw", "--reserve", &reserve0, "--script", &script(&h, "KpfStmtState"), "--prices", "0,0,0,0", "--t0", "33400"]);
    assert!(out.contains("withdraws 50 KAS"), "{out}");
    let draw = h.obj(&d, "stated withdrawal", 33_410);
    let out = h.ok(&["show", "--object", &draw, "--prices", "0,0,0,0"]);
    assert!(out.contains("the statement is the rule's"), "{out}");
    let (d, _) = h.build(&watch, &["statement", "apply", "--statement", &draw, "--script", &script(&h, "KpfStmtApply"), "--daa", "34100"]);
    assert_eq!(paid(&d, &exec), 50 * KAS + 5 * KAS, "the amount and the bond (a tenth of what the reserve held)");
    // Another key than the owner's states no withdrawal the tool builds.
    let err = h.refused(&watch, &["reserve", "withdraw", "--reserve", &reserve0, "--script", &script(&h, "KpfStmtState"), "--prices", "0,0,0,0", "--t0", "33400", "--amount", "1"]);
    assert!(err.contains("a withdrawal is stated by the reserve's holder alone"), "{err}");
}

/// Step E1: a futures leg enters a reserve-backed position by a statement made with the reserve, and leaves it by the
/// position's own statement, at the command line; the note it writes is applied to the reserve.
#[test]
fn a_leg_enters_a_reserve_backed_position_and_leaves_it_at_the_command_line() {
    let mut h = H::new("leg");
    let funder = h.key("funder");
    let (me, exec, watch) = (h.key("me"), h.key("exec"), h.key("watch"));
    let committee_file = h.p("committee.json");
    h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &committee_file]);
    let feed = h.p("feed.txt");
    std::fs::write(&feed, FEED).unwrap();
    let market = h.p("market.json");
    h.ok(&["market", "create", "--committee", &committee_file, "--feed", &feed, "--out", &market]);
    let (lib_dir, _) = h.build(&funder, &["library", "create", "--copies", "1"]);
    let genesis = tx_file(&lib_dir);
    let (bd, _) = h.build(&funder, &["registry", "create", "--lib", &genesis, "--copies", "2"]);
    let (registry, anchors) = (tx_file(&bd), h.objs(&bd, "anchor", 33_060));
    let script = |h: &H, name: &str| h.obj(&lib_dir, &format!("script-{name}"), 33_050);
    let (d, out) = h.build(&exec, &["reserve", "open", "--lib", &genesis, "--anchor", &anchors[0], "--script", &script(&h, "KpfResOpen"), "--registry", &registry, "--market1", &market, "--held", "50", "--dispute-period", "600"]);
    let reserve0 = h.obj(&d, "reserve", 33_100);
    let seed = out.split("seed ").nth(1).and_then(|s| s.get(..64)).expect("the reserve's seed").to_string();
    let (d, _) = h.build(&me, &["position", "open", "--reserve", &reserve0, "--anchor", &anchors[1], "--script", &script(&h, "KpfBackedOpen"), "--registry", &registry, "--seed", &seed, "--market1", &market, "--key", &exec, "--a", &me, "--b", &exec, "--a-margin", "20", "--dispute-period", "600"]);
    let position0 = h.obj(&d, "reserve-backed position", 33_110);
    // A long of 10 units from 10 enters, with 5 KAS more: stated with the reserve, whose books have the leg.
    // (An entry's time is not ahead of the chain: it is funded with a coin that landed at or after it.)
    let (fund, outd) = (h.p("funding-entry.json"), h.p("out-entry"));
    std::fs::write(&fund, serde_json::to_string(&json!([{ "txid": format!("{:064x}", 0x5eed_ffffu64), "index": 0, "amount": 100_000u64 * 100_000_000, "daa": 33_155 }])).unwrap()).unwrap();
    let out = h.ok(&["leg", "open", "--position", &position0, "--reserve", &reserve0, "--seed", &seed, "--market", &market, "--direction", "long", "--units", "10", "--price", "10", "--more", "5", "--t0", "33150", "--script", &script(&h, "KpfBackedOpenLeg"), "--key", &exec, "--funder", &me, "--funding", &fund, "--out-dir", &outd]);
    let d = format!("{outd}/dry-run");
    assert!(out.contains("a leg is opened"), "{out}");
    let (entry, reserve1) = (h.obj(&d, "statement", 33_160), h.obj(&d, "reserve", 33_160));
    // (Review T31-4: the tool states an entry at the last time of the members' grid no later than its coin's landing,
    // so that its price point is cited (`reserve_cmds::entry_t0`, with a node): of 33,100 with the coin that landed at
    // 33,155, taken; of 33,200, a time of the grid after the coin's landing, refused.)
    let enter_at = |h: &H, t0: &str, dir: &str| -> Vec<String> {
        ["leg", "open", "--position", &position0, "--reserve", &reserve0, "--seed", &seed, "--market", &market, "--direction", "long", "--units", "10", "--price", "10", "--more", "5", "--t0", t0, "--script", &script(h, "KpfBackedOpenLeg"), "--key", &exec, "--funder", &me, "--funding", &fund, "--out-dir", &h.p(dir)].iter().map(|s| s.to_string()).collect()
    };
    let args = enter_at(&h, "33100", "out-entry-grid");
    let out = h.ok(&args.iter().map(|s| s.as_str()).collect::<Vec<_>>());
    assert!(out.contains("a leg is opened") && out.contains("for the time 33100"), "{out}");
    let args = enter_at(&h, "33200", "out-entry-after");
    let err = h.fail(&args.iter().map(|s| s.as_str()).collect::<Vec<_>>());
    assert!(err.contains("an entry's time is not ahead of the chain"), "an entry of a time after its coin's landing: {err}");
    let (d, _) = h.build(&watch, &["statement", "apply", "--statement", &entry, "--script", &script(&h, "KpfStmtApply"), "--daa", "33300"]);
    let position1 = h.obj(&d, "reserve-backed position", 40_000);
    let out = h.ok(&["show", "--object", &position1]);
    assert!(out.contains("25 KAS"), "{out}");
    // It leaves at 10: the position's own statement, applied; its note to the reserve, applied.
    let (d, _) = h.build(&me, &["leg", "close", "--position", &position1, "--leg", "1", "--prices", "10", "--t0", "40100", "--script", &script(&h, "KpfStmtState")]);
    let leaving = h.obj(&d, "statement", 40_110);
    let (d, out) = h.build(&watch, &["statement", "apply", "--statement", &leaving, "--script", &script(&h, "KpfStmtApply"), "--daa", "40300"]);
    assert!(out.contains("it writes ledger notes to the reserve"), "{out}");
    // (Docs 15.21: 5 KAS of the leaving's bond are in its note, and the note's application pays them to the user.)
    assert!(out.contains("and 5 KAS are in the note"), "{out}");
    let (position2, note) = (h.obj(&d, "reserve-backed position", 40_310), h.obj(&d, "ledger note that legs left", 40_310));
    let out = h.ok(&["show", "--object", &position2]);
    assert!(out.contains("25 KAS") || out.contains("24."), "{out}");
    let reserve1 = { let _ = &reserve1; h.obj(&std::path::Path::new(&reserve1).parent().unwrap().display().to_string(), "reserve", 40_310) };
    let (d, _) = h.build(&watch, &["reserve", "apply-note", "--reserve", &reserve1, "--ledger-note", &note, "--script", &script(&h, "KpfResApplyLeft")]);
    assert!(paid(&d, &me) >= 5 * KAS, "the note's key is paid the 5 KAS the note held for it: {}", paid(&d, &me));
    let out = h.ok(&["show", "--object", &h.obj(&d, "reserve", 40_320)]);
    assert!(out.contains("reserve"), "{out}");
}

/// Step E6 (docs 15.17): the Executor of positions keeps house over its folder. A statement on a position of its
/// reserve is applied once it stood its dispute period and not before; one that landed outside its max delay is
/// ended; a step is stated on a position that is below its maintenance at the round's price, and none at a price
/// where it is not.
#[test]
fn an_executor_of_positions_keeps_house_over_its_folder_at_the_command_line() {
    let mut h = H::new("keep");
    let funder = h.key("funder");
    let (me, exec, watch) = (h.key("me"), h.key("exec"), h.key("watch"));
    let committee_file = h.p("committee.json");
    h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &committee_file]);
    let feed = h.p("feed.txt");
    std::fs::write(&feed, FEED).unwrap();
    let market = h.p("market.json");
    h.ok(&["market", "create", "--committee", &committee_file, "--feed", &feed, "--out", &market]);
    let (lib_dir, _) = h.build(&funder, &["library", "create", "--copies", "1"]);
    let genesis = tx_file(&lib_dir);
    let (bd, _) = h.build(&funder, &["registry", "create", "--lib", &genesis, "--copies", "2"]);
    let (registry, anchors) = (tx_file(&bd), h.objs(&bd, "anchor", 33_060));
    let script = |h: &H, name: &str| h.obj(&lib_dir, &format!("script-{name}"), 33_050);
    let (d, out) = h.build(&exec, &["reserve", "open", "--lib", &genesis, "--anchor", &anchors[0], "--script", &script(&h, "KpfResOpen"), "--registry", &registry, "--market1", &market, "--held", "50", "--dispute-period", "600"]);
    let reserve0 = h.obj(&d, "reserve", 33_100);
    let seed = out.split("seed ").nth(1).and_then(|s| s.get(..64)).expect("the reserve's seed").to_string();
    let (d, _) = h.build(&me, &["position", "open", "--reserve", &reserve0, "--anchor", &anchors[1], "--script", &script(&h, "KpfBackedOpen"), "--registry", &registry, "--seed", &seed, "--market1", &market, "--key", &exec, "--a", &me, "--b", &exec, "--a-margin", "20", "--dispute-period", "600"]);
    let position0 = h.obj(&d, "reserve-backed position", 33_110);
    let (fund, outd) = (h.p("funding-entry.json"), h.p("out-entry"));
    std::fs::write(&fund, serde_json::to_string(&json!([{ "txid": format!("{:064x}", 0x5eed_ffffu64), "index": 0, "amount": 100_000u64 * 100_000_000, "daa": 33_155 }])).unwrap()).unwrap();
    h.ok(&["leg", "open", "--position", &position0, "--reserve", &reserve0, "--seed", &seed, "--market", &market, "--direction", "long", "--units", "10", "--price", "10", "--more", "5", "--t0", "33150", "--script", &script(&h, "KpfBackedOpenLeg"), "--key", &exec, "--funder", &me, "--funding", &fund, "--out-dir", &outd]);
    let d = format!("{outd}/dry-run");
    let (entry, reserve1) = (h.obj(&d, "statement", 33_160), h.obj(&d, "reserve", 33_160));
    for name in ["KpfStmtApply", "KpfStmtVoid", "KpfStmtState", "KpfStmtDisputePoint", "KpfBackedAnswerWithdrawClose"] {
        script(&h, name);
    }
    // A round over a folder: the files given, the chain's time said; the most a step's bond is, 10 KAS.
    let bond_max = std::cell::Cell::new("10");
    let what = std::cell::Cell::new("apply,void,liquidate,lapse,dismiss");
    let price_log = std::cell::RefCell::new(String::new());
    // (Who sends the round, and the reserve it serves: the watcher of reserve 1, unless a part says otherwise. Step 1:
    // a step is stated by the position's user or its reserve's holder alone.)
    let by = std::cell::RefCell::new(watch.clone());
    let serves = std::cell::RefCell::new(reserve1.clone());
    let round = |h: &mut H, files: &[&str], now: &str, price: &str| {
        h.n += 1;
        let folder = h.p(&format!("xdir{}", h.n));
        std::fs::create_dir_all(&folder).unwrap();
        for f in files {
            std::fs::copy(f, std::path::Path::new(&folder).join(std::path::Path::new(f).file_name().unwrap())).unwrap();
        }
        let (fund, out) = (h.funding(100_000), h.p(&format!("keep{}", h.n)));
        let (log, sender, reserve) = (price_log.borrow().clone(), by.borrow().clone(), serves.borrow().clone());
        let mut args = vec!["executor", "run", "--jobs", what.get(), "--bond-max", bond_max.get(), "--dir", &folder, "--reserve", &reserve, "--market", &market, "--price", price, "--rounds", "1", "--now", now, "--daa", now, "--scripts", &lib_dir, "--funder", &sender, "--funding", &fund, "--out-dir", &out];
        if !log.is_empty() {
            args.extend(["--price-log", &log]);
        }
        let text = h.ok(&args);
        (text, format!("{out}/dry-run"))
    };
    // The entry landed at 33,160 and its dispute period is 600: at 33,180 and at 33,700 nothing is done; at 33,800
    // it is applied (step 1: the least dispute period; it was 50, and applied at 33,300).
    let (out, _) = round(&mut h, &[&entry, &reserve1], "33180", "10");
    assert!(out.contains("keep: nothing to do this round") && !out.contains("KEPT"), "{out}");
    let (out, _) = round(&mut h, &[&entry, &reserve1], "33700", "10");
    assert!(out.contains("keep: nothing to do this round") && !out.contains("KEPT"), "{out}");
    let (out, d) = round(&mut h, &[&entry, &reserve1], "33800", "10");
    assert!(out.contains("KEPT: statement apply"), "{out}");
    let position1 = h.obj(&d, "reserve-backed position", 40_000);
    // The position: a long of 10 from 10 with 25 KAS. At 10 and at 8 no step is due; at 7.8 it is worth 3 KAS, below
    // its maintenance: a step is stated, by the reserve's holder (step 1: a watcher that is neither the position's user
    // nor its reserve's holder states none, and says so), of a time of the members' grid.
    let (out, _) = round(&mut h, &[&position1, &reserve1], "41000", "7.8");
    assert!(out.contains("is stated by side A or by side B, its reserve's owner, alone: the funder is neither") && !out.contains("KEPT"), "{out}");
    *by.borrow_mut() = exec.clone();
    for (price, due) in [("10", false), ("8", false), ("7.8", true)] {
        let (out, _) = round(&mut h, &[&position1, &reserve1], "41000", price);
        assert_eq!(out.contains("KEPT: position liquidate"), due, "at {price}: {out}");
        assert!(!due || out.contains("for the time 40900 "), "the step is of the grid's time 40,900: {out}");
    }
    // A step whose bond is over `--bond-max` is not stated, and `liq` asks for the limit (review T22, A6).
    bond_max.set("0.01");
    let (out, _) = round(&mut h, &[&position1, &reserve1], "41000", "7.8");
    assert!(out.contains("over --bond-max: not stated") && !out.contains("KEPT"), "{out}");
    bond_max.set("10");
    *by.borrow_mut() = watch.clone();
    // A leaving stated at 12 where the round's price is 10 (its time 41,000, landed at 41,010, the last time to
    // dispute it 41,700; the tolerance is far under the 20 % between them): this loop does not apply it, whatever
    // its age, and with `dispute` it disputes the leg's price, while a dispute lands in time. One stated at 10.1 is
    // applied (live run 25). (Step 1: the rounds after its period are at 41,800, where they were at 41,200.)
    let (ld, _) = h.build(&me, &["leg", "close", "--position", &position1, "--leg", "1", "--prices", "12", "--t0", "41000", "--script", &script(&h, "KpfStmtState")]);
    let wrong = h.obj(&ld, "statement", 41_010);
    let (out, _) = round(&mut h, &[&wrong, &reserve1], "41800", "10");
    assert!(out.contains("this loop does not apply it") && out.contains("--point 2") && !out.contains("KEPT"), "{out}");
    what.set("apply,dispute");
    let (out, _) = round(&mut h, &[&wrong, &reserve1], "41020", "10");
    assert!(out.contains("KEPT: statement dispute") && !out.contains("statement apply"), "{out}");
    let (out, _) = round(&mut h, &[&wrong, &reserve1], "41800", "10");
    assert!(out.contains("this loop does not apply it") && !out.contains("KEPT"), "too late to dispute, and still not applied: {out}");
    let (ld, _) = h.build(&me, &["leg", "close", "--position", &position1, "--leg", "1", "--prices", "10.1", "--t0", "41000", "--script", &script(&h, "KpfStmtState")]);
    let near = h.obj(&ld, "statement", 41_010);
    let (out, _) = round(&mut h, &[&near, &reserve1], "41800", "10");
    assert!(out.contains("KEPT: statement apply"), "{out}");
    // (A statement of a time before the one its position says: refused with that time and how long. Live run 27.)
    let change = script(&h, "KpfStmtState");
    let err = h.refused(&me, &["leg", "close", "--position", &position1, "--leg", "1", "--prices", "10", "--t0", "0", "--script", &change]);
    assert!(err.contains("states nothing of a time before") && err.contains("DAA after this statement's time"), "{err}");
    // `--feed-log FILE` (docs 15.23): with no `--t0` and no `--prices` a statement is of the feed's last tick and
    // at that tick's reading. A feed whose last tick is old states nothing.
    let now_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64;
    let tl = h.p("ticks.jsonl");
    std::fs::write(&tl, format!("{{\"tick\": 40980, \"t\": {}, \"p\": 11}}\n{{\"tick\": 41000, \"t\": {}, \"p\": 12}}\n", now_ms - 4_000, now_ms - 1_000)).unwrap();
    let (td, out) = h.build(&me, &["leg", "close", "--position", &position1, "--leg", "1", "--feed-log", &tl, "--script", &change]);
    assert!(out.contains("the feed's reading at 41000: the statement is of that time, at 12 KAS"), "{out}");
    let by_tick = read(&h.obj(&td, "statement", 41_010));
    let (hd, _) = h.build(&me, &["leg", "close", "--position", &position1, "--leg", "1", "--prices", "12", "--t0", "41000", "--script", &change]);
    let by_hand = read(&h.obj(&hd, "statement", 41_010));
    assert_eq!(by_tick["redeem"], by_hand["redeem"], "the statement of the tick is the one its user would have given by hand");
    std::fs::write(&tl, format!("{{\"tick\": 41000, \"t\": {}, \"p\": 12}}\n", now_ms - 60_000)).unwrap();
    let err = h.refused(&me, &["leg", "close", "--position", &position1, "--leg", "1", "--feed-log", &tl, "--script", &change]);
    assert!(err.contains("the feed's last reading (41000) was read") && err.contains("nothing is stated at a price of the past"), "{err}");
    // (Review T31-3: a tick of the grid older than the max delay less sixty DAA, 40 here, is passed over for the next,
    // waited for in the log, as the node's path waits for the chain; with no node its age is told by when the feed
    // read it. Read 5 s ago, 50 DAA, with the next written while the command waits: the statement is of the next.
    // With none written: refused after twelve seconds, nothing stated late.)
    let ms = || std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64;
    std::fs::write(&tl, format!("{{\"tick\": 41000, \"t\": {}, \"p\": 12}}\n{{\"tick\": 41040, \"t\": {}, \"p\": 12}}\n", ms() - 5_000, ms() - 500)).unwrap();
    let writer = {
        let tl = tl.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(2_500));
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64;
            let text = std::fs::read_to_string(&tl).unwrap();
            std::fs::write(&tl, format!("{text}{{\"tick\": 41100, \"t\": {now}, \"p\": 12}}\n")).unwrap();
        })
    };
    let (_, out) = h.build(&me, &["leg", "close", "--position", &position1, "--leg", "1", "--feed-log", &tl, "--script", &change]);
    writer.join().unwrap();
    assert!(out.contains("the feed's last reading of the grid, 41000, is") && out.contains("the next grid time is waited for") && out.contains("the feed's reading at 41100: the statement is of that time, at 12 KAS"), "{out}");
    assert!(out.contains("for the time 41100"), "{out}");
    std::fs::write(&tl, format!("{{\"tick\": 41000, \"t\": {}, \"p\": 12}}\n{{\"tick\": 41040, \"t\": {}, \"p\": 12}}\n", ms() - 5_000, ms() - 500)).unwrap();
    let err = h.refused(&me, &["leg", "close", "--position", &position1, "--leg", "1", "--feed-log", &tl, "--script", &change]);
    assert!(err.contains("REFUSED: the feed's last reading of the price grid, 41000, was") && err.contains("by when the feed read it") && err.contains("no later time of the grid came in twelve seconds") && err.contains("would land late"), "{err}");
    // With the feed's log (`--price-log`) a statement is held to the feed's reading of its own time, not to the
    // round's price. The leaving at 12 is of the time 41,000, 80 s before a round at 41,800. The log said 10 then
    // and the round says 12: not applied. The log said 12 then and the round says 10: applied. A reading a minute
    // from its time is none: held to the round's price.
    let ms = || std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64;
    let logged = |h: &H, name: &str, secs_ago: i64, p: &str| {
        let f = h.p(name);
        std::fs::write(&f, format!("{{\"t\": {}, \"p\": 9.5}}\nnot a line\n{{\"t\": {}, \"p\": {p}, \"venue\": 1.5}}\n", ms() - 300_000, ms() - secs_ago * 1000)).unwrap();
        f
    };
    *price_log.borrow_mut() = logged(&h, "log-a.jsonl", 80, "10");
    let (out, _) = round(&mut h, &[&wrong, &reserve1], "41800", "12");
    assert!(out.contains("from the feed's of its time: this loop does not apply it") && !out.contains("KEPT"), "{out}");
    *price_log.borrow_mut() = logged(&h, "log-b.jsonl", 80, "12");
    let (out, _) = round(&mut h, &[&wrong, &reserve1], "41800", "10");
    assert!(out.contains("KEPT: statement apply"), "{out}");
    *price_log.borrow_mut() = logged(&h, "log-c.jsonl", 140, "12");
    let (out, _) = round(&mut h, &[&wrong, &reserve1], "41800", "10");
    assert!(out.contains("from the round's: this loop does not apply it") && !out.contains("KEPT"), "{out}");
    // A reading that says a tick of the chain's clock (docs 15.23: `tools/feed --tick`): a statement of that tick's
    // time is held to that reading whatever the clock of whoever wrote it said, before any reading near in time.
    // The leaving is of the time 41,000. The tick 41,000 read 12 and a reading 80 s from it by the clock read 10:
    // applied. The tick read 10 and the reading near in time 12: not applied, and the loop says by which.
    let ticked = |h: &H, name: &str, tick_p: &str, near_p: &str| {
        let f = h.p(name);
        std::fs::write(&f, format!("{{\"tick\": 41000, \"t\": {}, \"p\": {tick_p}}}
{{\"t\": {}, \"p\": {near_p}}}
", ms() - 500_000, ms() - 80_000)).unwrap();
        f
    };
    *price_log.borrow_mut() = ticked(&h, "log-d.jsonl", "12", "10");
    let (out, _) = round(&mut h, &[&wrong, &reserve1], "41800", "10");
    assert!(out.contains("KEPT: statement apply"), "{out}");
    *price_log.borrow_mut() = ticked(&h, "log-e.jsonl", "10", "12");
    let (out, _) = round(&mut h, &[&wrong, &reserve1], "41800", "12");
    assert!(out.contains("from the feed's reading at its grid time: this loop does not apply it") && !out.contains("KEPT"), "{out}");
    price_log.borrow_mut().clear();
    what.set("apply,void,liquidate,lapse,dismiss");
    // A dispute of the entry (its time is 33,150, and 33,850 the last time to dispute it). One that landed by then
    // and nobody answered lapses; one that landed after is dismissed, at once (review T22, A2).
    let (pd, _) = h.build(&watch, &["statement", "dispute", "--lib-unchecked", "--registry-unchecked", "--statement", &entry, "--point", "1", "--script", &script(&h, "KpfStmtDisputePoint")]);
    let f = h.obj(&pd, "disputed statement", 33_250);
    let (out, _) = round(&mut h, &[&f, &reserve1], "33900", "10");
    assert!(out.contains("KEPT: statement lapse") && !out.contains("statement dismiss"), "{out}");
    let f = h.obj(&pd, "disputed statement", 33_900);
    let (out, d) = round(&mut h, &[&f, &reserve1], "33910", "10");
    assert!(out.contains("KEPT: statement dismiss") && !out.contains("statement lapse"), "{out}");
    // (The statement stands again: the next round applies it at once.)
    let f = h.obj(&d, "statement", 33_920);
    let (out, _) = round(&mut h, &[&f, &reserve1], "33930", "10");
    assert!(out.contains("KEPT: statement apply"), "{out}");
    // The same statement, had it landed at 33,300 (its time is 33,150): it is ended as late, and not applied.
    let late = h.obj(&std::path::Path::new(&entry).parent().unwrap().display().to_string(), "statement", 33_300);
    let (out, _) = round(&mut h, &[&late, &reserve1], "33400", "10");
    assert!(out.contains("KEPT: statement void") && !out.contains("KEPT: statement apply"), "{out}");
    // The loop knows its reserve by the id it read where it began (live run 23): the file given is the folder's
    // own, and is gone from it before the second round (as where a round's own transaction spent it and the
    // folder moved it away); the reserve's file of now is another, and the second round keeps house by it.
    h.n += 1;
    let folder = h.p(&format!("xdir{}", h.n));
    std::fs::create_dir_all(&folder).unwrap();
    let given = std::path::Path::new(&folder).join("given-reserve.json");
    std::fs::copy(&reserve1, &given).unwrap();
    std::fs::copy(&reserve1, std::path::Path::new(&folder).join("now-reserve.json")).unwrap();
    std::fs::copy(&entry, std::path::Path::new(&folder).join("entry-statement.json")).unwrap();
    let (fund, out) = (h.funding(100_000), h.p("keep-two"));
    let child = Command::new(env!("CARGO_BIN_EXE_kpf")).args(["executor", "run", "--jobs", "void", "--dir", &folder, "--reserve", &given.display().to_string(), "--rounds", "2", "--every", "10", "--now", "33400", "--daa", "33400", "--scripts", &lib_dir, "--funder", &watch, "--funding", &fund, "--out-dir", &out]).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn().expect("run kpf");
    std::thread::sleep(std::time::Duration::from_secs(4));
    std::fs::remove_file(&given).unwrap();
    let o = child.wait_with_output().unwrap();
    let text = String::from_utf8_lossy(&o.stdout).into_owned();
    assert!(o.status.success() && text.matches("KEPT: statement void").count() == 2 && !text.contains("keeps no house"), "{text}\n{}", String::from_utf8_lossy(&o.stderr));
    // Step 1 (docs/DESIGN-STEP1-HARDENING.md). (a) The loop answers at once a disputed end or row of a statement,
    // whoever's: the leaving at 10.1, disputed at its end by the watcher, is answered RIGHT by a round (K1; a shield
    // of a right point undone while the statement can still be disputed: Z7).
    let (pd, _) = h.build(&watch, &["statement", "dispute", "--lib-unchecked", "--registry-unchecked", "--statement", &near, "--point", "0", "--script", &script(&h, "KpfStmtDisputePoint")]);
    let disputed = h.obj(&pd, "disputed statement", 41_020);
    what.set("answer");
    let (out, _) = round(&mut h, &[&disputed, &reserve1], "41030", "10");
    assert!(out.contains("KEPT: statement answer") && out.contains("is RIGHT"), "{out}");
    // (b) It watches every position and reserve of the registry: a loop that serves another reserve of it disputes the
    // leaving at 12, on a position of reserve 1.
    let (d2, _) = h.build(&exec, &["reserve", "open", "--lib", &genesis, "--anchor", &anchors[0], "--script", &script(&h, "KpfResOpen"), "--registry", &registry, "--market1", &market, "--held", "5", "--dispute-period", "700"]);
    let other = h.obj(&d2, "reserve", 33_100);
    *serves.borrow_mut() = other.clone();
    what.set("dispute");
    let (out, _) = round(&mut h, &[&wrong, &other], "41020", "10");
    assert!(out.contains("KEPT: statement dispute"), "a statement on a position of another reserve of the registry: {out}");
    *serves.borrow_mut() = reserve1.clone();
    // (c) The tool's refusals: a dispute period below 600 DAA, a time off the members' grid, a step by a key that is
    // neither the position's user's nor its reserve's holder's.
    let err = h.refused(&exec, &["reserve", "open", "--lib", &genesis, "--anchor", &anchors[0], "--script", &script(&h, "KpfResOpen"), "--registry", &registry, "--market1", &market, "--held", "50", "--dispute-period", "599"]);
    assert!(err.contains("dispute period of 599 DAA, below 600"), "{err}");
    let err = h.refused(&me, &["position", "open", "--reserve", &reserve0, "--anchor", &anchors[1], "--script", &script(&h, "KpfBackedOpen"), "--registry", &registry, "--seed", &seed, "--market1", &market, "--key", &exec, "--a", &me, "--b", &exec, "--a-margin", "20", "--dispute-period", "599"]);
    assert!(err.contains("dispute period of 599 DAA, below 600"), "{err}");
    let err = h.refused(&me, &["leg", "close", "--position", &position1, "--leg", "1", "--prices", "10", "--t0", "41050", "--script", &change]);
    assert!(err.contains("off the members' grid of 100 DAA") && err.contains("State at 41000 or 41100"), "{err}");
    let err = h.refused(&watch, &["position", "liquidate", "--position", &position1, "--leg", "1", "--prices", "7.8", "--t0", "41000", "--script", &change]);
    assert!(err.contains("stated by side A or by side B, its reserve's owner, alone"), "{err}");
    // `--jobs` of an unknown word is refused, and a round that does not take asks for no limit.
    let err = h.fail(&["executor", "run", "--jobs", "sweep", "--dir", &h.p("xdir1"), "--reserve", &reserve1, "--rounds", "1"]);
    assert!(err.contains("--jobs `sweep`"), "{err}");
    let err = h.fail(&["executor", "run", "--jobs", "liquidate", "--dir", &h.p("xdir1"), "--reserve", &reserve1, "--rounds", "1"]);
    assert!(err.contains("--bond-max KAS is required"), "{err}");
}

/// Step E2: an option at the command line. Its series is put into the reserve's books (kept in the reserve's file), a
/// held call enters a reserve-backed position, its day's leaf is written "none" from the fallback's time, and the leg is
/// ended: it leaves the position and its row.
#[test]
fn an_option_is_listed_entered_and_ended_at_its_day_at_the_command_line() {
    let mut h = H::new("option");
    let funder = h.key("funder");
    let (me, exec, watch) = (h.key("me"), h.key("exec"), h.key("watch"));
    let committee_file = h.p("committee.json");
    h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &committee_file]);
    let feed = h.p("feed.txt");
    std::fs::write(&feed, FEED).unwrap();
    let market = h.p("market.json");
    h.ok(&["market", "create", "--committee", &committee_file, "--feed", &feed, "--out", &market]);
    let (lib_dir, _) = h.build(&funder, &["library", "create", "--copies", "1"]);
    let genesis = tx_file(&lib_dir);
    let (bd, _) = h.build(&funder, &["registry", "create", "--lib", &genesis, "--copies", "2"]);
    let (registry, anchors) = (tx_file(&bd), h.objs(&bd, "anchor", 33_060));
    let script = |h: &H, name: &str| h.obj(&lib_dir, &format!("script-{name}"), 33_050);
    let (d, out) = h.build(&exec, &["reserve", "open", "--lib", &genesis, "--anchor", &anchors[0], "--script", &script(&h, "KpfResOpen"), "--registry", &registry, "--market1", &market, "--held", "50", "--dispute-period", "600"]);
    let reserve0 = h.obj(&d, "reserve", 33_100);
    let seed = out.split("seed ").nth(1).and_then(|s| s.get(..64)).expect("the reserve's seed").to_string();
    let (d, _) = h.build(&me, &["position", "open", "--reserve", &reserve0, "--anchor", &anchors[1], "--script", &script(&h, "KpfBackedOpen"), "--registry", &registry, "--seed", &seed, "--market1", &market, "--key", &exec, "--a", &me, "--b", &exec, "--a-margin", "20", "--dispute-period", "600"]);
    let position0 = h.obj(&d, "reserve-backed position", 33_110);
    // (A coin that landed at a time: an entry's time is not ahead of the chain, and "none" waits for its time.)
    let coin = |h: &H, name: &str, daa: u64| -> String {
        let p = h.p(&format!("funding-{name}.json"));
        std::fs::write(&p, serde_json::to_string(&json!([{ "txid": format!("{:064x}", 0x5eed_f000u64 + daa), "index": 0, "amount": 100_000u64 * 100_000_000, "daa": daa }])).unwrap()).unwrap();
        p
    };
    // The owner lists the series: calls at 11 of the day 40,000. The file of the reserve has its books.
    let series = ["--market", &market, "--expiry", "40000", "--kind", "call", "--strike", "11"];
    let mut v = vec!["reserve", "row", "--reserve", &reserve0, "--script"];
    let row_in = script(&h, "KpfResPutRowOption");
    v.push(&row_in);
    v.extend(series);
    let (d, out) = h.build(&exec, &v);
    assert!(out.contains("2 option rows and expiry leaves"), "{out}");
    let reserve1 = h.obj(&d, "reserve", 33_120);
    assert!(read(&reserve1)["ledger"].as_str().is_some_and(|b| b.len() > 200), "the reserve's file keeps the leaves of its tree");
    // A held call of ten units enters, for a premium of half a KAS a unit.
    let outd = h.p("out-entry");
    let out = h.ok(&["leg", "open", "--position", &position0, "--reserve", &reserve1, "--seed", &seed, "--market", &market, "--kind", "call", "--side", "held", "--expiry", "40000", "--strike", "11", "--premium", "0.5", "--units", "10", "--price", "10", "--more", "5", "--t0", "33150", "--script", &script(&h, "KpfBackedOpenLegOption"), "--key", &exec, "--funder", &me, "--funding", &coin(&h, "entry", 33_155), "--out-dir", &outd]);
    assert!(out.contains("a leg is opened"), "{out}");
    let d = format!("{outd}/dry-run");
    let (entry, reserve2) = (h.obj(&d, "statement", 33_160), h.obj(&d, "reserve", 33_160));
    let (d, _) = h.build(&watch, &["statement", "apply", "--statement", &entry, "--script", &script(&h, "KpfStmtApply"), "--daa", "33300"]);
    let position1 = h.obj(&d, "reserve-backed position", 33_310);
    // Before its day's leaf is written the leg is not ended.
    let err = h.refused(&watch, &["leg", "expire", "--position", &position1, "--reserve", &reserve2, "--leg", "1", "--script", &script(&h, "KpfBackedExpireLeg")]);
    assert!(err.contains("its day's leaf is not written"), "{err}");
    // "None" is written from the fallback's time, by anyone.
    let outd = h.p("out-day");
    let out = h.ok(&["reserve", "expiry", "--reserve", &reserve2, "--market", &market, "--expiry", "40000", "--script", &script(&h, "KpfResWriteExpiry"), "--funder", &watch, "--funding", &coin(&h, "day", 200_000), "--out-dir", &outd]);
    assert!(out.contains("none is written from the time"), "{out}");
    let reserve3 = h.obj(&format!("{outd}/dry-run"), "reserve", 200_010);
    // The loop ends it (`--jobs expire`: docs 17.8j, X4), and with no leaf written does nothing.
    for (n, reserve, kept) in [(1, &reserve2, false), (2, &reserve3, true)] {
        let folder = h.p(&format!("days{n}"));
        std::fs::create_dir_all(&folder).unwrap();
        for f in [&position1, reserve] {
            std::fs::copy(f, std::path::Path::new(&folder).join(std::path::Path::new(f).file_name().unwrap())).unwrap();
        }
        let out = h.ok(&["executor", "run", "--jobs", "expire", "--dir", &folder, "--reserve", reserve, "--market", &market, "--rounds", "1", "--now", "200100", "--daa", "200100", "--scripts", &lib_dir, "--funder", &watch, "--funding", &coin(&h, &format!("days{n}"), 200_050), "--out-dir", &h.p(&format!("out-days{n}"))]);
        assert_eq!(out.contains("KEPT: leg expire of"), kept, "{out}");
        assert_eq!(out.contains("the position's coins change by 0 KAS"), kept, "{out}");
    }
    // The leg is ended: by none nothing moves, and the position has no leg.
    let (d, out) = h.build(&watch, &["leg", "expire", "--position", &position1, "--reserve", &reserve3, "--leg", "1", "--script", &script(&h, "KpfBackedExpireLeg")]);
    assert!(out.contains("the position's coins change by 0 KAS"), "{out}");
    let out = h.ok(&["show", "--object", &h.obj(&d, "reserve-backed position", 200_020)]);
    assert!(out.contains("25 KAS"), "{out}");
    assert!(read(&h.obj(&d, "reserve", 200_020))["ledger"].as_str().is_some());
}

/// Step E2: an option's day at the committee's price, at the command line. The members sign the price of the day;
/// anyone writes the committee's note of it (`price write-expiry`) and, beside it, the leaf of the day in the reserve's books
/// (`reserve expiry --note`); the held call is ended: it gained 10 KAS and pays its premium of 5.
#[test]
fn an_option_is_ended_at_the_committees_price_of_its_day_at_the_command_line() {
    let mut h = H::new("dayprice");
    let funder = h.key("funder");
    let (me, exec, watch) = (h.key("me"), h.key("exec"), h.key("watch"));
    let members: Vec<String> = (0..3).map(|i| h.key(&format!("member{i}"))).collect();
    let committee_file = h.p("committee.json");
    let (d, _) = h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &committee_file]);
    let mut committee = h.obj(&d, "committee", 30_000);
    for (i, kas) in [(0usize, "30"), (1, "22"), (2, "15")] {
        let (d, _) = h.build(&funder, &["member", "join", "--committee", &committee, "--genesis", &committee_file, "--member", &i.to_string(), "--amount", kas, "--owner", &members[i]]);
        committee = h.obj(&d, "committee", 30_100 + i as u64);
    }
    let (d, _) = h.build(&funder, &["committee", "roll", "--committee", &committee, "--daa", "33000"]);
    let epoch_table = h.obj(&d, "epoch table", 33_000);
    let feed = h.p("feed.txt");
    std::fs::write(&feed, FEED).unwrap();
    let market = h.p("market.json");
    h.ok(&["market", "create", "--committee", &committee_file, "--feed", &feed, "--out", &market]);
    let (lib_dir, _) = h.build(&funder, &["library", "create", "--copies", "1"]);
    let genesis = tx_file(&lib_dir);
    let (bd, _) = h.build(&funder, &["registry", "create", "--lib", &genesis, "--copies", "2"]);
    let (registry, anchors) = (tx_file(&bd), h.objs(&bd, "anchor", 33_060));
    let script = |h: &H, name: &str| h.obj(&lib_dir, &format!("script-{name}"), 33_050);
    let (d, out) = h.build(&exec, &["reserve", "open", "--lib", &genesis, "--anchor", &anchors[0], "--script", &script(&h, "KpfResOpen"), "--registry", &registry, "--market1", &market, "--held", "50", "--dispute-period", "600"]);
    let reserve0 = h.obj(&d, "reserve", 33_100);
    let seed = out.split("seed ").nth(1).and_then(|s| s.get(..64)).expect("the reserve's seed").to_string();
    let (d, _) = h.build(&me, &["position", "open", "--reserve", &reserve0, "--anchor", &anchors[1], "--script", &script(&h, "KpfBackedOpen"), "--registry", &registry, "--seed", &seed, "--market1", &market, "--key", &exec, "--a", &me, "--b", &exec, "--a-margin", "20", "--dispute-period", "600"]);
    let position0 = h.obj(&d, "reserve-backed position", 33_110);
    let (d, _) = h.build(&exec, &["reserve", "row", "--reserve", &reserve0, "--script", &script(&h, "KpfResPutRowOption"), "--market", &market, "--expiry", "35000", "--kind", "call", "--strike", "11"]);
    let reserve1 = h.obj(&d, "reserve", 33_120);
    let (fund, outd) = (h.p("funding-entry.json"), h.p("out-entry"));
    std::fs::write(&fund, serde_json::to_string(&json!([{ "txid": format!("{:064x}", 0x5eed_fffeu64), "index": 0, "amount": 100_000u64 * 100_000_000, "daa": 33_155 }])).unwrap()).unwrap();
    h.ok(&["leg", "open", "--position", &position0, "--reserve", &reserve1, "--seed", &seed, "--market", &market, "--kind", "call", "--side", "held", "--expiry", "35000", "--strike", "11", "--premium", "0.5", "--units", "10", "--price", "10", "--more", "5", "--t0", "33150", "--script", &script(&h, "KpfBackedOpenLegOption"), "--key", &exec, "--funder", &me, "--funding", &fund, "--out-dir", &outd]);
    let d = format!("{outd}/dry-run");
    let (entry, reserve2) = (h.obj(&d, "statement", 33_160), h.obj(&d, "reserve", 33_160));
    let (d, _) = h.build(&watch, &["statement", "apply", "--statement", &entry, "--script", &script(&h, "KpfStmtApply"), "--daa", "33300"]);
    let position1 = h.obj(&d, "reserve-backed position", 33_310);
    // The members sign 12 at the day; anyone writes the committee's note of it.
    let mut v: Vec<String> = ["price", "write-expiry", "--reserve", &reserve2, "--market", &market, "--epoch-table1", &epoch_table, "--script", &script(&h, "KpfPriceWriteExpiry")].iter().map(|s| s.to_string()).collect();
    for (i, m) in members.iter().enumerate() {
        let f = h.p(&format!("price-35000-member{i}.json"));
        h.ok(&["price", "sign", "--market", &market, "--t0", "35000", "--price", "12", "--key", m, "--out", &f]);
        v.extend(["--signed-price1".to_string(), f]);
    }
    let (d, out) = h.build(&watch, &v.iter().map(String::as_str).collect::<Vec<_>>());
    assert!(out.contains("the committee's price note of the expiry 35000: 12 KAS"), "{out}");
    // A price note of a statement on a position, at the statement's time (33,150): what an answer of its prices
    // cites (live run 25). The market is said, or is the leg's.
    let mut v: Vec<String> = ["price", "write", "--statement", &entry, "--market", &market, "--epoch-table1", &epoch_table, "--script", &script(&h, "KpfPriceWrite")].iter().map(|s| s.to_string()).collect();
    for (i, m) in members.iter().enumerate() {
        let f = h.p(&format!("price-33150-member{i}.json"));
        h.ok(&["price", "sign", "--market", &market, "--t0", "33150", "--price", "10", "--key", m, "--out", &f]);
        v.extend(["--signed-price1".to_string(), f]);
    }
    let (_, out) = h.build(&watch, &v.iter().map(String::as_str).collect::<Vec<_>>());
    assert!(out.contains("at DAA 33150 is 10 KAS"), "{out}");
    // (Without --market: refused. A reserve-backed position's leg holds the time it entered where its committee was.)
    let fund = h.funding(100_000);
    let err = h.fail(&["price", "write", "--statement", &entry, "--epoch-table1", &epoch_table, "--script", &script(&h, "KpfPriceWrite"), "--funder", &watch, "--funding", &fund]);
    assert!(err.contains("--market FILE"), "{err}");
    let note = h.obj(&d, "expiry price note", 35_010);
    // Beside it the leaf of the day is written with the price.
    let (d, out) = h.build(&watch, &["reserve", "expiry", "--reserve", &reserve2, "--market", &market, "--price-note", &note, "--seed", &seed, "--script", &script(&h, "KpfResWriteExpiry")]);
    assert!(out.contains("the leaf of the expiry 35000 is written: 12 KAS"), "{out}");
    let reserve3 = h.obj(&d, "reserve", 35_020);
    // The held call is ended: it gained 10 and pays its premium of 5: the reserve pays 5 KAS into the position.
    let (d, out) = h.build(&watch, &["leg", "expire", "--position", &position1, "--reserve", &reserve3, "--leg", "1", "--script", &script(&h, "KpfBackedExpireLeg")]);
    assert!(out.contains("the position's coins change by 5 KAS"), "{out}");
    let out = h.ok(&["show", "--object", &h.obj(&d, "reserve-backed position", 35_030)]);
    assert!(out.contains("30 KAS"), "{out}");
}

/// Step E3: disputes and answers of a reserve-backed position at the command line. An entry is disputed at a row and at its
/// end and answered right; a second entry, disputed at a price nobody answers, lapses: the marked position is undone
/// (`leg cancel`) and its note takes the leg out of the reserve's books; a leaving is disputed and answered right.
#[test]
fn a_reserve_backed_positions_statements_are_disputed_and_answered_at_the_command_line() {
    let mut h = H::new("dispute");
    let funder = h.key("funder");
    let (me, exec, watch) = (h.key("me"), h.key("exec"), h.key("watch"));
    let committee_file = h.p("committee.json");
    h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &committee_file]);
    let feed = h.p("feed.txt");
    std::fs::write(&feed, FEED).unwrap();
    let market = h.p("market.json");
    h.ok(&["market", "create", "--committee", &committee_file, "--feed", &feed, "--out", &market]);
    let (lib_dir, _) = h.build(&funder, &["library", "create", "--copies", "1"]);
    let genesis = tx_file(&lib_dir);
    let (bd, _) = h.build(&funder, &["registry", "create", "--lib", &genesis, "--copies", "2"]);
    let (registry, anchors) = (tx_file(&bd), h.objs(&bd, "anchor", 33_060));
    let script = |h: &H, name: &str| h.obj(&lib_dir, &format!("script-{name}"), 33_050);
    let (d, out) = h.build(&exec, &["reserve", "open", "--lib", &genesis, "--anchor", &anchors[0], "--script", &script(&h, "KpfResOpen"), "--registry", &registry, "--market1", &market, "--held", "50", "--dispute-period", "600"]);
    let reserve0 = h.obj(&d, "reserve", 33_100);
    let seed = out.split("seed ").nth(1).and_then(|s| s.get(..64)).expect("the reserve's seed").to_string();
    let (d, _) = h.build(&me, &["position", "open", "--reserve", &reserve0, "--anchor", &anchors[1], "--script", &script(&h, "KpfBackedOpen"), "--registry", &registry, "--seed", &seed, "--market1", &market, "--key", &exec, "--a", &me, "--b", &exec, "--a-margin", "20", "--dispute-period", "600"]);
    let position0 = h.obj(&d, "reserve-backed position", 33_110);
    let coin = |h: &H, name: &str, daa: u64| -> String {
        let p = h.p(&format!("funding-{name}.json"));
        std::fs::write(&p, serde_json::to_string(&json!([{ "txid": format!("{:064x}", 0x5eed_e000u64 + daa), "index": 0, "amount": 100_000u64 * 100_000_000, "daa": daa }])).unwrap()).unwrap();
        p
    };
    // A long of 10 units from 10 enters. Its first row, then its end, are disputed: each is answered right.
    let outd = h.p("out-entry1");
    h.ok(&["leg", "open", "--position", &position0, "--reserve", &reserve0, "--seed", &seed, "--market", &market, "--direction", "long", "--units", "10", "--price", "10", "--more", "5", "--t0", "33150", "--script", &script(&h, "KpfBackedOpenLeg"), "--key", &exec, "--funder", &me, "--funding", &coin(&h, "e1", 33_155), "--out-dir", &outd]);
    let d = format!("{outd}/dry-run");
    let (mut entry, reserve1) = (h.obj(&d, "statement", 33_160), h.obj(&d, "reserve", 33_160));
    for (point, by, daa) in [("1", "KpfBackedAnswerRow", 33_170u64), ("0", "KpfBackedAnswerOpenLeg", 33_190)] {
        let (d, out) = h.build(&watch, &["statement", "dispute", "--lib-unchecked", "--registry-unchecked", "--statement", &entry, "--point", point, "--script", &script(&h, "KpfStmtDisputePoint")]);
        assert!(out.contains(&format!("DISPUTED at the point {point}")), "{out}");
        let (d, out) = h.build(&me, &["statement", "answer", "--statement", &h.obj(&d, "disputed statement", daa), "--script", &script(&h, by)]);
        assert!(out.contains("is RIGHT"), "{out}");
        entry = h.obj(&d, "statement", daa + 10);
    }
    let (d, _) = h.build(&watch, &["statement", "apply", "--statement", &entry, "--script", &script(&h, "KpfStmtApply"), "--daa", "33300"]);
    let position1 = h.obj(&d, "reserve-backed position", 33_310);
    // A short of 5 units enters, stated at 10 where the committee says 12 (as the disputer has it): disputed at
    // that price. Nobody answers: it lapses, and the marked position is left.
    let outd = h.p("out-entry2");
    h.ok(&["leg", "open", "--position", &position1, "--reserve", &reserve1, "--seed", &seed, "--market", &market, "--direction", "short", "--units", "5", "--price", "10", "--more", "0", "--prices", "10", "--t0", "39900", "--script", &script(&h, "KpfBackedOpenLeg"), "--key", &exec, "--funder", &me, "--funding", &coin(&h, "e2", 39_905), "--out-dir", &outd]);
    let d = format!("{outd}/dry-run");
    let (entry, reserve2) = (h.obj(&d, "statement", 39_910), h.obj(&d, "reserve", 39_910));
    let (d, out) = h.build(&watch, &["statement", "dispute", "--lib-unchecked", "--registry-unchecked", "--statement", &entry, "--prices", "10,12", "--script", &script(&h, "KpfStmtDisputePoint")]);
    assert!(out.contains("DISPUTED at the point 4"), "{out}");
    let (d, _) = h.build(&watch, &["statement", "lapse", "--statement", &h.obj(&d, "disputed statement", 39_920), "--script", &script(&h, "KpfStmtDisputePoint"), "--daa", "40000"]);
    let marked = h.obj(&d, "marked position", 40_010);
    // Anyone undoes it: the position with its one leg again, and the note that takes the leg out of the books.
    let (d, out) = h.build(&watch, &["leg", "cancel", "--position", &marked, "--script", &script(&h, "KpfBackedCancelLeg")]);
    assert!(out.contains("the position has 1 leg(s) again"), "{out}");
    let (position2, note) = (h.obj(&d, "reserve-backed position", 40_020), h.obj(&d, "ledger note that a leg did not open", 40_020));
    let (d, _) = h.build(&watch, &["reserve", "apply-note", "--reserve", &reserve2, "--ledger-note", &note, "--script", &script(&h, "KpfResApplyLeft")]);
    // (The reserve's rows are as before the entry; its time went on.)
    let rows = |f: &str| read(f)["state"].to_string().split("held:").next().unwrap().to_string();
    assert_eq!(rows(&h.obj(&d, "reserve", 40_030)), rows(&reserve1));
    // The user stands above its maintenance: nobody states a step of its liquidation.
    h.refused(&watch, &["position", "liquidate", "--position", &position2, "--leg", "1", "--prices", "10", "--t0", "40100", "--script", &script(&h, "KpfStmtState")]);
    // The leg leaves at 10: the statement's end, then its row, are disputed and answered right.
    let (d, _) = h.build(&me, &["leg", "close", "--position", &position2, "--leg", "1", "--prices", "10", "--t0", "40100", "--script", &script(&h, "KpfStmtState")]);
    let mut leaving = h.obj(&d, "statement", 40_110);
    for (point, by, daa) in [("0", "KpfBackedAnswerWithdrawClose", 40_120u64), ("1", "KpfBackedAnswerRow", 40_140)] {
        let (d, _) = h.build(&watch, &["statement", "dispute", "--lib-unchecked", "--registry-unchecked", "--statement", &leaving, "--point", point, "--script", &script(&h, "KpfStmtDisputePoint")]);
        let (d, out) = h.build(&me, &["statement", "answer", "--statement", &h.obj(&d, "disputed statement", daa), "--script", &script(&h, by)]);
        assert!(out.contains("is RIGHT"), "{out}");
        leaving = h.obj(&d, "statement", daa + 10);
    }
    let (_, out) = h.build(&watch, &["statement", "apply", "--statement", &leaving, "--script", &script(&h, "KpfStmtApply"), "--daa", "40400"]);
    assert!(out.contains("it writes ledger notes to the reserve"), "{out}");
}

/// Step E4: a call at the command line. A reserve of 50 KAS against a long of 10 units from 10 is called at 14.5; the
/// call is applied; the position is liquidated under it (its leg gained 45 KAS); the step's note is applied to the
/// called reserve, which owes the claim; the claim is paid at its time, whole; the call is ended.
#[test]
fn a_reserve_is_called_liquidated_paid_and_ended_at_the_command_line() {
    let mut h = H::new("call");
    let funder = h.key("funder");
    let (me, exec, watch) = (h.key("me"), h.key("exec"), h.key("watch"));
    let committee_file = h.p("committee.json");
    h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &committee_file]);
    let feed = h.p("feed.txt");
    std::fs::write(&feed, FEED).unwrap();
    let market = h.p("market.json");
    h.ok(&["market", "create", "--committee", &committee_file, "--feed", &feed, "--out", &market]);
    let (lib_dir, _) = h.build(&funder, &["library", "create", "--copies", "1"]);
    let genesis = tx_file(&lib_dir);
    let (bd, _) = h.build(&funder, &["registry", "create", "--lib", &genesis, "--copies", "2"]);
    let (registry, anchors) = (tx_file(&bd), h.objs(&bd, "anchor", 33_060));
    let script = |h: &H, name: &str| h.obj(&lib_dir, &format!("script-{name}"), 33_050);
    let (d, out) = h.build(&exec, &["reserve", "open", "--lib", &genesis, "--anchor", &anchors[0], "--script", &script(&h, "KpfResOpen"), "--registry", &registry, "--market1", &market, "--held", "50", "--dispute-period", "600"]);
    let reserve0 = h.obj(&d, "reserve", 33_100);
    let seed = out.split("seed ").nth(1).and_then(|s| s.get(..64)).expect("the reserve's seed").to_string();
    let (d, _) = h.build(&me, &["position", "open", "--reserve", &reserve0, "--anchor", &anchors[1], "--script", &script(&h, "KpfBackedOpen"), "--registry", &registry, "--seed", &seed, "--market1", &market, "--key", &exec, "--a", &me, "--b", &exec, "--a-margin", "20", "--dispute-period", "600"]);
    let position0 = h.obj(&d, "reserve-backed position", 33_110);
    let coin = |h: &H, name: &str, daa: u64| -> String {
        let p = h.p(&format!("funding-{name}.json"));
        std::fs::write(&p, serde_json::to_string(&json!([{ "txid": format!("{:064x}", 0x5eed_d000u64 + daa), "index": 0, "amount": 100_000u64 * 100_000_000, "daa": daa }])).unwrap()).unwrap();
        p
    };
    let outd = h.p("out-entry");
    h.ok(&["leg", "open", "--position", &position0, "--reserve", &reserve0, "--seed", &seed, "--market", &market, "--direction", "long", "--units", "10", "--price", "10", "--more", "5", "--t0", "33150", "--script", &script(&h, "KpfBackedOpenLeg"), "--key", &exec, "--funder", &me, "--funding", &coin(&h, "entry", 33_155), "--out-dir", &outd]);
    let d = format!("{outd}/dry-run");
    let (entry, reserve1) = (h.obj(&d, "statement", 33_160), h.obj(&d, "reserve", 33_160));
    let (d, _) = h.build(&watch, &["statement", "apply", "--statement", &entry, "--script", &script(&h, "KpfStmtApply"), "--daa", "33300"]);
    let position1 = h.obj(&d, "reserve-backed position", 33_310);
    // At 12 no call is due; at 14.5 the reserve stands below its lower level: anyone states the call. (Step 1: of the
    // time 34,600, when the leg that entered at 33,150 is old: T is 1,400 at periods of 600. The claims are paid
    // from the call's time, a max delay and three periods: 36,500.)
    let err = h.refused(&watch, &["reserve", "call", "--reserve", &reserve1, "--prices", "12,0,0,0", "--t0", "34600", "--script", &script(&h, "KpfStmtState")]);
    assert!(err.contains("no call is due"), "{err}");
    let (d, _) = h.build(&watch, &["reserve", "call", "--reserve", &reserve1, "--prices", "14.5,0,0,0", "--t0", "34600", "--script", &script(&h, "KpfStmtState")]);
    let stated = h.obj(&d, "stated call", 34_610);
    let (d, out) = h.build(&watch, &["statement", "apply", "--statement", &stated, "--reserve", &reserve1, "--script", &script(&h, "KpfStmtApply"), "--daa", "35300"]);
    assert!(out.contains("the reserve is called"), "{out}");
    let (called, call) = (h.obj(&d, "reserve", 34_710), h.obj(&d, "call", 34_710));
    // The position is liquidated under the call: its long gained 45 KAS, which its note asks of the reserve.
    let (d, out) = h.build(&watch, &["reserve", "call-close", "--position", &position1, "--call", &call, "--script", &script(&h, "KpfResCallClose")]);
    assert!(out.contains("its legs gained 45 KAS (the note asks 45)"), "{out}");
    let (call, note) = (h.obj(&d, "call", 34_720), h.obj(&d, "ledger note of a call close", 34_720));
    let (d, out) = h.build(&watch, &["reserve", "apply-note", "--reserve", &called, "--ledger-note", &note, "--script", &script(&h, "KpfResApplyLeftCalled")]);
    assert!(out.contains("a claim on the called reserve: 45 KAS of the first class"), "{out}");
    let (reserve2, claim) = (h.obj(&d, "reserve", 34_730), h.obj(&d, "claim", 34_730));
    // Before the time of the claims nothing is paid, and the call does not end while the claim is owed.
    h.refused(&watch, &["reserve", "apply-note", "--reserve", &reserve2, "--ledger-note", &claim, "--script", &script(&h, "KpfResCallPay")]);
    h.refused(&watch, &["reserve", "call-end", "--reserve", &reserve2, "--call", &call, "--script", &script(&h, "KpfResCallPay")]);
    let outd = h.p("out-claim");
    let out = h.ok(&["reserve", "apply-note", "--reserve", &reserve2, "--ledger-note", &claim, "--script", &script(&h, "KpfResCallPay"), "--funder", &watch, "--funding", &coin(&h, "claim", 36_600), "--out-dir", &outd]);
    assert!(out.contains("the called reserve pays 45 KAS of the claim: it is whole"), "{out}");
    let reserve3 = h.obj(&format!("{outd}/dry-run"), "reserve", 36_610);
    let (d, out) = h.build(&watch, &["reserve", "call-end", "--reserve", &reserve3, "--call", &call, "--script", &script(&h, "KpfResCallPay")]);
    assert!(out.contains("the call is ended"), "{out}");
    let out = h.ok(&["show", "--object", &h.obj(&d, "reserve", 36_620)]);
    assert!(out.contains("reserve"), "{out}");
}

/// Step E4, with an option: a reserve whose only units are a dated row's (a held call of ten units at 11) is called
/// at 20 by a trace over its books; the position is liquidated, its option leg leaving at the call's price; the step's
/// note is applied to the called reserve's tree, and the claim is paid what the reserve holds.
#[test]
fn a_reserve_with_an_option_is_called_and_liquidated_at_the_command_line() {
    let mut h = H::new("calloption");
    let funder = h.key("funder");
    let (me, exec, watch) = (h.key("me"), h.key("exec"), h.key("watch"));
    let committee_file = h.p("committee.json");
    h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &committee_file]);
    let feed = h.p("feed.txt");
    std::fs::write(&feed, FEED).unwrap();
    let market = h.p("market.json");
    h.ok(&["market", "create", "--committee", &committee_file, "--feed", &feed, "--out", &market]);
    let (lib_dir, _) = h.build(&funder, &["library", "create", "--copies", "1"]);
    let genesis = tx_file(&lib_dir);
    let (bd, _) = h.build(&funder, &["registry", "create", "--lib", &genesis, "--copies", "2"]);
    let (registry, anchors) = (tx_file(&bd), h.objs(&bd, "anchor", 33_060));
    let script = |h: &H, name: &str| h.obj(&lib_dir, &format!("script-{name}"), 33_050);
    let (d, out) = h.build(&exec, &["reserve", "open", "--lib", &genesis, "--anchor", &anchors[0], "--script", &script(&h, "KpfResOpen"), "--registry", &registry, "--market1", &market, "--held", "50", "--dispute-period", "600"]);
    let reserve0 = h.obj(&d, "reserve", 33_100);
    let seed = out.split("seed ").nth(1).and_then(|s| s.get(..64)).expect("the reserve's seed").to_string();
    let (d, _) = h.build(&me, &["position", "open", "--reserve", &reserve0, "--anchor", &anchors[1], "--script", &script(&h, "KpfBackedOpen"), "--registry", &registry, "--seed", &seed, "--market1", &market, "--key", &exec, "--a", &me, "--b", &exec, "--a-margin", "20", "--dispute-period", "600"]);
    let position0 = h.obj(&d, "reserve-backed position", 33_110);
    let coin = |h: &H, name: &str, daa: u64| -> String {
        let p = h.p(&format!("funding-{name}.json"));
        std::fs::write(&p, serde_json::to_string(&json!([{ "txid": format!("{:064x}", 0x5eed_c000u64 + daa), "index": 0, "amount": 100_000u64 * 100_000_000, "daa": daa }])).unwrap()).unwrap();
        p
    };
    let (d, _) = h.build(&exec, &["reserve", "row", "--reserve", &reserve0, "--script", &script(&h, "KpfResPutRowOption"), "--market", &market, "--expiry", "40000", "--kind", "call", "--strike", "11"]);
    let reserve1 = h.obj(&d, "reserve", 33_120);
    let outd = h.p("out-entry");
    h.ok(&["leg", "open", "--position", &position0, "--reserve", &reserve1, "--seed", &seed, "--market", &market, "--kind", "call", "--side", "held", "--expiry", "40000", "--strike", "11", "--premium", "0.5", "--units", "10", "--price", "10", "--more", "5", "--t0", "33150", "--script", &script(&h, "KpfBackedOpenLegOption"), "--key", &exec, "--funder", &me, "--funding", &coin(&h, "entry", 33_155), "--out-dir", &outd]);
    let d = format!("{outd}/dry-run");
    let (entry, reserve2) = (h.obj(&d, "statement", 33_160), h.obj(&d, "reserve", 33_160));
    let (d, _) = h.build(&watch, &["statement", "apply", "--statement", &entry, "--script", &script(&h, "KpfStmtApply"), "--daa", "33300"]);
    let position1 = h.obj(&d, "reserve-backed position", 33_310);
    // Called at 20, by a trace over the books; applied with the reserve's file, whose leaves go on in the called one's.
    // (Step 1: of the time 34,600, when the leg is old at T of 1,400; its claim paid from 36,500.)
    let (d, _) = h.build(&watch, &["reserve", "call", "--reserve", &reserve2, "--prices", "20,0,0,0", "--t0", "34600", "--script", &script(&h, "KpfStmtState")]);
    let stated = h.obj(&d, "stated call", 34_610);
    let (d, out) = h.build(&watch, &["statement", "apply", "--statement", &stated, "--reserve", &reserve2, "--script", &script(&h, "KpfStmtApply"), "--daa", "35300"]);
    assert!(out.contains("the reserve is called"), "{out}");
    let (called, call) = (h.obj(&d, "reserve", 34_710), h.obj(&d, "call", 34_710));
    assert!(read(&called)["ledger"].as_str().is_some(), "the called reserve's file keeps the leaves of its tree");
    // The position is liquidated: its held call leaves at the call's price.
    let (d, out) = h.build(&watch, &["reserve", "call-close", "--position", &position1, "--call", &call, "--script", &script(&h, "KpfResCallClose")]);
    assert!(out.contains("liquidated under the call"), "{out}");
    let note = h.obj(&d, "ledger note of a call close", 34_720);
    let (d, out) = h.build(&watch, &["reserve", "apply-note", "--reserve", &called, "--ledger-note", &note, "--script", &script(&h, "KpfResApplyLeftOptionCalled")]);
    assert!(out.contains("a claim on the called reserve: 90 KAS of the first class"), "{out}");
    let (reserve3, claim) = (h.obj(&d, "reserve", 34_730), h.obj(&d, "claim", 34_730));
    let outd = h.p("out-claim");
    let out = h.ok(&["reserve", "apply-note", "--reserve", &reserve3, "--ledger-note", &claim, "--script", &script(&h, "KpfResCallPay"), "--funder", &watch, "--funding", &coin(&h, "claim", 36_600), "--out-dir", &outd]);
    // (It held 50 KAS and paid the caller's fee: the claim of 90 is paid 49.9, and goes on.)
    assert!(out.contains("the called reserve pays 49.9 KAS of the claim: it is not whole, and goes on"), "{out}");
    assert!(read(&h.obj(&format!("{outd}/dry-run"), "claim", 36_610))["backed"].as_str().is_some());
}

/// Step E5, the first part: a position changes hands at the command line (docs 15). Two positions of one user are
/// joined; the joined position is handed to another key, the taker signing first and the user on its own machine
/// (`--partial`, `key sign`); and handed back with both keys at hand. Nothing is stated and nothing waits.
#[test]
fn a_position_is_joined_and_handed_over_at_the_command_line() {
    let mut h = H::new("pass");
    let funder = h.key("funder");
    let (me, you, exec, watch) = (h.key("me"), h.key("you"), h.key("exec"), h.key("watch"));
    let committee_file = h.p("committee.json");
    h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &committee_file]);
    let feed = h.p("feed.txt");
    std::fs::write(&feed, FEED).unwrap();
    let market = h.p("market.json");
    h.ok(&["market", "create", "--committee", &committee_file, "--feed", &feed, "--out", &market]);
    let (lib_dir, _) = h.build(&funder, &["library", "create", "--copies", "1"]);
    let genesis = tx_file(&lib_dir);
    let (bd, _) = h.build(&funder, &["registry", "create", "--lib", &genesis, "--copies", "3"]);
    let (registry, anchors) = (tx_file(&bd), h.objs(&bd, "anchor", 33_060));
    let script = |h: &H, name: &str| h.obj(&lib_dir, &format!("script-{name}"), 33_050);
    let (d, out) = h.build(&exec, &["reserve", "open", "--lib", &genesis, "--anchor", &anchors[0], "--script", &script(&h, "KpfResOpen"), "--registry", &registry, "--market1", &market, "--held", "50", "--dispute-period", "600"]);
    let reserve0 = h.obj(&d, "reserve", 33_100);
    let seed = out.split("seed ").nth(1).and_then(|s| s.get(..64)).expect("the reserve's seed").to_string();
    let open = |h: &mut H, anchor: &str| -> String {
        let (d, _) = h.build(&me, &["position", "open", "--reserve", &reserve0, "--anchor", anchor, "--script", &script(h, "KpfBackedOpen"), "--registry", &registry, "--seed", &seed, "--market1", &market, "--key", &exec, "--a", &me, "--b", &exec, "--a-margin", "20", "--dispute-period", "600"]);
        h.obj(&d, "reserve-backed position", 33_110)
    };
    let (first0, second) = (open(&mut h, &anchors[1]), open(&mut h, &anchors[2]));
    let coin = |h: &H, name: &str, daa: u64| -> String {
        let p = h.p(&format!("funding-{name}.json"));
        std::fs::write(&p, serde_json::to_string(&json!([{ "txid": format!("{:064x}", 0x5eed_b000u64 + daa), "index": 0, "amount": 100_000u64 * 100_000_000, "daa": daa }])).unwrap()).unwrap();
        p
    };
    let outd = h.p("out-entry");
    h.ok(&["leg", "open", "--position", &first0, "--reserve", &reserve0, "--seed", &seed, "--market", &market, "--direction", "long", "--units", "10", "--price", "10", "--more", "5", "--t0", "33150", "--script", &script(&h, "KpfBackedOpenLeg"), "--key", &exec, "--funder", &me, "--funding", &coin(&h, "entry", 33_155), "--out-dir", &outd]);
    let d = format!("{outd}/dry-run");
    let (entry, reserve1) = (h.obj(&d, "statement", 33_160), h.obj(&d, "reserve", 33_160));
    let (d, _) = h.build(&watch, &["statement", "apply", "--statement", &entry, "--script", &script(&h, "KpfStmtApply"), "--daa", "33300"]);
    let first = h.obj(&d, "reserve-backed position", 33_310);
    // (Docs 15.25: `position merge --net` is the join and then the merges. Without a node it builds the join and says what
    // it would make one after: here nothing, the second position having no leg.)
    let merged = h.ok(&["position", "merge", "--net", "--position", &first, "--with", &second, "--reserve", &reserve1, "--scripts", &lib_dir, "--funder", &me, "--funding", &coin(&h, "gather", 41_000), "--daa", "41000", "--out-dir", &h.p("out-gather")]);
    assert!(merged.contains("merged: one position of 1 leg(s)") && merged.contains("no two of its legs are of one market and direction"), "{merged}");
    // (Several positions: `--with` once each. Without a node the first join is built and the rest said.)
    let many = h.ok(&["position", "merge", "--net", "--position", &first, "--with", &second, "--with", &second, "--reserve", &reserve1, "--scripts", &lib_dir, "--funder", &me, "--funding", &coin(&h, "gather2", 41_000), "--daa", "41000", "--out-dir", &h.p("out-gather2")]);
    assert!(many.contains("merged: one position of 1 leg(s)") && many.contains("then the other 1 of --with would be merged into it"), "{many}");
    assert!(h.fail(&["position", "merge", "--net", "--position", &first, "--reserve", &reserve1]).contains("--with FILE"));
    // The two positions of the one user become one: the leg of the first, the coins of both.
    let (d, out) = h.build(&me, &["position", "merge", "--position", &first, "--with", &second, "--reserve", &reserve1, "--script", &script(&h, "KpfBackedMerge"), "--daa", "41000"]);
    assert!(out.contains("merged: one position of 1 leg(s)"), "{out}");
    let joined = h.obj(&d, "reserve-backed position", 41_010);
    assert!(h.ok(&["show", "--object", &joined]).contains("45 KAS"));
    // It is handed to another key for 3 KAS: the taker signs first, and the user on its own machine.
    let (part, outd) = (h.p("pass.partial.json"), h.p("out-pass"));
    let out = h.ok(&["position", "hand-over", "--position", &joined, "--to", &you, "--price", "3", "--script", &script(&h, "KpfBackedHandOver"), "--partial", &part, "--key", &you, "--funder", &you, "--funding", &coin(&h, "pass", 50_000), "--out-dir", &outd]);
    assert!(out.matches("WAITS FOR THE SIGNATURE OF").count() == 1 && !out.contains("LEFT TO SIGN"), "{out}");
    let err = h.fail(&["key", "sign", "--tx", &part, "--lib", &genesis, "--key", &watch, "--inputs-unchecked", "--out-dir", &outd]);
    assert!(err.contains("nothing in this transaction waits for a key given"), "{err}");
    let out = h.ok(&["key", "sign", "--tx", &part, "--lib", &genesis, "--key", &me, "--inputs-unchecked", "--out-dir", &outd]);
    assert!(out.contains("YOU SIGN THIS") && out.contains("you put in 0 KAS and are paid 3 KAS"), "{out}");
    let handed = h.obj(&format!("{outd}/dry-run"), "reserve-backed position", 50_010);
    // The taker has it, as it was: it hands it back, both keys at hand.
    let outd = h.p("out-back");
    let out = h.ok(&["position", "hand-over", "--position", &handed, "--to", &me, "--script", &script(&h, "KpfBackedHandOver"), "--key", &you, "--funder", &me, "--funding", &coin(&h, "back", 60_000), "--out-dir", &outd]);
    assert!(out.contains("not submitted"), "{out}");
    let back = h.obj(&format!("{outd}/dry-run"), "reserve-backed position", 60_010);
    assert!(h.ok(&["show", "--object", &back]).contains("45 KAS"));
    // A key that is not its user's hands nothing over.
    h.fail(&["position", "hand-over", "--position", &back, "--to", &watch, "--script", &script(&h, "KpfBackedHandOver"), "--key", &you, "--funder", &watch, "--funding", &coin(&h, "not", 70_000), "--out-dir", &h.p("out-not")]);
}

/// Step E5, the second part: an order as an object at the command line (docs 15.13). The user of a position of a
/// leg offers it for 7 KAS; another key takes it a max delay after, paying its user; the taker offers it again and
/// spends its offer; and a note of the position as it was takes nothing.
#[test]
fn a_position_is_offered_and_taken_at_the_command_line() {
    let mut h = H::new("offer");
    let funder = h.key("funder");
    let (me, you, exec, watch) = (h.key("me"), h.key("you"), h.key("exec"), h.key("watch"));
    let committee_file = h.p("committee.json");
    h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &committee_file]);
    let feed = h.p("feed.txt");
    std::fs::write(&feed, FEED).unwrap();
    let market = h.p("market.json");
    h.ok(&["market", "create", "--committee", &committee_file, "--feed", &feed, "--out", &market]);
    let (lib_dir, _) = h.build(&funder, &["library", "create", "--copies", "1"]);
    let genesis = tx_file(&lib_dir);
    let (bd, _) = h.build(&funder, &["registry", "create", "--lib", &genesis, "--copies", "2"]);
    let (registry, anchors) = (tx_file(&bd), h.objs(&bd, "anchor", 33_060));
    let script = |h: &H, name: &str| h.obj(&lib_dir, &format!("script-{name}"), 33_050);
    let (d, out) = h.build(&exec, &["reserve", "open", "--lib", &genesis, "--anchor", &anchors[0], "--script", &script(&h, "KpfResOpen"), "--registry", &registry, "--market1", &market, "--held", "50", "--dispute-period", "600"]);
    let reserve0 = h.obj(&d, "reserve", 33_100);
    let seed = out.split("seed ").nth(1).and_then(|s| s.get(..64)).expect("the reserve's seed").to_string();
    let (d, _) = h.build(&me, &["position", "open", "--reserve", &reserve0, "--anchor", &anchors[1], "--script", &script(&h, "KpfBackedOpen"), "--registry", &registry, "--seed", &seed, "--market1", &market, "--key", &exec, "--a", &me, "--b", &exec, "--a-margin", "20", "--dispute-period", "600"]);
    let position0 = h.obj(&d, "reserve-backed position", 33_110);
    let coin = |h: &H, name: &str, daa: u64| -> String {
        let p = h.p(&format!("funding-{name}.json"));
        std::fs::write(&p, serde_json::to_string(&json!([{ "txid": format!("{:064x}", 0x5eed_a000u64 + daa), "index": 0, "amount": 100_000u64 * 100_000_000, "daa": daa }])).unwrap()).unwrap();
        p
    };
    let outd = h.p("out-entry");
    h.ok(&["leg", "open", "--position", &position0, "--reserve", &reserve0, "--seed", &seed, "--market", &market, "--direction", "long", "--units", "10", "--price", "10", "--more", "5", "--t0", "33150", "--script", &script(&h, "KpfBackedOpenLeg"), "--key", &exec, "--funder", &me, "--funding", &coin(&h, "entry", 33_155), "--out-dir", &outd]);
    let entry = h.obj(&format!("{outd}/dry-run"), "statement", 33_160);
    let (d, _) = h.build(&watch, &["statement", "apply", "--statement", &entry, "--script", &script(&h, "KpfStmtApply"), "--daa", "33300"]);
    let position1 = h.obj(&d, "reserve-backed position", 33_310);
    let (offer_s, take_s, off_s) = (script(&h, "KpfOfferPlace"), script(&h, "KpfOfferTake"), script(&h, "KpfOfferCancel"));
    // The user offers it for 7 KAS: the position goes on, with the note of the offer beside it.
    let outd = h.p("out-offer");
    let out = h.ok(&["offer", "place", "--position", &position1, "--price", "7", "--script", &offer_s, "--funder", &me, "--funding", &coin(&h, "offer", 50_000), "--out-dir", &outd]);
    assert!(out.contains("offered for 7 KAS"), "{out}");
    let d = format!("{outd}/dry-run");
    let (offered, note) = (h.obj(&d, "reserve-backed position", 50_010), h.obj(&d, "offer", 50_010));
    assert!(h.ok(&["show", "--object", &note]).contains("is taken by whoever pays 7 KAS"));
    // An Executor's round over the folder (step E5, the third part): a limit must be given; the position is worth
    // 25 KAS at 10 and 5 KAS at 8; under a reserve a call is due on, nothing is taken.
    let reserve1 = h.obj(&format!("{}/dry-run", h.p("out-entry")), "reserve", 33_160);
    let round = |h: &H, price: &str, max: Option<&str>, tag: &str| -> (bool, String, String) {
        let (f, o) = (coin(h, &format!("round{tag}"), 60_000), h.p(&format!("out-round{tag}")));
        let mut v = vec!["offer", "sweep", "--dir", &d, "--reserve", &reserve1, "--registry", &registry, "--market", &market, "--price", price, "--script", &take_s, "--funder", &watch, "--funding", &f, "--out-dir", &o];
        if let Some(m) = max {
            v.extend(["--take-max", m]);
        }
        h.run(&v)
    };
    let (ok, _, err) = round(&h, "10", None, "a");
    assert!(!ok && err.contains("--take-max KAS is required"), "{err}");
    let (ok, out, _) = round(&h, "10", Some("5"), "b");
    assert!(ok && out.contains("worth 25 KAS at 10") && out.contains("above --take-max") && out.contains("nothing is taken this round"), "{out}");
    let (ok, out, _) = round(&h, "8", Some("30"), "c");
    assert!(ok && out.contains("worth 5 KAS at 8") && out.contains("nothing is taken this round"), "{out}");
    let (ok, _, err) = round(&h, "14.5", Some("30"), "d");
    assert!(!ok && err.contains("a call is due on it at this price"), "{err}");
    let (ok, out, _) = round(&h, "10", Some("30"), "e");
    assert!(ok && out.contains("for 7 KAS, which leaves 18 KAS at this price") && out.contains("not submitted"), "{out}");
    // An Executor that was not there reads the offer's transaction as the chain gives it: what it publishes is
    // written to a folder of its own, each state held to the script of its output; and a round of its loop takes
    // the offer from that folder.
    let mirror = h.p("mirror");
    let out = h.ok(&["registry", "read", "--tx", &tx_file(&d), "--dir", &mirror, "--lib", &genesis, "--registry", &registry, "--daa", "50010"]);
    assert_eq!(out.matches("written:").count(), 2, "{out}");
    assert_eq!((read(&h.obj(&mirror, "reserve-backed position", 50_010))["backed"].clone(), read(&h.obj(&mirror, "offer", 50_010))["backed"].clone()), (read(&offered)["backed"].clone(), read(&note)["backed"].clone()));
    let (f, o) = (coin(&h, "loop", 60_000), h.p("out-loop"));
    let out = h.ok(&["executor", "run", "--dir", &mirror, "--registry", &registry, "--reserve", &reserve1, "--market", &market, "--price", "10", "--take-max", "30", "--rounds", "1", "--script", &take_s, "--funder", &watch, "--funding", &f, "--out-dir", &o]);
    assert!(out.contains("== round 1") && out.contains("TAKEN: the position") && out.contains("for 7 KAS"), "{out}");
    // The taking's transaction, read into the folder: the offered position and its note are spent, and the position
    // in the taker's hands is written.
    let out = h.ok(&["registry", "read", "--tx", &tx_file(&format!("{o}/dry-run")), "--dir", &mirror, "--lib", &genesis, "--registry", &registry, "--daa", "60010"]);
    assert_eq!((out.matches("spent:").count(), out.matches("written:").count()), (2, 1), "{out}");
    assert!(std::path::Path::new(&mirror).join("spent").read_dir().unwrap().count() == 2);
    // (The first indexer: the taking is a trade at 8.2 KAS a unit, the offer's 7 KAS for a position of 25 KAS of
    // coins and a long of ten from 10; and the candles of the folder have it.)
    assert!(out.contains("trade: buy 10 unit(s) at 8.2 KAS a unit (take)"), "{out}");
    let charts = h.p("charts");
    let out = h.ok(&["market", "candles", "--dir", &mirror, "--market", &market, "--now-daa", "60010", "--now-ms", "1700000000000", "--out", &charts]);
    assert!(out.contains("candles-1m.json: 1 candle(s)") && out.contains("1 trade(s) of the market"), "{out}");
    let c = read(&format!("{charts}/candles-5m.json"));
    assert_eq!((c[0]["o"].clone(), c[0]["h"].clone(), c[0]["l"].clone(), c[0]["c"].clone(), c[0]["volume"].clone(), c[0]["quote_volume"].clone(), c[0]["trades"].clone(), c[0]["t"].clone()), (json!("8.2"), json!("8.2"), json!("8.2"), json!("8.2"), json!("10"), json!("82"), json!(1), json!(1_699_999_800_000i64)));
    assert_eq!(read(&format!("{charts}/trades.json"))[0]["side"], json!("buy"));
    let out = h.ok(&["executor", "run", "--dir", &mirror, "--registry", &registry, "--reserve", &reserve1, "--market", &market, "--price", "10", "--take-max", "30", "--rounds", "1", "--script", &take_s, "--funder", &watch, "--funding", &f, "--out-dir", &o]);
    assert!(out.contains("nothing is taken this round"), "{out}");
    let err = h.fail(&["executor", "run", "--dir", &mirror, "--registry", &registry, "--reserve", &reserve1, "--market", &market, "--price", "10", "--rounds", "1", "--funder", &watch, "--funding", &f]);
    assert!(err.contains("--take-max KAS is required"), "{err}");
    // Whoever pays takes it (at once: the position stood a max delay before it was offered).
    let outd = h.p("out-take");
    let out = h.ok(&["offer", "take", "--lib-unchecked", "--registry-unchecked", "--position", &offered, "--offer", &note, "--reserve", &reserve1, "--registry", &registry, "--script", &take_s, "--funder", &you, "--funding", &coin(&h, "take", 60_000), "--out-dir", &outd]);
    assert!(out.contains("taken for 7 KAS"), "{out}");
    let d = format!("{outd}/dry-run");
    assert_eq!(paid(&d, &me), 7 * KAS + 5 * KAS, "the price, and what the note held (5 KAS where the tool is told none: docs 15.21)");
    let taken = h.obj(&d, "reserve-backed position", 60_010);
    assert!(h.ok(&["show", "--object", &taken]).contains("25 KAS"));
    // The note is of the position as it was: of the position in other hands it takes nothing.
    h.fail(&["offer", "take", "--lib-unchecked", "--registry-unchecked", "--position", &taken, "--offer", &note, "--reserve", &reserve1, "--registry", &registry, "--script", &take_s, "--funder", &watch, "--funding", &coin(&h, "stale", 70_000), "--out-dir", &h.p("out-stale")]);
    // The taker offers it again, and spends its offer.
    let outd = h.p("out-offer2");
    h.ok(&["offer", "place", "--position", &taken, "--price", "8", "--script", &offer_s, "--funder", &you, "--funding", &coin(&h, "offer2", 70_000), "--out-dir", &outd]);
    let note2 = h.obj(&format!("{outd}/dry-run"), "offer", 70_010);
    h.fail(&["offer", "cancel", "--offer", &note2, "--script", &off_s, "--funder", &watch, "--funding", &coin(&h, "notmine", 70_020), "--out-dir", &h.p("out-notmine")]);
    let (_, out) = h.build(&you, &["offer", "cancel", "--offer", &note2, "--script", &off_s]);
    assert!(out.contains("the offer is spent"), "{out}");
}

/// Docs 15.19 at the command line: a leg enters with a fee for being held (`--fee-bps`, basis points a day of its
/// entry, turned to a fee a unit a day), a position shows it, an offer at a price a unit and the book count what
/// the leg owes to the chain's time (`--now` where no node says it), and a bid that takes such a leg pays less by
/// the fee to the time it says. A fee above 50 basis points a day is refused.
#[test]
fn a_leg_is_charged_for_being_held_at_the_command_line() {
    let mut h = H::new("fee");
    let funder = h.key("funder");
    let (me, exec, watch) = (h.key("me"), h.key("exec"), h.key("watch"));
    let committee_file = h.p("committee.json");
    h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &committee_file]);
    let feed = h.p("feed.txt");
    std::fs::write(&feed, FEED).unwrap();
    let market = h.p("market.json");
    h.ok(&["market", "create", "--committee", &committee_file, "--feed", &feed, "--out", &market]);
    let (lib_dir, _) = h.build(&funder, &["library", "create", "--copies", "1"]);
    let genesis = tx_file(&lib_dir);
    let (bd, _) = h.build(&funder, &["registry", "create", "--lib", &genesis, "--copies", "3"]);
    let (registry, anchors) = (tx_file(&bd), h.objs(&bd, "anchor", 33_060));
    let script = |h: &H, name: &str| h.obj(&lib_dir, &format!("script-{name}"), 33_050);
    let (d, out) = h.build(&exec, &["reserve", "open", "--lib", &genesis, "--anchor", &anchors[0], "--script", &script(&h, "KpfResOpen"), "--registry", &registry, "--market1", &market, "--held", "50", "--dispute-period", "600"]);
    let reserve0 = h.obj(&d, "reserve", 33_100);
    let seed = out.split("seed ").nth(1).and_then(|s| s.get(..64)).expect("the reserve's seed").to_string();
    let (d, _) = h.build(&me, &["position", "open", "--reserve", &reserve0, "--anchor", &anchors[1], "--script", &script(&h, "KpfBackedOpen"), "--registry", &registry, "--seed", &seed, "--market1", &market, "--key", &exec, "--a", &me, "--b", &exec, "--a-margin", "20", "--dispute-period", "600"]);
    let position0 = h.obj(&d, "reserve-backed position", 33_110);
    let coin = |h: &H, name: &str, daa: u64| -> String {
        let p = h.p(&format!("funding-{name}.json"));
        std::fs::write(&p, serde_json::to_string(&json!([{ "txid": format!("{:064x}", 0x5eed_6000u64 + daa), "index": 0, "amount": 100_000u64 * 100_000_000, "daa": daa }])).unwrap()).unwrap();
        p
    };
    let enter = |h: &H, fee: &str, tag: &str| -> Vec<String> {
        ["leg", "open", "--position", &position0, "--reserve", &reserve0, "--seed", &seed, "--market", &market, "--direction", "long", "--units", "10", "--price", "10", "--more", "5", "--t0", "33150", "--script", &script(h, "KpfBackedOpenLeg"), "--key", &exec, "--funder", &me, "--funding", &coin(h, tag, 33_155), "--out-dir", &h.p(&format!("out-{tag}")), "--fee-bps", fee].iter().map(|s| s.to_string()).collect()
    };
    fn run(v: &[String]) -> Vec<&str> {
        v.iter().map(|s| s.as_str()).collect()
    }
    let err = h.fail(&run(&enter(&h, "51", "over")));
    assert!(err.contains("REFUSED: the leg's fee a unit a day is above a two-hundredth of its entry"), "{err}");
    // Ten units long from 10 at 25 basis points a day: 0.025 KAS a unit, 0.25 KAS a day.
    let out = h.ok(&run(&enter(&h, "25", "entry")));
    // (docs/DESIGN-SWITCHES.md, B.5: the side in the position pays it, for 30 days from the entry.)
    assert!(out.contains("THE FEE: the side in the position pays the side behind the reserve 25 basis points of the entry's notional a day: 0.25 KAS a day (0.025 KAS a unit), from DAA 33150 until DAA 25953150 (30 days)"), "{out}");
    let d = format!("{}/dry-run", h.p("out-entry"));
    let (entry, reserve1) = (h.obj(&d, "statement", 33_160), h.obj(&d, "reserve", 33_160));
    let (d, _) = h.build(&watch, &["statement", "apply", "--statement", &entry, "--script", &script(&h, "KpfStmtApply"), "--daa", "33300"]);
    let position1 = h.obj(&d, "reserve-backed position", 33_310);
    let out = h.ok(&["show", "--object", &position1]);
    assert!(out.contains("long 10 units") && out.contains("its fee: the side in the position pays 0.25 KAS a day (0.025 a unit) from DAA 33150 until DAA 25953150"), "{out}");
    // Two days on (2,000 ticks): the leg owes 0.5 KAS. Offered at 13 a unit: its coins, 25, what it gained there,
    // 30, less what it owes.
    let now = "1761150";
    let outd = h.p("out-offer");
    let out = h.ok(&["offer", "place", "--position", &position1, "--unit-price", "13", "--now", now, "--script", &script(&h, "KpfOfferPlace"), "--funder", &me, "--funding", &coin(&h, "offer", 50_000), "--out-dir", &outd]);
    assert!(out.contains("offered for 54.5 KAS"), "{out}");
    let d = format!("{outd}/dry-run");
    let (offered, note) = (h.obj(&d, "reserve-backed position", 50_010), h.obj(&d, "offer", 50_010));
    // A bid that takes a leg of that fee and counts it to that time; and one that takes a leg with no fee alone.
    let bs = script(&h, "KpfBidPlace");
    let open = ["bid", "place", "--reserve", &reserve1, "--market", &market, "--direction", "long", "--price", "12", "--units", "15", "--coins", "100", "--coins-a-unit", "3", "--anchor", &anchors[2], "--registry", &registry, "--script", &bs];
    let (d, out) = h.build(&exec, &[&open[..], &["--fee-a-unit", "0.025", "--fee-upto", now]].concat());
    let bid = h.obj(&d, "bid", 40_000);
    assert!(out.contains("a leg whose fee its bidder pays, 0.025 KAS a unit a day at the most, or that pays it; its fee counted to DAA 1761150"), "{out}");
    let book = h.p("board");
    std::fs::create_dir_all(&book).unwrap();
    let put = |f: &str, name: &str| std::fs::copy(f, format!("{book}/{name}.json")).unwrap();
    put(&offered, "offered");
    put(&note, "note");
    put(&bid, "bid");
    // The book at that time: the ask is at 13 a unit with what the leg owes, and says the fee; the bid says its.
    let out = h.ok(&["book", "--dir", &book, "--reserve", &reserve1, "--market", &market, "--now", now]);
    let (asks, bids) = out.split_once("BIDS").expect("two sides");
    assert!(asks.contains("13 KAS") && asks.contains("pays 0.25 KAS a day") && asks.contains("until DAA 25953150"), "{out}");
    assert!(bids.contains("12 KAS") && bids.contains("a leg whose fee its bidder pays, 0.025 KAS a unit a day at the most"), "{out}");
    // With no time said and no node, what the leg owes is not known: the offer is set beside the book, not ranked as
    // owing nothing (review T38b-3; it read 0.05 a unit lower before).
    let out = h.ok(&["book", "--dir", &book, "--reserve", &reserve1, "--market", &market]);
    assert!(!out.split_once("BIDS").unwrap().0.contains("12.95 KAS") && out.contains("its leg carries a holding fee, and its price a unit counts what is owed to the present: give --now DAA or --node URL"), "{out}");
    // Sold into the bid at 12: its coins, 25, and what it gained, 20, less the 0.5 it owes to the bid's time.
    let (f, o) = (coin(&h, "sell", 60_000), h.p("out-sell"));
    let out = h.ok(&["sell", "--lib-unchecked", "--dir", &book, "--reserve", &reserve1, "--market", &market, "--registry", &registry, "--units", "10", "--price", "12", "--script", &script(&h, "KpfBidHit"), "--funding", &f, "--out-dir", &o, "--funder", &me, "--position", &offered]);
    assert!(out.contains("sold 10 unit(s) at 12 KAS a unit") && out.contains("its user is paid 44.5 KAS"), "{out}");
    // A bid that takes no fee does not take the leg.
    let (d, out) = h.build(&exec, &open);
    let plain = h.obj(&d, "bid", 40_000);
    assert!(out.contains("a leg with no fee"), "{out}");
    put(&plain, "bid");
    let (f, o) = (coin(&h, "sell2", 60_001), h.p("out-sell2"));
    let out = h.ok(&["sell", "--lib-unchecked", "--dir", &book, "--reserve", &reserve1, "--market", &market, "--registry", &registry, "--units", "10", "--price", "12", "--script", &script(&h, "KpfBidHit"), "--funding", &f, "--out-dir", &o, "--funder", &me, "--position", &offered]);
    assert!(!out.contains("sold 10 unit(s)"), "{out}");
}

