//! A reserve on either side, the first piece (docs/DESIGN-RESERVE-EITHER-SIDE.md, section 9): the shape's entry and
//! end, uncalled, with part payments to a key. A bilateral position whose sides each keep their margin in it or behind
//! a reserve of their own: the 183 bytes of a bilateral position and two pushes, each side's reserve id or 32 zero
//! bytes (249 bytes; both zero is the 183-byte form, which nothing here touches). The model of an order of this form
//! (tag 32), of the match that writes such a position (`KpfOrderMatchBehind`) and of each reserve's take of the leg
//! (`KpfResTakeLeg`), of a close and a liquidation and their end (`KpfBiStateBehind`, `KpfBiAnswerCloseBehind`), of
//! the note an end writes (kind 33) and of its payer (`KpfResApplyLeftBilateral`). Every amount a script checks is
//! computed here with the scripts' integer arithmetic, so that a test holds the two to each other.

use crate::bilateral::{fee_leg_bytes, fee_leg_ok, rate_up, share, stater_of, worth, Bilateral, BilateralOffer, BilateralTerms, FeeTerms, HoldingFee, FEE_FLAG, MARK, PAY_MIN, RATE_MAX};
use crate::committee::blake2b;
use crate::cross::{XLeg, MARGIN_MAX, SIDE_A, SIDE_B};
use crate::error::{Error, Result};
use crate::reserve::{gross_rate_up, Reserve, ReserveRow, RowHead, NOTE_MIN, RESERVE_ROWS};
use crate::state::{sm8, BPS, LOCK_TIME_THRESHOLD, LONG, SHORT};
use crate::thin::{leg_bytes, Out, Outs, Pointed, PosWithdraw, Row, Statement, KIND_POSITION_CLOSE, KIND_POSITION_LIQUIDATE, ORDER_SIZE_MAX};

/// What the position holds for each side behind, and what a side behind's order takes for each match: the least of the
/// note its end writes (RE-8: at 0.2 KAS a match of two sides behind with both orders resting is not minable).
pub const BEHIND_LEAST: i64 = 100_000_000;
/// The tag of an order of this form; tag 26 stays coins only (RE-3).
pub const ORDER_BEHIND_TAG: i64 = 32;
/// The kind of a note of this form, after `push(sid)`.
pub const NOTE_BEHIND: i64 = 33;
/// The first number of every ledger note.
const NOTE_TAG: i64 = 12;
/// What a direction adds where the order takes a side behind (21 long, 22 short).
pub const TAKES_BEHIND: i64 = 20;
/// What a direction adds with the mark (11 long, 12 short; 31 and 32 taking a side behind): its position may be merged
/// across markets with others of the same two keys and reserves whose orders all carried it.
pub const ORDER_MARK: i64 = 10;
/// The moving part of a position of this form.
pub const EITHER_MOVING_LEN: usize = 249;
/// What the count adds where side A's order took a side behind, and where side B's did.
pub const K_A: i64 = 10_000;
pub const K_B: i64 = 20_000;
/// No reserve: a side in the position.
pub const NONE: [u8; 32] = [0; 32];
/// The mark of the fixed part of a position of several legs: `blake2b(terms + push(root) + i9(LEGS_TAG))`, so that no
/// script of a position of one leg rebuilds it (docs/DESIGN-RESERVE-EITHER-SIDE.md, "Several legs").
pub const LEGS_TAG: i64 = 34;
/// The most legs a position has.
pub const LEGS_MAX: usize = 6;

fn p33(h: &[u8; 32]) -> Vec<u8> {
    [&[0x20][..], h].concat()
}

fn i9(v: i64) -> Vec<u8> {
    [&[0x08][..], &sm8(v)].concat()
}

fn no<T>(why: impl Into<String>) -> Result<T> {
    Err(Error::Invalid(why.into()))
}

// ---------------------------------------------------------------- an order

/// An order of this form: a tag-26 order's fields and the reserve behind its side (`NONE`: the side in the position).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EitherOrder {
    pub tpl: [u8; 32],
    pub owner: [u8; 32],
    pub sid: [u8; 32],
    /// 1 or 2, long or short, the other side in the position; 21 or 22, the other side may be behind.
    pub direction: i64,
    pub left: i64,
    pub price: i64,
    /// A side in the position: its margin for what is left. A side behind: the leasts it brings, one a match.
    pub margin: i64,
    pub tip: i64,
    pub counter_margin: i64,
    pub margin_cap: i64,
    pub min_fill: i64,
    pub expiry: i64,
}

/// What a match leaves of an order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EitherRest {
    /// Used up, what it held beyond its shares below `PAY_MIN`: the sender's.
    Nothing,
    /// Used up: paid to its owner at its index.
    Back(i64),
    /// What rests of it, holding this much.
    Order(EitherOrder, i64),
}

impl EitherOrder {
    /// The nine numbers after the `sid`, pushes of 8 bytes: what the match and the take are shown of it (81 bytes).
    pub fn numbers(&self) -> Vec<u8> {
        [self.direction, self.left, self.price, self.margin, self.tip, self.counter_margin, self.margin_cap, self.min_fill, self.expiry].iter().flat_map(|v| i9(*v)).collect()
    }

    pub fn hash(&self) -> [u8; 32] {
        blake2b(&[i9(ORDER_BEHIND_TAG), p33(&self.tpl), p33(&self.owner), p33(&self.sid), self.numbers()].concat())
    }

    pub fn behind(&self) -> bool {
        self.sid != NONE
    }

    /// The side it takes: 1 long, 2 short.
    pub fn side_way(&self) -> i64 {
        self.direction % 10
    }

    /// Whether it takes a side behind (21 or 22, 31 or 32).
    pub fn takes_behind(&self) -> bool {
        self.direction > TAKES_BEHIND
    }

    /// Whether it carries the mark (10 more: 11, 12, 31, 32): its position may be merged across markets.
    pub fn marked(&self) -> bool {
        (self.direction / ORDER_MARK) % 2 == 1
    }

    /// What a new order holds at the least: its margin and its tip, a note's least at the least.
    pub fn value(&self) -> i64 {
        (self.margin + self.tip).max(NOTE_MIN)
    }

    /// The ranges `KpfOrderMatchBehind` asks again of an order (all a placement asks but the direction's link to its sid).
    fn ranges(&self) -> Result<()> {
        let margin_ok = if self.behind() { (BEHIND_LEAST..=MARGIN_MAX).contains(&self.margin) } else { (1..=MARGIN_MAX).contains(&self.margin) };
        let ok = (1..=ORDER_SIZE_MAX).contains(&self.left)
            && self.price > 0
            && margin_ok
            && (0..=MARGIN_MAX).contains(&self.tip)
            && (0..=RATE_MAX).contains(&self.counter_margin)
            && (0..=RATE_MAX).contains(&self.margin_cap)
            && (0..=ORDER_SIZE_MAX).contains(&self.min_fill)
            && (0..LOCK_TIME_THRESHOLD).contains(&self.expiry);
        if ok {
            Ok(())
        } else {
            no("an order of this form has 1 to 2,000,000,000 units left, a limit above zero, a margin above zero (a side behind: one least of 1 KAS or more), a margin and a tip of at most MARGIN_MAX, a counter margin and a margin cap of 0 to 10,000 basis points, a min fill of 0 to 2,000,000,000 and an expiry below 500,000,000,000")
        }
    }

    /// `KpfOrderPlaceBehind`'s checks: a direction of 1, 2, 21 or 22, each 10 more with the mark; a side in the
    /// position takes a side behind (an order that does not is of tag 26); the ranges.
    pub fn check(&self) -> Result<()> {
        if ![1, 2, 11, 12, 21, 22, 31, 32].contains(&self.direction) {
            return no("an order of this form is long (1) or short (2), or long (21) or short (22) taking a side behind, each 10 more with the mark");
        }
        if !self.behind() && !self.takes_behind() {
            return no("an order of a side in the position that takes no side behind is an order of tag 26 (coins only)");
        }
        self.ranges()
    }

    /// The units a match of `n` leaves, and what it holds: a side in the position brings its share of margin, a side
    /// behind one least; each its share of the tip. `value` is what the order's output holds.
    pub fn filled(&self, value: i64, n: i64) -> Result<(i64, i64, EitherRest)> {
        let (m, f) = if self.behind() { (BEHIND_LEAST, share(self.tip, n, self.left)) } else { (share(self.margin, n, self.left), share(self.tip, n, self.left)) };
        let rest = value - m - f;
        if rest < 0 {
            return no("the order holds less than what the match takes of it");
        }
        if self.left - n > 0 {
            if rest < NOTE_MIN {
                return no("what rests of an order holds a note's least");
            }
            if self.behind() && self.margin - m < BEHIND_LEAST {
                return no("what rests of a side behind's order keeps one least or more, so that it can match again (RE-8)");
            }
            let o = EitherOrder { left: self.left - n, margin: self.margin - m, tip: self.tip - f, ..*self };
            return Ok((m, f, EitherRest::Order(o, rest)));
        }
        Ok((m, f, if rest >= PAY_MIN { EitherRest::Back(rest) } else { EitherRest::Nothing }))
    }
}

// ---------------------------------------------------------------- the position

/// A position of this form: the 183 bytes of a bilateral position (`x`; its count `1 + K_A kA + K_B kB`) and each
/// side's reserve id (`NONE`: in the position).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Either {
    pub x: Bilateral,
    pub sid_a: [u8; 32],
    pub sid_b: [u8; 32],
}

impl Either {
    pub fn sid_of(&self, side: i64) -> [u8; 32] {
        if side == SIDE_A {
            self.sid_a
        } else {
            self.sid_b
        }
    }

    pub fn behind(&self, side: i64) -> bool {
        self.sid_of(side) != NONE
    }

    /// The number of sides behind.
    pub fn nb(&self) -> i64 {
        self.behind(SIDE_A) as i64 + self.behind(SIDE_B) as i64
    }

    pub fn margin_of(&self, side: i64) -> i64 {
        if side == SIDE_A {
            self.x.a_margin
        } else {
            self.x.b_margin
        }
    }

    /// The 249 bytes.
    pub fn moving(&self) -> Vec<u8> {
        [self.x.moving(), p33(&self.sid_a), p33(&self.sid_b)].concat()
    }

    /// Its fixed part: of one leg, its terms and its leg's chain (as a bilateral position's); of several, the mark more.
    pub fn fixed(&self) -> [u8; 32] {
        if self.x.legs.len() >= 2 {
            blake2b(&[self.x.terms(), p33(&self.x.legs_root()), i9(LEGS_TAG)].concat())
        } else {
            self.x.fixed_hash()
        }
    }

    pub fn hash(&self) -> [u8; 32] {
        blake2b(&[p33(&self.fixed()), self.moving()].concat())
    }

    /// What its output holds: the margins and a least for each side behind.
    pub fn pot(&self) -> i64 {
        self.x.a_margin + self.x.b_margin + BEHIND_LEAST * self.nb()
    }

    /// The form's own rules: one or two ids, not the same; no margin of a side behind; one to six legs, as many as its
    /// count says, of one market unless the count carries the mark.
    pub fn check(&self) -> Result<()> {
        if self.nb() == 0 {
            return no("a position with no side behind is the 183-byte form");
        }
        if self.sid_a == self.sid_b {
            return no("the two sides are behind two reserves, not one");
        }
        if (self.behind(SIDE_A) && self.x.a_margin != 0) || (self.behind(SIDE_B) && self.x.b_margin != 0) {
            return no("a side behind has no margin in the position");
        }
        let n = self.x.legs.len();
        if !(1..=LEGS_MAX).contains(&n) || self.x.count % MARK != n as i64 {
            return no("a position of this form has one to six legs, as many as its count says");
        }
        // (The count's flag of a holding fee, `2 MARK`, and the mark, `MARK`: a leg with a fee stands under the flag, and
        // the flag stays once the position had a fee leg. docs/DESIGN-RESERVE-EITHER-SIDE.md, "The holding fee" and
        // "Legs of several markets".)
        let flag = (self.x.count % K_A) / MARK;
        if flag > FEE_FLAG + 1 {
            return no("a position of this form carries the mark or not, and the flag of a holding fee or not");
        }
        if (!self.x.fees.is_empty() && self.x.fees.len() != n) || (self.x.has_fee() && flag < FEE_FLAG) {
            return no("its fees are one a leg or none, and a leg with a fee stands under the count's flag");
        }
        if (0..n).any(|i| self.x.fee_of(i).is_some_and(|f| !fee_leg_ok(&self.x.legs[i], &f))) {
            return no("a leg's holding fee is out of its bounds");
        }
        let head = crate::bilateral::Bilateral::head_of(&self.x.legs[0]);
        if !self.marked() && self.x.legs.iter().any(|l| crate::bilateral::Bilateral::head_of(l) != head) {
            return no("the legs of a position of this form without the mark are of one market");
        }
        Ok(())
    }

    /// The position as a statement of `kind` on `side` at `t0` binds it: the stater's time written.
    pub fn bound(&self, kind: i64, side: i64, t0: i64) -> Either {
        Either { x: self.x.bound(kind, side, t0), ..self.clone() }
    }

    /// What a file keeps of it: the terms (90 bytes), its legs (111 each, 129 with a holding fee) and the moving part
    /// (249).
    pub fn file_bytes(&self) -> Vec<u8> {
        [self.x.terms(), (0..self.x.legs.len()).flat_map(|i| self.x.leg_bytes_at(i)).collect(), self.moving()].concat()
    }

    /// The position a file keeps at the start of `b`, and its length: of one to six legs, the first that reads back.
    pub fn read_prefix(b: &[u8]) -> Option<(Either, usize)> {
        (1..=LEGS_MAX).find_map(|k| {
            let (_, _, at) = legs_read(b.get(90..)?, k)?;
            let n = 90 + at + EITHER_MOVING_LEN;
            b.get(..n).and_then(|p| Either::from_file_bytes(p).ok()).map(|e| (e, n))
        })
    }

    /// The position a file keeps, read back (refused where the bytes are not a position of this form).
    pub fn from_file_bytes(b: &[u8]) -> Result<Either> {
        let bad = |why: &str| Error::Decode(format!("not a position with a side behind a reserve: {why}"));
        if b.len() < 90 + 111 + EITHER_MOVING_LEN {
            return Err(bad("it is the terms, one to six legs and the moving part"));
        }
        let body = &b[90..b.len() - EITHER_MOVING_LEN];
        let (legs, fees, _) = (1..=LEGS_MAX).find_map(|k| legs_read(body, k).filter(|(_, _, at)| *at == body.len())).ok_or_else(|| bad("it is the terms, one to six legs and the moving part"))?;
        let t = crate::bilateral::terms_read(&b[..90]).ok_or_else(|| bad("the terms"))?;
        let v = |at: usize| crate::state::int8(&b[at..at + 8]);
        let k = |at: usize| -> [u8; 32] { b[at..at + 32].try_into().expect("32") };
        let m = 90 + body.len();
        let x = Bilateral {
            t,
            legs,
            a_key: k(m + 1),
            b_key: k(m + 34),
            a_margin: v(m + 67),
            b_margin: v(m + 76),
            cooldown: v(m + 85),
            dispute_period: v(m + 103),
            bond_bps: v(m + 112),
            a_counter_margin: v(m + 121),
            b_counter_margin: v(m + 130),
            a_price: v(m + 139),
            b_price: v(m + 148),
            count: v(m + 157),
            a_cooldown: v(m + 166),
            b_cooldown: v(m + 175),
            fees: if fees.iter().any(|f| f.is_some()) { fees } else { vec![] },
        };
        let p = Either { x, sid_a: k(m + 184), sid_b: k(m + 217) };
        if p.file_bytes() != b || v(m + 94) != t.late_daa {
            return Err(bad("its bytes"));
        }
        p.check()?;
        Ok(p)
    }
}

/// `k` legs read from the start of `b`, each of 111 bytes and 18 more where a push of 8 follows it (its holding fee and
/// clock), and how many bytes they took: a leg begins with a push of 32 bytes, so the two are told apart.
pub fn legs_read(b: &[u8], k: usize) -> Option<(Vec<XLeg>, Vec<Option<HoldingFee>>, usize)> {
    let (mut legs, mut fees, mut at) = (vec![], vec![], 0usize);
    for _ in 0..k {
        let l = crate::thin::leg_read(b.get(at..at + 111)?)?;
        at += 111;
        let f = if b.get(at) == Some(&0x08) && b.get(at + 9) == Some(&0x08) && b.len() >= at + 18 {
            let f = HoldingFee { fee: crate::state::int8(&b[at + 1..at + 9]), from: crate::state::int8(&b[at + 10..at + 18]) };
            at += 18;
            Some(f)
        } else {
            None
        };
        legs.push(l);
        fees.push(f);
    }
    Some((legs, fees, at))
}

/// The bytes of legs, each with its fee or none (an empty `fees` is no fee).
pub fn legs_bytes(legs: &[XLeg], fees: &[Option<HoldingFee>]) -> Vec<u8> {
    legs.iter().enumerate().flat_map(|(i, l)| fee_leg_bytes(l, fees.get(i).copied().flatten().as_ref())).collect()
}

/// The mask of legs with a fee: bit i set where leg i carries one.
pub fn fee_mask_of(fees: &[Option<HoldingFee>]) -> i64 {
    fees.iter().enumerate().filter(|(_, f)| f.is_some()).map(|(i, _)| 1i64 << i).sum()
}

impl EitherOrder {
    /// An order read back from its terms' hash, its owner, its reserve and its nine numbers (81 bytes).
    pub fn from_parts(tpl: [u8; 32], owner: [u8; 32], sid: [u8; 32], numbers: &[u8]) -> Result<EitherOrder> {
        if numbers.len() != 81 || (0..9).any(|i| numbers[9 * i] != 0x08) {
            return no("an order's nine numbers are nine pushes of 8 bytes");
        }
        let v = |i: usize| crate::state::int8(&numbers[9 * i + 1..9 * i + 9]);
        Ok(EitherOrder { tpl, owner, sid, direction: v(0), left: v(1), price: v(2), margin: v(3), tip: v(4), counter_margin: v(5), margin_cap: v(6), min_fill: v(7), expiry: v(8) })
    }
}

// ---------------------------------------------------------------- the match

/// What a match writes: the position, what it holds, what rests of each order, and the tips' shares (the sender's).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EitherMatched {
    pub position: Either,
    pub value: i64,
    pub long_rest: EitherRest,
    pub short_rest: EitherRest,
    pub tips: i64,
}

/// `KpfOrderMatchBehind`: the long order and the short one (each with what its output holds) of the terms `tpl`
/// matched for `n` units at `x`. Refused as the script refuses it. The reserves' takes are `take`, one a side behind.
pub fn either_match(tpl: &BilateralTerms, long: &EitherOrder, lv: i64, short: &EitherOrder, sv: i64, n: i64, x: i64) -> Result<EitherMatched> {
    tpl.script_check()?;
    let th = tpl.hash();
    if long.tpl != th || short.tpl != th {
        return no("both orders are of the terms shown");
    }
    if long.owner == short.owner {
        return no("the two orders are of two keys");
    }
    if ![1, 11, 21, 31].contains(&long.direction) || ![2, 12, 22, 32].contains(&short.direction) {
        return no("the long order is of direction 1 or 21 and the short one of 2 or 22, each 10 more with the mark");
    }
    if !long.behind() && !short.behind() {
        return no("one side at least is behind a reserve: two sides in the position match by KpfOrderMatch, with orders of tag 26");
    }
    if long.behind() && long.sid == short.sid {
        return no("the two sides are behind two reserves, not one");
    }
    if (!long.behind() && !long.takes_behind()) || (!short.behind() && !short.takes_behind()) {
        return no("a side in the position of this form takes a side behind");
    }
    if (long.behind() && !short.takes_behind()) || (short.behind() && !long.takes_behind()) {
        return no("the other order takes no side behind (its direction is 1 or 2): coins only");
    }
    long.ranges()?;
    short.ranges()?;
    if n <= 0 || n > long.left || n > short.left || (n < long.min_fill && n != long.left) || (n < short.min_fill && n != short.left) {
        return no("the units are above zero, within both orders, and each order's min fill or all it has left");
    }
    if x <= 0 || x > long.price || x < short.price || x > tpl.price_max {
        return no("the price is within both limits and the market's");
    }
    if !tpl.leg_ok(n) {
        return no("the leg's notional at the market's limit is beyond what is counted");
    }
    let (am, lf, long_rest) = long.filled(lv, n)?;
    let (bm, sf, short_rest) = short.filled(sv, n)?;
    let (am, bm) = (if long.behind() { 0 } else { am }, if short.behind() { 0 } else { bm });
    if (!long.behind() && am <= 0) || (!short.behind() && bm <= 0) {
        return no("a side in the position brings a share of margin above nothing");
    }
    let w = worth(n, x, tpl.scale);
    let mmr = tpl.t.mmr_bps;
    let (qa, qb) = (long.counter_margin.max(mmr), short.counter_margin.max(mmr));
    let (ca, cb) = (rate_up(w, qa), rate_up(w, qb));
    if (!short.behind() && bm < ca) || (!long.behind() && am < cb) {
        return no("a side in the position brings less than the counter margin the other asked");
    }
    if qb > long.margin_cap.max(mmr) || qa > short.margin_cap.max(mmr) {
        return no("a side is held to more counter margin than its order accepts");
    }
    // (The mark only where both orders carry it: docs/DESIGN-STEP2-LEGS.md 3.1.)
    let count = 1 + MARK * (long.marked() && short.marked()) as i64 + K_A * long.takes_behind() as i64 + K_B * short.takes_behind() as i64;
    let x183 = Bilateral {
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
        a_price: 0,
        b_price: MARGIN_MAX,
        count,
        a_cooldown: 0,
        b_cooldown: 0,
        fees: vec![],
    };
    let position = Either { x: x183, sid_a: long.sid, sid_b: short.sid };
    let value = position.pot();
    Ok(EitherMatched { position, value, long_rest, short_rest, tips: lf + sf })
}

/// `KpfOrderMatchBehindFee`: `either_match` of a fee book (`ft`, 210 bytes): the leg with its fee a unit a day (the
/// price's split product by `k`, never nothing) counted from `from` (the later of the two orders' landings), an eighth of
/// a leg's bound, and the count's flag of a holding fee.
#[allow(clippy::too_many_arguments)]
pub fn either_match_fee(ft: &FeeTerms, long: &EitherOrder, lv: i64, short: &EitherOrder, sv: i64, n: i64, x: i64, from: i64) -> Result<EitherMatched> {
    ft.check()?;
    let th = ft.hash();
    if long.tpl != th || short.tpl != th {
        return no("both orders are of the fee book's terms (210 bytes)");
    }
    let tpl = &ft.terms;
    let (ll, ss) = (EitherOrder { tpl: tpl.hash(), ..*long }, EitherOrder { tpl: tpl.hash(), ..*short });
    let mut m = either_match(tpl, &ll, lv, &ss, sv, n, x)?;
    let pm = tpl.price_max;
    if tpl.scale <= 0 || pm <= 0 || n / tpl.scale > (MARGIN_MAX / pm - 1) / 8 {
        return no("with a fee the leg is an eighth of a leg's bound at the most");
    }
    if !(0..LOCK_TIME_THRESHOLD).contains(&from) {
        return no("the fee's clock is a DAA score below the lock-time threshold");
    }
    let fee = ft.unit_at(x)?;
    m.position.x.fees = vec![Some(HoldingFee { fee, from })];
    m.position.x.count += MARK * FEE_FLAG;
    let rest = |r: EitherRest, o: &EitherOrder| match r {
        EitherRest::Order(e, v) => EitherRest::Order(EitherOrder { tpl: o.tpl, ..e }, v),
        r => r,
    };
    m.long_rest = rest(m.long_rest, long);
    m.short_rest = rest(m.short_rest, short);
    m.position.check()?;
    Ok(m)
}

// ---------------------------------------------------------------- the take

/// A reserve's units in a leg it backs as `side`: the size where that side is long in the leg, below zero where short.
pub fn units_as(side: i64, l: &XLeg) -> i64 {
    if (side == SIDE_A) == (l.dir == LONG) {
        l.size
    } else {
        -l.size
    }
}

/// What the leg adds to what a reserve's legs were entered at, signed as its side's units.
fn basis_as(side: i64, l: &XLeg) -> Option<i64> {
    let we = worth(l.size, l.entry, l.scale);
    Some(if units_as(side, l) > 0 { we } else { we.checked_neg()? })
}

/// What the leg takes off a reserve's basis as it leaves: its entry's worth, signed as `basis_as`, a leg the reserve
/// is short of rounded up, so that a leg that leaves in pieces (a net) leaves the basis never low (review T40-2): high
/// by a sompi a piece at the most.
fn basis_out(side: i64, l: &XLeg) -> Option<i64> {
    let we = worth(l.size, l.entry, l.scale);
    if units_as(side, l) > 0 {
        return Some(we);
    }
    let up = (l.size % l.scale) as i128 * (l.entry % l.scale) as i128 % l.scale as i128 != 0;
    we.checked_add(up as i64)?.checked_neg()
}

/// The upper requirement of a row of `net` and `gross` units at the price `p` (`KpfBackedOpenLeg`'s gate).
fn need_up(net: i64, gross: i64, l: &XLeg, t: &crate::cross::XTerms) -> i64 {
    let wn = worth(net.abs(), l.entry, l.scale);
    let wg = worth(gross, l.entry, l.scale);
    rate_up(wn, t.mmr_bps + t.g_bps) + rate_up(wg, gross_rate_up(t))
}

/// The days of a fee held in the basis of the reserve that pays it (docs/DESIGN-RESERVE-EITHER-SIDE.md, "The holding fee"):
/// thirty, as the form with one side behind holds a fee leg to its end of thirty days. The fee counts on after them.
pub const FEE_HELD_DAYS: i64 = 30;

/// The bound of a leg's fee: thirty days of its day's fee (`FEE_HELD_DAYS`), where the side the reserve backs as `side`
/// pays it; nothing where it is paid or the leg has no fee. It is held in the reserve's basis while the leg is in it.
pub fn bound_of(side: i64, l: &XLeg, f: Option<&HoldingFee>) -> Option<i64> {
    let Some(f) = f else { return Some(0) };
    if (units_as(side, l) > 0) != (f.fee > 0) {
        return Some(0);
    }
    f.day(l).checked_mul(FEE_HELD_DAYS)
}

/// `KpfResTakeLeg`'s ledger: the reserve with the leg it backs as `side` in its row `r`, refused as the script refuses
/// it (not called; the row the leg's market's, or one of no market where the market has none; within bounds; the gate:
/// what it holds less what it owes covers the row's upper requirement with the leg at the leg's entry, or the leg
/// asks no more of the row). Its time is not written.
pub fn take(rs: &Reserve, side: i64, l: &XLeg, r: usize) -> Result<Reserve> {
    take_fee(rs, side, l, None, r)
}

/// `KpfResTakeLegFee`'s ledger (`take` of a leg with the fee `f`): where the side the reserve backs pays it, the fee's
/// bound (`bound_of`) goes into the basis and the gate asks it beside the row's requirement.
pub fn take_fee(rs: &Reserve, side: i64, l: &XLeg, f: Option<&HoldingFee>, r: usize) -> Result<Reserve> {
    let no = |why: &str| Err(Error::Invalid(format!("the reserve does not take the leg: {why}")));
    if rs.called != 0 {
        return no("it is called");
    }
    if r >= RESERVE_ROWS {
        return no("it has four rows");
    }
    if (l.dir != LONG && l.dir != SHORT) || l.size <= 0 || l.scale <= 0 || l.entry <= 0 {
        return no("a futures leg has a direction, a size, a scale and an entry");
    }
    let head = RowHead::of(l);
    let row = rs.rows[r];
    if row.head() != head && (row != ReserveRow::EMPTY || rs.rows.iter().any(|x| x.key == head.key)) {
        return no("the row is another market's, or the leg's market has a row of its own");
    }
    if row.head() != head && !head.key.well_made() {
        return no("a market of which a number of the id is nothing written below zero has no row");
    }
    let units = units_as(side, l);
    let net = row.net.checked_add(units).filter(|n| (-MARGIN_MAX..=MARGIN_MAX).contains(n));
    let gross = row.gross.checked_add(l.size).filter(|g| *g <= MARGIN_MAX);
    let bound = bound_of(side, l, f);
    let basis = basis_as(side, l).and_then(|b| rs.basis.checked_add(b)).and_then(|b| b.checked_add(bound?));
    let (Some(net), Some(gross), Some(basis), Some(bound)) = (net, gross, basis, bound) else { return no("its books are beyond what is counted") };
    let (need, before) = (need_up(net, gross, l, &rs.t) + bound, need_up(row.net, row.gross, l, &rs.t));
    if rs.held - rs.owed < need && need > before {
        return no("the row's gate: what the reserve holds, less what it owes, is below the upper requirement of the leg's row with the leg and the bound of a fee it pays, and the leg raises it");
    }
    let mut s = *rs;
    s.rows[r] = ReserveRow { entered: row.entered, ..ReserveRow::of(head, net, gross) };
    s.basis = basis;
    Ok(s)
}

/// `KpfResApplyLeftBilateral`'s ledger: the reserve with the leg it backs as `side` out of its row.
pub fn leave(rs: &Reserve, side: i64, l: &XLeg) -> Result<(Reserve, usize)> {
    leave_fee(rs, side, l, None)
}

/// `KpfResApplyLeftFeeBilateral`'s ledger of one leg (`leave` with the fee `f`): its bound leaves the basis too.
pub fn leave_fee(rs: &Reserve, side: i64, l: &XLeg, f: Option<&HoldingFee>) -> Result<(Reserve, usize)> {
    let no = |why: &str| Err(Error::Invalid(format!("the note is not applied: {why}")));
    let head = RowHead::of(l);
    let Some(r) = rs.rows.iter().take(RESERVE_ROWS).position(|x| x.head() == head) else { return no("its leg is in no row of the reserve") };
    let mut s = *rs;
    let row = &mut s.rows[r];
    if row.gross < l.size {
        return no("the row has fewer units than the leg");
    }
    row.net -= units_as(side, l);
    row.gross -= l.size;
    if row.net == 0 && row.gross == 0 && row.entered == 0 {
        *row = ReserveRow::EMPTY;
    }
    s.basis -= basis_out(side, l).ok_or_else(|| Error::Invalid("beyond what is counted".into()))?;
    s.basis -= bound_of(side, l, f).ok_or_else(|| Error::Invalid("beyond what is counted".into()))?;
    Ok((s, r))
}

/// What a reserve of this form keeps while it backs legs (`KpfResWithdrawBilateral`): the most every leg's other side
/// can gain, each leg alone, and the most every fee it pays can count. Its basis holds what its legs were entered at (a
/// leg it is long above nothing, one it is short below) and each fee's bound (`bound_of`); each row adds its short units
/// (half its gross less its net) worth at its market's limit. So a leg it is long counts its entry (its other side gains
/// most at a price of nothing) and one it is short its worth at the limit less its entry: no price is entered or stated
/// above the limit. No gain of the reserve is counted, and no leg's loss is set against another's gain (review T39).
/// `None` where it is beyond what is counted (the script refuses); nothing below nothing.
pub fn kept(rs: &Reserve) -> Option<i64> {
    let k = rs.rows.iter().take(RESERVE_ROWS).try_fold(rs.basis, |k, r| {
        if r.gross < 0 || r.gross < r.net {
            return None;
        }
        let sh = (r.gross - r.net) / 2;
        if sh == 0 {
            return Some(k);
        }
        if r.scale <= 0 {
            return None;
        }
        let (q, m) = (sh / r.scale, sh % r.scale);
        let w = q.checked_mul(r.price_max)?.checked_add(m.checked_mul(r.price_max / r.scale)?)?.checked_add(m.checked_mul(r.price_max % r.scale)? / r.scale)?;
        k.checked_add(w)
    })?;
    Some(k.max(0))
}

/// `KpfResWithdrawBilateral`: the owner of a reserve of this form takes `amount` of what it holds, at once and by no
/// statement, while it owes nothing; while it backs legs it keeps what `kept` says. A reserve of this form takes no
/// statement (its dispute period is nothing).
pub fn withdrawn(rs: &Reserve, amount: i64) -> Result<Reserve> {
    if rs.dispute_period != 0 || rs.owed != 0 || rs.called != 0 || rs.dgross != 0 {
        return no("a reserve of a bilateral registry is withdrawn from while it owes nothing and is not called (apply its claims first)");
    }
    if rs.cooldown > 0 {
        return no("claims owe the reserve: its owner withdraws once they are paid, or writes them off first (`reserve forgo`)");
    }
    let keep = kept(rs).ok_or_else(|| Error::Invalid("the reserve's rows are beyond what is counted".into()))?;
    if amount <= 0 || amount > rs.held || rs.held - amount < keep {
        return no(format!("the amount is above nothing, and the reserve keeps after it the most each leg's other side can gain (a leg it is short at its market's limit) and thirty days of every fee it pays ({keep} sompi): no gain of its own is counted (review T39)"));
    }
    Ok(Reserve { held: rs.held - amount, ..*rs })
}

/// A reserve of this form as `KpfResOpenBilateral` writes it: a dispute period of nothing, so that no statement is
/// stated on it; its id of the terms' max delay and bond rate (`reserve_id` of the anchor it is opened through).
pub fn reserve_opened(t: crate::cross::XTerms, owner: [u8; 32], held: i64, bond_bps: i64) -> Reserve {
    Reserve::opened(t, owner, held, 0, 0, bond_bps, [0; 32])
}

// ---------------------------------------------------------------- the note

/// A note of this form (kind 33): what `sid`'s reserve does when a leg it backs as `side` leaves (`root` its chain),
/// or a claim (no leg: `root` `NONE`, `side` 0): it pays `asked` to `key`, or into `payee`'s reserve.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EitherNote {
    pub sid: [u8; 32],
    pub root: [u8; 32],
    pub side: i64,
    pub payee: [u8; 32],
    pub key: [u8; 32],
    pub asked: i64,
}

impl EitherNote {
    pub fn hash(&self) -> [u8; 32] {
        blake2b(&[i9(NOTE_TAG), p33(&self.sid), i9(NOTE_BEHIND), p33(&self.root), i9(self.side), p33(&self.payee), p33(&self.key), i9(self.asked)].concat())
    }

    pub fn is_claim(&self) -> bool {
        self.root == NONE
    }
}

/// The chain of one leg: `blake2b(32 zero bytes + leg)`.
pub fn root_of(l: &XLeg) -> [u8; 32] {
    chain_of(std::slice::from_ref(l))
}

/// The chain of legs: each folded on the one before, from 32 zero bytes.
pub fn chain_of(legs: &[XLeg]) -> [u8; 32] {
    legs.iter().fold([0u8; 32], |g, l| blake2b(&[&g[..], &leg_bytes(l)].concat()))
}

/// The chain of legs, each with its holding fee or none (an empty `fees` is no fee): 129 bytes a leg with one.
pub fn chain_fee(legs: &[XLeg], fees: &[Option<HoldingFee>]) -> [u8; 32] {
    legs.iter().enumerate().fold([0u8; 32], |g, (i, l)| blake2b(&[&g[..], &fee_leg_bytes(l, fees.get(i).copied().flatten().as_ref())].concat()))
}

/// What `KpfResApplyLeftBilateral` writes: the reserve after; the payment to the note's key; the payee's note and
/// what it holds; the claim and what it holds; what the applier keeps of the note's coins.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Applied {
    pub reserve: Reserve,
    /// The row each leg left, two bits a leg, the first leg's lowest (one leg: its row); none with no leg.
    pub row: Option<usize>,
    pub paid: i64,
    pub to_key: i64,
    pub payee_note: Option<(EitherNote, i64)>,
    pub claim: Option<(EitherNote, i64)>,
    /// What the applier keeps of the note's coins, below nothing where it brings a least of its own (a claim paid in part
    /// into a payee reserve: the note of coins and the claim again each hold one).
    pub to_applier: i64,
    /// What came into the reserve of the note's coins.
    pub came: i64,
}

/// `KpfResApplyLeftBilateral.apply` (no leg, a claim, or one) and `KpfResApplyLeftManyBilateral.apply` (two to six of
/// one market) of the note `n` (holding `value`) to the reserve `rs`, its legs shown: called or not (9.6). Refused as
/// the script refuses it.
pub fn apply(rs: &Reserve, n: &EitherNote, legs: &[XLeg], value: i64) -> Result<Applied> {
    apply_fees(rs, n, legs, &[], value)
}

/// `apply` of a note whose legs carry holding fees (`fees`, one a leg, or empty: none), `KpfResApplyLeftFeeBilateral`'s
/// where a leg carries one: each fee's bound leaves the basis with its leg.
pub fn apply_fees(rs: &Reserve, n: &EitherNote, legs: &[XLeg], fees: &[Option<HoldingFee>], value: i64) -> Result<Applied> {
    let no = |why: &str| Err(Error::Invalid(format!("the note is not applied: {why}")));
    if !fees.is_empty() && fees.len() != legs.len() {
        return no("its fees are one a leg, or none");
    }
    if n.sid != rs.sid {
        return no("it is to another reserve");
    }
    if n.asked < 0 {
        return no("what it asks is nothing or more");
    }
    if legs.len() > LEGS_MAX {
        return no("a note has six legs at the most");
    }
    let (mut s, row) = if legs.is_empty() {
        if !n.is_claim() || n.side != 0 {
            return no("a note with no leg is a claim, or coins brought to a reserve: no side");
        }
        (*rs, None)
    } else {
        if chain_fee(legs, fees) != n.root || (n.side != SIDE_A && n.side != SIDE_B) || legs.iter().any(|l| (l.dir != LONG && l.dir != SHORT) || l.size <= 0 || l.scale <= 0 || l.entry <= 0) {
            return no("its legs are the root's, futures legs, of side a (1) or b (2)");
        }
        // (Each leg leaves its market's row; the payers are shown the rows two bits a leg, the first leg's lowest.)
        let mut s = *rs;
        let mut packed = 0usize;
        for (i, l) in legs.iter().enumerate() {
            let (next, r) = leave_fee(&s, n.side, l, fees.get(i).copied().flatten().as_ref())?;
            s = next;
            packed += r << (2 * i);
        }
        (s, Some(packed))
    };
    let to_reserve = n.payee != NONE;
    let with_leg = !legs.is_empty();
    let came = value - NOTE_MIN - if to_reserve && with_leg { BEHIND_LEAST } else { 0 };
    if came < 0 {
        return no("the note holds less than its least");
    }
    s.held += came;
    let nothing = |s: Reserve| Applied { reserve: s, row, paid: 0, to_key: 0, payee_note: None, claim: None, to_applier: NOTE_MIN, came };
    // (A note with no key is of another reserve's payer: with legs, what it asks is owed to this reserve; with none,
    // it brings coins towards what is owed. Both are counted where a reserve of this form keeps its time, which nothing
    // of this form reads: `owed_to`.)
    if n.key == NONE {
        if to_reserve {
            return no("a note with no key names no payee");
        }
        if with_leg {
            s.cooldown = s.cooldown.checked_add(n.asked).ok_or_else(|| Error::Invalid("beyond what is counted".into()))?;
        } else {
            s.cooldown = s.cooldown.checked_sub(n.asked).ok_or_else(|| Error::Invalid("beyond what is counted".into()))?;
        }
        return Ok(nothing(s));
    }
    let paid = if !with_leg {
        if rs.called != 0 {
            return no("a claim on a called reserve is paid its share by KpfResCallPayBilateral, once no row of it has a unit");
        }
        if n.asked > s.owed {
            // (A claim never counted: spent, and nothing paid.)
            return Ok(nothing(s));
        }
        let paid = n.asked.min(s.held);
        if paid <= 0 {
            return no("a claim is applied where the reserve pays something of it");
        }
        s.owed -= paid;
        s.basis -= paid;
        paid
    } else if rs.called != 0 {
        0
    } else {
        n.asked.min(s.held)
    };
    s.held -= paid;
    let rest = n.asked - paid;
    if with_leg {
        // (The rest a claim, counted in what the reserve owes and in its basis, so that a call counts it.)
        s.owed = s.owed.checked_add(rest).ok_or_else(|| Error::Invalid("beyond what is counted".into()))?;
        s.basis = s.basis.checked_add(rest).ok_or_else(|| Error::Invalid("beyond what is counted".into()))?;
    }
    let payee_note = to_reserve.then(|| {
        if with_leg {
            (EitherNote { sid: n.payee, root: n.root, side: 3 - n.side, payee: NONE, key: NONE, asked: rest }, paid + BEHIND_LEAST)
        } else {
            (EitherNote { sid: n.payee, root: NONE, side: 0, payee: NONE, key: NONE, asked: paid }, paid + NOTE_MIN)
        }
    });
    let claim = (rest > 0).then(|| (EitherNote { sid: rs.sid, root: NONE, side: 0, payee: n.payee, key: n.key, asked: rest }, NOTE_MIN));
    Ok(Applied { reserve: s, row, paid, to_key: if to_reserve { 0 } else { paid }, payee_note, claim, to_applier: NOTE_MIN - if to_reserve && !with_leg { NOTE_MIN } else { 0 } - if rest > 0 { NOTE_MIN } else { 0 }, came })
}

/// What claims owe a reserve of this form (`KpfResApplyLeftBilateral` and its twins count it where such a reserve keeps
/// its time, 84..93, which nothing of this form reads otherwise). Its owner withdraws nothing while it is not nothing,
/// unless it writes it off (`forgone`).
pub fn owed_to(rs: &Reserve) -> i64 {
    rs.cooldown
}

/// `KpfResWithdrawBilateral.forgo`: the owner writes off what claims owe its reserve. A share paid later still comes in.
pub fn forgone(rs: &Reserve) -> Result<Reserve> {
    if rs.dispute_period != 0 {
        return no("a reserve of a bilateral registry only");
    }
    Ok(Reserve { cooldown: 0, ..*rs })
}

// ---------------------------------------------------------------- a reserve that cannot pay in full

/// The dispute period of a call on a reserve of this form (`KpfResStateShortBilateral`'s `DISPUTE_MIN`): the reserve's
/// own is nothing, so the statement carries one of its own.
pub const SHORT_DISPUTE: i64 = 600;

/// `KpfResStateShortBilateral`: the call of a reserve of this form at the prices `p` of `t0`, by `stater_key` (anyone),
/// the reserve's output holding `held`. Its outputs are what `KpfResAnswerCall` computes (`Reserve::call_outs`), which
/// the script writes itself; its dispute period `SHORT_DISPUTE`. Refused where the script refuses it, or where the call
/// is not the rule's (the built answer would void it). The basis holds what the reserve owes on claims, so the rule
/// counts them.
pub fn short_stated(rs: &Reserve, p: impl Into<crate::reserve::Places<i64>>, t0: i64, held: i64, stater_key: [u8; 32]) -> Result<(Statement, crate::reserve::Draw, crate::reserve::Traced)> {
    let (st, d, t) = short_said(rs, p, t0, held, stater_key)?;
    if !rs.call_end_judged(&d, t0, held).is_some_and(|(ok, _)| ok) {
        return no("no call is due at these prices: the reserve's equity, what it owes on claims counted and each price moved the tolerance in its favour, is at its lower level or above");
    }
    Ok((st, d, t))
}

/// What `KpfResStateShortBilateral` takes of a call at the prices `p`, whatever the rule (the script computes the
/// outputs and does not judge the call): refused only where the script refuses it.
pub fn short_said(rs: &Reserve, p: impl Into<crate::reserve::Places<i64>>, t0: i64, held: i64, stater_key: [u8; 32]) -> Result<(Statement, crate::reserve::Draw, crate::reserve::Traced)> {
    use crate::reserve::{Draw, CALL_HOLD, KIND_CALL};
    if rs.dispute_period != 0 || rs.called != 0 || rs.dgross != 0 || rs.root != Reserve::root_opened() {
        return no("a call of this form is of a reserve of a bilateral registry that is not called and has no option row");
    }
    if t0 <= 0 || t0 >= LOCK_TIME_THRESHOLD || t0 % 100 != 0 {
        return no("a call's time is above nothing and of the price grid");
    }
    let d = Draw { amount: 0, prices: p.into() };
    let t = rs.traced(&d, true).ok_or_else(|| Error::Invalid("the rows at these prices are beyond what is counted".into()))?;
    let fee = rs.t.keeper_fee_min.max(0);
    let pay = if rs.held < fee { 0 } else { fee };
    if held - pay - CALL_HOLD < CALL_HOLD {
        return no("the reserve's output holds too little beside the call");
    }
    let (next, call) = rs.called_at(d.prices, t0, pay);
    let mut v = vec![(Out { key: false, to: next.hash(), value: held - pay - CALL_HOLD }, false), (Out { key: false, to: call.hash(), value: CALL_HOLD }, true)];
    if pay > 0 {
        v.push((Out { key: true, to: stater_key, value: pay }, false));
    }
    let outs = Outs::with_notes(&v).ok_or_else(|| Error::Invalid("the call's outputs".into()))?;
    let st = Statement { position: rs.hash(), dispute_period: SHORT_DISPUTE, max_delay: rs.t.late_daa, kind: KIND_CALL, t0, arg: t.arg(), outs, bond: rs.call_bond(), stater_key, held };
    Ok((st, d, t))
}

/// The list of prices a call's trace `said` carries (56 bytes a price), where its shape is a call's.
pub fn call_list(said: &[u8]) -> Option<&[u8]> {
    if said.len() < 184 || said.len() > 408 || (said.len() - 184) % 56 != 0 {
        return None;
    }
    Some(&said[16..16 + 56 * ((said.len() - 184) / 56)])
}

/// What `KpfResStateShortBilateral` took of a call on `rs`, read from the bytes `said` it was shown (review T41-2): the
/// statement binds `blake2b(said)`, and its outputs are the reserve called and the call of the list said, as the script
/// writes them, whatever the rows say. Refused where the script refuses it: the trace's shape, and what no answer reads
/// held to one form (each price of no later day, the markets in the list's order and none twice, a row that adds
/// nothing to the worth of the gross units naming the first entry). Also the call it writes, where the list is one a
/// call object holds (`called_of`). So a reader rebuilds every call the script takes, and judges what was said.
pub fn short_read(rs: &Reserve, said: &[u8], t0: i64, held: i64, stater_key: [u8; 32]) -> Result<(Statement, Option<crate::reserve::Called>)> {
    if rs.dispute_period != 0 || rs.called != 0 || rs.dgross != 0 || rs.root != Reserve::root_opened() {
        return no("a call of this form is of a reserve of a bilateral registry that is not called and has no option row");
    }
    if t0 <= 0 || t0 >= LOCK_TIME_THRESHOLD || t0 % 100 != 0 {
        return no("a call's time is above nothing and of the price grid");
    }
    let list = call_list(said).ok_or_else(|| Error::Invalid("a call's trace is a list of up to four prices and four rows".into()))?;
    let ne = list.len() / 56;
    let n = |at: usize| crate::state::int8(&said[at..at + 8]);
    let z8 = [0u8; 8];
    if said[0..8] != z8 || n(8) != ne as i64 || n(16 + 56 * ne) != 4 {
        return no("a call's trace says no amount, its list's length and four rows");
    }
    let market = |e: usize| [0usize, 1, 2, 3].map(|k| n(16 + 56 * e + 8 * k));
    for e in 0..ne {
        if said[56 * e + 56..56 * e + 64] != z8 || (e >= 1 && market(e - 1) >= market(e)) {
            return no("each price of a call is of no later day, and the markets stand in the list's order, none twice");
        }
    }
    let mut pg = 0;
    for i in 0..4 {
        let ra = 24 + 56 * ne + 40 * i;
        let cg = n(ra + 24);
        if cg == pg && said[ra + 8..ra + 16] != z8 {
            return no("a row of a call that adds nothing to the worth of the gross units names the first entry");
        }
        pg = cg;
    }
    short_written(rs, said, t0, held, stater_key)
}

/// The statement `KpfResStateShortBilateral` writes of the bytes `said`, by its shape alone (`short_read` holds what no
/// answer reads as well): `blake2b(said)` and the outputs of the list said.
pub fn short_written(rs: &Reserve, said: &[u8], t0: i64, held: i64, stater_key: [u8; 32]) -> Result<(Statement, Option<crate::reserve::Called>)> {
    use crate::reserve::{CALL_HOLD, KIND_CALL};
    let list = call_list(said).ok_or_else(|| Error::Invalid("a call's trace is a list of up to four prices and four rows".into()))?;
    let fee = rs.t.keeper_fee_min.max(0);
    let pay = if rs.held < fee { 0 } else { fee };
    if held - pay - CALL_HOLD < CALL_HOLD {
        return no("the reserve's output holds too little beside the call");
    }
    let next = Reserve { held: rs.held - pay, called: t0, ..*rs };
    let mut v = vec![(Out { key: false, to: next.hash(), value: held - pay - CALL_HOLD }, false), (Out { key: false, to: crate::reserve::Called::hash_of(&rs.sid, t0, list), value: CALL_HOLD }, true)];
    if pay > 0 {
        v.push((Out { key: true, to: stater_key, value: pay }, false));
    }
    let outs = Outs::with_notes(&v).ok_or_else(|| Error::Invalid("the call's outputs".into()))?;
    let st = Statement { position: rs.hash(), dispute_period: SHORT_DISPUTE, max_delay: rs.t.late_daa, kind: KIND_CALL, t0, arg: blake2b(said), outs, bond: rs.call_bond(), stater_key, held };
    Ok((st, called_of(rs.sid, t0, list)))
}

/// What a call's application writes, of the call as it was said: the reserve called and the call of the list said
/// (`None` for the call where the list is not one a call object holds).
pub fn call_applied(rs: &Reserve, st: &Statement, said: &[u8]) -> (Reserve, Option<crate::reserve::Called>) {
    let fee = rs.t.keeper_fee_min.max(0);
    let pay = if rs.held < fee { 0 } else { fee };
    (Reserve { held: rs.held - pay, called: st.t0, ..*rs }, call_list(said).and_then(|l| called_of(rs.sid, st.t0, l)))
}

impl Either {
    /// `KpfResCallCloseBehind`: this position closed at the prices of the call `call` of the reserve behind `side`, by
    /// anyone and by no statement. Each leg leaves at the call's price of its market; a holding fee is counted to the
    /// call's time. What it writes is what an end at those prices writes (9.5), with no fee. Also the entry of the call's
    /// list each leg is priced by (two bits a leg, the first leg's lowest), and each leg's price.
    pub fn call_closed(&self, call: &crate::reserve::Called, side: i64) -> Result<(EitherEnd, usize, Vec<i64>)> {
        self.check()?;
        if (side != SIDE_A && side != SIDE_B) || !self.behind(side) || self.sid_of(side) != call.sid {
            return no("a call closes a position a side of which is behind the called reserve");
        }
        let list = call.list();
        let mut packed = 0usize;
        let mut a = vec![];
        for (i, l) in self.x.legs.iter().enumerate() {
            let market = RowHead::of(l).key.market;
            let Some(e) = list.iter().position(|p| p.market == market && p.limit == l.price_max && p.day == 0) else {
                return no("the call has no price of a leg's market");
            };
            if list[e].price <= 0 || e > 3 {
                return no("a price of each leg's market, above nothing");
            }
            packed += e << (2 * i);
            a.push(list[e].price);
        }
        let rows = self.x.trace_without_at(&a, 0, call.time);
        let g = rows.last().map(|r| r.gain).ok_or_else(|| Error::Invalid("no leg".into()))?;
        Ok((self.end_of_gain(g, 0)?, packed, a))
    }

    /// `KpfResCallCloseBehind`'s rule of two calls (review T41-4): where both sides are behind, the other side's reserve
    /// `other` is shown, and where it is called too its call is no earlier than `call` (at one time, side A's reserve's
    /// call closes): the earlier call's prices close the position, whoever sends the close.
    pub fn closed_by_earlier(&self, call: &crate::reserve::Called, side: i64, other: Option<&Reserve>) -> Result<()> {
        let q = 3 - side;
        match (self.behind(q), other) {
            (false, None) => Ok(()),
            (false, Some(_)) => no("one side is behind: no other reserve is shown"),
            (true, None) => no("both sides are behind: the other side's reserve is shown (its call, where it has one, is no earlier)"),
            (true, Some(o)) if o.sid != self.sid_of(q) => no("the reserve shown is not the other side's"),
            (true, Some(o)) if o.called != 0 && (o.called < call.time || (o.called == call.time && side != SIDE_A)) => no("the other side's reserve was called earlier: the position closes at that call's prices"),
            _ => Ok(()),
        }
    }

    /// What an end writes where side A gains `g` and the fee is `fee` (9.5): with both sides behind the loser's note
    /// (side B's where `g` is nothing or more); with one, the note of the side behind and the due of the side in the
    /// position.
    pub fn end_of_gain(&self, g: i64, fee: i64) -> Result<EitherEnd> {
        let root = self.x.legs_root();
        let key = |s: i64| self.x.key_of(s).ok_or_else(|| Error::Invalid("a side is a (1) or b (2)".into()));
        if self.nb() == 2 {
            let (q, p) = if g >= 0 { (SIDE_B, SIDE_A) } else { (SIDE_A, SIDE_B) };
            let note = EitherNote { sid: self.sid_of(q), root, side: q, payee: self.sid_of(p), key: key(p)?, asked: g.abs() };
            return Ok(EitherEnd { note, note_value: 2 * BEHIND_LEAST, due: None, fee });
        }
        let p = if self.behind(SIDE_A) { SIDE_B } else { SIDE_A };
        let q = 3 - p;
        let mp = self.margin_of(p);
        let gp = if p == SIDE_A { g } else { -g };
        let mut c = (-gp).max(0).min(mp) + fee;
        let mut due = mp - c;
        if due < PAY_MIN {
            c += due;
            due = 0;
        }
        let kp = key(p)?;
        let note = EitherNote { sid: self.sid_of(q), root, side: q, payee: NONE, key: kp, asked: gp.max(0) };
        Ok(EitherEnd { note, note_value: BEHIND_LEAST + c, due: (due >= PAY_MIN).then_some((kp, due)), fee })
    }
}

/// What `KpfResCallPayBilateral.pay` writes: the reserve after; what is paid; where it is paid (a key, or a reserve's
/// note of coins and what it holds); the claim again where it is not whole.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SharePaid {
    pub reserve: Reserve,
    pub paid: i64,
    pub to_key: i64,
    pub coins: Option<(EitherNote, i64)>,
    pub again: Option<EitherNote>,
}

/// A claim of this form as `KpfResCallPayBilateral` reads it: a note with no leg, its side's place what a call has paid
/// of it.
pub fn claim_of(sid: [u8; 32], paid: i64, payee: [u8; 32], key: [u8; 32], amount: i64) -> EitherNote {
    EitherNote { sid, root: NONE, side: paid, payee, key, asked: amount }
}

/// `KpfResCallPayBilateral.pay`: the claim `c` (holding `value`) of the called reserve `rs`, once no row of it has a
/// unit, is paid its share of all the reserve has held for its claims (what it holds and has paid them), over what it
/// owes, rounded down (above 3,000,000,000 sompi owed both counted in a larger unit, what is owed rounded up and what
/// is held down), less what it has been paid; no more than the reserve holds or its claims are still owed. A part below
/// a note's least waits, unless it makes the claim whole. Never first come: every claim's share is of the same sum.
pub fn share_paid(rs: &Reserve, c: &EitherNote, value: i64) -> Result<SharePaid> {
    share_of_claim(rs, c, value, false)
}

/// `KpfResCallPayBilateral.pay` signed by the claim's key (review T41-6): its part now, however small, with the claim's
/// own coins, the claim spent and the rest written off (what the reserve owes, and its basis, that much less). A claim
/// to a key alone.
pub fn share_ended(rs: &Reserve, c: &EitherNote, value: i64) -> Result<SharePaid> {
    share_of_claim(rs, c, value, true)
}

fn share_of_claim(rs: &Reserve, c: &EitherNote, value: i64, ends: bool) -> Result<SharePaid> {
    let no = |why: &str| Err(Error::Invalid(format!("the claim is not paid: {why}")));
    if ends {
        if c.payee != NONE {
            return no("a claim to a reserve is not ended by a key");
        }
        if rs.dispute_period != 0 || rs.called == 0 || rs.gross_sum() != 0 || c.sid != rs.sid || !c.is_claim() || c.key == NONE || c.side < 0 || c.side >= c.asked || c.asked > rs.owed {
            return no("a claim is ended by its key once its reserve, called, has no unit in a row");
        }
        let (paid, amount, owed, d1, held) = (c.side, c.asked, rs.owed, rs.claims.paid1, rs.held);
        let w = held.checked_add(d1).ok_or_else(|| Error::Invalid("beyond what is counted".into()))?;
        let e = if w >= owed {
            amount
        } else {
            let u = [(3_000_000_000_000_000_000i64, 1_000_000_000_000i64), (3_000_000_000_000_000, 1_000_000_000), (3_000_000_000_000, 1_000_000), (3_000_000_000, 1_000)].iter().find(|(at, _)| owed >= *at).map(|(_, u)| *u).unwrap_or(1);
            let (h, o) = (w / u, (owed - 1) / u + 1);
            (amount / o) * h + (amount % o) * h / o
        };
        let p = (e - paid).min(held).min(owed - d1).max(0);
        let off = amount - paid - p;
        let mut s = *rs;
        s.held -= p;
        s.claims.paid1 += p;
        s.owed -= off;
        s.basis -= p + off;
        return Ok(SharePaid { reserve: s, paid: p, to_key: p + value, coins: None, again: None });
    }
    if rs.dispute_period != 0 || rs.called == 0 || rs.gross_sum() != 0 || c.sid != rs.sid || !c.is_claim() || c.key == NONE {
        return no("a claim is paid its share by its reserve of this form, called, once no row of it has a unit");
    }
    let (paid, amount, owed, d1, held) = (c.side, c.asked, rs.owed, rs.claims.paid1, rs.held);
    if paid < 0 || paid >= amount || amount > owed || held < 0 {
        return no("it asks more than it was paid and no more than the reserve owes");
    }
    let w = held.checked_add(d1).ok_or_else(|| Error::Invalid("beyond what is counted".into()))?;
    let e = if w >= owed {
        amount
    } else {
        let u = [(3_000_000_000_000_000_000i64, 1_000_000_000_000i64), (3_000_000_000_000_000, 1_000_000_000), (3_000_000_000_000, 1_000_000), (3_000_000_000, 1_000)].iter().find(|(at, _)| owed >= *at).map(|(_, u)| *u).unwrap_or(1);
        let (h, o) = (w / u, (owed - 1) / u + 1);
        (amount / o) * h + (amount % o) * h / o
    };
    let p = (e - paid).min(held).min(owed - d1);
    if p <= 0 {
        return no("nothing is due to it now");
    }
    let whole = paid + p == amount;
    if !whole && p < NOTE_MIN {
        return no("its part is below a note's least: it waits");
    }
    let mut s = *rs;
    s.held -= p;
    s.claims.paid1 += p;
    s.basis -= p;
    let to_reserve = c.payee != NONE;
    let coins = to_reserve.then(|| (EitherNote { sid: c.payee, root: NONE, side: 0, payee: NONE, key: NONE, asked: p }, p + NOTE_MIN));
    let to_key = if to_reserve { 0 } else if whole { p + value } else { p };
    Ok(SharePaid { reserve: s, paid: p, to_key, coins, again: (!whole).then(|| EitherNote { side: paid + p, ..*c }) })
}

// ---------------------------------------------------------------- the end

/// What an end writes (9.5): the note (its first entry, flag 0) and what it holds; the due of the side in the position
/// to its key; the fee.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EitherEnd {
    pub note: EitherNote,
    pub note_value: i64,
    pub due: Option<([u8; 32], i64)>,
    pub fee: i64,
}

impl Either {
    /// `KpfBiAnswerCloseBehind`'s arithmetic (one leg) and `KpfBiAnswerCloseLegsBehind`'s (several: the trace's last row
    /// sums them) of an end of kind 3 or 4 on `side` stated by `stater_key`, the trace `rows` (a row a leg): the end, or
    /// `None` where its rule does not let the position end so. `self` is the position as the statement binds it; `held`
    /// what it held when stated.
    pub fn ended(&self, kind: i64, side: i64, skip: i64, rows: &[Row], stater_key: &[u8; 32], held: i64) -> Option<EitherEnd> {
        let last = rows.last()?;
        let n = self.x.legs.len();
        let named = (n == 1) as i64;
        if (side != SIDE_A && side != SIDE_B) || rows.len() != n || last.g != self.x.legs_root() || last.wa < 0 || last.wb < 0 || self.x.count % 1000 != n as i64 || skip != named || held < self.pot() {
            return None;
        }
        let other = 3 - side;
        let g = last.gain;
        let gain_of = |s: i64| if s == SIDE_A { g } else { -g };
        let t = &self.x.t;
        let wk = last.wa.max(last.wb);
        let (ws, es) = last.asked(side);
        let m = self.margin_of(side);
        let mine = m.checked_add(gain_of(side))?;
        let avail = (m + gain_of(side).min(0)).max(0);
        let liq = ((wk / BPS) * t.liq_fee_bps + ((wk % BPS) * t.liq_fee_bps) / BPS).min(avail);
        let fee = match kind {
            KIND_POSITION_LIQUIDATE => {
                if self.x.key_of(other)? != *stater_key || self.behind(side) || mine >= rate_up(ws, (t.mmr_bps - t.g_bps).max(0)) + es {
                    return None;
                }
                liq
            }
            KIND_POSITION_CLOSE => {
                if self.x.key_of(side)? != *stater_key {
                    return None;
                }
                if !self.behind(side) && mine < rate_up(ws, t.mmr_bps + t.g_bps) + es {
                    liq
                } else {
                    0
                }
            }
            _ => return None,
        };
        let root = self.x.legs_root();
        if self.nb() == 2 {
            let (q, p) = if g >= 0 { (SIDE_B, SIDE_A) } else { (SIDE_A, SIDE_B) };
            let note = EitherNote { sid: self.sid_of(q), root, side: q, payee: self.sid_of(p), key: self.x.key_of(p)?, asked: g.abs() };
            return Some(EitherEnd { note, note_value: 2 * BEHIND_LEAST, due: None, fee });
        }
        let p = if self.behind(SIDE_A) { SIDE_B } else { SIDE_A };
        let q = 3 - p;
        let mp = self.margin_of(p);
        let gp = gain_of(p);
        let asked = gp.max(0);
        let mut c = (-gp).max(0).min(mp) + fee;
        let mut due = mp - c;
        if due < PAY_MIN {
            c += due;
            due = 0;
        }
        let kp = self.x.key_of(p)?;
        let note = EitherNote { sid: self.sid_of(q), root, side: q, payee: NONE, key: kp, asked };
        Some(EitherEnd { note, note_value: BEHIND_LEAST + c, due: (due >= PAY_MIN).then_some((kp, due)), fee })
    }

    /// The entries an end writes: the note first (flag 0), then the due to the side in the position.
    pub fn end_outs(&self, e: &EitherEnd) -> Outs {
        let mut v = vec![Out { key: false, to: e.note.hash(), value: e.note_value }];
        if let Some((k, d)) = e.due {
            v.push(Out { key: true, to: k, value: d });
        }
        Outs::of(&v).expect("one or two entries")
    }

    /// Whether the end of a statement on this position (as it binds it) is right (point 0).
    pub fn end_right(&self, kind: i64, tk: &PosWithdraw, stater_key: &[u8; 32], outs: &Outs, held: i64) -> bool {
        let Some(e) = self.ended(kind, tk.side, tk.skip, &tk.rows, stater_key, held) else { return false };
        tk.amount == e.fee && self.end_outs(&e) == *outs
    }

    /// The first point of a statement on this position (as it binds it) that is wrong at the committee's prices `c`:
    /// 0 the end, 2i - 1 row i (`KpfStmtAnswerRow`), 2i the price of row i (`KpfBiAnswerPriceBehind`). `None`: the rule's.
    pub fn wrong_point(&self, kind: i64, tk: &PosWithdraw, stater_key: &[u8; 32], outs: &Outs, held: i64, c: &[i64]) -> Option<i64> {
        self.wrong_point_at(kind, tk, stater_key, outs, held, c, 0)
    }

    /// `wrong_point` of a statement of the time `t0`: a row of a leg with a holding fee by `KpfBiAnswerRowHoldingFee`'s
    /// rule, its price by `KpfBiAnswerPriceHoldingFeeBehind`'s (the same rule of a price).
    #[allow(clippy::too_many_arguments)]
    pub fn wrong_point_at(&self, kind: i64, tk: &PosWithdraw, stater_key: &[u8; 32], outs: &Outs, held: i64, c: &[i64], t0: i64) -> Option<i64> {
        if !self.end_right(kind, tk, stater_key, outs, held) {
            return Some(0);
        }
        if self.x.has_fee() {
            return self.x.rows_wrong_point_fee(kind, tk, c, t0);
        }
        let x = &self.x;
        let shell = crate::thin::Position { t: x.t, legs: x.legs.clone(), a_key: x.a_key, b_key: x.b_key, a_margin: x.a_margin, b_margin: x.b_margin, cooldown: x.cooldown, dispute_period: x.dispute_period, bond_bps: x.bond_bps, a_counter_margin: x.a_counter_margin, b_counter_margin: x.b_counter_margin, reserve: None };
        shell.rows_wrong_point(kind, tk, c)
    }

    /// `KpfBiStateBehind`'s refusals of a statement on this position (`None`: taken).
    pub fn state_refusal(&self, kind: i64, t0: i64, tk: &PosWithdraw, outs: &Outs, ns: i64, asked: i64, stater_key: &[u8; 32], held: i64) -> Option<&'static str> {
        if kind != KIND_POSITION_LIQUIDATE && kind != KIND_POSITION_CLOSE {
            return Some("a statement on a position of this form is a liquidation (3) or a close (4): a withdrawal is not built");
        }
        if t0 < 0 || t0 >= LOCK_TIME_THRESHOLD || t0 % 100 != 0 {
            return Some("its time is of the price grid, below 500,000,000,000");
        }
        let side = tk.side;
        if side != SIDE_A && side != SIDE_B {
            return Some("the side is a (1) or b (2)");
        }
        let st = stater_of(kind, side);
        if self.x.key_of(st) != Some(*stater_key) {
            return Some("a close is the side's own key, a liquidation the other side's");
        }
        if kind == KIND_POSITION_LIQUIDATE && self.behind(side) {
            return Some("a side behind is never liquidated in the position");
        }
        if self.x.time_of(st).is_some_and(|tm| t0 < tm) {
            return Some("before the stater's time");
        }
        if (ns != SIDE_A && ns != SIDE_B) || !self.behind(ns) || asked < 0 {
            return Some("the note is of a side behind, asking nothing or more");
        }
        let other = 3 - ns;
        let other_key = self.x.key_of(other).unwrap_or(NONE);
        let note = EitherNote { sid: self.sid_of(ns), root: self.x.legs_root(), side: ns, payee: self.sid_of(other), key: other_key, asked };
        let list = outs.list();
        if list.is_empty() || list.len() > 2 || list[0].key || list[0].to != note.hash() {
            return Some("the first entry is the note rebuilt from the position");
        }
        if list.len() == 2 && (!list[1].key || self.behind(other) || list[1].to != other_key) {
            return Some("the second entry pays the side in the position");
        }
        if list.iter().map(|o| o.value).sum::<i64>() > held || list.iter().any(|o| o.value < PAY_MIN) {
            return Some("the entries pay 0.1 KAS or more each and no more than the position holds");
        }
        if tk.said().len() < 228 {
            return Some("an end shows its trace");
        }
        None
    }

    /// The statement that every leg leaves at the prices `a` of `t0`: by `side`'s own key (kind 4) or, `side` in the
    /// position and below its maintenance less the tolerance, by the other side's (kind 3). Refused where the script or
    /// its end refuses it.
    pub fn ends_by(&self, kind: i64, side: i64, a: &[i64], t0: i64, held: i64) -> Result<(Statement, PosWithdraw, EitherEnd)> {
        self.check()?;
        if a.len() != self.x.legs.len() {
            return no("an end states one price a leg");
        }
        let stater_key = self.x.key_of(stater_of(kind, side)).ok_or_else(|| Error::Invalid("an end is of side a (1) or b (2)".into()))?;
        let named = (self.x.legs.len() == 1) as i64;
        let rows = self.x.trace_without_at(a, named, t0);
        let b = self.bound(kind, side, t0);
        let e = b.ended(kind, side, named, &rows, &stater_key, held).ok_or_else(|| {
            Error::Invalid(if kind == KIND_POSITION_LIQUIDATE { "a side behind is never liquidated, and a side in the position only below its maintenance less the tolerance, its whole gain counted".into() } else { "no close: the stater is not the side's key".into() })
        })?;
        let l = &self.x.legs[0];
        let leave = (named == 1).then(|| (crate::reserve::Head::of(l), crate::reserve::units_of(l)));
        let tk = PosWithdraw { side, amount: e.fee, rows, skip: named, leave };
        let outs = self.end_outs(&e);
        if let Some(why) = self.state_refusal(kind, t0, &tk, &outs, e.note.side, e.note.asked, &stater_key, held) {
            return no(format!("KpfBiStateBehind refuses it: {why}"));
        }
        let st = Statement { position: b.hash(), dispute_period: self.x.dispute_period, max_delay: self.x.t.late_daa, kind, t0, arg: tk.arg(), outs, bond: self.x.bond_of(stater_of(kind, side)), stater_key, held };
        Ok((st, tk, e))
    }
}

// ---------------------------------------------------------------- a reserve as a script shows it

/// A reserve as a script shows it by its parts: its terms (90 bytes), its four rows (420), the 69 bytes of its books
/// (`Reserve::books_head`) and its moving part (171). `None` where they are not one reserve's.
pub fn reserve_of_parts(terms: &[u8], rows: &[u8], books: &[u8], moving: &[u8]) -> Option<Reserve> {
    if terms.len() != 90 || rows.len() != 420 || books.len() != 69 || moving.len() != 171 || books[0] != 0x08 {
        return None;
    }
    // (The parts of a reserve with no claims and no option rows, read as its object's bytes; then its books.)
    let b = [&[21u8][..], terms, rows, moving].concat();
    let crate::posobj::PosObj::Reserve(mut r) = crate::posobj::PosObj::decode(&b).ok()? else { return None };
    let n = |at: usize| (books[at] == 0x08).then(|| crate::state::int8(&books[at + 1..at + 9]));
    r.claims = crate::reserve::Claims { paid1: n(9)?, owed2: n(18)?, paid2: n(27)? };
    r.root = books.get(37..69)?.try_into().ok()?;
    let rows_gross: i64 = r.rows.iter().take(RESERVE_ROWS).map(|x| x.gross).sum();
    r.dgross = n(0)? - rows_gross;
    (r.books_head() == books && r.rows_bytes() == rows && r.terms() == terms && r.moving() == moving).then_some(r)
}

/// The reserve `KpfResOpenBilateral` writes of the terms and the moving part it shows: no rows, no claims, the opened
/// root of option rows.
pub fn reserve_opened_of(terms: &[u8], moving: &[u8]) -> Option<Reserve> {
    let rows: Vec<u8> = (0..RESERVE_ROWS).flat_map(|_| ReserveRow::EMPTY.bytes()).collect();
    let books = [i9(0), crate::reserve::Claims::default().bytes(), p33(&Reserve::root_opened())].concat();
    reserve_of_parts(terms, &rows, &books, moving)
}

// ---------------------------------------------------------------- the objects a folder keeps

/// The first byte of an object of this form among a bilateral registry's objects (`BilateralObj::Either`).
pub const EITHER_OBJ_TAG: u8 = 0xE5;

/// An object of this form as a folder keeps it, the watch follows it and the Indexer rebuilds it: a reserve of a
/// bilateral registry (with the seed of its id), an order of tag 32, a position of 249 bytes, a statement on one (with
/// the note its first entry writes), the same disputed at a point, a note of kind 33 (with its leg; none: a claim).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EitherObj {
    Reserve { r: Reserve, seed: [u8; 32] },
    Order(EitherOrder),
    Position(Either),
    Statement { on: Either, st: Statement, said: Vec<u8>, note: EitherNote },
    Pointed { on: Either, q: Pointed, said: Vec<u8>, note: EitherNote },
    /// Its legs: none for a claim, one, or two to six (`KpfResApplyLeftManyBilateral`); their fees, one a leg or none
    /// (`KpfResApplyLeftFeeBilateral` where a leg carries one).
    Note { n: EitherNote, legs: Vec<XLeg>, fees: Vec<Option<HoldingFee>> },
    /// A call stated on a reserve of this form (`KpfResStateShortBilateral`): the reserve as it binds it, with the seed of
    /// its id, and what it says (a trace).
    Call { r: Reserve, seed: [u8; 32], st: Statement, said: Vec<u8> },
    /// The same disputed at a point.
    CallPointed { r: Reserve, seed: [u8; 32], q: Pointed, said: Vec<u8> },
    /// The call of a reserve of this form, written where its statement is applied: every call close shows it.
    Called(crate::reserve::Called),
}

/// The call of the reserve `sid` at `time` of the list `body` (56 bytes a price, four at the most), as a call close
/// shows it: the heads of the list's markets and their prices. `None` where the list is not one.
pub fn called_of(sid: [u8; 32], time: i64, body: &[u8]) -> Option<crate::reserve::Called> {
    if body.len() % 56 != 0 || body.len() > 224 {
        return None;
    }
    let mut heads = [RowHead::EMPTY; crate::reserve::PLACES];
    let mut prices = [0i64; crate::reserve::PLACES];
    for (i, e) in body.chunks(56).enumerate() {
        let n = |at: usize| crate::state::int8(&e[at..at + 8]);
        heads[i] = RowHead { key: crate::ledger::Key::futures(e[0..32].try_into().ok()?), scale: 1, price_max: n(32) };
        prices[i] = n(48);
    }
    let c = crate::reserve::Called { sid, time, heads: crate::reserve::Places(heads), prices: crate::reserve::Places(prices) };
    (c.body() == body).then_some(c)
}

fn note_bytes(n: &EitherNote) -> Vec<u8> {
    [&n.sid[..], &n.root, &sm8(n.side), &n.payee, &n.key, &sm8(n.asked)].concat()
}

fn note_read(b: &[u8]) -> Option<EitherNote> {
    if b.len() < 144 {
        return None;
    }
    let k = |at: usize| -> [u8; 32] { b[at..at + 32].try_into().expect("32") };
    Some(EitherNote { sid: k(0), root: k(32), side: crate::state::int8(&b[64..72]), payee: k(72), key: k(104), asked: crate::state::int8(&b[136..144]) })
}

impl EitherObj {
    pub fn hash(&self) -> [u8; 32] {
        match self {
            EitherObj::Reserve { r, .. } => r.hash(),
            EitherObj::Order(o) => o.hash(),
            EitherObj::Position(p) => p.hash(),
            EitherObj::Statement { st, .. } => st.hash(),
            EitherObj::Pointed { q, .. } => q.hash(),
            EitherObj::Note { n, .. } => n.hash(),
            EitherObj::Call { st, .. } => st.hash(),
            EitherObj::CallPointed { q, .. } => q.hash(),
            EitherObj::Called(c) => c.hash(),
        }
    }

    /// The word a file says of it (`either`).
    pub fn word(&self) -> &'static str {
        match self {
            EitherObj::Reserve { .. } => "reserve",
            EitherObj::Order(_) => "order",
            EitherObj::Position(_) => "position",
            EitherObj::Statement { .. } => "statement",
            EitherObj::Pointed { .. } => "pointed",
            EitherObj::Note { .. } => "note",
            EitherObj::Call { .. } => "call",
            EitherObj::CallPointed { .. } => "call-pointed",
            EitherObj::Called(_) => "called",
        }
    }

    pub fn kind(&self) -> &'static str {
        match self {
            EitherObj::Reserve { .. } => "either reserve",
            EitherObj::Order(_) => "either order",
            EitherObj::Position(_) => "either position",
            EitherObj::Statement { .. } => "either statement",
            EitherObj::Pointed { .. } => "either pointed",
            EitherObj::Note { .. } => "either note",
            EitherObj::Call { .. } => "either call",
            EitherObj::CallPointed { .. } => "either call pointed",
            EitherObj::Called(_) => "either called",
        }
    }

    /// The position it is of: a position, a statement on one, a disputed statement.
    pub fn position(&self) -> Option<&Either> {
        match self {
            EitherObj::Position(p) | EitherObj::Statement { on: p, .. } | EitherObj::Pointed { on: p, .. } => Some(p),
            _ => None,
        }
    }

    /// The least its output holds, as its state says.
    pub fn least(&self) -> i64 {
        match self {
            EitherObj::Reserve { r, .. } => r.held,
            EitherObj::Order(o) => o.margin + o.tip,
            EitherObj::Position(p) => p.pot(),
            EitherObj::Statement { st, .. } => st.held + st.bond,
            EitherObj::Pointed { q, .. } => q.st.held + 2 * q.st.bond,
            EitherObj::Note { .. } => NOTE_MIN,
            EitherObj::Call { st, .. } => st.held + st.bond,
            EitherObj::CallPointed { q, .. } => q.st.held + 2 * q.st.bond,
            EitherObj::Called(_) => crate::reserve::CALL_HOLD,
        }
    }

    /// Its tag, then: a reserve, the length of its object's bytes, those bytes and its seed; an order, its terms' hash,
    /// its owner, its reserve and its nine numbers; a position, its 450 bytes of a file; a statement, the position as it
    /// binds it, the statement, its note and what it says; a disputed one, the disputer and the point before the note; a
    /// note, its six fields and its leg's 111 bytes (none: a claim).
    pub fn encode(&self) -> Vec<u8> {
        let body = match self {
            EitherObj::Reserve { r, seed } => {
                let b = crate::posobj::PosObj::Reserve(*r).encode();
                [vec![1], (b.len() as u16).to_le_bytes().to_vec(), b, seed.to_vec()].concat()
            }
            EitherObj::Order(o) => [vec![2], o.tpl.to_vec(), o.owner.to_vec(), o.sid.to_vec(), o.numbers()].concat(),
            EitherObj::Position(p) => [vec![3], p.file_bytes()].concat(),
            EitherObj::Statement { on, st, said, note } => [vec![4], on.file_bytes(), crate::bilateral::stated_bytes(st), note_bytes(note), said.clone()].concat(),
            EitherObj::Pointed { on, q, said, note } => [vec![5], on.file_bytes(), crate::bilateral::stated_bytes(&q.st), q.disputer.to_vec(), sm8(q.point).to_vec(), note_bytes(note), said.clone()].concat(),
            EitherObj::Note { n, legs, fees } => [vec![6], note_bytes(n), legs_bytes(legs, fees)].concat(),
            EitherObj::Call { r, seed, st, said } => {
                let b = crate::posobj::PosObj::Reserve(*r).encode();
                [vec![7], (b.len() as u16).to_le_bytes().to_vec(), b, seed.to_vec(), crate::bilateral::stated_bytes(st), said.clone()].concat()
            }
            EitherObj::CallPointed { r, seed, q, said } => {
                let b = crate::posobj::PosObj::Reserve(*r).encode();
                [vec![8], (b.len() as u16).to_le_bytes().to_vec(), b, seed.to_vec(), crate::bilateral::stated_bytes(&q.st), q.disputer.to_vec(), sm8(q.point).to_vec(), said.clone()].concat()
            }
            EitherObj::Called(c) => [vec![9], c.sid.to_vec(), sm8(c.time).to_vec(), c.body()].concat(),
        };
        [vec![EITHER_OBJ_TAG], body].concat()
    }

    /// Read back from what follows the tag; refused where the parts are not of one another.
    pub fn decode(b: &[u8]) -> Result<EitherObj> {
        let bad = |why: &str| Error::Decode(format!("not an object of a reserve on either side: {why}"));
        let (sub, rest) = b.split_first().ok_or_else(|| bad("empty"))?;
        let k = |at: usize| -> [u8; 32] { rest[at..at + 32].try_into().expect("32") };
        match sub {
            1 => {
                if rest.len() < 2 {
                    return Err(bad("a reserve's length"));
                }
                let n = u16::from_le_bytes([rest[0], rest[1]]) as usize;
                if rest.len() != 2 + n + 32 {
                    return Err(bad("a reserve's length"));
                }
                let crate::posobj::PosObj::Reserve(r) = crate::posobj::PosObj::decode(&rest[2..2 + n])? else { return Err(bad("not a reserve")) };
                Ok(EitherObj::Reserve { r, seed: k(2 + n) })
            }
            2 => {
                if rest.len() != 96 + 81 {
                    return Err(bad("an order's length"));
                }
                let o = EitherOrder::from_parts(k(0), k(32), k(64), &rest[96..])?;
                o.check()?;
                Ok(EitherObj::Order(o))
            }
            3 => Ok(EitherObj::Position(Either::from_file_bytes(rest)?)),
            4 | 5 => {
                let (on, pl) = Either::read_prefix(rest).ok_or_else(|| bad("a position"))?;
                let (st, n) = crate::bilateral::stated_read(&rest[pl..]).ok_or_else(|| bad("a statement"))?;
                let mut at = pl + n;
                let q = if *sub == 5 {
                    if rest.len() < at + 40 {
                        return Err(bad("a disputed point"));
                    }
                    let q = Pointed { st, disputer: k(at), point: crate::state::int8(&rest[at + 32..at + 40]) };
                    at += 40;
                    Some(q)
                } else {
                    None
                };
                let note = note_read(&rest[at..]).ok_or_else(|| bad("a note"))?;
                let said = rest[at + 144..].to_vec();
                if st.position != on.hash() || st.arg != blake2b(&said) || PosWithdraw::read(&said).is_none() || st.outs.list().first().map(|o| o.to) != Some(note.hash()) {
                    return Err(bad("the statement is not of the position, the words and the note its file gives"));
                }
                Ok(match q {
                    Some(q) => EitherObj::Pointed { on, q, said, note },
                    None => EitherObj::Statement { on, st, said, note },
                })
            }
            6 => {
                let n = note_read(rest).ok_or_else(|| bad("a note"))?;
                let body = &rest[144..];
                let (legs, fees) = if body.is_empty() {
                    (vec![], vec![])
                } else {
                    let (l, f, _) = (1..=LEGS_MAX).find_map(|k| legs_read(body, k).filter(|(_, _, at)| *at == body.len())).ok_or_else(|| bad("a note's legs"))?;
                    (l, if f.iter().any(|x| x.is_some()) { f } else { vec![] })
                };
                if (!legs.is_empty() && chain_fee(&legs, &fees) != n.root) || (legs.is_empty() && !n.is_claim()) {
                    return Err(bad("a note's legs are its root's, and a note with no leg a claim"));
                }
                Ok(EitherObj::Note { n, legs, fees })
            }
            7 | 8 => {
                if rest.len() < 2 {
                    return Err(bad("a reserve's length"));
                }
                let n = u16::from_le_bytes([rest[0], rest[1]]) as usize;
                if rest.len() < 2 + n + 32 {
                    return Err(bad("a reserve's length"));
                }
                let crate::posobj::PosObj::Reserve(r) = crate::posobj::PosObj::decode(&rest[2..2 + n])? else { return Err(bad("not a reserve")) };
                let seed = k(2 + n);
                let at0 = 2 + n + 32;
                let (st, m) = crate::bilateral::stated_read(&rest[at0..]).ok_or_else(|| bad("a statement"))?;
                let mut at = at0 + m;
                let q = if *sub == 8 {
                    if rest.len() < at + 40 {
                        return Err(bad("a disputed point"));
                    }
                    let q = Pointed { st, disputer: k(at), point: crate::state::int8(&rest[at + 32..at + 40]) };
                    at += 40;
                    Some(q)
                } else {
                    None
                };
                let said = rest[at..].to_vec();
                if st.position != r.hash() || st.arg != blake2b(&said) || st.kind != crate::reserve::KIND_CALL || crate::reserve::Traced::read(&said).is_none() {
                    return Err(bad("the call is not of the reserve and the words its file gives"));
                }
                Ok(match q {
                    Some(q) => EitherObj::CallPointed { r, seed, q, said },
                    None => EitherObj::Call { r, seed, st, said },
                })
            }
            9 => {
                if rest.len() < 40 {
                    return Err(bad("a call's length"));
                }
                Ok(EitherObj::Called(called_of(k(0), crate::state::int8(&rest[32..40]), &rest[40..]).ok_or_else(|| bad("a call's list"))?))
            }
            _ => Err(bad("unknown kind")),
        }
    }
}

// ---------------------------------------------------------------- an addition, and a close by both

impl Either {
    /// `KpfBiDepositBehind`: `delta` added to the margin of `side`, a side in the position, its time written as
    /// `KpfBiDeposit` writes it (`Bilateral::added`: the input `f_landed` shown landed at or after the cooldown).
    pub fn deposited(&self, side: i64, delta: i64, landed: i64, f_landed: i64) -> Result<Either> {
        if (side != SIDE_A && side != SIDE_B) || self.behind(side) {
            return no("a margin is added to a side in the position: a side behind keeps none there, its reserve backs it");
        }
        Ok(Either { x: self.x.added(side, delta, landed, f_landed)?, ..self.clone() })
    }

    /// `KpfBiCloseBothBehind`'s note: of the side `ns`, behind, asking `asked`; its reserve, root, payee and key the
    /// position's, as an end's are.
    pub fn closed_both(&self, ns: i64, asked: i64) -> Result<EitherNote> {
        if (ns != SIDE_A && ns != SIDE_B) || !self.behind(ns) || asked < 0 {
            return no("a close by both writes the note of a side behind, asking nothing or more");
        }
        let o = 3 - ns;
        let key = self.x.key_of(o).ok_or_else(|| Error::Invalid("a position has two keys".into()))?;
        Ok(EitherNote { sid: self.sid_of(ns), root: self.x.legs_root(), side: ns, payee: self.sid_of(o), key, asked })
    }

    /// The least that note holds: a note's least, and a side's least more where it pays into the other side's reserve.
    pub fn both_least(&self, ns: i64) -> i64 {
        NOTE_MIN + if self.behind(3 - ns) { BEHIND_LEAST } else { 0 }
    }

    /// A close by both at the price `a` of `t0` (every leg's) as an end of a side behind writes it (no fee): the note,
    /// what it holds, and the due of the side in the position.
    pub fn both_at(&self, a: i64, t0: i64, held: i64) -> Result<EitherEnd> {
        self.both_at_prices(&vec![a; self.x.legs.len()], t0, held)
    }

    /// `both_at` at a price a leg, `a` (a position of several markets).
    pub fn both_at_prices(&self, a: &[i64], t0: i64, held: i64) -> Result<EitherEnd> {
        self.check()?;
        if a.len() != self.x.legs.len() {
            return no("a price a leg");
        }
        let ns = if self.behind(SIDE_A) { SIDE_A } else { SIDE_B };
        let key = self.x.key_of(ns).ok_or_else(|| Error::Invalid("a position has two keys".into()))?;
        let named = (self.x.legs.len() == 1) as i64;
        let rows = self.x.trace_without_at(a, named, t0);
        self.bound(KIND_POSITION_CLOSE, ns, t0).ended(KIND_POSITION_CLOSE, ns, named, &rows, &key, held).ok_or_else(|| Error::Invalid("the end at that price is not one the rule writes".into()))
    }
}

// ---------------------------------------------------------------- several legs: a merge and a net

pub use crate::bilateral::By;

impl Either {
    /// The position read the other way round (`KpfBiMergeBehind`'s turn): its sides, their reserves and the bits of the
    /// sides that take a side behind swapped, each leg's direction turned.
    pub fn turned(&self) -> Either {
        let hi = self.x.count / K_A;
        let mut x = self.x.turned();
        x.count = self.x.count % K_A + K_A * (hi / 2) + K_B * (hi % 2);
        Either { x, sid_a: self.sid_b, sid_b: self.sid_a }
    }

    /// `KpfBiMergeBehind`: two positions of this form of the same two keys and the same two reserves (the second read
    /// turned where its keys stand the other way round), `held` what each holds and `landed` when, made one by
    /// `KpfBiMerge`'s rules (who signs, the hold: `Bilateral::merge`); a side takes a side behind where it did in both.
    /// The one position, and the second least of each side behind paid back to its key (A's first).
    #[allow(clippy::too_many_arguments)]
    pub fn merged(e1: &Either, held1: i64, landed1: i64, e2: &Either, held2: i64, landed2: i64, f_landed: i64, by: By) -> Result<(Either, Vec<([u8; 32], i64)>)> {
        e1.check()?;
        e2.check()?;
        let o = if (e2.x.a_key, e2.x.b_key) == (e1.x.a_key, e1.x.b_key) { e2.clone() } else { e2.turned() };
        if (o.x.a_key, o.x.b_key, o.sid_a, o.sid_b) != (e1.x.a_key, e1.x.b_key, e1.sid_a, e1.sid_b) {
            return no("KpfBiMergeBehind refuses it: the two positions are of the same two keys and the same two reserves");
        }
        if held1 < e1.pot() || held2 < e2.pot() {
            return no("KpfBiMergeBehind refuses it: each position holds its margins and a least a side behind");
        }
        let strip = |e: &Either| Bilateral { count: e.x.count % K_A, ..e.x.clone() };
        let (b1, b2) = (strip(e1), strip(e2));
        let shown = |x, held, landed| crate::bilateral::Shown { x, held, landed };
        let one = Bilateral::merge(&shown(&b1, held1 - BEHIND_LEAST * e1.nb(), landed1), &shown(&b2, held2 - BEHIND_LEAST * e2.nb(), landed2), f_landed, by).map_err(|x| Error::Invalid(x.to_string().replace("KpfBiMerge", "KpfBiMergeBehind")))?;
        let (h1, h2) = (e1.x.count / K_A, o.x.count / K_A);
        let bits = K_A * ((h1 % 2) * (h2 % 2)) + K_B * ((h1 / 2) * (h2 / 2));
        let e = Either { x: Bilateral { count: one.count + bits, ..one }, sid_a: e1.sid_a, sid_b: e1.sid_b };
        e.check()?;
        let back = [SIDE_A, SIDE_B].into_iter().filter(|s| e1.behind(*s)).filter_map(|s| e1.x.key_of(s).map(|k| (k, BEHIND_LEAST))).collect();
        Ok((e, back))
    }

    /// `KpfBiNetBehind`: the legs at `ia < ib`, of one market and opposite directions, set off by the smaller's size in
    /// this position holding `held`, landed at `landed`, with an input that landed at `f_landed`; who signs as
    /// `KpfBiNet` asks. Each leg's `u` units leave at its own entry; A gains what they owe between the two entries. The
    /// position after (the fixed part of one leg where one is left), the note (of the side behind, or of the side that
    /// loses where both are: its root the two pieces' chain), the least the note holds, and what moved into it from
    /// the margin of a side in the position that loses.
    #[allow(clippy::too_many_arguments)]
    pub fn netted(&self, held: i64, ia: usize, ib: usize, landed: i64, f_landed: i64, by: By) -> Result<(Either, EitherNote, i64, i64)> {
        self.netted_by(held, ia, ib, landed, f_landed, by, 0)
    }

    /// `netted`, with `more` added to what A gains (the fees' move of `netted_fee`).
    #[allow(clippy::too_many_arguments)]
    fn netted_by(&self, held: i64, ia: usize, ib: usize, landed: i64, f_landed: i64, by: By, more: i64) -> Result<(Either, EitherNote, i64, i64)> {
        let bad = |why: &str| no(format!("KpfBiNetBehind refuses it: {why}"));
        self.check()?;
        let n = self.x.legs.len();
        if n < 2 || ia >= ib || ib >= n {
            return bad("two legs of a position of several, the first before the second");
        }
        let (la, lb) = (self.x.legs[ia], self.x.legs[ib]);
        if !((la.dir == LONG && lb.dir == SHORT) || (la.dir == SHORT && lb.dir == LONG)) {
            return bad("the two legs are of opposite directions (legs of one direction are not joined where a side is behind: their entries' rounding would stay in a reserve's basis)");
        }
        let u = la.size.min(lb.size);
        let (el, es) = if la.dir == LONG { (la.entry, lb.entry) } else { (lb.entry, la.entry) };
        let gain = worth(u, es, la.scale) - worth(u, el, la.scale) + more;
        let root = chain_of(&[XLeg { size: u, ..la }, XLeg { size: u, ..lb }]);
        let legs: Vec<XLeg> = self.x.legs.iter().enumerate().filter_map(|(i, l)| {
            let z = if i == ia || i == ib { l.size - u } else { l.size };
            (z > 0).then_some(XLeg { size: z, ..*l })
        }).collect();
        if legs.is_empty() {
            return bad("two legs that cancel whole where they are all the position has: the two close it");
        }
        if (!by.a_signs() && self.x.b_cooldown % 2 != 0) || (!by.b_signs() && self.x.a_cooldown % 2 != 0) {
            return bad("a side that stated on the position (its time odd) is passed by the other's signature alone");
        }
        if f_landed < self.x.cooldown {
            return bad("no input shown landed at or after the position cooldown");
        }
        let w2 = landed + 2 * self.x.t.late_daa;
        if by != By::Both && self.x.cooldown != 0 && f_landed < w2 {
            return bad("unless both sign, an input landed two max delays after a position that carries a position cooldown");
        }
        let (mut am, mut bm) = (self.x.a_margin, self.x.b_margin);
        let both = self.nb() == 2;
        let (q, asked, moved) = if both {
            if gain >= 0 { (SIDE_B, gain, 0) } else { (SIDE_A, -gain, 0) }
        } else {
            let q = if self.behind(SIDE_A) { SIDE_A } else { SIDE_B };
            let gp = if q == SIDE_A { -gain } else { gain };
            if gp >= 0 {
                (q, gp, 0)
            } else {
                if q == SIDE_A { bm += gp } else { am += gp }
                (q, 0, -gp)
            }
        };
        if am < 0 || bm < 0 {
            return bad("the side in the position that loses pays from its margin, which falls below nothing: it adds to it first, or the two close");
        }
        if held < self.pot() {
            return bad("the position holds less than its margins and its leasts");
        }
        let o = 3 - q;
        let key = self.x.key_of(o).ok_or_else(|| Error::Invalid("a position has two keys".into()))?;
        let note = EitherNote { sid: self.sid_of(q), root, side: q, payee: self.sid_of(o), key, asked };
        let left = legs.len() as i64;
        let x = Bilateral { legs, a_margin: am, b_margin: bm, cooldown: self.x.cooldown.max(w2), count: self.x.count - n as i64 + left, ..self.x.clone() };
        Ok((Either { x, ..self.clone() }, note, NOTE_MIN + moved + if both { BEHIND_LEAST } else { 0 }, moved))
    }

    /// The script of this position's form for `base`: `base` of one leg, its twin of several (whose fixed part is
    /// `Either::fixed`'s of several legs).
    pub fn named(&self, base: &'static str) -> &'static str {
        if self.x.legs.len() < 2 {
            return base;
        }
        match base {
            "KpfBiStateBehind" => "KpfBiStateLegsBehind",
            "KpfBiAnswerCloseBehind" => "KpfBiAnswerCloseLegsBehind",
            "KpfBiAnswerPriceBehind" => "KpfBiAnswerPriceLegsBehind",
            "KpfBiCloseBothBehind" => "KpfBiCloseBothLegsBehind",
            _ => base,
        }
    }

    /// The pieces a net of the legs at `ia < ib` takes out of each reserve (the legs of its note).
    pub fn net_pieces(&self, ia: usize, ib: usize) -> Option<[XLeg; 2]> {
        let (la, lb) = (*self.x.legs.get(ia)?, *self.x.legs.get(ib)?);
        let u = la.size.min(lb.size);
        Some([XLeg { size: u, ..la }, XLeg { size: u, ..lb }])
    }

    /// The fees of the two pieces of `net_pieces` (each leg's, its clock kept), or none where neither carries one.
    pub fn net_piece_fees(&self, ia: usize, ib: usize) -> Vec<Option<HoldingFee>> {
        let f = vec![self.x.fee_of(ia), self.x.fee_of(ib)];
        if f.iter().any(|x| x.is_some()) {
            f
        } else {
            vec![]
        }
    }

    /// Whether the count carries the flag of a holding fee (its legs then go to the fee's twins).
    pub fn flagged(&self) -> bool {
        (self.x.count % K_A) / MARK >= FEE_FLAG
    }

    /// Whether the count carries the mark: its legs may be of several markets, and it is merged across markets with
    /// another that carries it.
    pub fn marked(&self) -> bool {
        ((self.x.count % K_A) / MARK) % 2 == 1
    }

    /// The fees of the legs, one a leg (none where no leg carries one).
    pub fn fees(&self) -> Vec<Option<HoldingFee>> {
        (0..self.x.legs.len()).map(|i| self.x.fee_of(i)).collect()
    }

    /// `KpfBiMergeHoldingFeeBehind`: `merged` of two positions of which one carries the count's flag at the least, both
    /// keys signing (`Bilateral::merge_fee`'s rules): each leg keeps its fee and its clock.
    #[allow(clippy::too_many_arguments)]
    pub fn merged_fee(e1: &Either, held1: i64, landed1: i64, e2: &Either, held2: i64, landed2: i64, f_landed: i64) -> Result<(Either, Vec<([u8; 32], i64)>)> {
        e1.check()?;
        e2.check()?;
        if !e1.flagged() && !e2.flagged() {
            return no("KpfBiMergeHoldingFeeBehind refuses it: neither position carries the flag of a holding fee (KpfBiMergeBehind merges them)");
        }
        let o = if (e2.x.a_key, e2.x.b_key) == (e1.x.a_key, e1.x.b_key) { e2.clone() } else { e2.turned() };
        if (o.x.a_key, o.x.b_key, o.sid_a, o.sid_b) != (e1.x.a_key, e1.x.b_key, e1.sid_a, e1.sid_b) {
            return no("KpfBiMergeHoldingFeeBehind refuses it: the two positions are of the same two keys and the same two reserves");
        }
        if held1 < e1.pot() || held2 < e2.pot() {
            return no("KpfBiMergeHoldingFeeBehind refuses it: each position holds its margins and a least a side behind");
        }
        if e1.marked() != e2.marked() {
            return no("KpfBiMergeHoldingFeeBehind refuses it: the two marks differ (only positions of equal marks are merged)");
        }
        let head = Bilateral::head_of(&e1.x.legs[0]);
        if !e1.marked() && e2.x.legs.iter().any(|l| Bilateral::head_of(l) != head) {
            return no("KpfBiMergeHoldingFeeBehind refuses it: the legs are of one market, without the mark");
        }
        let strip = |e: &Either| Bilateral { count: e.x.count % K_A, ..e.x.clone() };
        let (b1, b2) = (strip(e1), strip(e2));
        let shown = |x, held, landed| crate::bilateral::Shown { x, held, landed };
        let one = Bilateral::merge_fee(&shown(&b1, held1 - BEHIND_LEAST * e1.nb(), landed1), &shown(&b2, held2 - BEHIND_LEAST * e2.nb(), landed2), f_landed).map_err(|x| Error::Invalid(x.to_string().replace("KpfBiMergeHoldingFee", "KpfBiMergeHoldingFeeBehind")))?;
        let (h1, h2) = (e1.x.count / K_A, o.x.count / K_A);
        let bits = K_A * ((h1 % 2) * (h2 % 2)) + K_B * ((h1 / 2) * (h2 / 2));
        let e = Either { x: Bilateral { count: one.count + bits, ..one }, sid_a: e1.sid_a, sid_b: e1.sid_b };
        e.check()?;
        let back = [SIDE_A, SIDE_B].into_iter().filter(|s| e1.behind(*s)).filter_map(|s| e1.x.key_of(s).map(|k| (k, BEHIND_LEAST))).collect();
        Ok((e, back))
    }

    /// `KpfBiNetHoldingFeeBehind`: `netted` of a position under the count's flag, the fees of the units that cancel paid
    /// as `KpfBiNetHoldingFee` pays them (`bilateral::net_fees` of two legs of opposite directions: the earlier clock's
    /// fee to the later clock where both carry one, the balance from the later clock to `t`, signed by the side it is
    /// paid to), each sum rounded against its payer unless its payee signs. What A gains so is moved as `netted` moves
    /// it; the pieces keep their fees and clocks in the note's root.
    #[allow(clippy::too_many_arguments)]
    pub fn netted_fee(&self, held: i64, ia: usize, ib: usize, t: i64, landed: i64, f_landed: i64, by: By) -> Result<(Either, EitherNote, i64, i64)> {
        let bad = |why: &str| no(format!("KpfBiNetHoldingFeeBehind refuses it: {why}"));
        if !self.flagged() {
            return bad("the position carries no flag of a holding fee (KpfBiNetBehind nets it)");
        }
        let n = self.x.legs.len();
        if n < 2 || ia >= ib || ib >= n {
            return bad("two legs of a position of several, the first before the second");
        }
        let (la, lb) = (self.x.legs[ia], self.x.legs[ib]);
        if la.dir == lb.dir {
            return bad("the two legs are of opposite directions");
        }
        let u = la.size.min(lb.size);
        let nf = crate::bilateral::net_fees(&la, self.x.fee_of(ia), &lb, self.x.fee_of(ib), u, t, f_landed, by).map_err(|w| Error::Invalid(format!("KpfBiNetHoldingFeeBehind refuses it: {w}")))?;
        // (The price part is `netted`'s; the fees move A's gain by `to_a`.)
        let plain = Either { x: Bilateral { fees: vec![], count: self.x.count - MARK * FEE_FLAG, ..self.x.clone() }, ..self.clone() };
        let (after, note, least, moved) = plain.netted_by(held, ia, ib, landed, f_landed, by, nf.to_a)?;
        let fees: Vec<Option<HoldingFee>> = (0..n).filter(|i| if *i == ia || *i == ib { self.x.legs[*i].size > u } else { true }).map(|i| self.x.fee_of(i)).collect();
        let x = Bilateral { fees: if fees.iter().any(|f| f.is_some()) { fees } else { vec![] }, count: after.x.count + MARK * FEE_FLAG, ..after.x };
        let root = chain_fee(&self.net_pieces(ia, ib).expect("two legs"), &self.net_piece_fees(ia, ib));
        Ok((Either { x, ..after }, EitherNote { root, ..note }, least, moved))
    }
}

// ---------------------------------------------------------------- a hand-over and an offered side

/// What a hand-over or the taking of an offered side writes (docs/DESIGN-RESERVE-EITHER-SIDE.md, "A hand-over and an
/// offered side"): the position after and what it holds; a leaver behind's note (of its reserve, the position's legs and
/// its side, to no reserve, asking nothing: the legs leave its row at their entries) and what it holds, the side's
/// least and what the leaver is paid; what a leaver in the position is paid at its key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Handed {
    pub position: Either,
    pub value: i64,
    pub note: Option<(EitherNote, i64)>,
    pub to_leaver: i64,
}

impl Either {
    /// The counter margin the other side asked of `side` (in sompi at the match): what a newcomer in the position after a
    /// side behind brings at the least.
    pub fn ask_of(&self, side: i64) -> i64 {
        if side == SIDE_A {
            self.x.b_counter_margin
        } else {
            self.x.a_counter_margin
        }
    }

    /// Whether the side that stays when `side` leaves took a side behind (its bit of the count: 1 for A, 2 for B).
    /// Whether a hand-over or a taking of `side` changes what backs it (review T40-1): a leaver behind a reserve, or a
    /// newcomer behind one. There the side that stays signs too: the new backing is measured at the leg's entry, not
    /// at the market, and what the leaver owes since the entry is settled by nobody else. Without that signature the
    /// plain form serves: the leaver closes the leg (an end, at a price of the grid, disputable) and the newcomer
    /// enters at the market.
    pub fn backing_changes(&self, side: i64, newcomer_behind: bool) -> bool {
        self.behind(side) || newcomer_behind
    }

    pub fn stayer_takes_behind(&self, side: i64) -> bool {
        let hi = self.x.count / K_A;
        if side == SIDE_A {
            hi / 2 == 1
        } else {
            hi % 2 == 1
        }
    }

    /// The rules `KpfBiHandOverBehind` and `KpfOfferTakeBehind` share of a newcomer `to` at `side`, behind `to_sid`
    /// (`NONE`: in the position): neither key of the position; behind, a reserve that is not the other side's, only where
    /// the side that stays took a side behind (RE-3: a side that took coins only never faces a reserve unasked), and of a
    /// position of one leg (the reserve's take holds one); in the position, facing a side behind (the position keeps
    /// one: a 249-byte position never becomes 183).
    fn newcomer_ok(&self, side: i64, to: [u8; 32], to_sid: [u8; 32]) -> Result<()> {
        let bad = |why: &str| no(format!("the side is not handed so: {why}"));
        if side != SIDE_A && side != SIDE_B {
            return bad("a side is 1 (A) or 2 (B)");
        }
        if to == self.x.a_key || to == self.x.b_key {
            return bad("the newcomer is neither key of the position");
        }
        let o = 3 - side;
        if to_sid != NONE {
            if to_sid == self.sid_of(o) {
                return bad("the newcomer's reserve is the other side's");
            }
            if !self.stayer_takes_behind(side) {
                return bad("the side that stays took no side behind (its order faced coins only): a newcomer behind a reserve is refused");
            }
            if self.x.legs.len() != 1 {
                return bad("a newcomer behind a reserve takes a position of one leg (KpfResTakeHandOver takes one); a position of several is handed to a newcomer in the position, or closed");
            }
        } else if !self.behind(o) {
            return bad("a newcomer in the position faces a side behind: the position keeps one");
        }
        Ok(())
    }

    /// The position after `side` passes to `to` behind `to_sid` with the margin `nm` (the time as `Bilateral::passed`
    /// writes it), and what is written beside it: `pay` into a leaver behind's note, or to a leaver in the position.
    #[allow(clippy::too_many_arguments)]
    fn passed_to(&self, side: i64, to: [u8; 32], to_sid: [u8; 32], nm: i64, landed: i64, f_landed: i64, held: i64, pay: i64) -> Result<Handed> {
        if held < self.pot() {
            return no("the position holds less than its margins and a least a side behind: it is handed to nobody");
        }
        let mut x = self.x.passed(side, to, landed, f_landed, held)?;
        if side == SIDE_A {
            x.a_margin = nm;
        } else {
            x.b_margin = nm;
        }
        let mut p = Either { x, ..self.clone() };
        if side == SIDE_A {
            p.sid_a = to_sid;
        } else {
            p.sid_b = to_sid;
        }
        p.check()?;
        let key = self.x.key_of(side).ok_or_else(|| Error::Invalid("a position has two keys".into()))?;
        let lb = self.behind(side);
        let m = self.margin_of(side);
        let value = held - m + nm + BEHIND_LEAST * ((to_sid != NONE) as i64 - lb as i64);
        let note = lb.then(|| (EitherNote { sid: self.sid_of(side), root: self.x.legs_root(), side, payee: NONE, key, asked: 0 }, BEHIND_LEAST + pay));
        Ok(Handed { position: p, value, note, to_leaver: if lb { 0 } else { pay } })
    }

    /// `KpfBiHandOverBehind`: `side` handed to `to`, behind its reserve `to_sid` (`NONE`: in the position), both keys
    /// signing. A newcomer behind keeps no margin in the position, and a leaver in the position is paid its margin back;
    /// a newcomer in the position after a side behind brings `margin`, the counter margin the other side asked of the
    /// side or more; after a side in the position the margin stays. A leaver behind is paid `paid` into its reserve (RE-5);
    /// where the leaver is in the position what the two pay each other is theirs, and `paid` is nothing. `landed` is
    /// when the position's input landed, `f_landed` the input shown, `held` what the position holds.
    #[allow(clippy::too_many_arguments)]
    pub fn handed(&self, side: i64, to: [u8; 32], to_sid: [u8; 32], margin: i64, paid: i64, landed: i64, f_landed: i64, held: i64) -> Result<Handed> {
        self.check()?;
        self.newcomer_ok(side, to, to_sid).map_err(|x| Error::Invalid(format!("KpfBiHandOverBehind refuses it: {x}")))?;
        let lb = self.behind(side);
        if !(0..=MARGIN_MAX).contains(&paid) || (!lb && paid != 0) {
            return no("KpfBiHandOverBehind refuses it: what the newcomer pays is said only into a leaver behind's reserve, 0 to MARGIN_MAX (a leaver in the position is paid beside the transaction)");
        }
        let m = self.margin_of(side);
        let nm = if to_sid != NONE {
            0
        } else if lb {
            if margin < self.ask_of(side) || margin > MARGIN_MAX {
                return no(format!("KpfBiHandOverBehind refuses it: a newcomer in the position after a side behind brings the counter margin the other side asked of the side, {} sompi, or more", self.ask_of(side)));
            }
            margin
        } else {
            m
        };
        let pay = if lb { paid } else if to_sid != NONE { m } else { 0 };
        self.passed_to(side, to, to_sid, nm, landed, f_landed, held, pay)
    }

    /// The hash an offer of `side` of this position names: `blake2b(push(fixed) + m)`, `m` the 249 bytes with both
    /// margins (67, 76), the position cooldown (85) and the other side's time (175 where the side is A, 166 where B)
    /// written as zeros (`Bilateral::offer_hash` of this form: its reserves stay in it).
    pub fn offer_hash(&self, side: i64) -> Result<[u8; 32]> {
        let other = match side {
            SIDE_A => 175,
            SIDE_B => 166,
            _ => return no("a side is 1 (A) or 2 (B)"),
        };
        let mut m = self.moving();
        for k in [67usize, 76, 85, other] {
            m[k..k + 8].fill(0);
        }
        Ok(blake2b(&[p33(&self.fixed()), m].concat()))
    }

    /// The note that offers `side` of this position (`KpfOfferPlaceBilateral`, which never reads the position): its base
    /// the side's margin now (nothing for a side behind).
    pub fn offered(&self, side: i64, price: i64, gift: i64, to: [u8; 32], expiry: i64) -> Result<BilateralOffer> {
        let key = self.x.key_of(side).ok_or_else(|| Error::Invalid("a side is 1 (A) or 2 (B)".into()))?;
        let o = BilateralOffer { h: self.offer_hash(side)?, key, side, base: self.margin_of(side), price, gift, to, expiry };
        o.check()?;
        Ok(o)
    }

    /// Whether the note `o` is of this position: its hash is this position's at its side, and its key the side's.
    pub fn offer_of(&self, o: &BilateralOffer) -> bool {
        self.x.key_of(o.side) == Some(o.key) && self.offer_hash(o.side).is_ok_and(|h| h == o.h)
    }

    /// What the leaver of `o` is paid, the note holding `note_held`: the price, the side's margin above the base and the
    /// note's coins less the gift (`None` where the margin is below the base or out of range).
    pub fn offer_pay(&self, o: &BilateralOffer, note_held: i64) -> Option<i64> {
        let m = self.margin_of(o.side);
        if m < o.base {
            return None;
        }
        o.price.checked_add(m - o.base)?.checked_add(note_held.checked_sub(o.gift)?)
    }

    /// `KpfOfferTakeBehind`: the side `o` offers taken by `n`, behind its reserve `n_sid` (`NONE`: in the position, adding
    /// `delta`; after a leaver behind, the counter margin asked of the side or more). A newcomer behind adds nothing and
    /// takes the side only at a price of the base or more: the leaver's margin leaves the position to the leaver. The
    /// leaver is paid the price, the margin above the base and the note's coins less the gift: into its reserve where it
    /// is behind (RE-5), at its key where it is in the position.
    #[allow(clippy::too_many_arguments)]
    pub fn offer_taken(&self, o: &BilateralOffer, n: [u8; 32], n_sid: [u8; 32], delta: i64, landed: i64, f_landed: i64, held: i64, note_held: i64) -> Result<Handed> {
        let bad = |why: String| no(format!("KpfOfferTakeBehind refuses it: {why}"));
        self.check()?;
        if !self.offer_of(o) {
            return bad("the note is not of this position: its hash leaves out the two margins, the position cooldown and the other side's time, and nothing else".into());
        }
        if !o.anyone() && o.to != n {
            return bad("the note names another taker".into());
        }
        self.newcomer_ok(o.side, n, n_sid).map_err(|x| Error::Invalid(format!("KpfOfferTakeBehind refuses it: {x}")))?;
        let m = self.margin_of(o.side);
        if m < o.base {
            return bad("the side's margin is below what the note read".into());
        }
        if !(0..=MARGIN_MAX).contains(&delta) || m.checked_add(delta).is_none_or(|v| v > MARGIN_MAX) {
            return bad("the margin the taker adds is below nothing or takes the side's margin past MARGIN_MAX".into());
        }
        let nm = if n_sid != NONE {
            if delta != 0 || o.price < o.base {
                return bad("a newcomer behind adds nothing to the position, and takes the side at a price of the base or more (the leaver's margin leaves the position to it)".into());
            }
            0
        } else {
            if self.behind(o.side) && delta < self.ask_of(o.side) {
                return bad(format!("a newcomer in the position after a side behind adds the counter margin the other side asked of the side, {} sompi, or more", self.ask_of(o.side)));
            }
            m + delta
        };
        let pay = self.offer_pay(o, note_held).ok_or_else(|| Error::Invalid("KpfOfferTakeBehind refuses it: what the leaver is paid is beyond what is counted".into()))?;
        self.passed_to(o.side, n, n_sid, nm, landed, f_landed, held, pay)
    }
}
