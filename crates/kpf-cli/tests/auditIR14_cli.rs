//! Review IR14 of the exit build (docs/audit/REVIEW-IR14-exit-build.md) at the command line, from files, with no node,
//! as `exit_cli.rs` runs them: every transaction is verified in the script engine before its files are written.
//!
//! A test that shows a defect PASSES by asserting the behaviour as built, and says so ("AS BUILT, the defect").
//!
//! - `ir14_1_a_small_sides_ticket_and_its_renewals` (IR14-1): on a position whose bond is 0.4 KAS, `position exit` writes a
//!   ticket of 0.2 KAS and says its bound is 0.2 KAS, where a stranger's late execution loses only 0.1; the loop places a
//!   ticket again at every round where the side has none (here each round after the position came back holding the
//!   last ticket's coins), with no count of failed executions and no word of them.
//! - `ir14_3_the_loop_spends_a_live_ticket_under_the_counterpartys_statement` (IR14-3): B's own close stands on the
//!   position; A's ticket still fits the position that statement binds (B's statement writes B's time alone) and would
//!   be live again if it came back; A's loop spends it as dead.

#![allow(dead_code)]

use std::path::PathBuf;
use std::process::Command;

use kpf_protocol::bilateral::BilateralObj;
use kpf_protocol::exit::ExitNote;
use serde_json::{json, Value};

const KAS: u64 = 100_000_000;

/// A long `units` at 10 against B, `margin` KAS each, one position of 183 bytes landed at 30,600.
fn one_183(h: &mut H, lib: &Lib, market: &str, a: &str, b: &str, funder: &str, units: &str, margin: &str) -> String {
    let mut place = h.obj(&lib.dir, "script-KpfOrderPlace", 30_050);
    let mut orders = vec![];
    for (i, (who, way)) in [(a, "long"), (b, "short")].into_iter().enumerate() {
        let mut args: Vec<&str> = vec!["order", "place", "--direction", way, "--market", market, "--units", units, "--price", "10", "--margin", margin, "--dispute-period", "600", "--anchor", &lib.anchors[i], "--registry", &lib.registry, "--script", &place];
        if margin.parse::<f64>().unwrap_or(0.0) < 5.0 {
            // (The tool writes no order below 5 KAS of margin without --small; a side also comes there by the other
            // side's withdrawal, or a net that scales the counter margins down: review T32-5.)
            args.push("--small");
        }
        let (d, _) = h.build(who, &args);
        orders.push(h.obj(&d, "bilateral-order", 30_100 + 100 * i as u64));
        place = h.obj(&d, "script-KpfOrderPlace", 30_100 + 100 * i as u64);
    }
    let m = h.obj(&lib.dir, "script-KpfOrderMatch", 30_050);
    let mut args: Vec<&str> = vec!["order", "match", "--long", &orders[0], "--short", &orders[1], "--script", &m, "--daa", "30500"];
    if margin.parse::<f64>().unwrap_or(0.0) < 5.0 {
        args.push("--small");
    }
    let (d, _) = h.build(funder, &args);
    h.obj(&d, "bilateral-position", 30_600)
}

fn obj_of(f: &str) -> BilateralObj {
    BilateralObj::decode(&kpf_protocol::error::from_hex(read(f)["bilateral"].as_str().unwrap()).unwrap()).unwrap()
}

fn note_of(f: &str) -> ExitNote {
    let BilateralObj::Offer(o) = obj_of(f) else { panic!("{f} is not an offer note") };
    ExitNote::of_offer(&o).unwrap_or_else(|| panic!("{f} is an offered side, not a ticket"))
}

/// AS BUILT, the defect (IR14-1).
#[test]
fn ir14_1_a_small_sides_ticket_and_its_renewals() {
    let mut h = H::new("ir14-small");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let p = one_183(&mut h, &lib, &market, &a, &b, &funder, "2", "2");
    let BilateralObj::Position(x) = obj_of(&p) else { panic!("a position") };
    let bond = x.bond_of(1);
    assert_eq!(bond, 40_000_000, "the bond of A's close: 0.4 KAS");
    let w = h.p("loop-a");
    std::fs::create_dir_all(&w).unwrap();
    let pw = into(&w, &p, 30_600);
    let place = s(&h, "KpfOfferPlaceBilateral");
    let (_, out) = h.build(&a, &["position", "exit", "--position", &pw, "--side", "a", "--stop", "9.6", "--dir", &w, "--daa", "31000", "--anchor", &lib.anchors[7], "--registry", &lib.registry, "--script", &place]);
    // AS BUILT: the bound said is the least ticket, 0.2 KAS; a stranger's late execution of a bond of 0.4 loses 0.1
    // ((0.4 - 0.1) / 4 = 0.075, raised to the ender's pay), so each failed execution moves 0.2 of A's into the position
    // and costs its stater 0.1.
    assert!(out.contains("F, the ticket's coins: 0.2 KAS") && out.contains("at most the late void's cut of your side's close, 0.2 KAS"), "{out}");
    let cut = ((bond - 10_000_000) / 4).max(10_000_000);
    assert_eq!(cut, 10_000_000);
    // The ticket is spent by a stranger's late exit (not copied into the folder); the void gives the position back
    // holding its coins. Each round the loop gives the side a ticket again: no count, no word.
    let feed = h.p("feed.log");
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
    std::fs::write(&feed, format!("{}\n", json!({"tick": 31_100, "t": ms - 1_000, "p": 10.0}))).unwrap();
    let feed_arg = format!("{market}={feed}");
    let coins = h.funding_at(1_000, 30_000);
    let mut placed = 0;
    for k in 0..3u64 {
        let mut v = read(&pw);
        v["amount"] = json!(v["amount"].as_u64().unwrap() + 20_000_000);
        v["daa"] = json!(31_000 + 100 * k);
        std::fs::write(&pw, serde_json::to_string_pretty(&v).unwrap()).unwrap();
        let out = h.ok(&["executor", "run", "--dir", &w, "--keys", &a, "--key", &a, "--bond-max", "100", "--scripts", &lib.dir, "--daa", &(31_120 + 100 * k).to_string(), "--rounds", "1", "--funder", &funder, "--funding", &coins, "--out-dir", &w, "--feed-log", &feed_arg, "--anchor", &lib.anchors[11], "--registry", &lib.registry, "--jobs", "exits"]);
        assert!(out.contains("has no live ticket: one at the market's long levels kept in exits.json") && out.contains("ticket(s) placed in one transaction"), "round {k}: {out}");
        assert!(!out.to_lowercase().contains("failed execution"), "round {k}: nothing counts the failed executions: {out}");
        placed += 1;
    }
    assert_eq!(placed, 3, "AS BUILT: three tickets of 0.2 KAS in three rounds, and on");
}

/// AS BUILT, the defect (IR14-3).
#[test]
fn ir14_3_the_loop_spends_a_live_ticket_under_the_counterpartys_statement() {
    let mut h = H::new("ir14-busy");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let p = one_183(&mut h, &lib, &market, &a, &b, &funder, "10", "20");
    let w = h.p("loop-a");
    std::fs::create_dir_all(&w).unwrap();
    let place = s(&h, "KpfOfferPlaceBilateral");
    let (d, _) = h.build(&a, &["position", "exit", "--position", &p, "--side", "a", "--stop", "9.6", "--daa", "31000", "--anchor", &lib.anchors[7], "--registry", &lib.registry, "--script", &place]);
    let t = into(&w, &h.obj(&d, "offered-side", 31_010), 31_010);
    // B's own close stands on the position: the folder holds the statement in the position's place.
    let (d, out) = h.build(&b, &["position", "close", "--position", &p, "--side", "b", "--price", "10", "--force", "--t0", "31100", "--no-wait", "--script", &s(&h, "KpfBiState")]);
    assert!(out.contains("not submitted"), "{out}");
    let stf = into(&w, &h.obj(&d, "bilateral-statement", 31_110), 31_110);
    let BilateralObj::Statement { on, .. } = obj_of(&stf) else { panic!("a statement") };
    let n = note_of(&t);
    assert!(n.of_183(&on), "A's ticket fits the position B's statement binds: it is live again if the statement comes back");
    let feed = h.p("feed.log");
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
    std::fs::write(&feed, format!("{}\n", json!({"tick": 31_100, "t": ms - 1_000, "p": 10.0}))).unwrap();
    let feed_arg = format!("{market}={feed}");
    let coins = h.funding_at(1_000, 30_000);
    let out = h.ok(&["executor", "run", "--dir", &w, "--keys", &a, "--key", &a, "--bond-max", "100", "--scripts", &lib.dir, "--daa", "31120", "--rounds", "1", "--funder", &funder, "--funding", &coins, "--out-dir", &w, "--feed-log", &feed_arg, "--anchor", &lib.anchors[11], "--registry", &lib.registry, "--jobs", "exits"]);
    let tn = name_of(&t);
    assert!(out.lines().any(|l| l.starts_with("exits: the ticket ") && l.contains(&tn) && l.contains("is dead")), "AS BUILT: A's live ticket is called dead while B's statement stands: {out}");
    assert!(out.contains("== position exit: tickets replaced in one transaction"), "AS BUILT: and spent: {out}");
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
    fn lib(&mut self, funder: &str, anchors: usize) -> Lib {
        let n = anchors.to_string();
        let (dir, out) = self.build(funder, &["library", "create", "--form", "bilateral", "--anchors", &n]);
        let txs: Vec<String> = out.lines().filter_map(|l| l.strip_prefix("written: ")).filter(|f| f.ends_with("-tx.json")).map(String::from).collect();
        let anchors_files = self.objs(&dir, "bilateral-anchor", 30_050);
        Lib { dir, genesis: txs[0].clone(), registry: txs[1].clone(), anchors: anchors_files }
    }
    fn funding_at(&mut self, kas: u64, daa: u64) -> String {
        self.n += 1;
        let txid = format!("{:064x}", 0xe1e_0000u64 + self.n as u64);
        let path = self.p(&format!("funding-{}.json", self.n));
        std::fs::write(&path, serde_json::to_string(&json!([{ "txid": txid, "index": 0, "amount": kas * KAS, "daa": daa }])).unwrap()).unwrap();
        path
    }
    fn build(&mut self, funder: &str, args: &[&str]) -> (String, String) {
        let (out, stdout) = self.build_in(funder, args);
        assert!(stdout.contains("not submitted"), "{stdout}");
        (format!("{out}/dry-run"), stdout)
    }
    fn build_in(&mut self, funder: &str, args: &[&str]) -> (String, String) {
        let fund = self.funding_at(100_000, 0);
        self.n += 1;
        let out = self.p(&format!("out{}", self.n));
        let mut a: Vec<&str> = args.to_vec();
        a.extend(["--funder", funder, "--funding", &fund, "--out-dir", &out]);
        let stdout = self.ok(&a);
        (out, stdout)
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

fn read(f: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap()
}

const FEED: &str = "kpf feed definition v1\nquantity: example underlying\nunit: KAS per whole unit\nsources: median of three named public sources\ntime: the price at the DAA score t0, mapped to the accepting block's timestamp\nsessions: always open\n";
