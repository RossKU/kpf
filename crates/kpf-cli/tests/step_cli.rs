//! A default in steps at the command line (docs/DESIGN-LAYOUT-W3.md, 2; build STEP), from files, with no node: every
//! transaction is verified in the script engine before its files are written.
//!
//! - `position_liquidate_steps_by_default`: on the 183 form B's `position liquidate` of A below its line states the least
//!   step (the cut, the fee, what A keeps, what B is paid, B's next time), and `statement apply` writes the position
//!   after, the leg cut; `--whole` is refused where a step restores; `--leg 2` of a position of one leg is refused; where
//!   no step restores, the whole is stated.
//! - `a_step_behind_a_reserve`: on the 249 form B, behind its reserve, steps A in the position by default; `--whole` is
//!   refused there.

#![allow(dead_code)]

use std::path::PathBuf;
use std::process::Command;

use kaspa_consensus_core::tx::Transaction;
use kpf_protocol::bilateral::BilateralObj;
use kpf_protocol::exit::ExitNote;
use serde_json::{json, Value};

const KAS: u64 = 100_000_000;
const UNIT: i64 = 100_000_000;

/// A pair of orders, A long 10 at 10 and B short, 20 KAS each, matched into a position of 183 bytes landed at 30,600.
fn one_183(h: &mut H, lib: &Lib, market: &str, a: &str, b: &str, funder: &str, k: usize) -> (String, Vec<Transaction>) {
    let mut txs = vec![];
    let place = h.obj(&lib.dir, "script-KpfOrderPlace", 30_050);
    let (d, _) = h.build(a, &["order", "place", "--lib-unchecked", "--direction", "long", "--market", market, "--units", "10", "--price", "10", "--margin", "20", "--dispute-period", "600", "--anchor", &lib.anchors[2 * k], "--registry", &lib.registry, "--script", &place]);
    txs.push(tx_in(&d));
    let long = h.obj(&d, "bilateral-order", 30_100);
    let place = h.obj(&d, "script-KpfOrderPlace", 30_100);
    let (d, _) = h.build(b, &["order", "place", "--lib-unchecked", "--direction", "short", "--market", market, "--units", "10", "--price", "10", "--margin", "20", "--dispute-period", "600", "--anchor", &lib.anchors[2 * k + 1], "--registry", &lib.registry, "--script", &place]);
    txs.push(tx_in(&d));
    let short = h.obj(&d, "bilateral-order", 30_200);
    let m = h.obj(&lib.dir, "script-KpfOrderMatch", 30_050);
    let (d, _) = h.build(funder, &["order", "match", "--long", &long, "--short", &short, "--script", &m, "--daa", "30500"]);
    txs.push(tx_in(&d));
    (h.obj(&d, "bilateral-position", 30_600), txs)
}

/// B's reserve facing A: B behind it short 10 at 10, A long in the position with 20 KAS (as `exit_rest_cli.rs`).
fn facing(h: &mut H, lib: &Lib, market: &str, b: &str, a: &str, funder: &str, held: &str) -> (String, String) {
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (d, _) = h.build(b, &["reserve", "open", "--form", "bilateral", "--market", market, "--held", held, "--lib", &lib.genesis, "--anchor", &lib.anchors[8], "--registry", &lib.registry, "--script", &s(h, "KpfResOpenBilateral")]);
    let r = h.obj(&d, "either-reserve", 30_100);
    let (d, _) = h.build(b, &["order", "place", "--lib-unchecked", "--reserve", &r, "--direction", "short", "--market", market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[9], "--registry", &lib.registry, "--script", &s(h, "KpfOrderPlace")]);
    let short = h.obj(&d, "either-order", 30_200);
    let (d, _) = h.build(a, &["order", "place", "--takes-behind", "--margin", "20", "--direction", "long", "--market", market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[10], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &s(h, "KpfOrderPlace")]);
    let long = h.obj(&d, "either-order", 30_200);
    let takes = h.objs(&lib.dir, "script-KpfResTakeLeg", 30_050);
    let (d, _) = h.build(funder, &["order", "match", "--long", &long, "--short", &short, "--reserve", &r, "--take", &takes[0], "--script", &s(h, "KpfOrderMatchBehind")]);
    (h.obj(&d, "either-position", 30_900), h.obj(&d, "either-reserve", 30_900))
}

/// The position of a file.
fn position_of(f: &str) -> kpf_protocol::bilateral::Bilateral {
    let BilateralObj::Position(x) = obj_of(f) else { panic!("{f} is not a position of 183 bytes") };
    x
}


/// A long 10 at 10 against B, 20 KAS each. At 8.3 A's due is 3 KAS, below its line (4.5 % of 83 KAS, 3.735): B's
/// `position liquidate` states the least step of leg 1 by default, told before it is signed; `--whole` is refused
/// there, and `--leg 2` of a position of one leg; applied, the position goes on with the leg cut and B's time t0 + 701.
/// At 7.9 A's due is nothing: no step restores, and the tool states the whole.
#[test]
fn position_liquidate_steps_by_default() {
    let mut h = H::new("step-183");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12, &[]);
    let st = h.obj(&lib.dir, "script-KpfBiState", 30_050);
    let (pos, _) = one_183(&mut h, &lib, &market, &a, &b, &funder, 0);
    let x = position_of(&pos);
    let held = x.pot();
    let (st0, tk) = x.step(1, 1, &[830_000_000], 31_000, held).expect("the model's least step");
    let (d, out) = h.build(&b, &["position", "liquidate", "--position", &pos, "--side", "a", "--price", "8.3", "--t0", "31000", "--force", "--script", &st]);
    assert!(out.contains("a step (docs/DESIGN-LAYOUT-W3.md, 2): leg 1 cut by") && out.contains("the least that leaves side A at its floor on what stays after the fee"), "{out}");
    assert!(out.contains(&format!("the fee {} KAS", fmt(tk.amount))) && out.contains("steps again from DAA 31701 (t0 + 701)"), "{out}");
    assert!(out.contains("TICKETS: a step writes the stepping side's time alone"), "{out}");
    let s1 = h.obj(&d, "bilateral-statement", 31_010);
    let BilateralObj::Statement { st: got, .. } = obj_of(&s1) else { panic!("a statement") };
    assert_eq!(got, st0, "the tool states the model's least step");
    let err = h.refused(&b, &["position", "liquidate", "--position", &pos, "--side", "a", "--price", "8.3", "--t0", "31000", "--force", "--whole", "--script", &st]);
    assert!(err.contains("REFUSED: a step of leg 1 restores side A") && err.contains("the whole is answered WRONG there"), "{err}");
    let err = h.refused(&b, &["position", "liquidate", "--position", &pos, "--side", "a", "--price", "8.3", "--t0", "31000", "--force", "--leg", "2", "--script", &st]);
    assert!(err.contains("--leg 2: the position has 1 leg(s)"), "{err}");
    let err = h.refused(&b, &["position", "liquidate", "--position", &pos, "--side", "a", "--price", "8.5", "--t0", "31000", "--force", "--script", &st]);
    assert!(err.contains("REFUSED: side A is not below its maintenance less the tolerance at these prices"), "{err}");
    // Applied.
    let (d, out) = h.build(&funder, &["statement", "apply", "--statement", &s1, "--script", &h.obj(&lib.dir, "script-KpfStmtApply", 30_050)]);
    assert!(out.contains("applied as stated") && out.contains("a step (docs/DESIGN-LAYOUT-W3.md, 2): leg 1 goes on with"), "{out}");
    let after = position_of(&h.obj(&d, "bilateral-position", 31_620));
    assert_eq!(after.legs[0].size, 10 * UNIT - tk.cut(), "the leg cut");
    assert_eq!((after.b_cooldown, after.a_cooldown), (31_701, x.a_cooldown), "B's time t0 + 701, A's as it was");
    // At 7.9 no step restores: the whole.
    let (_, out) = h.build(&b, &["position", "liquidate", "--position", &pos, "--side", "a", "--price", "7.9", "--t0", "31000", "--force", "--script", &st]);
    assert!(out.contains("no step restores side A at these prices: the whole") && out.contains("the position ends"), "{out}");
}

/// B behind its reserve (300 KAS) short 10 at 10 against A long in the position with 20 KAS. At 8.3 B's
/// `position liquidate` states a step by default, written as a part of A's (flag 3), the fee to B with its bond at the
/// apply; `--whole` is refused there.
#[test]
fn a_step_behind_a_reserve() {
    let mut h = H::new("step-249");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12, &[]);
    let (p249, _) = facing(&mut h, &lib, &market, &b, &a, &funder, "300");
    let sb = h.obj(&lib.dir, "script-KpfBiStateBehind", 30_050);
    let (d, out) = h.build(&b, &["position", "liquidate", "--position", &p249, "--side", "a", "--price", "8.3", "--t0", "31000", "--script", &sb]);
    assert!(out.contains("a step (docs/DESIGN-LAYOUT-W3.md, 2): the leg cut by") && out.contains("paid to side B's key with its bond at the apply") && out.contains("side B steps again from DAA 31701 (t0 + 701)"), "{out}");
    assert!(!h.objs_if(&d, "either-statement").is_empty(), "the step's statement is written");
    let err = h.refused(&b, &["position", "liquidate", "--position", &p249, "--side", "a", "--price", "8.3", "--t0", "31000", "--whole", "--script", &sb]);
    assert!(err.contains("REFUSED: a step of the leg restores side A") && err.contains("the whole is answered WRONG there"), "{err}");
}

/// KAS of sompi, as the tool writes them.
fn fmt(v: i64) -> String {
    kpf_cli::args::fmt_kas(v as i128)
}

fn tx_in(dir: &str) -> Transaction {
    let f = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).find(|p| p.to_string_lossy().ends_with("-tx.json")).expect("a transaction's file");
    let v: Value = serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap();
    kpf_protocol::tx::tx_from_rpc_json(&v["transaction"]).unwrap()
}

// ------------------------------------------------------------------------------------------- the harness

fn obj_of(f: &str) -> BilateralObj {
    BilateralObj::decode(&kpf_protocol::error::from_hex(read(f)["bilateral"].as_str().unwrap()).unwrap()).unwrap()
}

fn note_of(f: &str) -> ExitNote {
    let BilateralObj::Offer(o) = obj_of(f) else { panic!("{f} is not an offer note") };
    ExitNote::of_offer(&o).unwrap_or_else(|| panic!("{f} is an offered side, not a ticket"))
}

fn name_of(f: &str) -> String {
    PathBuf::from(f).file_name().unwrap().to_string_lossy().into_owned()
}

/// `f` copied into the folder `dir`, landed at `daa`.
fn into(dir: &str, f: &str, daa: u64) -> String {
    let mut v = read(f);
    v["daa"] = json!(daa);
    let p = format!("{dir}/{}", PathBuf::from(f).file_name().unwrap().to_string_lossy());
    std::fs::write(&p, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    p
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
    /// The files of `kind` in `dir`, none where `dir` is not there.
    fn objs_if(&self, dir: &str, kind: &str) -> Vec<String> {
        if !std::path::Path::new(dir).exists() {
            return vec![];
        }
        let want = format!("-{}.json", kind.replace(' ', "-"));
        let mut all: Vec<String> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).filter(|p| p.to_string_lossy().ends_with(&want)).map(|p| p.display().to_string()).collect();
        all.sort();
        all
    }
    fn key(&self, name: &str) -> String {
        let path = self.p(&format!("{name}.key.json"));
        self.ok(&["key", "create", "--out", &path]);
        path
    }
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
    fn lib(&mut self, funder: &str, anchors: usize, more: &[&str]) -> Lib {
        let n = anchors.to_string();
        let mut args = vec!["library", "create", "--form", "bilateral", "--anchors", &n];
        args.extend_from_slice(more);
        let (dir, out) = self.build(funder, &args);
        let txs: Vec<String> = out.lines().filter_map(|l| l.strip_prefix("written: ")).filter(|f| f.ends_with("-tx.json")).map(String::from).collect();
        let anchors_files = self.objs(&dir, "bilateral-anchor", 30_050);
        Lib { dir, genesis: txs[0].clone(), registry: txs[1].clone(), anchors: anchors_files }
    }
    fn funding_at(&mut self, kas: u64, daa: u64) -> String {
        self.n += 1;
        let txid = format!("{:064x}", 0xe31_0000u64 + self.n as u64);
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

fn read(f: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap()
}

const FEED: &str = "kpf feed definition v1\nquantity: example underlying\nunit: KAS per whole unit\nsources: median of three named public sources\ntime: the price at the DAA score t0, mapped to the accepting block's timestamp\nsessions: always open\n";
