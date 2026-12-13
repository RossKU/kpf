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
use crate::cross::{SIDE_A, SIDE_B};
use crate::either::{EitherOrder, EitherRest, BEHIND_LEAST, NOTE_BEHIND};
use crate::error::{Error, Result};
use crate::option_stmt::{RiskHead, FEE_MIN, KIND_CLOSE, KIND_LIQUIDATE, KIND_WITHDRAW};
use crate::options::{bond_base, Leg, OptionBilateral, Series};
use crate::state::{sm8, LONG, SHORT};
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
    Ok(OptionMatchedBehind { position: OptionBilateral { x: x183, legs: vec![s.leg(n, x)], base, sid_a: long.sid }, premium, tips: lt + sf, long: lrest, short: srest })
}

/// Who may end a series' order that names a reserve by `KpfOrderMatchBehindOption.end`, and when: its owner at any time
/// where it is a holder's (no reserve is spent by its match), and from its landing and 1,200 DAA (its rest and open
/// minute) where it is a writer's; anyone from its expiry, keeping one min fill's share of the tip. Returns the earliest
/// DAA it may be ended at and what the sender keeps; refused where it names no reserve, or of anyone with no expiry.
pub fn order_end(o: &EitherOrder, value: i64, landed: i64, by_owner: bool) -> Result<(i64, i64)> {
    if !o.behind() {
        return no("an order that names no reserve is cancelled and refunded by KpfOrderCancel");
    }
    if by_owner {
        let at = if o.side_way() == SHORT { landed + 1_200 } else { 0 };
        return Ok((at, 0));
    }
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

/// Whether the position is of this form as the ends hold it: side A behind, side B in the position.
fn of_form(on: &OptionBilateral) -> bool {
    on.behind()
}

/// What `KpfBiAnswerWithdrawOptionBehind` makes of a withdrawal (kind 2) or a step (kind 3 with a cut) of `t0` saying
/// `tk` on `on` (as it binds it), with the companion's head `hd`: `None` where the script fails whatever verdict it is
/// given; else its verdict before the outputs' hash, the outputs it holds the statement to where that is right, and the
/// position the first of them is.
#[allow(clippy::too_many_arguments)]
pub(crate) fn withdraw_made(on: &OptionBilateral, kind: i64, t0: i64, tk: &PosWithdraw, stater_key: &[u8; 32], held: i64, hd: &RiskHead) -> Option<(bool, Vec<u8>, OptionBilateral)> {
    use engine::{add, div, mul, rate_down, rem, scaled_up, sub};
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
/// before the outputs, and what the note to the holder's reserve holds beyond its least (the holder's due, the fee and
/// a due of the writer's below a payment), the writer's due paid at its key, and the fee.
pub(crate) fn close_made(on: &OptionBilateral, kind: i64, tk: &PosWithdraw, stater_key: &[u8; 32], held: i64, hd: &RiskHead) -> Option<(bool, i64, i64, i64)> {
    use engine::{add, rate_down, rem, sub};
    let said = tk.said();
    if said.len() < 116 {
        return None;
    }
    let (side, amount, skip) = (rd(&said, 0)?, rd(&said, 8)?, rd(&said, 16)?);
    let mut cuts = false;
    if skip == 0 && rd(&said, 108)? != 0 {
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
    let mut ok = !cuts && row.g == root && worth >= 0 && worth2 >= 0 && rem(x.count, MARK)? == n && n == 1 && hd.fine == 1 && skip == 1 && (side == SIDE_A || side == SIDE_B) && of_form(on);
    let wk = worth.max(worth2);
    let bm = x.b_margin;
    if held < add(bm, BEHIND_LEAST)? {
        ok = false;
    }
    let am = row.gain.min(bm).max(0);
    let mine = sub(bm, am)?;
    let mut fee = 0;
    if kind == KIND_LIQUIDATE {
        if side != SIDE_B || x.a_key != *stater_key || mine >= hd.lsq {
            ok = false;
        }
        let whole = rate_down(wk, x.t.liq_fee_bps)?;
        fee = whole.min(mine);
        if whole > FEE_MIN && hd.found != 0 {
            ok = false;
        }
    } else if side == SIDE_B && mine < hd.lsn {
        ok = false;
    }
    if amount != fee {
        ok = false;
    }
    let mut c = add(am, fee)?;
    let mut due = sub(bm, c)?;
    if due < PAY_MIN {
        c = add(c, due)?;
        due = 0;
    }
    Some((ok, c, due, fee))
}

/// The entries of an end on this form: the note to the holder's reserve holding its least and `c`, then the writer's
/// due `due` at its key where it is a payment.
pub fn close_outs(on: &OptionBilateral, c: i64, due: i64) -> Option<Outs> {
    let mut v = vec![Out { key: false, to: holder_note(&on.sid_a), value: BEHIND_LEAST.checked_add(c)? }];
    if due >= PAY_MIN {
        v.push(Out { key: true, to: on.x.b_key, value: due });
    }
    Outs::of(&v)
}

/// The verdict of point 0 on this form (`option_stmt::end_judged` of a position of it).
pub(crate) fn end_judged(on: &OptionBilateral, kind: i64, t0: i64, tk: &PosWithdraw, stater_key: &[u8; 32], outs: &Outs, held: i64, hd: &RiskHead) -> Option<bool> {
    if kind == KIND_WITHDRAW || crate::option_stmt::is_step(kind, tk) {
        let (ok, due2, _) = withdraw_made(on, kind, t0, tk, stater_key, held, hd)?;
        return Some(ok && due2 == outs.bytes());
    }
    let (ok, c, due, _) = close_made(on, kind, tk, stater_key, held, hd)?;
    Some(ok && close_outs(on, c, due).is_some_and(|o| o.bytes() == outs.bytes()))
}

/// Whether the position is one a statement of this form takes, as `KpfBiStateOptionBehind` holds it: the holder behind,
/// one leg.
pub fn takes(on: &OptionBilateral) -> bool {
    on.behind() && on.legs.len() == 1 && on.x.count % MARK == 1 && on.x.a_margin == 0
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
