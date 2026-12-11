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
    assert!(said.contains("THE COMMITTEE:") && said.contains("no order of a series is placed before O1"), "{said}");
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
