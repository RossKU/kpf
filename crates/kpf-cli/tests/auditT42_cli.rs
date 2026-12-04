//! Review T42 at the command line: the loop's judgment of a call of a reserve of this form (docs/DESIGN-RESERVE-EITHER-
//! SIDE.md, "The loop's duties on a call, run from the chain", "Corrections of review T41"). The chain is built from
//! files, as `either_cli.rs` builds it (dry runs, `--funding FILE`), and the loop (`executor run`) is run a round at a
//! time on a folder of files, as `auditT41_cli.rs` runs it. No node.
//!
//! A test that shows a fault asserts the faulty behaviour as found and says "to turn when corrected".

use std::path::PathBuf;
use std::process::Command;

use kpf_protocol::bilateral::BilateralObj;
use kpf_protocol::either::{short_read, EitherObj};
use kpf_protocol::error::{from_hex, hex32, to_hex};
use kpf_protocol::reserve::{Priced, Traced};
use serde_json::{json, Value};

const KAS: u64 = 100_000_000;

/// T42-1 (critical), the loop's part. R (A's reserve, 300 KAS) is short 10 at 10 against B in the position; the market
/// is at 10. Control: C's call at 100 KAS by the stock command is judged by A's loop and disputed at its price (point 5).
/// The same call with an entry of a market no row of R has put first in its list (32 bytes of 0xff, every number the
/// least), R's row naming the second entry, is taken by the script and read by the reader (`auditT42_either::t42_1_...`);
/// A's loop, whose feed has a log of R's market alone (the only market R trades), judges the end and the rows (the rule's
/// as said), then gives up at the first entry, "no log of its own", and disputes nothing: within the period, at its end
/// and after it, it only alarms. The call then stands and is applied by anyone, and B closes at 100 and is paid all R
/// held (the engine's test). As found; to turn when corrected.
#[test]
fn t42_1_a_call_with_a_first_entry_no_loop_has_a_log_of_is_not_disputed() {
    let mut h = H::new("t42");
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
    let (d, out) = h.build(&c, &["reserve", "call", "--reserve", &ra2, "--price", "100", "--t0", "30400", "--script", &s(&h, "KpfResStateShortBilateral")]);
    assert!(out.contains("a call on reserve"), "{out}");
    let st = h.obj(&d, "either-call", 30_450);

    // The same call, an entry of a market no row has put first in its list.
    let mut v: Value = serde_json::from_str(&std::fs::read_to_string(&st).unwrap()).unwrap();
    let obj = BilateralObj::decode(&from_hex(v["bilateral"].as_str().unwrap()).unwrap()).unwrap();
    let BilateralObj::Either(EitherObj::Call { r, seed, st: s0, said }) = obj else { panic!("a call's file") };
    let mut t = Traced::read(&said).expect("a trace");
    t.list.insert(0, Priced { market: [0xff; 32], limit: 100_000 * KAS as i64, day: 0, price: 10 * KAS as i64 });
    t.e = 2;
    t.rows[0].at = 1;
    let said2 = t.said();
    let (st2, _) = short_read(&r, &said2, s0.t0, s0.held, s0.stater_key).expect("the reader rebuilds it");
    let forged = BilateralObj::Either(EitherObj::Call { r, seed, st: st2, said: said2 });
    let lib_id = hex32(v["library"].as_str().unwrap()).unwrap();
    v["bilateral"] = json!(to_hex(&forged.encode()));
    v["redeem"] = json!(to_hex(&kpf_protocol::thin_artifacts::kit().object(&lib_id, &forged.hash())));
    v["amount"] = json!(st2.held + st2.bond);
    v["outpoint"] = json!({"txid": format!("{:064x}", 0x7442_0001u64), "index": 0});
    let forged_file = h.p("forged-either-call.json");
    std::fs::write(&forged_file, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    h.ok(&["show", "--object", &forged_file]);

    let feed = h.p("feed.log");
    std::fs::write(&feed, format!("{}\n", json!({"tick": 30400, "t": 1_700_000_000_000u64, "p": 10}))).unwrap();
    let feed_arg = format!("{market}={feed}");
    let coins = h.funding_at(1_000, 30_000);
    let round = |h: &H, w: &str, daa: &str| -> String { h.ok(&["executor", "run", "--dir", w, "--watch-for", &a, "--bond-max", "100", "--scripts", &lib.dir, "--daa", daa, "--rounds", "1", "--funder", &funder, "--funding", &coins, "--out-dir", w, "--feed-log", &feed_arg]) };
    let folder = |h: &H, name: &str, files: &[&str]| -> String {
        let w = h.p(name);
        std::fs::create_dir_all(&w).unwrap();
        for f in files {
            std::fs::copy(f, format!("{w}/{}", PathBuf::from(f).file_name().unwrap().to_string_lossy())).unwrap();
        }
        w
    };
    let made = |w: &str| -> usize { std::fs::read_dir(format!("{w}/dry-run")).map(|rd| rd.filter(|e| e.as_ref().unwrap().path().display().to_string().ends_with("-tx.json")).count()).unwrap_or(0) };

    // Control: the stock call at 100, disputed by A's loop at its price.
    let wc = folder(&h, "wc", &[&st, &ra2]);
    let out = round(&h, &wc, "30460");
    assert!(out.contains("dispute: the point 5 of the call"), "the control: A's loop disputes the price: {out}");
    assert_eq!(made(&wc), 1);

    // The call with the first entry: within its period, at its last time to dispute and after it, A's loop disputes
    // nothing; it alarms that the call's price is not judged.
    for (name, daa) in [("wf1", "30460"), ("wf2", "30990"), ("wf3", "31200")] {
        let w = folder(&h, name, &[&forged_file, &ra2]);
        let out = round(&h, &w, daa);
        println!("A's loop at DAA {daa}:\n{}", out.lines().filter(|l| l.contains("call") || l.contains("alarm") || l.contains("ALARM")).collect::<Vec<_>>().join("\n"));
        assert!(out.contains("has no log of its own") && out.contains("the call's price is not judged"), "the alarm, every round: {out}");
        assert!(!out.contains("dispute: ") && !out.contains("WRONG: a call"), "A's loop disputes nothing: {out}");
        assert_eq!(made(&w), 0, "no transaction: {out}");
    }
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
        self.objs(dir, kind, daa).first().unwrap_or_else(|| panic!("no {kind} in {dir}")).clone()
    }
}

const FEED: &str = "kpf feed definition v1\nquantity: example underlying\nunit: KAS per whole unit\nsources: median of three named public sources\ntime: the price at the DAA score t0, mapped to the accepting block's timestamp\nsessions: always open\n";
