//! Step 3, part B, at the command line (docs/DESIGN-STEP3-OFFERED.md, "As built, part B"), offline
//! on files as `bilateral4_cli.rs` runs it (its harness, copied): no node, so the fee of a transaction bound to a time
//! is as before (its picking is `fees.rs`'s unit tests), and the loop reads the folder alone.
//!
//! The corrections of review T34 that are the tool's: (T34-2) `offer place --dir` cancels a note of the same side that
//! stands before it places another. The small things of live run 35: (5) `leg net --feed-log` with an old reading
//! nets, and withdraws no surplus; (6) the line of a position of two markets says each leg's market; (7) `market check`
//! speaks the glossary's words. The watch's loop (section 3; section 7's tests f to m): (f) a delegate (`--watch-for`)
//! disputes a false close at its market's line of the statement's time where the last line would not, disputes a
//! statement whose end is not the rule's and answers its own dispute chained on it, and is refused `liquidate`;
//! (g) a shield answered right and the lie it shields disputed, chained; (h) a measured latency past
//! the shortest period alarms, and the loop goes on; (i) two statements
//! of one process, each of its own grid time (Q2); (j) a dispute answered right alarms and stops nothing (decision 246
//! of docs/DESIGN-STAKE-CAP.md), and a bond above `--bond-max` alarms; (k) the counterparty's withdrawal that stood applied; (l) a file not read alarms;
//! (m) its own note cancelled at its expiry.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use kpf_protocol::bilateral::{BilateralObj, Out, Outs};
use kpf_protocol::error::{from_hex, to_hex};
use serde_json::{json, Value};

const KAS: u64 = 100_000_000;

#[test]
fn part_b_at_the_command_line() {
    let mut h = H::new("partb");
    let (funder, a, b, c) = (h.key("funder"), h.key("a"), h.key("b"), h.key("c"));
    let genesis = h.p("committee.json");
    h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &genesis]);
    let m1 = h.market("1", FEED, &genesis, &[]);
    let m2 = h.market("2", FEED2, &genesis, &[]);
    let lib = h.lib(&funder, 4);
    let script = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (place, mat, merge, net, state, offer_place) = (script(&h, "KpfOrderPlace"), script(&h, "KpfOrderMatch"), script(&h, "KpfBiMerge"), script(&h, "KpfBiNet"), script(&h, "KpfBiState"), script(&h, "KpfOfferPlaceBilateral"));
    for name in ["KpfStmtDisputePoint", "KpfBiAnswerClose", "KpfBiAnswerWithdraw", "KpfStmtAnswerRow", "KpfStmtApply", "KpfStmtVoid"] {
        script(&h, name);
    }
    let mut anchor = 0usize;
    // `long` long `units` at `price` against `short`, 20 KAS a side, in `market`: the position's file.
    let mut position = |h: &mut H, market: &str, long: &str, short: &str, units: &str, price: &str| -> String {
        let mut order = |h: &mut H, who: &str, way: &str| -> String {
            let (dd, _) = h.build(who, &["order", "place", "--lib-unchecked", "--direction", way, "--market", market, "--units", units, "--price", price, "--margin", "20", "--anchor", &lib.anchors[anchor % 4], "--registry", &lib.registry, "--script", &place]);
            anchor += 1;
            h.obj(&dd, "bilateral-order", 30_100 + 10 * anchor as u64)
        };
        let lo = order(h, long, "long");
        let so = order(h, short, "short");
        let (dd, _) = h.build(&funder, &["order", "match", "--long", &lo, "--short", &so, "--script", &mat, "--daa", "30500"]);
        h.obj(&dd, "bilateral-position", 30_600)
    };
    let x = position(&mut h, &m1, &a, &b, "10", "10");

    // (7) `market check` in the glossary's words.
    let out = h.ok(&["market", "check", "--market", &m1]);
    assert!(out.contains("A statement lands within the max delay") && out.contains("the liquidation fee") && !out.contains("claim") && !out.contains(" pair"), "{out}");

    // (T34-2) A note placed, then another of the same side with --dir: the first cancelled before the second is placed.
    let (dd, out) = h.build(&a, &["offer", "place", "--position", &x, "--price", "3", "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &offer_place, "--daa", "30700"]);
    assert!(out.contains("NOTE: no --dir") && out.contains("SETS IT ASIDE"), "{out}");
    let note = h.obj(&dd, "offered-side", 30_710);
    let od = h.p("offers");
    std::fs::create_dir_all(&od).unwrap();
    std::fs::copy(&x, format!("{od}/position.json")).unwrap();
    std::fs::copy(&note, format!("{od}/note.json")).unwrap();
    let (_, out) = h.build(&a, &["offer", "place", "--position", &x, "--price", "4", "--dir", &od, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &offer_place, "--daa", "30720"]);
    assert!(out.contains("a note of this side stands") && out.contains("it is cancelled before another is placed (review T34-2)") && out.contains("== offer cancel") && out.contains("== offer place"), "{out}");
    assert_eq!(out.matches("not submitted").count(), 2, "the cancel, then the placement chained on it: {out}");

    // (6) Two fresh positions of two markets merged at once (T34-5), the line saying each leg's market.
    let y1 = position(&mut h, &m1, &a, &b, "2", "10");
    let y2 = position(&mut h, &m2, &a, &b, "3", "10");
    let (_, out) = h.build_at(&funder, 30_601, &["position", "merge", "--position", &y1, "--with", &y2, "--script", &merge]);
    assert!(out.contains("one bilateral position of 2 legs (marked: of any markets)") && out.matches("(market ").count() >= 2, "each leg's market: {out}");

    // (5) A netting with the feed's last reading old: the netting is built, and no surplus withdrawn.
    let z1 = position(&mut h, &m1, &a, &b, "10", "10");
    let z2 = position(&mut h, &m1, &b, &a, "4", "11");
    let (dd, _) = h.build_at(&funder, 30_601, &["position", "merge", "--position", &z1, "--with", &z2, "--script", &merge]);
    let one = h.obj(&dd, "bilateral-position", 30_700);
    let old = h.p("old-feed.log");
    std::fs::write(&old, format!("{}\n", json!({"tick": 30900, "t": 1000, "p": 10}))).unwrap();
    let (_, out) = h.build_at(&a, 31_000, &["leg", "net", "--position", &one, "--script", &net, "--feed-log", &old, "--withdraw-surplus", "--withdraw-script", &state]);
    assert!(out.contains("--withdraw-surplus: REFUSED: the feed's last reading") && out.contains("The netting needs no price and goes on") && out.contains("the position goes on with 1 legs"), "{out}");
    assert_eq!(out.matches("not submitted").count(), 1, "the net alone: {out}");

    // The loop. B closes alone at 11 of the grid time 31,000; the loop feed read 10 then, and 11 at 31,100.
    let now_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
    let feed = h.p("feed.log");
    std::fs::write(&feed, format!("{}\n{}\n", json!({"tick": 31000, "t": now_ms, "p": 10}), json!({"tick": 31100, "t": now_ms, "p": 11}))).unwrap();
    let (dd, _) = h.build_at(&b, 31_000, &["position", "close", "--position", &x, "--side", "b", "--t0", "31000", "--price", "11", "--force", "--script", &state]);
    let lie = h.obj(&dd, "bilateral-statement", 31_010);
    let w = h.p("watch");
    std::fs::create_dir_all(&w).unwrap();
    std::fs::copy(&lie, format!("{w}/close.json")).unwrap();
    let coins = h.funding_at(1_000, 31_000);
    let feed_m1 = format!("{m1}={feed}");
    let looped = |h: &H, dir: &str, more: &[&str]| -> (bool, String, String) {
        let mut args = vec!["executor", "run", "--dir", dir, "--feed-log", &feed_m1, "--bond-max", "100", "--scripts", &lib.dir, "--daa", "31020", "--rounds", "1", "--funder", &c, "--funding", &coins, "--out-dir", dir];
        args.extend_from_slice(more);
        h.run(&args)
    };
    // (f) a delegate is refused what needs the participant's key.
    let (ok, _, err) = looped(&h, &w, &["--watch-for", &a, "--jobs", "liquidate"]);
    assert!(!ok && err.contains("a delegate (--watch-for) holds no key"), "{err}");
    let (ok, _, err) = looped(&h, &w, &["--watch-for", &a, "--margin-bps", "10"]);
    assert!(!ok && err.contains("--margin-bps 10 is below 16"), "{err}");
    let (ok, out, err) = looped(&h, &w, &["--watch-for", &a]);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("a delegate's watch") && out.contains("WRONG: a close alone (kind 4) by side B of DAA 31000: its price 11 KAS is beyond the tolerance and the margin") && out.contains("dispute: the point 2") && out.contains("its price is answered with the committee's citation"), "judged at the line of its own time: {out}");
    assert!(out.contains("== statement dispute") && out.matches("not submitted").count() == 1, "{out}");
    // (j) Its dispute answered right: the statement stands again, said; nothing is stopped.
    let v = read(&lie);
    let BilateralObj::Statement { on, st, said } = BilateralObj::decode(&from_hex(v["bilateral"].as_str().unwrap()).unwrap()).unwrap() else { panic!("a statement") };
    let again = BilateralObj::Statement { on: on.clone(), st: st.marked(2), said: said.clone() };
    std::fs::remove_file(format!("{w}/close.json")).unwrap();
    // (Its file says what wrote it: an answer's transaction, which spends the copy of KpfBiAnswerPrice. Review IR3-3: a
    // dismissal writes the same object, and is no stop.)
    let mut v = v;
    v["by"] = json!(["KpfBiAnswerPrice", "KpfPriceCite"]);
    write_obj(&v, &again, &format!("{w}/again.json"));
    // (Decision 246 of docs/DESIGN-STAKE-CAP.md, live run 57: the answer is marked by the statement that stands again and
    // stops nothing; that statement is not disputed at that price again, decision 364.)
    let (ok, out, _) = looped(&h, &w, &["--watch-for", &a]);
    assert!(ok && out.contains("ALARM: your dispute of point 2 was answered right") && out.contains("Nothing is stopped") && out.contains("each price is disputed once"), "{out}");
    assert!(!out.contains("== statement dispute") && !out.contains("the position is stopped"), "{out}");
    // --resume of the position: nothing is stopped; the answer is said no more.
    let (ok, out, _) = looped(&h, &w, &["--watch-for", &a, "--resume", &x, "--margin-bps", "20"]);
    assert!(ok && out.contains("--resume: nothing is stopped") && !out.contains("was answered right") && !out.contains("== statement dispute"), "{out}");
    // A bond above --bond-max alarms.
    let w2 = h.p("watch2");
    std::fs::create_dir_all(&w2).unwrap();
    std::fs::copy(&lie, format!("{w2}/close.json")).unwrap();
    let mut args = vec!["--watch-for", a.as_str()];
    args.extend(["--bond-max", "0.1"]);
    let (ok, out, _) = looped(&h, &w2, &args);
    assert!(ok && out.contains("ALARM: not disputed: a price point's bond of") && out.contains("above --bond-max 0.1 KAS"), "{out}");
    // (f) An end that is not the rule's at its own price: disputed at point 0 and answered at once, chained.
    let (dd, _) = h.build_at(&b, 31_000, &["position", "close", "--position", &x, "--side", "b", "--t0", "31000", "--price", "10", "--force", "--script", &state]);
    let right = h.obj(&dd, "bilateral-statement", 31_010);
    let v = read(&right);
    let BilateralObj::Statement { on, st, said } = BilateralObj::decode(&from_hex(v["bilateral"].as_str().unwrap()).unwrap()).unwrap() else { panic!("a statement") };
    let mut list: Vec<Out> = st.outs.list().to_vec();
    let (ia, ib) = (list.iter().position(|o| o.key && o.to == on.a_key).expect("A paid"), list.iter().position(|o| o.key && o.to == on.b_key).expect("B paid"));
    list[ia].value -= KAS as i64;
    list[ib].value += KAS as i64;
    let lie_end = BilateralObj::Statement { on: on.clone(), st: kpf_protocol::bilateral::Statement { outs: Outs::of(&list).unwrap(), ..st }, said };
    let w3 = h.p("watch3");
    std::fs::create_dir_all(&w3).unwrap();
    write_obj(&v, &lie_end, &format!("{w3}/lie.json"));
    let (ok, out, err) = looped(&h, &w3, &["--watch-for", &a]);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("its end is not the rule's at its own prices (point 0)") && out.contains("dispute: the point 0") && out.contains("answer, chained on the dispute: the point 0 is WRONG"), "{out}");
    assert!(out.contains("== statement dispute") && out.contains("== statement answer") && out.matches("not submitted").count() == 2, "{out}");
    // (g) A shield: B disputes its own false close at its end (point 0, right at its own price). A statement that stands
    // again is not disputed again (decision 215 of docs/DESIGN-STAKE-CAP.md), so the loop does not answer the end right
    // and dispute the price after it: the false price (point 2) is answered WRONG within the shield's dispute by the
    // committee's note, which it says (Z7).
    let dispute = script(&h, "KpfStmtDisputePoint");
    let (dd, _) = h.build_at(&b, 31_015, &["statement", "dispute", "--lib-unchecked", "--registry-unchecked", "--statement", &lie, "--point", "0", "--script", &dispute]);
    let shielded = h.obj(&dd, "disputed-bilateral-statement", 31_020);
    let w6 = h.p("watch6");
    std::fs::create_dir_all(&w6).unwrap();
    std::fs::copy(&shielded, format!("{w6}/shield.json")).unwrap();
    let (ok, out, err) = looped(&h, &w6, &["--watch-for", &a, "--daa", "31030"]);
    assert!(ok, "{err}\n{out}");
    // (Decision 233: the loop answers it by the committee's price note itself, cited or written from the members'
    // prices; with none of them in reach here, said, and tried again each round.)
    assert!(out.contains("a SHIELD: the point 0 of a wrong statement is disputed (by its own stater)") && out.contains("was not countered: no committee's price note") && !out.contains("== statement dispute"), "{out}");
    // (k) The counterparty's withdrawal that stood is applied by the loop; (h) a measured latency past the period
    // alarms, and the loop goes on to its second round; (l) a file not read alarms.
    let (dd, _) = h.build_at(&b, 31_000, &["position", "withdraw", "--position", &x, "--side", "b", "--amount", "1", "--t0", "31000", "--price", "9", "--force", "--script", &state]);
    let wd = h.obj(&dd, "bilateral-statement", 31_010);
    let w4 = h.p("watch4");
    std::fs::create_dir_all(&w4).unwrap();
    std::fs::copy(&wd, format!("{w4}/withdraw.json")).unwrap();
    std::fs::write(format!("{w4}/watch-state.json"), json!({"format": "kpf-watch/1", "seen": [50.0]}).to_string()).unwrap();
    let mut bad = read(&x);
    bad["bilateral"] = json!("1b00");
    std::fs::write(format!("{w4}/broken.json"), bad.to_string()).unwrap();
    let mut args = vec!["--keys", a.as_str(), "--jobs", "keep", "--rounds", "2", "--loop", "1"];
    // (Review IR3-7: the counterparty's statement is applied at a time the loop draws within a dispute period after its
    // period's end, 31,610: by 32,210.)
    args.extend(["--daa", "32210"]);
    let (ok, out, err) = looped(&h, &w4, &args);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("apply:") && out.contains("the counterparty's: a statement left unapplied freezes the position") && out.contains("== statement apply"), "{out}");
    assert!(out.contains("ALARM: one and a half of the loop's measured latency (75.0 s") && out.contains("== round 2"), "{out}");
    assert!(out.contains("ALARM: a file of the folder is not read") && out.contains("broken.json"), "{out}");
    // (m) Its own note cancelled at its expiry (the participant's own loop).
    let w5 = h.p("watch5");
    std::fs::create_dir_all(&w5).unwrap();
    std::fs::copy(&x, format!("{w5}/position.json")).unwrap();
    std::fs::copy(&note, format!("{w5}/note.json")).unwrap();
    let (ok, out, err) = h.run(&["executor", "run", "--dir", &w5, "--keys", &a, "--jobs", "offers", "--scripts", &lib.dir, "--daa", "66700", "--rounds", "1", "--funder", &a, "--funding", &coins, "--out-dir", &w5]);
    assert!(ok && out.contains("reached its expiry (DAA 66700): cancelled") && out.contains("== offer cancel"), "{err}\n{out}");

    // (i) Two statements of one process (`shell`), each of its own grid time (review T33's Q2).
    let (l1, l2) = (h.p("q2-1.log"), h.p("q2-2.log"));
    // (Read now: a reading older than eight seconds states nothing, and what stands above took longer than that.)
    let now_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64;
    std::fs::write(&l1, format!("{}\n", json!({"tick": 31000, "t": now_ms, "p": 10}))).unwrap();
    std::fs::write(&l2, format!("{}\n", json!({"tick": 31300, "t": now_ms, "p": 10}))).unwrap();
    let fund = h.funding_at(1_000, 31_000);
    let o = h.p("q2out");
    let lines = format!("position close --position {x} --side a --feed-log {l1} --script {state} --funder {a} --funding {fund} --out-dir {o}\nposition close --position {x} --side a --feed-log {l2} --script {state} --funder {a} --funding {fund} --out-dir {o}\n");
    let mut child = Command::new(env!("CARGO_BIN_EXE_kpf")).args(["shell"]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    child.stdin.take().unwrap().write_all(lines.as_bytes()).unwrap();
    let r = child.wait_with_output().unwrap();
    let out = String::from_utf8_lossy(&r.stdout).into_owned();
    assert!(out.contains("the feed's reading at 31000") && out.contains("the feed's reading at 31300") && out.matches("== ok").count() == 2, "each statement of its own time: {out}");
}

/// Section 4 before a signature, where part A showed it only at a taking: `order place` and `offer place` with the
/// committee's line (the fewest members of a quorum, their stake, the judge's row, `C`, the sentence), refused below
/// it unless `--force`; a dispute period below six max delays and a max delay below 50 DAA refused unless `--force`,
/// the honest wait said; the warnings of 4.3, numbered; `offer take` with warning 9.
#[test]
fn the_showings_before_a_signature() {
    let mut h = H::new("show");
    let (funder, a, b, c, m0) = (h.key("funder"), h.key("a"), h.key("b"), h.key("c"), h.key("member0"));
    let genesis = h.p("committee.json");
    let (cd, _) = h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &genesis]);
    let empty = h.obj(&cd, "committee", 30_000);
    let (cd, _) = h.build(&funder, &["member", "join", "--committee", &empty, "--genesis", &genesis, "--member", "0", "--amount", "5000", "--owner", &m0]);
    let staked = h.obj(&cd, "committee", 30_010);
    let m1 = h.market("1", FEED, &genesis, &[]);
    let m120 = h.market("120", FEED2, &genesis, &["--max-delay", "120"]);
    let lib = h.lib(&funder, 4);
    let script = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (place, mat, offer_place, offer_take) = (script(&h, "KpfOrderPlace"), script(&h, "KpfOrderMatch"), script(&h, "KpfOfferPlaceBilateral"), script(&h, "KpfOfferTakeBilateral"));
    let order = |h: &mut H, who: &str, way: &str, market: &str, k: usize, more: &[&str]| -> Result<(String, String), String> {
        let mut args = vec!["order", "place", "--lib-unchecked", "--direction", way, "--market", market, "--units", "10", "--price", "10", "--margin", "20", "--anchor", &lib.anchors[k % 4], "--registry", &lib.registry, "--script", &place];
        args.extend_from_slice(more);
        h.try_build_at(who, 0, &args)
    };
    // The line of a committee with a member of 5,000 KAS, and the warnings.
    let (lo, out) = order(&mut h, &a, "long", &m1, 0, &["--committee", &staked]).expect("placed");
    assert!(out.contains("the fewest that make a quorum: 1, with 3350 KAS at the least") && out.contains("its judge block") && out.contains("not read: give --judge-stake FILE") && out.contains("its answer time C 40 s (assumed") && out.contains("a quorum that lies takes your margin"), "{out}");
    assert!(out.contains("the measured loop supports 600 DAA at the least") && out.contains("The honest wait"), "{out}");
    for n in 1..=6 {
        assert!(out.contains(&format!("WARNING (4.3, {n})")), "warning {n}: {out}");
    }
    // Below the line (the empty committee): refused unless --force.
    let err = order(&mut h, &a, "long", &m1, 1, &["--committee", &empty]).expect_err("below the line");
    assert!(err.contains("REFUSED") && err.contains("passes half the least stake of a quorum"), "{err}");
    order(&mut h, &a, "long", &m1, 1, &["--committee", &empty, "--force"]).expect("forced");
    // Without the committee: said, not refused.
    let (_, out) = order(&mut h, &b, "short", &m1, 2, &[]).expect("placed");
    assert!(out.contains("NOTE: the committee is not checked"), "{out}");
    // A dispute period of 600 below six max delays of 120: refused unless --force.
    let err = order(&mut h, &a, "long", &m120, 3, &[]).expect_err("six max delays");
    assert!(err.contains("the dispute period of 600 DAA is below what the measured loop supports, 720 DAA"), "{err}");
    order(&mut h, &a, "long", &m120, 3, &["--dispute-period", "720"]).expect("720 DAA");
    // The offered side: offer place with the committee, offer take with warning 9.
    let lo = h.obj(&lo, "bilateral-order", 30_110);
    let sd = order(&mut h, &b, "short", &m1, 2, &[]).unwrap().0;
    let so = h.obj(&sd, "bilateral-order", 30_120);
    let (dd, _) = h.build(&funder, &["order", "match", "--long", &lo, "--short", &so, "--script", &mat, "--daa", "30500"]);
    let x = h.obj(&dd, "bilateral-position", 30_600);
    let (dd, out) = h.build(&a, &["offer", "place", "--position", &x, "--price", "3", "--committee", &staked, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &offer_place, "--daa", "30700"]);
    assert!(out.contains("the fewest that make a quorum: 1") && out.contains("WARNING (4.3, 1)") && out.contains("WARNING (4.3, 5)"), "{out}");
    let note = h.obj(&dd, "offered-side", 30_710);
    let (_, out) = h.build(&c, &["offer", "take", "--lib-unchecked", "--registry-unchecked", "--offer", &note, "--position", &x, "--committee", &staked, "--script", &offer_take, "--price", "10"]);
    assert!(out.contains("WARNING (4.3, 9): a side near its maintenance") && out.contains("WARNING (4.3, 7)") && out.contains("its judge block"), "{out}");
}

/// The hold of a statement that stands again (docs/DESIGN-STAKE-CAP.md 5.2 to 5.5, 8; "As built", decisions 227 to
/// 235), at the command line and in the loop: a fresh statement frozen refused; one that stands again frozen; its thaw
/// refused before `W_MAX`, built at it; its void beside a record of the committee's id and the market's window, and
/// refused beside one of another market; the loop freezing a lie that stood again at once (its committee and market
/// marked "lie seen") and voiding a frozen statement beside a record of its folder; `market risk` of the live forms.
#[test]
fn the_hold_at_the_command_line_and_in_the_loop() {
    let mut h = H::new("hold");
    let (funder, a, b, c) = (h.key("funder"), h.key("a"), h.key("b"), h.key("c"));
    let genesis = h.p("committee.json");
    let (cdir, _) = h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &genesis]);
    let committee = h.obj(&cdir, "committee", 30_000);
    let m1 = h.market("1", FEED, &genesis, &[]);
    let lib = h.lib(&funder, 4);
    let script = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (place, mat, state, hold) = (script(&h, "KpfOrderPlace"), script(&h, "KpfOrderMatch"), script(&h, "KpfBiState"), script(&h, "KpfStmtHold"));
    let order = |h: &mut H, who: &str, way: &str, n: usize| -> String {
        let (dd, _) = h.build(who, &["order", "place", "--lib-unchecked", "--direction", way, "--market", &m1, "--units", "10", "--price", "10", "--margin", "20", "--anchor", &lib.anchors[n], "--registry", &lib.registry, "--script", &place]);
        h.obj(&dd, "bilateral-order", 30_100 + 10 * n as u64)
    };
    let (lo, so) = (order(&mut h, &a, "long", 0), order(&mut h, &b, "short", 1));
    let (dd, _) = h.build(&funder, &["order", "match", "--long", &lo, "--short", &so, "--script", &mat, "--daa", "30500"]);
    let x = h.obj(&dd, "bilateral-position", 30_600);
    // B closes at 11 where the feed says 10 (a lie), its dispute answered right: the statement stands again.
    let (dd, _) = h.build_at(&b, 31_000, &["position", "close", "--position", &x, "--side", "b", "--t0", "31000", "--price", "11", "--force", "--script", &state]);
    let lie = h.obj(&dd, "bilateral-statement", 31_010);
    let v = read(&lie);
    let BilateralObj::Statement { on, st, said } = BilateralObj::decode(&from_hex(v["bilateral"].as_str().unwrap()).unwrap()).unwrap() else { panic!("a statement") };
    let again = h.p("again.json");
    let mut va = v.clone();
    va["daa"] = json!(31_100);
    write_obj(&va, &BilateralObj::Statement { on: on.clone(), st: st.marked(2), said: said.clone() }, &again);
    // By hand: a fresh statement is not frozen; one that stands again is, with F of its bond.
    let err = h.try_build_at(&c, 31_420, &["statement", "freeze", "--lib-unchecked", "--registry-unchecked", "--statement", &lie, "--script", &hold]).unwrap_err();
    assert!(err.contains("does not stand again"), "{err}");
    let (dd, out) = h.build_at(&c, 31_420, &["statement", "freeze", "--lib-unchecked", "--registry-unchecked", "--statement", &again, "--script", &hold]);
    assert!(out.contains("frozen: a close alone (kind 4) of DAA 31000") && out.contains("== statement freeze"), "{out}");
    let frozen = h.obj(&dd, "frozen-statement", 31_430);
    let shown = h.ok(&["show", "--object", &frozen]);
    assert!(shown.contains("FROZEN") && shown.contains("it thaws from DAA 25951430"), "{shown}");
    // Its thaw: refused before W_MAX, built at it.
    let err = h.try_build_at(&c, 31_500, &["statement", "thaw", "--statement", &frozen, "--daa", "31500", "--script", &hold]).unwrap_err();
    assert!(err.contains("thaws from DAA 25951430"), "{err}");
    let (_, out) = h.build_at(&c, 25_951_130, &["statement", "thaw", "--statement", &frozen, "--daa", "25951430", "--script", &hold]);
    assert!(out.contains("thawed: the statement stands again, F 4 KAS burned") && out.contains("== statement thaw"), "{out}");
    // A record of an emptied member under the committee's id, of the market and a window holding DAA 31,000: the
    // void; one of another market refused.
    let cid: [u8; 32] = from_hex(read(&genesis)["committeeId"].as_str().unwrap()).unwrap().try_into().unwrap();
    let market: [u8; 32] = from_hex(read(&m1)["id"].as_str().unwrap()).unwrap().try_into().unwrap();
    let record = |h: &H, name: &str, m: [u8; 32]| -> String {
        let r = kpf_protocol::hold::Struck { committee: cid, market: m, first: 30_000, end: 40_000 };
        let f = kpf_cli::files::ObjFile { op: kaspa_consensus_core::tx::TransactionOutpoint { transaction_id: kaspa_consensus_core::tx::TransactionId::from_bytes([0x5e; 32]), index: 2 }, amount: KAS, daa: Some(35_000), covenant_id: kaspa_consensus_core::Hash::from_bytes(cid), redeem: r.script() };
        let p = h.p(name);
        std::fs::write(&p, serde_json::to_string_pretty(&f.to_json(kpf_protocol::network::Network::Testnet10)).unwrap()).unwrap();
        p
    };
    let rec = record(&h, "rec-struck-record.json", market);
    let other = record(&h, "other-struck-record.json", [0xc1; 32]);
    let err = h.try_build_at(&c, 36_000, &["statement", "void-struck", "--statement", &frozen, "--record", &other, "--script", &hold]).unwrap_err();
    assert!(err.contains("is not of a leg's committee and market"), "{err}");
    let (_, out) = h.build_at(&c, 36_000, &["statement", "void-struck", "--statement", &frozen, "--record", &rec, "--script", &hold]);
    assert!(out.contains("voided by the record: the position back") && out.contains("== statement void-struck"), "{out}");
    // The loop: the lie that stood again frozen at once, before its stater may apply it; its committee and market
    // marked.
    let now_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
    let feed = h.p("feed.log");
    std::fs::write(&feed, format!("{}\n{}\n", json!({"tick": 31000, "t": now_ms, "p": 10}), json!({"tick": 31400, "t": now_ms, "p": 10}))).unwrap();
    let feed_m1 = format!("{m1}={feed}");
    let coins = h.funding_at(1_000, 31_000);
    let w = h.p("watch");
    std::fs::create_dir_all(&w).unwrap();
    std::fs::copy(&again, format!("{w}/again.json")).unwrap();
    let (ok, out, err) = h.run(&["executor", "run", "--dir", &w, "--feed-log", &feed_m1, "--bond-max", "100", "--scripts", &lib.dir, "--daa", "31450", "--rounds", "1", "--funder", &c, "--funding", &coins, "--out-dir", &w, "--watch-for", &a]);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("LIE SEEN") && out.contains("freeze: ") && out.contains("== statement freeze"), "{out}");
    assert!(std::fs::read_dir(&w).unwrap().any(|e| e.unwrap().file_name().to_string_lossy().starts_with("lie-seen-")), "the lie marked");
    // The loop's void: a frozen statement beside the folder's record.
    let w2 = h.p("watch2");
    std::fs::create_dir_all(&w2).unwrap();
    std::fs::copy(&frozen, format!("{w2}/frozen.json")).unwrap();
    std::fs::copy(&rec, format!("{w2}/rec-struck-record.json")).unwrap();
    let (ok, out, err) = h.run(&["executor", "run", "--dir", &w2, "--jobs", "void", "--feed-log", &feed_m1, "--scripts", &lib.dir, "--daa", "36000", "--rounds", "1", "--funder", &c, "--funding", &coins, "--out-dir", &w2, "--keys", &a]);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("void: ") && out.contains("== statement void-struck"), "{out}");
    // `market risk` of the live forms.
    let out = h.ok(&["market", "risk", "--market", &m1, "--committee", &committee, "--dir", &w2]);
    assert!(out.contains("the quorum:") && out.contains("the judge:") && out.contains("the gross under the committee") && out.contains("the hold:") && out.contains("a record: the market") && out.contains("writes no record") && out.contains("the exit time"), "{out}");
}

fn read(f: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap()
}

/// The file `like` with the object `o` in place of its own (its script, its state).
fn write_obj(like: &Value, o: &BilateralObj, path: &str) {
    let mut v = like.clone();
    let lib: [u8; 32] = from_hex(v["library"].as_str().unwrap()).unwrap().try_into().unwrap();
    v["bilateral"] = json!(to_hex(&o.encode()));
    v["redeem"] = json!(to_hex(&kpf_protocol::thin_artifacts::kit().object(&lib, &o.hash())));
    v["state"] = json!(format!("{o:?}"));
    std::fs::write(path, serde_json::to_string_pretty(&v).unwrap()).unwrap();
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
    registry: String,
    anchors: Vec<String>,
}
impl H {
    fn new(tag: &str) -> H {
        let dir = std::env::temp_dir().join(format!("kpf-two5-cli-{tag}-{}", std::process::id()));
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
    fn key(&self, name: &str) -> String {
        let path = self.p(&format!("{name}.key.json"));
        self.ok(&["key", "create", "--out", &path]);
        path
    }
    fn market(&mut self, tag: &str, feed_text: &str, genesis: &str, more: &[&str]) -> String {
        let feed = self.p(&format!("feed{tag}.txt"));
        std::fs::write(&feed, feed_text).unwrap();
        let market = self.p(&format!("market{tag}.json"));
        let mut args = vec!["market", "create", "--committee", genesis, "--feed", &feed, "--out", &market];
        args.extend_from_slice(more);
        self.ok(&args);
        market
    }
    fn lib(&mut self, funder: &str, anchors: usize) -> Lib {
        let n = anchors.to_string();
        let (dir, out) = self.build(funder, &["library", "create", "--form", "bilateral", "--anchors", &n]);
        let txs: Vec<String> = out.lines().filter_map(|l| l.strip_prefix("written: ")).filter(|f| f.ends_with("-tx.json")).map(String::from).collect();
        let anchors_files = self.objs(&dir, "bilateral-anchor", 30_050);
        assert_eq!(anchors_files.len(), anchors);
        Lib { dir, registry: txs[1].clone(), anchors: anchors_files }
    }
    fn funding_at(&mut self, kas: u64, daa: u64) -> String {
        self.n += 1;
        let txid = format!("{:064x}", 0xb50_0000u64 + self.n as u64);
        let path = self.p(&format!("funding-{}.json", self.n));
        std::fs::write(&path, serde_json::to_string(&json!([{ "txid": txid, "index": 0, "amount": kas * KAS, "daa": daa }])).unwrap()).unwrap();
        path
    }
    fn try_build_at(&mut self, funder: &str, daa: u64, args: &[&str]) -> Result<(String, String), String> {
        let fund = self.funding_at(100_000, daa);
        self.n += 1;
        let out = self.p(&format!("out{}", self.n));
        let mut a: Vec<&str> = args.to_vec();
        a.extend(["--funder", funder, "--funding", &fund, "--out-dir", &out]);
        let (ok, stdout, stderr) = self.run(&a);
        if !ok {
            return Err(format!("{stderr}\n{stdout}"));
        }
        assert!(stdout.contains("not submitted"), "{stdout}");
        Ok((format!("{out}/dry-run"), stdout))
    }
    fn build(&mut self, funder: &str, args: &[&str]) -> (String, String) {
        self.try_build_at(funder, 0, args).unwrap_or_else(|e| panic!("kpf {args:?} failed:\n{e}"))
    }
    fn build_at(&mut self, funder: &str, daa: u64, args: &[&str]) -> (String, String) {
        self.try_build_at(funder, daa, args).unwrap_or_else(|e| panic!("kpf {args:?} failed:\n{e}"))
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
