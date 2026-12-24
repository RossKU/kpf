//! The loop's duties of the committee's silence (docs/DESIGN-SILENCE.md 5.1 and "As built"), offline: a statement of no
//! price of the folder answered by D's day note the folder holds (the stater's own loop too, review S7); applied from Q
//! where nothing answers it; and the holder's own statement of "no day note of D" sent an hour after D with no day note
//! in the folder (job no-price), not before, and not with --jobs that leave it out.

use std::path::PathBuf;
use std::process::Command;

use kaspa_consensus_core::tx::TransactionOutpoint;
use kaspa_consensus_core::Hash;
use kpf_cli::files::ObjFile;
use kpf_protocol::committee::DayNote;
use kpf_protocol::committee_build::CObj;
use kpf_protocol::error::to_hex;
use kpf_protocol::network::Network;
use serde_json::{json, Value};

const KAS: i64 = 100_000_000;
const Q: i64 = 864_000;

struct World {
    h: H,
    funder: String,
    a: String,
    b: String,
    lib: String,
    pos: String,
    np: String,
    day: i64,
    n: std::cell::Cell<u64>,
}

impl World {
    fn fund(&self, daa: u64) -> String {
        self.n.set(self.n.get() + 1);
        let f = self.h.p(&format!("fund{}.json", self.n.get()));
        std::fs::write(&f, serde_json::to_string(&json!([{ "txid": format!("{:064x}", 0x6e_0000u64 + self.n.get()), "index": 0, "amount": 100_000u64 * 100_000_000, "daa": daa }])).unwrap()).unwrap();
        f
    }
    /// One round of the loop of `key` over `dir` at `daa`: every transaction it built ran in the engine.
    fn looped(&self, key: &str, dir: &str, daa: i64, more: &[&str]) -> String {
        let coins = self.fund(30_000);
        let d = daa.to_string();
        let mut args: Vec<&str> = vec!["executor", "run", "--dir", dir, "--keys", key, "--scripts", &self.lib, "--daa", &d, "--rounds", "1", "--funder", &self.funder, "--funding", &coins, "--out-dir", dir];
        if !more.contains(&"--jobs") {
            args.extend(["--jobs", "keep,no-price"]);
        }
        args.extend_from_slice(more);
        let (_, out, err) = self.h.run(&args);
        assert!(!out.contains("FAILED:") && !out.contains("verification failed"), "a transaction of the loop was refused by the engine:\n{out}");
        format!("{out}{err}")
    }
}

/// P183-O from its orders, and B's statement of no price at t0 31,000 on it (landed at 31,010).
fn world(tag: &str) -> World {
    let h = H::new(tag);
    let key = |n: &str| {
        let k = h.p(&format!("{n}.key.json"));
        h.ok(&["key", "create", "--out", &k]);
        k
    };
    let (funder, a, b) = (key("funder"), key("a"), key("b"));
    let n = std::cell::Cell::new(0u64);
    let built = |who: &str, args: &[&str]| -> String {
        n.set(n.get() + 1);
        let f = h.p(&format!("wfund{}.json", n.get()));
        std::fs::write(&f, serde_json::to_string(&json!([{ "txid": format!("{:064x}", 0x6f_0000u64 + n.get()), "index": 0, "amount": 100_000u64 * 100_000_000, "daa": 0 }])).unwrap()).unwrap();
        let out = h.p(&format!("out{}", n.get()));
        let mut v = args.to_vec();
        v.extend(["--funder", who, "--funding", &f, "--out-dir", &out]);
        let said = h.ok(&v);
        assert!(said.contains("not submitted"), "{said}");
        format!("{out}/dry-run")
    };
    let one = |dir: &str, kind: &str, daa: u64| -> String {
        let want = format!("-{}.json", kind.replace(' ', "-"));
        let f = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).find(|p| p.to_string_lossy().ends_with(&want)).unwrap_or_else(|| panic!("no {kind} in {dir}"));
        let mut v = read(&f.display().to_string());
        v["daa"] = json!(daa);
        std::fs::write(&f, serde_json::to_string_pretty(&v).unwrap()).unwrap();
        f.display().to_string()
    };
    let obj = |dir: &str, kind: &str, daa: u64| -> String {
        // (Of a source compiled into several scripts, a copy of each part there: `--script FILE,FILE`, docs/DESIGN-SPLIT.md.)
        let of = kind.strip_prefix("script-").unwrap_or(kind);
        let there = |p: &str| std::fs::read_dir(dir).unwrap().any(|e| e.unwrap().path().to_string_lossy().ends_with(&format!("-script-{p}.json")));
        let kinds: Vec<String> = if kpf_protocol::split::is_source(of) { kpf_protocol::split::PARTS.iter().filter(|p| p.source == of && there(p.name)).map(|p| format!("script-{}", p.name)).collect() } else { vec![kind.to_string()] };
        kinds.iter().map(|kind| one(dir, kind, daa)).collect::<Vec<_>>().join(",")
    };
    let genesis = h.p("committee.json");
    built(&funder, &["committee", "create", "--days", "--daa", "30000", "--out", &genesis]);
    let feed = h.p("feed.txt");
    std::fs::write(&feed, FEED).unwrap();
    let market = h.p("market.json");
    h.ok(&["market", "create", "--committee", &genesis, "--feed", &feed, "--out", &market]);
    let f = h.p("libfund.json");
    std::fs::write(&f, serde_json::to_string(&json!([{ "txid": format!("{:064x}", 0x6f_ffffu64), "index": 0, "amount": 100_000u64 * 100_000_000, "daa": 0 }])).unwrap()).unwrap();
    let out = h.p("lib-out");
    let said = h.ok(&["library", "create", "--form", "bilateral", "--anchors", "4", "--no-copies", "--funder", &funder, "--funding", &f, "--out-dir", &out]);
    let lib = format!("{out}/dry-run");
    let registry: String = said.lines().filter_map(|l| l.strip_prefix("written: ")).filter(|f| f.ends_with("-tx.json")).nth(1).unwrap().to_string();
    let mut anchors: Vec<String> = std::fs::read_dir(&lib).unwrap().map(|e| e.unwrap().path().display().to_string()).filter(|p| p.ends_with("-bilateral-anchor.json")).collect();
    anchors.sort();
    for f in std::fs::read_dir(&lib).unwrap().map(|e| e.unwrap().path().display().to_string()).filter(|p| p.ends_with(".json") && !p.ends_with("-tx.json")) {
        let mut v = read(&f);
        v["daa"] = json!(30_050);
        std::fs::write(&f, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    }
    let script = |name: &str| obj(&lib, &format!("script-{name}"), 30_050);
    let sf = h.p("series.json");
    h.ok(&["series", "create", "--market", &market, "--kind", "call", "--strike", "10", "--next-day", "40000", "--out", &sf]);
    let day = read(&sf)["day"].as_i64().unwrap();
    let last = (day - 2_500).to_string();
    let place = script("KpfOrderPlace");
    let d = built(&a, &["order", "place", "--lib-unchecked", "--series", &sf, "--market", &market, "--direction", "long", "--units", "10", "--price", "0.5", "--margin", "5.2", "--expiry", &last, "--anchor", &anchors[0], "--registry", &registry, "--script", &place]);
    let long = obj(&d, "series order", 30_100);
    let place = obj(&d, "script-KpfOrderPlace", 30_100);
    let d = built(&b, &["order", "place", "--lib-unchecked", "--series", &sf, "--market", &market, "--direction", "short", "--units", "10", "--price", "0.5", "--margin", "10", "--expiry", &last, "--anchor", &anchors[1], "--registry", &registry, "--script", &place]);
    let short = obj(&d, "series order", 30_200);
    let d = built(&funder, &["order", "match", "--series", &sf, "--long", &long, "--short", &short, "--script", &script("KpfOrderMatchOption")]);
    let pos = obj(&d, "option position", 30_600);
    let d = built(&funder, &["position", "no-price", "--position", &pos, "--side", "b", "--t0", "31000", "--force", "--key", &b, "--script", &script("KpfBiStateNoPrice")]);
    let np = obj(&d, "statement of no price", 31_010);
    World { h, funder, a, b, lib, pos, np, day, n: std::cell::Cell::new(0) }
}

/// A day note of the position's market at `day` and `price`, as `day write` writes its file, at `path`.
fn day_note(pos: &str, day: i64, price: i64, path: &str) -> String {
    let b = kpf_protocol::error::from_hex(read(pos)["option"].as_str().unwrap()).unwrap();
    let kpf_protocol::option_stmt::OptionObj::Position(o) = kpf_protocol::option_stmt::OptionObj::decode(&b).unwrap() else { panic!("not an option position") };
    let l = o.legs[0];
    let note = DayNote { committee: l.committee, market: l.market, day, price, spread: 10, lo: price, hi: price };
    let mut t = [0u8; 32];
    t[31] = 0xd9;
    let f = ObjFile { op: TransactionOutpoint { transaction_id: kaspa_consensus_core::tx::TransactionId::from_bytes(t), index: 0 }, amount: KAS as u64, daa: Some(day as u64 + 900), covenant_id: Hash::from_bytes(l.committee), redeem: CObj::DayNote(note).redeem() };
    let mut v = f.to_json(Network::Testnet10);
    v["kind"] = json!("day note");
    v["dayNote"] = json!({ "committee": to_hex(&l.committee), "market": to_hex(&l.market), "day": day, "price": price, "spread": 10, "lo": price, "hi": price });
    std::fs::write(path, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    path.to_string()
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
fn the_loop_answers_applies_and_states() {
    let w = world("loop");
    // B's own loop (review S7) with D's day note in the folder: answered at once, the silence ended, its bond back less
    // 0.1 KAS; the position's file written again.
    let dir = folder(&w.h, "answer", &[&w.np]);
    day_note(&w.pos, w.day, 11 * KAS, &format!("{dir}/dn-day-note.json"));
    let out = w.looped(&w.b, &dir, w.day + 1_000, &[]);
    assert!(out.contains("answered by a later price: the silence ended"), "{out}");
    // Nothing answers it: said, with the DAA its fallback close applies from; from Q, applied by the other side's loop.
    let dir = folder(&w.h, "apply", &[&w.np]);
    let out = w.looped(&w.a, &dir, 31_100, &[]);
    assert!(out.contains("no price that answers it is in the folder") && out.contains("its fallback close applies from DAA 895010"), "{out}");
    let out = w.looped(&w.a, &dir, 31_010 + Q + 10, &[]);
    assert!(out.contains("the fallback close of the statement of no price") && out.contains("applied (t0 31000, Q 864000)"), "{out}");
    // The holder's loop, its option ended an hour ago with no day note in the folder: "no day note of D" stated. Not
    // before the hour, not with a day note there, not where --jobs leaves no-price out.
    let dir = folder(&w.h, "state", &[&w.pos]);
    let a = w.a.clone();
    let out = w.looped(&w.a, &dir, w.day + 30_000, &["--jobs", "keep,no-price", "--key", &a]);
    assert!(!out.contains("the holder's statement of no price sent"), "{out}");
    let out = w.looped(&w.a, &dir, w.day + 36_200, &["--jobs", "keep", "--key", &a]);
    assert!(!out.contains("the holder's statement of no price sent"), "{out}");
    let out = w.looped(&w.a, &dir, w.day + 36_200, &["--jobs", "keep,no-price", "--no-price-after", "72000", "--key", &a]);
    assert!(!out.contains("the holder's statement of no price sent"), "{out}");
    let out = w.looped(&w.a, &dir, w.day + 36_200, &["--jobs", "keep,no-price", "--key", &a]);
    assert!(out.contains(&format!("no day note of D {}", w.day)) && out.contains("the holder's statement of no price sent"), "{out}");
    // Its statement in a folder (decision 182): D's day note is what answers it, looked for on chain and written from the
    // members' day posts by the loop of a side, with job days or without; offline, said.
    let stated = std::fs::read_dir(format!("{dir}/dry-run")).unwrap().map(|e| e.unwrap().path().display().to_string()).find(|p| p.ends_with("-statement-of-no-price.json")).expect("the holder's statement");
    let mut v = read(&stated);
    v["daa"] = json!(w.day + 36_110);
    std::fs::write(&stated, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    let asks = folder(&w.h, "asks", &[&stated]);
    let out = w.looped(&w.b, &asks, w.day + 36_300, &["--jobs", "keep"]);
    assert!(out.contains(&format!("at its day DAA {}, which a statement of no price asks: the loop looks for it on chain with --node, and writes it where the members' day posts reach the quorum (decision 182)", w.day)), "{out}");
    assert!(out.contains("D's day note answers it") && out.contains("decision 182"), "{out}");
    let dir = folder(&w.h, "noted", &[&w.pos]);
    day_note(&w.pos, w.day, 11 * KAS, &format!("{dir}/dn-day-note.json"));
    let out = w.looped(&w.a, &dir, w.day + 36_200, &["--jobs", "keep,no-price", "--key", &a]);
    assert!(!out.contains("the holder's statement of no price sent"), "{out}");
    let _ = (&w.funder, &w.b);
}

fn read(f: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap()
}

struct H {
    dir: PathBuf,
}
impl Drop for H {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}
impl H {
    fn new(tag: &str) -> H {
        let dir = std::env::temp_dir().join(format!("kpf-no-price-loop-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        H { dir }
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
}

const FEED: &str = "kpf feed definition v1\nquantity: example underlying\nunit: KAS per whole unit\nsources: median of three named public sources\ntime: the price at the DAA score t0, mapped to the accepting block's timestamp\nsessions: always open\n";
