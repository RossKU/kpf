//! The tool's open items of docs/ECONOMICS-AS-BUILT.md, "After the corrections", D (docs/DESIGN-IR-CORRECTIONS.md, "As
//! built, the tool's open items"), at the command line. The folders are built from files as `either_watch_cli.rs` and
//! `auditIR3_watch_cli.rs` build them (dry runs, `--funding FILE`), and the loop is run a round at a time over a folder
//! (no node). No node is used, and no member runs on a network: the members sign files.
//!
//! - Item 4: the loop of the form of both margins (183 bytes) answers a disputed price with the committee's price note,
//!   as the 249 form's does: it writes the note from the members' signed prices, and says that its citation reads the
//!   chain block that accepted it.
//! - Item 5: a price is judged at the committee's price where the loop holds it, not at its feed with a margin; where
//!   it holds none, a wrong price inside the loop's band is said.
//! - Items 6 and 14, as decision 260 of docs/DESIGN-STAKE-CAP.md replaced them: a point nobody answered is lapsed in
//!   the round it may be.
//! - Item 9: the other side's right statement held off by its own key's dispute is answered RIGHT.
//! - Item 17: the bond rate's break-even, the band, the lapse, the funder and the price line told before an entry is
//!   signed, on both forms, and in the help.

use std::path::PathBuf;
use std::process::Command;

use kpf_protocol::bilateral::BilateralObj;
use serde_json::{json, Value};

const KAS: u64 = 100_000_000;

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
        let dir = std::env::temp_dir().join(format!("kpf-par-tool-{tag}-{}", std::process::id()));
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
    fn lib(&mut self, funder: &str, anchors: usize) -> Lib {
        let n = anchors.to_string();
        let (dir, out) = self.build(funder, &["library", "create", "--form", "bilateral", "--anchors", &n]);
        let txs: Vec<String> = out.lines().filter_map(|l| l.strip_prefix("written: ")).filter(|f| f.ends_with("-tx.json")).map(String::from).collect();
        let anchors_files = self.objs(&dir, "bilateral-anchor", 30_050);
        assert_eq!(anchors_files.len(), anchors);
        Lib { dir, genesis: txs[0].clone(), registry: txs[1].clone(), anchors: anchors_files }
    }
    fn funding_at(&mut self, kas: u64, daa: u64) -> String {
        self.n += 1;
        let txid = format!("{:064x}", 0x9a7_0000u64 + self.n as u64);
        let path = self.p(&format!("funding-{}.json", self.n));
        std::fs::write(&path, serde_json::to_string(&json!([{ "txid": txid, "index": 0, "amount": kas * KAS, "daa": daa }])).unwrap()).unwrap();
        path
    }
    fn build(&mut self, funder: &str, args: &[&str]) -> (String, String) {
        self.build_at(funder, 0, args)
    }
    fn build_at(&mut self, funder: &str, daa: u64, args: &[&str]) -> (String, String) {
        let fund = self.funding_at(100_000, daa);
        self.n += 1;
        let out = self.p(&format!("out{}", self.n));
        let mut a: Vec<&str> = args.to_vec();
        a.extend(["--funder", funder, "--funding", &fund, "--out-dir", &out]);
        let (ok, stdout, stderr) = self.run(&a);
        assert!(ok, "kpf {args:?} failed:\n{stderr}\n{stdout}");
        (format!("{out}/dry-run"), stdout)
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

fn files(dir: &str, end: &str) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir).map(|rd| rd.map(|e| e.unwrap().path().display().to_string()).filter(|p| p.ends_with(end)).collect()).unwrap_or_default();
    v.sort();
    v
}

/// `src` copied into `to` as `name`, its landing set to `daa`.
fn landed_in(src: &str, daa: u64, to: &str, name: &str) -> String {
    let mut v = read(src);
    v["daa"] = json!(daa);
    let p = format!("{to}/{name}");
    std::fs::write(&p, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    p
}

const FEED: &str = "kpf feed definition v1\nquantity: example underlying\nunit: KAS per whole unit\nsources: median of three named public sources\ntime: the price at the DAA score t0, mapped to the accepting block's timestamp\nsessions: always open\n";

// ------------------------------------------------------------------------------- a committee that signs, a market

/// A committee of three members (30, 22 and 15 KAS) rolled into the epoch [33,000, 36,000), its market (a tolerance of
/// 50 basis points, the committee's spread 10), a library with `anchors` anchors, the keys of A, B and the watch's
/// funder C, and the feed reading 10 KAS at the grid time 33,500.
struct Cm {
    h: H,
    funder: String,
    a: String,
    b: String,
    c: String,
    members: Vec<String>,
    epoch_table: String,
    market: String,
    lib: Lib,
    feed_arg: String,
    signed: String,
}

fn cm(tag: &str, anchors: usize) -> Cm {
    let mut h = H::new(tag);
    let (funder, a, b, c) = (h.key("funder"), h.key("a"), h.key("b"), h.key("c"));
    let members: Vec<String> = (0..3).map(|i| h.key(&format!("member{i}"))).collect();
    let committee_file = h.p("committee.json");
    let (d, _) = h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &committee_file]);
    let mut committee = h.obj(&d, "committee", 30_000);
    for (i, kas) in [(0usize, "30"), (1, "22"), (2, "15")] {
        let (d, _) = h.build(&funder, &["member", "join", "--committee", &committee, "--genesis", &committee_file, "--member", &i.to_string(), "--amount", kas, "--owner", &members[i]]);
        committee = h.obj(&d, "committee", 30_100 + i as u64);
    }
    let (d, _) = h.build(&funder, &["committee", "roll", "--committee", &committee, "--daa", "33000"]);
    let epoch_table = h.obj(&d, "epoch table", 33_000);
    let feed_def = h.p("feed.txt");
    std::fs::write(&feed_def, FEED).unwrap();
    let market = h.p("market.json");
    h.ok(&["market", "create", "--committee", &committee_file, "--feed", &feed_def, "--out", &market]);
    let lib = h.lib(&funder, anchors);
    let feed = h.p("feed.log");
    std::fs::write(&feed, format!("{}\n", json!({"tick": 33500, "t": 1_700_000_000_000u64, "p": 10}))).unwrap();
    let feed_arg = format!("{market}={feed}");
    let signed = h.p("signed prices");
    std::fs::create_dir_all(&signed).unwrap();
    Cm { h, funder, a, b, c, members, epoch_table, market, lib, feed_arg, signed }
}

impl Cm {
    /// The members sign the market's price 10 KAS at 33,500 (as `member run` writes it).
    fn sign(&self) {
        for (i, k) in self.members.iter().enumerate() {
            self.h.ok(&["price", "sign", "--market", &self.market, "--t0", "33500", "--price", "10", "--key", k, "--out", &format!("{}/price-33500-{i}.json", self.signed)]);
        }
    }

    fn script(&self, name: &str) -> String {
        self.h.obj(&self.lib.dir, &format!("script-{name}"), 30_050)
    }

    /// A position of 183 bytes of A (long) and B (short), 1 unit at 10 KAS, 40 KAS a side (a statement's bond 8 KAS),
    /// of the anchors `2k` and `2k + 1`, landed at 30,600.
    fn position(&mut self, k: usize) -> String {
        let (place, mat) = (self.script("KpfOrderPlace"), self.script("KpfOrderMatch"));
        let mut orders = vec![];
        for (who, way, i) in [(self.a.clone(), "long", 2 * k), (self.b.clone(), "short", 2 * k + 1)] {
            let (dd, _) = self.h.build(&who, &["order", "place", "--lib-unchecked", "--direction", way, "--market", &self.market, "--units", "1", "--price", "10", "--margin", "40", "--anchor", &self.lib.anchors[i], "--registry", &self.lib.registry, "--script", &place]);
            orders.push(self.h.obj(&dd, "bilateral-order", 30_100 + 10 * i as u64));
        }
        let funder = self.funder.clone();
        let (dd, _) = self.h.build(&funder, &["order", "match", "--long", &orders[0], "--short", &orders[1], "--script", &mat, "--daa", "30500"]);
        self.h.obj(&dd, "bilateral-position", 30_600)
    }

    /// B's close alone of `position` at the grid time 33,500 at `price`, landed at 33,510: the statement's file.
    fn close_by_b(&mut self, position: &str, price: &str) -> String {
        let state = self.script("KpfBiState");
        let b = self.b.clone();
        let (dd, _) = self.h.build_at(&b, 33_500, &["position", "close", "--position", position, "--side", "b", "--t0", "33500", "--price", price, "--force", "--script", &state]);
        self.h.obj(&dd, "bilateral-statement", 33_510)
    }

    /// The dispute of the point `point` of `statement` by `who`, landed at `daa`: its file.
    fn dispute(&mut self, who: &str, statement: &str, point: &str, daa: u64) -> String {
        let copy = self.script("KpfStmtDisputePoint");
        let (dd, _) = self.h.build(who, &["statement", "dispute", "--lib-unchecked", "--registry-unchecked", "--statement", statement, "--point", point, "--script", &copy]);
        self.h.obj(&dd, "disputed-bilateral-statement", daa)
    }

    /// One round of the delegate of `who` over the folder `w` at `daa`, on the funding `coins`, with `more`.
    fn round(&self, w: &str, who: &str, daa: &str, coins: &str, more: &[&str]) -> String {
        let mut v = vec!["executor", "run", "--dir", w, "--watch-for", who, "--bond-max", "100", "--scripts", &self.lib.dir, "--daa", daa, "--rounds", "1", "--funder", &self.c, "--funding", coins, "--out-dir", w, "--feed-log", &self.feed_arg];
        v.extend_from_slice(more);
        self.h.ok(&v)
    }

    fn folder(&self, name: &str) -> String {
        let w = self.h.p(name);
        std::fs::create_dir_all(format!("{w}/spent")).unwrap();
        w
    }
}

// ================================================================================================== the items

/// Item 4: the loop of a position of 183 bytes answers a disputed price with the committee's price note. B closes its
/// position at the market's 10 KAS at 33,500; A disputes its price (point 2). B's delegate, with no member's signed
/// price of 33,500, says so (the point lapses unanswered); once the members have signed, it writes the note
/// (`KpfPriceWrite`) into its folder from their signed prices, to be cited once in a block; with the note in its folder
/// and no node, it says the citation reads the chain block that accepted it. Before, this loop only alarmed and left
/// `statement answer --price-note` to a human.
#[test]
fn item4_the_183_loop_writes_and_cites_the_committees_price_note() {
    let mut k = cm("item4", 2);
    let pos = k.position(0);
    let stmt = k.close_by_b(&pos, "10");
    let a = k.a.clone();
    let pointed = k.dispute(&a, &stmt, "2", 33_520);
    let w = k.folder("b-loop");
    std::fs::copy(&pointed, format!("{w}/pointed.json")).unwrap();
    let coins = k.h.funding_at(1_000, 30_000);
    let more = ["--signed-prices", &k.signed, "--epoch-table", &k.epoch_table];
    let out = k.round(&w, &k.b, "33530", &coins, &more);
    assert!(out.contains("is disputed and not answered: no member's signed price of the market") && out.contains("at DAA 33500"), "no signature, said: {out}");
    k.sign();
    let out = k.round(&w, &k.b, "33530", &coins, &more);
    assert!(out.contains("price write: the committee's price of the market") && out.contains("at DAA 33500 is 10 KAS") && out.contains("from 3 member(s)' signed prices"), "{out}");
    let notes = files(&w, "-note.json");
    assert_eq!(notes.len(), 1, "the note's file in the loop's folder: {out}");
    assert_eq!((read(&notes[0])["t0"].clone(), read(&notes[0])["price"].clone(), read(&notes[0])["spreadBps"].clone()), (json!(33_500), json!(1_000_000_000u64), json!(10)));
    let out = k.round(&w, &k.b, "33530", &coins, &more);
    assert!(out.contains("its citation reads the chain block that accepted it (give --node)"), "{out}");
}

/// Item 5 (and item 4's WRONG answer): a price is judged at the committee's price where the loop holds it. B (short)
/// closes two positions in its own favour, at 9.98 KAS (20 basis points below the committee's 10) and at 9.989 (11
/// below); the committee's spread is 10, so a citation answers both WRONG. A's delegate:
/// (1) with no committee's price and no epoch table, judges at its feed (10 KAS): it disputes in B's favour only beyond
///     28 basis points (12 and its margin of 16), so neither is disputed; the one beyond 12 is said, as in its band;
/// (2) with the committee's epoch table (its spread 10) and still no price, both are said;
/// (3) with the members' signed prices, judges both at the committee's 10 KAS and spread 10, and disputes both;
/// (4) its dispute in its folder, writes the committee's price note to answer it WRONG.
#[test]
fn item5_a_price_is_judged_at_the_committees_price_and_the_band_is_said() {
    let mut k = cm("item5", 4);
    let (p1, p2) = (k.position(0), k.position(1));
    let s1 = k.close_by_b(&p1, "9.98");
    let s2 = k.close_by_b(&p2, "9.989");
    let w = k.folder("a-loop");
    std::fs::copy(&s1, format!("{w}/close1.json")).unwrap();
    std::fs::copy(&s2, format!("{w}/close2.json")).unwrap();
    let coins = k.h.funding_at(1_000, 30_000);
    let out = k.round(&w, &k.a, "33520", &coins, &[]);
    assert!(!out.contains("WRONG: ") && !out.contains("dispute: the point"), "neither is disputed at the feed: {out}");
    assert!(out.contains("its price 9.98 KAS (point 2) is 20.00 basis points in its stater's favour from the feed's 10 KAS: beyond 12 (the most spread a citation carries), so a citation would answer it WRONG") && out.contains("disputes it only beyond 28 basis points"), "the band said: {out}");
    assert!(!out.contains("its price 9.989 KAS (point 2)"), "11 basis points: within the most spread a citation carries: {out}");
    let out = k.round(&w, &k.a, "33520", &coins, &["--epoch-table", &k.epoch_table]);
    assert!(out.contains("its price 9.989 KAS (point 2) is 11.00 basis points in its stater's favour") && out.contains("beyond 10 (the committee's spread)"), "the committee's spread known: {out}");
    k.sign();
    let more = ["--signed-prices", &k.signed, "--epoch-table", &k.epoch_table];
    let out = k.round(&w, &k.a, "33520", &coins, &more);
    assert_eq!(out.matches("is not the rule's at the committee's band 10 to 10 KAS of DAA 33500 (spread 10 basis points; 3 member(s)' signed prices").count(), 2, "both judged at the committee's price, the band of its members' one price (review IR13-11): {out}");
    assert_eq!(out.matches("dispute: the point 2").count(), 2, "both disputed: {out}");
    assert!(!out.contains("its band"), "nothing in the band once the committee's price is held: {out}");
    // (4) The dispute of the first landed; the loop answers it WRONG with the note it writes.
    let disputes = files(&format!("{w}/dry-run"), "-disputed-bilateral-statement.json");
    assert_eq!(disputes.len(), 2, "{out}");
    let w2 = k.folder("a-loop2");
    landed_in(&disputes[0], 33_530, &w2, "pointed.json");
    let out = k.round(&w2, &k.a, "33540", &coins, &more);
    assert!(out.contains("price write: the committee's price of the market") && out.contains("at DAA 33500 is 10 KAS") && out.contains("the disputed price of") && out.contains("answered WRONG by it"), "the loop's own dispute answered by the note it writes: {out}");
}

/// Decision 260 of docs/DESIGN-STAKE-CAP.md (live run 59, finding 7), replacing items 6 and 14's drawn time: B's lie (a
/// close at 20 KAS while the market is at 10) is disputed by A's delegate; nobody answers its price, which lapses. A
/// DAA before it may (35,329: a price point waits P_PRICE, 1,800 DAA, after its dispute) nothing is sent; at 35,330 the
/// lapse is sent (both bonds back, the position again), whatever the loop's own number. Before, at 35,330 nothing was
/// sent, the lapse waiting a time of the loop's drawing within the next period.
#[test]
fn decision_260_the_lapse_is_sent_in_the_round_it_may_be() {
    let mut k = cm("lapse", 2);
    let pos = k.position(0);
    let lie = k.close_by_b(&pos, "20");
    let c = k.c.clone();
    let pointed = k.dispute(&c, &lie, "2", 33_530);
    let q = match BilateralObj::decode(&kpf_protocol::error::from_hex(read(&pointed)["bilateral"].as_str().unwrap()).unwrap()).unwrap() {
        BilateralObj::Pointed { q, .. } => q,
        o => panic!("a dispute, not {}", o.kind()),
    };
    // (A price point may lapse P_PRICE after its dispute, where that is longer than the period: `Pointed::lapse_age`.)
    assert_eq!(q.lapse_age(), 1_800);
    let end = 33_530 + q.lapse_age();
    assert_eq!(end, 35_330);
    let coins = k.h.funding_at(1_000, 30_000);
    for s in [1u8, 0x7f] {
        let w = k.folder(&format!("a-loop-{s}"));
        landed_in(&pointed, 33_530, &w, "pointed.json");
        std::fs::write(format!("{w}/watch-state.json"), json!({"format": "kpf-watch/1", "salt": kpf_protocol::error::to_hex(&[s; 32])}).to_string()).unwrap();
        let out = k.round(&w, &k.a, &(end - 1).to_string(), &coins, &[]);
        assert!(!out.contains("lapse: nobody answered") && !out.contains("== statement lapse"), "a DAA before it may: {out}");
        let out = k.round(&w, &k.a, &end.to_string(), &coins, &[]);
        assert!(out.contains("lapse: nobody answered the point 2 within the period: the position again, both bonds back") && out.contains("== statement lapse"), "THE CORRECTION: in the round it may be: {out}");
    }
}

/// Item 9 on the form of both margins: a side holds off its own liquidation by disputing its own close. B closes at the
/// market's 10 KAS (right) and disputes its own end (point 0) with its own key; on another position, its own price
/// (point 2). Before, a loop answered RIGHT only its own statement disputed by another, and nobody answered these: they
/// lapsed, and B could do it again. A's delegate answers the end RIGHT (a quarter of B's dispute bond to its funder):
/// the statement stands again, to be applied; and, holding the members' signed prices, writes the committee's price note
/// to answer the price RIGHT.
#[test]
fn item9_the_other_sides_own_dispute_of_its_right_close_is_answered_right() {
    let mut k = cm("item9", 4);
    let (p1, p2) = (k.position(0), k.position(1));
    let s1 = k.close_by_b(&p1, "10");
    let s2 = k.close_by_b(&p2, "10");
    let b = k.b.clone();
    let d1 = k.dispute(&b, &s1, "0", 33_520);
    let d2 = k.dispute(&b, &s2, "2", 33_520);
    let w = k.folder("a-loop");
    std::fs::copy(&d1, format!("{w}/held-end.json")).unwrap();
    let coins = k.h.funding_at(1_000, 30_000);
    let out = k.round(&w, &k.a, "34720", &coins, &[]);
    assert!(out.contains("a right end of the other side's is disputed by its own key, which holds the position off") && out.contains("answer: the point 0 is RIGHT: the statement stands again"), "{out}");
    let again = files(&format!("{w}/dry-run"), "-bilateral-statement.json");
    assert_eq!(again.iter().filter(|f| !f.contains("-disputed-")).count(), 1, "the statement stands again: {out}");
    let w2 = k.folder("a-loop2");
    std::fs::copy(&d2, format!("{w2}/held-price.json")).unwrap();
    k.sign();
    let out = k.round(&w2, &k.a, "33530", &coins, &["--signed-prices", &k.signed, "--epoch-table", &k.epoch_table]);
    assert!(out.contains("the other side's own key disputes its price of") && out.contains("holds the position off (item 9)"), "{out}");
    assert!(out.contains("price write: the committee's price of the market") && out.contains("at DAA 33500 is 10 KAS"), "the note written to answer it RIGHT: {out}");
    // B's own loop does not answer its own key's dispute.
    let w3 = k.folder("b-loop");
    std::fs::copy(&d1, format!("{w3}/held-end.json")).unwrap();
    let out = k.round(&w3, &k.b, "34720", &coins, &[]);
    assert!(!out.contains("answer: the point 0"), "its own key's dispute is not its loop's to answer: {out}");
}

/// Item 9 on the 249 form: A behind its reserve, B in the position. B closes at the market's 10 KAS and disputes its own
/// end with its own key. A's delegate answers it RIGHT.
#[test]
fn item9_on_the_249_form() {
    let mut k = cm("item9-249", 4);
    let s = |k: &Cm, name: &str| k.script(name);
    let (a, b, funder) = (k.a.clone(), k.b.clone(), k.funder.clone());
    let (d, _) = k.h.build(&a, &["reserve", "open", "--form", "bilateral", "--market", &k.market, "--held", "300", "--lib", &k.lib.genesis, "--anchor", &k.lib.anchors[0], "--registry", &k.lib.registry, "--script", &s(&k, "KpfResOpenBilateral")]);
    let ra = k.h.obj(&d, "either-reserve", 30_100);
    let (d, out) = k.h.build(&a, &["order", "place", "--lib-unchecked", "--reserve", &ra, "--direction", "long", "--market", &k.market, "--units", "10", "--price", "10", "--anchor", &k.lib.anchors[1], "--registry", &k.lib.registry, "--script", &s(&k, "KpfOrderPlace")]);
    // (Item 17: told before the entry of this form is signed, once each, beside the limits.)
    assert!(out.contains("the bond rate is 1000 basis points") && out.contains("0.833 at this rate") && out.contains("the funder holds all their bonds at once") && out.contains("lapses it in the round it may lapse"), "{out}");
    assert_eq!(out.matches("prices are checked only where the committee signs").count(), 1, "the price line once: {out}");
    let long = k.h.obj(&d, "either-order", 30_200);
    let (d, _) = k.h.build(&b, &["order", "place", "--takes-behind", "--margin", "20", "--direction", "short", "--market", &k.market, "--units", "10", "--price", "10", "--anchor", &k.lib.anchors[2], "--registry", &k.lib.registry, "--lib", &k.lib.genesis, "--script", &s(&k, "KpfOrderPlace")]);
    let short = k.h.obj(&d, "either-order", 30_200);
    let takes = k.h.objs(&k.lib.dir, "script-KpfResTakeLeg", 30_050);
    let (d, _) = k.h.build(&funder, &["order", "match", "--long", &long, "--short", &short, "--reserve", &ra, "--take", &takes[0], "--script", &s(&k, "KpfOrderMatchBehind")]);
    let pos = k.h.obj(&d, "either-position", 30_300);
    let (d, _) = k.h.build(&b, &["position", "close", "--position", &pos, "--side", "b", "--price", "10", "--t0", "33500", "--script", &s(&k, "KpfBiStateBehind")]);
    let stmt = k.h.obj(&d, "either-statement", 33_510);
    let (d, _) = k.h.build(&b, &["statement", "dispute", "--lib-unchecked", "--registry-unchecked", "--statement", &stmt, "--point", "0", "--script", &s(&k, "KpfStmtDisputePoint")]);
    let pointed = k.h.obj(&d, "either-pointed", 33_520);
    let w = k.folder("a-loop");
    std::fs::copy(&pointed, format!("{w}/held-end.json")).unwrap();
    let coins = k.h.funding_at(1_000, 30_000);
    let out = k.round(&w, &k.a, "34720", &coins, &[]);
    assert!(out.contains("a right end of the other side's is disputed by its own key, which holds the position off") && out.contains("the end of a statement on a position with a side behind is RIGHT: the statement stands again"), "{out}");
    assert_eq!(files(&format!("{w}/dry-run"), "-either-statement.json").len(), 1, "the statement stands again: {out}");
}

/// Item 17 and the economics' "Not told" list: the bond rate's break-even, the band, the lapse, the funder a watch needs
/// and the price line are told before an entry of the form of both margins is signed (`order place`, at the default
/// rate and at 100 basis points), and both forms' help holds them.
#[test]
fn item17_the_limits_are_told_before_signing_and_in_the_help() {
    let mut k = cm("item17", 2);
    let place = k.script("KpfOrderPlace");
    let a = k.a.clone();
    let (_, out) = k.h.build(&a, &["order", "place", "--lib-unchecked", "--direction", "long", "--market", &k.market, "--units", "1", "--price", "10", "--margin", "40", "--anchor", &k.lib.anchors[0], "--registry", &k.lib.registry, "--script", &place]);
    for said in ["prices are checked only where the committee signs", "the other side may state again 2601 DAA after its time", "the bond rate is 1000 basis points", "1/(1 + 2r) of the time: 0.833 at this rate", "disputes a price in the stater's favour only beyond 28 basis points", "against the stater only beyond 66", "lapses it in the round it may lapse (1800 DAA after its dispute: P_PRICE, or the period, 600 DAA, where that is longer)", "An answer RIGHT may land no sooner than 1200 DAA after the dispute", "the funder holds all their bonds at once"] {
        assert!(out.contains(said), "`{said}` told before signing: {out}");
    }
    let (_, out) = k.h.build(&a, &["order", "place", "--lib-unchecked", "--direction", "long", "--market", &k.market, "--units", "1", "--price", "10", "--margin", "40", "--bond-bps", "100", "--anchor", &k.lib.anchors[1], "--registry", &k.lib.registry, "--script", &place]);
    assert!(out.contains("the bond rate is 100 basis points") && out.contains("0.980 at this rate"), "{out}");
    let help = k.h.ok(&["help"]);
    assert!(help.matches("1/(1 + 2r)").count() >= 2 && help.contains("LIMITS, told before every entry of this form is signed") && help.contains("WATCH (docs/DESIGN-IR-CORRECTIONS.md"), "both forms' help: {help}");
    assert!(help.contains("lapsed in the round it may be") && help.contains("answered on both forms with the committee's price note"), "the loop's help: {help}");
}

/// Review A24A-1 on the form of both margins (decision 357 of docs/DESIGN-STAKE-CAP.md): B closes at 20 where the market
/// is at 10 and disputes its own row, then its own end, each right at its own price. A's loop writes the committee's note
/// that proves the price WRONG, to answer it within B's own dispute, and answers neither point RIGHT.
#[test]
fn a_shield_on_the_form_of_both_margins_has_its_wrong_price_noted() {
    let mut k = cm("shield183", 2);
    let pos = k.position(0);
    let lie = k.close_by_b(&pos, "20");
    k.sign();
    let b = k.b.clone();
    let coins = k.h.funding_at(1_000, 30_000);
    for point in ["1", "0"] {
        let q = k.dispute(&b, &lie, point, 33_520);
        let w = k.folder(&format!("shield{point}"));
        std::fs::copy(&q, format!("{w}/shield.json")).unwrap();
        let out = k.round(&w, &k.a, "33530", &coins, &["--signed-prices", &k.signed, "--epoch-table", &k.epoch_table]);
        assert!(out.contains(&format!("a SHIELD: the point {point} of a wrong statement is disputed (by its own stater)")) && out.contains("price write: the committee's price of the market") && out.contains("answered WRONG by it"), "{out}");
        assert!(!out.contains("== statement answer") && !out.contains("RIGHT: the statement stands again"), "{out}");
    }
}

/// P_PRICE at the command line (docs/RESEARCH-COMMITTEE-ONCHAIN.md 10.8, the tool's part): `statement lapse` of a price
/// point is refused before `max(period, P_PRICE)` after its dispute landed and built from it; a row point waits the same.
#[test]
fn p_price_the_lapse_of_every_point_waits() {
    let mut k = cm("pprice", 2);
    let pos = k.position(0);
    let lie = k.close_by_b(&pos, "20");
    let c = k.c.clone();
    let copy = k.script("KpfStmtDisputePoint");
    let price = k.dispute(&c, &lie, "2", 33_530);
    let fund = k.h.funding_at(1_000, 30_000);
    let lapse = |k: &Cm, f: &str, daa: &str| k.h.run(&["statement", "lapse", "--statement", f, "--script", &copy, "--daa", daa, "--funder", &k.c, "--funding", &fund, "--out-dir", &k.h.p("lapses")]);
    let (ok, out, err) = lapse(&k, &price, "34130");
    assert!(!ok && err.contains("REFUSED: the point 2 may lapse from DAA 35330 (1800 DAA after its dispute landed: P_PRICE, whatever the point"), "at the period, refused: {err}\n{out}");
    let (ok, out, err) = lapse(&k, &price, "35329");
    assert!(!ok && err.contains("may lapse from DAA 35330"), "a DAA before, refused: {err}\n{out}");
    let (ok, out, err) = lapse(&k, &price, "35330");
    assert!(ok && out.contains("lapsed: nobody answered"), "at P_PRICE, built: {err}\n{out}");
    let row = k.dispute(&c, &lie, "1", 33_530);
    let (ok, out, err) = lapse(&k, &row, "35329");
    assert!(!ok && err.contains("may lapse from DAA 35330"), "a row point waits the same (decision 353): {err}\n{out}");
    let (ok, out, err) = lapse(&k, &row, "35330");
    assert!(ok && out.contains("lapsed: nobody answered"), "a row point at P_PRICE: {err}\n{out}");
}

/// The founder's bound on the epoch (docs/RESEARCH-COMMITTEE-ONCHAIN.md 10.5): `committee create` refuses an epoch below
/// 2,500 DAA; a command that makes a pair's terms warns where `maxDelay + P + max(P, P_PRICE)` passes the committee's
/// epoch (an order of a dispute period of 1,200 on a committee of 3,000: 3,100), and not at the tool's terms (2,500).
#[test]
fn the_epoch_bound_refused_at_creation_and_warned_at_the_terms() {
    let mut k = cm("epochbound", 2);
    let fund = k.h.funding_at(1_000, 30_000);
    let small = k.h.p("small-committee.json");
    let (ok, _, err) = k.h.run(&["committee", "create", "--daa", "30000", "--epoch-daa", "2400", "--out", &small, "--funder", &k.funder, "--funding", &fund, "--out-dir", &k.h.p("small")]);
    assert!(!ok && err.contains("REFUSED: an epoch of 2400 DAA is below 2500 DAA"), "{err}");
    let funder = k.funder.clone();
    let (_, out) = k.h.build(&funder, &["committee", "create", "--daa", "30000", "--epoch-daa", "2500", "--out", &small]);
    assert!(out.contains("committee id"), "2,500 is taken: {out}");
    let place = k.script("KpfOrderPlace");
    let (a, market, anchor, registry) = (k.a.clone(), k.market.clone(), k.lib.anchors[0].clone(), k.lib.registry.clone());
    let order = |k: &mut Cm, period: &str| -> String {
        let (_, out) = k.h.build(&a, &["order", "place", "--lib-unchecked", "--direction", "long", "--market", &market, "--units", "1", "--price", "10", "--margin", "40", "--anchor", &anchor, "--registry", &registry, "--script", &place, "--dispute-period", period]);
        out
    };
    let out = order(&mut k, "1200");
    assert!(out.contains("WARNING: a time's last answer under these terms comes 3100 DAA after it") && out.contains("beyond the committee's epoch of 3000 DAA"), "{out}");
    let out = order(&mut k, "600");
    assert!(!out.contains("a time's last answer under these terms"), "the tool's terms: 2,500 within 3,000: {out}");
}
