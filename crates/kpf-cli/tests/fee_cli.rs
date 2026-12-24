//! A holding fee on a bilateral position at the command line (docs/DESIGN-SWITCHES.md, B.9's first piece, its commands),
//! offline, on files (`--funding FILE` in place of the node, the files' `node daa` set as a node would say it). A library of
//! the live forms and a bilateral registry; a committee and its market. One book a market (docs/DESIGN-ONE-BOOK.md).
//!
//! A long that pays 1 bp a day and a short that is paid it match by `KpfOrderMatch`, the long resting (its fee written),
//! the fee counted from the later order's landing; a short that pays 1 bp crosses the long too (they sum to 2). `show` and
//! `book` say the fee by side; a withdrawal counts it to its time and moves the clock by whole ticks; its row is answered
//! by `KpfBiAnswerRowHoldingFee`; a merge of a position with a fee asks both keys (the merge's twin). `buy` meets a fee line only
//! within its `--fee-bps`, and says the line it passed over with the flag that takes it.

use std::path::PathBuf;
use std::process::Command;

use kpf_protocol::bilateral::BilateralObj;
use kpf_protocol::error::from_hex;
use serde_json::{json, Value};

const KAS: i64 = 100_000_000;

#[test]
fn a_fee_book_from_its_orders_to_a_withdrawal_answered_by_the_twin() {
    let mut h = H::new("story");
    let w = World::new(&mut h);
    let (a, b, c) = (h.key("a"), h.key("b"), h.key("c"));
    // A long that pays 1 bp a day; a short that is paid it; a short that pays 1 bp too.
    let place = |h: &mut H, who: &str, dir: &str, fee: &str, anchor: &str, daa: u64| -> (String, String) {
        let (d, out) = h.build(who, &["order", "place", "--lib-unchecked", "--direction", dir, "--market", &w.market, "--units", "4", "--price", "10", "--margin", "20", "--anchor", anchor, "--registry", &w.registry, "--script", &w.place, "--fee-bps", fee]);
        (h.obj(&d, "bilateral-order", daa), out)
    };
    let (long, out) = place(&mut h, &a, "long", "1", &w.anchors[0], 30_100);
    assert!(out.contains("HOLDING FEE: you pay 1.00 bp of the match's price a unit a day") && out.contains("counted from the later order's landing"), "{out}");
    assert!(out.contains("a bilateral position with a holding fee is merged by both sides' signatures alone (KpfBiMergeHoldingFee), and netted by KpfBiNetHoldingFee"), "{out}");
    let (short, out) = place(&mut h, &b, "short", "-1", &w.anchors[1], 30_150);
    assert!(out.contains("HOLDING FEE: you are paid 1.00 bp of the match's price a unit a day"), "{out}");
    let (other, _) = place(&mut h, &c, "short", "1", &w.anchors[2], 30_160);
    // One book: any number within 50 bp is placed (no book a market names), and the short that pays crosses the long
    // that pays: the long rests, its 1 bp written.
    let (_, out) = h.build(&c, &["order", "place", "--lib-unchecked", "--direction", "short", "--market", &w.market, "--units", "4", "--price", "10", "--margin", "20", "--anchor", &w.anchors[3], "--registry", &w.registry, "--script", &w.place, "--fee-bps", "2"]);
    assert!(out.contains("your fee number is 2.00 bp a day"), "{out}");
    let out = h.said_at(&c, 30_200, &["order", "match", "--long", &long, "--short", &other, "--price", "10", "--script", &w.fee_match, "--daa", "30200"]);
    assert!(out.contains("THE FEE: the long rests") && out.contains("the long pays 1.00 bp"), "{out}");
    // The match by the twin: the fee counted from the later landing (30,150).
    let (d, out) = h.build_at(&c, 30_200, &["order", "match", "--long", &long, "--short", &short, "--price", "10", "--script", &w.fee_match, "--daa", "30200"]);
    assert!(out.contains("a holding fee of 100000 sompi a unit a day") && out.contains("the long (A) pays the short (B)") && out.contains("counted from DAA 30150"), "{out}");
    let position = h.obj(&d, "bilateral-position", 30_210);
    let BilateralObj::Position(x) = state(&position) else { panic!("a position") };
    assert_eq!(x.fee_of(0).map(|f| (f.fee, f.from)), Some((100_000, 30_150)));
    assert!(x.flagged());
    // `show`: the fee leg, who pays, what is owed to the present.
    let now = (30_150 + 2 * 864_000).to_string();
    let out = h.ok(&["show", "--object", &position, "--daa", &now]);
    assert!(out.contains("a holding fee") && out.contains("100000 sompi a unit a day") && out.contains("A pays B") && out.contains("owed to DAA"), "{out}");
    // `book`: an order of the fee book, said as its taker pays it.
    let book = h.p("book");
    std::fs::create_dir_all(&book).unwrap();
    std::fs::copy(&other, format!("{book}/other.json")).unwrap();
    let out = h.ok(&["book", "--dir", &book, "--market", &w.market, "--form", "bilateral"]);
    assert!(out.contains("you are paid 1.00 bp a day"), "{out}");
    // A withdrawal by B (paid) two days on: its row counts 2,000 ticks of the fee (0.008 KAS on 4 units at 10).
    let t0 = 30_150 + 2 * 864_000 + 50;
    let (d, out) = h.build_at(&b, t0 as u64, &["position", "withdraw", "--position", &position, "--side", "b", "--amount", "1", "--t0", &t0.to_string(), "--price", "10", "--force", "--script", &w.state, "--no-wait"]);
    assert!(out.contains("the holding fee to DAA") && out.contains("0.008 KAS") && out.contains("side A pays"), "{out}");
    let statement = h.obj(&d, "bilateral-statement", t0 as u64 + 10);
    // Disputed at its row and answered by the twin: right.
    let (d, _) = h.build_at(&c, t0 as u64 + 20, &["statement", "dispute", "--lib-unchecked", "--registry-unchecked", "--statement", &statement, "--point", "1", "--script", &w.dispute]);
    let pointed = h.obj(&d, "disputed-bilateral-statement", t0 as u64 + 30);
    let (_, out) = h.build_at(&c, t0 as u64 + 40, &["statement", "answer", "--statement", &pointed, "--script", &w.answer_row]);
    assert!(out.contains("answered: the point 1 is RIGHT") && out.contains("KpfBiAnswerRowHoldingFee"), "{out}");
    // Applied: the position goes on, the fee paid, the clock moved by whole ticks.
    let (d, out) = h.build_at(&c, t0 as u64 + 700, &["statement", "apply", "--statement", &statement, "--script", &w.apply]);
    assert!(out.contains("applied as stated"), "{out}");
    let after = h.obj(&d, "bilateral-position", t0 as u64 + 710);
    let BilateralObj::Position(y) = state(&after) else { panic!("a position") };
    assert_eq!(y.fee_of(0).map(|f| f.from), Some(30_150 + 864 * 2_000));
    assert_eq!((y.a_margin, y.b_margin), (x.a_margin - 800_000, x.b_margin + 800_000 - KAS));
    // A merge of a position with a holding fee: by both keys alone, through its twin (one key is refused).
    let err = h.refused(&a, &["position", "merge", "--position", &position, "--with", &after]);
    assert!(err.contains("merged by both keys alone (KpfBiMergeHoldingFee"), "{err}");
}

#[test]
fn a_buy_meets_a_fee_line_only_within_its_fee_bps() {
    let mut h = H::new("buy");
    let w = World::new(&mut h);
    let (b, me) = (h.key("b"), h.key("me"));
    // A resting short of the book +1 bp (the long pays): whoever buys it pays 1 bp a day.
    let (d, _) = h.build(&b, &["order", "place", "--lib-unchecked", "--direction", "short", "--market", &w.market, "--units", "4", "--price", "10", "--margin", "20", "--anchor", &w.anchors[0], "--registry", &w.registry, "--script", &w.place, "--fee-bps", "-1"]);
    let order = h.obj(&d, "bilateral-order", 30_100);
    let book = h.p("book");
    std::fs::create_dir_all(&book).unwrap();
    std::fs::copy(&order, format!("{book}/short.json")).unwrap();
    let buy = |more: &[&str]| -> Vec<String> {
        let mut v: Vec<String> = ["buy", "--lib-unchecked", "--dir", &book, "--market", &w.market, "--units", "4", "--price", "11", "--margin", "20", "--anchor", &w.anchors[1], "--registry", &w.registry, "--scripts", &w.lib, "--daa", "30500"].iter().map(|s| s.to_string()).collect();
        v.extend(more.iter().map(|s| s.to_string()));
        v
    };
    // No --fee-bps: the fee line is passed over, with the flag that takes it.
    let out = h.said_at(&me, 30_400, &strs(&buy(&[])));
    assert!(out.contains("passed over") && out.contains("you pay 1.00 bp a day") && out.contains("--fee-bps 1"), "{out}");
    // --fee-bps 0.5: still passed over. --fee-bps 1: met by a crossing order of that book, and matched by the twin.
    let out = h.said_at(&me, 30_400, &strs(&buy(&["--fee-bps", "0.5"])));
    assert!(out.contains("passed over") && out.contains("is beyond your --fee-bps 0.50 either way"), "{out}");
    let (_, out) = h.build_at(&me, 30_400, &strs(&buy(&["--fee-bps", "1"])));
    assert!(out.contains("bought 4 unit(s) at 10 KAS a unit") && out.contains("a holding fee of"), "{out}");
}

/// What a test stands on: a committee and its market; a library of 113 and four anchors; the copies of the scripts.
struct World {
    market: String,
    lib: String,
    registry: String,
    anchors: Vec<String>,
    place: String,
    fee_match: String,
    state: String,
    dispute: String,
    answer_row: String,
    apply: String,
}

impl World {
    fn new(h: &mut H) -> World {
        let funder = h.key("funder");
        let genesis = h.p("committee.json");
        h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &genesis]);
        let feed = h.p("feed.txt");
        std::fs::write(&feed, FEED).unwrap();
        let market = h.p("market.json");
        h.ok(&["market", "create", "--committee", &genesis, "--feed", &feed, "--out", &market]);
        let (lib, out) = h.build(&funder, &["library", "create", "--form", "bilateral", "--anchors", "4"]);
        assert!(out.contains("132 scripts"), "{out}");
        let txs: Vec<String> = out.lines().filter_map(|l| l.strip_prefix("written: ")).filter(|f| f.ends_with("-tx.json")).map(String::from).collect();
        let registry = txs[1].clone();
        let anchors = h.objs(&lib, "bilateral-anchor", 30_050);
        let s = |h: &H, n: &str| h.obj(&lib, &format!("script-{n}"), 30_050);
        World { place: s(h, "KpfOrderPlace"), fee_match: s(h, "KpfOrderMatch"), state: s(h, "KpfBiState"), dispute: s(h, "KpfStmtDisputePoint"), answer_row: s(h, "KpfBiAnswerRowHoldingFee"), apply: s(h, "KpfStmtApply"), market, lib, registry, anchors }
    }
}

fn strs(v: &[String]) -> Vec<&str> {
    v.iter().map(|s| s.as_str()).collect()
}
fn state(f: &str) -> BilateralObj {
    let v: Value = serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap();
    BilateralObj::decode(&from_hex(v["bilateral"].as_str().unwrap()).unwrap()).unwrap()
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
impl H {
    fn new(tag: &str) -> H {
        let dir = std::env::temp_dir().join(format!("kpf-fee-cli-{tag}-{}", std::process::id()));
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
        if !std::path::Path::new(&path).exists() {
            self.ok(&["key", "create", "--out", &path]);
        }
        path
    }
    fn funding_at(&mut self, daa: u64) -> String {
        self.n += 1;
        let txid = format!("{:064x}", 0x5f_0000u64 + self.n as u64);
        let path = self.p(&format!("funding-{}.json", self.n));
        std::fs::write(&path, serde_json::to_string(&json!([{ "txid": txid, "index": 0, "amount": 100_000u64 * KAS as u64, "daa": daa }])).unwrap()).unwrap();
        path
    }
    fn build_at(&mut self, funder: &str, daa: u64, args: &[&str]) -> (String, String) {
        let fund = self.funding_at(daa);
        self.n += 1;
        let out = self.p(&format!("out{}", self.n));
        let mut a: Vec<&str> = args.to_vec();
        a.extend(["--funder", funder, "--funding", &fund, "--out-dir", &out]);
        let stdout = self.ok(&a);
        assert!(stdout.contains("not submitted"), "{stdout}");
        (format!("{out}/dry-run"), stdout)
    }
    fn said_at(&mut self, funder: &str, daa: u64, args: &[&str]) -> String {
        let fund = self.funding_at(daa);
        self.n += 1;
        let out = self.p(&format!("out{}", self.n));
        let mut a: Vec<&str> = args.to_vec();
        a.extend(["--funder", funder, "--funding", &fund, "--out-dir", &out]);
        self.ok(&a)
    }
    fn build(&mut self, funder: &str, args: &[&str]) -> (String, String) {
        self.build_at(funder, 0, args)
    }
    fn refused(&mut self, funder: &str, args: &[&str]) -> String {
        let fund = self.funding_at(60_000);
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
