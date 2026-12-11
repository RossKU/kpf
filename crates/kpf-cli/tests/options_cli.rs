//! Options at the command line, step O0 (docs/DESIGN-OPTIONS.md, "As built, O0"), offline: a series' file written, shown
//! and checked; a market's hour and days; what the tool refuses. No order of a series is placed (O1).

use std::path::PathBuf;
use std::process::Command;

use kpf_protocol::options::{self, Series, DAY_DAA, HOUR_DAA};
use serde_json::{json, Value};

/// A series of a market: written by `series create --next-day`, its day the market's first at or after the DAA given,
/// at its hour; shown; checked against its market; its bytes, hash and payload what the model says; a series whose day
/// is off its hour, whose kind is neither, whose strike is at the limit, or whose file was changed, refused.
#[test]
fn a_series_file_is_written_shown_and_checked() {
    let h = H::new("series");
    let market = h.market();
    let id = h.market_id(&market);
    let hour = options::market_hour(&id);
    let out = h.p("s.json");
    let said = h.ok(&["series", "create", "--market", &market, "--kind", "call", "--strike", "10", "--next-day", "50000000", "--out", &out]);
    assert!(said.contains("a call of the market") && said.contains(&format!("its hour {hour}")) && said.contains("strike 10 KAS a unit"), "{said}");
    assert!(said.contains("THE COMMITTEE:") && said.contains("this market's committee WRITES NONE") && said.contains("No order of a series is placed by this build"), "{said}");
    let v = read(&out);
    let day = v["day"].as_i64().unwrap();
    assert_eq!(day, options::next_day_of(&id, 50_000_000, DAY_DAA));
    assert_eq!(day % DAY_DAA, HOUR_DAA * hour);
    let x = Series::from_bytes(&kpf_protocol::error::from_hex(v["series"].as_str().unwrap()).unwrap()).unwrap();
    assert_eq!((x.code, x.strike, x.day, x.terms.market), (3, 1_000_000_000, day, id));
    assert_eq!(v["hash"], json!(kpf_protocol::error::to_hex(&x.hash())));
    assert_eq!(v["payload"], json!(kpf_protocol::error::to_hex(&x.payload())));
    assert_eq!((v["format"].clone(), v["type"].clone(), v["hour"].clone()), (json!("kpf-series-1"), json!("call"), json!(hour)));
    let shown = h.ok(&["series", "show", "--series", &out]);
    assert!(shown.contains(&format!("day DAA {day}")) && shown.contains("228 bytes"), "{shown}");
    let checked = h.ok(&["series", "check", "--series", &out, "--market", &market]);
    assert!(checked.contains("OK: the file's 228 bytes are a series") && checked.contains("OK: its terms are the market's"), "{checked}");
    // (A put by --day, of the same day.)
    let put = h.p("p.json");
    let d = day.to_string();
    h.ok(&["series", "create", "--market", &market, "--kind", "put", "--strike", "9.5", "--day", &d, "--dispute-period", "2000", "--out", &put]);
    assert_eq!(read(&put)["code"], json!(5));
    let checked = h.ok(&["series", "check", "--series", &put, "--market", &market]);
    assert!(checked.contains("OK: its terms are the market's"), "held at the series' own dispute period: {checked}");
    // Refused.
    let off = (day + 100).to_string();
    assert!(h.fail(&["series", "create", "--market", &market, "--kind", "call", "--strike", "10", "--day", &off, "--out", &h.p("x.json")]).contains("REFUSED: the day is a grid time at its market's hour"));
    assert!(h.fail(&["series", "create", "--market", &market, "--kind", "cap", "--strike", "10", "--day", &d]).contains("--kind is call or put"));
    assert!(h.fail(&["series", "create", "--market", &market, "--kind", "call", "--strike", "1000000", "--day", &d]).contains("REFUSED: the strike"));
    assert!(h.fail(&["series", "create", "--market", &market, "--kind", "call", "--strike", "10"]).contains("--day DAA"));
    let mut w = read(&out);
    w["strike"] = json!(1);
    let bad = h.p("bad.json");
    std::fs::write(&bad, serde_json::to_string_pretty(&w).unwrap()).unwrap();
    assert!(h.fail(&["series", "show", "--series", &bad]).contains("its `strike` is not what its 228 bytes say"));
    // (Another market's file: its terms are not the series'.)
    let other = h.market_of("other", "kpf feed definition v1\nquantity: another underlying\nunit: KAS per whole unit\nsources: one\ntime: t0\nsessions: always open\n");
    assert!(h.fail(&["series", "check", "--series", &out, "--market", &other]).contains("REFUSED: the series' terms are not those of the market"));
}

/// `series days`: the market's hour and its next days, from a DAA; a shorter day of a measurement (a multiple of 2,400)
/// said as one; any other length refused.
#[test]
fn a_markets_days() {
    let h = H::new("days");
    let market = h.market();
    let id = h.market_id(&market);
    let out = h.ok(&["series", "days", "--market", &market, "--from", "1000000", "--count", "3"]);
    let days: Vec<i64> = out.lines().filter_map(|l| l.strip_prefix("day ")).map(|d| d.parse().unwrap()).collect();
    assert_eq!(days, options::days_between(&id, 1_000_000, 1_000_000 + 3 * DAY_DAA - 1, DAY_DAA));
    assert!(out.contains(&format!("its hour {} of 24", options::market_hour(&id))), "{out}");
    let out = h.ok(&["series", "days", "--market", &market, "--from", "0", "--count", "2", "--day-daa", "7200"]);
    assert!(out.contains("A SHORTER DAY of a measurement"), "{out}");
    let off = options::day_offset(&id, 7_200);
    assert!(out.contains(&format!("day {off}\n")) && out.contains(&format!("day {}\n", off + 7_200)), "{out}");
    assert!(h.fail(&["series", "days", "--market", &market, "--from", "0", "--day-daa", "3000"]).contains("a multiple of 2400"));
    assert!(h.fail(&["series", "days", "--market", &market]).contains("--from DAA, or --node URL"));
}

/// Step O1, the committee (docs/DESIGN-OPTIONS.md 2.8): a committee that writes day tables (`committee create --days`,
/// its exit thirty days and two epochs), three members, a roll whose window holds the market's day writing its day table,
/// the members' signatures of the day, the day note written (`day write`) and shown, the table retired thirty days after
/// its day. Refused: a day committee whose exit is too short, a day off the market's hour, signatures below the quorum,
/// a market of a committee that writes no day tables.
#[test]
fn a_committee_that_writes_day_tables() {
    let h = H::new("daycommittee");
    let funder = h.p("funder.key.json");
    h.ok(&["key", "create", "--out", &funder]);
    let members: Vec<String> = (0..3).map(|i| {
        let k = h.p(&format!("member{i}.key.json"));
        h.ok(&["key", "create", "--out", &k]);
        k
    }).collect();
    let n = std::cell::Cell::new(0u64);
    let fund = || {
        n.set(n.get() + 1);
        let f = h.p(&format!("fund{}.json", n.get()));
        std::fs::write(&f, serde_json::to_string(&json!([{ "txid": format!("{:064x}", 0x7d_0000u64 + n.get()), "index": 0, "amount": 100_000u64 * 100_000_000, "daa": 0 }])).unwrap()).unwrap();
        f
    };
    // The out-dir of a dry run, and the object of a kind in it (its DAA written in).
    let built = |args: &[&str]| -> String {
        let out = h.p(&format!("out{}", n.get() + 1));
        let f = fund();
        let mut a = args.to_vec();
        a.extend(["--funder", &funder, "--funding", &f, "--out-dir", &out]);
        let said = h.ok(&a);
        assert!(said.contains("not submitted"), "{said}");
        format!("{out}/dry-run")
    };
    let obj = |dir: &str, kind: &str, daa: u64| -> String {
        let want = format!("-{}.json", kind.replace(' ', "-"));
        let f = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).find(|p| p.to_string_lossy().ends_with(&want)).unwrap_or_else(|| panic!("no {kind} in {dir}"));
        let mut v = read(&f.display().to_string());
        v["daa"] = json!(daa);
        std::fs::write(&f, serde_json::to_string_pretty(&v).unwrap()).unwrap();
        f.display().to_string()
    };
    let f0 = fund();
    assert!(h.fail(&["committee", "create", "--days", "--unbonding-daa", "72000", "--daa", "33000", "--funder", &funder, "--funding", &f0]).contains("REFUSED: --days with --unbonding-daa 72000"));
    let genesis = h.p("committee.json");
    let d = built(&["committee", "create", "--days", "--daa", "33000", "--out", &genesis]);
    assert_eq!(read(&genesis)["params"]["days"], json!(true));
    assert_eq!(read(&genesis)["params"]["exitDaa"], json!(25_926_000));
    let mut committee = obj(&d, "committee", 33_000);
    for (i, kas) in [(0usize, "30"), (1, "22"), (2, "15")] {
        let d = built(&["member", "join", "--committee", &committee, "--genesis", &genesis, "--member", &i.to_string(), "--amount", kas, "--owner", &members[i]]);
        committee = obj(&d, "committee", 33_100 + i as u64);
    }
    // A market of it, and its first day after 33,000: the first roll to the epoch after that day reaches back to it.
    let feed = h.p("feed.txt");
    std::fs::write(&feed, FEED).unwrap();
    let market = h.p("market.json");
    h.ok(&["market", "create", "--committee", &genesis, "--feed", &feed, "--out", &market]);
    let id = h.market_id(&market);
    let day = options::next_day_of(&id, 33_000, DAY_DAA);
    let steps = ((day - 33_000) / 3_000 + 1).to_string();
    let roll_at = (day + 3_000).to_string();
    let d = built(&["committee", "roll", "--committee", &committee, "--steps", &steps, "--daa", &roll_at]);

    let table = obj(&d, "day table", day as u64 + 3_000);
    assert_eq!(read(&table)["kind"], json!("day table"));
    // The members sign the day; the note is written from their signatures.
    let mut sigs = vec![];
    for (i, k) in members.iter().enumerate() {
        let f = h.p(&format!("sp{i}.json"));
        h.ok(&["price", "sign", "--market", &market, "--t0", &day.to_string(), "--price", if i == 2 { "10.005" } else { "10" }, "--key", k, "--out", &f]);
        sigs.push(f);
    }
    let ds = day.to_string();
    let mut args = vec!["day", "write", "--market", &market, "--day", &ds, "--day-table", &table];
    for s in &sigs {
        args.extend(["--signed-price", s.as_str()]);
    }
    let d2 = built(&args);
    let note = obj(&d2, "day note", day as u64 + 3_100);
    let v = read(&note);
    assert_eq!((v["dayNote"]["day"].clone(), v["dayNote"]["lo"].clone(), v["dayNote"]["hi"].clone()), (json!(day), json!(1_000_000_000), json!(1_000_500_000)));
    let shown = h.ok(&["day", "show", "--day-note", &note]);
    assert!(shown.contains("OK: the fields are those whose hash the note's script carries"), "{shown}");
    // A file whose fields were changed is refused.
    let mut w = v.clone();
    w["dayNote"]["price"] = json!(2_000_000_000i64);
    let bad = h.p("bad-note.json");
    std::fs::write(&bad, serde_json::to_string_pretty(&w).unwrap()).unwrap();
    assert!(h.fail(&["day", "show", "--day-note", &bad]).contains("its fields are not those whose hash"));
    // Refused: a day off the market's hour; two members below the quorum.
    let off = (day + 36_000).to_string();
    let f = fund();
    assert!(h.fail(&["day", "write", "--market", &market, "--day", &off, "--day-table", &table, "--signed-price", &sigs[0], "--funder", &funder, "--funding", &f]).contains("is not a day of the market's hour"));
    assert!(h.fail(&["day", "write", "--market", &market, "--day", &ds, "--day-table", &table, "--signed-price", &sigs[1], "--signed-price", &sigs[2], "--funder", &funder, "--funding", &f]).contains("no price of the day"));
    // The table retired thirty days after its day, to its roller.
    let d3 = built(&["day", "retire", "--day-table", &table]);
    let _ = d3;
    // A series' order: refused while an option position cannot be ended (docs/DESIGN-OPTIONS.md, "As built, O1").
    let sf = h.p("series.json");
    h.ok(&["series", "create", "--market", &market, "--kind", "call", "--strike", "10", "--day", &ds, "--out", &sf]);
    assert!(h.fail(&["order", "place", "--series", &sf, "--market", &market, "--direction", "long", "--units", "1", "--price", "0.5", "--margin", "1"]).contains("REFUSED: an order of a series is not placed by this build"));
    // A market of a committee that writes no day tables.
    let og = h.p("old-committee.json");
    built(&["committee", "create", "--daa", "30000", "--out", &og]);
    let old = h.p("old.market.json");
    h.ok(&["market", "create", "--committee", &og, "--feed", &feed, "--out", &old]);
    assert!(h.fail(&["day", "write", "--market", &old, "--day", &ds, "--day-table", &table, "--signed-price", &sigs[0], "--funder", &funder, "--funding", &f]).contains("writes no day tables"));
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
    /// A committee (offline, its genesis) and a market of it.
    fn market(&self) -> String {
        self.market_of("m", FEED)
    }
    fn market_of(&self, name: &str, feed: &str) -> String {
        let genesis = self.p("committee.json");
        if !std::path::Path::new(&genesis).exists() {
            let funder = self.p("funder.key.json");
            self.ok(&["key", "create", "--out", &funder]);
            let fund = self.p("funding.json");
            std::fs::write(&fund, serde_json::to_string(&json!([{ "txid": format!("{:064x}", 0x6b_0001u64), "index": 0, "amount": 100_000u64 * 100_000_000, "daa": 0 }])).unwrap()).unwrap();
            self.ok(&["committee", "create", "--daa", "30000", "--out", &genesis, "--funder", &funder, "--funding", &fund, "--out-dir", &self.p("out")]);
        }
        let f = self.p(&format!("{name}.feed.txt"));
        std::fs::write(&f, feed).unwrap();
        let m = self.p(&format!("{name}.market.json"));
        self.ok(&["market", "create", "--committee", &genesis, "--feed", &f, "--out", &m]);
        m
    }
    fn market_id(&self, market: &str) -> [u8; 32] {
        kpf_protocol::error::hex32(read(market)["id"].as_str().unwrap()).unwrap()
    }
}

const FEED: &str = "kpf feed definition v1\nquantity: example underlying\nunit: KAS per whole unit\nsources: median of three named public sources\ntime: the price at the DAA score t0, mapped to the accepting block's timestamp\nsessions: always open\n";
