//! The holding fee of `docs/ARCHITECTURE-CLEARING.md` 15.19, in numbers: what a futures leg owes for being held
//! (`backed::fee_at`), what it changes of a row (`backed_row::crow_after`), that a mark changes nothing of it, that two
//! legs made one owe what the two owed, and that a part and its rest do. The model alone. No script.

use kpf_protocol::backed::{fee_at, fee_back, fee_day, fee_from, fee_unit, leg_entered_with, leg_more, leg_time, leg_with_fee, DIR_SPOT, FEE_CAP, FEE_TICK, FEE_TICKS_MAX, KIND_C_LEG_CLOSE, KIND_C_MARK, KIND_C_LIQUIDATE, KIND_C_WITHDRAW};
use kpf_protocol::cross::{XLeg, XTerms, MARGIN_MAX};
use kpf_protocol::backed_row::*;
use kpf_protocol::state::{LOCK_TIME_THRESHOLD, LONG, SHORT};
use kpf_protocol::thin::Position;

const HEAD: CHead = CHead { rate: 550, tolerance: 50, t: 400, lines: 0 };
const KAS1: i64 = 100_000_000;
const SC: i64 = 100_000_000;
const LIM: i64 = 100_000_000_000_000;
const P: i64 = 30 * KAS1;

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
}

fn worth(n: i64, p: i64) -> i128 {
    n as i128 * p as i128 / SC as i128
}

/// A futures leg of the market `m`, entered at `t` at the price `entry`, with the fee a unit a day `unit`.
fn leg(m: u8, size: i64, dir: i64, entry: i64, unit: i64, t: i64) -> XLeg {
    leg_entered_with(&XLeg { market: [m; 32], committee: [0xc0; 32], scale: SC, price_max: LIM, size, dir, entry }, t, unit)
}

fn position(legs: &[XLeg]) -> Position {
    let t = XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 };
    Position { t, legs: legs.to_vec(), a_key: [1; 32], b_key: [2; 32], a_margin: 40 * KAS1, b_margin: 0, cooldown: 0, dispute_period: 600, bond_bps: 1_000, a_counter_margin: legs.len() as i64, b_counter_margin: 0, reserve: Some([0x5d; 32]) }
}

#[test]
fn a_fee_is_a_days_fee_by_whole_ticks_rounded_up_and_of_a_thousand_days_at_the_most() {
    // Five units at ten basis points of 30 KAS a day: 0.15 KAS a day.
    let l = leg(1, 5 * SC, LONG, P, P / 1_000, 6_000);
    assert_eq!((leg_time(&l), fee_back(&l), fee_unit(&l), fee_from(&l), fee_day(&l)), (6_000, 0, P / 1_000, Some(6_000), Some(15_000_000)));
    for (t, want) in [(0, 0), (6_000, 0), (6_000 + FEE_TICK - 1, 0), (6_000 + FEE_TICK, 15_000), (6_000 + 2 * FEE_TICK - 1, 15_000), (6_000 + 864_000, 15_000_000), (6_000 + 864_000 * 1_000, 15_000_000_000), (6_000 + 864_000 * 5_000, 15_000_000_000)] {
        assert_eq!(fee_at(&l, t), Some(want), "at {t}");
    }
    assert_eq!(FEE_TICK * 1_000, 864_000, "a tick is a thousandth of a day at ten blocks a second");
    // Rounded up: a day's fee of 1,001 sompi owes 2 at the first tick.
    let odd = leg(1, SC, SHORT, P, 1_001, 6_000);
    assert_eq!((fee_day(&odd), fee_at(&odd, 6_000 + FEE_TICK), fee_at(&odd, 6_000 + 999 * FEE_TICK)), (Some(1_001), Some(2), Some(1_000)));
    // Nothing: a leg that says nothing there (every leg entered before 15.19), a number below nothing, a leg of
    // another way (an option has its strike there; a token leg its vault).
    assert_eq!(fee_at(&leg(1, 5 * SC, LONG, P, 0, 6_000), i64::MAX / 2), Some(0));
    assert_eq!(fee_at(&leg(1, 5 * SC, LONG, P, -7, 6_000), 9_000_000), Some(0));
    for dir in [3, 4, 5, 6, DIR_SPOT] {
        let o = XLeg { dir, committee: leg_more(6_000, 9_000_000, P, KAS1), ..leg(1, 5 * SC, LONG, P, 0, 6_000) };
        assert_eq!((fee_day(&o), fee_at(&o, 8_000_000)), (Some(0), Some(0)), "way {dir}");
    }
    // The largest leg a market takes, at the cap, at the last time a statement says: the fee is counted.
    let most = leg(1, (MARGIN_MAX / LIM - 1) * SC, LONG, LIM, LIM / FEE_CAP, 0);
    // (The script takes a leg with a fee of an eighth of that at the most: `an_entry_takes_a_fee_within_the_cap`.)
    let f = fee_at(&most, LOCK_TIME_THRESHOLD - 1).expect("counted");
    assert_eq!(f as i128, worth(most.size, LIM / FEE_CAP) * (FEE_TICKS_MAX as i128 / 1_000));
    assert!(kpf_protocol::thin::leg_size_ok(&most) && (f as i128) < 5 * MARGIN_MAX as i128 + 1);
}

/// On random positions of up to six futures legs, each with a fee, in a withdrawal (every leg stays), a leaving of one
/// leg, a leaving of all and a step: the rows are the rows of the same legs with no fee, but that the first sum is
/// less by the fees of the legs so far, the fifth by the fees of those that left, and the fourth counts each
/// staying leg's loss with its fee. What is asked (R, the bands, a step's price's sum, the worths) is the same.
#[test]
fn a_row_with_a_fee_is_the_row_without_it_less_the_fee_in_what_the_legs_gained() {
    let mut x = Rng(0x15_19_5eed_0001);
    let mut seen = 0;
    for n in 0..3_000 {
        let count = 1 + x.below(6) as usize;
        let t0 = 2_000_000 + x.below(900_000_000);
        let legs: Vec<XLeg> = (0..count)
            .map(|i| {
                let entry = P / 2 + x.below(P);
                let unit = if x.below(5) == 0 { 0 } else { x.below(entry / FEE_CAP + 1) };
                leg(i as u8 + 1, (1 + x.below(5_000)) * 10_000_000, if x.below(2) == 0 { LONG } else { SHORT }, entry, unit, t0 - x.below(t0.min(400_000_000)))
            })
            .collect();
        let bare: Vec<XLeg> = legs.iter().map(|l| leg_with_fee(l, 0)).collect();
        let a: Vec<i64> = legs.iter().map(|l| l.entry - l.entry / 20 + x.below(l.entry / 10)).collect();
        let skip = x.below(count as i64) as usize;
        let (kind, part): (i64, Box<dyn Fn(usize) -> Part>) = match n % 4 {
            0 => (KIND_C_WITHDRAW, Box::new(|_| Part::Stays)),
            1 => (KIND_C_LEG_CLOSE, Box::new(move |i| if i == skip { Part::Leaves } else { Part::Stays })),
            2 => (KIND_C_LEG_CLOSE, Box::new(|_| Part::Leaves)),
            _ => (KIND_C_LIQUIDATE, Box::new(move |i| if i == skip { Part::Leaves } else { Part::Stays })),
        };
        let (Some(with), Some(none)) = (ctrace(kind, &HEAD, t0, &legs, &a, &a, &part), ctrace(kind, &HEAD, t0, &bare, &a, &a, &part)) else { panic!("a trace, {n}") };
        let (mut fees, mut left, mut ls) = (0i64, 0i64, 0i64);
        for i in 0..count {
            let f = fee_at(&legs[i], t0).unwrap();
            assert!(f >= 0);
            let d = none[i].gain - if i == 0 { 0 } else { none[i - 1].gain };
            fees += f;
            match part(i) {
                Part::Leaves => left += f,
                _ => ls += (f - d).max(0),
            }
            let (w, o) = (with[i], none[i]);
            assert_eq!((w.gain, w.gl, w.ls), (o.gain - fees, o.gl - left, ls), "leg {i} of {n}");
            assert_eq!(CRow { gain: 0, gl: 0, ls: 0, g: [0; 32], h: [0; 32], ..w }, CRow { gain: 0, gl: 0, ls: 0, g: [0; 32], h: [0; 32], ..o }, "nothing else of the row, leg {i} of {n}");
        }
        seen += (fees > 0) as usize;
    }
    assert!(seen > 2_000, "{seen}");
}

/// A mark changes nothing of the fee. A leg left at a price and a time asks its reserve, in all, the same whether
/// it was marked on the way or not: the mark's note asks what it gained to the price said and no fee; its first
/// sum at the mark is what it has beyond, less the fee; and the leaving after asks the rest less the whole fee.
#[test]
fn a_leg_marked_on_its_way_leaves_for_what_it_leaves_for_unmarked() {
    let mut x = Rng(0x15_19_5eed_0002);
    for n in 0..3_000 {
        let dir = if n % 2 == 0 { LONG } else { SHORT };
        let entry = P / 2 + x.below(P);
        let l = leg(1, (1 + x.below(5_000)) * 10_000_000, dir, entry, x.below(entry / FEE_CAP + 1), 6_000);
        let (t1, a1, ne) = (6_000 + x.below(80_000_000), P / 2 + x.below(P), P / 2 + x.below(P));
        let (t2, a2) = (t1 + x.below(80_000_000), P / 2 + x.below(P));
        let one = |kind: i64, t: i64, l: &XLeg, a: i64, part: Part| ctrace(kind, &HEAD, t, &[*l], &[a], &[a], |_| part).expect("a trace")[0];
        let direct = one(KIND_C_LEG_CLOSE, t2, &l, a2, Part::Leaves);
        let mark = one(KIND_C_MARK, t1, &l, a1, Part::Marked(ne));
        let after = one(KIND_C_LEG_CLOSE, t2, &XLeg { entry: ne, ..l }, a2, Part::Leaves);
        let s = if dir == LONG { 1 } else { -1 };
        assert_eq!(mark.gl as i128, s * (worth(l.size, ne) - worth(l.size, entry)), "the mark's note asks no fee");
        assert_eq!(mark.gain as i128, s * (worth(l.size, a1) - worth(l.size, ne)) - fee_at(&l, t1).unwrap() as i128, "the fee is in the position's first sum");
        assert_eq!(mark.gl + after.gl, direct.gl, "{n}");
        assert_eq!(direct.gl as i128, s * (worth(l.size, a2) - worth(l.size, entry)) - fee_at(&l, t2).unwrap() as i128);
    }
}

/// Two legs made one. The one leg's fee a unit a day is the least at which the sum is charged a day what the two
/// were, and no more than the larger of the two. From the later of the two times their fees are counted from, at
/// every time, the one leg owes no less than the two did (but a sompi: one rounding where there were two) and no
/// more than a tick's fee of both and the rounding of the unit's fee more (while neither of the two is past its
/// thousand days: the one leg's are counted from its own time). Legs that say no fee are made one as before 15.19:
/// nothing said.
#[test]
fn two_legs_made_one_owe_what_the_two_owed() {
    let mut x = Rng(0x15_19_5eed_0003);
    let (mut made, mut most_more, mut most_less) = (0, 0i128, 0i128);
    for n in 0..6_000 {
        let dir = if n % 2 == 0 { LONG } else { SHORT };
        let size = |x: &mut Rng| match x.below(3) {
            0 => 1 + x.below(SC),
            1 => SC * (1 + x.below(50)),
            // (A leg with a fee is an eighth of the largest leg at the most: 1,441 units of this market.)
            _ => SC * x.below(700) + 1 + x.below(SC),
        };
        let mk = |x: &mut Rng| {
            let entry = P / 2 + x.below(P);
            let unit = match x.below(6) {
                0 => 0,
                1 => 1 + x.below(3),
                _ => x.below(entry / FEE_CAP + 1),
            };
            leg(1, size(x), dir, entry, unit, 6_000 + x.below(if n % 3 == 0 { 2_000 } else { 300_000_000 }))
        };
        let (la, lb) = (mk(&mut x), mk(&mut x));
        // (A leg that was merged before says a time back: the pair may be such.)
        let la = if n % 5 == 0 { XLeg { committee: leg_more(leg_time(&la), x.below(5_000_000), fee_unit(&la), 0), ..la } } else { la };
        let Ok(next) = position(&[la, lb]).merged(0, 1, 6_100) else { continue };
        made += 1;
        let one = next.legs[0];
        let (ca, cb, c) = (fee_day(&la).unwrap(), fee_day(&lb).unwrap(), fee_day(&one).unwrap());
        assert_eq!((leg_time(&one), one.size), (leg_time(&la).max(leg_time(&lb)), la.size + lb.size));
        assert!(fee_back(&one) >= 0 && fee_unit(&one) >= 0 && fee_unit(&one) <= fee_unit(&la).max(fee_unit(&lb)).max(0), "{la:?} {lb:?}");
        if ca + cb == 0 {
            assert_eq!((fee_back(&one), fee_unit(&one)), (0, 0), "no fee: nothing said");
            continue;
        }
        assert!(c >= ca + cb && worth(one.size, fee_unit(&one) - 1) < (ca + cb) as i128, "the least unit's fee");
        let (fa, fb, fm) = (fee_from(&la).unwrap(), fee_from(&lb).unwrap(), fee_from(&one).unwrap());
        assert!(fm <= fa.max(fb) && fm > fa.min(fb) - 2 * FEE_TICK, "counted from between the two: {fa} {fb} {fm}");
        let later = fa.max(fb);
        for k in 0..12 {
            let t = later + match k {
                0 => 0,
                1 => FEE_TICK - 1,
                2 => FEE_TICK,
                3 => 864_000 * 1_000,
                4 => 864_000 * 1_200,
                _ => x.below(900_000_000),
            };
            let two = fee_at(&la, t).unwrap() as i128 + fee_at(&lb, t).unwrap() as i128;
            let got = fee_at(&one, t).unwrap() as i128;
            let ticks = ((t - fm) / FEE_TICK).min(FEE_TICKS_MAX) as i128;
            let slack = (2 * c as i128 + (c - ca - cb) as i128 * ticks) / 1_000 + 2;
            assert!(got >= two - 1, "the one owes {got}, the two {two}, at {t}: {la:?} {lb:?}");
            // (A leg past its thousand days owes no more; the one leg's thousand days are counted from its own time.)
            if (t - fa.min(fb)) / FEE_TICK <= FEE_TICKS_MAX {
                assert!(got - two <= slack, "the one owes {got}, the two {two}, slack {slack}, at {t}: {la:?} {lb:?}");
                most_more = most_more.max(got - two);
            }
            most_less = most_less.max(two - got);
        }
    }
    println!("merged with a fee: {made} of 6000; the most the one leg owed beyond the two: {most_more} sompi; the most below: {most_less} sompi");
    assert!(made > 3_000, "{made}");
}

/// A part of a position and its rest owe together what the whole owed, within a sompi (two roundings where there
/// was one): the number is a unit's, and a part is of whole units.
#[test]
fn a_part_and_its_rest_owe_what_the_whole_owed() {
    let mut x = Rng(0x15_19_5eed_0004);
    for _ in 0..3_000 {
        let entry = P / 2 + x.below(P);
        let l = leg(1, SC * (2 + x.below(1_000)) + if x.below(2) == 0 { 0 } else { x.below(SC) }, LONG, entry, x.below(entry / FEE_CAP + 1), 6_000);
        let units = SC * (1 + x.below(l.size / SC - 1));
        let (part, rest) = Position { a_margin: 100_000 * KAS1, ..position(&[l]) }.parted(units).expect("a part");
        assert_eq!(fee_day(&part.legs[0]).unwrap() + fee_day(&rest.legs[0]).unwrap(), fee_day(&l).unwrap());
        let t = 6_000 + x.below(900_000_000);
        let d = fee_at(&part.legs[0], t).unwrap() + fee_at(&rest.legs[0], t).unwrap() - fee_at(&l, t).unwrap();
        assert!((0..=1).contains(&d), "{d}");
    }
}

/// An entry: a futures leg says a fee a unit a day not below nothing and at most its entry over 200, counted
/// from its time; the leg as it enters keeps the number.
#[test]
fn an_entry_takes_a_fee_within_the_cap_and_no_other() {
    let pos = position(&[]);
    let at = |unit: i64| leg(1, 5 * SC, LONG, P, unit, 6_000);
    assert_eq!(fee_unit(&leg_with_fee(&at(0), 1_234)), 1_234);
    for (unit, ok) in [(0, true), (1, true), (P / FEE_CAP, true), (P / FEE_CAP + 1, false), (-1, false)] {
        assert_eq!(pos.c_marked(&at(unit), 0, 6_000).is_some(), ok, "a fee a unit a day of {unit}");
    }
    let back = XLeg { committee: leg_more(6_000, 864, 5, 0), ..at(0) };
    let fourth = XLeg { committee: leg_more(6_000, 0, 5, 1), ..at(0) };
    assert!(pos.c_marked(&back, 0, 6_000).is_none() && pos.c_marked(&fourth, 0, 6_000).is_none(), "a time back, or a fourth number: no leg that enters says one");
    assert!(pos.c_marked(&at(5), 0, 6_001).is_none(), "the leg says the entry's time");
    // A leg with a fee is an eighth of the largest leg at the most, so that a thousand days of it and its worth
    // are in a trace's sums no more than a leg without one: six such legs fit.
    let eighth = (MARGIN_MAX / LIM - 1) / 8;
    let big = |units: i64, unit: i64| leg(1, units * SC, LONG, LIM, unit, 6_000);
    assert!(pos.c_marked(&big(eighth, LIM / FEE_CAP), 0, 6_000).is_some() && pos.c_marked(&big(eighth + 1, 1), 0, 6_000).is_none() && pos.c_marked(&big(eighth + 1, 0), 0, 6_000).is_some());
    let l = big(eighth, LIM / FEE_CAP);
    let owed = fee_at(&l, LOCK_TIME_THRESHOLD - 1).unwrap() as i128 + worth(l.size, LIM);
    assert!(owed <= MARGIN_MAX as i128 && 6 * owed < i64::MAX as i128, "{owed}");
}
