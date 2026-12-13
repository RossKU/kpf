//! Options with the holder behind its reserve at the command line, step O3a (docs/DESIGN-OPTIONS.md 4.2, "As built,
//! O3a"), offline: every transaction is verified in the script engine before its files are written.
//!
//! `an_option_with_the_holder_behind_its_reserve`: a library of the live forms (83 scripts), a committee that writes day
//! tables and a market of it, A's reserve; A's order of the series naming it (`order place --series --reserve`, its
//! premium and a least of 1 KAS out of the order) and B's in the position; the book lists the holder behind; their match
//! (`order match --series`, `KpfOrderMatchBehindOption`): P249-O, B at 15, the reserve not spent. B withdraws at 9 the
//! most above its floor (9.75 KAS), disputed at point 0 and answered RIGHT beside O1's companion; A's withdrawal refused.
//! At the day A closes at 11: a note of 11 KAS to A's reserve and 5 KAS to B; applied, the note's file written, and
//! applied to A's reserve (`reserve apply-note`), 10.8 KAS in. A holder's order naming its reserve ended by its owner
//! (`order cancel`) and by anyone at its expiry (`order refund`), both by `KpfOrderMatchBehindOption.end`; a writer's
//! order naming a reserve refused (O3b).

#![allow(dead_code)]

use std::path::PathBuf;
use std::process::Command;

use serde_json::{json, Value};

const KAS: u64 = 100_000_000;

#[test]
fn an_option_with_the_holder_behind_its_reserve() {
    let mut h = H::new("o3a");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    // A committee that writes day tables, a market of it, and a library of the live forms with its registry.
    let genesis = h.p("committee.json");
    h.build(&funder, &["committee", "create", "--days", "--daa", "30000", "--out", &genesis]);
    let feed = h.p("feed.txt");
    std::fs::write(&feed, FEED).unwrap();
    let market = h.p("market.json");
    h.ok(&["market", "create", "--committee", &genesis, "--feed", &feed, "--out", &market]);
    let (lib, out) = h.build(&funder, &["library", "create", "--form", "bilateral", "--anchors", "5", "--no-copies"]);
    assert!(out.contains("83 scripts") && out.contains("KpfOrderMatchBehindOption") && out.contains("KpfBiAnswerWithdrawOptionBehind"), "{out}");
    let txs: Vec<String> = out.lines().filter_map(|l| l.strip_prefix("written: ")).filter(|f| f.ends_with("-tx.json")).map(String::from).collect();
    let (lib_tx, registry) = (txs[0].clone(), txs[1].clone());
    let anchors = h.objs(&lib, "bilateral-anchor", 30_050);
    let s = |h: &H, name: &str| h.obj(&lib, &format!("script-{name}"), 30_050);
    // A's reserve.
    let (d, _) = h.build(&a, &["reserve", "open", "--form", "bilateral", "--market", &market, "--held", "50", "--lib", &lib_tx, "--anchor", &anchors[0], "--registry", &registry, "--script", &s(&h, "KpfResOpenBilateral")]);
    let ra = h.obj(&d, "either-reserve", 30_100);
    // The series: a call at 10, its day the market's first after 40,000.
    let sf = h.p("series.json");
    h.ok(&["series", "create", "--market", &market, "--kind", "call", "--strike", "10", "--next-day", "40000", "--out", &sf]);
    let day = read(&sf)["day"].as_i64().unwrap();
    let last = (day - 2_500).to_string();
    let place = s(&h, "KpfOrderPlace");
    // A writer's order naming a reserve: O3b, refused. A holder's whose margin lacks the least: refused.
    let said = h.refused(&a, &["order", "place", "--series", &sf, "--reserve", &ra, "--market", &market, "--direction", "short", "--units", "10", "--price", "0.5", "--margin", "10", "--expiry", &last, "--anchor", &anchors[1], "--registry", &registry, "--script", &place]);
    assert!(said.contains("O3b") && said.contains("not built"), "{said}");
    let said = h.refused(&a, &["order", "place", "--series", &sf, "--reserve", &ra, "--market", &market, "--direction", "long", "--units", "10", "--price", "0.5", "--margin", "5.5", "--expiry", &last, "--anchor", &anchors[1], "--registry", &registry, "--script", &place]);
    assert!(said.contains("a least of 1 KAS a match") && said.contains("--margin 6 or more"), "{said}");
    // A's order behind its reserve, and B's in the position.
    let (d, said) = h.build(&a, &["order", "place", "--series", &sf, "--reserve", &ra, "--market", &market, "--direction", "long", "--units", "10", "--price", "0.5", "--margin", "6", "--expiry", &last, "--anchor", &anchors[1], "--registry", &registry, "--script", &place]);
    assert!(said.contains("the holder's order behind its reserve") && said.contains("the reserve is not spent"), "{said}");
    let long = h.obj(&d, "series-order-behind", 30_100);
    let (d, _) = h.build(&b, &["order", "place", "--series", &sf, "--market", &market, "--direction", "short", "--units", "10", "--price", "0.5", "--margin", "10", "--expiry", &last, "--anchor", &anchors[2], "--registry", &registry, "--script", &place]);
    let short = h.obj(&d, "series order", 30_200);
    let book = h.p("book");
    std::fs::create_dir_all(&book).unwrap();
    for f in [&long, &short] {
        std::fs::copy(f, format!("{book}/{}", std::path::Path::new(f).file_name().unwrap().to_string_lossy())).unwrap();
    }
    let shown = h.ok(&["book", "--series", &sf, "--dir", &book]);
    assert!(shown.contains("1 buying (holders), 1 selling (writers)") && shown.contains("the holder behind its reserve"), "{shown}");
    // The match: the 249 form, the reserve not spent.
    let (d, said) = h.build(&funder, &["order", "match", "--series", &sf, "--long", &long, "--short", &short, "--script", &s(&h, "KpfOrderMatchBehindOption")]);
    assert!(said.contains("5 KAS out of the holder's order into the writer's margin") && said.contains("behind its reserve") && said.contains("B (the writer) 15 KAS") && said.contains("the base of every bond 15 KAS (3 KAS a statement)"), "{said}");
    let pos = h.obj(&d, "option position", 30_600);
    assert_eq!(read(&pos)["amount"].as_u64(), Some(16 * KAS), "B's 15 and A's least");
    let state = s(&h, "KpfBiStateOptionBehind");
    // B withdraws at 9 the most above its floor; A disputes point 0; the end answers it RIGHT beside O1's companion.
    let (d, said) = h.build(&funder, &["position", "withdraw", "--position", &pos, "--side", "b", "--price", "9", "--t0", "31000", "--key", &b, "--script", &state]);
    assert!(said.contains("side B withdraws 9.75 KAS at 9 KAS") && said.contains("the bond 3 KAS"), "{said}");
    let stmt = h.obj(&d, "option statement", 31_010);
    let (d, _) = h.build(&funder, &["statement", "dispute", "--statement", &stmt, "--point", "0", "--key", &a, "--script", &s(&h, "KpfStmtDisputePoint")]);
    let q = h.obj(&d, "disputed option statement", 31_020);
    let (_, said) = h.build(&funder, &["statement", "answer", "--statement", &q, "--script", &s(&h, "KpfBiAnswerWithdrawOptionBehind"), "--risk-script", &s(&h, "KpfBiRiskOption")]);
    assert!(said.contains("the point 0 is RIGHT"), "{said}");
    // The holder behind takes nothing out.
    let said = h.refused(&funder, &["position", "withdraw", "--position", &pos, "--side", "a", "--amount", "1", "--price", "9", "--t0", "31000", "--key", &a, "--script", &state]);
    assert!(said.contains("the writer alone withdraws"), "{said}");
    // At the day A closes at 11: a note of 11 KAS to A's reserve, 5 KAS to B; applied; the note into A's reserve.
    let t0 = day.to_string();
    let (d, said) = h.build(&funder, &["position", "close", "--position", &pos, "--side", "a", "--price", "11", "--t0", &t0, "--key", &a, "--script", &state]);
    assert!(said.contains("the close at 11 KAS: 11 KAS in a note to the holder's reserve, 5 KAS to"), "{said}");
    let stmt = h.obj(&d, "option statement", day as u64 + 10);
    let (d, said) = h.build(&funder, &["statement", "apply", "--statement", &stmt, "--script", &s(&h, "KpfStmtApply")]);
    assert!(said.contains("the position ends") && said.contains("reserve apply-note"), "{said}");
    let note = h.obj(&d, "either-note", day as u64 + 20);
    let (_, said) = h.build(&funder, &["reserve", "apply-note", "--note", &note, "--reserve", &ra, "--script", &s(&h, "KpfResApplyLeftBilateral")]);
    assert!(said.contains("the reserve pays 0 KAS") && said.contains("takes in 10.8 KAS"), "{said}");
    // A holder's order naming its reserve ended by its owner at any time, and by anyone at its expiry.
    let (d, _) = h.build(&a, &["order", "place", "--series", &sf, "--reserve", &ra, "--market", &market, "--direction", "long", "--units", "10", "--price", "0.5", "--margin", "6", "--expiry", &last, "--anchor", &anchors[3], "--registry", &registry, "--script", &place]);
    let other = h.obj(&d, "series-order-behind", 30_700);
    let end = s(&h, "KpfOrderMatchBehindOption");
    let (_, said) = h.build(&a, &["order", "cancel", "--order", &other, "--script", &end]);
    assert!(said.contains("a holder's order of the series' book naming reserve") && said.contains("ended by its owner: 6 KAS back to its owner"), "{said}");
    let (_, said) = h.build(&funder, &["order", "refund", "--order", &other, "--script", &end]);
    assert!(said.contains("ended by anyone at its expiry"), "{said}");
    let said = h.refused(&funder, &["order", "cancel", "--order", &other, "--script", &end]);
    assert!(said.contains("cancelled by its owner's key"), "{said}");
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
impl H {
    fn new(tag: &str) -> H {
        let dir = std::env::temp_dir().join(format!("kpf-options-behind-{tag}-{}", std::process::id()));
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
        format!("{err}{out}")
    }
    fn key(&self, name: &str) -> String {
        let path = self.p(&format!("{name}.key.json"));
        self.ok(&["key", "create", "--out", &path]);
        path
    }
    fn funding_at(&mut self, kas: u64, daa: u64) -> String {
        self.n += 1;
        let txid = format!("{:064x}", 0xb3a_0000u64 + self.n as u64);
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
        self.objs(dir, kind, daa).first().unwrap_or_else(|| panic!("no {kind} in {dir}")).clone()
    }
}

const FEED: &str = "kpf feed definition v1\nquantity: example underlying\nunit: KAS per whole unit\nsources: median of three named public sources\ntime: the price at the DAA score t0, mapped to the accepting block's timestamp\nsessions: always open\n";
