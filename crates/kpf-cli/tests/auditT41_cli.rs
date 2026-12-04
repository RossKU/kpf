//! Review T41 at the command line: the loop's duties on a call of a reserve of this form (docs/DESIGN-RESERVE-EITHER-
//! SIDE.md, "The call at the command line, in the watch and in the Indexer"). The chain is built from files, as
//! `either_cli.rs` builds it (dry runs, `--funding FILE`), and the loop (`executor run`) is run a round at a time on a
//! folder of files, as `either_watch_cli.rs` runs it. No node.
//!
//! A test that shows a fault asserts the faulty behaviour as found and says "to turn when corrected".

use std::path::PathBuf;
use std::process::Command;

use serde_json::{json, Value};

const KAS: u64 = 100_000_000;

/// T41-1 (high), the tool's part. R (A's reserve, 12 KAS) is short 10 at 10 against B in the position; C calls it at
/// 13 KAS, the rule's call. Control: A disputes point 0, and C's loop answers it RIGHT within the period. Then A
/// disputes point 1 (the first row, which is the rule's) instead: the command line refuses the answer of a row and
/// every lapse of this form, and no loop answers or lapses it, neither C's (the caller), B's (the reserve's creditor,
/// its position in the folder) nor A's (the disputer), within the period or after it. The call is left as a disputed
/// point that only a lapse built by hand ends, in the owner's favour (the engine's `t41_1_...`). As found; to turn when
/// corrected.
#[test]
fn t41_1_a_call_disputed_at_a_row_is_answered_and_lapsed_by_nobody() {
    let mut h = H::new("t41");
    let (funder, a, b, c) = (h.key("funder"), h.key("a"), h.key("b"), h.key("c"));
    let market = h.market();
    let lib = h.lib(&funder, 4);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (d, _) = h.build(&a, &["reserve", "open", "--form", "bilateral", "--market", &market, "--held", "12", "--lib", &lib.genesis, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &s(&h, "KpfResOpenBilateral")]);
    let ra = h.obj(&d, "either-reserve", 30_100);
    let (d, _) = h.build(&a, &["order", "place", "--reserve", &ra, "--direction", "short", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlaceBehind")]);
    let short = h.obj(&d, "either-order", 30_200);
    let (d, _) = h.build(&b, &["order", "place", "--takes-behind", "--margin", "20", "--direction", "long", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[2], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &s(&h, "KpfOrderPlaceBehind")]);
    let long = h.obj(&d, "either-order", 30_200);
    let takes = h.objs(&lib.dir, "script-KpfResTakeLeg", 30_050);
    let (d, _) = h.build(&funder, &["order", "match", "--long", &long, "--short", &short, "--reserve", &ra, "--take", &takes[0], "--script", &s(&h, "KpfOrderMatchBehind")]);
    let pos = h.obj(&d, "either-position", 30_300);
    let ra2 = h.obj(&d, "either-reserve", 30_300);
    let (d, out) = h.build(&c, &["reserve", "call", "--reserve", &ra2, "--price", "13", "--t0", "30400", "--script", &s(&h, "KpfResStateShortBilateral")]);
    assert!(out.contains("a call on reserve"), "{out}");
    let st = h.obj(&d, "either-call", 30_450);
    let dispute_s = s(&h, "KpfStmtDisputePoint");
    let feed = h.p("feed.log");
    std::fs::write(&feed, format!("{}\n", json!({"tick": 30400, "t": 1_700_000_000_000u64, "p": 13}))).unwrap();
    let feed_arg = format!("{market}={feed}");
    let coins = h.funding_at(1_000, 30_000);
    let round = |h: &H, w: &str, who: &str, daa: &str| -> String { h.ok(&["executor", "run", "--dir", w, "--watch-for", who, "--bond-max", "100", "--scripts", &lib.dir, "--daa", daa, "--rounds", "1", "--funder", &funder, "--funding", &coins, "--out-dir", w, "--feed-log", &feed_arg]) };
    let folder = |h: &H, name: &str, files: &[&str]| -> String {
        let w = h.p(name);
        std::fs::create_dir_all(&w).unwrap();
        for f in files {
            std::fs::copy(f, format!("{w}/{}", PathBuf::from(f).file_name().unwrap().to_string_lossy())).unwrap();
        }
        w
    };

    // Control: point 0 disputed by A; C's loop answers it within the period, RIGHT.
    let (d0, _) = h.build(&a, &["statement", "dispute", "--statement", &st, "--point", "0", "--script", &dispute_s]);
    let p0 = h.obj(&d0, "either-call-pointed", 30_460);
    let w0 = folder(&h, "w0", &[&p0]);
    let out = round(&h, &w0, &c, "30500");
    assert!(out.contains("answer: the end of a call on reserve") && out.contains("RIGHT"), "the loop answers point 0: {out}");

    // Point 1 disputed by A.
    let (d1, _) = h.build(&a, &["statement", "dispute", "--statement", &st, "--point", "1", "--script", &dispute_s]);
    let p1 = h.obj(&d1, "either-call-pointed", 30_460);
    // CORRECTED: the row answered at the command line (RIGHT: the call stands again), and a lapse built there too.
    let (_, out) = h.build(&c, &["statement", "answer", "--statement", &p1, "--script", &s(&h, "KpfResAnswerRow")]);
    assert!(out.contains("the point 1 is RIGHT"), "{out}");
    let (_, out) = h.build(&a, &["statement", "lapse", "--statement", &p1, "--script", &dispute_s]);
    assert!(out.contains("lapses"), "{out}");
    // CORRECTED: within the period the caller's loop and the creditor's answer the row RIGHT; the disputer's does not.
    // Past it, a point still unanswered is lapsed by any of them.
    for (name, who, files) in [("wc", &c, vec![p1.as_str()]), ("wb", &b, vec![p1.as_str(), pos.as_str()]), ("wa", &a, vec![p1.as_str(), ra2.as_str()])] {
        for daa in ["30500", "31200", "40000"] {
            let w = folder(&h, &format!("{name}{daa}"), &files);
            let out = round(&h, &w, who, daa);
            println!("the loop of {name} at DAA {daa}:\n{out}");
            let made: Vec<String> = std::fs::read_dir(format!("{w}/dry-run")).map(|rd| rd.map(|e| e.unwrap().path().display().to_string()).filter(|p| p.ends_with("-tx.json")).collect()).unwrap_or_default();
            if daa == "30500" && name != "wa" {
                assert!(out.contains("answer: the row of point 1 of a call on reserve") && out.contains("RIGHT"), "{name} answers the row: {out}");
                assert_eq!(made.len(), 1, "{name}: {made:?}");
            } else if daa == "30500" {
                assert!(!out.contains("answer: ") && made.is_empty(), "the disputer's loop does not answer its own dispute: {out}");
            } else {
                assert!(out.contains("lapse: nobody answered the point 1"), "{name} lapses the point past its period: {out}");
                assert_eq!(made.len(), 1, "{name}: {made:?}");
            }
        }
    }
    let _ = KAS;
    drop(h);
}

/// T41-1 (high), a healthy reserve frozen by the tool's own call. R (A's reserve, 300 KAS) short 10 at 10 against B in
/// the position; the market is at 10. C calls it at 100 KAS a unit with the stock command (`reserve call` refuses only
/// where no call is due at the price said, and at 100 one is). A's loop judges it, finds the price beyond the
/// tolerance, and disputes point 5 (the price), the right point (review T39-2). The caller does not answer; no loop and
/// no command answers a price of a call or lapses its point, so after the dispute period, and long after, the reserve
/// stays a disputed point: every note on it, every entry and every withdrawal waits. The cost to C: one bond, held
/// (C ends it when it likes, answering its own price WRONG by hand, for half of it). CORRECTED: past the period the
/// loop lapses it, and the command line too.
#[test]
fn t41_1c_a_healthy_reserve_called_at_a_false_price_waits_for_good() {
    let mut h = H::new("t41c");
    let (funder, a, b, c) = (h.key("funder"), h.key("a"), h.key("b"), h.key("c"));
    let market = h.market();
    let lib = h.lib(&funder, 4);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (d, _) = h.build(&a, &["reserve", "open", "--form", "bilateral", "--market", &market, "--held", "300", "--lib", &lib.genesis, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &s(&h, "KpfResOpenBilateral")]);
    let ra = h.obj(&d, "either-reserve", 30_100);
    let (d, _) = h.build(&a, &["order", "place", "--reserve", &ra, "--direction", "short", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlaceBehind")]);
    let short = h.obj(&d, "either-order", 30_200);
    let (d, _) = h.build(&b, &["order", "place", "--takes-behind", "--margin", "20", "--direction", "long", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[2], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &s(&h, "KpfOrderPlaceBehind")]);
    let long = h.obj(&d, "either-order", 30_200);
    let takes = h.objs(&lib.dir, "script-KpfResTakeLeg", 30_050);
    let (d, _) = h.build(&funder, &["order", "match", "--long", &long, "--short", &short, "--reserve", &ra, "--take", &takes[0], "--script", &s(&h, "KpfOrderMatchBehind")]);
    let ra2 = h.obj(&d, "either-reserve", 30_300);
    let err = h.refused(&c, &["reserve", "call", "--reserve", &ra2, "--price", "10", "--t0", "30400", "--script", &s(&h, "KpfResStateShortBilateral")]);
    assert!(err.contains("no call is due"), "{err}");
    let (d, out) = h.build(&c, &["reserve", "call", "--reserve", &ra2, "--price", "100", "--t0", "30400", "--script", &s(&h, "KpfResStateShortBilateral")]);
    assert!(out.contains("a call on reserve"), "the stock command states a call at a price ten times the market's: {out}");
    let st = h.obj(&d, "either-call", 30_450);
    let feed = h.p("feed.log");
    std::fs::write(&feed, format!("{}\n", json!({"tick": 30400, "t": 1_700_000_000_000u64, "p": 10}))).unwrap();
    let feed_arg = format!("{market}={feed}");
    let coins = h.funding_at(1_000, 30_000);
    let w = h.p("wa");
    std::fs::create_dir_all(format!("{w}/spent")).unwrap();
    for f in [&st, &ra2] {
        std::fs::copy(f, format!("{w}/{}", PathBuf::from(f).file_name().unwrap().to_string_lossy())).unwrap();
    }
    let round = |h: &H, daa: &str| -> String { h.ok(&["executor", "run", "--dir", &w, "--watch-for", &a, "--bond-max", "100", "--scripts", &lib.dir, "--daa", daa, "--rounds", "1", "--funder", &funder, "--funding", &coins, "--out-dir", &w, "--feed-log", &feed_arg]) };
    let out = round(&h, "30460");
    assert!(out.contains("WRONG: a call on reserve") && out.contains("dispute: the point 5 of the call"), "A's loop disputes the price: {out}");
    // The dispute lands: its file in the folder, the call's spent.
    let pointed: Vec<String> = std::fs::read_dir(format!("{w}/dry-run")).unwrap().map(|e| e.unwrap().path().display().to_string()).filter(|p| p.ends_with("-either-call-pointed.json")).collect();
    assert_eq!(pointed.len(), 1, "{out}");
    let mut v: Value = serde_json::from_str(&std::fs::read_to_string(&pointed[0]).unwrap()).unwrap();
    v["daa"] = json!(30_470);
    std::fs::write(format!("{w}/{}", PathBuf::from(&pointed[0]).file_name().unwrap().to_string_lossy()), serde_json::to_string_pretty(&v).unwrap()).unwrap();
    for f in std::fs::read_dir(&w).unwrap().map(|e| e.unwrap().path()).filter(|p| p.to_string_lossy().ends_with("-either-call.json")) {
        std::fs::rename(&f, format!("{w}/spent/{}", f.file_name().unwrap().to_string_lossy())).unwrap();
    }
    std::fs::remove_dir_all(format!("{w}/dry-run")).unwrap();
    // CORRECTED: within the period the loop waits for an answer; past it, unanswered, the loop lapses the point: the
    // reserve again, the caller's bond lost (half to the disputer). The command line lapses it too.
    let out = round(&h, "30500");
    let made: Vec<String> = std::fs::read_dir(format!("{w}/dry-run")).map(|rd| rd.map(|e| e.unwrap().path().display().to_string()).filter(|p| p.ends_with("-tx.json")).collect()).unwrap_or_default();
    assert!(made.is_empty() && !out.contains("lapse: "), "within the period: {out}");
    let out = round(&h, "31200");
    assert!(out.contains("lapse: nobody answered the point 5"), "past the period the loop lapses it: {out}");
    let (_, out) = h.build(&a, &["statement", "lapse", "--statement", &format!("{w}/{}", PathBuf::from(&pointed[0]).file_name().unwrap().to_string_lossy()), "--script", &s(&h, "KpfStmtDisputePoint")]);
    assert!(out.contains("lapses"), "the owner lapses it at the command line too: {out}");
    drop(h);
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
        self.objs(dir, kind, daa).first().unwrap_or_else(|| panic!("no {kind} in {dir}")).clone()
    }
}

const FEED: &str = "kpf feed definition v1\nquantity: example underlying\nunit: KAS per whole unit\nsources: median of three named public sources\ntime: the price at the DAA score t0, mapped to the accepting block's timestamp\nsessions: always open\n";
