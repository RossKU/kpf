//! One book a market at the command line (docs/DESIGN-ONE-BOOK.md), offline, on files (`--funding FILE` in place of the
//! node, the files' `daa` set as a node would say it). A library of the live forms (132 scripts) and a bilateral registry;
//! a committee and its market.
//!
//! Every order carries its own fee number (`--fee-bps`, 0 by default): orders of different numbers cross. The order whose
//! output landed first rests and its number is the fee written; the other's is the most it pays. `book` lists every order
//! on one price axis, price then time, each fee as its taker pays it, and says two that cross in price and not in fee; a
//! market file's `fee_book_bps` is read no more. `buy` with no `--fee-bps` takes lines of no fee and lines that pay it,
//! and its crossing order carries exactly the level's fee. The most a number says is 500 bp a day, and its payer is told
//! the same as a share of the price a year above 10.

use std::path::PathBuf;
use std::process::Command;

use kpf_protocol::bilateral::BilateralObj;
use kpf_protocol::error::from_hex;
use serde_json::{json, Value};

const KAS: i64 = 100_000_000;

/// Orders of three numbers on one book: a long that pays 1 bp (resting first) is taken by a short of no fee, the long's
/// fee written; a short that pays 1 bp crosses it too (they sum to 2); a short that asks 2 bp of the long does not (they
/// sum below nothing); a long of no fee resting is taken by a short willing to pay 3 bp, and no fee is written.
#[test]
fn orders_of_every_fee_number_cross_on_one_book() {
    let mut h = H::new("cross");
    let w = World::new(&mut h, None);
    let (a, b, c) = (h.key("a"), h.key("b"), h.key("c"));
    let place = |h: &mut H, who: &str, dir: &str, fee: Option<&str>, anchor: &str, daa: u64| -> (String, String) {
        let mut args = vec!["order", "place", "--lib-unchecked", "--direction", dir, "--market", &w.market, "--units", "4", "--price", "10", "--margin", "20", "--anchor", anchor, "--registry", &w.registry, "--script", &w.place, "--daa", "30000"];
        if let Some(f) = fee {
            args.extend(["--fee-bps", f]);
        }
        let (d, out) = h.build(who, &args);
        (h.obj(&d, "bilateral-order", daa), out)
    };
    let (long, out) = place(&mut h, &a, "long", Some("1"), &w.anchors[0], 30_100);
    assert!(out.contains("ONE BOOK A MARKET") && out.contains("your fee number is 1.00 bp a day (you pay 1.00 bp a day)") && out.contains("RESTING, yours is exactly what you pay"), "{out}");
    assert!(out.contains("it expires a day from now"), "a fee number not 0 expires a day on: {out}");
    let BilateralObj::Order(o) = state(&long) else { panic!("an order") };
    assert_eq!((o.fee, o.direction), (100, 31), "the number in hundredths of a basis point; marked and facing either by default");
    let (short0, out) = place(&mut h, &b, "short", None, &w.anchors[1], 30_150);
    assert!(out.contains("your fee number is 0 (no fee)"), "{out}");
    let (short_pays, _) = place(&mut h, &c, "short", Some("1"), &w.anchors[2], 30_160);
    // (The short that pays 1 bp crosses the long that pays 1: the long rests, its 1 bp written.)
    let out = h.said_at(&c, 30_200, &["order", "match", "--long", &long, "--short", &short_pays, "--script", &w.matcher, "--daa", "30200"]);
    assert!(out.contains("THE FEE: the long rests (it landed first, at DAA 30100); the fee is the one it asks: the long pays 1.00 bp") && out.contains("the crossing order's number, 1.00 bp, is the most it pays"), "{out}");
    // (The short of no fee crosses it: the same fee, the position's leg of 129 bytes.)
    let (d, out) = h.build_at(&c, 30_200, &["order", "match", "--long", &long, "--short", &short0, "--script", &w.matcher, "--daa", "30200"]);
    assert!(out.contains("the price: the long order's limit") && out.contains("a holding fee of 100000 sompi a unit a day") && out.contains("counted from DAA 30150"), "{out}");
    let position = h.obj(&d, "bilateral-position", 30_210);
    let BilateralObj::Position(x) = state(&position) else { panic!("a position") };
    assert_eq!(x.fee_of(0).map(|f| (f.fee, f.from)), Some((100_000, 30_150)));
    assert!(x.flagged());
    // (A short that asks 2 bp of the long, resting first, and a long that pays at most 1 bp: they do not meet.)
    let (asks2, _) = place(&mut h, &b, "short", Some("-2"), &w.anchors[3], 30_090);
    let err = h.refused(&c, &["order", "match", "--long", &long, "--short", &asks2, "--script", &w.matcher, "--daa", "30200"]);
    assert!(err.contains("fees do not meet") || err.contains("sum below nothing"), "{err}");
    // (A long of no fee resting, a short willing to pay 3 bp crossing: no fee is written.)
    let (long0, _) = place(&mut h, &a, "long", None, &w.anchors[4], 30_300);
    let (short3, _) = place(&mut h, &b, "short", Some("3"), &w.anchors[5], 30_310);
    let (d, out) = h.build_at(&c, 30_400, &["order", "match", "--long", &long0, "--short", &short3, "--script", &w.matcher, "--daa", "30400"]);
    assert!(out.contains("THE FEE: none: the long rests") && !out.contains("a holding fee of"), "{out}");
    let BilateralObj::Position(y) = state(&h.obj(&d, "bilateral-position", 30_410)) else { panic!("a position") };
    assert!(!y.has_fee() && !y.flagged(), "a position of no fee");
    // (`show` of an order says its number and what it means.)
    let out = h.ok(&["show", "--object", &short3]);
    assert!(out.contains("its fee number: you pay 3.00 bp a day (resting, the fee it asks and the fee written; crossing, the most it pays"), "{out}");
}

/// `book`: one book, every order on one price axis ranked by price alone (at one price the one that landed first), each
/// fee as its taker pays it; `--fee-bps N` (0 by default, read as an order's number) shows only the lines whose fee their
/// taker pays is N or less (below zero, only the lines that pay it at least that much); two that cross in price and whose numbers sum below nothing said; the market
/// file's `fee_book_bps` read no more.
#[test]
fn the_book_is_one_book_and_reads_no_fee_books() {
    let mut h = H::new("book");
    let w = World::new(&mut h, Some("2"));
    let (a, b, c) = (h.key("a"), h.key("b"), h.key("c"));
    let book = h.p("book");
    std::fs::create_dir_all(&book).unwrap();
    let put = |h: &mut H, who: &str, dir: &str, price: &str, fee: &str, anchor: &str, daa: u64, name: &str| {
        let (d, out) = h.build(who, &["order", "place", "--lib-unchecked", "--direction", dir, "--market", &w.market, "--units", "4", "--price", price, "--margin", "20", "--anchor", anchor, "--registry", &w.registry, "--script", &w.place, "--fee-bps", fee, "--expiry", "900000", "--daa", "30000"]);
        assert!(out.contains("names fee books (`fee_book_bps`): it is read no more"), "{out}");
        std::fs::copy(h.obj(&d, "bilateral-order", daa), format!("{book}/{name}.json")).unwrap();
    };
    // Asks: two shorts at 10, the later one asking 1 bp (whoever buys it pays); a short at 11 that pays 1 bp.
    put(&mut h, &b, "short", "10", "0", &w.anchors[0], 30_200, "s10-late");
    put(&mut h, &c, "short", "10", "-1", &w.anchors[1], 30_100, "s10-early");
    put(&mut h, &b, "short", "11", "1", &w.anchors[2], 30_150, "s11");
    // A bid at 10.5 that pays at most 0.5 bp: it crosses the shorts at 10 in price; with the one asking 1 bp it is apart.
    put(&mut h, &a, "long", "10.5", "0.5", &w.anchors[3], 30_300, "l105");
    // (The lines of the asks, the mark under a line `buy` would not take aside: review IR20-6.)
    let asks_of = |out: &str| -> Vec<String> { out.lines().skip_while(|l| !l.starts_with("ASKS")).skip(1).take_while(|l| !l.starts_with("BIDS")).filter(|l| !l.trim_start().starts_with("NOT TAKEN")).map(String::from).collect() };
    // (The default filter, 0: the line that asks its taker 1 bp is not shown; the one that pays its taker is.)
    let out = h.ok(&["book", "--dir", &book, "--market", &w.market]);
    assert!(out.contains("ONE BOOK A MARKET"), "{out}");
    let asks = asks_of(&out);
    assert_eq!(asks.len(), 2, "{out}");
    assert!(asks[0].contains("no fee") && asks[1].contains("you are paid 1.00 bp a day"), "{out}");
    assert!(out.contains("NOT SHOWN: 1 line(s) whose fee their taker would pay is above --fee-bps 0.00 bp a day"), "{out}");
    assert!(out.contains("you are paid 0.50 bp a day"), "the bid that pays 0.5 bp shows: its taker is paid: {out}");
    // (Review IR20-4 and IR20-6: `buy` and `sell` with no --fee-bps take only a line of no fee: the one that pays is marked.)
    assert!(out.contains("NOT TAKEN by `buy` or `sell` with no --fee-bps: it pays you 1.00 bp a day, which makes your position a fee position"), "{out}");
    // (--fee-bps 1: every line, ranked by price alone, at 10 the one that landed first (30,100), asking 1 bp.)
    let out = h.ok(&["book", "--dir", &book, "--market", &w.market, "--fee-bps", "1"]);
    let asks = asks_of(&out);
    assert_eq!(asks.len(), 3, "{out}");
    assert!(asks[0].contains("you pay 1.00 bp a day"), "at 10 the one that landed first (30,100), asking 1 bp: {out}");
    assert!(asks[1].contains("no fee"), "then the later one at 10: {out}");
    assert!(asks[2].contains("you are paid 1.00 bp a day"), "the short at 11 pays its taker: {out}");
    assert!(!out.contains("NOT SHOWN") && !out.contains("NOT TAKEN by `buy` or `sell` at this --fee-bps: its fee, you are paid 1.00"), "every line within 1 bp either way is taken: {out}");
    assert!(out.contains("CROSSED, FEES APART: the ask at 10 KAS and the bid at 10.5 KAS cross in price and do not match: the long pays at most 0.50 bp a day and the short at most -1.00"), "{out}");
    assert!(out.contains("names fee books (`fee_book_bps`): it is read no more"), "{out}");
    // (--fee-bps -1: only the lines that pay their taker at least 1 bp: the short at 11; the bid paying 0.5 is not.)
    let out = h.ok(&["book", "--dir", &book, "--market", &w.market, "--fee-bps", "-1"]);
    let asks = asks_of(&out);
    assert!(asks.len() == 1 && asks[0].contains("you are paid 1.00 bp a day"), "{out}");
    assert!(out.contains("NOT SHOWN: 3 line(s) whose fee their taker would pay is above --fee-bps -1.00 bp a day") && !out.contains("you are paid 0.50 bp a day"), "{out}");
    // (--fee-max is the network fee's cap of the commands that send: book refuses it.)
    assert!(h.fail(&["book", "--dir", &book, "--market", &w.market, "--fee-max", "1"]).contains("fee-max"));
}

/// `buy` with no `--fee-bps` takes only a line of no fee (review IR20-4): it passes over one that pays it and one that
/// asks it to pay, saying each and the flag that takes it; with `--fee-bps 1` it takes the line that pays it 1 bp (within
/// 1 either way) and not the one asking 2, and places its crossing order at the level's price and fee, matched at once.
#[test]
fn a_buy_takes_lines_of_no_fee_alone_and_within_its_fee_bps() {
    let mut h = H::new("buy");
    let w = World::new(&mut h, None);
    let (b, c, me) = (h.key("b"), h.key("c"), h.key("me"));
    let book = h.p("book");
    std::fs::create_dir_all(&book).unwrap();
    // A resting short that pays 1 bp a day (its number 1): whoever buys it is paid.
    let (d, _) = h.build(&b, &["order", "place", "--lib-unchecked", "--direction", "short", "--market", &w.market, "--units", "4", "--price", "10", "--margin", "20", "--anchor", &w.anchors[0], "--registry", &w.registry, "--script", &w.place, "--fee-bps", "1", "--expiry", "900000", "--daa", "30000"]);
    std::fs::copy(h.obj(&d, "bilateral-order", 30_100), format!("{book}/pays.json")).unwrap();
    // A resting short that asks 2 bp a day (its number -2): whoever buys it pays.
    let (d, _) = h.build(&c, &["order", "place", "--lib-unchecked", "--direction", "short", "--market", &w.market, "--units", "4", "--price", "10", "--margin", "20", "--anchor", &w.anchors[1], "--registry", &w.registry, "--script", &w.place, "--fee-bps", "-2", "--expiry", "900000", "--daa", "30000"]);
    std::fs::copy(h.obj(&d, "bilateral-order", 30_090), format!("{book}/asks.json")).unwrap();
    let buy = |more: &[&str]| -> Vec<String> {
        let mut v: Vec<String> = ["buy", "--lib-unchecked", "--dir", &book, "--market", &w.market, "--units", "4", "--price", "11", "--margin", "20", "--anchor", &w.anchors[2], "--registry", &w.registry, "--scripts", &w.lib, "--daa", "30500"].iter().map(|s| s.to_string()).collect();
        v.extend(more.iter().map(|s| s.to_string()));
        v
    };
    let out = h.said_at(&me, 30_400, &strs(&buy(&[])));
    assert!(out.contains("passed over") && out.contains("it asks a holding fee, you pay 2.00 bp a day") && out.contains("`--fee-bps 2` takes it"), "{out}");
    assert!(out.contains("it pays you 1.00 bp a day, which makes your position a fee position") && out.contains("`--fee-bps 1` takes it"), "{out}");
    assert!(out.contains("your fee number is 0 (no fee)") && !out.contains("bought"), "{out}");
    let (_, out) = h.build_at(&me, 30_400, &strs(&buy(&["--fee-bps", "1"])));
    assert!(out.contains("its fee, you pay 2.00 bp a day, is beyond your --fee-bps 1.00 either way"), "{out}");
    assert!(out.contains("the level asks a holding fee: you are paid 1.00 bp a day (your order's number is exactly that"), "{out}");
    assert!(out.contains("bought 4 unit(s) at 10 KAS a unit") && out.contains("THE FEE: the short rests") && out.contains("the short pays 1.00 bp"), "{out}");
}

/// The fee's bound raised (docs/DESIGN-ONE-BOOK.md, 14): `order place --fee-bps 500` is placed and its payer is told,
/// before it signs, the same as a share of the price a year (1825 %), in the one book's note and the HOLDING FEE line;
/// 500.01 is refused either way; at 10 bp no year is said, at 10.01 it is; a side that is paid is told no year.
#[test]
fn the_fee_bound_is_500_bp_and_its_payer_is_told_the_year() {
    let mut h = H::new("bound");
    let w = World::new(&mut h, None);
    let (a, b) = (h.key("a"), h.key("b"));
    let place = |dir: &str, fee: &str, anchor: &str| -> Vec<String> {
        ["order", "place", "--lib-unchecked", "--direction", dir, "--market", &w.market, "--units", "4", "--price", "10", "--margin", "20", "--anchor", anchor, "--registry", &w.registry, "--script", &w.place, "--fee-bps", fee, "--daa", "30000"].iter().map(|s| s.to_string()).collect()
    };
    let (_, out) = h.build(&a, &strs(&place("long", "500", &w.anchors[0])));
    assert!(out.contains("your fee number is 500.00 bp a day (you pay 500.00 bp a day; that is 1825 % of the price a year (a day's 500.00 bp times 365))"), "{out}");
    assert!(out.contains("HOLDING FEE: you pay 500.00 bp of the match's price a unit a day; that is 1825 % of the price a year"), "{out}");
    assert!(!out.contains("WARNING: at your limit"), "at 10 KAS a unit 500 bp fits the reference market's limit: {out}");
    for past in ["500.01", "-500.01"] {
        let err = h.refused(&a, &strs(&place("long", past, &w.anchors[1])));
        assert!(err.contains("is above 500 basis points a day in size"), "{err}");
    }
    let (_, out) = h.build(&a, &strs(&place("long", "10", &w.anchors[1])));
    assert!(out.contains("your fee number is 10.00 bp a day (you pay 10.00 bp a day)") && !out.contains("of the price a year"), "{out}");
    let (_, out) = h.build(&a, &strs(&place("long", "10.01", &w.anchors[2])));
    assert!(out.contains("(you pay 10.01 bp a day; that is 36.5365 % of the price a year"), "{out}");
    let (_, out) = h.build(&b, &strs(&place("short", "-500", &w.anchors[3])));
    assert!(out.contains("your fee number is -500.00 bp a day (you are paid 500.00 bp a day)") && !out.contains("of the price a year"), "{out}");
}

/// What a test stands on: a committee and its market (with `fee_book_bps` where given, as a market file written before
/// one book may say it); a library of the live forms and six anchors; the copies of the order's scripts.
struct World {
    market: String,
    lib: String,
    registry: String,
    anchors: Vec<String>,
    place: String,
    matcher: String,
}

impl World {
    fn new(h: &mut H, fee_books: Option<&str>) -> World {
        let funder = h.key("funder");
        let genesis = h.p("committee.json");
        h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &genesis]);
        let feed = h.p("feed.txt");
        std::fs::write(&feed, FEED).unwrap();
        let market = h.p("market.json");
        h.ok(&["market", "create", "--committee", &genesis, "--feed", &feed, "--out", &market]);
        if let Some(k) = fee_books {
            let mut v: Value = serde_json::from_str(&std::fs::read_to_string(&market).unwrap()).unwrap();
            v["fee_book_bps"] = json!(k);
            std::fs::write(&market, serde_json::to_string_pretty(&v).unwrap()).unwrap();
        }
        let (lib, out) = h.build(&funder, &["library", "create", "--form", "bilateral", "--anchors", "6"]);
        assert!(out.contains("132 scripts") && out.contains("13 KAS a copy"), "{out}");
        let txs: Vec<String> = out.lines().filter_map(|l| l.strip_prefix("written: ")).filter(|f| f.ends_with("-tx.json")).map(String::from).collect();
        let registry = txs[1].clone();
        let anchors = h.objs(&lib, "bilateral-anchor", 30_050);
        let s = |h: &H, n: &str| h.obj(&lib, &format!("script-{n}"), 30_050);
        World { place: s(h, "KpfOrderPlace"), matcher: s(h, "KpfOrderMatch"), market, lib, registry, anchors }
    }
}

fn strs(v: &[String]) -> Vec<&str> {
    v.iter().map(|s| s.as_str()).collect()
}
fn state(f: &str) -> BilateralObj {
    let v: Value = serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap();
    BilateralObj::decode(&from_hex(v["bilateral"].as_str().unwrap()).unwrap()).unwrap()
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
        let dir = std::env::temp_dir().join(format!("kpf-one-book-cli-{tag}-{}", std::process::id()));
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
        format!("{err}{out}")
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
        let txid = format!("{:064x}", 0x6b_0000u64 + self.n as u64);
        let path = self.p(&format!("funding-{}.json", self.n));
        std::fs::write(&path, serde_json::to_string(&json!([{ "txid": txid, "index": 0, "amount": 100_000u64 * KAS as u64, "daa": daa }])).unwrap()).unwrap();
        path
    }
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
        self.objs(dir, kind, daa).first().unwrap_or_else(|| panic!("no {kind} in {dir}")).clone()
    }
}

const FEED: &str = "kpf feed definition v1\nquantity: example underlying\nunit: KAS per whole unit\nsources: median of three named public sources\ntime: the price at the DAA score t0, mapped to the accepting block's timestamp\nsessions: always open\n";
