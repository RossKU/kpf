//! Marks on the live forms, step 3, both sides behind their own reserves, at the command line (docs/DESIGN-MARK-LIVE.md,
//! "As built, step 3: both sides behind"): `position mark --side a|b` of a position whose both sides are behind (nothing
//! taken out), both reserves read and tested before anything is signed; `statement apply` with both reserves (the apply
//! beside `KpfResSettleBilateral`, `--settle-script`) or `--give-back` after the grid step; the loop applying its own mark,
//! giving back another's, disputing a lie and settling a fee from the other side's reserve; the Indexer's reading of the
//! apply. From files, with no node, as `auditM1_mark_cli.rs` runs them.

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

/// A long behind RA and B short behind RB, 300 KAS each. Refused: `position withdraw` (both sides are behind), `position
/// mark` with no side, with an amount, by B where it lost at 12, without the companion's copy (no node to find it). A
/// marks at 12: told both sides' lines, RB paying 20 into RA, its bond 4 KAS. `statement apply` with both reserves:
/// applied, RA 20 more, RB 20 less, the leg from 12. Where RB holds 25 KAS, the tool refuses A's mark at 12 before it is
/// signed (RB would not keep its floor at the new entry). A stale mark is given back with `--give-back`, no reserve
/// shown.
#[test]
fn a_mark_of_both_behind_at_the_command_line() {
    let mut h = H::new("m3-mark");
    let (funder, a, b, c) = (h.key("funder"), h.key("a"), h.key("b"), h.key("c"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 4);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (pos, ra, rb) = both(&mut h, &lib, &market, &a, &b, &funder, "300", "300", None);
    let (st, ss) = (s(&h, "KpfBiStateBehind"), s(&h, "KpfResSettleBilateral"));
    let base = ["--position", pos.as_str(), "--t0", "31000", "--reserve", ra.as_str(), "--reserve", rb.as_str(), "--script", st.as_str()];
    let with = |more: &[&str]| -> Vec<String> { base.iter().chain(more.iter()).map(|x| x.to_string()).collect() };
    let run = |h: &mut H, who: &str, cmd: &[&str], more: &[&str]| -> String {
        let v: Vec<String> = cmd.iter().map(|x| x.to_string()).chain(with(more)).collect();
        let r: Vec<&str> = v.iter().map(|x| x.as_str()).collect();
        h.refused(who, &r)
    };
    let err = run(&mut h, &a, &["position", "withdraw"], &["--side", "a", "--amount", "0", "--price", "12", "--settle-script", &ss]);
    assert!(err.contains("both sides of this position are behind their own reserves: a side marks by `position mark --side a|b`"), "{err}");
    let err = run(&mut h, &a, &["position", "mark"], &["--price", "12", "--settle-script", &ss]);
    assert!(err.contains("say which marks its gain (--side a|b)"), "{err}");
    let err = run(&mut h, &a, &["position", "mark"], &["--side", "a", "--amount", "1", "--price", "12", "--settle-script", &ss]);
    assert!(err.contains("a side behind takes nothing out"), "{err}");
    let err = run(&mut h, &b, &["position", "mark"], &["--side", "b", "--price", "12", "--settle-script", &ss]);
    assert!(err.contains("side B has no gain to mark at 12 KAS"), "{err}");
    let err = run(&mut h, &a, &["position", "mark"], &["--side", "a", "--price", "12"]);
    assert!(err.contains("give --settle-script FILE"), "no node and no copy of the companion given: {err}");
    let args: Vec<String> = ["position", "mark"].iter().map(|x| x.to_string()).chain(with(&["--side", "a", "--price", "12", "--settle-script", &ss])).collect();
    let args: Vec<&str> = args.iter().map(|x| x.as_str()).collect();
    let (d, out) = h.build(&a, &args);
    assert!(out.contains("A MARK") && out.contains("BOTH SIDES BEHIND: nothing moves in the position"), "{out}");
    assert!(out.contains("side A takes nothing out; reserve") && out.contains("(side B) pays 20 KAS into reserve") && out.contains("its bond 4 KAS"), "{out}");
    let mark = h.obj(&d, "either-statement", 31_010);
    // RB written again by the statement (shown: 20 is beyond what the position holds).
    let rb_now = h.objs(&d, "either-reserve", 30_900).into_iter().find(|f| read(f)["sid"] == read(&rb)["sid"]).unwrap_or(rb.clone());
    let (d, out) = h.build(&funder, &["statement", "apply", "--statement", &mark, "--reserve", &ra, "--reserve", &rb_now, "--script", &s(&h, "KpfBiApplyWithdrawBehind"), "--settle-script", &ss]);
    assert!(out.contains("applied: the leg from 12 KAS in the position and in both reserves together") && out.contains("pays 20 KAS into reserve"), "{out}");
    let after = h.objs(&d, "either-reserve", 31_620);
    assert_eq!(after.len(), 2, "both reserves written");
    let ra2 = after.iter().find(|f| read(f)["sid"] == read(&ra)["sid"]).unwrap();
    let rb2 = after.iter().find(|f| read(f)["sid"] == read(&rb)["sid"]).unwrap();
    assert_eq!(held(ra2), held(&ra) + 20 * KAS as i64, "RA is paid 20");
    assert_eq!(held(rb2), held(&rb_now) - 20 * KAS as i64, "RB pays 20");
    let p2 = h.obj(&d, "either-position", 31_620);
    assert_eq!(read(&p2)["either"], "position");
    // A stale mark given back by anyone, no reserve shown.
    let (d, out) = h.build(&c, &["statement", "apply", "--statement", &mark, "--give-back", "--script", &s(&h, "KpfBiGiveBackBehind")]);
    assert!(out.contains("give back") && out.contains("as DAA 31701"), "{out}");
    assert_eq!(read(&h.obj(&d, "either-position", 31_720))["either"], "position");
    // RB of 25 KAS does not pay A's 20 at 12 and keep its floor: refused before anything is signed.
    let lib2 = h.lib(&funder, 4);
    let (pos, ra, rb) = both(&mut h, &lib2, &market, &a, &b, &funder, "300", "25", None);
    let st = h.obj(&lib2.dir, "script-KpfBiStateBehind", 30_050);
    let ss = h.obj(&lib2.dir, "script-KpfResSettleBilateral", 30_050);
    let err = h.refused(&a, &["position", "mark", "--position", &pos, "--side", "a", "--price", "12", "--t0", "31000", "--reserve", &ra, "--reserve", &rb, "--script", &st, "--settle-script", &ss]);
    assert!(err.contains("side B's reserve does not pay this mark now") && err.contains("close instead"), "{err}");
}

/// The loop with both sides behind: A's own loop applies A's mark once it stood (both reserves in its folder); B's loop
/// gives it back past its grid step; A's loop without RB in its folder gives it back past the step too; B's loop judges a
/// mark of A's at 13 where the feed reads 10 WRONG and disputes its price. The Indexer's reading (the loop's reader of a
/// folder that holds the apply's transaction) rebuilds the position and both reserves after the apply.
#[test]
fn the_loop_applies_gives_back_and_disputes_marks_of_both_behind() {
    let mut h = H::new("m3-loop");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (pos, ra, rb) = both(&mut h, &lib, &market, &a, &b, &funder, "300", "300", None);
    let (st, ss) = (s(&h, "KpfBiStateBehind"), s(&h, "KpfResSettleBilateral"));
    let (d, _) = h.build(&a, &["position", "mark", "--position", &pos, "--side", "a", "--price", "12", "--t0", "31000", "--reserve", &ra, "--reserve", &rb, "--script", &st, "--settle-script", &ss]);
    let mark = h.obj(&d, "either-statement", 31_010);
    let rb_now = h.objs(&d, "either-reserve", 30_900).into_iter().find(|f| read(f)["sid"] == read(&rb)["sid"]).unwrap_or(rb.clone());
    let feed = h.p("feed.log");
    std::fs::write(&feed, feed_line(31_000, 12.0)).unwrap();
    let feed_arg = format!("{market}={feed}");
    let coins = h.funding_at(1_000, 30_000);
    let round = |h: &H, keys: &str, w: &str, daa: &str| -> String {
        h.ok(&["executor", "run", "--dir", w, "--keys", keys, "--key", keys, "--bond-max", "100", "--scripts", &lib.dir, "--daa", daa, "--rounds", "1", "--funder", &funder, "--funding", &coins, "--out-dir", w, "--feed-log", &feed_arg, "--anchor", &lib.anchors[11], "--registry", &lib.registry, "--jobs", "keep,watch"])
    };
    // A's loop: its own mark, stood, applied with both reserves.
    let wa = h.p("loop-a");
    std::fs::create_dir_all(&wa).unwrap();
    into(&wa, &ra, 30_900);
    into(&wa, &rb_now, 30_900);
    into(&wa, &mark, 31_010);
    let out = round(&h, &a, &wa, "31620");
    assert!(out.contains("apply: the mark") && out.contains("of both sides behind stood; applied") && out.contains("pays 20 KAS into reserve"), "{out}");
    let made = h.objs_if(&format!("{wa}/dry-run"), "either-reserve");
    assert_eq!(made.len(), 2, "both reserves written by the loop's apply: {made:?}");
    // B's loop: the same mark past its grid step, given back.
    let wb = h.p("loop-b");
    std::fs::create_dir_all(&wb).unwrap();
    into(&wb, &ra, 30_900);
    into(&wb, &rb_now, 30_900);
    into(&wb, &mark, 31_010);
    let out = round(&h, &b, &wb, "32300");
    assert!(out.contains("give back:") && out.contains("past its grid step"), "{out}");
    // A's loop without RB: before the grid step, nothing applied (it says when); after it, given back.
    let wa2 = h.p("loop-a2");
    std::fs::create_dir_all(&wa2).unwrap();
    into(&wa2, &ra, 30_900);
    into(&wa2, &mark, 31_010);
    let out = round(&h, &a, &wa2, "31620");
    assert!(out.contains("are not in the folder") && out.contains("given back by anyone from DAA 31710"), "{out}");
    let out = round(&h, &a, &wa2, "31720");
    assert!(out.contains("give back:") && out.contains("its apply refused"), "{out}");
    // A mark at 13 where the feed reads 10: B's loop disputes its price.
    std::fs::write(&feed, feed_line(31_000, 10.0)).unwrap();
    let (d, _) = h.build(&a, &["position", "mark", "--position", &pos, "--side", "a", "--price", "13", "--t0", "31000", "--reserve", &ra, "--reserve", &rb, "--script", &st, "--settle-script", &ss]);
    let lie = h.obj(&d, "either-statement", 31_010);
    let wc = h.p("loop-c");
    std::fs::create_dir_all(&wc).unwrap();
    into(&wc, &ra, 30_900);
    into(&wc, &rb, 30_900);
    into(&wc, &lie, 31_010);
    let out = round(&h, &b, &wc, "31100");
    assert!(out.contains("WRONG:") && out.contains("point 2"), "{out}");
}

/// The loop's settle with both sides behind (job settle): A behind RA long, B behind RB short, B paying 1 bp a day. A's
/// loop at 25 days with a reading of 10.6 marks at 10.58728 by `position mark` (A's gain 5.8728 by the price and the fee
/// 0.25, 6.1228, past the leg's floor in RB, 5.3), settling only, RB to pay and RA to be paid; without RA in its folder
/// it alarms (its own reserve is read too). Its own mark, stood, its loop applies with both reserves.
#[test]
fn the_loop_settles_a_fee_from_the_other_sides_reserve() {
    let mut h = H::new("m3-settle");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12);
    let (pos, ra, rb) = both(&mut h, &lib, &market, &a, &b, &funder, "300", "300", Some(("-1", "1")));
    let t25 = CLOCK + 25 * DAY;
    let feed = h.p("feed-10.6.log");
    std::fs::write(&feed, [feed_line(t25 - DAY, 10.6), feed_line(t25, 10.6)].concat()).unwrap();
    let feed_arg = format!("{market}={feed}");
    let coins = h.funding_at(1_000, 30_000);
    let round = |h: &H, w: &str, daa: u64, jobs: &str| -> String {
        h.ok(&["executor", "run", "--dir", w, "--keys", &a, "--key", &a, "--bond-max", "100", "--scripts", &lib.dir, "--daa", &daa.to_string(), "--rounds", "1", "--funder", &funder, "--funding", &coins, "--out-dir", w, "--feed-log", &feed_arg, "--anchor", &lib.anchors[11], "--registry", &lib.registry, "--jobs", jobs])
    };
    let wa = h.p("loop-a");
    std::fs::create_dir_all(&wa).unwrap();
    into(&wa, &pos, 30_900);
    into(&wa, &rb, 30_900);
    let out = round(&h, &wa, t25 + 10, "keep,watch,settle");
    assert!(out.contains("its own reserve") && out.contains("is not in the folder"), "without RA: {out}");
    into(&wa, &ra, 30_900);
    let out = round(&h, &wa, t25 + 10, "keep,watch,settle");
    assert!(out.contains("settle: the holding fee of") && out.contains("side A marks it there, settling only"), "{out}");
    assert!(out.contains("BOTH SIDES BEHIND") && out.contains("the mark at 10.58728 KAS: side A takes nothing out; reserve") && out.contains("pays 6.1228 KAS into reserve"), "{out}");
    let made = h.objs_if(&format!("{wa}/dry-run"), "either-statement");
    assert_eq!(made.len(), 1, "the settle's mark written: {made:?}");
    let rb_now = h.objs_if(&format!("{wa}/dry-run"), "either-reserve").into_iter().find(|f| read(f)["sid"] == read(&rb)["sid"]).unwrap_or(rb.clone());
    // Its own mark, stood: applied with both reserves by its loop.
    let wb = h.p("loop-a2");
    std::fs::create_dir_all(&wb).unwrap();
    into(&wb, &ra, 30_900);
    into(&wb, &rb_now, 30_900);
    into(&wb, &made[0], t25 + 10);
    let out = round(&h, &wb, t25 + 620, "keep,watch");
    assert!(out.contains("of both sides behind stood; applied") && out.contains("pays 6.1228 KAS into reserve"), "{out}");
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
