//! The model of a holding fee on a bilateral position (docs/DESIGN-SWITCHES.md, Part B, the bilateral half; B.9's
//! first piece, its table "The model and its tests, before any script"): the template of a fee book (210 bytes), the
//! unit's fee at a match (the split product), the leg of 129 bytes and its two chains, the match of two fee orders (`from`
//! the later landing, the eighth, the count's flag), the fee at a statement's time, the row with the fee in A's gain, a
//! withdrawal that pays it and moves the clock by whole ticks, the flag's readers, and every refusal the model holds.
//! Nothing here runs a script: the engine tests are `bilateral_fee.rs`.

use kpf_protocol::bilateral::*;
use kpf_protocol::committee::blake2b;
use kpf_protocol::cross::{XLeg, XTerms, MARGIN_MAX, SIDE_A, SIDE_B};
use kpf_protocol::reserve::{units_of, Head};
use kpf_protocol::state::{int8, LOCK_TIME_THRESHOLD, LONG, SHORT};
use kpf_protocol::thin::{leg_bytes, leg_read, row_after, row_judged_of, Row};

const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
/// 10 KAS a unit.
const P10: i64 = 1_000_000_000;
/// The market's limit: 1,000,000 KAS a unit (`PRICE_CAP`).
const PM: i64 = 100_000_000_000_000;
/// A day of DAA.
const DAY: i64 = 864_000;

fn terms() -> XTerms {
    XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 }
}
fn tpl() -> BilateralTerms {
    BilateralTerms { t: terms(), market: [0xc0; 32], committee: [0x53; 32], scale: SC, price_max: PM, dispute_period: 600, bond_bps: 1_000 }
}
/// A leg's fee `k` on the terms `terms` (one book a market, docs/DESIGN-ONE-BOOK.md: the orders hash the 201 bytes of
/// the terms and each says its fee, the long `k` and the short `-k`, so that whoever rests `k` is written).
#[derive(Clone, Copy, Debug)]
struct LegFee {
    terms: BilateralTerms,
    k: i64,
}
impl LegFee {
    fn unit_at(&self, x: i64) -> kpf_protocol::error::Result<i64> {
        unit_fee(x, self.k)
    }
}
fn ft(k: i64) -> LegFee {
    LegFee { terms: tpl(), k }
}
/// The model's match of two orders of the fee of `ft`, both landed at `from`.
#[allow(clippy::too_many_arguments)]
fn bilateral_match_fee(ft: &LegFee, l: &BilateralOrder, lv: i64, s: &BilateralOrder, sv: i64, n: i64, x: i64, from: i64) -> kpf_protocol::error::Result<BilateralMatched> {
    bilateral_match_at(&ft.terms, l, lv, s, sv, n, x, [from, from])
}
/// An order of `owner` on the side of `way` saying the fee of `f` (a long `k`, a short `-k`).
fn fee_order(f: &LegFee, owner: u8, way: i64, units: i64, limit: i64, margin: i64) -> BilateralOrder {
    BilateralOrder { fee: fee_k_of(way % 10 == LONG, f.k), ..order(f.terms.hash(), owner, way, units, limit, margin) }
}
fn order(h: [u8; 32], owner: u8, way: i64, units: i64, limit: i64, margin: i64) -> BilateralOrder {
    BilateralOrder { tpl: h, owner: [owner; 32], direction: way, left: units * SC, price: limit, margin, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] }
}
/// A long by key 1 against a short by key 2 of the book of `k`: `units` at `x`, A bringing `am` and B `bm`, `from` the
/// later landing.
fn fee_pos(k: i64, units: i64, x: i64, am: i64, bm: i64, from: i64) -> Bilateral {
    let f = ft(k);
    let (l, s) = (fee_order(&f, 1, LONG, units, x, am), fee_order(&f, 2, SHORT, units, x, bm));
    bilateral_match_fee(&f, &l, am, &s, bm, units * SC, x, from).expect("a match of two fee orders").position
}
/// A small generator (xorshift), so that a failing case is found again.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + (self.next() % ((hi - lo + 1) as u64)) as i64
    }
}

// ============================================================================ the template, the unit, the leg

/// One book a market (docs/DESIGN-ONE-BOOK.md): every order hashes the 201 bytes of the terms and says its fee as its
/// tenth number, at 82 of its 108 (`numbers`; the first landing the eleventh, at 91; the seed the twelfth, at 100), read back by `EitherOrder::from_parts`; two orders that differ only in
/// their fee are two states; a fee above 50,000 in size refused (500 bp a day; docs/DESIGN-ONE-BOOK.md, 14); `--fee-bps N` (two decimals) to the leg's k = 100 N: a
/// long's +, a short's -.
#[test]
fn fee_order_number() {
    for k in [0, 1, 100, -100, 5_000, -5_000, 50_000, -50_000] {
        let o = fee_order(&ft(k), 1, LONG, 4, P10, 20 * KAS);
        let b = o.numbers();
        assert_eq!(b.len(), 108);
        assert_eq!((b[81], int8(&b[82..90])), (0x08, k));
        assert_eq!((b[90], int8(&b[91..99])), (0x08, 0), "its first landing, the eleventh number: nothing at its placement");
        assert_eq!((b[99], &b[100..108]), (0x08, &o.seed[..]), "its seed, the twelfth number (docs/DESIGN-LAYOUT-W3.md, \"As built, build BIRTH\")");
        assert_eq!(o.tpl, tpl().hash(), "the terms are the 201 bytes whatever the fee");
        o.check().expect("a fee within its bounds");
        let e = kpf_protocol::either::EitherOrder::from_parts(o.tpl, o.owner, [0; 32], &b).expect("read back");
        assert_eq!(e.in_position(), Some(o));
        assert_eq!(kpf_protocol::either::EitherOrder::of_side(&o).hash(), o.hash(), "one state of tag 32");
        if k != 0 {
            assert_ne!(o.hash(), BilateralOrder { fee: 0, ..o }.hash(), "the fee is in the state");
        }
    }
    for k in [50_001, -50_001, i64::MAX] {
        assert!(BilateralOrder { fee: k, ..order(tpl().hash(), 1, LONG, 4, P10, 20 * KAS) }.check().is_err(), "k = {k}");
    }
    assert_eq!((fee_k_of(true, 100), fee_k_of(false, 100), fee_k_of(false, -250)), (100, -100, 250));
}

/// The unit's fee at a match: the split product equals `floor(x |k| / 10^6)` counted in 128 bits, never above `x /
/// 20` (500 bp; a match holds it besides to the market's limit over 200), signed as `k`; 0 refused, never raised to 1 (review SW-10).
#[test]
fn fee_unit_split_product() {
    let mut r = Rng(0x5eed_f00d);
    for i in 0..20_000 {
        let x = match i % 3 {
            0 => r.range(1, PM),
            1 => r.range(1, 1_000_000_000),
            _ => r.range(1, i64::MAX / 2),
        };
        let k = r.range(1, FEE_K_MAX) * if r.next() % 2 == 0 { 1 } else { -1 };
        let want = (x as i128 * k.abs() as i128 / 1_000_000) as i64;
        match unit_fee(x, k) {
            Ok(u) => {
                assert_eq!(u.abs(), want, "x {x} k {k}");
                assert!(u.abs() <= x / 20 && u.signum() == k.signum(), "x {x} k {k}");
            }
            Err(_) => assert_eq!(want, 0, "x {x} k {k}: refused but not 0"),
        }
    }
    assert!(unit_fee(199, 5_000).is_err(), "199 sompi a unit at 50 bps rounds to nothing");
    assert_eq!(unit_fee(200, 5_000).unwrap(), 1);
    assert_eq!(unit_fee(1_000_000, -1).unwrap(), -1);
    assert!(unit_fee(P10, 0).is_err() && unit_fee(P10, 50_001).is_err(), "a fee of nothing writes no fee leg; above 500 bps refused");
    assert_eq!(unit_fee(P10, 50_000).unwrap(), P10 / 20, "500 bps: a twentieth of the price");
    // (Held at a match to the market's limit over 200: at a tenth of the limit 500 bps, at the limit 50, one more refused.)
    let pm = 10 * P10;
    assert_eq!((unit_fee_held(P10, 50_000, pm).unwrap(), max_fee_at(P10, pm), max_fee_at(pm, pm)), (pm / 200, 50_000, 5_000));
    assert!(unit_fee_held(P10 + 20, 50_000, pm).is_err() && unit_fee_held(pm, 5_001, pm).is_err());
}

/// The leg of 129 bytes, byte by byte; a reader of 111 does not open it, the 129's chain is not the 111's (a preimage
/// of 161 bytes where a leg of 111 makes 143), and a position's file keeps it.
#[test]
fn fee_leg_of_129_bytes() {
    let l = XLeg { market: [0xc0; 32], committee: [0x53; 32], scale: SC, price_max: PM, size: 4 * SC, dir: LONG, entry: P10 };
    let f = HoldingFee { fee: -5_000_000, from: 123_456 };
    let b = fee_leg_bytes(&l, Some(&f));
    assert_eq!(b.len(), FEE_LEG_LEN);
    assert_eq!(&b[..111], &leg_bytes(&l)[..]);
    for (at, want) in [(0, 0x20), (33, 0x20), (66, 0x08), (75, 0x08), (84, 0x08), (93, 0x08), (102, 0x08), (111, 0x08), (120, 0x08)] {
        assert_eq!(b[at], want, "the push at {at}");
    }
    assert_eq!((int8(&b[112..120]), int8(&b[121..129])), (f.fee, f.from));
    assert_eq!(fee_leg_bytes(&l, None), leg_bytes(&l));
    assert!(leg_read(&b).is_none(), "a reader of 111 does not read 129 bytes");
    let z = [0u8; 32];
    let (g129, g111) = (blake2b(&[&z[..], &b].concat()), blake2b(&[&z[..], &leg_bytes(&l)].concat()));
    assert_ne!(g129, g111);
    assert_eq!([&z[..], &b].concat().len(), 161);
    // The match writes it: the root of a fee position is the chain of its 129 bytes.
    let x = fee_pos(100, 4, P10, 20 * KAS, 20 * KAS, 77_000);
    assert_eq!(x.legs_root(), blake2b(&[&z[..], &fee_leg_bytes(&x.legs[0], x.fee_of(0).as_ref())].concat()));
    assert_eq!(chain_of_fees(z, &[(x.legs[0], x.fee_of(0))]), x.legs_root());
}

// ============================================================================ the match

/// A match of two orders of a fee (one book a market: the long saying `k`, the short `-k`): one leg of 129 bytes, the
/// unit's fee at the match's price rounded down (the long's to pay where `k` is above zero), `from` the later landing,
/// the count `1 + 1000 (2 + m)`; the eighth; the same orders saying no fee write a leg of no fee.
#[test]
fn fee_match_of_two_orders() {
    for (k, marks) in [(100i64, (false, false)), (-250, (true, true)), (5_000, (true, false))] {
        let f = ft(k);
        let (lw, sw) = (BilateralOrder::way_of(LONG, marks.0), BilateralOrder::way_of(SHORT, marks.1));
        let (l, s) = (fee_order(&f, 1, lw, 4, P10, 20 * KAS), fee_order(&f, 2, sw, 4, P10, 20 * KAS));
        let m = bilateral_match_fee(&f, &l, 20 * KAS, &s, 20 * KAS, 4 * SC, P10, 50_123).expect("a match");
        let x = &m.position;
        let u = f.unit_at(P10).unwrap();
        assert_eq!(x.fees, vec![Some(HoldingFee { fee: u, from: 50_123 })]);
        assert_eq!(u, if k > 0 { P10 * k / 1_000_000 } else { -(P10 * -k / 1_000_000) });
        assert_eq!(x.count, 1 + MARK * (FEE_FLAG + (marks.0 && marks.1) as i64));
        assert!(x.flagged() && x.marked() == (marks.0 && marks.1) && x.legs_n() == 1);
        x.check().expect("the position checks");
        // Of the same orders saying no fee, a leg of no fee.
        let (l0, s0) = (BilateralOrder { fee: 0, ..l }, BilateralOrder { fee: 0, ..s });
        assert!(bilateral_match(&tpl(), &l0, 20 * KAS, &s0, 20 * KAS, 4 * SC, P10).unwrap().position.fees.is_empty());
    }
    // Orders of no fee: no fee whatever the landings; the long saying a fee the short refuses, refused.
    let (l, s) = (order(tpl().hash(), 1, LONG, 4, P10, 20 * KAS), order(tpl().hash(), 2, SHORT, 4, P10, 20 * KAS));
    assert!(bilateral_match_at(&tpl(), &l, 20 * KAS, &s, 20 * KAS, 4 * SC, P10, [5, 3]).unwrap().position.fees.is_empty());
    assert!(bilateral_match_at(&tpl(), &BilateralOrder { fee: -1, ..l }, 20 * KAS, &s, 20 * KAS, 4 * SC, P10, [3, 5]).is_err(), "the long asks to be paid, the short pays nothing");
    // A fee leg on a market whose limit is above PRICE_CAP: refused whatever its size (review IR20-5).
    let f = LegFee { terms: BilateralTerms { price_max: 8_000_000_000_000_000, ..tpl() }, k: 1 };
    let (l, s) = (fee_order(&f, 1, LONG, 1, P10, 1_000 * KAS), fee_order(&f, 2, SHORT, 1, P10, 1_000 * KAS));
    assert!(bilateral_match_fee(&f, &l, 1_000 * KAS, &s, 1_000 * KAS, SC, P10, 0).unwrap_err().to_string().contains("a million KAS"));
    // The eighth: (MARGIN_MAX / limit - 1) / 8 whole units, and not one more, at PRICE_CAP (1,441 units, at a scale of
    // 10^6 so that an order holds that many).
    let pm = kpf_protocol::state::PRICE_CAP;
    let most = (MARGIN_MAX / pm - 1) / 8;
    assert_eq!(most, 1_441);
    let big = |units: i64| {
        let f = LegFee { terms: BilateralTerms { price_max: pm, scale: 1_000_000, ..tpl() }, k: 1 };
        let n = units * 1_000_000 + 999_999;
        let (l, s) = (BilateralOrder { left: n, ..fee_order(&f, 1, LONG, 1, P10, 1_000 * KAS) }, BilateralOrder { left: n, ..fee_order(&f, 2, SHORT, 1, P10, 1_000 * KAS) });
        bilateral_match_fee(&f, &l, 1_000 * KAS, &s, 1_000 * KAS, n, P10, 0)
    };
    big(most).expect("the eighth");
    assert!(big(most + 1).unwrap_err().to_string().contains("an eighth"));
    // A fee that rounds to no sompi a unit is refused.
    let (l, s) = (fee_order(&ft(1), 1, LONG, 4, 900_000, 20 * KAS), fee_order(&ft(1), 2, SHORT, 4, 900_000, 20 * KAS));
    assert!(bilateral_match_fee(&ft(1), &l, 20 * KAS, &s, 20 * KAS, 4 * SC, 900_000, 0).unwrap_err().to_string().contains("no sompi"));
}

// ============================================================================ the fee at a time

/// A random fee leg within its bounds, and its fee.
fn random_fee_leg(r: &mut Rng) -> (XLeg, HoldingFee) {
    let pm = match r.next() % 3 {
        0 => r.range(1_000, 100_000_000),
        1 => r.range(1, PM),
        _ => r.range(1, MARGIN_MAX),
    };
    let scale = [1, 100, 100_000_000, 1_000_000_000][(r.next() % 4) as usize];
    let most = (MARGIN_MAX / pm - 1) / 8;
    let size = if most == 0 { r.range(1, scale) } else { r.range(1, most.saturating_mul(scale).min(MARGIN_MAX)) };
    let x = r.range(1, pm);
    let fee = r.range(1, (pm / 200).max(1)) * if r.next() % 2 == 0 { 1 } else { -1 };
    let l = XLeg { market: [7; 32], committee: [8; 32], scale, price_max: pm, size, dir: if r.next() % 2 == 0 { LONG } else { SHORT }, entry: x };
    (l, HoldingFee { fee, from: r.range(0, 1_000_000_000) })
}

/// The fee at `t0` over random legs and times: what is owed equals `ceil(day ticks / 1,000)` counted in 128 bits, the
/// ticks whole and `t0 - from` over 864 rounded down, 0 where `t0` is not after `from`, 10^6 at the most; `from'` moves
/// by the ticks; a whole term in A's gain within 6/8 of `MARGIN_MAX` and 5.25 times the limit.
#[test]
fn fee_at_a_time_random() {
    let mut r = Rng(0x0dd_ba11);
    let mut n = 0;
    while n < 30_000 {
        let (l, f) = random_fee_leg(&mut r);
        if !fee_leg_ok(&l, &f) {
            continue;
        }
        n += 1;
        let t0 = match n % 4 {
            0 => f.from - r.range(0, 1_000),
            1 => f.from + r.range(0, 10 * DAY),
            2 => f.from + r.range(0, 3_000 * DAY),
            _ => f.from + FEE_TICK * FEE_TICKS_MAX + r.range(-1_000, 1_000),
        };
        let day = (l.size as i128 * f.fee.abs() as i128 / l.scale as i128) as i64;
        assert_eq!(f.day(&l), day);
        let ticks = if t0 <= f.from { 0 } else { ((t0 - f.from) / FEE_TICK).min(FEE_TICKS_MAX) };
        let (owed, next) = f.paid_to(&l, t0);
        assert_eq!(owed as i128, (day as i128 * ticks as i128 + 999) / 1_000, "{l:?} {f:?} {t0}");
        assert_eq!(next, HoldingFee { fee: f.fee, from: f.from + FEE_TICK * ticks });
        if t0 <= f.from {
            assert_eq!(owed, 0);
        }
        assert_eq!(f.a_gain(&l, t0), if (l.dir == LONG) == (f.fee > 0) { -owed } else { owed });
        // The whole term: the leg's gain at any price of its limit and the most fee.
        let worst = l.worth(l.price_max) as i128 + (day as i128 * FEE_TICKS_MAX as i128 + 999) / 1_000;
        assert!(worst <= (MARGIN_MAX as i128) * 6 / 8 + 42 * l.price_max as i128 / 8 + 8, "{l:?} {f:?}");
        if l.price_max <= MARGIN_MAX / 1_000 {
            assert!(worst <= (MARGIN_MAX as i128) * 6 / 8 + (MARGIN_MAX as i128) / 190, "{l:?} {f:?}");
        }
    }
}

// ============================================================================ the row

fn judged(x: &Bilateral, i: usize, before: &Row, row: &Row, t0: i64) -> Option<bool> {
    fee_row_judged(&before.g, &x.legs[i], &x.fee_of(i).unwrap(), before, row, None, t0)
}

/// The row of a fee leg: A's gain less by what is owed where A pays, more where it is paid, no other sum; the four
/// cases (A long or short, the fee's sign); the turn swaps the sides and flips the direction, so that the same key pays.
/// A row the model builds is right; a sompi off, another clock, another time's ticks are wrong.
#[test]
fn fee_row_four_cases() {
    let t0 = 40_000 + 3 * DAY + 2_000;
    for k in [100, -100] {
        let matched = fee_pos(k, 4, P10, 20 * KAS, 20 * KAS, 40_000);
        for x in [matched.clone(), matched.turned()] {
            x.check().expect("both ways round");
            let (l, f) = (x.legs[0], x.fee_of(0).unwrap());
            let p = P10 + P10 / 20;
            let row = x.trace_at(&[p], t0)[0];
            let owed = f.paid_to(&l, t0).0;
            assert_eq!(owed, (f.day(&l) * 3_002 + 999) / 1_000);
            let d = l.gain(p);
            let a_pays = (l.dir == LONG) == (k > 0);
            assert_eq!(row.gain, if a_pays { d - owed } else { d + owed }, "k {k} dir {}", l.dir);
            let plain = row_after(&Row::ZERO, &l, p, false);
            assert_eq!((row.wa, row.wb, row.ea, row.eb), (plain.wa, plain.wb, plain.ea, plain.eb));
            // The payer is the long's key where k is above zero, whichever side it stands on.
            let long_key = if l.dir == LONG { x.a_key } else { x.b_key };
            assert_eq!(long_key, [1; 32]);
            assert_eq!(judged(&x, 0, &Row::ZERO, &row, t0), Some(true));
            for bad in [Row { gain: row.gain + 1, ..row }, Row { gain: row.gain - 1, ..row }, Row { wa: row.wa + 1, ..row }, Row { h: [9; 32], ..row }] {
                assert_eq!(judged(&x, 0, &Row::ZERO, &bad, t0), Some(false));
            }
            assert_eq!(judged(&x, 0, &Row::ZERO, &row, t0 + 2 * FEE_TICK), Some(false), "another time counts other ticks");
            // The no-fee rule (KpfStmtAnswerRow's) cannot open the row; the fee rule cannot open a row of the 111.
            assert_eq!(row_judged_of(&[0; 32], &l, &Row::ZERO, &row, None, SIDE_A), None);
            assert_eq!(fee_row_judged(&[0; 32], &l, &f, &Row::ZERO, &plain, None, t0), None);
            // The second chain: the leg at its new entry, `from` moved by the whole ticks.
            let moved = HoldingFee { fee: f.fee, from: f.from + 3_002 * FEE_TICK };
            assert_eq!(row.h, blake2b(&[&[0u8; 32][..], &fee_leg_bytes(&XLeg { entry: p, ..l }, Some(&moved))].concat()));
        }
    }
}

/// A fee leg out of its bounds makes its row wrong, whatever its sums: a direction not 1 or 2, a fee of nothing or above
/// the limit over 200, a size past the eighth, a clock below zero or at the lock-time threshold.
#[test]
fn fee_leg_out_of_bounds_row_wrong() {
    let x = fee_pos(100, 4, P10, 20 * KAS, 20 * KAS, 40_000);
    let (l, f) = (x.legs[0], x.fee_of(0).unwrap());
    assert!(fee_leg_ok(&l, &f));
    let eighth = (MARGIN_MAX / PM - 1) / 8;
    let bad = [
        (XLeg { dir: 3 + 8 * P10, ..l }, f),
        (l, HoldingFee { fee: 0, ..f }),
        (l, HoldingFee { fee: PM / 200 + 1, ..f }),
        (l, HoldingFee { fee: -(PM / 200 + 1), ..f }),
        (XLeg { size: (eighth + 1) * SC, ..l }, f),
        (l, HoldingFee { from: -1, ..f }),
        (l, HoldingFee { from: LOCK_TIME_THRESHOLD, ..f }),
        (XLeg { scale: 0, ..l }, f),
    ];
    for (bl, bf) in bad {
        assert!(!fee_leg_ok(&bl, &bf), "{bl:?} {bf:?}");
        if bl.scale <= 0 {
            continue;
        }
        let row = fee_row_after(&Row::ZERO, &bl, Some(&bf), P10, false, 60_000);
        assert_eq!(fee_row_judged(&[0; 32], &bl, &bf, &Row::ZERO, &row, None, 60_000), Some(false), "{bl:?} {bf:?}");
    }
    // A seed chain is wrong with no leg (KpfStmtAnswerRow answers it).
    let row = Row { g: [0; 32], ..x.trace_at(&[P10], 60_000)[0] };
    assert_eq!(fee_row_judged(&[0; 32], &l, &f, &Row::ZERO, &row, None, 60_000), Some(false));
    // The leg that leaves: its market and units as said.
    let row = fee_row_after(&Row::ZERO, &l, Some(&f), P10, true, 60_000);
    assert_eq!(fee_row_judged(&[0; 32], &l, &f, &Row::ZERO, &row, Some((Head::of(&l), units_of(&l))), 60_000), Some(true));
    assert_eq!(fee_row_judged(&[0; 32], &l, &f, &Row::ZERO, &row, Some((Head::of(&l), units_of(&l) + 1)), 60_000), Some(false));
}

// ============================================================================ statements

/// A withdrawal pays the fee: the last row's gain moves into the margins, and the second chain writes `from'`, moved by
/// whole ticks; the part of a tick stays owed and the next row counts from `from'`. The end is right and no point is
/// wrong at the stated prices; the fee-blind trace is wrong at its first row.
#[test]
fn fee_withdrawal_pays_and_moves_the_clock() {
    let from = 10_000;
    let x = fee_pos(5_000, 4, P10, 20 * KAS, 20 * KAS, from);
    let f = x.fee_of(0).unwrap();
    let t0 = from + 5 * FEE_TICK + 480;
    assert_eq!(t0 % 100, 0);
    let held = x.pot();
    let owed = f.paid_to(&x.legs[0], t0).0;
    assert!(owed > 0);
    // B, paid, withdraws its fee and a little more.
    let (st, tk) = x.take(SIDE_B, owed + KAS, &[P10], t0, held).expect("a withdrawal by the payee");
    let b = x.bound(KIND_POSITION_WITHDRAW, SIDE_B, t0);
    assert!(b.end_right(KIND_POSITION_WITHDRAW, &tk, &st.stater_key, &st.outs, held));
    assert_eq!(b.wrong_point_at(KIND_POSITION_WITHDRAW, &tk, &st.stater_key, &st.outs, held, &[P10], t0), None);
    let after = b.took_at(SIDE_B, owed + KAS, &tk.rows, t0).unwrap();
    assert_eq!((after.a_margin, after.b_margin), (x.a_margin - owed, x.b_margin + owed - owed - KAS));
    assert_eq!(after.fee_of(0), Some(HoldingFee { fee: f.fee, from: from + 5 * FEE_TICK }));
    assert_eq!(after.hash(), st.outs.list()[0].to, "the statement's first output is the position as it goes on");
    after.check().expect("after");
    // The part of a tick: 480 DAA stay owed; 400 more make a tick.
    assert_eq!(after.fee_of(0).unwrap().ticks(t0 + 400), 1);
    assert_eq!(f.ticks(t0 + 400), 6);
    // The trace without the fee is wrong at row 1.
    let blind = Row { gain: tk.rows[0].gain + owed, ..tk.rows[0] };
    let tk2 = PosWithdraw { rows: vec![blind], ..tk.clone() };
    assert_eq!(judged(&b, 0, &Row::ZERO, &blind, t0), Some(false));
    assert!(b.wrong_point_at(KIND_POSITION_WITHDRAW, &tk2, &st.stater_key, &st.outs, held, &[P10], t0).is_some());
    // A, the payer, withdraws: the fee is off its due.
    let (st, tk) = x.take(SIDE_A, KAS, &[P10], t0, held).expect("a withdrawal by the payer");
    let after = x.bound(KIND_POSITION_WITHDRAW, SIDE_A, t0).took_at(SIDE_A, KAS, &tk.rows, t0).unwrap();
    assert_eq!((after.a_margin, after.b_margin), (x.a_margin - owed - KAS, x.b_margin + owed));
    assert_eq!(after.hash(), st.outs.list()[0].to);
}

/// The payer made liquidatable by the fee at a constant price (B.7, 6): A pays 50 bps a day on a margin of a tenth of the
/// notional; at the price of its entry it is liquidated after about 11 days, not after one; the payee's close counts the fee.
#[test]
fn fee_liquidation_by_the_fee() {
    let from = 10_000;
    let notional = 4 * P10;
    let x = fee_pos(5_000, 4, P10, notional / 10, notional / 10, from);
    let held = x.pot();
    let at = |days: i64| from + days * DAY + 100 - (from + days * DAY) % 100;
    // (Build STEP, docs/DESIGN-LAYOUT-W3.md 2: below its line A is stepped where a cut restores it, the whole refused.)
    assert!(matches!(x.liq_or_step(SIDE_A, &[P10], at(1), held), Ok(None)), "a day of fee leaves A above its maintenance less the tolerance");
    assert!(matches!(x.liq_or_step(SIDE_A, &[P10], at(12), held), Ok(Some(_))), "twelve days of fee put A below it");
    // B, paid, closes: its due counts the fee owed to now.
    let (_, tk, e) = x.leave(SIDE_B, &[P10], at(3), held).expect("a close by the payee");
    let owed = x.fee_of(0).unwrap().paid_to(&x.legs[0], at(3)).0;
    assert_eq!(tk.rows[0].gain, -owed);
    assert_eq!((e.pay_a, e.pay_b), (x.a_margin - owed, x.b_margin + owed));
}

/// Random fee positions, prices and times: each withdrawal the model states has a right end and no wrong point at its
/// prices; a no-fee position is judged alike by both rules.
#[test]
fn fee_statements_random() {
    let mut r = Rng(0x0fee_2026);
    let mut stated = 0;
    for _ in 0..400 {
        let k = r.range(1, FEE_K_MAX) * if r.next() % 2 == 0 { 1 } else { -1 };
        let units = r.range(1, 20);
        let x0 = r.range(P10 / 2, 2 * P10);
        let (am, bm) = (r.range(units * x0 / 10, units * x0), r.range(units * x0 / 10, units * x0));
        let from = r.range(0, 10_000_000);
        let m = fee_pos(k, units, x0, am, bm, from);
        let x = if r.next() % 2 == 0 { m } else { m.turned() };
        let t0 = (from + r.range(0, 30 * DAY)) / 100 * 100;
        let p = r.range(x0 * 9 / 10, x0 * 11 / 10);
        let side = if r.next() % 2 == 0 { SIDE_A } else { SIDE_B };
        let most = x.take_max_at(side, &[p], t0);
        if most < PAY_MIN {
            continue;
        }
        let amount = r.range(PAY_MIN, most);
        // (Where the other side is bust at these prices, its margin would fall below nothing: no withdrawal is stated.)
        let Ok((st, tk)) = x.take(side, amount, &[p], t0, x.pot()) else { continue };
        let b = x.bound(KIND_POSITION_WITHDRAW, side, t0);
        assert_eq!(b.wrong_point_at(KIND_POSITION_WITHDRAW, &tk, &st.stater_key, &st.outs, x.pot(), &[p], t0), None);
        let after = b.took_at(side, amount, &tk.rows, t0).unwrap();
        after.check().expect("the position as it goes on");
        assert_eq!(after.a_margin + after.b_margin, x.pot() - amount, "the fee moves between the margins alone");
        stated += 1;
    }
    assert!(stated > 100, "{stated}");
    // A position with no fee: both rules alike.
    let t = tpl();
    let (l, s) = (order(t.hash(), 1, LONG, 4, P10, 20 * KAS), order(t.hash(), 2, SHORT, 4, P10, 20 * KAS));
    let x = bilateral_match(&t, &l, 20 * KAS, &s, 20 * KAS, 4 * SC, P10).unwrap().position;
    let (st, tk) = x.take(SIDE_A, KAS, &[P10], 9_000, x.pot()).unwrap();
    let b = x.bound(KIND_POSITION_WITHDRAW, SIDE_A, 9_000);
    assert_eq!(b.wrong_point(KIND_POSITION_WITHDRAW, &tk, &st.stater_key, &st.outs, x.pot(), &[P10]), b.wrong_point_at(KIND_POSITION_WITHDRAW, &tk, &st.stater_key, &st.outs, x.pot(), &[P10], 9_000));
}

// ============================================================================ the flag and the refusals

/// The count's flag: `legs_n` is the legs and `marked` the mark under it; the check takes a count over 1000 of 0 to 3, and
/// a fee leg with a flag alone; a flag with no fee leg is a position (it stays where a net ended the last fee leg:
/// docs/DESIGN-SWITCHES.md, its section on the net's twin); a merge and a net of a position with a fee leg are refused
/// by the model of the built scripts (`KpfBiMerge` asks a mark of 0 or 1, `KpfBiNet` legs of 111 bytes).
#[test]
fn fee_flag_and_refusals() {
    let flagged = fee_pos(100, 4, P10, 20 * KAS, 20 * KAS, 0);
    let t = tpl();
    let (l, s) = (order(t.hash(), 1, LONG, 4, P10, 20 * KAS), order(t.hash(), 2, SHORT, 4, P10, 20 * KAS));
    let plain = bilateral_match(&t, &l, 20 * KAS, &s, 20 * KAS, 4 * SC, P10).unwrap().position;
    for (count, n, mk, fl) in [(1, 1, false, false), (1_001, 1, true, false), (2_001, 1, false, true), (3_001, 1, true, true), (3_004, 4, true, true)] {
        let x = Bilateral { count, ..plain.clone() };
        assert_eq!((x.legs_n(), x.marked(), x.flagged()), (n, mk, fl), "count {count}");
    }
    assert!(Bilateral { count: 4_001, ..flagged.clone() }.check().is_err(), "a count of 4 over 1000");
    assert!(Bilateral { count: 1, ..flagged.clone() }.check().is_err(), "a fee leg with no flag");
    assert!(Bilateral { count: 2_001, ..plain.clone() }.check().is_ok(), "a flag with no fee leg, as a net leaves it");
    assert!(Bilateral { fees: vec![None, None], ..flagged.clone() }.check().is_err(), "fees one a leg");
    let shown = |x: &Bilateral| x.clone();
    for (x1, x2) in [(&flagged, &plain), (&plain, &flagged), (&flagged, &flagged)] {
        let (a, b) = (shown(x1), shown(x2));
        let (s1, s2) = (Shown { x: &a, held: a.pot(), landed: 0 }, Shown { x: &b, held: b.pot(), landed: 0 });
        assert!(merge_refusal(&s1, &s2, 10_000, By::Both).is_some());
        assert!(Bilateral::merge(&s1, &s2, 10_000, By::Both).is_err());
    }
    let two = Bilateral { legs: vec![flagged.legs[0], flagged.legs[0]], fees: vec![flagged.fees[0], flagged.fees[0]], count: 2 + 2 * MARK, ..flagged.clone() };
    two.check().expect("two fee legs by hand");
    assert!(two.net(two.pot(), 0, 1, 0, 0, 10_000, By::Both).unwrap_err().to_string().contains("holding fee"));
}

/// The objects keep a fee leg: a position of one fee leg, one of a fee leg and a leg of none (by hand), and a statement on
/// a fee position read back from their files as they were; the reader tells a 129 from a 111 by the push that follows.
#[test]
fn fee_objects_round_trip() {
    let x = fee_pos(-100, 4, P10, 20 * KAS, 20 * KAS, 99_999);
    let mixed = Bilateral { legs: vec![XLeg { dir: SHORT, ..x.legs[0] }, x.legs[0]], fees: vec![None, x.fees[0]], count: 2 + 2 * MARK, ..x.clone() };
    mixed.check().expect("mixed");
    for p in [&x, &mixed] {
        let o = BilateralObj::Position(p.clone());
        let back = BilateralObj::decode(&o.encode()).expect("read back");
        assert_eq!(back, o);
        assert_eq!(back.hash(), p.hash());
    }
    let (st, tk) = x.take(SIDE_A, KAS, &[P10], 200_000, x.pot()).unwrap();
    let o = BilateralObj::Statement { on: x.bound(KIND_POSITION_WITHDRAW, SIDE_A, 200_000), st, said: tk.said() };
    assert_eq!(BilateralObj::decode(&o.encode()).expect("a statement read back"), o);
    // A fee leg cut short is no position.
    let mut b = BilateralObj::Position(x.clone()).encode();
    b.remove(1 + 90 + 1 + 111 + 9);
    assert!(BilateralObj::decode(&b).is_err());
}

// ============================================================================ the merge's twin

/// `merge_fee` (the model of `KpfBiMergeHoldingFee`): a fee position with one of no fee, the other way round, and two fee
/// positions the second turned: the legs side by side with their fees and clocks, the same key paying each, the count
/// with the flag; two positions of no fee, marks that differ, and a count over 1000 of 4 refused; the merged position
/// checks, and its mask is its fee legs'.
#[test]
fn fee_merge_model() {
    let t = tpl();
    let (l, s) = (order(t.hash(), 1, LONG, 4, P10, 20 * KAS), order(t.hash(), 2, SHORT, 4, P10, 20 * KAS));
    let plain = bilateral_match(&t, &l, 20 * KAS, &s, 20 * KAS, 4 * SC, P10).unwrap().position;
    let fee = fee_pos(100, 4, P10, 20 * KAS, 20 * KAS, 1_000);
    let other = fee_pos(-250, 3, P10, 20 * KAS, 20 * KAS, 2_000).turned();
    fn shown(x: &Bilateral) -> Shown<'_> {
        Shown { x, held: x.pot(), landed: 6_000 }
    }
    for (x1, x2) in [(&fee, &plain), (&plain, &fee), (&fee, &other)] {
        let m = Bilateral::merge_fee(&shown(x1), &shown(x2), 7_000).expect("merged by both");
        m.check().expect("the merged position");
        assert_eq!((m.legs_n(), m.flagged(), m.marked()), (2, true, false));
        for (i, x) in [x1, x2].into_iter().enumerate() {
            assert_eq!(m.fee_of(i).map(|f| (f.fee, f.from)), x.fee_of(0).map(|f| (f.fee, f.from)));
            if let Some(f) = x.fee_of(0) {
                let payer = if f.a_pays(&x.legs[0]) { x.a_key } else { x.b_key };
                let g = m.fee_of(i).unwrap();
                assert_eq!(if g.a_pays(&m.legs[i]) { m.a_key } else { m.b_key }, payer, "the same key pays");
            }
        }
        assert_eq!(m.fee_mask(), (0..2).filter(|i| m.fee_of(*i).is_some()).map(|i| 1 << i).sum::<i64>());
        assert!(merge_refusal(&shown(x1), &shown(x2), 7_000, By::Both).is_some(), "KpfBiMerge refuses it");
    }
    let p2 = Bilateral { a_margin: 7 * KAS, ..plain.clone() };
    assert!(merge_fee_refusal(&shown(&plain), &shown(&p2), 7_000).unwrap().contains("neither position carries the flag"));
    let marked = Bilateral { count: fee.count + MARK, ..fee.clone() };
    assert!(merge_fee_refusal(&shown(&marked), &shown(&plain), 7_000).unwrap().contains("marks differ"));
    let four = Bilateral { count: fee.count + 2 * MARK, ..fee.clone() };
    assert!(merge_fee_refusal(&shown(&four), &shown(&fee), 7_000).is_some());
    assert!(merge_fee_refusal(&shown(&fee), &shown(&plain), 6_100).is_none(), "no wait of two max delays: both sign");
}
