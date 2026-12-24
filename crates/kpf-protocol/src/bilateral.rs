//! Bilateral positions, steps 1 and 2 (docs/DESIGN-BILATERAL-STEP1.md and -STEP2.md; the section 10 of each holds
//! over the sections above it; the mandate is docs/DESIGN-BILATERAL.md 13): the model of a bilateral order, of the match
//! that makes two crossing orders a bilateral position of one futures leg (`KpfOrderMatch`), of margin added by anyone
//! (`KpfBiDeposit`), of an order cancelled or refunded (`KpfOrderCancel`); and, in step 2, of the statements on a bilateral position
//! (`KpfBiState`: a withdrawal, a liquidation by the other side, a close) and their ends (`KpfBiAnswerWithdraw`, `KpfBiAnswerClose`),
//! a side's cooldown, and a side handed to a newcomer (`KpfBiHandOver`); and, of several legs (docs/DESIGN-STEP2-LEGS.md, its
//! last section holding), two positions of the same two keys merged (`KpfBiMerge`), two legs of one market offset or
//! combined (`KpfBiNet`), the orders' marks, a stater's time written odd, and the ends of n legs. Every amount a script
//! checks is computed here with the scripts' integer arithmetic, so that a test can hold the two to each other.
//!
//! Nothing here touches the 138-byte position, the reserve-backed position (171) or their readers (`thin`, `backed`,
//! `posobj`): a bilateral position is a form of its own, 183 bytes of moving part, told apart by its length alone. The
//! statements reuse `thin`'s `Statement`, `Pointed`, `PosWithdraw`, `Row` and `Outs` (the same kinds 2 to 4 and the same
//! words, told apart by the length of the moving part the position hashes). Its scripts are in no library of the default
//! build (review S1): `library create --form bilateral` writes the library that holds them.


use crate::committee::blake2b;
use crate::cross::{Cross, XLeg, XTerms, MARGIN_MAX, SIDE_A, SIDE_B};
use crate::error::{Error, Result};
use crate::state::{int8, sm8, BPS, LOCK_TIME_THRESHOLD, LONG, SCALE_MAX, SHORT};
use crate::thin::{leg_bytes, leg_kind_ok, leg_size_ok, legs_sum_ok, LATE_AGAIN, LEGS_MAX, ORDER_SIZE_MAX, DISPUTE_PERIOD_MAX};

pub use crate::reserve::NOTE_MIN;

/// The moving part of a bilateral position: the 138 form's 138 bytes (84..93 the position cooldown) and 45 more.
pub const BILATERAL_MOVING_LEN: usize = 183;
/// What two orders share: the terms, the leg's head, the three periods.
pub const BILATERAL_TEMPLATE_LEN: usize = 201;
/// The tag of an order's state: one form for every order of a market's one book (docs/DESIGN-ONE-BOOK.md, 2), a side
/// in the position (its reserve nothing) or behind a reserve. Tag 26, the bilateral order of a library written before 8
/// December 2026, is retired.
pub const ORDER_TAG: i64 = 32;
/// An order of no expiry that stood unchanged this long (90 days at ten blocks a second) is refunded by anyone.
pub const IDLE_DAA: i64 = 77_760_000;
/// The least a used-up order pays back to its owner at its own index; below, the sender's.
pub const PAY_MIN: i64 = 10_000_000;
/// The scale of the rates (`BPS`).
pub const RATE_MAX: i64 = BPS;
/// The mark in a position's count of legs (docs/DESIGN-STEP2-LEGS.md 2.1): `n + MARK` where every order behind the
/// position said that it may be merged across markets.
pub const MARK: i64 = 1_000;
/// The most legs a bilateral position has (2.3: the carried loops are of six).
pub const BILATERAL_LEGS_MAX: usize = 6;
/// The least dispute period of the terms (`KpfOrderMatch`; the design's decision 3, HARDENING A.1's constant for pairs).
pub const BILATERAL_DISPUTE_MIN: i64 = 600;
/// An order's direction with the mark: a long (11) or a short (12) whose position may be merged across markets (the
/// review's L8: 3 and 4 are a leg's option codes elsewhere).
pub const WAY_LONG_MARKED: i64 = 11;
pub const WAY_SHORT_MARKED: i64 = 12;
/// A side's birth (docs/DESIGN-LAYOUT-W3.md, "As built, build BIRTH"), in place of the prices promised that no script
/// read: 8 bytes, A's at 139..147 of the moving part and B's at 148..156, each after its push (`birth_bytes`). A match
/// writes each side's of that side's order (`side_birth`: its seed and the landing of its output), and what rests of
/// the order carries it as its seed; a merge takes each side's from the position where that side's time is later
/// (`merged_side`); every other script copies both. Two positions of one stamp so have other births, and a ticket's
/// `h` that binds its side's bytes fits one of them alone.
pub type Birth = [u8; 8];

/// An order's seed, its twelfth number: 8 bytes its owner chooses (the tool draws them at random), or, in what rests of
/// an order after a match, the birth of its side in that match.
pub type Seed = [u8; 8];

/// Where the moving part has each number (where the number's 8 bytes begin, after its push byte).
pub mod at {
    pub const A_KEY: usize = 1;
    pub const B_KEY: usize = 34;
    pub const A_MARGIN: usize = 67;
    pub const B_MARGIN: usize = 76;
    pub const AT_WILL: usize = 85;
    pub const LATE: usize = 94;
    pub const DISPUTE: usize = 103;
    pub const BOND: usize = 112;
    pub const A_COUNTER_MARGIN: usize = 121;
    pub const B_COUNTER_MARGIN: usize = 130;
    /// Each side's birth (docs/DESIGN-LAYOUT-W3.md, "As built, build BIRTH").
    pub const A_BIRTH: usize = 139;
    pub const B_BIRTH: usize = 148;
    pub const COUNT: usize = 157;
    pub const A_TIME: usize = 166;
    pub const B_TIME: usize = 175;
}

fn p33(h: &[u8; 32]) -> Vec<u8> {
    [&[0x20][..], h].concat()
}

fn i9(v: i64) -> Vec<u8> {
    [&[0x08][..], &sm8(v)].concat()
}

fn no<T>(why: impl Into<String>) -> Result<T> {
    Err(Error::Invalid(why.into()))
}

/// The ten terms as the fixed part has them, 90 bytes.
pub fn terms_bytes(t: &XTerms) -> Vec<u8> {
    [t.term, t.mmr_bps, t.g_bps, t.liq_fee_bps, t.keeper_fee_min, t.carrier, t.idle_daa, t.grace_daa, t.late_daa, t.quiet_daa].iter().flat_map(|v| i9(*v)).collect()
}

/// The ten terms read back from their 90 bytes (`None`: bytes that are not ten pushed numbers).
pub fn terms_read(b: &[u8]) -> Option<XTerms> {
    if b.len() != 90 || (0..10).any(|i| b[9 * i] != 0x08) {
        return None;
    }
    let v = |i: usize| int8(&b[9 * i + 1..9 * i + 9]);
    Some(XTerms { term: v(0), mmr_bps: v(1), g_bps: v(2), liq_fee_bps: v(3), keeper_fee_min: v(4), carrier: v(5), idle_daa: v(6), grace_daa: v(7), late_daa: v(8), quiet_daa: v(9) })
}

/// `floor(n x / scale)`, as `KpfBidMatch` and `KpfOrderMatch` compute it (no product exceeds 64 bits within a leg's bound).
pub fn worth(n: i64, x: i64, scale: i64) -> i64 {
    (n / scale) * x + (n % scale) * (x / scale) + ((n % scale) * (x % scale)) / scale
}

/// The engine's arithmetic, for the twins of what a script computes from numbers a stater wrote (review IR24-1): a number
/// is 64 bits with its sign apart (-(2^63 - 1) to 2^63 - 1), and a sum, a difference, a product or a quotient past that,
/// or a division or a remainder by nothing, fails the script whatever verdict it is given. Each is `None` where it fails.
pub mod engine {
    use crate::state::BPS;

    fn fit(v: Option<i64>) -> Option<i64> {
        v.filter(|x| *x != i64::MIN)
    }
    pub fn add(a: i64, b: i64) -> Option<i64> {
        fit(a.checked_add(b))
    }
    pub fn sub(a: i64, b: i64) -> Option<i64> {
        fit(a.checked_sub(b))
    }
    pub fn mul(a: i64, b: i64) -> Option<i64> {
        fit(a.checked_mul(b))
    }
    pub fn div(a: i64, b: i64) -> Option<i64> {
        fit(a.checked_div(b))
    }
    pub fn rem(a: i64, b: i64) -> Option<i64> {
        fit(a.checked_rem(b))
    }
    /// `worth` as the scripts compute it, every product and quotient of it made.
    pub fn worth(n: i64, x: i64, sc: i64) -> Option<i64> {
        let a = mul(div(n, sc)?, x)?;
        let b = mul(rem(n, sc)?, div(x, sc)?)?;
        let c = div(mul(rem(n, sc)?, rem(x, sc)?)?, sc)?;
        add(add(a, b)?, c)
    }
    /// `(w / BPS) rate + ((w % BPS) rate + BPS - 1) / BPS`: a rate of `w` rounded up.
    pub fn rate_up(w: i64, rate: i64) -> Option<i64> {
        add(mul(div(w, BPS)?, rate)?, div(sub(add(mul(rem(w, BPS)?, rate)?, BPS)?, 1)?, BPS)?)
    }
    /// `(w / BPS) rate + ((w % BPS) rate) / BPS`: a rate of `w` rounded down.
    pub fn rate_down(w: i64, rate: i64) -> Option<i64> {
        add(mul(div(w, BPS)?, rate)?, div(mul(rem(w, BPS)?, rate)?, BPS)?)
    }
    /// `(c / nk) mk + ((c % nk) mk + nk - 1) / nk`: `c` scaled to `mk / nk` rounded up (a part's counter margin).
    pub fn scaled_up(c: i64, nk: i64, mk: i64) -> Option<i64> {
        add(mul(div(c, nk)?, mk)?, div(sub(add(mul(rem(c, nk)?, mk)?, nk)?, 1)?, nk)?)
    }
    /// The divisor `k` of a part's scaling, `n` divided by it and `n - w` divided by it rounded up, no more than `n`'s
    /// (`cut_scaled`): `(nk, mk)`.
    pub fn split(n: i64, w: i64) -> Option<(i64, i64)> {
        let k = add(div(n, 2_147_483_648)?, 1)?;
        let nk = div(n, k)?;
        let mk = div(sub(add(sub(n, w)?, k)?, 1)?, k)?;
        Some((nk, mk.min(nk)))
    }
    /// The 41 bytes of a last entry `f` a script writes as `entry.slice(0, 41 ((f + f) / (f + 1)))`: it fails where `f`
    /// is below nothing.
    pub fn last_entry(f: i64) -> Option<()> {
        let q = div(add(f, f)?, add(f, 1)?)?;
        (0..=1).contains(&q).then_some(())
    }
}

/// `worth` where `scale`, `n` or `x` is a number a stater wrote: `None` where the script that computes it fails (a
/// product or a sum past 64 bits, a scale of nothing; review IR24-1), as `engine::worth`.
pub fn worth_checked(n: i64, x: i64, scale: i64) -> Option<i64> {
    engine::worth(n, x, scale)
}

/// `ceil(w rate / BPS)` (`KpfStmtAnswerWithdraw`'s `rate_up`).
pub fn rate_up(w: i64, rate: i64) -> i64 {
    (w / BPS) * rate + ((w % BPS) * rate + BPS - 1) / BPS
}

/// The counter margin an order's `ask` asks of the notional `w`: the ask, or the maintenance rate where that is more, rounded up.
pub fn counter_margin(w: i64, ask: i64, mmr: i64) -> i64 {
    rate_up(w, ask.max(mmr))
}

/// The two sides' births as the moving part writes them at 138..156: A's and B's, each after its push, 18 bytes.
pub fn birth_bytes(b: &[Birth; 2]) -> Vec<u8> {
    [&[0x08][..], &b[0][..], &[0x08][..], &b[1][..]].concat()
}

/// The birth a match writes for a side (`KpfOrderMatch`, `KpfOrderMatchBehind`): the first 8 bytes of `blake2b` of
/// the seed of that side's order and the landing of the order's own output, the one being filled, each a number after
/// its push. Only the order's owner chooses a seed; what rests of an order carries this birth as its seed, so no two
/// fills of one order are born alike, at one landing or not.
pub fn side_birth(seed: &Seed, landing: i64) -> Birth {
    let h = blake2b(&[&[0x08][..], &seed[..], &i9(landing)].concat());
    h[..8].try_into().expect("8")
}

/// A side's birth and time as the four merges write them: of `first` and `second` (each the side's birth and time on
/// one position), the birth of the one whose time is later, the first's on a tie, so that the side's tickets on it
/// stand; the later time, odd where either was (`later_time`), and 2 more where the side signs the merge, its own act
/// ending its tickets. A merge hashes nothing: a merger picks no birth that was not there.
pub fn merged_side(first: (Birth, i64), second: (Birth, i64), signs: bool) -> Result<(Birth, i64)> {
    let b = if second.1 > first.1 { second.0 } else { first.0 };
    let t = later_time(first.1, second.1);
    let t = if signs { t.checked_add(2).ok_or_else(|| Error::Invalid("the time overflows".into()))? } else { t };
    Ok((b, t))
}

/// A birth said in words: its 16 hex digits.
pub fn birth_hex(b: &Birth) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Both sides' births said in words: A's, then B's.
pub fn births_hex(b: &[Birth; 2]) -> String {
    format!("A {}, B {}", birth_hex(&b[0]), birth_hex(&b[1]))
}

/// `n / left` of `v`, rounded down; all of it at `n = left` (`KpfTMatch.share`).
pub fn share(v: i64, n: i64, left: i64) -> i64 {
    (v / left) * n + ((v % left) * n) / left
}

// ---------------------------------------------------------------- the terms

/// What two orders must share to match: the terms, the leg's market, committee, scale and price limit, and the
/// position's max delay (the terms'), dispute period and bond rate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BilateralTerms {
    pub t: XTerms,
    pub market: [u8; 32],
    pub committee: [u8; 32],
    pub scale: i64,
    pub price_max: i64,
    pub dispute_period: i64,
    pub bond_bps: i64,
}

impl BilateralTerms {
    /// The 201 bytes: terms (0..90), `push(market) push(committee)` and the scale (at 157) and the price limit (at
    /// 166), then the max delay (at 175), the dispute period (184) and the bond rate (193).
    pub fn bytes(&self) -> Vec<u8> {
        [terms_bytes(&self.t), p33(&self.market), p33(&self.committee), i9(self.scale), i9(self.price_max), i9(self.t.late_daa), i9(self.dispute_period), i9(self.bond_bps)].concat()
    }

    pub fn hash(&self) -> [u8; 32] {
        blake2b(&self.bytes())
    }

    /// Reads `bytes` back, refusing anything that is not exactly the terms (a max delay not the terms' among it).
    pub fn from_bytes(b: &[u8]) -> Result<BilateralTerms> {
        let bad = |why: &str| Error::Decode(format!("not the terms of a bilateral order: {why}"));
        if b.len() != BILATERAL_TEMPLATE_LEN {
            return Err(bad("it is 201 bytes"));
        }
        let t = terms_read(&b[..90]).ok_or_else(|| bad("the terms"))?;
        if b[90] != 0x20 || b[123] != 0x20 || [156, 165, 174, 183, 192].iter().any(|i| b[*i] != 0x08) {
            return Err(bad("a push"));
        }
        let v = |i: usize| int8(&b[i..i + 8]);
        let tpl = BilateralTerms { t, market: b[91..123].try_into().expect("32"), committee: b[124..156].try_into().expect("32"), scale: v(157), price_max: v(166), dispute_period: v(184), bond_bps: v(193) };
        if v(175) != t.late_daa {
            return Err(bad("its max delay is not the terms'"));
        }
        if tpl.bytes() != b {
            return Err(bad("its bytes"));
        }
        Ok(tpl)
    }

    /// The leg of a match: long `n` at `x`.
    pub fn leg(&self, n: i64, x: i64) -> XLeg {
        XLeg { market: self.market, committee: self.committee, scale: self.scale, price_max: self.price_max, size: n, dir: LONG, entry: x }
    }

    /// What `KpfOrderMatch` asks of the terms (3.2 rows 7 and 8, and the maintenance rate of review S8): the
    /// scale and the price limit, the periods, the max delay. The leg's bound for `n` units is `leg_ok`.
    pub fn script_check(&self) -> Result<()> {
        if !(self.scale > 0 && self.scale <= SCALE_MAX && self.price_max > 0) {
            return no("the terms' scale is 1 to 10^9 and its price limit above zero");
        }
        if !(1..=RATE_MAX).contains(&self.t.mmr_bps) {
            return no("the terms' maintenance rate is above zero and at most 10,000 basis points");
        }
        if !(0..LATE_AGAIN).contains(&self.t.late_daa) {
            return no("the terms' max delay is not below zero and below 499,999,999,999");
        }
        if !(BILATERAL_DISPUTE_MIN..=DISPUTE_PERIOD_MAX).contains(&self.dispute_period) || !(1..=BPS).contains(&self.bond_bps) {
            return no("the terms' dispute period is 600 to 864,000 DAA and its bond rate 1 to 10,000 basis points");
        }
        Ok(())
    }

    /// The leg's bound (`leg_size_ok`'s): `n / scale <= MARGIN_MAX / price_max - 1`.
    pub fn leg_ok(&self, n: i64) -> bool {
        self.scale > 0 && self.price_max > 0 && n / self.scale <= MARGIN_MAX / self.price_max - 1
    }

    /// What the tool asks besides (3.2: the terms' ranges are the tool's): the terms and the leg as a cross-margin
    /// position checks them.
    pub fn tool_check(&self) -> Result<()> {
        self.script_check()?;
        let leg = self.leg(1, 1);
        Cross { t: self.t, legs: [leg, XLeg::none()], a_key: [1; 32], b_key: [2; 32], a_margin: 0, b_margin: 0, expiry: 0 }.check()
    }
}

// ---------------------------------------------------------------- an order

/// An order of a side in the position on a market's one book (docs/DESIGN-ONE-BOOK.md): an order of tag 32 whose
/// reserve is nothing (`either::EitherOrder` with `sid` nothing), a user's margin and a tip for whoever moves it,
/// waiting for the other side (2.1, with `keep` of review S4), and its fee.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BilateralOrder {
    /// The hash of its terms.
    pub tpl: [u8; 32],
    pub owner: [u8; 32],
    /// `LONG` (1) or `SHORT` (2), facing a side in the position alone; 21 or 22, facing either; each 10 more with the
    /// mark (`WAY_LONG_MARKED` 11, `WAY_SHORT_MARKED` 12, 31, 32).
    pub direction: i64,
    /// The units it still takes.
    pub left: i64,
    /// A long fills at it or below, a short at it or above.
    pub price: i64,
    /// What it brings for what is left, in all.
    pub margin: i64,
    /// For whoever moves it, for what is left.
    pub tip: i64,
    /// The counter margin asked of the other side, in basis points of the notional at the match's price (0: the maintenance).
    pub counter_margin: i64,
    /// The most counter margin its owner accepts to be held to, in basis points of the notional (0, or anything below the
    /// maintenance: the maintenance).
    pub margin_cap: i64,
    /// The min fill: the least a match takes of it, unless it takes all that is left.
    pub min_fill: i64,
    /// The DAA from which anyone refunds it; 0: none.
    pub expiry: i64,
    /// What its side pays the other a day, in hundredths of a basis point of the match's price a unit (below zero, what
    /// it is paid), `FEE_K_MAX` at the most in size: resting, the fee it asks; crossing, the most it pays.
    pub fee: i64,
    /// Its first landing (review IR20-1): 0 where the order is its placement's own output, whose landing the match reads;
    /// what rests of an order after a match carries the landing of the order it is a part of. Which of two orders rests,
    /// and so the fee and the price written, is by first landings (`first_landing`).
    pub first: i64,
    /// Its seed, the twelfth number (docs/DESIGN-LAYOUT-W3.md, "As built, build BIRTH"): its owner's, or, in what rests
    /// of an order, its side's birth in the match that left it (`side_birth`).
    pub seed: Seed,
}

/// What a match leaves of an order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BilateralRest {
    /// Used up, and what it held beyond its shares is below `PAY_MIN`: the sender's.
    Nothing,
    /// Used up: this much is paid to its owner at the order's own index.
    Back(i64),
    /// What is left of it, holding this much.
    Order(BilateralOrder, i64),
}

impl BilateralOrder {
    /// The state, `KpfOrderPlace`'s of a side in the position: `blake2b(i9(32) + push(tpl) + push(owner) + push(32
    /// zero bytes) + way, left, limit, margin, tip, ask, keep, least, end, fee)`. CHOSEN BY THE BUILDER: `keep` stands
    /// right after `ask` (review S4 names the field, not its place).
    pub fn hash(&self) -> [u8; 32] {
        blake2b(&[i9(ORDER_TAG), p33(&self.tpl), p33(&self.owner), p33(&[0; 32]), self.numbers()].concat())
    }

    /// Its twelve numbers after its reserve, pushes of 8 bytes (108 bytes): what `KpfOrderMatch` is shown of it. The
    /// twelfth, its seed, is 8 bytes as they are.
    pub fn numbers(&self) -> Vec<u8> {
        let v: Vec<u8> = [self.direction, self.left, self.price, self.margin, self.tip, self.counter_margin, self.margin_cap, self.min_fill, self.expiry, self.fee, self.first].iter().flat_map(|v| i9(*v)).collect();
        [v, vec![0x08], self.seed.to_vec()].concat()
    }

    /// Whether it may face a side behind a reserve (21 or 22, 31 or 32).
    pub fn takes_behind(&self) -> bool {
        self.direction > 20
    }

    /// What a new order holds at the least: its margin and its tip, and a note's least.
    pub fn value(&self) -> i64 {
        (self.margin + self.tip).max(NOTE_MIN)
    }

    /// The ranges a placement asks (2.2; margin and tip at most `MARGIN_MAX`: review S8). `KpfOrderMatch` asks every
    /// one again of both orders (review S2), all but the direction, which it reads from the order's state.
    pub fn check(&self) -> Result<()> {
        if ![LONG, SHORT, WAY_LONG_MARKED, WAY_SHORT_MARKED, 21, 22, 31, 32].contains(&self.direction) {
            return no("an order is long (1) or short (2), or long (21) or short (22) where it may face a side behind, each 10 more with the mark");
        }
        self.ranges()
    }

    /// The side the order takes: `LONG` or `SHORT`, its mark aside.
    pub fn side_way(&self) -> i64 {
        self.direction % 10
    }

    /// Whether the order carries the mark: its position may be merged across markets (docs/DESIGN-STEP2-LEGS.md 3.1).
    pub fn marked(&self) -> bool {
        (self.direction / 10) % 2 == 1
    }

    /// The direction of `side_way` (1 or 2) with the mark or without, facing a side in the position alone.
    pub fn way_of(side_way: i64, marked: bool) -> i64 {
        side_way + if marked { 10 } else { 0 }
    }

    /// The direction of `side_way` with the mark or without, facing either (`faces_behind`: 20 more), as the tool
    /// places by default (docs/DESIGN-ONE-BOOK.md, 8).
    pub fn way_facing(side_way: i64, marked: bool, faces_behind: bool) -> i64 {
        Self::way_of(side_way, marked) + if faces_behind { 20 } else { 0 }
    }

    fn ranges(&self) -> Result<()> {
        let ok = (1..=ORDER_SIZE_MAX).contains(&self.left)
            && self.price > 0
            && (1..=MARGIN_MAX).contains(&self.margin)
            && (0..=MARGIN_MAX).contains(&self.tip)
            && (0..=RATE_MAX).contains(&self.counter_margin)
            && (0..=RATE_MAX).contains(&self.margin_cap)
            && (0..=ORDER_SIZE_MAX).contains(&self.min_fill)
            && (0..LOCK_TIME_THRESHOLD).contains(&self.expiry)
            && (-FEE_K_MAX..=FEE_K_MAX).contains(&self.fee)
            && self.first >= 0;
        if ok {
            Ok(())
        } else {
            no("a bilateral order has 1 to 2,000,000,000 units left, a limit and a margin above zero, a margin and a tip of at most MARGIN_MAX, a counter margin and a margin cap of 0 to 10,000 basis points, a min fill of 0 to 2,000,000,000, an expiry below 500,000,000,000, a fee of at most 50,000 hundredths of a basis point in size (500 bp a day) and a first landing not below zero")
        }
    }

    /// `n / left` of `v`, rounded down; all of it at `n = left`.
    pub fn share(&self, v: i64, n: i64) -> i64 {
        share(v, n, self.left)
    }

    /// Of this order holding `value`, `n` units matched: (the margin's share, the tip's share, what is left of it).
    pub fn filled(&self, value: i64, n: i64) -> Result<(i64, i64, BilateralRest)> {
        let (m, f) = (self.share(self.margin, n), self.share(self.tip, n));
        let left = value - m - f;
        if left < 0 {
            return no("the order holds less than its shares of margin and tip");
        }
        let rest = if self.left - n > 0 {
            if left < NOTE_MIN {
                return no(format!("the match would leave an order holding {left} sompi, below a note's least: take all that is left of it or leave more"));
            }
            BilateralRest::Order(BilateralOrder { left: self.left - n, margin: self.margin - m, tip: self.tip - f, ..*self }, left)
        } else if left >= PAY_MIN {
            BilateralRest::Back(left)
        } else {
            BilateralRest::Nothing
        };
        Ok((m, f, rest))
    }

    /// The units of one min fill: one at the least, all that is left at the most.
    pub fn least_fill(&self) -> i64 {
        self.min_fill.max(1).min(self.left)
    }

    /// `KpfOrderCancel.refund`: this order holding `value` is refunded by anyone; `landed` is the DAA of the input the
    /// transaction shows (an order with an expiry), `age` the age its input is held to (an order of no expiry).
    /// Returns (what its owner is paid at its index, what the sender keeps): one min fill's share of the tip
    /// (review S7), at most the value less a note's least.
    pub fn ended(&self, value: i64, landed: i64, age: i64) -> Result<(i64, i64)> {
        if self.expiry > 0 {
            if self.expiry >= LOCK_TIME_THRESHOLD || landed < self.expiry {
                return no(format!("the order expires at DAA {}: no input shown landed at or after it", self.expiry));
            }
        } else if self.expiry < 0 || age < IDLE_DAA {
            return no("an order of no expiry is refunded by anyone once it stood unchanged 77,760,000 DAA (90 days)");
        }
        if self.tip < 0 || !(1..=ORDER_SIZE_MAX).contains(&self.left) {
            return no("the order's tip is below zero or its units are out of range");
        }
        if value < NOTE_MIN {
            return no("the order holds less than a note's least");
        }
        let k = self.share(self.tip, self.least_fill()).min(value - NOTE_MIN);
        Ok((value - k, k))
    }
}

/// The tool's reading of an order's expiry (2.3; the frozen family's F7): from its expiry on, an order is its owner's to
/// have back, and the tool sends no match of it unless told (`order match --past-expiry`). No script can show that a
/// time has not come, so a match of an order past its expiry is taken until somebody refunds it (soft, as KOB's).
pub fn past_expiry(o: &BilateralOrder, now: i64) -> bool {
    o.expiry > 0 && now >= o.expiry
}

// ---------------------------------------------------------------- a bilateral position

/// A bilateral position of two users (1.1): the terms and its legs (the fixed part), and a moving part of 183 bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bilateral {
    pub t: XTerms,
    pub legs: Vec<XLeg>,
    pub a_key: [u8; 32],
    pub b_key: [u8; 32],
    pub a_margin: i64,
    pub b_margin: i64,
    /// The position cooldown: before it nothing is done on the position (84..93; a reserve-backed position's meaning).
    pub cooldown: i64,
    pub dispute_period: i64,
    pub bond_bps: i64,
    /// A's ask: the counter margin B keeps in a withdrawal (at 121).
    pub a_counter_margin: i64,
    /// B's ask: the counter margin A keeps in a withdrawal (at 130).
    pub b_counter_margin: i64,
    /// Each side's birth, A's and B's (139..147 and 148..156; docs/DESIGN-LAYOUT-W3.md, "As built, build BIRTH"): of
    /// that side's order in the match (`side_birth`), or of the position a merge took it from (`merged_side`); every
    /// other operation carries both.
    pub birth: [Birth; 2],
    /// The count of legs as the moving part has it: the number of legs, `MARK` more where the position may be merged
    /// across markets (`legs_n`, `marked`), and `2 MARK` more where a leg carries a holding fee (`flagged`).
    pub count: i64,
    pub a_cooldown: i64,
    pub b_cooldown: i64,
    /// The holding fee of each leg (docs/DESIGN-SWITCHES.md, B.3): one a leg, or empty where no leg carries one.
    pub fees: Vec<Option<HoldingFee>>,
}

impl Bilateral {
    /// The bond of a statement on this position stated by `stater` (1 or 2), and of its dispute (`two_bond`): its
    /// floor is the counter margin the other side asked of the stater (review T29-12), B's ask at 130 where A states, A's at
    /// 121 where B does.
    pub fn bond_of(&self, stater: i64) -> i64 {
        two_bond(self.a_margin, self.b_margin, self.counter_margin_of(stater), self.bond_bps)
    }

    /// `side`'s margin: A's (67) or B's (76).
    pub fn margin_of(&self, side: i64) -> i64 {
        if side == SIDE_A {
            self.a_margin
        } else {
            self.b_margin
        }
    }

    /// The counter margin the other side asked of `side`: B's ask (130) of A, A's ask (121) of B.
    pub fn counter_margin_of(&self, side: i64) -> i64 {
        if side == SIDE_A {
            self.b_counter_margin
        } else {
            self.a_counter_margin
        }
    }

    /// The number of legs the count says (its mark aside).
    pub fn legs_n(&self) -> i64 {
        self.count % MARK
    }

    /// Whether the position may be merged across markets (the mark in its count: `count / MARK` odd).
    pub fn marked(&self) -> bool {
        (self.count / MARK) % 2 == 1
    }

    /// Whether the count carries the flag of a holding fee (docs/DESIGN-SWITCHES.md, B.3: `count / MARK` 2 or 3). Such a
    /// position is merged by `KpfBiMergeHoldingFee` and netted by `KpfBiNetHoldingFee` (`KpfBiMerge` asks a mark of 0 or
    /// 1, `KpfBiNet` legs of 111 bytes), and keeps the flag once it had a fee leg.
    pub fn flagged(&self) -> bool {
        self.count / MARK >= FEE_FLAG
    }

    /// The holding fee of leg `i` (from 0), if it carries one.
    pub fn fee_of(&self, i: usize) -> Option<HoldingFee> {
        self.fees.get(i).copied().flatten()
    }

    /// Whether a leg carries a holding fee.
    pub fn has_fee(&self) -> bool {
        self.fees.iter().any(|f| f.is_some())
    }

    /// The bytes of leg `i` as the chain folds it: 111, or 129 with its fee.
    pub fn leg_bytes_at(&self, i: usize) -> Vec<u8> {
        fee_leg_bytes(&self.legs[i], self.fee_of(i).as_ref())
    }

    /// The chain of the first `k` legs (32 zero bytes for none): what opens the row of leg `k + 1`.
    pub fn chain_before(&self, k: usize) -> [u8; 32] {
        (0..k).fold([0u8; 32], |g, i| blake2b(&[&g[..], &self.leg_bytes_at(i)].concat()))
    }

    /// Whether nobody's signature may merge or net it: both sides' times are nothing or even (the review's L1: a
    /// statement writes its stater's time odd, a hand-over keeps the parity it finds).
    pub fn never_stated(&self) -> bool {
        self.a_cooldown % 2 == 0 && self.b_cooldown % 2 == 0
    }

    pub fn terms(&self) -> Vec<u8> {
        terms_bytes(&self.t)
    }

    /// The 183 bytes.
    pub fn moving(&self) -> Vec<u8> {
        let v = [
            p33(&self.a_key),
            p33(&self.b_key),
            i9(self.a_margin),
            i9(self.b_margin),
            i9(self.cooldown),
            i9(self.t.late_daa),
            i9(self.dispute_period),
            i9(self.bond_bps),
            i9(self.a_counter_margin),
            i9(self.b_counter_margin),
            birth_bytes(&self.birth),
            i9(self.count),
            i9(self.a_cooldown),
            i9(self.b_cooldown),
        ]
        .concat();
        debug_assert_eq!(v.len(), BILATERAL_MOVING_LEN);
        v
    }

    /// The root of the legs' chain: `g_0` = 32 zero bytes, `g_i = blake2b(g_(i-1) + leg_i)`, a leg with a fee of 129
    /// bytes.
    pub fn legs_root(&self) -> [u8; 32] {
        (0..self.legs.len()).fold([0u8; 32], |g, i| blake2b(&[&g[..], &self.leg_bytes_at(i)].concat()))
    }

    pub fn fixed_hash(&self) -> [u8; 32] {
        blake2b(&[self.terms(), p33(&self.legs_root())].concat())
    }

    pub fn hash(&self) -> [u8; 32] {
        blake2b(&[p33(&self.fixed_hash()), self.moving()].concat())
    }

    pub fn pot(&self) -> i64 {
        self.a_margin + self.b_margin
    }

    /// The pot at the bond rate, rounded down (`ThinPosition::bond`'s arithmetic): what a state is checked by, not a statement's bond (`bond`).
    pub fn pot_bond(&self) -> i64 {
        let pot = self.pot();
        (pot / BPS) * self.bond_bps + ((pot % BPS) * self.bond_bps) / BPS
    }

    pub fn key_of(&self, side: i64) -> Option<[u8; 32]> {
        match side {
            SIDE_A => Some(self.a_key),
            SIDE_B => Some(self.b_key),
            _ => None,
        }
    }

    /// `Position::check`'s rows, the count the legs' (with a mark of 0 or 1), one to six legs, and two keys that differ.
    pub fn check(&self) -> Result<()> {
        self.check_with(false)
    }

    /// `check`, with the count's number of legs left unread where `count_free` (`BilateralObj::decode_to_close`).
    fn check_with(&self, count_free: bool) -> Result<()> {
        let bad = |why: &str| no(format!("not a bilateral position: {why}"));
        if self.legs.is_empty() || self.legs.len() > BILATERAL_LEGS_MAX.min(LEGS_MAX) {
            return bad("it has one to six legs");
        }
        if self.legs.iter().any(|l| !leg_size_ok(l) || l.entry <= 0 || l.entry > l.price_max || !leg_kind_ok(l)) || !legs_sum_ok(&self.legs) {
            return bad("a leg is out of its bound");
        }
        // (A holding fee: one a leg or none; each within its bounds, the sums of a trace with the most fee counted
        // within 64 bits; a fee leg only under the count's flag. The flag stays once a position had a fee leg: a net
        // by `KpfBiNetHoldingFee` that ends its last fee leg keeps it. docs/DESIGN-SWITCHES.md, B.3, and its section on
        // the net's twin.)
        if !self.fees.is_empty() && self.fees.len() != self.legs.len() {
            return bad("its fees are one a leg, or none");
        }
        if (0..self.legs.len()).any(|i| self.fee_of(i).is_some_and(|f| !fee_leg_ok(&self.legs[i], &f))) || !fee_sums_ok(self) {
            return bad("a leg's holding fee is out of its bounds");
        }
        if self.has_fee() && !self.flagged() {
            return bad("a leg with a holding fee stands under the count's flag");
        }
        if !(0..=MARGIN_MAX).contains(&self.a_margin) || !(0..=MARGIN_MAX).contains(&self.b_margin) || self.pot_bond() <= 0 {
            return bad("a margin is out of range, or the pot is too small for a bond");
        }
        if !(1..=DISPUTE_PERIOD_MAX).contains(&self.dispute_period) || !(1..=BPS).contains(&self.bond_bps) || !(0..LATE_AGAIN).contains(&self.t.late_daa) {
            return bad("the max delay, the dispute period or the bond rate is out of range");
        }
        if self.count < 1 || (!count_free && self.legs_n() != self.legs.len() as i64) || !(0..=1 + FEE_FLAG).contains(&(self.count / MARK)) {
            return bad("its count of legs is not its legs' (and a mark of 0 or 1, with the flag of a holding fee or without)");
        }
        if self.a_key == self.b_key {
            return bad("its two keys are one: a position of one owner is no bilateral position");
        }
        let nonneg = [self.a_counter_margin, self.b_counter_margin];
        if nonneg.iter().any(|v| *v < 0) || [self.cooldown, self.a_cooldown, self.b_cooldown].iter().any(|v| !(0..LOCK_TIME_THRESHOLD).contains(v)) {
            return bad("a counter margin is below zero, or a time is out of range");
        }
        Ok(())
    }

    /// The position of its terms (90 bytes), its legs and a moving part, refusing a moving part of any other length
    /// (1.2: the form is the length) and a max delay not the terms'.
    pub fn from_parts(terms: &[u8], legs: Vec<XLeg>, moving: &[u8]) -> Result<Bilateral> {
        Bilateral::from_parts_with(terms, legs, vec![], moving, false)
    }

    /// `from_parts`, with each leg's holding fee (one a leg, or none).
    pub fn from_parts_fees(terms: &[u8], legs: Vec<XLeg>, fees: Vec<Option<HoldingFee>>, moving: &[u8]) -> Result<Bilateral> {
        Bilateral::from_parts_with(terms, legs, fees, moving, false)
    }

    fn from_parts_with(terms: &[u8], legs: Vec<XLeg>, fees: Vec<Option<HoldingFee>>, moving: &[u8], count_free: bool) -> Result<Bilateral> {
        let fees = if fees.iter().all(|f| f.is_none()) { vec![] } else { fees };
        let bad = |why: &str| Error::Decode(format!("not a bilateral position: {why}"));
        if moving.len() != BILATERAL_MOVING_LEN {
            return Err(bad("its moving part is 183 bytes"));
        }
        let t = terms_read(terms).ok_or_else(|| bad("its terms are ten pushed numbers"))?;
        if moving[0] != 0x20 || moving[33] != 0x20 || (0..13).any(|i| moving[66 + 9 * i] != 0x08) {
            return Err(bad("a push"));
        }
        let v = |i: usize| int8(&moving[i..i + 8]);
        if v(at::LATE) != t.late_daa {
            return Err(bad("its max delay is not the terms'"));
        }
        let a = Bilateral {
            t,
            legs,
            a_key: moving[1..33].try_into().expect("32"),
            b_key: moving[34..66].try_into().expect("32"),
            a_margin: v(at::A_MARGIN),
            b_margin: v(at::B_MARGIN),
            cooldown: v(at::AT_WILL),
            dispute_period: v(at::DISPUTE),
            bond_bps: v(at::BOND),
            a_counter_margin: v(at::A_COUNTER_MARGIN),
            b_counter_margin: v(at::B_COUNTER_MARGIN),
            birth: [moving[at::A_BIRTH..at::A_BIRTH + 8].try_into().expect("8"), moving[at::B_BIRTH..at::B_BIRTH + 8].try_into().expect("8")],
            count: v(at::COUNT),
            a_cooldown: v(at::A_TIME),
            b_cooldown: v(at::B_TIME),
            fees,
        };
        if a.moving() != moving {
            return Err(bad("its bytes"));
        }
        a.check_with(count_free)?;
        Ok(a)
    }

    /// `KpfBiDeposit`: `delta` added to `side`'s margin by anyone. `landed` is the DAA the position's input landed at,
    /// `f_landed` the DAA of the input the transaction shows (at or after the position cooldown). The time written is
    /// the later of the position cooldown and `landed` plus the max delay; nothing else changes.
    pub fn added(&self, side: i64, delta: i64, landed: i64, f_landed: i64) -> Result<Bilateral> {
        if delta < NOTE_MIN {
            return no("an addition is a note's least (0.2 KAS) or more");
        }
        let mut next = self.clone();
        let m = match side {
            SIDE_A => &mut next.a_margin,
            SIDE_B => &mut next.b_margin,
            _ => return no("a margin is added to side a (1) or b (2)"),
        };
        *m = m.checked_add(delta).filter(|v| *v <= MARGIN_MAX).ok_or_else(|| Error::Invalid("the margin would be above MARGIN_MAX".into()))?;
        if f_landed < self.cooldown {
            return no(format!("the position cooldown is DAA {}: show an input that landed at or after it", self.cooldown));
        }
        next.cooldown = self.cooldown.max(landed.checked_add(self.t.late_daa).ok_or_else(|| Error::Invalid("the time overflows".into()))?);
        Ok(next)
    }

    /// What A is due at the price `x` of its one futures leg (`clamp(am + gain, 0, pot)`), for a model of the
    /// harm an addition could do: the gain is the leg's notional at `x` less at its entry (the other way for a short).
    pub fn due_a(&self, x: i64) -> i64 {
        let gain: i64 = self.legs.iter().map(|l| l.gain(x)).sum();
        (self.a_margin + gain).clamp(0, self.pot())
    }
}

/// What a close by both pays (review T28-6): the two parts are all the position holds (`held`, what its output
/// holds), so that nothing of it is left to whoever funds the close. `KpfBiCloseBoth` holds no part to anything (the
/// two sign whatever outputs there are): this is the tool's rule, of `bilateral_build::bilateral_close_both` and `position close --both`.
pub fn both_paid(held: i64, to_a: i64, to_b: i64) -> Result<()> {
    if to_a < 0 || to_b < 0 || to_a.checked_add(to_b) != Some(held) {
        return no(format!("the two parts paid ({to_a} and {to_b} sompi) are not all the position holds ({held} sompi): what is left would go to whoever funds the close"));
    }
    Ok(())
}

// ---------------------------------------------------------------- the match

/// A match of two bilateral orders.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BilateralMatched {
    pub position: Bilateral,
    /// The two tips' shares: whoever sends the match has them.
    pub tips: i64,
    pub long: BilateralRest,
    pub short: BilateralRest,
}

/// `KpfOrderMatch`: a long order holding `long_value` and a short one holding `short_value`, of the template `tpl`,
/// matched for `n` units at `x`, the two orders' landings not known: taken as one DAA score, so the long rests where
/// neither carries a first landing (its fee and its limit are written) and a fee's clock is 0. Refuses what the script refuses (3.2, row by row, with review S2, S4 and S8).
/// Each side's birth is of its order's seed and the landing taken (`side_birth`).
pub fn bilateral_match(tpl: &BilateralTerms, long: &BilateralOrder, long_value: i64, short: &BilateralOrder, short_value: i64, n: i64, x: i64) -> Result<BilateralMatched> {
    bilateral_match_at(tpl, long, long_value, short, short_value, n, x, [0, 0])
}

/// `KpfOrderMatch` of two orders whose outputs landed at `landed` (the long's, the short's), as the script reads them
/// (docs/DESIGN-ONE-BOOK.md, 3 and 4, and the corrections of review IR20): the order that landed first by its first
/// landing (`first_landing`) rests, the long at one DAA score; the leg's fee is the one it asks (`fee_written`) and
/// the price `x` its limit, any other refused; where the fee is not 0, the market's limit is `PRICE_CAP` at the most,
/// the leg an eighth of a leg's bound, its unit's fee `unit_fee(x, k)` (rounded down, never 0), counted from the later
/// of the two outputs' landings, the leg of 129 bytes and the count `1 + MARK (2 + m)`. A fee of nothing writes a leg
/// of no fee. What rests of each order carries its first landing.
#[allow(clippy::too_many_arguments)]
pub fn bilateral_match_at(tpl: &BilateralTerms, long: &BilateralOrder, long_value: i64, short: &BilateralOrder, short_value: i64, n: i64, x: i64, landed: [i64; 2]) -> Result<BilateralMatched> {
    match_of(tpl.hash(), tpl, landed, long, long_value, short, short_value, n, x)
}

/// The leg's fee `k` a match of a long order whose number is `long_fee` and a short one whose number is `short_fee`
/// writes, the two having landed at `landed` (the long's, the short's; docs/DESIGN-ONE-BOOK.md, 3): the resting
/// order's, the one that landed first, the long at one DAA score: the long's number, or the short's turned. Refused
/// where the two numbers sum below nothing: the crossing order would pay more than it says.
pub fn fee_written(long_fee: i64, short_fee: i64, landed: [i64; 2]) -> Result<i64> {
    if long_fee + short_fee < 0 {
        return no(format!("the two orders' fees do not meet: the long pays at most {long_fee} and the short at most {short_fee} hundredths of a basis point a day, which sum below nothing"));
    }
    Ok(if landed[1] < landed[0] { -short_fee } else { long_fee })
}

/// Whether the long order rests in a match of two orders that landed at `landed`: it landed first, or at one DAA score.
/// `landed` are first landings (`first_landing`).
pub fn long_rests(landed: [i64; 2]) -> bool {
    landed[0] <= landed[1]
}

/// An order's first landing, as the matches read it (review IR20-1): the one its state carries (`first`, above zero:
/// it is what rests of an order that landed then), else `own`, the landing of its output.
pub fn first_landing(first: i64, own: i64) -> i64 {
    if first > 0 {
        first
    } else {
        own
    }
}

/// What a match leaves of an order, carrying the first landing `first` and, as its seed, its side's birth `seed`
/// where something of it rests.
fn rest_first(r: BilateralRest, first: i64, seed: Seed) -> BilateralRest {
    match r {
        BilateralRest::Order(o, v) => BilateralRest::Order(BilateralOrder { first, seed, ..o }, v),
        r => r,
    }
}

/// The price a match of a long order of limit `long_price` and a short one of limit `short_price`, whose first landings
/// are `first`, is written at: the resting order's limit (review IR20-1 and IR20-3, closing SW-4 on chain).
pub fn match_price(long_price: i64, short_price: i64, first: [i64; 2]) -> i64 {
    if long_rests(first) {
        long_price
    } else {
        short_price
    }
}

#[allow(clippy::too_many_arguments)]
fn match_of(h: [u8; 32], tpl: &BilateralTerms, landed: [i64; 2], long: &BilateralOrder, long_value: i64, short: &BilateralOrder, short_value: i64, n: i64, x: i64) -> Result<BilateralMatched> {
    // Row 2: one template, the long of way 1 (11, 21 or 31), the short of way 2 (12, 22 or 32).
    if long.tpl != h || short.tpl != h {
        return no("the two orders are not of the same terms: they do not mean the same position");
    }
    if long.check().is_err() || short.check().is_err() || long.side_way() != LONG || short.side_way() != SHORT {
        return no("a match takes a long order and a short one");
    }
    // Row 3 (C22): two keys.
    if long.owner == short.owner {
        return no("the two orders are one key's: a position of one owner is no bilateral position");
    }
    // S2: every range again, of both.
    long.ranges()?;
    short.ranges()?;
    // Row 5.
    if n <= 0 || n > long.left || n > short.left {
        return no("the units matched are above zero and within what both orders have left");
    }
    for o in [long, short] {
        if n < o.min_fill && n != o.left {
            return no(format!("an order takes at least {} units a match, or all {} it has left", o.min_fill, o.left));
        }
    }
    // Row 6.
    if x <= 0 || x > long.price || x < short.price || x > tpl.price_max {
        return no(format!("the price is above zero, not above the long's limit ({}), not below the short's ({}) and within the market's", long.price, short.price));
    }
    // The resting order, by first landings: its limit is the price (review IR20-1 and IR20-3).
    let first = [first_landing(long.first, landed[0]), first_landing(short.first, landed[1])];
    let at = match_price(long.price, short.price, first);
    if x != at {
        return no(format!("the price is the resting order's limit, {at} sompi a unit (the {} landed first{}): no other is written", if long_rests(first) { "long" } else { "short" }, if first[0] == first[1] { ", at the short's DAA: a tie goes to the long" } else { "" }));
    }
    // Rows 7 and 8, S8.
    tpl.script_check()?;
    if !tpl.leg_ok(n) {
        return no("the leg is beyond what is computed at its market's limit");
    }
    // The fee (docs/DESIGN-ONE-BOOK.md, 3 and 4): the resting order's; where it is not 0, an eighth of the leg's bound
    // and the unit's fee never 0, counted from the later landing.
    let k = fee_written(long.fee, short.fee, first)?;
    let fee = if k == 0 {
        None
    } else {
        if tpl.price_max > crate::state::PRICE_CAP {
            return no(fee_cap_refused(tpl.price_max));
        }
        if n / tpl.scale > (MARGIN_MAX / tpl.price_max - 1) / 8 {
            return no("a leg with a holding fee is an eighth of a leg's bound at the most");
        }
        Some(HoldingFee { fee: unit_fee_held(x, k, tpl.price_max)?, from: landed[0].max(landed[1]) })
    };
    let mmr = tpl.t.mmr_bps;
    // Each side's birth: of its order's seed and the landing of its output (docs/DESIGN-LAYOUT-W3.md, "As built, build
    // BIRTH").
    let birth = [side_birth(&long.seed, landed[0]), side_birth(&short.seed, landed[1])];
    // Row 9: what rests of each order carries its first landing, and its side's birth as its seed.
    let (am, lf, lrest) = long.filled(long_value, n)?;
    let (bm, sf, srest) = short.filled(short_value, n)?;
    let (lrest, srest) = (rest_first(lrest, first[0], birth[0]), rest_first(srest, first[1], birth[1]));
    // Row 10.
    if am <= 0 || bm <= 0 {
        return no("a share of margin would be nothing: the units matched are too few");
    }
    if am + bm < NOTE_MIN {
        return no("the position would hold less than a note's least");
    }
    // Row 11: the counter margins at max(ask, mmr), rounded up.
    let w = worth(n, x, tpl.scale);
    let (ca, cb) = (counter_margin(w, long.counter_margin, mmr), counter_margin(w, short.counter_margin, mmr));
    if bm < ca || am < cb {
        return no(format!("a side brings less than the counter margin the other asks (the long asks {ca} and is offered {bm}; the short asks {cb} and is offered {am})"));
    }
    // S4: no side is held to more than it keeps.
    if short.counter_margin.max(mmr) > long.margin_cap.max(mmr) || long.counter_margin.max(mmr) > short.margin_cap.max(mmr) {
        return no("an order would be held to more counter margin than its owner accepts (its margin cap)");
    }
    let position = Bilateral {
        t: tpl.t,
        legs: vec![tpl.leg(n, x)],
        a_key: long.owner,
        b_key: short.owner,
        a_margin: am,
        b_margin: bm,
        cooldown: 0,
        dispute_period: tpl.dispute_period,
        bond_bps: tpl.bond_bps,
        a_counter_margin: ca,
        b_counter_margin: cb,
        birth,
        count: 1 + if long.marked() && short.marked() { MARK } else { 0 } + if fee.is_some() { FEE_FLAG * MARK } else { 0 },
        a_cooldown: 0,
        b_cooldown: 0,
        fees: fee.map(|f| vec![Some(f)]).unwrap_or_default(),
    };
    position.check()?;
    Ok(BilateralMatched { position, tips: lf + sf, long: lrest, short: srest })
}

impl BilateralMatched {
    /// The match as the script writes it where its two orders, of the seeds `seeds` (the long's, the short's), landed at
    /// `landed`: each side's birth (`side_birth`), carried as its seed by what rests of its order. For a match the
    /// model made with its landings not known (`bilateral_match`); nothing else is moved.
    pub fn born(mut self, seeds: [Seed; 2], landed: [i64; 2]) -> BilateralMatched {
        let b = [side_birth(&seeds[0], landed[0]), side_birth(&seeds[1], landed[1])];
        self.position.birth = b;
        let seeded = |r: BilateralRest, seed: Seed| match r {
            BilateralRest::Order(o, v) => BilateralRest::Order(BilateralOrder { seed, ..o }, v),
            r => r,
        };
        self.long = seeded(self.long, b[0]);
        self.short = seeded(self.short, b[1]);
        self
    }
}

/// `KpfOrderMatch`'s `g`: 1 where the long order carries the mark, 2 where the short does, 3 where both do.
pub fn marks_of(long: &BilateralOrder, short: &BilateralOrder) -> i64 {
    long.marked() as i64 + 2 * short.marked() as i64
}

// ---------------------------------------------------------------- the objects, as a tool keeps them

/// A bilateral object, as a file holds its state (the chain holds its hash).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BilateralObj {
    Order(BilateralOrder),
    Position(Bilateral),
    /// An anchor of a bilateral registry (step 2, 1.1).
    Anchor,
    /// A statement on a bilateral position (step 2): the position as the statement binds it (the stater's time
    /// written), the statement, and what it says.
    Statement { on: Bilateral, st: Statement, said: Vec<u8> },
    /// Such a statement, one point of it disputed (`KpfStmtDisputePoint`).
    Pointed { on: Bilateral, q: Pointed, said: Vec<u8> },
    /// The note of an offered side (step 3: docs/DESIGN-STEP3-OFFERED.md 2.1, `KpfOfferPlaceBilateral`).
    Offer(BilateralOffer),
    /// An object of a reserve on either side (docs/DESIGN-RESERVE-EITHER-SIDE.md, section 9): its reserves, orders of
    /// tag 32, positions of 249 bytes, statements on them and notes of kind 33.
    Either(crate::either::EitherObj),
    /// A statement of no price on a position of any family of the live forms (docs/DESIGN-SILENCE.md, "As built").
    NoPrice(crate::no_price::NoPriceObj),
    /// A statement that stands again, frozen by `KpfStmtHold` (docs/DESIGN-STAKE-CAP.md 5.2): the statement object it
    /// holds (a `Statement` of either form), the key F goes back to at a void, and F.
    Frozen { of: Box<BilateralObj>, back: [u8; 32], f: i64 },
}

/// The tag of a frozen statement's file (`BilateralObj::Frozen`): the hold's own tag, `hold::HOLD_TAG`.
pub const FROZEN_OBJ_TAG: u8 = 41;

/// A position's bytes in a file: its 90 bytes of terms, a count of legs, 111 bytes a leg (129 with a holding fee:
/// its two pushes of 8 bytes follow, where the next leg or the 183 bytes begin with a push of 32), the 183 bytes.
fn position_bytes(a: &Bilateral) -> Vec<u8> {
    [a.terms(), vec![a.legs.len() as u8], (0..a.legs.len()).flat_map(|i| a.leg_bytes_at(i)).collect(), a.moving()].concat()
}

/// A position read from the front of `rest`, and how many bytes it took.
fn position_read(rest: &[u8]) -> Result<(Bilateral, usize)> {
    position_read_with(rest, false)
}

fn position_read_with(rest: &[u8], count_free: bool) -> Result<(Bilateral, usize)> {
    let bad = |why: &str| Error::Decode(format!("not the state of a bilateral object: {why}"));
    if rest.len() < 91 {
        return Err(bad("a position's length"));
    }
    let k = rest[90] as usize;
    let (mut legs, mut fees, mut at) = (vec![], vec![], 91);
    for _ in 0..k {
        let l = rest.get(at..at + 111).and_then(crate::thin::leg_read).ok_or_else(|| bad("a leg"))?;
        at += 111;
        // (A leg with a holding fee: the next byte is a push of 8, where a leg or the moving part begins with one of 32.)
        let f = if rest.get(at) == Some(&0x08) {
            let b = rest.get(at..at + 18).ok_or_else(|| bad("a leg's holding fee"))?;
            if b[9] != 0x08 {
                return Err(bad("a leg's holding fee"));
            }
            at += 18;
            Some(HoldingFee { fee: int8(&b[1..9]), from: int8(&b[10..18]) })
        } else {
            None
        };
        legs.push(l);
        fees.push(f);
    }
    let end = at + BILATERAL_MOVING_LEN;
    if rest.len() < end {
        return Err(bad("a position's length"));
    }
    Ok((Bilateral::from_parts_with(&rest[..90], legs, fees, &rest[at..end], count_free)?, end))
}

impl BilateralObj {
    pub fn hash(&self) -> [u8; 32] {
        match self {
            BilateralObj::Order(o) => o.hash(),
            BilateralObj::Position(a) => a.hash(),
            BilateralObj::Anchor => anchor_bilateral_hash(),
            BilateralObj::Statement { st, .. } => st.hash(),
            BilateralObj::Pointed { q, .. } => q.hash(),
            BilateralObj::Offer(o) => o.hash(),
            BilateralObj::Either(o) => o.hash(),
            BilateralObj::NoPrice(o) => o.hash(),
            BilateralObj::Frozen { .. } => self.frozen().map(|f| f.hash()).unwrap_or([0; 32]),
        }
    }

    /// The statement a statement object holds, of either form (a 183 or a 249 position's).
    pub fn stated(&self) -> Option<&Statement> {
        match self {
            BilateralObj::Statement { st, .. } => Some(st),
            BilateralObj::Either(crate::either::EitherObj::Statement { st, .. }) => Some(st),
            _ => None,
        }
    }

    /// A frozen statement's hold (`hold::Frozen`), of the statement its object holds.
    pub fn frozen(&self) -> Option<crate::hold::Frozen> {
        match self {
            BilateralObj::Frozen { of, back, f } => of.stated().map(|st| crate::hold::Frozen { st: *st, back: *back, f: *f }),
            _ => None,
        }
    }

    pub fn kind(&self) -> &'static str {
        match self {
            BilateralObj::Order(_) => "bilateral order",
            BilateralObj::Position(_) => "bilateral position",
            BilateralObj::Anchor => "bilateral anchor",
            BilateralObj::Statement { .. } => "bilateral statement",
            BilateralObj::Pointed { .. } => "disputed bilateral statement",
            BilateralObj::Offer(_) => "offered side",
            BilateralObj::Either(o) => o.kind(),
            BilateralObj::NoPrice(_) => "statement of no price",
            BilateralObj::Frozen { .. } => "frozen statement",
        }
    }

    /// Kind 26 an order of a side in the position (its terms' hash, the owner's key, ten pushed numbers, the fee the
    /// last; an order of a library written before 8 December 2026 has nine and is refused); kind 27 a position (its 90
    /// bytes of terms, a count of legs, 111 bytes a leg or 129 with a holding fee, the 183 bytes); kind 28 a bilateral
    /// anchor (nothing more);
    /// kind 29 a statement (the position as it binds it, the statement, what it says); kind 30 a statement disputed
    /// at a point (the same, with the disputer's key and the point before what it says); kind 31 the note of an
    /// offered side (its hash `h`, the leaver's key, the key it names, five pushed numbers: the side, the base, the price,
    /// the gift and the expiry).
    pub fn encode(&self) -> Vec<u8> {
        match self {
            BilateralObj::Order(o) => [vec![26], o.tpl.to_vec(), o.owner.to_vec(), o.numbers()].concat(),
            BilateralObj::Position(a) => [vec![27], position_bytes(a)].concat(),
            BilateralObj::Anchor => vec![ANCHOR_BILATERAL_TAG as u8],
            BilateralObj::Statement { on, st, said } => [vec![29], position_bytes(on), stated_bytes(st), said.clone()].concat(),
            BilateralObj::Pointed { on, q, said } => [vec![30], position_bytes(on), stated_bytes(&q.st), q.disputer.to_vec(), sm8(q.point).to_vec(), said.clone()].concat(),
            BilateralObj::Offer(o) => [vec![OFFER_TAG as u8], o.h.to_vec(), o.key.to_vec(), o.to.to_vec(), [o.side, o.base, o.price, o.gift, o.expiry].iter().flat_map(|v| i9(*v)).collect()].concat(),
            BilateralObj::Either(o) => o.encode(),
            BilateralObj::NoPrice(o) => o.encode(),
            BilateralObj::Frozen { of, back, f } => [vec![FROZEN_OBJ_TAG], back.to_vec(), sm8(*f).to_vec(), of.encode()].concat(),
        }
    }

    pub fn decode(b: &[u8]) -> Result<BilateralObj> {
        let bad = |why: &str| Error::Decode(format!("not the state of a bilateral object: {why}"));
        let (kind, rest) = b.split_first().ok_or_else(|| bad("empty"))?;
        match kind {
            26 => {
                if rest.len() == 64 + 81 {
                    return Err(bad("an order of a library written before 8 December 2026 (nine numbers, no fee: of tag 26): this build sends nothing for it; it is cancelled with the tool of its build (docs/DESIGN-ONE-BOOK.md, 9)"));
                }
                if rest.len() == 64 + 90 {
                    return Err(bad(ORDER_TEN_NUMBERS));
                }
                if rest.len() == 64 + 99 {
                    return Err(bad(ORDER_ELEVEN_NUMBERS));
                }
                if rest.len() != 64 + 108 || (0..12).any(|i| rest[64 + 9 * i] != 0x08) {
                    return Err(bad("an order's length"));
                }
                let v = |i: usize| int8(&rest[64 + 9 * i + 1..64 + 9 * i + 9]);
                let o = BilateralOrder { tpl: rest[..32].try_into().expect("32"), owner: rest[32..64].try_into().expect("32"), direction: v(0), left: v(1), price: v(2), margin: v(3), tip: v(4), counter_margin: v(5), margin_cap: v(6), min_fill: v(7), expiry: v(8), fee: v(9), first: v(10), seed: rest[64 + 100..64 + 108].try_into().expect("8") };
                o.check()?;
                Ok(BilateralObj::Order(o))
            }
            27 => {
                let (a, end) = position_read(rest)?;
                if end != rest.len() {
                    return Err(bad("a position's length"));
                }
                Ok(BilateralObj::Position(a))
            }
            28 if rest.is_empty() => Ok(BilateralObj::Anchor),
            31 => {
                if rest.len() != 96 + 45 || (0..5).any(|i| rest[96 + 9 * i] != 0x08) {
                    return Err(bad("an offered side's length"));
                }
                let v = |i: usize| int8(&rest[96 + 9 * i + 1..96 + 9 * i + 9]);
                let o = BilateralOffer { h: rest[..32].try_into().expect("32"), key: rest[32..64].try_into().expect("32"), to: rest[64..96].try_into().expect("32"), side: v(0), base: v(1), price: v(2), gift: v(3), expiry: v(4) };
                o.check()?;
                Ok(BilateralObj::Offer(o))
            }
            29 | 30 => {
                let (on, at) = position_read(rest)?;
                let (st, n) = stated_read(&rest[at..]).filter(|(st, _)| !st.outs.is_mark()).ok_or_else(|| bad("a statement (a mark's flag 3 is of the 249 form alone)"))?;
                let mut at = at + n;
                let q = if *kind == 30 {
                    if rest.len() < at + 40 {
                        return Err(bad("a disputed point"));
                    }
                    let q = Pointed { st, disputer: rest[at..at + 32].try_into().expect("32"), point: int8(&rest[at + 32..at + 40]) };
                    at += 40;
                    Some(q)
                } else {
                    None
                };
                let said = rest[at..].to_vec();
                if st.position != on.hash() || st.arg != blake2b(&said) || PosWithdraw::read(&said).is_none() {
                    return Err(bad("the statement is not of the position and the words its file gives"));
                }
                Ok(match q {
                    Some(q) => BilateralObj::Pointed { on, q, said },
                    None => BilateralObj::Statement { on, st, said },
                })
            }
            t if *t == crate::either::EITHER_OBJ_TAG => Ok(BilateralObj::Either(crate::either::EitherObj::decode(rest)?)),
            t if *t == crate::no_price::NO_PRICE_OBJ_TAG => Ok(BilateralObj::NoPrice(crate::no_price::NoPriceObj::decode(rest)?)),
            t if *t == FROZEN_OBJ_TAG => {
                if rest.len() < 40 {
                    return Err(bad("a frozen statement's key and F"));
                }
                let of = BilateralObj::decode(&rest[40..])?;
                if of.stated().is_none_or(|st| !st.stands_again()) {
                    return Err(bad("a frozen statement holds a statement that stands again"));
                }
                Ok(BilateralObj::Frozen { of: Box::new(of), back: rest[..32].try_into().expect("32"), f: int8(&rest[32..40]) })
            }
            _ => Err(bad("unknown kind")),
        }
    }

    /// The state of a position read for a close by both alone (review T32-7): as `decode`, but a position whose
    /// count of legs is not its chain's is taken. Only a lie nobody disputed writes one (its stater's time odd); every
    /// statement on it is answered wrong, and no merge by nobody and no net takes it, so a close by both ends it.
    /// Every other reader of a file refuses it (`decode`).
    pub fn decode_to_close(b: &[u8]) -> Result<Bilateral> {
        let bad = |why: &str| Error::Decode(format!("not the state of a bilateral position: {why}"));
        match b.split_first() {
            Some((27, rest)) => {
                let (a, end) = position_read_with(rest, true)?;
                if end != rest.len() {
                    return Err(bad("a position's length"));
                }
                Ok(a)
            }
            _ => Err(bad("not of kind 27")),
        }
    }
}

// ================================================================ step 2: statements, a hand-over, a registry of its own
//
// docs/DESIGN-BILATERAL-STEP2.md; its section 10 (U1 to U6) holds over the sections above it: no liquidation over a
// statement (no `KpfTOver2`); a withdrawal below the least payment is refused; a side's time is written when it states,
// into the position the statement binds, and every end restores that position; a liquidation (kind 3) is stated by the OTHER
// side's key alone and is held to that side's time; kinds 3 and 4 take a first flag of 1 and the entries sum to no
// more than the position holds; a side's due below the least is added to the other side's entry. Its section 13 (review
// T29's findings corrected): the bond is of twice the lesser margin, not of the pot; a withdrawal's outputs are held when
// stated to those its end holds it to; a hand-over waits for the side cooldown, not the position cooldown.

pub use crate::thin::{PosWithdraw, Out, Outs, Pointed, Row, Statement, KIND_POSITION_CLOSE, KIND_POSITION_LIQUIDATE, KIND_POSITION_WITHDRAW};

/// The tag of an anchor of a bilateral registry (1.1): its state is `blake2b(i9(28))`, which only `KpfOrderPlace` spends.
pub const ANCHOR_BILATERAL_TAG: i64 = 28;
/// The least bond of a statement on a bilateral position (2.5): a note's least, so that half of it is a payment.
pub const BILATERAL_BOND_MIN: i64 = NOTE_MIN;

/// The state of an anchor of a bilateral registry.
pub fn anchor_bilateral_hash() -> [u8; 32] {
    blake2b(&i9(ANCHOR_BILATERAL_TAG))
}

/// The bond of a statement on a bilateral position (reviews T29-1, T29-7 and T29-12): twice the lesser margin, and no
/// less than twice the counter margin the other side asked of the stater (`stater_counter_margin`), at the bond rate, rounded down,
/// and a note's least at the least (`KpfBiState`). A dispute posts the same (`KpfStmtDisputePoint`). What a side adds to its
/// own margin moves no bond, so that neither side is asked more than twice the rate of its own margin, the least
/// aside; a stater posts twice the rate of what it agreed to bring at least, and a disputer twice the rate of its own
/// ask at the most. A net scales the counter margins down (docs/DESIGN-STEP2-LEGS.md 3.3, the review's L2). `None` where
/// the script's arithmetic overflows (a state no script writes).
pub fn bilateral_bond_of(a_margin: i64, b_margin: i64, stater_counter_margin: i64, bond_bps: i64) -> Option<i64> {
    let l = a_margin.min(b_margin).max(stater_counter_margin).checked_mul(2)?;
    let hi = (l / BPS).checked_mul(bond_bps)?;
    let lo = (l % BPS).checked_mul(bond_bps)? / BPS;
    Some(hi.checked_add(lo)?.max(BILATERAL_BOND_MIN))
}

/// `bilateral_bond_of`, or `i64::MAX` where it overflows (no such statement is stated).
pub fn two_bond(a_margin: i64, b_margin: i64, stater_counter_margin: i64, bond_bps: i64) -> i64 {
    bilateral_bond_of(a_margin, b_margin, stater_counter_margin, bond_bps).unwrap_or(i64::MAX)
}

// ---------------------------------------------------------------- a part (docs/DESIGN-LAYOUT-W3.md, 3.1)

/// Above this a part's scaling first divides (`cut_scaled`): 2^31, so that no product of the scripts' passes 64 bits.
pub const CUT_SPLIT: i64 = 1 << 31;

/// A counter margin `c` after a part that leaves `n - u` of `n` (docs/DESIGN-LAYOUT-W3.md, 3.1: of the notional, `n` the
/// position's notional N at the stated prices, the last row's, and `u` the piece's notional w), as `KpfBiState` and
/// `KpfBiAnswerWithdraw` scale it: to `(n - u) / n` of it rounded up, toward the side that asked it. Exact below 2^31;
/// above, `n` and `n - u` are first divided by `k = n / 2^31 + 1`, `n` rounded down and `n - u` up and held to no more
/// than `n`'s, so that it is never below `(n - u) / n` of `c` nor above `c`. For `0 < u < n`.
/// Where the scripts' arithmetic fails on what was said (a notional of nothing, a piece past 64 bits: review IR24-1),
/// `c` as it is: whoever asks of such numbers refuses them (`cut_scaled_checked`) or finds the script failing first
/// (`Bilateral::withdraw_end_fails`).
pub fn cut_scaled(c: i64, n: i64, u: i64) -> i64 {
    cut_scaled_checked(c, n, u).unwrap_or(c)
}

/// `cut_scaled` as the scripts compute it, `None` where they fail on it (`engine`).
pub fn cut_scaled_checked(c: i64, n: i64, u: i64) -> Option<i64> {
    let (nk, mk) = engine::split(n, u)?;
    engine::scaled_up(c, nk, mk)
}

/// What a part that leaves `n - u` of `n` (of the notional: `cut_scaled`) pays the side that did not part, its margin `m`
/// in the position (docs/DESIGN-PORTS-LIVE.md, "As built, the corrections of review IR19", IR19-2): its margin on the cut,
/// `m - cut_scaled(m, n, u)` (it keeps the margin it had a unit of what stays, rounded up toward it), to its key at the
/// apply where that is a payment (`PAY_MIN`), else nothing (it stays in its margin). So the bond of the stater's next
/// statement, which the part scaled, stakes against the margin it did before the part, and nothing of the side's own is
/// stated.
pub fn part_paid(m: i64, n: i64, u: i64) -> i64 {
    part_paid_within(m, n, u, i64::MAX)
}

/// `part_paid` no more than `room`: on the 183 form, what the position's margins hold after the part less a note's least
/// (`KpfBiState` holds the position as it goes on to `NOTE_MIN` at the least).
pub fn part_paid_within(m: i64, n: i64, u: i64, room: i64) -> i64 {
    // (A piece of all the notional, a leg out whose other legs are worth nothing at their prices, scales the margin to
    // nothing, as the scripts compute it.)
    if m <= 0 || u <= 0 || u > n || n <= 0 {
        return 0;
    }
    let f = (m - cut_scaled(m, n, u)).min(room);
    if f >= PAY_MIN {
        f
    } else {
        0
    }
}

/// The least a part's piece is (review IR19-3), as the least a mark of the 249 form settles (`either::SETTLE_LEAST`), of
/// the piece: the tolerance's share of the position's notional, `w` at least `N g / 10,000`, and worth 0.2 KAS at the
/// price stated, rounded down. `KpfBiState` and `KpfBiStateBehind` refuse a part below it.
pub const PART_LEAST: i64 = 20_000_000;

/// Why a part whose piece is worth `w` at its row's price, of a position whose notional is `n` at the stated prices (the
/// last row's), is below the least under the tolerance `g_bps` (`None`: it is not). A product past 64 bits refuses, as
/// the scripts' does.
pub fn part_least_refusal_w(w: i64, n: i64, g_bps: i64) -> Option<&'static str> {
    match (w.checked_mul(BPS), n.checked_mul(g_bps)) {
        (Some(a), Some(b)) if a >= b => {}
        _ => return Some("a part cuts at least the tolerance's share of the position's notional (w at least N g / 10,000: review IR19-3)"),
    }
    if w < PART_LEAST {
        return Some("a part cuts a piece worth at least 0.2 KAS at the price it states (review IR19-3)");
    }
    None
}

/// Why a cut whose piece is worth `w` is refused of a notional said `n` (review A24H-3, decision 432): a piece above it
/// would pay the other side more than its margin and leave that margin below nothing.
pub fn piece_over_refusal(w: i64, n: i64) -> Option<&'static str> {
    (n <= 0 || w > n).then_some("a cut's piece is worth no more than the notional the last row says, which is above nothing (review A24H-3)")
}

/// `part_least_refusal_w` of a position of one leg `l` cut by `u` at the price `x` (the notional the leg's at `x`).
pub fn part_least_refusal(l: &XLeg, u: i64, x: i64, g_bps: i64) -> Option<&'static str> {
    if l.scale <= 0 || x <= 0 {
        return Some("a part cuts a piece worth at least 0.2 KAS at the price it states (review IR19-3)");
    }
    part_least_refusal_w(worth(u, x, l.scale), worth(l.size, x, l.scale), g_bps)
}

/// `KpfBiAnswerWithdraw`'s measures of a side by the last row (`Bilateral::withdraw_lines`, review IR26-1): A's margin
/// and gain, the side's due, what A's margin and gain leave the other side (`cut`), what the side keeps whole as its
/// line counts it (`sx`), its line, and its notional.
#[derive(Clone, Copy, Debug)]
struct WithdrawLines {
    am: i64,
    due: i64,
    cut: i64,
    sx: i64,
    line: i64,
    worth: i64,
}

/// `KpfBiAnswerClose`'s measures of the side an end is of by the last row (`Bilateral::close_lines`, review IR26-1): the
/// pot, A's and B's dues once what the pot cannot pay A (`owed`, only where A's margin and gain pass it) and what A's
/// margin cannot pay B (`lack`, only where they are below nothing) are set aside, the side's due, its notional and what
/// it keeps whole less that, the other side's, and the two lines at the maintenance less the tolerance.
#[derive(Clone, Copy, Debug)]
struct CloseLines {
    pot: i64,
    am: i64,
    bm: i64,
    mine: i64,
    ws: i64,
    es: i64,
    lo: i64,
    lo2: i64,
}

/// What a withdrawal cuts (docs/DESIGN-LAYOUT-W3.md, 3.1): where it names no leg (`skip` 0), `said`'s 91..99 is the cut
/// leg's scale, 100..108 the leg k (1 to the rows) and 108..116 the cut u. A part's `PosWithdraw` carries them as the
/// leaving leg's head and units with no market (`leave = Some((Head { scale, price_max: k, .. }, u))`), so that `said`
/// and `read` keep them.
impl PosWithdraw {
    /// The cut u (0: none).
    pub fn cut(&self) -> i64 {
        if self.skip != 0 {
            return 0;
        }
        self.leave.map(|(_, u)| u).unwrap_or(0)
    }

    /// The leg k the withdrawal cuts, 1 to the rows (0: none).
    pub fn cut_k(&self) -> i64 {
        if self.skip != 0 {
            return 0;
        }
        self.leave.map(|(h, _)| h.price_max).unwrap_or(0)
    }

    /// The scale it says of the cut leg.
    pub fn cut_scale(&self) -> i64 {
        if self.skip != 0 {
            return 0;
        }
        self.leave.map(|(h, _)| h.scale).unwrap_or(0)
    }

    /// What row `i` (from 0) of the trace is shown of the cut, as the row answers read it: the scale said and the cut,
    /// where the withdrawal names no leg and its leg k is that row's.
    pub fn cut_at(&self, i: usize) -> Option<(i64, i64)> {
        (self.skip == 0 && self.leave.is_some() && self.cut_k() == i as i64 + 1).then(|| (self.cut_scale(), self.cut()))
    }

    /// A withdrawal of `amount` by `side` with these rows that cuts leg `k` (its scale `sc`) by `u` (0: none).
    pub fn of_cut(side: i64, amount: i64, rows: Vec<Row>, k: i64, sc: i64, u: i64) -> PosWithdraw {
        let head = crate::reserve::Head { market: [0; 32], committee: [0; 32], scale: sc, price_max: k };
        PosWithdraw { side, amount, rows, skip: 0, leave: (u != 0).then_some((head, u)) }
    }

    /// The piece a cut is worth at its row's price, with its scale said (0: none, or a row not there, or a piece whose
    /// numbers pass 64 bits: `cut_worth_checked`).
    pub fn cut_worth(&self) -> i64 {
        self.cut_worth_checked().unwrap_or(0)
    }

    /// `cut_worth`, `None` where its numbers, which the stater wrote, pass 64 bits (review IR24-1).
    pub fn cut_worth_checked(&self) -> Option<i64> {
        let (k, u, sc) = (self.cut_k(), self.cut(), self.cut_scale());
        if u == 0 || k < 1 || sc <= 0 {
            return Some(0);
        }
        self.rows.get(k as usize - 1).map(|r| worth_checked(u, r.a, sc)).unwrap_or(Some(0))
    }

    /// The leg a withdrawal (kind 2) takes out whole (docs/DESIGN-LEG-OUT.md, 2 and 3): the leg k its 16..24 names, of a
    /// position of two legs or more, its head at 24..108 and side B's units in it at 108..116 (0: none). Of a liquidation
    /// or a close, 16..24 is the leg that closes, not a leg out: only kind 2 reads it so.
    pub fn leg_out(&self) -> i64 {
        self.skip.max(0)
    }

    /// A leg out's piece, all of the leg's units: the size of the units said (0: none).
    pub fn out_units(&self) -> i64 {
        if self.skip <= 0 {
            return 0;
        }
        self.leave.map(|(_, u)| u.saturating_abs()).unwrap_or(0)
    }

    /// What a withdrawal (kind 2) takes of leg k: of a part its k, the cut and the scale said; of a leg out (16..24 names
    /// a leg) that leg, its units and its head's scale. (0, 0, 0): neither.
    pub fn piece(&self) -> (i64, i64, i64) {
        if self.skip > 0 {
            return (self.skip, self.out_units(), self.leave.map(|(h, _)| h.scale).unwrap_or(0));
        }
        (self.cut_k(), self.cut(), self.cut_scale())
    }

    /// The piece's notional at its row's price (`piece`; 0: none, or a row not there, or a piece whose numbers pass 64
    /// bits: `piece_worth_checked`).
    pub fn piece_worth(&self) -> i64 {
        self.piece_worth_checked().unwrap_or(0)
    }

    /// `piece_worth`, `None` where its numbers, which the stater wrote, pass 64 bits (review IR24-1).
    pub fn piece_worth_checked(&self) -> Option<i64> {
        let (k, u, sc) = self.piece();
        if u == 0 || k < 1 || sc <= 0 {
            return Some(0);
        }
        self.rows.get(k as usize - 1).map(|r| worth_checked(u, r.a, sc)).unwrap_or(Some(0))
    }

    /// A leg out (docs/DESIGN-LEG-OUT.md, 3): the withdrawal of `amount` by `side` with these rows that takes leg `k`, `l`,
    /// out whole, said by its head and side B's units in it.
    pub fn of_leg_out(side: i64, amount: i64, rows: Vec<Row>, k: i64, l: &XLeg) -> PosWithdraw {
        PosWithdraw { side, amount, rows, skip: k, leave: Some((crate::reserve::Head::of(l), crate::reserve::units_of(l))) }
    }
}

/// The outputs `KpfBiState` holds a withdrawal (kind 2) to when it is stated (review T29-6), as its end holds them
/// (`KpfBiAnswerWithdraw`): the position `a` as a statement of `t0` by `stater_key` binds it, its legs at the prices of
/// the rows (the root the last row's second chain), A's gain moved to A's margin, the amount said out of the side's
/// margin, holding `held` less the amount; then the amount to `stater_key`. The other side's time is as it was
/// (docs/DESIGN-LAYOUT-W3.md, 4.1: EXIT-ONE's (D) retired). `None` where `said` has no row, a margin would fall below
/// zero, the cut names no row, or the arithmetic overflows: each refused when stated. A withdrawal nobody disputes so lies
/// of its amount and its rows alone, and writes no state under the registry but this position's.
///
/// A part (docs/DESIGN-LAYOUT-W3.md, 3.1; `said`'s 108..116 the cut u of the leg k at 100..108): both counter margins
/// scaled to `(N - w) / N` (`cut_scaled`), N the last row's notional and w the piece at row k's price, the other side's
/// margin scaled the same and the rest to its key, and no entry for the amount where it is nothing.
pub fn take_outs_of(a: &Bilateral, side: i64, t0: i64, said: &[u8], stater_key: &[u8; 32], held: i64) -> Option<Vec<u8>> {
    if said.len() < 116 + 112 {
        return None;
    }
    let tk = PosWithdraw::read(said)?;
    let row = tk.rows.last()?;
    // (A leg out, docs/DESIGN-LEG-OUT.md 2: the piece is leg k whole, one of the count's legs (review IR23-1), and the
    // count of the position after one less.)
    let (k, u, sc) = tk.piece();
    if tk.skip < 0 || (tk.skip > 0 && (a.legs_n() < 2 || tk.skip > a.legs_n() || u == 0)) {
        return None;
    }
    let (gain, amount) = (row.gain, tk.amount);
    let mut am = a.a_margin.checked_add(gain)?;
    let mut bm = a.b_margin.checked_sub(gain)?;
    if side == SIDE_A {
        am = am.checked_sub(amount)?;
    } else {
        bm = bm.checked_sub(amount)?;
    }
    if am < 0 || bm < 0 {
        return None;
    }
    let mut b = Bilateral { a_margin: am, b_margin: bm, ..a.bound_by(KIND_POSITION_WITHDRAW, side, t0, stater_key) };
    let other = 3 - side;
    let mut paid = 0;
    if tk.skip > 0 {
        b.count -= 1;
    }
    if u != 0 {
        let n = row.wa;
        if k < 1 || k as usize > tk.rows.len() || sc <= 0 || n <= 0 {
            return None;
        }
        // (Review IR24-1: a scale said beyond a leg's or a cut below nothing is refused, and so is a piece past 64 bits.)
        if !(1..=SCALE_MAX).contains(&sc) || u <= 0 {
            return None;
        }
        let w = tk.piece_worth_checked()?;
        b.a_counter_margin = cut_scaled_checked(a.a_counter_margin, n, w)?;
        b.b_counter_margin = cut_scaled_checked(a.b_counter_margin, n, w)?;
        // (Review IR19-2: the other side's margin on the cut, paid to its key, the last entry.)
        paid = part_paid_within(b.margin_of(other), n, w, b.a_margin + b.b_margin - NOTE_MIN);
    }
    if other == SIDE_A {
        b.a_margin -= paid;
    } else {
        b.b_margin -= paid;
    }
    let next = blake2b(&[p33(&blake2b(&[a.terms(), p33(&row.h)].concat())), b.moving()].concat());
    let pay = if amount == 0 { vec![] } else { [vec![1u8], stater_key.to_vec(), sm8(amount).to_vec()].concat() };
    let pay_other = if paid == 0 { vec![] } else { [vec![1u8], a.key_of(other)?.to_vec(), sm8(paid).to_vec()].concat() };
    Some([vec![0u8], next.to_vec(), sm8(held.checked_sub(amount)?.checked_sub(paid)?).to_vec(), pay, pay_other].concat())
}

// ---------------------------------------------------------------- a step (docs/DESIGN-LAYOUT-W3.md, 2)

/// The least fee of a step on the 183 form (docs/DESIGN-LAYOUT-W3.md, 2.1 and 2.6): the measured cost of a step,
/// 0.0196 KAS (`KpfBiAnswerWithdraw.FEE_MIN`, `KpfBiAnswerClose.FEE_MIN`).
pub const STEP_FEE_MIN: i64 = 1_960_000;

/// `floor(w rate / BPS)`, as the scripts round a fee.
pub fn rate_down(w: i64, rate: i64) -> i64 {
    (w / BPS) * rate + ((w % BPS) * rate) / BPS
}

/// A step's fee of a piece worth `w` (docs/DESIGN-LAYOUT-W3.md, 2.1): its liquidation rate rounded down, `fee_min` at the
/// least and the whole liquidation's fee (of `wk`, the greater of the two sides' notionals in the last row) at the most.
pub fn step_fee(w: i64, wk: i64, liq_bps: i64, fee_min: i64) -> i64 {
    rate_down(w, liq_bps).max(fee_min).min(rate_down(wk, liq_bps))
}

/// Whether a side due `due`, its notional `ws` and what it keeps whole `e` counted as its line counts them, stands at
/// its floor on what stays after a step whose piece is `w` and its fee (`step_fee`): the maintenance and the tolerance of
/// `ws - w`, rounded up, with `e`.
pub fn step_restores(due: i64, ws: i64, e: i64, w: i64, wk: i64, t: &XTerms, fee_min: i64) -> bool {
    due - step_fee(w, wk, t.liq_fee_bps, fee_min) >= rate_up(ws - w, t.mmr_bps + t.g_bps) + e
}

/// The least `u` in 1 to `n - 1` with `ok(u)`, where `ok(n - 1)` holds (`None` where it does not): the rule is monotone
/// in `u` but for rounding, and the `u` found holds while `u - 1` does not (or is nothing), as the answers ask.
pub fn least_of(n: i64, ok: &dyn Fn(i64) -> bool) -> Option<i64> {
    if n < 2 || !ok(n - 1) {
        return None;
    }
    let (mut lo, mut hi) = (1, n - 1);
    while lo < hi {
        let m = lo + (hi - lo) / 2;
        if ok(m) {
            hi = m;
        } else {
            lo = m + 1;
        }
    }
    Some(lo)
}

/// What a step pays its stater of its own margin `m` on the cut (`KpfBiState`'s `f`, docs/DESIGN-LAYOUT-W3.md 2.1):
/// `m - cut_scaled(m, n, w)`, no more than `room` (the position keeping a note's least); where it and the fee `fee` are
/// together below a payment, minus the fee (the fee goes into the stater's margin and its margin stays).
pub fn step_paid(m: i64, n: i64, w: i64, room: i64, fee: i64) -> i64 {
    let f = (m - cut_scaled(m, n, w)).min(room);
    if f + fee < PAY_MIN {
        -fee
    } else {
        f
    }
}

/// The time a step that stands writes at its stater's place (docs/DESIGN-LAYOUT-W3.md, 2.1): `t0`, the max delay, a
/// dispute period and one, made odd (the mark's give-back time): the stater steps again from the next grid time.
pub fn step_time(t0: i64, late: i64, dispute: i64) -> i64 {
    let w = t0 + late + dispute + 1;
    w + 1 - w % 2
}

/// The most a leg's deepest step is worth, n - 1 of its n units at its row's price, over the legs `legs` that have a
/// row (`KpfBiAnswerClose`'s and `KpfBiAnswerCloseLegsBehind`'s `wd`, nothing where no leg has two units), and the
/// first leg that has it, from 1 (0 where none). The whole's refusal tests this one step (docs/DESIGN-LAYOUT-W3.md,
/// "STEP-LEGS", SL.2).
pub fn deepest_step_at(legs: &[XLeg], rows: &[Row]) -> (i64, usize) {
    let (mut wd, mut k) = (0i64, 0usize);
    for (i, (l, r)) in legs.iter().zip(rows).take(BILATERAL_LEGS_MAX).enumerate() {
        // (In 128 bits: a price past 64 bits fails the script, and the answer is then of the row's point.)
        let (n, x, sc) = ((l.size - 1) as i128, r.a as i128, l.scale.max(1) as i128);
        let w = i64::try_from((n / sc) * x + (n % sc) * (x / sc) + ((n % sc) * (x % sc)) / sc).unwrap_or(0);
        if w > wd {
            (wd, k) = (w, i + 1);
        }
    }
    (wd, k)
}

/// Why no close says a cut (review A24A-3).
pub const CLOSE_CUTS: &str = "a close that names no leg says no cut";

/// Whether `tk`, said by a statement of `kind`, is a step: a liquidation that names no leg and cuts one.
pub fn is_step(kind: i64, tk: &PosWithdraw) -> bool {
    kind == KIND_POSITION_LIQUIDATE && tk.skip == 0 && tk.cut() != 0
}

/// The outputs `KpfBiState` holds a step to (kind 3 that names no leg and cuts leg k by u; docs/DESIGN-LAYOUT-W3.md, 2.2):
/// a part's, the amount (the fee) out of `side`'s margin, the position after with the stater's time `step_time`, and one
/// entry to the stater of the fee and its margin on the cut (`step_paid`), where together a payment. `None` where
/// `KpfBiState` refuses it.
pub fn step_outs_of(a: &Bilateral, side: i64, t0: i64, said: &[u8], stater_key: &[u8; 32], held: i64) -> Option<Vec<u8>> {
    if said.len() < 116 + 112 {
        return None;
    }
    let tk = PosWithdraw::read(said)?;
    let row = tk.rows.last()?;
    let (gain, fee, u) = (row.gain, tk.amount, tk.cut());
    let mut am = a.a_margin.checked_add(gain)?;
    let mut bm = a.b_margin.checked_sub(gain)?;
    if side == SIDE_A {
        am = am.checked_sub(fee)?;
    } else {
        bm = bm.checked_sub(fee)?;
    }
    let (k, n) = (tk.cut_k(), row.wa);
    if am < 0 || bm < 0 || u == 0 || tk.skip != 0 || k < 1 || k as usize > tk.rows.len() || tk.cut_scale() <= 0 || n <= 0 {
        return None;
    }
    let other = 3 - side;
    let mut b = Bilateral { a_margin: am, b_margin: bm, ..a.bound_by(KIND_POSITION_LIQUIDATE, side, t0, stater_key) };
    // (Review IR24-1: a scale said beyond a leg's or a cut below nothing is refused, and so is a piece past 64 bits.)
    if tk.cut_scale() > SCALE_MAX || u < 0 {
        return None;
    }
    let w = tk.cut_worth_checked()?;
    b.a_counter_margin = cut_scaled_checked(a.a_counter_margin, n, w)?;
    b.b_counter_margin = cut_scaled_checked(a.b_counter_margin, n, w)?;
    let f = step_paid(b.margin_of(other), n, w, am + bm - NOTE_MIN, fee);
    let t = step_time(t0, a.t.late_daa, a.dispute_period);
    if other == SIDE_A {
        b.a_margin -= f;
        b.a_cooldown = t;
    } else {
        b.b_margin -= f;
        b.b_cooldown = t;
    }
    let next = blake2b(&[p33(&blake2b(&[a.terms(), p33(&row.h)].concat())), b.moving()].concat());
    let fp = f + fee;
    let pay = if fp == 0 { vec![] } else { [vec![1u8], a.key_of(other)?.to_vec(), sm8(fp).to_vec()].concat() };
    Some([vec![0u8], next.to_vec(), sm8(held.checked_sub(fee)?.checked_sub(f)?).to_vec(), pay].concat())
}

/// Each side's time a match writes (docs/DESIGN-EXIT-ONE.md, 2.2 (E)): the later landing of its two orders (their inputs'
/// DAA, as the four matches read them), made even. A past time, which holds back only a statement dated before it; even,
/// as a side that never stated has it, so that merges take it; and a position born later of the same terms, legs and
/// entries has another, so that an exit note of an ended position never fits it.
pub fn match_stamp(long_landed: u64, short_landed: u64) -> i64 {
    let t = long_landed.max(short_landed) as i64;
    t + t % 2
}

/// A side's time raised by an applied withdrawal or mark of the other side at `t0` (docs/DESIGN-EXIT-ONE.md, 2.2 (D)): the
/// later of it and `t0`, its parity kept, and 2 more, so that a side's time only rises and the exit note it binds
/// never fits again.
pub fn raised_time(t: i64, t0: i64) -> i64 {
    let mut m = t.max(t0);
    if (m - t) % 2 != 0 {
        m += 1;
    }
    m.saturating_add(2)
}


/// The side that states a statement of `kind` on `side`: the side itself for a withdrawal (2) and a close (4), the
/// other side for a liquidation (3: review U2, iii).
pub fn stater_of(kind: i64, side: i64) -> i64 {
    if kind == KIND_POSITION_LIQUIDATE {
        3 - side
    } else {
        side
    }
}

/// What an end (kind 3 or 4) pays, in this order of its entries (2.7 with review U4): A's due, B's due, the fee to
/// the liquidator; each where it is `PAY_MIN` or more, a side's due below it being added to the other side's first.
/// `to_applier` is what no entry pays of the pot (whoever applies the statement has it, and what the position holds
/// beyond its pot).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BilateralEnd {
    pub pay_a: i64,
    pub pay_b: i64,
    pub fee: i64,
    pub to_applier: i64,
}

/// Why `KpfBiState` refuses a statement (`None`: it takes it, its stater's signature aside).
pub fn change_refusal(a: &Bilateral, kind: i64, t0: i64, said: &[u8], outs: &[u8], stater_key: &[u8; 32], held: i64) -> Option<&'static str> {
    change_refusal_with(a, kind, t0, said, outs, stater_key, held, None)
}

/// `change_refusal` of a statement that spends the side's exit note `exit` holding its fee (docs/DESIGN-EXIT-ONE.md, 2.3):
/// a close (kind 4) of that side by any key, at a price past a level by half the tolerance or at or after the note's
/// time, the side's time come and, where the stater is the other side's key, its own; the last entry the fee to the
/// stater; `held` the position's coins (the note's are counted beside them).
#[allow(clippy::too_many_arguments)]
pub fn change_refusal_with(a: &Bilateral, kind: i64, t0: i64, said: &[u8], outs: &[u8], stater_key: &[u8; 32], held: i64, exit: Option<&crate::exit::ExitNote>) -> Option<&'static str> {
    if !(KIND_POSITION_WITHDRAW..=KIND_POSITION_CLOSE).contains(&kind) {
        return Some("a statement on a bilateral position is of kind 2, 3 or 4");
    }
    if !(0..LOCK_TIME_THRESHOLD).contains(&t0) {
        return Some("a time below zero or at 500,000,000,000 and up");
    }
    if t0 % crate::thin::GRID != 0 {
        return Some("a time off the members' grid (a multiple of 100 DAA)");
    }
    if !(0..LATE_AGAIN).contains(&a.t.late_daa) {
        return Some("the max delay is out of range");
    }
    if said.len() < 116 || (said.len() - 116) % 112 != 0 || said.len() > crate::thin::SAID_MAX || said[24] != 0x20 || said[57] != 0x20 || said[90] != 0x08 || said[99] != 0x08 {
        return Some("what is said is not of the length and form of kinds 2 to 4 (a row a leg, six at the most: review IR26-5)");
    }
    let side = int8(&said[..8]);
    if side != SIDE_A && side != SIDE_B {
        return Some("the side said is not 1 or 2");
    }
    let st = stater_of(kind, side);
    if t0 < a.time_of(st).unwrap_or(i64::MAX) {
        return Some("the stater's time has not come");
    }
    match exit {
        None => {
            if a.key_of(st) != Some(*stater_key) {
                return Some("the stater is not the stater's key (the side's own for a withdrawal or a close, the other side's for a liquidation)");
            }
        }
        Some(n) => {
            // (A ticket, docs/DESIGN-LAYOUT-W3.md 4: a part of the leg it names leaving the units its fired level keeps,
            // its amount the fee; a level that keeps nothing, and the time, take that leg out (docs/DESIGN-LEG-OUT.md
            // 2.3), its amount the fee, or close the position where it has one leg.)
            if kind != KIND_POSITION_CLOSE && kind != KIND_POSITION_WITHDRAW {
                return Some("an exit note is spent by a close, a part or a leg out of its side alone");
            }
            // (Leg k, the one shown, is the one whose identity the note binds: docs/DESIGN-LAYOUT-W3.md 4.2.)
            if n.side != side || !n.on_183(a).is_some_and(|m| m.k == n.k) {
                return Some("the exit note is not of this side: its key, the terms, the side's time, the birth, its leg or its keeps");
            }
            let Some(tk) = PosWithdraw::read(said) else { return Some("what is said is no statement's") };
            let k = n.k as usize;
            let Some(row) = tk.rows.get(k.wrapping_sub(1)) else { return Some("the ticket's leg has no row") };
            if row.g != a.chain_before(k) {
                return Some("row k's chain is not opened by the chain before leg k and leg k");
            }
            let kp = if kind == KIND_POSITION_WITHDRAW {
                if tk.amount != n.fee {
                    return Some("a ticket's part or leg out has the ticket's fee for its amount");
                }
                if tk.skip != 0 {
                    if tk.skip != n.k {
                        return Some("a ticket's leg out takes the ticket's leg out");
                    }
                    0
                } else {
                    if tk.cut_k() != n.k {
                        return Some("a ticket's part cuts the ticket's leg, its amount the ticket's fee");
                    }
                    let kp = a.legs[k - 1].size - tk.cut();
                    if kp <= 0 {
                        return Some("a ticket's part leaves its leg units: all of them is the leg out");
                    }
                    kp
                }
            } else {
                if a.legs_n() != 1 {
                    return Some("a ticket closes a position of one leg alone: on several legs a level that keeps nothing, and the time, take the ticket's leg out (docs/DESIGN-LEG-OUT.md, 2.3)");
                }
                0
            };
            if !n.fires(row.a, t0, a.t.g_bps, kind, kp) {
                return Some("the exit note's trigger does not hold: row k's price is not past a level by half the tolerance with that level's keep, and its time has not come for a level that keeps nothing");
            }
            let other = 3 - side;
            if a.key_of(other) == Some(*stater_key) && t0 < a.time_of(other).unwrap_or(i64::MAX) {
                return Some("the other side's key states an exit before its own time");
            }
            if kind == KIND_POSITION_CLOSE && (outs.len() < 41 || outs[outs.len() - 41..] != [&[1u8][..], &stater_key[..], &sm8(n.fee)[..]].concat()[..]) {
                return Some("the last entry of an exit is not the note's fee to the stater");
            }
        }
    }
    // (A part, docs/DESIGN-LAYOUT-W3.md 3.1: the amount may be nothing where the cut is something, the position then the
    // one entry; else each entry, the amount's among them, is a payment. The cut names a row, its piece at least the
    // least, of the notional. A step, 2: a liquidation that names no leg and cuts one, its amount the fee, any, and no
    // piece least: its least is its end's rule.)
    // (A leg out, docs/DESIGN-LEG-OUT.md 2: a withdrawal that names leg k at 16..24 takes it out whole, of a position of
    // two legs or more; its units are B's in the leg, the piece their size, and it has no piece least.)
    let lo = if kind == KIND_POSITION_WITHDRAW { int8(&said[16..24]) } else { 0 };
    if lo < 0 {
        return Some("a withdrawal names no leg below nothing");
    }
    if lo > 0 && a.legs_n() < 2 {
        return Some("a leg out is of a position of two legs or more: the one leg of a position leaves by its close");
    }
    // (Review IR23-1: a leg beyond the count's names no leg, and would take a piece of the stater's choosing.)
    if lo > a.legs_n() {
        return Some("a leg out names one of the position's legs, 1 to its count");
    }
    // (Review A24A-3: row k's answer would read the cut of its leg.)
    if kind == KIND_POSITION_CLOSE && int8(&said[16..24]) == 0 && int8(&said[108..116]) != 0 {
        return Some(CLOSE_CUTS);
    }
    let step = kind == KIND_POSITION_LIQUIDATE && said.len() >= 228 && int8(&said[16..24]) == 0 && int8(&said[108..116]) != 0;
    if (kind == KIND_POSITION_WITHDRAW || step) && said.len() >= 228 {
        let amount = int8(&said[8..16]);
        let u = if lo > 0 { int8(&said[108..116]).saturating_abs() } else { int8(&said[108..116]) };
        if lo > 0 && u == 0 {
            return Some("a leg out says the units of its leg");
        }
        if !step && amount < PAY_MIN && (amount != 0 || u == 0) {
            return Some("a withdrawal below the least payment (a part or a leg out may withdraw nothing)");
        }
        if u != 0 {
            let Some(tk) = PosWithdraw::read(said) else { return Some("what is said is no statement's") };
            let (k, _, sc) = tk.piece();
            if k < 1 || k as usize > tk.rows.len() {
                return Some("a part or a leg out names its leg k, 1 to the rows");
            }
            // (Review IR24-1: the scale said is a leg's, 1 to `SCALE_MAX`, and the cut above nothing, so that no product of
            // the end, the piece at u - 1 among them, passes 64 bits on them.)
            if !(1..=SCALE_MAX).contains(&sc) || u <= 0 {
                return Some("a part, a leg out or a step says its leg's scale, 1 to 1,000,000,000, and cuts above nothing");
            }
            let Some(w) = tk.piece_worth_checked() else { return Some("the piece's notional at its row's price passes 64 bits") };
            let n = tk.rows.last().map(|r| r.wa).unwrap_or(0);
            if let Some(why) = piece_over_refusal(w, n) {
                return Some(why);
            }
            if let Some(why) = part_least_refusal_w(w, n, a.t.g_bps).filter(|_| !step && lo == 0) {
                return Some(why);
            }
        }
    } else if lo > 0 {
        return Some("a leg out shows its trace");
    }
    if outs.len() < 41 || outs.len() > 164 || outs.len() % 41 != 0 {
        return Some("the outputs are not one to four entries of 41 bytes");
    }
    if kind != KIND_POSITION_WITHDRAW && !step && outs[0] != 1 {
        return Some("the first entry of a liquidation or a close is not a payment (flag 1)");
    }
    let mut sum: i128 = 0;
    for (i, e) in outs.chunks(41).enumerate() {
        if i > 0 && e[0] != 1 {
            return Some("an entry after the first is not a payment");
        }
        let v = int8(&e[33..41]);
        if v < PAY_MIN {
            return Some("an entry pays below 0.1 KAS");
        }
        sum += v as i128;
    }
    if outs[0] == 0 && int8(&outs[33..41]) < NOTE_MIN {
        return Some("the position as it goes on holds less than a note's least");
    }
    if sum > held as i128 {
        return Some("the entries sum to more than the position holds");
    }
    // (The bond, twice the lesser margin at the rate: its arithmetic overflows only on margins no script writes.)
    if bilateral_bond_of(a.a_margin, a.b_margin, a.counter_margin_of(st), a.bond_bps).is_none() {
        return Some("the bond overflows");
    }
    if a.next_time(t0).is_none() {
        return Some("the stater's time written overflows");
    }
    // Review T29-6: a withdrawal's outputs are those its end holds it to, its first the position (flag 0).
    if kind == KIND_POSITION_WITHDRAW && take_outs_of(a, side, t0, said, stater_key, held).as_deref() != Some(outs) {
        return Some("a withdrawal's outputs are not the position as it goes on and the amount to the stater, as its end holds them");
    }
    if step && step_outs_of(a, side, t0, said, stater_key, held).as_deref() != Some(outs) {
        return Some("a step's outputs are not the position as it goes on and the fee with the stater's margin on the cut to the stater, as its end holds them");
    }
    None
}

impl Bilateral {
    /// The time before which `side` states nothing (at 166 or 175).
    pub fn time_of(&self, side: i64) -> Option<i64> {
        match side {
            SIDE_A => Some(self.a_cooldown),
            SIDE_B => Some(self.b_cooldown),
            _ => None,
        }
    }

    /// The time a statement of `t0` writes at its stater's place: `t0` and twice the longest a statement lives, its
    /// max delay and two dispute periods (`KpfBackedAnswerWithdrawClose`'s rule, 2.3), and one DAA more (the review's L1 of
    /// docs/DESIGN-STEP2-LEGS.md): `t0` is of the grid of 100, so the time is odd, which tells a stater's time from one
    /// a hand-over writes. It is a bound one DAA later than the rule's; the next statement's time, of the grid and no
    /// earlier than it, is the same grid time where the rule's time is off the grid and 100 DAA later where it is on it.
    pub fn next_time(&self, t0: i64) -> Option<i64> {
        self.dispute_period.checked_mul(2)?.checked_add(self.t.late_daa)?.checked_mul(2)?.checked_add(t0)?.checked_add(1)
    }

    /// The position a statement of `kind` on `side` of the time `t0` stated by `stater_key` binds
    /// (docs/DESIGN-EXIT-ONE.md, 2.3): the time of the stater written where it is a key of the position, its own side's
    /// (the other side's key stating a side's exit writes its own time); a key that is neither side's writes none.
    pub fn bound_by(&self, kind: i64, side: i64, t0: i64, stater_key: &[u8; 32]) -> Bilateral {
        let st = stater_of(kind, side);
        let who = if self.key_of(st) == Some(*stater_key) { st } else if self.key_of(3 - st) == Some(*stater_key) { 3 - st } else { return self.clone() };
        let mut b = self.clone();
        let t = self.next_time(t0).unwrap_or(i64::MAX);
        match who {
            SIDE_A => b.a_cooldown = t,
            _ => b.b_cooldown = t,
        }
        b
    }

    /// This position with both sides' times `t`, as a match writes them (`match_stamp`).
    pub fn stamped(&self, t: i64) -> Bilateral {
        Bilateral { a_cooldown: t, b_cooldown: t, ..self.clone() }
    }

    /// This position with `side`'s time raised as an applied withdrawal of the other side at `t0` raises it
    /// (docs/DESIGN-EXIT-ONE.md, 2.2 (D)): `raised_time`.
    pub fn raised(&self, side: i64, t0: i64) -> Bilateral {
        let mut b = self.clone();
        match side {
            SIDE_A => b.a_cooldown = raised_time(self.a_cooldown, t0),
            _ => b.b_cooldown = raised_time(self.b_cooldown, t0),
        }
        b
    }

    /// The time `t0` of the statement by `side` that wrote `side`'s time in this position (as the statement binds it):
    /// the time less twice the longest a statement lives and one.
    pub fn stated_t0(&self, side: i64) -> i64 {
        let life = self.dispute_period.saturating_mul(2).saturating_add(self.t.late_daa).saturating_mul(2).saturating_add(1);
        self.time_of(side).unwrap_or(0).saturating_sub(life).max(0)
    }

    /// The position a statement of `kind` on `side` of the time `t0` binds (review U2, i): this one with the
    /// stater's time written. Every end that restores the position restores this one.
    pub fn bound(&self, kind: i64, side: i64, t0: i64) -> Bilateral {
        let mut b = self.clone();
        let t = self.next_time(t0).unwrap_or(i64::MAX);
        match stater_of(kind, side) {
            SIDE_A => b.a_cooldown = t,
            _ => b.b_cooldown = t,
        }
        b
    }

    /// The position `KpfStmtVoid` writes again of `st`, a statement that binds this position (its stater's time written),
    /// landed at `landed` (docs/DESIGN-STEP3-OFFERED.md, "A statement that lands late on a bilateral position gives most
    /// of its bond back"): late, before its stater may state again, with the margin of the side that did not state raised
    /// by its quarter (`Statement::void_split_shown`, held to `MARGIN_MAX`); of a time ahead or later than that, this one.
    /// Everything else of it as it is; it holds what it held when stated and that quarter.
    pub fn voided(&self, st: &crate::thin::Statement, landed: u64) -> Bilateral {
        let shown = [p33(&self.fixed_hash()), self.moving()].concat();
        let mut x = self.clone();
        if st.void_rule(landed, true) == crate::thin::VoidRule::LateBilateral {
            if let Some((_, _, credit)) = st.void_split_shown(landed, &shown) {
                if st.stater_key == self.a_key {
                    x.b_margin += credit;
                } else {
                    x.a_margin += credit;
                }
            }
        }
        x
    }

    /// The form a statement shows (`KpfBiState`'s `form`): the terms and the root of the legs, 122 bytes.
    pub fn form(&self) -> Vec<u8> {
        [self.terms(), self.legs_root().to_vec()].concat()
    }

    /// The form a statement of `kind` saying `said` shows: `form`, whatever it says. No statement shows a leg
    /// (docs/DESIGN-LAYOUT-W3.md, 3.1).
    pub fn form_for(&self, _kind: i64, _said: &[u8]) -> Vec<u8> {
        self.form()
    }

    /// What `KpfBiAnswerWithdraw` is shown at its `root`: the root of the legs, 32 bytes, a part's as any other's.
    pub fn root_shown(&self, _tk: &PosWithdraw) -> Vec<u8> {
        self.legs_root().to_vec()
    }

    /// The trace at the prices `a` (one a leg) of a statement that leaves the leg `skip` out (0: none), of a position
    /// with no holding fee (`trace_without_at` counts a fee to a statement's time).
    pub fn trace_without(&self, a: &[i64], skip: i64) -> Vec<Row> {
        debug_assert!(!self.has_fee(), "a position with a holding fee is traced at a time: trace_without_at");
        self.trace_without_at(a, skip, 0)
    }

    /// The trace at the prices `a` of a statement of the time `t0` that leaves the leg `skip` out: a leg with a holding
    /// fee counts it to `t0` (docs/DESIGN-SWITCHES.md, B.3; `fee_row_after`).
    pub fn trace_without_at(&self, a: &[i64], skip: i64, t0: i64) -> Vec<Row> {
        self.trace_rows(a, skip, t0, 0, 0)
    }

    /// The trace of a part that cuts leg `k` by `u` at the prices `a` of `t0` (docs/DESIGN-LAYOUT-W3.md, 3.1): row k's
    /// second chain, and so every one after it, has the leg cut to `size - u` units; the sums are of the whole legs.
    pub fn trace_cut_at(&self, a: &[i64], t0: i64, k: i64, u: i64) -> Vec<Row> {
        self.trace_rows(a, 0, t0, k, u)
    }

    fn trace_rows(&self, a: &[i64], skip: i64, t0: i64, k: i64, u: i64) -> Vec<Row> {
        let mut rows: Vec<Row> = vec![];
        for (i, (l, p)) in self.legs.iter().zip(a).enumerate() {
            let before = rows.last().copied().unwrap_or(Row::ZERO);
            let cut = if k == i as i64 + 1 { u } else { 0 };
            rows.push(fee_row_after_cut(&before, l, self.fee_of(i).as_ref(), *p, skip == i as i64 + 1, cut, t0));
        }
        rows
    }

    /// The trace of a withdrawal at the prices `a`, of a position with no holding fee.
    pub fn trace(&self, a: &[i64]) -> Vec<Row> {
        self.trace_without(a, 0)
    }

    /// The trace of a withdrawal at the prices `a` stated at `t0`.
    pub fn trace_at(&self, a: &[i64], t0: i64) -> Vec<Row> {
        self.trace_without_at(a, 0, t0)
    }

    /// The position as `crate::thin::Position` reads its legs (no reserve; the counter margins where the 138 form has its asks),
    /// for the rows of a trace (`rows_wrong_point`), which read the legs and the tolerance alone.
    fn shell(&self) -> crate::thin::Position {
        crate::thin::Position {
            t: self.t,
            legs: self.legs.clone(),
            a_key: self.a_key,
            b_key: self.b_key,
            a_margin: self.a_margin,
            b_margin: self.b_margin,
            cooldown: self.cooldown,
            dispute_period: self.dispute_period,
            bond_bps: self.bond_bps,
            a_counter_margin: self.a_counter_margin,
            b_counter_margin: self.b_counter_margin,
            reserve: None,
        }
    }

    /// A withdrawal's floor of `side` by the last row (`KpfBiAnswerWithdraw`): the maintenance of the notional it is asked it of at
    /// the maintenance rate and the tolerance, rounded up, and what the options it holds were counted at; or the
    /// counter margin the other side asked of it (B's ask at 130 for A, A's at 121 for B) where that is more.
    pub fn floor(&self, side: i64, last: &Row) -> i64 {
        let (w, e) = last.asked(side);
        (rate_up(w, self.t.mmr_bps + self.t.g_bps) + e).max(if side == SIDE_A { self.b_counter_margin } else { self.a_counter_margin })
    }

    /// What `side` is due by the last row: `clamp(am + gain, 0, pot)`, B the rest.
    fn due_by(&self, side: i64, last: &Row) -> i64 {
        // (In 128 bits: a gain a stater wrote never panics here (review IR26-1); the verdicts count it as the scripts do,
        // `withdraw_lines` and `close_lines`.)
        let due_a = (self.a_margin as i128 + last.gain as i128).clamp(0, self.pot() as i128) as i64;
        if side == SIDE_A {
            due_a
        } else {
            self.pot() - due_a
        }
    }

    /// The most `side` withdraws at the prices `a`: its due less its floor (no less than nothing).
    pub fn take_max(&self, side: i64, a: &[i64]) -> i64 {
        debug_assert!(!self.has_fee(), "a position with a holding fee: take_max_at");
        self.take_max_at(side, a, 0)
    }

    /// `take_max` at a statement's time `t0` (a holding fee counted to it).
    pub fn take_max_at(&self, side: i64, a: &[i64], t0: i64) -> i64 {
        let rows = self.trace_at(a, t0);
        let Some(last) = rows.last() else { return 0 };
        (self.due_by(side, last) - self.floor(side, last).min(self.due_by(side, last))).max(0)
    }

    /// Why a part of `u` units of leg `k` is no part of this position (`None`: it is one), as row k's answer refuses it
    /// (docs/DESIGN-LAYOUT-W3.md, 3.1): k is 1 to the legs, and u 1 to the leg's size less one. Any leg, with a holding fee
    /// or without, of a position of one leg or six.
    pub fn cut_refusal(&self, k: i64, u: i64) -> Option<&'static str> {
        if k < 1 || k as usize > self.legs.len() {
            return Some("a part names its leg k, 1 to the legs");
        }
        if u <= 0 || u >= self.legs[k as usize - 1].size {
            return Some("a part cuts 1 to n - 1 units of the leg's n: all of them is a close");
        }
        None
    }

    /// The piece of a part of `u` units of leg `k` at the price `x`: its notional, rounded down (0 where it is none of
    /// this position's or passes 64 bits: `cut_piece_checked`).
    pub fn cut_piece(&self, k: i64, u: i64, x: i64) -> i64 {
        self.cut_piece_checked(k, u, x).unwrap_or(0)
    }

    /// `cut_piece` of numbers a stater wrote (review IR25-2): `None` where leg `k` is none of this position's or the
    /// piece passes 64 bits (`worth_checked`).
    pub fn cut_piece_checked(&self, k: i64, u: i64, x: i64) -> Option<i64> {
        self.legs.get((k as usize).wrapping_sub(1)).and_then(|l| worth_checked(u, x, l.scale))
    }

    /// The counter margins (A's ask at 121, B's at 130) after a part whose piece is `w` of the notional `n` (the last row's):
    /// each scaled by `cut_scaled`.
    pub fn cut_asks(&self, n: i64, w: i64) -> (i64, i64) {
        (cut_scaled(self.a_counter_margin, n, w), cut_scaled(self.b_counter_margin, n, w))
    }

    /// The floor of `side` on what stays after a part whose piece is `w` by the last row (`KpfBiAnswerWithdraw`): the
    /// maintenance and the tolerance of its notional less the piece, rounded up, with what the options it holds were
    /// counted at, or the counter margin the other side asked of it scaled (`cut_asks`) where that is more. `floor` where
    /// `w` is nothing.
    pub fn floor_cut(&self, side: i64, last: &Row, w: i64) -> i64 {
        if w == 0 {
            return self.floor(side, last);
        }
        let (ws, e) = last.asked(side);
        let (ca, cb) = self.cut_asks(last.wa, w);
        (rate_up(ws - w, self.t.mmr_bps + self.t.g_bps) + e).max(if side == SIDE_A { cb } else { ca })
    }

    /// The most `side` withdraws at the prices `a` of `t0` with a part of `u` of leg `k` (0: none): its due less its floor
    /// on what stays (no less than nothing).
    pub fn take_max_cut_at(&self, side: i64, a: &[i64], t0: i64, k: i64, u: i64) -> i64 {
        if u != 0 && self.cut_refusal(k, u).is_some() {
            return 0;
        }
        let rows = self.trace_cut_at(a, t0, k, u);
        let Some(last) = rows.last() else { return 0 };
        let w = if u != 0 { self.cut_piece(k, u, rows[k as usize - 1].a) } else { 0 };
        let due = self.due_by(side, last);
        (due - self.floor_cut(side, last, w).min(due)).max(0)
    }

    /// The position once a withdrawal `tk` stated at `t0` is applied: `took_at`, and of a part (`PosWithdraw::cut`)
    /// leg k cut and the counter margins scaled (`cut_asks`). What `statement apply`, the loop and the Indexer write of it.
    /// `None` where a margin falls below zero, the part is none of this position, or a number of it passes 64 bits (review
    /// IR25-2: they are the stater's, read from a peer's statement, and a script that computes it fails there).
    pub fn after_of(&self, tk: &PosWithdraw, t0: i64) -> Option<Bilateral> {
        if tk.skip != 0 {
            return self.took_out_at(tk.side, tk.amount, tk.skip, &tk.rows, t0);
        }
        self.took_cut_at(tk.side, tk.amount, tk.cut_k(), tk.cut(), &tk.rows, t0)
    }

    /// Why leg `k` is not one a leg out takes (docs/DESIGN-LEG-OUT.md, 2.1; `None`: it is): k is one of the legs, of a
    /// position of two legs or more (the one leg of a position leaves by its close), a futures leg (the tool's rule: an
    /// option leaves by its holder's side alone, and none is live).
    pub fn leg_out_refusal(&self, k: i64) -> Option<&'static str> {
        if self.legs.len() < 2 || self.legs_n() < 2 {
            return Some("a leg out is of a position of two legs or more: the one leg of a position leaves by its close");
        }
        let Some(l) = (k >= 1).then(|| self.legs.get(k as usize - 1)).flatten() else { return Some("a leg out names its leg k, 1 to the legs") };
        if l.dir != LONG && l.dir != SHORT {
            return Some("a leg out takes a futures leg");
        }
        None
    }

    /// The position once a leg out of leg `k` (docs/DESIGN-LEG-OUT.md, 2.1) by `side` taking out `amount` with these rows
    /// is applied: `took_at` (every leg at its row's price, the gain in A's margin, the amount out of the side's), then
    /// leg k gone with its fee, the count one less, both counter margins scaled to `(N - w) / N` rounded up (w leg k's
    /// notional at its row's price, N the last row's) and the other side's margin on the leg out paid to its key
    /// (`part_paid_within`). `None` where it is no leg out of this position or a margin falls below zero.
    pub fn took_out_at(&self, side: i64, amount: i64, k: i64, rows: &[Row], t0: i64) -> Option<Bilateral> {
        if self.leg_out_refusal(k).is_some() {
            return None;
        }
        let mut b = self.took_at(side, amount, rows, t0)?;
        let last = rows.last()?;
        let kk = k as usize - 1;
        // (Review IR25-2: the row's price is the stater's; a piece past 64 bits is none the walk follows.)
        let w = worth_checked(self.legs[kk].size, rows.get(kk)?.a, self.legs[kk].scale)?;
        let (ca, cb) = self.cut_asks(last.wa, w);
        b.legs.remove(kk);
        if !b.fees.is_empty() {
            b.fees.remove(kk);
            if b.fees.iter().all(|f| f.is_none()) {
                b.fees.clear();
            }
        }
        b.count -= 1;
        b.a_counter_margin = ca;
        b.b_counter_margin = cb;
        let paid = part_paid_within(b.margin_of(3 - side), last.wa, w, engine::sub(engine::add(b.a_margin, b.b_margin)?, NOTE_MIN)?);
        if side == SIDE_A {
            b.b_margin -= paid;
        } else {
            b.a_margin -= paid;
        }
        Some(b)
    }

    /// What a leg out of leg `k` by `side` taking out `amount` with these rows pays the other side (`part_pays` of a
    /// piece of the whole leg): nothing where it is no leg out of this position.
    pub fn out_pays(&self, side: i64, amount: i64, k: i64, rows: &[Row]) -> i64 {
        let Some(last) = rows.last().filter(|_| self.leg_out_refusal(k).is_none()) else { return 0 };
        let l = &self.legs[k as usize - 1];
        let Some(w) = rows.get(k as usize - 1).and_then(|r| worth_checked(l.size, r.a, l.scale)) else { return 0 };
        let m = if side == SIDE_A { self.b_margin.saturating_sub(last.gain) } else { self.a_margin.saturating_add(last.gain) };
        part_paid_within(m, last.wa, w, self.pot().saturating_sub(amount).saturating_sub(NOTE_MIN))
    }

    /// The most `side` takes out by its own leg out of leg `k` at the prices `a` of `t0` (docs/DESIGN-LEG-OUT.md, 4.5):
    /// what it is due less its floor on what stays (the notional less leg k's at its price); nothing where it stands below
    /// its own line (review IR16-1) or it is no leg out of this position.
    pub fn take_max_out_at(&self, side: i64, a: &[i64], t0: i64, k: i64) -> i64 {
        if self.leg_out_refusal(k).is_some() || a.len() != self.legs.len() {
            return 0;
        }
        let rows = self.trace_without_at(a, k, t0);
        let Some(last) = rows.last() else { return 0 };
        if self.below_line(side, last) {
            return 0;
        }
        let l = &self.legs[k as usize - 1];
        let w = worth(l.size, a[k as usize - 1], l.scale);
        let due = self.due_by(side, last);
        (due - self.floor_cut(side, last, w).min(due)).max(0)
    }

    /// `took_at` with a part of `u` units of leg `k` (0: none).
    pub fn took_cut_at(&self, side: i64, amount: i64, k: i64, u: i64, rows: &[Row], t0: i64) -> Option<Bilateral> {
        let mut b = self.took_at(side, amount, rows, t0)?;
        if u != 0 {
            if self.cut_refusal(k, u).is_some() {
                return None;
            }
            let last = rows.last()?;
            let w = self.cut_piece_checked(k, u, rows.get(k as usize - 1)?.a)?;
            let (ca, cb) = self.cut_asks(last.wa, w);
            b.legs[k as usize - 1].size -= u;
            b.a_counter_margin = ca;
            b.b_counter_margin = cb;
            // (Review IR19-2: the other side's margin on the cut leaves, paid to its key.)
            let paid = part_paid_within(b.margin_of(3 - side), last.wa, w, engine::sub(engine::add(b.a_margin, b.b_margin)?, NOTE_MIN)?);
            if side == SIDE_A {
                b.b_margin -= paid;
            } else {
                b.a_margin -= paid;
            }
        }
        Some(b)
    }

    /// What a part of `u` units of leg `k` by `side` taking out `amount` with these rows pays the other side
    /// (`part_paid_within` of its margin after the rows' gain, the position keeping a note's least; review IR19-2):
    /// nothing where `u` is none.
    pub fn part_pays(&self, side: i64, amount: i64, k: i64, u: i64, rows: &[Row]) -> i64 {
        let Some(last) = rows.last().filter(|_| u != 0 && self.cut_refusal(k, u).is_none()) else { return 0 };
        let Some(w) = rows.get(k as usize - 1).and_then(|r| self.cut_piece_checked(k, u, r.a)) else { return 0 };
        let m = if side == SIDE_A { self.b_margin.saturating_sub(last.gain) } else { self.a_margin.saturating_add(last.gain) };
        part_paid_within(m, last.wa, w, self.pot().saturating_sub(amount).saturating_sub(NOTE_MIN))
    }

    /// The position once a withdrawal of `amount` by `side` with these rows is applied (`KpfBiAnswerWithdraw`'s arithmetic): the
    /// gain moved to A's margin, the amount out of the side's, the legs' entries at the rows' prices, the rest as it
    /// is (the stater's time written where `self` is the bound position). `None` where a margin falls below zero.
    pub fn took(&self, side: i64, amount: i64, rows: &[Row]) -> Option<Bilateral> {
        debug_assert!(!self.has_fee(), "a position with a holding fee: took_at");
        self.took_at(side, amount, rows, self.stated_t0(side))
    }

    /// `took` of a withdrawal stated at `t0`: a leg with a holding fee is counted from `from'`, its clock moved by the
    /// whole ticks the row paid (B.3, the second chain). The other side's time is as it was (docs/DESIGN-LAYOUT-W3.md,
    /// 4.1: EXIT-ONE's (D) retired).
    pub fn took_at(&self, side: i64, amount: i64, rows: &[Row], t0: i64) -> Option<Bilateral> {
        let last = rows.last()?;
        // (Review IR25-2: the gain and the amount are the stater's; past 64 bits, no position after.)
        let (mut am, mut bm) = (engine::add(self.a_margin, last.gain)?, engine::sub(self.b_margin, last.gain)?);
        match side {
            SIDE_A => am = engine::sub(am, amount)?,
            SIDE_B => bm = engine::sub(bm, amount)?,
            _ => return None,
        }
        if am < 0 || bm < 0 || rows.len() != self.legs.len() {
            return None;
        }
        let legs = self.legs.iter().zip(rows).map(|(l, r)| XLeg { entry: r.a, ..*l }).collect();
        let fees = (0..self.fees.len()).map(|i| self.fee_of(i).map(|f| f.paid_to(&self.legs[i], t0).1)).collect();
        Some(Bilateral { legs, a_margin: am, b_margin: bm, fees, ..self.clone() })
    }

    /// `KpfBiAnswerWithdraw`: whether the end of a withdrawal is right on this position as the statement binds it (`self`, the
    /// stater's time written), holding `held` when it was stated. The stater is the side's key, or of a part another
    /// key's through the side's ticket (docs/DESIGN-LAYOUT-W3.md, 4), its amount the fee.
    pub fn take_end_right(&self, tk: &PosWithdraw, stater_key: &[u8; 32], outs: &Outs, held: i64) -> bool {
        // (Review IR24-1: an end whose numbers pass 64 bits is answered by neither verdict; it is wrong, at a row.)
        if self.withdraw_end_fails(KIND_POSITION_WITHDRAW, tk, held) {
            return false;
        }
        // (Review IR26-1: past the twin, only what the script computes, by the engine's arithmetic: no number of the
        // stater's panics here, and the verdict is the script's.)
        self.take_end_made(tk, stater_key, outs, held).unwrap_or(false)
    }

    fn take_end_made(&self, tk: &PosWithdraw, stater_key: &[u8; 32], outs: &Outs, held: i64) -> Option<bool> {
        use engine::sub;
        let Some(last) = tk.rows.last() else { return Some(false) };
        let Some(key) = self.key_of(tk.side) else { return Some(false) };
        let pot = engine::add(self.a_margin, self.b_margin)?;
        // (A part, docs/DESIGN-LAYOUT-W3.md 3.1: the floor on the notional that stays, the counter margins scaled; the
        // root the last row's second chain, which row k's answer holds to the cut leg; the amount may be nothing. A leg
        // out, docs/DESIGN-LEG-OUT.md 2: a part whose piece is leg k whole, of two rows or more, the count one less. A leg
        // beyond the rows is WRONG, its piece not read: review IR23-1.)
        let (k, u, sc) = tk.piece();
        if tk.skip < 0 || tk.skip > tk.rows.len() as i64 || (tk.skip > 0 && (tk.rows.len() < 2 || u == 0)) {
            return Some(false);
        }
        if u != 0 && (k < 1 || k as usize > tk.rows.len() || sc <= 0) {
            return Some(false);
        }
        let Some(w) = tk.piece_worth_checked() else { return Some(false) };
        let amount_bad = tk.amount < PAY_MIN && (tk.amount != 0 || u == 0);
        if last.g != self.legs_root() || last.wa < 0 || last.wb < 0 || self.legs_n() != tk.rows.len() as i64 || held < pot || (key != *stater_key && u == 0) || amount_bad {
            return Some(false);
        }
        let m = self.withdraw_lines(tk.side, last)?;
        // (The floor once the trace is the position's, as the script reads the piece only then: review IR24-1.)
        let floor = self.floor_cut(tk.side, last, w).min(m.due);
        if sub(m.due, tk.amount)? < floor {
            return Some(false);
        }
        // The other side not left to be liquidated (`KpfBiAnswerWithdraw`; STEP2 16): its due, the pot less the withdrawer's, at or
        // above its maintenance less the tolerance with what it keeps whole, as a liquidation counts it. Nor the side
        // below its own (review IR16-1): a side the other side may liquidate does not withdraw, nor cut itself out of
        // its liquidation by a part that takes nothing out. (Review IR26-1: as the script counts them, `withdraw_lines`.)
        if sub(pot, m.due)? < self.other_line(tk.side, last, &m)? || m.due < m.line {
            return Some(false);
        }
        let (mut am, mut bm) = (m.am, sub(pot, m.am)?);
        if tk.side == SIDE_A {
            am = sub(am, tk.amount)?;
        } else {
            bm = sub(bm, tk.amount)?;
        }
        if am < 0 || bm < 0 {
            return Some(false);
        }
        // The next state by the last row's second chain (the script has no legs to rebuild; a cut is in it). Of a part,
        // the counter margins scaled; no second entry where the amount is nothing. Of a leg out, the count one less.
        let mut next = Bilateral { a_margin: am, b_margin: bm, ..self.clone() };
        if tk.skip > 0 {
            next.count -= 1;
        }
        // (Review IR19-2: the other side's margin on the cut, paid to its key after the amount.)
        let other = 3 - tk.side;
        let mut paid = 0;
        if u != 0 {
            if last.wa <= 0 {
                return Some(false);
            }
            (next.a_counter_margin, next.b_counter_margin) = self.cut_asks(last.wa, w);
            paid = part_paid_within(next.margin_of(other), last.wa, w, sub(sub(pot, tk.amount)?, NOTE_MIN)?);
            if other == SIDE_A {
                next.a_margin = sub(next.a_margin, paid)?;
            } else {
                next.b_margin = sub(next.b_margin, paid)?;
            }
        }
        let h = blake2b(&[p33(&blake2b(&[self.terms(), p33(&last.h)].concat())), next.moving()].concat());
        let mut list = vec![Out { key: false, to: h, value: sub(sub(held, tk.amount)?, paid)? }];
        if tk.amount != 0 {
            list.push(Out { key: true, to: *stater_key, value: tk.amount });
        }
        if paid != 0 {
            let Some(ko) = self.key_of(other) else { return Some(false) };
            list.push(Out { key: true, to: ko, value: paid });
        }
        Some(Outs::of(&list).is_some_and(|o| o == *outs))
    }

    /// `KpfBiAnswerWithdraw`'s measures of `side` by the last row `row` (review IR26-1: the script's own arithmetic, in
    /// its order, each step by the engine's; `None` where one passes 64 bits, which the twin `withdraw_end_fails` finds
    /// first): A's margin and gain, `side`'s due (A's between nothing and the pot, B's the pot less it), what A's margin
    /// and gain leave the other side (`cut`), what the side keeps whole as its line counts it (`sx`) and its line. The
    /// values are `line_at`'s; the arithmetic is the script's, which takes `cut` off what it keeps whole beside the pot.
    fn withdraw_lines(&self, side: i64, row: &Row) -> Option<WithdrawLines> {
        use engine::{add, rate_up, sub};
        let pot = add(self.a_margin, self.b_margin)?;
        let am = add(self.a_margin, row.gain)?;
        let due_a = am.clamp(0, pot);
        let due = if side == SIDE_A { due_a } else { sub(pot, due_a)? };
        let cut = if side == SIDE_A { sub(sub(0, self.a_margin)?, row.gain)? } else { sub(add(self.a_margin, row.gain)?, pot)? };
        let (worth, extra) = row.asked(side);
        let lo = sub(self.t.mmr_bps, self.t.g_bps)?.max(0);
        let sx = add(add(extra, pot)?, cut)?.min(extra).max(0);
        let line = add(rate_up(worth, lo)?, sx)?;
        Some(WithdrawLines { am, due, cut, sx, line, worth })
    }

    /// The other side's line by the last row `row`, as `KpfBiAnswerWithdraw` counts it of a withdrawal (`withdraw_lines`'
    /// `cut` taken off what it keeps whole where it is something), by the engine's arithmetic.
    fn other_line(&self, side: i64, row: &Row, m: &WithdrawLines) -> Option<i64> {
        use engine::{add, rate_up, sub};
        let (ow, ox) = row.asked(3 - side);
        let ox = if m.cut > 0 { sub(ox, m.cut)? } else { ox }.max(0);
        add(rate_up(ow, sub(self.t.mmr_bps, self.t.g_bps)?.max(0))?, ox)
    }

    /// `KpfBiAnswerWithdraw` of a step (kind 3 that names no leg and cuts one; docs/DESIGN-LAYOUT-W3.md, 2.3): whether its
    /// end is right on this position as the statement binds it (`self`, the stater's time written), holding `held` when
    /// it was stated. The stater is the other side's key; the side is below its line on the whole; u is the least that
    /// leaves it at its floor on what stays after the fee, u - 1 not (`step_restores`); the amount is the fee at u; and
    /// `outs` is the position after (`step_after`) with one entry of the fee and the stater's margin on the cut.
    pub fn step_end_right(&self, tk: &PosWithdraw, stater_key: &[u8; 32], outs: &Outs, held: i64) -> bool {
        // (Review IR24-1: a scale or a cut said past 64 bits in the piece at u - 1 fails the end: it is wrong, at row k.)
        if self.withdraw_end_fails(KIND_POSITION_LIQUIDATE, tk, held) {
            return false;
        }
        // (Review IR26-1: past the twin, only what the script computes, by the engine's arithmetic.)
        self.step_end_made(tk, stater_key, outs, held).unwrap_or(false)
    }

    fn step_end_made(&self, tk: &PosWithdraw, stater_key: &[u8; 32], outs: &Outs, held: i64) -> Option<bool> {
        use engine::{add, rate_down, rate_up, sub};
        let Some(last) = tk.rows.last() else { return Some(false) };
        let (u, k, side) = (tk.cut(), tk.cut_k(), tk.side);
        if (side != SIDE_A && side != SIDE_B) || u == 0 || tk.skip != 0 || k < 1 || k as usize > tk.rows.len() || tk.cut_scale() <= 0 {
            return Some(false);
        }
        let pot = add(self.a_margin, self.b_margin)?;
        if last.g != self.legs_root() || last.wa < 0 || last.wb < 0 || self.legs_n() != tk.rows.len() as i64 || held < pot || self.key_of(3 - side) != Some(*stater_key) {
            return Some(false);
        }
        let m = self.withdraw_lines(side, last)?;
        if m.due >= m.line {
            return Some(false);
        }
        let (x, sc) = (tk.rows[k as usize - 1].a, tk.cut_scale());
        let (Some(wu), Some(wv)) = (worth_checked(u, x, sc), u.checked_sub(1).and_then(|v| worth_checked(v, x, sc))) else { return Some(false) };
        // (`step_fee` and `step_restores` as the script computes them: the fee of the piece at u and at u - 1, FEE_MIN at
        // the least and the whole's at the most; the side's due less it against the maintenance and the tolerance of its
        // notional less the piece, with what it keeps whole as its line counts it.)
        let (liq, hi) = (self.t.liq_fee_bps, add(self.t.mmr_bps, self.t.g_bps)?);
        let whole = rate_down(last.wa.max(last.wb), liq)?;
        let fee_of = |w: i64| -> Option<i64> { Some(rate_down(w, liq)?.max(STEP_FEE_MIN).min(whole)) };
        let restores = |w: i64, f: i64| -> Option<bool> { Some(sub(m.due, f)? >= add(rate_up(sub(m.worth, w)?, hi)?, m.sx)?) };
        let (f1, f0) = (fee_of(wu)?, fee_of(wv)?);
        if tk.amount != f1 || !restores(wu, f1)? || restores(wv, f0)? {
            return Some(false);
        }
        let (mut am, mut bm) = (m.am, sub(pot, m.am)?);
        if side == SIDE_A {
            am = sub(am, tk.amount)?;
        } else {
            bm = sub(bm, tk.amount)?;
        }
        if am < 0 || bm < 0 || last.wa <= 0 {
            return Some(false);
        }
        // (The next state by the last row's second chain, as `take_end_right`: the script has no legs to rebuild.)
        let mut next = Bilateral { a_margin: am, b_margin: bm, ..self.clone() };
        let other = 3 - side;
        (next.a_counter_margin, next.b_counter_margin) = self.cut_asks(last.wa, wu);
        let f = step_paid(next.margin_of(other), last.wa, wu, sub(sub(pot, tk.amount)?, NOTE_MIN)?, tk.amount);
        let t = step_time(self.stated_t0(other), self.t.late_daa, self.dispute_period);
        if other == SIDE_A {
            next.a_margin = sub(next.a_margin, f)?;
            next.a_cooldown = t;
        } else {
            next.b_margin = sub(next.b_margin, f)?;
            next.b_cooldown = t;
        }
        let h = blake2b(&[p33(&blake2b(&[self.terms(), p33(&last.h)].concat())), next.moving()].concat());
        let mut list = vec![Out { key: false, to: h, value: sub(sub(held, tk.amount)?, f)? }];
        let fp = add(f, tk.amount)?;
        if fp != 0 {
            list.push(Out { key: true, to: *stater_key, value: fp });
        }
        Some(Outs::of(&list).is_some_and(|o| o == *outs))
    }

    /// Whether `KpfBiAnswerWithdraw` fails on the end of a withdrawal or a step (`kind` 2 or 3) whatever verdict it is
    /// given (review IR24-1): its arithmetic as the script makes it, on this position as the statement binds it (`self`),
    /// holding `held`, of the numbers its stater wrote: a sum, a product or a quotient past 64 bits, a division by
    /// nothing, or a leg k below 1 or beyond the rows. No verdict answers such an end: a row of its trace is wrong, and
    /// `wrong_point_band` names it. The outputs' arithmetic, which the script makes only of an end it found right so far,
    /// is made here wherever the side is one and no margin is below nothing (more than the script asks: no end the script
    /// answers RIGHT is called failing). Of a trace whose last row does not carry the position's root no number is read
    /// (review IR25-1: the row is zeros, the piece unread), so that such an end is answered WRONG.
    pub fn withdraw_end_fails(&self, kind: i64, tk: &PosWithdraw, held: i64) -> bool {
        self.withdraw_end_made(kind, tk, held).is_none()
    }

    fn withdraw_end_made(&self, kind: i64, tk: &PosWithdraw, held: i64) -> Option<()> {
        use engine::{add, div, mul, rate_down, rate_up, rem, scaled_up, split, sub};
        let (side, amount, skip) = (tk.side, tk.amount, tk.skip);
        let (head, units) = tk.leave.unwrap_or((crate::reserve::Head::EMPTY, 0));
        if kind == KIND_POSITION_LIQUIDATE && (skip != 0 || units == 0) {
            return None;
        }
        let n = tk.rows.len() as i64;
        // (Review IR25-1: the last row is read only where it carries the position's root, zeros otherwise.)
        let row = tk.rows.last().copied().filter(|r| r.g == self.legs_root()).unwrap_or(Row::ZERO);
        let (worth0, extra) = if side != SIDE_A { (row.wb, row.eb) } else { (row.wa, row.ea) };
        let mut ok = n >= 1 && !(skip < 0 || skip > n || (skip != 0 && n < 2)) && row.g == self.legs_root() && row.wa >= 0 && row.wb >= 0 && self.count % MARK == n;
        let a_margin = self.a_margin;
        let pot = add(a_margin, self.b_margin)?;
        let mut am = add(a_margin, row.gain)?;
        let mut bm = sub(pot, am)?;
        let mut due = am;
        if due < 0 {
            due = 0;
        }
        if due > pot {
            due = pot;
        }
        if held < pot {
            ok = false;
        }
        let mut u = if ok { units } else { 0 };
        if skip != 0 && u < 0 {
            u = sub(0, u)?;
        }
        if skip != 0 && u == 0 {
            ok = false;
        }
        let (mut w, mut f, mut wu, mut wv) = (worth0, 0, 0, 0);
        if u != 0 {
            let kc = add(mul(head.price_max, sub(1, div(add(skip, 5)?, 6)?)?)?, skip)?;
            if kc < 1 {
                return None;
            }
            // (Row kc's price is read at 4 + 112 kc: beyond the rows the slice fails.)
            mul(112, kc)?;
            let x = tk.rows.get(kc as usize - 1)?.a;
            let sc = head.scale;
            wu = engine::worth(u, x, sc)?;
            wv = engine::worth(sub(u, 1)?, x, sc)?;
            let (nk, mk) = split(row.wa, wu)?;
            scaled_up(self.a_counter_margin, nk, mk)?;
            scaled_up(self.b_counter_margin, nk, mk)?;
            w = sub(worth0, wu)?;
            let mo = add(mul(bm, sub(2, side)?)?, mul(am, sub(side, 1)?)?)?;
            f = sub(sub(mo, mul(div(mo, nk)?, mk)?)?, div(sub(add(mul(rem(mo, nk)?, mk)?, nk)?, 1)?, nk)?)?;
            let room = sub(sub(pot, amount)?, NOTE_MIN)?;
            if f > room {
                f = room;
            }
            if add(f, mul(sub(kind, 2)?, amount)?)? < PAY_MIN {
                f = mul(sub(2, kind)?, amount)?;
            }
        }
        let mmr = add(self.t.mmr_bps, self.t.g_bps)?;
        add(rate_up(w, mmr)?, extra)?;
        if side == SIDE_A {
            am = sub(am, amount)?;
        } else {
            if side != SIDE_B {
                ok = false;
            }
            due = sub(pot, due)?;
            bm = sub(bm, amount)?;
        }
        let (ow, mut ox) = if side != SIDE_A { (row.wa, row.ea) } else { (row.wb, row.eb) };
        let cut_a = sub(sub(0, a_margin)?, row.gain)?;
        let cut = if side != SIDE_A { sub(add(a_margin, row.gain)?, pot)? } else { cut_a };
        if cut > 0 {
            ox = sub(ox, cut)?;
        }
        if ox < 0 {
            ox = 0;
        }
        let lo = sub(self.t.mmr_bps, self.t.g_bps)?.max(0);
        let sx = add(add(extra, pot)?, cut)?.min(extra).max(0);
        add(rate_up(worth0, lo)?, sx)?;
        if kind == KIND_POSITION_WITHDRAW {
            sub(due, amount)?;
            sub(pot, due)?;
            add(rate_up(ow, lo)?, ox)?;
        } else {
            let liq = self.t.liq_fee_bps;
            let wk = rate_down(worth0.max(ow), liq)?;
            let f1 = rate_down(wu, liq)?.max(STEP_FEE_MIN).min(wk);
            let f0 = rate_down(wv, liq)?.max(STEP_FEE_MIN).min(wk);
            let w0 = sub(worth0, wv)?;
            sub(due, f1)?;
            add(rate_up(w, mmr)?, sx)?;
            sub(due, f0)?;
            add(rate_up(w0, mmr)?, sx)?;
        }
        if ok && am >= 0 && bm >= 0 {
            sub(self.count, div(add(skip, 5)?, 6)?)?;
            let fp = add(f, mul(sub(kind, 2)?, amount)?)?;
            sub(am, mul(f, sub(side, 1)?)?)?;
            sub(bm, mul(f, sub(2, side)?)?)?;
            sub(sub(held, amount)?, f)?;
            engine::last_entry(fp)?;
        }
        Some(())
    }

    /// Whether `KpfBiAnswerClose` fails on the end of a liquidation or a close (`kind` 3 or 4) whatever verdict it is
    /// given, as `withdraw_end_fails` of a withdrawal: its arithmetic on the numbers the stater wrote (the last row's
    /// gain, notionals and what each side keeps whole, each row's price in the deepest step of its leg) and the outputs
    /// `outs` shown. Of a trace whose last row does not carry the position's root no number is read (review IR25-1: the
    /// row is zeros, and the deepest step is read only of a trace found right so far), so that such an end is answered
    /// WRONG.
    pub fn close_end_fails(&self, kind: i64, tk: &PosWithdraw, outs: &Outs, held: i64) -> bool {
        self.close_end_made(kind, tk, outs, held).is_none()
    }

    fn close_end_made(&self, kind: i64, tk: &PosWithdraw, outs: &Outs, held: i64) -> Option<()> {
        use engine::{add, rate_down, rate_up, sub};
        let (side, amount, skip) = (tk.side, tk.amount, tk.skip);
        let units = tk.leave.map(|(_, u)| u).unwrap_or(0);
        let cuts = skip == 0 && units != 0;
        if cuts && kind != KIND_POSITION_CLOSE {
            return None;
        }
        let n = tk.rows.len() as i64;
        // (Review IR25-1: the last row is read only where it carries the position's root, zeros otherwise; the deepest
        // step only of a trace found right so far.)
        let row = tk.rows.last().copied().filter(|r| r.g == self.legs_root()).unwrap_or(Row::ZERO);
        let (mut worth0, mut extra, mut worth2, mut extra2) = (row.wa, row.ea, row.wb, row.eb);
        let named = if n == 1 { 1 } else { 0 };
        let mut ok = !cuts && n >= 1 && row.g == self.legs_root() && worth0 >= 0 && worth2 >= 0 && self.count % MARK == n && skip == named;
        if side != SIDE_A {
            if side != SIDE_B {
                ok = false;
            }
            (worth0, extra, worth2, extra2) = (row.wb, row.eb, row.wa, row.ea);
        }
        let wk = worth0.max(worth2);
        let mut wd = 0;
        if kind == KIND_POSITION_LIQUIDATE && ok {
            for (i, l) in self.legs.iter().take(BILATERAL_LEGS_MAX).enumerate() {
                if (i as i64) < n {
                    let w = engine::worth(sub(l.size, 1)?, tk.rows[i].a, l.scale)?;
                    wd = wd.max(w);
                }
            }
        }
        let pot = add(self.a_margin, self.b_margin)?;
        if held < pot {
            ok = false;
        }
        let mut am = add(self.a_margin, row.gain)?;
        let (mut owed, mut lack) = (0, 0);
        if am > pot {
            owed = sub(am, pot)?;
            am = pot;
        }
        if am < 0 {
            lack = sub(0, am)?;
            am = 0;
        }
        let mut bm = sub(pot, am)?;
        let mut mine = am;
        if side == SIDE_A {
            extra = sub(extra, owed)?;
            extra2 = sub(extra2, lack)?;
        } else {
            mine = bm;
            extra = sub(extra, lack)?;
            extra2 = sub(extra2, owed)?;
        }
        let (extra, extra2) = (extra.max(0), extra2.max(0));
        let rate = sub(self.t.mmr_bps, self.t.g_bps)?.max(0);
        let lo = add(rate_up(worth0, rate)?, extra)?;
        add(rate_up(worth2, rate)?, extra2)?;
        let mut fee = 0;
        if kind == KIND_POSITION_LIQUIDATE {
            let liq = self.t.liq_fee_bps;
            let whole = rate_down(wk, liq)?;
            fee = whole.min(mine);
            if wd > 0 && whole > STEP_FEE_MIN {
                let f1 = rate_down(wd, liq)?.max(STEP_FEE_MIN).min(whole);
                let w1 = sub(worth0, wd)?.max(0);
                let hi = add(self.t.mmr_bps, self.t.g_bps)?;
                sub(mine, f1)?;
                add(rate_up(w1, hi)?, extra)?;
            }
        } else {
            let hi = add(self.t.mmr_bps, self.t.g_bps)?;
            if mine < add(rate_up(worth0, hi)?, extra)? {
                sub(pot, mine)?;
            }
        }
        let _ = lo;
        if amount != fee {
            ok = false;
        }
        if side == SIDE_A {
            am = sub(am, fee)?;
        } else {
            bm = sub(bm, fee)?;
        }
        if am < PAY_MIN {
            bm = add(bm, am)?;
            am = 0;
        }
        if bm < PAY_MIN {
            am = add(am, bm)?;
            bm = 0;
        }
        if ok {
            let ne = 41 * ((am >= PAY_MIN) as usize + (bm >= PAY_MIN) as usize + (fee >= PAY_MIN) as usize);
            let ob = outs.bytes();
            if kind == KIND_POSITION_CLOSE && ob.len() == ne + 41 {
                let x = int8(&ob[ne + 33..ne + 41]);
                let ds = if side == SIDE_A { am } else { bm };
                if side == SIDE_A {
                    sub(am, x)?;
                } else {
                    sub(bm, x)?;
                }
                sub(ds, x)?;
            }
        }
        Some(())
    }

    /// The least step of leg `k` of `side` at the rows `rows` (the trace at the prices stated, cutting nothing;
    /// docs/DESIGN-LAYOUT-W3.md, 2.1): the least u that leaves the side at its floor on what stays after the fee, `None`
    /// where the side is not below its line, the leg is of one unit or no cut of it restores.
    pub fn least_step(&self, side: i64, k: i64, rows: &[Row]) -> Option<i64> {
        let last = rows.last()?;
        let l = self.legs.get((k as usize).wrapping_sub(1))?;
        let row = rows.get(k as usize - 1)?;
        if !self.below_line(side, last) {
            return None;
        }
        let (due, ws, e) = self.line_parts(side, last);
        let wk = last.wa.max(last.wb);
        least_of(l.size, &|u| step_restores(due, ws, e, worth(u, row.a, l.scale), wk, &self.t, STEP_FEE_MIN))
    }

    /// Whether `KpfBiAnswerClose` refuses a whole liquidation of `side` with these rows (docs/DESIGN-LAYOUT-W3.md, 2.1 and
    /// "STEP-LEGS", SL.2): the whole's fee is above `STEP_FEE_MIN` and the deepest step of the leg where it is worth the
    /// most (`deepest_step_at`) leaves the side at its floor on what stays. A step of that leg then restores; a step of
    /// any leg that restores by two sompi or more makes this one restore.
    pub fn whole_refused(&self, side: i64, rows: &[Row]) -> bool {
        let Some(last) = rows.last() else { return false };
        self.close_lines(side, last).and_then(|c| self.whole_refused_by(rows, &c)).unwrap_or(false)
    }

    /// `whole_refused` by `KpfBiAnswerClose`'s measures `c` of the side (review IR26-1: the script's arithmetic, each step
    /// by the engine's, `None` where one passes 64 bits): `wd` the most a leg's deepest step is worth at its row's price;
    /// where it is something and the whole's fee above FEE_MIN, the side's due less the step's fee (its liquidation rate,
    /// FEE_MIN at the least and the whole's at the most) against the maintenance and the tolerance of its notional less
    /// `wd` (nothing at the least), with what it keeps whole.
    fn whole_refused_by(&self, rows: &[Row], c: &CloseLines) -> Option<bool> {
        use engine::{add, rate_down, rate_up, sub};
        let last = rows.last()?;
        let liq = self.t.liq_fee_bps;
        let mut wd = 0;
        for (i, l) in self.legs.iter().take(BILATERAL_LEGS_MAX).enumerate() {
            if let Some(r) = rows.get(i) {
                wd = wd.max(engine::worth(sub(l.size, 1)?, r.a, l.scale)?);
            }
        }
        let whole = rate_down(last.wa.max(last.wb), liq)?;
        if wd <= 0 || whole <= STEP_FEE_MIN {
            return Some(false);
        }
        let f1 = rate_down(wd, liq)?.max(STEP_FEE_MIN).min(whole);
        let w1 = sub(c.ws, wd)?.max(0);
        Some(sub(c.mine, f1)? >= add(rate_up(w1, add(self.t.mmr_bps, self.t.g_bps)?)?, c.es)?)
    }

    /// `KpfBiAnswerClose`'s measures of `side` by the last row `row` (review IR26-1: the script's own arithmetic, in its
    /// order, each step by the engine's; `None` where one passes 64 bits, which the twin `close_end_fails` finds first).
    fn close_lines(&self, side: i64, row: &Row) -> Option<CloseLines> {
        use engine::{add, rate_up, sub};
        let pot = add(self.a_margin, self.b_margin)?;
        let mut am = add(self.a_margin, row.gain)?;
        let (mut owed, mut lack) = (0, 0);
        if am > pot {
            owed = sub(am, pot)?;
            am = pot;
        }
        if am < 0 {
            lack = sub(0, am)?;
            am = 0;
        }
        let bm = sub(pot, am)?;
        let ((ws, es), (wo, eo)) = (row.asked(side), row.asked(3 - side));
        let (mine, es, eo) = if side == SIDE_A { (am, sub(es, owed)?, sub(eo, lack)?) } else { (bm, sub(es, lack)?, sub(eo, owed)?) };
        let (es, eo) = (es.max(0), eo.max(0));
        let rate = sub(self.t.mmr_bps, self.t.g_bps)?.max(0);
        let lo = add(rate_up(ws, rate)?, es)?;
        let lo2 = add(rate_up(wo, rate)?, eo)?;
        Some(CloseLines { pot, am, bm, mine, ws, es, lo, lo2 })
    }

    /// The position once a step `tk` stated at `t0` is applied (`self` the position it binds): `step_outs_of`'s first
    /// entry. `None` where it is no step of this position, or a number of it passes 64 bits (review IR25-2).
    pub fn step_after(&self, tk: &PosWithdraw, t0: i64) -> Option<Bilateral> {
        let last = tk.rows.last()?;
        let (u, k, side) = (tk.cut(), tk.cut_k(), tk.side);
        if u == 0 || self.cut_refusal(k, u).is_some() || last.wa <= 0 {
            return None;
        }
        let mut b = self.took_at(side, tk.amount, &tk.rows, t0)?;
        // (Review IR25-2: the row's price, the amount and the time are the stater's; past 64 bits, no position after.)
        let w = self.cut_piece_checked(k, u, tk.rows.get(k as usize - 1)?.a)?;
        b.legs[k as usize - 1].size -= u;
        (b.a_counter_margin, b.b_counter_margin) = self.cut_asks(last.wa, w);
        let other = 3 - side;
        let room = engine::sub(engine::add(b.a_margin, b.b_margin)?, NOTE_MIN)?;
        // (`step_paid` and `step_time`, by the engine's arithmetic.)
        let f = engine::sub(b.margin_of(other), cut_scaled(b.margin_of(other), last.wa, w))?.min(room);
        let f = if engine::add(f, tk.amount)? < PAY_MIN { engine::sub(0, tk.amount)? } else { f };
        let t = engine::add(engine::add(engine::add(t0, self.t.late_daa)?, self.dispute_period)?, 1)?;
        let t = engine::add(t, 1 - t % 2)?;
        if other == SIDE_A {
            b.a_margin = engine::sub(b.a_margin, f)?;
            b.a_cooldown = t;
        } else {
            b.b_margin = engine::sub(b.b_margin, f)?;
            b.b_cooldown = t;
        }
        Some(b)
    }

    /// `after_of` of a statement of `kind`: a step's position after (`step_after`), else a withdrawal's. Of a peer's
    /// statement, read by the loop's walk, the Indexer and `statement apply`: no number of it panics (review IR25-2), and
    /// `None` where one passes 64 bits (`KpfBiState` computes the position after of a withdrawal, a part, a leg out and a
    /// step itself, of the units and scale said, and takes none past 64 bits; a close and a liquidation have none).
    pub fn after_of_kind(&self, kind: i64, tk: &PosWithdraw, t0: i64) -> Option<Bilateral> {
        if is_step(kind, tk) {
            self.step_after(tk, t0)
        } else {
            self.after_of(tk, t0)
        }
    }

    /// `side`'s due, its notional and what it keeps whole, as a liquidation counts them by this last row (`line_at`):
    /// what it keeps whole less what the pot (where it is A) or A's margin (where it is B) could not pay it.
    /// (The tool's, of the prices it states. A verdict counts these as its script does, `withdraw_lines` and
    /// `close_lines`: review IR26-1. In 128 bits here, so that a number a stater wrote never panics.)
    pub fn line_parts(&self, side: i64, last: &Row) -> (i64, i64, i64) {
        let pot = self.pot() as i128;
        let raw = self.a_margin as i128 + last.gain as i128;
        let (w, e) = last.asked(side);
        let unpaid = if side == SIDE_A { raw - pot } else { -raw };
        let e = if unpaid > 0 { e as i128 - unpaid } else { e as i128 }.clamp(0, i64::MAX as i128) as i64;
        (self.due_by(side, last), w, e)
    }

    /// Whether a withdrawal by `side` with this last row leaves the other side below its maintenance less the tolerance
    /// (`KpfBiAnswerWithdraw`, as `KpfBiAnswerClose` counts a liquidation): the other side's due is the pot less the withdrawer's, and what it
    /// keeps whole is less what the pot (where it is A) or A's margin (where it is B) could not pay it.
    pub fn leaves_liquidated(&self, side: i64, last: &Row) -> bool {
        self.below_line(3 - side, last)
    }

    /// Whether `side` stands below its maintenance less the tolerance by this last row, on the whole at the prices
    /// stated, as `KpfBiAnswerClose` counts a liquidation of it: its due below the maintenance of its notional at the rate
    /// less the tolerance, rounded up, with what it keeps whole less what the pot (where it is A) or A's margin (where it
    /// is B) could not pay it. Such a side is the other side's to liquidate, and `KpfBiAnswerWithdraw` answers its own
    /// withdrawal wrong, a part too (review IR16-1).
    pub fn below_line(&self, side: i64, last: &Row) -> bool {
        let (due, line) = self.line_at(side, last);
        due < line
    }

    /// `side`'s due by this last row and its line (`below_line`): what a liquidation of it compares.
    pub fn line_at(&self, side: i64, last: &Row) -> (i64, i64) {
        let (due, w, e) = self.line_parts(side, last);
        let rate_lo = (self.t.mmr_bps - self.t.g_bps).max(0);
        (due, engine::rate_up(w, rate_lo).map_or(i64::MAX, |l| l.saturating_add(e)))
    }

    /// What a part of `u` units freed of `side`'s margin on this position, the one after the part (its leg of `n - u`
    /// units): the margin less its share of what stays, `ceil(m (n - u) / n)`. Since review IR19-2 the part pays it
    /// itself (`part_paid`), so that on a position a part wrote this is nothing but what stayed below a payment. Of the
    /// one leg's units; nothing where the position has not one leg or `u` is none.
    pub fn part_freed(&self, side: i64, u: i64) -> i64 {
        let Some(l) = self.legs.first().filter(|_| self.legs.len() == 1 && u > 0) else { return 0 };
        let m = if side == SIDE_A { self.a_margin } else { self.b_margin }.max(0) as i128;
        let (left, n) = (l.size as i128, l.size as i128 + u as i128);
        (m - (m * left + n - 1) / n).max(0) as i64
    }

    /// The leg named by an end of this position (kinds 3 and 4): the one leg where there is one, 0 (every leg: the
    /// whole) where there are more (docs/DESIGN-STEP2-LEGS.md 3.4 and 3.5).
    pub fn end_named(&self) -> i64 {
        if self.legs_n() == 1 {
            1
        } else {
            0
        }
    }

    /// The largest leg's notional in a trace: what its row added to either side's notional, the greater of the two, over the
    /// first six rows (`KpfBiAnswerClose`'s loop).
    pub fn largest_leg(rows: &[Row]) -> i64 {
        Bilateral::largest_leg_at(rows).0
    }

    /// `largest_leg` and the row that adds it first, from 1 (1 where no row adds anything): the leg `KpfBiAnswerClose` is
    /// shown of a liquidation (docs/DESIGN-LAYOUT-W3.md, 2.1).
    pub fn largest_leg_at(rows: &[Row]) -> (i64, usize) {
        let (mut wl, mut kl, mut xa, mut xb) = (0i64, 1usize, 0i64, 0i64);
        for (i, r) in rows.iter().take(BILATERAL_LEGS_MAX).enumerate() {
            if r.wa - xa > wl {
                (wl, kl) = (r.wa - xa, i + 1);
            }
            if r.wb - xb > wl {
                (wl, kl) = (r.wb - xb, i + 1);
            }
            (xa, xb) = (r.wa, r.wb);
        }
        (wl, kl)
    }

    /// `KpfBiAnswerClose`'s arithmetic of an end (kind 3, a liquidation on `side` stated by the other side's key `stater_key`; kind
    /// 4, a close by `side`'s own): what each is paid, or `None` where the rule does not let the position end so.
    /// `self` is the position as the statement binds it. Every leg leaves: the leg named is the one leg where there is
    /// one, and 0 where there are more. A liquidation's fee is the liquidation rate of the greater of the two sides'
    /// notional in the last row, the side's margin at the most; it is refused where a step of the largest leg restores
    /// (`whole_refused`; docs/DESIGN-LAYOUT-W3.md 2.1, which turned R6's fee of docs/DESIGN-STEP2-LEGS.md 3.5 b into this
    /// refusal).
    pub fn ended(&self, kind: i64, side: i64, skip: i64, rows: &[Row], stater_key: &[u8; 32]) -> Option<BilateralEnd> {
        let last = rows.last()?;
        let named = if rows.len() == 1 { 1 } else { 0 };
        if (side != SIDE_A && side != SIDE_B) || last.g != self.legs_root() || last.wa < 0 || last.wb < 0 || self.legs_n() != rows.len() as i64 || skip != named {
            return None;
        }
        let other = 3 - side;
        // (Review IR26-1: as `KpfBiAnswerClose` computes it, by the engine's arithmetic (`close_lines`): what the pot cannot
        // pay A only where A's margin and gain pass it, what A's margin cannot pay B only where they are below nothing. A
        // number past 64 bits fails the script, and the twin `close_end_fails` first: `None`, no end, never a panic.)
        let c = self.close_lines(side, last)?;
        let (pot, mut am, mut bm, mine) = (c.pot, c.am, c.bm, c.mine);
        let fee = match kind {
            KIND_POSITION_LIQUIDATE => {
                if self.key_of(other) != Some(*stater_key) || mine >= c.lo {
                    return None;
                }
                if self.whole_refused_by(rows, &c)? {
                    return None;
                }
                engine::rate_down(last.wa.max(last.wb), self.t.liq_fee_bps)?.min(mine)
            }
            KIND_POSITION_CLOSE => {
                // (Any key's: the side's own, or another's through its exit note, which `KpfBiState` alone takes.)
                if mine < engine::add(engine::rate_up(c.ws, engine::add(self.t.mmr_bps, self.t.g_bps)?)?, c.es)? && engine::sub(pot, mine)? >= c.lo2 {
                    return None;
                }
                0
            }
            _ => return None,
        };
        if side == SIDE_A {
            am -= fee;
        } else {
            bm -= fee;
        }
        // Review U4: a side's due below the least is added to the other side's entry.
        if am < PAY_MIN {
            bm += am;
            am = 0;
        }
        if bm < PAY_MIN {
            am += bm;
            bm = 0;
        }
        let (pay_a, pay_b, fee_paid) = (if am >= PAY_MIN { am } else { 0 }, if bm >= PAY_MIN { bm } else { 0 }, if fee >= PAY_MIN { fee } else { 0 });
        Some(BilateralEnd { pay_a, pay_b, fee, to_applier: pot - pay_a - pay_b - fee_paid })
    }

    /// The entries an end writes, in their order (`None`: no entry of 0.1 KAS or more; such an end is not stated).
    pub fn end_outs(&self, e: &BilateralEnd, stater_key: &[u8; 32]) -> Option<Outs> {
        let mut v = vec![];
        if e.pay_a >= PAY_MIN {
            v.push(Out { key: true, to: self.a_key, value: e.pay_a });
        }
        if e.pay_b >= PAY_MIN {
            v.push(Out { key: true, to: self.b_key, value: e.pay_b });
        }
        if e.fee >= PAY_MIN {
            v.push(Out { key: true, to: *stater_key, value: e.fee });
        }
        Outs::of(&v)
    }

    /// `KpfBiAnswerClose`: whether the end of a liquidation or a close is right on this position as the statement binds it.
    pub fn liq_end_right(&self, kind: i64, tk: &PosWithdraw, stater_key: &[u8; 32], outs: &Outs, held: i64) -> bool {
        // (A close that says a cut is wrong: docs/DESIGN-LAYOUT-W3.md 2.2. A liquidation that does is a step, `step_end_right`.)
        // (Review IR24-1: an end whose numbers pass 64 bits is wrong, at a row.)
        if held < self.pot() || (tk.skip == 0 && tk.cut() != 0) || self.close_end_fails(kind, tk, outs, held) {
            return false;
        }
        let Some(e) = self.ended(kind, tk.side, tk.skip, &tk.rows, stater_key) else { return false };
        if tk.amount != e.fee {
            return false;
        }
        let Some(plain) = self.end_outs(&e, stater_key) else { return false };
        // (A close through an exit note: one entry more, the last, the note's fee to the stater out of the side's own
        // due, as `KpfBiAnswerClose` reads `ob` of one entry more than the end's.)
        let o = outs.list();
        if kind == KIND_POSITION_CLOSE && o.len() == plain.list().len() + 1 {
            let fee = o[o.len() - 1].value;
            let stated = self.exit_end(&e, tk.side, stater_key, fee).and_then(|x| self.end_outs(&x, stater_key)).and_then(|w| Outs::of(&[w.list(), &[Out { key: true, to: *stater_key, value: fee }][..]].concat()));
            return stated.is_some_and(|w| w == *outs);
        }
        plain == *outs
    }

    /// The end `e` of a close of `side` through its exit note whose fee is `fee` (review IR14-1, as
    /// `KpfBiAnswerClose` computes it): the side's due less the fee, which stays a payment; the fee itself a payment.
    /// `None` where the side's due cannot pay it so (an exit there is answered wrong).
    pub fn exit_end(&self, e: &BilateralEnd, side: i64, _stater_key: &[u8; 32], fee: i64) -> Option<BilateralEnd> {
        let due = if side == SIDE_A { e.pay_a } else { e.pay_b };
        if fee < PAY_MIN || due.checked_sub(fee)? < PAY_MIN {
            return None;
        }
        Some(if side == SIDE_A { BilateralEnd { pay_a: due - fee, ..*e } } else { BilateralEnd { pay_b: due - fee, ..*e } })
    }

    /// The end twin's verdict of a statement of `kind` on this position as it binds it, `None` where its script fails
    /// whatever verdict it is given (review IR24-1: `withdraw_end_fails`, `close_end_fails`): no answer of point 0
    /// stands there, and the statement, wrong, is answered at a row of its trace (`wrong_point_band`).
    pub fn end_judged(&self, kind: i64, tk: &PosWithdraw, stater_key: &[u8; 32], outs: &Outs, held: i64) -> Option<bool> {
        let fails = if kind == KIND_POSITION_WITHDRAW || is_step(kind, tk) { self.withdraw_end_fails(kind, tk, held) } else { self.close_end_fails(kind, tk, outs, held) };
        (!fails).then(|| self.end_right(kind, tk, stater_key, outs, held))
    }

    /// The end twin's verdict of a statement of `kind` on this position as it binds it: wrong where `end_judged` has
    /// none, and wrong of a trace whose last row does not carry the position's root (review IR25-1: the ends read no
    /// number of such a trace, so that no verdict but WRONG is taken and no number of it is counted here).
    pub fn end_right(&self, kind: i64, tk: &PosWithdraw, stater_key: &[u8; 32], outs: &Outs, held: i64) -> bool {
        if tk.rows.last().is_none_or(|r| r.g != self.legs_root()) {
            return false;
        }
        if kind == KIND_POSITION_WITHDRAW {
            self.take_end_right(tk, stater_key, outs, held)
        } else if is_step(kind, tk) {
            self.step_end_right(tk, stater_key, outs, held)
        } else {
            self.liq_end_right(kind, tk, stater_key, outs, held)
        }
    }

    /// The first point of a statement on this position (as it binds it) that is wrong at the committee's prices `c`
    /// (one a leg): 0 the end, 2i - 1 row i, 2i the price of row i; the rows by `KpfStmtAnswerRow`'s and
    /// `KpfBiAnswerPrice`'s rules (`thin::Position::rows_wrong_point_sided` on a shell of no reserve). A price is judged
    /// one-sided (docs/DESIGN-IR-CORRECTIONS.md E5): within g against the stater, and in its favour within the most
    /// spread a citation may carry (`thin::spread_most`), so that what is called wrong here every citation the script
    /// takes calls wrong. `None`: the rule's.
    pub fn wrong_point(&self, kind: i64, tk: &PosWithdraw, stater_key: &[u8; 32], outs: &Outs, held: i64, c: &[i64]) -> Option<i64> {
        debug_assert!(!self.has_fee(), "a position with a holding fee is judged at a time: wrong_point_at");
        self.wrong_point_at(kind, tk, stater_key, outs, held, c, 0)
    }

    /// `wrong_point` of a statement of the time `t0`: a row of a leg with a holding fee by `KpfBiAnswerRowHoldingFee`'s
    /// rule (`fee_row_judged`), a row of a leg with none by `KpfStmtAnswerRow`'s.
    #[allow(clippy::too_many_arguments)]
    pub fn wrong_point_at(&self, kind: i64, tk: &PosWithdraw, stater_key: &[u8; 32], outs: &Outs, held: i64, c: &[i64], t0: i64) -> Option<i64> {
        self.wrong_point_spread(kind, tk, stater_key, outs, held, c, t0, crate::thin::spread_most(self.t.g_bps))
    }

    /// `wrong_point_at` with the committee's own spread `spread_bps` in the stater's favour (review IR4-6: where the
    /// citation or its committee's epoch table is at hand, the script's own bound; `wrong_point_at` takes the most a
    /// citation may carry, `thin::spread_most`).
    #[allow(clippy::too_many_arguments)]
    pub fn wrong_point_spread(&self, kind: i64, tk: &PosWithdraw, stater_key: &[u8; 32], outs: &Outs, held: i64, c: &[i64], t0: i64, spread_bps: i64) -> Option<i64> {
        let bands: Vec<(i64, i64)> = c.iter().map(|p| (*p, *p)).collect();
        self.wrong_point_band(kind, tk, stater_key, outs, held, &bands, t0, spread_bps)
    }

    /// `wrong_point_spread` by a note's band a leg (review IR13-11, `thin::price_verdict`): a price is called wrong
    /// where its band does not prove it right, so provably wrong or proved neither way (a dispute of it is answered
    /// wrong, or lapses and undoes the statement). A band of one price is `wrong_point_spread` at it.
    #[allow(clippy::too_many_arguments)]
    pub fn wrong_point_band(&self, kind: i64, tk: &PosWithdraw, stater_key: &[u8; 32], outs: &Outs, held: i64, bands: &[(i64, i64)], t0: i64, spread_bps: i64) -> Option<i64> {
        match self.end_judged(kind, tk, stater_key, outs, held) {
            Some(true) => {}
            Some(false) => return Some(0),
            // (Review IR24-1: an end its script answers by neither verdict, its numbers past 64 bits, is wrong at a row
            // of its trace: the first row wrong, judged at its own price (the row point's answer, `KpfStmtAnswerRow`, takes
            // a point other than the one disputed where it answers it WRONG). Point 0 where no row is: its dispute lapses
            // and the position comes back.)
            None => return Some(self.wrong_row(kind, tk, stater_key, t0).unwrap_or(0)),
        }
        // (Each price judged for whoever states it, a key of side A for A and of B for B, a stater that is neither held
        // to the spread on both sides: docs/DESIGN-EXIT-ONE.md, 2.5.)
        if !self.has_fee() {
            return self.shell().rows_wrong_point_band(kind, tk, bands, spread_bps, stater_key);
        }
        self.rows_wrong_point_fee_by(kind, tk, bands, t0, spread_bps, &|l| crate::thin::stater_favours_up(stater_key, &self.a_key, &self.b_key, l))
    }

    /// The first row of a statement's trace that is wrong, each price taken at itself (review IR24-1): where its end is
    /// answered by neither verdict (`end_judged`), the point its dispute is answered at, by `KpfStmtAnswerRow` or
    /// `KpfBiAnswerRowHoldingFee`, which answer a point other than the one disputed where they answer it WRONG. `None`:
    /// every row is right, or no row is one the position's own chains open (review IR25-1: a trace whose last row carries
    /// neither the position's root nor the seed of every chain has that row opened by its stater alone, with a leg of its
    /// own making; no row is named, and the dispute is of point 0, which the ends answer WRONG of such a trace, reading no
    /// number of it).
    pub fn wrong_row(&self, kind: i64, tk: &PosWithdraw, stater_key: &[u8; 32], t0: i64) -> Option<i64> {
        if tk.rows.last().is_none_or(|r| r.g != self.legs_root() && r.g != [0; 32]) {
            return None;
        }
        let own: Vec<(i64, i64)> = (0..self.legs.len()).map(|i| tk.rows.get(i).map(|r| (r.a, r.a)).unwrap_or((0, 0))).collect();
        let spread = crate::thin::spread_most(self.t.g_bps);
        let p = if !self.has_fee() {
            self.shell().rows_wrong_point_band(kind, tk, &own, spread, stater_key)
        } else {
            self.rows_wrong_point_fee_by(kind, tk, &own, t0, spread, &|l| crate::thin::stater_favours_up(stater_key, &self.a_key, &self.b_key, l))
        };
        p.filter(|p| p % 2 == 1)
    }

    /// `thin::Position::rows_wrong_point_by` over the chain of this position's legs, 129 bytes a leg with a fee: the
    /// first row or price of the trace that is wrong by the note's bands `bands` (one a leg), its end being right, each
    /// price judged in the favour `up` says (`thin::price_verdict`, right only where the band proves it): the 249
    /// form's by who states it (review IR4-2).
    pub(crate) fn rows_wrong_point_fee_by(&self, kind: i64, tk: &PosWithdraw, bands: &[(i64, i64)], t0: i64, spread_bps: i64, up: &dyn Fn(&crate::cross::XLeg) -> Option<bool>) -> Option<i64> {
        let rows = &tk.rows;
        let (n, m) = (rows.len(), self.legs.len());
        let mut chain = vec![[0u8; 32]];
        for i in 0..m {
            chain.push(blake2b(&[&chain[i][..], &self.leg_bytes_at(i)].concat()));
        }
        let own = |k: usize| -> Option<[u8; 32]> { (k + m >= n + 1).then(|| chain[k + m - n]) };
        if let Some(k) = (1..=n).rev().find(|k| own(*k) != Some(rows[k - 1].g) || rows[k - 1].g == [0; 32]) {
            return Some(if rows[k - 1].g == [0; 32] || k == n { 2 * k as i64 - 1 } else { 2 * k as i64 + 1 });
        }
        for (i, l) in self.legs.iter().enumerate() {
            let Some(row) = rows.get(i) else { return Some(2 * i as i64 + 1) };
            let before = if i == 0 { Row::ZERO } else { rows[i - 1] };
            let leave = (tk.skip == i as i64 + 1).then(|| tk.leave.unwrap_or((crate::reserve::Head::EMPTY, 0)));
            let judged = match self.fee_of(i) {
                Some(f) => fee_row_judged_cut(&before.g, l, &f, &before, row, leave, tk.cut_at(i), t0),
                None => crate::thin::row_judged_cut(kind, &before.g, l, &before, row, leave, tk.side, tk.cut_at(i)),
            };
            if judged != Some(true) {
                return Some(2 * i as i64 + 1);
            }
            if crate::thin::price_verdict(l, row.a, bands[i].0, bands[i].1, self.t.g_bps, spread_bps, up(l)) != Some(true) {
                return Some(2 * i as i64 + 2);
            }
        }
        None
    }

    /// The statement a stater's tool makes: refused where `KpfBiState` refuses it (`change_refusal`) or where its
    /// end would be answered wrong at the prices it states.
    fn statement(&self, kind: i64, tk: &PosWithdraw, outs: &Outs, t0: i64, held: i64) -> Result<Statement> {
        self.check()?;
        let stater_key = self.key_of(stater_of(kind, tk.side)).ok_or_else(|| Error::Invalid("a statement is of side a (1) or b (2)".into()))?;
        if let Some(why) = change_refusal(self, kind, t0, &tk.said(), &outs.bytes(), &stater_key, held) {
            return no(format!("KpfBiState refuses it: {why}"));
        }
        let b = self.bound(kind, tk.side, t0);
        if !b.end_right(kind, tk, &stater_key, outs, held) {
            return no("its end would be answered wrong at the prices it states");
        }
        Ok(Statement { position: b.hash(), dispute_period: self.dispute_period, max_delay: self.t.late_daa, kind, t0, arg: tk.arg(), outs: *outs, bond: self.bond_of(stater_of(kind, tk.side)), stater_key, held })
    }

    /// The statement (kind 2) that `side` withdraws `amount` at the prices `a` (one a leg) of the time `t0`, of this
    /// position holding `held`: its first entry the position as it goes on (as bound, the stater's time written), the
    /// second the amount to the side's key. Refused below the least payment, above the side's floor, before its time.
    pub fn take(&self, side: i64, amount: i64, a: &[i64], t0: i64, held: i64) -> Result<(Statement, PosWithdraw)> {
        self.take_cut(side, amount, 0, 0, a, t0, held)
    }

    /// A part (docs/DESIGN-LAYOUT-W3.md, 3.1): the withdrawal (kind 2) of `take` that also cuts leg `k` by `u` units (0:
    /// none, `take`'s), every leg entered again at its price, each side's gain settled, the leg keeping `size - u` units
    /// (written in row k's second chain), both counter margins scaled to `(N - w) / N` rounded up (N the position's
    /// notional at the prices stated, w the piece's), and `amount` (nothing, or up to what is above the side's floor on
    /// what stays: `take_max_cut_at`) out of the side's margin. With nothing to take out, the position as it goes on is
    /// the one entry. Refused where `KpfBiState` or row k's answer refuses it (`cut_refusal`, the least), and, as the
    /// tool's rule, of a leg that is not a futures leg.
    #[allow(clippy::too_many_arguments)]
    pub fn take_cut(&self, side: i64, amount: i64, k: i64, u: i64, a: &[i64], t0: i64, held: i64) -> Result<(Statement, PosWithdraw)> {
        let key = self.key_of(side).ok_or_else(|| Error::Invalid("a withdrawal is by side a (1) or b (2)".into()))?;
        self.take_cut_by(side, amount, k, u, a, t0, held, key, None)
    }

    /// A ticket's part (docs/DESIGN-LAYOUT-W3.md, 4): the part of `side` through its exit note `n`, stated by
    /// `stater_key` (any key) at the prices `a` of `t0`, where row k's price is past a level that keeps units: leg k
    /// (the note's) cut to the units that level keeps, the amount the note's fee to the stater, paid at the apply out of
    /// the side's margin. The note is written again; the position it binds has the stater's time written where it is a
    /// side's key, else none.
    #[allow(clippy::too_many_arguments)]
    pub fn part_by(&self, side: i64, a: &[i64], t0: i64, held: i64, stater_key: [u8; 32], n: &crate::exit::ExitNote) -> Result<(Statement, PosWithdraw)> {
        let k = n.k;
        let Some(l) = self.legs.get((k as usize).wrapping_sub(1)) else { return no("the ticket names no leg of this position") };
        let price = a.get(k as usize - 1).copied().unwrap_or(0);
        let keep = n.part_keep(price, self.t.g_bps).ok_or_else(|| Error::Invalid("no level of the ticket that keeps units fires at row k's price".into()))?;
        if keep >= l.size {
            return no("the fired level keeps as many units as leg k has, or more: it cuts nothing (a level fires once)");
        }
        self.take_cut_by(side, n.fee, k, l.size - keep, a, t0, held, stater_key, Some(n))
    }

    /// A leg out (docs/DESIGN-LEG-OUT.md, 2): the withdrawal (kind 2) by `side`'s own key that takes leg `k` out whole at
    /// the prices `a` (one a leg) of `t0`, every other leg entered again at its price, each side's gain settled, both
    /// counter margins scaled to `(N - w) / N` rounded up (w leg k's notional at its price), the other side paid its
    /// margin on the leg (`out_pays`), `amount` (nothing, or up to what is above the side's floor on what stays:
    /// `take_max_out_at`) out of the side's margin, and the count one less. Refused where `KpfBiState` or the end
    /// refuses it: one leg, the side or the other below its line, the floor.
    #[allow(clippy::too_many_arguments)]
    pub fn take_out(&self, side: i64, amount: i64, k: i64, a: &[i64], t0: i64, held: i64) -> Result<(Statement, PosWithdraw)> {
        let key = self.key_of(side).ok_or_else(|| Error::Invalid("a leg out is by side a (1) or b (2)".into()))?;
        self.take_out_by(side, amount, k, a, t0, held, key, None)
    }

    /// A ticket's leg out (docs/DESIGN-LEG-OUT.md, 2.3): of `side` through its exit note `n`, stated by `stater_key` (any
    /// key) at the prices `a` of `t0`, where row k's price is past a level that keeps nothing or the note's time has come,
    /// on a position of two legs or more: the note's leg k out whole, the amount the note's fee to the stater, paid out of
    /// the side's margin at the apply. The note is written again; the position it binds has the stater's time written
    /// where it is a side's key, else none.
    #[allow(clippy::too_many_arguments)]
    pub fn out_by(&self, side: i64, a: &[i64], t0: i64, held: i64, stater_key: [u8; 32], n: &crate::exit::ExitNote) -> Result<(Statement, PosWithdraw)> {
        let k = n.k;
        let price = a.get((k as usize).wrapping_sub(1)).copied().ok_or_else(|| Error::Invalid("the ticket names no leg of this position".into()))?;
        if !n.out_fires(price, t0, self.t.g_bps) {
            return no("neither a level of the ticket that keeps nothing fires at row k's price, nor has its time come");
        }
        self.take_out_by(side, n.fee, k, a, t0, held, stater_key, Some(n))
    }

    #[allow(clippy::too_many_arguments)]
    fn take_out_by(&self, side: i64, amount: i64, k: i64, a: &[i64], t0: i64, held: i64, stater_key: [u8; 32], note: Option<&crate::exit::ExitNote>) -> Result<(Statement, PosWithdraw)> {
        self.check()?;
        if a.len() != self.legs.len() {
            return no("a leg out states one price a leg");
        }
        if let Some(why) = self.leg_out_refusal(k) {
            return no(why);
        }
        let rows = self.trace_without_at(a, k, t0);
        let tk = PosWithdraw::of_leg_out(side, amount, rows, k, &self.legs[k as usize - 1]);
        self.key_of(side).ok_or_else(|| Error::Invalid("a leg out is by side a (1) or b (2)".into()))?;
        if tk.rows.last().is_some_and(|last| self.below_line(side, last)) {
            return no("the side stands below its maintenance less the tolerance on the whole at the prices it states: it is the other side's to liquidate, and its leg out is answered wrong (review IR16-1). Add margin (`position deposit`), close the whole, or wait for the liquidation");
        }
        if tk.rows.last().is_some_and(|last| self.leaves_liquidated(side, last)) {
            return no("the other side stands below its maintenance less the tolerance on the whole at the prices stated: a leg out is answered wrong while it does (docs/DESIGN-LEG-OUT.md, 13, question 5); step it (`position liquidate`), or wait until it stands at its line");
        }
        let b = self.bound_by(KIND_POSITION_WITHDRAW, side, t0, &stater_key);
        let after = b.took_out_at(side, amount, k, &tk.rows, t0).ok_or_else(|| Error::Invalid("the leg out leaves a margin below zero at the prices it states".into()))?;
        let paid = b.out_pays(side, amount, k, &tk.rows);
        let mut list = vec![Out { key: false, to: after.hash(), value: held - amount - paid }];
        if amount != 0 {
            list.push(Out { key: true, to: stater_key, value: amount });
        }
        if paid != 0 {
            list.push(Out { key: true, to: self.key_of(3 - side).ok_or_else(|| Error::Invalid("the other side's key".into()))?, value: paid });
        }
        let outs = Outs::of(&list).ok_or_else(|| Error::Invalid("the leg out's outputs".into()))?;
        if let Some(why) = change_refusal_with(self, KIND_POSITION_WITHDRAW, t0, &tk.said(), &outs.bytes(), &stater_key, held, note) {
            return no(format!("KpfBiState refuses it: {why}"));
        }
        if !b.end_right(KIND_POSITION_WITHDRAW, &tk, &stater_key, &outs, held) {
            return no("its end would be answered wrong at the prices it states: the side keeps its floor on what stays (a leg out takes out no more than what is above it)");
        }
        Ok((Statement { position: b.hash(), dispute_period: self.dispute_period, max_delay: self.t.late_daa, kind: KIND_POSITION_WITHDRAW, t0, arg: tk.arg(), outs, bond: self.bond_of(side), stater_key, held }, tk))
    }

    #[allow(clippy::too_many_arguments)]
    fn take_cut_by(&self, side: i64, amount: i64, k: i64, u: i64, a: &[i64], t0: i64, held: i64, stater_key: [u8; 32], note: Option<&crate::exit::ExitNote>) -> Result<(Statement, PosWithdraw)> {
        self.check()?;
        if a.len() != self.legs.len() {
            return no("a withdrawal states one price a leg");
        }
        let mut sc = 0;
        if u != 0 {
            if let Some(why) = self.cut_refusal(k, u) {
                return no(why);
            }
            let l = &self.legs[k as usize - 1];
            if l.dir != LONG && l.dir != SHORT {
                return no("a part cuts a futures leg");
            }
            sc = l.scale;
        }
        let rows = self.trace_cut_at(a, t0, k, u);
        let tk = PosWithdraw::of_cut(side, amount, rows, k, sc, u);
        if u != 0 {
            if let Some(why) = part_least_refusal_w(tk.cut_worth(), tk.rows.last().map(|r| r.wa).unwrap_or(0), self.t.g_bps) {
                return no(why);
            }
        }
        self.key_of(side).ok_or_else(|| Error::Invalid("a withdrawal is by side a (1) or b (2)".into()))?;
        if tk.rows.last().is_some_and(|last| self.below_line(side, last)) {
            return no("the side stands below its maintenance less the tolerance on the whole at the prices it states: it is the other side's to liquidate, and its withdrawal, a part too, is answered wrong (review IR16-1). Add margin (`position deposit`), close by both (`position close --both`), or wait for the liquidation");
        }
        let b = self.bound_by(KIND_POSITION_WITHDRAW, side, t0, &stater_key);
        let after = b.took_cut_at(side, amount, k, u, &tk.rows, t0).ok_or_else(|| Error::Invalid("the withdrawal leaves a margin below zero at the prices it states".into()))?;
        // (Review IR19-2: the other side's margin on the cut paid to its key, the last entry.)
        let paid = b.part_pays(side, amount, k, u, &tk.rows);
        let mut list = vec![Out { key: false, to: after.hash(), value: held - amount - paid }];
        if amount != 0 || u == 0 {
            list.push(Out { key: true, to: stater_key, value: amount });
        }
        if paid != 0 {
            list.push(Out { key: true, to: self.key_of(3 - side).ok_or_else(|| Error::Invalid("the other side's key".into()))?, value: paid });
        }
        let outs = Outs::of(&list).ok_or_else(|| Error::Invalid("the withdrawal's outputs".into()))?;
        if let Some(why) = change_refusal_with(self, KIND_POSITION_WITHDRAW, t0, &tk.said(), &outs.bytes(), &stater_key, held, note) {
            return no(format!("KpfBiState refuses it: {why}"));
        }
        if !b.end_right(KIND_POSITION_WITHDRAW, &tk, &stater_key, &outs, held) {
            return no("its end would be answered wrong at the prices it states");
        }
        Ok((Statement { position: b.hash(), dispute_period: self.dispute_period, max_delay: self.t.late_daa, kind: KIND_POSITION_WITHDRAW, t0, arg: tk.arg(), outs, bond: self.bond_of(side), stater_key, held }, tk))
    }

    /// The statement that every leg leaves at the prices `a` of `t0` and the position ends: by `side`'s own key (kind 4,
    /// a close) or, `side` below its maintenance, by the other side's (kind 3, a liquidation). The leg named is the one
    /// leg (1) or, of several, none (0: the whole).
    fn ends_by(&self, kind: i64, side: i64, a: &[i64], t0: i64, held: i64) -> Result<(Statement, PosWithdraw, BilateralEnd)> {
        if a.len() != self.legs.len() || self.legs.is_empty() {
            return no("an end states one price a leg");
        }
        let stater_key = self.key_of(stater_of(kind, side)).ok_or_else(|| Error::Invalid("an end is of side a (1) or b (2)".into()))?;
        let named = self.end_named();
        let rows = self.trace_without_at(a, named, t0);
        let b = self.bound(kind, side, t0);
        let e = b.ended(kind, side, named, &rows, &stater_key).ok_or_else(|| {
            Error::Invalid(if kind == KIND_POSITION_LIQUIDATE { "the side is not below its maintenance less the tolerance at the prices stated: no liquidation".into() } else { "the side is below its maintenance and the tolerance, and the other side is not below its own less the tolerance: no close".into() })
        })?;
        let outs = b.end_outs(&e, &stater_key).ok_or_else(|| Error::Invalid("no entry of the end would pay 0.1 KAS or more: the two close by both".into()))?;
        let l = &self.legs[0];
        let leave = (named == 1).then(|| (crate::reserve::Head::of(l), crate::reserve::units_of(l)));
        let tk = PosWithdraw { side, amount: e.fee, rows, skip: named, leave };
        Ok((self.statement(kind, &tk, &outs, t0, held)?, tk, e))
    }

    /// An exit (docs/DESIGN-EXIT-ONE.md, 2.3, with the corrections of review IR14): the close of `side` at the prices
    /// `a` of `t0`, stated by `stater_key` (any key) through the side's exit note `n`, of this position holding
    /// `held`. Its entries are the close's with the side's due less the note's fee, and the fee to the stater, the last;
    /// its bond the side's rule's; the statement holds the position's coins alone (the note is written again); the
    /// position it binds has the stater's time written where it is a side's key, else none. The end returned is the
    /// one stated (the side's due less the fee). Refused where `KpfBiState` refuses it or where its end would be
    /// answered wrong at the prices it states.
    #[allow(clippy::too_many_arguments)]
    pub fn exit_by(&self, side: i64, a: &[i64], t0: i64, held: i64, stater_key: [u8; 32], n: &crate::exit::ExitNote) -> Result<(Statement, PosWithdraw, BilateralEnd)> {
        self.check()?;
        if a.len() != self.legs.len() || self.legs.is_empty() {
            return no("an end states one price a leg");
        }
        let named = self.end_named();
        let rows = self.trace_without_at(a, named, t0);
        let b = self.bound_by(KIND_POSITION_CLOSE, side, t0, &stater_key);
        let e = b.ended(KIND_POSITION_CLOSE, side, named, &rows, &stater_key).ok_or_else(|| Error::Invalid("the side is below its maintenance and the tolerance, and the other side is not below its own less the tolerance: no close".into()))?;
        let e = b.exit_end(&e, side, &stater_key, n.fee).ok_or_else(|| Error::Invalid("the side's due at this price cannot pay the note's fee and stay a payment (0.1 KAS): no exit".into()))?;
        let o = b.end_outs(&e, &stater_key).ok_or_else(|| Error::Invalid("no entry of the end would pay 0.1 KAS or more".into()))?;
        let mut list = o.list().to_vec();
        list.push(Out { key: true, to: stater_key, value: n.fee });
        let outs = Outs::of(&list).ok_or_else(|| Error::Invalid("an exit's entries are no more than four".into()))?;
        let l = &self.legs[0];
        let leave = (named == 1).then(|| (crate::reserve::Head::of(l), crate::reserve::units_of(l)));
        let tk = PosWithdraw { side, amount: e.fee, rows, skip: named, leave };
        if let Some(why) = change_refusal_with(self, KIND_POSITION_CLOSE, t0, &tk.said(), &outs.bytes(), &stater_key, held, Some(n)) {
            return no(format!("KpfBiState refuses it: {why}"));
        }
        if !b.end_right(KIND_POSITION_CLOSE, &tk, &stater_key, &outs, held) {
            return no("its end would be answered wrong at the prices it states");
        }
        Ok((Statement { position: b.hash(), dispute_period: self.dispute_period, max_delay: self.t.late_daa, kind: KIND_POSITION_CLOSE, t0, arg: tk.arg(), outs, bond: self.bond_of(side), stater_key, held }, tk, e))
    }

    /// A close (kind 4) by `side`.
    pub fn leave(&self, side: i64, a: &[i64], t0: i64, held: i64) -> Result<(Statement, PosWithdraw, BilateralEnd)> {
        self.ends_by(KIND_POSITION_CLOSE, side, a, t0, held)
    }

    /// A liquidation (kind 3) on `side`, stated by the other side's key.
    pub fn liq(&self, side: i64, a: &[i64], t0: i64, held: i64) -> Result<(Statement, PosWithdraw, BilateralEnd)> {
        self.ends_by(KIND_POSITION_LIQUIDATE, side, a, t0, held)
    }

    /// A step (docs/DESIGN-LAYOUT-W3.md, 2): the liquidation (kind 3) of `side` at the prices `a` of `t0`, stated by the
    /// other side's key, that cuts leg `k` by the least that leaves the side at its floor on what stays after the fee
    /// (`least_step`). Refused where the side is not below its line, no cut of leg k restores, or `KpfBiState` or its end
    /// refuses it.
    pub fn step(&self, side: i64, k: i64, a: &[i64], t0: i64, held: i64) -> Result<(Statement, PosWithdraw)> {
        if a.len() != self.legs.len() || self.legs.is_empty() {
            return no("a step states one price a leg");
        }
        let rows = self.trace_at(a, t0);
        let u = self.least_step(side, k, &rows).ok_or_else(|| Error::Invalid(if rows.last().is_some_and(|l| self.below_line(side, l)) { "no cut of this leg leaves the side at its floor on what stays: liquidate the whole, or step another leg".into() } else { "the side is not below its maintenance less the tolerance at the prices stated: no step".into() }))?;
        let (st, tk) = self.step_stated(side, k, u, a, t0, held)?;
        if !self.bound(KIND_POSITION_LIQUIDATE, side, t0).end_right(KIND_POSITION_LIQUIDATE, &tk, &st.stater_key, &st.outs, held) {
            return no("its end would be answered wrong at the prices it states");
        }
        Ok((st, tk))
    }

    /// The step of `side` cutting leg `k` by `u` at the prices `a` of `t0` as `KpfBiState` takes it, its amount the fee
    /// of that cut (`step_fee`) and its outputs `step_outs_of`: not held to its end (a test states the least and the
    /// cuts beside it). Refused where `KpfBiState` refuses it.
    pub fn step_stated(&self, side: i64, k: i64, u: i64, a: &[i64], t0: i64, held: i64) -> Result<(Statement, PosWithdraw)> {
        self.check()?;
        if let Some(why) = self.cut_refusal(k, u) {
            return no(why);
        }
        let l = &self.legs[k as usize - 1];
        if l.dir != LONG && l.dir != SHORT {
            return no("a step cuts a futures leg");
        }
        let stater_key = self.key_of(3 - side).ok_or_else(|| Error::Invalid("a step is of side a (1) or b (2)".into()))?;
        let rows = self.trace_cut_at(a, t0, k, u);
        let last = rows.last().ok_or_else(|| Error::Invalid("a step states one price a leg".into()))?;
        let fee = step_fee(worth(u, rows[k as usize - 1].a, l.scale), last.wa.max(last.wb), self.t.liq_fee_bps, STEP_FEE_MIN);
        let tk = PosWithdraw::of_cut(side, fee, rows, k, l.scale, u);
        let outs = step_outs_of(self, side, t0, &tk.said(), &stater_key, held).and_then(|o| Outs::read(&o)).ok_or_else(|| Error::Invalid("the step leaves a margin below zero at the prices it states".into()))?;
        if let Some(why) = change_refusal(self, KIND_POSITION_LIQUIDATE, t0, &tk.said(), &outs.bytes(), &stater_key, held) {
            return no(format!("KpfBiState refuses it: {why}"));
        }
        let b = self.bound(KIND_POSITION_LIQUIDATE, side, t0);
        Ok((Statement { position: b.hash(), dispute_period: self.dispute_period, max_delay: self.t.late_daa, kind: KIND_POSITION_LIQUIDATE, t0, arg: tk.arg(), outs, bond: self.bond_of(3 - side), stater_key, held }, tk))
    }

    /// What the other side's tool states on `side` at the prices `a` of `t0` (docs/DESIGN-LAYOUT-W3.md, 2.1): the least
    /// step of the largest leg whose step restores (the legs by what each adds to the notional, the first of equals
    /// first), or the whole where no step restores or none can be stated. `Ok(None)` where the side is not below its
    /// line.
    pub fn liq_or_step(&self, side: i64, a: &[i64], t0: i64, held: i64) -> Result<Option<(Statement, PosWithdraw, Option<BilateralEnd>)>> {
        if a.len() != self.legs.len() || self.legs.is_empty() {
            return no("a liquidation states one price a leg");
        }
        let rows = self.trace_at(a, t0);
        if !rows.last().is_some_and(|l| self.below_line(side, l)) {
            return Ok(None);
        }
        // (The largest leg first, the first of equals first: cutting it narrows the side's exposure most, where a smaller
        // leg may be its hedge.)
        let mut order: Vec<(i64, i64)> = rows
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let before = if i == 0 { Row::ZERO } else { rows[i - 1] };
                ((r.wa - before.wa).max(r.wb - before.wb), i as i64 + 1)
            })
            .collect();
        order.sort_by(|x, y| y.0.cmp(&x.0).then(x.1.cmp(&y.1)));
        for (_, k) in order {
            if self.least_step(side, k, &rows).is_some() {
                if let Ok((st, tk)) = self.step(side, k, a, t0, held) {
                    return Ok(Some((st, tk, None)));
                }
            }
        }
        let (st, tk, e) = self.liq(side, a, t0, held)?;
        Ok(Some((st, tk, Some(e))))
    }

    /// `KpfBiHandOver`: `side` handed to the key `to` (3, with review T29-2). `landed` is the DAA the position's input landed
    /// at, `f_landed` that of the input the transaction shows, `held` what the position holds. The key alone changes,
    /// and the side's own time is written: the later of it and `landed` plus the max delay. A hand-over waits for the
    /// side cooldown, which only the side moves (its statements and its hand-overs): no addition holds it off, and a
    /// side is handed on twice in a row at the most, then a max delay between two. The time written keeps the parity
    /// of the side's (one DAA more where it would not). The position cooldown is the additions'.
    pub fn passed(&self, side: i64, to: [u8; 32], landed: i64, f_landed: i64, held: i64) -> Result<Bilateral> {
        if to == self.a_key || to == self.b_key {
            return no("a side is handed to neither key of the position: the other side's makes a position of one owner, the leaver's own moves only its time");
        }
        if held < self.pot() {
            return no("the position holds less than its two margins: it is handed to nobody");
        }
        let t = self.time_of(side).ok_or_else(|| Error::Invalid("a side is a (1) or b (2)".into()))?;
        if f_landed < t {
            return no(format!("the side is handed on no earlier than its side cooldown, DAA {t}: show an input that landed at or after it"));
        }
        let mut w = t.max(landed.checked_add(self.t.late_daa).ok_or_else(|| Error::Invalid("the time overflows".into()))?);
        // It keeps the parity of the side's time (the review's L1): odd where the side has stated.
        if (w - t) % 2 != 0 {
            w += 1;
        }
        let mut next = self.clone();
        if side == SIDE_A {
            (next.a_key, next.a_cooldown) = (to, w);
        } else {
            (next.b_key, next.b_cooldown) = (to, w);
        }
        Ok(next)
    }
}

/// The bytes a statement's file keeps of a `Statement`: the position, the kind, the time, the hash of what is said, the
/// count and bytes of the outputs, the bond, the stater, the dispute period, the max delay and what was held.
pub(crate) fn stated_bytes(s: &Statement) -> Vec<u8> {
    let o = s.outs.bytes();
    [s.position.to_vec(), sm8(s.kind).to_vec(), sm8(s.t0).to_vec(), s.arg.to_vec(), vec![(o.len() / 41) as u8], o, sm8(s.bond).to_vec(), s.stater_key.to_vec(), sm8(s.dispute_period).to_vec(), sm8(s.max_delay).to_vec(), sm8(s.held).to_vec()].concat()
}

pub(crate) fn stated_read(b: &[u8]) -> Option<(Statement, usize)> {
    if b.len() < 81 {
        return None;
    }
    let n = b[80] as usize;
    let end = 81 + 41 * n + 8 + 32 + 24;
    if b.len() < end || n == 0 || n > 4 {
        return None;
    }
    // (A mark on a position of 249 bytes writes flag 3: docs/DESIGN-MARK-LIVE.md. A file's statement is held to its
    // position after it is read, and KpfBiState states no flag 3.)
    let outs = Outs::read_249(&b[81..81 + 41 * n])?;
    let at = 81 + 41 * n;
    let s = Statement {
        position: b[..32].try_into().ok()?,
        kind: int8(&b[32..40]),
        t0: int8(&b[40..48]),
        arg: b[48..80].try_into().ok()?,
        outs,
        bond: int8(&b[at..at + 8]),
        stater_key: b[at + 8..at + 40].try_into().ok()?,
        dispute_period: int8(&b[at + 40..at + 48]),
        max_delay: int8(&b[at + 48..at + 56]),
        held: int8(&b[at + 56..at + 64]),
    };
    Some((s, end))
}

// ================================================================ several legs (docs/DESIGN-STEP2-LEGS.md; its last section holds)
//
// Two positions of the same two keys made one (`KpfBiMerge`) and two legs of one market in one position offset or
// combined (`KpfBiNet`), each by nobody's signature where every side's time is nothing or even (never stated on: a
// statement writes its stater's time odd, a hand-over keeps the parity it finds), by one side's key alone where its
// own time is nothing or even (review T32-2: the other side's odd time is its own doing), and by both keys' for any
// times (the review's L1); each moves the position cooldown two max delays on (L3), and unless both sign it is sent two
// max delays after each position landed (T32-3). The first position of a merge is shown by its last leg and the chain
// before it (the review's "Sizes"); the legs of one market, or both positions marked, the marks equal (L9). A net
// scales the counter margins by the share of notional at entries that cancels (R7) and carries both sides' births; a
// merge takes each side's birth from the position where that side's time is later (docs/DESIGN-LAYOUT-W3.md, "As built,
// build BIRTH": the prices promised of L5 and T32-4 are retired).

/// The chain of `legs` from `g` (`g_i = blake2b(g_(i-1) + leg_i)`).
pub fn chain_of(g: [u8; 32], legs: &[XLeg]) -> [u8; 32] {
    legs.iter().fold(g, |g, l| blake2b(&[&g[..], &leg_bytes(l)].concat()))
}

/// The later of a side's two times, made odd where either was (`KpfBiMerge`'s `later`): a time a statement wrote
/// stays a stater's.
pub fn later_time(x: i64, y: i64) -> i64 {
    let t = x.max(y);
    if t % 2 == 0 && x % 2 + y % 2 != 0 {
        t + 1
    } else {
        t
    }
}

/// Who signs a merge or a net (`KpfBiMerge`, `KpfBiNet`): nobody, one side alone (A or B of the first position), or
/// both. A side's time may be odd (it stated) only where the other side signs (review T32-2): a position a side stated
/// on is merged and netted by the other side's key alone, or by both; never by nobody's, nor by its stater's alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum By {
    Nobody,
    A,
    B,
    Both,
}

impl By {
    pub fn a_signs(self) -> bool {
        matches!(self, By::A | By::Both)
    }
    pub fn b_signs(self) -> bool {
        matches!(self, By::B | By::Both)
    }
    pub fn word(self) -> &'static str {
        match self {
            By::Nobody => "signed by nobody",
            By::A => "signed by A's key alone",
            By::B => "signed by B's key alone",
            By::Both => "signed by both keys",
        }
    }
}

impl From<bool> for By {
    /// `true` both sign, `false` nobody does: the two ways before review T32.
    fn from(both: bool) -> By {
        if both {
            By::Both
        } else {
            By::Nobody
        }
    }
}

/// Why a side's times refuse a merge or a net by `by` (`None`: they do not): a side's time odd in `a_odd`/`b_odd`
/// where the other side does not sign.
pub(crate) fn parity_refusal(a_odd: bool, b_odd: bool, by: By, what: &'static str) -> Option<&'static str> {
    if !((a_odd && !by.b_signs()) || (b_odd && !by.a_signs())) {
        return None;
    }
    Some(match (by, what) {
        (By::Nobody, "gather") => "a side's time is odd: the position was stated on, and nobody's signature merges it (the other side's key alone, or both)",
        (By::Nobody, _) => "a side's time is odd: the position was stated on, and nobody's signature nets it (the other side's key alone, or both)",
        _ => "the signer's own time is odd: a position a side stated on is merged or netted by the other side's key alone, or by both",
    })
}

/// What a merge or a net is shown of one bilateral position: the position, what its output holds, and the DAA it landed.
#[derive(Clone, Debug)]
pub struct Shown<'a> {
    pub x: &'a Bilateral,
    pub held: i64,
    pub landed: i64,
}

impl Bilateral {
    /// The position read the other way round (`KpfBiMerge`'s turn): its keys, margins, counter margins, sides' times
    /// and births swapped, and each leg's direction turned (3 - way).
    pub fn turned(&self) -> Bilateral {
        Bilateral {
            legs: self.legs.iter().map(|l| XLeg { dir: 3 - l.dir, ..*l }).collect(),
            birth: [self.birth[1], self.birth[0]],
            a_key: self.b_key,
            b_key: self.a_key,
            a_margin: self.b_margin,
            b_margin: self.a_margin,
            a_counter_margin: self.b_counter_margin,
            b_counter_margin: self.a_counter_margin,
            a_cooldown: self.b_cooldown,
            b_cooldown: self.a_cooldown,
            ..self.clone()
        }
    }

    /// The last leg's 84 bytes of market, committee, scale and limit.
    pub(crate) fn head_of(l: &XLeg) -> Vec<u8> {
        leg_bytes(l)[..84].to_vec()
    }
}

/// Why `KpfBiMerge` refuses to make one position of `x1` and `x2` (`None`: it takes it, the signatures aside), with
/// an input that landed at `f_landed`, signed `by` (`true` both, `false` nobody, or one side's key alone: `By`): a
/// side's time odd where the other side does not sign, and unless both sign an input landed less than two max delays
/// after a position did (review T32-3). Its rows, in the script's order. The position read is the first as its last
/// leg and its chain shows it.
pub fn merge_refusal(x1: &Shown, x2: &Shown, f_landed: i64, by: impl Into<By>) -> Option<&'static str> {
    let by = by.into();
    let (a, b) = (x1.x, x2.x);
    if a.terms() != b.terms() {
        return Some("the two positions are not of the same terms");
    }
    let turned = if (b.a_key, b.b_key) == (a.a_key, a.b_key) {
        false
    } else if (b.a_key, b.b_key) == (a.b_key, a.a_key) {
        true
    } else {
        return Some("the two positions are not of the same two keys");
    };
    if (a.t.late_daa, a.dispute_period, a.bond_bps) != (b.t.late_daa, b.dispute_period, b.bond_bps) {
        return Some("the max delay, the dispute period or the bond rate differs");
    }
    let (n1, n2) = (a.legs_n(), b.legs_n());
    if n1 < 1 || n2 < 1 || n1 + n2 > BILATERAL_LEGS_MAX as i64 {
        return Some("each position has a leg or more, and the two together six at the most");
    }
    let mk = a.count / MARK;
    if a.flagged() || b.flagged() {
        return Some("a position under the count's flag of a holding fee is not merged by KpfBiMerge (its mark is 0 or 1)");
    }
    if b.count / MARK != mk || mk > 1 {
        return Some("the two marks differ (or are not 0 or 1): only positions of equal marks are merged");
    }
    if a.legs.is_empty() || b.legs.len() as i64 != n2 {
        return Some("the legs shown are not the positions'");
    }
    let head = Bilateral::head_of(a.legs.last().expect("a leg"));
    if mk == 0 && b.legs.iter().any(|l| Bilateral::head_of(l) != head) {
        return Some("without the mark the legs are of one market: every order behind a position said market-only");
    }
    if x1.held < a.pot() || x2.held < b.pot() {
        return Some("a position holds less than its two margins");
    }
    let o = if turned { b.turned() } else { b.clone() };
    if a.a_margin.checked_add(o.a_margin).is_none_or(|v| v > MARGIN_MAX) || a.b_margin.checked_add(o.b_margin).is_none_or(|v| v > MARGIN_MAX) {
        return Some("a summed margin is above MARGIN_MAX");
    }
    if let Some(why) = parity_refusal(a.a_cooldown % 2 != 0 || o.a_cooldown % 2 != 0, a.b_cooldown % 2 != 0 || o.b_cooldown % 2 != 0, by, "gather") {
        return Some(why);
    }
    if [a.cooldown, b.cooldown, a.a_cooldown, a.b_cooldown, b.a_cooldown, b.b_cooldown].iter().any(|t| f_landed < *t) {
        return Some("no input shown landed at or after both position cooldowns and the four side cooldowns");
    }
    let late2 = a.t.late_daa.saturating_mul(2);
    // (Review T32-9: a position that carries no position cooldown was touched by no merge, net or addition: it merges at
    // once, so that a hedge is one position with what it hedges before a liquidation of either lands.)
    if by != By::Both && [(a.cooldown, x1.landed), (b.cooldown, x2.landed)].iter().any(|(w, l)| *w != 0 && f_landed < l.saturating_add(late2)) {
        return Some("no input shown landed two max delays after each position that carries a position cooldown did: only both signatures respend such a position sooner");
    }
    None
}

impl Bilateral {
    /// `KpfBiMerge`: `x1` and `x2` made one (docs/DESIGN-STEP2-LEGS.md 3.2 as its review leaves it). The position is
    /// at the first's slot: the first's keys and periods, the first's legs and then the second's (turned where its keys
    /// stand the other way round), each margin and each counter margin summed, the counts summed and the mark, each
    /// side's birth and time (`merged_side`: the birth where its time is later, the later time, 2 more where it signs),
    /// and the position cooldown the later of both and of each landing and two max delays. `by`: who signs
    /// (`merge_refusal`).
    pub fn merge(x1: &Shown, x2: &Shown, f_landed: i64, by: impl Into<By>) -> Result<Bilateral> {
        let by = by.into();
        if let Some(why) = merge_refusal(x1, x2, f_landed, by) {
            return no(format!("KpfBiMerge refuses it: {why}"));
        }
        let (a, b) = (x1.x, x2.x);
        let o = if (b.a_key, b.b_key) == (a.a_key, a.b_key) { b.clone() } else { b.turned() };
        let late2 = a.t.late_daa.checked_mul(2).ok_or_else(|| Error::Invalid("the time overflows".into()))?;
        let will = a.cooldown.max(b.cooldown).max(x1.landed.checked_add(late2).ok_or_else(|| Error::Invalid("the time overflows".into()))?).max(x2.landed.checked_add(late2).ok_or_else(|| Error::Invalid("the time overflows".into()))?);
        let mut legs = a.legs.clone();
        legs.extend(o.legs.iter().copied());
        // (Each leg keeps its holding fee and its clock, the turn changing no byte of it: docs/DESIGN-SWITCHES.md, B.2.)
        let fees: Vec<Option<HoldingFee>> = (0..a.legs.len()).map(|i| a.fee_of(i)).chain((0..o.legs.len()).map(|i| o.fee_of(i))).collect();
        let fees = if fees.iter().any(|f| f.is_some()) { fees } else { vec![] };
        // Each side's birth and time (docs/DESIGN-LAYOUT-W3.md, "As built, build BIRTH").
        let ya = merged_side((a.birth[0], a.a_cooldown), (o.birth[0], o.a_cooldown), by.a_signs())?;
        let yb = merged_side((a.birth[1], a.b_cooldown), (o.birth[1], o.b_cooldown), by.b_signs())?;
        Ok(Bilateral {
            legs,
            fees,
            a_margin: a.a_margin + o.a_margin,
            b_margin: a.b_margin + o.b_margin,
            cooldown: will,
            a_counter_margin: a.a_counter_margin.checked_add(o.a_counter_margin).ok_or_else(|| Error::Invalid("a counter margin overflows".into()))?,
            b_counter_margin: a.b_counter_margin.checked_add(o.b_counter_margin).ok_or_else(|| Error::Invalid("a counter margin overflows".into()))?,
            birth: [ya.0, yb.0],
            count: a.legs_n() + o.legs_n() + MARK * (a.count / MARK),
            a_cooldown: ya.1,
            b_cooldown: yb.1,
            ..a.clone()
        })
    }
}

/// What a net leaves (`KpfBiNet`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BilateralNet {
    /// The position goes on.
    Goes(Bilateral),
    /// The two legs were all the position had and cancel whole: it ends, A paid `pay_a` at the last output and B
    /// `pay_b` at the one before (each 0 or from `PAY_MIN`: a due below it is added to the other side's).
    Ends { pay_a: i64, pay_b: i64 },
}

/// The combined leg's entry of two legs of one direction, sizes `sa`, `sb` at the entries `ea`, `eb`: the greatest price `ep`
/// at which the summed size is worth no more than the two at their entries, and `r`, what the two are worth beyond it
/// (`KpfBiNet`; `None` where no price of the limit `lim` is such, or the arithmetic overflows).
pub fn merge_entry(sa: i64, ea: i64, sb: i64, eb: i64, scale: i64, lim: i64) -> Option<(i64, i64)> {
    let s = sa.checked_add(sb)?;
    if scale <= 0 || s <= 0 {
        return None;
    }
    let w = worth(sa, ea, scale).checked_add(worth(sb, eb, scale))?;
    // floor(s p / scale) <= w  <=>  s p < (w + 1) scale  <=>  p <= ((w + 1) scale - 1) / s.
    let ep = (((w as i128 + 1) * scale as i128 - 1) / s as i128).min(i64::MAX as i128) as i64;
    if ep <= 0 || ep > lim || s / scale > MARGIN_MAX / lim - 1 {
        return None;
    }
    let we = worth(s, ep, scale);
    (we <= w && worth(s, ep + 1, scale) > w).then_some((ep, w - we))
}

/// A counter margin `c` less its share of what cancels (R7): the share `s = (cancel / k) BPS / (w / k)` basis points, `k =
/// w / 2^49 + 1` so that no product passes 64 bits, taken off rounded down (toward the side that asked it). A
/// `cancel` of nothing leaves it.
pub fn scaled(c: i64, cancel: i64, w: i64) -> i64 {
    if cancel <= 0 || w <= 0 {
        return c;
    }
    let k = w / (1i64 << 49) + 1;
    let s = ((cancel / k) * BPS) / (w / k);
    c - (c / BPS) * s - ((c % BPS) * s) / BPS
}

/// What a side is left unpaid by a position at the prices `p` (one a leg): its raw due (its margin and its gain
/// there) beyond the pot (docs/DESIGN-STEP2-LEGS.md 3.2: never grows by a merge).
pub fn unpaid(a: &Bilateral, side: i64, p: &[i64]) -> i64 {
    let gain: i64 = a.legs.iter().zip(p).map(|(l, x)| crate::thin::leg_gain_at(l, *x)).sum();
    let raw = if side == SIDE_A { a.a_margin + gain } else { a.b_margin - gain };
    (raw - a.pot()).max(0)
}

/// What a side is due of a position at the prices `p`: its raw due held to the pot.
pub fn due_at(a: &Bilateral, side: i64, p: &[i64]) -> i64 {
    due_at_t(a, side, p, 0)
}

/// What a side is due of a position at the prices `p` and the time `t0` (review T38a-4): as `due_at`, with each leg's
/// holding fee owed to `t0` in A's gain.
pub fn due_at_t(a: &Bilateral, side: i64, p: &[i64], t0: i64) -> i64 {
    let gain: i64 = a.legs.iter().enumerate().zip(p).map(|((i, l), x)| crate::thin::leg_gain_at(l, *x) + a.fee_of(i).map(|f| f.a_gain(l, t0)).unwrap_or(0)).sum();
    let raw = if side == SIDE_A { a.a_margin + gain } else { a.b_margin - gain };
    raw.clamp(0, a.pot())
}

impl Bilateral {
    /// `KpfBiNet`: the legs at `ia < ib` (of one market, each of direction 1 or 2) offset or combined in this position
    /// holding `held`, landed at `landed`, with an input that landed at `f_landed`; `ep` the combined leg's entry (0 for
    /// an offset); `by`: who signs (`true` both, any times; `false` nobody, both sides' times nothing or even; one side
    /// alone, its own time nothing or even), and unless both sign the input landed two max delays after the position
    /// (review T32-3). Refuses what the script refuses, a margin below nothing among it.
    #[allow(clippy::too_many_arguments)]
    pub fn net(&self, held: i64, ia: usize, ib: usize, ep: i64, landed: i64, f_landed: i64, by: impl Into<By>) -> Result<BilateralNet> {
        let by = by.into();
        let bad = |why: &str| no(format!("KpfBiNet refuses it: {why}"));
        let n = self.legs_n();
        if !(2..=6).contains(&n) || self.legs.len() as i64 != n {
            return bad("the position has two to six legs, all shown");
        }
        if ia >= ib || ib as i64 >= n {
            return bad("the two legs are named first before second, within the position");
        }
        if self.has_fee() {
            return bad("a leg carries a holding fee: KpfBiNet shows legs of 111 bytes alone");
        }
        let (la, lb) = (self.legs[ia], self.legs[ib]);
        if Bilateral::head_of(&la) != Bilateral::head_of(&lb) {
            return bad("the two legs are not of one market, committee, scale and limit");
        }
        if ![LONG, SHORT].contains(&la.dir) || ![LONG, SHORT].contains(&lb.dir) {
            return bad("a leg is not long or short (1 or 2)");
        }
        let (sc, lim) = (la.scale, la.price_max);
        let (mut na, mut nb): (Option<XLeg>, Option<XLeg>) = (None, None);
        let (d, cancel);
        if la.dir == lb.dir {
            let size = la.size.checked_add(lb.size).ok_or_else(|| Error::Invalid("the size overflows".into()))?;
            if sc <= 0 || lim <= 0 || size / sc > MARGIN_MAX / lim - 1 {
                return bad("the combined size is beyond the bound a leg is held to");
            }
            let w = worth(la.size, la.entry, sc) + worth(lb.size, lb.entry, sc);
            let we = worth(size, ep, sc);
            if ep <= 0 || ep > lim || we > w || worth(size, ep + 1, sc) <= w {
                return bad("the entry is not the greatest price at which the sum is worth no more than the two");
            }
            na = Some(XLeg { size, entry: ep, ..la });
            d = if la.dir == LONG { we - w } else { w - we };
            cancel = 0;
        } else {
            if ep != 0 {
                return bad("an offset states no entry (0)");
            }
            let u = la.size.min(lb.size);
            let (el, es) = if la.dir == LONG { (la.entry, lb.entry) } else { (lb.entry, la.entry) };
            let (wes, wel) = (worth(u, es, sc), worth(u, el, sc));
            d = wes - wel;
            cancel = wes + wel;
            if la.size > u {
                na = Some(XLeg { size: la.size - u, ..la });
            }
            if lb.size > u {
                nb = Some(XLeg { size: lb.size - u, ..lb });
            }
        }
        let mut after = vec![];
        let mut wt: i64 = 0;
        for (i, l) in self.legs.iter().enumerate() {
            wt = wt.checked_add(worth(l.size, l.entry, l.scale)).ok_or_else(|| Error::Invalid("the notional overflows".into()))?;
            if i == ia {
                after.extend(na);
            } else if i == ib {
                after.extend(nb);
            } else {
                after.push(*l);
            }
        }
        if held < self.pot() {
            return bad("the position holds less than its two margins");
        }
        let (mut am, mut bm) = (self.a_margin + d, self.b_margin - d);
        if am < 0 || bm < 0 {
            return bad("a margin would fall below nothing: a debt the other legs' gains might pay is not forgiven");
        }
        if let Some(why) = parity_refusal(self.a_cooldown % 2 != 0, self.b_cooldown % 2 != 0, by, "net") {
            return bad(why);
        }
        if f_landed < self.cooldown {
            return bad("no input shown landed at or after the position cooldown");
        }
        if by != By::Both && self.cooldown != 0 && f_landed < landed.saturating_add(self.t.late_daa.saturating_mul(2)) {
            return bad("no input shown landed two max delays after the position did: only both signatures respend a position that carries a position cooldown sooner");
        }
        let will = self.cooldown.max(landed.checked_add(2 * self.t.late_daa).ok_or_else(|| Error::Invalid("the time overflows".into()))?);
        if after.is_empty() {
            if am < PAY_MIN {
                bm += am;
                am = 0;
            }
            if bm < PAY_MIN {
                am += bm;
                bm = 0;
            }
            return Ok(BilateralNet::Ends { pay_a: am, pay_b: bm });
        }
        let (ca, cb) = (scaled(self.a_counter_margin, cancel, wt), scaled(self.b_counter_margin, cancel, wt));
        Ok(BilateralNet::Goes(Bilateral { count: after.len() as i64 + MARK * (self.count / MARK), legs: after, a_margin: am, b_margin: bm, cooldown: will, a_counter_margin: ca, b_counter_margin: cb, ..self.clone() }))
    }

    /// The pairs a tool nets in this position, in its order (the paper's 3.3: opposite directions first, then the same direction,
    /// until one leg a market): the first pair of one market of opposite directions, else of the same direction.
    pub fn net_pair(&self) -> Option<(usize, usize)> {
        let n = self.legs.len();
        let pairs = || (0..n).flat_map(move |i| (i + 1..n).map(move |j| (i, j)));
        let same_head = |i: usize, j: usize| Bilateral::head_of(&self.legs[i]) == Bilateral::head_of(&self.legs[j]) && [LONG, SHORT].contains(&self.legs[i].dir) && [LONG, SHORT].contains(&self.legs[j].dir);
        pairs().find(|(i, j)| same_head(*i, *j) && self.legs[*i].dir != self.legs[*j].dir).or_else(|| pairs().find(|(i, j)| same_head(*i, *j)))
    }

    /// The entry a net of the pair `(ia, ib)` states: the combined leg's (`merge_entry`) for one direction, 0 for an offset.
    pub fn net_entry(&self, ia: usize, ib: usize) -> Option<i64> {
        let (la, lb) = (self.legs.get(ia)?, self.legs.get(ib)?);
        if la.dir != lb.dir {
            return Some(0);
        }
        merge_entry(la.size, la.entry, lb.size, lb.entry, la.scale, la.price_max).map(|(ep, _)| ep)
    }
}

// ================================================================ step 3: the offered side (docs/DESIGN-STEP3-OFFERED.md 2; its last
// section, review T33, holds over the sections above it)
//
// A participant leaves a bilateral position without its counterparty's signature: it signs once a note offering its side
// (`KpfOfferPlaceBilateral.place`, through an anchor of tag 28, beside the position and not spending it); whoever pays
// takes the side by its own signature (`KpfOfferTakeBilateral.take`), with no price read. The note's hash `h` leaves out
// both margins, the position cooldown and the other side's cooldown, so that additions and the stayer's statements leave
// it standing (2.1); the leaver is paid the price, the margin added since the offer and the note's coins less the gift.

/// The first tag of the note of an offered side (2.1): no other object's state begins with `i9(31)`.
pub const OFFER_TAG: i64 = 31;
/// The expiry the tool writes where none is said: one hour of DAA (2.1, open question 5).
pub const OFFER_EXPIRY_DEFAULT: i64 = 36_000;
/// The least max delay the tool takes or lists an offered side of (4.2, review T33's Q14): at 0 no statement lands in
/// time, and additions respend the position every block.
pub const OFFER_MAX_DELAY_MIN: i64 = 50;

/// The note of an offered side (2.1). Its state is `blake2b(i9(31) + push(h) + push(key) + i9(side) + i9(base) +
/// i9(price) + i9(gift) + push(to) + i9(expiry))`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BilateralOffer {
    /// The position's hash with both margins, the position cooldown and the other side's cooldown written as zeros
    /// (`Bilateral::offer_hash`).
    pub h: [u8; 32],
    /// The leaver's key: the side's, which the taking reads at the side's place.
    pub key: [u8; 32],
    /// 1 (A) or 2 (B).
    pub side: i64,
    /// The side's margin when offered: the taking is refused below it, and margin above it goes back to the leaver.
    pub base: i64,
    /// What the taker pays the leaver.
    pub price: i64,
    /// What the taker keeps of the note's coins.
    pub gift: i64,
    /// The one key that takes it, or 32 zero bytes for anyone.
    pub to: [u8; 32],
    /// The DAA from which anyone refunds it (soft: the taking is not refused after it); 0: none.
    pub expiry: i64,
}

impl BilateralOffer {
    pub fn hash(&self) -> [u8; 32] {
        blake2b(&[i9(OFFER_TAG), p33(&self.h), p33(&self.key), i9(self.side), i9(self.base), i9(self.price), i9(self.gift), p33(&self.to), i9(self.expiry)].concat())
    }

    /// What the note holds at the least (`KpfOfferPlaceBilateral.place` rule 7, review T33's Q13): its gift and a
    /// note's least together, so that the leaver is paid a note's least or more.
    pub fn least(&self) -> i64 {
        self.gift.saturating_add(NOTE_MIN)
    }

    /// Whether anyone may take it (`to` is 32 zero bytes).
    pub fn anyone(&self) -> bool {
        self.to == [0; 32]
    }

    /// The ranges `place` asks (`offer_place_refusal` of a note holding its least).
    pub fn check(&self) -> Result<()> {
        match offer_place_refusal(self, self.least()) {
            Some(why) => no(format!("KpfOfferPlaceBilateral refuses it: {why}")),
            None => Ok(()),
        }
    }

    /// Whether the note is of the position `x`: its hash is `x`'s at its side, and its key `x`'s at that side.
    pub fn of_position(&self, x: &Bilateral) -> bool {
        x.key_of(self.side) == Some(self.key) && x.offer_hash(self.side).is_ok_and(|h| h == self.h)
    }

    /// `KpfOfferPlaceBilateral.refund`: anyone refunds this note holding `value`; `landed` is the DAA of the input the
    /// transaction shows (a note with an expiry), `age` the age its input is held to (a note of none). Returns (what the
    /// leaver is paid at the note's index, what the sender keeps): all the note holds less `PAY_MIN`, and `PAY_MIN`.
    pub fn refunded(&self, value: i64, landed: i64, age: i64) -> Result<(i64, i64)> {
        match offer_refund_refusal(self, value, landed, age) {
            Some(why) => no(format!("KpfOfferPlaceBilateral refuses it: {why}")),
            None => Ok((value - PAY_MIN, PAY_MIN)),
        }
    }

    /// The effective entry of an offered side of one leg (review T33's Q11): `e + (price - gift - base) / units` a whole
    /// unit where the side is long, `e - ...` where it is short: what the taker pays beyond the margin it receives,
    /// spread over the units. `None` of a side of several legs (shown as equity against price) or out of range. Of a
    /// leg with a holding fee it counts nothing owed: `effective_entry_at`.
    pub fn effective_entry(&self, x: &Bilateral) -> Option<i64> {
        self.effective_entry_at(x, 0)
    }

    /// The effective entry at `t0` (review T38a-4): as `effective_entry`, with the holding fee owed to `t0` counted, a
    /// whole unit: a fee the side owes raises what its taker pays, one owed to it lowers it.
    pub fn effective_entry_at(&self, x: &Bilateral, t0: i64) -> Option<i64> {
        let [l] = x.legs.as_slice() else { return None };
        if l.size <= 0 || l.scale <= 0 || ![LONG, SHORT].contains(&l.dir) {
            return None;
        }
        let long = (l.dir == LONG) == (self.side == SIDE_A);
        let g = x.fee_of(0).map(|f| f.a_gain(l, t0)).unwrap_or(0) as i128;
        let g = if self.side == SIDE_A { g } else { -g };
        let extra = (self.price as i128 - self.gift as i128 - self.base as i128 - g) * l.scale as i128 / l.size as i128;
        let e = if long { l.entry as i128 + extra } else { l.entry as i128 - extra };
        i64::try_from(e).ok()
    }

    /// Whether the side offered is long (of a position of one leg; `None` of several).
    pub fn side_long(&self, x: &Bilateral) -> Option<bool> {
        let [l] = x.legs.as_slice() else { return None };
        Some((l.dir == LONG) == (self.side == SIDE_A))
    }
}

/// Why `KpfOfferPlaceBilateral.place` refuses the note `o` holding `value` (`None`: it takes it, the leaver's signature
/// and the anchor aside), in the script's order.
pub fn offer_place_refusal(o: &BilateralOffer, value: i64) -> Option<&'static str> {
    if o.side != SIDE_A && o.side != SIDE_B {
        return Some("a side is 1 (A) or 2 (B)");
    }
    if ![o.base, o.price, o.gift].iter().all(|v| (0..=MARGIN_MAX).contains(v)) {
        return Some("a price, a gift and the margin read are 0 to MARGIN_MAX");
    }
    if !(0..LOCK_TIME_THRESHOLD).contains(&o.expiry) {
        return Some("an expiry is a time below the lock-time threshold, or 0");
    }
    if value < o.least() {
        return Some("a note holds its gift and a note's least, the two together, at the least");
    }
    None
}

/// Why `KpfOfferPlaceBilateral.refund` refuses to refund the note `o` holding `value` (`None`: it takes it), with an
/// input shown that landed at `landed` (a note with an expiry) and the note's input held to the age `age` (one of none).
pub fn offer_refund_refusal(o: &BilateralOffer, value: i64, landed: i64, age: i64) -> Option<&'static str> {
    let due = if o.expiry > 0 { o.expiry < LOCK_TIME_THRESHOLD && landed >= o.expiry } else { o.expiry == 0 && age >= IDLE_DAA };
    if !due {
        return Some("the note is refunded from its expiry, or after 90 days unchanged where it has none");
    }
    if value < NOTE_MIN {
        return Some("a note is refunded holding a note's least at the least");
    }
    None
}

/// The least `KpfOfferTakeBilateral` asks the leaver be paid of the note `o` holding `note_held` on the position `x`:
/// the price, the side's margin above the base (read before what the taker adds), and the note's coins less the gift.
/// `None` where the side's margin is below the base or out of range.
pub fn offer_paid_least(x: &Bilateral, o: &BilateralOffer, note_held: i64) -> Option<i64> {
    let m = match o.side {
        SIDE_A => x.a_margin,
        SIDE_B => x.b_margin,
        _ => return None,
    };
    if m < o.base {
        return None;
    }
    o.price.checked_add(m - o.base)?.checked_add(note_held.checked_sub(o.gift)?)
}

/// Why `KpfOfferTakeBilateral.take` refuses the taking of the side `o` offers, of the position `x` (holding `x.held`),
/// by the newcomer `n` adding `delta`, with an input that landed at `f_landed`, the leaver paid `paid` (`None`: it takes
/// it, the newcomer's signature and the count of objects under the id aside), in the script's order.
pub fn offer_take_refusal(x: &Shown, o: &BilateralOffer, note_held: i64, n: [u8; 32], delta: i64, f_landed: i64, paid: i64) -> Option<String> {
    let p = x.x;
    if o.side != SIDE_A && o.side != SIDE_B {
        return Some("a side is 1 (A) or 2 (B)".into());
    }
    if !o.of_position(p) {
        return Some("the note is not of this position: its hash leaves out the two margins, the position cooldown and the other side's cooldown, and nothing else".into());
    }
    if !o.anyone() && o.to != n {
        return Some("the note names another taker".into());
    }
    if n == p.a_key || n == p.b_key {
        return Some("a side is handed to neither key of the position".into());
    }
    let m = if o.side == SIDE_A { p.a_margin } else { p.b_margin };
    if m < o.base {
        return Some("the side's margin is below what the note read".into());
    }
    if !(0..=MARGIN_MAX).contains(&delta) || m.checked_add(delta).is_none_or(|v| v > MARGIN_MAX) {
        return Some("the margin the taker adds is below nothing or takes the side's margin past MARGIN_MAX".into());
    }
    if x.held < p.pot() {
        return Some("the position holds less than its two margins: it is handed to nobody".into());
    }
    let t = p.time_of(o.side).unwrap_or(i64::MAX);
    if f_landed < t {
        return Some(format!("the side is taken no earlier than its cooldown, DAA {t}: show an input that landed at or after it"));
    }
    if offer_paid_least(p, o, note_held).is_none_or(|least| paid < least) {
        return Some("the leaver is paid less than the price, the margin added since the offer and the note's coins less the gift".into());
    }
    None
}

impl Bilateral {
    /// The hash an offer of `side` names (2.1): `blake2b(push(fixed) + m)`, `m` the 183 bytes with A's margin (67), B's
    /// margin (76), the position cooldown (85) and the other side's cooldown (175 where the side is A, 166 where B)
    /// written as zeros, the push bytes kept.
    pub fn offer_hash(&self, side: i64) -> Result<[u8; 32]> {
        let other = match side {
            SIDE_A => at::B_TIME,
            SIDE_B => at::A_TIME,
            _ => return no("a side is 1 (A) or 2 (B)"),
        };
        let mut m = self.moving();
        for k in [at::A_MARGIN, at::B_MARGIN, at::AT_WILL, other] {
            m[k..k + 8].fill(0);
        }
        Ok(blake2b(&[p33(&self.fixed_hash()), m].concat()))
    }

    /// The note that offers `side` of this position for `price`, keeping `gift` of its coins for the taker, to `to` (32
    /// zero bytes: anyone) until `expiry`: its base the side's margin now. Refused where `place` refuses it.
    pub fn offered(&self, side: i64, price: i64, gift: i64, to: [u8; 32], expiry: i64) -> Result<BilateralOffer> {
        let key = self.key_of(side).ok_or_else(|| Error::Invalid("a side is 1 (A) or 2 (B)".into()))?;
        let base = if side == SIDE_A { self.a_margin } else { self.b_margin };
        let o = BilateralOffer { h: self.offer_hash(side)?, key, side, base, price, gift, to, expiry };
        o.check()?;
        Ok(o)
    }

    /// `KpfOfferTakeBilateral.take`: the side `o` offers taken by `n`, which adds `delta` to its margin. `landed` is the DAA
    /// the position's input landed at, `f_landed` that of the input the transaction shows, `held` what the position
    /// holds, `note_held` what the note holds. The key, the side's margin (by `delta`) and the side's cooldown alone
    /// change, the cooldown written as a hand-over writes it (`passed`: the later of it and `landed` plus the max delay,
    /// its parity kept). Returns the position after and the least the leaver is paid.
    #[allow(clippy::too_many_arguments)]
    pub fn taken(&self, o: &BilateralOffer, n: [u8; 32], delta: i64, landed: i64, f_landed: i64, held: i64, note_held: i64) -> Result<(Bilateral, i64)> {
        let least = offer_paid_least(self, o, note_held).unwrap_or(i64::MAX);
        if let Some(why) = offer_take_refusal(&Shown { x: self, held, landed }, o, note_held, n, delta, f_landed, least) {
            return no(format!("KpfOfferTakeBilateral refuses it: {why}"));
        }
        let mut next = self.passed(o.side, n, landed, f_landed, held)?;
        if o.side == SIDE_A {
            next.a_margin += delta;
        } else {
            next.b_margin += delta;
        }
        Ok((next, least))
    }

    /// The tool's refusal of a taking (4.3, review T33's Q8): whether `side`, its margin raised by `delta`, stands below its
    /// maintenance and the tolerance at the prices `p` (one a leg), as a close counts it (`rate_up(w, mmr + g)` and what
    /// it keeps whole): the stayer may liquidate it at a grid time up to a max delay before the taking. `None` where the
    /// prices are not one a leg or the side is not 1 or 2.
    pub fn short_of_maintenance(&self, side: i64, delta: i64, p: &[i64]) -> Option<bool> {
        debug_assert!(!self.has_fee(), "a position with a holding fee: short_of_maintenance_at");
        self.short_of_maintenance_at(side, delta, p, 0)
    }

    /// `short_of_maintenance` at the time `t0` (a holding fee counted to it).
    pub fn short_of_maintenance_at(&self, side: i64, delta: i64, p: &[i64], t0: i64) -> Option<bool> {
        if p.len() != self.legs.len() || self.legs.is_empty() {
            return None;
        }
        let mut x = self.clone();
        match side {
            SIDE_A => x.a_margin = x.a_margin.checked_add(delta)?,
            SIDE_B => x.b_margin = x.b_margin.checked_add(delta)?,
            _ => return None,
        }
        let rows = x.trace_at(p, t0);
        let last = rows.last()?;
        let (w, e) = last.asked(side);
        Some(x.due_by(side, last) < rate_up(w, x.t.mmr_bps + x.t.g_bps) + e)
    }
}

// ================================================================ the holding fee (docs/DESIGN-SWITCHES.md, Part B, the
// bilateral half; B.9's first piece)
//
// A leg's holding fee is one signed number, a unit a day, that its two sides agree at its entry: above zero the long pays
// the short, below zero the short pays the long. Two orders agree it by signing one template of 210 bytes, the 201 of
// the terms and the fee `k` in hundredths of a basis point (a fee book, B.2 (b)); `KpfOrderMatchHoldingFee` turns it into
// the unit's fee at the match's price, rounded down, and writes the leg of 129 bytes: the 111, the fee and `from`, the
// later of the two orders' landings. A statement's row counts the fee to its time `t0` in A's gain
// (`KpfBiAnswerRowHoldingFee`); a withdrawal pays it, the second chain moving `from` by the whole ticks paid. The count
// carries a flag, `n + MARK (2 + m)`, so that no built script merges or nets such a position.

/// The length of a bilateral leg with a holding fee: the 111 bytes, the fee a unit a day and `from`, each a push of 8.
pub const FEE_LEG_LEN: usize = 129;
/// The most a leg's `k`, and an order's fee, says in size, in hundredths of a basis point: 500 basis points a day, a
/// twentieth of the price (the founder's word of 8 December 2026, so that a thin market can pay for liquidity; 50
/// before). The unit's fee a match writes is held besides to the market's limit over `FEE_PM`, as every script that
/// reads a fee leg holds it (`fee_leg_ok`): 500 basis points a day at a price a tenth of the limit or below
/// (docs/DESIGN-ONE-BOOK.md, 14).
pub const FEE_K_MAX: i64 = 50_000;
/// A fee leg's unit fee is the market's limit over this at the most in size (`fee_leg_ok`, the matches, the row's and
/// the net's twins): with a leg an eighth of a leg's bound, a day's fee of the leg is `MARGIN_MAX / 1,600` at the most.
pub const FEE_PM: i64 = 200;

/// What a match of a fee on a market whose limit is `price_max`, above `PRICE_CAP`, is refused with (review IR20-5).
pub fn fee_cap_refused(price_max: i64) -> String {
    format!("a leg with a holding fee is written only on a market whose limit is {} sompi a unit (a million KAS, the most the tool writes) or below, so that every sum its fee enters stays within 64 bits: this market's is {price_max}", crate::state::PRICE_CAP)
}

/// What an order's file of ten numbers is refused with: of a library written before the first landing was carried.
pub const ORDER_TEN_NUMBERS: &str = "an order of a library written before 9 December 2026 (ten numbers, no first landing): this build sends nothing for it; it is cancelled with the tool of its build (docs/DESIGN-ONE-BOOK.md, \"As built, the corrections of review IR20\")";

/// An order of eleven numbers, written before its seed (docs/DESIGN-LAYOUT-W3.md, "As built, build BIRTH"): no library
/// of this build reads it.
pub const ORDER_ELEVEN_NUMBERS: &str = "an order of a library written before its seed (eleven numbers, no seed): this build sends nothing for it; it is cancelled with the tool of its build (docs/DESIGN-LAYOUT-W3.md, \"As built, build BIRTH\")";

/// The unit's fee `k` writes at the price `x` on a market whose limit is `price_max`, held to `FEE_PM`: refused where
/// it is above the limit over 200 (500 basis points a day at a price above a tenth of the limit; at the limit itself,
/// 50 at the most).
pub fn unit_fee_held(x: i64, k: i64, price_max: i64) -> Result<i64> {
    let u = unit_fee(x, k)?;
    if price_max <= 0 || u.abs() > price_max / FEE_PM {
        return no(format!("a fee of {} hundredths of a basis point a day at {x} sompi a unit is {} sompi a unit a day, above the market's limit over {FEE_PM} ({}): every script that reads a fee leg refuses it; at this price the fee is at most {} hundredths of a basis point", k.abs(), u.abs(), price_max / FEE_PM, max_fee_at(x, price_max)));
    }
    Ok(u)
}

/// The most fee, in hundredths of a basis point a day, a match at the price `x` writes on a market whose limit is
/// `price_max`: `FEE_K_MAX`, and below it where the unit's fee would pass the limit over `FEE_PM`.
pub fn max_fee_at(x: i64, price_max: i64) -> i64 {
    if x <= 0 {
        return FEE_K_MAX;
    }
    let lim = (price_max / FEE_PM) as i128;
    // (The largest k whose split product at x stays within the limit over FEE_PM, at most FEE_K_MAX.)
    let mut k = (((lim + 1) * 1_000_000 - 1) / x as i128).min(FEE_K_MAX as i128) as i64;
    while k > 0 && unit_fee(x, k).map(|u| u.abs() > price_max / FEE_PM).unwrap_or(true) {
        k -= 1;
    }
    k
}

/// The flag of a holding fee in a position's count (B.3): `n + MARK (FEE_FLAG + m)`.
pub const FEE_FLAG: i64 = 2;
/// The DAA of one tick of a fee: a thousandth of a day.
pub const FEE_TICK: i64 = 864;
/// The most ticks counted between two payments: 1,000 days (an overflow bound at a withdrawal; B.3).
pub const FEE_TICKS_MAX: i64 = 1_000_000;

/// The holding fee of a bilateral leg (B.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HoldingFee {
    /// The fee a unit a day, signed and never 0: above zero the long pays the short.
    pub fee: i64,
    /// The DAA score it is counted from.
    pub from: i64,
}

impl HoldingFee {
    /// The fee a day of the leg `l`: `quoteAt(size, scale, |fee|)`, rounded down.
    pub fn day(&self, l: &XLeg) -> i64 {
        worth(l.size, self.fee.saturating_abs(), l.scale)
    }

    /// The whole ticks of 864 DAA from `from` to `t0`: 0 where `t0` is not after it, `FEE_TICKS_MAX` at the most.
    pub fn ticks(&self, t0: i64) -> i64 {
        if t0 <= self.from {
            0
        } else {
            ((t0 - self.from) / FEE_TICK).min(FEE_TICKS_MAX)
        }
    }

    /// What is owed to `t0`, rounded up (`day x ticks / 1,000`), and the fee as the second chain writes it: `from`
    /// moved by the whole ticks counted, so that the part of a tick stays owed.
    pub fn paid_to(&self, l: &XLeg, t0: i64) -> (i64, HoldingFee) {
        let (day, ticks) = (self.day(l), self.ticks(t0));
        let owed = (day / 1_000) * ticks + ((day % 1_000) * ticks + 999) / 1_000;
        (owed, HoldingFee { fee: self.fee, from: self.from + FEE_TICK * ticks })
    }

    /// Whether side A pays it on the leg `l`: A long and the fee above zero, or A short and the fee below.
    pub fn a_pays(&self, l: &XLeg) -> bool {
        (l.dir == LONG) == (self.fee > 0)
    }

    /// What it moves to A's gain at `t0`: less by what is owed where A pays, more where A is paid.
    pub fn a_gain(&self, l: &XLeg, t0: i64) -> i64 {
        let owed = self.paid_to(l, t0).0;
        if self.a_pays(l) {
            -owed
        } else {
            owed
        }
    }
}

/// The bytes of a leg as a chain folds it: its 111, and with a holding fee the fee and `from`, 129.
pub fn fee_leg_bytes(l: &XLeg, f: Option<&HoldingFee>) -> Vec<u8> {
    match f {
        None => leg_bytes(l),
        Some(f) => [leg_bytes(l), i9(f.fee), i9(f.from)].concat(),
    }
}

/// The chain of `legs` (each with its holding fee, or none) from `g`.
pub fn chain_of_fees(g: [u8; 32], legs: &[(XLeg, Option<HoldingFee>)]) -> [u8; 32] {
    legs.iter().fold(g, |g, (l, f)| blake2b(&[&g[..], &fee_leg_bytes(l, f.as_ref())].concat()))
}

/// Whether a leg with the holding fee `f` is within the bounds `KpfBiAnswerRowHoldingFee` holds it to (B.9, item 5;
/// review T38a-3): a futures leg (direction 1 or 2) of a scale of 1 to 10^9, a limit above zero and at most
/// `MARGIN_MAX`, an entry above zero and within the limit, a size above zero; its size an eighth of a leg's bound; its
/// fee never 0 and at most the limit over 200 in size; `from` not below zero and below the lock-time threshold.
/// Outside them a row of the leg is wrong.
pub fn fee_leg_ok(l: &XLeg, f: &HoldingFee) -> bool {
    (l.dir == LONG || l.dir == SHORT)
        && l.scale > 0
        && l.scale <= SCALE_MAX
        && l.price_max > 0
        && l.price_max <= MARGIN_MAX
        && l.entry > 0
        && l.entry <= l.price_max
        && l.size > 0
        && l.size / l.scale <= (MARGIN_MAX / l.price_max - 1) / 8
        && f.fee != 0
        && f.fee.checked_abs().is_some_and(|v| v <= l.price_max / 200)
        && (0..LOCK_TIME_THRESHOLD).contains(&f.from)
}

/// Whether the sums of a trace of the position, at any prices within its markets' limits and with the most fee a row
/// counts (1,000 days of each fee leg), stay within 64 bits: `legs_sum_ok` with each fee's term (B.3, "Bounds"). The
/// tool states on no position beyond it.
pub fn fee_sums_ok(a: &Bilateral) -> bool {
    a.legs
        .iter()
        .enumerate()
        .try_fold(0i64, |s, (i, l)| {
            if l.scale <= 0 {
                return None;
            }
            let w = (l.size / l.scale).checked_add(1)?.checked_mul(l.price_max)?;
            let f = match a.fee_of(i) {
                None => 0,
                Some(f) => (l.size / l.scale).checked_add(1)?.checked_mul(f.fee.checked_abs()?)?.checked_mul(1_000)?.checked_add(1)?,
            };
            s.checked_add(w)?.checked_add(f)
        })
        .is_some()
}

/// The row after `before` for the leg `l` (with the holding fee `f`, or none) at the price `a` in a statement of the
/// time `t0`; `left_out`: the statement leaves the leg out. Of a leg with no fee, `thin::row_after`. Of a leg with a
/// fee (`KpfBiAnswerRowHoldingFee`, B.9 items 7 and 8): A's gain is the futures leg's, less what is owed to `t0` where A
/// pays and more where A is paid; the notional of each side the leg's worth; the chain the 129 bytes; the second chain
/// the leg at its new entry with `from` moved by the whole ticks counted, or the one before where the leg leaves.
pub fn fee_row_after(before: &Row, l: &XLeg, f: Option<&HoldingFee>, a: i64, left_out: bool, t0: i64) -> Row {
    fee_row_after_cut(before, l, f, a, left_out, 0, t0)
}

/// `fee_row_after` of the leg a statement cuts by `u` units (docs/DESIGN-LAYOUT-W3.md, 3.1; 0: none): the second chain
/// has the leg with `size - u` units at its new entry (and its clock moved); the sums are of the whole leg.
#[allow(clippy::too_many_arguments)]
pub fn fee_row_after_cut(before: &Row, l: &XLeg, f: Option<&HoldingFee>, a: i64, left_out: bool, u: i64, t0: i64) -> Row {
    let Some(f) = f else { return crate::thin::row_after_cut(before, l, a, left_out, u) };
    let (w, we) = (l.worth(a), l.worth(l.entry));
    let d = if l.dir == LONG { w - we } else { we - w };
    let (_, next) = f.paid_to(l, t0);
    let h = if left_out { before.h } else { blake2b(&[&before.h[..], &fee_leg_bytes(&XLeg { entry: a, size: l.size - u, ..*l }, Some(&next))].concat()) };
    Row { a, gain: before.gain + (d + f.a_gain(l, t0)), wa: before.wa + w, wb: before.wb + w, ea: before.ea, eb: before.eb, tk: 0, g: blake2b(&[&before.g[..], &fee_leg_bytes(l, Some(f))].concat()), h }
}

/// `fee_row_after_cut` of a row before that a stater wrote (review IR26-1), as `KpfBiAnswerRowHoldingFee` computes it:
/// each sum the row before's plus the leg's, the cut leg's units `size - u`; `None` where one passes 64 bits, which fails
/// the script whatever verdict it is given.
#[allow(clippy::too_many_arguments)]
pub fn fee_row_after_cut_checked(before: &Row, l: &XLeg, f: Option<&HoldingFee>, a: i64, left_out: bool, u: i64, t0: i64) -> Option<Row> {
    let Some(f) = f else { return crate::thin::row_after_cut_checked(before, l, a, left_out, u) };
    let (w, we) = (l.worth(a), l.worth(l.entry));
    let d = if l.dir == LONG { w - we } else { we - w };
    let (_, next) = f.paid_to(l, t0);
    let (gain, wa, wb) = (engine::add(before.gain, d + f.a_gain(l, t0))?, engine::add(before.wa, w)?, engine::add(before.wb, w)?);
    let left = engine::sub(l.size, u)?;
    let h = if left_out { before.h } else { blake2b(&[&before.h[..], &fee_leg_bytes(&XLeg { entry: a, size: left, ..*l }, Some(&next))].concat()) };
    Some(Row { a, gain, wa, wb, ea: before.ea, eb: before.eb, tk: 0, g: blake2b(&[&before.g[..], &fee_leg_bytes(l, Some(f))].concat()), h })
}

/// `KpfBiAnswerRowHoldingFee`'s verdict of the row `row` of a statement of the time `t0`, opened by the chain `prev` and
/// the leg `l` with the fee `f`: `None` where they do not open the row's chain (the script takes neither verdict). A
/// row that carries the seed of every chain is wrong (`KpfStmtAnswerRow` answers it so, with no leg). The row is right
/// where `prev` is the chain of the row before, the price is above zero and within the limit, the leg is within its
/// bounds (`fee_leg_ok`), the leg that leaves is what the statement says of it, and the row is `fee_row_after`'s.
pub fn fee_row_judged(prev: &[u8; 32], l: &XLeg, f: &HoldingFee, before: &Row, row: &Row, leave: Option<(crate::reserve::Head, i64)>, t0: i64) -> Option<bool> {
    fee_row_judged_cut(prev, l, f, before, row, leave, None, t0)
}

/// `fee_row_judged` of a row a statement cuts (`cut`: the scale it says and its cut u; docs/DESIGN-LAYOUT-W3.md, 3.1):
/// wrong where the scale is not the leg's or u is not above nothing and below the size; else the second chain has the
/// leg cut.
#[allow(clippy::too_many_arguments)]
pub fn fee_row_judged_cut(prev: &[u8; 32], l: &XLeg, f: &HoldingFee, before: &Row, row: &Row, leave: Option<(crate::reserve::Head, i64)>, cut: Option<(i64, i64)>, t0: i64) -> Option<bool> {
    if row.g == [0; 32] {
        return Some(false);
    }
    if blake2b(&[&prev[..], &fee_leg_bytes(l, Some(f))].concat()) != row.g {
        return None;
    }
    let said = leave.is_none_or(|(head, units)| head == crate::reserve::Head::of(l) && units == crate::reserve::units_of(l));
    if !(*prev == before.g && row.a > 0 && row.a <= l.price_max && fee_leg_ok(l, f) && said) {
        return Some(false);
    }
    // (Review IR26-1: in the script's order, the sums past 64 bits failing it (`None`). Review A24A-3: a cut out of its
    // bounds is wrong and is never taken from the size.)
    let cut_ok = cut.is_none_or(|(sc, u)| sc == l.scale && u > 0 && u < l.size);
    let after = fee_row_after_cut_checked(before, l, Some(f), row.a, leave.is_some(), cut.filter(|_| cut_ok).map(|(_, u)| u).unwrap_or(0), t0)?;
    Some(cut_ok && *row == after)
}

/// The unit's fee a day of a leg whose fee is `k` (hundredths of a basis point of the match's price a unit a day, signed:
/// above zero the long pays the short) at the price `x`: the split product `(x / 10^6) |k| + ((x % 10^6) |k|) / 10^6`,
/// rounded down (never above `x / 20`), signed as `k`. Refused where `k` is out of its bounds or the fee is 0 (review
/// SW-10: never raised to 1, never written as a leg of no fee the resting order did not ask).
pub fn unit_fee(x: i64, k: i64) -> Result<i64> {
    if k == 0 || k.abs() > FEE_K_MAX {
        return no("a leg's fee is 0.01 to 500 basis points a day in size");
    }
    let a = k.abs();
    let u = (x / 1_000_000) * a + ((x % 1_000_000) * a) / 1_000_000;
    if u <= 0 {
        return no("the fee rounds to no sompi a unit at this price: no leg is written with a fee of nothing");
    }
    Ok(if k > 0 { u } else { -u })
}

/// The leg's `k` of a side that says `--fee-bps` in hundredths of a basis point `h` (what it pays a day; below zero,
/// what it is paid): a long's `h`, a short's `-h`.
pub fn fee_k_of(long: bool, h: i64) -> i64 {
    if long {
        h
    } else {
        -h
    }
}

/// Why `KpfBiMergeHoldingFee` refuses to make one position of `x1` and `x2` (`None`: it takes it, the two signatures
/// aside: both sides sign, always), with an input that landed at `f_landed` (docs/DESIGN-SWITCHES.md, B.4 and B.10 row 5;
/// "As built, Part B"). As `merge_refusal`, with these departures: one of the two carries the count's flag at the least
/// (a merge of no fee is `KpfBiMerge`'s alone); each count over `MARK` is 0 to 3 and the marks, its last bit, are equal;
/// a side's odd time and the two max delays after a landing refuse nothing, both sides signing.
pub fn merge_fee_refusal(x1: &Shown, x2: &Shown, f_landed: i64) -> Option<&'static str> {
    let (a, b) = (x1.x, x2.x);
    if a.terms() != b.terms() {
        return Some("the two positions are not of the same terms");
    }
    let turned = if (b.a_key, b.b_key) == (a.a_key, a.b_key) {
        false
    } else if (b.a_key, b.b_key) == (a.b_key, a.a_key) {
        true
    } else {
        return Some("the two positions are not of the same two keys");
    };
    if (a.t.late_daa, a.dispute_period, a.bond_bps) != (b.t.late_daa, b.dispute_period, b.bond_bps) {
        return Some("the max delay, the dispute period or the bond rate differs");
    }
    let (n1, n2) = (a.legs_n(), b.legs_n());
    if n1 < 1 || n2 < 1 || n1 + n2 > BILATERAL_LEGS_MAX as i64 {
        return Some("each position has a leg or more, and the two together six at the most");
    }
    let (k1, k2) = (a.count / MARK, b.count / MARK);
    if !(0..=1 + FEE_FLAG).contains(&k1) || !(0..=1 + FEE_FLAG).contains(&k2) || k1 % 2 != k2 % 2 {
        return Some("the two marks differ (or a count over 1,000 is not 0 to 3): only positions of equal marks are merged");
    }
    if !a.flagged() && !b.flagged() {
        return Some("neither position carries the flag of a holding fee: KpfBiMerge merges them, never this twin");
    }
    if a.legs.is_empty() || b.legs.len() as i64 != n2 {
        return Some("the legs shown are not the positions'");
    }
    let head = Bilateral::head_of(a.legs.last().expect("a leg"));
    if k1 % 2 == 0 && b.legs.iter().any(|l| Bilateral::head_of(l) != head) {
        return Some("without the mark the legs are of one market: every order behind a position said market-only");
    }
    if x1.held < a.pot() || x2.held < b.pot() {
        return Some("a position holds less than its two margins");
    }
    let o = if turned { b.turned() } else { b.clone() };
    if a.a_margin.checked_add(o.a_margin).is_none_or(|v| v > MARGIN_MAX) || a.b_margin.checked_add(o.b_margin).is_none_or(|v| v > MARGIN_MAX) {
        return Some("a summed margin is above MARGIN_MAX");
    }
    if [a.cooldown, b.cooldown, a.a_cooldown, a.b_cooldown, b.a_cooldown, b.b_cooldown].iter().any(|t| f_landed < *t) {
        return Some("no input shown landed at or after both position cooldowns and the four side cooldowns");
    }
    None
}

impl Bilateral {
    /// `KpfBiMergeHoldingFee`: `x1` and `x2` made one, both sides signing: as `merge`, each leg keeping its fee and its clock
    /// (the turn flips a leg's direction and keeps its fee, so the same key pays), the count with the mark and the flag,
    /// each side's birth and time as `merged_side` writes them for a side that signs (2 more: both sign), and the
    /// position cooldown the later of both and of each landing and two max delays.
    pub fn merge_fee(x1: &Shown, x2: &Shown, f_landed: i64) -> Result<Bilateral> {
        if let Some(why) = merge_fee_refusal(x1, x2, f_landed) {
            return no(format!("KpfBiMergeHoldingFee refuses it: {why}"));
        }
        let (a, b) = (x1.x, x2.x);
        let o = if (b.a_key, b.b_key) == (a.a_key, a.b_key) { b.clone() } else { b.turned() };
        let late2 = a.t.late_daa.checked_mul(2).ok_or_else(|| Error::Invalid("the time overflows".into()))?;
        let will = a.cooldown.max(b.cooldown).max(x1.landed.checked_add(late2).ok_or_else(|| Error::Invalid("the time overflows".into()))?).max(x2.landed.checked_add(late2).ok_or_else(|| Error::Invalid("the time overflows".into()))?);
        let mut legs = a.legs.clone();
        legs.extend(o.legs.iter().copied());
        let fees: Vec<Option<HoldingFee>> = (0..a.legs.len()).map(|i| a.fee_of(i)).chain((0..o.legs.len()).map(|i| o.fee_of(i))).collect();
        let fees = if fees.iter().any(|f| f.is_some()) { fees } else { vec![] };
        // Each side's birth and time (docs/DESIGN-LAYOUT-W3.md, "As built, build BIRTH").
        let ya = merged_side((a.birth[0], a.a_cooldown), (o.birth[0], o.a_cooldown), true)?;
        let yb = merged_side((a.birth[1], a.b_cooldown), (o.birth[1], o.b_cooldown), true)?;
        Ok(Bilateral {
            legs,
            fees,
            a_margin: a.a_margin + o.a_margin,
            b_margin: a.b_margin + o.b_margin,
            cooldown: will,
            a_counter_margin: a.a_counter_margin.checked_add(o.a_counter_margin).ok_or_else(|| Error::Invalid("a counter margin overflows".into()))?,
            b_counter_margin: a.b_counter_margin.checked_add(o.b_counter_margin).ok_or_else(|| Error::Invalid("a counter margin overflows".into()))?,
            birth: [ya.0, yb.0],
            count: a.legs_n() + o.legs_n() + MARK * ((a.count / MARK) % 2 + FEE_FLAG),
            a_cooldown: ya.1,
            b_cooldown: yb.1,
            ..a.clone()
        })
    }

    /// The mask of a position's legs as `KpfBiMergeHoldingFee` shows the second's: bit i set where leg i carries a fee.
    pub fn fee_mask(&self) -> i64 {
        (0..self.legs.len()).filter(|i| self.fee_of(*i).is_some()).map(|i| 1i64 << i).sum()
    }
}

/// What a day's fee `c` owes over `k` ticks (`c x k / 1,000`), rounded up or down, as `KpfBiNetHoldingFee` counts it.
pub fn fee_owes(c: i64, k: i64, up: bool) -> i64 {
    (c / 1_000) * k + ((c % 1_000) * k + if up { 999 } else { 0 }) / 1_000
}

/// What a net of a pair of legs moves by their holding fees and writes of them (`Bilateral::net_fee`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct NetFees {
    /// What moves to A's margin: the earlier clock's payment, and what the cancelled units owe each other to `t`.
    pub to_a: i64,
    /// The merged leg's fee where the two legs are of one direction (`None`: no fee).
    pub merged: Option<HoldingFee>,
    /// Of the earlier clock: what its leg's units pay to the later clock (A-signed: above zero where A pays).
    pub early: i64,
    /// What the cancelled units owe each other a day on balance, A-signed, and what of it is paid to `t`.
    pub cancelled: (i64, i64),
}

/// The fee part of `KpfBiNetHoldingFee` (docs/DESIGN-SWITCHES.md, "T38's findings corrected, and the net's twin") for the
/// legs `la`, `lb` of one market with the fees `fa`, `fb`, `u` the units that cancel (opposite directions) or the summed
/// size (one direction), signed `by`, `t` the time the cancelled units are paid to (0 where none), `f_landed` what the
/// input shown landed at. Each sum is rounded against its payer unless its payee signs. `Err`: why the script refuses.
#[allow(clippy::too_many_arguments)]
pub fn net_fees(la: &XLeg, fa: Option<HoldingFee>, lb: &XLeg, fb: Option<HoldingFee>, u: i64, t: i64, f_landed: i64, by: By) -> std::result::Result<NetFees, &'static str> {
    let beyond = "a fee's sum is beyond what is counted";
    let same = la.dir == lb.dir;
    let sc = la.scale;
    for f in [fa, fb].iter().flatten() {
        if f.fee == 0 {
            return Err("a leg of 129 bytes carries a fee of nothing");
        }
        if f_landed < f.from {
            return Err("no input shown landed at or after both fee legs' clocks");
        }
    }
    // (What each leg is charged a day, of its whole size or of the units that cancel; above zero where A pays.)
    let q = |l: &XLeg, f: Option<HoldingFee>| -> Option<i64> {
        let Some(f) = f else { return Some(0) };
        let c = worth(if same { l.size } else { u }, f.fee.checked_abs()?, sc);
        Some(if f.a_pays(l) { c } else { -c })
    };
    let (qa, qb) = (q(la, fa).ok_or(beyond)?, q(lb, fb).ok_or(beyond)?);
    let rl = fa.map(|f| f.from).unwrap_or(0).max(fb.map(|f| f.from).unwrap_or(0));
    // (Rounded up, against the payer, unless the payee signs; A pays where the sum is above zero.)
    let up = |q: i64| !((q > 0 && by.b_signs()) || (q < 0 && by.a_signs()));
    let mut out = NetFees::default();
    if let (Some(x), Some(y)) = (fa, fb) {
        let (qe, gap) = if y.from < x.from { (qb, x.from - y.from) } else { (qa, y.from - x.from) };
        let u_ = up(qe);
        let g = (gap + if u_ { FEE_TICK - 1 } else { 0 }) / FEE_TICK;
        if g > FEE_TICKS_MAX {
            return Err("the two fee legs' clocks are more than a million ticks apart");
        }
        let h = fee_owes(qe.abs(), g, u_);
        out.early = if qe > 0 { h } else { -h };
        out.to_a = -out.early;
    }
    if same {
        if t != 0 {
            return Err("no time is read where the two legs are of one direction: t is 0");
        }
        let qs = qa.checked_add(qb).ok_or(beyond)?;
        if qs != 0 {
            let cs = qs.abs();
            let size = u;
            if size <= 0 || sc <= 0 || la.price_max <= 0 || size / sc > (MARGIN_MAX / la.price_max - 1) / 8 {
                return Err("with a fee the merged leg is an eighth of a leg's bound at the most");
            }
            // (The least unit that charges the summed units no less a day, or where the payee signs the greatest that
            // charges no more: `floor(size u / scale)` against `cs`.)
            let fu = if up(qs) {
                ((cs as i128 * sc as i128 + size as i128 - 1) / size as i128) as i64
            } else {
                (((cs as i128 + 1) * sc as i128 - 1) / size as i128).min(i64::MAX as i128) as i64
            };
            if fu < 1 {
                return Err("the merged leg's fee a unit rounds to nothing while the two legs' days do not");
            }
            if fu > la.price_max / 200 {
                return Err("the merged leg's fee a unit is above the limit over 200");
            }
            let fee = if (la.dir == LONG) == (qs > 0) { fu } else { -fu };
            out.merged = Some(HoldingFee { fee, from: rl });
        }
    } else {
        let qc = qa.checked_add(qb).ok_or(beyond)?;
        out.cancelled = (qc, 0);
        if qc == 0 {
            if t != 0 {
                return Err("the cancelled units owe each other nothing on balance: no time is read, t is 0");
            }
        } else {
            if t < rl || t > f_landed {
                return Err("t is at or after the later clock and not after the input shown landed");
            }
            if (qc > 0 && !by.b_signs()) || (qc < 0 && !by.a_signs()) {
                return Err("the cancelled units owe a fee on balance: the side it is paid to signs, for an early t costs it");
            }
            let tk = ((t - rl) / FEE_TICK).min(FEE_TICKS_MAX);
            let j = fee_owes(qc.abs(), tk, false);
            out.cancelled.1 = j;
            out.to_a -= if qc > 0 { j } else { -j };
        }
    }
    Ok(out)
}

impl Bilateral {
    /// `KpfBiNetHoldingFee`: the legs at `ia < ib` of a position under the count's flag of a holding fee netted or
    /// combined as `net` does (its price part is `KpfBiNet`'s), with their fees (`net_fees`): `t` the time the cancelled
    /// units owe each other to (0 where they owe nothing on balance), `by` who signs (as `net`, and the side a fee on
    /// balance is paid to where `t` is read). The position keeps the count's flag, also where no fee leg is left.
    #[allow(clippy::too_many_arguments)]
    pub fn net_fee(&self, held: i64, ia: usize, ib: usize, ep: i64, t: i64, landed: i64, f_landed: i64, by: impl Into<By>) -> Result<BilateralNet> {
        Ok(self.net_fee_full(held, ia, ib, ep, t, landed, f_landed, by)?.0)
    }

    /// `net_fee`, with what the fees moved and wrote (`NetFees`).
    #[allow(clippy::too_many_arguments)]
    pub fn net_fee_full(&self, held: i64, ia: usize, ib: usize, ep: i64, t: i64, landed: i64, f_landed: i64, by: impl Into<By>) -> Result<(BilateralNet, NetFees)> {
        let by = by.into();
        let bad = |why: &str| no(format!("KpfBiNetHoldingFee refuses it: {why}"));
        let n = self.legs_n();
        if !(2..=6).contains(&n) || self.legs.len() as i64 != n {
            return bad("the position has two to six legs, all shown");
        }
        if !self.flagged() || self.count / MARK > 1 + FEE_FLAG {
            return bad("the position carries no flag of a holding fee: KpfBiNet nets it, never this twin");
        }
        if ia >= ib || ib as i64 >= n {
            return bad("the two legs are named first before second, within the position");
        }
        let (la, lb) = (self.legs[ia], self.legs[ib]);
        if Bilateral::head_of(&la) != Bilateral::head_of(&lb) {
            return bad("the two legs are not of one market, committee, scale and limit");
        }
        if ![LONG, SHORT].contains(&la.dir) || ![LONG, SHORT].contains(&lb.dir) {
            return bad("a leg is not long or short (1 or 2)");
        }
        if parity_refusal(self.a_cooldown % 2 != 0, self.b_cooldown % 2 != 0, by, "net").is_some() {
            return bad("a side's time is odd: the position was stated on, and only the other side's key, or both, nets it");
        }
        let (sc, lim) = (la.scale, la.price_max);
        let (fa, fb) = (self.fee_of(ia), self.fee_of(ib));
        let (mut na, mut nb): (Option<(XLeg, Option<HoldingFee>)>, Option<(XLeg, Option<HoldingFee>)>) = (None, None);
        let (d, cancel, u);
        if la.dir == lb.dir {
            let size = la.size.checked_add(lb.size).ok_or_else(|| Error::Invalid("the size overflows".into()))?;
            if sc <= 0 || lim <= 0 || size / sc > MARGIN_MAX / lim - 1 {
                return bad("the combined size is beyond the bound a leg is held to");
            }
            let w = worth(la.size, la.entry, sc) + worth(lb.size, lb.entry, sc);
            let we = worth(size, ep, sc);
            if ep <= 0 || ep > lim || we > w || worth(size, ep + 1, sc) <= w {
                return bad("the entry is not the greatest price at which the sum is worth no more than the two");
            }
            na = Some((XLeg { size, entry: ep, ..la }, None));
            d = if la.dir == LONG { we - w } else { w - we };
            (cancel, u) = (0, size);
        } else {
            if ep != 0 {
                return bad("an offset states no entry (0)");
            }
            u = la.size.min(lb.size);
            let (el, es) = if la.dir == LONG { (la.entry, lb.entry) } else { (lb.entry, la.entry) };
            let (wes, wel) = (worth(u, es, sc), worth(u, el, sc));
            d = wes - wel;
            cancel = wes + wel;
            if la.size > u {
                na = Some((XLeg { size: la.size - u, ..la }, fa));
            }
            if lb.size > u {
                nb = Some((XLeg { size: lb.size - u, ..lb }, fb));
            }
        }
        let fees = match net_fees(&la, fa, &lb, fb, u, t, f_landed, by) {
            Ok(v) => v,
            Err(why) => return bad(why),
        };
        if let Some((_, f)) = na.as_mut().filter(|_| la.dir == lb.dir) {
            *f = fees.merged;
        }
        let mut after: Vec<(XLeg, Option<HoldingFee>)> = vec![];
        let mut wt: i64 = 0;
        for (i, l) in self.legs.iter().enumerate() {
            wt = wt.checked_add(worth(l.size, l.entry, l.scale)).ok_or_else(|| Error::Invalid("the notional overflows".into()))?;
            if i == ia {
                after.extend(na);
            } else if i == ib {
                after.extend(nb);
            } else {
                after.push((*l, self.fee_of(i)));
            }
        }
        if held < self.pot() {
            return bad("the position holds less than its two margins");
        }
        let moved = d.checked_add(fees.to_a).ok_or_else(|| Error::Invalid("a margin overflows".into()))?;
        let (mut am, mut bm) = (self.a_margin + moved, self.b_margin - moved);
        if am < 0 || bm < 0 {
            return bad("a margin would fall below nothing: a debt the other legs' gains might pay is not forgiven");
        }
        if f_landed < self.cooldown {
            return bad("no input shown landed at or after the position cooldown");
        }
        if by != By::Both && self.cooldown != 0 && f_landed < landed.saturating_add(self.t.late_daa.saturating_mul(2)) {
            return bad("no input shown landed two max delays after the position did: only both signatures respend a position that carries a position cooldown sooner");
        }
        let will = self.cooldown.max(landed.checked_add(2 * self.t.late_daa).ok_or_else(|| Error::Invalid("the time overflows".into()))?);
        if after.is_empty() {
            if am < PAY_MIN {
                bm += am;
                am = 0;
            }
            if bm < PAY_MIN {
                am += bm;
                bm = 0;
            }
            return Ok((BilateralNet::Ends { pay_a: am, pay_b: bm }, fees));
        }
        let (ca, cb) = (scaled(self.a_counter_margin, cancel, wt), scaled(self.b_counter_margin, cancel, wt));
        let legs: Vec<XLeg> = after.iter().map(|(l, _)| *l).collect();
        let fees_after: Vec<Option<HoldingFee>> = after.iter().map(|(_, f)| *f).collect();
        let fees_after = if fees_after.iter().any(|f| f.is_some()) { fees_after } else { vec![] };
        Ok((BilateralNet::Goes(Bilateral { count: legs.len() as i64 + MARK * (self.count / MARK), legs, fees: fees_after, a_margin: am, b_margin: bm, cooldown: will, a_counter_margin: ca, b_counter_margin: cb, ..self.clone() }), fees))
    }

    /// The pairs a tool nets in a position with a holding fee, as `net_pair`, with the time a pair's cancelled units
    /// are paid to where they owe each other a fee on balance (`now`), else 0.
    pub fn net_fee_time(&self, ia: usize, ib: usize, now: i64) -> i64 {
        let (Some(la), Some(lb)) = (self.legs.get(ia), self.legs.get(ib)) else { return 0 };
        if la.dir == lb.dir {
            return 0;
        }
        let u = la.size.min(lb.size);
        match net_fees(la, self.fee_of(ia), lb, self.fee_of(ib), u, 0, i64::MAX, By::Both) {
            Ok(f) if f.cancelled.0 == 0 => 0,
            Err(_) | Ok(_) => now,
        }
    }
}
