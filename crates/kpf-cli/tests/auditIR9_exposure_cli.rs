//! Review IR9 of the exposure rule (commit 6346ded) at the command line. Each test shows a path of the loop's taker
//! (`executor run`, job `take`, on by default) that the review found; it passes when the path works as the review says.
//! From files, with no node, as `exposure_cli.rs` runs them.
//!
//! - `ir9_2_*`: orders of a reserve that the facing loop passes over, each said and nothing placed, while the owner's
//!   friend takes them with the tool: a fee book of 1 bp a day, which every market names by default; a market the loop has no feed of; an order taken
//!   whole whose take and trade at the market both ask more than the default budget. And `ir2_3`'s P4 (one unit at
//!   1,900), which the default budget only trades at the market.
//! - `ir9_4_*`: the loop's crossing order stands once the reserve's order is no longer off the market. The market moves
//!   through the reserve's limit; the loop neither matches nor cancels; the reserve's own rested order is matched with
//!   it at the old limit.
//! - `ir9_5_*`: the loop judges against its feed's newest reading of any age: a reading 30,100 DAA old is taken as the
//!   market.

use std::path::PathBuf;
use std::process::Command;

use serde_json::{json, Value};

const KAS: u64 = 100_000_000;

/// B's reserve R facing A: B behind R short 10 at 10, A long in the position with 20 KAS; the position, R after its take
/// (both landed at 30,900), and the files of the world. (As `exposure_cli.rs`.)
fn facing(h: &mut H, lib: &Lib, market: &str, b: &str, a: &str, funder: &str) -> (String, String, String) {
    facing_at(h, lib, market, b, a, funder, "10", "10", [0, 1, 2])
}

/// The same of `units` at `price`, through the anchors `k`.
#[allow(clippy::too_many_arguments)]
fn facing_at(h: &mut H, lib: &Lib, market: &str, b: &str, a: &str, funder: &str, units: &str, price: &str, k: [usize; 3]) -> (String, String, String) {
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (d, _) = h.build(b, &["reserve", "open", "--form", "bilateral", "--market", market, "--held", "300", "--lib", &lib.genesis, "--anchor", &lib.anchors[k[0]], "--registry", &lib.registry, "--script", &s(h, "KpfResOpenBilateral")]);
    let r = h.obj(&d, "either-reserve", 30_100);
    let (d, _) = h.build(b, &["order", "place", "--reserve", &r, "--direction", "short", "--market", market, "--units", units, "--price", price, "--anchor", &lib.anchors[k[1]], "--registry", &lib.registry, "--script", &s(h, "KpfOrderPlaceBehind")]);
    let short = h.obj(&d, "either-order", 30_200);
    let (d, _) = h.build(a, &["order", "place", "--takes-behind", "--margin", "20", "--direction", "long", "--market", market, "--units", units, "--price", price, "--anchor", &lib.anchors[k[2]], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &s(h, "KpfOrderPlaceBehind")]);
    let long = h.obj(&d, "either-order", 30_200);
    let takes = h.objs(&lib.dir, "script-KpfResTakeLeg", 30_050);
    let (d, out) = h.build(funder, &["order", "match", "--long", &long, "--short", &short, "--reserve", &r, "--take", &takes[0], "--script", &s(h, "KpfOrderMatchBehind")]);
    assert!(out.contains("takeable from DAA 30800"), "the match's lock time: {out}");
    let pos = h.obj(&d, "either-position", 30_900);
    let r2 = h.obj(&d, "either-reserve", 30_900);
    (r, pos, r2)
}

/// `f` copied into the loop's folder `dir`, landed at `daa`.
fn into(dir: &str, f: &str, daa: u64) -> String {
    let mut v = read(f);
    v["daa"] = json!(daa);
    let p = format!("{dir}/{}", PathBuf::from(f).file_name().unwrap().to_string_lossy());
    std::fs::write(&p, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    p
}

/// A folder of the loop holding A's position, R and the orders given (landed at 31,000).
fn folder(h: &H, name: &str, pos: &str, r2: &str, orders: &[&str]) -> String {
    let w = h.p(name);
    std::fs::create_dir_all(&w).unwrap();
    into(&w, pos, 30_900);
    into(&w, r2, 30_900);
    for o in orders {
        into(&w, o, 31_000);
    }
    w
}

/// One round of A's own loop (`--keys`): its default jobs, the taker among them.
#[allow(clippy::too_many_arguments)]
fn round(h: &H, lib: &Lib, a: &str, funder: &str, coins: &str, feed_arg: &str, w: &str, daa: &str, extra: &[&str]) -> String {
    let mut v = vec!["executor", "run", "--dir", w, "--keys", a, "--key", a, "--bond-max", "100", "--scripts", &lib.dir, "--daa", daa, "--rounds", "1", "--funder", funder, "--funding", coins, "--out-dir", w, "--feed-log", feed_arg, "--anchor", &lib.anchors[11], "--registry", &lib.registry];
    v.extend(extra);
    h.ok(&v)
}

fn feed_line(tick: u64, p: u64) -> String {
    format!("{}\n", json!({"tick": tick, "t": 1_700_000_000_000u64 + tick * 100, "p": p}))
}

// ---------------------------------------------------------------- IR9-2: orders the facing loop passes over

/// A faces B's reserve R (300 KAS; A long 10 at 10, R's side short). A's loop runs with its defaults (job `take`, a budget of
/// 100 KAS) and a feed reading 10. Four orders of B behind R, each off the market, each in a folder of its own:
///
/// 1. long 10 at 20 in the fee book of 1 bp a day that every market names by default (`--fee-bps 1`): said, not taken,
///    nothing placed. C's crossing order of the same book is matched with it at the rest's end.
/// 2. long 10 at 20 on a second market of the same committee and terms, which R may back and of which A's loop has no
///    feed: not judged, nothing placed. C's match takes it (a new row of R).
/// 3. on a book at 100 KAS a unit (A long 2 at 100, R's side short), long 12 at 200, taken whole only (`--min-fill 12`),
///    asking the cap of counter margin (1,000 bp): its take asks 240 KAS and its bond, its trade at the market 120 KAS:
///    neither is within 100, so nothing is placed. C's match takes it.
/// 4. `ir2_3`'s P4, long 1 at 1,900: its take asks 95 KAS of counter margin and 378 of bond, so the loop only trades it
///    at the market (a crossing order at 10), which the owner sees within the rest and cancels (IR9-1).
#[test]
fn ir9_2_orders_the_facing_loop_passes_over() {
    let mut h = H::new("ir9-pass");
    let (funder, a, b, c) = (h.key("funder"), h.key("a"), h.key("b"), h.key("c"));
    let market = h.market("market.json", "feed.txt", FEED);
    let market2 = h.market("market2.json", "feed2.txt", FEED2);
    let lib = h.lib(&funder, 12);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (_, pos, r2) = facing(&mut h, &lib, &market, &b, &a, &funder);
    let feed = h.p("feed.log");
    std::fs::write(&feed, feed_line(31_000, 10)).unwrap();
    let feed_arg = format!("{market}={feed}");
    let coins = h.funding_at(1_000, 30_000);
    let takes = h.objs(&lib.dir, "script-KpfResTakeLeg", 30_050);
    let fee_takes = h.objs(&lib.dir, "script-KpfResTakeLegFee", 30_050);
    let placed = |h: &H, w: &str| h.objs_if(&format!("{w}/dry-run"), "either-order");

    // 1. The fee book of 1 bp a day every market names.
    let (d, out) = h.build(&b, &["order", "place", "--reserve", &r2, "--direction", "long", "--market", &market, "--units", "10", "--price", "20", "--fee-bps", "1", "--positions", "2", "--anchor", &lib.anchors[3], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlaceBehind")]);
    assert!(out.contains("THE WAIT"), "{out}");
    let fee_order = h.obj(&d, "either-order", 31_000);
    let w1 = folder(&h, "w1", &pos, &r2, &[&fee_order]);
    let out = round(&h, &lib, &a, &funder, &coins, &feed_arg, &w1, "31100", &[]);
    assert!(out.contains("jobs keep,watch,take"), "{out}");
    assert!(out.contains("is 100.0 % off the market's 10 KAS") && out.contains("an order of a fee book, which the loop does not take"), "said: {out}");
    assert!(placed(&h, &w1).is_empty() && !out.contains("your crossing order"), "nothing placed: {out}");
    let (d, _) = h.build(&c, &["order", "place", "--takes-behind", "--margin", "20", "--direction", "short", "--market", &market, "--units", "10", "--price", "20", "--fee-bps", "-1", "--anchor", &lib.anchors[4], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &s(&h, "KpfOrderPlaceBehind")]);
    let co = h.obj(&d, "either-order", 31_000);
    let (d, out) = h.build(&funder, &["order", "match", "--long", &fee_order, "--short", &co, "--reserve", &r2, "--take", &fee_takes[0], "--script", &s(&h, "KpfOrderMatchBehindFee"), "--daa", "31600"]);
    assert!(out.contains("a position of 249 bytes") && h.objs(&d, "either-position", 31_610).len() == 1, "C's match of the fee book's order: {out}");
    println!("1. a fee book of 1 bp a day: the loop said it and placed nothing; C's match of it is built at the rest's end");

    // 2. A second market of the same committee and terms, which A's loop has no feed of.
    let (d, _) = h.build(&b, &["order", "place", "--reserve", &r2, "--direction", "long", "--market", &market2, "--units", "10", "--price", "20", "--positions", "2", "--anchor", &lib.anchors[5], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlaceBehind")]);
    let other = h.obj(&d, "either-order", 31_000);
    let w2 = folder(&h, "w2", &pos, &r2, &[&other]);
    let out = round(&h, &lib, &a, &funder, &coins, &feed_arg, &w2, "31100", &[]);
    assert!(out.contains("is not judged: the feed of its market has no reading"), "said: {out}");
    assert!(placed(&h, &w2).is_empty() && !out.contains("your crossing order"), "nothing placed: {out}");
    let (d, _) = h.build(&c, &["order", "place", "--takes-behind", "--margin", "20", "--direction", "short", "--market", &market2, "--units", "10", "--price", "20", "--anchor", &lib.anchors[6], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &s(&h, "KpfOrderPlaceBehind")]);
    let co = h.obj(&d, "either-order", 31_000);
    let (d, out) = h.build(&funder, &["order", "match", "--long", &other, "--short", &co, "--reserve", &r2, "--take", &takes[0], "--script", &s(&h, "KpfOrderMatchBehind"), "--daa", "31600"]);
    assert!(out.contains("a position of 249 bytes") && h.objs(&d, "either-position", 31_610).len() == 1, "C's match on the second market: {out}");
    println!("2. a market the loop has no feed of: not judged; C's match of it is built at the rest's end");

    // 3. Whole only, at the cap of counter margin, above the budget both ways: a book at 100 KAS a unit (an order holds
    // at most 20 units at this scale, so at 10 KAS a unit its trade at the market never asks more than 20 KAS).
    let (_, pos3, r3) = facing_at(&mut h, &lib, &market, &b, &a, &funder, "2", "100", [7, 8, 9]);
    let (d, _) = h.build(&b, &["order", "place", "--reserve", &r3, "--direction", "long", "--market", &market, "--units", "12", "--price", "200", "--min-fill", "12", "--counter-margin-bps", "1000", "--anchor", &lib.anchors[10], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlaceBehind")]);
    let whole = h.obj(&d, "either-order", 31_000);
    let feed100 = h.p("feed100.log");
    std::fs::write(&feed100, feed_line(31_000, 100)).unwrap();
    let feed100_arg = format!("{market}={feed100}");
    let w3 = folder(&h, "w3", &pos3, &r3, &[&whole]);
    let out = round(&h, &lib, &a, &funder, &coins, &feed100_arg, &w3, "31100", &[]);
    assert!(out.contains("is 100.0 % off the market's 100 KAS") && out.contains("not taken: a take, or a trade at the market, asks more than --take-budget 100 KAS"), "said: {out}");
    assert!(placed(&h, &w3).is_empty(), "nothing placed: {out}");
    let (d, _) = h.build(&c, &["order", "place", "--takes-behind", "--margin", "241", "--margin-cap-bps", "1000", "--direction", "short", "--market", &market, "--units", "12", "--price", "200", "--anchor", &lib.anchors[11], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &s(&h, "KpfOrderPlaceBehind")]);
    let co = h.obj(&d, "either-order", 31_000);
    let (d, out) = h.build(&funder, &["order", "match", "--long", &whole, "--short", &co, "--reserve", &r3, "--take", &takes[0], "--script", &s(&h, "KpfOrderMatchBehind"), "--daa", "31600"]);
    assert!(out.contains("a position of 249 bytes") && h.objs(&d, "either-position", 31_610).len() == 1, "C's match of the whole order: {out}");
    println!("3. whole only above the budget: nothing placed; C's match of all 12 units at 200 (the market 100) is built at the rest's end");

    // 4. P4 at the default budget: only a trade at the market.
    let (d, _) = h.build(&b, &["order", "place", "--reserve", &r2, "--direction", "long", "--market", &market, "--units", "1", "--price", "1900", "--anchor", &lib.anchors[3], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlaceBehind")]);
    let p4 = h.obj(&d, "either-order", 31_000);
    let w4 = folder(&h, "w4", &pos, &r2, &[&p4]);
    let out = round(&h, &lib, &a, &funder, &coins, &feed_arg, &w4, "31100", &[]);
    assert!(out.contains("your crossing order short 1 at 10 KAS is placed at the market's price, which only trades it there (the budget covers no take)"), "{out}");
    println!("4. P4 (1 at 1,900) at the default budget: a trade at the market, not a take");
}

// ---------------------------------------------------------------- IR9-4: the crossing order stands

/// B's order behind R, long 10 at 20, lands at 31,000 while A's feed reads 10. A's loop places its crossing order, short 10
/// at 20 with 10 KAS of margin, within the rest. Before the rest's end the market moves to 25. At 31,700 and at 32,000
/// the loop finds B's order no longer off the market: it neither matches nor cancels, and says nothing of its crossing
/// order, which stands with no expiry. B's own order, rested, is then matched with it at 20 (`order match`, anyone sends
/// it): A is short 10 at 20 while its own feed reads 25: a loss of 50 KAS where its margin is 10.
#[test]
fn ir9_4_the_crossing_order_stands_when_the_market_moves_through_it() {
    let mut h = H::new("ir9-stands");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (_, pos, r2) = facing(&mut h, &lib, &market, &b, &a, &funder);
    let (d, _) = h.build(&b, &["order", "place", "--reserve", &r2, "--direction", "long", "--market", &market, "--units", "10", "--price", "20", "--positions", "2", "--anchor", &lib.anchors[3], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlaceBehind")]);
    let off = h.obj(&d, "either-order", 31_000);
    let feed = h.p("feed.log");
    std::fs::write(&feed, feed_line(31_000, 10)).unwrap();
    let feed_arg = format!("{market}={feed}");
    let coins = h.funding_at(1_000, 30_000);
    let w = folder(&h, "w", &pos, &r2, &[&off]);
    let out = round(&h, &lib, &a, &funder, &coins, &feed_arg, &w, "31100", &[]);
    assert!(out.contains("your crossing order short 10 at 20 KAS is placed at its own limit, to take it, with 10 KAS of margin"), "{out}");
    let mine = h.objs(&format!("{w}/dry-run"), "either-order", 31_200);
    assert_eq!(mine.len(), 1);
    let mine = into(&w, &mine[0], 31_200);
    std::fs::remove_dir_all(format!("{w}/dry-run")).unwrap();
    // The market moves through the reserve's limit.
    std::fs::write(&feed, feed_line(31_000, 10) + &feed_line(31_500, 25)).unwrap();
    for daa in ["31700", "32000"] {
        let out = round(&h, &lib, &a, &funder, &coins, &feed_arg, &w, daa, &[]);
        assert!(!out.contains("took:") && !out.contains("is cancelled") && !out.contains("your crossing order"), "at {daa} the loop neither takes nor cancels: {out}");
        assert!(!std::path::Path::new(&format!("{w}/dry-run")).exists(), "nothing sent at {daa}: {out}");
    }
    // B's own rested order is matched with A's crossing order at the old limit.
    let takes = h.objs(&lib.dir, "script-KpfResTakeLeg", 30_050);
    let (d, out) = h.build(&funder, &["order", "match", "--long", &off, "--short", &mine, "--reserve", &r2, "--take", &takes[0], "--script", &s(&h, "KpfOrderMatchBehind"), "--daa", "32000"]);
    assert!(out.contains("a position of 249 bytes") && out.contains("10 units at 20 KAS"), "{out}");
    assert_eq!(h.objs(&d, "either-position", 32_010).len(), 1);
    println!("A's crossing order, left standing, is matched at 20 with the market at 25: A short 10 at 20, a loss of 50 KAS where its margin is 10");
}

// ---------------------------------------------------------------- IR9-5: a stale reading

/// A's feed log's newest reading is of DAA 1,000, 30,100 DAA (50 minutes) before the round. The loop judges B's order
/// against it all the same, says "your feed at DAA 1000", and places a crossing order at the reserve's limit. Where the
/// market has moved to the reserve's limit or beyond, that crossing order is a loss (IR9-4's numbers).
#[test]
fn ir9_5_a_stale_feed_reading_is_taken_as_the_market() {
    let mut h = H::new("ir9-stale");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (_, pos, r2) = facing(&mut h, &lib, &market, &b, &a, &funder);
    let (d, _) = h.build(&b, &["order", "place", "--reserve", &r2, "--direction", "long", "--market", &market, "--units", "10", "--price", "20", "--positions", "2", "--anchor", &lib.anchors[3], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlaceBehind")]);
    let off = h.obj(&d, "either-order", 31_000);
    let feed = h.p("feed.log");
    std::fs::write(&feed, feed_line(1_000, 10)).unwrap();
    let feed_arg = format!("{market}={feed}");
    let coins = h.funding_at(1_000, 30_000);
    let w = folder(&h, "w", &pos, &r2, &[&off]);
    let out = round(&h, &lib, &a, &funder, &coins, &feed_arg, &w, "31100", &[]);
    assert!(out.contains("is 100.0 % off the market's 10 KAS (your feed at DAA 1000)"), "judged against a reading 30,100 DAA old: {out}");
    assert!(out.contains("your crossing order short 10 at 20 KAS is placed at its own limit"), "{out}");
    assert_eq!(h.objs(&format!("{w}/dry-run"), "either-order", 31_200).len(), 1);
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
    /// A market of the one committee (made once), of the feed definition `def`.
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
        let txid = format!("{:064x}", 0xe19_0000u64 + self.n as u64);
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
    /// The files of `kind` in `dir`, none where `dir` is not there.
    fn objs_if(&self, dir: &str, kind: &str) -> Vec<String> {
        if !std::path::Path::new(dir).exists() {
            return vec![];
        }
        let want = format!("-{}.json", kind.replace(' ', "-"));
        std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).filter(|p| p.to_string_lossy().ends_with(&want)).map(|p| p.display().to_string()).collect()
    }
    fn obj(&self, dir: &str, kind: &str, daa: u64) -> String {
        self.objs(dir, kind, daa).first().unwrap_or_else(|| panic!("no {kind} in {dir}")).clone()
    }
}

fn read(f: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap()
}

const FEED: &str = "kpf feed definition v1\nquantity: example underlying\nunit: KAS per whole unit\nsources: median of three named public sources\ntime: the price at the DAA score t0, mapped to the accepting block's timestamp\nsessions: always open\n";
const FEED2: &str = "kpf feed definition v1\nquantity: a second example underlying\nunit: KAS per whole unit\nsources: median of three named public sources\ntime: the price at the DAA score t0, mapped to the accepting block's timestamp\nsessions: always open\n";
