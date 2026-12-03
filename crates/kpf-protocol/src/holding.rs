//! The holding fee of a position with one side behind a reserve, as docs/DESIGN-SWITCHES.md, B.5 builds it: the model
//! the scripts are held to, with their integer arithmetic.
//!
//! - A futures leg's fee a unit a day (its 32 bytes' third number) is signed and anchored on the direction: above
//!   nothing the long pays the short, below nothing the short pays the long. Side A is the side whose margin is in
//!   the position, side B the side behind the reserve.
//! - Every leg with a fee says its end (the fourth number): the DAA score after which it counts no more, after its
//!   clock and at most [`TERM`] after it at an entry. A leg with no fee says nothing there.
//! - Every count runs from the leg's clock (its time less the second number) to the earlier of its time and the end,
//!   by whole ticks, rounded down, for either payer.
//! - Where side B pays, the leg's bound, its fee from its clock to its end, is held in its reserve's basis: added at
//!   the entry, taken off where the leg leaves.

use crate::backed::{leg_more, leg_time, worth};
use crate::cross::XLeg;
use crate::state::{LONG, SHORT};

/// A tick: a thousandth of a day at ten blocks a second.
pub const TICK: i64 = 864;
/// The most ticks a count takes: an overflow bound alone, which no leg a script writes reaches.
pub const TICKS_MAX: i64 = 1_000_000;
/// The longest a fee runs from its clock to its end at an entry: 30 days.
pub const TERM: i64 = 30_000 * TICK;
/// A fee a unit a day is at most the entry over this, in size: 50 basis points a day.
pub const CAP: i64 = 200;
/// A leg with a fee is an eighth of the largest leg at the most.
pub const SIZE_PART: i64 = 8;

fn number(l: &XLeg, k: usize) -> i64 {
    crate::state::int8(&l.committee[8 * k..8 * k + 8])
}

/// Whether the leg is a futures leg, long or short: the only legs with a fee.
pub fn futures(l: &XLeg) -> bool {
    l.dir == LONG || l.dir == SHORT
}

/// How long before its time the leg's fee is counted from (signed: a net may write it below nothing).
pub fn back(l: &XLeg) -> i64 {
    number(l, 1)
}

/// The leg's fee a unit a day, signed by the direction.
pub fn unit(l: &XLeg) -> i64 {
    number(l, 2)
}

/// The DAA score after which the leg's fee counts no more; nothing for a leg with no fee.
pub fn end(l: &XLeg) -> i64 {
    number(l, 3)
}

/// The leg's clock: its time less what it says before it. `None`: it does not fit.
pub fn clock(l: &XLeg) -> Option<i64> {
    leg_time(l).checked_sub(back(l)).filter(|x| *x != i64::MIN)
}

/// The fee a unit a day as side A pays it: the leg's number where side A is long, its negative where short. Above
/// nothing side A pays; below nothing side B pays. Nothing for a leg of another direction.
pub fn of_a(l: &XLeg) -> i64 {
    match l.dir {
        LONG => unit(l),
        SHORT => unit(l).saturating_neg(),
        _ => 0,
    }
}

/// Whether side B pays the leg's fee.
pub fn paid_by_b(l: &XLeg) -> bool {
    of_a(l) < 0
}

/// A day's fee of the leg, whichever side pays: its units' notional at the size of its fee a unit a day, rounded
/// down. Nothing for a leg of another direction or of no fee.
pub fn day(l: &XLeg) -> Option<i64> {
    if !futures(l) || unit(l) == 0 {
        return Some(0);
    }
    worth(l.size, l.scale, unit(l).checked_abs()?)
}

/// The count at the time `t`: a day's fee by the whole ticks from the clock to the earlier of `t` and the end (a
/// million at the most), over a thousand, rounded down; nothing where that is not after the clock. The scripts
/// compute `(min(end, t) - (time - before)) / 864` in that order. `None`: a number does not fit.
pub fn count(l: &XLeg, t: i64) -> Option<i64> {
    let c = day(l)?;
    if c == 0 {
        return Some(0);
    }
    let dt = end(l).min(t).checked_sub(clock(l)?).filter(|x| *x != i64::MIN)?;
    let ticks = (dt / TICK).min(TICKS_MAX);
    if ticks <= 0 {
        return Some(0);
    }
    let whole = (c / 1000).checked_mul(ticks)?;
    whole.checked_add((c % 1000).checked_mul(ticks)? / 1000).filter(|x| *x != i64::MIN)
}

/// The count as side A has it: above nothing where side A pays, below nothing where side B pays. Side A's gain is
/// less by it.
pub fn signed(l: &XLeg, t: i64) -> Option<i64> {
    let f = count(l, t)?;
    Some(if paid_by_b(l) { -f } else { f })
}

/// The leg's bound: where side B pays, its count at its end, which the reserve's basis holds while the leg stands;
/// nothing where side A pays.
pub fn bound(l: &XLeg) -> Option<i64> {
    if paid_by_b(l) { count(l, end(l)) } else { Some(0) }
}

/// Whether a leg that says a fee, of either sign, is within the size a leg with a fee has (an eighth).
pub fn size_ok(l: &XLeg) -> bool {
    unit(l) == 0 || (l.scale > 0 && l.price_max > 0 && l.size / l.scale <= (crate::cross::MARGIN_MAX / l.price_max - 1) / SIZE_PART)
}

/// Whether a futures leg entered at `t0` says its fee as `KpfBackedOpenLeg` takes it: no fee and no end; or a fee whose
/// size is at most the entry over [`CAP`], the leg within a fee's size, and an end after `t0` and at most [`TERM`]
/// after it.
pub fn entry_ok(l: &XLeg, t0: i64) -> bool {
    let (u, e) = (unit(l), end(l));
    if u == 0 {
        return e == 0;
    }
    u.checked_abs().is_some_and(|x| x <= l.entry / CAP) && size_ok(l) && e > t0 && t0.checked_add(TERM).is_some_and(|m| e <= m)
}

/// The futures leg as it enters at `t0` with the fee a unit a day `unit` to the end `end`: its time, nothing, the
/// fee, the end.
pub fn entered(l: &XLeg, t0: i64, unit: i64, end: i64) -> XLeg {
    XLeg { committee: leg_more(t0, 0, unit, end), ..*l }
}

/// The longest end of a fee entered at `t0`: [`TERM`] after it; nothing for no fee.
pub fn end_at(t0: i64, unit: i64) -> i64 {
    if unit == 0 { 0 } else { t0.saturating_add(TERM) }
}

/// What a futures leg adds to its reserve's basis at its entry, and takes off where it leaves: its notional at its
/// entry signed as side B's (below nothing where side A is long), and its bound.
pub fn basis_of(l: &XLeg) -> Option<i64> {
    let we = worth(l.size, l.scale, l.entry)?;
    let s = if l.dir == LONG { we.checked_neg()? } else { we };
    s.checked_add(bound(l)?).filter(|x| *x != i64::MIN)
}

/// The row's gate of an entry (`KpfBackedOpenLeg` 314): what the row is asked with the leg, and its bound.
pub fn gated(need: i64, l: &XLeg) -> Option<i64> {
    need.checked_add(bound(l)?)
}

/// Whether a bid whose most fee is `fmax` (what its bidder, side A after, pays a unit a day; below nothing the least
/// it is paid) takes the leg.
pub fn bid_takes(l: &XLeg, fmax: i64) -> bool {
    of_a(l) <= fmax
}

/// The fee of two futures legs of one market, scale, limit and direction made one (`KpfBackedNet`), of `size` units
/// and the time `tm`: its fee a unit a day, how long before `tm` its clock is, and its end. Side B signs no net, so
/// refused: fees of two signs (two payers), and two fees of two ends (the payer would end the later fee alone at the
/// earlier end, or leave the later's bound in the basis for nothing). The merged unit is the greatest that charges the
/// summed units no more a day than the two, of their sign; its end the fee legs' end; its clock `K` ticks before that
/// end, `K = floor(1000 S / c)`, `S` what the two legs owe at that end, `c` their two days. Where that unit is nothing
/// (a unit charges the summed units more than the two a day), no fee: all three nothing.
pub fn merged(a: &XLeg, b: &XLeg, size: i64, tm: i64) -> Result<(i64, i64, i64), &'static str> {
    let beyond = "the legs together are beyond what is counted";
    let (fa, fb) = (unit(a), unit(b));
    if (fa > 0 && fb < 0) || (fa < 0 && fb > 0) {
        return Err("their fees are paid by the two sides: the side behind the reserve signs no net");
    }
    if fa != 0 && fb != 0 && end(a) != end(b) {
        return Err("both say a fee and their fees end at two times: a net of two fees of two ends is not built (docs/DESIGN-SWITCHES.md, B.5, item 8)");
    }
    let (ca, cb) = (day(a).ok_or(beyond)?, day(b).ok_or(beyond)?);
    let c = ca.checked_add(cb).ok_or(beyond)?;
    if c == 0 {
        return Ok((0, 0, 0));
    }
    let at = |u: i64| worth(size, a.scale, u).ok_or(beyond);
    let mut u = ((c as i128 * a.scale as i128) / size.max(1) as i128).min(i64::MAX as i128) as i64;
    while u > 0 && at(u)? > c {
        u -= 1;
    }
    while at(u.checked_add(1).ok_or(beyond)?)? <= c {
        u += 1;
    }
    if u == 0 {
        return Ok((0, 0, 0));
    }
    let e = if fa == 0 { end(b) } else { end(a) };
    let s = count(a, e).zip(count(b, e)).and_then(|(x, y)| x.checked_add(y)).ok_or(beyond)?;
    let k = (s / c).checked_mul(1000).and_then(|x| x.checked_add((s % c).checked_mul(1000)? / c)).ok_or(beyond)?;
    let clock = k.checked_mul(TICK).and_then(|x| e.checked_sub(x)).ok_or(beyond)?;
    let back = tm.checked_sub(clock).filter(|x| *x != i64::MIN).ok_or(beyond)?;
    Ok((if fa < 0 || fb < 0 { -u } else { u }, back, e))
}
