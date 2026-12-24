//! Review IR15 (docs/audit/REVIEW-IR15-fee-mark.md): the loop's settle of a fee a reserve pays (job settle, step 2 of the
//! marks, docs/DESIGN-MARK-LIVE.md 3.8), at the command line, from files, with no node, as corrected (docs/DESIGN-MARK-LIVE.md,
//! "As built, the corrections of review IR15"). The harness is `auditM2_fee_mark_cli.rs`'s, copied as it is.
//!
//! - `ir15_2_the_settle_where_something_is_at_risk` (IR15-2): on the market's book of 1 bp a day at 25 days, a leg of
//!   one unit at a reading of 10 and a leg of ten whose price fell to 9.5 are not marked (nothing at risk); a leg of ten
//!   at 10.6 is (its gain past the leg's floor), settling only; a leg of 0.3 units at 10.6 is due but its gain is below
//!   the least of a settle-only mark: nothing is taken out of the margin, and the alarm says by when to close.
//! - `ir15_3_the_settle_is_held_to_bond_max` (IR15-3): with `--bond-max 0.3` the settle is not stated and its bond is
//!   said; with 100 it is.
//! - `ir15_4_the_settle_tells_the_tickets_it_ends` (IR15-4): the settle's lines, and the counterparty's loop reading the
//!   mark, say that it ends both sides' exit tickets once applied.
//!
//! Run with `CARGO_BUILD_JOBS=2 cargo test --jobs 2 -p kpf-cli --test auditIR15_cli`.

#![allow(dead_code)]

use std::path::PathBuf;
use std::process::Command;

use serde_json::{json, Value};

const KAS: u64 = 100_000_000;
/// The fee's clock: the orders' landing.
const CLOCK: u64 = 30_200;
/// A day of DAA.
const DAY: u64 = 864_000;

/// B's reserve R (`held` KAS) facing A on the market's fee book of 1 bp a day, R paying it: B behind R short `units` at
/// 10 and A long in the position with 20 KAS. The position and R after its take, landed at 30,900; the fee's clock at
/// 30,200. (`auditM2_fee_mark_cli.rs`'s `facing_fee` with the units said.)
fn facing_fee(h: &mut H, lib: &Lib, market: &str, b: &str, a: &str, funder: &str, held: &str, units: &str) -> (String, String) {
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (d, _) = h.build(b, &["reserve", "open", "--form", "bilateral", "--market", market, "--held", held, "--lib", &lib.genesis, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &s(h, "KpfResOpenBilateral")]);
    let r = h.obj(&d, "either-reserve", 30_100);
    let (d, _) = h.build(b, &["order", "place", "--lib-unchecked", "--reserve", &r, "--direction", "short", "--market", market, "--units", units, "--price", "10", "--fee-bps", "1", "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &s(h, "KpfOrderPlace")]);
    let short = h.obj(&d, "either-order", CLOCK);
    let (d, _) = h.build(a, &["order", "place", "--takes-behind", "--margin", "20", "--direction", "long", "--market", market, "--units", units, "--price", "10", "--fee-bps", "-1", "--anchor", &lib.anchors[2], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &s(h, "KpfOrderPlace")]);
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

/// One round of A's loop in a new folder `name` holding the position and R, at 25 days of the fee's clock and a
/// reading of `price` at that grid time, with `--bond-max` `bond_max`: what it said, and the folder.
#[allow(clippy::too_many_arguments)]
fn settle_round(h: &mut H, lib: &Lib, market: &str, a: &str, funder: &str, pos: &str, r: &str, name: &str, price: f64, bond_max: &str) -> (String, String) {
    let t25 = CLOCK + 25 * DAY;
    let feed = h.p(&format!("{name}-feed.log"));
    std::fs::write(&feed, [feed_line(t25 - DAY, price), feed_line(t25, price)].concat()).unwrap();
    let feed_arg = format!("{market}={feed}");
    let coins = h.funding_at(1_000, 30_000);
    let w = h.p(name);
    std::fs::create_dir_all(&w).unwrap();
    into(&w, pos, 30_900);
    into(&w, r, 30_900);
    let out = h.ok(&["executor", "run", "--dir", &w, "--keys", a, "--key", a, "--bond-max", bond_max, "--scripts", &lib.dir, "--daa", &(t25 + 10).to_string(), "--rounds", "1", "--funder", funder, "--funding", &coins, "--out-dir", &w, "--feed-log", &feed_arg, "--anchor", &lib.anchors[11], "--registry", &lib.registry, "--jobs", "keep,watch,settle"]);
    (out, w)
}

/// The settle's lines and alarms of a round.
fn said(out: &str) -> Vec<&str> {
    out.lines().filter(|l| l.starts_with("settle:") || l.starts_with("the mark at") || l.contains("is not settled")).collect()
}

/// IR15-2 (medium), corrected: the settle runs where something is at risk (`Either::settle_at`), settles only, and never
/// takes margin out. On the market's book of 1 bp a day, R paying, at 25 days of the fee's clock:
///
/// 1. One unit at a reading of 10 (stated at 9.988): A's gain 0.013 (the fee 0.025 less the shade), the leg's floor in
///    R 0.53: a close would be paid it at once; nothing is stated, nothing said (as built: marked, 0.1 KAS out of A's
///    margin).
/// 2. Ten units, the price fallen to 9.5: A's gain -4.864, the fee netted in the loss: nothing (as built: marked, R paid
///    4.864 and 0.1 KAS out).
/// 3. Ten units at a reading of 10.6 (stated at 10.58728): A's gain 6.1228 past the leg's floor of 5.3: marked there,
///    settling only (nothing taken out), R paying 6.1228.
/// 4. 0.3 units at 10.6: the gain 0.183684 past the floor of 0.159 and below the least of a settle-only mark (0.2):
///    nothing stated and nothing taken out; the alarm says so and to close.
#[test]
fn ir15_2_the_settle_where_something_is_at_risk() {
    let mut h = H::new("ir15-risk");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12);
    let (pos, r2) = facing_fee(&mut h, &lib, &market, &b, &a, &funder, "300", "1");
    let (out, w) = settle_round(&mut h, &lib, &market, &a, &funder, &pos, &r2, "one-unit", 10.0, "100");
    assert!(said(&out).is_empty() && h.objs_if(&format!("{w}/dry-run"), "either-statement").is_empty(), "nothing at risk, nothing stated or said: {out}");
    let (pos, r2) = facing_fee(&mut h, &lib, &market, &b, &a, &funder, "300", "10");
    let (out, w) = settle_round(&mut h, &lib, &market, &a, &funder, &pos, &r2, "fallen", 9.5, "100");
    assert!(said(&out).is_empty() && h.objs_if(&format!("{w}/dry-run"), "either-statement").is_empty(), "a net loss, nothing stated or said: {out}");
    let (out, w) = settle_round(&mut h, &lib, &market, &a, &funder, &pos, &r2, "risen", 10.6, "100");
    assert!(out.contains("6.1228 KAS with the fee, is past the leg's floor in the reserve (5.3 KAS)") && out.contains("side A marks it there, settling only"), "{out}");
    assert!(out.contains("the mark at 10.58728 KAS: side A takes nothing out") && out.contains("pays 6.1228 KAS") && !out.contains("taking out"), "{out}");
    assert_eq!(h.objs_if(&format!("{w}/dry-run"), "either-statement").len(), 1, "the settle's mark written");
    for l in said(&out) {
        println!("IR15-2, risen: {l}");
    }
    let (pos, r2) = facing_fee(&mut h, &lib, &market, &b, &a, &funder, "300", "0.3");
    let (out, w) = settle_round(&mut h, &lib, &market, &a, &funder, &pos, &r2, "small", 10.6, "100");
    assert!(out.contains("is not settled: its gain is below the least a settle-only mark takes (0.2 KAS), and the loop takes no margin out to reach it"), "{out}");
    assert!(out.contains("at 10.58728 KAS its gain, 0.183684 KAS with the fee, is past the leg's floor in the reserve (0.159 KAS") && out.contains("close (`position close`) before it grows"), "{out}");
    assert!(h.objs_if(&format!("{w}/dry-run"), "either-statement").is_empty(), "nothing stated: {out}");
    for l in said(&out) {
        println!("IR15-2, small: {l}");
    }
}

/// IR15-3 (low), corrected: the settle builds its mark first and holds its bond to `--bond-max`, as the loop's close and
/// liquidation are (review IR4-3). Ten units at a reading of 10.6 (A's gain 6.1228 past the floor): under `--bond-max
/// 0.3` nothing is stated and the alarm says the bond; under 100 the mark is stated with that bond.
#[test]
fn ir15_3_the_settle_is_held_to_bond_max() {
    let mut h = H::new("ir15-bond");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12);
    let (pos, r2) = facing_fee(&mut h, &lib, &market, &b, &a, &funder, "300", "10");
    let (out, w) = settle_round(&mut h, &lib, &market, &a, &funder, &pos, &r2, "held", 10.6, "0.3");
    assert!(out.contains("is not settled: not stated: the settle's bond is") && out.contains("above --bond-max 0.3 KAS"), "{out}");
    assert!(h.objs_if(&format!("{w}/dry-run"), "either-statement").is_empty(), "nothing stated: {out}");
    let bond: f64 = out.split("the settle's bond is ").nth(1).and_then(|s| s.split(' ').next()).and_then(|s| s.parse().ok()).unwrap_or_else(|| panic!("the bond said: {out}"));
    assert!(bond > 0.3, "{out}");
    let (out, w) = settle_round(&mut h, &lib, &market, &a, &funder, &pos, &r2, "free", 10.6, "100");
    assert!(out.contains(&format!("its bond {bond} KAS")) && h.objs_if(&format!("{w}/dry-run"), "either-statement").len() == 1, "under --bond-max 100 stated with that bond: {out}");
    println!("IR15-3: the settle's bond {bond} KAS: not stated under --bond-max 0.3, stated under 100");
}

/// IR15-4 (low), corrected: told. The settle's lines say that the mark, once applied, ends both sides' exit tickets on the
/// position and any offer bound to its legs, and who renews them; the counterparty's loop (B, behind R) reading A's
/// settle, judged right, says the same of its own side's ticket, once.
#[test]
fn ir15_4_the_settle_tells_the_tickets_it_ends() {
    let mut h = H::new("ir15-tickets");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market("market.json", "feed.txt", FEED);
    let lib = h.lib(&funder, 12);
    let (pos, r2) = facing_fee(&mut h, &lib, &market, &b, &a, &funder, "300", "10");
    let (out, w) = settle_round(&mut h, &lib, &market, &a, &funder, &pos, &r2, "settle", 10.6, "100");
    assert!(out.contains("settle: once applied, the mark moves the leg's entry and the fee's clock: it ends both sides' exit tickets on") && out.contains("a delegate never renews: review IR15-4"), "{out}");
    assert!(out.contains("once applied, a mark moves the leg's entry (and a fee's clock): it ends both sides' exit tickets"), "the mark's told line: {out}");
    let made = h.objs_if(&format!("{w}/dry-run"), "either-statement");
    assert_eq!(made.len(), 1);
    // B's loop, its folder holding R and A's mark, landed 10 DAA after its time and read 10 DAA later.
    let t25 = CLOCK + 25 * DAY;
    let feed = h.p("b-feed.log");
    std::fs::write(&feed, [feed_line(t25 - DAY, 10.6), feed_line(t25, 10.6)].concat()).unwrap();
    let coins = h.funding_at(1_000, 30_000);
    let wb = h.p("loop-b");
    std::fs::create_dir_all(&wb).unwrap();
    into(&wb, &r2, 30_900);
    into(&wb, &made[0], t25 + 10);
    let out = h.ok(&["executor", "run", "--dir", &wb, "--keys", &b, "--key", &b, "--bond-max", "100", "--scripts", &lib.dir, "--daa", &(t25 + 20).to_string(), "--rounds", "1", "--funder", &funder, "--funding", &coins, "--out-dir", &wb, "--feed-log", &format!("{market}={feed}"), "--anchor", &lib.anchors[11], "--registry", &lib.registry, "--jobs", "keep,watch"]);
    assert!(out.contains(&format!("a mark by side A of DAA {t25} on")) && out.contains("its fee's clock and ends the exit ticket of side B on this position"), "B's loop: {out}");
    assert!(!out.contains("WRONG"), "a right settle: {out}");
    for l in out.lines().filter(|l| l.starts_with("a mark by side")) {
        println!("IR15-4, B's loop: {l}");
    }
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
        self.objs(dir, kind, daa).first().unwrap_or_else(|| panic!("no {kind} in {dir}")).clone()
    }
}

fn read(f: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap()
}

const FEED: &str = "kpf feed definition v1\nquantity: example underlying\nunit: KAS per whole unit\nsources: median of three named public sources\ntime: the price at the DAA score t0, mapped to the accepting block's timestamp\nsessions: always open\n";
