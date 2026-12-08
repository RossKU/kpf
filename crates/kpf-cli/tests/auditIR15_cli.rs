//! Review IR15 (docs/audit/REVIEW-IR15-fee-mark.md): the loop's settle of a fee a reserve pays (job settle, step 2 of the
//! marks, docs/DESIGN-MARK-LIVE.md 3.8), at the command line, from files, with no node, as `auditM2_fee_mark_cli.rs`
//! runs it (its harness copied as it is).
//!
//! - `ir15_2_the_settle_where_little_or_nothing_is_at_risk` (IR15-2, AS BUILT): on the market's book of 1 bp a day, a
//!   leg of one unit at 10 (10 KAS): at 25 days the loop marks it to settle 0.025 KAS of fee, the reserve paying 0.013
//!   (its fee less the loop's shade) and 0.1 KAS taken out of the side's margin; a leg of ten units whose price fell to
//!   9.5: the loop marks it though the fee is netted in the leg's loss, the reserve paid 4.864 and 0.1 KAS taken out.
//! - `ir15_3_the_settle_stakes_beyond_bond_max` (IR15-3, AS BUILT): with `--bond-max 0.3` the settle states a mark whose
//!   bond is 1 KAS; the close and the liquidation of the same loop are held to `--bond-max`.
//!
//! Run with `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test auditIR15_cli`.

#![allow(dead_code)]

use std::path::PathBuf;
use std::process::Command;

use serde_json::{json, Value};

const KAS: u64 = 100_000_000;
/// The fee's clock: the orders' landing.
const CLOCK: u64 = 30_200;
/// A day of DAA.
const DAY: u64 = 864_000;

/// B's reserve R (`held` KAS) facing A on the market's fee book of 1 bp a day, R paying it: B behind R short `units` at
/// 10 and A long in the position with 20 KAS. The position and R after its take, landed at 30,900; the fee's clock at
/// 30,200. (`auditM2_fee_mark_cli.rs`'s `facing_fee` with the units said.)
fn facing_fee(h: &mut H, lib: &Lib, market: &str, b: &str, a: &str, funder: &str, held: &str, units: &str) -> (String, String) {
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (d, _) = h.build(b, &["reserve", "open", "--form", "bilateral", "--market", market, "--held", held, "--lib", &lib.genesis, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &s(h, "KpfResOpenBilateral")]);
    let r = h.obj(&d, "either-reserve", 30_100);
    let (d, _) = h.build(b, &["order", "place", "--reserve", &r, "--direction", "short", "--market", market, "--units", units, "--price", "10", "--fee-bps", "1", "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &s(h, "KpfOrderPlaceBehind")]);
    let short = h.obj(&d, "either-order", CLOCK);
    let (d, _) = h.build(a, &["order", "place", "--takes-behind", "--margin", "20", "--direction", "long", "--market", market, "--units", units, "--price", "10", "--fee-bps", "-1", "--anchor", &lib.anchors[2], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &s(h, "KpfOrderPlaceBehind")]);
    let long = h.obj(&d, "either-order", CLOCK);
    let takes = h.objs(&lib.dir, "script-KpfResTakeLegFee", 30_050);
    let (d, out) = h.build(funder, &["order", "match", "--long", &long, "--short", &short, "--reserve", &r, "--take", &takes[0], "--script", &s(h, "KpfOrderMatchBehindFee"), "--daa", "30900"]);
    assert!(out.contains(&format!("counted from DAA {CLOCK}")), "{out}");
    (h.obj(&d, "either-position", 30_900), h.obj(&d, "either-reserve", 30_900))
}

/// `f` copied into the loop's folder `dir`, landed at `daa`.
fn into(dir: &str, f: &str, daa: u64) -> String {
    let mut v = read(f);
    v["daa"] = json!(daa);
    let p = format!("{dir}/{}", PathBuf::from(f).file_name().unwrap().to_string_lossy());
    std::fs::write(&p, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    p
}

fn feed_line(tick: u64, p: f64) -> String {
    format!("{}\n", json!({"tick": tick, "t": 1_700_000_000_000u64 + tick * 100, "p": p}))
}

/// One round of A's loop in a new folder `name` holding the position and R, at 25 days of the fee's clock and a
/// reading of `price` at that grid time, with `--bond-max` `bond_max`: what it said.
#[allow(clippy::too_many_arguments)]
fn settle_round(h: &mut H, lib: &Lib, market: &str, a: &str, funder: &str, pos: &str, r: &str, name: &str, price: f64, bond_max: &str) -> String {
    let t25 = CLOCK + 25 * DAY;
    let feed = h.p(&format!("{name}-feed.log"));
    std::fs::write(&feed, [feed_line(t25 - DAY, price), feed_line(t25, price)].concat()).unwrap();
    let feed_arg = format!("{market}={feed}");
    let coins = h.funding_at(1_000, 30_000);
    let w = h.p(name);
    std::fs::create_dir_all(&w).unwrap();
    into(&w, pos, 30_900);
    into(&w, r, 30_900);
    h.ok(&["executor", "run", "--dir", &w, "--keys", a, "--key", a, "--bond-max", bond_max, "--scripts", &lib.dir, "--daa", &(t25 + 10).to_string(), "--rounds", "1", "--funder", funder, "--funding", &coins, "--out-dir", &w, "--feed-log", &feed_arg, "--anchor", &lib.anchors[11], "--registry", &lib.registry, "--jobs", "keep,watch,settle"])
}

/// IR15-2 (medium), AS BUILT. The settle runs on every leg whose fee the reserve pays once its clock is 25 days old,
/// whatever the fee and whatever is at risk, and where the gain is below the least of a settle-only mark it takes 0.1
/// KAS out of the side's margin.
///
/// 1. One unit at 10 on the market's book of 1 bp a day: 0.025 KAS of fee in 25 days. At a reading of 10 the loop marks
///    at 9.988 (its shade): A's gain 0.013, so it takes 0.1 KAS out, 0.087 of it from A's margin, to settle 0.025 KAS
///    of fee with a statement and an apply (about 0.029 KAS of fees: design 5) and both sides' tickets renewed.
/// 2. Ten units, the price fallen to 9.5: A's gain is -4.864 (the fee 0.25 netted in the loss), so the reserve owes A
///    nothing and none of the fee is at risk; the loop marks all the same, the reserve paid 4.864 and 0.1 KAS out.
#[test]
fn ir15_2_the_settle_where_little_or_nothing_is_at_risk() {
    let mut h = H::new("ir15-small");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12);
    let (pos, r2) = facing_fee(&mut h, &lib, &market, &b, &a, &funder, "300", "1");
    let out = settle_round(&mut h, &lib, &market, &a, &funder, &pos, &r2, "one-unit", 10.0, "100");
    assert!(out.contains("settle: the holding fee of") && out.contains("marks it at 9.988 KAS") && out.contains("taking out 0.1 KAS"), "AS BUILT: {out}");
    assert!(out.contains("side B pays 0.025 KAS") && out.contains("pays 0.013 KAS"), "AS BUILT: 0.025 KAS of fee, 0.013 paid: {out}");
    for l in out.lines().filter(|l| l.starts_with("settle:") || l.starts_with("the mark at")) {
        println!("IR15-2, one unit: {l}");
    }
    let (pos, r2) = facing_fee(&mut h, &lib, &market, &b, &a, &funder, "300", "10");
    let out = settle_round(&mut h, &lib, &market, &a, &funder, &pos, &r2, "fallen", 9.5, "100");
    assert!(out.contains("settle: the holding fee of") && out.contains("taking out 0.1 KAS"), "AS BUILT: {out}");
    assert!(out.contains("side B pays 0.25 KAS") && out.contains("is paid 4.864 KAS"), "AS BUILT: the reserve paid, the fee netted in the loss: {out}");
    for l in out.lines().filter(|l| l.starts_with("settle:") || l.starts_with("the mark at")) {
        println!("IR15-2, fallen: {l}");
    }
}

/// IR15-3 (low), AS BUILT. The settle routes `position withdraw` without the loop's `--bond-max`: ten units on the book
/// of 1 bp a day, `--bond-max 0.3`, and the settle states a mark whose bond is 1 KAS (twice the counter margin of 5 at
/// the bond rate of 10 %), where the loop's close and liquidation refuse a bond above `--bond-max` (review IR4-3).
#[test]
fn ir15_3_the_settle_stakes_beyond_bond_max() {
    let mut h = H::new("ir15-bond");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12);
    let (pos, r2) = facing_fee(&mut h, &lib, &market, &b, &a, &funder, "300", "10");
    let out = settle_round(&mut h, &lib, &market, &a, &funder, &pos, &r2, "bond", 10.0, "0.3");
    assert!(out.contains("settle: the holding fee of"), "AS BUILT: {out}");
    let bond: f64 = out.split("its bond ").nth(1).and_then(|s| s.split(' ').next()).and_then(|s| s.parse().ok()).unwrap_or_else(|| panic!("the bond said: {out}"));
    assert!(bond > 0.3, "AS BUILT: a bond of {bond} KAS staked under --bond-max 0.3: {out}");
    println!("IR15-3: the settle's bond {bond} KAS under --bond-max 0.3");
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
