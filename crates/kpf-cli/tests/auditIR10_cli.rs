//! Review IR10 of the corrections of review IR9 at the command line (docs/audit/REVIEW-IR10-ir9-and-legacy.md), turned by
//! the corrections of review IR10 (docs/RESEARCH-RESERVE-EXPOSURE.md, "As built, the corrections of review IR10"). From
//! files, with no node, as `auditIR9_exposure_cli.rs` runs them (its helpers copied).
//!
//! - `ir10_2_*` (corrected, medium; IR10-6): the loop of the side facing a reserve keeps an order behind that reserve
//!   in view after its expiry, takes it where it is off the market, and refunds it where it is not; `show`, `order
//!   place` and `order cancel` say what the expiry does.
//! - `ir10_7_*` (corrected, medium): `library copy` and `library check` serve the library of the live forms.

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
    let (d, _) = h.build(b, &["order", "place", "--lib-unchecked", "--reserve", &r, "--direction", "short", "--market", market, "--units", units, "--price", price, "--anchor", &lib.anchors[k[1]], "--registry", &lib.registry, "--script", &s(h, "KpfOrderPlace")]);
    let short = h.obj(&d, "either-order", 30_200);
    let (d, _) = h.build(a, &["order", "place", "--takes-behind", "--margin", "20", "--direction", "long", "--market", market, "--units", units, "--price", price, "--anchor", &lib.anchors[k[2]], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &s(h, "KpfOrderPlace")]);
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

// ---------------------------------------------------------------- IR10-2: an expired order, watched and refunded

/// CORRECTED (IR10-2, medium; IR10-6). A faces B's reserve R (A long 10 at 10 in the position, R's side short). B's
/// order behind R: long 10 at 20, its expiry 32,200 (1,200 DAA after it lands at 31,000, the least the take allows).
/// `show` and `order cancel` say what the expiry does: from it anyone refunds the order, its reserve shown. While anyone
/// may take it (31,600 to 32,200) the market stands at 20: no gift, and A's loop places nothing. At 32,300, after its
/// expiry, the market is 10: the loop keeps judging it, and places its crossing order to take it (the order is still
/// takeable until refunded). Where the market stands at 20 after the expiry instead, the loop refunds it: from then
/// nobody matches it, whatever the market does.
#[test]
fn ir10_2_the_loop_keeps_an_expired_order_in_view_and_refunds_it() {
    let mut h = H::new("ir10-expired");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (_, pos, r2) = facing(&mut h, &lib, &market, &b, &a, &funder);
    let (d, out) = h.build(&b, &["order", "place", "--lib-unchecked", "--reserve", &r2, "--direction", "long", "--market", &market, "--units", "10", "--price", "20", "--positions", "2", "--expiry", "32200", "--anchor", &lib.anchors[3], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlace")]);
    assert!(out.contains("its expiry, DAA 32200: from then anyone may refund it") && out.contains("is firm again for two minutes from its landing"), "the placement tells the expiry and the part: {out}");
    let off = h.obj(&d, "either-order", 31_000);
    let shown = h.ok(&["show", "--object", &off]);
    assert!(shown.contains("its expiry, DAA 32200: from then anyone may refund it") && !shown.contains("ends nothing"), "{shown}");
    let (cs, ct) = (format!("{},{}", s(&h, "KpfOrderMatchBehind"), s(&h, "KpfOrderEndFirmBehind")), s(&h, "KpfResTakeLeg"));
    let (_, told) = h.build(&b, &["order", "cancel", "--order", &off, "--reserve", &r2, "--script", &cs, "--take", &ct, "--daa", "32200"]);
    assert!(told.contains("its owner cancels it no sooner than 1,200 DAA") && told.contains("from its expiry, where it has one, anyone may refund it on the same terms") && !told.contains("cancelled, or refunded at its expiry"), "{told}");
    // While anyone may take it, the market stands at its limit.
    let feed = h.p("feed.log");
    std::fs::write(&feed, feed_line(31_500, 20)).unwrap();
    let feed_arg = format!("{market}={feed}");
    let coins = h.funding_at(1_000, 30_000);
    let w = folder(&h, "w", &pos, &r2, &[&off]);
    let out = round(&h, &lib, &a, &funder, &coins, &feed_arg, &w, "31600", &[]);
    assert!(!out.contains("your crossing order") && !out.contains("refund:") && !std::path::Path::new(&format!("{w}/dry-run")).exists(), "no gift, nothing placed: {out}");
    // After its expiry the market falls to 10: the loop still judges it, and takes it.
    std::fs::write(&feed, feed_line(31_500, 20) + &feed_line(32_300, 10)).unwrap();
    let out = round(&h, &lib, &a, &funder, &coins, &feed_arg, &w, "32300", &[]);
    println!("A's loop at 32,300, the expired order 100 % off the market:\n{out}");
    assert!(out.contains("100.0 % off") && out.contains("your crossing order") && !out.contains("refund:"), "the loop keeps the expired order in view: {out}");
    assert_eq!(sent(&h, &w, "either-order", 32_310).len(), 1, "its crossing order");
    // The same order where the market stays at 20 after its expiry: refunded by the loop.
    std::fs::write(&feed, feed_line(31_500, 20) + &feed_line(32_300, 20)).unwrap();
    let w2 = folder(&h, "w2", &pos, &r2, &[&off]);
    let out = round(&h, &lib, &a, &funder, &coins, &feed_arg, &w2, "32300", &[]);
    println!("A's loop at 32,300, the expired order at the market:\n{out}");
    assert!(out.contains("refund: the order") && out.contains("expired at DAA 32200") && out.contains("refunded, so that nobody matches it later"), "{out}");
    let refunds = sent(&h, &w2, "script-KpfResTakeLeg", 32_310);
    assert_eq!(refunds.len(), 1, "the refund runs in a copy of the match beside a copy of the take, each written again");
    let out = round(&h, &lib, &a, &funder, &coins, &feed_arg, &w2, "32320", &[]);
    assert!(!out.contains("refund: the order"), "one refund while the first may still land: {out}");
}

// ---------------------------------------------------------------- IR10-7: `library copy` of the live library

/// CORRECTED (IR10-7, medium). `library copy` serves the library of the live forms: two more copies of
/// `KpfOrderMatchBehind` (from the files `library create --form bilateral` wrote), each holding what the copy it is made
/// from holds, by `KpfLibCopy.copy`; the scripts that collect are not copied; `library check` reads the genesis and the
/// registry. The library's genesis writes two copies of each script a match of a side behind runs (review IR10-1).
#[test]
fn ir10_7_library_copy_serves_the_live_library() {
    let mut h = H::new("ir10-copy");
    let funder = h.key("funder");
    let lib = h.lib(&funder, 4);
    for name in ["KpfOrderMatchBehind", "KpfResTakeLeg"] {
        assert_eq!(h.objs(&lib.dir, &format!("script-{name}"), 30_050).len(), 2, "two copies of {name} at the genesis");
    }
    let (d, out) = h.build(&funder, &["library", "copy", "--lib", &lib.genesis, "--copy", "KpfOrderMatchBehind", "--count", "2", "--scripts", &lib.dir]);
    assert!(out.contains("2 more copies of KpfOrderMatchBehind, each holding 13 KAS"), "{out}");
    assert_eq!(h.objs(&d, "script-KpfOrderMatchBehind", 31_000).len(), 3, "the copy written again and two more: {out}");
    let err = h.refused(&funder, &["library", "copy", "--lib", &lib.genesis, "--copy", "KpfFeeSweep", "--scripts", &lib.dir]);
    assert!(err.contains("not copied"), "{err}");
    let out = h.ok(&["library", "check", "--lib", &lib.genesis, "--registry", &lib.registry]);
    assert!(out.contains("nothing else under its id"), "{out}");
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
