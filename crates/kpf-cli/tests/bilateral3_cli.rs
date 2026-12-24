//! Several legs between the same two, at the command line (docs/DESIGN-STEP2-LEGS.md 5.3 and 6; its last section
//! holds): the story offline, on files (`--funding FILE` in place of the node, the files' `node daa` set
//! as a node would say it). A library of 89 and a bilateral registry. (a) A buys 10 from B in one market and later sells
//! 4 to B: `executor run --dir` merges the two positions (the second turned) by nobody's signature, and a second pass sets
//! the two legs off: one leg, A long 6 at 10, the 4 KAS of A's gain moved to A, the counter margins scaled down; (b) two
//! positions of two markets: `--market-only` ones refused by `position merge`, marked ones merged; (c) on a position of
//! three legs of two markets, a withdrawal, a close alone and a step by the other side, each stated with a price a market
//! and applied. Every message about to be signed says what a user has after this step. Since review T32: a merge or a
//! net by nobody or one side is funded by a coin that landed two max delays after each position (T32-3); the set-off's
//! pass takes the funder's side's surplus with `--withdraw-surplus` (T32-5); a position A stated on is merged by B's key
//! alone (`--alone`, T32-2); a position whose count of legs is not its chain's is loaded by `position close --both` alone (T32-7).

use std::path::PathBuf;
use std::process::Command;

use kpf_protocol::cross::XLeg;
use kpf_protocol::error::{from_hex, hex32, to_hex};
use kpf_protocol::bilateral::{Bilateral, BilateralObj};
use serde_json::{json, Value};

const KAS: u64 = 100_000_000;

#[test]
fn several_legs_at_the_command_line() {
    let mut h = H::new("legs");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let m1 = h.market("1", FEED);
    let m2 = h.market("2", FEED2);
    let help = h.ok(&["help"]);
    for cmd in ["position merge", "leg net", "--market-only", "--apart", "--dir DIR --jobs merge,net"] {
        assert!(help.contains(cmd), "the help has no {cmd}");
    }
    let lib = h.lib(&funder, 4);
    let script = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (place, mat, merge, net, change2, settle) = (script(&h, "KpfOrderPlace"), script(&h, "KpfOrderMatch"), script(&h, "KpfBiMerge"), script(&h, "KpfBiNet"), script(&h, "KpfBiState"), script(&h, "KpfStmtApply"));
    let mut anchor = 0;
    // An order of `who` in `market`, its way, units, limit and margin, with any flags more: its file.
    let mut order = |h: &mut H, who: &str, market: &str, way: &str, units: &str, limit: &str, more: &[&str]| -> (String, String) {
        let mut args = vec!["order", "place", "--lib-unchecked", "--direction", way, "--market", market, "--units", units, "--price", limit, "--margin", "20", "--anchor", &lib.anchors[anchor % 4], "--registry", &lib.registry, "--script", &place];
        args.extend_from_slice(more);
        let (d, out) = h.build(who, &args);
        anchor += 1;
        (h.obj(&d, "bilateral-order", 30_100 + 10 * anchor as u64), out)
    };
    // The match of a long order and a short one, the long landed first: a position's file.
    let matched = |h: &mut H, long: &str, short: &str, daa: u64| -> (String, String) {
        let (d, out) = h.build(&funder, &["order", "match", "--long", long, "--short", short, "--script", &mat, "--daa", "30500"]);
        (h.obj(&d, "bilateral-position", daa), out)
    };

    // (a) A long 10 at 10 against B; then B long 4 at 11 against A (A sells 4).
    let (lo, out) = order(&mut h, &a, &m1, "long", "10", "10", &[]);
    assert!(out.contains("MARKED: its position will be one margin with everything this key holds") && out.contains("WHAT YOU HAVE"), "{out}");
    let (so, _) = order(&mut h, &b, &m1, "short", "10", "10", &[]);
    let (x1, out) = matched(&mut h, &lo, &so, 30_600);
    assert!(out.contains("the position is MARKED"), "{out}");
    let (lo, _) = order(&mut h, &b, &m1, "long", "4", "11", &[]);
    let (so, _) = order(&mut h, &a, &m1, "short", "4", "11", &[]);
    let (x2, _) = matched(&mut h, &lo, &so, 30_600);
    let dir = h.p("watch-a");
    std::fs::create_dir_all(&dir).unwrap();
    for (k, f) in [&x1, &x2].into_iter().enumerate() {
        std::fs::copy(f, format!("{dir}/acct{k}.json")).unwrap();
    }
    // (Review T34-5, closed in part B: two positions fresh from their matches carry no position cooldown, and the
    // builder merges them at once as `KpfBiMerge` takes them; it held them two max delays, to DAA 30,800, before.)
    let (_, out) = h.run_at(&a, 30_601, &["executor", "run", "--dir", &dir, "--jobs", "merge,net", "--merge-script", &merge, "--net-script", &net]);
    assert!(out.contains("merge:") && out.contains("signed by nobody"), "positions fresh from their matches merged at once: {out}");
    let (d, out) = h.run_at(&a, 30_800, &["executor", "run", "--dir", &dir, "--jobs", "merge,net", "--merge-script", &merge, "--net-script", &net]);
    assert!(out.contains("2 bilateral positions of your keys") && out.contains("merge:") && out.contains("one bilateral position of 2 legs (marked: of any markets): A long 10 at 10 KAS; A short 4 at 11 KAS") && out.contains("signed by nobody") && out.contains("WHAT YOU HAVE"), "{out}");
    let one = h.obj(&d, "bilateral-position", 31_000);
    let dir2 = h.p("watch-a2");
    std::fs::create_dir_all(&dir2).unwrap();
    std::fs::copy(&one, format!("{dir2}/one.json")).unwrap();
    let (d, out) = h.run_at(&a, 31_200, &["executor", "run", "--dir", &dir2, "--jobs", "merge,net", "--merge-script", &merge, "--net-script", &net, "--price", "10", "--withdraw-surplus", "--t0", "31200", "--withdraw-script", &change2, "--force"]);
    assert!(out.contains("net: the legs 0 and 1") && out.contains("opposite directions: netted") && out.contains("the position goes on with 1 legs: A long 6 at 10 KAS; A's margin 44 KAS, B's 36 KAS"), "{out}");
    assert!(out.contains("The tool offers each side's surplus") && out.contains("side A may withdraw") && out.contains("(the funder's side)"), "the surplus offered: {out}");
    // Review T32-5: the funder's side's surplus taken in the same pass, and why.
    assert!(out.contains("a false close stakes as little as") && out.contains("--withdraw-surplus: side A withdraws") && out.contains("funded by the net's change"), "the surplus taken in the pass: {out}");
    assert!(out.matches("not submitted").count() == 2, "two transactions, the net and the withdrawal: {out}");
    h.obj(&d, "bilateral-statement", 31_300);
    let netted = h.obj(&d, "bilateral-position", 31_100);
    assert!(read(&netted)["state"].as_str().unwrap().contains("count: 1001"), "one leg, the mark kept");

    // (b) Two markets: market-only positions are not merged; marked ones are.
    let mut two_markets = |h: &mut H, more: &[&str]| -> (String, String) {
        let (l1, _) = order(h, &a, &m1, "long", "2", "10", more);
        let (s1, _) = order(h, &b, &m1, "short", "2", "10", more);
        let (y1, _) = matched(h, &l1, &s1, 30_600);
        let (l2, _) = order(h, &a, &m2, "long", "5", "20", more);
        let (s2, _) = order(h, &b, &m2, "short", "5", "20", more);
        let (y2, _) = matched(h, &l2, &s2, 30_600);
        (y1, y2)
    };
    let (u1, u2) = two_markets(&mut h, &["--market-only"]);
    let err = h.refused(&a, &["position", "merge", "--position", &u1, "--with", &u2, "--script", &merge]);
    assert!(err.contains("REFUSED") && err.contains("without the mark the legs are of one market"), "{err}");
    let (k1, k2) = two_markets(&mut h, &[]);
    let (d, out) = h.build_at(&a, 30_800, &["position", "merge", "--position", &k1, "--with", &k2, "--script", &merge]);
    assert!(out.contains("one bilateral position of 2 legs (marked: of any markets)") && out.contains("NOTE: a statement on a position of several markets"), "{out}");
    let pair = h.obj(&d, "bilateral-position", 31_000);

    // (c) Three legs of two markets: the pair and another fill of market 1 merged.
    let (l3, _) = order(&mut h, &a, &m1, "long", "3", "10", &[]);
    let (s3, _) = order(&mut h, &b, &m1, "short", "3", "10", &[]);
    let (y3, _) = matched(&mut h, &l3, &s3, 30_600);
    let (d, out) = h.build_at(&a, 31_200, &["position", "merge", "--position", &pair, "--with", &y3, "--script", &merge]);
    assert!(out.contains("one bilateral position of 3 legs"), "{out}");
    let three = h.obj(&d, "bilateral-position", 31_200);
    // A take: a price a market (10 and 21), applied.
    let (d, out) = h.build(&a, &["position", "withdraw", "--position", &three, "--side", "a", "--amount", "1", "--t0", "31300", "--price", "10", "--price", "21", "--script", &change2, "--force"]);
    assert!(out.contains("a price a market: 10 KAS, 21 KAS") && out.contains("side A withdraws 1 KAS"), "{out}");
    let st = h.obj(&d, "bilateral-statement", 31_310);
    let (d, out) = h.build(&b, &["statement", "apply", "--statement", &st, "--script", &settle]);
    assert!(out.contains("applied as stated: the position goes on"), "{out}");
    assert_eq!(paid(&d, &a), 13 * KAS, "the amount and the bond to A (twice the lesser margin, 60 KAS, at 1,000 basis points)");
    // After A's take: its position merged by B's key alone (review T32-2), never by A's alone or nobody's.
    let taken = h.obj(&d, "bilateral-position", 34_000);
    let err = h.refused(&a, &["position", "merge", "--position", &taken, "--with", &y3, "--script", &merge]);
    assert!(err.contains("nobody's signature merges it") && err.contains("--alone"), "{err}");
    let err = h.refused(&a, &["position", "merge", "--position", &taken, "--with", &y3, "--script", &merge, "--alone"]);
    assert!(err.contains("the signer's own time is odd"), "A stated: A's key alone refused: {err}");
    let (_, out) = h.build_at(&b, 34_200, &["position", "merge", "--position", &taken, "--with", &y3, "--script", &merge, "--alone"]);
    assert!(out.contains("signed by B's key alone") && out.contains("the other side stated on a position here") && out.contains("WHAT YOU HAVE"), "{out}");
    // A close alone by A (on the same file: offline, each statement is a dry run of its own).
    let (d, out) = h.build(&a, &["position", "close", "--position", &three, "--side", "a", "--t0", "31300", "--price", "10", "--price", "20", "--script", &change2, "--force"]);
    assert!(out.contains("the position ends: A is paid"), "{out}");
    let st = h.obj(&d, "bilateral-statement", 31_310);
    let (_, out) = h.build(&b, &["statement", "apply", "--statement", &st, "--script", &settle]);
    assert!(out.contains("applied as stated: the position ends"), "{out}");
    // A step on A by B, A below its maintenance at 5 and 10: the whole position, the leg named 0.
    let err = h.refused(&a, &["position", "liquidate", "--position", &three, "--side", "a", "--t0", "31300", "--price", "5", "--price", "10", "--script", &change2, "--force"]);
    assert!(err.contains("is stated by side B's key"), "{err}");
    let (d, out) = h.build(&b, &["position", "liquidate", "--position", &three, "--side", "a", "--t0", "31300", "--price", "5", "--price", "10", "--script", &change2, "--force"]);
    assert!(out.contains("the position ends: A is paid"), "{out}");
    let st = h.obj(&d, "bilateral-statement", 31_310);
    let (_, out) = h.build(&a, &["statement", "apply", "--statement", &st, "--script", &settle]);
    assert!(out.contains("applied as stated: the position ends"), "{out}");
    // (d) A merge by both signatures, partly signed by A and landed by B (`key sign`), as a hand-over is.
    let partial = h.p("gather-both.json");
    let fund = h.funding_at(1_000, 31_000);
    let both_dir = h.p("both-out");
    let out = h.ok(&["position", "merge", "--position", &x1, "--with", &x2, "--both", "--script", &merge, "--funder", &a, "--key", &a, "--funding", &fund, "--partial", &partial, "--out-dir", &both_dir]);
    assert!(out.contains("signed by both keys") && out.contains("waits for the signature of") && out.contains("key sign"), "{out}");
    let out = h.ok(&["key", "sign", "--tx", &partial, "--lib", &lib.genesis, "--key", &b, "--inputs-unchecked", "--out-dir", &both_dir]);
    assert!(out.contains("YOU SIGN THIS") && out.contains("not submitted"), "{out}");
    // Netted by both signatures: both keys asked.
    let err = h.refused(&a, &["leg", "net", "--position", &three, "--both", "--script", &net]);
    assert!(err.contains("--both asks A's and B's keys") || err.contains("no two legs"), "{err}");

    // (e) Review T32-7: a position whose count of legs is not its chain's (only a lie nobody disputed writes one, its
    // stater's time odd): written here by hand from the first position, a leg more in its chain than its count says.
    // No command loads it but position close --both, and a close by both ends it.
    let bad = h.p("count-not-chain.json");
    let mut v = read(&x1);
    let lib = hex32(v["library"].as_str().unwrap()).unwrap();
    let BilateralObj::Position(x) = BilateralObj::decode(&from_hex(v["bilateral"].as_str().unwrap()).unwrap()).unwrap() else { panic!("a position") };
    let mut legs = x.legs.clone();
    legs.push(XLeg { size: x.legs[0].size / 2, ..x.legs[0] });
    let lie = Bilateral { legs, b_cooldown: 33_901, ..x };
    v["bilateral"] = json!(to_hex(&BilateralObj::Position(lie.clone()).encode()));
    v["redeem"] = json!(to_hex(&kpf_protocol::thin_artifacts::kit().object(&lib, &lie.hash())));
    std::fs::write(&bad, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    for args in [vec!["leg", "net", "--position", &bad, "--script", &net], vec!["position", "withdraw", "--position", &bad, "--side", "a", "--amount", "1", "--t0", "34000", "--price", "10", "--script", &change2, "--force"], vec!["position", "deposit", "--lib-unchecked", "--registry-unchecked", "--position", &bad, "--side", "a", "--amount", "1"]] {
        let err = h.refused(&a, &args);
        assert!(err.contains("its count of legs is not its legs'"), "{args:?}: {err}");
    }
    let held = v["amount"].as_u64().unwrap();
    let (to_a, to_b) = (kas(held / 2), kas(held - held / 2));
    let both_script = script(&h, "KpfBiCloseBoth");
    let (_, out) = h.build(&a, &["position", "close", "--both", "--position", &bad, "--to-a", &to_a, "--to-b", &to_b, "--key", &b, "--script", &both_script]);
    assert!(out.contains("this position's count of legs (1) is not its chain's (2)") && out.contains("a close by both ends it") && out.contains("all the position holds"), "{out}");
}

/// Sompi as KAS, written as the commands read it.
fn kas(sompi: u64) -> String {
    format!("{}.{:08}", sompi / KAS, sompi % KAS)
}

#[test]
fn an_order_apart() {
    let mut h = H::new("apart");
    let (funder, a) = (h.key("funder"), h.key("a"));
    let m1 = h.market("1", FEED);
    let lib = h.lib(&funder, 2);
    let place = h.obj(&lib.dir, "script-KpfOrderPlace", 30_050);
    let out_dir = h.p("apart-out");
    let fund = h.funding_at(100_000, 0);
    let out = h.ok(&["order", "place", "--lib-unchecked", "--direction", "long", "--market", &m1, "--units", "1", "--price", "10", "--margin", "20", "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &place, "--apart", "--funder", &a, "--funding", &fund, "--out-dir", &out_dir]);
    assert!(out.contains("--apart: the order is placed from a key of its own"), "{out}");
    let keys: Vec<PathBuf> = std::fs::read_dir(&out_dir).unwrap().map(|e| e.unwrap().path()).filter(|p| p.file_name().unwrap().to_string_lossy().starts_with("apart-")).collect();
    assert_eq!(keys.len(), 1, "the apart key's file written beside the others");
    let k = read(&keys[0].display().to_string());
    let o = h.obj(&format!("{out_dir}/dry-run"), "bilateral-order", 30_100);
    let state = read(&o)["state"].as_str().unwrap().to_string();
    let owner_hex = k["publicKey"].as_str().unwrap();
    let owner_bytes: Vec<String> = (0..32).map(|i| u8::from_str_radix(&owner_hex[2 * i..2 * i + 2], 16).unwrap().to_string()).collect();
    assert!(state.contains(&format!("owner: [{}]", owner_bytes.join(", "))), "the order's owner is the apart key: {state}");
    assert!(state.contains("direction: 31"), "marked by default, and facing either (one book a market): {state}");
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
        let dir = std::env::temp_dir().join(format!("kpf-two3-cli-{tag}-{}", std::process::id()));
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
        assert!(out.contains("132 scripts") && out.contains("KpfBiMerge, KpfBiNet"), "{out}");
        let txs: Vec<String> = out.lines().filter_map(|l| l.strip_prefix("written: ")).filter(|f| f.ends_with("-tx.json")).map(String::from).collect();
        let anchors_files = self.objs(&dir, "bilateral-anchor", 30_050);
        assert_eq!(anchors_files.len(), anchors);
        Lib { dir, genesis: txs[0].clone(), registry: txs[1].clone(), anchors: anchors_files }
    }
    fn funding_at(&mut self, kas: u64, daa: u64) -> String {
        self.n += 1;
        let txid = format!("{:064x}", 0x8f0_0000u64 + self.n as u64);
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
    /// `build`, funded by a coin that landed at `node daa` (a merge or a net by nobody or one side shows one that landed
    /// two max delays after each position it takes).
    fn build_at(&mut self, funder: &str, daa: u64, args: &[&str]) -> (String, String) {
        let fund = self.funding_at(100_000, daa);
        self.n += 1;
        let out = self.p(&format!("out{}", self.n));
        let mut a: Vec<&str> = args.to_vec();
        a.extend(["--funder", funder, "--funding", &fund, "--out-dir", &out]);
        let stdout = self.ok(&a);
        assert!(stdout.contains("not submitted"), "{stdout}");
        (format!("{out}/dry-run"), stdout)
    }
    /// A command run (its dry-run folder and what it printed), funded by a coin that landed at `node daa`.
    fn run_at(&mut self, funder: &str, daa: u64, args: &[&str]) -> (String, String) {
        let fund = self.funding_at(100_000, daa);
        self.n += 1;
        let out = self.p(&format!("out{}", self.n));
        let mut a: Vec<&str> = args.to_vec();
        a.extend(["--funder", funder, "--funding", &fund, "--out-dir", &out]);
        (format!("{out}/dry-run"), self.ok(&a))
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
/// What the transaction of a dry run pays to a key (sompi), in plain outputs.
fn paid(dir: &str, key_file: &str) -> u64 {
    let tx = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).find(|p| p.to_string_lossy().ends_with("-tx.json")).expect("a transaction").display().to_string();
    let v = read(&tx);
    let k = read(key_file)["publicKey"].as_str().expect("a key file's publicKey").to_string();
    v["transaction"]["outputs"].as_array().expect("outputs").iter().filter(|o| o["scriptPublicKey"].as_str().is_some_and(|s| s.contains(&k))).map(|o| o["value"].as_u64().unwrap()).sum()
}

const FEED: &str = "kpf feed definition v1\nquantity: example underlying\nunit: KAS per whole unit\nsources: median of three named public sources\ntime: the price at the DAA score t0, mapped to the accepting block's timestamp\nsessions: always open\n";
const FEED2: &str = "kpf feed definition v1\nquantity: another example underlying\nunit: KAS per whole unit\nsources: median of three named public sources\ntime: the price at the DAA score t0, mapped to the accepting block's timestamp\nsessions: always open\n";
