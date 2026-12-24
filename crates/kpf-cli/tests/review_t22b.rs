//! Review T22, round two, the command line: the reviewer's tests of what the fixes of round one left or opened. A
//! module of `clearing_cli.rs` (whose helpers it uses), as `review_t22_exec.rs` is:
//! `cargo test -p kpf-cli --test clearing_cli t22b_`. A test of an open finding passes while the defect stands, and
//! said "open:" in its assertion message; the author has turned each round ("closed:").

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

fn world_b(h: &mut H, tag: &str) -> W {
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
    let fund = h.p(&format!("funding-{tag}-entry.json"));
    std::fs::write(&fund, serde_json::to_string(&json!([{ "txid": format!("{:064x}", 0x5eed_e100u64), "index": 0, "amount": 100_000u64 * 100_000_000, "daa": 33_155 }])).unwrap()).unwrap();
    let outd = h.p("out-entry");
    h.ok(&["leg", "open", "--position", &position0, "--reserve", &reserve0, "--seed", &seed, "--market", &market, "--direction", "long", "--units", "10", "--price", "10", "--more", "5", "--t0", "33150", "--script", &script(h, "KpfBackedOpenLeg"), "--key", &exec, "--funder", &me, "--funding", &fund, "--out-dir", &outd]);
    let d = format!("{outd}/dry-run");
    let (entry, reserve1) = (h.obj(&d, "statement", 33_160), h.obj(&d, "reserve", 33_160));
    let (d, _) = h.build(&watch, &["statement", "apply", "--statement", &entry, "--script", &script(h, "KpfStmtApply"), "--daa", "33300"]);
    let position1 = h.obj(&d, "reserve-backed position", 33_310);
    W { market, lib_dir, genesis, registry, anchors, me, exec, watch, reserve1, position1 }
}

fn coin_file(h: &H, name: &str, daa: u64) -> String {
    let p = h.p(&format!("funding-{name}.json"));
    std::fs::write(&p, serde_json::to_string(&json!([{ "txid": format!("{:064x}", 0x5eed_f100u64 + daa), "index": 0, "amount": 100_000u64 * 100_000_000, "daa": daa }])).unwrap()).unwrap();
    p
}

/// B2 (open, low): `chain_apply` now holds each state of a payload to an output of the transaction "with its least"
/// (`obj.least_value()`), and `trade_of` reads the trade of the states that survive. A bid's least is 0.4 KAS; the
/// script lets a fill leave it with 0.2 KAS (`pay <= held - NOTE_MIN`), and `bid_hit` writes the bid again with
/// what is left. A fill that leaves the bid under 0.4 KAS (the last coins of a bid that is emptied, the usual end of
/// a bid with a price in mind) is written as a trade by no indexer: the bid again is not "made", and `trade_of`
/// needs it (`left`). Here two bids of ten units at 12 for one position of ten: one holds 100 KAS (the control: the
/// last units, a whole fill, read as a trade), one holds 45.3 (the fill pays 45 and leaves 0.3).
#[test]
fn t22b_b2_the_fill_that_empties_a_bid_under_its_least_is_no_trade() {
    let mut h = H::new("t22b2");
    let w = world_b(&mut h, "b2");
    let (bs, fs) = (h.obj(&w.lib_dir, "script-KpfBidPlace", 33_050), h.obj(&w.lib_dir, "script-KpfBidHit", 33_050));
    let read_fill = |h: &mut H, coins: &str, anchor: &str, tag: &str| -> String {
        let (d, _) = h.build(&w.exec, &["bid", "place", "--reserve", &w.reserve1, "--market", &w.market, "--direction", "long", "--price", "12", "--units", "10", "--coins", coins, "--coins-a-unit", "3", "--anchor", anchor, "--registry", &w.registry, "--script", &bs]);
        let bid = h.obj(&d, "bid", 40_000);
        let (f, _) = h.build(&w.me, &["bid", "hit", "--position", &w.position1, "--bid", &bid, "--script", &fs]);
        let seen = h.p(&format!("seen-{tag}"));
        std::fs::create_dir_all(&seen).unwrap();
        std::fs::copy(&bid, format!("{seen}/bid.json")).unwrap();
        h.ok(&["registry", "read", "--tx", &tx_file(&f), "--dir", &seen, "--lib", &w.genesis, "--registry", &w.registry, "--daa", "70010"])
    };
    let rich = read_fill(&mut h, "100", &w.anchors[2], "rich");
    assert!(rich.contains("trade: sell 10 unit(s) at 12 KAS a unit (fill)"), "the control, the last units of a bid with coins left: {rich}");
    let lean = read_fill(&mut h, "45.3", &w.anchors[3], "lean");
    assert!(lean.contains("trade: sell 10 unit(s) at 12 KAS a unit"), "closed: a fill that leaves the bid 0.3 KAS (its least is 0.4) is a trade: {lean}");
}

/// A part of an offer taken is a trade (the report's A4 fix reads it of the states the transaction's outputs have:
/// the part in the taker's hands, the rest and the offer of the rest). No test of the fix has this case.
#[test]
fn t22b_b2b_a_part_of_an_offer_taken_is_a_trade() {
    let mut h = H::new("t22b2b");
    let w = world_b(&mut h, "b2b");
    let (os, ps) = (h.obj(&w.lib_dir, "script-KpfOfferPlace", 33_050), h.obj(&w.lib_dir, "script-KpfOfferTakePart", 33_050));
    let outd = h.p("out-offer");
    h.ok(&["offer", "place", "--position", &w.position1, "--price", "7", "--script", &os, "--funder", &w.me, "--funding", &coin_file(&h, "offer", 50_000), "--out-dir", &outd]);
    let d = format!("{outd}/dry-run");
    let (offered, note) = (h.obj(&d, "reserve-backed position", 50_010), h.obj(&d, "offer", 50_010));
    let outd = h.p("out-part");
    h.ok(&["offer", "take", "--lib-unchecked", "--registry-unchecked", "--position", &offered, "--offer", &note, "--units", "3", "--reserve", &w.reserve1, "--registry", &w.registry, "--script", &ps, "--funder", &w.watch, "--funding", &coin_file(&h, "part", 60_000), "--out-dir", &outd]);
    let seen = h.p("seen");
    std::fs::create_dir_all(&seen).unwrap();
    std::fs::copy(&offered, format!("{seen}/offered.json")).unwrap();
    std::fs::copy(&note, format!("{seen}/note.json")).unwrap();
    let out = h.ok(&["registry", "read", "--tx", &tx_file(&format!("{outd}/dry-run")), "--dir", &seen, "--lib", &w.genesis, "--registry", &w.registry, "--daa", "60010"]);
    assert!(out.contains("trade: buy 3 unit(s) at 8.2 KAS a unit (part)"), "{out}");
}

/// B1 (open, medium): the loop's watch compares a statement's price with the price of THIS round and not with the
/// price of the statement's time, and it keeps no memory of a dispute it lost. Three consequences, shown here:
///
/// 1. a statement that was disputed and answered right stands again (`late` marked `LATE_AGAIN`), and while its
///    last time to dispute has not come the loop disputes it again, at the same feed, for as long as the stater
///    answers: each answer costs the loop its whole bond (a quarter to the stater, a quarter to whoever answers,
///    half stays in the copy);
/// 2. the loop's own step (a liquidation it stated at the price of its round) is disputed by the loop a few rounds
///    later, where the price has moved more than `--watch-bps` plus the tolerance (2.5 %): the loop pays itself;
/// 3. the feed's price is the round's: a feed that lags a move disputes every right statement of the move.
#[test]
fn t22b_b1_the_loop_disputes_a_statement_that_stood_again_and_its_own_liquidation() {
    let mut h = H::new("t22b1");
    let w = world_b(&mut h, "b1");
    let script = |h: &H, name: &str| h.obj(&w.lib_dir, &format!("script-{name}"), 33_050);
    for name in ["KpfStmtApply", "KpfStmtVoid", "KpfStmtState", "KpfStmtDisputePoint", "KpfBackedAnswerRow"] {
        script(&h, name);
    }
    // (Step 1: who sends a round. A step is stated by the position's user or its reserve's holder alone: the loop that
    // steps is the owner's, `exec`.)
    let round = |h: &mut H, files: &[&str], what: &str, now: &str, price: &str, by: &str| -> (String, String) {
        h.n += 1;
        let folder = h.p(&format!("xdir{}", h.n));
        std::fs::create_dir_all(&folder).unwrap();
        for f in files {
            std::fs::copy(f, std::path::Path::new(&folder).join(std::path::Path::new(f).file_name().unwrap())).unwrap();
        }
        let (fund, out) = (h.funding(100_000), h.p(&format!("keep{}", h.n)));
        let text = h.ok(&["executor", "run", "--jobs", what, "--bond-max", "10", "--dir", &folder, "--reserve", &w.reserve1, "--market", &w.market, "--price", price, "--rounds", "1", "--now", now, "--daa", now, "--scripts", &w.lib_dir, "--funder", by, "--funding", &fund, "--out-dir", &out]);
        (text, format!("{out}/dry-run"))
    };
    // 1. A leaving stated at 12 (the committee's price of its time, say: the statement is right), disputed at its
    // first row and answered right: it stands again, landed at 41,030, its last time to dispute 41,700.
    let (ld, _) = h.build(&w.me, &["leg", "close", "--position", &w.position1, "--leg", "1", "--prices", "12", "--t0", "41000", "--script", &script(&h, "KpfStmtState")]);
    let wrong = h.obj(&ld, "statement", 41_010);
    let (d, _) = h.build(&w.watch, &["statement", "dispute", "--lib-unchecked", "--registry-unchecked", "--statement", &wrong, "--point", "1", "--script", &script(&h, "KpfStmtDisputePoint")]);
    let (d, out) = h.build(&w.me, &["statement", "answer", "--statement", &h.obj(&d, "disputed statement", 41_020), "--script", &script(&h, "KpfBackedAnswerRow")]);
    assert!(out.contains("is RIGHT"), "{out}");
    let again = h.obj(&d, "statement", 41_030);
    let (out, _) = round(&mut h, &[&again, &w.reserve1], "apply,dispute", "41040", "10", &w.watch);
    assert!(!out.contains("statement dispute"), "closed: a statement that was answered right is not disputed again: {out}");
    // 2. The loop's own step at 7.8 (below the maintenance of the position), then a round at 7.4 (5 % under): its own
    // statement is 5 % from the round's price, and is disputed by the same funder.
    let (out, d) = round(&mut h, &[&w.position1, &w.reserve1], "liquidate", "41000", "7.8", &w.exec);
    assert!(out.contains("KEPT: position liquidate"), "{out}");
    // (Of the grid's time 40,900, landed within its max delay.)
    let step = h.obj(&d, "statement", 40_910);
    let (out, _) = round(&mut h, &[&step, &w.reserve1], "apply,dispute", "41050", "7.4", &w.exec);
    assert!(!out.contains("statement dispute"), "closed: the loop does not dispute the step it stated itself: {out}");
}

/// B3 (open, medium): the watch is fail-open. Where the round has no price (the feed's file is older than
/// `--price-age`, empty, or missing: the feed stopped, the very case `--price-age` is for) or no `--market` is said
/// (`--do dispute` does not ask for one), `off_price` is not asked and every statement of the reserve is applied, a
/// leaving 20 % from the price it is applied at included: the reserve pays. Here the statement of the loop's own test
/// (a leaving at 12 where the price is 10, which the loop refuses to apply and disputes) is applied.
#[test]
fn t22b_b3_the_watch_is_off_where_the_price_is_gone_or_the_market_is_not_said() {
    let mut h = H::new("t22b3");
    let w = world_b(&mut h, "b3");
    let script = |h: &H, name: &str| h.obj(&w.lib_dir, &format!("script-{name}"), 33_050);
    for name in ["KpfStmtApply", "KpfStmtVoid", "KpfStmtState", "KpfStmtDisputePoint"] {
        script(&h, name);
    }
    let (ld, _) = h.build(&w.me, &["leg", "close", "--position", &w.position1, "--leg", "1", "--prices", "12", "--t0", "41000", "--script", &script(&h, "KpfStmtState")]);
    let wrong = h.obj(&ld, "statement", 41_010);
    let folder_of = |h: &mut H| -> String {
        h.n += 1;
        let folder = h.p(&format!("xdir{}", h.n));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::copy(&wrong, format!("{folder}/wrong.json")).unwrap();
        std::fs::copy(&w.reserve1, format!("{folder}/shard.json")).unwrap();
        folder
    };
    // The control: with the price and the market the statement is not applied (and is disputed while it can be). (Step
    // 1: the rounds are at 41,800, after its last time to dispute, 41,700, as 41,200 was after 41,150 at 50.)
    let folder = folder_of(&mut h);
    let (fund, out) = (h.funding(100_000), h.p("keep-control"));
    let text = h.ok(&["executor", "run", "--jobs", "apply,dispute", "--bond-max", "10", "--dir", &folder, "--reserve", &w.reserve1, "--market", &w.market, "--price", "10", "--rounds", "1", "--now", "41800", "--daa", "41800", "--scripts", &w.lib_dir, "--funder", &w.watch, "--funding", &fund, "--out-dir", &out]);
    assert!(text.contains("this loop does not apply it") && !text.contains("KEPT"), "{text}");
    // The feed's file is empty (a feed that stopped, or a reader between its two writes): the same statement is applied.
    let empty = h.p("price-empty.txt");
    std::fs::write(&empty, "").unwrap();
    let folder = folder_of(&mut h);
    let (fund, out) = (h.funding(100_000), h.p("keep-empty"));
    let text = h.ok(&["executor", "run", "--jobs", "apply,dispute", "--bond-max", "10", "--dir", &folder, "--reserve", &w.reserve1, "--market", &w.market, "--price-file", &empty, "--rounds", "1", "--now", "41800", "--daa", "41800", "--scripts", &w.lib_dir, "--funder", &w.watch, "--funding", &fund, "--out-dir", &out]);
    assert!(text.contains("the round has no price to hold it to") && !text.contains("KEPT"), "closed: with no price this round the loop applies no watched statement: {text}");
    // No `--market`, with `dispute` asked for and a price: the same.
    let folder = folder_of(&mut h);
    let (fund, out) = (h.funding(100_000), h.p("keep-nomarket"));
    let text = h.fail(&["executor", "run", "--jobs", "apply,dispute", "--bond-max", "10", "--dir", &folder, "--reserve", &w.reserve1, "--price", "10", "--rounds", "1", "--now", "41800", "--daa", "41800", "--scripts", &w.lib_dir, "--funder", &w.watch, "--funding", &fund, "--out-dir", &out]);
    assert!(text.contains("--market FILE and --price"), "closed: `dispute` with no market is refused: {text}");
}
