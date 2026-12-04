//! The one entrance (docs/DESIGN-SWITCHES.md, Part A): the skeleton a user chooses from by two switches, with a
//! reserve or without (`--reserve FILE`) and with a holding fee or without (`--fee-bps N`). No `--reserve`: a
//! bilateral position. No `--fee-bps`: no fee. Here are what both forms share: the one flag of the fee and its one
//! rounding, what a user is told of each cell before it signs, and the one book.

use crate::args::{fmt_kas, fmt_units, parse_amount, Args};
use crate::cmds::R;

// Every refusal of a direction that is not built has one shape, alike in every form (Part C, item 3): "REFUSED: WHAT
// is not built (docs/DESIGN-SWITCHES.md, WHERE)", then what to do instead.

/// A net of a bilateral position with a holding fee (B.9: its twin comes after the first piece).
pub(crate) const NET_FEE_NOT_BUILT: &str = "REFUSED: a net of a bilateral position with a holding fee is not built (docs/DESIGN-SWITCHES.md, B.9). KpfBiNet shows legs of 111 bytes alone; close it, or offer a side";

/// What `order place --fee-bps` says of merges and nets before it signs.
pub(crate) const FEE_NO_NET: &str = "a bilateral position with a holding fee is merged by both sides' signatures alone (KpfBiMergeHoldingFee), and not netted: not built (docs/DESIGN-SWITCHES.md, B.9)";

/// Hundredths of a basis point as basis points with two decimals, its sign kept.
pub(crate) fn bp2(h: i64) -> String {
    format!("{}{}.{:02}", if h < 0 { "-" } else { "" }, h.unsigned_abs() / 100, h.unsigned_abs() % 100)
}

/// The words of a fee a day this side pays, in hundredths of a basis point (below zero: what it is paid; 0: none).
pub(crate) fn fee_words(mine: i64) -> String {
    match mine {
        0 => "no fee".into(),
        m if m > 0 => format!("you pay {} bp a day", bp2(m)),
        m => format!("you are paid {} bp a day", bp2(-m)),
    }
}

/// The most `--fee-bps` says, in hundredths of a basis point: 50 basis points a day (a two-hundredth of the entry,
/// `backed::FEE_CAP`).
pub(crate) const FEE_HBPS_MAX: i64 = 5_000;

/// `--fee-bps N` (two decimals at the most): "this side pays its counterparty N basis points of the entry's notional
/// a day", in hundredths of a basis point. `None`: not given, and no fee.
pub(crate) fn fee_bps(a: &Args) -> R<Option<i64>> {
    let Some(s) = a.get("fee-bps") else { return Ok(None) };
    let h = parse_amount(s, 100).map_err(|x| format!("--fee-bps: basis points a day, two decimals at the most: {x}"))?;
    Ok(Some(h))
}

/// `--fee-bps` of either sign, in both forms (docs/DESIGN-SWITCHES.md, B.2 and B.5): above nothing this side pays,
/// below nothing it is paid; above 50 basis points in size refused where `capped` (a reserve-backed command that sets a
/// leg's fee refuses it by the unit, in the words it had).
pub(crate) fn fee_bps_signed(a: &Args, capped: bool) -> R<Option<i64>> {
    let h = fee_bps(a)?;
    match h {
        Some(h) if capped && h.abs() > FEE_HBPS_MAX => Err(format!("REFUSED: --fee-bps {} is above 50 basis points a day in size (a two-hundredth of the entry): no leg is charged more", fmt_units(h as i128, 100))),
        h => Ok(h),
    }
}

/// The one rounding (Part C, item 2): a unit's fee a day at the price `x` (sompi a unit) of `h` hundredths of a basis
/// point, rounded toward nothing (down in size, of either sign).
pub(crate) fn fee_unit_at(x: i64, h: i64) -> i64 {
    (x as i128 * h as i128 / 1_000_000) as i64
}

/// The basis points a day of a fee a unit `unit` against the price `x`, as text (two decimals, rounded down).
pub(crate) fn bps_of(unit: i64, x: i64) -> String {
    if x <= 0 {
        return "?".into();
    }
    fmt_units(unit as i128 * 1_000_000 / x as i128, 100)
}

/// The four cells (A.1, A.6; the fourth, a fee on a bilateral position, as B.9's first piece builds it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Cell {
    /// No reserve, no fee: a bilateral position.
    Bilateral,
    /// No reserve, a fee: a bilateral position of a fee book, this side paying `mine` hundredths of a basis point of the
    /// entry's notional a day (below zero: paid it); with a line, the most this side pays (a `buy` or `sell --fee-bps`).
    BilateralFee { mine: i64, up_to: bool },
    /// A reserve, with a fee a unit a day `fee` (none where it is 0) at the entry `entry`, `day` at the leg's units.
    Backed { fee: i64, entry: i64, day: i64 },
    /// A reserve, with a fee of at most `hbps` hundredths of a basis point a day (a `buy` or `sell --fee-bps`).
    BackedUpTo { hbps: i64 },
}

/// What a user is told of its cell before it signs (A.6; with the review's SW-3, SW-4 and SW-13).
pub(crate) fn told(cell: Cell) -> Vec<String> {
    match cell {
        Cell::Bilateral => vec![
            "THE CELL: no reserve, no fee: a bilateral position (docs/DESIGN-SWITCHES.md, A.6)".into(),
            "  it faces one participant, by key: the owner of the order it matches, or later whoever takes a side offered".into(),
            "  what backs your gain: the other side's margin in the position, at least the counter margin your order asks, at most all of that margin; nothing beyond it. A lie nobody disputes within the dispute period takes your margin: run your watch (`executor run --dir DIR --keys KEY --bond-max KAS --feed-log MARKET=FEED --listen --node URL`) or a delegate (`--watch-for KEY` in place of `--keys`)".into(),
            "  by the day: nothing. Each operation pays the network's fee and the oracle fee (0.002 KAS), which stays in the copy of the script it used: a library of bilateral positions has no fee pool, and its oracle fees reach no committee".into(),
            "  unlike a reserve-backed position: an offered side is taken whole, never a part; a statement of yours on it is waited for until its time and killed where it has not landed (`statement kill`), where a reserve-backed one is sent and the command returns".into(),
            "  an offered side taken by `buy` or `sell` comes with the margin it holds, and nothing of --margin is added to it: it may stand nearer its maintenance than a position of your order would (its maintenance is judged at the feed's reading, --feed-log; without it no offered side is taken)".into(),
        ],
        Cell::BilateralFee { mine, up_to } => {
            let mut v = told(Cell::Bilateral);
            v[0] = "THE CELL: no reserve, a holding fee: a bilateral position of a fee book (docs/DESIGN-SWITCHES.md, A.6 and B.2)".into();
            v[2].push_str("; the fee you are paid is part of your gain, so it too is bounded by the other side's margin");
            v[3] = if up_to {
                format!("  by the day: no fee, or a fee line where you pay {} bp of the entry's notional a day at the most (below zero: where you are paid that at the least); each line's fee is said where it is met. Counted from the later order's landing, paid at each withdrawal, close or liquidation", bp2(mine))
            } else {
                format!("  by the day: {} of the entry's notional, counted from the later order's landing, paid at each withdrawal, close or liquidation; the network's fee and the oracle fee of each operation as with no fee", fee_words(mine))
            };
            v.push(format!("  {FEE_NO_NET}"));
            v
        }
        Cell::Backed { .. } | Cell::BackedUpTo { .. } => {
            let fee = matches!(cell, Cell::Backed { fee, .. } if fee != 0) || matches!(cell, Cell::BackedUpTo { hbps } if hbps != 0);
            let mut v = vec![
                format!("THE CELL: a reserve, {} (a reserve-backed position; docs/DESIGN-SWITCHES.md, A.6)", if fee { "a holding fee" } else { "no fee" }),
                "  it faces the reserve's holder (one key), and through its reserve every other user of it: its gross".into(),
                "  what backs your gain: that reserve, as far as it holds. Nothing of worth in a reserve before the payout limit (step 5): a lie nobody disputes can still empty it (T31-1)".into(),
            ];
            v.push(match cell {
                Cell::Backed { fee, entry, day } if fee > 0 => format!("  by the day: you pay the side behind the reserve {} basis points of the entry's notional: {} KAS a day at this size ({} KAS a unit), off what your leg gains, paid where the leg leaves or is called, until the fee's end (docs/DESIGN-SWITCHES.md, B.5)", bps_of(fee, entry), fmt_kas(day as i128), fmt_kas(fee as i128)),
                Cell::Backed { fee, entry, day } if fee < 0 => format!("  by the day: the side behind the reserve pays you {} basis points of the entry's notional: {} KAS a day at this size ({} KAS a unit), in what your leg gains, paid where the leg leaves or the reserve is called and nowhere else, until the fee's end; to go on after it, the two sides sign a new entry (docs/DESIGN-SWITCHES.md, B.5)", bps_of(-fee, entry), fmt_kas(day as i128), fmt_kas(-fee as i128)),
                Cell::BackedUpTo { hbps } if hbps > 0 => format!("  by the day: you pay the side behind the reserve at most {} basis points of the price a unit you take a leg at (each leg's own fee and end are said where it is taken), off what your leg gains, paid where the leg leaves or is called", fmt_units(hbps as i128, 100)),
                Cell::BackedUpTo { hbps } if hbps < 0 => format!("  by the day: you take only a leg whose fee the side behind the reserve pays you, at least {} basis points of the price a unit you take it at (each leg's own fee and end are said where it is taken), paid where the leg leaves or the reserve is called", fmt_units(-hbps as i128, 100)),
                _ => "  by the day: nothing. Each operation pays the network's fee and the oracle fee (0.002 KAS), gathered to the library's fee pool for its committee where the library has one (`library create --committee`)".into(),
            });
            v
        }
    }
}

/// One line of the one book (A.3): an ask where whoever takes it holds a long (or is out of a short).
pub(crate) struct BookRow {
    pub(crate) ask: bool,
    /// The price a unit it is ranked at, sompi.
    pub(crate) unit: i128,
    /// Its units, in base units of the market's scale.
    pub(crate) units: i64,
    /// The first switch: `None` isolated (no reserve), or the reserve's file's name.
    pub(crate) reserve: Option<String>,
    /// The second switch, as whoever takes the line pays it: `None` no fee.
    pub(crate) fee: Option<String>,
    pub(crate) what: String,
    /// Where its object landed, as its file says.
    pub(crate) landed: Option<u64>,
}

/// The name a reserve-backed line says of its reserve: the file's name (never a hash; A.3).
pub(crate) fn reserve_name(path: &str) -> String {
    std::path::Path::new(path).file_stem().and_then(|s| s.to_str()).unwrap_or(path).to_string()
}

/// `book` (A.3): the bilateral orders and offered sides of the folder `--dir` in the market `--market`, and for each
/// `--reserve FILE` that reserve's offers and bids, on one price axis, each line saying its two switches. `--form
/// bilateral` or `--form reserve-backed` narrows; `any`, the default, lists both.
pub fn book_cmd(a: &Args) -> R<()> {
    a.only(&["dir", "market", "reserve", "committee", "judge-stake", "price", "price-file", "feed", "now", "form", "node", "daa"])?;
    let form = a.get("form").unwrap_or("any");
    if !["any", "bilateral", "reserve-backed"].contains(&form) {
        return Err(format!("--form is any, bilateral or reserve-backed, not `{form}`"));
    }
    let reserves = a.all("reserve");
    if form == "reserve-backed" && reserves.is_empty() {
        return Err("REFUSED: a reserve-backed book is of a reserve: give --reserve FILE".into());
    }
    if form == "bilateral" && !reserves.is_empty() {
        return Err("--reserve is of a reserve-backed book: not with --form bilateral".into());
    }
    let index = crate::reserve_cmds::index_of(a)?;
    let scale = crate::ccmds::market_parts(a.need("market")?)?.3;
    let (mut rows, mut aside): (Vec<BookRow>, Vec<String>) = (vec![], vec![]);
    if form != "reserve-backed" {
        crate::bilateral_cmds::book_rows(a, &mut rows, &mut aside)?;
        crate::either_cmds::book_rows(a, &mut rows, &mut aside)?;
    }
    if form != "bilateral" {
        for r in &reserves {
            crate::reserve_cmds::book_rows(a, r, &mut rows, &mut aside)?;
        }
    }
    let over = |p: i128| index.map(|i| format!("  {:+.2} %", (p as f64 / i as f64 - 1.0) * 100.0)).unwrap_or_default();
    // (How deep each line's object is: settled from `follow::SETTLE_DAA`, at `--daa` or the node's present.)
    let now: Option<u64> = match a.get("now").or_else(|| a.get("daa")) {
        Some(d) => Some(d.parse().map_err(|_| "--now is the chain's DAA score".to_string())?),
        None => match crate::cmds::connect(a)? {
            Some(mut n) => Some(n.check_network()?),
            None => None,
        },
    };
    // (Best first, as the help says: the lowest ask, the highest bid. Review T37-14.)
    let side = |ask: bool| {
        let mut v: Vec<&BookRow> = rows.iter().filter(|r| r.ask == ask).collect();
        if ask {
            v.sort_by_key(|r| r.unit);
        } else {
            v.sort_by_key(|r| std::cmp::Reverse(r.unit));
        }
        for r in v {
            let first = match &r.reserve {
                Some(n) => format!("reserve {n}"),
                None => "isolated".into(),
            };
            let second = r.fee.clone().unwrap_or_else(|| "no fee".into());
            println!("  {:>14} KAS{}  {:>10} unit(s)  {first:<20} {second:<22} {}; {}", fmt_kas(r.unit), over(r.unit), fmt_units(r.units as i128, scale as i128), r.what, crate::follow::depth_said(r.landed, now));
        }
    };
    println!("ASKS (to buy: to have a long, or to be out of a short)");
    side(true);
    println!("BIDS (to sell: to have a short, or to be out of a long)");
    side(false);
    println!("each line says its two switches: isolated (no reserve, a bilateral position) or the reserve that backs it; no fee, or the fee its taker pays a day");
    println!("each line says how deep its object is: settled at {} DAA deep (a reorganization can still undo what is not; the folder that `registry sync` keeps follows it)", crate::follow::SETTLE_DAA);
    println!("ranked by the price a unit alone: the fee a day, an order's tip and the counter margin it asks are beside it and not in the rank; a bilateral order of other terms, library or registry than yours is listed, and `buy` and `sell` pass it over");
    if form != "bilateral" && reserves.is_empty() {
        println!("no --reserve: no reserve-backed offer or bid is listed (--reserve FILE, once a reserve)");
    }
    if let Some(i) = index {
        let (ask, bid) = (rows.iter().filter(|r| r.ask).map(|r| r.unit).min(), rows.iter().filter(|r| !r.ask).map(|r| r.unit).max());
        let said = match (ask, bid) {
            (Some(x), Some(y)) => format!("the best ask{}, the best bid{}, their middle{}", over(x), over(y), over((x + y) / 2)),
            (Some(x), None) => format!("the best ask{}, and no bid", over(x)),
            (None, Some(y)) => format!("the best bid{}, and no ask", over(y)),
            (None, None) => "nothing on the book".to_string(),
        };
        println!("INDEX {} KAS: {said}", fmt_kas(i as i128));
    }
    crate::reserve_cmds::feed_held(a)?;
    for x in aside {
        println!("beside the book: {x}");
    }
    Ok(())
}
