//! The exit's leftovers at the command line (docs/DESIGN-EXIT-ONE.md, "As built, the exit's leftovers"), from files, with
//! no node but the Indexer's of a script (`node::set_test_wire`, as `indexer_cli.rs` runs it: no socket is opened, no node
//! is used); every transaction is verified in the script engine before its files are written.
//!
//! - `the_counterpartys_loop_signs_the_latest_partial_within_its_terms` (2.8, review IR12-7): A's close by both written
//!   partly signed goes on chain in the payload of its carrier, which a rebuild makes spend the previous partial's coin;
//!   B's loop (job close-both) signs the latest at its own reading within `--pay-bps`, says the earlier one dead, and
//!   refuses one below its terms.
//! - `a_partial_that_asks_more_of_the_participants_key_is_refused`: a partial that puts a coin of B's among its inputs,
//!   or that closes a second position of B's with the first, is refused and nothing is signed.
//! - `the_counterpartys_loop_never_signs_where_a_reserve_owes_a_gain` (`KpfBiCloseBothBehind` 7-12): on the 249 form, B
//!   behind its reserve signs at a reading where nothing is owed by a reserve, and refuses at one where its reserve owes.
//! - `a_sides_time_past_the_present_is_a_lock` (review IR12-1, point 3): `show` and the loop's alarms report a side's time
//!   more than a statement of the present writes (2,601 DAA at the reference terms), on both forms.
//! - `the_indexer_tells_tickets_live_and_dead_beside_offered_sides` (4.3): `registry sync` lists each ticket in its
//!   listing (`DIR/listing.json`) with its levels, time, fee and coins, live or dead by its side's bytes, the offered
//!   sides apart, a ticket read from the chain among them, and a locked side.
//! - `library_create_runs_the_three_copies_unless_told_not_to` (2.9, review IR14-6): four copies of each of the exit's
//!   three scripts at once; `--no-copies` prints the three commands and the loop alarms.
//! - `a_ticket_takes_an_anchor_the_node_holds` (docs/LIVE-38.md, "What the run found" 2): a ticket given a spent anchor
//!   goes through another of `--registry` the node holds; `--registry` alone finds one there.

#![allow(dead_code)]

use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::process::Command;
use std::rc::Rc;
use std::time::Duration;

use kaspa_consensus_core::tx::{Transaction, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_cli::files::ObjFile;
use kpf_cli::node::{load_reset, set_test_wire, Wire};
use kpf_protocol::bilateral::{Bilateral, BilateralObj};
use kpf_protocol::bilateral_build as tb;
use kpf_protocol::oracle_build::{OLive, OPartial};
use kpf_protocol::thin_build::{self as thb, Payer};
use kpf_protocol::tx::{KeyUtxo, MIN_FEE_RATE};
use kpf_protocol::exit::{AskNote, ExitNote};
use kpf_protocol::network::{spk_address, Network};
use serde_json::{json, Value};

const KAS: u64 = 100_000_000;

/// Two pairs of orders, A long at 10 and B short, 20 KAS each, matched into two positions of 183 bytes landed at 30,600
/// (as `exit_cli.rs`): 10 units, then 9. With the transactions, in order.
fn two_183(h: &mut H, lib: &Lib, market: &str, a: &str, b: &str, funder: &str) -> (Vec<String>, Vec<Transaction>) {
    let mut place = h.obj(&lib.dir, "script-KpfOrderPlace", 30_050);
    let mut orders = vec![];
    let mut txs = vec![];
    for (i, (who, way)) in [(a, "long"), (b, "short"), (a, "long"), (b, "short")].into_iter().enumerate() {
        let units = if i < 2 { "10" } else { "9" };
        let (d, _) = h.build(who, &["order", "place", "--lib-unchecked", "--direction", way, "--market", market, "--units", units, "--price", "10", "--margin", "20", "--dispute-period", "600", "--anchor", &lib.anchors[i], "--registry", &lib.registry, "--script", &place]);
        txs.push(tx_in(&d));
        orders.push(h.obj(&d, "bilateral-order", 30_100 + 100 * i as u64));
        place = h.obj(&d, "script-KpfOrderPlace", 30_100 + 100 * i as u64);
    }
    let mut m = h.obj(&lib.dir, "script-KpfOrderMatch", 30_050);
    let mut positions = vec![];
    for k in 0..2 {
        let (d, _) = h.build(funder, &["order", "match", "--long", &orders[2 * k], "--short", &orders[2 * k + 1], "--script", &m, "--daa", "30500"]);
        txs.push(tx_in(&d));
        positions.push(h.obj(&d, "bilateral-position", 30_600));
        m = h.obj(&d, "script-KpfOrderMatch", 30_600);
    }
    (positions, txs)
}

/// B's reserve facing A: B behind it short 10 at 10, A long in the position with 20 KAS (as `exit_cli.rs`).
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

/// A feed log of one reading at `tick`, and its `--feed-log` argument.
fn feed(h: &H, market: &str, name: &str, tick: u64, p: f64) -> String {
    let f = h.p(name);
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
    std::fs::write(&f, format!("{}\n", json!({"tick": tick, "t": ms - 1_000, "p": p}))).unwrap();
    format!("{market}={f}")
}

/// The partial `--ask-counterparty` wrote in `dir`.
fn partial_in(dir: &str) -> String {
    std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).find(|p| p.file_name().unwrap().to_string_lossy().starts_with("exit-ask-")).expect("the partial").display().to_string()
}

/// The transaction `txid` of the folder `dir` (its `-tx.json` file).
fn tx_of(dir: &str, txid: &str) -> Transaction {
    let v = read(&format!("{dir}/{}-tx.json", &txid[..8]));
    kpf_protocol::tx::tx_from_rpc_json(&v["transaction"]).unwrap()
}

fn outpoint(c: &Value) -> (String, u64) {
    (c["txid"].as_str().unwrap().to_string(), c["index"].as_u64().unwrap())
}

/// A close by both, asked of B by A's tool and carried on chain, signed by B's loop within its terms; the earlier
/// partial dead once the rebuild's carrier spent its coin; one below B's terms not signed.
#[test]
fn the_counterpartys_loop_signs_the_latest_partial_within_its_terms() {
    let mut h = H::new("rest-both");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12, &[]);
    let (ps, _) = two_183(&mut h, &lib, &market, &a, &b, &funder);
    let both = h.obj(&lib.dir, "script-KpfBiCloseBoth", 30_050);
    let od = h.p("asks");
    let ask = |h: &mut H, price: &str| -> String {
        let fund = h.funding_at(1_000, 0);
        h.ok(&["position", "exit", "--position", &ps[0], "--side", "a", "--ask-counterparty", "--price", price, "--script", &both, "--funder", &a, "--funding", &fund, "--out-dir", &od])
    };
    // A's first partial, at A's reading of 10.2: a coin split for it, and the carrier that brings it on chain.
    let out = ask(&mut h, "10.2");
    assert!(out.contains("== position exit --ask-counterparty: a coin for the partial") && out.contains("== position exit --ask-counterparty: the partial carried in the payload") && out.contains("THE CARRIER") && out.contains("0.051 KAS more (5 basis points") && !out.contains("the previous partial"), "{out}");
    let f = partial_in(&od);
    let v1 = read(&f);
    // (The carrier's payload is the partial, whole: what the counterparty's loop reads from the chain.)
    let carrier = tx_of(&format!("{od}/dry-run"), v1["carrier"].as_str().unwrap());
    let note = AskNote::of_payload(&carrier.payload).expect("the partial in the carrier's payload");
    let cfile = read(&format!("{od}/dry-run/{}-tx.json", &v1["carrier"].as_str().unwrap()[..8]));
    println!("measured (183): the payload {} bytes, the carrier {} bytes, its fee {} sompi", carrier.payload.len(), kpf_protocol::tx::rpc_json(&carrier).to_string().len(), cfile["fee"]);
    let part: kpf_protocol::oracle_build::OPartial = serde_json::from_value(v1["partial"].clone()).unwrap();
    assert_eq!(note.part.tx.id(), part.tx.id(), "the payload holds the partial A signed");
    let BilateralObj::Position(x) = obj_of(&ps[0]) else { panic!("a position") };
    assert_eq!((note.position, note.counterparty), (x.hash(), x.b_key));
    assert!(!carrier.inputs.iter().any(|i| (i.previous_outpoint.transaction_id.to_string(), i.previous_outpoint.index as u64) == outpoint(&v1["coin"])), "the carrier does not spend the coin of the partial it carries");
    // B's loop holds the partial as it reads it from the chain.
    let wb = h.p("loop-b");
    std::fs::create_dir_all(&wb).unwrap();
    into(&wb, &ps[0], 30_600);
    let pid = name_of(&f)["exit-ask-".len().."exit-ask-".len() + 16].to_string();
    let p1 = format!("{wb}/exit-ask-{pid}-first.json");
    std::fs::copy(&f, &p1).unwrap();
    // A's rebuild, at 10.1: its carrier spends the first partial's coin; it is funded by the coin the first carrier wrote.
    let out = ask(&mut h, "10.1");
    assert!(out.contains("== position exit --ask-counterparty: the previous partial's coin spent, the new partial carried in the payload") && !out.contains("a coin for the partial"), "{out}");
    let v2 = read(&f);
    assert_eq!(v2["coin"], v1["next"], "the new partial is funded by the coin the first carrier wrote");
    assert!(v2["carrier_spends"].as_array().unwrap().iter().any(|c| outpoint(c) == outpoint(&v1["coin"])), "the rebuild's carrier spends the first partial's coin: {v2}");
    let p2 = format!("{wb}/exit-ask-{pid}-second.json");
    std::fs::copy(&f, &p2).unwrap();
    let coins = h.funding_at(1_000, 30_000);
    let run = |h: &H, feed_arg: &str, more: &[&str]| -> String {
        let mut args = vec!["executor", "run", "--dir", &wb, "--keys", &b, "--key", &b, "--scripts", &lib.dir, "--daa", "31120", "--rounds", "1", "--funder", &funder, "--funding", &coins, "--out-dir", &wb, "--feed-log", feed_arg, "--jobs", "close-both"];
        args.extend_from_slice(more);
        h.ok(&args)
    };
    // At B's reading of 10.1: its due 19 KAS and 5 basis points of 101 KAS more, 19.0505; the latest pays that.
    let at_10_1 = feed(&h, &market, "feed-10-1.log", 31_100, 10.1);
    let out = run(&h, &at_10_1, &[]);
    assert!(out.lines().any(|l| l.starts_with("close-both: the partial ") && l.contains(&name_of(&p1)) && l.contains("is dead: its coin was spent by the carrier of a later one")), "{out}");
    assert!(out.lines().any(|l| l.starts_with("close-both: the partial ") && l.contains(&name_of(&p2))) && out.contains("it pays you 19.0505 KAS; at your reading (10.1 KAS, DAA 31100) your due is 19 KAS and your terms 5 basis points of the notional more (0.0505 KAS): signed last (`key sign`"), "{out}");
    assert!(out.contains("== key sign") && out.contains("not submitted"), "the whole transaction runs in the engine: {out}");
    // Its terms are its own: 6 basis points is more than the partial brings.
    let out = run(&h, &at_10_1, &["--pay-bps", "6"]);
    assert!(out.contains("is NOT signed") && out.contains("below your terms (--pay-bps)") && !out.contains("== key sign"), "{out}");
    // At B's reading of 10.05 its due is 19.5 KAS: the partial is below it.
    let at_10_05 = feed(&h, &market, "feed-10-05.log", 31_100, 10.05);
    let out = run(&h, &at_10_05, &[]);
    assert!(out.contains("is NOT signed: it pays you 19.0505 KAS; at your reading (10.05 KAS, DAA 31100) your due is 19.5 KAS") && !out.contains("== key sign"), "{out}");
    // A delegate holds no key of B's: the job is not its.
    let (ok, _, err) = h.run(&["executor", "run", "--dir", &wb, "--watch-for", &b, "--scripts", &lib.dir, "--daa", "31120", "--rounds", "1", "--funder", &funder, "--funding", &coins, "--out-dir", &wb, "--feed-log", &at_10_1, "--jobs", "close-both"]);
    assert!(!ok && err.contains("signs a close by both"), "{err}");
}

/// The job close-both bounds what the participant's key signs (the coordinator's finding on the first build). (a) A's
/// partial puts a coin of B's among its inputs, left to B's key, and sends it to A's change while it pays B its due and
/// the terms out of the position: refused, nothing signed. (b) A's two honest partials, of two positions between A and B,
/// spliced into one transaction whose payouts to B sum both: refused, nothing signed.
#[test]
fn a_partial_that_asks_more_of_the_participants_key_is_refused() {
    let mut h = H::new("rest-both-more");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12, &[]);
    let (ps, _) = two_183(&mut h, &lib, &market, &a, &b, &funder);
    let both = h.obj(&lib.dir, "script-KpfBiCloseBoth", 30_050);
    let BilateralObj::Position(x) = obj_of(&ps[0]) else { panic!("a position") };
    let lib_id = kpf_protocol::error::hex32(read(&ps[0])["library"].as_str().unwrap()).unwrap();
    let live_of = |f: &str| {
        let o = ObjFile::load(f).unwrap();
        (o.amount, Some(o.covenant_id), o.op, o.daa.unwrap_or(0))
    };
    let (value, id, op, daa) = live_of(&ps[0]);
    let pos = OLive { s: x.clone(), value, id, op, daa };
    let (value, id, op, daa) = live_of(&both);
    let script = OLive { s: "KpfBiCloseBoth", value, id, op, daa };
    let coin = |key: [u8; 32], n: u8, kas: u64| KeyUtxo { outpoint: TransactionOutpoint { transaction_id: Hash::from_bytes([n; 32]), index: 0 }, amount: kas * KAS, daa: 30_000, key };
    let wb = h.p("loop-b");
    std::fs::create_dir_all(&wb).unwrap();
    into(&wb, &ps[0], 30_600);
    into(&wb, &ps[1], 30_600);
    let partial_file = |name: &str, part: &OPartial, coin: &KeyUtxo| {
        let v = json!({"format": "kpf-two-partial/1", "title": "position exit --ask-counterparty", "network": "testnet-10", "library": kpf_protocol::error::to_hex(&lib_id), "partial": serde_json::to_value(part).unwrap(), "states": [kpf_protocol::error::to_hex(&BilateralObj::Position(x.clone()).encode())], "coin": {"txid": coin.outpoint.transaction_id.to_string(), "index": coin.outpoint.index}, "carrier_spends": [], "position": kpf_protocol::error::to_hex(&x.hash()), "counterparty": kpf_protocol::error::to_hex(&x.b_key)});
        let f = format!("{wb}/exit-ask-{name}.json");
        std::fs::write(&f, serde_json::to_string_pretty(&v).unwrap()).unwrap();
        f
    };
    let coins = h.funding_at(1_000, 30_000);
    let at_10_1 = feed(&h, &market, "feed-10-1.log", 31_100, 10.1);
    let run = |h: &H, feed_arg: &str| h.ok(&["executor", "run", "--dir", &wb, "--keys", &b, "--key", &b, "--scripts", &lib.dir, "--daa", "31120", "--rounds", "1", "--funder", &funder, "--funding", &coins, "--out-dir", &wb, "--feed-log", feed_arg, "--jobs", "close-both"]);
    // (a) B's coin of 100 KAS among the inputs, left to B's key, its coins to A's change; B paid 19.0505 KAS, its due at
    // 10.1 and the terms, out of the position.
    let funds = vec![coin(x.a_key, 0xa1, 1), coin(x.b_key, 0xb1, 100)];
    let keys = kpf_cli::keys::keyset(&[a.as_str()]).unwrap();
    let to_b = 1_905_050_000;
    let (part, _) = thb::sign_apart(
        &|f| {
            let sw = OLive { s: Bilateral { a_key: f(pos.s.a_key), b_key: f(pos.s.b_key), ..pos.s.clone() }, ..pos.clone() };
            tb::bilateral_close_both(&lib_id, &sw, &script, x.pot() - to_b, to_b, Payer { funds: &thb::swap_funds(&funds, f), change_to: f(x.a_key), rate: MIN_FEE_RATE })
        },
        &keys,
    )
    .unwrap();
    assert!(part.open.iter().any(|(_, k)| *k == x.b_key), "B's coin is left to B's key");
    let fa = partial_file("coin", &part, &funds[0]);
    let out = run(&h, &at_10_1);
    assert!(out.lines().any(|l| l.contains(&name_of(&fa)) && l.contains("is NOT signed: it asks your key to sign a plain coin")) && !out.contains("== key sign"), "{out}");
    std::fs::remove_file(&fa).unwrap();
    // (b) Two honest partials of A's, of the two positions, at 10.2 (B paid 18.051 and 18.2459 KAS), spliced into one.
    let mut parts = vec![];
    for (k, pf) in ps.iter().enumerate() {
        let od = h.p(&format!("asks{k}"));
        let fund = h.funding_at(1_000, 0);
        h.ok(&["position", "exit", "--position", pf, "--side", "a", "--ask-counterparty", "--price", "10.2", "--script", &both, "--funder", &a, "--funding", &fund, "--out-dir", &od]);
        let part: OPartial = serde_json::from_value(read(&partial_in(&od))["partial"].clone()).unwrap();
        parts.push(part);
    }
    let (p, q) = (&parts[0], &parts[1]);
    let n = p.tx.inputs.len();
    let mut tx = p.tx.clone();
    tx.inputs.extend(q.tx.inputs.iter().cloned());
    tx.outputs.extend(q.tx.outputs.iter().cloned());
    tx.finalize();
    let spliced = OPartial {
        tx,
        entries: [p.entries.clone(), q.entries.clone()].concat(),
        open: vec![],
        input_labels: [p.input_labels.clone(), q.input_labels.clone()].concat(),
        output_labels: [p.output_labels.clone(), q.output_labels.clone()].concat(),
        created: vec![],
        open_sigs: [p.open_sigs.clone(), q.open_sigs.iter().map(|(i, at, k)| (i + n, *at, *k)).collect()].concat(),
    };
    let paid: u64 = spliced.tx.outputs.iter().filter(|o| kpf_protocol::tx::p2pk_key(&o.script_public_key) == Some(x.b_key)).map(|o| o.value).sum();
    assert!(paid > 3_600_000_000, "the payouts to B of both positions, against one position's due of 19 KAS: {paid}");
    let fb = partial_file("two", &spliced, &funds[0]);
    let out = run(&h, &at_10_1);
    assert!(out.lines().any(|l| l.contains(&name_of(&fb)) && l.contains("is NOT signed: its input") && l.contains("is neither this position, a copy of KpfBiCloseBoth, nor a coin of the user's")) && !out.contains("== key sign"), "{out}");
    // (The honest partial of the first position alone is still signed, at B's reading of 10.2: its due 18 KAS and
    // 0.051 more.)
    let fc = partial_file("one", p, &funds[0]);
    std::fs::remove_file(&fb).unwrap();
    let out = run(&h, &feed(&h, &market, "feed-10-2.log", 31_100, 10.2));
    assert!(out.lines().any(|l| l.contains(&name_of(&fc)) && l.contains("signed last")) && out.contains("== key sign"), "{out}");
}

/// On the 249 form, B behind its reserve: A's partial at 10 (no reserve owes) signed by B's loop at its reading of 10;
/// at its reading of 12 B's reserve would owe A a gain, and the job signs nothing (`KpfBiCloseBothBehind` 7-12).
#[test]
fn the_counterpartys_loop_never_signs_where_a_reserve_owes_a_gain() {
    let mut h = H::new("rest-both-249");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12, &[]);
    let (pos, _) = facing(&mut h, &lib, &market, &b, &a, &funder, "300");
    let both = h.obj(&lib.dir, "script-KpfBiCloseBothBehind", 30_050);
    let od = h.p("asks");
    let fund = h.funding_at(1_000, 0);
    let out = h.ok(&["position", "exit", "--position", &pos, "--side", "a", "--ask-counterparty", "--price", "10", "--script", &both, "--funder", &a, "--funding", &fund, "--out-dir", &od]);
    assert!(out.contains("partly signed") && out.contains("THE CARRIER"), "{out}");
    let v = read(&partial_in(&od));
    let carrier = tx_of(&format!("{od}/dry-run"), v["carrier"].as_str().unwrap());
    let cfile = read(&format!("{od}/dry-run/{}-tx.json", &v["carrier"].as_str().unwrap()[..8]));
    println!("measured (249): the payload {} bytes, its fee {} sompi", carrier.payload.len(), cfile["fee"]);
    assert!(AskNote::of_payload(&carrier.payload).is_some_and(|n| n.states.len() == 2), "the position and the note it writes");
    let wb = h.p("loop-b");
    std::fs::create_dir_all(&wb).unwrap();
    into(&wb, &pos, 30_900);
    std::fs::copy(partial_in(&od), format!("{wb}/exit-ask-249.json")).unwrap();
    let coins = h.funding_at(1_000, 30_000);
    let run = |h: &H, feed_arg: &str| -> String { h.ok(&["executor", "run", "--dir", &wb, "--keys", &b, "--key", &b, "--scripts", &lib.dir, "--daa", "31120", "--rounds", "1", "--funder", &funder, "--funding", &coins, "--out-dir", &wb, "--feed-log", feed_arg, "--jobs", "close-both"]) };
    let out = run(&h, &feed(&h, &market, "feed-10.log", 31_100, 10.0));
    assert!(out.contains("signed last (`key sign`") && out.contains("== key sign"), "at 10 no reserve owes: {out}");
    let out = run(&h, &feed(&h, &market, "feed-12.log", 31_100, 12.0));
    assert!(out.contains("is NOT signed: at your reading the reserve behind side B would owe") && out.contains("a close by both asks a reserve nothing (KpfBiCloseBothBehind 7-12)") && !out.contains("== key sign"), "{out}");
}

/// A position's side time written ahead (as a statement dated ahead of the present writes it on a library written
/// before the live t0 fix): reported as a lock by `show` and by the loop's alarms, on 183 and on 249.
#[test]
fn a_sides_time_past_the_present_is_a_lock() {
    let mut h = H::new("rest-lock");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12, &[]);
    let (ps, _) = two_183(&mut h, &lib, &market, &a, &b, &funder);
    let w = h.p("loop-a");
    std::fs::create_dir_all(&w).unwrap();
    // (A statement of t0 = 100,000 by A writes A's time 102,601: at the present of 31,000 that is 71,601 DAA ahead.)
    let locked = lock_written(&w, &ps[1], "locked-183", 1, 102_601);
    let out = h.ok(&["show", "--object", &locked, "--daa", "31000"]);
    assert!(out.contains("LOCK: side A's time is DAA 102601, 71601 DAA past the present (DAA 31000), more than the 2601 a statement of the present writes") && out.contains("until DAA 102601") && out.contains("a close by both still ends the position"), "{out}");
    let out = h.ok(&["show", "--object", &locked, "--daa", "100000"]);
    assert!(!out.contains("LOCK:"), "within 2,601 DAA of the present a time is no lock: {out}");
    let out = h.ok(&["show", "--object", &locked]);
    assert!(!out.contains("LOCK:") && out.contains("give --daa NOW or --node URL"), "{out}");
    let coins = h.funding_at(1_000, 30_000);
    let out = h.ok(&["executor", "run", "--dir", &w, "--keys", &a, "--key", &a, "--scripts", &lib.dir, "--daa", "31000", "--rounds", "1", "--funder", &funder, "--funding", &coins, "--out-dir", &w, "--jobs", "keep"]);
    assert!(out.lines().any(|l| l.starts_with("ALARM: ") && l.contains(&name_of(&locked)) && l.contains("LOCK: side A's time is DAA 102601")), "{out}");
    // 249: B's side behind its reserve, its time ahead.
    let (pos, _) = facing(&mut h, &lib, &market, &b, &a, &funder, "300");
    let locked = lock_written(&w, &pos, "locked-249", 2, 202_601);
    let out = h.ok(&["show", "--object", &locked, "--daa", "31000"]);
    assert!(out.contains("side B's time DAA 202601") && out.contains("LOCK: side B's time is DAA 202601, 171601 DAA past the present"), "{out}");
    let out = h.ok(&["executor", "run", "--dir", &w, "--keys", &b, "--key", &b, "--scripts", &lib.dir, "--daa", "31000", "--rounds", "1", "--funder", &funder, "--funding", &coins, "--out-dir", &w, "--jobs", "keep"]);
    assert!(out.lines().any(|l| l.starts_with("ALARM: ") && l.contains("LOCK: side B's time is DAA 202601")), "{out}");
}

/// The position of the file `f` with the time of `side` written as `t`, its file written in `dir` as `name` (its state and
/// its script's state together, as a reader holds them).
fn lock_written(dir: &str, f: &str, name: &str, side: i64, t: i64) -> String {
    let mut v = read(f);
    let lib = kpf_protocol::error::hex32(v["library"].as_str().unwrap()).unwrap();
    let o = match obj_of(f) {
        BilateralObj::Position(mut x) => {
            if side == 1 {
                x.a_cooldown = t;
            } else {
                x.b_cooldown = t;
            }
            BilateralObj::Position(x)
        }
        BilateralObj::Either(kpf_protocol::either::EitherObj::Position(mut p)) => {
            if side == 1 {
                p.x.a_cooldown = t;
            } else {
                p.x.b_cooldown = t;
            }
            BilateralObj::Either(kpf_protocol::either::EitherObj::Position(p))
        }
        _ => panic!("a position"),
    };
    let redeem = kpf_protocol::thin_artifacts::kit().object(&lib, &o.hash());
    v["bilateral"] = json!(kpf_protocol::error::to_hex(&o.encode()));
    v["redeem"] = json!(kpf_protocol::error::to_hex(&redeem));
    v["address"] = json!(kpf_protocol::network::p2sh_address(&redeem, Network::Testnet10));
    let p = format!("{dir}/{name}-bilateral-position.json");
    std::fs::write(&p, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    p
}

/// `registry sync` (the Indexer) of a folder that holds, from the files of the commands that made them: two positions,
/// A's ticket on the second (live), A's ticket on the first, whose side C took (dead), B's offered side of the second,
/// and a position whose side B's time is ahead (a lock). Then a chain block with B's ticket on the second position,
/// read from the chain and named a ticket in the Indexer's line.
#[test]
fn the_indexer_tells_tickets_live_and_dead_beside_offered_sides() {
    let mut h = H::new("rest-idx");
    let (funder, a, b, c) = (h.key("funder"), h.key("a"), h.key("b"), h.key("c"));
    let genesis_c = h.p("committee.json");
    let (cd, _) = h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &genesis_c]);
    let empty = h.obj(&cd, "committee", 30_000);
    let m0 = h.key("member0");
    let (cd, _) = h.build(&funder, &["member", "join", "--committee", &empty, "--genesis", &genesis_c, "--member", "0", "--amount", "5000", "--owner", &m0]);
    let staked = h.obj(&cd, "committee", 30_010);
    let feed_def = h.p("feed.txt");
    std::fs::write(&feed_def, FEED).unwrap();
    let market = h.p("market.json");
    h.ok(&["market", "create", "--committee", &genesis_c, "--feed", &feed_def, "--out", &market]);
    // (The copies of the exit's scripts are not on this test's node: the library is written without them.)
    let lib = h.lib(&funder, 12, &["--no-copies"]);
    let (ps, mut txs) = two_183(&mut h, &lib, &market, &a, &b, &funder);
    let mut place = h.obj(&lib.dir, "script-KpfOfferPlaceBilateral", 30_050);
    let step = |h: &mut H, who: &str, args: &[&str], kind: &str, place: &mut String, txs: &mut Vec<Transaction>| -> String {
        let mut v: Vec<&str> = args.to_vec();
        v.extend(["--script", place.as_str()]);
        let (d, _) = h.build(who, &v);
        txs.push(tx_in(&d));
        *place = h.obj(&d, "script-KpfOfferPlaceBilateral", 31_010);
        h.obj(&d, kind, 31_010)
    };
    let live = step(&mut h, &a, &["position", "exit", "--position", &ps[1], "--side", "a", "--stop", "9.6", "--daa", "31000", "--anchor", &lib.anchors[7], "--registry", &lib.registry], "offered-side", &mut place, &mut txs);
    let dead = step(&mut h, &a, &["position", "exit", "--position", &ps[0], "--side", "a", "--stop", "9.4", "--take", "11", "--daa", "31000", "--anchor", &lib.anchors[8], "--registry", &lib.registry], "offered-side", &mut place, &mut txs);
    let offered = step(&mut h, &a, &["offer", "place", "--position", &ps[0], "--price", "3", "--daa", "31000", "--anchor", &lib.anchors[9], "--registry", &lib.registry], "offered-side", &mut place, &mut txs);
    let (d, _) = h.build(&c, &["offer", "take", "--lib-unchecked", "--registry-unchecked", "--offer", &offered, "--position", &ps[0], "--committee", &staked, "--script", &h.obj(&lib.dir, "script-KpfOfferTakeBilateral", 30_050), "--price", "10", "--delta", "20"]);
    txs.push(tx_in(&d));
    let taken = h.obj(&d, "bilateral-position", 31_020);
    let standing_b = step(&mut h, &b, &["offer", "place", "--position", &ps[1], "--price", "2", "--daa", "31000", "--anchor", &lib.anchors[10], "--registry", &lib.registry], "offered-side", &mut place, &mut txs);
    // The Indexer's folder before its first reading: the files of what stands.
    let d2 = h.p("registry");
    std::fs::create_dir_all(&d2).unwrap();
    let (p2, live, dead, standing_b, taken) = (into(&d2, &ps[1], 30_600), into(&d2, &live, 31_010), into(&d2, &dead, 31_010), into(&d2, &standing_b, 31_010), into(&d2, &taken, 31_020));
    // (A position whose side B's time is ahead: its own outpoint, listed at the node.)
    let locked = lock_written(&d2, &ps[1], "locked", 2, 102_601);
    let mut lv = read(&locked);
    lv["outpoint"] = json!({"transactionId": format!("{:064x}", 0x10c_u64), "index": 0});
    std::fs::write(&locked, serde_json::to_string_pretty(&lv).unwrap()).unwrap();
    let genesis_txs: Vec<(Transaction, u64)> = [&lib.genesis, &lib.registry].iter().map(|f| (kpf_protocol::tx::tx_from_rpc_json(&read(f)["transaction"]).unwrap(), 30_050)).collect();
    let mut all = genesis_txs.clone();
    all.extend(txs.iter().map(|t| (t.clone(), 31_010)));
    let mut outputs = standing(&all);
    let lock_spk = kpf_protocol::thin_build::hash_spk(&kpf_protocol::error::hex32(lv["library"].as_str().unwrap()).unwrap(), &obj_of(&locked).hash());
    let lock_at = spk_address(&lock_spk, Network::Testnet10).unwrap();
    outputs.entry(lock_at.clone()).or_default().push(json!({"address": lock_at, "outpoint": lv["outpoint"], "utxoEntry": {"amount": lv["amount"], "blockDaaScore": 30_600, "covenantId": lv["covenantId"], "scriptPublicKey": kpf_protocol::tx::spk_hex(&lock_spk)}}));
    let st = Rc::new(RefCell::new(Shared { daa: 31_100, end: 31_110, sink: "c0".into(), outputs: outputs.clone(), chain: BTreeMap::new(), blocks: BTreeMap::new() }));
    let sync: Vec<String> = ["registry", "sync", "--dir", &d2, "--lib", &lib.genesis, "--registry", &lib.registry, "--node", "ws://fake:1"].iter().map(|s| s.to_string()).collect();
    run_args(sync.clone(), st.clone()).unwrap();
    let l = read(&format!("{d2}/listing.json"));
    let tickets = l["tickets"].as_array().unwrap();
    let t_of = |f: &str| tickets.iter().find(|t| t["file"] == name_of(f)).cloned().unwrap_or_else(|| panic!("{f} is not listed as a ticket: {l}"));
    let t = t_of(&live);
    assert_eq!((t["state"].as_str(), t["on"].as_str(), t["side"].as_str()), (Some("live"), Some(name_of(&p2).as_str()), Some("A")), "{t}");
    assert_eq!((t["low"].as_i64(), t["low_fires_at"].as_i64(), t["high"].as_i64(), t["after"].as_i64(), t["fee"].as_i64(), t["coins"].as_i64()), (Some(960_000_000), Some(957_600_000), Some(0), Some(0), Some(20_000_000), Some(100_000_000)), "{t}");
    let t = t_of(&dead);
    assert_eq!((t["state"].as_str(), t["low"].as_i64(), t["high"].as_i64()), (Some("dead"), Some(940_000_000), Some(1_100_000_000)), "A's side of the first position is C's now: {t}");
    assert_eq!(tickets.len(), 2, "an offered side is no ticket: {l}");
    assert!(!tickets.iter().any(|t| t["file"] == name_of(&standing_b) || t["file"] == name_of(&taken)), "{l}");
    assert_eq!(l["offered_sides"].as_u64(), Some(1), "B's offered side: {l}");
    let locks = l["locks"].as_array().unwrap();
    assert!(locks.len() == 1 && locks[0]["file"] == name_of(&locked) && locks[0]["side"] == "B" && locks[0]["time"] == 102_601 && locks[0]["line"].as_str().unwrap().contains("71501 DAA past the present (DAA 31100)"), "{l}");
    // B's ticket on the second position, read from the chain (`c1`), listed live.
    let tb = step(&mut h, &b, &["position", "exit", "--position", &ps[1], "--side", "b", "--stop", "10.4", "--daa", "31000", "--anchor", &lib.anchors[11], "--registry", &lib.registry], "offered-side", &mut place, &mut txs);
    let btx = txs.last().unwrap().clone();
    all.push((btx.clone(), 31_200));
    let mut outputs2 = standing(&all);
    outputs2.entry(lock_at.clone()).or_default().extend(outputs[&lock_at].iter().filter(|e| e["outpoint"] == lv["outpoint"]).cloned());
    let mut blocks = BTreeMap::new();
    block(&mut blocks, "c1", 31_200, &[btx.clone()]);
    let st = Rc::new(RefCell::new(Shared { daa: 31_300, end: 31_310, sink: "c1".into(), outputs: outputs2, chain: [("c0".to_string(), answer(&[("c1", std::slice::from_ref(&btx))], &[]))].into_iter().collect(), blocks }));
    run_args(sync, st).unwrap();
    let l = read(&format!("{d2}/listing.json"));
    let tickets = l["tickets"].as_array().unwrap();
    assert_eq!(tickets.len(), 3, "{l}");
    assert!(tickets.iter().any(|t| t["file"] == name_of(&tb) && t["state"] == "live" && t["side"] == "B" && t["high"] == 1_040_000_000), "B's ticket read from the chain, live: {l}");
    assert!(std::fs::read_dir(&d2).unwrap().any(|e| e.unwrap().file_name().to_string_lossy().starts_with(&btx.id().to_string()[..8])), "its file written by the Indexer");
}

/// `library create` runs the `library copy` transactions after the registry (twenty-one since the split,
/// docs/DESIGN-SPLIT.md: `EXIT_COPIES` and the sort's out): five files of each of those scripts (the genesis' copy, the same written again beside the three, and the three), the registry still the second
/// transaction written; the loop has no alarm of copies. `--no-copies` prints the commands and writes none.
#[test]
fn library_create_runs_the_three_copies_unless_told_not_to() {
    let mut h = H::new("rest-copies");
    let funder = h.key("funder");
    let (dir, out) = h.build(&funder, &["library", "create", "--form", "bilateral", "--anchors", "2"]);
    for name in kpf_protocol::bilateral_build::EXIT_COPIES.into_iter().chain(kpf_protocol::bilateral_build::SORT_COPIES) {
        assert!(out.contains(&format!("== library create --form bilateral: three more copies of {name} (KpfLibCopy)")), "{name}: {out}");
        assert_eq!(h.objs(&dir, &format!("script-{name}"), 30_050).len(), 5, "{name}: the genesis' copy, it again, and three");
    }
    assert!(out.contains("THE EXIT'S COPIES: three more of each") && !out.contains("kpf library copy --lib GENESIS-tx.json --copy"), "{out}");
    let txs: Vec<&str> = out.lines().filter_map(|l| l.strip_prefix("written: ")).filter(|f| f.ends_with("-tx.json")).collect();
    assert_eq!(txs.len(), 26, "the genesis, the registry and the twenty-four copies: {txs:?}");
    let checked = h.ok(&["library", "check", "--lib", txs[0], "--registry", txs[1]]);
    assert!(checked.contains("its genesis writes bilateral anchors of this library"), "the registry is still the second: {checked}");
    let w = h.p("loop");
    std::fs::create_dir_all(&w).unwrap();
    let coins = h.funding_at(1_000, 30_000);
    let a = h.key("a");
    let loop_out = |h: &H, scripts: &str| h.ok(&["executor", "run", "--dir", &w, "--keys", &a, "--key", &a, "--scripts", scripts, "--daa", "31120", "--rounds", "1", "--funder", &funder, "--funding", &coins, "--out-dir", &w, "--jobs", "exits"]);
    let out = loop_out(&h, &dir);
    assert!(!out.contains("fewer than 4 copies"), "{out}");
    // --no-copies: the three commands, no copy written, and the loop's alarm.
    let (dir, out) = h.build(&funder, &["library", "create", "--form", "bilateral", "--anchors", "2", "--no-copies"]);
    for name in kpf_protocol::bilateral_build::EXIT_COPIES.into_iter().chain(kpf_protocol::bilateral_build::SORT_COPIES) {
        assert!(out.contains(&format!("kpf library copy --lib GENESIS-tx.json --copy {name} --count 3")) && !out.contains("three more copies of"), "{name}: {out}");
        assert_eq!(h.objs(&dir, &format!("script-{name}"), 30_050).len(), 1);
    }
    let out = loop_out(&h, &dir);
    let short = kpf_protocol::bilateral_build::EXIT_COPIES.map(|n| format!("{n} (1)")).join(", ");
    assert!(out.contains(&format!("ALARM: the library has fewer than 4 copies of {short}")), "{out}");
}

/// docs/LIVE-38.md, "What the run found" 2: a ticket given an anchor another transaction spent (A's first order went
/// through the registry's first) is placed through another anchor of `--registry` that the node holds, in place of a
/// refusal at the node's read; with `--registry` and no `--anchor`, through one the node holds; an anchor the node holds
/// is taken as given; with `--registry-unchecked` the spent anchor is refused, naming `--registry`.
#[test]
fn a_ticket_takes_an_anchor_the_node_holds() {
    let mut h = H::new("rest-anchor");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12, &["--no-copies"]);
    let (ps, txs) = two_183(&mut h, &lib, &market, &a, &b, &funder);
    let mut all: Vec<(Transaction, u64)> = [&lib.genesis, &lib.registry].iter().map(|f| (kpf_protocol::tx::tx_from_rpc_json(&read(f)["transaction"]).unwrap(), 30_050)).collect();
    all.extend(txs.iter().map(|t| (t.clone(), 30_600)));
    let outputs = standing(&all);
    let op = |o: &TransactionOutpoint| format!("{}:{}", o.transaction_id, o.index);
    let first = ObjFile::load(&lib.anchors[0]).unwrap();
    let spent = op(&first.op);
    let at = kpf_protocol::network::p2sh_address(&first.redeem, Network::Testnet10);
    let held: Vec<String> = outputs[&at].iter().map(|e| format!("{}:{}", e["outpoint"]["transactionId"].as_str().unwrap(), e["outpoint"]["index"])).collect();
    assert!(held.len() >= 12 && !held.contains(&spent), "the first anchor is spent, twelve stand: {held:?}");
    let place = h.obj(&lib.dir, "script-KpfOfferPlaceBilateral", 30_050);
    let coins = h.funding_at(1_000, 30_000);
    let st = || Rc::new(RefCell::new(Shared { daa: 31_000, end: 31_010, sink: "c0".into(), outputs: outputs.clone(), chain: BTreeMap::new(), blocks: BTreeMap::new() }));
    let exit = |out: &str, more: &[&str]| -> Vec<String> {
        let mut v: Vec<String> = ["position", "exit", "--position", &ps[0], "--side", "a", "--stop", "9.6", "--daa", "31000", "--script", &place, "--node", "ws://fake:1", "--funder", &a, "--funding", &coins, "--out-dir", out].iter().map(|s| s.to_string()).collect();
        v.extend(more.iter().map(|s| s.to_string()));
        v
    };
    // The anchor a ticket's transaction spends: one the node holds, never the spent one.
    let through = |out: &str| -> String {
        let t = tx_in(&format!("{out}/dry-run"));
        let ins: Vec<String> = t.inputs.iter().map(|i| op(&i.previous_outpoint)).collect();
        let anchors: Vec<&String> = ins.iter().filter(|i| held.contains(i)).collect();
        assert!(!ins.contains(&spent) && anchors.len() == 1, "{ins:?}");
        anchors[0].clone()
    };
    // The spent anchor and the registry: another anchor of the registry.
    let out = h.p("spent");
    run_args(exit(&out, &["--anchor", &lib.anchors[0], "--registry", &lib.registry]), st()).unwrap();
    through(&out);
    assert!(!h.objs(&format!("{out}/dry-run"), "offered-side", 31_010).is_empty(), "the ticket is written");
    // The registry alone: an anchor the node holds.
    let out = h.p("registry");
    run_args(exit(&out, &["--registry", &lib.registry]), st()).unwrap();
    through(&out);
    // An anchor the node holds: that one, as before.
    let out = h.p("given");
    run_args(exit(&out, &["--anchor", &lib.anchors[7], "--registry", &lib.registry]), st()).unwrap();
    assert_eq!(through(&out), op(&ObjFile::load(&lib.anchors[7]).unwrap().op));
    // The spent anchor with the registry not checked: refused, naming --registry.
    let err = run_args(exit(&h.p("unchecked"), &["--anchor", &lib.anchors[0], "--registry-unchecked"]), st()).unwrap_err();
    assert!(err.contains(&format!("({spent}) is not at the node")) && err.contains("Give --registry REGISTRY-tx.json in place of --registry-unchecked"), "{err}");
}

// ------------------------------------------------------------------------------------------- the Indexer's node

/// The node: its DAA score goes up by one each time it is waited on, to `end`; it answers the outputs of a table by
/// address, the chain by the block asked from, and its blocks (as `indexer_cli.rs`).
struct Shared {
    daa: u64,
    end: u64,
    sink: String,
    outputs: BTreeMap<String, Vec<Value>>,
    chain: BTreeMap<String, Value>,
    blocks: BTreeMap<String, Value>,
}

struct FakeNode {
    st: Rc<RefCell<Shared>>,
    incoming: VecDeque<String>,
}

impl Wire for FakeNode {
    fn send(&mut self, text: &str) -> Result<(), String> {
        let v: Value = serde_json::from_str(text).unwrap();
        let st = self.st.borrow();
        let p = match v["method"].as_str().unwrap() {
            "getBlockDagInfo" => json!({"network": "testnet-10", "virtualDaaScore": st.daa, "sink": st.sink}),
            "getSinkBlueScore" => json!({"blueScore": st.daa}),
            "getUtxosByAddresses" => {
                let mut entries = vec![];
                for a in v["params"]["addresses"].as_array().unwrap() {
                    entries.extend(st.outputs.get(a.as_str().unwrap()).cloned().unwrap_or_default());
                }
                json!({ "entries": entries })
            }
            "subscribe" | "unsubscribe" => json!({"id": 1}),
            "getMempoolEntriesByAddresses" => json!({"entries": []}),
            "getUtxosByCovenantIds" => kpf_cli::node::fake::under(&st.outputs.values().flatten().cloned().collect::<Vec<_>>(), &v["params"]),
            "getTransactionsByAcceptingBlock" => {
                let txs = kpf_cli::node::fake::txs_of_blocks(&st.blocks);
                let refs: Vec<(u64, &kaspa_consensus_core::tx::Transaction)> = txs.iter().map(|(d, t)| (*d, t)).collect();
                match kpf_cli::node::fake::accepted(&refs, &st.outputs.values().flatten().cloned().collect::<Vec<_>>(), &v["params"]) {
                    Ok(p) => p,
                    Err(x) => {
                        self.incoming.push_back(json!({"id": v["id"], "error": {"message": x}}).to_string());
                        return Ok(());
                    }
                }
            }
            "getVirtualChainFromBlock" => st.chain.get(v["params"]["startHash"].as_str().unwrap()).cloned().unwrap_or_else(|| json!({"acceptedTransactionIds": [], "addedChainBlockHashes": []})),
            "getBlock" => {
                let h = v["params"]["hash"].as_str().unwrap();
                st.blocks.get(h).cloned().unwrap_or_else(|| json!({"block": {"header": {"daaScore": 0}, "verboseData": {"mergeSetBluesHashes": [], "mergeSetRedsHashes": []}, "hash": h}}))
            }
            m => {
                self.incoming.push_back(json!({"id": v["id"], "error": {"message": format!("the test's node answers no {m}")}}).to_string());
                return Ok(());
            }
        };
        self.incoming.push_back(json!({"id": v["id"], "method": v["method"], "params": p}).to_string());
        Ok(())
    }

    fn recv(&mut self, wait: Duration) -> Result<Option<String>, String> {
        if let Some(f) = self.incoming.pop_front() {
            return Ok(Some(f));
        }
        if wait < Duration::from_millis(10) {
            return Ok(None);
        }
        let mut st = self.st.borrow_mut();
        if st.daa >= st.end {
            return Ok(None);
        }
        st.daa += 1;
        Ok(Some(json!({"method": "virtualDaaScoreChangedNotification", "params": {"VirtualDaaScoreChanged": {"virtualDaaScore": st.daa}}}).to_string()))
    }
}

/// A chain answer: the blocks it added, each with the transactions it accepted, and the blocks it removed.
fn answer(added: &[(&str, &[Transaction])], removed: &[&str]) -> Value {
    json!({
        "removedChainBlockHashes": removed,
        "addedChainBlockHashes": added.iter().map(|(h, _)| *h).collect::<Vec<_>>(),
        "acceptedTransactionIds": added.iter().map(|(h, t)| json!({"acceptingBlockHash": h, "acceptedTransactionIds": t.iter().map(|x| x.id().to_string()).collect::<Vec<_>>()})).collect::<Vec<_>>(),
    })
}

/// The chain block `c` at the DAA score `daa`, merging `m-c`, which holds the bodies of `txs`.
fn block(blocks: &mut BTreeMap<String, Value>, c: &str, daa: u64, txs: &[Transaction]) {
    let bodies: Vec<Value> = txs
        .iter()
        .map(|t| {
            let mut v = kpf_protocol::tx::rpc_json(t);
            v["verboseData"] = json!({ "transactionId": t.id().to_string() });
            v
        })
        .collect();
    blocks.insert(c.to_string(), json!({"block": {"header": {"daaScore": daa}, "verboseData": {"mergeSetBluesHashes": [format!("m-{c}")], "mergeSetRedsHashes": []}}}));
    blocks.insert(format!("m-{c}"), json!({"block": {"transactions": bodies}}));
}

/// `kpf` run in this process against the node of `st`.
fn run_args(args: Vec<String>, st: Rc<RefCell<Shared>>) -> Result<(), String> {
    load_reset();
    let s = st.clone();
    set_test_wire(Some(Box::new(move |_| Ok(Box::new(FakeNode { st: s.clone(), incoming: VecDeque::new() }) as Box<dyn Wire>))));
    let s = st.clone();
    kpf_cli::listen::set_test_stop(Some(Box::new(move || {
        let s = s.borrow();
        s.daa >= s.end
    })));
    let r = kpf_cli::run(&args);
    kpf_cli::listen::set_test_stop(None);
    set_test_wire(None);
    kpf_cli::node::WsTransport::forget();
    r
}

/// The outputs under a covenant that stand after `txs`, in order, by address, as the node lists them.
fn standing(txs: &[(Transaction, u64)]) -> BTreeMap<String, Vec<Value>> {
    let mut set: BTreeMap<(String, u32), (String, Value)> = BTreeMap::new();
    for (t, daa) in txs {
        for i in &t.inputs {
            set.remove(&(i.previous_outpoint.transaction_id.to_string(), i.previous_outpoint.index));
        }
        for (k, o) in t.outputs.iter().enumerate() {
            let Some(c) = o.covenant else { continue };
            let at = spk_address(&o.script_public_key, Network::Testnet10).expect("an address");
            let e = json!({"address": at, "outpoint": {"transactionId": t.id().to_string(), "index": k}, "utxoEntry": {"amount": o.value, "blockDaaScore": daa, "covenantId": c.covenant_id.to_string(), "scriptPublicKey": kpf_protocol::tx::spk_hex(&o.script_public_key)}});
            set.insert((t.id().to_string(), k as u32), (at, e));
        }
    }
    let mut out: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    for (_, (at, e)) in set {
        out.entry(at).or_default().push(e);
    }
    out
}

fn tx_in(dir: &str) -> Transaction {
    let f = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).find(|p| p.to_string_lossy().ends_with("-tx.json")).expect("a transaction's file");
    let v: Value = serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap();
    kpf_protocol::tx::tx_from_rpc_json(&v["transaction"]).unwrap()
}

// ------------------------------------------------------------------------------------------- the harness

fn obj_of(f: &str) -> BilateralObj {
    BilateralObj::decode(&kpf_protocol::error::from_hex(read(f)["bilateral"].as_str().unwrap()).unwrap()).unwrap()
}

fn note_of(f: &str) -> ExitNote {
    let BilateralObj::Offer(o) = obj_of(f) else { panic!("{f} is not an offer note") };
    ExitNote::of_offer(&o).unwrap_or_else(|| panic!("{f} is an offered side, not a ticket"))
}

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
    fn lib(&mut self, funder: &str, anchors: usize, more: &[&str]) -> Lib {
        let n = anchors.to_string();
        let mut args = vec!["library", "create", "--form", "bilateral", "--anchors", &n];
        args.extend_from_slice(more);
        let (dir, out) = self.build(funder, &args);
        let txs: Vec<String> = out.lines().filter_map(|l| l.strip_prefix("written: ")).filter(|f| f.ends_with("-tx.json")).map(String::from).collect();
        let anchors_files = self.objs(&dir, "bilateral-anchor", 30_050);
        Lib { dir, genesis: txs[0].clone(), registry: txs[1].clone(), anchors: anchors_files }
    }
    fn funding_at(&mut self, kas: u64, daa: u64) -> String {
        self.n += 1;
        let txid = format!("{:064x}", 0xe2e_0000u64 + self.n as u64);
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

fn read(f: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap()
}

const FEED: &str = "kpf feed definition v1\nquantity: example underlying\nunit: KAS per whole unit\nsources: median of three named public sources\ntime: the price at the DAA score t0, mapped to the accepting block's timestamp\nsessions: always open\n";
