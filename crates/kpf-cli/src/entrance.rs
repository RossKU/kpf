//! The one entrance (docs/DESIGN-SWITCHES.md, Part A): the skeleton a user chooses from by two switches, with a
//! reserve or without (`--reserve FILE`) and with a holding fee or without (`--fee-bps N`). No `--reserve`: a
//! bilateral position. No `--fee-bps`: no fee. Here are what both forms share: the one flag of the fee and its one
//! rounding, what a user is told of each cell before it signs, and the one book.

use crate::args::{fmt_kas, fmt_units, parse_amount, Args};
use crate::cmds::R;

// Every refusal of a direction that is not built has one shape, alike in every form (Part C, item 3): "REFUSED: WHAT
// is not built (docs/DESIGN-SWITCHES.md, WHERE)", then what to do instead.

/// The one line every command and flag of the 171-byte family answers (the founder's decision of 7 December 2026: three
/// kinds of position and no more; docs/PRINCIPLES.md). `what` names what was asked.
pub fn legacy_171(what: &str) -> String {
    format!("REFUSED: {what} is of the 171-byte family (side A always in the position, side B always behind a reserve), which moved to contracts/legacy/ by the founder's decision of 7 December 2026, ahead of porting its features to the form of 249 bytes. Three kinds of position stand: both margins in the position (183 bytes); one side in the position and one behind its own reserve; both behind their own reserves (249 bytes) (`kpf help`)")
}

/// What `order place --fee-bps` says of merges and nets before it signs (docs/DESIGN-SWITCHES.md, B.4, and its section
/// on the net's twin).
pub(crate) const FEE_NO_NET: &str = "a bilateral position with a holding fee is merged by both sides' signatures alone (KpfBiMergeHoldingFee), and netted by KpfBiNetHoldingFee: signed as a net of no fee, and by the side a fee on balance is paid to where two cancelled legs owe each other one; it keeps the count's flag of a holding fee for good (docs/DESIGN-SWITCHES.md, B.4)";

/// What every order of the one book is told of its fee number before it is signed (docs/DESIGN-ONE-BOOK.md, 2, 3 and 7):
/// `h` the number, in hundredths of a basis point (what this side pays a day; below zero, what it is paid).
pub(crate) fn one_book_told(h: i64) -> String {
    let n = if h == 0 { "0 (no fee)".to_string() } else { format!("{} bp a day ({}{})", bp2(h), fee_words(h), yearly_said(h)) };
    format!("ONE BOOK A MARKET (docs/DESIGN-ONE-BOOK.md): your fee number is {n}. The order that landed first rests (the long at one DAA score; what rests of an order after a part is matched keeps the landing of the order it is a part of) and its number is the fee written and its limit the price: RESTING, yours is exactly what you pay (0: a position of no fee), at your limit; CROSSING an older order, you pay its number, never more than yours (0: no fee, or a line that pays you), at its limit, never worse than yours, on every part. A crossing order that does not match at once rests at its own number and limit")
}

/// Whether a `buy` or `sell` takes a line whose fee its taker pays a day is `mine` hundredths of a basis point (below
/// zero: what it is paid), at `--fee-bps` `bound` (review IR20-4): with no flag, only a line of no fee, so that a default
/// order never becomes a fee position by taking a line that pays it (no part on the 183 form, its merges by both keys);
/// with `--fee-bps N`, N not below zero, a line whose fee is N or less either way (it pays N at the most, or is paid N at
/// the most); below zero, as an order's number, only a line that pays it at least that much.
pub(crate) fn trade_takes(bound: Option<i64>, mine: i64) -> bool {
    match bound {
        None => mine == 0,
        Some(n) if n >= 0 => mine.abs() <= n,
        Some(n) => mine <= n,
    }
}

/// Why a `buy` or `sell` at `--fee-bps` `bound` passes over a line whose fee its taker pays a day is `mine` (one that
/// `trade_takes` refuses), with the flag that takes it.
pub(crate) fn trade_fee_passed(bound: Option<i64>, mine: i64) -> String {
    let flag = format!("`--fee-bps {}` takes it", fmt_units(mine.abs() as i128, 100));
    match bound {
        None if mine < 0 => format!("it pays you {} bp a day, which makes your position a fee position (on the 183 form no part, and its merges by both keys): with no --fee-bps only a line of no fee is taken; {flag}", bp2(-mine)),
        None => format!("it asks a holding fee, {}, and no --fee-bps (only a line of no fee is taken): {flag}", fee_words(mine)),
        Some(n) if n >= 0 => format!("its fee, {}, is beyond your --fee-bps {} either way: {flag}", fee_words(mine), bp2(n)),
        Some(n) => format!("its fee, {}, does not pay you the {} bp a day your --fee-bps {} asks", fee_words(mine), bp2(-n), bp2(n)),
    }
}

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

/// The most `--fee-bps` says on an order of the one book, in hundredths of a basis point: 500 basis points a day (a
/// twentieth of the price; the founder's word of 8 December 2026, docs/DESIGN-ONE-BOOK.md, "The fee's bound raised"; 50
/// before).
pub(crate) const FEE_HBPS_MAX: i64 = kpf_protocol::bilateral::FEE_K_MAX;

/// The most a reserve-backed command's `--fee-bps` says (`bid place`, the backed `buy` and `sell`): 50 basis points
/// a day, a two-hundredth of the entry (`backed::FEE_CAP`); the one book's raise is not of that form.
pub(crate) const FEE_HBPS_MAX_BACKED: i64 = 5_000;

/// `--fee-bps` of either sign for a reserve-backed command, refused above `FEE_HBPS_MAX_BACKED` in size.
pub(crate) fn fee_bps_backed(a: &Args) -> R<Option<i64>> {
    match fee_bps(a)? {
        Some(h) if h.abs() > FEE_HBPS_MAX_BACKED => Err(format!("REFUSED: --fee-bps {} is above 50 basis points a day in size (a two-hundredth of the entry): no leg is charged more", fmt_units(h as i128, 100))),
        h => Ok(h),
    }
}

/// Where a fee a day this side pays, in hundredths of a basis point, is above 10 basis points: the same as a share of the
/// price a year (simple: a day's times 365), said to the payer before it signs.
pub(crate) fn yearly_said(h: i64) -> String {
    if h <= 1_000 {
        return String::new();
    }
    format!("; that is {} % of the price a year (a day's {} bp times 365)", fmt_units(h as i128 * 365, 10_000), bp2(h))
}

/// `--fee-bps N` (two decimals at the most): "this side pays its counterparty N basis points of the entry's notional
/// a day", in hundredths of a basis point. `None`: not given, and no fee.
pub(crate) fn fee_bps(a: &Args) -> R<Option<i64>> {
    let Some(s) = a.get("fee-bps") else { return Ok(None) };
    let h = parse_amount(s, 100).map_err(|x| format!("--fee-bps: basis points a day, two decimals at the most: {x}"))?;
    Ok(Some(h))
}

/// `--fee-bps` of either sign, in both forms (docs/DESIGN-SWITCHES.md, B.2 and B.5): above nothing this side pays,
/// below nothing it is paid; above 500 basis points in size refused where `capped` (a reserve-backed command that sets a
/// leg's fee refuses it by the unit, in the words it had).
pub(crate) fn fee_bps_signed(a: &Args, capped: bool) -> R<Option<i64>> {
    let h = fee_bps(a)?;
    match h {
        Some(h) if capped && h.abs() > FEE_HBPS_MAX => Err(format!("REFUSED: --fee-bps {} is above 500 basis points a day in size (a twentieth of the price): no leg is charged more", fmt_units(h as i128, 100))),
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
    /// No reserve, a fee: a bilateral position whose leg carries the resting order's fee, this side's number `mine`
    /// hundredths of a basis point of the match's price a unit a day (below zero: paid it); with a line, the most this side
    /// pays (a `buy` or `sell --fee-bps`).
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
            v[0] = "THE CELL: no reserve, a holding fee: a bilateral position whose leg carries the resting order's fee (docs/DESIGN-SWITCHES.md, A.6; docs/DESIGN-ONE-BOOK.md)".into();
            v[2].push_str("; the fee you are paid is part of your gain, so it too is bounded by the other side's margin");
            v[3] = if up_to {
                format!("  by the day: the fee of each line you take, where you pay {} bp of the match's price a unit a day at the most (below zero: where you are paid that at the least); each line's fee is said where it is met. Counted from the later order's landing, paid at each withdrawal, close or liquidation", bp2(mine))
            } else {
                format!("  by the day: {} of the match's price a unit where your order rests, at most that where it crosses an older one; counted from the later order's landing, paid at each withdrawal, close or liquidation; the network's fee and the oracle fee of each operation as with no fee", fee_words(mine))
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

/// Where a lie of a statement's bond at the bond rate `bond_bps` breaks even: it loses on average only where it is caught
/// and answered more than 1/(1 + 2r) of the time (r the rate; the bond is twice its base at the rate).
pub(crate) fn break_even(bond_bps: i64) -> String {
    let p = 10_000.0 / (10_000.0 + 2.0 * bond_bps.max(0) as f64);
    if p >= 0.995 {
        format!("{p:.4}")
    } else {
        format!("{p:.3}")
    }
}

/// What a participant is told before an entry of a bilateral position of either form is signed, beside its cell
/// (docs/ECONOMICS-AS-BUILT.md, "After the corrections", D, items 5, 6, 17 and the funder of C1; docs/DESIGN-IR-
/// CORRECTIONS.md, "As built, the tool's open items"): the price line (`price_line`: the form of both margins, whose
/// commands said none; the 249 form's limits say it), the bond rate's break-even, the loop's band where it holds no
/// committee's price, the lapse, and the funder a watch needs. `late` and `period`: the terms' max delay and dispute
/// period.
/// The least epoch `committee create` makes (the founder's decision on the epoch bound, docs/RESEARCH-COMMITTEE-ONCHAIN.md
/// 10.5): `maxDelay + P + max(P, P_PRICE)` at the tool's terms (100, 600): a time's last answer within one epoch of it.
pub const EPOCH_LEAST: i64 = 100 + 600 + kpf_protocol::thin::P_PRICE;

/// How long after a time its last answer can come under terms of the max delay `late` and the dispute period `period`:
/// the last dispute lands `late + period` after it and lapses `max(period, P_PRICE)` after that.
pub(crate) fn epoch_need(late: i64, period: i64) -> i64 {
    late + period + period.max(kpf_protocol::thin::P_PRICE)
}

/// The warning of a command that makes or takes a pair's terms where a time's last answer under them comes later than
/// one epoch of the committee (`epoch`, where the market file says it; else the least epoch a committee is made with): a
/// roll that reaches one epoch back may then leave a time unanswerable.
pub(crate) fn epoch_told(late: i64, period: i64, epoch: Option<i64>) -> Option<String> {
    let need = epoch_need(late, period);
    let why = format!("a time's last answer under these terms comes {need} DAA after it (a max delay of {late}, a dispute period of {period}, a disputed point's lapse {} after its dispute)", period.max(kpf_protocol::thin::P_PRICE));
    match epoch {
        Some(e) if need > e => Some(format!("WARNING: {why}, beyond the committee's epoch of {e} DAA: such a time is answerable while a table that serves it stands, and a committee rolled every epoch keeps one until {} DAA after its epoch begins where its members did not change, {} at the least where they did; a time whose epoch nobody rolled is left unanswerable by a roll two epochs past it (docs/RESEARCH-COMMITTEE-ONCHAIN.md 10.5 and 11)", 4 * e, 2 * e)),
        None if need > EPOCH_LEAST => Some(format!("WARNING: {why}, beyond {EPOCH_LEAST} DAA, the least epoch a committee is made with: it holds only where the market's committee has an epoch of {need} DAA or more (`committee show`)")),
        _ => None,
    }
}

pub(crate) fn watch_told(bond_bps: i64, g_bps: i64, late: i64, period: i64, price_line: bool) -> Vec<String> {
    let spread = g_bps.max(0) / 4;
    let margin = crate::bwatch::MARGIN_BPS_LEAST;
    let mut v = vec!["WHAT A WATCH DOES AND CANNOT DO, before you sign (docs/DESIGN-IR-CORRECTIONS.md, \"As built, the tool's open items\"; testnet only, nothing of worth):".to_string()];
    if price_line {
        v.push(format!("  prices are checked only where the committee signs: a price the other side states loses its bond only where it is disputed and answered with the committee's price note; disputed and not answered it lapses, both bonds back, and the other side may state again {} DAA after its time", 2 * (late + 2 * period) + 1));
    }
    v.push(format!("  the bond rate is {bond_bps} basis points: a statement's bond is twice its base at that rate (the lesser margin or the counter margin asked; on a position with a side behind, also what its note asks of a reserve not the stater's). A lie that can take no more than that base loses on average only where it is caught and answered more than 1/(1 + 2r) of the time: {} at this rate (0.833 at 1,000 basis points, 0.909 at 500, 0.980 at 100, 0.9998 at 1). A lower rate makes every lie cheaper to try; where the committee does not sign, a price lie costs fees alone at any rate", break_even(bond_bps)));
    v.push(format!("  a loop judges a price at the committee's price of its time where it holds it (a price note in its folder, or the members' signed prices it is given: --signed-prices DIR --epoch-table FILE), exactly as the citation answers. Where it holds none it judges at its feed: it disputes a price in the stater's favour only beyond {} basis points (the most spread a citation carries, {spread}, and its margin, {margin}) and one against the stater only beyond {} (the tolerance, {g_bps}, and {margin}). A wrong price inside that band stands unless somebody disputes it by hand; the loop says each one it sees", spread + margin, g_bps + margin));
    v.push(format!("  a disputed point nobody answers lapses: the position again, both bonds back, and the position frozen until then. A loop lapses it in the round it may lapse ({} DAA after its dispute: P_PRICE, or the period, {period} DAA, where that is longer); anyone may lapse it then. An answer RIGHT may land no sooner than {} DAA after the dispute, so that others answer a wrong statement WRONG first, whichever point was disputed, by its own stater too; a statement that stands again with no price answered is disputed once more, at its price. A right point of the other side's that its own key disputes, to hold the position off, is answered RIGHT by the loop where it can (a price only with the committee's price note)", period.max(kpf_protocol::thin::P_PRICE), kpf_protocol::thin::RIGHT_AGE));
    v.push("  a loop disputes every lie of a round as far as its funder holds each bond and about 0.03 KAS of fees: to meet a lie on every position it watches at once, the funder holds all their bonds at once (on a position with a side behind a lie stakes up to twice the bond rate of all the reserve it asks: a reserve of 100 KAS facing ten positions asks 200 KAS at 1,000 basis points). It alarms each round where the funder holds less".into());
    v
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
    /// Of an order, its number: what its side pays a day, in hundredths of a basis point (docs/DESIGN-ONE-BOOK.md, 2).
    pub(crate) number: Option<i64>,
    /// What whoever takes the line pays a day, in hundredths of a basis point of its price (below zero: what it is
    /// paid; of an offered side, of its leg's entry): `book --fee-bps` filters by it.
    pub(crate) taker_fee: Option<i64>,
    /// Why `buy` and `sell` pass it over beside its fee, where they do (review IR20-6): an order behind a reserve before
    /// its rest's end, or whose reserve's file is not in the folder.
    pub(crate) passed: Option<String>,
}

/// Two orders of the book that cross in price and do not match, their numbers summing below nothing (docs/DESIGN-ONE-
/// BOOK.md, 6): said whatever the filter shows.
fn crossed_apart(rows: &[BookRow]) -> Vec<String> {
    let mut v = vec![];
    for ask in rows.iter().filter(|r| r.ask && r.number.is_some()) {
        if let Some(bid) = rows.iter().filter(|r| !r.ask && r.number.is_some() && r.unit >= ask.unit).find(|b| b.number.unwrap_or(0) + ask.number.unwrap_or(0) < 0) {
            v.push(format!("CROSSED, FEES APART: the ask at {} KAS and the bid at {} KAS cross in price and do not match: the long pays at most {} bp a day and the short at most {} (they sum below nothing)", fmt_kas(ask.unit), fmt_kas(bid.unit), bp2(bid.number.unwrap_or(0)), bp2(ask.number.unwrap_or(0))));
        }
    }
    v
}

/// The name a reserve-backed line says of its reserve: the file's name (never a hash; A.3).
pub(crate) fn reserve_name(path: &str) -> String {
    std::path::Path::new(path).file_stem().and_then(|s| s.to_str()).unwrap_or(path).to_string()
}

/// `book` (A.3): the orders and offered sides of the folder `--dir` in the market `--market`, of both margins in the
/// position and of a side behind its own reserve, on one price axis, each line saying its two switches. `--form
/// bilateral` narrows; `any`, the default, lists every kind. The offers and bids of a reserve of the 171-byte family
/// (`--reserve FILE`, `--form reserve-backed`) are refused: that family moved to contracts/legacy/ on 7 December 2026.
pub fn book_cmd(a: &Args) -> R<()> {
    a.only(&["dir", "market", "reserve", "committee", "judge-stake", "price", "price-file", "feed", "now", "form", "node", "daa", "fee-bps"])?;
    // (The taker's filter by fee, docs/DESIGN-ONE-BOOK.md, 6: the lines whose fee their taker would pay is at most
    // --fee-bps basis points a day, read as an order's number (below zero: only the lines that pay it at least that
    // much); 0 by default, a default order's bound. --fee-max is the network fee's cap of the commands that send.)
    let fee_max = fee_bps(a)?.unwrap_or(0);
    let form = a.get("form").unwrap_or("any");
    if form == "reserve-backed" || a.has("reserve") {
        return Err(legacy_171("`book --reserve` or `book --form reserve-backed` (the book of a reserve)"));
    }
    if !["any", "bilateral"].contains(&form) {
        return Err(format!("--form is any or bilateral, not `{form}`"));
    }
    // (Decision 56 of docs/DESIGN-OPTIONS.md: a market whose book moved lists the new book; its own takes no new order.)
    if let Some(m) = crate::ccmds::book_moved(a.need("market")?)? {
        let old = a.need("market")?.to_string();
        if !std::path::Path::new(&m.file).exists() {
            return Err(format!("the book of {old} moved to {} (market {}), a file not found here: give `book --market` the new market's file", m.file, kpf_protocol::error::to_hex(&m.id)));
        }
        println!("the book of {old} moved to {} (market {}, committee {}): it takes no new order, and the new book is listed (the old book's orders may be cancelled; its positions are not moved)", m.file, kpf_protocol::error::to_hex(&m.id), kpf_protocol::error::to_hex(&m.committee));
        let mut b = a.clone();
        b.set("market", &m.file);
        return book_cmd(&b);
    }
    let index = crate::reserve_cmds::index_of(a)?;
    let scale = crate::ccmds::market_parts(a.need("market")?)?.3;
    let (mut rows, mut aside): (Vec<BookRow>, Vec<String>) = (vec![], vec![]);
    crate::bilateral_cmds::book_rows(a, &mut rows, &mut aside)?;
    crate::either_cmds::book_rows(a, &mut rows, &mut aside)?;
    let all = rows.len();
    let crossed = crossed_apart(&rows);
    rows.retain(|r| r.taker_fee.unwrap_or(0) <= fee_max);
    // (Review IR20-6: `book` and `buy` agree. A line `buy` or `sell` at the same --fee-bps would not take is marked, and
    // why: by its fee (`trade_takes`), or as an order behind a reserve before its rest's end.)
    let flag = fee_bps(a)?;
    let unbought = |r: &BookRow| -> Option<String> {
        let fee = r.taker_fee.filter(|m| !trade_takes(flag, *m)).map(|m| trade_fee_passed(flag, m));
        match (fee, &r.passed) {
            (Some(f), Some(p)) => Some(format!("{f}; {p}")),
            (Some(f), None) => Some(f),
            (None, p) => p.clone(),
        }
    };
    let hidden = all - rows.len();
    let over = |p: i128| index.map(|i| format!("  {:+.2} %", (p as f64 / i as f64 - 1.0) * 100.0)).unwrap_or_default();
    // (How deep each line's object is: settled from `follow::SETTLE_DAA`, at `--daa` or the node's present.)
    let now: Option<u64> = match a.get("now").or_else(|| a.get("daa")) {
        Some(d) => Some(d.parse().map_err(|_| "--now is the chain's DAA score".to_string())?),
        None => match crate::cmds::connect(a)? {
            Some(mut n) => Some(n.check_network()?),
            None => None,
        },
    };
    // (Best first, as the help says: the lowest ask, the highest bid (review T37-14); at one price the line whose object
    // landed first, which would rest: price, then time, one book a market (docs/DESIGN-ONE-BOOK.md, 6).)
    let side = |ask: bool| {
        let mut v: Vec<&BookRow> = rows.iter().filter(|r| r.ask == ask).collect();
        if ask {
            v.sort_by_key(|r| (r.unit, r.landed.unwrap_or(u64::MAX)));
        } else {
            v.sort_by_key(|r| (std::cmp::Reverse(r.unit), r.landed.unwrap_or(u64::MAX)));
        }
        for r in v {
            let first = match &r.reserve {
                Some(n) => format!("reserve {n}"),
                None => "isolated".into(),
            };
            let second = r.fee.clone().unwrap_or_else(|| "no fee".into());
            println!("  {:>14} KAS{}  {:>10} unit(s)  {first:<20} {second:<22} {}; {}", fmt_kas(r.unit), over(r.unit), fmt_units(r.units as i128, scale as i128), r.what, crate::follow::depth_said(r.landed, now));
            if let Some(why) = unbought(r) {
                println!("  {:>14}     NOT TAKEN by `buy` or `sell`{}: {why}", "", if flag.is_some() { " at this --fee-bps" } else { " with no --fee-bps" });
            }
        }
    };
    println!("ASKS (to buy: to have a long, or to be out of a short)");
    side(true);
    println!("BIDS (to sell: to have a short, or to be out of a long)");
    side(false);
    println!("each line says its two switches: isolated (no reserve, a bilateral position) or the reserve that backs it; no fee, or the fee its taker pays a day");
    println!("each line says how deep its object is: settled at {} DAA deep (a reorganization can still undo what is not; the folder that `registry sync` keeps follows it)", crate::follow::SETTLE_DAA);
    println!("ONE BOOK A MARKET (docs/DESIGN-ONE-BOOK.md): every order crosses every other, a side in the position or behind a reserve, with a fee or without. Ranked by the price a unit alone, at one price the line that landed first (which rests: its limit is the price and its number the fee written); the fee a day is beside the price and never in the rank, so prices may invert between fee levels; said as the line's taker pays it: of a resting order, the fee it asks and the fee written; an order's tip and the counter margin it asks are beside it too; an order of other terms, library or registry than yours is listed, and `buy` and `sell` pass it over. A line `buy` or `sell` would not take is marked NOT TAKEN, with why: with no --fee-bps they take only lines of no fee, with --fee-bps N the lines within N either way; an order behind a reserve from its rest's end, its reserve's file in the folder");
    if hidden > 0 {
        println!("NOT SHOWN: {hidden} line(s) whose fee their taker would pay is above --fee-bps {} bp a day (--fee-bps N, as an order's: the most you would pay a day; a line that pays you shows at 0 or more; below zero only the lines that pay you at least that much)", bp2(fee_max));
    }
    for line in crossed {
        println!("{line}");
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
    if let Some(note) = crate::bilateral_cmds::fee_books_note(a.need("market")?) {
        println!("NOTE: {note}");
    }
    crate::reserve_cmds::feed_held(a)?;
    for x in aside {
        println!("beside the book: {x}");
    }
    Ok(())
}
