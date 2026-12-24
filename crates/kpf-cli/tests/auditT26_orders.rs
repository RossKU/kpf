//! Review T26 (the command line: `buy`/`sell` that take every row, `--at-market`, the coin that shows a position's
//! time, `position merge --net`, the trade's price). A module of `clearing_cli.rs` (whose helpers it uses), as
//! `review_t22b.rs` is: every test file of this crate is listed in its Cargo.toml (`autotests = false`), so this one
//! runs only where `clearing_cli.rs` has `#[path = "auditT26_orders.rs"] mod audit_t26;` beside the others:
//! `cargo test -p kpf-cli --test clearing_cli t26_`.
//!
//! A test that passes pins what was read to be right. A test marked `#[ignore = "T26-n ..."]` states what the
//! command should do and does not: `cargo test -p kpf-cli --test clearing_cli t26_ -- --ignored` shows it fail.

use super::*;

/// A reserve of 50 KAS, a position of 25 KAS entered long (10 units from 10) and settled; four anchors.
struct W {
    market: String,
    lib_dir: String,
    genesis: String,
    registry: String,
    anchors: Vec<String>,
    me: String,
    exec: String,
    watch: String,
    reserve1: String,
    position1: String,
}

fn world(h: &mut H) -> W {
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
    let (d, out) = h.build(&exec, &["reserve", "open", "--lib", &genesis, "--anchor", &anchors[0], "--script", &script(h, "KpfResOpen"), "--registry", &registry, "--market1", &market, "--held", "50", "--dispute-period", "600"]);
    let reserve0 = h.obj(&d, "reserve", 33_100);
    let seed = out.split("seed ").nth(1).and_then(|s| s.get(..64)).expect("the reserve's seed").to_string();
    let (d, _) = h.build(&me, &["position", "open", "--reserve", &reserve0, "--anchor", &anchors[1], "--script", &script(h, "KpfBackedOpen"), "--registry", &registry, "--seed", &seed, "--market1", &market, "--key", &exec, "--a", &me, "--b", &exec, "--a-margin", "20", "--dispute-period", "600"]);
    let position0 = h.obj(&d, "reserve-backed position", 33_110);
    let fund = coins(h, "entry", &[33_155]);
    let outd = h.p("out-entry");
    h.ok(&["leg", "open", "--position", &position0, "--reserve", &reserve0, "--seed", &seed, "--market", &market, "--direction", "long", "--units", "10", "--price", "10", "--more", "5", "--t0", "33150", "--script", &script(h, "KpfBackedOpenLeg"), "--key", &exec, "--funder", &me, "--funding", &fund, "--out-dir", &outd]);
    let d = format!("{outd}/dry-run");
    let (entry, reserve1) = (h.obj(&d, "statement", 33_160), h.obj(&d, "reserve", 33_160));
    let (d, _) = h.build(&watch, &["statement", "apply", "--statement", &entry, "--script", &script(h, "KpfStmtApply"), "--daa", "33300"]);
    let position1 = h.obj(&d, "reserve-backed position", 33_310);
    W { market, lib_dir, genesis, registry, anchors, me, exec, watch, reserve1, position1 }
}

/// A funding file of coins of 100,000 KAS each, one for each score in `daas`, in this order.
fn coins(h: &H, name: &str, daas: &[u64]) -> String {
    let p = h.p(&format!("funding-{name}.json"));
    let list: Vec<Value> = daas.iter().enumerate().map(|(i, d)| json!({ "txid": format!("{:064x}", 0x5eed_c000u64 + d * 16 + i as u64), "index": 0, "amount": 100_000u64 * 100_000_000, "daa": d })).collect();
    std::fs::write(&p, serde_json::to_string(&list).unwrap()).unwrap();
    p
}

fn script_of(h: &H, w: &W, name: &str) -> String {
    h.obj(&w.lib_dir, &format!("script-{name}"), 33_050)
}

/// The input that shows a position's time (docs 15.10, 15.28): every builder that names one takes any of the
/// payer's coins that landed at or after the position's time, and says that coin's own input number. A funding of
/// two coins, the first old (score 1) and the second late enough: the transaction is built, and the tool verifies it
/// by the engine before it writes it: a script told input 2 (or 3) where the late coin is the next one would fail.
/// The builders reachable at the command line: `offer place`, `offer take` (whole and a part), `bid hit` (whole and
/// a part), `position hand-over`, `position deposit`.
#[test]
fn t26_the_late_coin_is_the_input_the_script_is_told_in_every_builder_that_asks_for_one() {
    let mut h = H::new("t26coin");
    let w = world(&mut h);
    let (os, bs) = (script_of(&h, &w, "KpfOfferPlace"), script_of(&h, &w, "KpfBidPlace"));
    let (take_s, part_s, fill_s, bpart_s) = (script_of(&h, &w, "KpfOfferTake"), script_of(&h, &w, "KpfOfferTakePart"), script_of(&h, &w, "KpfBidHit"), script_of(&h, &w, "KpfBidHitPart"));
    let (d, _) = h.build(&w.exec, &["bid", "place", "--reserve", &w.reserve1, "--market", &w.market, "--direction", "long", "--price", "12", "--units", "15", "--coins", "100", "--coins-a-unit", "3", "--anchor", &w.anchors[2], "--registry", &w.registry, "--script", &bs]);
    let bid = h.obj(&d, "bid", 40_000);
    // offer place (input 2 + 1: the position, the copy, the old coin, the late one).
    let outd = h.p("out-offer");
    let out = h.ok(&["offer", "place", "--position", &w.position1, "--unit-price", "13", "--script", &os, "--funder", &w.me, "--funding", &coins(&h, "offer", &[1, 50_000]), "--out-dir", &outd]);
    assert!(out.contains("offered for 55 KAS"), "{out}");
    let d = format!("{outd}/dry-run");
    let (offered, note) = (h.obj(&d, "reserve-backed position", 50_010), h.obj(&d, "offer", 50_010));
    // offer take, whole and a part (the note is input 2: the late coin is input 4).
    h.ok(&["offer", "take", "--lib-unchecked", "--registry-unchecked", "--position", &offered, "--offer", &note, "--reserve", &w.reserve1, "--registry", &w.registry, "--script", &take_s, "--funder", &w.watch, "--funding", &coins(&h, "take", &[1, 60_000]), "--out-dir", &h.p("out-take")]);
    h.ok(&["offer", "take", "--lib-unchecked", "--registry-unchecked", "--position", &offered, "--offer", &note, "--units", "3", "--reserve", &w.reserve1, "--registry", &w.registry, "--script", &part_s, "--funder", &w.watch, "--funding", &coins(&h, "takepart", &[1, 60_000]), "--out-dir", &h.p("out-takepart")]);
    // bid hit, whole and a part.
    h.ok(&["bid", "hit", "--position", &w.position1, "--bid", &bid, "--script", &fill_s, "--funder", &w.me, "--funding", &coins(&h, "fill", &[1, 70_000]), "--out-dir", &h.p("out-fill")]);
    h.ok(&["bid", "hit", "--position", &w.position1, "--bid", &bid, "--units", "5", "--script", &bpart_s, "--funder", &w.me, "--funding", &coins(&h, "fillpart", &[1, 70_000]), "--out-dir", &h.p("out-fillpart")]);
    // position hand-over (both sign) and position deposit (the input after the copy).
    h.ok(&["position", "hand-over", "--position", &w.position1, "--to", &w.watch, "--script", &script_of(&h, &w, "KpfBackedHandOver"), "--key", &w.watch, "--funder", &w.me, "--funding", &coins(&h, "pass", &[1, 80_000]), "--out-dir", &h.p("out-pass")]);
    h.ok(&["position", "deposit", "--lib-unchecked", "--registry-unchecked", "--position", &w.position1, "--script", &script_of(&h, &w, "KpfBackedDeposit"), "--amount", "3", "--funder", &w.me, "--funding", &coins(&h, "add", &[1, 80_000]), "--out-dir", &h.p("out-add")]);
}

/// A meeting's trade is at the offer's price a unit (`bid match`: the user is paid what it asked, 40 KAS for 10 units of
/// 25 KAS coins, which is 11.5 a unit).
#[test]
fn t26_a_meeting_is_traded_at_the_offers_price() {
    let mut h = H::new("t26meet");
    let w = world(&mut h);
    let (os, bs, ms) = (script_of(&h, &w, "KpfOfferPlace"), script_of(&h, &w, "KpfBidPlace"), script_of(&h, &w, "KpfBidMatch"));
    let (d, _) = h.build(&w.exec, &["bid", "place", "--reserve", &w.reserve1, "--market", &w.market, "--direction", "long", "--price", "12", "--units", "15", "--coins", "100", "--coins-a-unit", "3", "--anchor", &w.anchors[2], "--registry", &w.registry, "--script", &bs]);
    let bid = h.obj(&d, "bid", 40_000);
    let outd = h.p("out-offer");
    let out = h.ok(&["offer", "place", "--position", &w.position1, "--unit-price", "11.5", "--script", &os, "--funder", &w.me, "--funding", &coins(&h, "offer", &[50_000]), "--out-dir", &outd]);
    assert!(out.contains("offered for 40 KAS"), "{out}");
    let d = format!("{outd}/dry-run");
    let (offered, note) = (h.obj(&d, "reserve-backed position", 50_010), h.obj(&d, "offer", 50_010));
    let read = |h: &H, who: &str, command: &str, funder: &str| -> String {
        let outd = h.p(&format!("out-{who}"));
        h.ok(&[&command.split(' ').collect::<Vec<_>>()[..], &["--position", &offered, "--offer", &note, "--bid", &bid, "--script", &ms, "--funder", funder, "--funding", &coins(h, who, &[60_000]), "--out-dir", &outd]].concat());
        let seen = h.p(&format!("seen-{who}"));
        std::fs::create_dir_all(&seen).unwrap();
        for (f, n) in [(&offered, "a"), (&note, "n"), (&bid, "b")] {
            std::fs::copy(f, format!("{seen}/{n}.json")).unwrap();
        }
        h.ok(&["registry", "read", "--tx", &tx_file(&format!("{outd}/dry-run")), "--dir", &seen, "--lib", &w.genesis, "--registry", &w.registry, "--daa", "60010"])
    };
    let out = read(&h, "meet", "bid match", &w.watch);
    assert!(out.contains("trade: sell 10 unit(s) at 11.5 KAS a unit"), "a meeting: the offer's price\n{out}");
}

/// T26-1 (open). A hit's trade is at the bid's price: the user signs and is paid `pay` (45 KAS: 12 a unit), not the
/// 40 KAS its offer asked. `trade_of` reads the offer's price from every transaction that spends an offer, a bid and
/// a position, and `bid hit` is one: its trade is written, and charted, at 11.5.
#[test]
fn t26_1_a_hit_is_traded_at_the_bids_price() {
    let mut h = H::new("t26hit");
    let w = world(&mut h);
    let (os, bs, ms) = (script_of(&h, &w, "KpfOfferPlace"), script_of(&h, &w, "KpfBidPlace"), script_of(&h, &w, "KpfBidHitOffered"));
    let (d, _) = h.build(&w.exec, &["bid", "place", "--reserve", &w.reserve1, "--market", &w.market, "--direction", "long", "--price", "12", "--units", "15", "--coins", "100", "--coins-a-unit", "3", "--anchor", &w.anchors[2], "--registry", &w.registry, "--script", &bs]);
    let bid = h.obj(&d, "bid", 40_000);
    let outd = h.p("out-offer");
    h.ok(&["offer", "place", "--position", &w.position1, "--unit-price", "11.5", "--script", &os, "--funder", &w.me, "--funding", &coins(&h, "offer", &[50_000]), "--out-dir", &outd]);
    let d = format!("{outd}/dry-run");
    let (offered, note) = (h.obj(&d, "reserve-backed position", 50_010), h.obj(&d, "offer", 50_010));
    let outd = h.p("out-hit");
    let out = h.ok(&["bid", "hit", "--position", &offered, "--offer", &note, "--bid", &bid, "--script", &ms, "--funder", &w.me, "--funding", &coins(&h, "hit", &[60_000]), "--out-dir", &outd]);
    assert!(out.contains("45"), "the user is paid what the bid pays, 45 KAS: {out}");
    let seen = h.p("seen-hit");
    std::fs::create_dir_all(&seen).unwrap();
    for (f, n) in [(&offered, "a"), (&note, "n"), (&bid, "b")] {
        std::fs::copy(f, format!("{seen}/{n}.json")).unwrap();
    }
    let out = h.ok(&["registry", "read", "--tx", &tx_file(&format!("{outd}/dry-run")), "--dir", &seen, "--lib", &w.genesis, "--registry", &w.registry, "--daa", "60010"]);
    assert!(out.contains("trade: sell 10 unit(s) at 12 KAS a unit"), "{out}");
}

/// T26-2 (open). An order at the market that closes (`sell --position`, `buy --position`) is held to no slippage: the
/// bids are not windowed at all (the limit stays the market's least, 1 sompi, for a sale; `limit` is only narrowed
/// to the slippage in the branch that opens). Here the best bid on the book, at 12, takes nothing (it takes no more
/// than 1 KAS of coins a unit, the position holds 2.5), and the next, at 9, 25 % under it, takes the position under
/// the default slippage of 3 %. In a run with a node the same holds after a part: the command goes on to the next
/// bid, whatever its price (`close_on`: the order's own `--at-market` is kept and its dispute period is never made).
#[test]
fn t26_2_a_closing_order_at_the_market_is_held_to_its_slippage() {
    let mut h = H::new("t26slip");
    let w = world(&mut h);
    let bs = script_of(&h, &w, "KpfBidPlace");
    let fs = script_of(&h, &w, "KpfBidHit");
    let (d, _) = h.build(&w.exec, &["bid", "place", "--reserve", &w.reserve1, "--market", &w.market, "--direction", "long", "--price", "12", "--units", "15", "--coins", "100", "--coins-a-unit", "1", "--anchor", &w.anchors[2], "--registry", &w.registry, "--script", &bs]);
    let best = h.obj(&d, "bid", 40_000);
    let (d, _) = h.build(&w.watch, &["bid", "place", "--reserve", &w.reserve1, "--market", &w.market, "--direction", "long", "--price", "9", "--units", "15", "--coins", "100", "--coins-a-unit", "3", "--anchor", &w.anchors[3], "--registry", &w.registry, "--script", &bs]);
    let worse = h.obj(&d, "bid", 40_000);
    let book = h.p("board");
    std::fs::create_dir_all(&book).unwrap();
    std::fs::copy(&best, format!("{book}/best.json")).unwrap();
    std::fs::copy(&worse, format!("{book}/worse.json")).unwrap();
    let (ok, out, err) = h.run(&["sell", "--lib-unchecked", "--dir", &book, "--reserve", &w.reserve1, "--market", &w.market, "--registry", &w.registry, "--units", "10", "--at-market", "--slippage", "3", "--script", &fs, "--funding", &coins(&h, "sell", &[60_000]), "--out-dir", &h.p("out-sell"), "--funder", &w.me, "--position", &w.position1]);
    assert!(ok, "{out}{err}");
    assert!(out.contains("the bid at 12 KAS a unit is passed over"), "the best bid takes nothing: {out}");
    assert!(!out.contains("sold 10 unit(s) at 9 KAS a unit"), "a bid 25 % under the best one took the position at the market, with a slippage of 3 %:\n{out}");
}
