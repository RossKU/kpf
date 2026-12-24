//! The committee's silence at the command line (docs/DESIGN-SILENCE.md 7.3 and "As built"), offline: a market's Q, an
//! option position from its orders, `position no-price` (refused by hand without --force, the fallback close said),
//! its statement's file, a dispute refused, the fallback close applied, the answer by D's day note, a void of one landed
//! late, "no day note of D" at the day.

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

#[test]
fn a_statement_of_no_price_from_the_command_line() {
    let h = H::new("np");
    let key = |n: &str| {
        let k = h.p(&format!("{n}.key.json"));
        h.ok(&["key", "create", "--out", &k]);
        k
    };
    let (funder, a, b) = (key("funder"), key("a"), key("b"));
    let n = std::cell::Cell::new(0u64);
    let fund = || {
        n.set(n.get() + 1);
        let f = h.p(&format!("fund{}.json", n.get()));
        std::fs::write(&f, serde_json::to_string(&json!([{ "txid": format!("{:064x}", 0x5e_0000u64 + n.get()), "index": 0, "amount": 100_000u64 * 100_000_000, "daa": 0 }])).unwrap()).unwrap();
        f
    };
    let built = |who: &str, args: &[&str]| -> (String, String) {
        let f = fund();
        let out = h.p(&format!("out{}", n.get()));
        let mut v = args.to_vec();
        v.extend(["--funder", who, "--funding", &f, "--out-dir", &out]);
        let said = h.ok(&v);
        assert!(said.contains("not submitted"), "{said}");
        (format!("{out}/dry-run"), said)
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
    // A committee that writes day tables, a market of it (Q a day by default), a library of the live forms of 90.
    let genesis = h.p("committee.json");
    built(&funder, &["committee", "create", "--days", "--daa", "30000", "--out", &genesis]);
    let feed = h.p("feed.txt");
    std::fs::write(&feed, FEED).unwrap();
    let market = h.p("market.json");
    h.ok(&["market", "create", "--committee", &genesis, "--feed", &feed, "--out", &market]);
    assert_eq!(read(&market)["pair"]["quietDaa"], json!(864_000), "Q a day by default: {}", read(&market));
    let far = h.fail(&["market", "create", "--committee", &genesis, "--feed", &feed, "--fallback-daa", "30000000", "--out", &h.p("far.json")]);
    assert!(far.contains("REFUSED: --fallback-daa 30000000: Q above thirty days"), "{far}");
    h.ok(&["market", "create", "--committee", &genesis, "--feed", &feed, "--fallback-daa", "30000000", "--force", "--out", &h.p("far.json")]);
    let (lib, said) = built(&funder, &["library", "create", "--form", "bilateral", "--anchors", "4", "--no-copies"]);
    assert!(said.contains("132 scripts") && said.contains("13 KAS a copy"), "{said}");
    let registry: String = said.lines().filter_map(|l| l.strip_prefix("written: ")).filter(|f| f.ends_with("-tx.json")).nth(1).unwrap().to_string();
    let mut anchors: Vec<String> = std::fs::read_dir(&lib).unwrap().map(|e| e.unwrap().path().display().to_string()).filter(|p| p.ends_with("-bilateral-anchor.json")).collect();
    anchors.sort();
    for f in &anchors {
        let mut v = read(f);
        v["daa"] = json!(30_050);
        std::fs::write(f, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    }
    let script = |name: &str| obj(&lib, &format!("script-{name}"), 30_050);
    // P183-O: A holds 10 calls at K 10 and x 0.5 from B.
    let sf = h.p("series.json");
    h.ok(&["series", "create", "--market", &market, "--kind", "call", "--strike", "10", "--next-day", "40000", "--out", &sf]);
    let day = read(&sf)["day"].as_i64().unwrap();
    let last = (day - 2_500).to_string();
    let place = script("KpfOrderPlace");
    let (d, said) = built(&a, &["order", "place", "--lib-unchecked", "--series", &sf, "--market", &market, "--direction", "long", "--units", "10", "--price", "0.5", "--margin", "5.2", "--expiry", &last, "--anchor", &anchors[0], "--registry", &registry, "--script", &place]);
    assert!(said.contains("THE COMMITTEE'S SILENCE") && said.contains("Q (864000 DAA, a day here)") && said.contains("has not yet answered one"), "{said}");
    let long = obj(&d, "series order", 30_100);
    let place = obj(&d, "script-KpfOrderPlace", 30_100);
    let (d, _) = built(&b, &["order", "place", "--lib-unchecked", "--series", &sf, "--market", &market, "--direction", "short", "--units", "10", "--price", "0.5", "--margin", "10", "--expiry", &last, "--anchor", &anchors[1], "--registry", &registry, "--script", &place]);
    let short = obj(&d, "series order", 30_200);
    let (d, _) = built(&funder, &["order", "match", "--series", &sf, "--long", &long, "--short", &short, "--script", &script("KpfOrderMatchOption")]);
    let pos = obj(&d, "option position", 30_600);

    // By hand without --force: refused, the fallback close said: the premium of 5 back to A, the bond 3 KAS.
    let state = script("KpfBiStateNoPrice");
    let f = fund();
    let said = h.fail(&["position", "no-price", "--position", &pos, "--side", "b", "--t0", "31000", "--key", &b, "--script", &state, "--funder", &funder, "--funding", &f]);
    assert!(said.contains("side B's statement of no price at t0 31000, naming leg 1") && said.contains("5.2 KAS to A's key") && said.contains("10 KAS to B's key"), "{said}");
    assert!(said.contains("the bond 3 KAS") && said.contains("Q 864000 DAA") && said.contains("the first DAA it can be applied: its landing and Q, 895000 at the earliest"), "{said}");
    assert!(said.contains("REFUSED: a statement of no price by hand is sent with --force"), "{said}");
    // Off the grid; B's key not given.
    let f = fund();
    assert!(h.fail(&["position", "no-price", "--position", &pos, "--side", "b", "--t0", "31050", "--force", "--key", &b, "--script", &state, "--funder", &funder, "--funding", &f]).contains("grid"));
    let f = fund();
    assert!(h.fail(&["position", "no-price", "--position", &pos, "--side", "b", "--t0", "31000", "--force", "--script", &state, "--funder", &funder, "--funding", &f]).contains("side b's own: its key is not given"));
    // With --force: stated.
    let (d, said) = built(&funder, &["position", "no-price", "--position", &pos, "--side", "b", "--t0", "31000", "--force", "--key", &b, "--script", &state]);
    assert!(said.contains("5.2 KAS to A's key"), "{said}");
    let np = obj(&d, "statement of no price", 31_010);
    assert_eq!(read(&np)["kind"], json!("statement of no price"));
    let shown = h.ok(&["show", "--object", &np]);
    assert!(shown.contains("side B's statement of no price at t0 31000, naming leg 1; Q 864000 DAA"), "{shown}");
    // No point of it is disputed.
    let f = fund();
    assert!(h.fail(&["statement", "dispute", "--lib-unchecked", "--registry-unchecked", "--statement", &np, "--point", "0", "--key", &a, "--script", &script("KpfStmtDisputePoint"), "--funder", &funder, "--funding", &f]).contains("has no point to dispute"));
    // Applied from Q: A 5.2, B 10.
    let (_, said) = built(&funder, &["statement", "apply", "--statement", &np, "--script", &script("KpfStmtApply")]);
    assert!(said.contains("from DAA 895010") && said.contains("5.2 KAS to A's key") && said.contains("its bond of 3 KAS back to the stater"), "{said}");
    // Answered by D's day note, later than t0 + 1,800: the silence ended, the bond back less 0.1 KAS; the position again.
    let dn = day_note(&h, &read(&pos), day, 11 * KAS);
    let (d, said) = built(&funder, &["statement", "answer", "--statement", &np, "--day-note", &dn, "--script", &script("KpfBiAnswerNoPrice")]);
    assert!(said.contains("answered by a later price: the silence ended") && said.contains("2.9 KAS back to the stater"), "{said}");
    let again = obj(&d, "option position", 31_100);
    assert!(read(&again)["option"].is_string());
    // With no day note and no node: refused.
    let f = fund();
    assert!(h.fail(&["statement", "answer", "--statement", &np, "--script", &script("KpfBiAnswerNoPrice"), "--funder", &funder, "--funding", &f]).contains("answered by a citation at a node"));
    // Landed late: voided, the position again with A's margin credited.
    let mut v = read(&np);
    v["daa"] = json!(31_200);
    std::fs::write(&np, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    let (d, said) = built(&funder, &["statement", "void", "--statement", &np, "--script", &script("KpfStmtVoid")]);
    assert!(said.contains("voided: landed late on a bilateral position"), "{said}");
    obj(&d, "option position", 31_300);
    // At the day, with no day note: "no day note of D", answered by D's note alone.
    let t = day.to_string();
    let f = fund();
    let said = h.fail(&["position", "no-price", "--position", &pos, "--side", "a", "--t0", &t, "--key", &a, "--script", &state, "--funder", &funder, "--funding", &f]);
    assert!(said.contains(&format!("no day note of D {day}")) && said.contains(&format!("the day note of D {day} of the leg's committee and market, alone")), "{said}");
}

const KAS: i64 = 100_000_000;

/// A day note of the position's market and day at `price`, as `day write` writes its file.
fn day_note(h: &H, pos: &Value, day: i64, price: i64) -> String {
    let b = kpf_protocol::error::from_hex(pos["option"].as_str().unwrap()).unwrap();
    let o = match kpf_protocol::option_stmt::OptionObj::decode(&b).unwrap() {
        kpf_protocol::option_stmt::OptionObj::Position(o) => o,
        _ => panic!("not an option position"),
    };
    let l = o.legs[0];
    let note = DayNote { committee: l.committee, market: l.market, day, price, spread: 10, lo: price, hi: price };
    let mut t = [0u8; 32];
    t[31] = 0xd8;
    let f = ObjFile { op: TransactionOutpoint { transaction_id: kaspa_consensus_core::tx::TransactionId::from_bytes(t), index: 0 }, amount: KAS as u64, daa: Some(day as u64 + 900), covenant_id: Hash::from_bytes(l.committee), redeem: CObj::DayNote(note).redeem() };
    let mut v = f.to_json(Network::Testnet10);
    v["kind"] = json!("day note");
    v["dayNote"] = json!({ "committee": to_hex(&l.committee), "market": to_hex(&l.market), "day": day, "price": price, "spread": 10, "lo": price, "hi": price });
    let path = h.p("day-note.json");
    std::fs::write(&path, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    path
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
        let dir = std::env::temp_dir().join(format!("kpf-no-price-cli-{tag}-{}", std::process::id()));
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
    fn fail(&self, args: &[&str]) -> String {
        let (ok, out, err) = self.run(args);
        assert!(!ok, "kpf {args:?} should have failed:\n{out}");
        format!("{err}{out}")
    }
}

const FEED: &str = "kpf feed definition v1\nquantity: example underlying\nunit: KAS per whole unit\nsources: median of three named public sources\ntime: the price at the DAA score t0, mapped to the accepting block's timestamp\nsessions: always open\n";
