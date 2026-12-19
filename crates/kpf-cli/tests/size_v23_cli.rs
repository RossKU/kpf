//! The sizes of the typical transactions of the library of the live forms (docs/SIZE-V23.md), offline: each is built,
//! verified in the script engine and measured as the command line says it (`bytes`, `compute mass`).
//!
//! Three walks: a futures position with side A behind its reserve (the reserve's addition, the two orders, the match
//! beside the take, a mark stated and applied with the reserve); an option written behind its reserve (O3b: the writer's
//! order, the holder's, the match beside the take, the holder's mark applied with the reserve, the close at the day, its
//! apply and the note into the reserve); an option held behind its reserve (O3a: the writer's withdrawal, its dispute and
//! the answer beside the companion). Each size is held at or below the one docs/SIZE-V23.md records, so that no change
//! makes a transaction larger unseen.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;

use serde_json::{json, Value};

const KAS: u64 = 100_000_000;

/// The bytes and the compute mass of each transaction, as docs/SIZE-V23.md records them ("after").
const PINNED: &[(&str, u64, u64)] = &[
    ("futures: reserve deposit", 1581, 4681),
    ("futures: order place, behind", 2029, 5499),
    ("futures: order place, in the position", 1859, 5329),
    ("futures: order match, beside the take", 9816, 13616),
    ("futures: position withdraw (a mark)", 5068, 8368),
    ("futures: statement apply, with the reserve", 7182, 10412),
    ("option: order place, writer behind", 2298, 5868),
    ("option: order match, beside the take", 12195, 15835),
    ("option: order match, holder behind", 7948, 10448),
    ("option: position withdraw (the holder's mark)", 5180, 8950),
    ("option: statement apply, with the reserve", 6232, 9462),
    ("option: position withdraw (the writer's)", 4894, 8194),
    ("option: statement dispute", 2949, 5049),
    ("option: statement answer, beside the companion", 22605, 26135),
    ("option: position close at the day", 4895, 8195),
    ("option: statement apply (the close)", 2366, 5186),
    ("option: reserve apply-note", 4478, 7598),
];

#[test]
fn the_typical_transactions_and_their_sizes() {
    let mut sizes: BTreeMap<String, (u64, u64, u64)> = BTreeMap::new();
    futures_behind(&mut sizes);
    option_written_behind(&mut sizes);
    option_held_behind(&mut sizes);
    for (label, (bytes, mass, payload)) in &sizes {
        println!("SIZE {label:<48} bytes {bytes:>6}  compute mass {mass:>6}  payload {payload:>5}");
    }
    for (label, bytes, mass) in PINNED {
        let (b, m, _) = sizes.get(*label).unwrap_or_else(|| panic!("{label} was not built"));
        assert!(*b <= *bytes && *m <= *mass, "{label}: {b} bytes and compute mass {m}, more than the {bytes} and {mass} recorded");
    }
}

fn futures_behind(sizes: &mut BTreeMap<String, (u64, u64, u64)>) {
    let mut h = H::new("futures");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market(false);
    let lib = h.lib(&funder, 6);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (d, _) = h.build(&a, &["reserve", "open", "--form", "bilateral", "--market", &market, "--held", "300", "--lib", &lib.genesis, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &s(&h, "KpfResOpenBilateral")]);
    let ra = h.obj(&d, "either-reserve", 30_100);
    let (d, out) = h.build(&a, &["reserve", "deposit", "--reserve", &ra, "--amount", "30", "--script", &s(&h, "KpfBackedDeposit")]);
    sizes.insert("futures: reserve deposit".into(), h.measured(&out));
    let ra = h.obj(&d, "either-reserve", 30_150);
    let (d, out) = h.build(&a, &["order", "place", "--reserve", &ra, "--direction", "long", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &s(&h, "KpfOrderPlace")]);
    sizes.insert("futures: order place, behind".into(), h.measured(&out));
    let long = h.obj(&d, "either-order", 30_200);
    let (d, out) = h.build(&b, &["order", "place", "--takes-behind", "--margin", "20", "--direction", "short", "--market", &market, "--units", "10", "--price", "10", "--anchor", &lib.anchors[2], "--registry", &lib.registry, "--lib", &lib.genesis, "--script", &s(&h, "KpfOrderPlace")]);
    sizes.insert("futures: order place, in the position".into(), h.measured(&out));
    let short = h.obj(&d, "either-order", 30_200);
    let takes = h.objs(&lib.dir, "script-KpfResTakeLeg", 30_050);
    let (d, out) = h.build(&funder, &["order", "match", "--long", &long, "--short", &short, "--reserve", &ra, "--take", &takes[0], "--script", &s(&h, "KpfOrderMatchBehind")]);
    sizes.insert("futures: order match, beside the take".into(), h.measured(&out));
    let pos = h.obj(&d, "either-position", 30_300);
    let ra = h.obj(&d, "either-reserve", 30_300);
    // B, short in the position, marks its gain at 8 KAS (a statement of kind 2), applied with A's reserve.
    let (d, out) = h.build(&b, &["position", "withdraw", "--position", &pos, "--side", "b", "--amount", "0", "--price", "8", "--t0", "31000", "--reserve", &ra, "--script", &s(&h, "KpfBiStateBehind")]);
    sizes.insert("futures: position withdraw (a mark)".into(), h.measured(&out));
    let stmt = h.obj(&d, "either-statement", 31_010);
    let (_, out) = h.build(&funder, &["statement", "apply", "--statement", &stmt, "--reserve", &ra, "--script", &s(&h, "KpfBiApplyWithdrawBehind")]);
    sizes.insert("futures: statement apply, with the reserve".into(), h.measured(&out));
}

fn option_written_behind(sizes: &mut BTreeMap<String, (u64, u64, u64)>) {
    let mut h = H::new("o3b");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market(true);
    let lib = h.lib(&funder, 6);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (d, _) = h.build(&b, &["reserve", "open", "--form", "bilateral", "--market", &market, "--held", "50", "--lib", &lib.genesis, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &s(&h, "KpfResOpenBilateral")]);
    let rb = h.obj(&d, "either-reserve", 30_100);
    let sf = h.p("series.json");
    h.ok(&["series", "create", "--market", &market, "--kind", "call", "--strike", "10", "--next-day", "40000", "--out", &sf]);
    let day = read(&sf)["day"].as_i64().unwrap();
    let last = (day - 2_500).to_string();
    let place = s(&h, "KpfOrderPlace");
    let (d, out) = h.build(&b, &["order", "place", "--series", &sf, "--reserve", &rb, "--market", &market, "--direction", "short", "--units", "10", "--price", "0.5", "--margin", "1", "--expiry", &last, "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &place]);
    sizes.insert("option: order place, writer behind".into(), h.measured(&out));
    let short = h.obj(&d, "series-order-behind", 30_100);
    let (d, _) = h.build(&a, &["order", "place", "--series", &sf, "--market", &market, "--direction", "long", "--takes-behind", "--units", "10", "--price", "0.5", "--margin", "5.2", "--expiry", &last, "--anchor", &lib.anchors[2], "--registry", &lib.registry, "--script", &place]);
    let long = h.obj(&d, "series order", 30_100);
    let (d, out) = h.build(&funder, &["order", "match", "--series", &sf, "--long", &long, "--short", &short, "--reserve", &rb, "--script", &s(&h, "KpfOrderMatchBehindOption"), "--take-script", &s(&h, "KpfResTakeOption")]);
    sizes.insert("option: order match, beside the take".into(), h.measured(&out));
    let pos = h.obj(&d, "option position", 30_800);
    let rb = h.obj(&d, "either-reserve", 30_800);
    let state = s(&h, "KpfBiStateOptionBehind");
    let (d, out) = h.build(&funder, &["position", "withdraw", "--position", &pos, "--side", "a", "--price", "12", "--t0", "31000", "--reserve", &rb, "--key", &a, "--script", &state]);
    sizes.insert("option: position withdraw (the holder's mark)".into(), h.measured(&out));
    let stmt = h.obj(&d, "option statement", 31_010);
    let rb = h.obj(&d, "either-reserve", 31_010);
    let (d, out) = h.build(&funder, &["statement", "apply", "--statement", &stmt, "--reserve", &rb, "--script", &s(&h, "KpfBiApplyWithdrawOptionBehind")]);
    sizes.insert("option: statement apply, with the reserve".into(), h.measured(&out));
    let pos = h.obj(&d, "option position", 31_700);
    let rb = h.obj(&d, "either-reserve", 31_700);
    let t0 = day.to_string();
    let (d, out) = h.build(&funder, &["position", "close", "--position", &pos, "--side", "a", "--price", "13", "--t0", &t0, "--key", &a, "--script", &state]);
    sizes.insert("option: position close at the day".into(), h.measured(&out));
    let stmt = h.obj(&d, "option statement", day as u64 + 10);
    let (d, out) = h.build(&funder, &["statement", "apply", "--statement", &stmt, "--script", &s(&h, "KpfStmtApply")]);
    sizes.insert("option: statement apply (the close)".into(), h.measured(&out));
    let note = h.obj(&d, "written-note", day as u64 + 20);
    let (_, out) = h.build(&funder, &["reserve", "apply-note", "--note", &note, "--reserve", &rb, "--script", &s(&h, "KpfResApplyLeftOptionBilateral")]);
    sizes.insert("option: reserve apply-note".into(), h.measured(&out));
}

fn option_held_behind(sizes: &mut BTreeMap<String, (u64, u64, u64)>) {
    let mut h = H::new("o3a");
    let (funder, a, b) = (h.key("funder"), h.key("a"), h.key("b"));
    let market = h.market(true);
    let lib = h.lib(&funder, 6);
    let s = |h: &H, name: &str| h.obj(&lib.dir, &format!("script-{name}"), 30_050);
    let (d, _) = h.build(&a, &["reserve", "open", "--form", "bilateral", "--market", &market, "--held", "50", "--lib", &lib.genesis, "--anchor", &lib.anchors[0], "--registry", &lib.registry, "--script", &s(&h, "KpfResOpenBilateral")]);
    let ra = h.obj(&d, "either-reserve", 30_100);
    let sf = h.p("series.json");
    h.ok(&["series", "create", "--market", &market, "--kind", "call", "--strike", "10", "--next-day", "40000", "--out", &sf]);
    let day = read(&sf)["day"].as_i64().unwrap();
    let last = (day - 2_500).to_string();
    let place = s(&h, "KpfOrderPlace");
    let (d, _) = h.build(&a, &["order", "place", "--series", &sf, "--reserve", &ra, "--market", &market, "--direction", "long", "--units", "10", "--price", "0.5", "--margin", "6", "--expiry", &last, "--anchor", &lib.anchors[1], "--registry", &lib.registry, "--script", &place]);
    let long = h.obj(&d, "series-order-behind", 30_100);
    let (d, _) = h.build(&b, &["order", "place", "--series", &sf, "--market", &market, "--direction", "short", "--units", "10", "--price", "0.5", "--margin", "10", "--expiry", &last, "--anchor", &lib.anchors[2], "--registry", &lib.registry, "--script", &place]);
    let short = h.obj(&d, "series order", 30_200);
    let (d, out) = h.build(&funder, &["order", "match", "--series", &sf, "--long", &long, "--short", &short, "--script", &s(&h, "KpfOrderMatchBehindOption")]);
    sizes.insert("option: order match, holder behind".into(), h.measured(&out));
    let pos = h.obj(&d, "option position", 30_600);
    let state = s(&h, "KpfBiStateOptionBehind");
    let (d, out) = h.build(&funder, &["position", "withdraw", "--position", &pos, "--side", "b", "--price", "9", "--t0", "31000", "--key", &b, "--script", &state]);
    sizes.insert("option: position withdraw (the writer's)".into(), h.measured(&out));
    let stmt = h.obj(&d, "option statement", 31_010);
    let (d, out) = h.build(&funder, &["statement", "dispute", "--statement", &stmt, "--point", "0", "--key", &a, "--script", &s(&h, "KpfStmtDisputePoint")]);
    sizes.insert("option: statement dispute".into(), h.measured(&out));
    let q = h.obj(&d, "disputed option statement", 31_020);
    let (_, out) = h.build(&funder, &["statement", "answer", "--statement", &q, "--script", &s(&h, "KpfBiAnswerWithdrawOptionBehind"), "--risk-script", &s(&h, "KpfBiRiskOption")]);
    assert!(out.contains("the point 0 is RIGHT"), "{out}");
    sizes.insert("option: statement answer, beside the companion".into(), h.measured(&out));
}

/// The bytes of the payload of the transaction written in `dir` (its `*-tx.json`), where there is one.
fn payload_in(dir: &str) -> u64 {
    fn find(v: &Value) -> Option<u64> {
        match v {
            Value::Object(m) => {
                if let Some(p) = m.get("payload") {
                    return Some(match p {
                        Value::String(h) => h.len() as u64 / 2,
                        Value::Array(a) => a.len() as u64,
                        _ => 0,
                    });
                }
                m.values().find_map(find)
            }
            Value::Array(a) => a.iter().find_map(find),
            _ => None,
        }
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return 0 };
    rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.to_string_lossy().ends_with("-tx.json")).filter_map(|p| find(&read(&p.display().to_string()))).max().unwrap_or(0)
}

/// The bytes and the compute mass the command line says of the transaction it built.
fn size(out: &str) -> (u64, u64) {
    let line = out.lines().find(|l| l.contains("compute mass") && l.contains("bytes")).unwrap_or_else(|| panic!("no size said: {out}"));
    let after = |word: &str| -> u64 {
        let rest = &line[line.find(word).unwrap_or_else(|| panic!("{word}: {line}")) + word.len()..];
        rest.split_whitespace().next().unwrap().replace(',', "").parse().unwrap()
    };
    (after("bytes"), after("compute mass"))
}

struct H {
    dir: PathBuf,
    n: usize,
    /// The folder the last transaction built was written in.
    last: String,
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
        let dir = std::env::temp_dir().join(format!("kpf-size-v23-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        H { dir, n: 0, last: String::new() }
    }
    fn p(&self, name: &str) -> String {
        self.dir.join(name).display().to_string()
    }
    fn ok(&self, args: &[&str]) -> String {
        let o = Command::new(env!("CARGO_BIN_EXE_kpf")).args(args).output().expect("run kpf");
        let (out, err) = (String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned());
        assert!(o.status.success(), "kpf {args:?} failed:\n{err}\n{out}");
        out
    }
    fn key(&self, name: &str) -> String {
        let path = self.p(&format!("{name}.key.json"));
        self.ok(&["key", "create", "--out", &path]);
        path
    }
    fn market(&mut self, days: bool) -> String {
        let funder = self.p("funder.key.json");
        let committee = self.p("committee.json");
        let mut args = vec!["committee", "create"];
        if days {
            args.push("--days");
        }
        args.extend(["--daa", "30000", "--out", &committee]);
        self.build(&funder, &args);
        let feed = self.p("feed.txt");
        std::fs::write(&feed, FEED).unwrap();
        let market = self.p("market.json");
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
        let txid = format!("{:064x}", 0x5123_0000u64 + self.n as u64);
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
        self.last = format!("{out}/dry-run");
        (self.last.clone(), stdout)
    }
    /// The bytes, the compute mass and the payload's bytes of the transaction last built.
    fn measured(&self, out: &str) -> (u64, u64, u64) {
        let (bytes, mass) = size(out);
        (bytes, mass, payload_in(&self.last))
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
