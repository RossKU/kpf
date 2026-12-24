//! Options with the holder behind its reserve, step O3a of docs/DESIGN-OPTIONS.md (4.2; "As built, O3a"): a position of
//! the 249 form with one option leg whose holder, side A, is behind its reserve and whose writer, side B, is in the
//! position. The match (`KpfOrderMatchBehindOption.match`) and the end of a series' order that names a reserve (`end`),
//! and the two ends of a statement (`KpfBiAnswerWithdrawOptionBehind`, `KpfBiAnswerCloseOptionBehind`), each as its
//! script computes it, by the engine's arithmetic where a verdict reads it (`None` where the script fails whatever
//! verdict it is given). The statement (`KpfBiStateOptionBehind`), its rows, its prices and its companion are O1's
//! (`option_stmt`), which branch to here where the position is of this form (`OptionBilateral::behind`).
//!
//! The leg is never entered again on this form: the holder's gain stays in the writer's margin until the end, so the
//! reserve is asked nothing and risks nothing (4.2). A withdrawal is the writer's alone; a step pays the holder's key
//! its due on the cut, scaled as the cut is of the greater notional, and the fee; an end writes a note of no legs to the
//! holder's reserve (`holder_note`), which `KpfResApplyLeftBilateral` applies as coins brought to it, holding the least
//! the position held for the holder, its due and a liquidation's fee, and pays the writer the rest at its key.

use crate::bilateral::{engine, first_landing, match_price, match_stamp, side_birth, Bilateral, BilateralOrder, BilateralRest, MARK, NOTE_MIN, PAY_MIN};
use crate::committee::blake2b;
use crate::cross::{XTerms, SIDE_A, SIDE_B};
use crate::either::{EitherNote, EitherOrder, EitherRest, BEHIND_LEAST, NOTE_BEHIND};
use crate::error::{Error, Result};
use crate::ledger::{Key, OF_CALLS, OF_PUTS};
use crate::option_stmt::{RiskHead, FEE_MIN, KIND_CLOSE, KIND_LIQUIDATE, KIND_WITHDRAW};
use crate::options::{bond_base, Leg, OptionBilateral, Series};
use crate::reserve::{Reserve, ReserveRow, RowHead, RESERVE_ROWS};
use crate::state::{sm8, BPS, LONG, SHORT};
use crate::thin::{Out, Outs, PosWithdraw, Row};

/// The first number of a ledger note.
const NOTE_TAG: i64 = 12;

fn i9(v: i64) -> Vec<u8> {
    [&[0x08][..], &sm8(v)].concat()
}
fn p33(h: &[u8; 32]) -> Vec<u8> {
    [&[0x20][..], &h[..]].concat()
}
fn no<T>(why: impl Into<String>) -> Result<T> {
    Err(Error::Invalid(why.into()))
}
fn small(v: i128) -> Result<i64> {
    i64::try_from(v).map_err(|_| Error::Invalid("a number beyond 64 bits".into()))
}
fn rd(b: &[u8], at: usize) -> Option<i64> {
    b.get(at..at.checked_add(8)?).map(crate::state::int8)
}

// ---------------------------------------------------------------- the match and an order's end

/// A match of a series' book whose holder's order names its reserve (`KpfOrderMatchBehindOption.match`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OptionMatchedBehind {
    pub position: OptionBilateral,
    /// The premium moved from the holder's order into the writer's margin.
    pub premium: i64,
    /// The two tips' shares: whoever sends the match has them.
    pub tips: i64,
    pub long: EitherRest,
    pub short: BilateralRest,
}

/// `KpfOrderMatchBehindOption.match` (4.2): the holder's order `long` (it names its reserve, holding `long_value`) and the
/// writer's `short` (naming none, holding `short_value`) of the series `s`, whose outputs landed at `landed`, matched for
/// `n` units at the premium `x` a unit, the resting order's limit. The holder's order brings the premium of the units and
/// one least (`BEHIND_LEAST`) out of its margin; the writer brings its share. Refuses what the script refuses: the rules
/// of `options::option_match` of the series, the price, the asks and the base, and a holder's order that names no
/// reserve, whose margin is short of the premium and a least, or whose rest keeps no least.
#[allow(clippy::too_many_arguments)]
pub fn option_match_behind(s: &Series, long: &EitherOrder, long_value: i64, short: &BilateralOrder, short_value: i64, n: i64, x: i64, landed: [i64; 2]) -> Result<OptionMatchedBehind> {
    s.check()?;
    let h = s.hash();
    if long.tpl != h || short.tpl != h {
        return no("the two orders are not of this series' book");
    }
    if !long.behind() {
        return no("the holder's order names no reserve: its match is KpfOrderMatchOption's");
    }
    if long.check().is_err() || short.check().is_err() || long.side_way() != LONG || short.side_way() != SHORT {
        return no("a match takes a buying order (the holder's, behind its reserve) and a selling one (the writer's, in the position)");
    }
    if long.owner == short.owner {
        return no("the two orders are one key's");
    }
    if long.fee != 0 || short.fee != 0 {
        return no("an order of a series has no fee (docs/DESIGN-OPTIONS.md 2.5)");
    }
    if n <= 0 || n > long.left || n > short.left {
        return no("the units matched are above zero and within what both orders have left");
    }
    if (n < long.min_fill && n != long.left) || (n < short.min_fill && n != short.left) {
        return no("a match takes each order's min fill, or all it has left");
    }
    let first = [first_landing(long.first, landed[0]), first_landing(short.first, landed[1])];
    if s.day <= first[0] || s.day <= first[1] {
        return no(format!("the day DAA {} is not after both orders' first landings ({} and {})", s.day, first[0], first[1]));
    }
    let at = match_price(long.price, short.price, first);
    if x != at || x > long.price || x < short.price {
        return no(format!("the premium a unit is the resting order's limit, {at} sompi"));
    }
    if x > s.premium_bound() {
        return no(format!("the premium a unit is at most {} sompi (docs/DESIGN-OPTIONS.md 2.4, 6)", s.premium_bound()));
    }
    s.terms.script_check()?;
    if !s.terms.leg_ok(n) {
        return no("the leg is beyond what is computed at its market's limit");
    }
    let mmr = s.terms.t.mmr_bps;
    let birth = [side_birth(&long.seed, landed[0]), side_birth(&short.seed, landed[1])];
    let premium = small(s.premium(n, x))?;
    if premium <= 0 {
        return no("the premium of the units is above nothing");
    }
    // (The holder brings the premium and one least out of its order's margin; its tip's share as any order's.)
    let lb = premium + BEHIND_LEAST;
    if long.margin < lb {
        return no(format!("the holder's order's margin, {} sompi, does not hold the premium of {premium} sompi and a least of 1 KAS: the match is refused", long.margin));
    }
    let lt = crate::bilateral::share(long.tip, n, long.left);
    let lv = long_value - lb - lt;
    if lv < 0 {
        return no("the holder's order holds less than what the match takes of it");
    }
    let lrest = if long.left - n > 0 {
        if lv < NOTE_MIN || long.margin - lb < BEHIND_LEAST {
            return no("what rests of the holder's order holds a note's least and keeps a least of 1 KAS in its margin");
        }
        EitherRest::Order(EitherOrder { left: long.left - n, margin: long.margin - lb, tip: long.tip - lt, first: first[0], seed: birth[0], ..*long }, lv)
    } else if lv >= PAY_MIN {
        EitherRest::Back(lv)
    } else {
        EitherRest::Nothing
    };
    let (bm, sf, srest) = short.filled(short_value, n)?;
    let srest = match srest {
        BilateralRest::Order(o, v) => BilateralRest::Order(BilateralOrder { first: first[1], seed: birth[1], ..o }, v),
        r => r,
    };
    if bm <= 0 {
        return no("the writer brings margin");
    }
    let ns = small(s.notional(n, x))?;
    let up = |r: i64| crate::bilateral::rate_up(ns, r.max(mmr));
    if bm < up(long.counter_margin) {
        return no(format!("the writer's share before the premium, {bm} sompi, is below what the holder asks of N_s, {} sompi", up(long.counter_margin)));
    }
    if long.counter_margin > 0 && long.counter_margin.max(mmr) > short.margin_cap.max(mmr) {
        return no("the holder asks more counter margin than the writer's cap accepts");
    }
    if short.counter_margin > 0 && short.counter_margin.max(mmr) > long.margin_cap.max(mmr) {
        return no("the writer asks more counter margin than the holder's cap accepts");
    }
    let ca = if long.counter_margin > 0 { up(long.counter_margin) } else { 0 };
    let cb = if short.counter_margin > 0 { up(short.counter_margin) } else { 0 };
    let base = bond_base(bm + premium, ns, long.margin_cap, mmr);
    let x183 = Bilateral {
        t: s.terms.t,
        legs: vec![],
        a_key: long.owner,
        b_key: short.owner,
        a_margin: 0,
        b_margin: bm + premium,
        cooldown: 0,
        dispute_period: s.terms.dispute_period,
        bond_bps: s.terms.bond_bps,
        a_counter_margin: ca,
        b_counter_margin: cb,
        birth,
        count: 1 + if long.marked() && short.marked() { MARK } else { 0 },
        a_cooldown: 0,
        b_cooldown: 0,
        fees: vec![],
    }
    .stamped(match_stamp(landed[0].max(0) as u64, landed[1].max(0) as u64));
    Ok(OptionMatchedBehind { position: OptionBilateral { x: x183, legs: vec![s.leg(n, x)], base, sid_a: long.sid, sid_b: [0; 32] }, premium, tips: lt + sf, long: lrest, short: srest })
}

/// Who may end a series' order that names a reserve by `KpfOrderMatchBehindOption.end`, and when: its owner at any time
/// where it is a holder's (no reserve is spent by its match), and from its landing and 1,200 DAA (its rest and open
/// minute) where it is a writer's; anyone from its expiry, keeping one min fill's share of the tip. Returns the earliest
/// DAA it may be ended at and what the sender keeps; refused where it names no reserve, or of anyone with no expiry.
pub fn order_end(o: &EitherOrder, value: i64, _landed: i64, by_owner: bool) -> Result<(i64, i64)> {
    if !o.behind() {
        return no("an order that names no reserve is cancelled and refunded by KpfOrderCancel");
    }
    if o.side_way() == SHORT {
        return no("a writer's order naming its reserve is firm: its end shows its reserve and a copy of the take (order_end_firm, decision 103)");
    }
    if by_owner {
        return Ok((0, 0));
    }
    refund_of(o, value)
}

/// Anyone's end of a series' order naming a reserve from its expiry: the expiry, and what the sender keeps, one min
/// fill's share of the tip, a note's least left to the owner.
fn refund_of(o: &EitherOrder, value: i64) -> Result<(i64, i64)> {
    if o.expiry <= 0 {
        return no("anyone ends an order from its expiry, and this one has none");
    }
    if value < NOTE_MIN || o.left <= 0 {
        return no("the order holds a note's least and has units left");
    }
    let u = o.min_fill.clamp(1, o.left);
    let k = ((o.tip / o.left) * u + ((o.tip % o.left) * u) / o.left).min(value - NOTE_MIN);
    Ok((o.expiry, k))
}

// ---------------------------------------------------------------- the note to the holder's reserve

/// The note an end writes to the holder's reserve `sid` (kind 33): of no legs, side, payee or key, asking nothing, so
/// that `KpfResApplyLeftBilateral` brings what it holds beyond its least into that reserve as coins.
pub fn holder_note(sid: &[u8; 32]) -> [u8; 32] {
    let z = [0u8; 32];
    blake2b(&[i9(NOTE_TAG), p33(sid), i9(NOTE_BEHIND), p33(&z), i9(0), p33(&z), p33(&z), i9(0)].concat())
}

// ---------------------------------------------------------------- the ends

/// The last row of a trace where its chain is the root, zeros otherwise (as the ends read it).
fn last_row(on: &OptionBilateral, tk: &PosWithdraw) -> Row {
    let root = on.legs_root();
    tk.rows.last().copied().filter(|r| r.g == root).unwrap_or(Row::ZERO)
}

/// Whether the position is of the cell a as the ends hold it: side A behind, side B in the position.
fn of_form(on: &OptionBilateral) -> bool {
    on.holder_behind() && !on.writer_behind()
}

/// What `KpfBiAnswerWithdrawOptionBehind` makes of a withdrawal (kind 2) or a step (kind 3 with a cut) of `t0` saying
/// `tk` on `on` (as it binds it), with the companion's head `hd`: `None` where the script fails whatever verdict it is
/// given; else its verdict before the outputs' hash, the outputs it holds the statement to where that is right, and the
/// position the first of them is.
#[allow(clippy::too_many_arguments)]
pub(crate) fn withdraw_made(on: &OptionBilateral, kind: i64, t0: i64, tk: &PosWithdraw, stater_key: &[u8; 32], held: i64, hd: &RiskHead) -> Option<(bool, Vec<u8>, OptionBilateral)> {
    use engine::{add, div, mul, rate_down, rem, scaled_up, sub};
    if on.writer_behind() {
        // (The cell b, step O3b: the holder's mark.)
        return mark_made(on, kind, tk, stater_key, held, hd);
    }
    let said = tk.said();
    if said.len() < 116 {
        return None;
    }
    let (side, amount, skip) = (rd(&said, 0)?, rd(&said, 8)?, rd(&said, 16)?);
    if kind != KIND_WITHDRAW && kind != KIND_LIQUIDATE {
        return None;
    }
    if kind == KIND_LIQUIDATE && (skip != 0 || rd(&said, 108)? == 0) {
        return None;
    }
    let x = &on.x;
    let mv = on.moving();
    let n = tk.rows.len() as i64;
    let root = on.legs_root();
    let row = last_row(on, tk);
    let mut ok = skip == 0 && row.g == root && row.wa >= 0 && row.wb >= 0 && rem(x.count, MARK)? == n && n == 1 && hd.fine == 1 && side == SIDE_B && of_form(on);
    let bm = x.b_margin;
    if held < add(bm, BEHIND_LEAST)? {
        ok = false;
    }
    let am = row.gain.min(bm).max(0);
    let due = sub(bm, am)?;
    let nw = row.wa.max(row.wb);
    let mut u = if kind == KIND_WITHDRAW { 0 } else { rd(&said, 108)? };
    u = mul(u, ok as i64)?;
    let (mut ca, mut cb, mut bs, mut fp, mut wu, mut wv) = (x.a_counter_margin, x.b_counter_margin, on.base, 0, 0, 0);
    if u != 0 {
        if rd(&said, 100)? != 1 {
            ok = false;
        }
        let xp = rd(&said, 116)?;
        let sc = rd(&said, 91)?;
        wu = engine::worth(u, xp, sc)?;
        wv = engine::worth(sub(u, 1)?, xp, sc)?;
        let k = add(div(nw, 2_147_483_648)?, 1)?;
        let nk = div(nw, k)?;
        let mk = div(sub(add(sub(nw, wu)?, k)?, 1)?, k)?.min(nk);
        ca = scaled_up(ca, nk, mk)?;
        cb = scaled_up(cb, nk, mk)?;
        bs = scaled_up(bs, nk, mk)?;
        fp = add(sub(am, scaled_up(am, nk, mk)?)?, amount)?;
        if fp < PAY_MIN {
            fp = 0;
        }
        if sub(bm, fp)? < 0 {
            ok = false;
        }
    }
    if kind == KIND_WITHDRAW {
        let floor = hd.lsn.max(hd.ws).max(ca).min(due);
        if x.b_key != *stater_key || amount < PAY_MIN || sub(due, amount)? < floor || due < hd.lsq {
            ok = false;
        }
    } else {
        if x.a_key != *stater_key || due >= hd.lsq {
            ok = false;
        }
        let liq = x.t.liq_fee_bps;
        let most = rate_down(nw, liq)?;
        let fee = |w: i64| -> Option<i64> { Some(rate_down(w, liq)?.max(FEE_MIN).min(most)) };
        let f1 = fee(wu)?;
        if amount != f1 || sub(due, f1)? < hd.csu || sub(due, fee(wv)?)? >= hd.csv {
            ok = false;
        }
    }
    let mut after = on.clone();
    let mut due2 = vec![];
    if ok {
        if kind == KIND_WITHDRAW {
            after.x.b_margin = sub(bm, amount)?;
            due2 = [vec![0x00], after.hash().to_vec(), sm8(sub(held, amount)?).to_vec(), vec![0x01], stater_key.to_vec(), sm8(amount).to_vec()].concat();
        } else {
            let t7 = add(add(add(t0, rd(&mv, 94)?)?, rd(&mv, 103)?)?, 1)?;
            let t7 = sub(add(t7, 1)?, rem(t7, 2)?)?;
            after.x.a_cooldown = t7;
            after.x.b_margin = sub(bm, fp)?;
            after.x.a_counter_margin = ca;
            after.x.b_counter_margin = cb;
            after.base = bs;
            let mut leg: Leg = on.legs[0];
            leg.size = sub(leg.size, u)?;
            after.legs = vec![leg];
            due2 = [vec![0x00], after.hash().to_vec(), sm8(sub(held, fp)?).to_vec()].concat();
            if fp > 0 {
                due2.extend([vec![0x01], stater_key.to_vec(), sm8(fp).to_vec()].concat());
            }
        }
    }
    Some((ok, due2, after))
}

/// What `KpfBiAnswerCloseOptionBehind` makes of a liquidation (kind 3) or a close (kind 4) of `tk` on `on` (as it binds
/// it), with the companion's head `hd`: `None` where the script fails whatever verdict it is given; else its verdict
/// before the outputs, what the note to the reserve behind holds beyond its least (`c`: what the side in the position
/// pays, its loss and the fee, and a due of its below a payment), the due of the side in the position paid at its key,
/// and, in the cell a, the fee; in the cell b (step O3b, where a close has no fee), what the note asks the writer's
/// reserve, the holder's gain where it won.
pub(crate) fn close_made(on: &OptionBilateral, kind: i64, tk: &PosWithdraw, stater_key: &[u8; 32], held: i64, hd: &RiskHead) -> Option<(bool, i64, i64, i64)> {
    use engine::{add, rate_down, rem, sub};
    let said = tk.said();
    if said.len() < 116 {
        return None;
    }
    let (side, amount, named) = (rd(&said, 0)?, rd(&said, 8)?, rd(&said, 16)?);
    // (The leg named is read less the called mark, step O3b.)
    let skip = rem(named, crate::option_stmt::CALLED)?;
    let mut cuts = false;
    if named == 0 && rd(&said, 108)? != 0 {
        if kind != KIND_CLOSE {
            return None;
        }
        cuts = true;
    }
    if kind != KIND_LIQUIDATE && kind != KIND_CLOSE {
        return None;
    }
    let x = &on.x;
    let n = tk.rows.len() as i64;
    let root = on.legs_root();
    let row = last_row(on, tk);
    let (worth, worth2) = (row.wa, row.wb);
    let bb = on.writer_behind();
    let cell = if bb { !on.holder_behind() } else { on.holder_behind() };
    let mut ok = !cuts && row.g == root && worth >= 0 && worth2 >= 0 && rem(x.count, MARK)? == n && n == 1 && hd.fine == 1 && skip == 1 && (side == SIDE_A || side == SIDE_B) && cell;
    let wk = worth.max(worth2);
    // (The side in the position: the writer in the cell a, the holder in the cell b. What it pays is its loss as far as
    // its margin goes.)
    let p = if bb { SIDE_A } else { SIDE_B };
    let mp = if bb { x.a_margin } else { x.b_margin };
    if held < add(mp, BEHIND_LEAST)? {
        ok = false;
    }
    let gp = if p == SIDE_B { sub(0, row.gain)? } else { row.gain };
    let mut c = sub(0, gp)?.max(0).min(mp);
    let mine = sub(mp, c)?;
    let mut fee = 0;
    if kind == KIND_LIQUIDATE {
        if bb || side != SIDE_B || x.a_key != *stater_key || mine >= hd.lsq {
            ok = false;
        }
        let whole = rate_down(wk, x.t.liq_fee_bps)?;
        fee = whole.min(mine);
        if whole > FEE_MIN && hd.found != 0 {
            ok = false;
        }
    } else if !bb && side == SIDE_B && mine < hd.lsn {
        ok = false;
    }
    if amount != fee {
        ok = false;
    }
    c = add(c, fee)?;
    let mut due = sub(mp, c)?;
    if due < PAY_MIN {
        c = add(c, due)?;
        due = 0;
    }
    Some((ok, c, due, if bb { gp.max(0) } else { fee }))
}

/// The entries of an end on this form: the note to the reserve behind holding its least and `c`, then the due `due` of
/// the side in the position at its key where it is a payment. In the cell a the note is the holder's, of no legs; in the
/// cell b (step O3b) the writer's, of the leg's root, asking `asked` for the holder's key (`written_note`).
pub fn close_outs(on: &OptionBilateral, c: i64, due: i64) -> Option<Outs> {
    close_outs_asking(on, c, due, 0)
}

/// `close_outs` of a note that asks `asked` (the cell b).
pub fn close_outs_asking(on: &OptionBilateral, c: i64, due: i64, asked: i64) -> Option<Outs> {
    let (to, key) = if on.writer_behind() { (written_note(on, asked).hash(), on.x.a_key) } else { (holder_note(&on.sid_a), on.x.b_key) };
    let mut v = vec![Out { key: false, to, value: BEHIND_LEAST.checked_add(c)? }];
    if due >= PAY_MIN {
        v.push(Out { key: true, to: key, value: due });
    }
    Outs::of(&v)
}

/// The verdict of point 0 on this form (`option_stmt::end_judged` of a position of it).
#[allow(clippy::too_many_arguments)]
pub(crate) fn end_judged(on: &OptionBilateral, kind: i64, t0: i64, tk: &PosWithdraw, stater_key: &[u8; 32], outs: &Outs, held: i64, hd: &RiskHead) -> Option<bool> {
    if kind == KIND_WITHDRAW || crate::option_stmt::is_step(kind, tk) {
        let (ok, due2, _) = withdraw_made(on, kind, t0, tk, stater_key, held, hd)?;
        return Some(ok && due2 == outs.bytes());
    }
    let (ok, c, due, f) = close_made(on, kind, tk, stater_key, held, hd)?;
    let asked = if on.writer_behind() { f } else { 0 };
    Some(ok && close_outs_asking(on, c, due, asked).is_some_and(|o| o.bytes() == outs.bytes()))
}

/// Whether the position is one a statement of this form takes, as `KpfBiStateOptionBehind` holds it: one side behind,
/// one leg, no margin of the side behind.
pub fn takes(on: &OptionBilateral) -> bool {
    let cell = if on.writer_behind() { !on.holder_behind() && on.x.b_margin == 0 } else { on.holder_behind() && on.x.a_margin == 0 };
    cell && on.legs.len() == 1 && on.x.count % MARK == 1
}

/// The holder's due at the prices of a row and the writer's: what the writer's margin holds of the holder's gain, and
/// the rest.
pub fn dues(on: &OptionBilateral, row: &Row) -> (i64, i64) {
    let am = row.gain.min(on.x.b_margin).max(0);
    (am, on.x.b_margin - am)
}

// ---------------------------------------------------------------- the companion's head on this form

/// The companion's head of a statement on this form: O1's `KpfBiRiskOption`, which takes the 249 bytes and reads their
/// first 183 (`option_stmt::risk_head`).
pub fn risk_head(on: &OptionBilateral, kind: i64, t0: i64, said: &[u8]) -> Option<RiskHead> {
    crate::option_stmt::risk_head(on, kind, t0, said)
}

// ---------------------------------------------------------------- the writer behind its reserve (O3b)

/// The key of a written option's row in its writer's reserve (decision 93 of docs/DESIGN-OPTIONS.md, "As built, O3b"):
/// its market, its day, what it is of (1 calls, 2 puts) and its strike. One series a row; a reserve has four rows of
/// markets and series together.
pub fn written_key(l: &Leg) -> Key {
    Key { market: l.market, day: l.day, of: if l.is_call() { OF_CALLS } else { OF_PUTS }, strike: l.strike() }
}

/// The row head of a written option: its key, its scale and its market's limit.
pub fn written_head(l: &Leg) -> RowHead {
    RowHead { key: written_key(l), scale: l.scale, price_max: l.price_max }
}

/// The entry a reserve counts a written option at (decision 94): its entry `e` held to the strike's side, a call's at K
/// at the least and a put's at K at the most. Its basis and its row's entries move with it, so that what the owner's
/// withdrawal keeps (`either::kept`) is what the option can still owe: of a call the limit less it, of a put it.
pub fn held_entry(l: &Leg, e: i64) -> i64 {
    if l.is_call() {
        e.max(l.strike())
    } else {
        e.min(l.strike())
    }
}

/// A written option's units in its writer's reserve: a call short, a put long.
pub fn written_units(l: &Leg) -> i64 {
    if l.is_call() {
        -l.size
    } else {
        l.size
    }
}

/// What the floor and the gate count a written option at, of the entry `e`: its counted entry and, of a call, its
/// premium (4.3: (K + x) n for a call, K n for a put, at the take).
fn floor_price(l: &Leg, e: i64) -> Option<i64> {
    held_entry(l, e).checked_add(if l.is_call() { l.premium } else { 0 })
}

/// A written option's floor at the entry `e` as a take or a mark adds it: the floor's rate (the maintenance, 5 % at the
/// least) of its notional at `floor_price`, rounded up (decision 95).
pub fn written_floor_in(t: &XTerms, l: &Leg, e: i64) -> Option<i64> {
    crate::backed::rate_up(crate::backed::worth(l.size, l.scale, floor_price(l, e)?)?, crate::either::floor_bps(t))
}

/// The same as a payer or a mark takes it off, rounded down.
pub fn written_floor_out(t: &XTerms, l: &Leg, e: i64) -> Option<i64> {
    crate::backed::rate_down(crate::backed::worth(l.size, l.scale, floor_price(l, e)?)?, crate::either::floor_bps(t))
}

/// The row a reserve takes the written option `l` in: the series' own, else the first of no market.
pub fn written_row(rs: &Reserve, l: &Leg) -> Option<usize> {
    let head = written_head(l);
    let rows = &rs.rows;
    (0..RESERVE_ROWS).find(|r| rows[*r].head() == head).or_else(|| (0..RESERVE_ROWS).find(|r| rows[*r] == ReserveRow::EMPTY))
}

/// `KpfResTakeOption`'s ledger: the reserve `rs` with the written option `l` (side A holds it: code 3 or 5) in its row
/// `r`, the transaction bringing `added` coins into its output (the premium: the match holds it there). Refused as the
/// script refuses it: called; the row another series' or one of no market where the series has one; beyond bounds; the
/// gate over every row (the option's row at K and the premium for a call, at K for a put, every other row at what its
/// legs were entered at: `either::others_need`); the floors with the option's (`written_floor_in` at K). The row's
/// entries and the basis take the option's notional at K, a call's below nothing.
pub fn take_written(rs: &Reserve, l: &Leg, r: usize, added: i64) -> Result<Reserve> {
    use crate::bilateral::{rate_up, worth};
    let no = |why: &str| Err(Error::Invalid(format!("the reserve does not take the option: {why}")));
    if rs.called != 0 {
        return no("it is called");
    }
    if added < 0 {
        return no("its output holds what its input held, or more");
    }
    let Some(held) = rs.held.checked_add(added) else { return no("its books are beyond what is counted") };
    if r >= RESERVE_ROWS {
        return no("it has four rows");
    }
    if !l.is_option() || l.holder() != SIDE_A || l.size <= 0 || l.scale <= 0 || l.strike() <= 0 || l.day <= 0 {
        return no("a written option has side A its holder, units, a scale, a strike and a day");
    }
    let head = written_head(l);
    let row = rs.rows[r];
    if row.head() != head && (row != ReserveRow::EMPTY || rs.rows.iter().any(|x| x.key == head.key)) {
        return no("the row is another series', or the series has a row of its own");
    }
    if row.head() != head && !head.key.well_made() {
        return no("a market of which a number of the id is nothing written below zero has no row");
    }
    let net = row.net.checked_add(written_units(l)).filter(|n| (-crate::cross::MARGIN_MAX..=crate::cross::MARGIN_MAX).contains(n));
    let gross = row.gross.checked_add(l.size).filter(|g| *g <= crate::cross::MARGIN_MAX);
    let (Some(net), Some(gross), Some(xg)) = (net, gross, floor_price(l, l.strike())) else { return no("its books are beyond what is counted") };
    let wl = worth(l.size, l.strike(), l.scale);
    let basis = if l.is_call() { rs.basis.checked_sub(wl) } else { rs.basis.checked_add(wl) };
    let Some(basis) = basis else { return no("its books are beyond what is counted") };
    let need = rate_up(worth(net.abs(), xg, l.scale), rs.t.mmr_bps + rs.t.g_bps) + rate_up(worth(gross, xg, l.scale), crate::reserve::gross_rate_up(&rs.t));
    let Some(all) = crate::either::others_need(rs, r).and_then(|o| o.checked_add(need)) else { return no("its books are beyond what is counted") };
    if held - rs.owed < all {
        return no("the gate over every row: what the reserve holds, the premium among it, less what it owes, is below the requirement of the option's row at K and the premium (a put's at K) and every other row at what its legs were entered at");
    }
    if crate::either::asks_past(rs, r, &head, gross) {
        return no(crate::either::ASKS_REFUSAL);
    }
    let Some(floors) = written_floor_in(&rs.t, l, l.strike()).and_then(|e| rs.floors().checked_add(e)) else { return no("its books are beyond what is counted") };
    if held - rs.owed < floors {
        return no("the floors: what the reserve holds, less what it owes, is below the floors of its legs with this option's (5 % of K and the premium of a call, of K of a put, or the maintenance where higher)");
    }
    let Some(entered) = row.entered.checked_add(wl) else { return no("its books are beyond what is counted") };
    let mut s = *rs;
    s.rows[r] = ReserveRow { entered, ..ReserveRow::of(head, net, gross) };
    s.basis = basis;
    s.held = held;
    Ok(s.with_floors(floors))
}

/// A match of a series' book whose writer's order names its reserve (`KpfOrderMatchBehindOption.write`, beside
/// `KpfResTakeOption.take`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OptionWritten {
    pub position: OptionBilateral,
    /// The premium moved from the holder's share into the writer's reserve.
    pub premium: i64,
    /// The two tips' shares: whoever sends the match has them.
    pub tips: i64,
    pub long: EitherRest,
    pub short: EitherRest,
    /// The writer's reserve after its take, the premium in it.
    pub reserve: Reserve,
    /// The row it takes the option in.
    pub row: usize,
}

/// `KpfOrderMatchBehindOption.write` (4.3): the holder's order `long` (naming no reserve, taking a side behind: direction
/// 21 or 31, holding `long_value`) and the writer's `short` (naming its reserve `rs`, holding `short_value`) of the
/// series `s`, whose outputs landed at `landed`, matched for `n` units at the premium `x` a unit, the resting order's
/// limit, the reserve taking the option in its row `r`. The holder brings its share of margin, which holds the premium;
/// the premium goes into the reserve; the writer's order brings one least. Refuses what the scripts refuse.
#[allow(clippy::too_many_arguments)]
pub fn option_match_written(s: &Series, long: &EitherOrder, long_value: i64, short: &EitherOrder, short_value: i64, n: i64, x: i64, landed: [i64; 2], rs: &Reserve, r: usize) -> Result<OptionWritten> {
    s.check()?;
    let h = s.hash();
    if long.tpl != h || short.tpl != h {
        return no("the two orders are not of this series' book");
    }
    if long.behind() || !short.behind() {
        return no("the writer's order names its reserve and the holder's none: its match is KpfOrderMatchBehindOption.write");
    }
    if long.check().is_err() || short.check().is_err() || long.side_way() != LONG || short.side_way() != SHORT {
        return no("a match takes a buying order (the holder's, in the position) and a selling one (the writer's, behind its reserve)");
    }
    if !long.takes_behind() {
        return no("the holder's order faces a side behind only where it says so (direction 21, or 31 with the mark): its payoff is the writer's reserve's to pay");
    }
    if long.owner == short.owner {
        return no("the two orders are one key's");
    }
    if long.fee != 0 || short.fee != 0 {
        return no("an order of a series has no fee (docs/DESIGN-OPTIONS.md 2.5)");
    }
    if rs.sid != short.sid || rs.owner != short.owner {
        return no("the reserve is not the one the writer's order names, or not its owner's");
    }
    short.exposed(&s.terms.t, landed[1])?;
    if n <= 0 || n > long.left || n > short.left {
        return no("the units matched are above zero and within what both orders have left");
    }
    if (n < long.min_fill && n != long.left) || (n < short.min_fill && n != short.left) {
        return no("a match takes each order's min fill, or all it has left");
    }
    let first = [first_landing(long.first, landed[0]), first_landing(short.first, landed[1])];
    if s.day <= first[0] || s.day <= first[1] {
        return no(format!("the day DAA {} is not after both orders' first landings ({} and {})", s.day, first[0], first[1]));
    }
    let at = match_price(long.price, short.price, first);
    if x != at || x > long.price || x < short.price {
        return no(format!("the premium a unit is the resting order's limit, {at} sompi"));
    }
    if x > s.premium_bound() {
        return no(format!("the premium a unit is at most {} sompi (docs/DESIGN-OPTIONS.md 2.4, 6)", s.premium_bound()));
    }
    s.terms.script_check()?;
    if !s.terms.leg_ok(n) {
        return no("the leg is beyond what is computed at its market's limit");
    }
    let mmr = s.terms.t.mmr_bps;
    let birth = [side_birth(&long.seed, landed[0]), side_birth(&short.seed, landed[1])];
    let premium = small(s.premium(n, x))?;
    if premium <= 0 {
        return no("the premium of the units is above nothing");
    }
    let (am, lt, lrest) = long.filled(long_value, n)?;
    if am < premium {
        return no(format!("the holder's share, {am} sompi, does not hold the premium of {premium} sompi: the match is refused"));
    }
    let (_, st, srest) = short.filled(short_value, n)?;
    let reborn = |r: EitherRest, f: i64, b: crate::bilateral::Seed| match r {
        EitherRest::Order(o, v) => EitherRest::Order(EitherOrder { first: f, seed: b, ..o }, v),
        r => r,
    };
    let (lrest, srest) = (reborn(lrest, first[0], birth[0]), reborn(srest, first[1], birth[1]));
    let ns = small(s.notional(n, x))?;
    let up = |r: i64| crate::bilateral::rate_up(ns, r.max(mmr));
    if long.counter_margin > 0 && long.counter_margin.max(mmr) > short.margin_cap.max(mmr) {
        return no("the holder asks more counter margin than the writer's cap accepts");
    }
    if short.counter_margin > 0 && short.counter_margin.max(mmr) > long.margin_cap.max(mmr) {
        return no("the writer asks more counter margin than the holder's cap accepts");
    }
    let ca = if long.counter_margin > 0 { up(long.counter_margin) } else { 0 };
    let cb = if short.counter_margin > 0 { up(short.counter_margin) } else { 0 };
    let base = up(long.margin_cap);
    let leg = s.leg(n, x);
    let reserve = take_written(rs, &leg, r, premium)?;
    let x183 = Bilateral {
        t: s.terms.t,
        legs: vec![],
        a_key: long.owner,
        b_key: short.owner,
        a_margin: am - premium,
        b_margin: 0,
        cooldown: 0,
        dispute_period: s.terms.dispute_period,
        bond_bps: s.terms.bond_bps,
        a_counter_margin: ca,
        b_counter_margin: cb,
        birth,
        count: 1 + if long.marked() && short.marked() { MARK } else { 0 },
        a_cooldown: 0,
        b_cooldown: 0,
        fees: vec![],
    }
    .stamped(match_stamp(landed[0].max(0) as u64, landed[1].max(0) as u64));
    let position = OptionBilateral { x: x183, legs: vec![leg], base, sid_a: [0; 32], sid_b: short.sid };
    Ok(OptionWritten { position, premium, tips: lt + st, long: lrest, short: srest, reserve, row: r })
}

/// Who may end a series' order that names a reserve, and when (`KpfOrderMatchBehindOption.end`): a holder's as
/// `order_end` says; a writer's is firm, as `KpfOrderMatchBehind` ends one (decision 103): its reserve, which landed at
/// `reserve_landed`, and a copy of the take shown, from its rest and open minute and twice the quiet after the reserve,
/// the copies (`copies_landed`: the match's and the take's) landed, by its owner; by anyone from that and its expiry.
pub fn order_end_firm(o: &EitherOrder, value: i64, landed: i64, reserve_landed: i64, copies_landed: &[i64], by_owner: bool) -> Result<(i64, i64)> {
    if !o.behind() || o.side_way() != SHORT {
        return no("a firm end is of a writer's order naming its reserve");
    }
    let firm = crate::either::firm_from(landed, reserve_landed, copies_landed);
    if by_owner {
        return Ok((firm, 0));
    }
    let (at, k) = refund_of(o, value)?;
    Ok((at.max(firm), k))
}

/// The note a close in the cell b writes to the writer's reserve (kind 33): of the leg's root, side B's, no payee, the
/// holder's key, asking `asked`. `KpfResApplyLeftOptionBilateral` applies it.
pub fn written_note(on: &OptionBilateral, asked: i64) -> EitherNote {
    EitherNote { sid: on.sid_b, root: on.legs_root(), side: SIDE_B, payee: [0; 32], key: on.x.a_key, asked }
}

/// The hash of the position with the root `root`, its fixed part marked with the base, and the moving part `mv`.
fn hash_with_root(on: &OptionBilateral, root: &[u8; 32], mv: &[u8]) -> [u8; 32] {
    let fixed = blake2b(&[i9(crate::options::OPTION_MARK), i9(on.base), on.terms(), p33(root)].concat());
    blake2b(&[p33(&fixed), mv.to_vec()].concat())
}

/// What `KpfBiAnswerWithdrawOptionBehind` makes of the holder's mark (kind 2) in the cell b of `tk` on `on` (as it binds
/// it), with the companion's head `hd`: `None` where the script fails whatever verdict it is given; else its verdict
/// before the outputs' hash, the one entry (flag 3) it holds the statement to where that is right, and the position it
/// is (the leg entered again at the row's price, the line worthless: what the apply holds it to).
fn mark_made(on: &OptionBilateral, kind: i64, tk: &PosWithdraw, stater_key: &[u8; 32], held: i64, hd: &RiskHead) -> Option<(bool, Vec<u8>, OptionBilateral)> {
    use engine::{add, rem, sub};
    let said = tk.said();
    if said.len() < 116 {
        return None;
    }
    let (side, amount, skip) = (rd(&said, 0)?, rd(&said, 8)?, rd(&said, 16)?);
    if kind != KIND_WITHDRAW && kind != KIND_LIQUIDATE {
        return None;
    }
    if kind == KIND_LIQUIDATE && (skip != 0 || rd(&said, 108)? == 0) {
        return None;
    }
    let x = &on.x;
    let mv = on.moving();
    let n = tk.rows.len() as i64;
    let root = on.legs_root();
    let row = last_row(on, tk);
    let cell = on.writer_behind() && !on.holder_behind();
    let mut ok = skip == 0 && row.g == root && row.wa >= 0 && row.wb >= 0 && rem(x.count, MARK)? == n && n == 1 && hd.fine == 1 && cell && side == SIDE_A;
    if kind != KIND_WITHDRAW || rd(&said, 108)? != 0 || x.a_key != *stater_key {
        ok = false;
    }
    let am = x.a_margin;
    if held < add(am, BEHIND_LEAST)? {
        ok = false;
    }
    let g = row.gain;
    let due = add(am, g)?.min(am).max(0);
    let floor = hd.lsn.max(x.b_counter_margin).min(due);
    if amount != 0 && amount < PAY_MIN {
        ok = false;
    }
    if sub(due, amount)? < floor {
        ok = false;
    }
    let mo = sub(add(am, g)?, amount)?;
    if mo < 0 {
        ok = false;
    }
    let mut after = on.clone();
    let mut due2 = vec![];
    if ok {
        let moved = [&mv[..67], &sm8(mo)[..], &mv[75..249]].concat();
        due2 = [vec![0x03], hash_with_root(on, &row.h, &moved).to_vec(), sm8(sub(add(held, g)?, amount)?).to_vec()].concat();
        let mut leg: Leg = on.legs[0];
        leg.entry = row.a;
        leg.line = crate::options::WORTHLESS;
        after.legs = vec![leg];
        after.x.a_margin = mo;
    }
    Some((ok, due2, after))
}

/// The holder's due and its floor in the cell b at the prices of a row (`mark_made`'s): its margin and its gain,
/// between nothing and its margin, and the greater of its line at the line's rate and the writer's ask, no more than
/// that due.
fn holder_floor(on: &OptionBilateral, row: &Row, hd: &RiskHead) -> (i64, i64) {
    let am = on.x.a_margin;
    let due = am.saturating_add(row.gain).min(am).max(0);
    (due, hd.lsn.max(on.x.b_counter_margin).min(due))
}

/// The bond of a statement in the cell b by `stater_key` as side `who`, whose note asks the writer's reserve `asked`
/// (decision 99): O1's (twice the greatest of the lesser margin, the ask of the stater and the base, at the bond rate,
/// a note's least at the least) and, where the stater is not the writer, the ask, no more than the reserve holds where it
/// is shown (`rh`). `None` where the ask is above what the position holds (`held`) and the reserve is not shown: the
/// statement then shows it.
pub fn bond_written(on: &OptionBilateral, who: i64, stater_key: &[u8; 32], asked: i64, held: i64, rh: Option<i64>) -> Option<i64> {
    let x = &on.x;
    let mut keep = x.counter_margin_of(who).max(on.base);
    if *stater_key != x.b_key {
        let ak = match rh {
            Some(h) if h < asked => h,
            _ => asked,
        };
        if ak > keep.max(x.a_margin.min(x.b_margin)) {
            if rh.is_none() && ak > held {
                return None;
            }
            keep = ak;
        }
    }
    Some(crate::bilateral::two_bond(x.a_margin, x.b_margin, keep, x.bond_bps))
}

/// A statement of the cell b, as the tool states it, of the position as it binds it (`bound`).
#[allow(clippy::too_many_arguments)]
fn written_statement(on: &OptionBilateral, bound: &OptionBilateral, kind: i64, tk: &PosWithdraw, outs: Outs, t0: i64, held: i64, stater_key: [u8; 32], bond: i64) -> crate::thin::Statement {
    crate::thin::Statement { position: bound.hash(), dispute_period: on.x.dispute_period, max_delay: on.x.t.late_daa, kind, t0, arg: tk.arg(), outs, bond, stater_key, held }
}

/// The holder's mark in the cell b (step O3b, 4.3: kind 2 by the holder's key): at the price `a` of `t0`, its gain moved
/// out of the writer's reserve, the leg entered again at `a`, taking out `amount` (nothing, or 0.1 KAS or more) with the
/// position holding `held`. `rh` is what the writer's reserve holds where the statement shows it. Refused where its end
/// would answer it wrong, or its row, or its bond asks the reserve shown.
pub fn mark_by(on: &OptionBilateral, amount: i64, a: i64, t0: i64, held: i64, rh: Option<i64>) -> Result<crate::option_stmt::Stated> {
    if !(on.writer_behind() && !on.holder_behind()) || on.legs.len() != 1 {
        return no("a mark of the holder is of a position of one option leg whose writer is behind its reserve");
    }
    let key = on.x.a_key;
    let bound = on.bound_by(KIND_WITHDRAW, SIDE_A, t0, &key);
    let rows = on.trace(&[a], t0, 0, (0, 0), None);
    let tk = PosWithdraw { side: SIDE_A, amount, rows, skip: 0, leave: None };
    let hd = risk_head(&bound, KIND_WITHDRAW, t0, &tk.said()).ok_or_else(|| Error::Invalid("no companion takes the position".into()))?;
    let (ok, due2, after) = mark_made(&bound, KIND_WITHDRAW, &tk, &key, held, &hd).ok_or_else(|| Error::Invalid("its end fails on its numbers".into()))?;
    if !ok {
        let (due, floor) = holder_floor(&bound, &tk.rows[0], &hd);
        return no(format!("its end would answer it wrong: the holder's due {due} less the amount stands at its floor {floor} (its line at the line's rate and the writer's ask), and an amount is nothing or 0.1 KAS or more"));
    }
    if !crate::option_stmt::row_right(&bound, KIND_WITHDRAW, t0, &tk, &key, 0) {
        return no("its row would be wrong");
    }
    let asked = tk.rows[0].gain.max(0);
    let bond = bond_written(on, SIDE_A, &key, asked, held, rh).ok_or_else(|| Error::Invalid(format!("the holder's gain, {asked} sompi, is above what the position holds: the statement shows the writer's reserve, whose coins bound its bond")))?;
    let outs = Outs::read_249(&due2).ok_or_else(|| Error::Invalid("a mark's one entry".into()))?;
    let st = written_statement(on, &bound, KIND_WITHDRAW, &tk, outs, t0, held, key, bond);
    Ok(crate::option_stmt::Stated { st, tk, after: Some(after), line: None })
}

/// The most the holder takes out in a mark in the cell b at the price `a` of `t0`: its due less its floor.
pub fn mark_max(on: &OptionBilateral, a: i64, t0: i64) -> i64 {
    let key = on.x.a_key;
    let bound = on.bound_by(KIND_WITHDRAW, SIDE_A, t0, &key);
    let rows = on.trace(&[a], t0, 0, (0, 0), None);
    let tk = PosWithdraw { side: SIDE_A, amount: 0, rows, skip: 0, leave: None };
    let Some(hd) = risk_head(&bound, KIND_WITHDRAW, t0, &tk.said()) else { return 0 };
    let (due, floor) = holder_floor(&bound, &tk.rows[0], &hd);
    (due - floor).max(0)
}

/// A close (kind 4) in the cell b (step O3b) of `side` at the price `a` of `t0` by `stater_key`: a side's own key, or,
/// of the writer's side, any key where its reserve `shown` is called (the called mark then said: decision 98). Nobody
/// is measured; its note asks the writer's reserve the holder's gain. `shown` is the writer's reserve where the statement
/// shows it (`rh` its held). Refused where its row would be wrong (a close before the day with no called mark), or its
/// end, or its bond asks the reserve shown.
pub fn close_by(on: &OptionBilateral, side: i64, a: i64, t0: i64, held: i64, stater_key: [u8; 32], shown: Option<&Reserve>) -> Result<crate::option_stmt::Stated> {
    if !(on.writer_behind() && !on.holder_behind()) || on.legs.len() != 1 {
        return no("a close of the cell b is of a position of one option leg whose writer is behind its reserve");
    }
    if let Some(r) = shown {
        if r.sid != on.sid_b {
            return no("the reserve shown is not the writer's");
        }
    }
    let own = on.x.key_of(side) == Some(stater_key);
    let called = shown.is_some_and(|r| r.called != 0);
    if !own && !(side == SIDE_B && called) {
        return no("a close is its side's own, or, of the writer's side, anyone's where its reserve is called and shown");
    }
    let skip = if side == SIDE_B && called { crate::option_stmt::CALLED + 1 } else { 1 };
    // (A key not the side's writes no time: the script's stranger.)
    let bound = if own { on.bound_by(KIND_CLOSE, side, t0, &stater_key) } else { on.clone() };
    let rows = on.trace(&[a], t0, 1, (0, 0), None);
    let tk = PosWithdraw { side, amount: 0, rows, skip, leave: Some(crate::option_stmt::leave_of(&on.legs[0])) };
    if !crate::option_stmt::row_right(&bound, KIND_CLOSE, t0, &tk, &stater_key, 0) {
        return no("its row would be wrong: a close of an option before its day is an exercise before the day, but where the writer's reserve is called and shown (docs/DESIGN-OPTIONS.md 2.7)");
    }
    let hd = risk_head(&bound, KIND_CLOSE, t0, &tk.said()).ok_or_else(|| Error::Invalid("no companion takes the position".into()))?;
    let (ok, c, due, asked) = close_made(&bound, KIND_CLOSE, &tk, &stater_key, held, &hd).ok_or_else(|| Error::Invalid("its end fails on its numbers".into()))?;
    if !ok {
        return no("its end would answer it wrong");
    }
    let outs = close_outs_asking(on, c, due, asked).ok_or_else(|| Error::Invalid("the end pays no entry".into()))?;
    let who = if own { side } else { SIDE_B };
    let bond = bond_written(on, who, &stater_key, asked, held, shown.map(|r| r.held)).ok_or_else(|| Error::Invalid(format!("the note asks the writer's reserve {asked} sompi, above what the position holds: the statement shows that reserve, whose coins bound its bond")))?;
    let st = written_statement(on, &bound, KIND_CLOSE, &tk, outs, t0, held, stater_key, bond);
    Ok(crate::option_stmt::Stated { st, tk, after: None, line: None })
}

/// What `KpfBiApplyWithdrawOptionBehind.apply` makes of the holder's mark that stood in the cell b.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarkWritten {
    /// Applied, or the position given back.
    pub whole: bool,
    /// The state the position goes on under, and what it holds.
    pub to: [u8; 32],
    pub value: i64,
    /// The writer's reserve after it, and what its output holds more (below nothing: less).
    pub reserve: Reserve,
    pub moved: i64,
    /// What the stater is paid: its amount and its bond, or its bond.
    pub to_stater: i64,
    /// The option's row.
    pub row: usize,
}

/// The position a mark (or any statement of the stater's own key) binds given back: the stater's time written again as
/// `t0`, the max delay, a dispute period and one, made odd, where the statement wrote it (`givenBack`).
pub fn given_back(bound: &OptionBilateral, stater_key: &[u8; 32], t0: i64) -> OptionBilateral {
    let x = &bound.x;
    let bt = t0 + 2 * (x.t.late_daa + 2 * x.dispute_period) + 1;
    let mut w = t0 + x.t.late_daa + x.dispute_period + 1;
    if w % 2 == 0 {
        w += 1;
    }
    let mut b = bound.clone();
    if x.a_key == *stater_key && x.a_cooldown == bt {
        b.x.a_cooldown = w;
    }
    if x.b_key == *stater_key && x.b_cooldown == bt {
        b.x.b_cooldown = w;
    }
    b
}

/// `KpfBiApplyWithdrawOptionBehind.apply` of the holder's mark `st` (its trace `tk`) that stood on `on` (the position as
/// it binds it), with the writer's reserve `rs`: applied where the row states the option's move with the line
/// worthless, the reserve is not called, holds what it owes and its floors after it (the option's at its new counted
/// entry) and passes the test of its other rows; else the position given back. Refused where the script refuses
/// whatever it finds (another reserve, the option in no row of it).
pub fn mark_written_applied(on: &OptionBilateral, tk: &PosWithdraw, st: &crate::thin::Statement, rs: &Reserve) -> Result<MarkWritten> {
    use crate::bilateral::worth;
    if !(on.writer_behind() && !on.holder_behind()) || on.legs.len() != 1 || st.kind != KIND_WITHDRAW || !st.outs.is_mark() || st.position != on.hash() || tk.arg() != st.arg {
        return no("the statement is not a holder's mark on this position (as it binds it) of one option leg whose writer is behind");
    }
    if rs.sid != on.sid_b || rs.dispute_period != 0 {
        return no("the reserve is not the writer's, of a bilateral registry");
    }
    let l = on.legs[0];
    if !l.is_option() || l.holder() != SIDE_A || l.size <= 0 || l.scale <= 0 || l.entry <= 0 {
        return no("the leg is an option the holder, side A, holds");
    }
    let head = written_head(&l);
    let r = (0..RESERVE_ROWS).find(|r| rs.rows[*r].head() == head).ok_or_else(|| Error::Invalid("the option is in no row of the reserve".into()))?;
    let row = tk.rows.first().copied().unwrap_or(Row::ZERO);
    let e2 = row.a;
    let (hi, hp) = (held_entry(&l, l.entry), held_entry(&l, e2));
    let (we, wp) = (worth(l.size, hi, l.scale), worth(l.size, hp, l.scale));
    let ga = if l.is_call() { wp - we } else { we - wp };
    let mut whole = e2 > 0 && row.gain == ga && rs.called == 0;
    let after_leg = Leg { entry: e2, line: crate::options::WORTHLESS, ..l };
    if row.h != blake2b(&[&[0u8; 32][..], &after_leg.bytes()].concat()) {
        whole = false;
    }
    let ow = |e: i64| written_floor_out(&rs.t, &l, e).ok_or_else(|| Error::Invalid("beyond what is counted".into()));
    let iw = |e: i64| written_floor_in(&rs.t, &l, e).ok_or_else(|| Error::Invalid("beyond what is counted".into()));
    let fl = (rs.floors() - ow(l.entry)?).max(0) + iw(e2)?;
    let free = rs.held - ga - rs.owed - fl;
    if free < 0 {
        whole = false;
    }
    if whole && ga > 0 {
        let mut x = 0i64;
        for i in 0..RESERVE_ROWS {
            let q = rs.rows[i];
            let (mut g2, mut a2, mut e3) = (q.gross, q.net, q.entered);
            if i == r {
                g2 -= l.size;
                e3 = (e3 - we).max(0);
                a2 = if a2 < 0 { a2 + l.size } else { a2 - l.size };
            }
            if g2 > 0 && a2 != 0 {
                x = x.saturating_add(crate::either::net_part(e3, a2, g2).unwrap_or(i64::MAX));
            }
        }
        let m = (we + 1).max(x) / 3_000_000_000 + 1;
        let (a3, s3) = (x / m, we / m + 1);
        if a3 > 0 && (ga / s3 > free / a3 || (ga / s3) * a3 + ((ga % s3) * a3) / s3 > free) {
            whole = false;
        }
    }
    let first = st.outs.list().first().copied().ok_or_else(|| Error::Invalid("a mark has its one entry".into()))?;
    if whole {
        let mut s = *rs;
        s.rows[r].entered = (s.rows[r].entered + wp - we).max(0);
        s.held -= ga;
        s.basis -= ga;
        let amount = tk.amount;
        return Ok(MarkWritten { whole, to: first.to, value: first.value, reserve: s.with_floors(fl), moved: -ga, to_stater: amount + st.bond, row: r });
    }
    let back = given_back(on, &st.stater_key, st.t0);
    Ok(MarkWritten { whole, to: back.hash(), value: st.held, reserve: *rs, moved: 0, to_stater: st.bond, row: r })
}

/// `KpfResApplyLeftOptionBilateral.apply` of the note `n` of the written option `l` (holding `value`) to the writer's
/// reserve `rs` (decision 102): the option out of its row at its counted entry, its floor out (rounded down) and paid
/// at once, called or not, as far as the note asks; the whole ask paid where the reserve, not called, holds it free of
/// its floors and claims and passes the note's own move over the rows on the option's side (a call's short rows, a
/// put's long rows); else the rest a claim and the reserve called. Refused as the script refuses it.
pub fn apply_written(rs: &Reserve, n: &EitherNote, l: &Leg, value: i64) -> Result<crate::either::Applied> {
    use crate::bilateral::worth;
    use crate::either::{claim_root, level_share, rows_on_sides, Applied, CALLED};
    let no = |why: &str| Err(Error::Invalid(format!("the note is not applied: {why}")));
    if n.sid != rs.sid || n.side != SIDE_B || n.payee != [0; 32] || n.key == [0; 32] || n.asked < 0 {
        return no("it is to another reserve, or not a written option's note to a key, asking nothing or more");
    }
    if n.root != blake2b(&[&[0u8; 32][..], &l.bytes()].concat()) || !l.is_option() || l.holder() != SIDE_A || l.size <= 0 || l.scale <= 0 || l.entry <= 0 {
        return no("its leg is the root's, an option the holder, side A, held");
    }
    // (Review A24H-1, decision 431, as `either::ask_most`.)
    let ask = n.asked.min(crate::bilateral::worth_checked(l.size, l.price_max, l.scale).unwrap_or(i64::MAX));
    let head = written_head(l);
    let Some(r) = (0..RESERVE_ROWS).find(|r| rs.rows[*r].head() == head) else { return no("its option is in no row of the reserve") };
    let mut s = *rs;
    let row = s.rows[r];
    let hi = held_entry(l, l.entry);
    let rn = row.net - written_units(l);
    let rg = row.gross - l.size;
    if rg < 0 {
        return no("the row has fewer units than the option");
    }
    let we = worth(l.size, hi, l.scale);
    let ent = if row.entered - we < 0 || rg == 0 { 0 } else { row.entered - we };
    let nn = we + 1;
    let el = written_floor_out(&rs.t, l, l.entry).ok_or_else(|| Error::Invalid("beyond what is counted".into()))?;
    if l.is_call() {
        let up = ((l.size % l.scale) as i128 * (hi % l.scale) as i128) % l.scale as i128 != 0;
        s.basis += we + up as i64;
    } else {
        s.basis -= we;
    }
    s.rows[r] = if rn == 0 && rg == 0 { ReserveRow::EMPTY } else { ReserveRow { net: rn, gross: rg, entered: ent, ..row } };
    let fl = if s.gross_sum() == 0 { 0 } else { (s.floors() - el).max(0) };
    let came = value - crate::reserve::NOTE_MIN;
    if came < 0 {
        return no("the note holds less than its least");
    }
    s.held += came;
    let fb = crate::either::floor_bps(&rs.t);
    let mut free = s.held - s.owed - ask - fl;
    let mut whole = rs.called == 0 && free >= 0;
    if whole {
        let x = rows_on_sides(&s, !l.is_call(), l.is_call()).unwrap_or(i64::MAX);
        free = free.saturating_add((x / BPS) * fb + ((x % BPS) * fb) / BPS);
        let m = nn.max(x) / 3_000_000_000 + 1;
        let (a3, s3) = (x / m, (nn - 1) / m + 1);
        if a3 > 0 && (ask / s3 > free / a3 || (ask / s3) * a3 + ((ask % s3) * a3) / s3 > free) {
            whole = false;
        }
    }
    let pay = if whole { ask } else { ask.min(el) };
    let rest = ask - pay;
    s.owed += rest;
    s.basis += rest;
    let mut claim = None;
    if rest > 0 {
        let o = s.eu() + el + fl;
        let capped = rest <= level_share(s.held - pay - fl + s.claims.paid1 - s.cr(), el, o);
        s = if capped { s.with_level(s.eu(), s.cr() + rest, s.calls()) } else { s.with_level(s.eu() + el, s.cr(), s.calls()) };
        s.called = if rs.called == 0 { CALLED } else { rs.called };
        claim = Some((EitherNote { sid: rs.sid, root: claim_root(el, capped, s.calls()), side: 0, payee: [0; 32], key: n.key, asked: rest }, crate::reserve::NOTE_MIN));
    }
    s.held -= pay;
    let s = s.with_floors(fl);
    Ok(Applied { reserve: s, row: Some(r), paid: pay, to_key: pay, payee_note: None, claim, to_applier: crate::reserve::NOTE_MIN - if rest > 0 { crate::reserve::NOTE_MIN } else { 0 }, came })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_holders_note_is_a_note_of_coins() {
        let sid = [7u8; 32];
        let z = [0u8; 32];
        let want = blake2b(&[i9(12), p33(&sid), i9(33), p33(&z), i9(0), p33(&z), p33(&z), i9(0)].concat());
        assert_eq!(holder_note(&sid), want);
    }
}
