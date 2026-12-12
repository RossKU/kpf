//! Options, step O2 at the command line (docs/DESIGN-OPTIONS.md 3.4, "As built, O2"), offline: the covered call. A
//! committee that writes day tables, a market of it and a library of the live forms (78 scripts). P writes Q 10 calls at
//! 11 (x 0.5) and is long 10 futures at 10 against Q; `position merge` makes the two one position of options (P side A,
//! long and writing the call); P withdraws at 10 all above its floor W (19.25 KAS of 25), disputed at point 0 by Q and
//! answered RIGHT by the end of several legs beside its companion. Refused: a futures position of a committee that writes
//! no day tables beside the options (decision 57); a part of a leg the position does not hold.

use std::path::PathBuf;
use std::process::Command;

use serde_json::{json, Value};

#[test]
fn a_covered_call_merged_and_withdrawn() {
    let h = H::new("o2merge");
    let key = |n: &str| {
        let k = h.p(&format!("{n}.key.json"));
        h.ok(&["key", "create", "--out", &k]);
        k
    };
    let (funder, p, q) = (key("funder"), key("p"), key("q"));
    let n = std::cell::Cell::new(0u64);
    let built = |who: &str, args: &[&str]| -> (String, String) {
        n.set(n.get() + 1);
        let f = h.p(&format!("fund{}.json", n.get()));
        std::fs::write(&f, serde_json::to_string(&json!([{ "txid": format!("{:064x}", 0xa2_0000u64 + n.get()), "index": 0, "amount": 100_000u64 * 100_000_000, "daa": 0 }])).unwrap()).unwrap();
        let out = h.p(&format!("out{}", n.get()));
        let mut v = args.to_vec();
        v.extend(["--funder", who, "--funding", &f, "--out-dir", &out]);
        let said = h.ok(&v);
        assert!(said.contains("not submitted"), "{said}");
        (format!("{out}/dry-run"), said)
    };
    let obj = |dir: &str, kind: &str, daa: u64| -> String {
        let want = format!("-{}.json", kind.replace(' ', "-"));
        let f = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).find(|p| p.to_string_lossy().ends_with(&want)).unwrap_or_else(|| panic!("no {kind} in {dir}"));
        let mut v = read(&f.display().to_string());
        v["daa"] = json!(daa);
        std::fs::write(&f, serde_json::to_string_pretty(&v).unwrap()).unwrap();
        f.display().to_string()
    };
    // A committee that writes day tables, a market of it, and a library of the live forms with its registry.
    let genesis = h.p("committee.json");
    built(&funder, &["committee", "create", "--days", "--daa", "30000", "--out", &genesis]);
    let feed = h.p("feed.txt");
    std::fs::write(&feed, FEED).unwrap();
    let market = h.p("market.json");
    h.ok(&["market", "create", "--committee", &genesis, "--feed", &feed, "--out", &market]);
    let (lib, said) = built(&funder, &["library", "create", "--form", "bilateral", "--anchors", "6", "--no-copies"]);
    assert!(said.contains("78 scripts") && said.contains("KpfBiRiskOptionLegs"), "{said}");
    let registry: String = said.lines().filter_map(|l| l.strip_prefix("written: ")).filter(|f| f.ends_with("-tx.json")).nth(1).unwrap().to_string();
    let mut anchors: Vec<String> = std::fs::read_dir(&lib).unwrap().map(|e| e.unwrap().path().display().to_string()).filter(|p| p.ends_with("-bilateral-anchor.json")).collect();
    anchors.sort();
    for f in &anchors {
        let mut v = read(f);
        v["daa"] = json!(30_050);
        std::fs::write(f, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    }
    let script = |name: &str| obj(&lib, &format!("script-{name}"), 30_050);
    // The call: Q holds it, P writes it.
    let sf = h.p("series.json");
    h.ok(&["series", "create", "--market", &market, "--kind", "call", "--strike", "11", "--next-day", "40000", "--out", &sf]);
    let day = read(&sf)["day"].as_i64().unwrap();
    let last = (day - 2_500).to_string();
    let place = script("KpfOrderPlace");
    let (d, _) = built(&q, &["order", "place", "--series", &sf, "--market", &market, "--direction", "long", "--units", "10", "--price", "0.5", "--margin", "5.2", "--expiry", &last, "--anchor", &anchors[0], "--registry", &registry, "--script", &place]);
    let long = obj(&d, "series order", 30_100);
    let (d, _) = built(&p, &["order", "place", "--series", &sf, "--market", &market, "--direction", "short", "--units", "10", "--price", "0.5", "--margin", "10", "--expiry", &last, "--anchor", &anchors[1], "--registry", &registry, "--script", &place]);
    let short = obj(&d, "series order", 30_110);
    let (d, _) = built(&funder, &["order", "match", "--series", &sf, "--long", &long, "--short", &short, "--script", &script("KpfOrderMatchOption")]);
    let opt = obj(&d, "option position", 30_200);
    // The futures: P long 10 at 10 against Q, 10 KAS each.
    let (d, _) = built(&p, &["order", "place", "--direction", "long", "--market", &market, "--units", "10", "--price", "10", "--margin", "10", "--dispute-period", "600", "--anchor", &anchors[2], "--registry", &registry, "--script", &place]);
    let flong = obj(&d, "bilateral-order", 30_300);
    let (d, _) = built(&q, &["order", "place", "--direction", "short", "--market", &market, "--units", "10", "--price", "10", "--margin", "10", "--dispute-period", "600", "--anchor", &anchors[3], "--registry", &registry, "--script", &place]);
    let fshort = obj(&d, "bilateral-order", 30_310);
    let (d, _) = built(&funder, &["order", "match", "--long", &flong, "--short", &fshort, "--script", &script("KpfOrderMatch"), "--daa", "30350"]);
    let fut = obj(&d, "bilateral-position", 30_400);
    // The merge, by nobody: one position of options of two legs, P side A.
    let (d, said) = built(&funder, &["position", "merge", "--position", &fut, "--with", &opt, "--script", &script("KpfBiMergeOption")]);
    assert!(said.contains("one position of options of 2 legs") && said.contains("futures of 10 units, side A long at 10 KAS") && said.contains("a call of 10 units at K 11 KAS held by side B") && said.contains("A 25 KAS, B 10.2 KAS") && said.contains("summed") && said.contains("signed by nobody"), "{said}");
    let one = obj(&d, "option position", 31_000);
    let shown = h.ok(&["show", "--object", &one, "--price", "10", "--t0", "31000"]);
    assert!(shown.contains("leg: futures of 10 units, side A long") && shown.contains("leg: a call of 10 units at K 11 KAS") && shown.contains("side A: due 25 KAS") && shown.contains("withdraws 19.25 KAS at most"), "{shown}");
    // P withdraws at 10 all above its floor W (5.75 of N_s 115); Q disputes point 0; the end of several legs answers RIGHT.
    let state = script("KpfBiStateOption");
    let (d, said) = built(&funder, &["position", "withdraw", "--position", &one, "--side", "a", "--price", "10", "--t0", "31000", "--key", &p, "--script", &state]);
    assert!(said.contains("side A withdraws 19.25 KAS at 10 KAS"), "{said}");
    let stmt = obj(&d, "option statement", 31_010);
    let (d, _) = built(&funder, &["statement", "dispute", "--statement", &stmt, "--point", "0", "--key", &q, "--script", &script("KpfStmtDisputePoint")]);
    let disputed = obj(&d, "disputed option statement", 31_020);
    let (_, said) = built(&funder, &["statement", "answer", "--statement", &disputed, "--script", &script("KpfBiAnswerWithdrawOptionLegs"), "--risk-script", &script("KpfBiRiskOptionLegs")]);
    assert!(said.contains("the point 0 is RIGHT"), "{said}");
    // A part of a leg the position does not hold: refused.
    let f = h.p("fund-x.json");
    std::fs::write(&f, serde_json::to_string(&json!([{ "txid": format!("{:064x}", 0xa3_0001u64), "index": 0, "amount": 100_000u64 * 100_000_000, "daa": 0 }])).unwrap()).unwrap();
    assert!(h.fail(&["position", "withdraw", "--position", &one, "--side", "a", "--price", "10", "--t0", "31000", "--units", "1", "--leg", "3", "--key", &p, "--script", &state, "--funder", &funder, "--funding", &f]).contains("--leg is 1 to 2"));
    // A futures position of a committee that writes no day tables, beside the options: refused (decision 57).
    let og = h.p("old-committee.json");
    built(&funder, &["committee", "create", "--daa", "30000", "--out", &og]);
    let old = h.p("old.market.json");
    h.ok(&["market", "create", "--committee", &og, "--feed", &feed, "--out", &old]);
    let (d, _) = built(&p, &["order", "place", "--direction", "long", "--market", &old, "--units", "10", "--price", "10", "--margin", "10", "--dispute-period", "600", "--anchor", &anchors[4], "--registry", &registry, "--script", &place]);
    let olong = obj(&d, "bilateral-order", 30_500);
    let (d, _) = built(&q, &["order", "place", "--direction", "short", "--market", &old, "--units", "10", "--price", "10", "--margin", "10", "--dispute-period", "600", "--anchor", &anchors[5], "--registry", &registry, "--script", &place]);
    let oshort = obj(&d, "bilateral-order", 30_510);
    let (d, _) = built(&funder, &["order", "match", "--long", &olong, "--short", &oshort, "--script", &script("KpfOrderMatch"), "--daa", "30550"]);
    let ofut = obj(&d, "bilateral-position", 30_600);
    assert!(h.fail(&["position", "merge", "--position", &ofut, "--with", &opt, "--script", &script("KpfBiMergeOption"), "--funder", &funder, "--funding", &f]).contains("REFUSED: a futures leg of the committee"));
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
        let dir = std::env::temp_dir().join(format!("kpf-options-cli-{tag}-{}", std::process::id()));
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
