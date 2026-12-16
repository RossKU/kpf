//! Step O0 of docs/DESIGN-OPTIONS.md: the model of the risk number R and what reads it (`kpf_protocol::options`), held to
//! every number the page marks (c) that O0 can compute (its tables of 2.6 and 3.3, the thresholds, the step at 11.1, the
//! review's hedged side and rounding case, the stater's cap, the writer's floor and least, the bond and its base, the
//! days, the day tables' and the posts' arithmetic), and its random tests: R never below the worst loss a move of the
//! rate can take by the ends' arithmetic; futures alone never below the built rule and above it by less than a sompi a
//! unit and a few a leg; the companion's search missing no restoring cut. Prices are sompi a unit at a scale of 1 unless
//! said; a (c) number of the page is to two or three decimals, and the model adds the sompi a leg each sum is rounded by
//! against the side (2.6, 1), which a test says where it is in a number.

use kpf_protocol::bilateral::{rate_up, worth, BilateralTerms, STEP_FEE_MIN};
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::cross::{XTerms, SIDE_A, SIDE_B};
use kpf_protocol::options::*;

const KAS: i64 = 100_000_000;
const M: [u8; 32] = [0x11; 32];
const M2: [u8; 32] = [0x22; 32];
const C: [u8; 32] = [0x63; 32];

/// Decimal KAS to sompi ("10.9005" is 1,090,050,000).
fn s(x: &str) -> i64 {
    let (w, f) = x.split_once('.').unwrap_or((x, ""));
    let f = format!("{f:0<8}");
    w.parse::<i64>().unwrap() * KAS + f[..8].parse::<i64>().unwrap()
}

/// A day of the market M far from the statements below (they are before it by more than any T).
fn day() -> i64 {
    next_day_of(&M, 100 * DAY_DAA, DAY_DAA)
}

fn before() -> i64 {
    day() - 100_000
}

fn pos(legs: Vec<Leg>, a_margin: i64, b_margin: i64) -> Position {
    Position { t: Terms::REFERENCE, legs, a_margin, b_margin, a_ask: 0, b_ask: 0, base: 0 }
}

/// P183-O (the page's example): A holds a call of 10 units at K 10 and x 0.5; A brought 5.2, B 10 and holds 15 after
/// the match; the base 15.
fn p183o() -> Position {
    let l = Leg::option(M, C, 1, 10, true, true, s("10"), day(), s("0.5"));
    Position { base: s("15"), ..pos(vec![l], s("0.2"), s("15")) }
}

fn fut(n: i64, a_long: bool, entry: &str) -> Leg {
    Leg::futures(M, C, 1, n, a_long, s(entry))
}

fn opt(n: i64, call: bool, a_holds: bool, k: &str, x: &str) -> Leg {
    Leg::option(M, C, 1, n, call, a_holds, s(k), day(), s(x))
}

fn r(p: &Position, side: i64, a: &str, rate: i64) -> i64 {
    let prices = vec![s(a); p.legs.len()];
    p.risk(side, &prices, before(), rate).unwrap().total()
}

fn gross(p: &Position, side: i64, a: &str, rate: i64) -> i64 {
    p.gross(side, &vec![s(a); p.legs.len()], before(), rate)
}

// ---------------------------------------------------------------- 2.6's table, 3.3 and 3.4

/// 2.6's first row and 3.3 before the day: P183-O's writer at 9, 9.6, 10 and 11 (r 5 %), gross 4.50, 4.80, 5.00, 5.50,
/// R 0, 0.80, 5.00, 5.50; at the liquidation's 4.5 %, R 0 at 9 (gross 4.05), 0.32 at 9.6, 4.50 at 10 and 4.95 at 11; below
/// its line (5.5 %) from 10.9005 and liquidated from 11.0048.
#[test]
fn p183o_the_writers_r_against_the_gross_rule() {
    let p = p183o();
    for (a, g, want) in [("9", "4.5", "0"), ("9.6", "4.8", "0.8"), ("10", "5", "5"), ("11", "5.5", "5.5")] {
        assert_eq!(gross(&p, SIDE_B, a, 500), s(g), "gross at {a}");
        assert_eq!(r(&p, SIDE_B, a, 500), s(want) + 1, "R at {a} (and the sompi a leg)");
    }
    assert_eq!(gross(&p, SIDE_B, "9", 450), s("4.05"));
    for (a, want) in [("9", "0"), ("9.6", "0.32"), ("10", "4.5"), ("11", "4.95")] {
        assert_eq!(r(&p, SIDE_B, a, 450), s(want) + 1, "R at 4.5 % at {a}");
    }
    let at = |a: &str| vec![s(a)];
    assert!(!p.below_line(SIDE_B, &at("10.9004"), before()).unwrap());
    assert!(p.below_line(SIDE_B, &at("10.9005"), before()).unwrap());
    assert!(!p.liquidated(SIDE_B, &at("11.0047"), before()).unwrap());
    assert!(p.liquidated(SIDE_B, &at("11.0048"), before()).unwrap());
    // (The holder, on the worthless line: nothing at 9 and the worth exercised at 11, its R(M) a sompi.)
    assert_eq!(r(&p, SIDE_A, "9", 450), 1);
    assert_eq!(r(&p, SIDE_A, "11", 450), s("10") + 1);
}

/// 2.6's second and third rows and 3.4: A long 10 at 10 and A wrote a call at 11 (x 0.5); A's gross 10.00 and 11.50,
/// R 5.00 and 0.75; B, short and holding the call: gross 5.00 and 10.75, R on the worthless line 5.00 and 10.75, on the
/// exercised line 10.00 and nothing. The covered call keeps W 5.75 (N_s 115) and at 11.5 its R at the line's rate is
/// 1.325.
#[test]
fn the_covered_call_and_its_counterpart() {
    let p = pos(vec![fut(10, true, "10"), opt(10, true, false, "11", "0.5")], s("20"), s("20"));
    assert_eq!((gross(&p, SIDE_A, "10", 500), gross(&p, SIDE_A, "11.5", 500)), (s("10"), s("11.5")));
    assert_eq!((r(&p, SIDE_A, "10", 500), r(&p, SIDE_A, "11.5", 500)), (s("5") + 2, s("0.75") + 2));
    assert_eq!((gross(&p, SIDE_B, "10", 500), gross(&p, SIDE_B, "11.5", 500)), (s("5"), s("10.75")));
    assert_eq!((r(&p, SIDE_B, "10", 500), r(&p, SIDE_B, "11.5", 500)), (s("5") + 2, s("10.75") + 2));
    let ex = pos(vec![p.legs[0], p.legs[1].on_line(EXERCISED)], s("20"), s("20"));
    assert_eq!((r(&ex, SIDE_B, "10", 500), r(&ex, SIDE_B, "11.5", 500)), (s("10") + 2, 2));
    // 3.4: W of N_s 115, and R at the line's rate at 11.5; liquidated at 5 against the gross 10 (0.3).
    assert_eq!(p.legs[1].series_notional(), s("115") as i128);
    assert_eq!(p.written(SIDE_A, before()), s("5.75"));
    assert_eq!(r(&p, SIDE_A, "11.5", 550), s("1.325") + 2);
    let price = |a: &str| vec![s(a); 2];
    for a in ["10", "11.5"] {
        // (A's floor keeps 5.75 at 10 and at 11.5: W is above R, and nothing was asked.)
        assert_eq!(p.floor(SIDE_A, &price(a), before()).unwrap(), s("5.75"), "at {a}");
    }
}

/// 2.6's fourth row and 2.6, 5: A long 10 at 10 and holding a put at 9.5; gross 9.50, 5.00, 5.50 at 9, 10, 11; R on the
/// worthless line the same; on the exercised line 0, 5.00, 15.00. Within T of the day the put counts worthless: its R at
/// 9 from 0 to 9.50. T is 2,500 DAA at the tool's terms, 4,100 with a period of 2,000.
#[test]
fn the_protective_put_its_two_lines_and_the_day_near() {
    let p = pos(vec![fut(10, true, "10"), opt(10, false, true, "9.5", "0.3")], s("20"), s("20"));
    let ex = pos(vec![p.legs[0], p.legs[1].on_line(EXERCISED)], s("20"), s("20"));
    for (a, g, w, e) in [("9", "9.5", "9.5", "0"), ("10", "5", "5", "5"), ("11", "5.5", "5.5", "15")] {
        assert_eq!(gross(&p, SIDE_A, a, 500), s(g), "gross at {a}");
        assert_eq!(r(&p, SIDE_A, a, 500), s(w) + 2, "worthless at {a}");
        assert_eq!(r(&ex, SIDE_A, a, 500), s(e) + 2, "exercised at {a}");
    }
    assert_eq!(statement_life(100, 600), 2_500);
    assert_eq!(statement_life(100, 2_000), 4_100);
    assert_eq!(Terms::REFERENCE.life(), 2_500);
    let nine = vec![s("9"); 2];
    assert_eq!(ex.risk(SIDE_A, &nine, day() - 2_501, 500).unwrap().total(), 2);
    assert_eq!(ex.risk(SIDE_A, &nine, day() - 2_500, 500).unwrap().total(), s("9.5") + 2);
    let long = Position { t: Terms { dispute_period: 2_000, ..Terms::REFERENCE }, ..ex.clone() };
    assert_eq!(long.risk(SIDE_A, &nine, day() - 4_101, 500).unwrap().total(), 2);
    assert_eq!(long.risk(SIDE_A, &nine, day() - 4_100, 500).unwrap().total(), s("9.5") + 2);
}

/// 3.3 at the day: D's price 9, 10.5, 11, 11.5: A's due 0.20, 5.20, 10.20, 15.20, B's 15, 10, 5, 0; a gap at 12 pays A
/// B's 15 of the 20 owed. From the day the option asks nothing and W is gone.
#[test]
fn p183o_at_the_day() {
    let p = p183o();
    let at = day();
    for (d, a, b) in [("9", "0.2", "15"), ("10.5", "5.2", "10"), ("11", "10.2", "5"), ("11.5", "15.2", "0"), ("12", "15.2", "0")] {
        assert_eq!((p.due(SIDE_A, &[s(d)]), p.due(SIDE_B, &[s(d)])), (s(a), s(b)), "at {d}");
    }
    assert_eq!(p.legs[0].exercised(s("12")), s("20") as i128, "the payoff owed at 12, of which 15 is paid");
    assert_eq!(p.risk(SIDE_B, &[s("11")], at, 450).unwrap(), Risk::default());
    assert_eq!(p.written(SIDE_B, at), 0);
    assert_eq!(p.floor(SIDE_B, &[s("11")], at).unwrap(), 0);
    assert!(!p.steppable(0, at), "an ended option is no step's");
}

/// 3.3, a step at 11.1: B's due 4.00 against R 4.995 at 4.5 %; the least step that restores cuts four units (the fee
/// 0.222; B's due after it 3.778 against R of six units at 5.5 %, 3.663; at three units 3.834 against 4.274); A, the
/// stater, is paid 4.48 (below its surplus after the cut, 4.60: its due 11.20 less the six calls' worth kept whole).
#[test]
fn p183o_a_step_at_11_1() {
    let p = p183o();
    let a = [s("11.1")];
    let t0 = before();
    assert_eq!(p.due(SIDE_B, &a), s("4"));
    assert_eq!(p.risk(SIDE_B, &a, t0, 450).unwrap().total(), s("4.995") + 1);
    assert!(p.liquidated(SIDE_B, &a, t0).unwrap());
    assert_eq!(p.least_step(SIDE_B, 0, &a, t0).unwrap(), Some(4));
    assert_eq!(p.fee(0, 4, &a, t0), s("0.222"));
    assert_eq!(p.cut(0, 4).risk(SIDE_B, &a, t0, 550).unwrap().total(), s("3.663") + 1);
    assert!(p.restores(SIDE_B, 0, 4, &a, t0).unwrap() && p.restores(SIDE_B, 0, 5, &a, t0).unwrap());
    assert_eq!(p.due(SIDE_B, &a) - p.fee(0, 3, &a, t0), s("3.8335"));
    assert_eq!(p.cut(0, 3).risk(SIDE_B, &a, t0, 550).unwrap().total(), s("4.2735") + 1);
    assert!(!p.restores(SIDE_B, 0, 3, &a, t0).unwrap());
    assert!(p.whole_refused(SIDE_B, &a, t0).unwrap());
    assert_eq!(p.due(SIDE_A, &a), s("11.2"));
    assert_eq!(p.cut(0, 4).risk(SIDE_A, &a, t0, 550).unwrap().total(), s("6.6") + 1);
    assert_eq!(p.stater_paid(SIDE_B, 0, 4, &a, t0).unwrap(), s("4.48"));
}

/// 2.7 (review R1, M1): B wrote 10 calls at 10 and is long 5 futures; at 11 its due 2.00 against R 2.475 at 4.5 %. The
/// deepest steps do not restore (nine calls: 1.505 against 2.42; four futures: 1.78 against 5.445), cuts of two to seven
/// calls do (two: 1.89 against 1.815, fee 0.11): the whole is WRONG, and the companion finds them.
#[test]
fn the_reviews_hedged_side_and_the_whole_refused() {
    let p = pos(vec![opt(10, true, true, "10", "0.5"), fut(5, false, "11")], s("5"), s("12"));
    let a = [s("11"), s("11")];
    let t0 = before();
    assert_eq!(p.due(SIDE_B, &a), s("2"));
    assert_eq!(p.risk(SIDE_B, &a, t0, 450).unwrap().total(), s("2.475") + 2);
    assert!(p.liquidated(SIDE_B, &a, t0).unwrap());
    let after = |k: usize, u: i64| (p.due(SIDE_B, &a) - p.fee(k, u, &a, t0), p.cut(k, u).risk(SIDE_B, &a, t0, 550).unwrap().total());
    assert_eq!(after(0, 9), (s("1.505"), s("2.42") + 2));
    assert_eq!(after(1, 4), (s("1.78"), s("5.445") + 2));
    assert_eq!(after(0, 2), (s("1.89"), s("1.815") + 2));
    assert_eq!(p.fee(0, 2, &a, t0), s("0.11"));
    let restoring: Vec<i64> = (1..10).filter(|u| p.restores(SIDE_B, 0, *u, &a, t0).unwrap()).collect();
    assert_eq!(restoring, vec![2, 3, 4, 5, 6, 7]);
    assert!((1..5).all(|u| !p.restores(SIDE_B, 1, u, &a, t0).unwrap()), "no cut of the futures restores");
    let found = p.restoring_cuts(SIDE_B, &a, t0).unwrap();
    println!("the companion's search on the review's side: {found:?}");
    assert!(!found.is_empty() && found.iter().all(|(k, u)| *k == 0 && restoring.contains(u)));
    assert!(p.whole_refused(SIDE_B, &a, t0).unwrap());
    assert_eq!(p.least_step(SIDE_B, 0, &a, t0).unwrap(), Some(2));
    assert_eq!(p.least_step(SIDE_B, 1, &a, t0).unwrap(), None);
}

/// 2.7 (review R1, L5): A long 10 futures and holding 10 calls at 8.5, at 10, due 20.505 against R 20.500; stepping 4 of
/// B's futures would pay it 4.101 and leave it 16.404 against 18.300; capped, it is paid 2.205 and stands at 18.300 (the
/// model: a sompi a leg less, and more).
#[test]
fn the_stepper_is_paid_no_more_than_leaves_it_at_its_line() {
    let p = pos(vec![fut(10, true, "10"), opt(10, true, true, "8.5", "1")], s("5.505"), s("20"));
    let a = [s("10"), s("10")];
    let t0 = before();
    assert_eq!(p.due(SIDE_A, &a), s("20.505"));
    assert_eq!(p.risk(SIDE_A, &a, t0, 550).unwrap().total(), s("20.5") + 2);
    assert!(p.liquidated(SIDE_B, &a, t0).unwrap(), "B is below its line, so A steps it");
    assert_eq!(p.cut(0, 4).risk(SIDE_A, &a, t0, 550).unwrap().total(), s("18.3") + 2);
    let (wa, wb) = p.notionals(&a, t0);
    assert_eq!((wa, wb), (s("100"), s("200")));
    let m = s("20.505");
    let share = m - kpf_protocol::bilateral::cut_scaled(m, wb, p.piece(0, 4, &a));
    assert_eq!((share, m - share), (s("4.101"), s("16.404")), "uncapped");
    assert_eq!(p.stater_paid(SIDE_B, 0, 4, &a, t0).unwrap(), s("2.205") - 2, "capped at its surplus after the cut");
}

/// 2.6, 4 (review R2, N1): P183-O's writer at 9 has R of nothing at the line's rate (U is 9.495: a sompi) and would take
/// all 15 by R alone; with W of N_s 105 it keeps 5.25 and takes 9.75.
#[test]
fn the_writers_floor_keeps_w() {
    let p = p183o();
    let nine = [s("9")];
    assert_eq!(bounds(s("9"), 550).1, s("9.495"));
    assert_eq!(p.line(SIDE_B, &nine, before(), 550).unwrap(), 1);
    assert_eq!(p.written(SIDE_B, before()), s("5.25"));
    assert_eq!(p.floor(SIDE_B, &nine, before()).unwrap(), s("5.25"));
    assert_eq!(p.take_max(SIDE_B, &nine, before()).unwrap(), s("9.75"));
    assert_eq!(p.written(SIDE_A, before()), 0, "the holder wrote nothing");
    // (A counter margin asked of a side above both is its floor.)
    let asked = Position { a_ask: s("7"), ..p.clone() };
    assert_eq!(asked.floor(SIDE_B, &nine, before()).unwrap(), s("7"));
}

/// 2.4, 3 (review R1, L4): a deep in-the-money write at K 5, a price of 10 and x 5.1: the writer's share before the
/// premium at least 5.05 starts it at a due of 6.05; checked after the premium it would start at 1.00 against R 4.50.
#[test]
fn the_writers_least_is_before_the_premium() {
    let l = Leg::option(M, C, 1, 10, true, true, s("5"), day(), s("5.1"));
    let ns = l.series_notional() as i64;
    assert_eq!(ns, s("101"));
    let least = writer_least(ns, 0, 500);
    assert_eq!(least, s("5.05"));
    let premium = worth(10, s("5.1"), 1);
    assert_eq!(premium, s("51"));
    let ten = [s("10")];
    let before_premium = pos(vec![l], s("1"), least + premium);
    assert_eq!(before_premium.due(SIDE_B, &ten), s("6.05"));
    let after_premium = pos(vec![l], s("1"), premium);
    assert_eq!(after_premium.due(SIDE_B, &ten), s("1"));
    assert_eq!(after_premium.risk(SIDE_B, &ten, before(), 450).unwrap().total(), s("4.5") + 1);
}

/// 2.4, 5 and S1: P183-O's base 15 (A's cap of 1,500 bp of N_s 105 being 15.75), a bond of 3 KAS either way, break-even
/// 0.833; a cap of 0, the base 5.25, the bond 1.05, break-even 0.935 (0.934 with the fees PORTS-LIVE counts, 0.011 a
/// try); the least bond's 0.986 (PORTS-LIVE 1.5, with those fees). The review's deep out-of-the-money call (K 20, x 0.01,
/// n 1,000): a cap of 3,001.5 and a bond of 202 KAS on a writer's 1,010.5.
#[test]
fn the_bond_and_its_base() {
    let p = p183o();
    let ns = p.legs[0].series_notional() as i64;
    assert_eq!(ns, s("105"));
    assert_eq!(rate_up(ns, HOLDER_CAP_BPS), s("15.75"));
    assert_eq!(bond_base(s("15"), ns, HOLDER_CAP_BPS, 500), s("15"));
    assert_eq!((p.bond(SIDE_A), p.bond(SIDE_B)), (Some(s("3")), Some(s("3"))));
    assert_eq!(bond_base(s("15"), ns, 0, 500), s("5.25"));
    let low = Position { base: s("5.25"), ..p.clone() };
    assert_eq!(low.bond(SIDE_A), Some(s("1.05")));
    let be = |g: f64, bond: f64, fees: f64| g / (g + bond + fees);
    assert_eq!(format!("{:.3}", be(15.0, 3.0, 0.0)), "0.833");
    assert_eq!(format!("{:.3}", be(15.0, 3.0, 0.011)), "0.833");
    assert_eq!(format!("{:.3}", be(15.0, 1.05, 0.0)), "0.935");
    assert_eq!(format!("{:.3}", be(15.0, 1.05, 0.011)), "0.934");
    assert_eq!(format!("{:.3}", be(15.0, 0.2, 0.011)), "0.986");
    let deep = Leg::option(M, C, 1, 1_000, true, true, s("20"), day(), s("0.01"));
    let dn = deep.series_notional() as i64;
    assert_eq!((dn, rate_up(dn, HOLDER_CAP_BPS)), (s("20010"), s("3001.5")));
    assert_eq!(worth(1_000, s("0.01"), 1), s("10"), "a premium of 10 KAS");
    let w = pos(vec![deep], s("0.2"), s("1010.5"));
    let w = Position { base: bond_base(s("1010.5"), dn, HOLDER_CAP_BPS, 500), ..w };
    assert_eq!(w.base, s("1010.5"));
    assert_eq!(w.bond(SIDE_A), Some(s("202.1")));
}

/// 2.6, "The model": the review's case, long 2 x 10^9 futures and 10^9 calls written at 900, at 1,001 to 1,033 sompi a
/// unit (4.5 %): R 460 or 470 KAS against a worst of 450 or 460, never below at any price of the range; the first
/// writing's 440.9 at 1,001.
#[test]
fn the_reviews_rounding_case() {
    let legs = vec![Leg::futures(M, C, 1, 2_000_000_000, true, 1_000), Leg::option(M, C, 1, 1_000_000_000, true, false, 900, day(), 1)];
    let worst = |a: i64| -> i128 {
        let (lo, hi) = (((a as i128 * 9_550 + 9_999) / 10_000) as i64, (a as i128 * 10_450 / 10_000) as i64);
        (lo..=hi).map(|p| -legs.iter().map(|l| l.true_gain_to(SIDE_A, a, p)).sum::<i128>()).max().unwrap()
    };
    let rr = |a: i64| risk(SIDE_A, &legs, &[a, a], before(), 2_500, 450).unwrap().total();
    assert_eq!((rr(1_001), worst(1_001)), (460 * KAS + 2, 450 * KAS as i128));
    assert_eq!((rr(1_033), worst(1_033)), (470 * KAS + 2, 460 * KAS as i128));
    for a in 1_001..=1_033 {
        assert!(rr(a) as i128 >= worst(a), "at {a}");
    }
    // (The first writing: futures at the exact rate, the calls at the rounded L.)
    let first = 2_000_000_000i128 * 1_001 * 450 / 10_000 - (101 - 55) * 1_000_000_000;
    assert_eq!(first, 44_090_000_000);
}

/// 2.6, 6 (review R1, M2): two prices of one market's unended rows WRONG; ended rows of two days at two prices taken;
/// legs of one market apart counted apart (more asked, never less).
#[test]
fn one_price_a_market_and_one_a_day() {
    let legs = vec![fut(10, true, "10"), fut(5, false, "10")];
    assert!(risk(SIDE_A, &legs, &[s("10"), s("10.1")], before(), 2_500, 450).is_err());
    assert!(price_refusal(&legs, &[s("10"), s("10")], before()).is_none());
    let d1 = day();
    let d2 = d1 + DAY_DAA;
    let ended = vec![Leg::option(M, C, 1, 10, true, true, s("10"), d1, s("1")), Leg::option(M, C, 1, 10, false, true, s("10"), d2, s("1")), fut(3, true, "10")];
    assert!(price_refusal(&ended, &[s("11"), s("9"), s("10")], d2).is_none(), "two days, two prices, and the present's");
    let same = vec![ended[0], Leg { day: d1, ..ended[1] }];
    assert!(price_refusal(&same, &[s("11"), s("9")], d2).is_some(), "one day, two prices");
    let apart = vec![fut(10, true, "10"), Leg::futures(M2, C, 1, 4, true, s("10")), fut(10, false, "10")];
    let together = vec![apart[0], apart[2], apart[1]];
    let ra = risk(SIDE_A, &apart, &[s("10"); 3], before(), 2_500, 450).unwrap().total();
    let rt = risk(SIDE_A, &together, &[s("10"); 3], before(), 2_500, 450).unwrap().total();
    assert!(ra > rt, "apart: {ra}, together: {rt}");
    assert_eq!(rt, s("1.8") + 3, "the two of M net to nothing; M2's 4 units at 4.5 %");
}

/// 2.2 and 2.8: a market's hour and days; the day table's life and the new committee's exit; 720 tables standing; a
/// table held busy thirty days leaves 2,592,000 notes of 1 KAS; the posts' and the notes' costs of section 7.
#[test]
fn days_hours_and_the_committees_arithmetic() {
    let mut id = [0u8; 32];
    id[0] = 5;
    assert_eq!(market_hour(&id), 5);
    assert_eq!(day_offset(&id, DAY_DAA), 180_000);
    assert!(is_day(&id, 180_000) && is_day(&id, 1_044_000) && !is_day(&id, 216_000));
    assert_eq!(next_day_of(&id, 180_001, DAY_DAA), 1_044_000);
    assert_eq!(next_day_of(&id, 180_000, DAY_DAA), 180_000);
    let mut neg = [0u8; 32];
    neg[0] = 1;
    neg[7] = 0x80;
    assert_eq!(market_hour(&neg), 23, "-1 modulo 24, as a script reads eight bytes");
    id[0] = 29;
    assert_eq!(market_hour(&id), 5);
    assert_eq!(days_between(&id, 0, 2 * DAY_DAA, DAY_DAA), vec![180_000, 1_044_000]);
    assert!(day_len_ok(DAY_DAA) && day_len_ok(7_200) && !day_len_ok(1_200) && !day_len_ok(3_000));
    assert_eq!(day_offset(&id, 7_200), 1_500, "a measurement's day of 7,200: 300 DAA an hour");
    assert_eq!(days_between(&id, 0, 15_000, 7_200), vec![1_500, 8_700]);
    assert_eq!((DAY_TABLE_LIFE, exit_daa(3_000)), (25_920_000, 25_926_000));
    assert_eq!(HOURS * 30, 720);
    let sends = 30 * 86_400i64;
    assert_eq!(sends, 2_592_000);
    // (Section 7: a post a member a market a day at 0.0018 to 0.0036 KAS.)
    let year = |members: i64, each: i64| members * 365 * each;
    assert_eq!((year(3, 180_000), year(3, 360_000)), (197_100_000, 394_200_000), "2.0 to 3.9 KAS a year");
    assert_eq!((year(15, 180_000), year(15, 360_000)), (985_500_000, 1_971_000_000), "9.9 to 19.7 KAS a year");
    assert_eq!(365 * KAS, s("365"), "a day note a day, 1 KAS kept for good");
}

// ---------------------------------------------------------------- the series

fn terms() -> XTerms {
    XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 }
}

fn series() -> Series {
    let m = CMarket::testnet(C, [7; 32]);
    let t = BilateralTerms { t: terms(), market: m.id(), committee: m.committee_id, scale: m.p.scale, price_max: m.p.price_max, dispute_period: 600, bond_bps: 1_000 };
    Series { terms: t, code: CALL, strike: s("10"), day: next_day_of(&m.id(), 50 * DAY_DAA, DAY_DAA) }
}

/// 2.2: a series is 228 bytes, the terms and `i9(code) + i9(K) + i9(D)`; its hash the book's template; its payload
/// `kpf-series-1` and the bytes; what the tool and the match refuse.
#[test]
fn a_series_and_its_bytes() {
    let x = series();
    x.check().unwrap();
    let b = x.bytes();
    assert_eq!(b.len(), SERIES_LEN);
    assert_eq!(&b[..201], &x.terms.bytes()[..]);
    assert_eq!(Series::from_bytes(&b).unwrap(), x);
    assert_eq!(Series::from_payload(&x.payload()), Some(x));
    assert_eq!(&x.payload()[..12], b"kpf-series-1");
    assert_ne!(x.hash(), x.terms.hash(), "no futures match is shown 201 bytes that hash to a series");
    assert_eq!(x.day % DAY_DAA, HOUR_DAA * x.hour());
    let refused = |y: Series, why: &str| assert!(y.check().is_err(), "{why}");
    refused(Series { code: 4, ..x }, "a code other than 3 or 5");
    refused(Series { strike: 0, ..x }, "a strike of nothing");
    refused(Series { strike: x.terms.price_max, ..x }, "a strike at the limit");
    refused(Series { day: x.day + 100, ..x }, "a day off its market's hour");
    refused(Series { terms: BilateralTerms { price_max: PRICE_LIMIT_MAX + 1, ..x.terms }, ..x }, "a limit above 10^14");
    let mut bad = b.clone();
    bad[201] = 0x20;
    assert!(Series::from_bytes(&bad).is_err());
    bad = b.clone();
    bad[9] = 0x20;
    assert!(Series::from_bytes(&bad).is_err(), "a push byte of the terms other than 0x08 (review R1, L3)");
    assert!(Series::from_bytes(&b[..227]).is_err());
    assert_eq!(x.notional(10 * 100_000_000, s("0.5")), s("105") as i128, "N_s at the market's scale");
    assert_eq!((Series { code: PUT, ..x }).premium_bound(), x.strike);
    assert_eq!(x.premium_bound(), x.terms.price_max);
    let l = x.leg(7, s("0.3"));
    assert_eq!((l.code(), l.strike(), l.entry, l.day, l.line), (3, x.strike, x.strike, x.day, WORTHLESS));
}

/// Step O3c (decisions 107 and 108): the value a taker reads of a writer's order. Black's with no drift and no rate, held
/// to the exact error function's numbers to the fifth decimal; never below the worth exercised, which it is with no time
/// or volatility left; put and call at one strike differ by the price less the strike. A series' unit at the money 30
/// days before its day at 67.6 % a year is worth 0.772 KAS and read by a taker at three quarters of it, 0.579; ten units
/// offered at 0.5 are below it by 0.79 KAS, at 0.58 not at all; at the day the value is the worth exercised.
#[test]
fn the_takers_value() {
    let near = |a: f64, b: f64| (a - b).abs() < 1e-5;
    assert!(near(norm_cdf(0.0), 0.5) && near(norm_cdf(1.96), 0.975_002_1) && near(norm_cdf(-1.0), 0.158_655_25));
    assert!(near(black(true, 10.0, 10.0, 0.8, 1.0 / 12.0), 0.919_274_4), "at the money, a month at 80 %");
    assert!(near(black(true, 10.0, 12.0, 0.8, 1.0 / 12.0), 0.308_573_9) && near(black(true, 10.0, 12.0, 0.6, 1.0 / 12.0), 0.142_515_1), "out of the money the value halves where the volatility loses a quarter");
    let y = 30.0 / 365.0;
    assert!(near(black(false, 10.0, 9.0, 0.676, y), 0.338_685_0));
    assert!(near(black(true, 10.0, 9.0, 0.676, y) - black(false, 10.0, 9.0, 0.676, y), 1.0), "put and call: the price less the strike");
    assert_eq!(black(true, 12.0, 10.0, 0.0, y), 2.0, "no volatility: the worth exercised");
    assert_eq!(black(false, 8.0, 10.0, 0.5, 0.0), 2.0, "no time: the worth exercised");
    assert!(black(true, 30.0, 10.0, 0.01, y) >= 20.0, "never below the worth exercised");
    let x = series();
    let now = x.day - 30 * DAY_DAA;
    assert_eq!(YEAR_DAA, 315_360_000);
    let v = x.value(s("10"), 0.676, now);
    assert!((77_195_253..=77_195_653).contains(&v), "the exact 77,195,453 sompi within 200: {v}");
    let t = x.value_taken(s("10"), 0.676, now);
    assert!((57_936_005..=57_936_405).contains(&t), "the exact 57,936,205 sompi within 200: {t}");
    assert_eq!(VALUE_HAIRCUT_BPS, 2_500, "three quarters of the volatility");
    let units = 10 * x.terms.scale;
    let gain = x.below_value(units, s("0.5"), s("10"), 0.676, now);
    assert!((79_360_050..=79_364_050).contains(&gain), "ten units of 0.0793621 KAS: {gain}");
    assert!(x.below_value(units, s("0.58"), s("10"), 0.676, now) < 0, "an order at 0.58 is not below the value read");
    assert_eq!(x.value(s("12"), 0.676, x.day), s("2"), "at the day: the worth exercised");
    assert_eq!((Series { code: PUT, ..x }).value(s("12"), 0.676, x.day), 0);
    assert_eq!(x.value(s("10"), f64::NAN, now), 0, "a volatility that is no number values nothing above the worth exercised");
}

// ---------------------------------------------------------------- the random tests

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + (self.next() % (hi - lo + 1) as u64) as i64
    }
}

/// A random group of one to six legs of one market at `a`: futures both ways, options written and held by either side
/// on either line, strikes from half to one and a half times the price.
fn group(g: &mut Rng, a: i64, scale: i64, units: i64) -> Vec<Leg> {
    (0..g.range(1, 6))
        .map(|_| {
            let n = g.range(1, units * scale);
            match g.range(0, 5) {
                0 => Leg::futures(M, C, scale, n, true, a),
                1 => Leg::futures(M, C, scale, n, false, a),
                k => {
                    let strike = g.range(a / 2, a + a / 2).max(1);
                    Leg::option(M, C, scale, n, k % 2 == 0, g.range(0, 1) == 0, strike, day(), g.range(0, a / 10))
                        .on_line(g.range(0, 1))
                }
            }
        })
        .collect()
}

/// The worst loss of `side` over the prices `ps` by the ends' arithmetic, a held option at its worth exercised.
fn worst(legs: &[Leg], side: i64, a: i64, ps: impl Iterator<Item = i64>) -> i128 {
    ps.map(|p| -legs.iter().map(|l| l.true_gain_to(side, a, p)).sum::<i128>()).max().unwrap_or(0).max(0)
}

/// 2.6, "The model": 20,000 random groups at prices of 10^6 to 10^10 sompi a unit, R never below the worst loss found on
/// 401 prices of the move and every strike and its neighbours; 3,000 more at 2,000 to 40,000 sompi a unit against every
/// integer price of the move. At the liquidation's rate, the line's and others.
#[test]
fn r_is_never_below_the_worst_loss_of_the_move() {
    let mut g = Rng(0x4f30_7231);
    let (mut below, mut most) = (0, 0i128);
    for i in 0..23_000 {
        let small = i >= 20_000;
        let a = if small { g.range(2_000, 40_000) } else { g.range(1_000_000, 10_000_000_000) };
        let scale = if small { 1 } else { [1, 100, 100_000_000][g.range(0, 2) as usize] };
        let legs = group(&mut g, a, scale, if small { 1_000_000 } else { 10_000 });
        let side = if g.range(0, 1) == 0 { SIDE_A } else { SIDE_B };
        let rate = [450, 550, g.range(1, 2_000)][g.range(0, 2) as usize];
        let rr = risk(side, &legs, &vec![a; legs.len()], before(), 2_500, rate).unwrap().total() as i128;
        let (lo, hi) = (((a as i128 * (10_000 - rate as i128) + 9_999) / 10_000) as i64, (a as i128 * (10_000 + rate as i128) / 10_000) as i64);
        let w = if small {
            worst(&legs, side, a, lo..=hi)
        } else {
            let mut ps: Vec<i64> = (0..=400).map(|k| lo + ((hi - lo) as i128 * k / 400) as i64).collect();
            for l in legs.iter().filter(|l| l.is_option()) {
                ps.extend([l.strike() - 1, l.strike(), l.strike() + 1].into_iter().filter(|p| *p >= lo && *p <= hi));
            }
            worst(&legs, side, a, ps.into_iter())
        };
        if rr < w {
            below += 1;
        }
        most = most.max(rr - w);
    }
    println!("R below the worst loss in {below} of 23,000 groups; R above it by {most} sompi at the most");
    assert_eq!(below, 0);
}

/// 2.6, "Futures alone" (review R1, L2): in 5,000 random books of one to six legs of one direction R is never below the
/// built rule (the rate of the notional, rounded up), and above it by less than a sompi a unit and three a leg; in 5,000
/// with an opposite leg it nets them and asks less in every one that has a leg each way of equal weight or near.
#[test]
fn futures_alone_r_against_the_built_rule() {
    let mut g = Rng(0x5f75_7475);
    let (mut most, mut above) = (0i64, 0);
    for _ in 0..5_000 {
        let a = g.range(1_000_000, 10_000_000_000);
        let rate = [450, 550, g.range(1, 2_000)][g.range(0, 2) as usize];
        let long = g.range(0, 1) == 0;
        let legs: Vec<Leg> = (0..g.range(1, 6))
            .map(|_| {
                let scale = [1, 100, 100_000_000][g.range(0, 2) as usize];
                Leg::futures(M, C, scale, g.range(1, 1_000_000 * scale), long, a)
            })
            .collect();
        let rr = risk(SIDE_A, &legs, &vec![a; legs.len()], before(), 2_500, rate).unwrap().total();
        let w: i64 = legs.iter().map(|l| worth(l.size, a, l.scale)).sum();
        let built = rate_up(w, rate);
        assert!(rr >= built, "R {rr} below the built rule {built}");
        // (Less than a sompi a unit, from L and U's rounding, and three a leg: a sompi a leg, the floors between two
        // prices, the built rule's own.)
        let bound: i128 = legs.iter().map(|l| (l.size as i128 + l.scale as i128 - 1) / l.scale as i128).sum::<i128>() + 3 * legs.len() as i128;
        assert!(((rr - built) as i128) < bound, "above by {} with a bound of {bound}", rr - built);
        if rr > built {
            above += 1;
        }
        most = most.max(rr - built);
    }
    let mut less = 0;
    for _ in 0..5_000 {
        let a = g.range(1_000_000, 10_000_000_000);
        let rate = g.range(1, 2_000);
        let mut legs: Vec<Leg> = (0..g.range(1, 5)).map(|_| Leg::futures(M, C, 1, g.range(1, 1_000_000), g.range(0, 1) == 0, a)).collect();
        let first = legs[0];
        legs.push(Leg { dir: 3 - first.dir, size: g.range(1, 1_000_000), ..first });
        let rr = risk(SIDE_A, &legs, &vec![a; legs.len()], before(), 2_500, rate).unwrap().total();
        let w: i64 = legs.iter().map(|l| worth(l.size, a, l.scale)).sum();
        if rr < rate_up(w, rate) {
            less += 1;
        }
    }
    println!("futures alone: R above the built rule in {above} of 5,000 books, by {most} sompi at the most; with an opposite leg R asks less in {less} of 5,000");
    assert_eq!(less, 5_000);
}

/// 2.7 (review R1, M1): over random sides below their line, of one to four legs of up to forty units each, the
/// companion's search finds a restoring cut wherever one exists (every cut of every leg tried), each it finds restores,
/// and the least step it gives of a leg is that leg's least.
#[test]
fn the_companions_search_misses_no_restoring_cut() {
    let mut g = Rng(0x6d31_7365);
    let (mut sides, mut restored, mut missed, mut runs_broken) = (0, 0, 0, 0);
    let mut tries = 0;
    while sides < 4_000 && tries < 400_000 {
        tries += 1;
        let a = g.range(100_000_000, 10_000_000_000);
        let mut legs: Vec<Leg> = vec![];
        for _ in 0..g.range(1, 4) {
            let n = g.range(2, 40);
            legs.push(match g.range(0, 5) {
                0 => Leg::futures(M, C, 1, n, true, a),
                1 => Leg::futures(M, C, 1, n, false, a),
                k => Leg::option(M, C, 1, n, k % 2 == 0, g.range(0, 1) == 0, g.range(a / 2, a + a / 2), day(), 0).on_line(g.range(0, 1)),
            });
        }
        let prices = vec![a; legs.len()];
        let p0 = pos(legs, 0, 0);
        let side = if g.range(0, 1) == 0 { SIDE_A } else { SIDE_B };
        let line = p0.line(side, &prices, before(), Terms::REFERENCE.liq_rate()).unwrap();
        if line <= 0 {
            continue;
        }
        let gain = p0.gain(&prices) as i64;
        let due = g.range(0, line - 1);
        let other = g.range(0, 4 * line);
        let (am, bm) = if side == SIDE_A { (due - gain, other + gain) } else { (other - gain, due + gain) };
        if am < 0 || bm < 0 {
            continue;
        }
        let p = Position { a_margin: am, b_margin: bm, ..p0 };
        if !p.liquidated(side, &prices, before()).unwrap() {
            continue;
        }
        sides += 1;
        let mut all = vec![];
        for k in 0..p.legs.len() {
            let ok: Vec<i64> = (1..p.legs[k].size).filter(|u| p.restores(side, k, *u, &prices, before()).unwrap()).collect();
            if ok.len() > 1 && ok.windows(2).any(|w| w[1] != w[0] + 1) {
                runs_broken += 1;
            }
            assert_eq!(p.least_step(side, k, &prices, before()).unwrap(), ok.first().copied(), "leg {k} of {p:?}");
            all.extend(ok.into_iter().map(|u| (k, u)));
        }
        let found = p.restoring_cuts(side, &prices, before()).unwrap();
        assert!(found.iter().all(|c| all.contains(c)), "a cut found that does not restore");
        if !all.is_empty() {
            restored += 1;
            if found.is_empty() {
                missed += 1;
            }
        }
    }
    println!("{sides} sides below their line: a step restored {restored}, the search missed {missed}; the cuts that restore were not one run in {runs_broken} legs");
    assert!(sides >= 4_000 && restored > 0);
    assert_eq!(missed, 0);
}

/// The step's least fee and the whole's, as built: a cut's fee is the liquidation rate of its piece, 0.0196 KAS at the
/// least, the whole's fee at the most.
#[test]
fn a_steps_fee() {
    let p = p183o();
    let a = [s("11.1")];
    assert_eq!(p.fee(0, 1, &a, before()), s("0.0555"));
    let tiny = pos(vec![Leg::option(M, C, 1, 10, true, true, 1_000, day(), 0)], s("1"), s("1"));
    assert_eq!(tiny.fee(0, 1, &[2_000], before()), 100, "below the least, the whole's fee at the most");
    let big = pos(vec![Leg::option(M, C, 1, 1_000, true, true, 1_000, day(), 0)], s("1"), s("1"));
    assert_eq!(big.fee(0, 1, &[1_000_000], before()), STEP_FEE_MIN);
}
