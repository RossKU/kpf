//! Options, step O0 (docs/DESIGN-OPTIONS.md, "As built, O0"): a series' file and its market's days. A series' file is
//! what O1's orders (`order place --series`), `book --series` and the Indexer are to read, its payload what an order of
//! it carries. Of O1, the match of a series' book is built beside the library and no order of a series is placed
//! ("As built, O1").

use kpf_protocol::bilateral::BilateralTerms;
use kpf_protocol::error::{from_hex, to_hex};
use kpf_protocol::options::{self, Series, CALL, DAY_DAA, PUT};
use serde_json::{json, Value};

use crate::args::{fmt_kas, Args};
use crate::cmds::{connect, e, int, int_or, price, R};
use crate::files::{read_json, write_json};

/// A series' file's format, the same word as its payload's tag.
pub const SERIES_FORMAT: &str = "kpf-series-1";

/// What the tool says of a series' committee (2.2, S16; review R2, N4), by the market file's genesis facts.
fn committee_said(market: Option<&str>) -> String {
    let which = match market.map(crate::ccmds::market_writes_days) {
        Some(Ok(Some(true))) => "this market's committee writes them (its genesis facts say so)".to_string(),
        Some(Ok(Some(false))) => "this market's committee WRITES NONE (its genesis facts say so): a series of it could never prove its day".to_string(),
        _ => "the market's file does not say whether its committee writes them".to_string(),
    };
    format!("THE COMMITTEE: a series stands only on a market of a committee that writes day tables (`committee create --days`, docs/DESIGN-OPTIONS.md 2.8; review R2, N4), and no script tells a committee's version from its id: {which}. No order of a series is placed by this build: its match is built, beside the library, and an option position's statement and answers are not (\"As built, O1\")")
}

/// The terms of the market file `path` with the dispute period and the bond rate given (600 and 1,000 by default), as an
/// order of that market hashes them.
fn terms_of(a: &Args, path: &str) -> R<BilateralTerms> {
    let (t, market, committee, scale, price_max) = crate::ccmds::market_parts(path)?;
    let terms = BilateralTerms { t, market, committee, scale, price_max, dispute_period: int_or(a, "dispute-period", 600)?, bond_bps: int_or(a, "bond-bps", 1_000)? };
    terms.tool_check().map_err(e)?;
    Ok(terms)
}

/// A series' file: its 228 bytes, which are the series, and what they say.
pub fn series_json(x: &Series) -> Value {
    json!({
        "kind": "option series",
        "format": SERIES_FORMAT,
        "series": to_hex(&x.bytes()),
        "hash": to_hex(&x.hash()),
        "market": to_hex(&x.terms.market),
        "committee": to_hex(&x.terms.committee),
        "hour": x.hour(),
        "code": x.code,
        "type": if x.is_call() { "call" } else { "put" },
        "strike": x.strike,
        "day": x.day,
        "scale": x.terms.scale,
        "priceMax": x.terms.price_max,
        "disputePeriod": x.terms.dispute_period,
        "bondBps": x.terms.bond_bps,
        "payload": to_hex(&x.payload()),
    })
}

/// The series of the file `path`: its 228 bytes read back, and every other field held to what they say.
pub fn series_from(path: &str) -> R<Series> {
    let v = read_json(path)?;
    if v.get("format").and_then(Value::as_str) != Some(SERIES_FORMAT) {
        return Err(format!("{path}: not a series' file (its format is {SERIES_FORMAT})"));
    }
    let b = from_hex(v.get("series").and_then(Value::as_str).ok_or_else(|| format!("{path}: no `series`"))?).map_err(e)?;
    let x = Series::from_bytes(&b).map_err(|x| format!("{path}: {x}"))?;
    let want = series_json(&x);
    for k in ["hash", "market", "committee", "hour", "code", "type", "strike", "day", "scale", "priceMax", "disputePeriod", "bondBps", "payload"] {
        if v.get(k) != want.get(k) {
            return Err(format!("{path}: its `{k}` is not what its 228 bytes say"));
        }
    }
    Ok(x)
}

fn said(x: &Series) {
    println!("series      {}", to_hex(&x.hash()));
    println!("            a {} of the market {}, its hour {} (its days at D mod 864,000 = {})", if x.is_call() { "call" } else { "put" }, to_hex(&x.terms.market), x.hour(), options::HOUR_DAA * x.hour());
    println!("            strike {} KAS a unit, day DAA {}, the committee {}", fmt_kas(x.strike as i128), x.day, to_hex(&x.terms.committee));
    println!("            the terms' dispute period {} DAA and bond rate {} bp; a premium a unit at most {} KAS", x.terms.dispute_period, x.terms.bond_bps, fmt_kas(x.premium_bound() as i128));
    println!("            228 bytes; an order of it carries {} bytes of payload ({SERIES_FORMAT} and the series), which no script reads", x.payload().len());
}

/// `series create --market M.json --kind call|put --strike KAS (--day DAA | --next-day DAA) [--dispute-period 600]
/// [--bond-bps 1000] [--out S.json]`: a series' file.
pub fn create_cmd(a: &Args) -> R<()> {
    a.only(&["market", "kind", "strike", "day", "next-day", "dispute-period", "bond-bps", "out"])?;
    let terms = terms_of(a, a.need("market")?)?;
    let code = match a.need("kind")? {
        "call" => CALL,
        "put" => PUT,
        k => return Err(format!("--kind is call or put, not `{k}`")),
    };
    let strike = price(a, "strike")?;
    let day = match (a.has("day"), a.has("next-day")) {
        (true, false) => int(a, "day")?,
        (false, true) => options::next_day_of(&terms.market, int(a, "next-day")?, DAY_DAA),
        _ => return Err("--day DAA (a day of the market's hour) or --next-day DAA (its first day at or after that DAA), one of them".into()),
    };
    let x = Series { terms, code, strike, day };
    x.check().map_err(|w| format!("REFUSED: {w}"))?;
    let out = std::path::PathBuf::from(a.get("out").unwrap_or("kpf-out/series.json"));
    write_json(&out, &series_json(&x))?;
    said(&x);
    println!("written     {}", out.display());
    println!("{}", committee_said(a.get("market")));
    Ok(())
}

/// `series show --series S.json`: what a series says.
pub fn show_cmd(a: &Args) -> R<()> {
    a.only(&["series"])?;
    let x = series_from(a.need("series")?)?;
    said(&x);
    Ok(())
}

/// `series check --series S.json [--market M.json]`: the series' bytes and its file, its bounds and its day at its
/// market's hour; with `--market`, its terms the market's (at the series' dispute period and bond rate).
pub fn check_cmd(a: &Args) -> R<()> {
    a.only(&["series", "market"])?;
    let x = series_from(a.need("series")?)?;
    println!("OK: the file's 228 bytes are a series and every field says what they say");
    x.check().map_err(|w| format!("REFUSED: {w}"))?;
    println!("OK: a {} with a strike above nothing and below the limit of {} KAS a unit (10^14 sompi at the most), its day DAA {} a day of its market's hour {}", if x.is_call() { "call" } else { "put" }, fmt_kas(x.terms.price_max as i128), x.day, x.hour());
    if let Some(m) = a.get("market") {
        let mut b = Args::default();
        b.set("dispute-period", &x.terms.dispute_period.to_string());
        b.set("bond-bps", &x.terms.bond_bps.to_string());
        if terms_of(&b, m)? != x.terms {
            return Err(format!("REFUSED: the series' terms are not those of the market {m} (at its dispute period and bond rate)"));
        }
        println!("OK: its terms are the market's ({m})");
    }
    println!("{}", committee_said(a.get("market")));
    Ok(())
}

/// `series days --market M.json [--from DAA | --node URL] [--count 5] [--day-daa 864000]`: the market's hour and its next
/// days. `--day-daa N`, a multiple of 2,400 DAA, is a shorter day of a measurement on testnet-10 alone (the members'
/// posts at their markets' hours, `member run --post-days`): a series' day is always of 864,000.
pub fn days_cmd(a: &Args) -> R<()> {
    a.only(&["market", "from", "node", "count", "day-daa"])?;
    let (m, _) = crate::ccmds::cmarket_from(a.need("market")?)?;
    let id = m.id();
    let len = int_or(a, "day-daa", DAY_DAA)?;
    if !options::day_len_ok(len) {
        return Err(format!("--day-daa is a multiple of {} DAA (24 grid times of 100): {len} is not", options::DAY_LEN_STEP));
    }
    let count = int_or(a, "count", 5)?.clamp(1, 1_000);
    let from = if a.has("from") {
        int(a, "from")?
    } else {
        match connect(a)? {
            Some(mut n) => n.check_network()? as i64,
            None => return Err("--from DAA, or --node URL (its present)".into()),
        }
    };
    let off = options::day_offset(&id, len);
    println!("market {}: its hour {} of 24; its days at D mod {len} = {off}{}", to_hex(&id), options::market_hour(&id), if len == DAY_DAA { String::new() } else { " (A SHORTER DAY of a measurement: no series is of it)".into() });
    let first = options::next_day_of(&id, from, len);
    for k in 0..count {
        println!("day {}", first + k * len);
    }
    Ok(())
}
