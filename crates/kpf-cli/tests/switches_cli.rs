//! The one entrance at the command line (docs/DESIGN-SWITCHES.md, Part A, as its review left it), offline, on files
//! (`--funding FILE` in place of the node, the files' `node daa` set as a node would say it). One world a test: a
//! committee and its market; a library of bilateral positions with three resting short orders (5 units at 10, 5 at
//! 10.5, 5 at 12); and a library of the reserve-backed form with a reserve, a position whose long leg of 10 units at
//! 10 KAS is offered at 13 a unit, its leg charged 25 basis points of its entry a day or nothing.
//!
//! The four cells entered through `buy`: no reserve and no fee (a bilateral position: one crossing order for each
//! resting level, at that level's price, its least fill all of it, then the match: review SW-4), a reserve and no fee,
//! a reserve and a fee (`--fee-bps`), and no reserve and a fee (at length in `fee_cli.rs`). A `--fee-bps` below nothing
//! on the reserve-backed commands: the least this side is paid. A reserve-backed `buy` with no `--fee-bps` shows the
//! row that charges and takes none
//! (review SW-14). The one `book` lists both forms, each line with its two switches.
//!
//! The reserve-backed form is the 171-byte family's, moved to contracts/legacy/ on 7 December 2026: its tests, and its
//! part of the world, are of the feature `legacy-cli` (its library is made by `library create` with no --form, which the
//! tool refuses); the bilateral ones run in every build.
#![cfg_attr(not(feature = "legacy-cli"), allow(dead_code, unused_imports, unused_variables, unused_macros))]

use std::path::PathBuf;
use std::process::Command;

use kpf_protocol::bilateral::{BilateralObj, BilateralOrder};
use kpf_protocol::error::from_hex;
use serde_json::{json, Value};

const KAS: i64 = 100_000_000;
/// The chain's time two days after the leg's entry (2,000 ticks): its fee owed is counted to it.
const NOW: &str = "1761150";

#[test]
fn a_bilateral_buy_meets_each_resting_level_at_its_price() {
    let mut h = H::new("bilateral");
    let w = World::new(&mut h, None);
    let a = h.key("a");
    let args = |more: &[&str]| -> Vec<String> {
        let mut v: Vec<String> = ["buy", "--lib-unchecked", "--dir", &w.orders, "--market", &w.market, "--units", "10", "--price", "11", "--margin", "40", "--anchor", &w.bi_anchor, "--registry", &w.bi_registry, "--scripts", &w.bi_lib, "--daa", "30500"].iter().map(|s| s.to_string()).collect();
        v.extend(more.iter().map(|s| s.to_string()));
        v
    };
    // The fourth cell is built (docs/DESIGN-SWITCHES.md, B.9's first piece): `--fee-bps` on a bilateral `buy` also meets the
    // lines of a fee book within it; this folder has none, so it meets the levels of no fee as it would without it.
    let out = h.said_at(&a, 30_400, &strs(&args(&["--fee-bps", "1"])));
    assert!(out.contains("THE CELL: no reserve, a holding fee") && out.contains("bought 5 unit(s) at 10 KAS a unit"), "{out}");
    // Ten units at 11 at the most: the level at 10 and the level at 10.5, each met by an order at its own price.
    let (d, out) = h.build_at(&a, 30_400, &strs(&args(&[])));
    assert!(out.contains("THE CELL: no reserve, no fee: a bilateral position") && out.contains("a library of bilateral positions has no fee pool"), "{out}");
    assert!(out.contains("BETWEEN THE TWO TRANSACTIONS") && out.contains("whoever matches first has the resting order's tip"), "{out}");
    assert!(out.contains("your order of 5 unit(s) at 10 KAS, its least fill all of it") && out.contains("your order of 5 unit(s) at 10.5 KAS, its least fill all of it"), "{out}");
    assert!(out.contains("bought 5 unit(s) at 10 KAS a unit: a bilateral position") && out.contains("bought 5 unit(s) at 10.5 KAS a unit: a bilateral position"), "{out}");
    assert!(out.contains("the order: 10 of 10 unit(s) bought") && !out.contains("at 12 KAS, its least fill"), "{out}");
    // The two crossing orders: the funder's, at the levels' prices, each of 5 units and a least fill of all 5; and the
    // two positions their matches wrote.
    let mut placed: Vec<BilateralOrder> = files(&d, "-bilateral-order.json").iter().map(|f| match state(f) {
        BilateralObj::Order(o) => o,
        o => panic!("{f} is an {}", o.kind()),
    }).collect();
    placed.sort_by_key(|o| o.price);
    assert_eq!(placed.iter().map(|o| o.price).collect::<Vec<_>>(), vec![10 * KAS, 105 * KAS / 10], "one crossing order a level, at its price");
    assert!(placed.iter().all(|o| o.min_fill == o.left && o.owner == key_of(&a) && o.tip == 0 && o.margin == 20 * KAS), "{placed:?}");
    assert_eq!(files(&d, "-bilateral-position.json").len(), 2, "two matches");
    // Review T37-10: each crossing order ends four max delays after the present, and --no-save with --submit is
    // refused (an order sent with no file could not be cancelled).
    assert!(placed.iter().all(|o| o.expiry > 30_500 && o.expiry == placed[0].expiry && (o.expiry - 30_500) % 4 == 0), "{placed:?}");
    let err = h.refused(&a, &strs(&args(&["--no-save", "--submit"])));
    assert!(err.contains("REFUSED: --no-save with --submit"), "{err}");
    // Twelve units with --rest: the two levels, and the 2 left rest as the funder's order at the limit.
    let (d, out) = h.build_at(&a, 30_400, &strs(&args(&["--units", "12", "--rest"])));
    assert!(out.contains("what is left rests: your order of 2 unit(s) at 11 KAS (--rest)"), "{out}");
    let rest = files(&d, "-bilateral-order.json").iter().filter_map(|f| match state(f) {
        BilateralObj::Order(o) if o.price == 11 * KAS => Some(o),
        _ => None,
    }).collect::<Vec<_>>();
    assert_eq!(rest.len(), 1, "the rest at the limit");
    // Without --rest what is left is said.
    let (_, out) = h.build_at(&a, 30_400, &strs(&args(&["--units", "12"])));
    assert!(out.contains("2 unit(s) of the order are left; nothing else crosses: --rest places them"), "{out}");
}

/// An offered side first where it is better: A long 10 at 10 against B, A's side offered for 3 KAS with a gift of 1
/// (effective entry 8.2); a resting short order of D at 8.5. C buys 15 at 9: the side whole at 8.2, then the order's
/// level at 8.5 by a crossing order and its match.
#[test]
fn a_bilateral_buy_takes_an_offered_side_first_where_it_is_better() {
    let mut h = H::new("offered");
    let (funder, a, b, c, d, m0) = (h.key("funder"), h.key("a"), h.key("b"), h.key("c"), h.key("d"), h.key("member0"));
    let genesis = h.p("committee.json");
    let (cd, _) = h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &genesis]);
    let empty = h.obj(&cd, "committee", 30_000);
    let (cd, _) = h.build(&funder, &["member", "join", "--committee", &empty, "--genesis", &genesis, "--member", "0", "--amount", "5000", "--owner", &m0]);
    let staked = h.obj(&cd, "committee", 30_010);
    let feed = h.p("feed.txt");
    std::fs::write(&feed, FEED).unwrap();
    let market = h.p("market.json");
    h.ok(&["market", "create", "--committee", &genesis, "--feed", &feed, "--out", &market]);
    let (lib, out) = h.build(&funder, &["library", "create", "--form", "bilateral", "--anchors", "4"]);
    let registry = out.lines().filter_map(|l| l.strip_prefix("written: ")).filter(|f| f.ends_with("-tx.json")).nth(1).expect("the registry's genesis").to_string();
    let anchors = h.objs(&lib, "bilateral-anchor", 30_050);
    for s in ["KpfOrderPlace", "KpfOrderMatch", "KpfOfferPlaceBilateral", "KpfOfferTakeBilateral"] {
        h.obj(&lib, &format!("script-{s}"), 30_050);
    }
    let script = |name: &str| kpf_protocol::split::PARTS.iter().filter(|p| p.source == name).map(|p| p.name.to_string()).chain((!kpf_protocol::split::is_source(name)).then(|| name.to_string())).map(|n| files(&lib, &format!("-script-{n}.json"))[0].clone()).collect::<Vec<_>>().join(",");
    let order = |h: &mut H, who: &str, way: &str, price: &str, units: &str, anchor: usize, daa: u64| -> String {
        let (dd, _) = h.build(who, &["order", "place", "--lib-unchecked", "--direction", way, "--market", &market, "--units", units, "--price", price, "--margin", "20", "--anchor", &anchors[anchor], "--registry", &registry, "--script", &script("KpfOrderPlace")]);
        h.obj(&dd, "bilateral-order", daa)
    };
    let (lo, so) = (order(&mut h, &a, "long", "10", "10", 0, 30_110), order(&mut h, &b, "short", "10", "10", 1, 30_120));
    let (dd, _) = h.build(&funder, &["order", "match", "--long", &lo, "--short", &so, "--script", &script("KpfOrderMatch"), "--daa", "30500"]);
    let position = h.obj(&dd, "bilateral-position", 30_600);
    let (dd, _) = h.build(&a, &["offer", "place", "--position", &position, "--price", "3", "--gift", "1", "--anchor", &anchors[2], "--registry", &registry, "--script", &script("KpfOfferPlaceBilateral"), "--daa", "30700"]);
    let note = h.obj(&dd, "offered-side", 30_710);
    let resting = order(&mut h, &d, "short", "8.5", "5", 2, 30_130);
    let book = h.p("book");
    std::fs::create_dir_all(&book).unwrap();
    for (f, n) in [(&position, "position"), (&note, "note"), (&resting, "resting")] {
        std::fs::copy(f, format!("{book}/{n}.json")).unwrap();
    }
    // (The side's maintenance at the feed's reading: review T37-9.)
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
    let feed_log = h.p("feed.log");
    std::fs::write(&feed_log, format!("{{\"tick\": 30700, \"t\": {ms}, \"p\": 9}}\n")).unwrap();
    let (_, out) = h.build_at(&c, 30_700, &["buy", "--lib-unchecked", "--dir", &book, "--market", &market, "--units", "15", "--price", "9", "--margin", "30", "--committee", &staked, "--feed-log", &feed_log, "--anchor", &anchors[3], "--registry", &registry, "--scripts", &lib, "--daa", "30700"]);
    let first = out.find("bought 10 unit(s) at 8.2 KAS a unit: the offered long for 3 KAS (the gift 1 KAS) is taken").unwrap_or_else(|| panic!("{out}"));
    let second = out.find("bought 5 unit(s) at 8.5 KAS a unit: a bilateral position").unwrap_or_else(|| panic!("{out}"));
    assert!(first < second && out.contains("the order: 15 of 15 unit(s) bought"), "{out}");
    // Without --committee the side is passed over, said so, and the order's level alone is met.
    let (_, out) = h.build_at(&c, 30_700, &["buy", "--lib-unchecked", "--dir", &book, "--market", &market, "--units", "15", "--price", "9", "--margin", "30", "--anchor", &anchors[3], "--registry", &registry, "--scripts", &lib, "--daa", "30700"]);
    assert!(out.contains("passed over: an offered long at 8.2 KAS a unit (effective entry) for 10 unit(s): not taken without --committee FILE") && out.contains("bought 5 unit(s) at 8.5 KAS a unit"), "{out}");
    // Review T37-9: without --feed-log the side is passed over, said so; it was judged at the limit (9 KAS), which
    // flatters a long bought there.
    let (_, out) = h.build_at(&c, 30_700, &["buy", "--lib-unchecked", "--dir", &book, "--market", &market, "--units", "15", "--price", "9", "--margin", "30", "--committee", &staked, "--anchor", &anchors[3], "--registry", &registry, "--scripts", &lib, "--daa", "30700"]);
    assert!(out.contains("an offered side is taken only where its maintenance is judged at the feed's reading (--feed-log FILE)") && out.contains("bought 5 unit(s) at 8.5 KAS a unit") && !out.contains("the offered long for 3 KAS (the gift 1 KAS) is taken"), "{out}");
}

// (Of the 171-byte family, moved to contracts/legacy/ on 7 December 2026.)
// (Its library is of the 171 family: `library create` with no --form is refused, so it runs with the feature `legacy-cli` alone.)
#[cfg(feature = "legacy-cli")]
#[test]
fn a_reserve_backed_buy_with_no_fee_and_a_negative_fee_refused() {
    let mut h = H::new("nofee");
    let w = World::new(&mut h, None);
    let watch = h.key("watch");
    let buy = |more: &[&str]| -> Vec<String> {
        let mut v: Vec<String> = ["buy", "--lib-unchecked", "--dir", &w.book, "--reserve", &w.reserve, "--market", &w.market, "--registry", &w.registry, "--units", "4", "--price", "13", "--scripts", &w.lib, "--now", NOW].iter().map(|s| s.to_string()).collect();
        v.extend(more.iter().map(|s| s.to_string()));
        v
    };
    let (_, out) = h.build_at(&watch, 60_000, &strs(&buy(&[])));
    assert!(out.contains("THE CELL: a reserve, no fee (a reserve-backed position") && out.contains("bought 4 unit(s) at 13 KAS a unit"), "{out}");
    assert!(out.contains("it faces the reserve's holder (one key)") && out.contains("Nothing of worth in a reserve before the payout limit"), "{out}");
    // A fee below nothing (docs/DESIGN-SWITCHES.md, B.5): the least this side is paid. A buy takes the row of no fee all
    // the same; a leg opened long at -5 bps is a fee the side behind the reserve pays, and both sides are told it; a
    // bid that asks to be paid half a basis point a day is placed.
    let (_, out) = h.build_at(&watch, 60_000, &strs(&buy(&["--fee-bps", "-1"])));
    assert!(out.contains("you take only a leg whose fee the side behind the reserve pays you, at least 1 basis points") && out.contains("bought 4 unit(s) at 13 KAS a unit"), "{out}");
    let open_script = h.obj(&w.lib, "script-KpfBackedOpenLeg", 33_050);
    let (_, out) = h.build_at(&w.me, 33_155, &["leg", "open", "--position", &w.position0, "--reserve", &w.reserve0, "--seed", &w.seed, "--market", &w.market, "--direction", "long", "--units", "10", "--price", "10", "--t0", "33150", "--key", &w.exec, "--fee-bps", "-5", "--fee-days", "10", "--script", &open_script]);
    assert!(out.contains("THE FEE: the side behind the reserve pays the side in the position 5 basis points of the entry's notional a day: 0.05 KAS a day (0.005 KAS a unit), from DAA 33150 until DAA 8673150 (10 days; 30 at the most)"), "{out}");
    assert!(out.contains("the side behind the reserve: 0.5 KAS off its reserve's equity at the entry, until the leg leaves") && out.contains("the reserve after: its equity less every bound"), "{out}");
    assert!(out.contains("the side behind the reserve pays you 5 basis points of the entry's notional"), "{out}");
    let err = h.refused(&w.me, &["leg", "open", "--position", &w.position0, "--reserve", &w.reserve0, "--seed", &w.seed, "--market", &w.market, "--direction", "long", "--units", "10", "--price", "10", "--t0", "33150", "--key", &w.exec, "--fee-bps", "-5", "--fee-days", "31", "--script", &open_script]);
    assert!(err.contains("a fee ends after its entry (DAA 33150) and 30 days after it at the most"), "{err}");
    // Side B's tool: at prices where its reserve, less every bound, would be below its requirement, the entry is
    // refused, though the row's gate (at the entry) takes it.
    let err = h.refused(&w.me, &["leg", "open", "--position", &w.position0, "--reserve", &w.reserve0, "--seed", &w.seed, "--market", &w.market, "--direction", "long", "--units", "10", "--price", "10", "--t0", "33150", "--key", &w.exec, "--fee-bps", "-5", "--fee-days", "10", "--reserve-prices", "20,0,0,0", "--script", &open_script]);
    assert!(err.contains("REFUSED: with this leg's bound of 0.5 KAS the reserve's equity, less every bound of the fees it pays, would be"), "{err}");
    let (_, out) = h.build(&w.exec, &["bid", "place", "--reserve", &w.reserve, "--market", &w.market, "--direction", "long", "--price", "12", "--units", "15", "--coins", "100", "--anchor", &w.anchor, "--registry", &w.registry, "--fee-bps", "-0.5", "--fee-upto", NOW, "--script", &h.obj(&w.lib, "script-KpfBidPlace", 33_050)]);
    assert!(out.contains("the bid takes only a leg whose fee the side behind the reserve pays its bidder, 0.0006 KAS a unit a day at the least"), "{out}");
    let err = h.refused(&w.exec, &["bid", "place", "--reserve", &w.reserve, "--market", &w.market, "--direction", "long", "--price", "12", "--units", "15", "--coins", "100", "--anchor", &w.anchor, "--registry", &w.registry, "--fee-bps", "51"]);
    assert!(err.contains("above 50 basis points a day"), "{err}");
}

// (Of the 171-byte family, moved to contracts/legacy/ on 7 December 2026.)
// (Its library is of the 171 family: `library create` with no --form is refused, so it runs with the feature `legacy-cli` alone.)
#[cfg(feature = "legacy-cli")]
#[test]
fn a_reserve_backed_buy_takes_a_leg_that_charges_only_when_told_the_most_it_pays() {
    let mut h = H::new("fee");
    let w = World::new(&mut h, Some("25"));
    let watch = h.key("watch");
    let buy = |more: &[&str]| -> Vec<String> {
        let mut v: Vec<String> = ["buy", "--lib-unchecked", "--dir", &w.book, "--reserve", &w.reserve, "--market", &w.market, "--registry", &w.registry, "--units", "10", "--price", "13", "--scripts", &w.lib, "--now", NOW].iter().map(|s| s.to_string()).collect();
        v.extend(more.iter().map(|s| s.to_string()));
        v
    };
    // No --fee-bps: the row that charges is shown and not taken (review SW-14).
    let out = h.said_at(&watch, 60_000, &strs(&buy(&[])));
    assert!(out.contains("NOT TAKEN: an offered long at 13 KAS a unit for 10 unit(s): its leg pays the side behind the reserve 0.025 KAS a unit a day, 19.23 basis points of that price, until DAA 25953150; no --fee-bps: no leg with a fee is taken"), "{out}");
    assert!(out.contains("to take a row with a fee, say the most you pay a day: --fee-bps N") && out.contains("no offer on the book that this order takes crosses 13 KAS a unit"), "{out}");
    assert!(!out.contains("bought"), "{out}");
    // At most 19 basis points of the price a unit: 0.0247 KAS a unit, less than the leg's 0.025. Not taken.
    let out = h.said_at(&watch, 60_000, &strs(&buy(&["--fee-bps", "19"])));
    assert!(out.contains("above --fee-bps 19 at that price (0.0247 KAS a unit)") && !out.contains("bought"), "{out}");
    // At most 20: 0.026 a unit. Taken, and what is paid a day is said.
    let (_, out) = h.build_at(&watch, 60_000, &strs(&buy(&["--fee-bps", "20"])));
    assert!(out.contains("THE CELL: a reserve, a holding fee") && out.contains("you pay the side behind the reserve at most 20 basis points"), "{out}");
    assert!(out.contains("bought 10 unit(s) at 13 KAS a unit: the offered position is taken for 54.5 KAS. You pay the side behind the reserve 19.23 basis points of your entry's notional a day: 0.25 KAS a day at these units (0.025 KAS a unit), off what the leg gains, until DAA 25953150"), "{out}");
    // An order that closes pays no fee from then: --fee-bps is not its.
    let err = h.refused(&watch, &strs(&buy(&["--fee-bps", "20", "--position", &w.offered])));
    assert!(err.contains("an order that closes (--position) hands its leg over"), "{err}");
}

// (Of the 171-byte family, moved to contracts/legacy/ on 7 December 2026.)
// (Its library is of the 171 family: `library create` with no --form is refused, so it runs with the feature `legacy-cli` alone.)
#[cfg(feature = "legacy-cli")]
#[test]
fn the_one_book_lists_both_forms_with_their_switches() {
    let mut h = H::new("book");
    let w = World::new(&mut h, Some("25"));
    // One folder: the three bilateral short orders and the reserve-backed offered long, and the reserve's file as R1.
    for f in std::fs::read_dir(&w.orders).unwrap() {
        let p = f.unwrap().path();
        std::fs::copy(&p, PathBuf::from(&w.book).join(p.file_name().unwrap())).unwrap();
    }
    let r1 = format!("{}/R1.json", w.book);
    std::fs::copy(&w.reserve, &r1).unwrap();
    let out = h.ok(&["book", "--dir", &w.book, "--market", &w.market, "--reserve", &r1, "--now", NOW]);
    let (asks, bids) = out.split_once("BIDS").expect("two sides");
    let line = |text: &str, has: &str| text.lines().find(|l| l.contains(has)).unwrap_or_else(|| panic!("no line with {has}:\n{out}")).to_string();
    let bi = line(asks, "10.5 KAS");
    assert!(bi.contains("isolated") && bi.contains("no fee") && bi.contains("a bilateral short order"), "{bi}");
    let rb = line(asks, "an offered position");
    assert!(rb.contains("13 KAS") && rb.contains("reserve R1: holds") && rb.contains("pays 19.23 bp a day"), "{rb}");
    assert!(asks.contains("12 KAS") && asks.contains("10 KAS") && !bids.contains("unit(s)"), "{out}");
    assert!(out.contains("each line says its two switches"), "{out}");
    // Review T37-14: the asks best first (the lowest), and what the rank leaves out said.
    let (at10, at13) = (asks.find(" 10 KAS").expect("an ask at 10"), asks.find(" 13 KAS").expect("an ask at 13"));
    assert!(at10 < at13, "the lowest ask first:\n{asks}");
    assert!(out.contains("ranked by the price a unit alone"), "{out}");
    // --form narrows; a reserve-backed book is of a reserve.
    let out = h.ok(&["book", "--dir", &w.book, "--market", &w.market, "--form", "bilateral"]);
    assert!(out.contains("isolated") && !out.contains("reserve R1"), "{out}");
    let out = h.ok(&["book", "--dir", &w.book, "--market", &w.market, "--reserve", &r1, "--form", "reserve-backed", "--now", NOW]);
    assert!(out.contains("reserve R1") && !out.contains("a bilateral short order"), "{out}");
    let err = h.fail(&["book", "--dir", &w.book, "--market", &w.market, "--form", "reserve-backed"]);
    assert!(err.contains("a reserve-backed book is of a reserve: give --reserve FILE"), "{err}");
    // No --reserve: the bilateral lines, and it says so.
    let out = h.ok(&["book", "--dir", &w.book, "--market", &w.market]);
    assert!(out.contains("a bilateral short order") && out.contains("no --reserve: no reserve-backed offer or bid is listed"), "{out}");
    // `show` reads the form from the file.
    let out = h.ok(&["show", "--object", &w.order_at_10]);
    assert!(out.contains("a bilateral object") && out.contains("short 5 unit(s) left at 10 KAS"), "{out}");
    let out = h.ok(&["show", "--object", &w.offered]);
    assert!(out.contains("backed by the reserve"), "{out}");
}

/// What a test stands on (see the file's head).
struct World {
    market: String,
    // The bilateral form: its library's folder, its registry, a free anchor, and the folder of its resting orders.
    bi_lib: String,
    bi_registry: String,
    bi_anchor: String,
    orders: String,
    order_at_10: String,
    // The reserve-backed form.
    lib: String,
    registry: String,
    anchor: String,
    me: String,
    exec: String,
    seed: String,
    reserve0: String,
    position0: String,
    reserve: String,
    offered: String,
    book: String,
}

impl World {
    fn new(h: &mut H, fee: Option<&str>) -> World {
        let funder = h.key("funder");
        let (me, exec, b, c, d) = (h.key("me"), h.key("exec"), h.key("b"), h.key("c"), h.key("d"));
        let genesis = h.p("committee.json");
        h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &genesis]);
        let feed = h.p("feed.txt");
        std::fs::write(&feed, FEED).unwrap();
        let market = h.p("market.json");
        h.ok(&["market", "create", "--committee", &genesis, "--feed", &feed, "--out", &market]);
        // The bilateral form: a library of 89 and four anchors; three short orders.
        let (bi_lib, out) = h.build(&funder, &["library", "create", "--form", "bilateral", "--anchors", "4"]);
        let txs: Vec<String> = out.lines().filter_map(|l| l.strip_prefix("written: ")).filter(|f| f.ends_with("-tx.json")).map(String::from).collect();
        let bi_registry = txs[1].clone();
        let bi_anchors = h.objs(&bi_lib, "bilateral-anchor", 30_050);
        let place = h.obj(&bi_lib, "script-KpfOrderPlace", 30_050);
        h.obj(&bi_lib, "script-KpfOrderMatch", 30_050);
        let orders = h.p("orders");
        std::fs::create_dir_all(&orders).unwrap();
        let mut order_at_10 = String::new();
        for (i, (who, price)) in [(&b, "10"), (&c, "10.5"), (&d, "12")].into_iter().enumerate() {
            let (dd, _) = h.build(who, &["order", "place", "--lib-unchecked", "--direction", "short", "--market", &market, "--units", "5", "--price", price, "--margin", "20", "--anchor", &bi_anchors[i], "--registry", &bi_registry, "--script", &place]);
            let f = h.obj(&dd, "bilateral-order", 30_100 + 10 * i as u64);
            let to = format!("{orders}/order-{i}.json");
            std::fs::copy(&f, &to).unwrap();
            if i == 0 {
                order_at_10 = to;
            }
        }
        // The reserve-backed form (a library of 75, a registry, a reserve of 50 KAS and a position of 20): of the 171-byte
        // family, moved to contracts/legacy/ on 7 December 2026, and built with the feature `legacy-cli` alone, as its tests are.
        let (lib, registry, anchor, seed, reserve0, position0, reserve, offered, book) = if !cfg!(feature = "legacy-cli") {
            Default::default()
        } else {
            let (lib, _) = h.build(&funder, &["library", "create", "--copies", "1"]);
            let lib_genesis = tx_file(&lib);
            let (rd, _) = h.build(&funder, &["registry", "create", "--lib", &lib_genesis, "--copies", "3"]);
            let (registry, anchors) = (tx_file(&rd), h.objs(&rd, "anchor", 33_060));
            let script = |h: &H, name: &str| h.obj(&lib, &format!("script-{name}"), 33_050);
            let (dd, out) = h.build(&exec, &["reserve", "open", "--lib", &lib_genesis, "--anchor", &anchors[0], "--script", &script(h, "KpfResOpen"), "--registry", &registry, "--market1", &market, "--held", "50", "--dispute-period", "600"]);
            let reserve0 = h.obj(&dd, "reserve", 33_100);
            let seed = out.split("seed ").nth(1).and_then(|s| s.get(..64)).expect("the reserve's seed").to_string();
            let (dd, _) = h.build(&me, &["position", "open", "--reserve", &reserve0, "--anchor", &anchors[1], "--script", &script(h, "KpfBackedOpen"), "--registry", &registry, "--seed", &seed, "--market1", &market, "--key", &exec, "--a", &me, "--b", &exec, "--a-margin", "20", "--dispute-period", "600"]);
            let position0 = h.obj(&dd, "reserve-backed position", 33_110);
            // Ten units long from 10, with a fee or none; applied; offered at 13 a unit (what the leg owes counted to NOW).
            let mut open = vec!["leg", "open", "--position", &position0, "--reserve", &reserve0, "--seed", &seed, "--market", &market, "--direction", "long", "--units", "10", "--price", "10", "--more", "5", "--t0", "33150", "--key", &exec];
            let open_script = script(h, "KpfBackedOpenLeg");
            open.extend(["--script", &open_script]);
            if let Some(f) = fee {
                open.extend(["--fee-bps", f]);
            }
            let (dd, out) = h.build_at(&me, 33_155, &open);
            assert!(out.contains(if fee.is_some() { "THE CELL: a reserve, a holding fee" } else { "THE CELL: a reserve, no fee" }), "{out}");
            let (entry, reserve) = (h.obj(&dd, "statement", 33_160), h.obj(&dd, "reserve", 33_160));
            let (dd, _) = h.build(&exec, &["statement", "apply", "--statement", &entry, "--script", &script(h, "KpfStmtApply"), "--daa", "33300"]);
            let position1 = h.obj(&dd, "reserve-backed position", 33_310);
            let (dd, _) = h.build_at(&me, 50_000, &["offer", "place", "--position", &position1, "--unit-price", "13", "--now", NOW, "--script", &script(h, "KpfOfferPlace")]);
            let (offered, note) = (h.obj(&dd, "reserve-backed position", 50_010), h.obj(&dd, "offer", 50_010));
            let book = h.p("board");
            std::fs::create_dir_all(&book).unwrap();
            std::fs::copy(&offered, format!("{book}/offered.json")).unwrap();
            std::fs::copy(&note, format!("{book}/note.json")).unwrap();
            (lib, registry, anchors[2].clone(), seed, reserve0, position0, reserve, offered, book)
        };
        World { market, bi_lib, bi_registry, bi_anchor: bi_anchors[3].clone(), orders, order_at_10, lib, registry, anchor, me, exec, seed, reserve0, position0, reserve, offered, book }
    }
}

fn strs(v: &[String]) -> Vec<&str> {
    v.iter().map(|s| s.as_str()).collect()
}
fn read(f: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap()
}
fn state(f: &str) -> BilateralObj {
    BilateralObj::decode(&from_hex(read(f)["bilateral"].as_str().unwrap()).unwrap()).unwrap()
}
fn key_of(f: &str) -> [u8; 32] {
    kpf_protocol::error::hex32(read(f)["publicKey"].as_str().unwrap()).unwrap()
}
fn files(dir: &str, end: &str) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path().display().to_string()).filter(|p| p.ends_with(end)).collect();
    v.sort();
    v
}
fn tx_file(dir: &str) -> String {
    std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).find(|p| p.to_string_lossy().ends_with("-tx.json")).unwrap_or_else(|| panic!("no transaction in {dir}")).display().to_string()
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
        let dir = std::env::temp_dir().join(format!("kpf-switches-cli-{tag}-{}", std::process::id()));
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
        if !std::path::Path::new(&path).exists() {
            self.ok(&["key", "create", "--out", &path]);
        }
        path
    }
    fn funding_at(&mut self, daa: u64) -> String {
        self.n += 1;
        let txid = format!("{:064x}", 0x51_0000u64 + self.n as u64);
        let path = self.p(&format!("funding-{}.json", self.n));
        std::fs::write(&path, serde_json::to_string(&json!([{ "txid": txid, "index": 0, "amount": 100_000u64 * KAS as u64, "daa": daa }])).unwrap()).unwrap();
        path
    }
    /// A command funded by `funder` with a coin that landed at `daa`, into a fresh out-dir: its dry-run folder and what it
    /// printed.
    fn build_at(&mut self, funder: &str, daa: u64, args: &[&str]) -> (String, String) {
        let fund = self.funding_at(daa);
        self.n += 1;
        let out = self.p(&format!("out{}", self.n));
        let mut a: Vec<&str> = args.to_vec();
        a.extend(["--funder", funder, "--funding", &fund, "--out-dir", &out]);
        let stdout = self.ok(&a);
        assert!(stdout.contains("not submitted"), "{stdout}");
        (format!("{out}/dry-run"), stdout)
    }
    /// What a command funded so says, where it sends nothing.
    fn said_at(&mut self, funder: &str, daa: u64, args: &[&str]) -> String {
        let fund = self.funding_at(daa);
        self.n += 1;
        let out = self.p(&format!("out{}", self.n));
        let mut a: Vec<&str> = args.to_vec();
        a.extend(["--funder", funder, "--funding", &fund, "--out-dir", &out]);
        self.ok(&a)
    }
    fn build(&mut self, funder: &str, args: &[&str]) -> (String, String) {
        self.build_at(funder, 0, args)
    }
    fn refused(&mut self, funder: &str, args: &[&str]) -> String {
        let fund = self.funding_at(60_000);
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

const FEED: &str = "kpf feed definition v1\nquantity: example underlying\nunit: KAS per whole unit\nsources: median of three named public sources\ntime: the price at the DAA score t0, mapped to the accepting block's timestamp\nsessions: always open\n";
