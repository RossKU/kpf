//! Review IR20 of one book a market at the command line (docs/DESIGN-ONE-BOOK.md), from files, with no node, as
//! `auditIR9_exposure_cli.rs` runs them. A test that shows a defect passes by asserting the behaviour as built, and says
//! AS BUILT where it does.
//!
//! - `ir20_2_*`: the exposure rule's taker (job `take`, on by default) judges a reserve's order by its price alone: an
//!   order at the market's price that pays 500 bp a day is neither taken nor said, where the same order 10 % off the
//!   price is taken (AS BUILT).
//! - `ir20_6_*`: `book` lists a reserve's order on the one book, the best ask; `buy` passes it over and does not say so,
//!   and buys the next line (AS BUILT).

use std::path::PathBuf;
use std::process::Command;

use serde_json::{json, Value};

const KAS: u64 = 100_000_000;

/// B's reserve R facing A: B behind R short 10 at 10, A long in the position with 20 KAS; the position, R after its take
/// (both landed at 30,900). (As `auditIR9_exposure_cli.rs`.)
fn facing(h: &mut H, lib: &Lib, market: &str, b: &str, a: &str, funder: &str) -> (String, String, String) {
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (d, _) = h.build(b, &["reserve", "open", "--form", "bilateral", "--market", market, "--held", "300", "--lib", &lib.genesis, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &s(h, "KpfResOpenBilateral")]);
    let r = h.obj(&d, "either-reserve", 30_100);
    let (d, _) = h.build(b, &["order", "place", "--reserve", &r, "--direction", "short", "--market", market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &s(h, "KpfOrderPlace")]);
    let short = h.obj(&d, "either-order", 30_200);
    let (d, _) = h.build(a, &["order", "place", "--takes-behind", "--margin", "20", "--direction", "long", "--market", market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[2], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &s(h, "KpfOrderPlace")]);
    let long = h.obj(&d, "either-order", 30_200);
    let takes = h.objs(&lib.dir, "script-KpfResTakeLeg", 30_050);
    let (d, _) = h.build(funder, &["order", "match", "--long", &long, "--short", &short, "--reserve", &r, "--take", &takes[0], "--script", &s(h, "KpfOrderMatchBehind")]);
    let pos = h.obj(&d, "either-position", 30_900);
    let r2 = h.obj(&d, "either-reserve", 30_900);
    (r, pos, r2)
}

/// `f` copied into `dir`, landed at `daa`.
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
fn round(h: &H, lib: &Lib, a: &str, funder: &str, coins: &str, feed_arg: &str, w: &str, daa: &str) -> String {
    let v = vec!["executor", "run", "--dir", w, "--keys", a, "--key", a, "--bond-max", "100", "--scripts", &lib.dir, "--daa", daa, "--rounds", "1", "--funder", funder, "--funding", coins, "--out-dir", w, "--feed-log", feed_arg, "--anchor", &lib.anchors[11], "--registry", &lib.registry];
    h.ok(&v)
}

fn feed_line(tick: u64, p: u64) -> String {
    format!("{}\n", json!({"tick": tick, "t": 1_700_000_000_000u64 + tick * 100, "p": p}))
}

// ---------------------------------------------------------------- IR20-2

/// IR20-2, AS BUILT. A faces B's reserve R (300 KAS; A long 10 at 10, R's side short); the market reads 10. B places,
/// behind R, an order long 10 at 10, the market's price, paying 500 bp a day (5 KAS a day on 100 KAS of notional, 150 KAS
/// over the thirty days R holds): whoever takes it is paid 5 KAS a day by R, and A, already long 10 at 10, would hold
/// nothing at risk. A's loop (job take, its defaults) neither takes it nor says it. The same order at 11 KAS, 10 % off
/// the market, is taken.
#[test]
fn ir20_2_the_take_job_leaves_a_fee_gift_at_the_markets_price() {
    let mut h = H::new("ir20-gift");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (_, pos, r2) = facing(&mut h, &lib, &market, &b, &a, &funder);
    let feed = h.p("feed.log");
    std::fs::write(&feed, feed_line(31_500, 10)).unwrap();
    let feed_arg = format!("{market}={feed}");
    let coins = h.funding_at(1_000, 30_000);
    // (At the market's price, paying 500 bp a day.)
    let (d, out) = h.build(&b, &["order", "place", "--reserve", &r2, "--direction", "long", "--market", &market, "--units", "10", "--price", "10", "--fee-bps", "500", "--positions", "2", "--anchor", &lib.anchors[3], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlace")]);
    assert!(out.contains("500.00 bp a day"), "{out}");
    let gift = h.obj(&d, "either-order", 31_000);
    let w1 = folder(&h, "w1", &pos, &r2, &[&gift]);
    let out = round(&h, &lib, &a, &funder, &coins, &feed_arg, &w1, "31500");
    assert!(!out.contains("your crossing order") && !out.contains("took:"), "AS BUILT: not taken: {out}");
    assert!(!out.contains("order long 10 at 10 KAS"), "AS BUILT: not said: {out}");
    assert!(h.objs_if(&format!("{w1}/dry-run"), "either-order").is_empty(), "AS BUILT: no crossing order: {out}");
    // (The same 10 % off the market's price: taken.)
    let (d, _) = h.build(&b, &["order", "place", "--reserve", &r2, "--direction", "long", "--market", &market, "--units", "10", "--price", "11", "--fee-bps", "500", "--positions", "2", "--anchor", &lib.anchors[4], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlace")]);
    let off = h.obj(&d, "either-order", 31_000);
    let w2 = folder(&h, "w2", &pos, &r2, &[&off]);
    let out = round(&h, &lib, &a, &funder, &coins, &feed_arg, &w2, "31500");
    assert!(out.contains("is 10.0 % off the market's 10 KAS") && out.contains("your crossing order short 10 at 11 KAS is placed"), "{out}");
    println!("IR20-2: at the market's price, 500 bp a day: not taken, not said; at 11 KAS: taken");
}

// ---------------------------------------------------------------- IR20-6

/// IR20-6, AS BUILT. On the one book: B's reserve R rests a short 4 at 9.25 (no fee); C's short in the position 4 at 10.
/// `book` lists R's at 9.25 as the best ask. `buy --units 4 --price 11` buys C's at 10, and says nothing of R's.
#[test]
fn ir20_6_buy_passes_over_a_reserves_order_unsaid() {
    let mut h = H::new("ir20-buy");
    let (funder, b, c, me) = (h.key("funder"), h.key("b"), h.key("c"), h.key("me"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (d, _) = h.build(&b, &["reserve", "open", "--form", "bilateral", "--market", &market, "--held", "300", "--lib", &lib.genesis, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &s(&h, "KpfResOpenBilateral")]);
    let r = h.obj(&d, "either-reserve", 30_100);
    let (d, _) = h.build(&b, &["order", "place", "--reserve", &r, "--direction", "short", "--market", &market, "--units", "4", "--price", "9.25", "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlace")]);
    let ro = h.obj(&d, "either-order", 30_200);
    let (d, _) = h.build(&c, &["order", "place", "--direction", "short", "--market", &market, "--units", "4", "--price", "10", "--margin", "20", "--anchor", &lib.anchors[2], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlace"), "--expiry", "900000", "--daa", "30000"]);
    let co = h.obj(&d, "bilateral-order", 30_150);
    let book = h.p("book");
    std::fs::create_dir_all(&book).unwrap();
    into(&book, &r, 30_100);
    into(&book, &ro, 30_200);
    into(&book, &co, 30_150);
    let out = h.ok(&["book", "--dir", &book, "--market", &market]);
    let asks: Vec<&str> = out.lines().skip_while(|l| !l.starts_with("ASKS")).skip(1).take_while(|l| !l.starts_with("BIDS")).collect();
    assert_eq!(asks.len(), 2, "{out}");
    assert!(asks[0].contains("9.25") && asks[0].contains("behind"), "the reserve's order the best ask: {out}");
    let (_, out) = h.build_at(&me, 30_400, &["buy", "--dir", &book, "--market", &market, "--units", "4", "--price", "11", "--margin", "20", "--anchor", &lib.anchors[3], "--registry", &lib.registry, "--scripts", &lib.dir, "--daa", "30500"]);
    assert!(out.contains("bought 4 unit(s) at 10 KAS a unit"), "{out}");
    assert!(!out.contains("9.25"), "AS BUILT: the reserve's order at 9.25 is passed over unsaid: {out}");
    println!("IR20-6: book's best ask 9.25 (behind a reserve); buy took 10 and said nothing of 9.25");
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
        let txid = format!("{:064x}", 0xe20_0000u64 + self.n as u64);
        let path = self.p(&format!("funding-{}.json", self.n));
        std::fs::write(&path, serde_json::to_string(&json!([{ "txid": txid, "index": 0, "amount": kas * KAS, "daa": daa }])).unwrap()).unwrap();
        path
    }
    fn build_at(&mut self, funder: &str, daa: u64, args: &[&str]) -> (String, String) {
        let fund = self.funding_at(100_000, daa);
        self.n += 1;
        let out = self.p(&format!("out{}", self.n));
        let mut a: Vec<&str> = args.to_vec();
        a.extend(["--funder", funder, "--funding", &fund, "--out-dir", &out]);
        let stdout = self.ok(&a);
        assert!(stdout.contains("not submitted"), "{stdout}");
        (format!("{out}/dry-run"), stdout)
    }
    fn build(&mut self, funder: &str, args: &[&str]) -> (String, String) {
        self.build_at(funder, 0, args)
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
