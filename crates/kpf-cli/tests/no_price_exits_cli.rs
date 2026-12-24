//! The loop's leftovers of the committee's silence (docs/DESIGN-SILENCE.md, "As built, the leftovers", decisions 181 to
//! 184), offline, on a position of both margins of one futures leg (A long 10 units at 10 KAS against B, 20 KAS each):
//!
//! - decision 181: B's statement of no price at 33,500, which no note of the folder answers, said with why no note is
//!   written; once the members (three, of 30, 22 and 15 KAS, rolled into the epoch [33,000, 36,000)) have signed the
//!   price of 33,700, the loop writes the committee's price note from them (any time from t0: a later one is taken),
//!   to be cited once in a block; then it says the citation waits for a node.
//! - decisions 183 and 184: A's close at 31,000, its price disputed by B (point 2): the loop keeps the exit as waiting;
//!   the point lapsed and the position again, it says when it states; at that time it states nothing while A stands
//!   below its line at its feed, nor while the loop rests on the market, nor where a price of the market of a time from
//!   the close's on is seen; else it states A's statement of no price, naming the leg, and the wait ends.

use std::path::PathBuf;
use std::process::Command;

use kpf_protocol::bilateral::BilateralObj;
use kpf_protocol::error::{from_hex, to_hex};
use serde_json::{json, Value};

const KAS: u64 = 100_000_000;

struct W {
    h: H,
    funder: String,
    a: String,
    b: String,
    members: Vec<String>,
    market: String,
    epoch: String,
    lib: Lib,
    pos: String,
}

impl W {
    fn s(&self, name: &str) -> String {
        self.h.obj(&self.lib.dir, &format!("script-{name}"), 30_050)
    }
}

/// The committee of three members, its epoch table of [33,000, 36,000), a market of it, a library of the live forms and
/// the position from A's and B's orders.
fn world(tag: &str) -> W {
    let mut h = H::new(tag);
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let members: Vec<String> = (0..3).map(|i| h.key(&format!("member{i}"))).collect();
    let committee_file = h.p("committee.json");
    let (d, _) = h.build(&funder, &["committee", "create", "--daa", "30000", "--out", &committee_file]);
    let mut committee = h.obj(&d, "committee", 30_000);
    for (i, kas) in [(0usize, "30"), (1, "22"), (2, "15")] {
        let (d, _) = h.build(&funder, &["member", "join", "--committee", &committee, "--genesis", &committee_file, "--member", &i.to_string(), "--amount", kas, "--owner", &members[i]]);
        committee = h.obj(&d, "committee", 30_100 + i as u64);
    }
    let (d, _) = h.build(&funder, &["committee", "roll", "--committee", &committee, "--daa", "33000"]);
    let epoch = h.obj(&d, "epoch table", 33_000);
    let feed = h.p("feed.txt");
    std::fs::write(&feed, FEED).unwrap();
    let market = h.p("market.json");
    h.ok(&["market", "create", "--committee", &committee_file, "--feed", &feed, "--out", &market]);
    let lib = h.lib(&funder, 4);
    let mut place = h.obj(&lib.dir, "script-KpfOrderPlace", 30_050);
    let mut orders = vec![];
    for (i, (who, way)) in [(&a, "long"), (&b, "short")].into_iter().enumerate() {
        let (d, out) = h.build(who, &["order", "place", "--lib-unchecked", "--direction", way, "--market", &market, "--units", "10", "--price", "10", "--margin", "20", "--anchor", &lib.anchors[i], "--registry", &lib.registry, "--script", &place]);
        if i == 0 {
            // (Decision 185: an order offline reads no chain, and says so.)
            assert!(out.contains("has not yet answered one on chain as far as this tool reads (it read no chain here"), "{out}");
        }
        orders.push(h.obj(&d, "bilateral-order", 30_100 + 100 * i as u64));
        place = h.obj(&d, "script-KpfOrderPlace", 30_100 + 100 * i as u64);
    }
    let m = h.obj(&lib.dir, "script-KpfOrderMatch", 30_050);
    let (d, _) = h.build(&funder, &["order", "match", "--long", &orders[0], "--short", &orders[1], "--script", &m, "--daa", "30500"]);
    let pos = h.obj(&d, "bilateral-position", 30_600);
    W { h, funder, a, b, members, market, epoch, lib, pos }
}

/// The position's leg's market and committee, in hex.
fn leg_of(pos: &str) -> (String, String) {
    let BilateralObj::Position(x) = BilateralObj::decode(&from_hex(read(pos)["bilateral"].as_str().unwrap()).unwrap()).unwrap() else { panic!("a position") };
    (to_hex(&x.legs[0].market), to_hex(&x.legs[0].committee))
}

fn folder(h: &H, name: &str, files: &[&str]) -> String {
    let d = h.p(name);
    std::fs::create_dir_all(&d).unwrap();
    for f in files {
        std::fs::copy(f, format!("{d}/{}", std::path::Path::new(f).file_name().unwrap().to_string_lossy())).unwrap();
    }
    d
}

#[test]
fn the_loop_writes_the_note_that_answers_a_statement_of_no_price() {
    let mut w = world("note");
    let (funder, b, pos, state_s) = (w.funder.clone(), w.b.clone(), w.pos.clone(), w.s("KpfBiStateNoPrice"));
    let (d, said) = w.h.build(&funder, &["position", "no-price", "--position", &pos, "--side", "b", "--t0", "33500", "--force", "--key", &b, "--script", &state_s]);
    assert!(said.contains("side B's statement of no price at t0 33500"), "{said}");
    let np = w.h.obj(&d, "statement-of-no-price", 33_510);
    let dir = folder(&w.h, "a-loop", &[&np]);
    let sp = w.h.p("signed prices");
    std::fs::create_dir_all(&sp).unwrap();
    let coins = w.h.funding_at(1_000, 30_000);
    let round = |w: &W, daa: &str| w.h.ok(&["executor", "run", "--dir", &dir, "--keys", &w.a, "--jobs", "keep", "--scripts", &w.lib.dir, "--daa", daa, "--rounds", "1", "--funder", &w.funder, "--funding", &coins, "--out-dir", &dir, "--signed-prices", &sp, "--epoch-table", &w.epoch]);
    // No member has signed a price from t0 on: said, the note not written.
    let out = round(&w, "33600");
    assert!(out.contains("decision 181; not this round: no member's signed price of the market") && out.contains("from DAA 33500 is in --signed-prices"), "{out}");
    assert!(notes(&dir).is_empty(), "{out}");
    // The members sign the price of 33,700, a later time than t0: the note written from them.
    for (i, k) in w.members.iter().enumerate() {
        w.h.ok(&["price", "sign", "--market", &w.market, "--t0", "33700", "--price", "10", "--key", k, "--out", &format!("{sp}/price-33700-{i}.json")]);
    }
    let out = round(&w, "33800");
    assert!(out.contains("price write: the committee's price of the market") && out.contains("at DAA 33700 is 10 KAS") && out.contains("from 3 member(s)' signed prices"), "{out}");
    assert!(out.contains("answers the statement of no price") && out.contains("by a price of DAA 33700, of its time: the statement false"), "{out}");
    let n = notes(&dir);
    assert_eq!(n.len(), 1, "the note's file in the loop's folder: {out}");
    assert_eq!((read(&n[0])["t0"].clone(), read(&n[0])["price"].clone()), (json!(33_700), json!(KAS * 10)));
    // The note in the folder: its citation waits for a node; no second note is written.
    let out = round(&w, "33900");
    assert!(out.contains("the committee's price note") && out.contains("of DAA 33700 answers it; its citation reads the chain block that accepted it (give --node)"), "{out}");
    assert_eq!(notes(&dir).len(), 1, "{out}");
}

#[test]
fn the_loop_states_for_an_exit_that_waits() {
    let mut w = world("exit");
    let (market_hex, committee_hex) = leg_of(&w.pos);
    // A closes at 11 at 31,000; B disputes its price.
    let t11 = w.h.tick(31_000, "11");
    let (funder, a, b, pos, state_s, point) = (w.funder.clone(), w.a.clone(), w.b.clone(), w.pos.clone(), w.s("KpfBiState"), w.s("KpfStmtDisputePoint"));
    let (d, _) = w.h.build(&a, &["position", "close", "--position", &pos, "--side", "a", "--t0", "31000", "--price", "11", "--feed-log", &t11, "--script", &state_s]);
    let stmt = w.h.obj(&d, "bilateral-statement", 31_010);
    let (d, out) = w.h.build(&b, &["statement", "dispute", "--lib-unchecked", "--registry-unchecked", "--statement", &stmt, "--price", "13", "--script", &point, "--force"]);
    assert!(out.contains("the point 2 is disputed"), "{out}");
    let pointed = w.h.obj(&d, "disputed-bilateral-statement", 31_020);
    let dir = folder(&w.h, "a-loop", &[&pointed]);
    let coins = w.h.funding_at(1_000, 30_000);
    let feed = |w: &mut W, price: &str| format!("{}={}", w.market, w.h.tick(67_000, price));
    let round = |w: &W, dir: &str, daa: &str, feed: &str| w.h.ok(&["executor", "run", "--dir", dir, "--keys", &w.a, "--key", &w.a, "--jobs", "keep,no-price", "--scripts", &w.lib.dir, "--daa", daa, "--rounds", "1", "--funder", &w.funder, "--funding", &coins, "--out-dir", dir, "--feed-log", feed]);
    // The exit kept as waiting while its price is disputed.
    let f10 = feed(&mut w, "10");
    let out = round(&w, &dir, "31100", &f10);
    assert!(out.contains("an exit waits on the committee: the close of") && out.contains("stated at DAA 31000 is disputed at its price (point 2)"), "{out}");
    // Nobody answers it: lapsed, the position again in the folder.
    let (d, _) = w.h.build(&funder, &["statement", "lapse", "--statement", &pointed, "--script", &point, "--daa", "33000"]);
    let again = w.h.obj(&d, "bilateral-position", 33_010);
    std::fs::rename(format!("{dir}/{}", std::path::Path::new(&pointed).file_name().unwrap().to_string_lossy()), format!("{dir}/spent-pointed.txt")).unwrap();
    std::fs::copy(&again, format!("{dir}/again-bilateral-position.json")).unwrap();
    let out = round(&w, &dir, "50000", &f10);
    assert!(out.contains("an exit waits on the committee since DAA 31000: with no price of its market seen, the loop states that no price came since a time from DAA 67000"), "{out}");
    assert!(!out.contains("statement of no price sent"), "{out}");
    // A price of the market seen from 31,000 on (a note of 32,000 in a copy of the folder): the wait ends, nothing stated.
    let seen = w.h.p("seen-loop");
    std::fs::create_dir_all(&seen).unwrap();
    for f in std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()).filter(|p| p.is_file()) {
        std::fs::copy(&f, format!("{seen}/{}", f.file_name().unwrap().to_string_lossy())).unwrap();
    }
    std::fs::write(format!("{seen}/x-note.json"), json!({ "kind": "price note", "market": market_hex, "committee": committee_hex, "t0": 32_000, "price": 10 * KAS, "least": 10 * KAS, "most": 10 * KAS }).to_string()).unwrap();
    let out = round(&w, &seen, "67050", &f10);
    assert!(out.contains("a price of its market of DAA 32000 is seen, so the committee speaks") && !out.contains("statement of no price sent"), "{out}");
    // A below its line at its feed's newest reading (8.1): nothing stated, never to hold off its own liquidation.
    let f81 = feed(&mut w, "8.1");
    let out = round(&w, &dir, "67050", &f81);
    assert!(out.contains("and side A stands below its line at its feed's newest reading: no statement of no price, never to hold off a liquidation of its own side"), "{out}");
    // The loop resting on the market (decision 184): nothing stated.
    let state = format!("{dir}/watch-state.json");
    let mut st = read(&state);
    st["noPriceRest"] = json!([{ "market": market_hex, "until": 900_000 }]);
    std::fs::write(&state, st.to_string()).unwrap();
    let out = round(&w, &dir, "67050", &f10);
    assert!(out.contains("the loop rests on its market until DAA 900000 after an aimed silence (decision 184)") && !out.contains("statement of no price sent"), "{out}");
    let mut st = read(&state);
    st["noPriceRest"] = json!([]);
    std::fs::write(&state, st.to_string()).unwrap();
    // Else stated, naming leg 1, at the grid time just passed; the wait ends.
    let out = round(&w, &dir, "67050", &f10);
    assert!(out.contains("side A's statement of no price sent at t0 67000, naming leg 1"), "{out}");
    assert_eq!(read(&state)["noPriceWaits"], json!([]), "the wait ends once stated");
    let made: Vec<String> = std::fs::read_dir(format!("{dir}/dry-run")).unwrap().map(|e| e.unwrap().path().display().to_string()).filter(|p| p.ends_with("-statement-of-no-price.json")).collect();
    assert_eq!(made.len(), 1, "the statement's file (a dry run's): {out}");
}

fn notes(dir: &str) -> Vec<String> {
    std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path().display().to_string()).filter(|p| p.ends_with("-note.json")).collect()
}

fn read(f: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap()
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
/// A library and its registry as `library create --form bilateral` writes them.
struct Lib {
    dir: String,
    registry: String,
    anchors: Vec<String>,
}
impl H {
    fn new(tag: &str) -> H {
        let dir = std::env::temp_dir().join(format!("kpf-no-price-exits-{tag}-{}", std::process::id()));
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
        Lib { dir, registry: txs[1].clone(), anchors: anchors_files }
    }
    /// A feed's log as `tools/feed --tick` writes it: its last tick `tick` at `price` KAS, read now.
    fn tick(&mut self, tick: u64, price: &str) -> String {
        self.n += 1;
        let path = self.p(&format!("ticks-{}.log", self.n));
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).expect("a clock").as_millis();
        std::fs::write(&path, format!("{{\"tick\": {tick}, \"t\": {now}, \"p\": {price}}}\n")).unwrap();
        path
    }
    fn funding_at(&mut self, kas: u64, daa: u64) -> String {
        self.n += 1;
        let txid = format!("{:064x}", 0x7e0_0000u64 + self.n as u64);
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

const FEED: &str = "kpf feed definition v1\nquantity: example underlying\nunit: KAS per whole unit\nsources: median of three named public sources\ntime: the price at the DAA score t0, mapped to the accepting block's timestamp\nsessions: always open\n";
