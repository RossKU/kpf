//! Marks on the live forms, step 2, fee legs, at the command line (docs/DESIGN-MARK-LIVE.md 3.8, "As built, step 2: fee
//! legs"): `position withdraw` and `position mark` of a leg with a holding fee, its fee to the mark's time said and
//! counted in the gain; `statement apply` applies it with the reserve behind, `--give-back` gives it back after its
//! grid step; the loop's settle (job settle) marks a leg whose fee the reserve behind pays where something is at risk
//! (as corrected after review IR15), and its own loop applies that mark once it stood. From files, with no node, as
//! `auditM1_mark_cli.rs` runs them.

#![allow(dead_code)]

use std::path::PathBuf;
use std::process::Command;

use serde_json::{json, Value};

const KAS: u64 = 100_000_000;
/// The fee's clock: the orders' landing.
const CLOCK: u64 = 30_200;
/// A day of DAA.
const DAY: u64 = 864_000;

/// B's reserve R (`held` KAS) facing A on the market's fee book of 1 bp a day: B behind R short 10 at 10 and A long in
/// the position with 20 KAS; `b_pays` the short (R) pays the fee, else the long (A). The position and R after its take,
/// landed at 30,900; the fee's clock at 30,200.
#[allow(clippy::too_many_arguments)]
fn facing_fee(h: &mut H, lib: &Lib, market: &str, b: &str, a: &str, funder: &str, held: &str, b_pays: bool) -> (String, String) {
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (bf, af) = if b_pays { ("1", "-1") } else { ("-1", "1") };
    let (d, _) = h.build(b, &["reserve", "open", "--form", "bilateral", "--market", market, "--held", held, "--lib", &lib.genesis, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &s(h, "KpfResOpenBilateral")]);
    let r = h.obj(&d, "either-reserve", 30_100);
    let (d, _) = h.build(b, &["order", "place", "--lib-unchecked", "--reserve", &r, "--direction", "short", "--market", market, "--units", "10", "--price", "10", "--fee-bps", bf, "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &s(h, "KpfOrderPlace")]);
    let short = h.obj(&d, "either-order", CLOCK);
    let (d, _) = h.build(a, &["order", "place", "--takes-behind", "--margin", "20", "--direction", "long", "--market", market, "--units", "10", "--price", "10", "--fee-bps", af, "--anchor", &lib.anchors[2], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &s(h, "KpfOrderPlace")]);
    let long = h.obj(&d, "either-order", CLOCK);
    let takes = h.objs(&lib.dir, "script-KpfResTakeLeg", 30_050);
    let (d, out) = h.build(funder, &["order", "match", "--long", &long, "--short", &short, "--reserve", &r, "--take", &takes[0], "--script", &s(h, "KpfOrderMatchBehind"), "--daa", "30900"]);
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

/// A side in the position marks a fee leg R pays (`position withdraw`): ten days of 1 bp a day on 100 KAS owed, 0.1 KAS.
/// At 12, A settles: its gain 20 and the fee, 20.1; told the fee's line; `statement apply` with R: applied, R paying
/// 20.1 (its basis by the price's 20 alone, the thirty days held kept: the engine's tests), the position's leg from 12
/// and its clock ten days on. B, behind R, marks the same position at 9 (`position mark`): its gain 10 less the fee, 9.9 into R.
#[test]
fn a_fee_leg_is_marked_and_applied() {
    let mut h = H::new("m2-fee");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 4);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (pos, r2) = facing_fee(&mut h, &lib, &market, &b, &a, &funder, "300", true);
    let st = s(&h, "KpfBiStateBehind");
    let t = (CLOCK + 10 * DAY).to_string();
    let (d, out) = h.build(&a, &["position", "withdraw", "--position", &pos, "--side", "a", "--amount", "0", "--price", "12", "--t0", &t, "--reserve", &r2, "--script", &st]);
    assert!(out.contains("a leg with a holding fee: the mark also settles the fee to its time"), "the fee's told line: {out}");
    assert!(out.contains(&format!("the holding fee to DAA {t}: side B pays 0.1 KAS (10000 whole ticks")) && out.contains("the thirty days of it the reserve holds stay held"), "{out}");
    assert!(out.contains("side A takes nothing out; the reserve") && out.contains("pays 20.1 KAS"), "{out}");
    let mark = h.obj(&d, "either-statement", CLOCK + 10 * DAY + 10);
    let (d, out) = h.build(&funder, &["statement", "apply", "--statement", &mark, "--reserve", &r2, "--script", &s(&h, "KpfBiApplyWithdrawBehind")]);
    assert!(out.contains("applied: the leg from 12 KAS") && out.contains("pays 20.1 KAS"), "{out}");
    let after = h.obj(&d, "either-reserve", CLOCK + 10 * DAY + 700);
    let p2 = h.obj(&d, "either-position", CLOCK + 10 * DAY + 700);
    let (rb, ra) = (read(&r2), read(&after));
    assert_eq!(ra["held"].as_i64().unwrap(), rb["held"].as_i64().unwrap() - 2_010_000_000, "R paid 20.1: the price's 20 and the fee's 0.1");
    let shown = h.ok(&["show", "--object", &p2]);
    assert!(shown.contains(&format!("counted from DAA {}", CLOCK + 10 * DAY)), "the clock ten days on: {shown}");
    // B, behind R, marks at 9: 10 less the fee into R.
    let (_, out) = h.build(&b, &["position", "mark", "--position", &pos, "--price", "9", "--t0", &t, "--reserve", &r2, "--script", &st]);
    assert!(out.contains("side B takes nothing out; the reserve") && out.contains("is paid 9.9 KAS"), "{out}");
}

/// A fee leg A pays (R is paid it): B marks at 9, its gain 10 and the fee 0.1 into R. Nobody applies it; past its grid
/// step a stranger gives it back with `statement apply --give-back`, paid 0.1 KAS of B's bond.
#[test]
fn a_fee_mark_is_given_back_after_its_grid_step() {
    let mut h = H::new("m2-back");
    let (funder, a, b, c) = (h.key("funder"), h.key("a"), h.key("b"), h.key("c"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 4);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (pos, r2) = facing_fee(&mut h, &lib, &market, &b, &a, &funder, "300", false);
    let t0 = CLOCK + 10 * DAY;
    let (d, out) = h.build(&b, &["position", "mark", "--position", &pos, "--price", "9", "--t0", &t0.to_string(), "--reserve", &r2, "--script", &s(&h, "KpfBiStateBehind")]);
    assert!(out.contains("side A pays 0.1 KAS") && out.contains("is paid 10.1 KAS"), "{out}");
    let mark = h.obj(&d, "either-statement", t0 + 10);
    let (d, out) = h.build(&c, &["statement", "apply", "--statement", &mark, "--give-back", "--script", &s(&h, "KpfBiGiveBackBehind")]);
    assert!(out.contains("give back") && out.contains(&format!("DAA {}", t0 + 710)) && out.contains(&format!("as DAA {}", t0 + 701)), "{out}");
    let back = h.obj(&d, "either-position", t0 + 720);
    assert_eq!(read(&back)["either"], "position");
}

/// The loop's settle (job settle, on by default where the loop holds the participant's keys), as corrected after review
/// IR15 (docs/DESIGN-MARK-LIVE.md, "As built, the corrections of review IR15"): A in the position, B behind R, R paying
/// 1 bp a day. A's loop at 25 days of the fee's clock with a reading of 10 marks nothing (A's gain at 9.988, 0.13, is
/// within the leg's floor in R, 5.3: a close is paid it at once); nor without the job. With a reading of 10.6 it marks at
/// 10.58728 (the reading moved against A by the 12 basis points a stater is held to, E5): A's gain 5.8728 by the price
/// and the fee 0.25, 6.1228, past the floor, settled only. Without R in its folder it alarms with what is at risk and to
/// close. Its own mark, stood, its loop applies with R: R pays the 6.1228.
#[test]
fn the_loop_settles_a_fee_where_something_is_at_risk() {
    let mut h = H::new("m2-loop");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12);
    let (pos, r2) = facing_fee(&mut h, &lib, &market, &b, &a, &funder, "300", true);
    let t25 = CLOCK + 25 * DAY;
    let feed_at = |h: &H, name: &str, p: f64| -> String {
        let feed = h.p(name);
        std::fs::write(&feed, [feed_line(t25 - DAY, p), feed_line(t25, p)].concat()).unwrap();
        format!("{market}={feed}")
    };
    let (flat, risen) = (feed_at(&h, "feed-10.log", 10.0), feed_at(&h, "feed-10.6.log", 10.6));
    let coins = h.funding_at(1_000, 30_000);
    let round = |h: &H, w: &str, daa: u64, jobs: &str, feed_arg: &str| -> String {
        h.ok(&["executor", "run", "--dir", w, "--keys", &a, "--key", &a, "--bond-max", "100", "--scripts", &lib.dir, "--daa", &daa.to_string(), "--rounds", "1", "--funder", &funder, "--funding", &coins, "--out-dir", w, "--feed-log", feed_arg, "--anchor", &lib.anchors[11], "--registry", &lib.registry, "--jobs", jobs])
    };
    let wa = h.p("loop-a");
    std::fs::create_dir_all(&wa).unwrap();
    into(&wa, &pos, 30_900);
    // Without the reserve in its folder: an alarm with what is at risk and to close.
    let out = round(&h, &wa, t25 + 10, "keep,watch,settle", &risen);
    assert!(out.contains("is not settled: the reserve behind") && out.contains("6.1228 KAS with the fee, is past the leg's floor in the reserve (5.3 KAS"), "{out}");
    into(&wa, &r2, 30_900);
    // A reading of 10: nothing at risk, nothing.
    let out = round(&h, &wa, t25 + 10, "keep,watch,settle", &flat);
    assert!(!out.contains("settle:") && !out.contains("is not settled"), "{out}");
    // Without the job: nothing.
    let out = round(&h, &wa, t25 + 10, "keep,watch", &risen);
    assert!(!out.contains("settle:"), "{out}");
    // A reading of 10.6: marked, settling only.
    let out = round(&h, &wa, t25 + 10, "keep,watch,settle", &risen);
    assert!(out.contains("settle: the holding fee of") && out.contains("side A marks it there, settling only") && out.contains("the mark at 10.58728 KAS: side A takes nothing out"), "{out}");
    assert!(out.contains("the holding fee to DAA") && out.contains("side B pays 0.25 KAS") && !out.contains("taking out"), "{out}");
    let made = h.objs_if(&format!("{wa}/dry-run"), "either-statement");
    assert_eq!(made.len(), 1, "the settle's mark written: {made:?}");
    // Its own mark, stood: applied with R by its loop.
    let wb = h.p("loop-a2");
    std::fs::create_dir_all(&wb).unwrap();
    into(&wb, &r2, 30_900);
    into(&wb, &made[0], t25 + 10);
    let out = round(&h, &wb, t25 + 620, "keep,watch", &risen);
    assert!(out.contains("apply: the mark") && out.contains("applied with reserve") && out.contains("pays 6.1228 KAS"), "{out}");
}

/// A delegate's loop (--watch-for) does not mark: --jobs settle is refused.
#[test]
fn a_delegate_does_not_settle() {
    let mut h = H::new("m2-delegate");
    let (funder, a) = (h.key("funder"), h.key("a"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 4);
    let w = h.p("loop");
    std::fs::create_dir_all(&w).unwrap();
    let feed = h.p("feed.log");
    std::fs::write(&feed, feed_line(31_000, 10.0)).unwrap();
    let coins = h.funding_at(1_000, 30_000);
    let (ok, out, err) = h.run(&["executor", "run", "--dir", &w, "--watch-for", &a, "--scripts", &lib.dir, "--daa", "31010", "--rounds", "1", "--funder", &funder, "--funding", &coins, "--out-dir", &w, "--feed-log", &format!("{market}={feed}"), "--jobs", "keep,watch,settle"]);
    assert!(!ok && err.contains("--jobs settle is not its"), "{out}{err}");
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
