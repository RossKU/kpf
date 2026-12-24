//! The sort's first step S1 at the command line (docs/DESIGN-SORT-LIVE.md, 12.9 and "As built, S1"), offline, on files
//! (`--funding FILE` in place of the node, the files' `node daa` set as a node would say it). K buys 10 of X and sells 20
//! to Y in one market, both orders marked (the default): K is the middle.
//!
//! - `position out`: told before it is signed (R, Q', the middle's pay, the tickets and offers, the rest's wait, and that a
//!   signed out is an option on the middle's limit); R between Y and X and Q' between Y and K written; refused where the
//!   middle stands below its line in either position at the reading, where another key funds it, where `--long` is the
//!   position in which the middle is short, with `--units`, and by the help's lines held to its flags.
//! - The loop's job `sort`: one round over a folder of the middle's two positions at a reading of the feed sends the out;
//!   with `--withdraw-first`, it first states the middle's withdrawal of each position it never stated on; a delegate is
//!   refused the job.
//! - Review IR21-3, run in this process against a node of a script (`node::set_test_wire`: no socket, no node): the job
//!   keeps the out it sent; one that has not landed by its reading's time and max delay while both positions stand is
//!   killed, its coin spent to the middle's own key (as the replacement of the out the node holds waiting), and the pair
//!   is sorted again once the kill landed.
//! - Review IR21-4: after a split the stayer's one ticket fits R and Q' and covers one of them; the loop's job exits places
//!   a ticket on the other at once, and two tickets of the twins are both executed in one round.

#![allow(dead_code)]

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::PathBuf;
use std::process::Command;
use std::rc::Rc;
use std::time::Duration;

use kaspa_consensus_core::tx::{Transaction, TransactionOutpoint};
use kpf_cli::files::ObjFile;
use kpf_cli::node::{load_reset, set_test_wire, Wire};
use kpf_protocol::bilateral::{Bilateral, BilateralObj};
use kpf_protocol::error::from_hex;
use kpf_protocol::exit::ExitNote;
use kpf_protocol::network::{p2pk_address, p2sh_address, spk_address, Network};
use serde_json::{json, Value};

const KAS: u64 = 100_000_000;

/// The positions' landing; the rest ends 600 DAA after it.
const LANDED: u64 = 30_600;

fn position_of(f: &str) -> Bilateral {
    match BilateralObj::decode(&from_hex(read(f)["bilateral"].as_str().expect("a bilateral object")).unwrap()).unwrap() {
        BilateralObj::Position(x) => x,
        o => panic!("{f}: not a position: {o:?}"),
    }
}
fn key_of(f: &str) -> [u8; 32] {
    let hex = read(f)["publicKey"].as_str().expect("a key file").to_string();
    from_hex(&hex).unwrap().try_into().unwrap()
}
fn into(dir: &str, f: &str, daa: u64) -> String {
    let mut v = read(f);
    v["daa"] = json!(daa);
    let p = format!("{dir}/{}", PathBuf::from(f).file_name().unwrap().to_string_lossy());
    std::fs::write(&p, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    p
}
/// A line of the feed's log: a reading of the grid time `tick`, read now (a statement at a reading of the past is refused).
fn feed_line(tick: u64, p: f64) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |x| x.as_millis() as u64);
    format!("{}\n", json!({"tick": tick, "t": now, "p": p}))
}

/// The middle's two positions: P, K long 10 at 10 against X (20 KAS a side), and Q, K short 20 at 10 against Y (40 KAS
/// a side; an order holds 20 whole units at the most), both landed at `LANDED`.
fn middle(h: &mut H, lib: &Lib, market: &str, funder: &str, k: &str, x: &str, y: &str) -> (String, String) {
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let order = |h: &mut H, who: &str, way: &str, units: &str, margin: &str, anchor: usize| -> String {
        let (d, _) = h.build(who, &["order", "place", "--lib-unchecked", "--direction", way, "--market", market, "--units", units, "--price", "10", "--margin", margin, "--anchor", &lib.anchors[anchor], "--registry", &lib.registry, "--script", &s(h, "KpfOrderPlace")]);
        h.obj(&d, "bilateral-order", 30_100 + anchor as u64)
    };
    let (kl, xs) = (order(h, k, "long", "10", "20", 0), order(h, x, "short", "10", "20", 1));
    let (yl, ks) = (order(h, y, "long", "20", "40", 2), order(h, k, "short", "20", "40", 3));
    let (d, _) = h.build(funder, &["order", "match", "--long", &kl, "--short", &xs, "--script", &s(h, "KpfOrderMatch"), "--daa", "30500"]);
    let p = h.obj(&d, "bilateral-position", LANDED);
    let (d, _) = h.build(funder, &["order", "match", "--long", &yl, "--short", &ks, "--script", &s(h, "KpfOrderMatch"), "--daa", "30500"]);
    let q = h.obj(&d, "bilateral-position", LANDED);
    (p, q)
}

#[test]
fn an_out_at_the_command_line() {
    let mut h = H::new("out");
    let (funder, k, x, y) = (h.key("funder"), h.key("k"), h.key("x"), h.key("y"));
    let market = h.market("1", FEED);
    let help = h.ok(&["help"]);
    for said in ["position out", "--long FILE --short FILE --price KAS", "close-both,days,sort", "[--withdraw-first]", "the sort (job sort"] {
        assert!(help.contains(said), "the help has no {said}");
    }
    let lib = h.lib(&funder, 12);
    let out_script = h.obj(&lib.dir, "script-KpfBiOut", 30_050);
    let (p, q) = middle(&mut h, &lib, &market, &funder, &k, &x, &y);
    let (xp, xq) = (position_of(&p), position_of(&q));
    assert_eq!((xp.a_key, xp.b_key, xq.a_key, xq.b_key), (key_of(&k), key_of(&x), key_of(&y), key_of(&k)));
    let args = |price: &str| -> Vec<String> { ["position", "out", "--long", &p, "--short", &q, "--price", price, "--script", &out_script].iter().map(|s| s.to_string()).collect() };
    let a = |v: &[String]| v.iter().map(|s| s.as_str()).collect::<Vec<_>>().join("\u{1}");
    let argv = a(&args("10"));
    let (d, out) = h.build(&k, &argv.split('\u{1}').collect::<Vec<_>>());
    for said in [
        "the out: the middle",
        "R: P's leg, 10 units at 10 KAS; X keeps its margin 20 KAS",
        "Y is struck again at P's entry at the middle's letter (side A): its margin 20 KAS",
        "Q': what stays of Q, 10 units at 10 KAS between the middle and Y: the middle's margin 20 KAS, Y's 20 KAS",
        "the middle is paid 40 KAS",
        "Y's on Q follows R (its letter is kept) and Q'",
        "THE REST: no node takes it before DAA 31200",
        "A SIGNED OUT IS AN OPTION ON YOUR LIMIT",
    ] {
        assert!(out.contains(said), "`{said}` not said: {out}");
    }
    let made = h.objs(&d, "bilateral-position", 31_300);
    assert_eq!(made.len(), 2, "R and Q'");
    let (r, rest) = (position_of(&made[0]), position_of(&made[1]));
    let (r, rest) = if r.a_key == key_of(&y) && r.b_key == key_of(&x) { (r, rest) } else { (rest, r) };
    assert_eq!((r.a_key, r.b_key), (key_of(&y), key_of(&x)), "R: Y at the middle's letter, X at its own");
    assert_eq!((r.a_margin, r.b_margin), (20 * KAS as i64, 20 * KAS as i64));
    assert_eq!((r.birth, r.b_cooldown), ([xq.birth[0], xp.birth[1]], xp.b_cooldown), "R: Y's birth from Q, X's from P");
    assert_eq!((rest.a_key, rest.b_key, rest.birth), (key_of(&y), key_of(&k), xq.birth), "Q' between Y and K, Q's births");
    assert_eq!((rest.a_margin, rest.b_margin), (20 * KAS as i64, 20 * KAS as i64));
    // Refused: the middle below its line in P at 8 (its 20 KAS of margin on 100 all lost); another key funding it; --long
    // the short one; --units.
    let argv = a(&args("8"));
    let err = h.refused(&k, &argv.split('\u{1}').collect::<Vec<_>>());
    assert!(err.contains("your line in P stands below its maintenance less the tolerance at 8 KAS") && err.contains("IR18-8"), "{err}");
    let argv = a(&args("10"));
    let mut v: Vec<&str> = argv.split('\u{1}').collect();
    v.extend(["--key", &k]);
    let err = h.refused(&x, &v);
    assert!(err.contains("funded from the middle's own key"), "{err}");
    let err = h.refused(&k, &["position", "out", "--long", &q, "--short", &p, "--price", "10", "--script", &out_script]);
    assert!(err.contains("--long is the position in which the shared key is long"), "{err}");
    let err = h.refused(&k, &["position", "out", "--long", &p, "--short", &q, "--price", "10", "--units", "5", "--script", &out_script]);
    assert!(err.contains("re-pairs the smaller position whole"), "{err}");
    // The larger long: K long 20 against X and short 10 against Y; P, re-paired whole, is the short one, Y kept whole
    // and X struck again in R, Q' K long 10 against X.
    let s2 = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let order = |h: &mut H, who: &str, way: &str, units: &str, margin: &str, anchor: usize| -> String {
        let (d, _) = h.build(who, &["order", "place", "--lib-unchecked", "--direction", way, "--market", &market, "--units", units, "--price", "10", "--margin", margin, "--anchor", &lib.anchors[anchor], "--registry", &lib.registry, "--script", &s2(h, "KpfOrderPlace")]);
        h.obj(&d, "bilateral-order", 30_100 + anchor as u64)
    };
    let (kl, xs) = (order(&mut h, &k, "long", "20", "40", 4), order(&mut h, &x, "short", "20", "40", 5));
    let (yl, ks) = (order(&mut h, &y, "long", "10", "20", 6), order(&mut h, &k, "short", "10", "20", 7));
    let (d, _) = h.build(&funder, &["order", "match", "--long", &kl, "--short", &xs, "--script", &s2(&h, "KpfOrderMatch"), "--daa", "30500"]);
    let long2 = h.obj(&d, "bilateral-position", LANDED);
    let (d, _) = h.build(&funder, &["order", "match", "--long", &yl, "--short", &ks, "--script", &s2(&h, "KpfOrderMatch"), "--daa", "30500"]);
    let short2 = h.obj(&d, "bilateral-position", LANDED);
    let (d, out) = h.build(&k, &["position", "out", "--long", &long2, "--short", &short2, "--price", "10", "--script", &out_script]);
    assert!(out.contains("R: P's leg, 10 units at 10 KAS; X keeps its margin 20 KAS") && out.contains("(side B)") && out.contains("Q': what stays of Q, 10 units at 10 KAS between the middle and Y"), "P the short position, its counterparty kept whole at its letter: {out}");
    let made = h.objs(&d, "bilateral-position", 31_300);
    assert!(made.iter().map(|f| position_of(f)).any(|r| (r.a_key, r.b_key) == (key_of(&y), key_of(&x))), "R: Y long (A, kept whole), X short at the middle's letter");
    // Two positions of the same two keys: no middle.
    let err = h.refused(&k, &["position", "out", "--long", &p, "--short", &p, "--price", "10", "--script", &out_script]);
    assert!(err.contains("share no one key with two other keys apart"), "{err}");
}

#[test]
fn the_loop_sorts_its_own_keys() {
    let mut h = H::new("sortjob");
    let (funder, k, x, y) = (h.key("funder"), h.key("k"), h.key("x"), h.key("y"));
    let market = h.market("1", FEED);
    let lib = h.lib(&funder, 12);
    let (p, q) = middle(&mut h, &lib, &market, &funder, &k, &x, &y);
    let feed = h.p("feed.log");
    std::fs::write(&feed, [feed_line(31_200, 10.0), feed_line(31_300, 10.0)].concat()).unwrap();
    let feed_arg = format!("{market}={feed}");
    // One round at 31,350: the pair has rested; the out at the newest grid reading, signed to send.
    let run = |h: &mut H, name: &str, more: &[&str]| -> String {
        let w = h.p(name);
        std::fs::create_dir_all(&w).unwrap();
        into(&w, &p, LANDED);
        into(&w, &q, LANDED);
        let coins = h.funding_at(1_000, 30_000);
        let mut v = vec!["executor", "run", "--dir", &w, "--keys", &k, "--key", &k, "--scripts", &lib.dir, "--daa", "31350", "--rounds", "1", "--funder", &k, "--funding", &coins, "--out-dir", &w, "--feed-log", &feed_arg, "--anchor", &lib.anchors[11], "--registry", &lib.registry, "--jobs", "keep,sort"];
        v.extend_from_slice(more);
        h.ok(&v)
    };
    let out = run(&mut h, "w1", &[]);
    assert!(out.contains("sort: the out of") && out.contains("signed to send it at once") && out.contains("the out: the middle") && out.contains("== position out"), "{out}");
    // Before the rest ends (31,199), no out.
    let w = h.p("w0");
    std::fs::create_dir_all(&w).unwrap();
    into(&w, &p, LANDED);
    into(&w, &q, LANDED);
    let coins = h.funding_at(1_000, 30_000);
    let out = h.ok(&["executor", "run", "--dir", &w, "--keys", &k, "--key", &k, "--scripts", &lib.dir, "--daa", "31199", "--rounds", "1", "--funder", &k, "--funding", &coins, "--out-dir", &w, "--feed-log", &feed_arg, "--anchor", &lib.anchors[11], "--registry", &lib.registry, "--jobs", "keep,sort"]);
    assert!(!out.contains("sort: the out of"), "a pair that has not rested is left: {out}");
    // --withdraw-first: the middle withdraws each position it never stated on to its floor first (14.5 KAS of P's 20 at
    // 10: the floor 5.5), and sends no out that round.
    let out = run(&mut h, "w2", &["--withdraw-first"]);
    assert!(out.contains("sort: the middle withdraws") && out.contains("== position withdraw") && !out.contains("sort: the out of"), "{out}");
    assert!(out.matches("sort: the middle withdraws").count() == 2, "both positions, at one grid time: {out}");
    // A delegate is refused the job.
    let err = h.refused(&funder, &["executor", "run", "--dir", &w, "--watch-for", &k, "--jobs", "keep,sort", "--feed-log", &feed_arg, "--rounds", "1", "--daa", "31350"]);
    assert!(err.contains("takes its participant out of the middle") && err.contains("--jobs sort"), "{err}");
}

/// Review IR21-3 (docs/DESIGN-SORT-LIVE.md 12.4). The middle's loop, listening to no one: one round a run, against a node
/// of a script that lists P, Q, the library's copies and the middle's coins. The out sent at the reading of 31,300 is
/// kept in the loop's state; within its reading's time and max delay it is left to land; past it, P and Q standing and
/// the node holding the out waiting, its coin is spent to the middle's own key alone, as the out's replacement at a
/// higher rate; once that kill landed (the coin listed no more) the out is dead, its files go to `dry-run/`, and the pair
/// is sorted again on another coin; once that out landed (R listed, P and Q not), nothing is kept.
#[test]
fn ir21_3_the_loop_kills_an_out_that_did_not_land() {
    let mut h = H::new("sortkill");
    let (funder, k, x, y) = (h.key("funder"), h.key("k"), h.key("x"), h.key("y"));
    let market = h.market("1", FEED);
    let lib = h.lib(&funder, 12);
    let (p, q) = middle(&mut h, &lib, &market, &funder, &k, &x, &y);
    let late = position_of(&p).t.late_daa as u64;
    let (w, od) = (h.p("w"), h.p("od"));
    std::fs::create_dir_all(&w).unwrap();
    std::fs::create_dir_all(&od).unwrap();
    let (p, q) = (into(&w, &p, LANDED), into(&w, &q, LANDED));
    let (pf, qf) = (ObjFile::load(&p).unwrap(), ObjFile::load(&q).unwrap());
    let net = Network::Testnet10;
    let mut table: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    let mut put = |f: &str, daa: u64| {
        let o = ObjFile::load(f).unwrap();
        let a = p2sh_address(&o.redeem, net);
        table.entry(a.clone()).or_default().push(json!({"address": a, "outpoint": {"transactionId": o.op.transaction_id.to_string(), "index": o.op.index}, "utxoEntry": {"amount": o.amount, "blockDaaScore": daa, "covenantId": o.covenant_id.to_string()}}));
    };
    put(&p, LANDED);
    put(&q, LANDED);
    for f in std::fs::read_dir(&lib.dir).unwrap().map(|e| e.unwrap().path().display().to_string()) {
        if f.contains("-script-") {
            put(&f, 30_050);
        }
    }
    let kk = kpf_cli::keys::party(&k, net).unwrap();
    let me = p2pk_address(&kk, net);
    let coin_op = |n: u64| TransactionOutpoint { transaction_id: kaspa_consensus_core::tx::TransactionId::from_bytes(from_hex(&format!("{:064x}", 0x0517_0000u64 + n)).unwrap().try_into().unwrap()), index: 0 };
    let coin = |n: u64| json!({"address": me, "outpoint": {"transactionId": coin_op(n).transaction_id.to_string(), "index": 0}, "utxoEntry": {"amount": 1_000 * KAS, "blockDaaScore": 30_000}});
    let mut first = table.clone();
    first.entry(me.clone()).or_default().push(coin(1));
    let st = Rc::new(RefCell::new(Shared { daa: 31_350, outputs: first, ..Default::default() }));
    let feed = h.p("feed.log");
    let feed_arg = format!("{market}={feed}");
    let args: Vec<String> = ["executor", "run", "--dir", &w, "--keys", &k, "--key", &k, "--scripts", &lib.dir, "--rounds", "1", "--node", "ws://fake:1", "--submit", "--funder", &k, "--out-dir", &od, "--feed-log", &feed_arg, "--jobs", "keep,sort"].iter().map(|s| s.to_string()).collect();
    let state_outs = || read(&format!("{w}/watch-state.json"))["outs"].as_array().cloned().unwrap_or_default();
    let spends = |t: &Transaction, op: &TransactionOutpoint| t.inputs.iter().any(|i| i.previous_outpoint == *op);
    // Round 1, at 31,350, the reading of 31,300: the out sent on the middle's coin, and kept.
    std::fs::write(&feed, feed_line(31_300, 10.0)).unwrap();
    run_args(args.clone(), st.clone()).unwrap();
    let sent = submitted(&st, "submitTransaction");
    assert_eq!(sent.len(), 1, "one out a round");
    let out1 = sent[0].clone();
    assert!(spends(&out1, &pf.op) && spends(&out1, &qf.op) && spends(&out1, &coin_op(1)), "the out spends P, Q and the middle's coin");
    let kept = state_outs();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0]["deadline"].as_u64(), Some(31_300 + late), "kept to its reading's time and max delay");
    let tag1: String = out1.id().to_string().chars().take(8).collect();
    let tops = |tag: &str| std::fs::read_dir(&od).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).filter(|n| n.starts_with(&format!("{tag}-"))).count();
    assert!(tops(&tag1) >= 3, "the out's files (its transaction, R, Q' and the copy) at the top of the out-dir");
    // Round 2, within its time: nothing sent, no other out.
    st.borrow_mut().daa = 31_300 + late;
    st.borrow_mut().sent.clear();
    run_args(args.clone(), st.clone()).unwrap();
    assert!(submitted(&st, "submitTransaction").is_empty() && submitted(&st, "submitTransactionReplacement").is_empty(), "left to land within its time");
    assert_eq!(state_outs().len(), 1);
    // Round 3, past it, P and Q standing and the node holding the out waiting: its coin spent to the middle's own key
    // alone, as the out's replacement; no out sent while it is kept.
    {
        let mut s = st.borrow_mut();
        s.daa = 31_300 + late + 5;
        s.sent.clear();
        s.busy.insert(out1.id().to_string());
    }
    run_args(args.clone(), st.clone()).unwrap();
    assert!(submitted(&st, "submitTransaction").is_empty(), "no other out while the first is kept");
    let kill = submitted(&st, "submitTransactionReplacement");
    assert_eq!(kill.len(), 1, "the kill, as the replacement of the waiting out");
    let kspk = kpf_protocol::tx::p2pk_spk(&kk);
    assert!(kill[0].inputs.len() == 1 && spends(&kill[0], &coin_op(1)) && kill[0].outputs.iter().all(|o| o.script_public_key == kspk), "the out's coin, to the middle's own key alone");
    assert_eq!(state_outs().len(), 1, "kept until the kill lands");
    assert!(tops(&tag1) >= 3, "its files stay while it may still land");
    // Round 4: the kill landed (the coin listed no more, another coin of the middle's): the out is dead, its files moved
    // to dry-run/, and the pair sorted again at the reading of 31,400, on the other coin.
    let mut fourth = table.clone();
    fourth.entry(me.clone()).or_default().push(coin(2));
    {
        let mut s = st.borrow_mut();
        s.daa = 31_420;
        s.sent.clear();
        s.busy.clear();
        s.outputs = fourth;
    }
    std::fs::write(&feed, [feed_line(31_300, 10.0), feed_line(31_400, 10.0)].concat()).unwrap();
    run_args(args.clone(), st.clone()).unwrap();
    assert_eq!(tops(&tag1), 0, "the dead out's files moved");
    let dry = format!("{od}/dry-run");
    assert!(std::fs::read_dir(&dry).unwrap().any(|e| e.unwrap().file_name().to_string_lossy().starts_with(&format!("{tag1}-"))), "into dry-run/");
    let sent = submitted(&st, "submitTransaction");
    assert_eq!(sent.len(), 1, "the pair sorted again");
    let out2 = sent[0].clone();
    assert!(out2.id() != out1.id() && spends(&out2, &pf.op) && spends(&out2, &qf.op) && spends(&out2, &coin_op(2)) && !spends(&out2, &coin_op(1)), "on the other coin");
    let kept = state_outs();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0]["deadline"].as_u64(), Some(31_400 + late));
    // Round 5: the out landed (R listed, P and Q not): nothing kept, nothing sent.
    let mut fifth: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    for (a, es) in &table {
        let left: Vec<Value> = es.iter().filter(|e| ![pf.op, qf.op].iter().any(|o| e["outpoint"]["transactionId"] == o.transaction_id.to_string() && e["outpoint"]["index"] == o.index)).cloned().collect();
        if !left.is_empty() {
            fifth.insert(a.clone(), left);
        }
    }
    let r_at = spk_address(&out2.outputs[0].script_public_key, net).unwrap();
    fifth.entry(r_at.clone()).or_default().push(json!({"address": r_at, "outpoint": {"transactionId": out2.id().to_string(), "index": 0}, "utxoEntry": {"amount": out2.outputs[0].value, "blockDaaScore": 31_425}}));
    {
        let mut s = st.borrow_mut();
        s.daa = 31_430;
        s.sent.clear();
        s.outputs = fifth;
    }
    run_args(args.clone(), st.clone()).unwrap();
    assert!(state_outs().is_empty(), "the out landed: nothing kept");
    assert!(submitted(&st, "submitTransactionReplacement").is_empty(), "nothing killed");
}

/// Review IR21-4. After a split, Y's one ticket on Q fits R and Q' (twins by descent: R takes Y's birth and time from Q,
/// and Q' keeps them) and covers one: R, the first. Y's loop places a ticket on Q' at once, where it counted both
/// covered. With both tickets standing, a reading past the stop's line executes both twins in one round, each through
/// its own ticket, where the second found the first twin closing and executed nothing. With Y's one ticket executed on
/// R, Q' gets its own in the same round.
#[test]
fn ir21_4_one_ticket_a_position_after_a_split() {
    let mut h = H::new("sorttickets");
    let (funder, k, x, y) = (h.key("funder"), h.key("k"), h.key("x"), h.key("y"));
    let market = h.market("1", FEED);
    let lib = h.lib(&funder, 12);
    let (p, q) = middle(&mut h, &lib, &market, &funder, &k, &x, &y);
    let place = h.obj(&lib.dir, "script-KpfOfferPlaceBilateral", 30_050);
    let out_script = h.obj(&lib.dir, "script-KpfBiOut", 30_050);
    let w = h.p("w");
    std::fs::create_dir_all(&w).unwrap();
    // Y's ticket on Q (Y long, side A): a stop at 9.6, the folder's levels kept.
    let (d, _) = h.build(&y, &["position", "exit", "--position", &q, "--side", "a", "--stop", "9.6", "--dir", &w, "--daa", "31000", "--anchor", &lib.anchors[5], "--registry", &lib.registry, "--script", &place]);
    let t = h.obj(&d, "offered-side", 31_010);
    // The out: R (Y against X) and Q' (Y against K), both landed at 31,300.
    let (d, _) = h.build(&k, &["position", "out", "--long", &p, "--short", &q, "--price", "10", "--script", &out_script]);
    let made = h.objs(&d, "bilateral-position", 31_300);
    let (r, rest) = if position_of(&made[0]).b_key == key_of(&x) { (made[0].clone(), made[1].clone()) } else { (made[1].clone(), made[0].clone()) };
    let (xr, xrest) = (position_of(&r), position_of(&rest));
    let n = ExitNote::of_offer(&match BilateralObj::decode(&from_hex(read(&t)["bilateral"].as_str().unwrap()).unwrap()).unwrap() {
        BilateralObj::Offer(o) => o,
        o => panic!("not a ticket: {o:?}"),
    })
    .unwrap();
    assert!(n.on_183(&xr).is_some() && n.on_183(&xrest).is_some(), "Y's one ticket fits both twins");
    let coins = h.funding_at(1_000, 30_000);
    let feed = h.p("feed.log");
    let feed_arg = format!("{market}={feed}");
    let round = |h: &H, dir: &str, daa: &str| -> String {
        h.ok(&["executor", "run", "--dir", dir, "--keys", &y, "--key", &y, "--bond-max", "100", "--scripts", &lib.dir, "--daa", daa, "--rounds", "1", "--funder", &funder, "--funding", &coins, "--out-dir", dir, "--feed-log", &feed_arg, "--anchor", &lib.anchors[11], "--registry", &lib.registry, "--jobs", "keep,exits"])
    };
    let names = |f: &str| PathBuf::from(f).file_name().unwrap().to_string_lossy().into_owned();
    // A quiet reading (10): the ticket covers R, the first; Q' gets one of its own at once.
    std::fs::write(&feed, feed_line(31_300, 10.0)).unwrap();
    let (rn, restn) = (names(&into(&w, &r, 31_300)), names(&into(&w, &rest, 31_300)));
    assert!(rn < restn, "R first in the folder's order");
    into(&w, &t, 31_010);
    let out = round(&h, &w, "31350");
    let placed: Vec<&str> = out.lines().filter(|l| l.starts_with("exits: side A of ") && l.contains("has no live ticket")).collect();
    assert_eq!(placed.len(), 1, "{out}");
    assert!(placed[0].contains(&restn) && placed[0].contains("covers its twin") && placed[0].contains("IR21-4"), "{out}");
    assert!(out.contains("== position exit: 1 ticket(s) placed in one transaction"), "{out}");
    let t2 = std::fs::read_dir(format!("{w}/dry-run")).unwrap().map(|e| e.unwrap().path().display().to_string()).find(|f| f.ends_with("-offered-side.json")).expect("the twin's ticket");
    let n2 = ExitNote::of_offer(&match BilateralObj::decode(&from_hex(read(&t2)["bilateral"].as_str().unwrap()).unwrap()).unwrap() {
        BilateralObj::Offer(o) => o,
        o => panic!("not a ticket: {o:?}"),
    })
    .unwrap();
    assert!(n2.on_183(&xrest).is_some() && (n2.key, n2.side, n2.lo) == (n.key, n.side, 960_000_000), "Q''s own ticket, at the folder's levels");
    // Both tickets standing, a reading past the stop's line (9.5): each twin executed through its own, in one round.
    let w2 = h.p("w2");
    std::fs::create_dir_all(&w2).unwrap();
    std::fs::copy(format!("{w}/exits.json"), format!("{w2}/exits.json")).unwrap();
    let (rn, restn) = (names(&into(&w2, &r, 31_300)), names(&into(&w2, &rest, 31_300)));
    into(&w2, &t, 31_010);
    into(&w2, &t2, 31_360);
    std::fs::write(&feed, [feed_line(31_300, 10.0), feed_line(31_400, 9.5)].concat()).unwrap();
    let out = round(&h, &w2, "31420");
    let through: Vec<&str> = out.lines().filter(|l| l.starts_with("exits: your ticket ") && l.contains("closed through it")).collect();
    assert_eq!(through.len(), 2, "{out}");
    assert!(through.iter().any(|l| l.contains(&format!("{rn} is crossed"))) && through.iter().any(|l| l.contains(&format!("{restn} is crossed"))), "R and Q' each: {out}");
    assert_eq!(out.matches("== position exit --execute").count(), 2, "{out}");
    // Y's one ticket executed on R: Q' gets its stop in the same round.
    let w3 = h.p("w3");
    std::fs::create_dir_all(&w3).unwrap();
    std::fs::copy(format!("{w}/exits.json"), format!("{w3}/exits.json")).unwrap();
    let (rn, restn) = (names(&into(&w3, &r, 31_300)), names(&into(&w3, &rest, 31_300)));
    into(&w3, &t, 31_010);
    let out = round(&h, &w3, "31420");
    assert!(out.lines().any(|l| l.starts_with("exits: your ticket ") && l.contains(&format!("{rn} is crossed")) && l.contains("closed through it")), "{out}");
    assert!(out.lines().any(|l| l.starts_with("exits: side A of ") && l.contains(&restn) && l.contains("has no live ticket")), "{out}");
}

// ------------------------------------------------------------------------------- the node of a script (review IR21-3)

/// The node: a table of outputs by address, the transactions it says it holds waiting (`busy`: `getMempoolEntry` answers
/// them, every other is "not found"), and every request kept. It takes every submission. Its DAA score is set by the
/// test, one round a run.
#[derive(Default)]
struct Shared {
    daa: u64,
    outputs: BTreeMap<String, Vec<Value>>,
    sent: Vec<Value>,
    busy: BTreeSet<String>,
}

struct FakeNode {
    st: Rc<RefCell<Shared>>,
    incoming: VecDeque<String>,
}

impl Wire for FakeNode {
    fn send(&mut self, text: &str) -> Result<(), String> {
        let v: Value = serde_json::from_str(text).unwrap();
        let mut st = self.st.borrow_mut();
        st.sent.push(v.clone());
        let p = match v["method"].as_str().unwrap() {
            "getBlockDagInfo" => json!({"network": "testnet-10", "virtualDaaScore": st.daa, "sink": format!("sink{}", st.daa)}),
            "getSinkBlueScore" => json!({"blueScore": st.daa}),
            "getUtxosByAddresses" => {
                let mut entries = vec![];
                for a in v["params"]["addresses"].as_array().unwrap() {
                    entries.extend(st.outputs.get(a.as_str().unwrap()).cloned().unwrap_or_default());
                }
                json!({ "entries": entries })
            }
            "getMempoolEntry" => {
                let id = v["params"]["transactionId"].as_str().unwrap_or("").to_string();
                let f = if st.busy.contains(&id) { json!({"id": v["id"], "method": v["method"], "params": {"mempoolEntry": {"fee": 1, "isOrphan": false}}}) } else { json!({"id": v["id"], "error": {"message": "transaction not found in the mempool"}}) };
                self.incoming.push_back(f.to_string());
                return Ok(());
            }
            "submitTransaction" | "submitTransactionReplacement" => {
                let t = kpf_protocol::tx::tx_from_rpc_json(&v["params"]["transaction"]).unwrap();
                json!({"transactionId": t.id().to_string()})
            }
            "subscribe" | "unsubscribe" => json!({"id": 1}),
            "getMempoolEntriesByAddresses" => json!({"entries": []}),
            "getFeeEstimate" => json!({"estimate": {"priorityBucket": {"feerate": 1.0, "estimatedSeconds": 0.9}, "normalBuckets": [{"feerate": 1.0, "estimatedSeconds": 1.0}], "lowBuckets": [{"feerate": 1.0, "estimatedSeconds": 1.0}]}}),
            "getUtxosByCovenantIds" => kpf_cli::node::fake::under(&st.outputs.values().flatten().cloned().collect::<Vec<_>>(), &v["params"]),
            "getVirtualChainFromBlock" => json!({"acceptedTransactionIds": [], "addedChainBlockHashes": []}),
            m => {
                self.incoming.push_back(json!({"id": v["id"], "error": {"message": format!("the test's node answers no {m}")}}).to_string());
                return Ok(());
            }
        };
        self.incoming.push_back(json!({"id": v["id"], "method": v["method"], "params": p}).to_string());
        Ok(())
    }

    fn recv(&mut self, _wait: Duration) -> Result<Option<String>, String> {
        Ok(self.incoming.pop_front())
    }
}

/// `kpf` run in this process against the node of `st`.
fn run_args(args: Vec<String>, st: Rc<RefCell<Shared>>) -> Result<(), String> {
    load_reset();
    let s = st.clone();
    set_test_wire(Some(Box::new(move |_| Ok(Box::new(FakeNode { st: s.clone(), incoming: VecDeque::new() }) as Box<dyn Wire>))));
    let r = kpf_cli::run(&args);
    set_test_wire(None);
    kpf_cli::node::WsTransport::forget();
    r
}

/// The transactions submitted to the node by `method`, in order.
fn submitted(st: &Rc<RefCell<Shared>>, method: &str) -> Vec<Transaction> {
    st.borrow().sent.iter().filter(|v| v["method"] == method).map(|v| kpf_protocol::tx::tx_from_rpc_json(&v["params"]["transaction"]).unwrap()).collect()
}

// ------------------------------------------------------------------------------------------- the harness (copied)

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
        let dir = std::env::temp_dir().join(format!("kpf-sort-cli-{tag}-{}", std::process::id()));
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
    fn market(&mut self, tag: &str, feed_text: &str) -> String {
        let funder = self.p("funder.key.json");
        let committee = self.p("committee.json");
        if !std::path::Path::new(&committee).exists() {
            self.build(&funder, &["committee", "create", "--daa", "30000", "--out", &committee]);
        }
        let feed = self.p(&format!("feed{tag}.txt"));
        std::fs::write(&feed, feed_text).unwrap();
        let market = self.p(&format!("market{tag}.json"));
        self.ok(&["market", "create", "--committee", &committee, "--feed", &feed, "--out", &market]);
        market
    }
    fn lib(&mut self, funder: &str, anchors: usize) -> Lib {
        let n = anchors.to_string();
        let (dir, out) = self.build(funder, &["library", "create", "--form", "bilateral", "--anchors", &n]);
        assert!(out.contains("132 scripts") && out.contains("KpfBiOut"), "{out}");
        assert!(out.contains("3 more copies of KpfBiOut"), "library create writes three more copies of the out: {out}");
        let txs: Vec<String> = out.lines().filter_map(|l| l.strip_prefix("written: ")).filter(|f| f.ends_with("-tx.json")).map(String::from).collect();
        let anchors_files = self.objs(&dir, "bilateral-anchor", 30_050);
        assert_eq!(anchors_files.len(), anchors);
        Lib { dir, genesis: txs[0].clone(), registry: txs[1].clone(), anchors: anchors_files }
    }
    fn funding_at(&mut self, kas: u64, daa: u64) -> String {
        self.n += 1;
        let txid = format!("{:064x}", 0x8f1_0000u64 + self.n as u64);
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
    fn refused(&mut self, funder: &str, args: &[&str]) -> String {
        let fund = self.funding_at(100_000, 0);
        let mut a: Vec<&str> = args.to_vec();
        a.extend(["--funder", funder, "--funding", &fund]);
        self.fail(&a)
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

fn read(f: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap()
}

const FEED: &str = "kpf feed definition v1\nquantity: example underlying\nunit: KAS per whole unit\nsources: median of three named public sources\ntime: the price at the DAA score t0, mapped to the accepting block's timestamp\nsessions: always open\n";
