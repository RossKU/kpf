//! The loop's duties on an option position, step O1 (docs/DESIGN-OPTIONS.md 8.1; "As built, O1"), at the command line,
//! from files, with no node: every transaction is verified in the script engine before its files are written.
//!
//! The world is `options_cli.rs`'s P183-O: a committee that writes day tables, a market of it, a library of 74, a call
//! of 10 units at K 10 and a premium of 0.5 a unit matched; A, the holder, at 0.2 KAS, B, the writer, at 15, the base 15.
//!
//! - `the_loop_disputes_a_close_before_the_day`: A's close at 11 before the day (forged: the tool refuses it): B's loop
//!   judges its option row WRONG (an exercise before the day), disputes the point 1 and answers it WRONG at once, chained
//!   on the dispute; its end alone judged right.
//! - `the_loop_answers_and_applies_a_withdrawal`: B's withdrawal at 9 of the most above its floor (9.75 KAS): A's loop
//!   finds nothing wrong; disputed at its end by A, B's loop answers it RIGHT beside the companion; undisputed, B's loop
//!   applies it after its period (the position goes on, B at 5.25); landed beyond its max delay, A's loop voids it.
//! - `the_loop_disputes_a_wrong_end_and_a_price`: B's withdrawal of 9.76 at 9 (forged): its end disputed and answered WRONG
//!   at once; B's withdrawal stated at 8 where the feed reads 9: its price disputed (the hint and the legs in the
//!   dispute's payload), and with no committee's price held, said; past its period the dispute is lapsed.
//! - `the_loop_liquidates_by_r`: A's loop (job liquidate) at the market's 11.1: B stands below its line by R, and the
//!   least step that restores it is stated; at 11.5 no step restores and the whole is stated; at 9 nothing.
//! - `the_loop_closes_at_the_day_and_answers_its_price_by_the_day_note`: at the day, with a day note of 11 in the folder,
//!   A's loop closes the position at it (A 10.2, B 5); without the note it says so, an alarm three minutes after the
//!   day; B's close at the day at 12 is disputed by A's loop at its price (point 2) and the dispute answered WRONG by the
//!   day note.

#![allow(dead_code)]

use std::path::PathBuf;
use std::process::Command;

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::committee::DayNote;
use kpf_protocol::committee_build::CObj;
use kpf_protocol::error::{from_hex, to_hex};
use kpf_protocol::option_stmt::{self as os, OptionObj, RiskHead, KIND_CLOSE, KIND_WITHDRAW};
use kpf_protocol::options::OptionBilateral;
use kpf_protocol::thin::{PosWithdraw, Statement};
use serde_json::{json, Value};

const KAS: i64 = 100_000_000;

struct World {
    h: H,
    funder: String,
    a: String,
    b: String,
    lib: Lib,
    market: String,
    pos: String,
    day: i64,
    series: String,
    last: i64,
}

fn world(tag: &str) -> World {
    world_with(tag, "5.2")
}

/// The world with the holder's margin `a_margin` in its order (the premium, 5 KAS, and what it keeps beside it).
fn world_with(tag: &str, a_margin: &str) -> World {
    let mut h = H::new(tag);
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let genesis = h.p("committee.json");
    h.build(&funder, &["committee", "create", "--days", "--daa", "30000", "--out", &genesis]);
    let feed = h.p("feed.txt");
    std::fs::write(&feed, FEED).unwrap();
    let market = h.p("market.json");
    h.ok(&["market", "create", "--committee", &genesis, "--feed", &feed, "--out", &market]);
    let lib = h.lib(&funder, 4, &["--no-copies"]);
    let sf = h.p("series.json");
    h.ok(&["series", "create", "--market", &market, "--kind", "call", "--strike", "10", "--next-day", "40000", "--out", &sf]);
    let day = read(&sf)["day"].as_i64().unwrap();
    let last = (day - 2_500).to_string();
    let place = h.obj(&lib.dir, "script-KpfOrderPlace", 30_050);
    let (d, _) = h.build(&a, &["order", "place", "--lib-unchecked", "--series", &sf, "--market", &market, "--direction", "long", "--units", "10", "--price", "0.5", "--margin", a_margin, "--expiry", &last, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &place]);
    let long = h.obj(&d, "series order", 30_100);
    let place = h.obj(&d, "script-KpfOrderPlace", 30_100);
    let (d, _) = h.build(&b, &["order", "place", "--lib-unchecked", "--series", &sf, "--market", &market, "--direction", "short", "--units", "10", "--price", "0.5", "--margin", "10", "--expiry", &last, "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &place]);
    let short = h.obj(&d, "series order", 30_200);
    let m = h.obj(&lib.dir, "script-KpfOrderMatchOption", 30_050);
    let (d, out) = h.build(&funder, &["order", "match", "--series", &sf, "--long", &long, "--short", &short, "--script", &m]);
    assert!(a_margin != "5.2" || out.contains("A (the holder) 0.2 KAS, B (the writer) 15 KAS"), "{out}");
    let pos = h.obj(&d, "option position", 30_600);
    World { h, funder, a, b, lib, market, pos, day, series: sf, last: day - 2_500 }
}

fn option_of(f: &str) -> OptionObj {
    OptionObj::decode(&from_hex(read(f)["option"].as_str().unwrap()).unwrap()).unwrap()
}

fn position(w: &World) -> OptionBilateral {
    let OptionObj::Position(p) = option_of(&w.pos) else { panic!("an option position") };
    p
}

/// The file of the option object `o` (a forgery), written as `option_cmds` writes one, from the file `like`: its value
/// `value` and its landing `daa`.
fn write_option(like: &str, o: &OptionObj, value: i64, daa: u64, path: &str) -> String {
    let mut v = read(like);
    let lib: [u8; 32] = from_hex(v["library"].as_str().unwrap()).unwrap().try_into().unwrap();
    v["option"] = json!(to_hex(&o.encode()));
    v["kind"] = json!(o.kind());
    v["redeem"] = json!(to_hex(&kpf_protocol::thin_artifacts::kit().object(&lib, &o.hash())));
    v["state"] = json!(format!("{o:?}"));
    v["amount"] = json!(value);
    v["daa"] = json!(daa);
    std::fs::write(path, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    path.to_string()
}

/// A statement of `kind` by `side`'s key (`stater` the key) saying `tk` on `p`, its outputs as its end computes them where
/// its rules but the forged one held (a head of nothing asked): what a forger states.
fn forged(p: &OptionBilateral, kind: i64, tk: &PosWithdraw, t0: i64, stater: [u8; 32]) -> Statement {
    let bound = p.bound_by(kind, tk.side, t0, &stater);
    let held = p.pot();
    let real = os::risk_head(&bound, kind, t0, &tk.said()).expect("a head");
    let lax = RiskHead { lsq: 0, lsn: 0, loq: 0, lon: 0, ws: 0, csu: real.csu.min(0), csv: 0, cou: real.cou, found: 0, fine: 1 };
    let outs = if kind == KIND_WITHDRAW {
        os::withdraw_end(&bound, kind, t0, tk, &stater, held, &lax, None).expect("the forged outputs").0
    } else {
        let e = os::close_end(&bound, kind, tk, &stater, held, &lax).expect("the forged end");
        os::close_outs(&bound, tk.side, e, &stater, None).expect("its entries")
    };
    Statement { position: bound.hash(), dispute_period: p.x.dispute_period, max_delay: p.x.t.late_daa, kind, t0, arg: tk.arg(), outs, bond: p.bond_of(tk.side), stater_key: stater, held }
}

/// A day note of the series' market and day at `price` (a band of that price alone, a spread of 10 bp), under the
/// committee's id, as `day write` writes its file.
fn day_note(w: &World, price: i64, path: &str) -> String {
    let l = position(w).legs[0];
    let note = DayNote { committee: l.committee, market: l.market, day: l.day, price, spread: 10, lo: price, hi: price };
    let mut b = [0u8; 32];
    b[..8].copy_from_slice(&(price as u64).to_le_bytes());
    b[31] = 0xd7;
    let f = kpf_cli::files::ObjFile { op: TransactionOutpoint { transaction_id: TransactionId::from_bytes(b), index: 0 }, amount: KAS as u64, daa: Some(l.day as u64 + 900), covenant_id: Hash::from_bytes(l.committee), redeem: CObj::DayNote(note).redeem() };
    let mut v = f.to_json(kpf_protocol::network::Network::Testnet10);
    v["kind"] = json!("day note");
    v["dayNote"] = json!({ "committee": to_hex(&l.committee), "market": to_hex(&l.market), "day": l.day, "price": price, "spread": 10, "lo": price, "hi": price });
    std::fs::write(path, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    path.to_string()
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64
}

/// A feed's log: one line a (tick, price).
fn log(h: &H, name: &str, lines: &[(i64, &str)]) -> String {
    let p = h.p(name);
    let t = now_ms();
    std::fs::write(&p, lines.iter().map(|(k, x)| format!("{}\n", json!({"tick": k, "t": t, "p": x.parse::<f64>().unwrap()}))).collect::<String>()).unwrap();
    p
}

/// A folder of the loop holding copies of `files`.
fn folder(h: &H, name: &str, files: &[&str]) -> String {
    let d = h.p(name);
    std::fs::create_dir_all(&d).unwrap();
    for (i, f) in files.iter().enumerate() {
        std::fs::copy(f, format!("{d}/{i:02}-{}", std::path::Path::new(f).file_name().unwrap().to_string_lossy())).unwrap();
    }
    d
}

/// One round of the loop of the key `key` over `dir` at `daa`. Every transaction it built ran in the script engine: none
/// is refused there.
fn looped(w: &mut World, key: &str, dir: &str, daa: i64, more: &[&str]) -> (bool, String, String) {
    looped_funded(w, key, dir, daa, 30_000, more)
}

/// `looped` with the funder's coin landed at `fund_daa`.
fn looped_funded(w: &mut World, key: &str, dir: &str, daa: i64, fund_daa: i64, more: &[&str]) -> (bool, String, String) {
    let coins = w.h.funding_at(1_000, fund_daa as u64);
    let d = daa.to_string();
    let mut args: Vec<&str> = vec!["executor", "run", "--dir", dir, "--keys", key, "--scripts", &w.lib.dir, "--daa", &d, "--rounds", "1", "--funder", &w.funder, "--funding", &coins, "--out-dir", dir];
    args.extend_from_slice(more);
    let (ok, out, err) = w.h.run(&args);
    assert!(!out.contains("FAILED:") && !out.contains("verification failed"), "a transaction of the loop was refused by the engine:\n{out}");
    (ok, out, err)
}

/// The file of the object of `kind` the loop wrote at output 0 in its dry run of `dir`.
fn made(dir: &str, kind: &str) -> Option<String> {
    let want = format!("-out0-{}.json", kind.replace(' ', "-"));
    std::fs::read_dir(format!("{dir}/dry-run")).ok()?.map(|e| e.unwrap().path().display().to_string()).find(|p| p.ends_with(&want))
}

#[test]
fn the_loop_disputes_a_close_before_the_day() {
    let mut w = world("o1-loop-early");
    let p = position(&w);
    let t0 = 31_000;
    assert!(p.close(1, &[11 * KAS], t0, p.pot()).is_err(), "the tool refuses a close before the day");
    let rows = p.trace(&[11 * KAS], t0, 1, (0, 0), None);
    let tk = PosWithdraw { side: 1, amount: 0, rows, skip: 1, leave: Some(os::leave_of(&p.legs[0])) };
    let st = forged(&p, KIND_CLOSE, &tk, t0, p.x.a_key);
    let on = p.bound_by(KIND_CLOSE, 1, t0, &p.x.a_key);
    assert!(os::end_right(&on, KIND_CLOSE, t0, &tk, &p.x.a_key, &st.outs, st.held, None), "its end alone is the rule's");
    let lie = write_option(&w.pos, &OptionObj::Statement { on, st, said: tk.said() }, p.pot() + st.bond, 31_010, &w.h.p("early-close.json"));
    let mlog = log(&w.h, "market.jsonl", &[(31_000, "11")]);
    let dir = folder(&w.h, "wb", &[&lie]);
    let fm = format!("{}={mlog}", w.market);
    let b = w.b.clone();
    let (ok, out, err) = looped(&mut w, &b, &dir, 31_060, &["--feed-log", &fm]);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("1 option object(s) of the watched keys"), "{out}");
    assert!(out.contains("WRONG: a close alone (kind 4) of an option position by side A of DAA 31000: its row 1 closes the option before its day") && out.contains("an exercise before the day") && out.contains("(point 1)"), "{out}");
    assert!(out.contains("dispute: the point 1 of the option statement") && out.contains("answer, chained on the dispute: the point 1 of the option statement is WRONG"), "{out}");
    let q = made(&dir, "disputed option statement").expect("the dispute's file");
    let OptionObj::Pointed { q, .. } = option_of(&q) else { panic!("a disputed option statement") };
    assert_eq!(q.point, 1);
    assert!(made(&dir, "option position").is_some(), "the answer writes the option position again");
}

#[test]
fn the_loop_answers_and_applies_a_withdrawal() {
    let mut w = world("o1-loop-take");
    let st_script = w.h.obj(&w.lib.dir, "script-KpfBiStateOption", 30_050);
    let (d, out) = w.h.build(&w.funder, &["position", "withdraw", "--position", &w.pos, "--side", "b", "--price", "9", "--t0", "31000", "--key", &w.b, "--script", &st_script]);
    assert!(out.contains("side B withdraws 9.75 KAS at 9 KAS"), "{out}");
    let stmt = w.h.obj(&d, "option statement", 31_010);
    let mlog = log(&w.h, "market.jsonl", &[(31_000, "9")]);
    let fm = format!("{}={mlog}", w.market);
    // A's loop: nothing wrong.
    let dir = folder(&w.h, "wa", &[&stmt]);
    let a = w.a.clone();
    let (ok, out, err) = looped(&mut w, &a, &dir, 31_060, &["--feed-log", &fm, "--jobs", "watch,keep"]);
    assert!(ok && !out.contains("WRONG") && !out.contains("== statement dispute") && out.contains("no alarm"), "{err}\n{out}");
    // A disputes its end (A's key the disputer's): B's loop answers it RIGHT beside the companion.
    let a_funds = w.a.clone();
    let (d, _) = w.h.build(&a_funds, &["statement", "dispute", "--lib-unchecked", "--registry-unchecked", "--statement", &stmt, "--point", "0", "--key", &w.a, "--script", &w.h.obj(&w.lib.dir, "script-KpfStmtDisputePoint", 30_050)]);
    let q = w.h.obj(&d, "disputed option statement", 31_020);
    let dir = folder(&w.h, "wb", &[&q]);
    let b = w.b.clone();
    let (ok, out, err) = looped(&mut w, &b, &dir, 31_020 + 1_200, &["--feed-log", &fm]);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("answer: the point 0 of the option statement is RIGHT") && out.contains("== statement answer"), "{out}");
    assert!(made(&dir, "option statement").is_some(), "the statement stands again");
    // Undisputed, B's loop applies it after its period: the position goes on, B at 5.25.
    let dir = folder(&w.h, "wb2", &[&stmt]);
    let (ok, out, _) = looped(&mut w, &b, &dir, 31_500, &["--jobs", "keep"]);
    assert!(ok && !out.contains("apply:"), "within its period: not applied\n{out}");
    let (ok, out, err) = looped(&mut w, &b, &dir, 31_620, &["--jobs", "keep"]);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("apply:") && out.contains("the option position goes on, A 0.2 KAS, B 5.25 KAS") && out.contains("== statement apply"), "{out}");
    let OptionObj::Position(after) = option_of(&made(&dir, "option position").expect("the position goes on")) else { panic!("a position") };
    assert_eq!((after.x.a_margin, after.x.b_margin), (20_000_000, 525_000_000));
    // Landed beyond its max delay (its time 31,000 and 100): A's loop voids it, the option position again.
    let late = w.h.p("late.json");
    let mut v = read(&stmt);
    v["daa"] = json!(31_150);
    std::fs::write(&late, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    let dir = folder(&w.h, "wa2", &[&late]);
    let (ok, out, err) = looped(&mut w, &a, &dir, 31_200, &["--jobs", "keep"]);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("void:") && out.contains("beyond its max delay") && out.contains("== statement void"), "{out}");
    assert!(made(&dir, "option position").is_some(), "the void writes the option position again");
}

#[test]
fn the_loop_disputes_a_wrong_end_and_a_price() {
    let mut w = world("o1-loop-wrong");
    let p = position(&w);
    let t0 = 31_000;
    let rows = p.trace(&[9 * KAS], t0, 0, (0, 0), None);
    let tk = PosWithdraw { side: 2, amount: 976_000_000, rows, skip: 0, leave: None };
    let st = forged(&p, KIND_WITHDRAW, &tk, t0, p.x.b_key);
    let on = p.bound_by(KIND_WITHDRAW, 2, t0, &p.x.b_key);
    let lie = write_option(&w.pos, &OptionObj::Statement { on, st, said: tk.said() }, p.pot() + st.bond, 31_010, &w.h.p("too-much.json"));
    let mlog = log(&w.h, "market.jsonl", &[(31_000, "9")]);
    let fm = format!("{}={mlog}", w.market);
    let dir = folder(&w.h, "wa", &[&lie]);
    let a = w.a.clone();
    let (ok, out, err) = looped(&mut w, &a, &dir, 31_060, &["--feed-log", &fm]);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("WRONG: a withdrawal (kind 2) of an option position by side B of DAA 31000: its end is not the rule's") && out.contains("(point 0)"), "{out}");
    assert!(out.contains("answer, chained on the dispute: the point 0 of the option statement is WRONG"), "{out}");
    // B's withdrawal stated at 8 where the feed reads 9 (a lower price favours the writer of a call): its price disputed.
    let st_script = w.h.obj(&w.lib.dir, "script-KpfBiStateOption", 30_050);
    let (d, _) = w.h.build(&w.funder, &["position", "withdraw", "--position", &w.pos, "--side", "b", "--amount", "1", "--price", "8", "--t0", "31000", "--key", &w.b, "--script", &st_script]);
    let low = w.h.obj(&d, "option statement", 31_010);
    let dir = folder(&w.h, "wa2", &[&low]);
    let (ok, out, err) = looped(&mut w, &a, &dir, 31_060, &["--feed-log", &fm]);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("WRONG: a withdrawal (kind 2) of an option position by side B of DAA 31000: its price 8 KAS is beyond") && out.contains("(point 2)"), "{out}");
    assert!(out.contains("dispute: the point 2 of the option statement") && out.contains("its price is answered with the committee's citation"), "{out}");
    let tx = std::fs::read_dir(format!("{dir}/dry-run")).unwrap().map(|e| e.unwrap().path()).find(|p| p.to_string_lossy().ends_with("-tx.json")).expect("the dispute's transaction");
    let tx: Value = serde_json::from_str(&std::fs::read_to_string(tx).unwrap()).unwrap();
    let payload = from_hex(tx["transaction"]["payload"].as_str().unwrap()).unwrap();
    let legs = kpf_protocol::post::legs_in(&payload).expect("the legs after the hint");
    assert_eq!(kpf_protocol::post::Ask::read(&payload).map(|x| (x.market, x.t0)), Some((p.legs[0].market, 31_000)));
    assert_eq!((legs.fixed, legs.legs.len()), (p.fixed_hash(), 1));
    // The dispute landed: A's loop holds no committee's price and says so; past its period, it lapses.
    let q = made(&dir, "disputed option statement").expect("the dispute's file");
    let mut v = read(&q);
    v["daa"] = json!(31_020);
    let q2 = w.h.p("disputed-low.json");
    std::fs::write(&q2, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    let dir = folder(&w.h, "wa3", &[&q2]);
    let (ok, out, err) = looped(&mut w, &a, &dir, 31_100, &["--feed-log", &fm]);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("the price of") && out.contains("(point 2) is disputed and not answered") && out.contains("lapses, both bonds back"), "{out}");
    let (ok, out, err) = looped(&mut w, &a, &dir, 31_020 + 1_800 + 600, &["--jobs", "keep"]);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("lapse: nobody answered the point 2 of the option statement") && out.contains("== statement lapse"), "{out}");
}

#[test]
fn the_loop_liquidates_by_r() {
    let mut w = world("o1-loop-liq");
    let a = w.a.clone();
    let base = |w: &World, fm: &str| -> Vec<String> { ["--jobs", "liquidate", "--key", &w.a, "--feed-log", fm].iter().map(|s| s.to_string()).collect() };
    // At 11.1 B is below its line: the least step that restores it (3.3: between three units and four).
    let dir = folder(&w.h, "wa", &[&w.pos.clone()]);
    let fm = format!("{}={}", w.market, log(&w.h, "m111.jsonl", &[(31_000, "11.1")]));
    let args = base(&w, &fm);
    let more: Vec<&str> = args.iter().map(String::as_str).collect();
    let (ok, out, err) = looped(&mut w, &a, &dir, 31_030, &more);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("liquidate: side B of the option position") && out.contains("the least step that restores it, 3.") && out.contains("== position liquidate (the loop's, by R)"), "{out}");
    let OptionObj::Statement { st, said, .. } = option_of(&made(&dir, "option statement").expect("the step's file")) else { panic!("a statement") };
    let tk = PosWithdraw::read(&said).unwrap();
    assert!(os::is_step(st.kind, &tk) && tk.cut() > 3 * 100_000_000 && tk.cut() <= 4 * 100_000_000, "the least step cuts between three units and four: {}", tk.cut());
    // At 11.5 no step restores B: the whole.
    let dir = folder(&w.h, "wa2", &[&w.pos.clone()]);
    let fm = format!("{}={}", w.market, log(&w.h, "m115.jsonl", &[(31_000, "11.5")]));
    let args = base(&w, &fm);
    let more: Vec<&str> = args.iter().map(String::as_str).collect();
    let (ok, out, err) = looped(&mut w, &a, &dir, 31_030, &more);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("and no step of it restores it: the whole") && out.contains("== position liquidate (the loop's, by R)"), "{out}");
    // At 9 nothing.
    let dir = folder(&w.h, "wa3", &[&w.pos.clone()]);
    let fm = format!("{}={}", w.market, log(&w.h, "m9.jsonl", &[(31_000, "9")]));
    let args = base(&w, &fm);
    let more: Vec<&str> = args.iter().map(String::as_str).collect();
    let (ok, out, err) = looped(&mut w, &a, &dir, 31_030, &more);
    assert!(ok && !out.contains("liquidate: side") && out.contains("no alarm"), "{err}\n{out}");
}

#[test]
fn the_loop_closes_at_the_day_and_answers_its_price_by_the_day_note() {
    let mut w = world("o1-loop-day");
    let d = w.day;
    let a = w.a.clone();
    let note = day_note(&w, 11 * KAS, &w.h.p("day-note-11.json"));
    // Before the day: nothing.
    let dir = folder(&w.h, "wa0", &[&w.pos.clone(), &note]);
    let (ok, out, err) = looped(&mut w, &a, &dir, d - 1_000, &["--jobs", "keep", "--key", &a]);
    assert!(ok && !out.contains("close at the day") && !out.contains("== position close"), "{err}\n{out}");
    // At the day, with the day note: closed by A's key at 11, A 10.2 and B 5.
    let dir = folder(&w.h, "wa", &[&w.pos.clone(), &note]);
    let (ok, out, err) = looped(&mut w, &a, &dir, d + 10, &["--jobs", "keep", "--key", &a]);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains(&format!("by side A at DAA {d}, its options at their day note's price 11 KAS: 10.2 KAS to")) && out.contains("5 KAS to") && out.contains("== position close (the loop's, at the day)"), "{out}");
    let OptionObj::Statement { st, .. } = option_of(&made(&dir, "option statement").expect("the close's file")) else { panic!("a statement") };
    assert_eq!((st.kind, st.t0), (KIND_CLOSE, d));
    // Late in its grid time: at the next one.
    let dir = folder(&w.h, "wa1", &[&w.pos.clone(), &note]);
    let (ok, out, _) = looped(&mut w, &a, &dir, d + 80, &["--jobs", "keep", "--key", &a]);
    assert!(ok && out.contains(&format!("at the next grid time, DAA {}", d + 100)) && !out.contains("== position close"), "{out}");
    // Without the note: said, an alarm three minutes after the day.
    let dir = folder(&w.h, "wa2", &[&w.pos.clone()]);
    let (ok, out, _) = looped(&mut w, &a, &dir, d + 10, &["--jobs", "keep", "--key", &a]);
    assert!(ok && out.contains("is not closed at its day") && out.contains("no day note of the market") && !out.contains("ALARM: the option position"), "{out}");
    let (ok, out, _) = looped(&mut w, &a, &dir, d + 2_010, &["--jobs", "keep", "--key", &a]);
    assert!(ok && out.contains("ALARM: the option position") && out.contains("is not closed at its day"), "{out}");
    // B's close at the day stating 12: A's loop disputes its price at the day note, and answers the dispute WRONG by it.
    let st_script = w.h.obj(&w.lib.dir, "script-KpfBiStateOption", 30_050);
    let ds = d.to_string();
    let (dd, _) = w.h.build(&w.funder, &["position", "close", "--position", &w.pos, "--side", "b", "--price", "12", "--t0", &ds, "--key", &w.b, "--script", &st_script]);
    let high = w.h.obj(&dd, "option statement", d as u64 + 10);
    let mlog = log(&w.h, "market.jsonl", &[(d, "11")]);
    let fm = format!("{}={mlog}", w.market);
    let dir = folder(&w.h, "wa3", &[&high, &note]);
    let (ok, out, err) = looped(&mut w, &a, &dir, d + 60, &["--feed-log", &fm, "--jobs", "watch"]);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("WRONG: a close alone (kind 4) of an option position by side B") && out.contains("the day's price: its price 12 KAS is not the rule's at the day note") && out.contains("(point 2)"), "{out}");
    assert!(out.contains("dispute: the point 2 of the option statement") && out.contains("its price is the day's: answered by a day note"), "{out}");
    let q = made(&dir, "disputed option statement").expect("the dispute's file");
    let mut v = read(&q);
    v["daa"] = json!(d + 70);
    let q2 = w.h.p("disputed-high.json");
    std::fs::write(&q2, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    let dir = folder(&w.h, "wa4", &[&q2, &note]);
    let (ok, out, err) = looped(&mut w, &a, &dir, d + 100, &["--feed-log", &fm, "--jobs", "watch"]);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("answer: the day's price of") && out.contains("by the day note") && out.contains("WRONG: the option position again") && out.contains("== statement answer"), "{out}");
}

/// Step O3a (docs/DESIGN-OPTIONS.md 4.2, 8.1; "As built, O3a", decision 89): P249-O, A the holder behind its reserve
/// (its order naming it), B the writer at 15. A's loop (job liquidate) at 11.1 states B's least step by
/// `KpfBiStateOptionBehind`; before the day, at 9.5, A's loop (job keep) writes no line and adds no coins (the holder
/// behind is never measured); at the day with a note of 11, A's loop closes (a note of 11 KAS to A's reserve, 5 to B), and
/// A's loop applies its close after its period, writing the note's file, which `reserve apply-note` takes.
#[test]
fn the_loop_on_the_holder_behind_its_reserve() {
    let mut w = world("o3a-loop");
    let (a, b) = (w.a.clone(), w.b.clone());
    let s = |w: &World, n: &str| w.h.obj(&w.lib.dir, &format!("script-{n}"), 30_050);
    let (lib_tx, registry) = (w.lib.genesis.clone(), w.lib.registry.clone());
    let (d0, _) = w.h.build(&a, &["reserve", "open", "--form", "bilateral", "--market", &w.market.clone(), "--held", "50", "--lib", &lib_tx, "--anchor", &w.lib.anchors[2].clone(), "--registry", &registry, "--script", &s(&w, "KpfResOpenBilateral")]);
    let ra = w.h.obj(&d0, "either-reserve", 30_100);
    let last = w.last.to_string();
    let (series, market, place) = (w.series.clone(), w.market.clone(), s(&w, "KpfOrderPlace"));
    let (d1, _) = w.h.build(&a, &["order", "place", "--lib-unchecked", "--series", &series, "--reserve", &ra, "--market", &market, "--direction", "long", "--units", "10", "--price", "0.5", "--margin", "6", "--expiry", &last, "--anchor", &w.lib.anchors[3].clone(), "--registry", &registry, "--script", &place]);
    let long = w.h.obj(&d1, "series-order-behind", 30_100);
    // (The writer's order: the world's own was matched in a dry run; one more of B's through its anchor, from files.)
    let place2 = w.h.obj(&d1, "script-KpfOrderPlace", 30_100);
    let (d2, _) = w.h.build(&b, &["order", "place", "--lib-unchecked", "--series", &series, "--market", &market, "--direction", "short", "--units", "10", "--price", "0.5", "--margin", "10", "--expiry", &last, "--anchor", &w.lib.anchors[1].clone(), "--registry", &registry, "--script", &place2]);
    let short = w.h.obj(&d2, "series order", 30_200);
    let (d3, out) = w.h.build(&w.funder.clone(), &["order", "match", "--series", &series, "--long", &long, "--short", &short, "--script", &s(&w, "KpfOrderMatchBehindOption")]);
    assert!(out.contains("B (the writer) 15 KAS"), "{out}");
    let pos = w.h.obj(&d3, "option position", 30_600);
    let OptionObj::Position(p) = option_of(&pos) else { panic!("an option position") };
    assert!(p.behind() && p.moving().len() == 249);
    // At 11.1, A's loop: B's least step.
    let dir = folder(&w.h, "wa", &[&pos]);
    let fm = format!("{}={}", market, log(&w.h, "m111.jsonl", &[(31_000, "11.1")]));
    let (ok, out, err) = looped(&mut w, &a, &dir, 31_030, &["--jobs", "liquidate", "--key", &a, "--feed-log", &fm]);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("the least step that restores it, 3.") && out.contains("== position liquidate (the loop's, by R)"), "{out}");
    let OptionObj::Statement { st, said, on } = option_of(&made(&dir, "option statement").expect("the step's file")) else { panic!("a statement") };
    let tk = PosWithdraw::read(&said).unwrap();
    assert!(os::is_step(st.kind, &tk) && on.behind());
    // Before the day at 9.5, A's loop with job keep: no line written, no coins added.
    let dir = folder(&w.h, "wa1", &[&pos]);
    let fm = format!("{}={}", market, log(&w.h, "m95.jsonl", &[(31_000, "9.5")]));
    let (ok, out, err) = looped(&mut w, &a, &dir, 31_030, &["--jobs", "keep", "--key", &a, "--feed-log", &fm]);
    assert!(ok && !out.contains("the holder's line") && !out.contains("coins before the day") && !out.contains("== position") && out.contains("no alarm"), "{err}\n{out}");
    // At the day with a note of 11: A's loop closes; A's loop applies it after its period.
    let d = w.day;
    let note = day_note(&w, 11 * KAS, &w.h.p("day-note-11.json"));
    let dir = folder(&w.h, "wa2", &[&pos, &note]);
    let (ok, out, err) = looped(&mut w, &a, &dir, d + 10, &["--jobs", "keep", "--key", &a]);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("11 KAS in a note to the holder's reserve") && out.contains("5 KAS to") && out.contains("== position close (the loop's, at the day)"), "{out}");
    let close = made(&dir, "option statement").expect("the close's file");
    let mut v = read(&close);
    v["daa"] = json!(d + 10);
    let close2 = w.h.p("close-behind.json");
    std::fs::write(&close2, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    let dir = folder(&w.h, "wb", &[&close2]);
    let (ok, out, err) = looped(&mut w, &a, &dir, d + 720, &["--jobs", "keep"]);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("apply:") && out.contains("11 KAS in a note to the holder's reserve") && out.contains("== statement apply"), "{out}");
    let note_file = made(&dir, "either note").expect("the note's file");
    let mut v = read(&note_file);
    v["daa"] = json!(d + 730);
    std::fs::write(&note_file, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    let (_, out) = w.h.build(&w.funder.clone(), &["reserve", "apply-note", "--note", &note_file, "--reserve", &ra, "--script", &s(&w, "KpfResApplyLeftBilateral")]);
    assert!(out.contains("takes in 10.8 KAS"), "{out}");
    // Step O3c (decision 112): A's loop, its reserve's file in its folder, applies the note itself (job keep).
    let dir = folder(&w.h, "wc", &[&note_file, &ra]);
    let (ok, out, err) = looped(&mut w, &a, &dir, d + 740, &["--jobs", "keep", "--key", &a]);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("apply-note:") && out.contains("== reserve apply-note"), "{out}");
}

/// Step O3b (docs/DESIGN-OPTIONS.md 4.3, 8.1, 6; "As built, O3b", decisions 105 and 106): P249-W, B the writer behind its
/// reserve (its order naming it), A the holder in the position (its order facing a reserve). Before the day at 12, A's
/// loop (job keep, the reserve's file in its folder) marks its gain out of B's reserve, the reserve shown; after its
/// period A's loop applies the mark with the reserve (`KpfBiApplyWithdrawOptionBehind`). At the day with a note of 13,
/// A's loop closes (a note to B's reserve, A paid its margin) and applies the close, writing the note's file, which
/// `reserve apply-note` applies to B's reserve (`KpfResApplyLeftOptionBilateral`).
#[test]
fn the_loop_on_the_writer_behind_its_reserve() {
    let mut w = world("o3b-loop");
    let (a, b) = (w.a.clone(), w.b.clone());
    let s = |w: &World, n: &str| w.h.obj(&w.lib.dir, &format!("script-{n}"), 30_050);
    let (lib_tx, registry) = (w.lib.genesis.clone(), w.lib.registry.clone());
    let (d0, _) = w.h.build(&b, &["reserve", "open", "--form", "bilateral", "--market", &w.market.clone(), "--held", "50", "--lib", &lib_tx, "--anchor", &w.lib.anchors[2].clone(), "--registry", &registry, "--script", &s(&w, "KpfResOpenBilateral")]);
    let rb = w.h.obj(&d0, "either-reserve", 30_100);
    let last = w.last.to_string();
    let (series, market, place) = (w.series.clone(), w.market.clone(), s(&w, "KpfOrderPlace"));
    let (d1, _) = w.h.build(&b, &["order", "place", "--lib-unchecked", "--series", &series, "--reserve", &rb, "--market", &market, "--direction", "short", "--units", "10", "--price", "0.5", "--margin", "1", "--expiry", &last, "--anchor", &w.lib.anchors[3].clone(), "--registry", &registry, "--script", &place]);
    let short = w.h.obj(&d1, "series-order-behind", 30_100);
    let place2 = w.h.obj(&d1, "script-KpfOrderPlace", 30_100);
    let (d2, _) = w.h.build(&a, &["order", "place", "--lib-unchecked", "--series", &series, "--market", &market, "--direction", "long", "--takes-behind", "--units", "10", "--price", "0.5", "--margin", "5.2", "--expiry", &last, "--anchor", &w.lib.anchors[1].clone(), "--registry", &registry, "--script", &place2]);
    let long = w.h.obj(&d2, "series order", 30_100);
    let (d3, out) = w.h.build(&w.funder.clone(), &["order", "match", "--series", &series, "--long", &long, "--short", &short, "--reserve", &rb, "--script", &s(&w, "KpfOrderMatchBehindOption"), "--take-script", &s(&w, "KpfResTakeOption")]);
    assert!(out.contains("A (the holder) in the position with 0.2 KAS"), "{out}");
    let pos = w.h.obj(&d3, "option position", 30_800);
    let rb = w.h.obj(&d3, "either-reserve", 30_800);
    let OptionObj::Position(p) = option_of(&pos) else { panic!("an option position") };
    assert!(p.writer_behind() && p.moving().len() == 249);
    // Before the day at 12, A's loop marks its gain out of B's reserve, the reserve shown.
    let dir = folder(&w.h, "wa", &[&pos, &rb]);
    let fm = format!("{}={}", market, log(&w.h, "m12.jsonl", &[(31_000, "12")]));
    let (ok, out, err) = looped(&mut w, &a, &dir, 31_030, &["--jobs", "keep", "--key", &a, "--feed-log", &fm]);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("the holder's mark:") && out.contains("== position withdraw (the loop's, the holder's mark)"), "{out}");
    let mark = made(&dir, "option statement").expect("the mark's file");
    let OptionObj::Statement { st, .. } = option_of(&mark) else { panic!("a statement") };
    assert!(st.outs.is_mark());
    let mut v = read(&mark);
    v["daa"] = json!(31_040);
    let mark2 = w.h.p("mark-written.json");
    std::fs::write(&mark2, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    let made_at = |dir: &str, i: usize, kind: &str| -> Option<String> {
        let want = format!("-out{i}-{}.json", kind.replace(' ', "-"));
        std::fs::read_dir(format!("{dir}/dry-run")).ok()?.map(|e| e.unwrap().path().display().to_string()).find(|p| p.ends_with(&want))
    };
    let rb_again = made_at(&dir, 2, "either-reserve").expect("the reserve written again");
    // After its period A's loop applies it with the reserve.
    let dir = folder(&w.h, "wa2", &[&mark2, &rb_again]);
    let (ok, out, err) = looped(&mut w, &a, &dir, 31_800, &["--jobs", "keep"]);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("the holder's mark applied with the writer's reserve") && out.contains("== statement apply (the holder's mark)"), "{out}");
    let pos2 = made(&dir, "option position").expect("the position after the mark");
    let rb2 = made_at(&dir, 2, "either-reserve").expect("the reserve after the mark");
    // At the day with a note of 13: A's loop closes and applies its close, the note's file written.
    let d = w.day;
    let note = day_note(&w, 13 * KAS, &w.h.p("day-note-13.json"));
    let mut v = read(&pos2);
    v["daa"] = json!(31_810);
    std::fs::write(&pos2, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    let dir = folder(&w.h, "wa3", &[&pos2, &note, &rb2]);
    let (ok, out, err) = looped(&mut w, &a, &dir, d + 10, &["--jobs", "keep", "--key", &a]);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("in a note to the writer's reserve") && out.contains("== position close (the loop's, at the day)"), "{out}");
    let close = made(&dir, "option statement").expect("the close's file");
    let mut v = read(&close);
    v["daa"] = json!(d + 10);
    let close2 = w.h.p("close-written.json");
    std::fs::write(&close2, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    let dir = folder(&w.h, "wb", &[&close2]);
    let (ok, out, err) = looped(&mut w, &a, &dir, d + 720, &["--jobs", "keep"]);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("apply:") && out.contains("in a note to the writer's reserve") && out.contains("== statement apply"), "{out}");
    let note_file = made(&dir, "written-note").expect("the note's file");
    let mut v = read(&note_file);
    v["daa"] = json!(d + 730);
    std::fs::write(&note_file, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    let rb3 = made_at(&w.h.p("wa3"), 2, "either-reserve").expect("the reserve the close showed");
    let (_, out) = w.h.build(&w.funder.clone(), &["reserve", "apply-note", "--note", &note_file, "--reserve", &rb3, "--script", &s(&w, "KpfResApplyLeftOptionBilateral")]);
    assert!(out.contains("KAS paid to the holder's key"), "{out}");
    // Step O3c (decision 112): B's loop, its reserve's file in its folder, applies the written note (job keep); A's loop,
    // paid by it, too; a loop of neither, or with no file of the reserve, leaves it.
    let dir = folder(&w.h, "wd", &[&note_file, &rb3]);
    let (ok, out, err) = looped(&mut w, &b, &dir, d + 740, &["--jobs", "keep", "--key", &b]);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("apply-note: the written call of") && out.contains("KAS paid to the holder's key") && out.contains("== reserve apply-note (the loop's, a written option's note)"), "{out}");
    assert!(std::fs::read_dir(format!("{dir}/dry-run")).unwrap().any(|e| e.unwrap().path().to_string_lossy().ends_with("-either-reserve.json")), "the reserve after it");
    let dir = folder(&w.h, "wd2", &[&note_file, &rb3]);
    let (ok, out, err) = looped(&mut w, &a, &dir, d + 740, &["--jobs", "keep", "--key", &a]);
    assert!(ok && out.contains("== reserve apply-note (the loop's, a written option's note)"), "{err}\n{out}");
    let dir = folder(&w.h, "wd3", &[&note_file]);
    let (ok, out, err) = looped(&mut w, &a, &dir, d + 740, &["--jobs", "keep", "--key", &a]);
    assert!(ok && !out.contains("== reserve apply-note") && out.contains("whose file the folder does not hold"), "{err}\n{out}");
}

/// The file of the reserve of `like` written again with `f` done to it (a test's change, as a forger writes one).
fn reserve_changed(like: &str, path: &str, f: impl FnOnce(&mut kpf_protocol::reserve::Reserve)) -> String {
    use kpf_protocol::bilateral::BilateralObj;
    use kpf_protocol::either::EitherObj;
    let mut v = read(like);
    let lib: [u8; 32] = from_hex(v["library"].as_str().unwrap()).unwrap().try_into().unwrap();
    let BilateralObj::Either(EitherObj::Reserve { mut r, seed }) = BilateralObj::decode(&from_hex(v["bilateral"].as_str().unwrap()).unwrap()).unwrap() else { panic!("a reserve") };
    f(&mut r);
    let o = BilateralObj::Either(EitherObj::Reserve { r, seed });
    v["bilateral"] = json!(to_hex(&o.encode()));
    v["redeem"] = json!(to_hex(&kpf_protocol::thin_artifacts::kit().object(&lib, &o.hash())));
    v["state"] = json!(format!("{o:?}"));
    std::fs::write(path, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    path.to_string()
}

/// Live run 55 (decision 125): A's loop (job keep) on P249-W, B's reserve of 55 KAS behind the written call. At the
/// market's 15 the holder's gain, 50 KAS, is more than the reserve pays (its floors after the mark with it): no mark is
/// stated, and over two rounds of one process the line is said once, a plain line, saying why and what stays kept for the
/// holder. At 14 (a gain of 40 the reserve pays) the mark is stated. With no file of the reserve, a mark that must show it
/// is refused by the tool: an ALARM said once over two rounds. On B's side, `--withdraw-surplus` says nothing of a
/// writer behind its reserve.
#[test]
fn the_holder_states_no_mark_the_reserve_does_not_pay() {
    let (mut w, pos, rb, _second) = writer_world("o3b-unpaid");
    let (a, b) = (w.a.clone(), w.b.clone());
    let market = w.market.clone();
    let dir = folder(&w.h, "u0", &[&pos, &rb]);
    let f = format!("{}={}", market, log(&w.h, "u15.jsonl", &[(31_000, "15")]));
    let (ok, out, err) = looped(&mut w, &a, &dir, 31_030, &["--jobs", "keep", "--key", &a, "--feed-log", &f, "--rounds", "2", "--loop", "1"]);
    let line = "the holder's mark of";
    assert!(ok && out.contains("== round 2") && out.matches(line).count() == 1 && !out.contains("== position withdraw"), "{err}\n{out}");
    assert!(out.contains("would give it back (it holds 55 KAS; the mark asks") && out.contains("KAS short)") && out.contains("is kept for you whatever its owner does") && !out.lines().any(|l| l.contains("ALARM") && l.contains("mark")), "{out}");
    let dir = folder(&w.h, "u1", &[&pos, &rb]);
    let f = format!("{}={}", market, log(&w.h, "u14.jsonl", &[(31_000, "14")]));
    let (ok, out, err) = looped(&mut w, &a, &dir, 31_030, &["--jobs", "keep", "--key", &a, "--feed-log", &f]);
    assert!(ok && out.contains("the holder's mark:") && out.contains("the reserve's file in the folder pays it") && out.contains("== position withdraw (the loop's, the holder's mark)"), "{err}\n{out}");
    // B's loop, the reserve's owner, applies it with its reserve less 20 KAS since (as another counterparty's close paid
    // whole leaves it): given back, and B told why, once.
    let mark = made(&dir, "option statement").expect("the mark's file");
    let mut v = read(&mark);
    v["daa"] = json!(31_040);
    let mark2 = w.h.p("mark-unpaid.json");
    std::fs::write(&mark2, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    let rb_again = std::fs::read_dir(format!("{dir}/dry-run")).unwrap().map(|e| e.unwrap().path().display().to_string()).find(|p| p.ends_with("-out2-either-reserve.json")).expect("the reserve written again");
    let less = reserve_changed(&rb_again, &w.h.p("reserve-less.json"), |r| r.held -= 20 * KAS);
    let mut v = read(&less);
    v["amount"] = json!(v["amount"].as_i64().unwrap() - 20 * KAS);
    v["daa"] = json!(31_040);
    std::fs::write(&less, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    let dir = folder(&w.h, "u1b", &[&mark2, &less]);
    let (ok, out, err) = looped(&mut w, &b, &dir, 33_000, &["--jobs", "keep", "--key", &b]);
    assert!(ok && out.contains("given back (the reserve does not pay it)") && out.contains("your reserve") && out.contains("does not pay the holder's mark of") && out.contains("KAS short") && out.contains("== statement apply (the holder's mark)"), "{err}\n{out}");
    let dir = folder(&w.h, "u2", &[&pos]);
    let (ok, out, err) = looped(&mut w, &a, &dir, 31_030, &["--jobs", "keep", "--key", &a, "--feed-log", &f, "--rounds", "2", "--loop", "1"]);
    assert!(ok && out.contains("== round 2") && out.matches("is not stated: the tool refuses it").count() == 1 && !out.contains("== position withdraw"), "{err}\n{out}");
    let dir = folder(&w.h, "u3", &[&pos, &rb]);
    let (ok, out, err) = looped(&mut w, &b, &dir, 31_030, &["--jobs", "keep", "--key", &b, "--feed-log", &f, "--withdraw-surplus"]);
    assert!(ok && !out.contains("the writer's surplus") && !out.contains("== position withdraw"), "{err}\n{out}");
}

/// Decision 126 (4.3; decisions 98 and 104): B's reserve called (its file written so, as a note it could not pay leaves
/// it). A's loop (job keep) states no mark (a mark is given back while the reserve is called) and closes the writer's side
/// before the day by the called mark, the funder stating it and the reserve shown; B's loop finds nothing wrong in it.
#[test]
fn the_holder_closes_the_writer_behind_a_called_reserve() {
    let (mut w, pos, rb, _second) = writer_world("o3b-called");
    let (a, b) = (w.a.clone(), w.b.clone());
    let market = w.market.clone();
    let called = reserve_changed(&rb, &w.h.p("reserve-called.json"), |r| r.called = 31_000);
    // (By hand, a stranger closes it too, its bond at stake: whose object it is is read first, `origin_cli.rs`.)
    let stranger = w.h.key("stranger");
    let st = w.h.obj(&w.lib.dir, "script-KpfBiStateOptionBehind", 30_050);
    let coins = w.h.funding_at(1_000, 30_900);
    let base = ["position", "close", "--called", "--position", &pos, "--side", "b", "--price", "12", "--t0", "31000", "--reserve", &called, "--script", &st, "--funder", &stranger, "--funding", &coins, "--out-dir", &w.h.p("by-hand")];
    let (ok, _, err) = w.h.run(&base);
    assert!(!ok && err.contains("give --lib GENESIS-tx.json"), "{err}");
    let (ok, out, err) = w.h.run(&[&base[..], &["--lib", &w.lib.genesis, "--registry", &w.lib.registry]].concat());
    assert!(ok && out.contains("the called mark said"), "{err}\n{out}");
    let dir = folder(&w.h, "c0", &[&pos, &called]);
    let f = format!("{}={}", market, log(&w.h, "c12.jsonl", &[(31_000, "12")]));
    let (ok, out, err) = looped(&mut w, &a, &dir, 31_030, &["--jobs", "keep", "--key", &a, "--feed-log", &f]);
    assert!(ok && out.contains("is called: the writer's side of") && out.contains("by the called mark") && out.contains("== position close (the loop's, the writer's side behind a called reserve)") && !out.contains("the holder's mark:"), "{err}\n{out}");
    let close = made(&dir, "option statement").expect("the close's file");
    let OptionObj::Statement { st, said, .. } = option_of(&close) else { panic!("a statement") };
    assert_eq!(st.kind, KIND_CLOSE);
    let tk = PosWithdraw::read(&said).unwrap();
    assert_eq!((tk.side, tk.skip), (2, os::CALLED + 1), "the writer's side, the called mark said");
    let mut v = read(&close);
    v["daa"] = json!(31_040);
    let close2 = w.h.p("close-called.json");
    std::fs::write(&close2, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    let dir = folder(&w.h, "c1", &[&close2]);
    let (ok, out, err) = looped(&mut w, &b, &dir, 31_060, &["--jobs", "watch,keep", "--key", &b, "--feed-log", &f]);
    assert!(ok && !out.contains("WRONG") && !out.contains("dispute:") && out.contains("1 option object(s) of the watched keys") && out.contains("no alarm"), "{err}\n{out}");
    // Past its period A's loop applies it: the option position ends, the note to the called reserve's file written.
    let dir = folder(&w.h, "c2", &[&close2]);
    let (ok, out, err) = looped(&mut w, &a, &dir, 32_600, &["--jobs", "keep"]);
    assert!(ok && out.contains("apply:") && out.contains("in a note to the writer's reserve") && out.contains("== statement apply") && made(&dir, "written-note").is_some(), "{err}\n{out}");
}

/// The volatility log of a market as `tools/feed/volatility.py --sample 300` writes it: one window ending at `tick`,
/// `sigma` a year.
fn vol(h: &H, name: &str, tick: i64, sigma: f64) -> String {
    let p = h.p(name);
    std::fs::write(&p, format!("{}\n", json!({"market": "m", "t": now_ms(), "tick": tick, "window": 86_400, "returns": 288, "gaps": 0, "span": 86_400.0, "sigmaYear": sigma, "sigmaDay": 0.035, "sigmaGrid": 0.0004, "sample": 300, "grid": false}))).unwrap();
    p
}

/// P249-W matched (B the writer behind its reserve, A the holder in the position), and B's second writer's order behind
/// the reserve, 10 calls at 0.5, landed at 31,000 (its rest ends at 31,600): the world, the position, the reserve after
/// the match, the second order.
fn writer_world(tag: &str) -> (World, String, String, String) {
    let mut w = world(tag);
    let (a, b) = (w.a.clone(), w.b.clone());
    let s = |w: &World, n: &str| w.h.obj(&w.lib.dir, &format!("script-{n}"), 30_050);
    let (lib_tx, registry) = (w.lib.genesis.clone(), w.lib.registry.clone());
    let (d0, _) = w.h.build(&b, &["reserve", "open", "--form", "bilateral", "--market", &w.market.clone(), "--held", "50", "--lib", &lib_tx, "--anchor", &w.lib.anchors[2].clone(), "--registry", &registry, "--script", &s(&w, "KpfResOpenBilateral")]);
    let rb = w.h.obj(&d0, "either-reserve", 30_100);
    let last = w.last.to_string();
    let (series, market, place) = (w.series.clone(), w.market.clone(), s(&w, "KpfOrderPlace"));
    let (d1, _) = w.h.build(&b, &["order", "place", "--lib-unchecked", "--series", &series, "--reserve", &rb, "--market", &market, "--direction", "short", "--units", "10", "--price", "0.5", "--margin", "1", "--expiry", &last, "--anchor", &w.lib.anchors[3].clone(), "--registry", &registry, "--script", &place]);
    let short = w.h.obj(&d1, "series-order-behind", 30_100);
    let place2 = w.h.obj(&d1, "script-KpfOrderPlace", 30_100);
    let (d2, _) = w.h.build(&a, &["order", "place", "--lib-unchecked", "--series", &series, "--market", &market, "--direction", "long", "--takes-behind", "--units", "10", "--price", "0.5", "--margin", "5.2", "--expiry", &last, "--anchor", &w.lib.anchors[1].clone(), "--registry", &registry, "--script", &place2]);
    let long = w.h.obj(&d2, "series order", 30_100);
    let (d3, _) = w.h.build(&w.funder.clone(), &["order", "match", "--series", &series, "--long", &long, "--short", &short, "--reserve", &rb, "--script", &s(&w, "KpfOrderMatchBehindOption"), "--take-script", &s(&w, "KpfResTakeOption")]);
    let pos = w.h.obj(&d3, "option position", 30_800);
    let rb = w.h.obj(&d3, "either-reserve", 30_800);
    let (d4, _) = w.h.build(&b, &["order", "place", "--lib-unchecked", "--series", &series, "--reserve", &rb, "--market", &market, "--direction", "short", "--units", "10", "--price", "0.5", "--margin", "1", "--expiry", &last, "--anchor", &w.lib.anchors[3].clone(), "--registry", &registry, "--script", &place]);
    let second = w.h.obj(&d4, "series-order-behind", 31_000);
    (w, pos, rb, second)
}

/// Step O3c (docs/DESIGN-OPTIONS.md 4.3, 8.1 6; decisions 107 to 111): A's loop (job take) faces B's reserve, which
/// writes the call A holds; B's second writer's order behind it, 10 calls at 0.5. With no volatility log: passed over.
/// At the market's 10, hours before the day, its value is below its premium: passed over. At 10.6 (worth 0.6 a unit
/// exercised): before 31,500 said; from 31,500 (100 DAA before the rest's end) A's holder's order facing it placed, the
/// premium and 0.2 KAS; at 31,700, that order landed, the match (`KpfOrderMatchBehindOption.write` beside the take), the
/// position A's at 0.2 KAS. Its holder's order is cancelled once the writer's order it aimed at is gone.
#[test]
fn the_option_taker_takes_a_writers_order_below_its_value() {
    let (mut w, pos, rb, second) = writer_world("o3c-take");
    let a = w.a.clone();
    let market = w.market.clone();
    let anchor = w.lib.anchors[0].clone();
    let reg = w.lib.registry.clone();
    let volf = format!("{}={}", market, vol(&w.h, "vol.jsonl", 31_000, 0.676));
    let at = |w: &World, name: &str, tick: i64, p: &str| format!("{}={}", market, log(&w.h, name, &[(tick, p)]));
    let dir = folder(&w.h, "t0", &[&pos, &rb, &second]);
    let f = at(&w, "t0.jsonl", 30_950, "10.6");
    let (ok, out, err) = looped(&mut w, &a, &dir, 31_000, &["--jobs", "take", "--key", &a, "--feed-log", &f, "--anchor", &anchor, "--registry", &reg]);
    assert!(ok && out.contains("take: passed over:") && out.contains("no volatility log"), "{err}\n{out}");
    let f = at(&w, "t1.jsonl", 30_950, "10");
    let (ok, out, err) = looped(&mut w, &a, &dir, 31_000, &["--jobs", "take", "--key", &a, "--feed-log", &f, "--vol-log", &volf, "--anchor", &anchor, "--registry", &reg]);
    assert!(ok && out.contains("take: passed over:") && out.contains("its premium is not below it"), "{err}\n{out}");
    let f = at(&w, "t2.jsonl", 30_950, "10.6");
    let (ok, out, err) = looped(&mut w, &a, &dir, 31_000, &["--jobs", "take", "--key", &a, "--feed-log", &f, "--vol-log", &volf, "--anchor", &anchor, "--registry", &reg]);
    assert!(ok && out.contains("is placed from DAA 31500") && !out.contains("== order place"), "{err}\n{out}");
    let f = at(&w, "t3.jsonl", 31_500, "10.6");
    let (ok, out, err) = looped(&mut w, &a, &dir, 31_550, &["--jobs", "take", "--key", &a, "--feed-log", &f, "--vol-log", &volf, "--anchor", &anchor, "--registry", &reg]);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("your holder's order facing it is placed, 10 at 0.5 KAS a unit with 5.2 KAS of margin") && out.contains("== order place (the option taker's)"), "{out}");
    let mine = made(&dir, "series order").expect("the holder's order");
    assert_eq!(read(&mine)["state"].as_str().map(|x| x.contains("direction: 31")), Some(true));
    let mut v = read(&mine);
    v["daa"] = json!(31_560);
    let landed = format!("{dir}/50-mine.json");
    std::fs::write(&landed, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    let f = at(&w, "t4.jsonl", 31_600, "10.6");
    let (ok, out, err) = looped(&mut w, &a, &dir, 31_650, &["--jobs", "take", "--key", &a, "--feed-log", &f, "--vol-log", &volf, "--anchor", &anchor, "--registry", &reg]);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("took:") && out.contains("== order match (the option taker's)") && out.contains("your margin 0.2 KAS in the position"), "{out}");
    let made_pos = std::fs::read_dir(format!("{dir}/dry-run")).unwrap().map(|e| e.unwrap().path().display().to_string()).find(|p| p.ends_with("-option-position.json")).expect("the position the take made");
    let OptionObj::Position(p) = option_of(&made_pos) else { panic!("a position") };
    assert!(p.writer_behind() && p.x.a_key == position(&w).x.a_key);
    // The writer's order gone (matched elsewhere, or ended): the loop's holder's order is cancelled.
    std::fs::remove_file(std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()).find(|p| p.to_string_lossy().ends_with("-series-order-behind.json")).unwrap()).unwrap();
    let (ok, out, err) = looped(&mut w, &a, &dir, 31_700, &["--jobs", "take", "--key", &a, "--feed-log", &f, "--vol-log", &volf, "--anchor", &anchor, "--registry", &reg]);
    assert!(ok && out.contains("it aimed at is gone") && out.contains("== order cancel (the option taker's)"), "{err}\n{out}");
}

/// Live run 54, its first finding: A's loop (job take) facing B's writer's order of 10 calls below its value, with a take
/// budget of 0.5 KAS that covers no unit of it. Over two rounds of one process the order is said once, a plain line and no
/// ALARM; a process started again says it once more; a budget that covers it takes it.
#[test]
fn the_option_taker_says_once_an_order_its_budget_cannot_take() {
    let (mut w, pos, rb, second) = writer_world("o3c-budget");
    let a = w.a.clone();
    let market = w.market.clone();
    let (anchor, reg) = (w.lib.anchors[0].clone(), w.lib.registry.clone());
    let volf = format!("{}={}", market, vol(&w.h, "vol.jsonl", 31_000, 0.676));
    let f = format!("{}={}", market, log(&w.h, "b0.jsonl", &[(31_500, "10.6")]));
    let dir = folder(&w.h, "b0", &[&pos, &rb, &second]);
    let line = "not taken: what is left of --take-budget, 0.5 KAS";
    let take = |w: &mut World, rounds: &str, budget: &str| looped(w, &a, &dir, 31_550, &["--jobs", "take", "--key", &a, "--feed-log", &f, "--vol-log", &volf, "--anchor", &anchor, "--registry", &reg, "--take-budget", budget, "--rounds", rounds, "--loop", "1"]);
    let (ok, out, err) = take(&mut w, "2", "0.5");
    assert!(ok && out.contains("== round 2") && out.matches(line).count() == 1 && !out.lines().any(|l| l.contains("ALARM") && l.contains("take-budget")), "{err}\n{out}");
    assert!(out.contains("take: the reserve") && !out.contains("== order place"), "{out}");
    let (ok, out, err) = take(&mut w, "1", "0.5");
    assert!(ok && out.matches(line).count() == 1, "{err}\n{out}");
    let (ok, out, err) = take(&mut w, "1", "100");
    assert!(ok && !out.contains("not taken:") && out.contains("your holder's order facing it is placed") && out.contains("== order place (the option taker's)"), "{err}\n{out}");
}

/// Step O3c (decisions 113 and 114): B's loop over its second writer's order behind its reserve. At the market's 10.6 a
/// taker would take it (worth 0.6 a unit exercised against its 0.5): within its firm minute, said; from its firm time
/// (32,200) ended by B's key, firm, the reserve shown. At the market's 10 nothing. From its expiry, job days ends it firm.
#[test]
fn the_reserve_owner_ends_its_writers_order() {
    let (mut w, _pos, rb, second) = writer_world("o3c-owner");
    let b = w.b.clone();
    let market = w.market.clone();
    let volf = format!("{}={}", market, vol(&w.h, "vol.jsonl", 32_000, 0.676));
    let dir = folder(&w.h, "o0", &[&rb, &second]);
    let f = format!("{}={}", market, log(&w.h, "o0.jsonl", &[(31_600, "10.6")]));
    let (ok, out, err) = looped(&mut w, &b, &dir, 31_650, &["--jobs", "keep", "--key", &b, "--feed-log", &f, "--vol-log", &volf]);
    // (Live run 54, its fourth finding: the line says what is so now, not that the market moved since it was placed.)
    assert!(ok && out.contains("its premium is below that value now by") && out.contains("so a taker takes it") && !out.contains("market moved") && out.contains("it is firm until DAA 32200") && !out.contains("== order cancel"), "{err}\n{out}");
    let f = format!("{}={}", market, log(&w.h, "o1.jsonl", &[(32_300, "10.6")]));
    let (ok, out, err) = looped(&mut w, &b, &dir, 32_350, &["--jobs", "keep", "--key", &b, "--feed-log", &f, "--vol-log", &volf]);
    assert!(ok && out.contains("ended by your key, firm") && out.contains("== order cancel (the loop's, a writer's order a taker would take)"), "{err}\n{out}");
    let dir = folder(&w.h, "o2", &[&rb, &second]);
    let f = format!("{}={}", market, log(&w.h, "o2.jsonl", &[(32_300, "10")]));
    let (ok, out, err) = looped(&mut w, &b, &dir, 32_350, &["--jobs", "keep", "--key", &b, "--feed-log", &f, "--vol-log", &volf]);
    assert!(ok && !out.contains("== order cancel") && !out.contains("a taker takes it"), "{err}\n{out}");
    let dir = folder(&w.h, "o3", &[&rb, &second]);
    let expired = w.last + 10;
    let (ok, out, err) = looped(&mut w, &b, &dir, expired, &["--jobs", "days", "--key", &b]);
    assert!(ok && out.contains("ended firm by its owner's key") && out.contains("== order end (the loop's, a writer's order naming its reserve at its expiry)"), "{err}\n{out}");
}
/// Decision 35 (8.1, 2; job days): a series' order of A's in the folder, expiring at the day less a statement's life.
/// Before its expiry nothing; from it A's loop (A's key held) cancels it, all it holds back to A; B's loop, holding no key
/// of it, refunds it on a coin of its funder that landed at or after the expiry, and with none says so.
#[test]
fn the_loop_ends_a_series_order_at_its_expiry() {
    let mut w = world("o1-loop-orders");
    let (a, b, series, market, anchor, registry) = (w.a.clone(), w.b.clone(), w.series.clone(), w.market.clone(), w.lib.anchors[2].clone(), w.lib.registry.clone());
    let place = w.h.obj(&w.lib.dir, "script-KpfOrderPlace", 30_050);
    let last_d = w.last;
    let last = last_d.to_string();
    let (d, _) = w.h.build(&a, &["order", "place", "--lib-unchecked", "--series", &series, "--market", &market, "--direction", "long", "--units", "2", "--price", "0.4", "--margin", "1", "--expiry", &last, "--anchor", &anchor, "--registry", &registry, "--script", &place]);
    let order = w.h.obj(&d, "series order", 30_100);
    let dir = folder(&w.h, "wa0", &[&order]);
    let (ok, out, err) = looped(&mut w, &a, &dir, last_d - 100, &["--jobs", "days", "--key", &a]);
    assert!(ok && !out.contains("== order"), "before its expiry: nothing\n{err}\n{out}");
    let dir = folder(&w.h, "wa", &[&order]);
    let (ok, out, err) = looped(&mut w, &a, &dir, last_d + 10, &["--jobs", "days", "--key", &a]);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("cancelled by its owner's key, all it holds") && out.contains("== order cancel (the loop's, a series' order at its expiry)"), "{out}");
    // The next round does not send it again.
    let (ok, out, _) = looped(&mut w, &a, &dir, last_d + 20, &["--jobs", "days", "--key", &a]);
    assert!(ok && !out.contains("== order"), "{out}");
    // B's loop: no key of it; refunded on a coin that landed after the expiry.
    let dir = folder(&w.h, "wb", &[&order]);
    let (ok, out, err) = looped_funded(&mut w, &b, &dir, last_d + 10, last_d + 5, &["--jobs", "days"]);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("is not this loop's: refunded") && out.contains("== order refund (the loop's, a series' order expired)"), "{out}");
    let dir = folder(&w.h, "wb2", &[&order]);
    let (ok, out, _) = looped(&mut w, &b, &dir, last_d + 10, &["--jobs", "days"]);
    assert!(ok && out.contains("ALARM: the series' order") && out.contains("no coin of the funder landed at or after its expiry") && !out.contains("== order"), "{out}");
}

/// Decision 36 (8.1, 1; job keep, `--withdraw-surplus`): B, the writer, at the market's 9: without the switch nothing;
/// with it B's loop withdraws all above its floor at 9 moved against it by the spread (9.75 KAS: W, 5.25, holds), which
/// A's loop judges right; late in the grid time (under 50 DAA of the max delay left) it waits for the next.
#[test]
fn the_loop_withdraws_the_writers_surplus() {
    let mut w = world("o1-loop-surplus");
    let b = w.b.clone();
    let a = w.a.clone();
    let fm = format!("{}={}", w.market, log(&w.h, "m9.jsonl", &[(31_000, "9")]));
    let dir = folder(&w.h, "wb0", &[&w.pos.clone()]);
    let (ok, out, err) = looped(&mut w, &b, &dir, 31_030, &["--jobs", "keep", "--key", &b, "--feed-log", &fm]);
    assert!(ok && !out.contains("the writer's surplus") && !out.contains("== position withdraw"), "without --withdraw-surplus\n{err}\n{out}");
    let dir = folder(&w.h, "wb", &[&w.pos.clone()]);
    let (ok, out, err) = looped(&mut w, &b, &dir, 31_030, &["--jobs", "keep", "--key", &b, "--feed-log", &fm, "--withdraw-surplus"]);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("the writer's surplus: side B of") && out.contains("== position withdraw (the loop's, the writer's surplus)"), "{out}");
    let OptionObj::Statement { st, said, .. } = option_of(&made(&dir, "option statement").expect("the withdrawal's file")) else { panic!("a statement") };
    let tk = PosWithdraw::read(&said).unwrap();
    assert!((st.kind, st.t0, st.stater_key) == (KIND_WITHDRAW, 31_000, position(&w).x.b_key) && tk.amount == 975_000_000 && tk.rows[0].a > 9 * KAS, "{} at {}", tk.amount, st.t0);
    let stmt = w.h.obj(&format!("{dir}/dry-run"), "option statement", 31_040);
    let dir = folder(&w.h, "wa", &[&stmt]);
    let (ok, out, err) = looped(&mut w, &a, &dir, 31_060, &["--jobs", "watch", "--feed-log", &fm]);
    assert!(ok && !out.contains("WRONG") && out.contains("no alarm"), "A's loop judges it right\n{err}\n{out}");
    let dir = folder(&w.h, "wb1", &[&w.pos.clone()]);
    let (ok, out, _) = looped(&mut w, &b, &dir, 31_060, &["--jobs", "keep", "--key", &b, "--feed-log", &fm, "--withdraw-surplus"]);
    assert!(ok && !out.contains("== position withdraw") && out.contains("leaves less than 50 DAA of the max delay"), "{out}");
}

/// Decision 37 (8.1, 1; 2.6): A holds the call on the exercised line, 9.7 KAS of margin beside it. At the market's 9.5
/// (out of the money) A stands below its line at the line's rate (the units' move and how far out of the money, 10.33
/// KAS) and not at the liquidation's (9.38), while the worthless line asks a sompi: A's loop writes its line worthless by
/// a withdrawal of no amount, which B's loop judges right. At 11 the exercised line asks less: nothing. With no margin
/// beside its premium, on the worthless line at 11, A is below its line at the liquidation's rate by a sompi: the end
/// reads R of the line as it stands, so the loop says it and writes nothing.
#[test]
fn the_loop_sets_the_holders_line() {
    let mut w = world("o1-loop-line");
    let (a, b) = (w.a.clone(), w.b.clone());
    let mut p = position(&w);
    p.legs[0].line = 1;
    p.x.a_margin = 970_000_000;
    let pos = write_option(&w.pos, &OptionObj::Position(p.clone()), p.pot(), 30_600, &w.h.p("exercised.json"));
    let fm = format!("{}={}", w.market, log(&w.h, "m95.jsonl", &[(31_000, "9.5")]));
    let dir = folder(&w.h, "wa", &[&pos]);
    let (ok, out, err) = looped(&mut w, &a, &dir, 31_030, &["--jobs", "keep", "--key", &a, "--feed-log", &fm]);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("the holder's line: side A of") && out.contains("on the exercised line its leg 1 says") && out.contains("the line written worthless") && out.contains("== position withdraw (the loop's, the holder's line)"), "{out}");
    let OptionObj::Statement { on, st, said } = option_of(&made(&dir, "option statement").expect("the withdrawal's file")) else { panic!("a statement") };
    let tk = PosWithdraw::read(&said).unwrap();
    assert_eq!((st.kind, tk.amount, tk.side), (KIND_WITHDRAW, 0, 1));
    assert_eq!(os::line_written(&on, st.kind, &tk, &st.stater_key, st.t0), Some((1, 0)), "the line written worthless");
    let stmt = w.h.obj(&format!("{dir}/dry-run"), "option statement", 31_040);
    let dir = folder(&w.h, "wb", &[&stmt]);
    let (ok, out, err) = looped(&mut w, &b, &dir, 31_060, &["--jobs", "watch", "--feed-log", &fm]);
    assert!(ok && !out.contains("WRONG") && out.contains("no alarm"), "B's loop judges it right\n{err}\n{out}");
    let fm = format!("{}={}", w.market, log(&w.h, "m11.jsonl", &[(31_000, "11")]));
    let dir = folder(&w.h, "wa2", &[&pos]);
    let (ok, out, _) = looped(&mut w, &a, &dir, 31_030, &["--jobs", "keep", "--key", &a, "--feed-log", &fm]);
    assert!(ok && !out.contains("the holder's line") && !out.contains("== position withdraw"), "{out}");
    let mut w = world_with("o1-loop-line0", "5");
    assert_eq!(position(&w).x.a_margin, 0);
    let a = w.a.clone();
    let fm = format!("{}={}", w.market, log(&w.h, "m11.jsonl", &[(31_000, "11")]));
    let dir = folder(&w.h, "wa", &[&w.pos.clone()]);
    let (ok, out, _) = looped(&mut w, &a, &dir, 31_030, &["--jobs", "keep", "--key", &a, "--feed-log", &fm]);
    assert!(ok && out.contains("ALARM: the holder's line of") && out.contains("below its line at the liquidation's rate") && !out.contains("== position withdraw"), "{out}");
}

/// Decision 38 (8.1, 1; review R1, L6): A holds the call on the exercised line with no margin beside its premium. Within
/// T before D - T (T 2,500 DAA here), at the market's 11, its due would stand below its line counted on the worthless
/// line at D - T: A's loop adds a note's least, 0.2 KAS, to its margin (`KpfBiDeposit` of the marked position). Before
/// that window, or on the worthless line, nothing.
#[test]
fn the_loop_adds_coins_before_the_day_less_t() {
    let mut w = world_with("o1-loop-coins", "5");
    let a = w.a.clone();
    let mut p = position(&w);
    p.legs[0].line = 1;
    let pos = write_option(&w.pos, &OptionObj::Position(p.clone()), p.pot(), 30_600, &w.h.p("exercised.json"));
    let t = 2_500;
    let now = w.day - t - 500;
    let g = now - now.rem_euclid(100);
    let fm = format!("{}={}", w.market, log(&w.h, "m11.jsonl", &[(g, "11")]));
    let dir = folder(&w.h, "wa", &[&pos]);
    let (ok, out, err) = looped_funded(&mut w, &a, &dir, now, now - 100, &["--jobs", "keep", "--key", &a, "--feed-log", &fm]);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("coins before the day: side A of") && out.contains("0.2 KAS added to its margin") && out.contains("== position deposit (the loop's, before the day less T)"), "{out}");
    let OptionObj::Position(after) = option_of(&made(&dir, "option position").expect("the position the addition leaves")) else { panic!("a position") };
    assert_eq!((after.x.a_margin, after.legs[0].line), (20_000_000, 1));
    let early = w.day - 2 * t - 100;
    let fm2 = format!("{}={}", w.market, log(&w.h, "m11e.jsonl", &[(early - early.rem_euclid(100), "11")]));
    let dir = folder(&w.h, "wa1", &[&pos]);
    let (ok, out, _) = looped_funded(&mut w, &a, &dir, early, early - 100, &["--jobs", "keep", "--key", &a, "--feed-log", &fm2]);
    assert!(ok && !out.contains("coins before the day"), "{out}");
    let dir = folder(&w.h, "wa2", &[&w.pos.clone()]);
    let (ok, out, _) = looped_funded(&mut w, &a, &dir, now, now - 100, &["--jobs", "keep", "--key", &a, "--feed-log", &fm]);
    assert!(ok && !out.contains("coins before the day"), "on the worthless line\n{out}");
}

/// Step O2, decision 59 (8.1, 5): a position of options merged with futures (B, the writer of the call, long 10 futures at
/// 10 beside it: a covered call) is not closed at its option's day, its futures leg going on. B's loop settles the ended
/// call at its day note's price by a withdrawal of no amount (two rows, answered by the ends of several legs); once the
/// call's entry is the note's price, it drops the call beside its note (`KpfBiMergeOption.drop`), the futures leg alone
/// left.
#[test]
fn the_loop_settles_a_merged_positions_options_at_their_day() {
    let mut w = world("o2-loop-settle");
    let d = w.day;
    let b = w.b.clone();
    let p = position(&w);
    let call = p.legs[0];
    let fut = kpf_protocol::options::Leg::futures(call.market, call.committee, call.scale, 10 * call.scale, false, 10 * KAS).with_limit(call.price_max);
    let mut x = p.x.clone();
    (x.a_margin, x.b_margin, x.count) = (x.a_margin + 10 * KAS, x.b_margin + 10 * KAS, x.count + 1);
    let merged = OptionBilateral { x, legs: vec![call, fut], base: p.base, sid_a: [0; 32], sid_b: [0; 32] };
    let pos = write_option(&w.pos, &OptionObj::Position(merged.clone()), merged.pot(), 30_700, &w.h.p("merged.json"));
    let note = day_note(&w, 11 * KAS, &w.h.p("day-note-11.json"));
    let mlog = log(&w.h, "m-day.jsonl", &[(d, "11")]);
    let fm = format!("{}={mlog}", w.market);
    let dir = folder(&w.h, "wb", &[&pos, &note]);
    let (ok, out, err) = looped(&mut w, &b, &dir, d + 10, &["--jobs", "keep", "--key", &b, "--feed-log", &fm]);
    assert!(ok, "{err}\n{out}");
    assert!(out.contains("settled at the day: the ended options of") && out.contains("by side B's withdrawal of no amount") && out.contains("== position withdraw (the loop's, settling ended options)") && !out.contains("== position close"), "{out}");
    let OptionObj::Statement { st, said, on } = option_of(&made(&dir, "option statement").expect("the settlement's file")) else { panic!("a statement") };
    let tk = PosWithdraw::read(&said).expect("its words");
    assert_eq!((st.kind, tk.amount, tk.rows.len(), tk.rows[0].a), (KIND_WITHDRAW, 0, 2, 11 * KAS), "a withdrawal of nothing, the call at the note's 11");
    let (end, risk) = kpf_protocol::option_build::end_names(st.kind, &tk, &on);
    assert_eq!((end, risk), ("KpfBiAnswerWithdrawOptionLegs", "KpfBiRiskOptionLegs"));
    assert!(os::end_right(&on, st.kind, st.t0, &tk, &st.stater_key, &st.outs, st.held, None), "its end is RIGHT");
    // Its end writes the call entered again at its day (decision 216 of docs/DESIGN-STAKE-CAP.md).
    let hd = kpf_protocol::option_legs::risk_head_legs(&on, st.kind, st.t0, &tk.said()).expect("its head");
    let (_, after) = kpf_protocol::option_stmt::withdraw_end(&on, st.kind, st.t0, &tk, &st.stater_key, st.held, &hd, None).expect("its end");
    assert_eq!((after.legs[0].entry, after.legs[0].line), (11 * KAS, kpf_protocol::options::ENTERED), "the settlement writes the call entered again at its day");
    // The call at the note's price but entered again by no statement (as a false note at its strike would find it): not
    // dropped.
    let mut unsettled = merged.clone();
    unsettled.legs[0].entry = 11 * KAS;
    let pos1 = write_option(&w.pos, &OptionObj::Position(unsettled), merged.pot(), 30_700, &w.h.p("at-the-note.json"));
    let dir = folder(&w.h, "wb1", &[&pos1, &note]);
    let (ok, out, _) = looped(&mut w, &b, &dir, d + 10, &["--jobs", "keep", "--key", &b, "--feed-log", &fm]);
    assert!(ok && !out.contains("dropped: the ended option") && !out.contains("== position drop"), "{out}");
    // Settled (the call entered again at the note's price): dropped beside its note, the futures leg alone left.
    let mut done = merged.clone();
    (done.legs[0].entry, done.legs[0].line) = (11 * KAS, kpf_protocol::options::ENTERED);
    let pos2 = write_option(&w.pos, &OptionObj::Position(done), merged.pot(), 30_700, &w.h.p("settled.json"));
    let dir = folder(&w.h, "wb2", &[&pos2, &note]);
    let (ok, out, _) = looped(&mut w, &b, &dir, d + 10, &["--jobs", "keep", "--key", &b, "--feed-log", &fm]);
    assert!(ok && !out.contains("settled at the day") && out.contains("dropped: the ended option 1 of") && out.contains("1 leg(s) left") && out.contains("== position drop (the loop's, an ended option)"), "{out}");
    let OptionObj::Position(left) = option_of(&made(&dir, "option position").expect("the position the drop leaves")) else { panic!("a position") };
    assert_eq!((left.legs.len(), left.legs[0].is_option()), (1, false));
}

/// Decision 282 of docs/DESIGN-SPLIT.md: tickets on a position of options. B, long 10 futures beside the call it wrote,
/// holds a stop at 9.5 on the futures leg. An Executor's loop takes that leg out through it at 9.4, the call going on,
/// and writes the ticket again. B's own loop keeps the ticket as long as it fits the position (it was spent as dead), and
/// where a merge gave B's side another time, it spends the dead one and places one at the market's levels, in one
/// transaction.
#[test]
fn the_loop_executes_keeps_and_places_tickets_on_an_option_position() {
    let mut w = world("o2-loop-tickets");
    let (b, c) = (w.b.clone(), w.h.key("c"));
    let p = position(&w);
    let call = p.legs[0];
    let fut = kpf_protocol::options::Leg::futures(call.market, call.committee, call.scale, 10 * call.scale, false, 10 * KAS).with_limit(call.price_max);
    let mut x = p.x.clone();
    (x.a_margin, x.b_margin, x.count) = (x.a_margin + 10 * KAS, x.b_margin + 10 * KAS, x.count + 1);
    let merged = OptionBilateral { x, legs: vec![call, fut], base: p.base, sid_a: [0; 32], sid_b: [0; 32] };
    let pos = write_option(&w.pos, &OptionObj::Position(merged.clone()), merged.pot(), 30_700, &w.h.p("merged.json"));
    let place = w.h.obj(&w.lib.dir, "script-KpfOfferPlaceBilateral", 30_050);
    let (an, reg) = (w.lib.anchors[2].clone(), w.lib.registry.clone());
    let (d, _) = w.h.build(&b, &["position", "exit", "--position", &pos, "--side", "b", "--leg", "2", "--stop", "9.5", "--anchor", &an, "--registry", &reg, "--script", &place]);
    let ticket = w.h.obj(&d, "offered side", 30_800);
    let quiet = log(&w.h, "m-10.jsonl", &[(31_000, "10")]);
    let crossed = log(&w.h, "m-94.jsonl", &[(31_000, "9.4")]);
    let (fq, fx) = (format!("{}={quiet}", w.market), format!("{}={crossed}", w.market));

    // The Executor: nothing at 10, the leg out at 9.4.
    let dir = folder(&w.h, "wc0", &[&pos, &ticket]);
    let (ok, out, err) = looped(&mut w, &c, &dir, 31_010, &["--registry", &reg, "--jobs", "exits", "--feed-log", &fq]);
    assert!(ok && !out.contains("== position exit"), "{err}\n{out}");
    let dir = folder(&w.h, "wc", &[&pos, &ticket]);
    let (ok, out, err) = looped(&mut w, &c, &dir, 31_010, &["--registry", &reg, "--jobs", "exits", "--feed-log", &fx]);
    assert!(ok && out.contains("exits: another key's ticket") && out.contains("leg 2 out whole, the other 1 leg(s) going on") && out.contains("a key of neither side"), "{err}\n{out}");
    let OptionObj::Statement { st, said, on } = option_of(&made(&dir, "option statement").expect("the statement")) else { panic!("a statement") };
    let tk = PosWithdraw::read(&said).expect("its words");
    assert_eq!((st.kind, tk.skip, tk.side, tk.rows[1].a), (KIND_WITHDRAW, 2, 2, 940_000_000));
    assert!(os::end_right(&on, st.kind, st.t0, &tk, &st.stater_key, &st.outs, st.held, None), "its end is RIGHT");
    assert!(w.h.objs(&format!("{dir}/dry-run"), "offered side", 31_020).len() == 1, "the ticket's file again");

    // B's loop at 10, the market's levels kept: the ticket fits, and stands.
    let market = to_hex(&call.market);
    let levels = json!({"format": "kpf-exits/1", "levels": [{"market": market, "long": true, "stop": 950_000_000, "take": 0, "fee": 20_000_000, "coins": KAS, "stop_keep": 0, "take_keep": 0}]}).to_string();
    let more = ["--jobs", "exits", "--key", &b, "--feed-log", &fq, "--anchor", &an, "--registry", &reg];
    let dir = folder(&w.h, "wb0", &[&pos, &ticket]);
    std::fs::write(format!("{dir}/exits.json"), &levels).unwrap();
    let (ok, out, err) = looped(&mut w, &b, &dir, 31_010, &more);
    assert!(ok && !out.contains("is dead") && !out.contains("has no live ticket") && !out.contains("== position exit"), "{err}\n{out}");
    // A merge gave B's side a later time and another birth: the ticket is dead, and one more is placed.
    let mut later = merged.clone();
    (later.x.b_cooldown, later.x.birth[1]) = (later.x.b_cooldown + 40, [9; 8]);
    let pos2 = write_option(&w.pos, &OptionObj::Position(later.clone()), merged.pot(), 30_900, &w.h.p("later.json"));
    let dir = folder(&w.h, "wb1", &[&pos2, &ticket]);
    std::fs::write(format!("{dir}/exits.json"), &levels).unwrap();
    let (ok, out, err) = looped(&mut w, &b, &dir, 31_010, &more);
    assert!(ok && out.contains("is dead") && out.contains("has no live ticket on leg 2") && out.contains("== position exit: tickets replaced in one transaction"), "{err}\n{out}");
    let new = w.h.objs(&format!("{dir}/dry-run"), "offered side", 31_020);
    assert_eq!(new.len(), 1);
    let kpf_protocol::bilateral::BilateralObj::Offer(o) = kpf_protocol::bilateral::BilateralObj::decode(&from_hex(read(&new[0])["bilateral"].as_str().unwrap()).unwrap()).unwrap() else { panic!("a ticket") };
    let n = kpf_protocol::exit::ExitNote { k: 2, ..kpf_protocol::exit::ExitNote::of_offer(&o).expect("a ticket") };
    assert!(n.on_option(&later).is_some_and(|n| n.lo == 950_000_000), "at the level, on the position as it is");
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
    fn key(&self, name: &str) -> String {
        let path = self.p(&format!("{name}.key.json"));
        self.ok(&["key", "create", "--out", &path]);
        path
    }
    fn lib(&mut self, funder: &str, anchors: usize, more: &[&str]) -> Lib {
        let n = anchors.to_string();
        let mut args = vec!["library", "create", "--form", "bilateral", "--anchors", &n];
        args.extend_from_slice(more);
        let (dir, out) = self.build(funder, &args);
        assert!(out.contains("132 scripts"), "{out}");
        let txs: Vec<String> = out.lines().filter_map(|l| l.strip_prefix("written: ")).filter(|f| f.ends_with("-tx.json")).map(String::from).collect();
        let anchors_files = self.objs(&dir, "bilateral-anchor", 30_050);
        Lib { dir, genesis: txs[0].clone(), registry: txs[1].clone(), anchors: anchors_files }
    }
    fn funding_at(&mut self, kas: u64, daa: u64) -> String {
        self.n += 1;
        let txid = format!("{:064x}", 0xe72_0000u64 + self.n as u64);
        let path = self.p(&format!("funding-{}.json", self.n));
        std::fs::write(&path, serde_json::to_string(&json!([{ "txid": txid, "index": 0, "amount": kas * KAS as u64, "daa": daa }])).unwrap()).unwrap();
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
