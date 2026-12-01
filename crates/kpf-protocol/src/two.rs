//! Accounts of two users, step 1 (docs/DESIGN-BILATERAL-STEP1.md; its section 10 holds over the sections above it;
//! the mandate is docs/DESIGN-BILATERAL.md 13): the model of an order of two, of the match that makes two crossing
//! orders an account of two of one futures leg (`KpfTMatch2`), of margin added by anyone (`KpfTAdd2`), and of an
//! order taken off or ended (`KpfTOff2`). Every amount a script checks is computed here with the scripts' integer
//! arithmetic, so that a test can hold the two to each other.
//!
//! Nothing here touches the 138-byte position, the covered account (171) or their readers (`thin`, `covered`,
//! `aobj`): an account of two is a form of its own, 183 bytes of moving part, told apart by its length alone.
//! The whole module is of the cargo feature `two` (review S1: in no library of the default build).

use crate::committee::blake2b;
use crate::cross::{Cross, XLeg, XTerms, MARGIN_MAX, SIDE_A, SIDE_B};
use crate::error::{Error, Result};
use crate::state::{int8, sm8, BPS, LOCK_TIME_THRESHOLD, LONG, SCALE_MAX, SHORT};
use crate::thin::{leg_bytes, leg_kind_ok, leg_size_ok, legs_sum_ok, LATE_AGAIN, LEGS_MAX, ORDER_SIZE_MAX, WINDOW_MAX};

pub use crate::reserve::NOTE_MIN;

/// The moving part of an account of two: the 138 form's 138 bytes (84..93 the time at will) and 45 more.
pub const TWO_MOVING_LEN: usize = 183;
/// The template two orders share: the terms, the leg's head, the three periods.
pub const TWO_TEMPLATE_LEN: usize = 201;
/// The first tag of an order of two's state.
pub const ORDER_TAG: i64 = 26;
/// An order of no end that stood unchanged this long (90 days at ten blocks a second) is ended by anyone.
pub const IDLE_DAA: i64 = 77_760_000;
/// The least a used-up order pays back to its owner at its own index; below, the sender's.
pub const PAY_MIN: i64 = 10_000_000;
/// The scale of the rates (`BPS`).
pub const RATE_MAX: i64 = BPS;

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
    pub const A_CUSHION: usize = 121;
    pub const B_CUSHION: usize = 130;
    pub const A_PRICE: usize = 139;
    pub const B_PRICE: usize = 148;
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

/// `floor(n x / scale)`, as `KpfTMeet` and `KpfTMatch2` compute it (no product exceeds 64 bits within a leg's bound).
pub fn worth(n: i64, x: i64, scale: i64) -> i64 {
    (n / scale) * x + (n % scale) * (x / scale) + ((n % scale) * (x % scale)) / scale
}

/// `ceil(w rate / BPS)` (`KpfTStepEnd`'s `rate_up`).
pub fn rate_up(w: i64, rate: i64) -> i64 {
    (w / BPS) * rate + ((w % BPS) * rate + BPS - 1) / BPS
}

/// The cushion an order's `ask` asks of the worth `w`: the ask, or the maintenance rate where that is more, rounded up.
pub fn cushion(w: i64, ask: i64, mmr: i64) -> i64 {
    rate_up(w, ask.max(mmr))
}

/// The price a cushion `c` promises over `n` units from `x`: `d = floor(c scale / n)`; the long's (A's) is `x + d`,
/// at most the market's limit; the short's (B's) is `x - d`, not below zero (3.3; rounded toward the cushion).
pub fn promised(long_side: bool, x: i64, c: i64, n: i64, scale: i64, price_max: i64) -> i64 {
    let d = (c / n) * scale + ((c % n) * scale) / n;
    if long_side {
        (x + d).min(price_max)
    } else {
        (x - d).max(0)
    }
}

/// `n / left` of `v`, rounded down; all of it at `n = left` (`KpfTMatch.share`).
pub fn share(v: i64, n: i64, left: i64) -> i64 {
    (v / left) * n + ((v % left) * n) / left
}

// ---------------------------------------------------------------- the template

/// What two orders must share to meet: the terms, the leg's market, committee, scale and price limit, and the
/// account's lateness (the terms'), dispute period and bond rate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TwoTemplate {
    pub t: XTerms,
    pub market: [u8; 32],
    pub committee: [u8; 32],
    pub scale: i64,
    pub price_max: i64,
    pub dispute_daa: i64,
    pub bond_bps: i64,
}

impl TwoTemplate {
    /// The 201 bytes: terms (0..90), `push(market) push(committee)` and the scale (at 157) and the price limit (at
    /// 166), then the lateness (at 175), the dispute period (184) and the bond rate (193).
    pub fn bytes(&self) -> Vec<u8> {
        [terms_bytes(&self.t), p33(&self.market), p33(&self.committee), i9(self.scale), i9(self.price_max), i9(self.t.late_daa), i9(self.dispute_daa), i9(self.bond_bps)].concat()
    }

    pub fn hash(&self) -> [u8; 32] {
        blake2b(&self.bytes())
    }

    /// Reads `bytes` back, refusing anything that is not exactly a template (a lateness not the terms' among it).
    pub fn from_bytes(b: &[u8]) -> Result<TwoTemplate> {
        let bad = |why: &str| Error::Decode(format!("not a template of an order of two: {why}"));
        if b.len() != TWO_TEMPLATE_LEN {
            return Err(bad("it is 201 bytes"));
        }
        let t = terms_read(&b[..90]).ok_or_else(|| bad("the terms"))?;
        if b[90] != 0x20 || b[123] != 0x20 || [156, 165, 174, 183, 192].iter().any(|i| b[*i] != 0x08) {
            return Err(bad("a push"));
        }
        let v = |i: usize| int8(&b[i..i + 8]);
        let tpl = TwoTemplate { t, market: b[91..123].try_into().expect("32"), committee: b[124..156].try_into().expect("32"), scale: v(157), price_max: v(166), dispute_daa: v(184), bond_bps: v(193) };
        if v(175) != t.late_daa {
            return Err(bad("its lateness is not the terms'"));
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

    /// What `KpfTMatch2` asks of the template (3.2 rows 7 and 8, and the maintenance rate of review S8): the
    /// scale and the price limit, the periods, the lateness. The leg's bound for `n` units is `leg_ok`.
    pub fn script_check(&self) -> Result<()> {
        if !(self.scale > 0 && self.scale <= SCALE_MAX && self.price_max > 0) {
            return no("the template's scale is 1 to 10^9 and its price limit above zero");
        }
        if !(1..=RATE_MAX).contains(&self.t.mmr_bps) {
            return no("the template's maintenance rate is above zero and at most 10,000 basis points");
        }
        if !(0..LATE_AGAIN).contains(&self.t.late_daa) {
            return no("the template's lateness is not below zero and below 499,999,999,999");
        }
        if !(1..=WINDOW_MAX).contains(&self.dispute_daa) || !(1..=BPS).contains(&self.bond_bps) {
            return no("the template's dispute period is 1 to 864,000 DAA and its bond rate 1 to 10,000 basis points");
        }
        Ok(())
    }

    /// The leg's bound (`leg_size_ok`'s): `n / scale <= MARGIN_MAX / price_max - 1`.
    pub fn leg_ok(&self, n: i64) -> bool {
        self.scale > 0 && self.price_max > 0 && n / self.scale <= MARGIN_MAX / self.price_max - 1
    }

    /// What the tool asks besides (3.2: the terms' ranges are the tool's): the terms and the leg as a cross-margin
    /// account checks them.
    pub fn tool_check(&self) -> Result<()> {
        self.script_check()?;
        let leg = self.leg(1, 1);
        Cross { t: self.t, legs: [leg, XLeg::none()], a_key: [1; 32], b_key: [2; 32], a_margin: 0, b_margin: 0, expiry: 0 }.check()
    }
}

// ---------------------------------------------------------------- an order

/// An order of two: a user's margin and a tip for whoever moves it, waiting for the other side (2.1, with `keep` of
/// review S4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TwoOrder {
    /// The hash of its template.
    pub tpl: [u8; 32],
    pub owner: [u8; 32],
    /// `LONG` (1) or `SHORT` (2).
    pub way: i64,
    /// The units it still takes.
    pub left: i64,
    /// A long fills at it or below, a short at it or above.
    pub limit: i64,
    /// What it brings for what is left, in all.
    pub margin: i64,
    /// For whoever moves it, for what is left.
    pub tip: i64,
    /// The cushion asked of the other side, in basis points of the worth at the match's price (0: the maintenance).
    pub ask: i64,
    /// The most cushion its owner accepts to be held to, in basis points of the worth (0, or anything below the
    /// maintenance: the maintenance).
    pub keep: i64,
    /// The least a match takes of it, unless it takes all that is left.
    pub least: i64,
    /// The DAA from which anyone ends it; 0: none.
    pub end: i64,
}

/// What a match leaves of an order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TwoRest {
    /// Used up, and what it held beyond its shares is below `PAY_MIN`: the sender's.
    Nothing,
    /// Used up: this much is paid to its owner at the order's own index.
    Back(i64),
    /// What is left of it, holding this much.
    Order(TwoOrder, i64),
}

impl TwoOrder {
    /// The state: `blake2b(i9(26) + push(tpl) + push(owner) + way, left, limit, margin, tip, ask, keep, least, end)`.
    /// CHOSEN BY THE BUILDER: `keep` stands right after `ask` (review S4 names the field, not its place).
    pub fn hash(&self) -> [u8; 32] {
        blake2b(&[i9(ORDER_TAG), p33(&self.tpl), p33(&self.owner), i9(self.way), i9(self.left), i9(self.limit), i9(self.margin), i9(self.tip), i9(self.ask), i9(self.keep), i9(self.least), i9(self.end)].concat())
    }

    /// What a new order holds at the least: its margin and its tip, and a note's least.
    pub fn value(&self) -> i64 {
        (self.margin + self.tip).max(NOTE_MIN)
    }

    /// The ranges a placement asks (2.2; margin and tip at most `MARGIN_MAX`: review S8). `KpfTMatch2` asks every
    /// one again of both orders (review S2), all but the way, which it reads from the order's state.
    pub fn check(&self) -> Result<()> {
        if self.way != LONG && self.way != SHORT {
            return no("an order is long (1) or short (2)");
        }
        self.ranges()
    }

    fn ranges(&self) -> Result<()> {
        let ok = (1..=ORDER_SIZE_MAX).contains(&self.left)
            && self.limit > 0
            && (1..=MARGIN_MAX).contains(&self.margin)
            && (0..=MARGIN_MAX).contains(&self.tip)
            && (0..=RATE_MAX).contains(&self.ask)
            && (0..=RATE_MAX).contains(&self.keep)
            && (0..=ORDER_SIZE_MAX).contains(&self.least)
            && (0..LOCK_TIME_THRESHOLD).contains(&self.end);
        if ok {
            Ok(())
        } else {
            no("an order of two has 1 to 2,000,000,000 units left, a limit and a margin above zero, a margin and a tip of at most MARGIN_MAX, an ask and a keep of 0 to 10,000 basis points, a least fill of 0 to 2,000,000,000 and an end below 500,000,000,000")
        }
    }

    /// `n / left` of `v`, rounded down; all of it at `n = left`.
    pub fn share(&self, v: i64, n: i64) -> i64 {
        share(v, n, self.left)
    }

    /// Of this order holding `value`, `n` units matched: (the margin's share, the tip's share, what is left of it).
    pub fn filled(&self, value: i64, n: i64) -> Result<(i64, i64, TwoRest)> {
        let (m, f) = (self.share(self.margin, n), self.share(self.tip, n));
        let left = value - m - f;
        if left < 0 {
            return no("the order holds less than its shares of margin and tip");
        }
        let rest = if self.left - n > 0 {
            if left < NOTE_MIN {
                return no(format!("the match would leave an order holding {left} sompi, below a note's least: take all that is left of it or leave more"));
            }
            TwoRest::Order(TwoOrder { left: self.left - n, margin: self.margin - m, tip: self.tip - f, ..*self }, left)
        } else if left >= PAY_MIN {
            TwoRest::Back(left)
        } else {
            TwoRest::Nothing
        };
        Ok((m, f, rest))
    }

    /// The units of one least fill: one at the least, all that is left at the most.
    pub fn least_fill(&self) -> i64 {
        self.least.max(1).min(self.left)
    }

    /// `KpfTOff2.end`: this order holding `value` is ended by anyone; `landed` is the DAA of the input the
    /// transaction shows (an order with an end), `age` the age its input is held to (an order of no end).
    /// Returns (what its owner is paid at its index, what the sender keeps): one least fill's share of the tip
    /// (review S7), at most the value less a note's least.
    pub fn ended(&self, value: i64, landed: i64, age: i64) -> Result<(i64, i64)> {
        if self.end > 0 {
            if self.end >= LOCK_TIME_THRESHOLD || landed < self.end {
                return no(format!("the order ends at DAA {}: no input shown landed at or after it", self.end));
            }
        } else if self.end < 0 || age < IDLE_DAA {
            return no("an order of no end is ended by anyone once it stood unchanged 77,760,000 DAA (90 days)");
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

/// The tool's reading of an order's end (2.3; the frozen family's F7): from its end on, an order is its owner's to
/// have back, and the tool sends no match of it unless told (`two-match --past-end`). No script can show that a
/// time has not come, so a match of an order past its end is taken until somebody ends it (soft, as KOB's).
pub fn past_end(o: &TwoOrder, now: i64) -> bool {
    o.end > 0 && now >= o.end
}

// ---------------------------------------------------------------- an account of two

/// An account of two users (1.1): the terms and its legs (the fixed part), and a moving part of 183 bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Two {
    pub t: XTerms,
    pub legs: Vec<XLeg>,
    pub a_key: [u8; 32],
    pub b_key: [u8; 32],
    pub a_margin: i64,
    pub b_margin: i64,
    /// The time before which nothing is done on the account at will (84..93; a covered account's meaning).
    pub at_will: i64,
    pub dispute_daa: i64,
    pub bond_bps: i64,
    /// A's ask: the cushion B keeps in a take (at 121).
    pub a_cushion: i64,
    /// B's ask: the cushion A keeps in a take (at 130).
    pub b_cushion: i64,
    /// A's price: up to it A was promised B is not bust.
    pub a_price: i64,
    /// B's price: down to it B was promised A is not bust.
    pub b_price: i64,
    pub count: i64,
    pub a_time: i64,
    pub b_time: i64,
}

impl Two {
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
            i9(self.at_will),
            i9(self.t.late_daa),
            i9(self.dispute_daa),
            i9(self.bond_bps),
            i9(self.a_cushion),
            i9(self.b_cushion),
            i9(self.a_price),
            i9(self.b_price),
            i9(self.count),
            i9(self.a_time),
            i9(self.b_time),
        ]
        .concat();
        debug_assert_eq!(v.len(), TWO_MOVING_LEN);
        v
    }

    /// The root of the legs' chain: `g_0` = 32 zero bytes, `g_i = blake2b(g_(i-1) + leg_i)`.
    pub fn legs_root(&self) -> [u8; 32] {
        self.legs.iter().fold([0u8; 32], |g, l| blake2b(&[&g[..], &leg_bytes(l)].concat()))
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

    /// The pot at the bond rate, rounded down (`Position::bond`'s arithmetic).
    pub fn bond(&self) -> i64 {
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

    /// `Account::check`'s rows, the count the legs', and two keys that differ.
    pub fn check(&self) -> Result<()> {
        let bad = |why: &str| no(format!("not an account of two: {why}"));
        if self.legs.is_empty() || self.legs.len() > LEGS_MAX {
            return bad("it has one to sixty-four legs");
        }
        if self.legs.iter().any(|l| !leg_size_ok(l) || l.entry <= 0 || l.entry > l.price_max || !leg_kind_ok(l)) || !legs_sum_ok(&self.legs) {
            return bad("a leg is out of its bound");
        }
        if !(0..=MARGIN_MAX).contains(&self.a_margin) || !(0..=MARGIN_MAX).contains(&self.b_margin) || self.bond() <= 0 {
            return bad("a margin is out of range, or the pot is too small for a bond");
        }
        if !(1..=WINDOW_MAX).contains(&self.dispute_daa) || !(1..=BPS).contains(&self.bond_bps) || !(0..LATE_AGAIN).contains(&self.t.late_daa) {
            return bad("the lateness, the dispute period or the bond rate is out of range");
        }
        if self.count != self.legs.len() as i64 {
            return bad("its count of legs is not its legs'");
        }
        if self.a_key == self.b_key {
            return bad("its two keys are one: an account of one owner is no account of two");
        }
        let nonneg = [self.a_cushion, self.b_cushion, self.a_price, self.b_price];
        if nonneg.iter().any(|v| *v < 0) || [self.at_will, self.a_time, self.b_time].iter().any(|v| !(0..LOCK_TIME_THRESHOLD).contains(v)) {
            return bad("a cushion or a price is below zero, or a time is out of range");
        }
        Ok(())
    }

    /// The account of its terms (90 bytes), its legs and a moving part, refusing a moving part of any other length
    /// (1.2: the form is the length) and a lateness not the terms'.
    pub fn from_parts(terms: &[u8], legs: Vec<XLeg>, moving: &[u8]) -> Result<Two> {
        let bad = |why: &str| Error::Decode(format!("not an account of two: {why}"));
        if moving.len() != TWO_MOVING_LEN {
            return Err(bad("its moving part is 183 bytes"));
        }
        let t = terms_read(terms).ok_or_else(|| bad("its terms are ten pushed numbers"))?;
        if moving[0] != 0x20 || moving[33] != 0x20 || (0..13).any(|i| moving[66 + 9 * i] != 0x08) {
            return Err(bad("a push"));
        }
        let v = |i: usize| int8(&moving[i..i + 8]);
        if v(at::LATE) != t.late_daa {
            return Err(bad("its lateness is not the terms'"));
        }
        let a = Two {
            t,
            legs,
            a_key: moving[1..33].try_into().expect("32"),
            b_key: moving[34..66].try_into().expect("32"),
            a_margin: v(at::A_MARGIN),
            b_margin: v(at::B_MARGIN),
            at_will: v(at::AT_WILL),
            dispute_daa: v(at::DISPUTE),
            bond_bps: v(at::BOND),
            a_cushion: v(at::A_CUSHION),
            b_cushion: v(at::B_CUSHION),
            a_price: v(at::A_PRICE),
            b_price: v(at::B_PRICE),
            count: v(at::COUNT),
            a_time: v(at::A_TIME),
            b_time: v(at::B_TIME),
        };
        if a.moving() != moving {
            return Err(bad("its bytes"));
        }
        a.check()?;
        Ok(a)
    }

    /// `KpfTAdd2`: `delta` added to `side`'s margin by anyone. `landed` is the DAA the account's input landed at,
    /// `f_landed` the DAA of the input the transaction shows (at or after the time at will). The time written is
    /// the later of the time at will and `landed` plus the lateness; nothing else changes.
    pub fn added(&self, side: i64, delta: i64, landed: i64, f_landed: i64) -> Result<Two> {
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
        if f_landed < self.at_will {
            return no(format!("nothing is done on the account at will before DAA {}: show an input that landed at or after it", self.at_will));
        }
        next.at_will = self.at_will.max(landed.checked_add(self.t.late_daa).ok_or_else(|| Error::Invalid("the time overflows".into()))?);
        Ok(next)
    }

    /// What A is due at the price `x` of its one futures leg (`clamp(am + gain, 0, pot)`), for a model of the
    /// harm an addition could do: the gain is the leg's worth at `x` less at its entry (the other way for a short).
    pub fn due_a(&self, x: i64) -> i64 {
        let gain: i64 = self.legs.iter().map(|l| l.gain(x)).sum();
        (self.a_margin + gain).clamp(0, self.pot())
    }
}

/// What a close by both pays (review T28-6): the two parts are all the account holds (`held`, what its output
/// holds), so that nothing of it is left to whoever funds the close. `KpfTBoth2` holds no part to anything (the
/// two sign whatever outputs there are): this is the tool's rule, of `two_build::two_both` and `two-close`.
pub fn both_paid(held: i64, to_a: i64, to_b: i64) -> Result<()> {
    if to_a < 0 || to_b < 0 || to_a.checked_add(to_b) != Some(held) {
        return no(format!("the two parts paid ({to_a} and {to_b} sompi) are not all the account holds ({held} sompi): what is left would go to whoever funds the close"));
    }
    Ok(())
}

// ---------------------------------------------------------------- the match

/// A match of two orders of two.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TwoMatched {
    pub account: Two,
    /// The two tips' shares: whoever sends the match has them.
    pub tips: i64,
    pub long: TwoRest,
    pub short: TwoRest,
}

/// `KpfTMatch2`: a long order holding `long_value` and a short one holding `short_value`, of the template `tpl`,
/// matched for `n` units at `x`. Refuses what the script refuses (3.2, row by row, with review S2, S4 and S8).
pub fn two_match(tpl: &TwoTemplate, long: &TwoOrder, long_value: i64, short: &TwoOrder, short_value: i64, n: i64, x: i64) -> Result<TwoMatched> {
    // Row 2: one template, the long of way 1, the short of way 2.
    let h = tpl.hash();
    if long.tpl != h || short.tpl != h {
        return no("the two orders are not of this template: they do not mean the same account");
    }
    if long.way != LONG || short.way != SHORT {
        return no("a match takes a long order and a short one");
    }
    // Row 3 (C22): two keys.
    if long.owner == short.owner {
        return no("the two orders are one key's: an account of one owner is no account of two");
    }
    // S2: every range again, of both.
    long.ranges()?;
    short.ranges()?;
    // Row 5.
    if n <= 0 || n > long.left || n > short.left {
        return no("the units matched are above zero and within what both orders have left");
    }
    for o in [long, short] {
        if n < o.least && n != o.left {
            return no(format!("an order takes at least {} units a match, or all {} it has left", o.least, o.left));
        }
    }
    // Row 6.
    if x <= 0 || x > long.limit || x < short.limit || x > tpl.price_max {
        return no(format!("the price is above zero, not above the long's limit ({}), not below the short's ({}) and within the market's", long.limit, short.limit));
    }
    // Rows 7 and 8, S8.
    tpl.script_check()?;
    if !tpl.leg_ok(n) {
        return no("the leg is beyond what is computed at its market's limit");
    }
    let mmr = tpl.t.mmr_bps;
    // Row 9.
    let (am, lf, lrest) = long.filled(long_value, n)?;
    let (bm, sf, srest) = short.filled(short_value, n)?;
    // Row 10.
    if am <= 0 || bm <= 0 {
        return no("a share of margin would be nothing: the units matched are too few");
    }
    if am + bm < NOTE_MIN {
        return no("the account would hold less than a note's least");
    }
    // Row 11: the cushions at max(ask, mmr), rounded up.
    let w = worth(n, x, tpl.scale);
    let (ca, cb) = (cushion(w, long.ask, mmr), cushion(w, short.ask, mmr));
    if bm < ca || am < cb {
        return no(format!("a side brings less than the cushion the other asks (the long asks {ca} and is offered {bm}; the short asks {cb} and is offered {am})"));
    }
    // S4: no side is held to more than it keeps.
    if short.ask.max(mmr) > long.keep.max(mmr) || long.ask.max(mmr) > short.keep.max(mmr) {
        return no("an order would be held to more cushion than its owner accepts (its keep)");
    }
    let account = Two {
        t: tpl.t,
        legs: vec![tpl.leg(n, x)],
        a_key: long.owner,
        b_key: short.owner,
        a_margin: am,
        b_margin: bm,
        at_will: 0,
        dispute_daa: tpl.dispute_daa,
        bond_bps: tpl.bond_bps,
        a_cushion: ca,
        b_cushion: cb,
        a_price: promised(true, x, ca, n, tpl.scale, tpl.price_max),
        b_price: promised(false, x, cb, n, tpl.scale, tpl.price_max),
        count: 1,
        a_time: 0,
        b_time: 0,
    };
    account.check()?;
    Ok(TwoMatched { account, tips: lf + sf, long: lrest, short: srest })
}

// ---------------------------------------------------------------- the objects, as a tool keeps them

/// An object of two, as a file holds its state (the chain holds its hash).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TwoObj {
    Order(TwoOrder),
    Account(Two),
}

impl TwoObj {
    pub fn hash(&self) -> [u8; 32] {
        match self {
            TwoObj::Order(o) => o.hash(),
            TwoObj::Account(a) => a.hash(),
        }
    }

    pub fn kind(&self) -> &'static str {
        match self {
            TwoObj::Order(_) => "order of two",
            TwoObj::Account(_) => "account of two",
        }
    }

    /// Kind 26 an order (its template's hash, the owner's key, nine pushed numbers); kind 27 an account (its 90
    /// bytes of terms, a count of legs, 111 bytes a leg, the 183 bytes).
    pub fn encode(&self) -> Vec<u8> {
        match self {
            TwoObj::Order(o) => [vec![26], o.tpl.to_vec(), o.owner.to_vec(), [o.way, o.left, o.limit, o.margin, o.tip, o.ask, o.keep, o.least, o.end].iter().flat_map(|v| i9(*v)).collect()].concat(),
            TwoObj::Account(a) => [vec![27], a.terms(), vec![a.legs.len() as u8], a.legs.iter().flat_map(leg_bytes).collect(), a.moving()].concat(),
        }
    }

    pub fn decode(b: &[u8]) -> Result<TwoObj> {
        let bad = |why: &str| Error::Decode(format!("not the state of an object of two: {why}"));
        let (kind, rest) = b.split_first().ok_or_else(|| bad("empty"))?;
        match kind {
            26 => {
                if rest.len() != 64 + 81 || (0..9).any(|i| rest[64 + 9 * i] != 0x08) {
                    return Err(bad("an order's length"));
                }
                let v = |i: usize| int8(&rest[64 + 9 * i + 1..64 + 9 * i + 9]);
                let o = TwoOrder { tpl: rest[..32].try_into().expect("32"), owner: rest[32..64].try_into().expect("32"), way: v(0), left: v(1), limit: v(2), margin: v(3), tip: v(4), ask: v(5), keep: v(6), least: v(7), end: v(8) };
                o.check()?;
                Ok(TwoObj::Order(o))
            }
            27 => {
                if rest.len() < 91 {
                    return Err(bad("an account's length"));
                }
                let k = rest[90] as usize;
                if rest.len() != 91 + 111 * k + TWO_MOVING_LEN {
                    return Err(bad("an account's length"));
                }
                let legs = rest[91..91 + 111 * k].chunks(111).map(crate::thin::leg_read).collect::<Option<Vec<_>>>().ok_or_else(|| bad("a leg"))?;
                Ok(TwoObj::Account(Two::from_parts(&rest[..90], legs, &rest[91 + 111 * k..])?))
            }
            _ => Err(bad("unknown kind")),
        }
    }
}
