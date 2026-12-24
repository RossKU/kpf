//! One exit at the command line (docs/DESIGN-EXIT-ONE.md; its steps 1 and 2: the tool, then the scripts that take a ticket).
//! `position exit` is the one entrance for every kind of position: the user's own close (the default), a ticket (`--stop`,
//! `--take`, `--after`, `--anyone`; `--cancel`, `--replace`), a close by both written partly signed for the counterparty
//! (`--ask-counterparty`, each rebuild first spending the previous partial's coin: review IR12-7) and a sale at a limit
//! (`--at`, refused for a side behind a reserve); `offer place` refuses a `--to` of the exit's mark; anyone executes a
//! ticket (`--execute`), the fee paid to it when the close is applied; `--replace` in one transaction; the loop's job
//! exits executes any key's ticket and spends dead tickets at once in one transaction each (IR12-9); the 183 watch judges
//! a price by the stater's key; a match stamps both side times with its orders' later landing (E). From files,
//! with no node, as `auditIR9_exposure_cli.rs` and `auditM1_mark_cli.rs` run them: every transaction is verified in the
//! script engine before its files are written.

#![allow(dead_code)]

use std::path::PathBuf;
use std::process::Command;

use kpf_protocol::bilateral::BilateralObj;
use kpf_protocol::exit::{self, ExitNote};
use serde_json::{json, Value};

const KAS: u64 = 100_000_000;
const SOMPI: i64 = 100_000_000;

/// Two pairs of orders of the bilateral form, A long at 10 and B short, 20 KAS each, matched into two positions of 183
/// bytes landed at 30,600 (as `bilateral2_cli.rs`): 10 units, then 9. (Two positions of the same terms, legs and entries
/// whose sides never stated have the same `hu` before the stamp of step 2: a ticket of one is live on the other.)
fn two_183(h: &mut H, lib: &Lib, market: &str, a: &str, b: &str, funder: &str) -> Vec<String> {
    let mut place = h.obj(&lib.dir, "script-KpfOrderPlace", 30_050);
    let mut orders = vec![];
    for (i, (who, way)) in [(a, "long"), (b, "short"), (a, "long"), (b, "short")].into_iter().enumerate() {
        let units = if i < 2 { "10" } else { "9" };
        let (d, _) = h.build(who, &["order", "place", "--lib-unchecked", "--direction", way, "--market", market, "--units", units, "--price", "10", "--margin", "20", "--dispute-period", "600", "--anchor", &lib.anchors[i], "--registry", &lib.registry, "--script", &place]);
        orders.push(h.obj(&d, "bilateral-order", 30_100 + 100 * i as u64));
        place = h.obj(&d, "script-KpfOrderPlace", 30_100 + 100 * i as u64);
    }
    let mut m = h.obj(&lib.dir, "script-KpfOrderMatch", 30_050);
    let mut positions = vec![];
    for k in 0..2 {
        let (d, _) = h.build(funder, &["order", "match", "--long", &orders[2 * k], "--short", &orders[2 * k + 1], "--script", &m, "--daa", "30500"]);
        positions.push(h.obj(&d, "bilateral-position", 30_600));
        m = h.obj(&d, "script-KpfOrderMatch", 30_600);
    }
    positions
}

/// B's reserve R (`held` KAS) facing A: B behind R short 10 at 10, A long in the position with 20 KAS; the position and
/// R after its take, landed at 30,900 (as `auditM1_mark_cli.rs`).
fn facing(h: &mut H, lib: &Lib, market: &str, b: &str, a: &str, funder: &str, held: &str) -> (String, String) {
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (d, _) = h.build(b, &["reserve", "open", "--form", "bilateral", "--market", market, "--held", held, "--lib", &lib.genesis, "--anchor", &lib.anchors[4], "--registry", &lib.registry, "--script", &s(h, "KpfResOpenBilateral")]);
    let r = h.obj(&d, "either-reserve", 30_100);
    let (d, _) = h.build(b, &["order", "place", "--lib-unchecked", "--reserve", &r, "--direction", "short", "--market", market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[5], "--registry", &lib.registry, "--script", &s(h, "KpfOrderPlace")]);
    let short = h.obj(&d, "either-order", 30_200);
    let (d, _) = h.build(a, &["order", "place", "--takes-behind", "--margin", "20", "--direction", "long", "--market", market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[6], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &s(h, "KpfOrderPlace")]);
    let long = h.obj(&d, "either-order", 30_200);
    let takes = h.objs(&lib.dir, "script-KpfResTakeLeg", 30_050);
    let (d, _) = h.build(funder, &["order", "match", "--long", &long, "--short", &short, "--reserve", &r, "--take", &takes[0], "--script", &s(h, "KpfOrderMatchBehind")]);
    (h.obj(&d, "either-position", 30_900), h.obj(&d, "either-reserve", 30_900))
}

/// The object of a file.
fn obj_of(f: &str) -> BilateralObj {
    BilateralObj::decode(&kpf_protocol::error::from_hex(read(f)["bilateral"].as_str().unwrap()).unwrap()).unwrap()
}

/// The exit note of a ticket's file.
fn note_of(f: &str) -> ExitNote {
    let BilateralObj::Offer(o) = obj_of(f) else { panic!("{f} is not an offer note") };
    ExitNote::of_offer(&o).unwrap_or_else(|| panic!("{f} is an offered side, not a ticket"))
}

/// The own close by `position exit` (the default way out) on both forms; a sale at a limit on 183, refused for a side
/// behind on 249.
#[test]
fn the_own_close_and_the_sale_at_a_limit_on_every_form() {
    let mut h = H::new("exit-now");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let ps = two_183(&mut h, &lib, &market, &a, &b, &funder);
    // (183: today's `position close`, through the one entrance.)
    let (d, out) = h.build(&a, &["position", "exit", "--position", &ps[0], "--side", "a", "--now", "--t0", "31000", "--price", "10", "--force", "--script", &s(&h, "KpfBiState")]);
    assert!(out.contains("your own close of side a") && out.contains("== position close"), "{out}");
    assert!(!h.objs(&d, "bilateral-statement", 31_010).is_empty(), "the statement is written");
    // (The default is the own close: no --now.)
    let (_, out) = h.build(&a, &["position", "exit", "--position", &ps[0], "--side", "a", "--t0", "31000", "--price", "10", "--force", "--script", &s(&h, "KpfBiState")]);
    assert!(out.contains("== position close"), "{out}");
    // (249, one side behind: the side in the position closes.)
    let (pos, _) = facing(&mut h, &lib, &market, &b, &a, &funder, "300");
    let (d, out) = h.build(&a, &["position", "exit", "--position", &pos, "--side", "a", "--t0", "31000", "--price", "10", "--script", &s(&h, "KpfBiStateBehind")]);
    assert!(out.contains("one side in the position and one behind its own reserve") && out.contains("== statement"), "{out}");
    assert!(!h.objs(&d, "either-statement", 31_010).is_empty(), "the 249 statement is written");
    // (A sale at a limit: the side offered, 183.)
    let (d, out) = h.build(&a, &["position", "exit", "--position", &ps[1], "--side", "a", "--at", "10.5", "--daa", "31000", "--anchor", &lib.anchors[7], "--registry", &lib.registry, "--script", &s(&h, "KpfOfferPlaceBilateral")]);
    assert!(out.contains("offered: side A of the position for 10.5 KAS"), "{out}");
    let BilateralObj::Offer(o) = obj_of(&h.obj(&d, "offered-side", 31_010)) else { panic!() };
    assert!(ExitNote::of_offer(&o).is_none() && o.price == 1_050_000_000, "an offered side, not a ticket");
    // (A side behind is not sold at a price.)
    let err = h.refused(&b, &["position", "exit", "--position", &pos, "--side", "b", "--at", "10.5", "--anchor", &lib.anchors[8], "--registry", &lib.registry, "--script", &s(&h, "KpfOfferPlaceBilateral")]);
    assert!(err.contains("a side behind a reserve is not sold at a price") && err.contains("2.10"), "{err}");
    // (One way out at a time.)
    let err = h.refused(&a, &["position", "exit", "--position", &ps[1], "--side", "a", "--at", "10.5", "--stop", "9"]);
    assert!(err.contains("one way out at a time"), "{err}");
    // (`offer place --to` of the exit's mark: refused, of both forms.)
    let mark = kpf_protocol::error::to_hex(&exit::exit_to(0));
    let err = h.refused(&a, &["offer", "place", "--position", &ps[1], "--price", "1", "--to", &mark, "--daa", "31000", "--anchor", &lib.anchors[9], "--registry", &lib.registry, "--script", &s(&h, "KpfOfferPlaceBilateral")]);
    assert!(err.contains("the exit's mark"), "{err}");
    let err = h.refused(&a, &["offer", "place", "--position", &pos, "--side", "a", "--price", "1", "--to", &mark, "--daa", "31000", "--anchor", &lib.anchors[9], "--registry", &lib.registry, "--script", &s(&h, "KpfOfferPlaceBilateral")]);
    assert!(err.contains("the exit's mark"), "{err}");
}

/// A ticket: placed with a stop and a take-profit (its note read back: the exit's mark, `hu` of the side, lo and hi by
/// the side's direction, F), shown live; a second one refused while one stands; `--replace` in two transactions;
/// `--cancel`; a fee above what a late execution costs a stranger refused; a stop at the close band refused; on 249, of the side behind.
#[test]
fn a_ticket_is_placed_replaced_and_cancelled() {
    let mut h = H::new("exit-ticket");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let ps = two_183(&mut h, &lib, &market, &a, &b, &funder);
    let place = s(&h, "KpfOfferPlaceBilateral");
    let dir = h.p("loop");
    std::fs::create_dir_all(&dir).unwrap();
    let p0 = into(&dir, &ps[0], 30_600);
    // A long: a stop at 9.6 is the low level, a take-profit at 11 the high.
    let (d, out) = h.build(&a, &["position", "exit", "--position", &p0, "--side", "a", "--stop", "9.6", "--take", "11", "--dir", &dir, "--daa", "31000", "--anchor", &lib.anchors[7], "--registry", &lib.registry, "--script", &place]);
    assert!(out.contains("STOP (the low level) at 9.6 KAS") && out.contains("at or below 9.576 KAS") && out.contains("at or above 11.0275 KAS"), "{out}");
    assert!(out.contains("THE LEVELS ARE PUBLIC") && out.contains("WHAT ENDS IT") && out.contains("NOT the counterparty's parts, marks, withdrawals or hand-over") && out.contains("WHO EXECUTES IT: anyone"), "{out}");
    let t = h.obj(&d, "offered-side", 31_010);
    let n = note_of(&t);
    let BilateralObj::Position(x) = obj_of(&p0) else { panic!() };
    assert_eq!(n.hu, exit::hu_183(&x, 1).unwrap(), "the ticket binds the user's side");
    assert_eq!((n.key, n.side, n.lo, n.hi, n.after, n.expiry), (x.a_key, 1, 960_000_000, 1_100_000_000, 0, 0));
    let BilateralObj::Offer(o) = obj_of(&t) else { panic!() };
    assert!(exit::is_exit_to(&o.to) && o.gift == 20_000_000, "the fee, its gift: 0.2 KAS by default");
    assert_eq!(read(&t)["amount"].as_u64(), Some(100_000_000), "the ticket's coins: 1 KAS by default (review IR14-5)");
    assert!(out.contains("THE FEE: 0.2 KAS") && out.contains("THE TICKET'S COINS: 1 KAS"), "{out}");
    assert!(read(&format!("{dir}/exits.json"))["levels"][0]["stop"].as_i64() == Some(960_000_000), "the market's levels kept");
    let shown = h.ok(&["show", "--object", &t, "--position", &p0]);
    assert!(shown.contains("a TICKET of the exit") && shown.contains("LIVE") && shown.contains("9.576"), "{shown}");
    let shown = h.ok(&["show", "--object", &t, "--position", &ps[1]]);
    assert!(shown.contains("DEAD"), "of the other position, which binds another side: {shown}");
    let t0 = into(&dir, &t, 31_010);
    // One ticket a position side: a second refused; --replace spends the first and writes the new one in ONE transaction.
    let err = h.refused(&a, &["position", "exit", "--position", &p0, "--side", "a", "--stop", "9.5", "--dir", &dir, "--daa", "31000", "--anchor", &lib.anchors[8], "--registry", &lib.registry, "--script", &place]);
    assert!(err.contains("a ticket of side A stands on this position"), "{err}");
    let (d, out) = h.build(&a, &["position", "exit", "--position", &p0, "--side", "a", "--stop", "9.5", "--take", "11.5", "--replace", "--dir", &dir, "--daa", "31000", "--anchor", &lib.anchors[8], "--registry", &lib.registry, "--script", &place]);
    assert!(out.contains("ONE TRANSACTION") && out.contains("== position exit: tickets replaced in one transaction") && !out.contains("== position exit --cancel"), "{out}");
    let t1 = h.obj(&d, "offered-side", 31_020);
    assert_eq!(note_of(&t1).lo, 950_000_000);
    assert_eq!(read(&t1)["amount"].as_u64(), Some(100_000_000), "the old ticket's coins moved into the new one");
    // --cancel, of the file given (the new ticket).
    let t1 = into(&dir, &t1, 31_020);
    std::fs::remove_file(&t0).unwrap();
    let (_, out) = h.build(&a, &["position", "exit", "--position", &p0, "--side", "a", "--cancel", "--ticket", &t1, "--script", &place]);
    assert!(out.contains("live on this position") && out.contains("== position exit --cancel"), "{out}");
    // --cancel of the folder: the live ticket and a dead one of the side's key (another position's ticket, its position
    // not in the folder).
    let (d, _) = h.build(&a, &["position", "exit", "--position", &ps[1], "--side", "a", "--stop", "9.6", "--daa", "31000", "--anchor", &lib.anchors[9], "--registry", &lib.registry, "--script", &place]);
    into(&dir, &h.obj(&d, "offered-side", 31_010), 31_010);
    let (_, out) = h.build(&a, &["position", "exit", "--position", &p0, "--side", "a", "--cancel", "--dir", &dir, "--script", &place]);
    assert!(out.contains("live on this position") && out.contains("dead: of no position of the folder"), "{out}");
    // A fee above what a late execution costs a stranger ((4 - 0.1) / 4 = 0.975 KAS: the bond of 20 KAS margins at 1,000
    // basis points) is refused; a stop at the close band too.
    let err = h.refused(&a, &["position", "exit", "--position", &ps[1], "--side", "a", "--stop", "9.6", "--fee", "1", "--daa", "31000", "--anchor", &lib.anchors[9], "--registry", &lib.registry, "--script", &place]);
    assert!(err.contains("above what a late execution costs a stranger") && err.contains("0.975"), "{err}");
    let err = h.refused(&a, &["position", "exit", "--position", &ps[1], "--side", "a", "--stop", "8.25", "--daa", "31000", "--anchor", &lib.anchors[9], "--registry", &lib.registry, "--script", &place]);
    assert!(err.contains("within two grid moves") && err.contains("close band"), "{err}");
    // B short: a stop is the high level, a take-profit the low; "close by anyone" from the next grid time.
    let (d, out) = h.build(&b, &["position", "exit", "--position", &ps[1], "--side", "b", "--stop", "10.4", "--take", "9", "--anyone", "--daa", "31050", "--anchor", &lib.anchors[10], "--registry", &lib.registry, "--script", &place]);
    assert!(out.contains("STOP (the high level) at 10.4 KAS") && out.contains("CLOSE BY ANYONE from DAA 31100"), "{out}");
    let n = note_of(&h.obj(&d, "offered-side", 31_060));
    assert_eq!((n.side, n.lo, n.hi, n.after), (2, 900_000_000, 1_040_000_000, 31_100));
    // 249: the side behind's ticket binds its reserve.
    let (pos, _) = facing(&mut h, &lib, &market, &b, &a, &funder, "300");
    let (d, _) = h.build(&b, &["position", "exit", "--position", &pos, "--side", "b", "--stop", "10.4", "--daa", "31000", "--anchor", &lib.anchors[11], "--registry", &lib.registry, "--script", &place]);
    let n = note_of(&h.obj(&d, "offered-side", 31_010));
    let Some(BilateralObj::Either(kpf_protocol::either::EitherObj::Position(e))) = Some(obj_of(&pos)) else { panic!() };
    assert_eq!(n.hu, exit::hu_249(&e, 2).unwrap());
    assert_eq!((n.lo, n.hi), (0, 1_040_000_000));
}

/// `--ask-counterparty`: a close by both partly signed by the user, the counterparty signing last (`key sign`, run here
/// to the engine); a rebuild's carrier spends the previous partial's coin, to the user's own key, and the new one is
/// funded by the coin the previous carrier wrote (review IR12-7; docs/DESIGN-EXIT-ONE.md, "As built, the exit's
/// leftovers"). On 249, where no reserve owes a gain.
#[test]
fn a_close_by_both_asked_of_the_counterparty_and_rebuilt() {
    let mut h = H::new("exit-ask");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let ps = two_183(&mut h, &lib, &market, &a, &b, &funder);
    let dir = h.p("ask");
    std::fs::create_dir_all(&dir).unwrap();
    let (out_dir, out) = h.build_in(&a, &["position", "exit", "--position", &ps[0], "--side", "a", "--ask-counterparty", "--price", "10.2", "--dir", &dir, "--script", &s(&h, "KpfBiCloseBoth")]);
    assert!(out.contains("partly signed") && out.contains("OPEN UNTIL") && out.contains("0.051 KAS more (5 basis points"), "{out}");
    let first = std::fs::read_dir(&out_dir).unwrap().map(|e| e.unwrap().path()).find(|p| p.file_name().unwrap().to_string_lossy().starts_with("exit-ask-")).expect("the partial").display().to_string();
    let v1 = read(&first);
    assert_eq!(v1["format"], "kpf-two-partial/1");
    // (The counterparty signs last: the whole transaction runs in the engine.)
    let cosigned = h.ok(&["key", "sign", "--tx", &first, "--lib", &lib.genesis, "--key", &b, "--price", "1", "--inputs-unchecked", "--out-dir", &h.p("signed")]);
    assert!(cosigned.contains("not submitted"), "{cosigned}");
    // A rebuild: the previous partial's coin is spent first, and what that pays funds the new partial.
    let (out_dir, out) = h.build_in(&a, &["position", "exit", "--position", &ps[0], "--side", "a", "--ask-counterparty", "--price", "10.1", "--dir", &dir, "--script", &s(&h, "KpfBiCloseBoth")]);
    assert!(out.contains("the previous partial") && out.contains("== position exit --ask-counterparty: the previous partial's coin spent"), "{out}");
    let pay = out.lines().skip_while(|l| !l.contains("the previous partial's coin spent")).nth(1).and_then(|l| l.strip_prefix("txid ")).and_then(|l| l.split_whitespace().next()).expect("the payment's txid").to_string();
    let second = std::fs::read_dir(&out_dir).unwrap().map(|e| e.unwrap().path()).find(|p| p.file_name().unwrap().to_string_lossy().starts_with("exit-ask-")).expect("the partial").display().to_string();
    let v2 = read(&second);
    // (Since the exit's leftovers the payment is the carrier, which brings the new partial on chain in its payload: no
    // transaction carries a partial that spends its own output, so the new partial is funded by the coin the previous
    // carrier wrote, and this payment's coin funds the next.)
    assert_eq!(v2["coin"], v1["next"], "the new partial is funded by the coin the previous carrier wrote");
    assert_eq!(v2["next"]["txid"].as_str(), Some(pay.as_str()), "the payment that spends the previous partial's coin writes the next one's");
    assert_ne!(v2["coin"]["txid"], v1["coin"]["txid"]);
    let cosigned = h.ok(&["key", "sign", "--tx", &second, "--lib", &lib.genesis, "--key", &b, "--price", "1", "--inputs-unchecked", "--out-dir", &h.p("signed2")]);
    assert!(cosigned.contains("not submitted"), "{cosigned}");
    // 249: A in the position at 10, nothing owed by B's reserve.
    let (pos, _) = facing(&mut h, &lib, &market, &b, &a, &funder, "300");
    let (out_dir, out) = h.build_in(&a, &["position", "exit", "--position", &pos, "--side", "a", "--ask-counterparty", "--price", "10", "--script", &s(&h, "KpfBiCloseBothBehind")]);
    assert!(out.contains("partly signed") && out.contains("to the counterparty's key"), "{out}");
    let f = std::fs::read_dir(&out_dir).unwrap().map(|e| e.unwrap().path()).find(|p| p.file_name().unwrap().to_string_lossy().starts_with("exit-ask-")).expect("the partial").display().to_string();
    let cosigned = h.ok(&["key", "sign", "--tx", &f, "--lib", &lib.genesis, "--key", &b, "--price", "1", "--inputs-unchecked", "--out-dir", &h.p("signed3")]);
    assert!(cosigned.contains("not submitted"), "{cosigned}");
    // At 12 B's reserve would owe A a gain: a close by both asks a reserve nothing.
    let err = h.refused(&a, &["position", "exit", "--position", &pos, "--side", "a", "--ask-counterparty", "--price", "12", "--script", &s(&h, "KpfBiCloseBothBehind")]);
    assert!(err.contains("a close by both asks a reserve nothing"), "{err}");
}

/// The loop's job exits (on by default where the loop holds the keys): A's live ticket whose stop the feed crosses past
/// its line is executed at once through the ticket (the funder stating it, one transaction); a dead ticket of A's (of no
/// position of the folder) is spent at once (IR12-9) by one replace; a position of A's with no ticket gets one at the
/// levels the folder keeps for its market, a dead ticket's coins moved into it in the same transaction.
#[test]
fn the_loop_executes_its_own_ticket_and_spends_dead_ones() {
    let mut h = H::new("exit-loop");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let ps = two_183(&mut h, &lib, &market, &a, &b, &funder);
    let place = s(&h, "KpfOfferPlaceBilateral");
    let w = h.p("loop-a");
    std::fs::create_dir_all(&w).unwrap();
    let p0 = into(&w, &ps[0], 30_600);
    let (d, _) = h.build(&a, &["position", "exit", "--position", &p0, "--side", "a", "--stop", "9.6", "--daa", "31000", "--anchor", &lib.anchors[7], "--registry", &lib.registry, "--script", &place]);
    let live = into(&w, &h.obj(&d, "offered-side", 31_010), 31_010);
    let (d, _) = h.build(&a, &["position", "exit", "--position", &ps[1], "--side", "a", "--stop", "9.6", "--daa", "31000", "--anchor", &lib.anchors[8], "--registry", &lib.registry, "--script", &place]);
    let dead = into(&w, &h.obj(&d, "offered-side", 31_010), 31_010);
    let feed = h.p("feed.log");
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
    std::fs::write(&feed, format!("{}\n", json!({"tick": 31_100, "t": ms - 1_000, "p": 9.5}))).unwrap();
    let feed_arg = format!("{market}={feed}");
    let coins = h.funding_at(1_000, 30_000);
    let round = |h: &H, w: &str, daa: &str, jobs: &str| -> String {
        h.ok(&["executor", "run", "--dir", w, "--keys", &a, "--key", &a, "--bond-max", "100", "--scripts", &lib.dir, "--daa", daa, "--rounds", "1", "--funder", &funder, "--funding", &coins, "--out-dir", w, "--feed-log", &feed_arg, "--anchor", &lib.anchors[11], "--registry", &lib.registry, "--jobs", jobs])
    };
    let out = round(&h, &w, "31120", "keep,watch,exits");
    let (live, dead, p0) = (name_of(&live), name_of(&dead), name_of(&p0));
    assert!(out.lines().any(|l| l.starts_with("exits: your ticket ") && l.contains(&format!("{live} of side A of ")) && l.contains(&format!("{p0} is crossed at 9.5 KAS (grid time 31100): closed through it at 9.5 KAS, one transaction"))), "{out}");
    assert!(out.contains("== position exit --execute (a ticket executed)") && !out.contains("== position close"), "{out}");
    assert!(out.lines().any(|l| l.starts_with("exits: the ticket ") && l.contains(&format!("{dead} is dead"))), "{out}");
    assert!(out.matches("== position exit: tickets replaced in one transaction").count() == 1 && !out.contains("== offer cancel"), "the dead ticket spent by one replace, the executed one by its execution: {out}");
    // A position of A's with no ticket, the folder's levels for its market, and a dead ticket of A's: one replace, the
    // dead one in and the new one out, its coins moved.
    let w2 = h.p("loop-b");
    std::fs::create_dir_all(&w2).unwrap();
    let p1 = into(&w2, &ps[1], 30_600);
    h.build(&a, &["position", "exit", "--position", &p1, "--side", "a", "--stop", "9.4", "--take", "11", "--dir", &w2, "--daa", "31000", "--anchor", &lib.anchors[9], "--registry", &lib.registry, "--script", &place]);
    let (d, _) = h.build(&a, &["position", "exit", "--position", &ps[0], "--side", "a", "--stop", "9.6", "--daa", "31000", "--anchor", &lib.anchors[10], "--registry", &lib.registry, "--script", &place]);
    into(&w2, &h.obj(&d, "offered-side", 31_010), 31_010);
    for f in std::fs::read_dir(&w2).unwrap().map(|e| e.unwrap().path()) {
        if f.to_string_lossy().ends_with("-offered-side.json") && note_of(&f.display().to_string()).lo == 940_000_000 {
            std::fs::remove_file(f).unwrap();
        }
    }
    let out = round(&h, &w2, "31120", "keep,watch,exits");
    assert!(out.contains("has no live ticket: one at the market's long levels kept in exits.json") && out.contains("is dead") && out.matches("== position exit: tickets replaced in one transaction").count() == 1, "{out}");
    let BilateralObj::Position(x1) = obj_of(&p1) else { panic!() };
    let made: Vec<ExitNote> = std::fs::read_dir(format!("{w2}/dry-run")).unwrap().map(|e| e.unwrap().path().display().to_string()).filter(|p| p.ends_with("-offered-side.json")).map(|p| note_of(&p)).collect();
    assert!(made.iter().any(|n| n.hu == exit::hu_183(&x1, 1).unwrap() && n.lo == 940_000_000 && n.hi == 1_100_000_000), "the new ticket at the folder's levels: {made:?}");
    // (The default jobs of the participant's own loop include exits.)
    let out = h.ok(&["executor", "run", "--dir", &w2, "--keys", &a, "--key", &a, "--bond-max", "100", "--scripts", &lib.dir, "--daa", "30700", "--rounds", "1", "--funder", &funder, "--funding", &coins, "--out-dir", &w2, "--feed-log", &feed_arg]);
    assert!(out.contains("jobs keep,watch,take,exits"), "{out}");
}

/// The loop's job exits never closes the whole for a level that keeps units (docs/DESIGN-LAYOUT-W3.md, 4; the merge of
/// BIRTH and L): A's own ticket takes at 10.5 keeping 5 of its 10 units. The feed's reading of 10.5 crosses the level
/// but not its line (10.52625), where a level that keeps nothing is A's own close at once: nothing is stated, and the
/// loop says why.
#[test]
fn the_loop_never_closes_the_whole_for_a_level_that_keeps_units() {
    let mut h = H::new("exit-loop-keep");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let ps = two_183(&mut h, &lib, &market, &a, &b, &funder);
    let place = s(&h, "KpfOfferPlaceBilateral");
    let w = h.p("loop-a");
    std::fs::create_dir_all(&w).unwrap();
    let p0 = into(&w, &ps[0], 30_600);
    let (d, _) = h.build(&a, &["position", "exit", "--position", &p0, "--side", "a", "--take", "10.5", "--take-keep", "5", "--daa", "31000", "--anchor", &lib.anchors[7], "--registry", &lib.registry, "--script", &place]);
    let live = into(&w, &h.obj(&d, "offered-side", 31_010), 31_010);
    let feed = h.p("feed.log");
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
    std::fs::write(&feed, format!("{}\n", json!({"tick": 31_100, "t": ms - 1_000, "p": 10.5}))).unwrap();
    let feed_arg = format!("{market}={feed}");
    let coins = h.funding_at(1_000, 30_000);
    let out = h.ok(&["executor", "run", "--dir", &w, "--keys", &a, "--key", &a, "--bond-max", "100", "--scripts", &lib.dir, "--daa", "31120", "--rounds", "1", "--funder", &funder, "--funding", &coins, "--out-dir", &w, "--feed-log", &feed_arg, "--anchor", &lib.anchors[11], "--registry", &lib.registry, "--jobs", "keep,watch,exits"]);
    let (live, p0) = (name_of(&live), name_of(&p0));
    assert!(out.lines().any(|l| l.starts_with("exits: your ticket ") && l.contains(&format!("{live} of side A of ")) && l.contains(&format!("{p0} is crossed at 10.5 KAS (grid time 31100): the level crossed keeps units"))), "{out}");
    assert!(!out.contains("your own close, at once") && !out.contains("== position close") && !out.contains("== position exit --execute"), "{out}");
}

/// Another key's ticket executed by an Executor's loop (a stranger's: C's, holding no side of the position): A's stop
/// crossed past its line is stated by C through the ticket, writing no time; applied after its dispute period, the
/// close pays its last entry, the ticket's 0.2 KAS, to C. By hand, `position exit --execute` of a price short of the
/// line is refused; the counterparty's execution writes its own time.
#[test]
fn another_keys_ticket_is_executed_by_an_executors_loop_and_paid_at_the_apply() {
    let mut h = H::new("exit-other");
    let (funder, a, b, c) = (h.key("funder"), h.key("a"), h.key("b"), h.key("c"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let ps = two_183(&mut h, &lib, &market, &a, &b, &funder);
    let place = s(&h, "KpfOfferPlaceBilateral");
    let w = h.p("loop-c");
    std::fs::create_dir_all(&w).unwrap();
    let p0 = into(&w, &ps[0], 30_600);
    let (d, _) = h.build(&a, &["position", "exit", "--position", &p0, "--side", "a", "--stop", "9.6", "--daa", "31000", "--anchor", &lib.anchors[7], "--registry", &lib.registry, "--script", &place]);
    let t = into(&w, &h.obj(&d, "offered-side", 31_010), 31_010);
    // By hand: a price short of the line (9.58 above 9.576) refused; at the line taken, by B, writing B's own time.
    let err = h.refused(&c, &["position", "exit", "--execute", "--lib-unchecked", "--registry-unchecked", "--ticket", &t, "--position", &p0, "--price", "9.58", "--t0", "31100", "--script", &s(&h, "KpfBiState")]);
    assert!(err.contains("the ticket's trigger does not hold") && err.contains("9.576"), "{err}");
    let (d, out) = h.build(&b, &["position", "exit", "--execute", "--lib-unchecked", "--registry-unchecked", "--ticket", &t, "--position", &p0, "--price", "9.576", "--t0", "31100", "--script", &s(&h, "KpfBiState")]);
    assert!(out.contains("the counterparty's key: it writes its own time") && out.contains("== position exit --execute"), "{out}");
    let BilateralObj::Statement { on, st, .. } = obj_of(&h.obj(&d, "bilateral-statement", 31_110)) else { panic!() };
    let BilateralObj::Position(x) = obj_of(&p0) else { panic!() };
    assert_eq!((on.a_cooldown, on.b_cooldown), (x.a_cooldown, x.next_time(31_100).unwrap()), "B writes its own time, not A's");
    assert_eq!(st.outs.list().last().map(|o| (o.to, o.value)), Some((x.b_key, 20_000_000)), "the ticket's coins, the last entry, to B");
    // C's loop: an Executor's, of no side of the position.
    let feed = h.p("feed.log");
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
    std::fs::write(&feed, format!("{}\n", json!({"tick": 31_100, "t": ms - 1_000, "p": 9.5}))).unwrap();
    let feed_arg = format!("{market}={feed}");
    let coins = h.funding_at(1_000, 30_000);
    let out = h.ok(&["executor", "run", "--registry", &lib.registry, "--dir", &w, "--keys", &c, "--key", &c, "--bond-max", "100", "--scripts", &lib.dir, "--daa", "31120", "--rounds", "1", "--funder", &c, "--funding", &coins, "--out-dir", &w, "--feed-log", &feed_arg, "--jobs", "exits"]);
    assert!(out.contains("exits: another key's ticket") && out.contains("executed at 9.5 KAS") && out.contains("a key of neither side: it writes no time") && out.contains("== position exit --execute"), "{out}");
    let stf = h.obj(&format!("{w}/dry-run"), "bilateral-statement", 31_110);
    let BilateralObj::Statement { on, st, .. } = obj_of(&stf) else { panic!() };
    assert_eq!(on.hash(), x.hash(), "a stranger binds the position as it was");
    assert!(st.stater_key != x.a_key && st.stater_key != x.b_key, "C is neither side's key");
    assert_eq!(st.outs.list().last().map(|o| (o.to, o.value)), Some((st.stater_key, 20_000_000)), "the fee's entry to C");
    // Applied after its dispute period: KpfStmtApply pays every entry, the fee to C with its bond.
    let (_, out) = h.build(&funder, &["statement", "apply", "--statement", &stf, "--script", &s(&h, "KpfStmtApply"), "--daa", "31800"]);
    assert!(out.contains("== statement apply"), "{out}");
    // On 249 (A in the position against B behind its reserve): C executes A's stop through the ticket (KpfBiStateBehind).
    let (pos, _) = facing(&mut h, &lib, &market, &b, &a, &funder, "300");
    let (d, _) = h.build(&a, &["position", "exit", "--position", &pos, "--side", "a", "--stop", "9.6", "--daa", "31000", "--anchor", &lib.anchors[8], "--registry", &lib.registry, "--script", &place]);
    let t2 = h.obj(&d, "offered-side", 31_010);
    let (d, out) = h.build(&c, &["position", "exit", "--execute", "--lib-unchecked", "--registry-unchecked", "--ticket", &t2, "--position", &pos, "--price", "9.576", "--t0", "31100", "--script", &s(&h, "KpfBiStateBehind")]);
    assert!(out.contains("a key of neither side: it writes no time") && out.contains("== position exit --execute"), "{out}");
    let BilateralObj::Either(kpf_protocol::either::EitherObj::Statement { st, .. }) = obj_of(&h.obj(&d, "either-statement", 31_110)) else { panic!() };
    assert_eq!(st.outs.list().last().map(|o| (o.to, o.value)), Some((st.stater_key, 20_000_000)), "the fee's entry to C on 249");
}

/// The 183 watch judges a price by the stater's key (docs/DESIGN-EXIT-ONE.md 2.5): B, the counterparty, executes A's stop
/// at 40 basis points below A's loop's reading, in B's own favour (B is short). Judged by the side said (A's) it stood
/// within the tolerance and the margin (66 basis points); judged for B, beyond the most spread and the margin (28), A's
/// loop disputes its price.
#[test]
fn the_183_watch_disputes_the_counterpartys_shade() {
    let mut h = H::new("exit-shade");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let ps = two_183(&mut h, &lib, &market, &a, &b, &funder);
    let w = h.p("loop-a");
    std::fs::create_dir_all(&w).unwrap();
    let p0 = into(&w, &ps[0], 30_600);
    let (d, _) = h.build(&a, &["position", "exit", "--position", &p0, "--side", "a", "--stop", "9.6", "--daa", "31000", "--anchor", &lib.anchors[7], "--registry", &lib.registry, "--script", &s(&h, "KpfOfferPlaceBilateral")]);
    let t = h.obj(&d, "offered-side", 31_010);
    let (d, _) = h.build(&b, &["position", "exit", "--execute", "--lib-unchecked", "--registry-unchecked", "--ticket", &t, "--position", &p0, "--price", "9.5616", "--t0", "31100", "--script", &s(&h, "KpfBiState")]);
    into(&w, &h.obj(&d, "bilateral-statement", 31_110), 31_110);
    let feed = h.p("feed.log");
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
    std::fs::write(&feed, format!("{}\n", json!({"tick": 31_100, "t": ms - 1_000, "p": 9.6}))).unwrap();
    let feed_arg = format!("{market}={feed}");
    let coins = h.funding_at(1_000, 30_000);
    let out = h.ok(&["executor", "run", "--dir", &w, "--keys", &a, "--key", &a, "--bond-max", "100", "--scripts", &lib.dir, "--daa", "31120", "--rounds", "1", "--funder", &funder, "--funding", &coins, "--out-dir", &w, "--feed-log", &feed_arg, "--jobs", "watch"]);
    assert!(out.contains("== statement dispute") && out.contains("in its stater's favour"), "the counterparty's shade disputed: {out}");
}

/// A match stamps both side times with the later landing of its two orders, made even (docs/DESIGN-EXIT-ONE.md 2.2 (E)):
/// the positions `order match` writes, read back, and the registry's reading of them.
#[test]
fn a_match_stamps_its_sides_times() {
    let mut h = H::new("exit-stamp");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12);
    let ps = two_183(&mut h, &lib, &market, &a, &b, &funder);
    let BilateralObj::Position(x0) = obj_of(&ps[0]) else { panic!() };
    let BilateralObj::Position(x1) = obj_of(&ps[1]) else { panic!() };
    assert_eq!((x0.a_cooldown, x0.b_cooldown), (30_200, 30_200), "the orders landed at 30,100 and 30,200");
    assert_eq!((x1.a_cooldown, x1.b_cooldown), (30_400, 30_400), "the orders landed at 30,300 and 30,400");
    assert_ne!(exit::hu_183(&x0, 1).unwrap(), exit::hu_183(&x1, 1).unwrap());
}

/// The ticket of a ticket's file, with the leg and the keeps the file keeps beside its note (docs/DESIGN-LAYOUT-W3.md,
/// 4.2).
fn ticket_of(f: &str) -> ExitNote {
    let t = &read(f)["ticket"];
    ExitNote { k: t["k"].as_i64().unwrap(), keep_lo: t["keep_lo"].as_i64().unwrap(), keep_hi: t["keep_hi"].as_i64().unwrap(), ..note_of(f) }
}

/// Build L (docs/DESIGN-LAYOUT-W3.md, 4.1): a ticket whose levels say what stays. On 183, A long 10: "stop all at 9.6,
/// keep 5 at 10.5". C, a stranger, executes the high level at 10.53: a part that cuts the leg to 5, its amount the fee,
/// writing no time, the ticket written again; applied, the ticket stands on the position after it; the level that
/// fired cuts nothing again, the stop still closes. `--leg` past the legs and a keep of the whole are refused. On 249,
/// A in the position (cell b's other way round) and B behind its reserve: each side's ticket is executed in part by C.
#[test]
fn a_ticket_keeps_units_and_its_part_is_executed() {
    let mut h = H::new("exit-keep");
    let (funder, a, b, c) = (h.key("funder"), h.key("a"), h.key("b"), h.key("c"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let ps = two_183(&mut h, &lib, &market, &a, &b, &funder);
    let place = s(&h, "KpfOfferPlaceBilateral");
    let err = h.refused(&a, &["position", "exit", "--position", &ps[0], "--side", "a", "--stop", "9.6", "--leg", "2", "--daa", "31000", "--anchor", &lib.anchors[7], "--registry", &lib.registry, "--script", &place]);
    assert!(err.contains("--leg 2: the position has 1 leg(s)"), "{err}");
    let err = h.refused(&a, &["position", "exit", "--position", &ps[0], "--side", "a", "--take", "10.5", "--take-keep", "10", "--daa", "31000", "--anchor", &lib.anchors[7], "--registry", &lib.registry, "--script", &place]);
    assert!(err.contains("a level keeps fewer than the leg has"), "{err}");
    let (d, out) = h.build(&a, &["position", "exit", "--position", &ps[0], "--side", "a", "--stop", "9.6", "--take", "10.5", "--take-keep", "5", "--daa", "31000", "--anchor", &lib.anchors[7], "--registry", &lib.registry, "--script", &place]);
    assert!(out.contains("THE LEG: 1") && out.contains("the low level closes the whole") && out.contains("the high level keeps 5 of leg 1's 10 units"), "{out}");
    let t = h.obj(&d, "offered-side", 31_010);
    let BilateralObj::Position(x) = obj_of(&ps[0]) else { panic!() };
    let half = x.legs[0].size / 2;
    let n = ticket_of(&t);
    assert_eq!((n.k, n.keep_lo, n.keep_hi), (1, 0, half), "the file keeps the leg and the keeps");
    assert_eq!(n.hu, exit::ticket_h_183(&x, 1, 1, 0, half).unwrap(), "the ticket's h binds them");
    assert!(n.of_183(&x));
    // C executes the high level at 10.53 (its line 10.52625): a part of leg 1 to 5 units.
    let (d, out) = h.build(&c, &["position", "exit", "--execute", "--lib-unchecked", "--registry-unchecked", "--ticket", &t, "--position", &ps[0], "--price", "10.53", "--t0", "31100", "--script", &s(&h, "KpfBiState")]);
    assert!(out.contains("a part of side A through its ticket") && out.contains("a key of neither side: it writes no time; the ticket stands") && out.contains("== position exit --execute (a ticket's part)"), "{out}");
    let stf = h.obj(&d, "bilateral-statement", 31_110);
    let BilateralObj::Statement { on, st, said } = obj_of(&stf) else { panic!() };
    let tk = kpf_protocol::thin::PosWithdraw::read(&said).unwrap();
    assert_eq!((tk.side, tk.amount, tk.cut()), (1, 20_000_000, half), "the fee the amount, the leg cut to the keep");
    assert_eq!(on.hash(), x.hash(), "a stranger binds the position as it was: no time written");
    assert_eq!(st.outs.list().get(1).map(|o| (o.to, o.value)), Some((st.stater_key, 20_000_000)), "the fee to C, at the apply");
    let t2 = h.obj(&d, "offered-side", 31_110);
    assert_eq!(ticket_of(&t2), n, "the ticket written again as it was");
    // Applied after its dispute period: the leg goes on with 5 units, the ticket standing on it.
    let (d, out) = h.build(&funder, &["statement", "apply", "--statement", &stf, "--script", &s(&h, "KpfStmtApply"), "--daa", "31800"]);
    assert!(out.contains("applied as stated"), "{out}");
    let p1 = h.obj(&d, "bilateral-position", 31_810);
    let BilateralObj::Position(after) = obj_of(&p1) else { panic!() };
    assert_eq!(after.legs[0].size, half);
    assert!(n.of_183(&after), "the ticket stands after another key's part");
    // The high level fired: it cuts nothing again (the least refuses a keep at the leg's units); the stop still closes.
    let err = h.refused(&c, &["position", "exit", "--execute", "--lib-unchecked", "--registry-unchecked", "--ticket", &t2, "--position", &p1, "--price", "10.6", "--t0", "31900", "--script", &s(&h, "KpfBiState")]);
    assert!(err.contains("REFUSED"), "{err}");
    let (_, out) = h.build(&c, &["position", "exit", "--execute", "--lib-unchecked", "--registry-unchecked", "--ticket", &t2, "--position", &p1, "--price", "9.5", "--t0", "31900", "--script", &s(&h, "KpfBiState")]);
    assert!(out.contains("an exit of side A at 9.5 KAS (leg 1) through its ticket"), "{out}");
    // 249: A in the position, B behind its reserve R. A's ticket keeps 5 at 10.5, B's (short: its take the low level)
    // keeps 5 at 9.5; C executes each in part, the fee the amount, out of the ticket's own coins where B is behind (review A24C-4).
    let (pos, r) = facing(&mut h, &lib, &market, &b, &a, &funder, "300");
    let BilateralObj::Either(kpf_protocol::either::EitherObj::Position(e)) = obj_of(&pos) else { panic!() };
    let half = e.x.legs[0].size / 2;
    for (who, side, args, at, anc) in [(&a, "a", ["--take", "10.5", "--take-keep", "5"], "10.53", 8), (&b, "b", ["--take", "9.5", "--take-keep", "5"], "9.47", 9)] {
        let mut place_args = vec!["position", "exit", "--position", &pos, "--side", side, "--daa", "31000", "--anchor", &lib.anchors[anc], "--registry", &lib.registry, "--script", &place];
        place_args.extend(args);
        let (d, _) = h.build(who, &place_args);
        let tt = h.obj(&d, "offered-side", 31_010);
        assert_eq!(ticket_of(&tt).keep_lo + ticket_of(&tt).keep_hi, half, "{side}: 5 units kept");
        let (d, out) = h.build(&c, &["position", "exit", "--execute", "--lib-unchecked", "--registry-unchecked", "--ticket", &tt, "--position", &pos, "--price", at, "--t0", "31100", "--reserve", &r, "--script", &s(&h, "KpfBiStateBehind")]);
        assert!(out.contains(&format!("a part of side {} through its ticket", side.to_uppercase())) && out.contains("a key of neither side: it writes no time; the ticket stands") && out.contains(if side == "b" { "out of side B's ticket's own coins" } else { "out of side A's margin" }), "{out}");
        let BilateralObj::Either(kpf_protocol::either::EitherObj::Statement { said, .. }) = obj_of(&h.obj(&d, "either-statement", 31_110)) else { panic!() };
        let tk = kpf_protocol::thin::PosWithdraw::read(&said).unwrap();
        assert_eq!((tk.amount, tk.cut()), (20_000_000, half), "{side}: the fee the amount, the leg cut to the keep");
        let again = h.obj(&d, "offered-side", 31_110);
        assert_eq!(ticket_of(&again), ticket_of(&tt), "{side}: the ticket written again");
        let coins = |f: &str| read(f)["amount"].as_u64().unwrap();
        assert_eq!(coins(&tt) - coins(&again), if side == "b" { 20_000_000 } else { 0 }, "{side}: what the ticket's coins paid");
    }
}

/// The name of a file, without its folder.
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
        assert!(!ok, "kpf {a:?} should have failed:\n{out}");
        err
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
        let n = anchors.to_string();
        let (dir, out) = self.build(funder, &["library", "create", "--form", "bilateral", "--anchors", &n]);
        let txs: Vec<String> = out.lines().filter_map(|l| l.strip_prefix("written: ")).filter(|f| f.ends_with("-tx.json")).map(String::from).collect();
        let anchors_files = self.objs(&dir, "bilateral-anchor", 30_050);
        Lib { dir, genesis: txs[0].clone(), registry: txs[1].clone(), anchors: anchors_files }
    }
    fn funding_at(&mut self, kas: u64, daa: u64) -> String {
        self.n += 1;
        let txid = format!("{:064x}", 0xe1d_0000u64 + self.n as u64);
        let path = self.p(&format!("funding-{}.json", self.n));
        std::fs::write(&path, serde_json::to_string(&json!([{ "txid": txid, "index": 0, "amount": kas * KAS, "daa": daa }])).unwrap()).unwrap();
        path
    }
    fn build(&mut self, funder: &str, args: &[&str]) -> (String, String) {
        let (out, stdout) = self.build_in(funder, args);
        assert!(stdout.contains("not submitted"), "{stdout}");
        (format!("{out}/dry-run"), stdout)
    }
    /// The command run with a fresh coin of the funder and an out-dir of its own: that out-dir and what it said.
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
