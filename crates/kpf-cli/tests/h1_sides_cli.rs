//! A side of an option position and of a token position sold at the command line (docs/GOAL-COVERAGE.md, H1), from files,
//! with no node: every transaction is verified in the script engine before its files are written.
//!
//! - `an_option_side_sold_by_a_note`: the writer's side offered and taken by C, who is shown the day, the strike, the
//!   kind, that it wrote it, that the premium is paid, both margins and the price asked; the leaver paid; C, the writer
//!   now, withdraws. What a seller could hide is refused: a note of another strike, a side below its line, a registry or
//!   a library nobody read, no price to judge by, an option whose day has come; a second note beside a first.
//! - `an_option_side_handed_over_by_two_people`: C signs first (`--partial`), the holder last with the price agreed; the
//!   file holds no key; less than agreed, or no price said, is refused.
//! - `an_option_closed_by_both_people`: the writer writes it, the holder signs last held to what it is paid.
//! - `coins_added_to_an_option`.
//! - `the_loop_reads_an_option_side_sold`: the loop rebuilds what a taking made (`bwatch`'s unit tests hold the reading;
//!   here a ticket and an offered side stand beside an option position without an alarm).
//! - `a_token_side_sold_by_a_note`, `a_token_ticket_placed_executed_and_cancelled`, `the_loop_executes_a_token_ticket`.

#![allow(dead_code)]

use std::path::PathBuf;
use std::process::Command;

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::error::{from_hex, to_hex};
use kpf_protocol::kob::TokenState;
use kpf_protocol::option_stmt::OptionObj;
use kpf_protocol::options::OptionBilateral;
use kpf_protocol::token::TokenObj;
use serde_json::{json, Value};

const KAS: u64 = 100_000_000;
const TOKEN_ID: [u8; 32] = [0x7c; 32];

/// The committee of the genesis file `genesis` with a member of 5,000 KAS: what an offer's taker checks the line of.
fn staked(h: &mut H, funder: &str, genesis: &str, committee: &str) -> String {
    let m = h.key("member0");
    let (d, _) = h.build(funder, &["member", "join", "--committee", committee, "--genesis", genesis, "--member", "0", "--amount", "5000", "--owner", &m]);
    h.obj(&d, "committee", 30_010)
}

fn one_183(h: &mut H, lib: &Lib, market: &str, a: &str, b: &str, funder: &str, k: usize) -> String {
    let place = h.obj(&lib.dir, "script-KpfOrderPlace", 30_050);
    let (d, _) = h.build(a, &["order", "place", "--lib-unchecked", "--direction", "long", "--market", market, "--units", "10", "--price", "10", "--margin", "20", "--dispute-period", "600", "--anchor", &lib.anchors[2 * k], "--registry", &lib.registry, "--script", &place]);
    let long = h.obj(&d, "bilateral-order", 30_100);
    let place = h.obj(&d, "script-KpfOrderPlace", 30_100);
    let (d, _) = h.build(b, &["order", "place", "--lib-unchecked", "--direction", "short", "--market", market, "--units", "10", "--price", "10", "--margin", "20", "--dispute-period", "600", "--anchor", &lib.anchors[2 * k + 1], "--registry", &lib.registry, "--script", &place]);
    let short = h.obj(&d, "bilateral-order", 30_200);
    let m = h.obj(&lib.dir, "script-KpfOrderMatch", 30_050);
    let (d, _) = h.build(funder, &["order", "match", "--long", &long, "--short", &short, "--script", &m, "--daa", "30500"]);
    h.obj(&d, "bilateral-position", 30_600)
}

fn tokens_file(h: &mut H, key_file: &str, amount: i64) -> String {
    let k = kpf_cli::keys::load(std::path::Path::new(key_file)).unwrap();
    h.n += 1;
    let s = TokenState::p2pk(amount, k.public, Hash::from_bytes([0; 32]));
    let mut b = [0u8; 32];
    b[..8].copy_from_slice(&(0x70c0_0000u64 + h.n as u64).to_le_bytes());
    let f = kpf_cli::files::ObjFile { op: TransactionOutpoint { transaction_id: TransactionId::from_bytes(b), index: 0 }, amount: KAS, daa: Some(30_000), covenant_id: Hash::from_bytes(TOKEN_ID), redeem: s.redeem() };
    let p = h.p(&format!("tokens-{}.json", h.n));
    std::fs::write(&p, serde_json::to_string_pretty(&f.to_json(kpf_protocol::network::Network::Testnet10)).unwrap()).unwrap();
    p
}


fn option_of(f: &str) -> OptionBilateral {
    let OptionObj::Position(p) = OptionObj::decode(&from_hex(read(f)["option"].as_str().unwrap()).unwrap()).unwrap() else { panic!("an option position") };
    p
}

fn token_of(f: &str) -> TokenObj {
    TokenObj::decode(&from_hex(read(f)["token"].as_str().unwrap()).unwrap()).unwrap()
}

/// The world of `options_loop_cli.rs`: a call of 10 units at K 10 and a premium of 0.5 a unit; A, the holder, at 0.2 KAS,
/// B, the writer, at 15; and C, who buys.
struct O {
    h: H,
    funder: String,
    a: String,
    b: String,
    c: String,
    lib: Lib,
    market: String,
    series: String,
    committee: String,
    pos: String,
    day: i64,
}

fn options(tag: &str) -> O {
    let mut h = H::new(tag);
    let (funder, a, b, c) = (h.key("funder"), h.key("a"), h.key("b"), h.key("c"));
    let genesis = h.p("committee.json");
    let (cd, _) = h.build(&funder, &["committee", "create", "--days", "--daa", "30000", "--out", &genesis]);
    let empty = h.obj(&cd, "committee", 30_000);
    let committee = staked(&mut h, &funder, &genesis, &empty);
    let feed = h.p("feed.txt");
    std::fs::write(&feed, FEED).unwrap();
    let market = h.p("market.json");
    h.ok(&["market", "create", "--committee", &genesis, "--feed", &feed, "--out", &market]);
    let lib = h.lib(&funder, 4, &["--no-copies"]);
    let series = h.p("series.json");
    h.ok(&["series", "create", "--market", &market, "--kind", "call", "--strike", "10", "--next-day", "40000", "--out", &series]);
    let day = read(&series)["day"].as_i64().unwrap();
    let last = (day - 2_500).to_string();
    let place = h.obj(&lib.dir, "script-KpfOrderPlace", 30_050);
    let (d, _) = h.build(&a, &["order", "place", "--lib-unchecked", "--series", &series, "--market", &market, "--direction", "long", "--units", "10", "--price", "0.5", "--margin", "5.2", "--expiry", &last, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &place]);
    let long = h.obj(&d, "series order", 30_100);
    let place = h.obj(&d, "script-KpfOrderPlace", 30_100);
    let (d, _) = h.build(&b, &["order", "place", "--lib-unchecked", "--series", &series, "--market", &market, "--direction", "short", "--units", "10", "--price", "0.5", "--margin", "10", "--expiry", &last, "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &place]);
    let short = h.obj(&d, "series order", 30_200);
    let m = h.obj(&lib.dir, "script-KpfOrderMatchOption", 30_050);
    let (d, _) = h.build(&funder, &["order", "match", "--series", &series, "--long", &long, "--short", &short, "--script", &m]);
    let pos = h.obj(&d, "option position", 30_600);
    O { h, funder, a, b, c, lib, market, series, committee, pos, day }
}

impl O {
    fn script(&self, name: &str) -> String {
        self.h.obj(&self.lib.dir, &format!("script-{name}"), 30_050)
    }
    /// The side of `who` offered for `price`: its note's file.
    fn offered(&mut self, who: &str, price: &str) -> (String, String) {
        let s = self.script("KpfOfferPlaceBilateral");
        let (d, out) = self.h.build(who, &["offer", "place", "--position", &self.pos, "--price", price, "--gift", "1", "--anchor", &self.lib.anchors[2], "--registry", &self.lib.registry, "--script", &s, "--daa", "30800"]);
        (self.h.obj(&d, "offered side", 30_810), out)
    }
}

#[test]
fn an_option_side_sold_by_a_note() {
    let mut w = options("h1-option-offer");
    let (b, c) = (w.b.clone(), w.c.clone());
    let (note, out) = w.offered(&b, "12");
    assert!(out.contains("you WROTE 10 units of a call at the strike 10 KAS") && out.contains(&format!("its day DAA {}", w.day)) && out.contains("offered: side B for 12 KAS, to anyone"), "{out}");
    let take_s = w.script("KpfOfferTakeBilateral");
    let (pos, lib, reg, com) = (w.pos.clone(), w.lib.genesis.clone(), w.lib.registry.clone(), w.committee.clone());
    let base = |note: &str| -> Vec<String> { ["offer", "take", "--offer", note, "--position", &pos, "--script", &take_s, "--daa", "31000", "--committee", &com].iter().map(|s| s.to_string()).collect() };
    let with = |note: &str, more: &[&str]| -> Vec<String> { base(note).into_iter().chain(more.iter().map(|s| s.to_string())).collect() };
    let v = |x: &Vec<String>| -> Vec<String> { x.clone() };
    let refused = |w: &mut O, x: Vec<String>| -> String { let r: Vec<&str> = x.iter().map(String::as_str).collect(); w.h.refused(&c, &r) };
    // What a buyer must have read, and what it must be told a price for.
    let err = refused(&mut w, with(&note, &["--price", "9", "--registry", &reg]));
    assert!(err.contains("give --lib GENESIS-tx.json"), "{err}");
    let err = refused(&mut w, with(&note, &["--price", "9", "--lib", &lib]));
    assert!(err.contains("give --registry REGISTRY-tx.json"), "{err}");
    let err = refused(&mut w, with(&note, &["--lib", &lib, "--registry", &reg]));
    assert!(err.contains("judged at a price before it is bought"), "{err}");
    // At 11.4 the writer's side stands below its line: a side about to be liquidated is not sold as sound.
    let err = refused(&mut w, with(&note, &["--price", "11.4", "--lib", &lib, "--registry", &reg]));
    assert!(err.contains("the side you buy stands below its line"), "{err}");
    // An option whose day has come.
    let late = (w.day + 100).to_string();
    let mut x = with(&note, &["--price", "9", "--lib", &lib, "--registry", &reg]);
    let k = x.iter().position(|s| s == "31000").unwrap();
    x[k] = late;
    let err = refused(&mut w, x);
    assert!(err.contains("an option of it ended"), "{err}");
    // A note that says it is of this position and is of another strike.
    let mut lie = option_of(&w.pos);
    lie.legs[0].dir += 8 * KAS as i64;
    let o = kpf_protocol::side::offered(&lie, 2, KAS as i64, 0, [0; 32], 90_000).unwrap();
    let obj = kpf_protocol::bilateral::BilateralObj::Offer(o);
    let mut f = read(&note);
    let libid: [u8; 32] = from_hex(f["library"].as_str().unwrap()).unwrap().try_into().unwrap();
    f["bilateral"] = json!(to_hex(&obj.encode()));
    f["redeem"] = json!(to_hex(&kpf_protocol::thin_artifacts::kit().object(&libid, &obj.hash())));
    let forged = w.h.p("forged-note.json");
    std::fs::write(&forged, serde_json::to_string_pretty(&f).unwrap()).unwrap();
    let err = refused(&mut w, with(&forged, &["--price", "9", "--lib", &lib, "--registry", &reg]));
    assert!(err.contains("the note is not of this position as it stands"), "{err}");
    // Taken: what C is shown, and what is paid.
    let x = v(&with(&note, &["--price", "9", "--delta", "2", "--lib", &lib, "--registry", &reg]));
    let r: Vec<&str> = x.iter().map(String::as_str).collect();
    let (d, out) = w.h.build(&c, &r);
    for want in ["you WROTE 10 units of a call at the strike 10 KAS", "its premium of 0.5 KAS a unit was paid at its match and is not owed again", "the holder's line is worthless", "its margin 15 KAS, the other side's 0.2 KAS", "THE PRICE ASKED: 12 KAS", "its first day is", "the side you buy stands at", "the side against you stands at"] {
        assert!(out.contains(want), "no `{want}` in:\n{out}");
    }
    assert_eq!(paid(&d, &b), 16 * KAS, "B paid 12 and the note's 5 less the gift");
    let taken = w.h.obj(&d, "option position", 31_010);
    let p = option_of(&taken);
    assert_eq!((p.x.b_key, p.x.b_margin, p.legs[0].strike(), p.legs[0].day), (public(&c), 17 * KAS as i64, 10 * KAS as i64, w.day));
    // C is the writer now: its own withdrawal, B's refused.
    let st = w.script("KpfBiStateOption");
    let args = ["position", "withdraw", "--position", &taken, "--side", "b", "--amount", "5", "--price", "9", "--t0", "31200", "--script", &st];
    w.h.build(&c, &args);
    assert!(w.h.refused(&b, &args).contains("REFUSED"));
    // The note is of no position any more.
    let mut again = x.clone();
    let k = again.iter().position(|s| *s == pos).unwrap();
    again[k] = taken.clone();
    let err = refused(&mut w, again);
    assert!(err.contains("the note is not of this position as it stands"), "{err}");
}

/// A second note of the same side beside a first would be the one a buyer takes where it is cheaper: refused with --dir.
#[test]
fn a_second_note_and_the_book() {
    let mut w = options("h1-option-book");
    let a = w.a.clone();
    let (note, _) = w.offered(&a, "3");
    let dir = folder(&w.h, "book", &[&w.pos, &note]);
    let s = w.script("KpfOfferPlaceBilateral");
    let err = w.h.refused(&a, &["offer", "place", "--position", &w.pos, "--price", "4", "--anchor", &w.lib.anchors[2], "--registry", &w.lib.registry, "--script", &s, "--daa", "30800", "--dir", &dir]);
    assert!(err.contains("a note of this side stands already"), "{err}");
    let out = w.h.ok(&["book", "--series", &w.series, "--dir", &dir]);
    assert!(out.contains("side A of an option position for 3 KAS") && out.contains("you HOLD 10 units of a call"), "{out}");
    // The loops of both sides and an Indexer's folder take the note beside the option position without an alarm of it.
    let (scripts, funder) = (w.lib.dir.clone(), w.funder.clone());
    let feed = log(&w.h, "feed.log", &[(31_000, "9")]);
    let f = format!("{}={feed}", w.market);
    let b = w.b.clone();
    for key in [&a, &b] {
        let (ok, out, err) = looped(&mut w.h, &scripts, &funder, key, &dir, 31_030, &["--key", key, "--feed-log", &f]);
        assert!(ok, "{err}\n{out}");
        assert!(!out.contains("offered-side") || !out.contains("ALARM"), "{out}");
    }
}

#[test]
fn an_option_side_handed_over_by_two_people() {
    let mut w = options("h1-option-pass");
    let (a, c) = (w.a.clone(), w.c.clone());
    let s = w.script("KpfBiHandOver");
    let partial = w.h.p("pass.json");
    let fund = w.h.funding_at(1_000, 31_000);
    let od = w.h.p("pass-out");
    let base = ["position", "hand-over", "--position", &w.pos, "--side", "a", "--to", &c, "--price", "3", "--script", &s, "--funder", &c, "--key", &c, "--funding", &fund, "--partial", &partial, "--daa", "31000", "--out-dir", &od];
    let err = w.h.run(&base).2;
    assert!(err.contains("give --lib GENESIS-tx.json"), "C buys of another: {err}");
    let mut v = base.to_vec();
    v.extend(["--lib", &w.lib.genesis, "--registry", &w.lib.registry]);
    // (A buyer by hand-over is asked what a taker is: decision 452 of docs/DESIGN-STAKE-CAP.md, review A24I-2.)
    let err = w.h.run(&v).2;
    assert!(err.contains("that a leg names is not given (--committee FILE"), "{err}");
    v.extend(["--committee", &w.committee]);
    let err = w.h.run(&v).2;
    assert!(err.contains("give --mark KAS (the market's)"), "{err}");
    v.extend(["--mark", "10"]);
    let out = w.h.ok(&v);
    assert!(out.contains("you HOLD 10 units of a call") && out.contains("waits for the signature of"), "{out}");
    let text = std::fs::read_to_string(&partial).unwrap();
    for k in [&a, &c, &w.funder] {
        assert!(!text.contains(&secret(k)), "a file passed on holds no key");
    }
    let sign = |w: &O, key: &str, more: &[&str]| {
        let mut v = vec!["key", "sign", "--tx", &partial, "--lib", &w.lib.genesis, "--key", key, "--inputs-unchecked", "--out-dir", &od];
        v.extend_from_slice(more);
        w.h.run(&v)
    };
    assert!(sign(&w, &a, &[]).2.contains("say the price agreed"));
    assert!(sign(&w, &a, &["--price", "3.5"]).2.contains("less than the price agreed"));
    let b = w.b.clone();
    assert!(sign(&w, &b, &["--price", "3"]).2.contains("nothing in this transaction waits for a key given"));
    let (ok, out, err) = sign(&w, &a, &["--price", "3"]);
    assert!(ok, "{err}");
    assert!(out.contains("it HOLDS 10 units of a call at the strike 10 KAS") && out.contains("are paid 3 KAS net: the price agreed is 3 KAS"), "{out}");
    let d = format!("{od}/dry-run");
    assert_eq!(paid(&d, &a), 3 * KAS);
    let p = option_of(&w.h.obj(&d, "option position", 31_100));
    assert_eq!((p.x.a_key, p.x.b_key), (public(&c), public(&b)));
}

#[test]
fn an_option_closed_by_both_people() {
    let mut w = options("h1-option-both");
    let (a, b) = (w.a.clone(), w.b.clone());
    let s = w.script("KpfBiCloseBoth");
    let err = w.h.refused(&b, &["position", "close", "--both", "--position", &w.pos, "--to-a", "4", "--to-b", "11.2", "--script", &s]);
    assert!(err.contains("or --partial FILE for the other to sign last"), "{err}");
    let err = w.h.refused(&b, &["position", "close", "--both", "--position", &w.pos, "--to-a", "4", "--to-b", "11", "--script", &s]);
    assert!(err.contains("--to-a and --to-b are all of it"), "{err}");
    let partial = w.h.p("both.json");
    let fund = w.h.funding_at(1_000, 31_000);
    let od = w.h.p("both-out");
    w.h.ok(&["position", "close", "--both", "--position", &w.pos, "--to-a", "4", "--to-b", "11.2", "--script", &s, "--funder", &b, "--key", &b, "--funding", &fund, "--partial", &partial, "--out-dir", &od]);
    assert!(!std::fs::read_to_string(&partial).unwrap().contains(&secret(&b)));
    let sign = |w: &O, more: &[&str]| {
        let mut v = vec!["key", "sign", "--tx", &partial, "--lib", &w.lib.genesis, "--key", &a, "--inputs-unchecked", "--out-dir", &od];
        v.extend_from_slice(more);
        w.h.run(&v)
    };
    let (ok, _, err) = sign(&w, &[]);
    assert!(!ok && err.contains("say the price agreed"), "{err}");
    let (ok, _, err) = sign(&w, &["--price", "5"]);
    assert!(!ok && err.contains("are paid 4 KAS net, less than"), "{err}");
    let (ok, out, err) = sign(&w, &["--price", "4"]);
    assert!(ok, "{err}");
    assert!(out.contains("YOU AGREE TO END THE POSITION") && out.contains("you HOLD 10 units of a call"), "{out}");
    let d = format!("{od}/dry-run");
    assert_eq!(paid(&d, &a), 4 * KAS);
}

/// A stranger adds coins to an option position, disputes a statement on it and executes its ticket only once it read whose
/// library and registry it is (`origin_cli.rs`).
#[test]
fn a_stranger_on_an_option_position() {
    let mut w = options("h1-option-stranger");
    let (b, c, reg, gen) = (w.b.clone(), w.c.clone(), w.lib.registry.clone(), w.lib.genesis.clone());
    let (dep, st, dis, place) = (w.script("KpfBiDeposit"), w.script("KpfBiStateOption"), w.script("KpfStmtDisputePoint"), w.script("KpfOfferPlaceBilateral"));
    let (d, _) = w.h.build(&b, &["position", "withdraw", "--position", &w.pos, "--side", "b", "--amount", "5", "--price", "9", "--t0", "31000", "--script", &st]);
    let stated = w.h.obj(&d, "option statement", 31_010);
    let after = w.day.to_string();
    let (d, _) = w.h.build(&b, &["position", "exit", "--position", &w.pos, "--side", "b", "--after", &after, "--anchor", &w.lib.anchors[3], "--registry", &reg, "--script", &place]);
    let ticket = w.h.obj(&d, "offered side", 31_000);
    for args in [
        vec!["position", "deposit", "--position", &w.pos, "--side", "b", "--amount", "5", "--script", &dep],
        vec!["statement", "dispute", "--statement", &stated, "--point", "0", "--script", &dis],
        vec!["position", "exit", "--execute", "--ticket", &ticket, "--position", &w.pos, "--price", "9", "--t0", &after, "--script", &st],
    ] {
        let err = w.h.refused(&c, &args);
        assert!(err.contains("give --lib GENESIS-tx.json"), "{args:?}: {err}");
        let err = w.h.refused(&c, &[&args[..], &["--lib", &gen]].concat());
        assert!(err.contains("give --registry REGISTRY-tx.json"), "{args:?}: {err}");
        w.h.build(&c, &[&args[..], &["--lib", &gen, "--registry", &reg]].concat());
    }
}

#[test]
fn coins_added_to_an_option() {
    let mut w = options("h1-option-add");
    let s = w.script("KpfBiDeposit");
    let (f, pos) = (w.funder.clone(), w.pos.clone());
    let (d, out) = w.h.build(&f, &["position", "deposit", "--lib-unchecked", "--registry-unchecked", "--position", &pos, "--side", "b", "--amount", "5", "--script", &s]);
    assert!(out.contains("5 KAS added to side B's margin of the option position: 20 KAS"), "{out}");
    let p = option_of(&w.h.obj(&d, "option position", 30_700));
    assert_eq!((p.x.b_margin, p.base), (20 * KAS as i64, option_of(&pos).base));
}

/// The world of `token_loop_cli.rs`: A long 10 at 10 against B, 20 KAS each, and 100 of A's tokens in A's margin.
struct T {
    h: H,
    funder: String,
    a: String,
    b: String,
    c: String,
    lib: Lib,
    market: String,
    committee: String,
    /// The futures position before the tokens entered, and the token position.
    plain: String,
    pos: String,
    tokens_market: String,
}

fn tokens(tag: &str) -> T {
    let mut h = H::new(tag);
    let (funder, a, b, c) = (h.key("funder"), h.key("a"), h.key("b"), h.key("c"));
    let genesis = h.p("committee.json");
    let (cd, _) = h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &genesis]);
    let empty = h.obj(&cd, "committee", 30_000);
    let committee = staked(&mut h, &funder, &genesis, &empty);
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 4, &[]);
    let plain = one_183(&mut h, &lib, &market, &a, &b, &funder, 0);
    let mine = tokens_file(&mut h, &a, 150);
    let s = h.obj(&lib.dir, "script-KpfBiDepositToken", 30_050);
    let (d, _) = h.build(&funder, &["position", "deposit-token", "--position", &plain, "--tokens", &mine, "--amount", "100", "--cap", "0.5", "--haircut", "3000", "--depth", "1000", "--key", &a, "--key", &b, "--script", &s]);
    let pos = h.obj(&d, "token-position", 30_700);
    let TokenObj::Position(t) = token_of(&pos) else { panic!("a token position") };
    let tokens_market = to_hex(&t.tl.market);
    T { h, funder, a, b, c, lib, market, committee, plain, pos, tokens_market }
}

impl T {
    fn script(&self, name: &str) -> String {
        self.h.obj(&self.lib.dir, &format!("script-{name}"), 30_050)
    }
}

#[test]
fn a_token_side_sold_by_a_note() {
    let mut w = tokens("h1-token-offer");
    let (a, c) = (w.a.clone(), w.c.clone());
    let s = w.script("KpfOfferPlaceBilateral");
    let (d, out) = w.h.build(&a, &["offer", "place", "--position", &w.pos, "--price", "30", "--anchor", &w.lib.anchors[2], "--registry", &w.lib.registry, "--script", &s, "--daa", "31000"]);
    assert!(out.contains("you own 100 tokens") && out.contains("offered: side A for 30 KAS"), "{out}");
    let note = w.h.obj(&d, "offered side", 31_010);
    let s = w.script("KpfOfferTakeBilateral");
    let args = ["offer", "take", "--offer", &note, "--position", &w.pos, "--script", &s, "--daa", "31100", "--committee", &w.committee, "--lib", &w.lib.genesis, "--registry", &w.lib.registry, "--price", "7"];
    // At 7 the side owes 10 KAS beyond its coins: it stands on its tokens, and not where they count nothing.
    let err = w.h.refused(&c, &args);
    assert!(err.contains("the side you buy stands below its line"), "{err}");
    let mut v = args.to_vec();
    v.extend(["--token-price", "0.5"]);
    let (d, out) = w.h.build(&c, &v);
    for want in ["you own 100 tokens", "0.5 KAS at the most", "less 3000 basis points", "THE PRICE ASKED: 30 KAS", "WARNING: no --node: the vault was not looked up", "the side you buy stands at 25 KAS"] {
        assert!(out.contains(want), "no `{want}` in:\n{out}");
    }
    let TokenObj::Position(t) = token_of(&w.h.obj(&d, "token-position", 31_200)) else { panic!("a token position") };
    assert_eq!((t.x.a_key, t.tl.amount), (public(&c), 100), "the tokens went with the side");
    assert_eq!(paid(&d, &a), 35 * KAS, "the price and the note's coins");
    // The close by both stays refused.
    let err = w.h.refused(&a, &["position", "close", "--both", "--position", &w.pos, "--to-a", "1", "--to-b", "39"]);
    assert!(err.contains("stay owned by the vault for good"), "{err}");
}

#[test]
fn a_token_ticket_placed_executed_and_cancelled() {
    let mut w = tokens("h1-token-ticket");
    let (a, f) = (w.a.clone(), w.funder.clone());
    let place = w.script("KpfOfferPlaceBilateral");
    let state = w.script("KpfBiStateToken");
    // One placed on the futures position before the tokens entered is one of the token position.
    let mut tickets = vec![];
    for pos in [w.plain.clone(), w.pos.clone()] {
        let (d, out) = w.h.build(&a, &["position", "exit", "--position", &pos, "--side", "a", "--stop", "9", "--anchor", &w.lib.anchors[2], "--registry", &w.lib.registry, "--script", &place, "--daa", "30900"]);
        assert!(pos == w.plain || out.contains("a ticket of side A on leg 1 of a token position") && out.contains("closes the whole position"), "{out}");
        tickets.push(w.h.obj(&d, "offered side", 30_900));
    }
    for t in &tickets {
        let args = |p: &str| -> Vec<String> { ["position", "exit", "--execute", "--lib-unchecked", "--registry-unchecked", "--ticket", t, "--position", &w.pos, "--price", p, "--token-price", "0.5", "--t0", "31000", "--script", &state].iter().map(|s| s.to_string()).collect() };
        let v = args("9");
        let err = w.h.refused(&f, &v.iter().map(String::as_str).collect::<Vec<_>>());
        assert!(err.contains("the exit note's trigger does not hold"), "{err}");
        let v = args("8.9");
        let (d, out) = w.h.build(&f, &v.iter().map(String::as_str).collect::<Vec<_>>());
        assert!(out.contains("side A closed through its ticket at 8.9 KAS") && out.contains("the ticket is written again as it was"), "{out}");
        assert!(std::fs::read_dir(&d).unwrap().any(|e| e.unwrap().path().to_string_lossy().ends_with("-token-statement.json")));
    }
    let end = w.script("KpfOfferPlaceBilateral");
    let (_, out) = w.h.build(&a, &["position", "exit", "--cancel", "--ticket", &tickets[1], "--position", &w.pos, "--script", &end]);
    assert!(out.contains("live on this position") && out.contains("cancelled"), "{out}");
}

/// The loop: a token position's ticket is live (as built each round spent it as dead), executed past its line at the
/// token's log, waiting where the log has no reading of the time.
#[test]
fn the_loop_executes_a_token_ticket() {
    let mut w = tokens("h1-token-loop");
    let (a, scripts, funder) = (w.a.clone(), w.lib.dir.clone(), w.funder.clone());
    let place = w.script("KpfOfferPlaceBilateral");
    let (d, _) = w.h.build(&a, &["position", "exit", "--position", &w.pos, "--side", "a", "--stop", "9", "--anchor", &w.lib.anchors[2], "--registry", &w.lib.registry, "--script", &place, "--daa", "30900"]);
    let ticket = w.h.obj(&d, "offered side", 30_900);
    for (name, price, tick, want, wrote) in [("above", "9.5", 31_000, "", 0), ("no-reading", "8.8", 30_900, "waits for its token's price", 0), ("past", "8.8", 31_000, "closed through it at", 1)] {
        let dir = folder(&w.h, name, &[&w.pos, &ticket]);
        let feed = format!("{}={}", w.market, log(&w.h, &format!("{name}.log"), &[(31_000, price)]));
        let tok = format!("{}={}", w.tokens_market, log(&w.h, &format!("{name}-t.log"), &[(tick, "0.5")]));
        let (ok, out, err) = looped(&mut w.h, &scripts, &funder, &a, &dir, 31_030, &["--key", &a, "--feed-log", &feed, "--feed-log", &tok]);
        assert!(ok, "{name}: {err}\n{out}");
        assert!(out.contains(want) && !out.contains("is dead"), "{name}: {out}");
        assert_eq!(written(&dir, "token-statement").len(), wrote, "{name}: {out}");
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64
}

/// A feed's log: one line a (tick, price), read now.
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

/// One round of the loop of the key `key` over `dir` at `daa`: no transaction of it is refused by the engine.
fn looped(h: &mut H, scripts: &str, funder: &str, key: &str, dir: &str, daa: i64, more: &[&str]) -> (bool, String, String) {
    let coins = h.funding_at(1_000, daa as u64 - 10);
    let d = daa.to_string();
    let mut args: Vec<&str> = vec!["executor", "run", "--dir", dir, "--keys", key, "--scripts", scripts, "--daa", &d, "--rounds", "1", "--funder", funder, "--funding", &coins, "--out-dir", dir];
    args.extend_from_slice(more);
    let (ok, out, err) = h.run(&args);
    assert!(!out.contains("FAILED:") && !out.contains("verification failed"), "a transaction of the loop was refused by the engine:\n{out}");
    (ok, out, err)
}

/// The files the loop wrote in its dry run whose names end with `kind`.
fn written(dir: &str, kind: &str) -> Vec<String> {
    let want = format!("-{}.json", kind.replace(' ', "-"));
    let mut v: Vec<String> = std::fs::read_dir(format!("{dir}/dry-run")).into_iter().flatten().flatten().map(|e| e.path().display().to_string()).filter(|p| p.ends_with(&want)).collect();
    v.sort();
    v
}

fn public(key_file: &str) -> [u8; 32] {
    kpf_cli::keys::load(std::path::Path::new(key_file)).unwrap().public
}

/// The secret of a key file, as hex: what no file passed on may hold.
fn secret(key_file: &str) -> String {
    read(key_file)["secretKey"].as_str().expect("a key file's secretKey").to_string()
}

/// What the transaction of the dry run `dir` pays the key of `key_file` in plain outputs.
fn paid(dir: &str, key_file: &str) -> u64 {
    let tx = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).find(|p| p.to_string_lossy().ends_with("-tx.json")).expect("a transaction").display().to_string();
    let v = read(&tx);
    let k = to_hex(&public(key_file));
    v["transaction"]["outputs"].as_array().expect("outputs").iter().filter(|o| o["scriptPublicKey"].as_str().is_some_and(|s| s.contains(&k))).map(|o| o["value"].as_u64().unwrap()).sum()
}

fn read(f: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap()
}

/// The file `like` with the token object `o` in place of its own (its script, its state).
fn write_token(like: &Value, o: &TokenObj, path: &str) {
    let mut v = like.clone();
    let lib: [u8; 32] = from_hex(v["library"].as_str().unwrap()).unwrap().try_into().unwrap();
    v["token"] = json!(to_hex(&o.encode()));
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
        let txid = format!("{:064x}", 0xe71_0000u64 + self.n as u64);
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

const FEED: &str = "kpf feed definition v1\nquantity: example underlying\nunit: KAS per whole unit\nsources: median of three named public sources\ntime: the price at the DAA score t0, mapped to the accepting block's timestamp\nsessions: always open\n";
