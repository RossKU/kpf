//! Review T41 at the command line: the loop's duties on a call of a reserve of this form (docs/DESIGN-RESERVE-EITHER-
//! SIDE.md, "The call at the command line, in the watch and in the Indexer"). The chain is built from files, as
//! `either_cli.rs` builds it (dry runs, `--funding FILE`), and the loop (`executor run`) is run a round at a time on a
//! folder of files, as `either_watch_cli.rs` runs it. No node.
//!
//! A test that shows a fault asserts the faulty behaviour as found and says "to turn when corrected". Both are TURNED by
//! the call written again (docs/DESIGN-RESERVE-EITHER-SIDE.md, "The call, written again").

use std::process::Command;
use std::path::PathBuf;

use serde_json::{json, Value};

const KAS: u64 = 100_000_000;

/// T41-1 (high), the tool's part, TURNED: a short reserve has no call whose row or price waits for an answer by hand.
/// R (A's reserve, 12 KAS) is short 10 at 10 against B in the position. B closes at 13 by its own key; applied, its note
/// asks 30 KAS of what R holds free and calls R. Rebuild D: the leg's floor is paid at once and the rest is a claim
/// (before: nothing paid, a claim of 30 KAS; now: 5 KAS paid, a claim of 25 KAS). `reserve call` is refused in one
/// line; `reserve back` is refused while R holds less than its claims ask.
#[test]
fn t41_1_a_call_disputed_at_a_row_is_answered_and_lapsed_by_nobody() {
    let mut h = H::new("t41");
    let (funder, a, b, c) = (h.key("funder"), h.key("a"), h.key("b"), h.key("c"));
    let market = h.market();
    let lib = h.lib(&funder, 4);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (d, _) = h.build(&a, &["reserve", "open", "--form", "bilateral", "--market", &market, "--held", "12", "--lib", &lib.genesis, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &s(&h, "KpfResOpenBilateral")]);
    let ra = h.obj(&d, "either-reserve", 30_100);
    let (d, _) = h.build(&a, &["order", "place", "--lib-unchecked", "--reserve", &ra, "--direction", "short", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlace")]);
    let short = h.obj(&d, "either-order", 30_200);
    let (d, _) = h.build(&b, &["order", "place", "--takes-behind", "--margin", "20", "--direction", "long", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[2], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &s(&h, "KpfOrderPlace")]);
    let long = h.obj(&d, "either-order", 30_200);
    let takes = h.objs(&lib.dir, "script-KpfResTakeLeg", 30_050);
    let (d, _) = h.build(&funder, &["order", "match", "--long", &long, "--short", &short, "--reserve", &ra, "--take", &takes[0], "--script", &s(&h, "KpfOrderMatchBehind")]);
    let pos = h.obj(&d, "either-position", 30_300);
    let ra2 = h.obj(&d, "either-reserve", 30_300);
    let err = h.refused(&c, &["reserve", "call", "--reserve", &ra2, "--price", "13", "--t0", "30400"]);
    assert!(err.contains("called by the note it cannot pay"), "{err}");
    let (d, out) = h.build(&b, &["position", "close", "--position", &pos, "--side", "a", "--price", "13", "--t0", "30400", "--script", &s(&h, "KpfBiStateBehind")]);
    assert!(out.contains("asks 30 KAS"), "{out}");
    let st = h.obj(&d, "either-statement", 30_410);
    let (d, _) = h.build(&funder, &["statement", "apply", "--statement", &st, "--script", &s(&h, "KpfStmtApply")]);
    let note = h.obj(&d, "either-note", 31_100);
    let (d, out) = h.build(&c, &["reserve", "apply-note", "--note", &note, "--reserve", &ra2, "--script", &s(&h, "KpfResApplyLeftBilateral")]);
    assert!(out.contains("CALLED") && out.contains("the reserve pays 5 KAS") && out.contains("the rest, 25 KAS, is a claim"), "{out}");
    let rc = h.obj(&d, "either-reserve", 31_200);
    let err = h.refused(&a, &["reserve", "back", "--reserve", &rc, "--script", &s(&h, "KpfResWithdrawBilateral")]);
    assert!(err.contains("REFUSED") && err.contains("holds less than its claims are still owed"), "{err}");
}

/// T41-1 (c), TURNED: a healthy reserve is frozen by nobody. R (A's reserve, 300 KAS) is short 10 at 10 against B; the
/// market is at 10. No call can be stated (`reserve call`, `reserve call-close` refused); anyone's close of its position
/// is refused while it is not called; `reserve back` of a reserve not called is refused. Nothing of R waits.
#[test]
fn t41_1c_a_healthy_reserve_called_at_a_false_price_waits_for_good() {
    let mut h = H::new("t41c");
    let (funder, a, b, c) = (h.key("funder"), h.key("a"), h.key("b"), h.key("c"));
    let market = h.market();
    let lib = h.lib(&funder, 4);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (d, _) = h.build(&a, &["reserve", "open", "--form", "bilateral", "--market", &market, "--held", "300", "--lib", &lib.genesis, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &s(&h, "KpfResOpenBilateral")]);
    let ra = h.obj(&d, "either-reserve", 30_100);
    let (d, _) = h.build(&a, &["order", "place", "--lib-unchecked", "--reserve", &ra, "--direction", "short", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlace")]);
    let short = h.obj(&d, "either-order", 30_200);
    let (d, _) = h.build(&b, &["order", "place", "--takes-behind", "--margin", "20", "--direction", "long", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[2], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &s(&h, "KpfOrderPlace")]);
    let long = h.obj(&d, "either-order", 30_200);
    let takes = h.objs(&lib.dir, "script-KpfResTakeLeg", 30_050);
    let (d, _) = h.build(&funder, &["order", "match", "--long", &long, "--short", &short, "--reserve", &ra, "--take", &takes[0], "--script", &s(&h, "KpfOrderMatchBehind")]);
    let pos = h.obj(&d, "either-position", 30_300);
    let ra2 = h.obj(&d, "either-reserve", 30_300);
    let err = h.refused(&c, &["reserve", "call", "--reserve", &ra2, "--price", "100", "--t0", "30400"]);
    assert!(err.contains("called by the note it cannot pay"), "{err}");
    let err = h.refused(&c, &["reserve", "call-close", "--position", &pos]);
    assert!(err.contains("called by the note it cannot pay"), "{err}");
    let err = h.refused(&c, &["position", "close", "--lib-unchecked", "--registry-unchecked", "--position", &pos, "--side", "b", "--price", "100", "--t0", "30400", "--reserve", &ra2, "--script", &s(&h, "KpfBiStateBehind")]);
    assert!(err.contains("REFUSED"), "{err}");
    let err = h.refused(&c, &["reserve", "back", "--reserve", &ra2, "--script", &s(&h, "KpfResWithdrawBilateral")]);
    assert!(err.contains("REFUSED"), "{err}");
    let _ = (long, short, KAS);
    let _: Option<(Value, PathBuf)> = None;
    let _ = json!(0);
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
        let dir = std::env::temp_dir().join(format!("kpf-audit-t41-{tag}-{}", std::process::id()));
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
    fn fail(&self, args: &[&str]) -> String {
        let (ok, out, err) = self.run(args);
        assert!(!ok, "kpf {args:?} should have failed:\n{out}");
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
        let txid = format!("{:064x}", 0xe41_0000u64 + self.n as u64);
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
    fn refused(&mut self, funder: &str, args: &[&str]) -> String {
        let fund = self.funding_at(100_000, 0);
        let mut a: Vec<&str> = args.to_vec();
        a.extend(["--funder", funder, "--funding", &fund]);
        self.fail(&a)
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
        // (Of a source compiled into several scripts, a copy of each part there: `--script FILE,FILE`, docs/DESIGN-SPLIT.md.)
        if let Some(n) = kind.strip_prefix("script-").filter(|n| kpf_protocol::split::is_source(n)) {
            let there = |p: &str| std::fs::read_dir(dir).unwrap().any(|e| e.unwrap().path().to_string_lossy().ends_with(&format!("-script-{p}.json")));
            return kpf_protocol::split::PARTS.iter().filter(|p| p.source == n && there(p.name)).map(|p| self.obj(dir, &format!("script-{}", p.name), daa)).collect::<Vec<_>>().join(",");
        }
        self.objs(dir, kind, daa).first().unwrap_or_else(|| panic!("no {kind} in {dir}")).clone()
    }
}

const FEED: &str = "kpf feed definition v1\nquantity: example underlying\nunit: KAS per whole unit\nsources: median of three named public sources\ntime: the price at the DAA score t0, mapped to the accepting block's timestamp\nsessions: always open\n";
