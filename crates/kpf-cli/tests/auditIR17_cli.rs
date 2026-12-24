//! Review IR17: marks with both sides behind (cell c), at the command line (docs/audit/REVIEW-IR17-marks-both-behind.md).
//! From files, with no node, as `auditM3_both_behind_cli.rs` runs them (its helpers copied below, unchanged).
//!
//! - `ir17_3_the_settles_bond_max_line_names_the_command_of_cell_c` (IR17-3, corrected): where the loop's settle of a
//!   fee with both sides behind is above `--bond-max`, its alarm says to settle it by hand with `position mark --side
//!   a|b` (the one command the tool takes there), not `position withdraw --amount 0` (which it refuses on such a
//!   position); the command the alarm names is run and states the mark.

#![allow(dead_code)]

use std::path::PathBuf;
use std::process::Command;

use serde_json::{json, Value};

const KAS: u64 = 100_000_000;
/// The fee's clock: the orders' landing.
const CLOCK: u64 = 30_200;
/// A day of DAA.
const DAY: u64 = 864_000;

/// A behind its reserve RA (`ha` KAS) long 10 at 10 against B behind RB (`hb` KAS) short; with `fee` (A's and B's
/// `--fee-bps`) on the market's fee book. The position and the two reserves after their takes, landed at 30,900; a fee's
/// clock at 30,200.
#[allow(clippy::too_many_arguments)]
fn both(h: &mut H, lib: &Lib, market: &str, a: &str, b: &str, funder: &str, ha: &str, hb: &str, fee: Option<(&str, &str)>) -> (String, String, String) {
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (d, _) = h.build(a, &["reserve", "open", "--form", "bilateral", "--market", market, "--held", ha, "--lib", &lib.genesis, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &s(h, "KpfResOpenBilateral")]);
    let ra = h.obj(&d, "either-reserve", 30_100);
    let open2 = h.obj(&d, "script-KpfResOpenBilateral", 30_050);
    let (d, _) = h.build(b, &["reserve", "open", "--form", "bilateral", "--market", market, "--held", hb, "--lib", &lib.genesis, "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &open2]);
    let rb = h.obj(&d, "either-reserve", 30_100);
    let mut la = vec!["order", "place", "--lib-unchecked", "--reserve", &ra, "--direction", "long", "--market", market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[2], "--registry", &lib.registry, "--script"];
    let place = s(h, "KpfOrderPlace");
    la.push(&place);
    if let Some((fa, _)) = fee {
        la.extend(["--fee-bps", fa]);
    }
    let (d, _) = h.build(a, &la);
    let long = h.obj(&d, "either-order", CLOCK);
    let place2 = h.obj(&d, "script-KpfOrderPlace", 30_050);
    let mut lb = vec!["order", "place", "--lib-unchecked", "--reserve", &rb, "--direction", "short", "--market", market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[3], "--registry", &lib.registry, "--script", &place2];
    if let Some((_, fb)) = fee {
        lb.extend(["--fee-bps", fb]);
    }
    let (d, _) = h.build(b, &lb);
    let short = h.obj(&d, "either-order", CLOCK);
    let (take, matcher) = ("script-KpfResTakeLeg", "KpfOrderMatchBehind");
    let takes = h.objs(&lib.dir, take, 30_050);
    let (d, _) = h.build(funder, &["order", "match", "--long", &long, "--short", &short, "--reserve", &ra, "--reserve", &rb, "--take", &takes[0], "--take", &takes[1], "--script", &s(h, matcher), "--daa", "30900"]);
    let pos = h.obj(&d, "either-position", 30_900);
    let rs = h.objs(&d, "either-reserve", 30_900);
    assert_eq!(rs.len(), 2, "both reserves after their takes");
    let sid_a = read(&ra)["sid"].clone();
    let (ra2, rb2) = if read(&rs[0])["sid"] == sid_a { (rs[0].clone(), rs[1].clone()) } else { (rs[1].clone(), rs[0].clone()) };
    (pos, ra2, rb2)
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

fn held(f: &str) -> i64 {
    read(f)["held"].as_i64().unwrap()
}

/// IR17-3, corrected. The book of `the_loop_settles_a_fee_from_the_other_sides_reserve`: A behind RA long 10 at 10, B
/// behind RB short, B paying 1 bp a day; A's loop at 25 days with a reading of 10.6, under `--bond-max 0.5`. The settle's
/// bond is 1.22456 KAS (twice the 6.1228 it asks of RB at the bond rate), so it is not stated, and the alarm says to
/// settle it by hand with `position mark --side a`, the one command the tool takes on a position with both sides behind
/// (`position withdraw`, which it named before the correction, is refused there). The command the alarm names is run: it
/// states the mark.
#[test]
fn ir17_3_the_settles_bond_max_line_names_the_command_of_cell_c() {
    let mut h = H::new("ir17-settle");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12);
    let (pos, ra, rb) = both(&mut h, &lib, &market, &a, &b, &funder, "300", "300", Some(("-1", "1")));
    let t25 = CLOCK + 25 * DAY;
    let feed = h.p("feed-10.6.log");
    std::fs::write(&feed, [feed_line(t25 - DAY, 10.6), feed_line(t25, 10.6)].concat()).unwrap();
    let feed_arg = format!("{market}={feed}");
    let coins = h.funding_at(1_000, 30_000);
    let wa = h.p("loop-a");
    std::fs::create_dir_all(&wa).unwrap();
    into(&wa, &pos, 30_900);
    into(&wa, &ra, 30_900);
    into(&wa, &rb, 30_900);
    let out = h.ok(&["executor", "run", "--dir", &wa, "--keys", &a, "--key", &a, "--bond-max", "0.5", "--scripts", &lib.dir, "--daa", &(t25 + 10).to_string(), "--rounds", "1", "--funder", &funder, "--funding", &coins, "--out-dir", &wa, "--feed-log", &feed_arg, "--anchor", &lib.anchors[11], "--registry", &lib.registry, "--jobs", "keep,watch,settle"]);
    println!("{out}");
    assert!(out.contains("not stated: the settle's bond is") && out.contains("above --bond-max 0.5 KAS"), "{out}");
    assert!(out.contains("settle it by hand (`position mark --side a`)"), "the line names `position mark --side`: {out}");
    assert!(!out.contains("position withdraw --amount 0"), "and no longer `position withdraw`: {out}");
    assert!(h.objs_if(&format!("{wa}/dry-run"), "either-statement").is_empty(), "nothing stated");
    let (st, ss) = (h.obj(&lib.dir, "script-KpfBiStateBehind", 30_050), h.obj(&lib.dir, "script-KpfResSettleBilateral", 30_050));
    let err = h.refused(&a, &["position", "withdraw", "--position", &pos, "--side", "a", "--amount", "0", "--price", "10.6", "--t0", &t25.to_string(), "--reserve", &ra, "--reserve", &rb, "--script", &st]);
    assert!(err.contains("both sides of this position are behind their own reserves: a side marks by `position mark --side a|b`"), "the command the line named before is refused here: {err}");
    // The command the line names states the mark (by hand, whatever its bond).
    let (_, out) = h.build(&a, &["position", "mark", "--position", &pos, "--side", "a", "--price", "10.6", "--t0", &t25.to_string(), "--reserve", &ra, "--reserve", &rb, "--script", &st, "--settle-script", &ss]);
    assert!(out.contains("A MARK") && out.contains("BOTH SIDES BEHIND: nothing moves in the position"), "{out}");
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
        let txid = format!("{:064x}", 0xe19_3000u64 + self.n as u64);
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
