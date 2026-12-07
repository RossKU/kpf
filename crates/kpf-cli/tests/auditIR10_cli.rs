//! Review IR10 of the corrections of review IR9 at the command line (docs/audit/REVIEW-IR10-ir9-and-legacy.md). From
//! files, with no node, as `auditIR9_exposure_cli.rs` runs them (its helpers copied). Each test passes on the code as it
//! is: where it shows a defect it asserts the present (wrong) behaviour and says so in its comment.
//!
//! - `ir10_2_*` (DEFECT, medium): an order behind a reserve whose expiry has passed is passed over by the loop of the
//!   side facing that reserve (job `take`), silently, while `show` says its expiry ends nothing and `order match` still
//!   builds its match: an order that was no gift while anyone could take it is a gift no loop takes once the market
//!   moves after its expiry. `order cancel` tells it may be refunded at its expiry, which the script no longer does.

#![allow(dead_code)]

use std::path::PathBuf;
use std::process::Command;

use serde_json::{json, Value};

const KAS: u64 = 100_000_000;

/// B's reserve R facing A: B behind R short 10 at 10, A long in the position with 20 KAS; the position, R after its take
/// (both landed at 30,900), and the files of the world. (As `exposure_cli.rs`.)
fn facing(h: &mut H, lib: &Lib, market: &str, b: &str, a: &str, funder: &str) -> (String, String, String) {
    facing_at(h, lib, market, b, a, funder, "10", "10", "300", [0, 1, 2])
}

/// The same of `units` at `price`, R holding `held`, through the anchors `k`.
#[allow(clippy::too_many_arguments)]
fn facing_at(h: &mut H, lib: &Lib, market: &str, b: &str, a: &str, funder: &str, units: &str, price: &str, held: &str, k: [usize; 3]) -> (String, String, String) {
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (d, _) = h.build(b, &["reserve", "open", "--form", "bilateral", "--market", market, "--held", held, "--lib", &lib.genesis, "--anchor", &lib.anchors[k[0]], "--registry", &lib.registry, "--script", &s(h, "KpfResOpenBilateral")]);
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

/// What the round sent, of `kind`, in its dry run; the dry run then cleared.
fn sent(h: &H, w: &str, kind: &str, daa: u64) -> Vec<String> {
    let d = format!("{w}/dry-run");
    let v = h.objs_if(&d, kind);
    for f in &v {
        into(w, f, daa);
    }
    let _ = std::fs::remove_dir_all(&d);
    v.iter().map(|f| format!("{w}/{}", PathBuf::from(f).file_name().unwrap().to_string_lossy())).collect()
}

// ---------------------------------------------------------------- IR10-2: an expired order, passed over

/// DEFECT (IR10-2, medium), asserted as it is. A faces B's reserve R (A long 10 at 10 in the position, R's side short).
/// B's order behind R: long 10 at 20, its expiry 32,200 (1,200 DAA after it lands at 31,000, the least the take allows).
/// While anyone may take it (31,600 to 32,200) the market stands at 20: no gift, and A's loop places nothing. At 32,300,
/// after its expiry, the market is 10: the order is 100 % off it, a gift of 100 KAS to whoever sells to it. A's loop
/// passes it over without a word (`bwatch_either.rs`, take: `now >= lock + OPEN_DAA && o.expiry > 0 && now >=
/// o.expiry`), while `show` says the expiry ends nothing, and C's crossing order and `order match` at 32,400 build the
/// match. `order cancel` tells "cancelled, or refunded at its expiry, no sooner than 1,200 DAA": the script refunds an
/// order that names a reserve only once it is ninety days idle.
#[test]
fn ir10_2_the_loop_passes_over_an_expired_order_still_matched() {
    let mut h = H::new("ir10-expired");
    let (funder, a, b, c) = (h.key("funder"), h.key("a"), h.key("b"), h.key("c"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (_, pos, r2) = facing(&mut h, &lib, &market, &b, &a, &funder);
    let (d, _) = h.build(&b, &["order", "place", "--reserve", &r2, "--direction", "long", "--market", &market, "--units", "10", "--price", "20", "--positions", "2", "--expiry", "32200", "--anchor", &lib.anchors[3], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlaceBehind")]);
    let off = h.obj(&d, "either-order", 31_000);
    let shown = h.ok(&["show", "--object", &off]);
    assert!(shown.contains("its expiry, DAA 32200, ends nothing"), "{shown}");
    let cs = s(&h, "KpfOrderCancelBehind");
    let (_, told) = h.build(&b, &["order", "cancel", "--order", &off, "--reserve", &r2, "--script", &cs, "--daa", "32200"]);
    assert!(told.contains("it is cancelled, or refunded at its expiry, no sooner than 1,200 DAA"), "DEFECT: the told line says a refund at the expiry: {told}");
    // While anyone may take it, the market stands at its limit.
    let feed = h.p("feed.log");
    std::fs::write(&feed, feed_line(31_500, 20)).unwrap();
    let feed_arg = format!("{market}={feed}");
    let coins = h.funding_at(1_000, 30_000);
    let w = folder(&h, "w", &pos, &r2, &[&off]);
    let out = round(&h, &lib, &a, &funder, &coins, &feed_arg, &w, "31600", &[]);
    assert!(!out.contains("your crossing order") && !std::path::Path::new(&format!("{w}/dry-run")).exists(), "no gift, nothing placed: {out}");
    // After its expiry the market falls to 10.
    std::fs::write(&feed, feed_line(31_500, 20) + &feed_line(32_300, 10)).unwrap();
    let out = round(&h, &lib, &a, &funder, &coins, &feed_arg, &w, "32300", &[]);
    println!("A's loop at 32,300, the order 100 % off the market:\n{out}");
    assert!(!out.contains("your crossing order") && !out.contains("100.0 % off") && !std::path::Path::new(&format!("{w}/dry-run")).exists(), "DEFECT: the loop passes the expired order over, silently: {out}");
    // The same order, matched by hand.
    let (d, _) = h.build(&c, &["order", "place", "--takes-behind", "--margin", "10", "--direction", "short", "--market", &market, "--units", "10", "--price", "20", "--anchor", &lib.anchors[4], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &s(&h, "KpfOrderPlaceBehind")]);
    let co = h.obj(&d, "either-order", 32_300);
    let takes = h.objs(&lib.dir, "script-KpfResTakeLeg", 30_050);
    let (d, out) = h.build(&c, &["order", "match", "--long", &off, "--short", &co, "--reserve", &r2, "--take", &takes[0], "--script", &s(&h, "KpfOrderMatchBehind"), "--daa", "32400"]);
    assert!(!h.objs(&d, "either-position", 32_410).is_empty(), "the match of the expired order is built: {out}");
    println!("C's match of B's expired order at 32,400 built: short 10 at 20 with the market at 10");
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
        assert!(!ok, "kpf {a:?} should have failed:
{out}");
        err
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
