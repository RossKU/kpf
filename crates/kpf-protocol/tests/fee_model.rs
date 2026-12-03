//! The holding fee of a position with one side behind a reserve, in numbers (docs/DESIGN-SWITCHES.md, B.5; first
//! built as docs/ARCHITECTURE-CLEARING.md 15.19): one signed number a unit a day, anchored on the direction; an end
//! at most 30 days after the clock on every leg with a fee; every count from the clock to the earlier of its time
//! and the end, rounded down; the bound of a leg whose fee side B pays held in its reserve's basis. What it changes of
//! a row, a mark, a net, a part, a bid, a call and the reserve's basis. The model alone. No script.

use kpf_protocol::backed::{fee_at, fee_back, fee_bound, fee_count, fee_day, fee_end, fee_entry_ok, fee_from, fee_of_a, fee_paid_by_b, fee_unit, leg_entered_until, leg_entered_with, leg_more, leg_time, leg_with_fee, Bid, DIR_SPOT, FEE_CAP, FEE_TERM, FEE_TICK, FEE_TICKS_MAX, KIND_C_LEG_CLOSE, KIND_C_LIQUIDATE, KIND_C_MARK, KIND_C_WITHDRAW};
use kpf_protocol::backed_row::*;
use kpf_protocol::cross::{XLeg, XTerms, MARGIN_MAX};
use kpf_protocol::reserve::{Called, Left, Places, Reserve, RowHead};
use kpf_protocol::state::{LOCK_TIME_THRESHOLD, LONG, SHORT};
use kpf_protocol::thin::Position;

const HEAD: CHead = CHead { rate: 550, tolerance: 50, t: 400, lines: 0 };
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
            _ => self.below(2 * (entry / FEE_CAP) + 1) - entry / FEE_CAP,
        }
    }
}

fn worth(n: i64, p: i64) -> i128 {
    n as i128 * p as i128 / SC as i128
}

fn terms() -> XTerms {
    XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 }
}

/// A futures leg of the market `m`, entered at `t` at the price `entry`, with the fee a unit a day `unit` to its
/// longest end.
fn leg(m: u8, size: i64, dir: i64, entry: i64, unit: i64, t: i64) -> XLeg {
    leg_entered_with(&XLeg { market: [m; 32], committee: [0xc0; 32], scale: SC, price_max: LIM, size, dir, entry }, t, unit)
}

fn position(legs: &[XLeg]) -> Position {
    Position { t: terms(), legs: legs.to_vec(), a_key: [1; 32], b_key: [2; 32], a_margin: 40 * KAS1, b_margin: 0, cooldown: 0, dispute_period: 600, bond_bps: 1_000, a_counter_margin: legs.len() as i64, b_counter_margin: 0, reserve: Some([0x5d; 32]) }
}

/// The count as B.5, item 3 says it, in 128 bits: a day's fee (the units' notional at the fee's size, rounded down)
/// by the whole ticks from the clock to the earlier of `t` and the end, a million at the most, over a thousand,
/// rounded down.
fn count_ref(l: &XLeg, t: i64) -> i128 {
    let u = fee_unit(l) as i128;
    if u == 0 || (l.dir != LONG && l.dir != SHORT) {
        return 0;
    }
    let day = l.size as i128 * u.abs() / l.scale as i128;
    let dt = (fee_end(l) as i128).min(t as i128) - (leg_time(l) as i128 - fee_back(l) as i128);
    if dt <= 0 {
        return 0;
    }
    day * (dt / FEE_TICK as i128).min(FEE_TICKS_MAX as i128) / 1_000
}

#[test]
fn a_count_runs_from_the_clock_to_the_earlier_of_its_time_and_the_end_rounded_down_and_its_sign_names_the_payer() {
    // Five units at ten basis points of 30 KAS a day: 0.15 KAS a day, for 30 days at the most.
    let l = leg(1, 5 * SC, LONG, P, P / 1_000, 6_000);
    assert_eq!((leg_time(&l), fee_back(&l), fee_unit(&l), fee_end(&l), fee_from(&l), fee_day(&l)), (6_000, 0, P / 1_000, 6_000 + FEE_TERM, Some(6_000), Some(15_000_000)));
    assert_eq!(FEE_TERM, 864_000 * 30, "30 days at ten blocks a second");
    for (t, want) in [(0, 0), (6_000, 0), (6_000 + FEE_TICK - 1, 0), (6_000 + FEE_TICK, 15_000), (6_000 + 2 * FEE_TICK - 1, 15_000), (6_000 + 864_000, 15_000_000), (6_000 + FEE_TERM - 1, 449_985_000), (6_000 + FEE_TERM, 450_000_000), (6_000 + 864_000 * 1_000, 450_000_000)] {
        assert_eq!(fee_count(&l, t), Some(want), "at {t}");
        assert_eq!(fee_at(&l, t), Some(want), "a long at a fee above nothing: side A pays, at {t}");
    }
    // Rounded down: a day's fee of 1,001 sompi owes 1 at the first tick, 999 at the 999th.
    let odd = leg(1, SC, SHORT, P, -1_001, 6_000);
    assert_eq!((fee_day(&odd), fee_count(&odd, 6_000 + FEE_TICK), fee_count(&odd, 6_000 + 999 * FEE_TICK)), (Some(1_001), Some(1), Some(999)));
    assert_eq!((fee_of_a(&odd), fee_at(&odd, 6_000 + 999 * FEE_TICK)), (1_001, Some(999)), "a short at a fee below nothing: side A pays");
    // The four of the sign: side A pays where long and above nothing, or short and below.
    for (dir, unit, a_pays) in [(LONG, 7, true), (LONG, -7, false), (SHORT, 7, false), (SHORT, -7, true)] {
        let x = leg(1, 1_000 * SC, dir, P, unit, 6_000);
        let f = fee_count(&x, 6_000 + 864_000).unwrap();
        assert!(f > 0);
        assert_eq!((fee_paid_by_b(&x), fee_at(&x, 6_000 + 864_000), fee_bound(&x)), (!a_pays, Some(if a_pays { f } else { -f }), Some(if a_pays { 0 } else { fee_count(&x, i64::MAX).unwrap() })), "{dir} {unit}");
    }
    // Nothing: a leg with no fee, a leg of another way (an option has its strike there; a token leg its vault).
    assert_eq!(fee_at(&leg(1, 5 * SC, LONG, P, 0, 6_000), i64::MAX / 2), Some(0));
    for dir in [3, 4, 5, 6, DIR_SPOT] {
        let o = XLeg { dir, committee: leg_more(6_000, 9_000_000, P, KAS1), ..leg(1, 5 * SC, LONG, P, 0, 6_000) };
        assert_eq!((fee_day(&o), fee_at(&o, 8_000_000), fee_bound(&o), fee_of_a(&o)), (Some(0), Some(0), Some(0), 0), "way {dir}");
    }
    // A fee leg past its end counts nothing more; an end at or before the clock counts nothing.
    let past = XLeg { committee: leg_more(6_000, 0, -50, 5_000), ..l };
    assert_eq!(fee_count(&past, 9_000_000), Some(0));
    // Random legs, both signs, both directions, times before, within and after the term, a clock moved by a net.
    let mut x = Rng(0xb5_0001);
    for n in 0..20_000 {
        let entry = 1 + x.below(LIM);
        let t = x.below(LOCK_TIME_THRESHOLD / 2);
        let unit = x.unit(entry);
        let end = if unit == 0 { 0 } else { t + 1 + x.below(FEE_TERM) };
        let scale = 1 + x.below(SC);
        let mut l = leg_entered_until(&XLeg { market: [1; 32], committee: [0; 32], scale, price_max: LIM, size: 1 + x.below(EIGHTH * scale), dir: if n % 2 == 0 { LONG } else { SHORT }, entry }, t, unit, end);
        if n % 7 == 0 {
            l.committee = leg_more(t, x.below(2 * FEE_TERM) - FEE_TERM / 2, unit, end);
        }
        let at = match x.below(4) {
            0 => end + x.below(FEE_TERM),
            1 => t - x.below(FEE_TERM),
            _ => t + x.below(2 * FEE_TERM),
        };
        let Some(c) = fee_count(&l, at) else { panic!("counted: {l:?} at {at}") };
        assert_eq!(c as i128, count_ref(&l, at), "{l:?} at {at}");
        assert!(c <= fee_count(&l, end).unwrap() && fee_count(&l, end.max(at)) == fee_count(&l, end), "never past the count at the end");
        assert_eq!(fee_at(&l, at), Some(if fee_of_a(&l) < 0 { -c } else { c }));
        assert_eq!(fee_bound(&l), Some(if fee_paid_by_b(&l) { fee_count(&l, end).unwrap() } else { 0 }));
        // (A fresh leg's bound is at most 30 days of its day: 30,000 ticks.)
        if fee_back(&l) == 0 {
            assert!(fee_count(&l, end).unwrap() as i128 <= 30 * fee_day(&l).unwrap() as i128);
        }
    }
    // The largest leg with a fee a market takes, at the cap, its whole term: counted, and with its worth it fits.
    let most = leg(1, EIGHTH * SC, SHORT, LIM, LIM / FEE_CAP, 0);
    let f = fee_bound(&most).expect("counted");
    assert_eq!(f as i128, worth(most.size, LIM / FEE_CAP) * 30);
    assert!(kpf_protocol::thin::leg_size_ok(&most) && 6 * (f as i128 + worth(most.size, LIM)) < i64::MAX as i128);
}

/// On random positions of up to six futures legs, each with a fee of either sign or none, at times before and past
/// the legs' ends, in a withdrawal (every leg stays), a leaving of one leg, a leaving of all and a step: the rows are
/// the rows of the same legs with no fee, but that the first sum is less by the signed fees of the legs so far (more
/// where side B pays), the fifth by those of the legs that left, and the fourth counts each staying leg's loss with
/// its fee. What is asked (R, the bands, a step's price's sum, the worths) is the same.
#[test]
fn a_row_with_a_fee_is_the_row_without_it_less_or_more_by_the_fee_in_what_the_legs_gained() {
    let mut x = Rng(0xb5_0002);
    let (mut paid, mut owed) = (0, 0);
    for n in 0..3_000 {
        let count = 1 + x.below(6) as usize;
        let t0 = 2_000_000 + x.below(900_000_000);
        let legs: Vec<XLeg> = (0..count)
            .map(|i| {
                let entry = P / 2 + x.below(P);
                let unit = x.unit(entry);
                leg(i as u8 + 1, (1 + x.below(1_400)) * 10_000_000, if x.below(2) == 0 { LONG } else { SHORT }, entry, unit, t0 - x.below(t0.min(if n % 2 == 0 { FEE_TERM } else { 400_000_000 })))
            })
            .collect();
        let bare: Vec<XLeg> = legs.iter().map(|l| XLeg { committee: leg_more(leg_time(l), 0, 0, 0), ..*l }).collect();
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
            paid += (f > 0) as usize;
            owed += (f < 0) as usize;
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
    }
    assert!(paid > 2_000 && owed > 2_000, "{paid} {owed}");
}

/// A mark changes nothing of the fee (the mark that asks the fee alone is not built: B.5, item 4). A leg left at a
/// price and a time asks its reserve, in all, the same whether it was marked on the way or not: the mark's note asks
/// what it gained to the price said and no fee; its first sum at the mark is what it has beyond, less the signed fee;
/// and the leaving after asks the rest less the whole signed fee.
#[test]
fn a_leg_marked_on_its_way_leaves_for_what_it_leaves_for_unmarked() {
    let mut x = Rng(0xb5_0003);
    for n in 0..3_000 {
        let dir = if n % 2 == 0 { LONG } else { SHORT };
        let entry = P / 2 + x.below(P);
        let unit = x.unit(entry);
        let l = leg(1, (1 + x.below(1_400)) * 10_000_000, dir, entry, unit, 6_000);
        let (t1, a1, ne) = (6_000 + x.below(40_000_000), P / 2 + x.below(P), P / 2 + x.below(P));
        let (t2, a2) = (t1 + x.below(40_000_000), P / 2 + x.below(P));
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

// (Two legs made one, under B.5's rule of one payer and one end: tests/holding_model.rs and tests/holding_engine.rs.)

/// A part of a position and its rest owe together no more than the whole, and at most a sompi a day of the term less
/// (30 sompi a part: SC-7): the number is a unit's, a part is of whole units, and each day is rounded down. So their
/// bounds sum to no more than the whole's.
#[test]
fn a_part_and_its_rest_owe_and_hold_no_more_than_the_whole() {
    let mut x = Rng(0xb5_0005);
    for _ in 0..3_000 {
        let entry = P / 2 + x.below(P);
        let unit = x.unit(entry);
        let l = leg(1, SC * (2 + x.below(1_000)) + if x.below(2) == 0 { 0 } else { x.below(SC) }, if x.below(2) == 0 { LONG } else { SHORT }, entry, unit, 6_000);
        let units = SC * (1 + x.below(l.size / SC - 1));
        let (part, rest) = Position { a_margin: 100_000 * KAS1, ..position(&[l]) }.parted(units).expect("a part");
        let (p, r) = (part.legs[0], rest.legs[0]);
        assert!(fee_day(&p).unwrap() + fee_day(&r).unwrap() <= fee_day(&l).unwrap() && fee_day(&p).unwrap() + fee_day(&r).unwrap() + 1 >= fee_day(&l).unwrap());
        assert!(fee_bound(&p).unwrap() + fee_bound(&r).unwrap() <= fee_bound(&l).unwrap());
        let t = 6_000 + x.below(2 * FEE_TERM);
        let d = fee_count(&l, t).unwrap() - fee_count(&p, t).unwrap() - fee_count(&r, t).unwrap();
        assert!((0..=31).contains(&d), "{d}");
    }
}

/// An entry (`KpfBackedOpenLeg`, B.5, items 1 and 2): a futures leg says a fee a unit a day of either sign, its size
/// at most its entry over 200, an eighth of the largest leg where it is not nothing, and an end after the entry's time
/// and at most 30 days after it; a leg with no fee says no end. The leg as it enters keeps the numbers.
#[test]
fn an_entry_takes_a_signed_fee_within_the_cap_and_an_end_within_the_term_and_no_other() {
    let pos = position(&[]);
    let t0 = 6_000;
    let at = |unit: i64, end: i64| leg_entered_until(&XLeg { market: [1; 32], committee: [0; 32], scale: SC, price_max: LIM, size: 5 * SC, dir: LONG, entry: P }, t0, unit, end);
    assert_eq!((fee_unit(&leg_with_fee(&at(0, 0), 1_234)), fee_end(&leg_with_fee(&at(5, t0 + 9), -3))), (1_234, t0 + 9));
    for (unit, end, ok) in [
        (0, 0, true),
        (0, t0 + 1, false),
        (1, t0 + FEE_TERM, true),
        (-1, t0 + FEE_TERM, true),
        (P / FEE_CAP, t0 + 1, true),
        (-P / FEE_CAP, t0 + 1, true),
        (P / FEE_CAP + 1, t0 + 1, false),
        (-P / FEE_CAP - 1, t0 + 1, false),
        (5, 0, false),
        (5, t0, false),
        (-5, t0 + FEE_TERM + 1, false),
    ] {
        assert_eq!(pos.c_marked(&at(unit, end), 0, t0).is_some(), ok, "a fee a unit a day of {unit} to {end}");
        assert_eq!(fee_entry_ok(&at(unit, end), t0), ok);
    }
    let back = XLeg { committee: leg_more(t0, 864, 5, t0 + 9), ..at(0, 0) };
    assert!(pos.c_marked(&back, 0, t0).is_none(), "a time back: no leg that enters says one");
    assert!(pos.c_marked(&at(5, t0 + 9), 0, t0 + 1).is_none(), "the leg says the entry's time");
    let big = |units: i64, unit: i64| leg_entered_until(&XLeg { market: [1; 32], committee: [0; 32], scale: SC, price_max: LIM, size: units * SC, dir: SHORT, entry: LIM }, t0, unit, if unit == 0 { 0 } else { t0 + FEE_TERM });
    for u in [LIM / FEE_CAP, -LIM / FEE_CAP] {
        assert!(pos.c_marked(&big(EIGHTH, u), 0, t0).is_some() && pos.c_marked(&big(EIGHTH + 1, u.signum()), 0, t0).is_none());
    }
    assert!(pos.c_marked(&big(EIGHTH + 1, 0), 0, t0).is_some());
}

/// The reserve's basis (B.5, items 5 and 6): over random entries and leavings of legs with fees of either sign or
/// none, the basis is the sum, over the legs it holds, of their notional at entry as side B's and of the bound of
/// each whose fee side B pays; its equity at any prices is less by those bounds than the same reserve's with the
/// fees taken away. A leaving takes off what the entry added.
#[test]
fn a_reserves_basis_holds_the_bound_of_every_leg_whose_fee_it_pays() {
    let mut x = Rng(0xb5_0006);
    for run in 0..200 {
        let mut s = Reserve::opened(terms(), [2; 32], 1_000_000 * KAS1, 0, 600, 1_000, [0x5d; 32]);
        let mut bare = s;
        let mut held: Vec<XLeg> = vec![];
        for step in 0..60 {
            if held.is_empty() || x.below(3) != 0 {
                let entry = P / 2 + x.below(P);
                let unit = x.unit(entry);
                let l = leg(1 + x.below(3) as u8, (1 + x.below(1_400)) * SC, if x.below(2) == 0 { LONG } else { SHORT }, entry, unit, 6_000 + step);
                s = s.booked(&l).expect("booked");
                bare = bare.booked(&XLeg { committee: leg_more(leg_time(&l), 0, 0, 0), ..l }).expect("booked");
                held.push(l);
            } else {
                let k = x.below(held.len() as i64) as usize;
                let l = held.remove(k);
                let note = Left { sid: s.sid, legs: vec![l], key: [1; 32], asked: 0 };
                s = s.left(&note).expect("left").0;
                bare = bare.left(&Left { legs: vec![XLeg { committee: leg_more(leg_time(&l), 0, 0, 0), ..l }], ..note }).expect("left").0;
            }
            let bounds: i64 = held.iter().map(|l| fee_bound(l).unwrap()).sum();
            let entered: i64 = held.iter().map(|l| (if l.dir == LONG { -1 } else { 1 }) * worth(l.size, l.entry) as i64).sum();
            assert_eq!((s.basis, s.basis - bare.basis), (entered + bounds, bounds), "run {run}, step {step}");
            let p: [i64; 4] = [P, P * 11 / 10, P * 9 / 10, P];
            assert_eq!(bare.equity(p).unwrap() - s.equity(p).unwrap(), bounds, "the equity is less by the bounds");
        }
    }
}

/// The gate of an entry sees this leg's bound beside the row's requirement (B.5, item 7): a reserve that holds the
/// requirement of the row with the leg and less than its bound more does not take a leg whose fee it pays, and takes
/// the same leg whose fee side A pays.
#[test]
fn the_gate_of_an_entry_sees_the_legs_bound() {
    let base = Reserve::opened(terms(), [2; 32], 0, 0, 600, 1_000, [0x5d; 32]);
    let l = |unit: i64| leg(1, 1_000 * SC, LONG, P, unit, 6_000);
    let b = fee_bound(&l(-P / 1_000)).unwrap();
    assert!(b > 0 && fee_bound(&l(P / 1_000)) == Some(0));
    // (The least the reserve holds for the row with the leg alone: found by the gate itself.)
    let least = (0..).map(|k| k * KAS1 / 100).find(|h| Reserve { held: *h, ..base }.entered(&l(0), 0, 6_000).is_ok()).unwrap();
    let at = |h: i64, unit: i64| Reserve { held: h, ..base }.entered(&l(unit), 0, 6_000).is_ok();
    assert!(at(least, P / 1_000) && !at(least, -P / 1_000) && at(least + b, -P / 1_000) && !at(least + b - KAS1 / 100, -P / 1_000));
    let after = Reserve { held: least + b, ..base }.entered(&l(-P / 1_000), 0, 6_000).unwrap();
    assert_eq!(after.basis, -(worth(1_000 * SC, P) as i64) + b);
}

/// A bid (B.5, item 9): its most fee is what its bidder, side A after, pays a unit a day, signed. A fill takes a leg
/// whose fee as side A pays it is at most that, and pays the seller less by the signed fee to the bid's time: more
/// where side B pays it. A bid of a most fee below nothing takes only legs that pay at least that.
#[test]
fn a_bid_counts_the_signed_fee_and_takes_no_leg_above_its_most() {
    for (dir, unit) in [(LONG, 7), (LONG, -7), (SHORT, 7), (SHORT, -7)] {
        let l = leg(1, 100 * SC, dir, P, unit * 1_000, 6_000);
        let pos = Position { a_margin: 10 * KAS1, ..position(&[l]) };
        let bid = |fmax: i64| Bid { sid: [0x5d; 32], key: [9; 32], tpl: Bid::template(&pos.terms(), &l), direction: dir, price: P, left: l.size, cmax: LIM, floor: 0, fmax, upto: 6_000 + 10 * 864_000 };
        let fee = fee_at(&l, 6_000 + 10 * 864_000).unwrap();
        assert!(fee != 0 && bid(-MARGIN_MAX).opens() && !bid(-MARGIN_MAX - 1).opens());
        let (_, _, pay) = pos.filled(&bid(MARGIN_MAX), 1_000 * KAS1, 7_000).expect("filled");
        assert_eq!(pay, 10 * KAS1 - fee, "{dir} {unit}: the position's coins and no gain at its entry's price, less the signed fee");
        let a = fee_of_a(&l);
        assert!(pos.filled(&bid(a), 1_000 * KAS1, 7_000).is_ok() && pos.filled(&bid(a - 1), 1_000 * KAS1, 7_000).is_err(), "the bid's most against the fee as the bidder pays it");
    }
}

/// A call (B.5, item 10): each futures leg's due at the call's price is less by the signed fee to the call's time:
/// more where side B pays it, counted to the leg's end and no further.
#[test]
fn a_call_pays_the_signed_fee_to_its_time_and_no_further_than_the_end() {
    let mut x = Rng(0xb5_0007);
    for n in 0..500 {
        let legs: Vec<XLeg> = (0..1 + x.below(4)).map(|i| {
            let entry = P / 2 + x.below(P);
            let unit = x.unit(entry);
            leg(i as u8 + 1, (1 + x.below(1_400)) * SC, if x.below(2) == 0 { LONG } else { SHORT }, entry, unit, 6_000 + x.below(100_000))
        }).collect();
        let pos = Position { a_margin: 100_000 * KAS1, ..position(&legs) };
        let time = 10_000_000 + if n % 2 == 0 { x.below(FEE_TERM) } else { FEE_TERM + x.below(FEE_TERM) };
        let mut heads: Places<RowHead> = Places::default();
        let mut prices: Places<i64> = Places::default();
        for (i, l) in legs.iter().enumerate() {
            heads.0[i] = RowHead::of(l);
            prices.0[i] = P / 2 + x.below(P);
        }
        let call = Called { sid: [0x5d; 32], time, heads, prices };
        let step = pos.call_close(&call, 200_000 * KAS1).expect("a call close");
        let want: i64 = legs.iter().enumerate().map(|(i, l)| {
            let (wp, we) = (worth(l.size, prices.0[i]) as i64, worth(l.size, l.entry) as i64);
            (if l.dir == LONG { wp - we } else { we - wp }) - fee_at(l, time).unwrap()
        }).sum();
        assert_eq!(step.gain, want, "{n}");
        assert!(legs.iter().all(|l| fee_at(l, time) == fee_at(l, time + FEE_TERM) || time < fee_end(l)));
    }
}
