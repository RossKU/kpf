//! Marks on the live forms, step 1, at the command line (docs/DESIGN-MARK-LIVE.md, "As built, step 1"): a side in the
//! position marks by `position withdraw` (`--amount 0` settles only), a side behind by `position mark`; `statement
//! apply` applies a mark with the reserve behind or gives the position back, and `--give-back` one grid step after it
//! could first be applied; the loop (`executor run`) applies its own mark once it stood, gives back a stale mark of
//! another's, and disputes a mark at a lied price. From files, with no node, as `auditIR9_exposure_cli.rs` runs them.

#![allow(dead_code)]

use std::path::PathBuf;
use std::process::Command;

use serde_json::{json, Value};

const KAS: u64 = 100_000_000;

/// B's reserve R (`held` KAS) facing A: B behind R short 10 at 10, A long in the position with 20 KAS; the position and
/// R after its take, landed at 30,900. (As `auditIR9_exposure_cli.rs`.)
fn facing(h: &mut H, lib: &Lib, market: &str, b: &str, a: &str, funder: &str, held: &str) -> (String, String) {
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (d, _) = h.build(b, &["reserve", "open", "--form", "bilateral", "--market", market, "--held", held, "--lib", &lib.genesis, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &s(h, "KpfResOpenBilateral")]);
    let r = h.obj(&d, "either-reserve", 30_100);
    let (d, _) = h.build(b, &["order", "place", "--lib-unchecked", "--reserve", &r, "--direction", "short", "--market", market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &s(h, "KpfOrderPlace")]);
    let short = h.obj(&d, "either-order", 30_200);
    let (d, _) = h.build(a, &["order", "place", "--takes-behind", "--margin", "20", "--direction", "long", "--market", market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[2], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &s(h, "KpfOrderPlace")]);
    let long = h.obj(&d, "either-order", 30_200);
    let takes = h.objs(&lib.dir, "script-KpfResTakeLeg", 30_050);
    let (d, _) = h.build(funder, &["order", "match", "--long", &long, "--short", &short, "--reserve", &r, "--take", &takes[0], "--script", &s(h, "KpfOrderMatchBehind")]);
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

fn feed_line(tick: u64, p: u64) -> String {
    format!("{}\n", json!({"tick": tick, "t": 1_700_000_000_000u64 + tick * 100, "p": p}))
}

/// A side in the position marks (`position withdraw`): A long 10 at 10 with 20 KAS against B behind R (300 KAS). At 12, A
/// settles only (`--amount 0`): the statement, its bond 4 KAS, told the mark's lines; then `statement apply` with R:
/// applied, A's margin 40 and the leg from 12 in the position, R paying 20. A settle of a move below the least is
/// refused, as are the side behind by `position withdraw`, the side in the position by `position mark`, and an amount
/// by `position mark`. With all above its floor (`--amount` left out), A takes out what the end lets it.
#[test]
fn a_side_in_the_position_marks_and_it_is_applied() {
    let mut h = H::new("m1-withdraw");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 4);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (pos, r2) = facing(&mut h, &lib, &market, &b, &a, &funder, "300");
    let st = s(&h, "KpfBiStateBehind");
    let err = h.refused(&b, &["position", "withdraw", "--position", &pos, "--side", "b", "--amount", "0", "--price", "9", "--t0", "31000", "--reserve", &r2, "--script", &st]);
    assert!(err.contains("the side behind marks by `position mark`"), "{err}");
    let err = h.refused(&a, &["position", "mark", "--position", &pos, "--side", "a", "--price", "12", "--t0", "31000", "--reserve", &r2, "--script", &st]);
    assert!(err.contains("`position mark` is of the side behind its reserve"), "{err}");
    let err = h.refused(&b, &["position", "mark", "--position", &pos, "--amount", "1", "--price", "9", "--t0", "31000", "--reserve", &r2, "--script", &st]);
    assert!(err.contains("a side behind takes nothing out"), "{err}");
    let err = h.refused(&a, &["position", "withdraw", "--position", &pos, "--side", "a", "--amount", "0", "--price", "10.04", "--t0", "31000", "--reserve", &r2, "--script", &st]);
    assert!(err.contains("REFUSED") && err.contains("settles a gain of at least"), "a settle of 0.4 KAS, below the least: {err}");
    let (d, out) = h.build(&a, &["position", "withdraw", "--position", &pos, "--side", "a", "--amount", "0", "--price", "12", "--t0", "31000", "--reserve", &r2, "--script", &st]);
    assert!(out.contains("A MARK") && out.contains("one grid step (100 DAA)") && out.contains("odd for good"), "{out}");
    assert!(out.contains("side A takes nothing out; the reserve") && out.contains("pays 20 KAS") && out.contains("its bond 4 KAS"), "{out}");
    let mark = h.obj(&d, "either-statement", 31_010);
    let (d, out) = h.build(&funder, &["statement", "apply", "--statement", &mark, "--reserve", &r2, "--script", &s(&h, "KpfBiApplyWithdrawBehind")]);
    assert!(out.contains("applied: the leg from 12 KAS") && out.contains("pays 20 KAS"), "{out}");
    let after = h.obj(&d, "either-reserve", 31_620);
    let p2 = h.obj(&d, "either-position", 31_620);
    let shown = h.ok(&["show", "--object", &p2]);
    assert!(shown.contains("40"), "A's margin 40: {shown}");
    assert!(read(&after)["held"].as_i64().unwrap() == read(&r2)["held"].as_i64().unwrap() - 20 * KAS as i64, "R paid 20");
    // All above its floor at 12: due 40, its floor 6.6.
    let (_, out) = h.build(&a, &["position", "withdraw", "--position", &pos, "--side", "a", "--price", "12", "--t0", "31000", "--reserve", &r2, "--script", &st]);
    assert!(out.contains("side A takes out 33.4 KAS"), "{out}");
}

/// A side behind marks (`position mark`): at 9, B's gain of 10 out of A's margin into R. Where R would not pay the
/// mark (R of 14 KAS, A's gain of 20 at 12), the tool refuses to state it (review IR11-3). A stale mark is given back by
/// anyone with `statement apply --give-back`, the funder paid 0.1 KAS of the bond, the stater's time t0 + 701.
#[test]
fn a_side_behind_marks_and_a_stale_mark_is_given_back() {
    let mut h = H::new("m1-mark");
    let (funder, a, b, c) = (h.key("funder"), h.key("a"), h.key("b"), h.key("c"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 8);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (pos, r2) = facing(&mut h, &lib, &market, &b, &a, &funder, "300");
    let st = s(&h, "KpfBiStateBehind");
    let (d, out) = h.build(&b, &["position", "mark", "--position", &pos, "--price", "9", "--t0", "31000", "--reserve", &r2, "--script", &st]);
    assert!(out.contains("side B takes nothing out; the reserve") && out.contains("is paid 10 KAS"), "{out}");
    let mark = h.obj(&d, "either-statement", 31_010);
    let (d, out) = h.build(&c, &["statement", "apply", "--statement", &mark, "--give-back", "--script", &s(&h, "KpfBiGiveBackBehind")]);
    assert!(out.contains("give back") && out.contains("DAA 31710") && out.contains("as DAA 31701"), "{out}");
    let back = h.obj(&d, "either-position", 31_720);
    // (Written only where the engine took the give-back: the position again, B's time t0 + 701.)
    assert_eq!(read(&back)["either"], "position");
    // R of 14 KAS does not pay A's gain of 20: refused before anything is signed.
    let lib2 = h.lib(&funder, 4);
    let (pos, r2) = facing(&mut h, &lib2, &market, &b, &a, &funder, "14");
    let st = h.obj(&lib2.dir, "script-KpfBiStateBehind", 30_050);
    let err = h.refused(&a, &["position", "withdraw", "--position", &pos, "--side", "a", "--amount", "0", "--price", "12", "--t0", "31000", "--reserve", &r2, "--script", &st]);
    assert!(err.contains("the reserve behind does not pay this mark now") && err.contains("close instead"), "{err}");
}

/// The loop: A's own loop applies A's mark once it stood (R in its folder); B's loop gives back a mark of A's that stood
/// past its grid step; B's loop judges a mark of A's at a lied price (13 where the feed reads 10) WRONG and disputes it.
#[test]
fn the_loop_applies_gives_back_and_disputes_marks() {
    let mut h = H::new("m1-loop");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (pos, r2) = facing(&mut h, &lib, &market, &b, &a, &funder, "300");
    let st = s(&h, "KpfBiStateBehind");
    let (d, _) = h.build(&a, &["position", "withdraw", "--position", &pos, "--side", "a", "--amount", "0", "--price", "12", "--t0", "31000", "--reserve", &r2, "--script", &st]);
    let mark = h.obj(&d, "either-statement", 31_010);
    let feed = h.p("feed.log");
    std::fs::write(&feed, feed_line(31_000, 12)).unwrap();
    let feed_arg = format!("{market}={feed}");
    let coins = h.funding_at(1_000, 30_000);
    let round = |h: &H, keys: &str, w: &str, daa: &str| -> String {
        h.ok(&["executor", "run", "--dir", w, "--keys", keys, "--key", keys, "--bond-max", "100", "--scripts", &lib.dir, "--daa", daa, "--rounds", "1", "--funder", &funder, "--funding", &coins, "--out-dir", w, "--feed-log", &feed_arg, "--anchor", &lib.anchors[11], "--registry", &lib.registry, "--jobs", "keep,watch"])
    };
    // A's loop: its own mark, stood, applied with R.
    let wa = h.p("loop-a");
    std::fs::create_dir_all(&wa).unwrap();
    into(&wa, &r2, 30_900);
    into(&wa, &mark, 31_010);
    let out = round(&h, &a, &wa, "31620");
    assert!(out.contains("apply: the mark") && out.contains("applied with reserve"), "{out}");
    // B's loop: the same mark past its grid step, given back.
    let wb = h.p("loop-b");
    std::fs::create_dir_all(&wb).unwrap();
    into(&wb, &r2, 30_900);
    into(&wb, &mark, 31_010);
    // (Another's statement is applied at a time of the loop's own drawing within a dispute period after it stood.)
    let out = round(&h, &b, &wb, "32300");
    assert!(out.contains("give back:") && out.contains("past its grid step"), "{out}");
    // A mark at 13 where the feed reads 10: B's loop disputes its price.
    std::fs::write(&feed, feed_line(31_000, 10)).unwrap();
    let (d, _) = h.build(&a, &["position", "withdraw", "--position", &pos, "--side", "a", "--amount", "0", "--price", "13", "--t0", "31000", "--reserve", &r2, "--script", &st]);
    let lie = h.obj(&d, "either-statement", 31_010);
    let wc = h.p("loop-c");
    std::fs::create_dir_all(&wc).unwrap();
    into(&wc, &r2, 30_900);
    into(&wc, &lie, 31_010);
    let out = round(&h, &b, &wc, "31100");
    assert!(out.contains("WRONG:") && out.contains("point 2"), "{out}");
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
const FEED2: &str = "kpf feed definition v1\nquantity: a second example underlying\nunit: KAS per whole unit\nsources: median of three named public sources\ntime: the price at the DAA score t0, mapped to the accepting block's timestamp\nsessions: always open\n";
