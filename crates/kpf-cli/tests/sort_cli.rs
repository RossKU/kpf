//! The sort's first step S1 at the command line (docs/DESIGN-SORT-LIVE.md, 12.9 and "As built, S1"), offline, on files
//! (`--funding FILE` in place of the node, the files' `node daa` set as a node would say it). K buys 10 of X and sells 20
//! to Y in one market, both orders marked (the default): K is the middle.
//!
//! - `position out`: told before it is signed (R, Q', the middle's pay, the tickets and offers, the rest's wait, and that a
//!   signed out is an option on the middle's limit); R between Y and X and Q' between Y and K written; refused where the
//!   middle stands below its line in either position at the reading, where another key funds it, where `--long` is the
//!   position in which the middle is short, with `--units`, and by the help's lines held to its flags.
//! - The loop's job `sort`: one round over a folder of the middle's two positions at a reading of the feed sends the out;
//!   with `--withdraw-first`, it first states the middle's withdrawal of each position it never stated on; a delegate is
//!   refused the job.

#![allow(dead_code)]

use std::path::PathBuf;
use std::process::Command;

use kpf_protocol::bilateral::{Bilateral, BilateralObj};
use kpf_protocol::error::from_hex;
use serde_json::{json, Value};

const KAS: u64 = 100_000_000;

/// The positions' landing; the rest ends 600 DAA after it.
const LANDED: u64 = 30_600;

fn position_of(f: &str) -> Bilateral {
    match BilateralObj::decode(&from_hex(read(f)["bilateral"].as_str().expect("a bilateral object")).unwrap()).unwrap() {
        BilateralObj::Position(x) => x,
        o => panic!("{f}: not a position: {o:?}"),
    }
}
fn key_of(f: &str) -> [u8; 32] {
    let hex = read(f)["publicKey"].as_str().expect("a key file").to_string();
    from_hex(&hex).unwrap().try_into().unwrap()
}
fn into(dir: &str, f: &str, daa: u64) -> String {
    let mut v = read(f);
    v["daa"] = json!(daa);
    let p = format!("{dir}/{}", PathBuf::from(f).file_name().unwrap().to_string_lossy());
    std::fs::write(&p, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    p
}
/// A line of the feed's log: a reading of the grid time `tick`, read now (a statement at a reading of the past is refused).
fn feed_line(tick: u64, p: f64) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |x| x.as_millis() as u64);
    format!("{}\n", json!({"tick": tick, "t": now, "p": p}))
}

/// The middle's two positions: P, K long 10 at 10 against X (20 KAS a side), and Q, K short 20 at 10 against Y (40 KAS
/// a side; an order holds 20 whole units at the most), both landed at `LANDED`.
fn middle(h: &mut H, lib: &Lib, market: &str, funder: &str, k: &str, x: &str, y: &str) -> (String, String) {
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let mut order = |h: &mut H, who: &str, way: &str, units: &str, margin: &str, anchor: usize| -> String {
        let (d, _) = h.build(who, &["order", "place", "--direction", way, "--market", market, "--units", units, "--price", "10", "--margin", margin, "--anchor", &lib.anchors[anchor], "--registry", &lib.registry, "--script", &s(h, "KpfOrderPlace")]);
        h.obj(&d, "bilateral-order", 30_100 + anchor as u64)
    };
    let (kl, xs) = (order(h, k, "long", "10", "20", 0), order(h, x, "short", "10", "20", 1));
    let (yl, ks) = (order(h, y, "long", "20", "40", 2), order(h, k, "short", "20", "40", 3));
    let (d, _) = h.build(funder, &["order", "match", "--long", &kl, "--short", &xs, "--script", &s(h, "KpfOrderMatch"), "--daa", "30500"]);
    let p = h.obj(&d, "bilateral-position", LANDED);
    let (d, _) = h.build(funder, &["order", "match", "--long", &yl, "--short", &ks, "--script", &s(h, "KpfOrderMatch"), "--daa", "30500"]);
    let q = h.obj(&d, "bilateral-position", LANDED);
    (p, q)
}

#[test]
fn an_out_at_the_command_line() {
    let mut h = H::new("out");
    let (funder, k, x, y) = (h.key("funder"), h.key("k"), h.key("x"), h.key("y"));
    let market = h.market("1", FEED);
    let help = h.ok(&["help"]);
    for said in ["position out", "--long FILE --short FILE --price KAS", "close-both,sort", "[--withdraw-first]", "the sort (job sort"] {
        assert!(help.contains(said), "the help has no {said}");
    }
    let lib = h.lib(&funder, 12);
    let out_script = h.obj(&lib.dir, "script-KpfBiOut", 30_050);
    let (p, q) = middle(&mut h, &lib, &market, &funder, &k, &x, &y);
    let (xp, xq) = (position_of(&p), position_of(&q));
    assert_eq!((xp.a_key, xp.b_key, xq.a_key, xq.b_key), (key_of(&k), key_of(&x), key_of(&y), key_of(&k)));
    let args = |price: &str| -> Vec<String> { ["position", "out", "--long", &p, "--short", &q, "--price", price, "--script", &out_script].iter().map(|s| s.to_string()).collect() };
    let a = |v: &[String]| v.iter().map(|s| s.as_str()).collect::<Vec<_>>().join("\u{1}");
    let argv = a(&args("10"));
    let (d, out) = h.build(&k, &argv.split('\u{1}').collect::<Vec<_>>());
    for said in [
        "the out: the middle",
        "R: P's leg, 10 units at 10 KAS; X keeps its margin 20 KAS",
        "Y is struck again at P's entry at the middle's letter (side A): its margin 20 KAS",
        "Q': what stays of Q, 10 units at 10 KAS between the middle and Y: the middle's margin 20 KAS, Y's 20 KAS",
        "the middle is paid 40 KAS",
        "Y's on Q follows R (its letter is kept) and Q'",
        "THE REST: no node takes it before DAA 31200",
        "A SIGNED OUT IS AN OPTION ON YOUR LIMIT",
    ] {
        assert!(out.contains(said), "`{said}` not said: {out}");
    }
    let made = h.objs(&d, "bilateral-position", 31_300);
    assert_eq!(made.len(), 2, "R and Q'");
    let (r, rest) = (position_of(&made[0]), position_of(&made[1]));
    let (r, rest) = if r.a_key == key_of(&y) && r.b_key == key_of(&x) { (r, rest) } else { (rest, r) };
    assert_eq!((r.a_key, r.b_key), (key_of(&y), key_of(&x)), "R: Y at the middle's letter, X at its own");
    assert_eq!((r.a_margin, r.b_margin), (20 * KAS as i64, 20 * KAS as i64));
    assert_eq!((r.birth, r.b_cooldown), ([xq.birth[0], xp.birth[1]], xp.b_cooldown), "R: Y's birth from Q, X's from P");
    assert_eq!((rest.a_key, rest.b_key, rest.birth), (key_of(&y), key_of(&k), xq.birth), "Q' between Y and K, Q's births");
    assert_eq!((rest.a_margin, rest.b_margin), (20 * KAS as i64, 20 * KAS as i64));
    // Refused: the middle below its line in P at 8 (its 20 KAS of margin on 100 all lost); another key funding it; --long
    // the short one; --units.
    let argv = a(&args("8"));
    let err = h.refused(&k, &argv.split('\u{1}').collect::<Vec<_>>());
    assert!(err.contains("your line in P stands below its maintenance less the tolerance at 8 KAS") && err.contains("IR18-8"), "{err}");
    let argv = a(&args("10"));
    let mut v: Vec<&str> = argv.split('\u{1}').collect();
    v.extend(["--key", &k]);
    let err = h.refused(&x, &v);
    assert!(err.contains("funded from the middle's own key"), "{err}");
    let err = h.refused(&k, &["position", "out", "--long", &q, "--short", &p, "--price", "10", "--script", &out_script]);
    assert!(err.contains("--long is the position in which the shared key is long"), "{err}");
    let err = h.refused(&k, &["position", "out", "--long", &p, "--short", &q, "--price", "10", "--units", "5", "--script", &out_script]);
    assert!(err.contains("re-pairs the smaller position whole"), "{err}");
    // The larger long: K long 20 against X and short 10 against Y; P, re-paired whole, is the short one, Y kept whole
    // and X struck again in R, Q' K long 10 against X.
    let s2 = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let mut order = |h: &mut H, who: &str, way: &str, units: &str, margin: &str, anchor: usize| -> String {
        let (d, _) = h.build(who, &["order", "place", "--direction", way, "--market", &market, "--units", units, "--price", "10", "--margin", margin, "--anchor", &lib.anchors[anchor], "--registry", &lib.registry, "--script", &s2(h, "KpfOrderPlace")]);
        h.obj(&d, "bilateral-order", 30_100 + anchor as u64)
    };
    let (kl, xs) = (order(&mut h, &k, "long", "20", "40", 4), order(&mut h, &x, "short", "20", "40", 5));
    let (yl, ks) = (order(&mut h, &y, "long", "10", "20", 6), order(&mut h, &k, "short", "10", "20", 7));
    let (d, _) = h.build(&funder, &["order", "match", "--long", &kl, "--short", &xs, "--script", &s2(&h, "KpfOrderMatch"), "--daa", "30500"]);
    let long2 = h.obj(&d, "bilateral-position", LANDED);
    let (d, _) = h.build(&funder, &["order", "match", "--long", &yl, "--short", &ks, "--script", &s2(&h, "KpfOrderMatch"), "--daa", "30500"]);
    let short2 = h.obj(&d, "bilateral-position", LANDED);
    let (d, out) = h.build(&k, &["position", "out", "--long", &long2, "--short", &short2, "--price", "10", "--script", &out_script]);
    assert!(out.contains("R: P's leg, 10 units at 10 KAS; X keeps its margin 20 KAS") && out.contains("(side B)") && out.contains("Q': what stays of Q, 10 units at 10 KAS between the middle and Y"), "P the short position, its counterparty kept whole at its letter: {out}");
    let made = h.objs(&d, "bilateral-position", 31_300);
    assert!(made.iter().map(|f| position_of(f)).any(|r| (r.a_key, r.b_key) == (key_of(&y), key_of(&x))), "R: Y long (A, kept whole), X short at the middle's letter");
    // Two positions of the same two keys: no middle.
    let err = h.refused(&k, &["position", "out", "--long", &p, "--short", &p, "--price", "10", "--script", &out_script]);
    assert!(err.contains("share no one key with two other keys apart"), "{err}");
}

#[test]
fn the_loop_sorts_its_own_keys() {
    let mut h = H::new("sortjob");
    let (funder, k, x, y) = (h.key("funder"), h.key("k"), h.key("x"), h.key("y"));
    let market = h.market("1", FEED);
    let lib = h.lib(&funder, 12);
    let (p, q) = middle(&mut h, &lib, &market, &funder, &k, &x, &y);
    let feed = h.p("feed.log");
    std::fs::write(&feed, [feed_line(31_200, 10.0), feed_line(31_300, 10.0)].concat()).unwrap();
    let feed_arg = format!("{market}={feed}");
    // One round at 31,350: the pair has rested; the out at the newest grid reading, signed to send.
    let run = |h: &mut H, name: &str, more: &[&str]| -> String {
        let w = h.p(name);
        std::fs::create_dir_all(&w).unwrap();
        into(&w, &p, LANDED);
        into(&w, &q, LANDED);
        let coins = h.funding_at(1_000, 30_000);
        let mut v = vec!["executor", "run", "--dir", &w, "--keys", &k, "--key", &k, "--scripts", &lib.dir, "--daa", "31350", "--rounds", "1", "--funder", &k, "--funding", &coins, "--out-dir", &w, "--feed-log", &feed_arg, "--anchor", &lib.anchors[11], "--registry", &lib.registry, "--jobs", "keep,sort"];
        v.extend_from_slice(more);
        h.ok(&v)
    };
    let out = run(&mut h, "w1", &[]);
    assert!(out.contains("sort: the out of") && out.contains("signed to send it at once") && out.contains("the out: the middle") && out.contains("== position out"), "{out}");
    // Before the rest ends (31,199), no out.
    let w = h.p("w0");
    std::fs::create_dir_all(&w).unwrap();
    into(&w, &p, LANDED);
    into(&w, &q, LANDED);
    let coins = h.funding_at(1_000, 30_000);
    let out = h.ok(&["executor", "run", "--dir", &w, "--keys", &k, "--key", &k, "--scripts", &lib.dir, "--daa", "31199", "--rounds", "1", "--funder", &k, "--funding", &coins, "--out-dir", &w, "--feed-log", &feed_arg, "--anchor", &lib.anchors[11], "--registry", &lib.registry, "--jobs", "keep,sort"]);
    assert!(!out.contains("sort: the out of"), "a pair that has not rested is left: {out}");
    // --withdraw-first: the middle withdraws each position it never stated on to its floor first (14.5 KAS of P's 20 at
    // 10: the floor 5.5), and sends no out that round.
    let out = run(&mut h, "w2", &["--withdraw-first"]);
    assert!(out.contains("sort: the middle withdraws") && out.contains("== position withdraw") && !out.contains("sort: the out of"), "{out}");
    assert!(out.matches("sort: the middle withdraws").count() == 2, "both positions, at one grid time: {out}");
    // A delegate is refused the job.
    let err = h.refused(&funder, &["executor", "run", "--dir", &w, "--watch-for", &k, "--jobs", "keep,sort", "--feed-log", &feed_arg, "--rounds", "1", "--daa", "31350"]);
    assert!(err.contains("takes its participant out of the middle") && err.contains("--jobs sort"), "{err}");
}

// ------------------------------------------------------------------------------------------- the harness (copied)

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
        let dir = std::env::temp_dir().join(format!("kpf-sort-cli-{tag}-{}", std::process::id()));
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
    fn market(&mut self, tag: &str, feed_text: &str) -> String {
        let funder = self.p("funder.key.json");
        let committee = self.p("committee.json");
        if !std::path::Path::new(&committee).exists() {
            self.build(&funder, &["committee", "create", "--daa", "30000", "--out", &committee]);
        }
        let feed = self.p(&format!("feed{tag}.txt"));
        std::fs::write(&feed, feed_text).unwrap();
        let market = self.p(&format!("market{tag}.json"));
        self.ok(&["market", "create", "--committee", &committee, "--feed", &feed, "--out", &market]);
        market
    }
    fn lib(&mut self, funder: &str, anchors: usize) -> Lib {
        let n = anchors.to_string();
        let (dir, out) = self.build(funder, &["library", "create", "--form", "bilateral", "--anchors", &n]);
        assert!(out.contains("57 scripts") && out.contains("the sort's out (KpfBiOut"), "{out}");
        assert!(out.contains("3 more copies of KpfBiOut"), "library create writes three more copies of the out: {out}");
        let txs: Vec<String> = out.lines().filter_map(|l| l.strip_prefix("written: ")).filter(|f| f.ends_with("-tx.json")).map(String::from).collect();
        let anchors_files = self.objs(&dir, "bilateral-anchor", 30_050);
        assert_eq!(anchors_files.len(), anchors);
        Lib { dir, genesis: txs[0].clone(), registry: txs[1].clone(), anchors: anchors_files }
    }
    fn funding_at(&mut self, kas: u64, daa: u64) -> String {
        self.n += 1;
        let txid = format!("{:064x}", 0x8f1_0000u64 + self.n as u64);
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
        let mut all: Vec<PathBuf> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).filter(|p| p.to_string_lossy().ends_with(&want) && !p.file_name().unwrap().to_string_lossy().contains(&format!("-disputed{want}"))).collect();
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
