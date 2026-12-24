//! The exposure rule at the command line (docs/RESEARCH-RESERVE-EXPOSURE.md, built after rebuild D): an order behind a
//! reserve is told the wait before it is signed, shows its terms whole, and asks the maintenance of counter margin and
//! no more (review IR9-1); `show` says when it is takeable; `order match` before then is refused; `buy` with a reserve
//! rests an order and says so, never crossing at once. And the participant's own loop, facing a reserve, takes that
//! reserve's off-market order: its crossing order placed 100 DAA before the rest's end at the reserve's limit, the match
//! sent at the rest's end, and what it took said; within a budget, at its limit alone (review IR20); a delegate never
//! takes. From files, with no node.

use std::path::PathBuf;
use std::process::Command;

use serde_json::{json, Value};

const KAS: u64 = 100_000_000;

/// B's reserve R facing A: B behind R short 10 at 10, A long in the position with 20 KAS; the position, R after its take
/// (both landed at 30,900), and the files of the world.
fn facing(h: &mut H, lib: &Lib, market: &str, b: &str, a: &str, funder: &str) -> (String, String, String) {
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (d, _) = h.build(b, &["reserve", "open", "--form", "bilateral", "--market", market, "--held", "300", "--lib", &lib.genesis, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &s(h, "KpfResOpenBilateral")]);
    let r = h.obj(&d, "either-reserve", 30_100);
    let (d, _) = h.build(b, &["order", "place", "--lib-unchecked", "--reserve", &r, "--direction", "short", "--market", market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &s(h, "KpfOrderPlace")]);
    let short = h.obj(&d, "either-order", 30_200);
    let (d, _) = h.build(a, &["order", "place", "--takes-behind", "--margin", "20", "--direction", "long", "--market", market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[2], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &s(h, "KpfOrderPlace")]);
    let long = h.obj(&d, "either-order", 30_200);
    let takes = h.objs(&lib.dir, "script-KpfResTakeLeg", 30_050);
    let (d, out) = h.build(funder, &["order", "match", "--long", &long, "--short", &short, "--reserve", &r, "--take", &takes[0], "--script", &s(h, "KpfOrderMatchBehind")]);
    assert!(out.contains("takeable from DAA 30800"), "the match's lock time: {out}");
    let pos = h.obj(&d, "either-position", 30_900);
    let r2 = h.obj(&d, "either-reserve", 30_900);
    (r, pos, r2)
}

/// What an order behind a reserve is told and held to, `show`, `order match` before its time, and a `buy` that rests.
#[test]
fn the_wait_is_told_and_a_buy_with_a_reserve_rests() {
    let mut h = H::new("told");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market();
    let lib = h.lib(&funder, 10);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (d, _) = h.build(&b, &["reserve", "open", "--form", "bilateral", "--market", &market, "--held", "300", "--lib", &lib.genesis, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &s(&h, "KpfResOpenBilateral")]);
    let r = h.obj(&d, "either-reserve", 30_100);
    let place = |h: &mut H, extra: &[&str], k: usize| -> (bool, String, String, String) {
        let fund = h.funding_at(100_000, 0);
        let out = h.p(&format!("place{k}"));
        let mut v = vec!["order", "place", "--lib-unchecked", "--reserve", r.as_str(), "--direction", "long", "--market", &market, "--units", "10", "--price", "20", "--anchor", &lib.anchors[k], "--registry", &lib.registry, "--funder", &b, "--funding", &fund, "--out-dir", &out];
        let sc = s(h, "KpfOrderPlace");
        v.extend(["--script", &sc]);
        v.extend(extra);
        let (ok, o, err) = h.run(&v);
        (ok, o, err, format!("{out}/dry-run"))
    };
    let (ok, out, _, d) = place(&mut h, &[], 1);
    assert!(ok, "{out}");
    let told = out.find("THE WAIT").expect("the wait told");
    assert!(told < out.find("== order place").expect("the signed transaction"), "told before it is signed: {out}");
    assert!(out.contains("your order can be traded one minute (600 DAA) after it lands, and then by anyone, at its own limit. A price far from the market is a gift to whoever trades first"), "{out}");
    let bo = h.obj(&d, "either-order", 30_200);
    let shown = h.ok(&["show", "--object", &bo]);
    assert!(shown.contains("takeable by anyone from DAA 30800 (it landed at 30200"), "{shown}");
    // Its counter margin above the maintenance (500 basis points here: review IR9-1), or an expiry inside the rest and 600.
    let (ok, _, err, _) = place(&mut h, &["--counter-margin-bps", "501"], 2);
    assert!(!ok && err.contains("at most 500 basis points of counter margin, the maintenance"), "{err}");
    let (ok, _, err, _) = place(&mut h, &["--expiry", "31700", "--daa", "30500"], 2);
    assert!(!ok && err.contains("its expiry is at least 1200 DAA after it lands"), "{err}");
    let (ok, out, _, _) = place(&mut h, &["--counter-margin-bps", "500", "--expiry", "31800", "--daa", "30500"], 3);
    assert!(ok, "at the cap, and an expiry 1,300 DAA on: {out}");
    // A's crossing order in the position; the match before B's order's rest is refused, at its end taken.
    let (d, _) = h.build(&a, &["order", "place", "--takes-behind", "--margin", "20", "--direction", "short", "--market", &market, "--units", "10", "--price", "20", "--anchor", &lib.anchors[4], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &s(&h, "KpfOrderPlace")]);
    let ao = h.obj(&d, "either-order", 30_150);
    let takes = h.objs(&lib.dir, "script-KpfResTakeLeg", 30_050);
    let err = h.refused(&funder, &["order", "match", "--long", &bo, "--short", &ao, "--reserve", &r, "--take", &takes[0], "--script", &s(&h, "KpfOrderMatchBehind"), "--daa", "30799"]);
    assert!(err.contains("is takeable from DAA 30800") && err.contains("now is 30799"), "{err}");
    let (d, out) = h.build(&funder, &["order", "match", "--long", &bo, "--short", &ao, "--reserve", &r, "--take", &takes[0], "--script", &s(&h, "KpfOrderMatchBehind"), "--daa", "30800"]);
    assert!(out.contains("takeable from DAA 30800") && out.contains("a position of 249 bytes"), "{out}");
    assert_eq!(h.objs(&d, "either-position", 30_900).len(), 1);
    // `buy` with a reserve: B's buy meets A's resting sell at 12 by an order at 12 that rests; nothing is matched at once.
    let book = h.p("book");
    std::fs::create_dir_all(&book).unwrap();
    let (d, _) = h.build(&a, &["order", "place", "--takes-behind", "--margin", "20", "--direction", "short", "--market", &market, "--units", "10", "--price", "12", "--anchor", &lib.anchors[5], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &s(&h, "KpfOrderPlace")]);
    let resting = h.obj(&d, "either-order", 30_700);
    std::fs::copy(&resting, format!("{book}/{}", PathBuf::from(&resting).file_name().unwrap().to_string_lossy())).unwrap();
    let (d, out) = h.build(&b, &["buy", "--lib-unchecked", "--reserve", &r, "--dir", &book, "--market", &market, "--units", "10", "--price", "13", "--anchor", &lib.anchors[6], "--registry", &lib.registry, "--scripts", &lib.dir, "--take", &takes[0]]);
    assert!(out.contains("THE WAIT") && out.contains("YOUR ORDER RESTS at 12 KAS") && out.contains("from 600 DAA after it lands anyone may take it"), "{out}");
    assert!(!out.contains("bought 10 unit(s)") && h.objs(&d, "either-position", 31_000).is_empty(), "nothing matched at once: {out}");
    let mine = h.obj(&d, "either-order", 31_000);
    assert_eq!(read(&mine)["owner"], read(&bo)["owner"], "B's order");
    let (_, out) = h.build(&funder, &["order", "match", "--long", &mine, "--short", &resting, "--reserve", &r, "--take", &takes[0], "--script", &s(&h, "KpfOrderMatchBehind"), "--daa", "31600"]);
    assert!(out.contains("a position of 249 bytes: A behind reserve") && out.contains("10 units at 12 KAS"), "matched a minute on, at the order's own limit: {out}");
}

/// The participant's own loop takes an off-market order of a reserve it faces (the founder's word of 7 December 2026).
/// A faces B's reserve R. B places an order behind R, long 10 at 20, while A's feed reads 10. A's loop, at its first
/// round, judges it and says when it places its crossing order: 100 DAA before the rest's end (review IR9-4); at that
/// round it places a crossing order of A's short 10 at 20, sized to its budget, and says why; at a round before the
/// rest's end it waits; at the rest's end it sends the match at the reserve's limit and says what it took. Each round
/// reads a fresh feed (review IR9-5).
/// With a budget that covers no take of it at its limit (the price every match of it writes) nothing is placed. A delegate
/// never takes.
#[test]
fn the_loop_takes_an_off_market_order_of_a_reserve_it_faces() {
    let mut h = H::new("take");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market();
    let lib = h.lib(&funder, 10);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (_, pos, r2) = facing(&mut h, &lib, &market, &b, &a, &funder);
    // (Two positions' leasts: a part of it may be taken, its rest keeping one.)
    let (d, out) = h.build(&b, &["order", "place", "--lib-unchecked", "--reserve", &r2, "--direction", "long", "--market", &market, "--units", "10", "--price", "20", "--positions", "2", "--anchor", &lib.anchors[3], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlace")]);
    assert!(out.contains("THE WAIT"), "{out}");
    let off = h.obj(&d, "either-order", 31_000);
    let feed = h.p("feed.log");
    std::fs::write(&feed, format!("{}\n", json!({"tick": 31000, "t": 1_700_000_000_000u64, "p": 10}))).unwrap();
    let feed_arg = format!("{market}={feed}");
    let into = |dir: &str, f: &str, daa: u64| -> String {
        let mut v = read(f);
        v["daa"] = json!(daa);
        let p = format!("{dir}/{}", PathBuf::from(f).file_name().unwrap().to_string_lossy());
        std::fs::write(&p, serde_json::to_string_pretty(&v).unwrap()).unwrap();
        p
    };
    let coins = h.funding_at(1_000, 30_000);
    let round = |h: &H, w: &str, daa: &str, extra: &[&str]| -> String {
        let mut v = vec!["executor", "run", "--dir", w, "--keys", &a, "--key", &a, "--bond-max", "100", "--scripts", &lib.dir, "--daa", daa, "--rounds", "1", "--funder", &funder, "--funding", &coins, "--out-dir", w, "--feed-log", &feed_arg, "--anchor", &lib.anchors[4], "--registry", &lib.registry];
        v.extend(extra);
        h.ok(&v)
    };
    let w = h.p("w");
    std::fs::create_dir_all(&w).unwrap();
    for (f, daa) in [(&pos, 30_900), (&r2, 30_900), (&off, 31_000)] {
        into(&w, f, daa);
    }
    let out = round(&h, &w, "31100", &[]);
    assert!(out.contains("jobs keep,watch,take"), "the taker is on by default in the participant's own loop: {out}");
    assert!(out.contains("take: the reserve ") && out.contains("'s order long 10 at 20 KAS is 100.0 % off the market's 10 KAS (your feed at DAA 31000)") && out.contains("your crossing order is placed from DAA 31500, 100 DAA before the rest's end at 31600"), "{out}");
    assert!(!std::path::Path::new(&format!("{w}/dry-run")).exists(), "nothing placed a minute early: {out}");
    let fresh = |tick: u64| std::fs::write(&feed, format!("{}\n", json!({"tick": tick, "t": 1_700_000_000_000u64 + tick * 100, "p": 10}))).unwrap();
    fresh(31_500);
    let out = round(&h, &w, "31500", &[]);
    assert!(out.contains("your crossing order short 10 at 20 KAS is placed at its own limit, to take it, with 10 KAS of margin; the match follows at the rest's end, DAA 31600"), "{out}");
    let placed = h.objs(&format!("{w}/dry-run"), "either-order", 31_200);
    assert_eq!(placed.len(), 1, "A's crossing order: {out}");
    assert_eq!(read(&placed[0])["owner"], read(&a)["publicKey"], "the crossing order is A's");
    assert_eq!(read(&placed[0])["sid"], json!("0000000000000000000000000000000000000000000000000000000000000000"), "in the position");
    into(&w, &placed[0], 31_200);
    std::fs::remove_dir_all(format!("{w}/dry-run")).unwrap();
    let out = round(&h, &w, "31550", &[]);
    assert!(out.contains("waits for its rest's end: takeable from DAA 31600") && !out.contains("took:"), "{out}");
    assert!(!std::path::Path::new(&format!("{w}/dry-run")).exists(), "nothing sent, no second crossing order: {out}");
    fresh(31_700);
    let out = round(&h, &w, "31700", &[]);
    assert!(out.contains("took: the reserve ") && out.contains("your side short 10 at 20 KAS against it, from DAA 31600; at the market and with 1 day(s) of its fee your gain is 100 KAS"), "{out}");
    let taken = h.objs(&format!("{w}/dry-run"), "either-position", 31_710);
    assert_eq!(taken.len(), 1, "the position of the take: {out}");
    // A budget of 5 KAS: the whole take asks 10 of counter margin and 20 of bond, so a part is taken (B's order has no
    // min fill, and two leasts): 1.67 units, 1.67 KAS of margin and 3.33 of bond.
    let w2 = h.p("w2");
    std::fs::create_dir_all(&w2).unwrap();
    for (f, daa) in [(&pos, 30_900), (&r2, 30_900), (&off, 31_000)] {
        into(&w2, f, daa);
    }
    fresh(31_500);
    let out = round(&h, &w2, "31500", &["--take-budget", "5"]);
    assert!(out.contains("your crossing order short 1.66666666 at 20 KAS is placed at its own limit, to take as much of it as --take-budget covers, with 1.66666666 KAS of margin"), "{out}");
    // B's order taken whole or not at all (its min fill all of it): the same budget covers no take at its limit, the price
    // every match of it writes (review IR20-1: no trade at the market's price is written), and nothing is placed; said.
    let (d, _) = h.build(&b, &["order", "place", "--lib-unchecked", "--reserve", &r2, "--direction", "long", "--market", &market, "--units", "10", "--price", "20", "--min-fill", "10", "--anchor", &lib.anchors[5], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlace")]);
    let whole = h.obj(&d, "either-order", 31_000);
    let w4 = h.p("w4");
    std::fs::create_dir_all(&w4).unwrap();
    for (f, daa) in [(&pos, 30_900), (&r2, 30_900), (&whole, 31_000)] {
        into(&w4, f, daa);
    }
    fresh(31_500);
    let out = round(&h, &w4, "31500", &["--take-budget", "5"]);
    assert!(out.contains("covers no take of it at its limit, the price every match of it writes") && !std::path::Path::new(&format!("{w4}/dry-run")).exists(), "{out}");
    // A budget of 0: nothing is placed.
    let w3 = h.p("w3");
    std::fs::create_dir_all(&w3).unwrap();
    for (f, daa) in [(&pos, 30_900), (&r2, 30_900), (&off, 31_000)] {
        into(&w3, f, daa);
    }
    let out = round(&h, &w3, "31500", &["--take-budget", "0"]);
    assert!(!out.contains("take: "), "{out}");
    // A delegate holds no key of the participant's: it never takes.
    let (ok, _, err) = h.run(&["executor", "run", "--dir", &w3, "--watch-for", &a, "--jobs", "keep,watch,take", "--scripts", &lib.dir, "--daa", "31100", "--rounds", "1", "--funder", &funder, "--funding", &coins, "--feed-log", &feed_arg]);
    assert!(!ok && err.contains("takes a reserve's order"), "{err}");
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
        let dir = std::env::temp_dir().join(format!("kpf-exposure-{tag}-{}", std::process::id()));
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
    fn market(&mut self) -> String {
        let funder = self.p("funder.key.json");
        let committee = self.p("committee.json");
        self.build(&funder, &["committee", "create", "--daa", "30000", "--out", &committee]);
        let feed = self.p("feed.txt");
        std::fs::write(&feed, FEED).unwrap();
        let market = self.p("market.json");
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
        let txid = format!("{:064x}", 0xe18_0000u64 + self.n as u64);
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
        self.objs(dir, kind, daa).first().unwrap_or_else(|| panic!("no {kind} in {dir}")).clone()
    }
}

fn read(f: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap()
}

const FEED: &str = "kpf feed definition v1\nquantity: example underlying\nunit: KAS per whole unit\nsources: median of three named public sources\ntime: the price at the DAA score t0, mapped to the accepting block's timestamp\nsessions: always open\n";
