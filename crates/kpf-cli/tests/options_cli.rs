//! Options at the command line, step O0 (docs/DESIGN-OPTIONS.md, "As built, O0"), offline: a series' file written, shown
//! and checked; a market's hour and days; what the tool refuses. Step O1: the committee that writes day tables, and an
//! option from its orders to its day.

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
    assert!(said.contains("THE COMMITTEE:") && said.contains("this market's committee WRITES NONE") && said.contains("An order of a series is placed by `order place --series`"), "{said}");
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
    // A series' order with no expiry: refused (docs/DESIGN-OPTIONS.md 2.2).
    let sf = h.p("series.json");
    h.ok(&["series", "create", "--market", &market, "--kind", "call", "--strike", "10", "--day", &ds, "--out", &sf]);
    assert!(h.fail(&["order", "place", "--lib-unchecked", "--series", &sf, "--market", &market, "--direction", "long", "--units", "1", "--price", "0.5", "--margin", "1"]).contains("expires before its day less a statement's life"));
    // A market of a committee that writes no day tables.
    let og = h.p("old-committee.json");
    built(&["committee", "create", "--daa", "30000", "--out", &og]);
    let old = h.p("old.market.json");
    h.ok(&["market", "create", "--committee", &og, "--feed", &feed, "--out", &old]);
    assert!(h.fail(&["day", "write", "--market", &old, "--day", &ds, "--day-table", &table, "--signed-price", &sigs[0], "--funder", &funder, "--funding", &f]).contains("writes no day tables"));
}

/// Step O1 at the command line (docs/DESIGN-OPTIONS.md, "As built, O1"), offline: a library of the live forms (74
/// scripts), a series of a market of a committee that writes day tables, the holder's order and the writer's
/// (`order place --series`), the book (`book --series`), their match (`order match --series`): P183-O, A at 0.2 and B
/// at 15. B withdraws at 9 the most above its floor (9.75 KAS), the statement disputed at point 0 and answered RIGHT
/// beside the companion; at the day A closes at 11 (A 10.2, B 5), applied. Refused: a close before the day, a series'
/// order with no expiry or one past the day less a statement's life, a series of a market whose committee writes no day
/// tables. After live run 44: the writer's order held to its line at a price given (refused at 11.1, sent with --force,
/// standing at 11, a WARNING with none), the writer's order cancelled by its key (of a file that keeps no series, with
/// --series) and refunded from its expiry, and --next-grid of an option position refused offline.
#[test]
fn an_option_from_its_order_to_its_day() {
    let h = H::new("o1life");
    let key = |n: &str| {
        let k = h.p(&format!("{n}.key.json"));
        h.ok(&["key", "create", "--out", &k]);
        k
    };
    let (funder, a, b) = (key("funder"), key("a"), key("b"));
    let n = std::cell::Cell::new(0u64);
    let built = |who: &str, args: &[&str]| -> (String, String) {
        n.set(n.get() + 1);
        let f = h.p(&format!("fund{}.json", n.get()));
        std::fs::write(&f, serde_json::to_string(&json!([{ "txid": format!("{:064x}", 0x9e_0000u64 + n.get()), "index": 0, "amount": 100_000u64 * 100_000_000, "daa": 0 }])).unwrap()).unwrap();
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
    // A committee that writes day tables, a market of it, and a library of the live forms with its registry.
    let genesis = h.p("committee.json");
    built(&funder, &["committee", "create", "--days", "--daa", "30000", "--out", &genesis]);
    let feed = h.p("feed.txt");
    std::fs::write(&feed, FEED).unwrap();
    let market = h.p("market.json");
    h.ok(&["market", "create", "--committee", &genesis, "--feed", &feed, "--out", &market]);
    let (lib, said) = built(&funder, &["library", "create", "--form", "bilateral", "--anchors", "4", "--no-copies"]);
    assert!(said.contains("132 scripts") && said.contains("13 KAS a copy") && said.contains("KpfBiRiskOption"), "{said}");
    let registry: String = said.lines().filter_map(|l| l.strip_prefix("written: ")).filter(|f| f.ends_with("-tx.json")).nth(1).unwrap().to_string();
    let mut anchors: Vec<String> = std::fs::read_dir(&lib).unwrap().map(|e| e.unwrap().path().display().to_string()).filter(|p| p.ends_with("-bilateral-anchor.json")).collect();
    anchors.sort();
    for f in &anchors {
        let mut v = read(f);
        v["daa"] = json!(30_050);
        std::fs::write(f, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    }
    let script = |name: &str| obj(&lib, &format!("script-{name}"), 30_050);
    // The series: a call at 10, its day the market's first after 40,000.
    let sf = h.p("series.json");
    h.ok(&["series", "create", "--market", &market, "--kind", "call", "--strike", "10", "--next-day", "40000", "--out", &sf]);
    let day = read(&sf)["day"].as_i64().unwrap();
    let last = (day - 2_500).to_string();
    // Refused: no expiry, one past the day less a statement's life.
    let fund = h.p("fund-x.json");
    std::fs::write(&fund, serde_json::to_string(&json!([{ "txid": format!("{:064x}", 0x9f_0001u64), "index": 0, "amount": 100_000u64 * 100_000_000, "daa": 0 }])).unwrap()).unwrap();
    let place = script("KpfOrderPlace");
    let late = (day - 2_400).to_string();
    for (exp, why) in [(None, "expires before its day less a statement's life"), (Some(late.as_str()), "expires before its day less a statement's life")] {
        let mut v = vec!["order", "place", "--lib-unchecked", "--series", &sf, "--market", &market, "--direction", "long", "--units", "10", "--price", "0.5", "--margin", "5.2", "--anchor", &anchors[0], "--registry", &registry, "--script", &place, "--funder", &a, "--funding", &fund];
        if let Some(x) = exp {
            v.extend(["--expiry", x]);
        }
        assert!(h.fail(&v).contains(why));
    }
    // The holder's order and the writer's.
    let (d, said) = built(&a, &["order", "place", "--lib-unchecked", "--series", &sf, "--market", &market, "--direction", "long", "--units", "10", "--price", "0.5", "--margin", "5.2", "--expiry", &last, "--anchor", &anchors[0], "--registry", &registry, "--script", &place]);
    assert!(said.contains("its premium, 5 KAS") && said.contains("1500 bp of N_s"), "{said}");
    let long = obj(&d, "series order", 30_100);
    let place = obj(&d, "script-KpfOrderPlace", 30_100);
    // (Live run 44, its first finding: the writer's order held to its line R at a price of the market given to it. At
    // 11.1 its margin of 10 and its premium of 5, less the 11 the call is worth exercised there, stand at 4 below R of
    // 4.995 and a sompi: refused, the least margin said; --force sends it; at the feed's 11 it stands; with no price, a
    // WARNING.)
    let pf = h.p("price.txt");
    std::fs::write(&pf, "11.1\n").unwrap();
    let writer = |more: &[&str]| -> Vec<String> {
        let mut v: Vec<String> = ["order", "place", "--lib-unchecked", "--series", &sf, "--market", &market, "--direction", "short", "--units", "10", "--price", "0.5", "--margin", "10", "--expiry", &last, "--anchor", &anchors[1], "--registry", &registry, "--script", &place].iter().map(|s| s.to_string()).collect();
        v.extend(more.iter().map(|s| s.to_string()));
        v
    };
    let fund_w = h.p("fund-w.json");
    std::fs::write(&fund_w, serde_json::to_string(&json!([{ "txid": format!("{:064x}", 0x9f_0004u64), "index": 0, "amount": 100_000u64 * 100_000_000, "daa": 0 }])).unwrap()).unwrap();
    let v = writer(&["--price-file", &pf, "--funder", &b, "--funding", &fund_w]);
    let said = h.fail(&v.iter().map(String::as_str).collect::<Vec<_>>());
    assert!(said.contains("REFUSED: the writer would stand below its line at once") && said.contains("at 11.1 KAS (the price of") && said.contains("the writer's due is 4 KAS") && said.contains("R of 4.99500001 KAS at the liquidation's rate") && said.contains("the least margin that stands at that price is 10.99500001 KAS") && said.contains("--force sends it"), "{said}");
    let v = writer(&["--price-file", &pf, "--force"]);
    let (_, said) = built(&b, &v.iter().map(String::as_str).collect::<Vec<_>>());
    assert!(said.contains("WARNING: the writer would stand below its line at once") && said.contains("(--force)"), "{said}");
    let log = h.p("oracle.jsonl");
    std::fs::write(&log, "{\"tick\": 30900, \"t\": 1, \"p\": 12}\n{\"tick\": 31000, \"t\": 2, \"p\": 11}\n").unwrap();
    let v = writer(&["--feed-log", &log]);
    let (_, said) = built(&b, &v.iter().map(String::as_str).collect::<Vec<_>>());
    assert!(said.contains("the writer is held to R: at 11 KAS (the feed's newest reading, of DAA 31000) the writer's due is 5 KAS"), "{said}");
    let (d, said) = built(&b, &["order", "place", "--lib-unchecked", "--series", &sf, "--market", &market, "--direction", "short", "--units", "10", "--price", "0.5", "--margin", "10", "--expiry", &last, "--anchor", &anchors[1], "--registry", &registry, "--script", &place]);
    assert!(said.contains("WARNING: the writer's margin is not held to R"), "{said}");
    let short = obj(&d, "series order", 30_200);
    // (Its eighth finding: an order of a series taken back by its owner's key; refunded by anyone from its expiry; of a
    // file that keeps no series, with --series.)
    let (_, said) = built(&b, &["order", "cancel", "--order", &short, "--market", &market, "--script", &script("KpfOrderCancel")]);
    assert!(said.contains("an order of the book of the call at 10 KAS") && said.contains("selling (the writer's) 10 units at 0.5 KAS") && said.contains("back to its owner"), "{said}");
    let bare = h.p("bare-order.json");
    let mut v = read(&short);
    v.as_object_mut().unwrap().remove("series");
    std::fs::write(&bare, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    let (_, said) = built(&b, &["order", "cancel", "--order", &bare, "--series", &sf, "--script", &script("KpfOrderCancel")]);
    assert!(said.contains("back to its owner"), "{said}");
    let late_coin = h.p("fund-late.json");
    std::fs::write(&late_coin, serde_json::to_string(&json!([{ "txid": format!("{:064x}", 0x9f_0005u64), "index": 0, "amount": 100_000u64 * 100_000_000, "daa": day - 2_500 }])).unwrap()).unwrap();
    let out = h.p("out-refund");
    let said = h.ok(&["order", "refund", "--order", &short, "--script", &script("KpfOrderCancel"), "--funder", &funder, "--funding", &late_coin, "--out-dir", &out]);
    assert!(said.contains("its owner is paid") && said.contains("not submitted"), "{said}");
    let book = h.p("book");
    std::fs::create_dir_all(&book).unwrap();
    for f in [&long, &short] {
        std::fs::copy(f, format!("{book}/{}", std::path::Path::new(f).file_name().unwrap().to_string_lossy())).unwrap();
    }
    let shown = h.ok(&["book", "--series", &sf, "--dir", &book]);
    assert!(shown.contains("1 buying (holders), 1 selling (writers)") && shown.contains("sell 10 units at 0.5 KAS"), "{shown}");
    let (d, said) = built(&funder, &["order", "match", "--series", &sf, "--long", &long, "--short", &short, "--script", &script("KpfOrderMatchOption")]);
    assert!(said.contains("5 KAS moves to the writer's margin") && said.contains("A (the holder) 0.2 KAS, B (the writer) 15 KAS") && said.contains("the base of every bond 15 KAS (3 KAS a statement)"), "{said}");
    let pos = obj(&d, "option position", 30_600);
    let shown = h.ok(&["show", "--object", &pos, "--price", "9", "--t0", "31000"]);
    assert!(shown.contains("a call of 10 units at K 10 KAS") && shown.contains("side B: due 15 KAS") && shown.contains("withdraws 9.75 KAS at most"), "{shown}");
    // (Live run 44, its seventh finding: --next-grid in place of --t0, the time chosen from the node's DAA score. Refused
    // without a node, with a feed's log, beside --t0, and of a command that makes no statement; none of them connects.)
    let ng = |v: &[&str]| h.fail(v);
    assert!(ng(&["position", "close", "--position", &pos, "--side", "a", "--price", "11", "--next-grid", "--key", &a]).contains("REFUSED: --next-grid reads the node's DAA score and sends over its connection: give --node URL"));
    assert!(ng(&["position", "close", "--position", &pos, "--side", "a", "--price", "11", "--next-grid", "oracle.jsonl", "--node", "ws://127.0.0.1:9"]).contains("REFUSED: --next-grid of an option position takes no feed's log"));
    assert!(ng(&["position", "liquidate", "--position", &pos, "--side", "b", "--price", "11", "--next-grid", "--t0", "31000", "--node", "ws://127.0.0.1:9"]).contains("REFUSED: --next-grid chooses the statement's time: not with --t0"));
    assert!(ng(&["position", "deposit", "--lib-unchecked", "--registry-unchecked", "--position", &pos, "--side", "a", "--amount", "1", "--next-grid", "--node", "ws://127.0.0.1:9"]).contains("is of its statements"));
    // B withdraws at 9 the most above its floor; A disputes point 0; the end answers it RIGHT.
    let state = script("KpfBiStateOption");
    let (d, said) = built(&funder, &["position", "withdraw", "--position", &pos, "--side", "b", "--price", "9", "--t0", "31000", "--key", &b, "--script", &state]);
    assert!(said.contains("side B withdraws 9.75 KAS at 9 KAS") && said.contains("the bond 3 KAS"), "{said}");
    let stmt = obj(&d, "option statement", 31_010);
    let (d, _) = built(&funder, &["statement", "dispute", "--lib-unchecked", "--registry-unchecked", "--statement", &stmt, "--point", "0", "--key", &a, "--script", &script("KpfStmtDisputePoint")]);
    let q = obj(&d, "disputed option statement", 31_020);
    let (_, said) = built(&funder, &["statement", "answer", "--statement", &q, "--script", &script("KpfBiAnswerWithdrawOption"), "--risk-script", &script("KpfBiRiskOption")]);
    assert!(said.contains("the point 0 is RIGHT"), "{said}");
    // A close before the day: refused by the tool.
    let f = h.p("fund-y.json");
    std::fs::write(&f, serde_json::to_string(&json!([{ "txid": format!("{:064x}", 0x9f_0002u64), "index": 0, "amount": 100_000u64 * 100_000_000, "daa": 0 }])).unwrap()).unwrap();
    assert!(h.fail(&["position", "close", "--position", &pos, "--side", "a", "--price", "11", "--t0", "31000", "--key", &a, "--script", &state, "--funder", &funder, "--funding", &f]).contains("an exercise before the day"));
    // At the day A closes at 11: A 10.2, B 5; applied.
    let t0 = day.to_string();
    let (d, said) = built(&funder, &["position", "close", "--position", &pos, "--side", "a", "--price", "11", "--t0", &t0, "--key", &a, "--script", &state]);
    assert!(said.contains("the close at 11 KAS: 10.2 KAS to") && said.contains("5 KAS to"), "{said}");
    let stmt = obj(&d, "option statement", day as u64 + 10);
    let (_, said) = built(&funder, &["statement", "apply", "--statement", &stmt, "--script", &script("KpfStmtApply")]);
    assert!(said.contains("the position ends"), "{said}");
    // A series of a market whose committee writes no day tables: refused.
    let og = h.p("old-committee.json");
    built(&funder, &["committee", "create", "--daa", "30000", "--out", &og]);
    let old = h.p("old.market.json");
    h.ok(&["market", "create", "--committee", &og, "--feed", &feed, "--out", &old]);
    let os = h.p("old-series.json");
    h.ok(&["series", "create", "--market", &old, "--kind", "call", "--strike", "10", "--next-day", "40000", "--out", &os]);
    let f = h.p("fund-z.json");
    std::fs::write(&f, serde_json::to_string(&json!([{ "txid": format!("{:064x}", 0x9f_0003u64), "index": 0, "amount": 100_000u64 * 100_000_000, "daa": 0 }])).unwrap()).unwrap();
    assert!(h.fail(&["order", "place", "--lib-unchecked", "--series", &os, "--market", &old, "--direction", "long", "--units", "10", "--price", "0.5", "--margin", "5.2", "--expiry", &last, "--anchor", &anchors[2], "--registry", &registry, "--script", &script("KpfOrderPlace"), "--funder", &funder, "--funding", &f]).contains("writes no day tables"));
}

/// Before O2, the migration (docs/DESIGN-OPTIONS.md 10; review R2, N4; decision 56): a futures market of a committee
/// that writes no day tables gets its book on the new committee (`market create --from`): the same feed, parameters
/// and index, a new id; the old file marked. `order place`, `buy` and `sell` on the old book are refused, the new book
/// takes them; `book --market OLD` lists the new book. Refused: a second move, a move to the same committee or to one
/// that writes no day tables, a parameter beside --from, a feed not the old one's.
#[test]
fn a_futures_market_moves_its_book_to_the_new_committee() {
    let h = H::new("migrate");
    let old = h.market();
    let mut ov = read(&old);
    ov["index"] = json!(1_000_000_000i64);
    std::fs::write(&old, serde_json::to_string_pretty(&ov).unwrap()).unwrap();
    let funder = h.p("funder.key.json");
    let fund = h.p("fund-days.json");
    std::fs::write(&fund, serde_json::to_string(&json!([{ "txid": format!("{:064x}", 0x6c_0001u64), "index": 0, "amount": 100_000u64 * 100_000_000, "daa": 0 }])).unwrap()).unwrap();
    let newc = h.p("new-committee.json");
    h.ok(&["committee", "create", "--days", "--daa", "30000", "--out", &newc, "--funder", &funder, "--funding", &fund, "--out-dir", &h.p("out-days")]);
    let feed = h.p("m.feed.txt");
    // Refused: a parameter beside --from; the old committee itself; a committee that writes no day tables; another feed.
    assert!(h.fail(&["market", "create", "--from", &old, "--committee", &newc, "--scale", "100", "--out", &h.p("x.json")]).contains("--from keeps the old market's terms whole"));
    assert!(h.fail(&["market", "create", "--from", &old, "--committee", &h.p("committee.json"), "--out", &h.p("x.json")]).contains("the old market's own committee"));
    let other = h.p("other-committee.json");
    let fund2 = h.p("fund-other.json");
    std::fs::write(&fund2, serde_json::to_string(&json!([{ "txid": format!("{:064x}", 0x6c_0002u64), "index": 0, "amount": 100_000u64 * 100_000_000, "daa": 0 }])).unwrap()).unwrap();
    h.ok(&["committee", "create", "--daa", "31000", "--out", &other, "--funder", &funder, "--funding", &fund2, "--out-dir", &h.p("out-other")]);
    assert!(h.fail(&["market", "create", "--from", &old, "--committee", &other, "--out", &h.p("x.json")]).contains("writes no day tables"));
    let bad_feed = h.p("bad.feed.txt");
    std::fs::write(&bad_feed, "another feed\n").unwrap();
    assert!(h.fail(&["market", "create", "--from", &old, "--committee", &newc, "--feed", &bad_feed, "--out", &h.p("x.json")]).contains("not the feed definition the old market hashes"));
    // The move.
    let new = h.p("new.market.json");
    let said = h.ok(&["market", "create", "--from", &old, "--committee", &newc, "--feed", &feed, "--out", &new]);
    assert!(said.contains("moved from") && said.contains("its book takes no new order from now") && said.contains("No position is moved"), "{said}");
    let (o, n) = (read(&old), read(&new));
    assert_ne!(o["id"], n["id"]);
    assert_eq!((o["pair"].clone(), o["feedHash"].clone(), o["index"].clone()), (n["pair"].clone(), n["feedHash"].clone(), n["index"].clone()));
    assert_eq!(n["committee"]["params"]["days"], json!(true));
    assert_eq!((o["movedTo"]["id"].clone(), n["movedFrom"]["id"].clone()), (n["id"].clone(), o["id"].clone()));
    h.ok(&["market", "check", "--market", &old]);
    h.ok(&["market", "check", "--market", &new]);
    assert!(h.fail(&["market", "create", "--from", &old, "--committee", &newc, "--out", &h.p("y.json")]).contains("moved already"));
    // The old book takes no new order; the new one does.
    let key = h.p("a.key.json");
    h.ok(&["key", "create", "--out", &key]);
    let order = |m: &str| -> Vec<String> { ["order", "place", "--lib-unchecked", "--market", m, "--direction", "long", "--units", "1", "--price", "10", "--margin", "1", "--expiry", "99000", "--funder", &key, "--funding", &fund].iter().map(|s| s.to_string()).collect() };
    let v = order(&old);
    let said = h.fail(&v.iter().map(String::as_str).collect::<Vec<_>>());
    assert!(said.contains("REFUSED: the book of") && said.contains("moved to") && said.contains("Its positions are not moved"), "{said}");
    let v = order(&new);
    let said = h.fail(&v.iter().map(String::as_str).collect::<Vec<_>>());
    assert!(!said.contains("moved to"), "the new book takes the order (refused later for want of a library): {said}");
    let dir = h.p("book");
    std::fs::create_dir_all(&dir).unwrap();
    for buy in ["buy", "sell"] {
        let said = h.fail(&[buy, "--market", &old, "--dir", &dir, "--units", "1", "--price", "10", "--margin", "1"]);
        assert!(said.contains("REFUSED: the book of") && said.contains("moved to"), "{said}");
    }
    let shown = h.ok(&["book", "--market", &old, "--dir", &dir]);
    assert!(shown.contains("moved to") && shown.contains("the new book is listed"), "{shown}");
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
