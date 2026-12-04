//! The model of the holding fee of a position with one side behind a reserve (`holding`; docs/DESIGN-SWITCHES.md,
//! B.5), in numbers, before any script: the count, its sign, its end, the bound, an entry, the basis an entry adds and
//! a leaving takes off, the gate, a net, a part and a bid, over random legs and times of both signs.

use kpf_protocol::backed::{leg_more, leg_time, DIR_SPOT};
use kpf_protocol::cross::{XLeg, MARGIN_MAX};
use kpf_protocol::holding::*;
use kpf_protocol::state::{LOCK_TIME_THRESHOLD, LONG, SHORT};

const KAS1: i64 = 100_000_000;
const SC: i64 = 100_000_000;
const LIM: i64 = 100_000_000_000_000;
const P: i64 = 30 * KAS1;
/// The most units a leg with a fee has in this market: an eighth of the largest leg.
const EIGHTH: i64 = (MARGIN_MAX / LIM - 1) / 8;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: i64) -> i64 {
        (self.next() % n.max(1) as u64) as i64
    }
    /// A fee a unit a day at the entry `entry`: nothing one time in five, else of either sign within the cap.
    fn unit(&mut self, entry: i64) -> i64 {
        match self.below(5) {
            0 => 0,
            1 => 1 + self.below(3),
            2 => -(1 + self.below(3)),
            _ => self.below(2 * (entry / CAP) + 1) - entry / CAP,
        }
    }
}

fn worth(n: i64, p: i64) -> i128 {
    n as i128 * p as i128 / SC as i128
}

/// A futures leg of the market `m`, entered at `t` at the price `entry`, with the fee a unit a day `unit` to its
/// longest end.
fn leg(m: u8, size: i64, dir: i64, entry: i64, unit: i64, t: i64) -> XLeg {
    entered(&XLeg { market: [m; 32], committee: [0; 32], scale: SC, price_max: LIM, size, dir, entry }, t, unit, end_at(t, unit))
}

/// The count as B.5, item 3 says it, in 128 bits.
fn count_ref(l: &XLeg, t: i64) -> i128 {
    let u = unit(l) as i128;
    if u == 0 || (l.dir != LONG && l.dir != SHORT) {
        return 0;
    }
    let day = l.size as i128 * u.abs() / l.scale as i128;
    let dt = (end(l) as i128).min(t as i128) - (leg_time(l) as i128 - back(l) as i128);
    if dt <= 0 {
        return 0;
    }
    day * (dt / TICK as i128).min(TICKS_MAX as i128) / 1_000
}

#[test]
fn a_count_runs_from_the_clock_to_the_earlier_of_its_time_and_the_end_rounded_down_and_its_sign_names_the_payer() {
    // Five units at ten basis points of 30 KAS a day: 0.15 KAS a day, for 30 days at the most.
    let l = leg(1, 5 * SC, LONG, P, P / 1_000, 6_000);
    assert_eq!((leg_time(&l), back(&l), unit(&l), end(&l), clock(&l), day(&l)), (6_000, 0, P / 1_000, 6_000 + TERM, Some(6_000), Some(15_000_000)));
    assert_eq!(TERM, 864_000 * 30, "30 days at ten blocks a second");
    for (t, want) in [(0, 0), (6_000, 0), (6_000 + TICK - 1, 0), (6_000 + TICK, 15_000), (6_000 + 2 * TICK - 1, 15_000), (6_000 + 864_000, 15_000_000), (6_000 + TERM - 1, 449_985_000), (6_000 + TERM, 450_000_000), (6_000 + 864_000 * 1_000, 450_000_000)] {
        assert_eq!((count(&l, t), signed(&l, t)), (Some(want), Some(want)), "a long at a fee above nothing: side A pays, at {t}");
    }
    // Rounded down: a day's fee of 1,001 sompi owes 1 at the first tick, 999 at the 999th.
    let odd = leg(1, SC, SHORT, P, -1_001, 6_000);
    assert_eq!((day(&odd), count(&odd, 6_000 + TICK), count(&odd, 6_000 + 999 * TICK)), (Some(1_001), Some(1), Some(999)));
    assert_eq!((of_a(&odd), signed(&odd, 6_000 + 999 * TICK)), (1_001, Some(999)), "a short at a fee below nothing: side A pays");
    // The four of the sign: side A pays where long and above nothing, or short and below.
    for (dir, u, a_pays) in [(LONG, 7, true), (LONG, -7, false), (SHORT, 7, false), (SHORT, -7, true)] {
        let x = leg(1, 1_000 * SC, dir, P, u, 6_000);
        let f = count(&x, 6_000 + 864_000).unwrap();
        assert!(f > 0);
        assert_eq!((paid_by_b(&x), signed(&x, 6_000 + 864_000), bound(&x)), (!a_pays, Some(if a_pays { f } else { -f }), Some(if a_pays { 0 } else { count(&x, i64::MAX).unwrap() })), "{dir} {u}");
    }
    // Nothing: a leg with no fee, a leg of another way (an option has its strike there; a token leg its vault).
    assert_eq!(signed(&leg(1, 5 * SC, LONG, P, 0, 6_000), i64::MAX / 2), Some(0));
    for dir in [3, 4, 5, 6, DIR_SPOT] {
        let o = XLeg { dir, committee: leg_more(6_000, 9_000_000, P, KAS1), ..leg(1, 5 * SC, LONG, P, 0, 6_000) };
        assert_eq!((day(&o), signed(&o, 8_000_000), bound(&o), of_a(&o)), (Some(0), Some(0), Some(0), 0), "way {dir}");
    }
    // A fee leg past its end counts nothing more; an end at or before the clock counts nothing.
    let past = XLeg { committee: leg_more(6_000, 0, -50, 5_000), ..l };
    assert_eq!(count(&past, 9_000_000), Some(0));
    // Random legs, both signs, both directions, times before, within and after the term, a clock moved by a net.
    let mut x = Rng(0xb5_0001);
    for n in 0..20_000 {
        let entry = 1 + x.below(LIM);
        let t = x.below(LOCK_TIME_THRESHOLD / 2);
        let u = x.unit(entry);
        let e = if u == 0 { 0 } else { t + 1 + x.below(TERM) };
        let scale = 1 + x.below(SC);
        let mut l = entered(&XLeg { market: [1; 32], committee: [0; 32], scale, price_max: LIM, size: 1 + x.below(EIGHTH * scale), dir: if n % 2 == 0 { LONG } else { SHORT }, entry }, t, u, e);
        if n % 7 == 0 {
            l.committee = leg_more(t, x.below(2 * TERM) - TERM / 2, u, e);
        }
        let at = match x.below(4) {
            0 => e + x.below(TERM),
            1 => t - x.below(TERM),
            _ => t + x.below(2 * TERM),
        };
        let Some(c) = count(&l, at) else { panic!("counted: {l:?} at {at}") };
        assert_eq!(c as i128, count_ref(&l, at), "{l:?} at {at}");
        assert!(c <= count(&l, e).unwrap() && count(&l, e.max(at)) == count(&l, e), "never past the count at the end");
        assert_eq!(signed(&l, at), Some(if of_a(&l) < 0 { -c } else { c }));
        assert_eq!(bound(&l), Some(if paid_by_b(&l) { count(&l, e).unwrap() } else { 0 }));
        if back(&l) == 0 {
            assert!(count(&l, e).unwrap() as i128 <= 30 * day(&l).unwrap() as i128, "a fresh leg's bound is at most 30 days of its day");
        }
    }
    // The largest leg with a fee a market takes, at the cap, its whole term: counted, and with its worth it fits.
    let most = leg(1, EIGHTH * SC, SHORT, LIM, LIM / CAP, 0);
    let f = bound(&most).expect("counted");
    assert_eq!(f as i128, worth(most.size, LIM / CAP) * 30);
    assert!(kpf_protocol::thin::leg_size_ok(&most) && 6 * (f as i128 + worth(most.size, LIM)) < i64::MAX as i128);
}

/// An entry (`KpfBackedOpenLeg`, B.5, items 1 and 2): a fee a unit a day of either sign, its size at most the entry
/// over 200, an eighth of the largest leg where it is not nothing, and an end after the entry's time and at most 30
/// days after it; a leg with no fee says no end.
#[test]
fn an_entry_takes_a_signed_fee_within_the_cap_and_an_end_within_the_term_and_no_other() {
    let t0 = 6_000;
    let at = |u: i64, e: i64| entered(&XLeg { market: [1; 32], committee: [0; 32], scale: SC, price_max: LIM, size: 5 * SC, dir: LONG, entry: P }, t0, u, e);
    for (u, e, ok) in [
        (0, 0, true),
        (0, t0 + 1, false),
        (1, t0 + TERM, true),
        (-1, t0 + TERM, true),
        (P / CAP, t0 + 1, true),
        (-P / CAP, t0 + 1, true),
        (P / CAP + 1, t0 + 1, false),
        (-P / CAP - 1, t0 + 1, false),
        (5, 0, false),
        (5, t0, false),
        (-5, t0 + TERM + 1, false),
    ] {
        assert_eq!(entry_ok(&at(u, e), t0), ok, "a fee a unit a day of {u} to {e}");
    }
    let big = |units: i64, u: i64| entered(&XLeg { market: [1; 32], committee: [0; 32], scale: SC, price_max: LIM, size: units * SC, dir: SHORT, entry: LIM }, t0, u, end_at(t0, u));
    for u in [LIM / CAP, -LIM / CAP] {
        assert!(entry_ok(&big(EIGHTH, u), t0) && !entry_ok(&big(EIGHTH + 1, u.signum()), t0));
    }
    assert!(entry_ok(&big(EIGHTH + 1, 0), t0));
}

/// What a leg adds to its reserve's basis and takes off where it leaves (B.5, items 5 and 6): its notional at its
/// entry signed as side B's, and its bound where side B pays. Over random entries and leavings, the basis less the
/// legs' entries is the sum of the bounds of the legs that stand, and the gate asks each its own bound beside the row.
#[test]
fn the_basis_holds_the_bound_of_every_leg_whose_fee_side_b_pays() {
    let mut x = Rng(0xb5_0006);
    for _ in 0..200 {
        let (mut basis, mut held) = (0i128, Vec::<XLeg>::new());
        for step in 0..60 {
            if held.is_empty() || x.below(3) != 0 {
                let e = P / 2 + x.below(P);
                let u = x.unit(e);
                let l = leg(1, (1 + x.below(1_400)) * SC, if x.below(2) == 0 { LONG } else { SHORT }, e, u, 6_000 + step);
                basis += basis_of(&l).unwrap() as i128;
                held.push(l);
            } else {
                let l = held.remove(x.below(held.len() as i64) as usize);
                basis -= basis_of(&l).unwrap() as i128;
            }
            let bounds: i128 = held.iter().map(|l| bound(l).unwrap() as i128).sum();
            let entered: i128 = held.iter().map(|l| if l.dir == LONG { -worth(l.size, l.entry) } else { worth(l.size, l.entry) }).sum();
            assert_eq!(basis - entered, bounds);
            assert!(held.iter().all(|l| gated(1_000, l) == Some(1_000 + bound(l).unwrap())));
        }
    }
}

/// Two legs made one (B.5, item 8, rounded against side A, who alone sends a net: review T38b-1). Fees of two signs,
/// or two fees of two ends: refused. Else the merged unit is the least that charges the summed units no less a day than
/// the two, of their sign, and never nothing where the two charge something; its end the fee legs' end. Where side A
/// pays, its clock is `ceil(1000 S / c)` ticks before the end: it owes there no less than the two, and from the later
/// clock no less but a tick's fee and 3 sompi. Where side B pays, `floor(1000 S / d)` ticks of its own day `d`: it owes
/// there no more than the two and at most a tick's fee of `d` and a sompi less, which is all a net leaves in side B's
/// basis, and at no time more than the two but 2 sompi. Legs that say no fee are made one with nothing said.
#[test]
fn two_legs_made_one_round_against_side_a_and_hold_no_more_bound() {
    let mut x = Rng(0xb5_0004);
    let (mut made, mut refused, mut ends, mut most_more, mut most_less, mut leftover) = (0, 0, 0, 0i128, 0i128, 0i128);
    for n in 0..8_000 {
        let dir = if n % 2 == 0 { LONG } else { SHORT };
        let size = |x: &mut Rng| match x.below(3) {
            0 => 1 + x.below(SC),
            1 => SC * (1 + x.below(50)),
            _ => SC * x.below(700) + 1 + x.below(SC),
        };
        let sign = if x.below(2) == 0 { 1 } else { -1 };
        let mk = |x: &mut Rng, sign: i64| {
            let e = P / 2 + x.below(P);
            let u = match x.below(6) {
                0 => 0,
                1 => 1 + x.below(3),
                _ => x.below(e / CAP + 1),
            };
            leg(1, size(x), dir, e, sign * u, 6_000 + x.below(if n % 3 == 0 { 2_000 } else { 30_000_000 }))
        };
        let la = mk(&mut x, sign);
        let lb = mk(&mut x, if n % 11 == 0 { -sign } else { sign });
        let la = if n % 5 == 0 { XLeg { committee: leg_more(leg_time(&la), x.below(5_000_000), unit(&la), end(&la)), ..la } } else { la };
        // (Most pairs share an end, as two entries that agreed one: the later of the two.)
        let common = end(&la).max(end(&lb));
        let (la, lb) = if n % 4 == 0 { (la, lb) } else { (XLeg { committee: leg_more(leg_time(&la), back(&la), unit(&la), if unit(&la) == 0 { 0 } else { common }), ..la }, XLeg { committee: leg_more(leg_time(&lb), 0, unit(&lb), if unit(&lb) == 0 { 0 } else { common }), ..lb }) };
        let two_signs = (unit(&la) > 0 && unit(&lb) < 0) || (unit(&la) < 0 && unit(&lb) > 0);
        let two_ends = unit(&la) != 0 && unit(&lb) != 0 && end(&la) != end(&lb);
        let tm = leg_time(&la).max(leg_time(&lb));
        let got = merged(&la, &lb, la.size + lb.size, tm);
        if two_signs || two_ends {
            assert!(got.is_err(), "two payers, or two ends: side B signs no net");
            refused += 1;
            ends += two_ends as usize;
            continue;
        }
        let (u, bk, e) = got.expect("made one");
        made += 1;
        let one = XLeg { committee: leg_more(tm, bk, u, e), size: la.size + lb.size, ..la };
        let (ca, cb, c) = (day(&la).unwrap(), day(&lb).unwrap(), day(&one).unwrap());
        if u == 0 {
            assert!((bk, e) == (0, 0) && ca + cb == 0, "no fee only where the two charge nothing: {la:?} {lb:?}");
            continue;
        }
        assert!(c >= ca + cb && worth(one.size, u.abs() - 1) < (ca + cb) as i128, "the least unit's fee");
        assert!(u.abs() <= unit(&la).abs().max(unit(&lb).abs()), "never above the larger of the two units");
        assert!(u.signum() == unit(&la).signum() || u.signum() == unit(&lb).signum(), "of their sign");
        let want_end = [la, lb].iter().filter(|l| unit(l) != 0).map(end).min().unwrap();
        assert_eq!(e, want_end, "the fee legs' end");
        let s = count(&la, e).unwrap() as i128 + count(&lb, e).unwrap() as i128;
        let at_end = count(&one, e).unwrap() as i128;
        let tick = (ca + cb) as i128 / 1_000;
        if paid_by_b(&one) {
            // (What stays in side B's basis: the clock's rounding, a tick's fee of the merged day and a sompi.)
            let left = bound(&la).unwrap() as i128 + bound(&lb).unwrap() as i128 - bound(&one).unwrap() as i128;
            assert!(left >= 0 && left <= c as i128 / 1_000 + 1, "the merged bound: {left} left, {la:?} {lb:?}");
            leftover = leftover.max(left);
        } else {
            assert!(at_end >= s, "side A pays: no less at the end: {at_end} {s}, {la:?} {lb:?}");
        }
        let (fa, fb) = (clock(&la).unwrap(), clock(&lb).unwrap());
        let later = fa.max(fb);
        let days = ((e - fa.min(fb)) / 864_000 + 1) as i128;
        for k in 0..12 {
            let t = later + match k {
                0 => 0,
                1 => TICK - 1,
                2 => TICK,
                3 => e - later,
                4 => e - later + TERM,
                _ => x.below((e - later).max(1)),
            };
            // (Past the merged end the merged leg owes no more: the other leg's fee beyond it is ended by the net,
            // which side A signs. It is held to what the two owed at that end.)
            let two = count(&la, t.min(e)).unwrap() as i128 + count(&lb, t.min(e)).unwrap() as i128;
            let got = count(&one, t).unwrap() as i128;
            if paid_by_b(&one) {
                assert!(got <= two + 2, "side B pays: the one owes {got}, the two {two}, at {t}: {la:?} {lb:?}");
                assert!(two - got <= (c - ca - cb) as i128 * days + tick + c as i128 / 1_000 + 3, "side B pays: the one owes {got}, the two {two}, at {t}: {la:?} {lb:?}");
            } else {
                assert!(got >= two - tick - 3, "side A pays: the one owes {got}, the two {two}, at {t}: {la:?} {lb:?}");
                assert!(got - two <= (c - ca - cb) as i128 * days + 2 * tick + 3, "side A pays: the one owes {got}, the two {two}, at {t}: {la:?} {lb:?}");
            }
            most_more = most_more.max(got - two);
            most_less = most_less.max(two - got);
        }
    }
    println!("made one: {made} of 8000, {refused} refused ({ends} for two ends); beyond the two at most {most_more} sompi, below at most {most_less}; the most bound left in a basis by one net {leftover} sompi");
    assert!(made > 3_000 && refused > 300 && ends > 300, "{made} {refused} {ends}");
}

/// A part of a leg and its rest (an offer's part, a bid's part: the leg copied with fewer units) owe together no more
/// than the whole and at most a sompi a day of the term less (30 sompi a part: SC-7); their bounds sum to no more than
/// the whole's.
#[test]
fn a_part_and_its_rest_owe_and_hold_no_more_than_the_whole() {
    let mut x = Rng(0xb5_0005);
    for _ in 0..5_000 {
        let e = P / 2 + x.below(P);
        let u = x.unit(e);
        let l = leg(1, SC * (2 + x.below(1_000)) + if x.below(2) == 0 { 0 } else { x.below(SC) }, if x.below(2) == 0 { LONG } else { SHORT }, e, u, 6_000);
        let units = SC * (1 + x.below(l.size / SC - 1));
        let (p, r) = (XLeg { size: units, ..l }, XLeg { size: l.size - units, ..l });
        assert!(day(&p).unwrap() + day(&r).unwrap() <= day(&l).unwrap() && day(&p).unwrap() + day(&r).unwrap() + 1 >= day(&l).unwrap());
        assert!(bound(&p).unwrap() + bound(&r).unwrap() <= bound(&l).unwrap());
        let t = 6_000 + x.below(2 * TERM);
        let d = count(&l, t).unwrap() - count(&p, t).unwrap() - count(&r, t).unwrap();
        assert!((0..=31).contains(&d), "{d}");
    }
}

/// A bid (B.5, item 9): its most fee is what its bidder, side A after, pays a unit a day, signed: it takes a leg whose
/// fee as side A pays it is at most that, and a most fee below nothing takes only legs that pay at least as much.
#[test]
fn a_bid_takes_a_leg_by_the_fee_as_its_bidder_pays_it() {
    for (dir, u, a) in [(LONG, 7, 7), (LONG, -7, -7), (SHORT, 7, -7), (SHORT, -7, 7)] {
        let l = leg(1, 100 * SC, dir, P, u, 6_000);
        assert_eq!(of_a(&l), a);
        assert!(bid_takes(&l, a) && !bid_takes(&l, a - 1) && bid_takes(&l, MARGIN_MAX));
        assert_eq!(bid_takes(&l, -1), a <= -1, "a bid that asks to be paid a sompi a unit a day");
    }
}
