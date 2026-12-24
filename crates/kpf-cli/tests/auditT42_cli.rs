//! Review T42 at the command line: the loop's judgment of a call of a reserve of this form (docs/DESIGN-RESERVE-EITHER-
//! SIDE.md, "The loop's duties on a call, run from the chain", "Corrections of review T41"). The chain is built from
//! files, as `either_cli.rs` builds it (dry runs, `--funding FILE`), and the loop (`executor run`) is run a round at a
//! time on a folder of files, as `auditT41_cli.rs` runs it. No node.
//!
//! A test that shows a fault asserts the faulty behaviour as found and says "to turn when corrected". T42-1 is TURNED by
//! the call written again (docs/DESIGN-RESERVE-EITHER-SIDE.md, "The call, written again").

use std::path::PathBuf;
use std::process::Command;

use serde_json::{json, Value};

const KAS: u64 = 100_000_000;

/// T42-1 (critical), the loop's part, TURNED: no statement lists prices for a whole reserve, so no entry can be put
/// first in a list a loop must judge. R (A's reserve, 300 KAS) is short 10 at 10 against B in the position; the market
/// is at 10. `reserve call` is refused in one line; anyone's close of R's position is refused while R is not called.
/// B's close of its own position at 100 KAS (a gain of 900 KAS, which would call R) states one price, its own leg's: A's
/// loop, its feed of R's market at 10, judges it WRONG at that price and disputes it within the period.
#[test]
fn t42_1_a_call_with_a_first_entry_no_loop_has_a_log_of_is_not_disputed() {
    let mut h = H::new("t42");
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
    let err = h.refused(&c, &["position", "close", "--lib-unchecked", "--registry-unchecked", "--position", &pos, "--side", "b", "--price", "100", "--t0", "30400", "--reserve", &ra2, "--script", &s(&h, "KpfBiStateBehind")]);
    assert!(err.contains("REFUSED") && err.contains("called"), "anyone's close of a reserve not called: {err}");
    let (d, out) = h.build(&b, &["position", "close", "--position", &pos, "--side", "a", "--price", "100", "--t0", "30400", "--script", &s(&h, "KpfBiStateBehind")]);
    assert!(out.contains("asks 900 KAS"), "{out}");
    let st = h.obj(&d, "either-statement", 30_410);
    let feed = h.p("feed.log");
    std::fs::write(&feed, format!("{}\n", json!({"tick": 30400, "t": 1_700_000_000_000u64, "p": 10}))).unwrap();
    let feed_arg = format!("{market}={feed}");
    let coins = h.funding_at(1_000, 30_000);
    let w = h.p("wa");
    std::fs::create_dir_all(&w).unwrap();
    for f in [&st, &ra2] {
        std::fs::copy(f, format!("{w}/{}", PathBuf::from(f).file_name().unwrap().to_string_lossy())).unwrap();
    }
    // (B's close asks R 900 KAS: since rebuild B its bond is a fifth of that, 180 KAS, and a dispute posts as much:
    // docs/DESIGN-IR-CORRECTIONS.md E2. The loop's --bond-max is raised to dispute it.)
    let out = h.ok(&["executor", "run", "--dir", &w, "--watch-for", &a, "--bond-max", "200", "--scripts", &lib.dir, "--daa", "30460", "--rounds", "1", "--funder", &funder, "--funding", &coins, "--out-dir", &w, "--feed-log", &feed_arg]);
    assert!(out.contains("WRONG") && out.contains("(point 2)"), "A's loop judges B's close at its own leg's price: {out}");
    let made = std::fs::read_dir(format!("{w}/dry-run")).map(|rd| rd.filter(|e| e.as_ref().unwrap().path().display().to_string().ends_with("-tx.json")).count()).unwrap_or(0);
    assert!(made >= 1, "the dispute: {out}");
    let _: Option<Value> = None;
    let _ = KAS;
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
    fn refused(&mut self, funder: &str, args: &[&str]) -> String {
        let fund = self.funding_at(100_000, 0);
        let mut a: Vec<&str> = args.to_vec();
        a.extend(["--funder", funder, "--funding", &fund]);
        let (ok, out, err) = self.run(&a);
        assert!(!ok, "kpf {a:?} should have failed:\n{out}");
        err
    }
    fn new(tag: &str) -> H {
        let dir = std::env::temp_dir().join(format!("kpf-audit-t42-{tag}-{}", std::process::id()));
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
        let txid = format!("{:064x}", 0xe42_0000u64 + self.n as u64);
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
