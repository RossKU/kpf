//! A reserve on either side, the first piece (docs/DESIGN-RESERVE-EITHER-SIDE.md, section 9): the shape's entry and
//! end, uncalled, with part payments to a key. A bilateral position whose sides each keep their margin in it or behind
//! a reserve of their own: the 183 bytes of a bilateral position and two pushes, each side's reserve id or 32 zero
//! bytes (249 bytes; both zero is the 183-byte form, which nothing here touches). The model of an order of this form
//! (tag 32), of the match that writes such a position (`KpfOrderMatchBehind`) and of each reserve's take of the leg
//! (`KpfResTakeLeg`), of a close and a liquidation and their end (`KpfBiStateBehind`, `KpfBiAnswerCloseBehind`), of
//! the note an end writes (kind 33) and of its payer (`KpfResApplyLeftBilateral`). Every amount a script checks is
//! computed here with the scripts' integer arithmetic, so that a test holds the two to each other.

use crate::bilateral::{fee_leg_bytes, fee_leg_ok, is_step, least_of, part_paid, rate_down, rate_up, share, stater_of, step_fee, step_time, two_bond, worth, Bilateral, BilateralOffer, BilateralTerms, HoldingFee, FEE_FLAG, FEE_TICK, FEE_TICKS_MAX, MARK, PAY_MIN, RATE_MAX};
use crate::committee::blake2b;
use crate::cross::{XLeg, MARGIN_MAX, SIDE_A, SIDE_B};
use crate::error::{Error, Result};
use crate::reserve::{gross_rate_up, Reserve, ReserveRow, RowHead, NOTE_MIN, RESERVE_ROWS};
use crate::state::{sm8, BPS, LOCK_TIME_THRESHOLD, LONG, SHORT};
use crate::thin::{leg_bytes, Out, Outs, Pointed, PosWithdraw, Row, Statement, KIND_POSITION_CLOSE, KIND_POSITION_LIQUIDATE, KIND_POSITION_WITHDRAW, ORDER_SIZE_MAX};

/// What the position holds for each side behind, and what a side behind's order takes for each match: the least of the
/// note its end writes (RE-8: at 0.2 KAS a match of two sides behind with both orders resting is not minable).
pub const BEHIND_LEAST: i64 = 100_000_000;
/// The tag of an order of a market's one book, a side in the position or behind a reserve (docs/DESIGN-ONE-BOOK.md).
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
/// What a payer writes at a reserve's call place where a note asks more than it holds free of its claims: a mark, not
/// a time ("The call, written again", 1).
pub const CALLED: i64 = 1;
/// How long a call stands before `KpfResWithdrawBilateral.back` counts its claims whole, in DAA (review A24F-2): a close
/// stated at the call, one dispute of it and its answer. Counted from when the reserve called landed, which the first
/// step of `back` writes in place of `CALLED` (`call_dated`).
pub const CALL_WAIT_DAA: i64 = 3_600;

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

/// An order of a market's one book (tag 32; docs/DESIGN-ONE-BOOK.md): the reserve behind its side (`NONE`: the side
/// in the position), its fields and its fee.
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
    /// What its side pays the other a day, in hundredths of a basis point of the match's price a unit (below zero, what
    /// it is paid): resting, the fee it asks; crossing, the most it pays.
    pub fee: i64,
    /// Its first landing (review IR20-1): 0 where the order is its placement's own output; what rests of an order after
    /// a match carries the landing of the order it is a part of (`bilateral::first_landing`).
    pub first: i64,
    /// Its seed, the twelfth number: its owner's, or, in what rests of an order, its side's birth in the match that left
    /// it (`bilateral::side_birth`).
    pub seed: crate::bilateral::Seed,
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
    /// The twelve numbers after the `sid`, pushes of 8 bytes: what the match and the take are shown of it (108 bytes).
    /// The twelfth, its seed, is 8 bytes as they are.
    pub fn numbers(&self) -> Vec<u8> {
        let v: Vec<u8> = [self.direction, self.left, self.price, self.margin, self.tip, self.counter_margin, self.margin_cap, self.min_fill, self.expiry, self.fee, self.first].iter().flat_map(|v| i9(*v)).collect();
        [v, vec![0x08], self.seed.to_vec()].concat()
    }

    /// The order of a side in the position `o` as an order of this form: the same state.
    pub fn of_side(o: &crate::bilateral::BilateralOrder) -> EitherOrder {
        EitherOrder { tpl: o.tpl, owner: o.owner, sid: NONE, direction: o.direction, left: o.left, price: o.price, margin: o.margin, tip: o.tip, counter_margin: o.counter_margin, margin_cap: o.margin_cap, min_fill: o.min_fill, expiry: o.expiry, fee: o.fee, first: o.first, seed: o.seed }
    }

    /// This order as an order of a side in the position, where it names no reserve: the same state, which
    /// `KpfOrderMatch` opens beside another such.
    pub fn in_position(&self) -> Option<crate::bilateral::BilateralOrder> {
        (!self.behind()).then_some(crate::bilateral::BilateralOrder { tpl: self.tpl, owner: self.owner, direction: self.direction, left: self.left, price: self.price, margin: self.margin, tip: self.tip, counter_margin: self.counter_margin, margin_cap: self.margin_cap, min_fill: self.min_fill, expiry: self.expiry, fee: self.fee, first: self.first, seed: self.seed })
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
            && (0..LOCK_TIME_THRESHOLD).contains(&self.expiry)
            && (-crate::bilateral::FEE_K_MAX..=crate::bilateral::FEE_K_MAX).contains(&self.fee)
            && self.first >= 0;
        if ok {
            Ok(())
        } else {
            no("an order of this form has 1 to 2,000,000,000 units left, a limit above zero, a margin above zero (a side behind: one least of 1 KAS or more), a margin and a tip of at most MARGIN_MAX, a counter margin and a margin cap of 0 to 10,000 basis points, a min fill of 0 to 2,000,000,000, an expiry below 500,000,000,000, a fee of at most 50,000 hundredths of a basis point in size (500 bp a day) and a first landing not below zero")
        }
    }

    /// `KpfOrderPlace`'s checks: a direction of 1, 2, 21 or 22, each 10 more with the mark; the ranges, the fee's
    /// among them.
    pub fn check(&self) -> Result<()> {
        if ![1, 2, 11, 12, 21, 22, 31, 32].contains(&self.direction) {
            return no("an order of this form is long (1) or short (2), or long (21) or short (22) taking a side behind, each 10 more with the mark");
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
        blake2b(&self.fixed_shown())
    }

    /// What the fixed part is the hash of (123 bytes, 132 of several legs): a close by both shows it.
    pub fn fixed_shown(&self) -> Vec<u8> {
        let mark = if self.x.legs.len() >= 2 { i9(LEGS_TAG) } else { vec![] };
        [self.x.terms(), p33(&self.x.legs_root()), mark].concat()
    }

    pub fn hash(&self) -> [u8; 32] {
        blake2b(&[p33(&self.fixed()), self.moving()].concat())
    }

    /// What `KpfStmtVoid` is shown of it: the push of its fixed part's hash and its 249 bytes, 282 in all
    /// (`thin::EITHER_SHOWN`), whose hash is its state.
    pub fn shown(&self) -> Vec<u8> {
        [p33(&self.fixed()), self.moving()].concat()
    }

    /// The position `KpfStmtVoid` writes again of `st`, a statement that binds this position (its stater's time written),
    /// landed at `landed`: late, before its stater may state again, with the margin of the side that did not state raised
    /// by its quarter where that side is in the position (`Statement::void_split_shown`, held to `MARGIN_MAX`); of a time
    /// ahead or later than that, or where the cut is burned, this one. Everything else of it as it is.
    pub fn voided(&self, st: &Statement, landed: u64) -> Either {
        let shown = self.shown();
        let mut e = self.clone();
        if st.void_rule(landed, true) == crate::thin::VoidRule::LateBilateral && !st.void_burns(landed, &shown) {
            if let (Some((_, _, credit)), Some(at)) = (st.void_split_shown(landed, &shown), crate::thin::void_credit_at(&shown, &st.stater_key)) {
                if at == crate::thin::SHOWN_A_MARGIN_AT {
                    e.x.a_margin += credit;
                } else {
                    e.x.b_margin += credit;
                }
            }
        }
        e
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

    /// The position as a statement of `kind` on `side` at `t0` stated by `stater_key` binds it
    /// (`Bilateral::bound_by`): a side's key writes its own time, any other key none (docs/DESIGN-EXIT-ONE.md, 2.3).
    pub fn bound_by(&self, kind: i64, side: i64, t0: i64, stater_key: &[u8; 32]) -> Either {
        Either { x: self.x.bound_by(kind, side, t0, stater_key), ..self.clone() }
    }

    /// The position a statement of `kind` on `side` at `t0` by `stater_key` binds, as `KpfBiStateBehind` writes it:
    /// through an exit note (`noted`) `bound_by` (a side's key its own time, any other none); without one, the stater's
    /// time where it is the stating side's key (`bound`), and none where it is any other key, the other side's among
    /// them (anyone's close of a side behind a called reserve).
    pub fn bound_stated(&self, kind: i64, side: i64, t0: i64, stater_key: &[u8; 32], noted: bool) -> Either {
        if noted {
            self.bound_by(kind, side, t0, stater_key)
        } else if self.x.key_of(stater_of(kind, side)) == Some(*stater_key) {
            self.bound(kind, side, t0)
        } else {
            self.clone()
        }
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
            birth: [b[m + 139..m + 147].try_into().expect("8"), b[m + 148..m + 156].try_into().expect("8")],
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
    /// An order read back from its terms' hash, its owner, its reserve and its twelve numbers (108 bytes).
    pub fn from_parts(tpl: [u8; 32], owner: [u8; 32], sid: [u8; 32], numbers: &[u8]) -> Result<EitherOrder> {
        if numbers.len() != 108 || (0..12).any(|i| numbers[9 * i] != 0x08) {
            return no("an order's twelve numbers are twelve pushes of 8 bytes");
        }
        let v = |i: usize| crate::state::int8(&numbers[9 * i + 1..9 * i + 9]);
        Ok(EitherOrder { tpl, owner, sid, direction: v(0), left: v(1), price: v(2), margin: v(3), tip: v(4), counter_margin: v(5), margin_cap: v(6), min_fill: v(7), expiry: v(8), fee: v(9), first: v(10), seed: numbers[100..108].try_into().expect("8") })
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

impl EitherMatched {
    /// The match as `KpfOrderMatchBehind` writes it where its two orders, of the seeds `seeds` (the long's, the
    /// short's), landed at `landed`: each side's birth (`bilateral::side_birth`), carried as its seed by what rests of
    /// its order. For a match the model made with its landings not known (`either_match`); nothing else is moved.
    pub fn born(mut self, seeds: [crate::bilateral::Seed; 2], landed: [i64; 2]) -> EitherMatched {
        let b = [crate::bilateral::side_birth(&seeds[0], landed[0]), crate::bilateral::side_birth(&seeds[1], landed[1])];
        self.position.x.birth = b;
        let seeded = |r: EitherRest, seed: crate::bilateral::Seed| match r {
            EitherRest::Order(o, v) => EitherRest::Order(EitherOrder { seed, ..o }, v),
            r => r,
        };
        self.long_rest = seeded(self.long_rest, b[0]);
        self.short_rest = seeded(self.short_rest, b[1]);
        self
    }
}

/// `KpfOrderMatchBehind`: the long order and the short one (each with what its output holds) of the terms `tpl`
/// matched for `n` units at `x`, their landings not known: taken as one DAA score (the long rests where neither carries
/// a first landing, a fee's clock 0); each side's birth is of its order's seed and that landing.
/// Refused as the script refuses it. The reserves' takes are `take`, one a side behind.
pub fn either_match(tpl: &BilateralTerms, long: &EitherOrder, lv: i64, short: &EitherOrder, sv: i64, n: i64, x: i64) -> Result<EitherMatched> {
    either_match_at(tpl, long, lv, short, sv, n, x, [0, 0])
}

/// `either_match` of two orders whose outputs landed at `landed` (the long's, the short's), as the script reads them
/// (docs/DESIGN-ONE-BOOK.md, 3 and 4, and the corrections of review IR20): the resting order by first landings
/// (`bilateral::first_landing`), its fee the leg's (`bilateral::fee_written`) and its limit the price `x`, any other
/// refused; where the fee is not 0, the market's limit `PRICE_CAP` at the most, the leg an eighth of a leg's bound,
/// its unit's fee `bilateral::unit_fee` counted from the later of the outputs' landings, and the count's flag of a
/// holding fee. A fee of nothing writes a leg of no fee. What rests of each order carries its first landing.
#[allow(clippy::too_many_arguments)]
pub fn either_match_at(tpl: &BilateralTerms, long: &EitherOrder, lv: i64, short: &EitherOrder, sv: i64, n: i64, x: i64, landed: [i64; 2]) -> Result<EitherMatched> {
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
        return no("one side at least is behind a reserve: two sides in the position match by KpfOrderMatch");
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
    // The resting order, by first landings: its limit is the price (review IR20-1 and IR20-3).
    let first = [crate::bilateral::first_landing(long.first, landed[0]), crate::bilateral::first_landing(short.first, landed[1])];
    let at = crate::bilateral::match_price(long.price, short.price, first);
    if x != at {
        return no(format!("the price is the resting order's limit, {at} sompi a unit (the {} landed first): no other is written", if crate::bilateral::long_rests(first) { "long" } else { "short" }));
    }
    if !tpl.leg_ok(n) {
        return no("the leg's notional at the market's limit is beyond what is counted");
    }
    // The fee (docs/DESIGN-ONE-BOOK.md, 3 and 4): the resting order's; where it is not 0, an eighth of the leg's bound
    // and the unit's fee never 0, counted from the later landing.
    let k = crate::bilateral::fee_written(long.fee, short.fee, first)?;
    let fee = if k == 0 {
        None
    } else {
        let pm = tpl.price_max;
        if pm > crate::state::PRICE_CAP {
            return no(crate::bilateral::fee_cap_refused(pm));
        }
        if tpl.scale <= 0 || pm <= 0 || n / tpl.scale > (MARGIN_MAX / pm - 1) / 8 {
            return no("with a fee the leg is an eighth of a leg's bound at the most");
        }
        Some(HoldingFee { fee: crate::bilateral::unit_fee_held(x, k, tpl.price_max)?, from: landed[0].max(landed[1]) })
    };
    let (am, lf, long_rest) = long.filled(lv, n)?;
    let (bm, sf, short_rest) = short.filled(sv, n)?;
    // Each side's birth, of its order's seed and the landing of its output; what rests of an order carries it as its
    // seed, beside its first landing (docs/DESIGN-LAYOUT-W3.md, "As built, build BIRTH").
    let birth = [crate::bilateral::side_birth(&long.seed, landed[0]), crate::bilateral::side_birth(&short.seed, landed[1])];
    let carry = |r: EitherRest, first: i64, seed: crate::bilateral::Seed| match r {
        EitherRest::Order(o, v) => EitherRest::Order(EitherOrder { first, seed, ..o }, v),
        r => r,
    };
    let (long_rest, short_rest) = (carry(long_rest, first[0], birth[0]), carry(short_rest, first[1], birth[1]));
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
    let count = 1 + MARK * ((long.marked() && short.marked()) as i64 + if fee.is_some() { FEE_FLAG } else { 0 }) + K_A * long.takes_behind() as i64 + K_B * short.takes_behind() as i64;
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
        birth,
        count,
        a_cooldown: 0,
        b_cooldown: 0,
        fees: fee.map(|f| vec![Some(f)]).unwrap_or_default(),
    };
    let position = Either { x: x183, sid_a: long.sid, sid_b: short.sid };
    position.check()?;
    let value = position.pot();
    Ok(EitherMatched { position, value, long_rest, short_rest, tips: lf + sf })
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

/// What a row's net was entered at (the takes' gate over every row, docs/DESIGN-IR-CORRECTIONS.md E4 (4a)): its part
/// of what the row's legs were entered at, `e` (the row's last number), as its net units are of its gross, rounded up;
/// above 3,000,000,000 units both counted in a larger unit, the gross rounded down and the net up (so never low).
/// Nothing where the gross is nothing; `None` beyond 64 bits (the script fails).
pub fn net_part(e: i64, net: i64, gross: i64) -> Option<i64> {
    if gross <= 0 {
        return Some(0);
    }
    let k = gross / 3_000_000_000 + 1;
    let g = gross / k;
    let a = net.checked_abs()?.checked_add(k - 1)? / k;
    (e / g).checked_mul(a)?.checked_add((e % g).checked_mul(a)?.checked_add(g - 1)? / g)
}

/// What the takes' gate asks of a reserve's rows but row `r` (E4 (4a)): each at what its legs were entered at, its
/// net's part (`net_part`) at the rate on the net and the whole at the rate on the gross, each sum rounded up once.
/// `None` beyond 64 bits.
pub fn others_need(rs: &Reserve, r: usize) -> Option<i64> {
    let (mut wsum, mut esum) = (0i64, 0i64);
    for (q, row) in rs.rows.iter().enumerate().take(RESERVE_ROWS) {
        if q != r && row.gross > 0 {
            wsum = wsum.checked_add(net_part(row.entered, row.net, row.gross)?)?;
            esum = esum.checked_add(row.entered)?;
        }
    }
    crate::backed::rate_up(wsum, rs.t.mmr_bps + rs.t.g_bps)?.checked_add(crate::backed::rate_up(esum, gross_rate_up(&rs.t))?)
}

/// What a reserve's rows require at what their legs were entered at, all four (`others_need` of no row): what the
/// gate of a take asks beside the leg's own row, shown to whoever faces the reserve.
pub fn rows_need(rs: &Reserve) -> Option<i64> {
    others_need(rs, RESERVE_ROWS)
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

// ---------------------------------------------------------------- the floors (rebuild D)

/// The least rate of a leg's floor: 5 % (docs/DESIGN-RESERVE-SOUND.md, 4.1, rebuild D).
pub const FLOOR_LEAST_BPS: i64 = 500;

/// The rate of a leg's floor: the terms' maintenance, `FLOOR_LEAST_BPS` at the least.
pub fn floor_bps(t: &crate::cross::XTerms) -> i64 {
    t.mmr_bps.max(FLOOR_LEAST_BPS)
}

/// A leg's floor as a take adds it to the reserve's floors (`F`): what the leg was entered at, at the floor's rate,
/// rounded up, and the bound of a fee the side the reserve backs as `side` pays on it (thirty days, `bound_of`).
/// `None` beyond 64 bits.
pub fn floor_in(t: &crate::cross::XTerms, side: i64, l: &XLeg, f: Option<&HoldingFee>) -> Option<i64> {
    crate::backed::rate_up(worth(l.size, l.entry, l.scale), floor_bps(t))?.checked_add(bound_of(side, l, f)?)
}

/// A leg's floor as a payer takes it off `F` and pays it at once: the same, rounded down, so that a leg that leaves
/// in pieces (a net) leaves `F` high by a sompi a piece at the most, never low.
pub fn floor_out(t: &crate::cross::XTerms, side: i64, l: &XLeg, f: Option<&HoldingFee>) -> Option<i64> {
    crate::backed::rate_down(worth(l.size, l.entry, l.scale), floor_bps(t))?.checked_add(bound_of(side, l, f)?)
}

/// The floors of legs as a payer and a close by both count them (`floor_out` of each). `None` beyond 64 bits.
pub fn floors_out(t: &crate::cross::XTerms, side: i64, legs: &[XLeg], fees: &[Option<HoldingFee>]) -> Option<i64> {
    legs.iter().enumerate().try_fold(0i64, |a, (i, l)| a.checked_add(floor_out(t, side, l, fees.get(i).copied().flatten().as_ref())?))
}

// ---------------------------------------------------------------- the exposure rule

/// How long a reserve's order stands unspent since it landed before a match may take it: 600 DAA, a minute
/// (docs/RESEARCH-RESERVE-EXPOSURE.md, `REST`; `KpfResTakeLeg`). An order spent and written
/// again (a part filled, a new price) is a new output: its rest starts again.
pub const REST_DAA: i64 = 600;
/// How long such an order stays takeable after its rest, where it has an expiry (`OPEN`).
pub const OPEN_DAA: i64 = 600;
/// How long the reserve's own output stands unspent before a take may spend it (`QUIET`): the jam. The same holds of
/// the copies of the scripts a match of a side behind runs (`KpfOrderMatchBehind`: its
/// own copy and each take's; review IR10-1): a copy spent just before the rest ends is written again, and a match
/// built on it waits `QUIET_DAA` with every other.
pub const QUIET_DAA: i64 = 20;

/// The most counter margin a reserve's order may ask of the other side: the terms' maintenance, which every order
/// accepts unless it says otherwise (its margin cap nothing), so that the orders standing on the book may take it
/// (`KpfResTakeLeg`; review IR9-1: one basis point above the maintenance shut every standing order out).
pub fn counter_margin_cap(t: &crate::cross::XTerms) -> i64 {
    t.mmr_bps
}

/// The first DAA a take of a reserve's order that landed at `order_landed`, from a reserve whose output landed at
/// `reserve_landed`, may land at: its lock time, as `KpfResTakeLeg` reads it.
pub fn takeable_from(order_landed: i64, reserve_landed: i64) -> i64 {
    (order_landed + REST_DAA).max(reserve_landed + QUIET_DAA)
}

/// The first DAA a match that runs copies of scripts that landed at `copies_landed` may land at, as
/// `KpfOrderMatchBehind` reads them: `QUIET_DAA` after the latest (review IR10-1).
pub fn copies_quiet_from(copies_landed: &[i64]) -> i64 {
    copies_landed.iter().map(|d| d + QUIET_DAA).max().unwrap_or(0)
}

/// The first DAA the firm end of an order that names a reserve may land at, as `KpfOrderMatchBehind`'s `cancel` reads
/// it (review IR10-1): `firm_until` of the order and its reserve, and `2 x QUIET_DAA` after the copies it runs in
/// landed, its book's match's and take's (`copies_landed`), so that an owner that spends every copy of what a take
/// runs, to hold the takes back, cannot end the order before every take has had `QUIET_DAA` in which to land.
pub fn firm_from(order_landed: i64, reserve_landed: i64, copies_landed: &[i64]) -> i64 {
    firm_until(order_landed, reserve_landed).max(copies_landed.iter().map(|d| d + 2 * QUIET_DAA).max().unwrap_or(0))
}

/// The first DAA anyone may refund, at its expiry, an order that names a reserve (`KpfOrderMatchBehind.refund`, its
/// reserve shown; review IR10-2): its expiry and `firm_from`. `None` for an order of no expiry, which is refunded only
/// once ninety days idle.
pub fn refundable_from(order_landed: i64, reserve_landed: i64, copies_landed: &[i64], expiry: i64) -> Option<i64> {
    (expiry > 0).then(|| firm_from(order_landed, reserve_landed, copies_landed).max(expiry))
}

/// The first DAA a cancel, or a refund at its expiry, of an order that names a reserve may land at, of its order and its
/// reserve (`KpfOrderMatchBehind.cancel`, `firm_from` with the copies; review IR9-1): `REST_DAA + OPEN_DAA` after the order landed, so that its price is firm
/// while anyone may take it, and `2 x QUIET_DAA` after its reserve's output landed, so that an owner that spends its
/// reserve to stop the takes cannot end the order before every take has had `QUIET_DAA` in which to land.
pub fn firm_until(order_landed: i64, reserve_landed: i64) -> i64 {
    (order_landed + REST_DAA + OPEN_DAA).max(reserve_landed + 2 * QUIET_DAA)
}

impl EitherOrder {
    /// The exposure rule's checks of a reserve's order (`KpfResTakeLeg`): its counter margin at most
    /// `counter_margin_cap`, and its expiry, where it has one, at least `REST_DAA + OPEN_DAA` after `landed`. An order of
    /// a side in the position is not held to them.
    pub fn exposed(&self, t: &crate::cross::XTerms, landed: i64) -> Result<()> {
        if !self.behind() {
            return Ok(());
        }
        let cap = counter_margin_cap(t);
        if self.counter_margin > cap {
            return no(format!("an order behind a reserve asks the other side at most {cap} basis points of counter margin, the maintenance, which every order standing on the book accepts (docs/RESEARCH-RESERVE-EXPOSURE.md): this one asks {}", self.counter_margin));
        }
        if self.expiry != 0 && self.expiry < landed + REST_DAA + OPEN_DAA {
            return no(format!("an order behind a reserve stays takeable {OPEN_DAA} DAA after its rest of {REST_DAA}: its expiry is DAA {} at the least where it landed at {landed}, not {}", landed + REST_DAA + OPEN_DAA, self.expiry));
        }
        Ok(())
    }
}

/// The root of a level kept in a reserve's ledger at 36..69: `Eu`, `Cr`, eight bytes of nothing and `N`.
pub fn level_root(eu: i64, cr: i64, calls: i64) -> [u8; 32] {
    let mut r = [0u8; 32];
    r[0..8].copy_from_slice(&sm8(eu));
    r[8..16].copy_from_slice(&sm8(cr));
    r[24..32].copy_from_slice(&sm8(calls));
    r
}

/// The root of a claim of rebuild D (a note with no leg): its floor `e` (the floors of the legs whose note wrote it),
/// whether it is counted whole (`capped`), the reserve's call count at its writing, and eight bytes of nothing. Its mark
/// is one byte and the seven after it nothing. A chain of legs, a hash, has nothing at those fifteen bytes once in 2^120:
/// so `EitherNote::is_claim` reads them, as `KpfResCallPayBilateral` does of the claim and of the counter claim (review
/// IR8-1, IR8-2).
pub fn claim_root(e: i64, capped: bool, calls: i64) -> [u8; 32] {
    let mut r = [0u8; 32];
    r[0..8].copy_from_slice(&sm8(e));
    r[8..16].copy_from_slice(&sm8(capped as i64));
    r[16..24].copy_from_slice(&sm8(calls));
    r
}

/// A claim's root read: its floor, whether it is counted whole, the call count at its writing.
pub fn claim_parts(root: &[u8; 32]) -> (i64, bool, i64) {
    (crate::state::int8(&root[0..8]), crate::state::int8(&root[8..16]) != 0, crate::state::int8(&root[16..24]))
}

/// `floor(q x h / o)` as the payers and the call's pay compute it with no product past 64 bits: `o` rounded up and `h`
/// down to a unit of a thousand, a million and so on, so that both are below 3,000,000,000, then
/// `(q / o) x h + ((q % o) x h) / o`. Rounding only pays less. Nothing where `o` is nothing or `q` below nothing.
pub fn level_share(q: i64, h: i64, o: i64) -> i64 {
    if o <= 0 || q <= 0 || h <= 0 {
        return 0;
    }
    let u = [(3_000_000_000_000_000_000i64, 1_000_000_000_000i64), (3_000_000_000_000_000, 1_000_000_000), (3_000_000_000_000, 1_000_000), (3_000_000_000, 1_000)].iter().find(|(at, _)| o >= *at).map(|(_, u)| *u).unwrap_or(1);
    let (h, o) = (h / u, (o - 1) / u + 1);
    // (A floor above the floors it is shared by is no script's: they share a claim's floor only among floors that hold
    // it. Counted in 128 bits here, and held to 64.)
    if h > o {
        return (q as i128 * h as i128 / o as i128).min(i64::MAX as i128) as i64;
    }
    (q / o) * h + (q % o) * h / o
}

/// A reserve of a bilateral registry keeps in its ledger (docs/DESIGN-RESERVE-SOUND.md, 4.5): at 18..27 `F`, the
/// floors of its open legs (where the 171 family keeps its second class, `Claims::owed2`); at 36..69, where the 171
/// family keeps the root of its option rows, `0x20` and `Eu` (37..45), the floors of the claims of its call not counted
/// whole, `Cr` (45..53), the asks of the claims counted whole, eight bytes of nothing and `N` (61..69), the count of its
/// calls brought back (`level_root`).
impl Reserve {
    pub fn floors(&self) -> i64 {
        self.claims.owed2
    }
    pub fn eu(&self) -> i64 {
        crate::state::int8(&self.root[0..8])
    }
    pub fn cr(&self) -> i64 {
        crate::state::int8(&self.root[8..16])
    }
    pub fn calls(&self) -> i64 {
        crate::state::int8(&self.root[24..32])
    }
    pub fn with_floors(self, f: i64) -> Reserve {
        Reserve { claims: crate::reserve::Claims { owed2: f, ..self.claims }, ..self }
    }
    pub fn with_level(self, eu: i64, cr: i64, calls: i64) -> Reserve {
        Reserve { root: level_root(eu, cr, calls), ..self }
    }
    /// What it holds free: beyond its floors and what it owes on claims (below nothing under a call).
    pub fn free(&self) -> i64 {
        self.held - self.floors() - self.owed
    }
    /// What its call pays a claim of floor `e` not counted whole, at the level (4.4): `(W' - Cr) x e / (Eu + F)`, `W'`
    /// what it holds beyond its floors and what its call has paid claims (`level_share`).
    pub fn level_of(&self, e: i64) -> i64 {
        level_share(self.held - self.floors() + self.claims.paid1 - self.cr(), e, self.eu() + self.floors())
    }
}

/// The most a reserve's claims may come to (`KpfResTakeLeg`, `KpfResTakeOption`; review A24H-1, decision 431), sompi:
/// forty billion KAS, above every coin there will be.
pub const ASKS_MAX: i64 = 4_000_000_000_000_000_000;

/// What `size` units of a leg of the scale and limit are worth at the limit, rounded down (`None`: past 64 bits).
fn at_limit(size: i64, scale: i64, price_max: i64) -> Option<i64> {
    crate::bilateral::worth_checked(size, price_max, scale)
}

/// The most a payer counts of what a note of `legs` asks (review A24H-1, decision 431): once what they are worth at
/// their markets' limits, or eight times that where one carries a holding fee. No true end asks more: a gain by the
/// price is once it at the most, a fee is a 200th of the limit a day for 1,000 days at the most, and a net of two legs
/// counts one's to the other's clock and both from there. Saturating: the takes keep the sum of a reserve's rows far below.
pub fn ask_most(legs: &[XLeg], fees: bool) -> i64 {
    legs.iter().fold(0i64, |a, l| a.saturating_add(at_limit(l.size, l.scale, l.price_max).unwrap_or(i64::MAX))).saturating_mul(if fees { 8 } else { 1 })
}

/// Whether the claims a reserve's rows can come to pass `ASKS_MAX` with `gross` units in the row `r` of the head `head`:
/// eight times what every row's units are worth at their limits, beside what the reserve owes or is owed on claims, the
/// greater (the takes' refusal; decision 431).
pub fn asks_past(rs: &Reserve, r: usize, head: &RowHead, gross: i64) -> bool {
    // (Rounded up to a whole unit of the scale, as the takes count it.)
    let at = |g: i64, scale: i64, limit: i64| g.checked_div(scale)?.checked_add(1)?.checked_mul(limit);
    let mut sum = at(gross, head.scale, head.price_max);
    for (_, x) in rs.rows.iter().take(RESERVE_ROWS).enumerate().filter(|(i, x)| *i != r && x.gross > 0) {
        sum = sum.and_then(|a| a.checked_add(at(x.gross, x.scale, x.price_max)?));
    }
    sum.and_then(|s| s.checked_mul(8)).and_then(|s| s.checked_add(rs.owed.max(owed_to(rs)))).is_none_or(|s| s > ASKS_MAX)
}
pub(crate) const ASKS_REFUSAL: &str = "what its rows' legs could ask at their markets' limits, eight times their worth there, is beyond forty billion KAS with this one (review A24H-1)";

/// `KpfResTakeLeg`'s ledger: the reserve with the leg it backs as `side` in its row `r`, refused as the script refuses
/// it (not called; the row the leg's market's, or one of no market where the market has none; within bounds; the gate
/// over every row: what it holds less what it owes covers the row's upper requirement with the leg at the leg's entry
/// and every other row's at what its legs were entered at, `others_need`, or the leg asks no more of its row; and,
/// whatever the rows ask, what it holds less what it owes covers its floors with the leg's: rebuild D). The row's last
/// number takes what the leg was entered at, `F` the leg's floor (`floor_in`). Its time is not written.
pub fn take(rs: &Reserve, side: i64, l: &XLeg, r: usize) -> Result<Reserve> {
    take_fee(rs, side, l, None, r)
}

/// `KpfResTakeLeg`'s ledger (`take` of a leg with the fee `f`): where the side the reserve backs pays it, the fee's
/// bound (`bound_of`) goes into the basis and into the leg's floor, and the gate asks it beside the row's requirement.
pub fn take_fee(rs: &Reserve, side: i64, l: &XLeg, f: Option<&HoldingFee>, r: usize) -> Result<Reserve> {
    take_adding(rs, side, l, f, r, 0)
}

/// `take_fee` where the transaction brings `added` coins into the reserve's output: counted in what it holds, the
/// gate's and the floors' (rebuild D: a hedge brings coins for its own floor).
pub fn take_adding(rs: &Reserve, side: i64, l: &XLeg, f: Option<&HoldingFee>, r: usize, added: i64) -> Result<Reserve> {
    let no = |why: &str| Err(Error::Invalid(format!("the reserve does not take the leg: {why}")));
    if rs.called != 0 {
        return no("it is called");
    }
    if added < 0 {
        return no("its output holds what its input held, or more");
    }
    let Some(held) = rs.held.checked_add(added) else { return no("its books are beyond what is counted") };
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
    let Some(entered) = row.entered.checked_add(worth(l.size, l.entry, l.scale)) else { return no("its books are beyond what is counted") };
    if need > before {
        let Some(all) = others_need(rs, r).and_then(|o| o.checked_add(need)) else { return no("its books are beyond what is counted") };
        if held - rs.owed < all {
            return no("the gate over every row: what the reserve holds, less what it owes, is below the upper requirement of the leg's row with the leg, the bound of a fee it pays and every other row at what its legs were entered at, and the leg raises it (docs/DESIGN-IR-CORRECTIONS.md E4)");
        }
    }
    if asks_past(rs, r, &head, gross) {
        return no(ASKS_REFUSAL);
    }
    let Some(floors) = floor_in(&rs.t, side, l, f).and_then(|e| rs.floors().checked_add(e)) else { return no("its books are beyond what is counted") };
    if held - rs.owed < floors {
        return no("the floors: what the reserve holds, less what it owes, is below the floors of its legs with this leg's (5 % of what it was entered at, or the maintenance where higher, and thirty days of a fee it pays): a hedge too brings coins for its own floor (docs/DESIGN-RESERVE-SOUND.md, 4.1)");
    }
    let mut s = *rs;
    s.rows[r] = ReserveRow { entered, ..ReserveRow::of(head, net, gross) };
    s.basis = basis;
    s.held = held;
    Ok(s.with_floors(floors))
}

/// The least coins a match must bring into the reserve for its take of the leg `l` (with the fee `f`) to pass
/// (`take_adding`): nothing where the take passes as it is; what its gate over every row and its floors ask beyond
/// what the reserve holds less what it owes, where they are all that refuses it (review IR9-3: an order whose take
/// passes only where the match brings coins). `None` where no amount makes it pass (the reserve is called, the row is
/// another market's, its books are beyond what is counted).
pub fn take_shortfall(rs: &Reserve, side: i64, l: &XLeg, f: Option<&HoldingFee>, r: usize) -> Option<i64> {
    if take_adding(rs, side, l, f, r, 0).is_ok() {
        return Some(0);
    }
    let row = rs.rows.get(r)?;
    let units = units_as(side, l);
    let net = row.net.checked_add(units)?;
    let gross = row.gross.checked_add(l.size)?;
    let (need, before) = (need_up(net, gross, l, &rs.t).checked_add(bound_of(side, l, f)?)?, need_up(row.net, row.gross, l, &rs.t));
    let gate = if need > before { others_need(rs, r)?.checked_add(need)? } else { 0 };
    let floors = floor_in(&rs.t, side, l, f)?.checked_add(rs.floors())?;
    let added = gate.max(floors).checked_sub(rs.held - rs.owed)?.max(1);
    take_adding(rs, side, l, f, r, added).is_ok().then_some(added)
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
    // (What the row's legs were entered at loses the leg's, rounded down, not below nothing, and is nothing where the
    // row's gross is: E4 (4a).)
    let entered = row.entered - worth(l.size, l.entry, l.scale);
    row.entered = if entered < 0 || row.gross == 0 { 0 } else { entered };
    if row.net == 0 && row.gross == 0 {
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
/// statement (its dispute period is nothing). What claims owe it (`owed_to`) is not read: no gain of it is counted
/// (review IR1-1). It keeps its floors too (rebuild D): `held - amount >= max(keep, F)`; where no row keeps a unit it
/// keeps nothing of its basis (review IR19-4).
pub fn withdrawn(rs: &Reserve, amount: i64) -> Result<Reserve> {
    if rs.dispute_period != 0 || rs.owed != 0 || rs.called != 0 || rs.dgross != 0 {
        return no("a reserve of a bilateral registry is withdrawn from while it owes nothing and is not called (apply its claims first)");
    }
    // (Review IR19-4: where no row keeps a unit, owing nothing, its basis is the sompi a short leg's notional rounded up
    // left there, which nobody is owed: it keeps nothing of it.)
    let keep = if rs.gross_sum() == 0 { 0 } else { kept(rs).ok_or_else(|| Error::Invalid("the reserve's rows are beyond what is counted".into()))? };
    if amount <= 0 || amount > rs.held || rs.held - amount < keep {
        return no(format!("the amount is above nothing, and the reserve keeps after it the most each leg's other side can gain (a leg it is short at its market's limit) and thirty days of every fee it pays ({keep} sompi): no gain of its own is counted (review T39)"));
    }
    if rs.held - amount < rs.floors() {
        return no(format!("the reserve keeps after it the floors of its legs ({} sompi; docs/DESIGN-RESERVE-SOUND.md, 4.1)", rs.floors()));
    }
    Ok(Reserve { held: rs.held - amount, ..*rs })
}

/// A leaver behind its reserve `rs` (the side's, `sid`) hands its side over, or has it taken (`KpfBiHandOverBehind`,
/// `KpfOfferTakeBehind`), only where that reserve could let the side's worth go as its owner's withdrawal would: it is
/// the side's own reserve, it owes nothing and is not called, and it holds what [`kept`] says, the side's legs still in
/// its rows. What the newcomer pays the leaver beside the transaction no script sees: so it is then the reserve's free
/// coins, and no other side the reserve backs is short for it (ECONOMICS-AS-BUILT, N8 (b); branch par/script).
/// Otherwise the plain form serves: the leaver closes, its note paid into its reserve, and the newcomer enters.
pub fn leaver_lets_go(rs: &Reserve, sid: [u8; 32]) -> Result<()> {
    if rs.sid != sid {
        return no("the reserve shown is not the leaver's: a leaver behind shows the side's own reserve");
    }
    if rs.dispute_period != 0 || rs.owed != 0 || rs.called != 0 || rs.dgross != 0 {
        return no("a leaver behind hands its side over while its reserve owes nothing and is not called");
    }
    let keep = kept(rs).ok_or_else(|| Error::Invalid("the reserve's rows are beyond what is counted".into()))?;
    if rs.held < keep {
        return no(format!(
            "a leaver behind hands its side over only where its reserve holds what its owner's withdrawal keeps ({keep} sompi, every leg it backs at the most its other side can gain, the side's own among them; it holds {}): what the newcomer pays beside the transaction would else be taken from the reserve's other sides. Close the side and let the newcomer enter (the plain form), or add to the reserve",
            rs.held
        ));
    }
    Ok(())
}

/// A reserve of this form as `KpfResOpenBilateral` writes it: a dispute period of nothing, so that no statement is
/// stated on it; its id of the terms' max delay and bond rate (`reserve_id` of the anchor it is opened through). Its
/// ledger's 36..69 is a push of 32 bytes of nothing (rebuild D: no floor of a claim, no claim counted whole, no call
/// brought back), not the root of option rows, of which this form has none.
pub fn reserve_opened(t: crate::cross::XTerms, owner: [u8; 32], held: i64, bond_bps: i64) -> Reserve {
    Reserve { root: [0; 32], ..Reserve::opened(t, owner, held, 0, 0, bond_bps, [0; 32]) }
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

    /// A note with no leg: a claim (its root `claim_root`: a floor, a mark, a call count and eight bytes of nothing), or
    /// coins brought to a reserve (its root nothing). Read as `KpfResCallPayBilateral` reads it: the root's bytes 9..16
    /// and 24..32 nothing, which a chain of legs is once in 2^120 (review IR8-1).
    pub fn is_claim(&self) -> bool {
        self.root[9..16] == [0u8; 7] && self.root[24..32] == [0u8; 8]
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
    // (Review A24H-1, decision 431: the payers count an ask no higher than its legs could come to.)
    let ask = if legs.is_empty() { n.asked } else { n.asked.min(ask_most(legs, fees.iter().any(|f| f.is_some()))) };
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
    // (The legs' floors leave `F`, which is nothing where no row keeps a unit: rebuild D, 4.1.)
    let el = floors_out(&rs.t, n.side, legs, fees).ok_or_else(|| Error::Invalid("beyond what is counted".into()))?;
    if with_leg {
        let f = if s.gross_sum() == 0 { 0 } else { (s.floors() - el).max(0) };
        s = s.with_floors(f);
    }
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
            s.cooldown = s.cooldown.checked_add(ask).ok_or_else(|| Error::Invalid("beyond what is counted".into()))?;
        } else {
            s.cooldown = s.cooldown.checked_sub(ask).ok_or_else(|| Error::Invalid("beyond what is counted".into()))?;
        }
        return Ok(nothing(s));
    }
    // (A claim keeps its root when it is written again; one of a leg's note holds the floors of its legs, whether it is
    // counted whole, and the call count.)
    let mut claim_r = n.root;
    let paid = if !with_leg {
        if rs.called != 0 {
            return no("a claim on a called reserve is paid its share by KpfResCallPayBilateral");
        }
        if ask > s.owed {
            // (A claim never counted: spent, and nothing paid.)
            return Ok(nothing(s));
        }
        // (Outside a call every claim is counted whole, so `Cr` is what the reserve owes: each falls by what is paid,
        // and nothing is paid from the floors.)
        let paid = ask.min(s.held - s.floors());
        if paid <= 0 {
            return no("a claim is applied where the reserve pays something of it beyond its floors");
        }
        s.owed -= paid;
        s.basis -= paid;
        s = s.with_level(s.eu(), (s.cr() - paid).max(0), s.calls());
        paid
    } else if rs.called != 0 || ask > s.held - s.owed - s.floors() || own_move_calls_legs(&s, n.side, legs, ask) {
        // (The fact that calls a reserve: a note asks more than it holds free of its floors and its claims, or its own
        // move asks more of what the reserve's rows keep on its legs' sides, of every market, beyond their floors, than
        // the reserve then holds free: E4 (4b), review IR5-2, rebuild D 4.2. Its legs' floors are paid at once, called
        // or not, and the rest is a claim.)
        ask.min(el)
    } else {
        ask
    };
    s.held -= paid;
    let rest = ask - paid;
    if rest > 0 {
        // (Written where it was not called: a later claim puts no wait of the call off, review A24F-2.)
        s.called = if rs.called == 0 { CALLED } else { rs.called };
    }
    if with_leg {
        // (The rest a claim, counted in what the reserve owes and in its basis, so that a call counts it; its floor
        // in `Eu`, or, where its ask is no more than the level pays its floor, its ask in `Cr`: counted whole.)
        s.owed = s.owed.checked_add(rest).ok_or_else(|| Error::Invalid("beyond what is counted".into()))?;
        s.basis = s.basis.checked_add(rest).ok_or_else(|| Error::Invalid("beyond what is counted".into()))?;
        if rest > 0 {
            let o = s.eu().checked_add(el).and_then(|o| o.checked_add(s.floors())).ok_or_else(|| Error::Invalid("beyond what is counted".into()))?;
            let capped = rest <= level_share(s.held - s.floors() + s.claims.paid1 - s.cr(), el, o);
            s = if capped { s.with_level(s.eu(), s.cr() + rest, s.calls()) } else { s.with_level(s.eu() + el, s.cr(), s.calls()) };
            claim_r = claim_root(el, capped, s.calls());
        }
    }
    let payee_note = to_reserve.then(|| {
        if with_leg {
            (EitherNote { sid: n.payee, root: n.root, side: 3 - n.side, payee: NONE, key: NONE, asked: rest }, paid + BEHIND_LEAST)
        } else {
            (EitherNote { sid: n.payee, root: NONE, side: 0, payee: NONE, key: NONE, asked: paid }, paid + NOTE_MIN)
        }
    });
    let claim = (rest > 0).then(|| (EitherNote { sid: rs.sid, root: claim_r, side: 0, payee: n.payee, key: n.key, asked: rest }, NOTE_MIN));
    Ok(Applied { reserve: s, row, paid, to_key: if to_reserve { 0 } else { paid }, payee_note, claim, to_applier: NOTE_MIN - if to_reserve && !with_leg { NOTE_MIN } else { 0 } - if rest > 0 { NOTE_MIN } else { 0 }, came })
}

/// `own_move_calls_legs` of a note of the one leg `l`.
pub fn own_move_calls(s: &Reserve, side: i64, l: &XLeg, asked: i64) -> bool {
    own_move_calls_legs(s, side, std::slice::from_ref(l), asked)
}

/// A leg's notional at its entry as the payers' own move counts it: `floor(size x entry / scale)` and a sompi more, so
/// that a leg of dust is never counted as nothing.
pub fn worth_up(l: &XLeg) -> i64 {
    worth(l.size, l.entry, l.scale).saturating_add(1)
}

/// What the rows of `s` keep on the sides `long` and `short` (a reserve's net units above nothing are long), each row
/// its net's part of what its legs were entered at (`net_part`, rounded up), every market: the `x` of the payers' own
/// move. `None` beyond 64 bits (the script fails).
pub fn rows_on_sides(s: &Reserve, long: bool, short: bool) -> Option<i64> {
    let mut x = 0i64;
    for row in s.rows.iter().take(RESERVE_ROWS) {
        if row.gross > 0 && ((row.net > 0 && long) || (row.net < 0 && short)) {
            x = x.checked_add(net_part(row.entered, row.net, row.gross)?)?;
        }
    }
    Some(x)
}

/// The note's own move (`KpfResApplyLeftBilateral`, `KpfResApplyLeftManyBilateral` and `KpfResApplyLeftFeeBilateral`;
/// docs/DESIGN-IR-CORRECTIONS.md E4 (4b), decision 5 (iii), review IR5-2): `s` the reserve after the note's legs, backed
/// as `side`, left their rows and the note's coins came in. Every row the reserve keeps on the side of any of the legs
/// (long or short as the reserve is in it), of every market, would ask as much of its net's part of what its legs were
/// entered at, `x`, as the note asks of its legs' notional at their entries, a sompi more each, `n`: `x x asked / n`,
/// rounded down (above 3,000,000,000 both counted in a larger unit, `x` rounded down and `n` up). A relative move, not a
/// price. Whether what the reserve then holds free after paying the note is below that: the note pays nothing and calls
/// it, so that payment stops being first come and every claim takes one share, whatever its market and its legs.
pub fn own_move_calls_legs(s: &Reserve, side: i64, legs: &[XLeg], asked: i64) -> bool {
    // (Rebuild D, 4.2: what the reserve holds free is beyond its floors, `F` after the legs left, and each row is
    // counted beyond its floors: the rows' part `x` at the floor's rate, rounded down, is taken off what the move asks.)
    let free = s.held - s.owed - asked - s.floors();
    if asked <= 0 || free < 0 || legs.is_empty() || legs.iter().any(|l| l.size <= 0 || l.scale <= 0 || l.entry <= 0) {
        return false;
    }
    let long = legs.iter().any(|l| units_as(side, l) > 0);
    let short = legs.iter().any(|l| units_as(side, l) < 0);
    let n = legs.iter().fold(0i64, |a, l| a.saturating_add(worth_up(l)));
    let Some(x) = rows_on_sides(s, long, short) else { return false };
    let k = x.max(n) / 3_000_000_000 + 1;
    let (a2, s2) = (x / k, (n - 1) / k + 1);
    if a2 <= 0 {
        return false;
    }
    let fb = floor_bps(&s.t);
    let credit = (x / BPS) * fb + ((x % BPS) * fb) / BPS;
    let free = free.saturating_add(credit);
    if asked / s2 > free / a2 {
        return true;
    }
    (asked / s2) * a2 + ((asked % s2) * a2) / s2 > free
}

/// What claims owe a reserve of this form (`KpfResApplyLeftBilateral` and its twins count it where such a reserve keeps
/// its time, 84..93: up by a note of legs with no key, down by a note of coins). The sweep of a called reserve's claims
/// alone reads it (`KpfResCallPayBilateral`); no signature moves it (review IR1-1: the owner's write-off is gone).
pub fn owed_to(rs: &Reserve) -> i64 {
    rs.cooldown
}

/// Thirty days of DAA (ten a second): a claim to a reserve whose part is below a note's least is swept once its
/// called reserve and it are this old, whatever is owed to that reserve (`KpfResCallPayBilateral`'s `STALE`, review
/// IR1-5).
pub const STALE_DAA: i64 = 25_920_000;

// ---------------------------------------------------------------- a reserve that cannot pay in full

impl Either {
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
    /// Ended by the claim's key, which signs (review T41-6); otherwise nobody signs.
    pub by_key: bool,
    /// The age the transaction asks of the reserve and the claim (`ageb`): `STALE_DAA` where a claim to a reserve is
    /// swept while that reserve is still owed (review IR1-5), else nothing.
    pub age: i64,
    /// The payee's claim to this reserve, shown at place 2 and written again as it is, where a claim to a reserve is
    /// swept by age (review IR4-1): that payee alone owes the reserve. Held to the same age.
    pub counter: Option<EitherNote>,
}

/// A claim of this form as `KpfResCallPayBilateral` reads it: a note with no leg, its side's place what a call has paid
/// of it, its root nothing (a floor of nothing, not counted whole, of the first call: `claim_root(0, false, 0)`).
pub fn claim_of(sid: [u8; 32], paid: i64, payee: [u8; 32], key: [u8; 32], amount: i64) -> EitherNote {
    EitherNote { sid, root: NONE, side: paid, payee, key, asked: amount }
}

/// `claim_of` with the root a payer wrote (`claim_root`: its floor, whether it is counted whole, its call count).
pub fn claim_with(sid: [u8; 32], paid: i64, payee: [u8; 32], key: [u8; 32], amount: i64, root: [u8; 32]) -> EitherNote {
    EitherNote { sid, root, side: paid, payee, key, asked: amount }
}

/// `KpfResCallPayBilateral.pay`: the claim `c` (holding `value`) of the called reserve `rs` is paid as due, while
/// rows are open too (docs/DESIGN-RESERVE-SOUND.md, 4.4, rebuild D): what it asks where it is counted whole (marked so,
/// or written before the reserve was last brought back), else the level's part of its floor
/// (`Reserve::level_of`) and no more than it asks, less what it has been paid; never below the reserve's floors, nor
/// beyond what its claims are still owed. A claim whose ask the level covers is counted whole from then: its floor
/// leaves `Eu`, its ask joins `Cr`, and the level rises for the others. A part below a note's least waits, unless it
/// makes the claim whole, or no row has a unit (then the sweep). Never first come, and no part is taken back.
pub fn share_paid(rs: &Reserve, c: &EitherNote, value: i64) -> Result<SharePaid> {
    share_of_claim(rs, c, value, false, 0, None)
}

/// `share_paid` where the called reserve and the claim are `age` DAA old (the younger of the two): a claim to a reserve
/// whose part is below a note's least is swept at `STALE_DAA` or more even where the reserve is still owed (review
/// IR1-5), and only where that payee alone owes it (review IR4-1): `counter`, the payee's own claim to this reserve, as
/// old, whose rest (what it asks less what it was paid) is at least what claims owe this reserve. A third reserve's
/// debt keeps the claim. A claim to a key is not swept by age.
pub fn share_paid_at(rs: &Reserve, c: &EitherNote, value: i64, age: i64, counter: Option<&EitherNote>) -> Result<SharePaid> {
    share_of_claim(rs, c, value, false, age, counter)
}

/// `KpfResCallPayBilateral.pay` signed by the claim's key (review T41-6): its part now, however small, with the claim's
/// own coins, the claim spent and the rest written off (what the reserve owes, and its basis, that much less). A claim
/// to a key alone.
pub fn share_ended(rs: &Reserve, c: &EitherNote, value: i64) -> Result<SharePaid> {
    share_of_claim(rs, c, value, true, 0, None)
}

/// `KpfResCallPayBilateral.pay`: a claim's part as due, its end by its key (`ends`), the sweep of a part below a note's
/// least where no row has a unit and nothing is owed to the reserve (or, of a claim to a reserve, at `age` of
/// `STALE_DAA` or more), and the end of the call with its last claim (rows open or not: every claim then paid or
/// ended). What a claim writes off is counted apart (`claims.paid2`), and an ended claim's floor leaves `Eu` while what
/// it was paid joins `Cr`, so no part depends on the order claims are paid.
fn share_of_claim(rs: &Reserve, c: &EitherNote, value: i64, ends: bool, age: i64, counter: Option<&EitherNote>) -> Result<SharePaid> {
    let no = |why: &str| Err(Error::Invalid(format!("the claim is not paid: {why}")));
    if ends && c.payee != NONE {
        return no("a claim to a reserve is not ended by a key");
    }
    if rs.dispute_period != 0 || rs.called == 0 || c.sid != rs.sid || !c.is_claim() || c.key == NONE {
        return no("a claim is paid its part by its reserve of this form, called");
    }
    let (paid, amount, owed, d1, d2, held) = (c.side, c.asked, rs.owed, rs.claims.paid1, rs.claims.paid2, rs.held);
    if paid < 0 || paid >= amount || amount > owed || held < 0 {
        return no("it asks more than it was paid and no more than the reserve owes");
    }
    let (e_i, capped, n_i) = claim_parts(&c.root);
    let counted = capped || n_i < rs.calls();
    let (mut eu, mut cr) = (rs.eu(), rs.cr());
    let mut capped_now = false;
    let due = if counted {
        amount
    } else {
        let lv = rs.level_of(e_i);
        if lv >= amount {
            capped_now = true;
            eu -= e_i;
            cr += amount;
            amount
        } else {
            lv
        }
    };
    let p = (due - paid).min(held - rs.floors()).min(owed - d1 - d2).max(0);
    let whole = paid + p == amount;
    // (Signed by its key, a claim ends with any part. Unsigned, a part below a note's least that does not make the claim
    // whole ends it too, the sweep, where no row has a unit and nothing is owed to the reserve: then nothing comes into
    // it by any rule. While a row has a unit it waits: losers' coins and floors released raise the level. Where the
    // reserve is still owed, a claim to a reserve is swept once both are thirty days old: review IR1-5.)
    let swept = !ends && !whole && p < NOTE_MIN;
    if swept && rs.gross_sum() != 0 {
        return no("its part is below a note's least and a row of the reserve has a unit: it waits (what comes in raises the level)");
    }
    // (A claim not counted whole is swept only where it is the last such: else another may yet be counted whole and
    // raise its level, and an early sweep would leave that rise to whoever the coins fall to at the call's end. Or once
    // the reserve and it are thirty days old: anyone could have tested every claim, and two claims to reserves, which no
    // key ends, wait for each other no longer.)
    let mut aged = 0;
    if swept && !(counted || capped_now) && rs.eu() != e_i {
        if age < STALE_DAA {
            return no("its part is below a note's least and another claim not counted whole may still raise its level: it waits (its key ends it, coins added raise the level, or it is swept once the reserve and it are thirty days old)");
        }
        aged = STALE_DAA;
    }
    let mut shown = None;
    if swept && rs.cooldown > 0 {
        if c.payee == NONE || age < STALE_DAA {
            return no("its part is below a note's least and the reserve is still owed: it waits (a claim to a reserve is swept once the reserve and it are thirty days old)");
        }
        // (Review IR4-1: only where the payee alone owes the reserve. Its own claim to this reserve is shown, its rest
        // at least what claims owe this reserve; a third reserve's debt keeps the claim, so that no later share of it is
        // written off.)
        let Some(d) = counter.filter(|d| d.is_claim() && d.sid == c.payee && d.payee == rs.sid && d.asked.checked_sub(d.side).is_some_and(|rest| rest >= rs.cooldown)) else {
            return no("its part is below a note's least and the reserve is owed by another than its payee, or the payee's claim to it is not shown: it waits (a claim to a reserve is swept by age only where that payee alone owes the reserve, review IR4-1)");
        };
        aged = STALE_DAA;
        shown = Some(*d);
    }
    let by_key = ends;
    let ends = ends || swept;
    let off = if ends { amount - paid - p } else { 0 };
    if ends {
        // (An ended claim: counted whole, what it wrote off leaves `Cr`; not counted, its floor leaves `Eu` and what it
        // was paid joins `Cr`.)
        if counted || capped_now {
            cr -= off;
        } else {
            eu -= e_i;
            cr += paid + p;
        }
    }
    let mut s = *rs;
    s.held -= p;
    s.claims.paid1 += p;
    s.claims.paid2 += off;
    s.basis -= p + off;
    s = s.with_level(eu.max(0), cr.max(0), rs.calls());
    if s.claims.paid1 + s.claims.paid2 == s.owed {
        // (The last claim: the call ends, the reserve owing nothing.)
        s.called = 0;
        s.owed = 0;
        s.claims.paid1 = 0;
        s.claims.paid2 = 0;
        s = s.with_level(0, 0, rs.calls());
    }
    let to_reserve = c.payee != NONE;
    let coins = to_reserve.then(|| (EitherNote { sid: c.payee, root: NONE, side: 0, payee: NONE, key: NONE, asked: p + off }, p + NOTE_MIN));
    let gone = whole || ends;
    let to_key = if to_reserve { 0 } else if gone { p + value } else { p };
    let root = if capped_now { claim_root(e_i, true, n_i) } else { c.root };
    Ok(SharePaid { reserve: s, paid: p, to_key, coins, again: (!gone).then(|| EitherNote { side: paid + p, root, ..*c }), by_key, age: aged, counter: shown })
}

/// `KpfResWithdrawBilateral.back`: anyone counts every claim of a called reserve whole at once, where it holds its floors
/// and at least what its claims are still owed (`Cr` what they ask less what they wrote off, `Eu` nothing, the call count
/// one more). Where nothing of the call was paid nor written off it is uncalled, and the payer pays its claims (rebuild
/// D, 4.4). Where something was, it stays called: `KpfResCallPayBilateral` pays each claim whole, in any order, and the
/// last ends the call (review A24C-3, decision A24C-F4). From `back_from` on alone: a call stands `CALL_WAIT_DAA`, so
/// that whoever closes beside the first claim is counted with it (review A24F-2).
pub fn brought_back(rs: &Reserve) -> Result<Reserve> {
    if rs.dispute_period != 0 || rs.called == 0 {
        return no("a called reserve of a bilateral registry is brought back");
    }
    if rs.called == CALLED {
        return no("its call's wait has not begun: the first step of `back` writes when it was called");
    }
    let due = rs.owed - rs.claims.paid2;
    if rs.held - rs.floors() < due - rs.claims.paid1 {
        return no("it holds less than its claims are still owed and its floors");
    }
    let begun = rs.claims.paid1 != 0 || rs.claims.paid2 != 0;
    if begun && rs.cr() == due {
        return no("every claim of it counts whole already: each is paid whole (reserve call-pay), and the last ends the call");
    }
    Ok(Reserve { called: if begun { rs.called } else { 0 }, ..*rs }.with_level(0, due, rs.calls() + 1))
}

/// The first step of `KpfResWithdrawBilateral.back`: the reserve called, its output landed at `landed`, with that written
/// where the payer wrote `CALLED`. Once a call, by anyone.
pub fn call_dated(rs: &Reserve, landed: i64) -> Result<Reserve> {
    if rs.dispute_period != 0 || rs.called != CALLED || landed <= CALLED {
        return no("a reserve of a bilateral registry whose call has no time yet is given it");
    }
    Ok(Reserve { called: landed, ..*rs })
}

/// The step of `KpfResWithdrawBilateral.back` next for `rs`, landed at `landed`, where it holds what its claims are still
/// owed: the call's time written, or every claim counted whole.
pub fn back_next(rs: &Reserve, landed: i64) -> Result<Reserve> {
    if rs.called == CALLED {
        let dated = call_dated(rs, landed)?;
        brought_back(&dated)?;
        return Ok(dated);
    }
    brought_back(rs)
}

/// From when the next step of `back` is taken: at once where the call has no time yet, else the wait after it.
pub fn back_from(rs: &Reserve) -> i64 {
    if rs.called > CALLED { rs.called.saturating_add(CALL_WAIT_DAA) } else { 0 }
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

/// The refusal of a statement whose note asks another's reserve more than the position holds, showing no reserve.
const IR5_3_SHOW: &str = "a side's own statement whose note asks the other side's reserve more than the position holds shows that reserve (review IR5-3): give it";

impl Either {
    /// `KpfBiAnswerCloseBehind`'s arithmetic (one leg) and `KpfBiAnswerCloseLegsBehind`'s (several: the trace's last row
    /// sums them) of an end of kind 3 or 4 on `side` stated by `stater_key`, the trace `rows` (a row a leg): the end, or
    /// `None` where its rule does not let the position end so. `self` is the position as the statement binds it; `held`
    /// what it held when stated. What the tool states, of its own trace and the leg's own units and scale; the verdict of
    /// a stated end is the script's, made as it makes it (`end_judged`, review IR26-1).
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
                // (Refused where a step of the leg restores: docs/DESIGN-LAYOUT-W3.md 2.1.)
                if self.whole_refused(side, rows) {
                    return None;
                }
                liq
            }
            KIND_POSITION_CLOSE => {
                // (A close of a side behind is taken whoever states it: KpfBiStateBehind lets another key state it only
                // where that side's reserve is called or through its exit note, and its rule has no fee and no line. A
                // side in the position closes by any key, its own or another's through its exit note; below its
                // maintenance and the tolerance more by its own alone, for the fee: docs/DESIGN-EXIT-ONE.md, 2.6.)
                if !self.behind(side) && mine < rate_up(ws, t.mmr_bps + t.g_bps) + es {
                    if self.x.key_of(side)? != *stater_key {
                        return None;
                    }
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

    /// The verdict of point 0 of a statement on this position (as it binds it) as its end's script gives it, `None`
    /// where the script fails whatever verdict it is given (review IR24-1): no answer of point 0 stands there, and the
    /// statement, wrong, is answered at a row of its trace (`wrong_point_band`). A mark or a step by
    /// `KpfBiAnswerWithdrawBehind`, a liquidation or a close by `KpfBiAnswerCloseBehind` (one leg) or
    /// `KpfBiAnswerCloseLegsBehind` (several), each made line by line as the script makes it (review IR26-1:
    /// `mark_end_script`, `close_end_script`), so that no number a stater writes panics here and the verdict is the
    /// script's wherever the script gives one.
    pub fn end_judged(&self, kind: i64, tk: &PosWithdraw, stater_key: &[u8; 32], outs: &Outs, held: i64) -> Option<bool> {
        if kind == KIND_POSITION_WITHDRAW || is_step(kind, tk) {
            self.mark_end_script(kind, tk, stater_key, Some(outs), held)
        } else {
            self.close_end_script(kind, tk, stater_key, outs, held)
        }
    }

    /// Whether the end of a statement on this position (as it binds it) is right (point 0): the script's verdict
    /// (`end_judged`), wrong where it has none, and wrong of a trace whose last row does not carry the position's root
    /// (review IR25-1, as `Bilateral::end_right`: the ends read such a row as zeros).
    pub fn end_right(&self, kind: i64, tk: &PosWithdraw, stater_key: &[u8; 32], outs: &Outs, held: i64) -> bool {
        if tk.rows.last().is_none_or(|r| r.g != self.x.legs_root()) {
            return false;
        }
        self.end_judged(kind, tk, stater_key, outs, held) == Some(true)
    }

    /// What a ticket of `side` brings of its fee `fee` at an execution, of a position holding `held` (review A24C-4,
    /// decision A24C-F1): nothing where the side is in the position, whose margin or due pays it; of a side behind the
    /// fee, less what the position holds beyond its margins and its leasts (a fee a failed execution left there). One that
    /// cuts (not `closes`) brings its whole fee where both sides are behind: the position goes on after it, and the other
    /// side's cuts would be paid with what this side's failures left (review A24F-1). The statement holds it beside
    /// `held`, and the ticket written again holds it less.
    pub fn ticket_brings(&self, side: i64, fee: i64, held: i64, closes: bool) -> i64 {
        if !self.behind(side) {
            0
        } else if closes || !self.behind(3 - side) {
            fee.saturating_sub(held.saturating_sub(self.pot()).max(0)).max(0)
        } else {
            fee
        }
    }

    /// The end `e` of a close of `side` through its exit note whose fee is `fee`, as the close answers compute it
    /// (reviews IR14-1 and A24C-4): the fee out of the owner's own coins. A side in the position pays it of its due,
    /// which stays a payment. A side behind pays it of its ticket's coins, which the statement holds, so its end is any
    /// close's. `None` where the due cannot pay it so (answered wrong).
    pub fn exit_end(&self, e: &EitherEnd, side: i64, fee: i64) -> Option<EitherEnd> {
        if fee < PAY_MIN {
            return None;
        }
        if self.behind(side) {
            return Some(*e);
        }
        let (k, d) = e.due?;
        (d.checked_sub(fee)? >= PAY_MIN).then_some(EitherEnd { due: Some((k, d - fee)), ..*e })
    }

    /// The first point of a statement on this position (as it binds it) that is wrong at the committee's prices `c`:
    /// 0 the end, 2i - 1 row i (`KpfStmtAnswerRow`), 2i the price of row i (`KpfBiAnswerPriceBehind`). `None`: the rule's.
    pub fn wrong_point(&self, kind: i64, tk: &PosWithdraw, stater_key: &[u8; 32], outs: &Outs, held: i64, c: &[i64]) -> Option<i64> {
        self.wrong_point_at(kind, tk, stater_key, outs, held, c, 0)
    }

    /// `wrong_point` of a statement of the time `t0`: a row of a leg with a holding fee by `KpfBiAnswerRowHoldingFee`'s
    /// rule, its price by `KpfBiAnswerPriceHoldingFeeBehind`'s (the same rule of a price). A price is judged one-sided
    /// (docs/DESIGN-IR-CORRECTIONS.md E5): within g against the stater, in its favour within the most spread a citation
    /// may carry (`thin::spread_most`), for whoever states it: a key of side A for A, of B for B, a stater that is
    /// neither side's key within that spread on both sides (review IR4-2, `thin::stater_favours_up`).
    #[allow(clippy::too_many_arguments)]
    pub fn wrong_point_at(&self, kind: i64, tk: &PosWithdraw, stater_key: &[u8; 32], outs: &Outs, held: i64, c: &[i64], t0: i64) -> Option<i64> {
        let bands: Vec<(i64, i64)> = c.iter().map(|p| (*p, *p)).collect();
        self.wrong_point_band(kind, tk, stater_key, outs, held, &bands, t0, crate::thin::spread_most(self.x.t.g_bps))
    }

    /// `wrong_point_at` by a note's band a leg and its spread `spread_bps` (review IR13-11, `thin::price_verdict`): a
    /// price is called wrong where its band does not prove it right (provably wrong, or proved neither way, its point
    /// then lapsing and the statement undone). A band of one price is `wrong_point_at` at it.
    #[allow(clippy::too_many_arguments)]
    pub fn wrong_point_band(&self, kind: i64, tk: &PosWithdraw, stater_key: &[u8; 32], outs: &Outs, held: i64, bands: &[(i64, i64)], t0: i64, spread_bps: i64) -> Option<i64> {
        match self.end_judged(kind, tk, stater_key, outs, held) {
            Some(true) => {}
            Some(false) => return Some(0),
            // (Review IR24-1: an end its script answers by neither verdict is wrong at the first row of its trace that
            // is, judged at its own price; point 0 where none is, whose dispute lapses and gives the position back.)
            None => return Some(self.wrong_row(kind, tk, stater_key, t0).unwrap_or(0)),
        }
        let x = &self.x;
        if x.has_fee() {
            return x.rows_wrong_point_fee_by(kind, tk, bands, t0, spread_bps, &|l| crate::thin::stater_favours_up(stater_key, &x.a_key, &x.b_key, l));
        }
        let shell = crate::thin::Position { t: x.t, legs: x.legs.clone(), a_key: x.a_key, b_key: x.b_key, a_margin: x.a_margin, b_margin: x.b_margin, cooldown: x.cooldown, dispute_period: x.dispute_period, bond_bps: x.bond_bps, a_counter_margin: x.a_counter_margin, b_counter_margin: x.b_counter_margin, reserve: None };
        shell.rows_wrong_point_band(kind, tk, bands, spread_bps, stater_key)
    }

    /// The first row of a statement's trace that is wrong, each price taken at itself (review IR24-1, as
    /// `Bilateral::wrong_row`): where its end is answered by neither verdict, the point its dispute is answered at. `None`:
    /// every row is right, or no row is one the position's own chains open (review IR25-1: a last row that carries
    /// neither the position's root nor the seed is opened by its stater alone).
    pub fn wrong_row(&self, kind: i64, tk: &PosWithdraw, stater_key: &[u8; 32], t0: i64) -> Option<i64> {
        let x = &self.x;
        if tk.rows.last().is_none_or(|r| r.g != x.legs_root() && r.g != [0; 32]) {
            return None;
        }
        let own: Vec<(i64, i64)> = (0..x.legs.len()).map(|i| tk.rows.get(i).map(|r| (r.a, r.a)).unwrap_or((0, 0))).collect();
        let spread = crate::thin::spread_most(x.t.g_bps);
        let p = if x.has_fee() {
            x.rows_wrong_point_fee_by(kind, tk, &own, t0, spread, &|l| crate::thin::stater_favours_up(stater_key, &x.a_key, &x.b_key, l))
        } else {
            let shell = crate::thin::Position { t: x.t, legs: x.legs.clone(), a_key: x.a_key, b_key: x.b_key, a_margin: x.a_margin, b_margin: x.b_margin, cooldown: x.cooldown, dispute_period: x.dispute_period, bond_bps: x.bond_bps, a_counter_margin: x.a_counter_margin, b_counter_margin: x.b_counter_margin, reserve: None };
            shell.rows_wrong_point_band(kind, tk, &own, spread, stater_key)
        };
        p.filter(|p| p % 2 == 1)
    }

    /// `KpfBiStateBehind`'s refusals of a statement on this position (`None`: taken). `shown` is the reserve a
    /// stranger's close shows: the reserve behind the side said, called ("The call, written again", 2); or the reserve a
    /// side's own statement may show, the one its note asks, called or not (review IR4-5: its bond then counts no more
    /// of the ask than that reserve holds).
    #[allow(clippy::too_many_arguments)]
    pub fn state_refusal(&self, kind: i64, t0: i64, tk: &PosWithdraw, outs: &Outs, ns: i64, asked: i64, stater_key: &[u8; 32], held: i64, shown: Option<&Reserve>) -> Option<&'static str> {
        self.state_refusal_with(kind, t0, tk, outs, ns, asked, stater_key, held, shown, None)
    }

    /// `state_refusal` of a statement that spends the side's exit note `exit` (docs/DESIGN-EXIT-ONE.md, 2.3): a close of
    /// that side by any key, its trigger holding, the side's time come and the other side's key's own where it states;
    /// the note's fee the last entry, to the stater; a reserve shown is the one its note asks.
    #[allow(clippy::too_many_arguments)]
    pub fn state_refusal_with(&self, kind: i64, t0: i64, tk: &PosWithdraw, outs: &Outs, ns: i64, asked: i64, stater_key: &[u8; 32], held: i64, shown: Option<&Reserve>, exit: Option<&crate::exit::ExitNote>) -> Option<&'static str> {
        // (Review IR26-5: KpfBiStateBehind and KpfBiStateLegsBehind hold what is said to six rows, so that an end's answer,
        // which carries it, stays under the standard masses.)
        if tk.said().len() > crate::thin::SAID_MAX {
            return Some("what is said is a row a leg, six at the most (review IR26-5)");
        }
        if let Some(n) = exit {
            if kind != KIND_POSITION_CLOSE && kind != KIND_POSITION_WITHDRAW {
                return Some("an exit note is spent by a close, a part or a leg out of its side alone");
            }
            let side = tk.side;
            // (Leg k, the one shown, is the one whose identity the note binds: docs/DESIGN-LAYOUT-W3.md 4.2.)
            if n.side != side || !n.on_249(self).is_some_and(|m| m.k == n.k) {
                return Some("the exit note is not of this side: its key, the terms, the side's time, its reserve, the birth, its leg or its keeps");
            }
            // (A ticket, docs/DESIGN-LAYOUT-W3.md 4: row k's price, row k opened by the chain before leg k and leg k; a
            // part of leg k leaving the units its fired level keeps, its amount the fee; or a close.)
            let k = n.k as usize;
            let Some(row) = tk.rows.get(k.wrapping_sub(1)) else { return Some("the ticket's leg has no row") };
            if row.g != self.x.chain_before(k) {
                return Some("row k's chain is not opened by the chain before leg k and leg k");
            }
            // (A leg out, docs/DESIGN-LEG-OUT.md 2.3: a level that keeps nothing, and the time, take the ticket's leg out of a
            // position of several legs where a leg out is built (`KpfBiStateLegsBehind`: one side behind, two to four legs);
            // where none is (both sides behind, five or six legs) and on one leg, they close the whole.)
            let kp = if kind == KIND_POSITION_WITHDRAW {
                if tk.amount != n.fee {
                    return Some("a ticket's part or leg out has the ticket's fee for its amount");
                }
                if tk.skip != 0 {
                    if tk.skip != n.k || self.x.legs.len() < 2 {
                        return Some("a ticket's leg out takes the ticket's leg out, of a position of several legs");
                    }
                    0
                } else {
                    if tk.cut_k() != n.k {
                        return Some("a ticket's part cuts the ticket's leg, its amount the ticket's fee");
                    }
                    let kp = self.x.legs[k - 1].size - tk.cut();
                    if kp <= 0 {
                        return Some("a ticket's part leaves its leg units: all of them is the leg out");
                    }
                    kp
                }
            } else {
                if self.legs_out_built() {
                    return Some("a ticket closes the whole only where no leg out is built (one leg, both sides behind, or five or six legs): here a level that keeps nothing, and the time, take the ticket's leg out (docs/DESIGN-LEG-OUT.md, 2.3)");
                }
                0
            };
            if !n.fires(row.a, t0, self.x.t.g_bps, kind, kp) {
                return Some("the exit note's trigger does not hold: row k's price is not past a level by half the tolerance with that level's keep, and its time has not come for a level that keeps nothing");
            }
            if kind == KIND_POSITION_WITHDRAW {
                if self.x.time_of(side).is_some_and(|tm| t0 < tm) {
                    return Some("before the side's time");
                }
                let other = 3 - side;
                if self.x.key_of(other) == Some(*stater_key) && self.x.time_of(other).is_some_and(|tm| t0 < tm) {
                    return Some("the other side's key states a ticket's part before its own time");
                }
                return self.mark_refusal(t0, tk, outs, ns, asked, stater_key, held, shown, true);
            }
            if self.x.time_of(side).is_some_and(|tm| t0 < tm) {
                return Some("before the side's time");
            }
            let other = 3 - side;
            if self.x.key_of(other) == Some(*stater_key) && self.x.time_of(other).is_some_and(|tm| t0 < tm) {
                return Some("the other side's key states an exit before its own time");
            }
            let list = outs.list();
            let Some(last) = list.last() else { return Some("an exit has entries") };
            if !last.key || last.to != *stater_key || last.value != n.fee || list.len() < 2 {
                return Some("the last entry of an exit is not the note's fee to the stater");
            }
            let body = Outs::of(&list[..list.len() - 1]).expect("one or two entries");
            let key = self.x.key_of(side).unwrap_or(NONE);
            if let Some(r) = shown {
                if (ns != SIDE_A && ns != SIDE_B) || !self.behind(ns) || r.sid != self.sid_of(ns) || r.dispute_period != 0 {
                    return Some("an exit shows no reserve but the one its note asks, of a bilateral registry");
                }
            }
            // (The rest as the side's own close is refused, the fee's entry aside and the side's own key in its place;
            // review IR5-3's showing of a reserve by the stater's own key, which counts the ask where its reserve is not the
            // stater's.)
            let why = self.state_refusal(kind, t0, tk, &body, ns, asked, &key, held, shown).filter(|w| *w != IR5_3_SHOW);
            if why.is_some() {
                return why;
            }
            let base = self.x.a_margin.min(self.x.b_margin).max(self.x.counter_margin_of(side));
            if self.x.key_of(ns) != Some(*stater_key) && asked > base && asked > held && shown.is_none() {
                return Some(IR5_3_SHOW);
            }
            return None;
        }
        if kind == KIND_POSITION_WITHDRAW {
            return self.mark_refusal(t0, tk, outs, ns, asked, stater_key, held, shown, false);
        }
        if is_step(kind, tk) {
            return self.step_refusal(t0, tk, outs, ns, asked, stater_key, held, shown);
        }
        if kind != KIND_POSITION_LIQUIDATE && kind != KIND_POSITION_CLOSE {
            return Some("a statement on a position of this form is a mark (2), a liquidation (3) or a close (4)");
        }
        if tk.skip == 0 && tk.cut() != 0 {
            return Some(crate::bilateral::CLOSE_CUTS);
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
            match shown {
                None => return Some("a close is the side's own key, a liquidation the other side's; a stranger's close shows the side's called reserve"),
                Some(_) if kind != KIND_POSITION_CLOSE || !self.behind(side) => return Some("a stranger states only a close of a side behind"),
                Some(r) if r.sid != self.sid_of(side) || r.called == 0 || r.dispute_period != 0 => return Some("the reserve a stranger's close shows is the side's, of a bilateral registry, and called"),
                _ => {}
            }
        } else if let Some(r) = shown {
            if (ns != SIDE_A && ns != SIDE_B) || !self.behind(ns) || r.sid != self.sid_of(ns) || r.dispute_period != 0 {
                return Some("a side's own statement shows no reserve but the one its note asks, of a bilateral registry");
            }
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
        // (Review IR5-3: where the note asks another's reserve more than the position holds and the ask would raise the
        // bond, a side's own statement shows that reserve, so that its bond counts no more than it holds: no stater
        // chooses a bond beyond twice the rate of the greater of what the position and that reserve hold. A stranger's
        // close shows the called reserve, and stakes the whole ask where its note is the other side's.)
        let base = self.x.a_margin.min(self.x.b_margin).max(self.x.counter_margin_of(st));
        if self.x.key_of(st) == Some(*stater_key) && self.x.key_of(ns) != Some(*stater_key) && asked > base && asked > held && shown.is_none() {
            return Some(IR5_3_SHOW);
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
        let stater_key = self.x.key_of(stater_of(kind, side)).ok_or_else(|| Error::Invalid("an end is of side a (1) or b (2)".into()))?;
        self.ended_by(kind, side, a, t0, held, stater_key, None)
    }

    /// `ends_by`, the statement showing `r`, the reserve its note asks (review IR4-5): its bond counts no more of the ask
    /// than `r` holds. Refused where the script or its end refuses it.
    pub fn ends_by_shown(&self, kind: i64, side: i64, a: &[i64], t0: i64, held: i64, r: &Reserve) -> Result<(Statement, PosWithdraw, EitherEnd)> {
        let stater_key = self.x.key_of(stater_of(kind, side)).ok_or_else(|| Error::Invalid("an end is of side a (1) or b (2)".into()))?;
        self.ended_by(kind, side, a, t0, held, stater_key, Some(r))
    }

    /// The note an end of `side` at the prices `a` of `t0` writes, stated by its own key (kind 4) or by the other side's
    /// (kind 3), before `KpfBiStateBehind`'s refusals: the reserve it asks (its side) and what.
    pub fn end_note(&self, kind: i64, side: i64, a: &[i64], t0: i64, held: i64) -> Result<EitherNote> {
        let stater_key = self.x.key_of(stater_of(kind, side)).ok_or_else(|| Error::Invalid("an end is of side a (1) or b (2)".into()))?;
        if a.len() != self.x.legs.len() {
            return no("an end states one price a leg");
        }
        let named = (self.x.legs.len() == 1) as i64;
        let rows = self.x.trace_without_at(a, named, t0);
        let e = self.bound(kind, side, t0).ended(kind, side, named, &rows, &stater_key, held).ok_or_else(|| Error::Invalid("no end at these prices".into()))?;
        Ok(e.note)
    }

    /// Review IR5-3: the side whose reserve a side's own end at the prices `a` of `t0` (the position holding `held`)
    /// shows, where its note asks the other side's reserve more than the position holds and more than the position's own
    /// bound counts (the lesser margin, or the counter margin asked of the stater); `None` where it shows none.
    pub fn end_shows(&self, kind: i64, side: i64, a: &[i64], t0: i64, held: i64) -> Option<i64> {
        let n = self.end_note(kind, side, a, t0, held).ok()?;
        let st = stater_of(kind, side);
        let base = self.x.a_margin.min(self.x.b_margin).max(self.x.counter_margin_of(st));
        (n.side != st && self.behind(n.side) && n.asked > base && n.asked > held).then_some(n.side)
    }

    /// The close of `side`, behind the called reserve `r`, at the prices `a` of `t0`, stated by `stater_key`, who is not
    /// that side's key: anyone ("The call, written again", 2). Refused where the script or its end refuses it.
    pub fn closed_by_anyone(&self, side: i64, a: &[i64], t0: i64, held: i64, stater_key: [u8; 32], r: &Reserve) -> Result<(Statement, PosWithdraw, EitherEnd)> {
        self.ended_by(KIND_POSITION_CLOSE, side, a, t0, held, stater_key, Some(r))
    }

    /// An exit (docs/DESIGN-EXIT-ONE.md, 2.3, with the corrections of review IR14): the close of `side` at the prices
    /// `a` of `t0`, stated by `stater_key` (any key) through the side's exit note `n`, of this position holding `held`,
    /// showing `shown`, the reserve its note asks, where given. Its entries are the close's with the ticket's fee out of
    /// the owner's own coins (`exit_end`), and the fee to the stater, the last; its bond the side's rule's (what the
    /// note asks of a reserve not the stater's own counted, as a side's own close counts it); the statement holds the
    /// position's coins and what the ticket of a side behind brings (`ticket_brings`); the position it binds has the stater's time written where it
    /// is a side's key, else none. The end returned is the one stated. Refused where `KpfBiStateBehind` refuses it or
    /// its end would be answered wrong.
    #[allow(clippy::too_many_arguments)]
    pub fn exit_by(&self, side: i64, a: &[i64], t0: i64, held: i64, stater_key: [u8; 32], n: &crate::exit::ExitNote, shown: Option<&Reserve>) -> Result<(Statement, PosWithdraw, EitherEnd)> {
        self.check()?;
        if a.len() != self.x.legs.len() {
            return no("an end states one price a leg");
        }
        let held = held + self.ticket_brings(side, n.fee, held, true);
        let named = (self.x.legs.len() == 1) as i64;
        let rows = self.x.trace_without_at(a, named, t0);
        let b = self.bound_by(KIND_POSITION_CLOSE, side, t0, &stater_key);
        let e = b.ended(KIND_POSITION_CLOSE, side, named, &rows, &stater_key, held).ok_or_else(|| Error::Invalid("no close by another key below the side's maintenance and the tolerance more (docs/DESIGN-EXIT-ONE.md, 2.6)".into()))?;
        let e = b.exit_end(&e, side, n.fee).ok_or_else(|| Error::Invalid("the side's due at this price cannot pay the note's fee and stay a payment (0.1 KAS): no exit".into()))?;
        let l = &self.x.legs[0];
        let leave = (named == 1).then(|| (crate::reserve::Head::of(l), crate::reserve::units_of(l)));
        let tk = PosWithdraw { side, amount: e.fee, rows, skip: named, leave };
        let mut list = self.end_outs(&e).list().to_vec();
        list.push(Out { key: true, to: stater_key, value: n.fee });
        let outs = Outs::of(&list).ok_or_else(|| Error::Invalid("an exit's entries".into()))?;
        if let Some(why) = self.state_refusal_with(KIND_POSITION_CLOSE, t0, &tk, &outs, e.note.side, e.note.asked, &stater_key, held, shown, Some(n)) {
            return no(format!("KpfBiStateBehind refuses it: {why}"));
        }
        if !b.end_right(KIND_POSITION_CLOSE, &tk, &stater_key, &outs, held) {
            return no("its end would be answered wrong at the prices it states");
        }
        let rh = shown.filter(|r| r.sid == self.sid_of(e.note.side)).map(|r| r.held);
        let bond = self.bond_of_end_shown(KIND_POSITION_CLOSE, side, e.note.side, e.note.asked, &stater_key, rh);
        if bond == i64::MAX {
            return no("its bond is beyond what is counted: what the note asks is too large");
        }
        let st = Statement { position: b.hash(), dispute_period: self.x.dispute_period, max_delay: self.x.t.late_daa, kind: KIND_POSITION_CLOSE, t0, arg: tk.arg(), outs, bond, stater_key, held };
        Ok((st, tk, e))
    }

    #[allow(clippy::too_many_arguments)]
    fn ended_by(&self, kind: i64, side: i64, a: &[i64], t0: i64, held: i64, stater_key: [u8; 32], shown: Option<&Reserve>) -> Result<(Statement, PosWithdraw, EitherEnd)> {
        self.check()?;
        if a.len() != self.x.legs.len() {
            return no("an end states one price a leg");
        }
        let named = (self.x.legs.len() == 1) as i64;
        let rows = self.x.trace_without_at(a, named, t0);
        // (The stater's time written where it states for its own side or liquidates; any other key, the other side's
        // among them, closing a side behind a called reserve writes none, as KpfBiStateBehind writes it: docs/DESIGN-EXIT-ONE.md, 2.3.)
        let b = self.bound_stated(kind, side, t0, &stater_key, false);
        let e = b.ended(kind, side, named, &rows, &stater_key, held).ok_or_else(|| {
            Error::Invalid(if kind == KIND_POSITION_LIQUIDATE { "a side behind is never liquidated, and a side in the position only below its maintenance less the tolerance, its whole gain counted".into() } else { "no close: the stater is not the side's key".into() })
        })?;
        let l = &self.x.legs[0];
        let leave = (named == 1).then(|| (crate::reserve::Head::of(l), crate::reserve::units_of(l)));
        let tk = PosWithdraw { side, amount: e.fee, rows, skip: named, leave };
        let outs = self.end_outs(&e);
        if let Some(why) = self.state_refusal(kind, t0, &tk, &outs, e.note.side, e.note.asked, &stater_key, held, shown) {
            return no(format!("KpfBiStateBehind refuses it: {why}"));
        }
        let rh = shown.filter(|r| r.sid == self.sid_of(e.note.side)).map(|r| r.held);
        let bond = self.bond_of_end_shown(kind, side, e.note.side, e.note.asked, &stater_key, rh);
        if bond == i64::MAX {
            return no("its bond is beyond what is counted: what the note asks is too large");
        }
        let st = Statement { position: b.hash(), dispute_period: self.x.dispute_period, max_delay: self.x.t.late_daa, kind, t0, arg: tk.arg(), outs, bond, stater_key, held };
        Ok((st, tk, e))
    }

    /// The bond of an end (`kind` 3 or 4) on `side` stated by `stater_key`, whose note is of the side `ns` and asks
    /// `asked` (`KpfBiStateBehind`, review IR2-2 corrected, docs/DESIGN-IR-CORRECTIONS.md E2): twice the greatest of the
    /// lesser margin, the counter margin the other side asked of the stating side, and what the note asks where its
    /// reserve is not the stater's own (that side's key is not the stater), at the position's bond rate, rounded down, a
    /// note's least at the least. A note of the stater's own reserve is not counted; anyone's close is. `i64::MAX` where
    /// it is beyond what is counted (the script refuses it).
    pub fn bond_of_end(&self, kind: i64, side: i64, ns: i64, asked: i64, stater_key: &[u8; 32]) -> i64 {
        self.bond_of_end_shown(kind, side, ns, asked, stater_key, None)
    }

    /// `bond_of_end` where the statement shows the note's reserve, holding `rh` (review IR4-5): the ask counts no more
    /// than that reserve holds when the statement lands (coins that come into it before the note is applied may pay the
    /// note more: review IR5-3). `None`: no reserve of the note shown, which a side's own statement may do only where
    /// its note asks no more than the position holds, or the ask does not raise the bond; a stranger's close of a called
    /// reserve whose note is the other side's stakes the whole ask.
    pub fn bond_of_end_shown(&self, kind: i64, side: i64, ns: i64, asked: i64, stater_key: &[u8; 32], rh: Option<i64>) -> i64 {
        let x = &self.x;
        let base = x.a_margin.min(x.b_margin).max(x.counter_margin_of(stater_of(kind, side)));
        let ak = match rh {
            Some(h) if h >= 0 => asked.min(h),
            _ => asked,
        };
        let l = if x.key_of(ns) != Some(*stater_key) { base.max(ak) } else { base };
        two_bond(l, l, 0, x.bond_bps)
    }
}

// ---------------------------------------------------------------- a mark (docs/DESIGN-MARK-LIVE.md, step 1)

/// The least gain a mark that takes nothing out settles (`KpfBiAnswerWithdrawBehind.SETTLE_LEAST`): 0.2 KAS, or the
/// tolerance of the leg's notional at the price stated where that is more (docs/DESIGN-MARK-LIVE.md, 3.4, 4).
pub const SETTLE_LEAST: i64 = 20_000_000;
/// The days to spare of the loop's settle (`Either::settle_at`; review IR15-2): it is due where the side's gain is within
/// this many days of the fee of the leg's floor, or the fee's clock within this many days of the 1,000 a statement
/// counts; five, for a mark given back, a dispute or a loop that was down.
pub const SETTLE_SPARE_DAYS: i64 = 5;

/// Whether the loop's settle is due (`Either::settle_at`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettleDue {
    /// Nothing at risk: a close at this time and price is paid the side's whole gain at once (it is within the leg's
    /// floor less five days of the fee, or below nothing), and the fee's clock is short of 995 days.
    No,
    /// Due, and a mark that takes nothing out settles it: its gain is at least the least.
    Mark,
    /// Due, but the gain is below the least a settle-only mark takes: the loop takes no margin out to reach it, and says
    /// by when to close.
    BelowLeast,
}

/// The loop's settle of a fee the reserve behind pays, read at a price and a time (`Either::settle_at`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SettleAt {
    pub due: SettleDue,
    /// The side in the position's gain, the fee among it: what a close at that time and price asks of the reserve.
    pub gain: i64,
    /// The leg's floor in the reserve (`floor_out`): what a close is paid at once, called or not.
    pub floor: i64,
    /// The fee a day.
    pub day: i64,
    /// The least a settle-only mark takes at that price.
    pub least: i64,
    /// The DAA at which, the price unchanged, the gain passes the floor (that time where it has), or the fee's clock
    /// reaches the 1,000 days a statement counts, whichever comes first: close by then where the settle cannot be made.
    pub passes_at: i64,
    /// The DAA at which the fee's clock reaches the 1,000 days a statement counts.
    pub capped_at: i64,
}
/// How long a stood mark stands at its `t0` price before anyone gives it back for `MARK_ENDER_PAY` of its bond
/// (`KpfBiApplyWithdrawBehind.GRID`; review IR11-1): one step of the price grid, from the first time it could be applied.
pub const MARK_STANDS_DAA: i64 = 100;
/// What whoever gives a stood mark back after its grid step is paid of the stater's bond (`ENDER_PAY`, as `KpfStmtVoid`).
pub const MARK_ENDER_PAY: i64 = crate::thin::VOID_ENDER_PAY;

/// What a file of a mark keeps where a statement's file keeps the note its end writes: a mark writes none.
pub const NO_NOTE: EitherNote = EitherNote { sid: NONE, root: NONE, side: 0, payee: NONE, key: NONE, asked: 0 };

/// What a mark writes (`KpfBiStateBehind` of kind 2; `KpfBiAnswerWithdrawBehind`): the position as it goes on (its leg at
/// the price stated, the margin of the side in the position moved by its gain and less the amount where it states, the
/// stater's time written) and what it holds; the side behind; the gain of the side in the position (above nothing the
/// reserve behind pays it, below nothing the position pays that reserve); the amount out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Marked {
    pub next: Either,
    pub value: i64,
    pub behind: i64,
    pub gain: i64,
    pub amount: i64,
    /// The units a part cuts the one leg by (docs/DESIGN-PORTS-LIVE.md, "As built, parts on the 249 form (P2)"): 0 for
    /// a mark that cuts nothing.
    pub cut: i64,
    /// What a part by the side behind pays the side in the position, its margin on the cut units, to its key after the
    /// position (`bilateral::part_paid`; docs/DESIGN-PORTS-LIVE.md, "As built, the corrections of review IR19", IR19-2):
    /// nothing otherwise.
    pub paid: i64,
}

/// What `KpfBiApplyWithdrawBehind.apply` writes of a mark that stood: applied (`whole`), or the position given back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarkApplied {
    pub whole: bool,
    /// Why it is given back, where it is.
    pub why: Option<&'static str>,
    /// The position after, and what it holds.
    pub position: Either,
    pub value: i64,
    /// The reserve after (as it was where given back), its row of the leg, and what its output holds more (below
    /// nothing: less).
    pub reserve: Reserve,
    pub row: usize,
    pub moved: i64,
    /// What the stater is paid: its amount and its bond, or its bond.
    pub to_stater: i64,
}

impl Either {
    /// The side in the position and the side behind, where one side alone is behind (the cells of step 1).
    pub fn mark_sides(&self) -> Option<(i64, i64)> {
        match (self.behind(SIDE_A), self.behind(SIDE_B)) {
            (true, false) => Some((SIDE_B, SIDE_A)),
            (false, true) => Some((SIDE_A, SIDE_B)),
            _ => None,
        }
    }

    /// Whether both sides are behind their own reserves (cell c, docs/DESIGN-MARK-LIVE.md, "As built, step 3: both sides
    /// behind"): a mark is then stated by a side behind, takes nothing out and moves nothing in the position; its apply
    /// moves the gain from the reserve of the side that lost to the reserve of the side that won, the receiving one
    /// written by `KpfResSettleBilateral`.
    pub fn mark_both(&self) -> bool {
        self.behind(SIDE_A) && self.behind(SIDE_B)
    }

    /// Whether a mark is of this position: one leg, with a holding fee or without (step 2, docs/DESIGN-MARK-LIVE.md 3.8),
    /// one side behind or both (step 3).
    pub fn markable(&self) -> bool {
        self.x.legs.len() == 1 && self.x.count % MARK == 1 && (self.mark_sides().is_some() || self.mark_both())
    }

    /// The side of a mark by `side` whose gain moves the position's margin and the side whose reserve the mark asks:
    /// with one side behind, the side in the position and the side behind; with both behind, the stater and its other
    /// side (whose reserve pays where the stater won).
    pub fn mark_parties(&self, side: i64) -> Option<(i64, i64)> {
        match self.mark_sides() {
            Some(pq) => Some(pq),
            None if self.mark_both() && (side == SIDE_A || side == SIDE_B) => Some((side, 3 - side)),
            None => None,
        }
    }

    /// What a mark by `side` taking out `amount` with the trace `rows` writes, `self` as the statement binds it (its
    /// stater's time written), the position holding `held` (`KpfBiStateBehind`'s outputs of kind 2). A leg with a
    /// holding fee has its fee to the mark's time in the row's gain, and its clock moved by the whole ticks counted (the
    /// row's second chain; the time is the one the stater's time written tells). `None` where it is no mark of one leg
    /// with one side behind or a margin would fall below nothing.
    pub fn mark_next(&self, side: i64, amount: i64, rows: &[Row], held: i64) -> Option<Marked> {
        self.mark_next_cut(side, amount, 0, rows, held)
    }

    /// Why a part of `u` units is no part of this position (`None`: it is one), as `KpfBiStateBehind` and the row's answer
    /// refuse it (docs/DESIGN-LAYOUT-W3.md, 3.1): a mark that cuts the position's one leg (k 1), with a holding fee or
    /// without, by 1 to n - 1 of its n units.
    pub fn part_refusal(&self, u: i64) -> Option<&'static str> {
        if !self.markable() {
            return Some("a part cuts the one leg of a position of one leg with a side behind (docs/DESIGN-PORTS-LIVE.md, 3.3)");
        }
        if u <= 0 || u >= self.x.legs[0].size {
            return Some("a part cuts 1 to n - 1 units of the leg's n: all of them is a close");
        }
        None
    }

    /// `mark_next` of a part of `u` units (0: none; docs/DESIGN-PORTS-LIVE.md, "As built, parts on the 249 form (P2)"):
    /// the leg goes on with `n - u` units at the row's price (a fee leg's clock moved), both counter margins scaled to
    /// `(n - u) / n` rounded up (`Bilateral::cut_asks`), the rest as the mark writes it; where the stater is behind and
    /// the other side in the position, that side's margin on the cut units is paid to its key (review IR19-2).
    pub fn mark_next_cut(&self, side: i64, amount: i64, u: i64, rows: &[Row], held: i64) -> Option<Marked> {
        self.mark_next_at(side, amount, u, rows, held, self.x.stated_t0(side))
    }

    /// `mark_next_cut` of a mark stated at `t0` (a fee leg's clock moved to it): the time is given, so that a ticket's
    /// part by a key that writes no side's time, or another side's, moves the clock as the row does.
    pub fn mark_next_at(&self, side: i64, amount: i64, u: i64, rows: &[Row], held: i64, t0: i64) -> Option<Marked> {
        if !self.markable() || rows.len() != 1 || (u != 0 && self.part_refusal(u).is_some()) {
            return None;
        }
        let (p, q) = self.mark_parties(side)?;
        let both = self.mark_both();
        let last = rows[0];
        let gp = if p == SIDE_A { last.gain } else { last.gain.checked_neg()? };
        // (Both behind: nothing moves in the position; the gain moves between the reserves at the apply.)
        let moved = if both { 0 } else { gp };
        let mut mp = self.margin_of(p).checked_add(moved)?;
        // (The side said pays its amount out of its margin where it is in the position; a side behind's amount is its
        // ticket's fee, which the statement holds beside the margins and the leasts: decision A24C-F1.)
        if !self.behind(side) {
            mp = mp.checked_sub(amount)?;
        }
        if mp < 0 {
            return None;
        }
        let mut next = self.clone();
        next.x.legs = vec![XLeg { entry: last.a, ..self.x.legs[0] }];
        if let Some(f) = self.x.fee_of(0) {
            next.x.fees = vec![Some(f.paid_to(&self.x.legs[0], t0).1)];
        }
        // (The other side's time as it was: docs/DESIGN-LAYOUT-W3.md, 4.1, EXIT-ONE's (D) retired.)
        if p == SIDE_A {
            next.x.a_margin = mp;
        } else {
            next.x.b_margin = mp;
        }
        let mut paid = 0;
        if u != 0 {
            // (Review IR25-2: the row's price is the stater's; past 64 bits, no position after, as the apply fails.)
            let (n, w) = (last.wa, crate::bilateral::worth_checked(u, last.a, self.x.legs[0].scale)?);
            next.x.legs[0].size -= u;
            (next.x.a_counter_margin, next.x.b_counter_margin) = self.x.cut_asks(n, w);
            if side != p {
                paid = part_paid(mp, n, w);
                if p == SIDE_A {
                    next.x.a_margin -= paid;
                } else {
                    next.x.b_margin -= paid;
                }
            }
        }
        let value = held.checked_add(moved)?.checked_sub(amount)?.checked_sub(paid)?;
        Some(Marked { next, value, behind: q, gain: gp, amount, cut: u, paid })
    }

    /// A mark's one output (flag 3), as `KpfBiStateBehind` and `KpfBiAnswerWithdrawBehind` hash it: the position `m`
    /// writes with its leg's chain the row's second chain `h`.
    pub fn mark_outs(&self, m: &Marked, h: &[u8; 32]) -> Outs {
        // (The row's second chain: a part's cut is written in it, docs/DESIGN-LAYOUT-W3.md 3.1.)
        let to = blake2b(&[p33(&blake2b(&[self.x.terms(), p33(h)].concat())), m.next.moving()].concat());
        // (Review IR19-2: a part of the side behind pays the side in the position its margin on the cut units.)
        let pay = (m.paid != 0).then(|| (self.x.key_of(3 - m.behind).unwrap_or([0; 32]), m.paid));
        Outs::mark_paying(to, m.value, pay)
    }

    /// `KpfBiStateBehind`'s refusals of a mark (kind 2) on this position (`None`: taken). Of steps 1 and 2
    /// (docs/DESIGN-MARK-LIVE.md, 3.3 and 3.8; review IR11-5): one leg, with a holding fee or without, one side behind;
    /// `ns` the side behind and `asked` the gain of the side in the position where it won, nothing otherwise.
    /// (`ticket`: stated through the side's exit note, whose checks `state_refusal_with` made: any key, and a side behind
    /// may take its fee as the amount.)
    #[allow(clippy::too_many_arguments)]
    fn mark_refusal(&self, t0: i64, tk: &PosWithdraw, outs: &Outs, ns: i64, asked: i64, stater_key: &[u8; 32], held: i64, shown: Option<&Reserve>, ticket: bool) -> Option<&'static str> {
        // (Several legs: KpfBiStateLegsBehind, build LEGS, docs/DESIGN-LAYOUT-W3.md 3.3.)
        if self.x.legs.len() >= 2 {
            return self.legs_mark_refusal(t0, tk, outs, ns, asked, stater_key, held, shown, ticket);
        }
        if t0 < 0 || t0 >= LOCK_TIME_THRESHOLD || t0 % 100 != 0 {
            return Some("its time is of the price grid, below 500,000,000,000");
        }
        let side = tk.side;
        if side != SIDE_A && side != SIDE_B {
            return Some("the side is a (1) or b (2)");
        }
        if !ticket && self.x.key_of(side) != Some(*stater_key) {
            return Some("a mark is stated by the side's own key");
        }
        if self.x.time_of(side).is_some_and(|tm| t0 < tm) {
            return Some("before the stater's time");
        }
        if let Some(r) = shown {
            if (ns != SIDE_A && ns != SIDE_B) || !self.behind(ns) || r.sid != self.sid_of(ns) || r.dispute_period != 0 {
                return Some("a side's own statement shows no reserve but the one its note asks, of a bilateral registry");
            }
        }
        if self.x.legs.len() != 1 || tk.rows.len() != 1 || tk.skip != 0 || (tk.leave.is_some() && tk.cut() == 0) {
            return Some("a mark of several legs is not built (docs/DESIGN-MARK-LIVE.md, 3.8): a mark of one leg shows one row and names no leg");
        }
        if tk.cut() != 0 {
            if tk.cut_k() != 1 {
                return Some("a part of a position of one leg cuts its leg 1 (said's 100..108)");
            }
            if let Some(why) = self.part_refusal(tk.cut()).or_else(|| piece_said_refusal(tk)).or_else(|| crate::bilateral::part_least_refusal_w(tk.cut_worth(), tk.rows[0].wa, self.x.t.g_bps)) {
                return Some(why);
            }
        }
        if self.x.count % MARK != 1 {
            return Some("a mark is of a position of one leg, as its count says");
        }
        let Some((_, q)) = self.mark_parties(side) else { return Some("a mark is of a position with a side behind its reserve") };
        if ns != q {
            return Some(if self.mark_both() { "with both sides behind, the side a mark asks is the stater's other side, whose reserve pays where the stater won" } else { "the side behind is the one whose reserve a mark moves" });
        }
        if tk.amount != 0 && tk.amount < PAY_MIN {
            return Some("a mark takes out nothing (it settles only) or 0.1 KAS at the least");
        }
        if self.behind(side) && tk.amount != 0 && !ticket {
            return Some("a side behind takes nothing out of the position: it marks to bank its gain in its reserve (its ticket's fee alone, out of its ticket's coins)");
        }
        let b = self.bound_by(KIND_POSITION_WITHDRAW, side, t0, stater_key);
        let Some(m) = b.mark_next_at(side, tk.amount, tk.cut(), &tk.rows, held, t0) else { return Some("no margin of a side in the position falls below nothing") };
        if asked != m.gain.max(0) {
            return Some("what a mark asks of the reserve behind is the gain of the side in the position where it won, and nothing otherwise (review IR11-5)");
        }
        if *outs != b.mark_outs(&m, &tk.rows[0].h) {
            return Some("a mark's one output is the position as it goes on (flag 3), computed from its last row");
        }
        let base = self.x.a_margin.min(self.x.b_margin).max(self.x.counter_margin_of(side));
        if self.x.key_of(ns) != Some(*stater_key) && asked > base && asked > held && shown.is_none() {
            return Some("a side's own statement whose note asks the other side's reserve more than the position holds shows that reserve (review IR5-3): give it");
        }
        None
    }

    /// The mark by `side`, taking out `amount` (nothing: it settles only), at the price `a` of `t0`, the position
    /// holding `held`; `shown` the reserve behind the other side, where its ask is beyond what the position holds (review
    /// IR5-3). Refused where `KpfBiStateBehind` or the end refuses it (`mark_end_right`).
    pub fn marked_by(&self, side: i64, amount: i64, a: i64, t0: i64, held: i64, shown: Option<&Reserve>) -> Result<(Statement, PosWithdraw, Marked)> {
        self.parted_by(side, amount, 0, a, t0, held, shown)
    }

    /// `marked_by` of a part of `u` units (0: none; docs/DESIGN-PORTS-LIVE.md, "As built, parts on the 249 form (P2)"):
    /// the mark that also cuts the one leg by `u`, the amount nothing or a payment (nothing for a side behind), the leg
    /// shown whole to the statement and its end.
    #[allow(clippy::too_many_arguments)]
    pub fn parted_by(&self, side: i64, amount: i64, u: i64, a: i64, t0: i64, held: i64, shown: Option<&Reserve>) -> Result<(Statement, PosWithdraw, Marked)> {
        let stater_key = self.x.key_of(side).ok_or_else(|| Error::Invalid("a mark is of side a (1) or b (2)".into()))?;
        self.parted_through(side, amount, u, a, t0, held, shown, stater_key, None)
    }

    /// A ticket's part on this form (docs/DESIGN-LAYOUT-W3.md, 4): the mark of `side` through its exit note `n` that cuts
    /// the leg to the units its fired level keeps, stated by `stater_key` (any key) at the price `a` of `t0`, its amount
    /// the note's fee: out of the side's margin where it is in the position, out of its ticket's coins where it is
    /// behind (`ticket_brings`). Refused where `KpfBiStateBehind` or the end refuses it.
    #[allow(clippy::too_many_arguments)]
    pub fn part_by(&self, side: i64, a: i64, t0: i64, held: i64, stater_key: [u8; 32], n: &crate::exit::ExitNote, shown: Option<&Reserve>) -> Result<(Statement, PosWithdraw, Marked)> {
        let Some(l) = self.x.legs.first().filter(|_| n.k == 1) else { return no("a ticket's part on this form is of a position of one leg (its leg 1)") };
        let keep = n.part_keep(a, self.x.t.g_bps).ok_or_else(|| Error::Invalid("no level of the ticket that keeps units fires at the price".into()))?;
        if keep >= l.size {
            return no("the fired level keeps as many units as the leg has, or more: it cuts nothing (a level fires once)");
        }
        self.parted_through(side, n.fee, l.size - keep, a, t0, held, shown, stater_key, Some(n))
    }

    #[allow(clippy::too_many_arguments)]
    fn parted_through(&self, side: i64, amount: i64, u: i64, a: i64, t0: i64, held: i64, shown: Option<&Reserve>, stater_key: [u8; 32], note: Option<&crate::exit::ExitNote>) -> Result<(Statement, PosWithdraw, Marked)> {
        self.check()?;
        if u != 0 {
            if let Some(why) = self.part_refusal(u) {
                return no(why);
            }
        }
        let held = held + note.map_or(0, |n| self.ticket_brings(side, n.fee, held, false));
        let rows = self.x.trace_cut_at(&[a], t0, 1, u);
        let tk = PosWithdraw::of_cut(side, amount, rows, 1, self.x.legs[0].scale, u);
        let b = self.bound_by(KIND_POSITION_WITHDRAW, side, t0, &stater_key);
        let m = b.mark_next_at(side, amount, u, &tk.rows, held, t0).ok_or_else(|| Error::Invalid(if self.markable() { "no margin of a side in the position falls below nothing".into() } else { "a mark is of one leg, with one side behind (docs/DESIGN-MARK-LIVE.md, \"As built, step 1\" and \"As built, step 2: fee legs\")".into() }))?;
        let outs = b.mark_outs(&m, &tk.rows[0].h);
        let asked = m.gain.max(0);
        if let Some(why) = self.state_refusal_with(KIND_POSITION_WITHDRAW, t0, &tk, &outs, m.behind, asked, &stater_key, held, shown, note) {
            return no(format!("KpfBiStateBehind refuses it: {why}"));
        }
        if !b.mark_end_right(&tk, &stater_key, &outs, held) {
            return no("its end is wrong (KpfBiAnswerWithdrawBehind): a stater in the position is not below its own line and keeps its floor (of a part, on what stays), a side behind leaves the side in the position above its line, a mark that takes nothing out and cuts nothing settles a gain of at least the larger of 0.2 KAS and the tolerance of the notional");
        }
        let rh = shown.filter(|r| r.sid == self.sid_of(m.behind)).map(|r| r.held);
        let bond = self.bond_of_end_shown(KIND_POSITION_WITHDRAW, side, m.behind, asked, &stater_key, rh);
        if bond == i64::MAX {
            return no("its bond is beyond what is counted");
        }
        let st = Statement { position: b.hash(), dispute_period: self.x.dispute_period, max_delay: self.x.t.late_daa, kind: KIND_POSITION_WITHDRAW, t0, arg: tk.arg(), outs, bond, stater_key, held };
        Ok((st, tk, m))
    }

    /// Review IR5-3 of a mark: the side behind, whose reserve a mark by `side` (in the position) at the price `a` of `t0`
    /// shows, where the gain it asks of that reserve is beyond what the position holds (`held`) and the position's own
    /// bound (the lesser margin, or the counter margin asked of the stater); `None` where it shows none.
    pub fn mark_shows(&self, side: i64, a: i64, t0: i64, held: i64) -> Option<i64> {
        let (p, q) = self.mark_parties(side)?;
        if side != p {
            return None;
        }
        let rows = self.x.trace_without_at(&[a], 0, t0);
        let g = rows.first()?.gain;
        let gp = if p == SIDE_A { g } else { -g };
        let base = self.x.a_margin.min(self.x.b_margin).max(self.x.counter_margin_of(side));
        (gp > base && gp > held).then_some(q)
    }

    /// The most `side` takes out by a mark at the price `a` of `t0` (a side in the position; nothing for a side behind):
    /// what it is due after its gain less its floor, as `KpfBiAnswerWithdrawBehind` counts it.
    pub fn mark_max(&self, side: i64, a: i64, t0: i64) -> i64 {
        self.mark_max_cut(side, a, t0, 0)
    }

    /// `mark_max` of a part of `u` units (0: none): what the side is due after its gain less its floor on what stays
    /// (`mark_floor`); nothing where it stands below its own line (review IR16-1).
    pub fn mark_max_cut(&self, side: i64, a: i64, t0: i64, u: i64) -> i64 {
        // (Both behind: nothing is taken out.)
        let Some((p, _)) = self.mark_sides() else { return 0 };
        if side != p || (u != 0 && self.part_refusal(u).is_some()) {
            return 0;
        }
        let rows = self.x.trace_without_at(&[a], 0, t0);
        let Some(row) = rows.first() else { return 0 };
        let gp = if p == SIDE_A { row.gain } else { -row.gain };
        let due = self.margin_of(p) + gp;
        if due < self.mark_line(p, row) {
            return 0;
        }
        (due - self.mark_floor(p, row, u).min(due)).max(0)
    }

    /// The line of `p`, a side in the position, by a mark's row (`KpfBiAnswerWithdrawBehind`, as `KpfBiAnswerCloseBehind`
    /// counts a liquidation of it): the maintenance less the tolerance of its notional on the whole leg at the price
    /// stated, rounded up, with what it keeps whole. Below it the side is the other side's to liquidate, and its own
    /// mark or part is answered wrong (review IR16-1).
    pub fn mark_line(&self, p: i64, row: &Row) -> i64 {
        let (ws, es) = row.asked(p);
        rate_up(ws, (self.x.t.mmr_bps - self.x.t.g_bps).max(0)) + es
    }

    /// The floor of `p`, a side in the position, on what stays after a part of `u` units (0: the whole leg) by a mark's
    /// row (`KpfBiAnswerWithdrawBehind`): the maintenance and the tolerance of the notional, rounded up, with what it
    /// keeps whole, or the counter margin the other side asked of it (of a part, scaled) where that is more. Of a part
    /// the notional is of the `n - u` units at the row's price, at the leg's limit where it is above it.
    pub fn mark_floor(&self, p: i64, row: &Row, u: i64) -> i64 {
        let (ws, es) = row.asked(p);
        let t = &self.x.t;
        if u == 0 {
            return (rate_up(ws, t.mmr_bps + t.g_bps) + es).max(self.x.counter_margin_of(p));
        }
        // (Of the notional that stays: the side's less the piece at the row's price, docs/DESIGN-LAYOUT-W3.md 3.1.)
        // (Review IR24-1: a piece past 64 bits leaves no floor a side stands at.)
        let Some(w) = crate::bilateral::worth_checked(u, row.a, self.x.legs[0].scale) else { return i64::MAX };
        let (ca, cb) = self.x.cut_asks(row.wa, w);
        (rate_up(ws - w, t.mmr_bps + t.g_bps) + es).max(if p == SIDE_A { cb } else { ca })
    }

    /// The loop's settle of the fee of this position's one leg where the reserve behind its other side pays it (job
    /// settle; review IR15-2), at the price `a` of `t0`: `None` where no such fee is on this position. What is at risk
    /// is what a close of the leg at that time would not be paid at once: a close is paid the side's whole gain, the fee
    /// among it, up to the leg's floor (`floor_out`: the floor's rate of the entry and thirty days of the fee) at once,
    /// called or not, and the rest only where the reserve passes the test of its own move; and a statement counts a fee
    /// for 1,000 days at the most (`FEE_TICKS_MAX`), so a close after that leaves the rest of it unpaid. So the settle is
    /// due where the gain is within five days of the fee of the leg's floor or past it, or the fee's clock is within five
    /// days of the 1,000; it is a mark that takes nothing out where the gain is at least the least a settle-only mark
    /// takes, and it never takes margin out to reach that least.
    pub fn settle_at(&self, a: i64, t0: i64) -> Option<SettleAt> {
        let f = self.x.fee_of(0)?;
        let l = self.x.legs.first()?;
        // (With one side behind, the side in the position is paid the fee by the reserve behind the other; with both
        // behind, the side paid the fee settles it from the reserve of the side that pays it: step 3.)
        let (p, q) = match self.mark_sides() {
            Some(pq) => pq,
            None if self.mark_both() => {
                let q = if f.a_pays(l) { SIDE_A } else { SIDE_B };
                (3 - q, q)
            }
            None => return None,
        };
        if !self.markable() || f.a_pays(l) != (q == SIDE_A) {
            return None;
        }
        let row = *self.x.trace_without_at(&[a], 0, t0).first()?;
        let gain = if p == SIDE_A { row.gain } else { row.gain.checked_neg()? };
        let floor = floor_out(&self.x.t, q, l, Some(&f))?;
        let day = f.day(l);
        let least = rate_up(row.wa.max(row.wb), self.x.t.g_bps).max(SETTLE_LEAST);
        let near = gain.saturating_add(day.saturating_mul(SETTLE_SPARE_DAYS)) >= floor;
        let capped_at = f.from.saturating_add(FEE_TICK.saturating_mul(FEE_TICKS_MAX));
        let old = t0 >= capped_at.saturating_sub(SETTLE_SPARE_DAYS.saturating_mul(1_000 * FEE_TICK));
        // (At this price the gain passes the floor where the fee owed, `day x ticks / 1,000` rounded up, passes the
        // floor less the gain by the price: the DAA of the first whole tick at which it does, now where it has.)
        let passes_at = if gain > floor {
            t0
        } else if day <= 0 {
            i64::MAX
        } else {
            let by_price = gain - if p == SIDE_A { f.a_gain(l, t0) } else { f.a_gain(l, t0).saturating_neg() };
            let need = floor.saturating_sub(by_price);
            let ticks = need.saturating_mul(1_000) / day + 1;
            f.from.saturating_add(ticks.saturating_mul(FEE_TICK))
        };
        let due = if !(near || old) {
            SettleDue::No
        } else if gain >= least {
            SettleDue::Mark
        } else {
            SettleDue::BelowLeast
        };
        Some(SettleAt { due, gain, floor, day, least, passes_at: passes_at.min(capped_at), capped_at })
    }

    /// `KpfBiAnswerWithdrawBehind`: whether the end of a mark (one leg or several, a part and a leg out among them) is
    /// right on this position as the statement binds it (`self`, the stater's time written), holding `held` when stated:
    /// the script's own verdict, made as the script makes it (`mark_end_script`, review IR26-1), wrong where it gives
    /// none. (Before, the model held a part to its leg's size and its piece to the leg's own scale, which the end does
    /// not: row 1's answer does. Such a mark was called WRONG at point 0 where the script answered it RIGHT.)
    pub fn mark_end_right(&self, tk: &PosWithdraw, stater_key: &[u8; 32], outs: &Outs, held: i64) -> bool {
        self.mark_end_script(KIND_POSITION_WITHDRAW, tk, stater_key, Some(outs), held) == Some(true)
    }
}

/// The 8 bytes of `b` at `at`, read as a number as a script reads `int(byte[8](b.slice(at, at + 8)))`: `None` where the
/// slice is beyond `b` or below nothing (the script fails).
fn at8(b: &[u8], at: i64) -> Option<i64> {
    let at = usize::try_from(at).ok()?;
    b.get(at..at.checked_add(8)?).map(crate::state::int8)
}

/// Why `KpfBiStateBehind` or `KpfBiStateLegsBehind` refuses the piece of a part, a step or a leg out `tk` says (review
/// IR24-1; `None`: it does not): its leg's scale said is not 1 to `SCALE_MAX`, its cut is not above nothing, or the
/// piece at its row's price passes 64 bits. So no product of the end passes 64 bits on them, the piece at u - 1 among
/// them.
pub(crate) fn piece_said_refusal(tk: &PosWithdraw) -> Option<&'static str> {
    let (_, u, sc) = tk.piece();
    if let Some(why) = tk.rows.last().filter(|_| u > 0).and_then(|r| crate::bilateral::piece_over_refusal(tk.piece_worth(), r.wa)) {
        return Some(why);
    }
    (u != 0 && (!(1..=crate::state::SCALE_MAX).contains(&sc) || u < 0 || tk.piece_worth_checked().is_none())).then_some("a part, a leg out or a step says its leg's scale, 1 to 1,000,000,000, and cuts above nothing, its piece within 64 bits")
}

/// The least fee of a step on the 249 form (docs/DESIGN-LAYOUT-W3.md, 2.1 and 2.6): the measured cost of a step behind a
/// reserve, 0.0368 KAS (`KpfBiAnswerWithdrawBehind.FEE_MIN`, `KpfBiAnswerCloseBehind.FEE_MIN`).
pub const STEP_FEE_MIN_BEHIND: i64 = 3_680_000;

impl Either {
    /// Whether `KpfBiAnswerWithdrawBehind` fails on the end of a mark or a step (`kind` 2 or 3) whatever verdict it is
    /// given (review IR24-1), as `Bilateral::withdraw_end_fails` of the 183 form: `mark_end_script` gives no verdict. No
    /// verdict answers such an end; a row of its trace is wrong, and `wrong_point_band` names it. Of a trace whose last
    /// row does not carry the position's root no number of it is read (review IR25-1: the row is zeros, and the piece and
    /// the amount the side in the position pays are read only of a trace found right so far), so that such an end is
    /// answered WRONG.
    pub fn mark_end_fails(&self, kind: i64, tk: &PosWithdraw, stater_key: &[u8; 32], held: i64) -> bool {
        self.mark_end_script(kind, tk, stater_key, None, held).is_none()
    }

    /// `KpfBiAnswerWithdrawBehind.answer` of point 0 of a mark (`kind` 2, a part and a leg out among them) or a step
    /// (`kind` 3 that names no leg and cuts one), of one leg or several, on this position as the statement binds it
    /// (`self`, the stater's time written), holding `held`, stated by `stater_key`: what the script computes and checks,
    /// line by line in its order, on `said` as the statement shows it (review IR26-1). `None` where the script fails
    /// whatever verdict it is given (a sum, a difference, a product or a quotient past 64 bits, a division by nothing, a
    /// slice beyond `said`, a `require` not met); else its verdict (`ok`). `outs`: the outputs the statement shows; `None`
    /// compares none (the twin, `mark_end_fails`), the outputs' arithmetic made all the same, as the script makes it
    /// before it hashes them. The time a step writes is the statement's, read from the stater's place
    /// (`Bilateral::stated_t0`).
    fn mark_end_script(&self, kind: i64, tk: &PosWithdraw, stater_key: &[u8; 32], outs: Option<&Outs>, held: i64) -> Option<bool> {
        use crate::bilateral::engine::{add, div, last_entry, mul, rate_down, rate_up, rem, scaled_up, split, sub, worth};
        let x = &self.x;
        let mv = self.moving();
        let tb = x.terms();
        let root = x.legs_root();
        let said = tk.said();
        let z32 = [0u8; 32];
        // (The position: its count of legs, less its marks, says whether its fixed part carries the mark of several.)
        let nl = at8(&mv, 157)? % 1000;
        let tg = if nl < 2 { vec![] } else { i9(LEGS_TAG) };
        // (What is stated; the kind, a mark or a step.)
        if said.len() < 116 {
            return None;
        }
        let mut side = at8(&said, 0)?;
        let amount = at8(&said, 8)?;
        if kind != KIND_POSITION_WITHDRAW && kind != KIND_POSITION_LIQUIDATE {
            return None;
        }
        if kind == KIND_POSITION_LIQUIDATE && (at8(&said, 16)? != 0 || at8(&said, 108)? == 0) {
            return None;
        }
        // (The trace: a row a leg; the last row read only where its chain is the root, zeros otherwise.)
        let mut ok = true;
        let mut n = ((said.len() - 116) / 112) as i64;
        if said.len() as i64 != 116 + 112 * n || n < 1 || nl != n {
            ok = false;
            n = 1;
        }
        let zero = [0u8; 112];
        let row: Vec<u8> = {
            let ext = [&said[..], &zero[..]].concat();
            let s = (4 + 112 * n) as usize;
            let last = &ext[s..s + 112];
            if last[48..80] == root { last.to_vec() } else { zero.to_vec() }
        };
        let rd = |at: usize| crate::state::int8(&row[at..at + 8]);
        if row[48..80] != root {
            ok = false;
        }
        if rd(16) < 0 || rd(24) < 0 {
            ok = false;
        }
        let mut ko = at8(&said, 16)?;
        if ko < 0 || ko > n || (ko > 0 && n < 2) {
            ok = false;
            ko = 0;
        }
        if side != SIDE_A && side != SIDE_B {
            ok = false;
            side = SIDE_B;
        }
        // (The sides: q behind, p in the position, or both behind, q the side said.)
        let sid_at = |s: i64| &mv[(151 + 33 * s) as usize..(183 + 33 * s) as usize];
        let key_at = |s: i64| &mv[(33 * s - 32) as usize..(33 * s) as usize];
        let mut q = if mv[184..216] == z32 { SIDE_B } else { SIDE_A };
        let mut p = 3 - q;
        let mut both = 0;
        if sid_at(p) != z32 {
            both = 1;
            q = side;
            p = 3 - side;
        }
        if sid_at(q) == z32 {
            ok = false;
        }
        if held < add(add(add(at8(&mv, 67)?, at8(&mv, 76)?)?, BEHIND_LEAST)?, mul(BEHIND_LEAST, both)?)? {
            ok = false;
        }
        // (A part, or a leg out: the piece read only of a trace found right so far.)
        let mut u = mul(at8(&said, 108)?, ok as i64)?;
        if ko > 0 && u < 0 {
            u = sub(0, u)?;
        }
        if ko > 0 && u == 0 {
            ok = false;
        }
        let (mut ca, mut cb) = (at8(&mv, 121)?, at8(&mv, 130)?);
        let (mut wu, mut wv, mut nk, mut mk) = (0, 0, 1, 1);
        if u != 0 {
            let kc = add(mul(at8(&said, 100)?, sub(1, div(add(ko, 5)?, 6)?)?)?, ko)?;
            if kc < 1 {
                return None;
            }
            let xp = at8(&said, add(4, mul(112, kc)?)?)?;
            let sc = at8(&said, 91)?;
            wu = worth(u, xp, sc)?;
            wv = worth(sub(u, 1)?, xp, sc)?;
            (nk, mk) = split(rd(16), wu)?;
            ca = scaled_up(ca, nk, mk)?;
            cb = scaled_up(cb, nk, mk)?;
        }
        // (The stater: the side's key, or another's through the side's ticket, of a part alone.)
        let mut ticket = false;
        if key_at(side) != stater_key {
            ticket = true;
            if u == 0 {
                ok = false;
            }
        }
        // (The gain, and what the position pays of the amount: read only of a trace found right so far.)
        let g = rd(8);
        let gp = if p == SIDE_B { sub(0, g)? } else { g };
        let moved = if both == 1 { 0 } else { gp };
        let mut mp = add(at8(&mv, 58 + 9 * p)?, moved)?;
        let due = mp;
        let pa = mul(amount, ok as i64)?;
        if side == p {
            mp = sub(mp, pa)?;
        } else if sub(held, pa)? < add(add(add(at8(&mv, 67)?, at8(&mv, 76)?)?, BEHIND_LEAST)?, mul(BEHIND_LEAST, both)?)? {
            ok = false;
        }
        if mp < 0 {
            ok = false;
        }
        let mut f = 0;
        if u != 0 {
            let d = sub(side, p)?;
            f = mul(mul(sub(sub(mp, mul(div(mp, nk)?, mk)?)?, div(sub(add(mul(rem(mp, nk)?, mk)?, nk)?, 1)?, nk)?)?, d)?, d)?;
            if f < PAY_MIN {
                f = 0;
            }
        }
        // (The amount: nothing, or a payment; a side behind's its ticket's fee alone; nothing stated by a side that won
        // the least gain at least, but of a part.)
        let mut mine = gp;
        if side == q {
            mine = sub(0, gp)?;
            if amount != 0 && !ticket {
                ok = false;
            }
        }
        if amount != 0 && amount < PAY_MIN && kind == KIND_POSITION_WITHDRAW {
            ok = false;
        }
        let wk_row = rd(16).max(rd(24));
        if amount == 0 && u == 0 {
            let mut least = rate_up(wk_row, at8(&tb, 19)?)?;
            if least < SETTLE_LEAST {
                least = SETTLE_LEAST;
            }
            if mine < least {
                ok = false;
            }
        }
        // (The floors, and the rule of a step.)
        {
            let (ws, es) = (rd((8 + 8 * p) as usize), rd((24 + 8 * p) as usize));
            let (mmr, gt) = (at8(&tb, 10)?, at8(&tb, 19)?);
            let mut rate = sub(mmr, gt)?;
            if rate < 0 {
                rate = 0;
            }
            let lo = add(rate_up(ws, rate)?, es)?;
            if kind == KIND_POSITION_LIQUIDATE {
                if both == 1 || side != p {
                    ok = false;
                }
                if key_at(q) != stater_key {
                    ok = false;
                }
                if due >= lo {
                    ok = false;
                }
                rate = add(mmr, gt)?;
                let liq = at8(&tb, 28)?;
                let wk = rate_down(wk_row, liq)?;
                let f1 = rate_down(wu, liq)?.max(STEP_FEE_MIN_BEHIND).min(wk);
                let f0 = rate_down(wv, liq)?.max(STEP_FEE_MIN_BEHIND).min(wk);
                let (w1, w0) = (sub(ws, wu)?, sub(ws, wv)?);
                if amount != f1 {
                    ok = false;
                }
                if sub(due, f1)? < add(rate_up(w1, rate)?, es)? {
                    ok = false;
                }
                if sub(due, f0)? >= add(rate_up(w0, rate)?, es)? {
                    ok = false;
                }
            } else if side == p {
                if due < lo {
                    ok = false;
                }
                rate = add(mmr, gt)?;
                let mut floor = add(rate_up(sub(ws, wu)?, rate)?, es)?;
                let ask = if p == SIDE_B { ca } else { cb };
                if ask > floor {
                    floor = ask;
                }
                if floor > due {
                    floor = due;
                }
                if sub(due, amount)? < floor {
                    ok = false;
                }
            } else if both == 0 && mp < lo {
                ok = false;
            }
        }
        // (The outputs: the position as it goes on, flag 3, and of a part of the side behind its payment.)
        if ok {
            let na = sub(nl, div(add(ko, 5)?, 6)?)?;
            let count = sub(add(at8(&mv, 157)?, na)?, nl)?;
            let mut tail = [&mv[138..157], &sm8(count)[..], &mv[165..249]].concat();
            if kind == KIND_POSITION_LIQUIDATE {
                let t7 = add(add(add(x.stated_t0(q), at8(&mv, 94)?)?, at8(&mv, 103)?)?, 1)?;
                let at = (157 + 9 * q) as usize;
                tail = [&mv[138..at], &sm8(sub(add(t7, 1)?, rem(t7, 2)?)?)[..], &mv[at + 8..249]].concat();
            }
            let tl = mul(9, div(add(na, 4)?, 6)?)?;
            if tl < 0 || tl as usize > tg.len() {
                return None;
            }
            let fixed = blake2b(&[&tb[..], &[0x20], &row[80..112], &tg[..tl as usize]].concat());
            let pos = blake2b(&[&p33(&fixed)[..], &mv[..(58 + 9 * p) as usize], &sm8(sub(mp, f)?), &mv[(66 + 9 * p) as usize..121], &sm8(ca), &[0x08], &sm8(cb), &tail].concat());
            let value = sub(sub(add(held, moved)?, pa)?, f)?;
            last_entry(f)?;
            let el = mul(41, div(add(f, f)?, add(f, 1)?)?)? as usize;
            let entry = [&[0x01][..], key_at(p), &sm8(f)].concat();
            let due2 = [&[0x03][..], &pos[..], &sm8(value), &entry[..el]].concat();
            if outs.is_some_and(|o| blake2b(&due2) != o.hash()) {
                ok = false;
            }
        }
        Some(ok)
    }

    /// Whether `KpfBiAnswerCloseBehind` (one leg) or `KpfBiAnswerCloseLegsBehind` (several) fails on the end of a
    /// liquidation or a close (`kind` 3 or 4) whatever verdict it is given, as `mark_end_fails` of a mark:
    /// `close_end_script` gives no verdict. Of a trace whose last row does not carry the position's root no number of it
    /// is read (review IR25-1: the row is zeros, and the deepest step of several, the units and the scale of one, only of
    /// a trace found right so far, review IR25-3), so that such an end is answered WRONG.
    pub fn close_end_fails(&self, kind: i64, tk: &PosWithdraw, stater_key: &[u8; 32], outs: &Outs, held: i64) -> bool {
        self.close_end_script(kind, tk, stater_key, outs, held).is_none()
    }

    /// `KpfBiAnswerCloseBehind.answer` (one leg) or `KpfBiAnswerCloseLegsBehind.answer` (several, shown the position's
    /// legs where it is a liquidation of four at the most, as `either_build::close_legs_behind_shown` shows them) of
    /// point 0 of a liquidation or a close (`kind` 3 or 4) on this position as the statement binds it, holding `held`,
    /// stated by `stater_key`, its outputs `outs` shown: what the script computes and checks, line by line in its order,
    /// on `said` as the statement shows it (review IR26-1). `None` where the script fails whatever verdict it is given;
    /// else its verdict. Of one leg, the whole's refusal is of the units and the scale said (108..116 and 91..99) under
    /// `v` times `ok`, as the script reads them, not of the leg's own. Of several, the count is checked before the legs'
    /// deepest step is read (review IR26-4: a trace of more rows than legs read a row that is no leg's).
    fn close_end_script(&self, kind: i64, tk: &PosWithdraw, stater_key: &[u8; 32], outs: &Outs, held: i64) -> Option<bool> {
        use crate::bilateral::engine::{add, mul, rate_down, rate_up, sub, worth};
        let x = &self.x;
        let several = x.legs.len() >= 2;
        let mv = self.moving();
        let tb = x.terms();
        let root = x.legs_root();
        let said = tk.said();
        let ob = outs.bytes();
        let z32 = [0u8; 32];
        if said.len() < 116 {
            return None;
        }
        let mut side = at8(&said, 0)?;
        let amount = at8(&said, 8)?;
        let rows = &said[116..];
        // (A cut: a liquidation that says one is a step, which this script answers neither way; a close that does is
        // wrong.)
        let mut cuts = false;
        if at8(&said, 16)? == 0 && at8(&said, 108)? != 0 {
            if kind != KIND_POSITION_CLOSE {
                return None;
            }
            cuts = true;
        }
        if kind != KIND_POSITION_LIQUIDATE && kind != KIND_POSITION_CLOSE {
            return None;
        }
        // (The trace: the last row read only where its chain is the root, zeros otherwise; of one leg, one row.)
        let mut ok = !cuts;
        let zero = [0u8; 112];
        let n = (rows.len() / 112) as i64;
        let count = at8(&mv, 157)? % MARK;
        let row: &[u8] = if several {
            let s = 112 * (n.max(1) as usize - 1);
            if rows.len() as i64 == 112 * n && n >= 2 && rows[s + 48..s + 80] == root { &rows[s..s + 112] } else { &zero }
        } else if rows.len() == 112 && rows[48..80] == root {
            rows
        } else {
            &zero
        };
        let rd = |at: usize| crate::state::int8(&row[at..at + 8]);
        if row[48..80] != root {
            ok = false;
        }
        let (mut wd, mut two) = (0i64, true);
        if several {
            // (Review IR26-4: the count before the legs.)
            if count != n {
                ok = false;
            }
            // (The legs of a liquidation, of four at the most: the deepest step of each, read only of a trace found
            // right so far; `two` where two legs share a market.)
            if mul(kind, ok as i64)? == KIND_POSITION_LIQUIDATE && count <= 4 {
                two = false;
                let shown = x.legs.len() <= crate::either_legs::MARK_LEGS_MAX;
                let mut h = z32;
                let mut seen: Vec<Vec<u8>> = vec![];
                for i in 0..4usize {
                    if !shown || i >= x.legs.len() {
                        continue;
                    }
                    let l1 = x.leg_bytes_at(i);
                    h = blake2b(&[&h[..], &l1].concat());
                    let mt = l1[..33].to_vec();
                    if seen.iter().rev().take(3).any(|m| *m == mt) {
                        two = true;
                    }
                    seen.push(mt);
                    if (i as i64) < n {
                        let w = worth(sub(at8(&l1, 85)?, 1)?, at8(rows, 112 * i as i64)?, at8(&l1, 67)?)?;
                        if w > wd {
                            wd = w;
                        }
                    }
                }
                if !shown || x.legs.len() > 4 || h != root {
                    return None;
                }
            }
        }
        if rd(16) < 0 || rd(24) < 0 {
            ok = false;
        }
        if !several && count != 1 {
            ok = false;
        }
        if at8(&said, 16)? != if several { 0 } else { 1 } {
            ok = false;
        }
        if side != SIDE_A && side != SIDE_B {
            ok = false;
            side = SIDE_B;
        }
        let other = 3 - side;
        let key_at = |s: i64| &mv[(33 * s - 32) as usize..(33 * s) as usize];
        // (The switches, and what the position holds.)
        let ba = (mv[184..216] != z32) as i64;
        let bb = (mv[217..249] != z32) as i64;
        let bs = if side == SIDE_B { bb } else { ba };
        if held < add(add(at8(&mv, 67)?, at8(&mv, 76)?)?, mul(BEHIND_LEAST, ba + bb)?)? {
            ok = false;
        }
        // (The side's measure, and the fee.)
        let g = rd(8);
        let gs = if side == SIDE_B { sub(0, g)? } else { g };
        let m = at8(&mv, 58 + 9 * side)?;
        let mine = add(m, gs)?;
        let mut avail = m;
        if gs < 0 {
            avail = add(m, gs)?;
        }
        if avail < 0 {
            avail = 0;
        }
        let liq = at8(&tb, 28)?;
        let wk_row = rd(16).max(rd(24));
        let f0 = rate_down(wk_row, liq)?.min(avail);
        let mut fee = 0;
        // (The rule of the kind.)
        {
            let (ws, es) = (rd((8 + 8 * side) as usize), rd((24 + 8 * side) as usize));
            let (mmr, gt) = (at8(&tb, 10)?, at8(&tb, 19)?);
            let mut rate = sub(mmr, gt)?;
            if rate < 0 {
                rate = 0;
            }
            let lo = add(rate_up(ws, rate)?, es)?;
            rate = add(mmr, gt)?;
            let line = add(rate_up(ws, rate)?, es)?;
            if kind == KIND_POSITION_LIQUIDATE {
                if key_at(other) != stater_key {
                    ok = false;
                }
                if bs == 1 {
                    ok = false;
                }
                if mine >= lo {
                    ok = false;
                }
                fee = f0;
                // (The whole's refusal: of several the deepest step; of one the units and the scale said, read only of
                // a trace found right so far.)
                let w = if several {
                    let wk = rate_down(wk_row, liq)?;
                    (!two && wd > 0 && wk > STEP_FEE_MIN_BEHIND).then_some((wd, wk))
                } else {
                    let mut v = at8(&said, 108)?;
                    if v < 0 {
                        v = sub(0, v)?;
                    }
                    let v = mul(sub(v, 1)?, ok as i64)?;
                    let sc = at8(&said, 91)?;
                    let wk = rate_down(wk_row, liq)?;
                    if v >= 1 && sc > 0 && wk > STEP_FEE_MIN_BEHIND {
                        Some((worth(v, rd(0), sc)?, wk))
                    } else {
                        None
                    }
                };
                if let Some((w, wk)) = w {
                    let f1 = rate_down(w, liq)?.max(STEP_FEE_MIN_BEHIND).min(wk);
                    let w1 = sub(ws, w)?.max(0);
                    if sub(mine, f1)? >= add(rate_up(w1, rate)?, es)? {
                        ok = false;
                    }
                }
            } else if bs == 0 && mine < line {
                fee = f0;
                if key_at(side) != stater_key {
                    ok = false;
                }
            }
        }
        if amount != fee {
            ok = false;
        }
        // (The outputs: the note first, then the due of the side in the position, then an exit's fee.)
        if ok {
            let note = |q: i64, payee: &[u8], key: &[u8], asked: i64| blake2b(&[&i9(NOTE_TAG)[..], &mv[(150 + 33 * q) as usize..(183 + 33 * q) as usize], &i9(NOTE_BEHIND), &p33(&root), &i9(q), payee, key, &i9(asked)].concat());
            let mut xf = 0;
            let mut due2;
            if ba + bb == 2 {
                let (mut q, mut asked) = (SIDE_B, g);
                if g < 0 {
                    q = SIDE_A;
                    asked = sub(0, g)?;
                }
                if kind == KIND_POSITION_CLOSE && ob.len() == 82 {
                    xf = at8(&ob, 74)?;
                }
                let h = note(q, &mv[(249 - 33 * q) as usize..(282 - 33 * q) as usize], &mv[(66 - 33 * q) as usize..(99 - 33 * q) as usize], asked);
                due2 = [&[0x00][..], &h[..], &sm8(2 * BEHIND_LEAST)].concat();
            } else {
                let p = if ba == 1 { SIDE_B } else { SIDE_A };
                let q = 3 - p;
                let mp = at8(&mv, 58 + 9 * p)?;
                let gp = if p == SIDE_B { sub(0, g)? } else { g };
                let asked = if gp > 0 { gp } else { 0 };
                let mut c = if gp < 0 { sub(0, gp)? } else { 0 };
                if c > mp {
                    c = mp;
                }
                c = add(c, fee)?;
                let mut due = sub(mp, c)?;
                if due < PAY_MIN {
                    c = add(c, due)?;
                    due = 0;
                }
                let ne: usize = if due >= PAY_MIN { 82 } else { 41 };
                if kind == KIND_POSITION_CLOSE && ob.len() == ne + 41 {
                    xf = at8(&ob, ne as i64 + 33)?;
                    if side == p {
                        due = sub(due, xf)?;
                        if due < PAY_MIN {
                            ok = false;
                        }
                    }
                }
                let h = note(q, &p33(&z32), &mv[(33 * p - 33) as usize..(33 * p) as usize], asked);
                due2 = [&[0x00][..], &h[..], &sm8(add(BEHIND_LEAST, c)?)].concat();
                if due >= PAY_MIN {
                    due2.extend([&[0x01][..], key_at(p), &sm8(due)].concat());
                }
            }
            if xf > 0 {
                due2.extend([&[0x01][..], &stater_key[..], &sm8(xf)].concat());
                if xf < PAY_MIN {
                    ok = false;
                }
                if bs == 1 && sub(held, xf)? < add(add(at8(&mv, 67)?, at8(&mv, 76)?)?, mul(BEHIND_LEAST, ba + bb)?)? {
                    ok = false;
                }
            }
            if ob != due2 {
                ok = false;
            }
        }
        Some(ok)
    }
}

impl Either {
    /// Whether a side in the position, due `due` (its margin and its whole gain), stands at its floor on what stays
    /// after a step whose piece is `w` and its fee, by the row `row` (`KpfBiAnswerWithdrawBehind`): the maintenance and
    /// the tolerance of its notional less the piece, rounded up, with what it keeps whole. Of the tool's own trace (the
    /// verdict of an end is `mark_end_script`'s and `close_end_script`'s): by the engine's arithmetic, not where a number
    /// passes 64 bits (review IR26-1: no panic on any row).
    pub(crate) fn step_restores(&self, p: i64, due: i64, row: &Row, w: i64) -> bool {
        use crate::bilateral::engine::{add, rate_down, rate_up, sub};
        let (ws, es) = row.asked(p);
        let t = &self.x.t;
        let made = || -> Option<bool> {
            let wk = rate_down(row.wa.max(row.wb), t.liq_fee_bps)?;
            let f = rate_down(w, t.liq_fee_bps)?.max(STEP_FEE_MIN_BEHIND).min(wk);
            Some(sub(due, f)? >= add(rate_up(sub(ws, w)?.max(0), add(t.mmr_bps, t.g_bps)?)?, es)?)
        };
        made().unwrap_or(false)
    }

    /// The least step of `side`, in the position with the other side behind, at the trace `rows` (one row, cutting
    /// nothing; docs/DESIGN-LAYOUT-W3.md, 2.1): `None` where it is not below its line or no cut restores.
    pub fn least_step(&self, side: i64, rows: &[Row]) -> Option<i64> {
        let (p, _) = self.mark_sides()?;
        let (row, l) = (rows.first()?, self.x.legs.first()?);
        if p != side || rows.len() != 1 || self.x.legs.len() != 1 {
            return None;
        }
        let due = self.margin_of(p) + if p == SIDE_A { row.gain } else { -row.gain };
        if due >= self.mark_line(p, row) {
            return None;
        }
        least_of(l.size, &|u| self.step_restores(p, due, row, worth(u, row.a, l.scale)))
    }

    /// Whether `KpfBiAnswerCloseBehind` refuses a whole liquidation of `side` by these rows (docs/DESIGN-LAYOUT-W3.md,
    /// 2.1): the whole's fee is above `STEP_FEE_MIN_BEHIND` and a step of n - 1 of the leg's n units leaves the side at its
    /// floor on what stays. Of several legs, `KpfBiAnswerCloseLegsBehind`'s (`legs_whole_refused`). The tool's, of its own
    /// trace and the leg's own units and scale (what an honest end says at 108..116 and 91..99); the verdict of a stated
    /// end reads the units and the scale said, as the script does (`close_end_script`, review IR26-1).
    pub fn whole_refused(&self, side: i64, rows: &[Row]) -> bool {
        if self.x.legs.len() >= 2 {
            return self.legs_whole_refused(side, rows);
        }
        let (Some(row), Some(l)) = (rows.first(), self.x.legs.first()) else { return false };
        if rows.len() != 1 || l.size < 2 || rate_down(row.wa.max(row.wb), self.x.t.liq_fee_bps) <= STEP_FEE_MIN_BEHIND {
            return false;
        }
        let Some(due) = self.margin_of(side).checked_add(if side == SIDE_A { row.gain } else { -row.gain }) else { return false };
        // (Review IR24-1: a price past 64 bits fails the script, and the answer is then of the row's point.)
        crate::bilateral::worth_checked(l.size - 1, row.a, l.scale).is_some_and(|w| self.step_restores(side, due, row, w))
    }

    /// What a step writes (`KpfBiStateBehind` of kind 3 with a cut): the mark of `side` (`mark_next_at`), its fee the
    /// amount, with the stater's time, the side behind's, at `step_time`.
    pub fn step_next_at(&self, side: i64, fee: i64, u: i64, rows: &[Row], held: i64, t0: i64) -> Option<Marked> {
        let mut m = self.mark_next_at(side, fee, u, rows, held, t0)?;
        let t = step_time(t0, self.x.t.late_daa, self.x.dispute_period);
        if m.behind == SIDE_A {
            m.next.x.a_cooldown = t;
        } else {
            m.next.x.b_cooldown = t;
        }
        Some(m)
    }

    /// `KpfBiStateBehind`'s refusals of a step (kind 3 that names no leg and cuts it; docs/DESIGN-LAYOUT-W3.md, 2):
    /// of the side in the position, one side behind, by the key of the side behind at its time; one leg, cut by 1 to
    /// n - 1; `ns` the side behind and `asked` the side's gain where it won; its one output the position after (flag 3).
    #[allow(clippy::too_many_arguments)]
    fn step_refusal(&self, t0: i64, tk: &PosWithdraw, outs: &Outs, ns: i64, asked: i64, stater_key: &[u8; 32], held: i64, shown: Option<&Reserve>) -> Option<&'static str> {
        if self.x.legs.len() >= 2 {
            return self.legs_step_refusal(t0, tk, outs, ns, asked, stater_key, held, shown);
        }
        if t0 < 0 || t0 >= LOCK_TIME_THRESHOLD || t0 % 100 != 0 {
            return Some("its time is of the price grid, below 500,000,000,000");
        }
        let side = tk.side;
        let Some((p, q)) = self.mark_sides() else { return Some("a step is of a position with one side behind (cells a and b): cell c has no liquidation") };
        if side != p {
            return Some("a side behind is never liquidated in the position");
        }
        if self.x.key_of(q) != Some(*stater_key) {
            return Some("a step is stated by the other side's key");
        }
        if self.x.time_of(q).is_some_and(|tm| t0 < tm) {
            return Some("before the stater's time");
        }
        if let Some(r) = shown {
            if r.sid != self.sid_of(ns) || r.dispute_period != 0 {
                return Some("a side's own statement shows no reserve but the one its note asks, of a bilateral registry");
            }
        }
        if self.x.legs.len() != 1 || tk.rows.len() != 1 || self.x.count % MARK != 1 || tk.cut_k() != 1 {
            return Some("a step of one leg behind a reserve cuts its leg 1 (several legs: KpfBiStateLegsBehind, docs/DESIGN-LAYOUT-W3.md \"STEP-LEGS\")");
        }
        if let Some(why) = self.part_refusal(tk.cut()).or_else(|| piece_said_refusal(tk)) {
            return Some(why);
        }
        if ns != q {
            return Some("the side behind is the one whose reserve a step moves");
        }
        let b = self.bound_by(KIND_POSITION_LIQUIDATE, side, t0, stater_key);
        let Some(m) = b.step_next_at(side, tk.amount, tk.cut(), &tk.rows, held, t0) else { return Some("no margin of a side in the position falls below nothing") };
        if asked != m.gain.max(0) {
            return Some("what a step asks of the reserve behind is the gain of the side in the position where it won, and nothing otherwise");
        }
        if *outs != b.mark_outs(&m, &tk.rows[0].h) {
            return Some("a step's one output is the position as it goes on (flag 3), computed from its last row");
        }
        None
    }

    /// `KpfBiAnswerWithdrawBehind` of a step (one leg or several): whether its end is right on this position as it binds
    /// it, holding `held` when stated (docs/DESIGN-LAYOUT-W3.md, 2.3): the script's own verdict, made as the script makes
    /// it (`mark_end_script`, review IR26-1), wrong where it gives none.
    pub fn step_end_right(&self, tk: &PosWithdraw, stater_key: &[u8; 32], outs: &Outs, held: i64) -> bool {
        self.mark_end_script(KIND_POSITION_LIQUIDATE, tk, stater_key, Some(outs), held) == Some(true)
    }

    /// A step (docs/DESIGN-LAYOUT-W3.md, 2): the liquidation of `side`, in the position, at the price `a` of `t0` by the
    /// key of the side behind, cutting the leg by the least that leaves it at its floor on what stays after the fee
    /// (`least_step`); the fee its amount, paid to the stater at the apply with its bond. Refused where the side is not
    /// below its line, no cut restores, or `KpfBiStateBehind` or its end refuses it.
    pub fn stepped_by(&self, side: i64, a: i64, t0: i64, held: i64, shown: Option<&Reserve>) -> Result<(Statement, PosWithdraw, Marked)> {
        let rows = self.x.trace_without_at(&[a], 0, t0);
        let u = self.least_step(side, &rows).ok_or_else(|| Error::Invalid("the side is not below its line in the position with the other side behind, or no cut of its leg leaves it at its floor on what stays: no step".into()))?;
        let (st, tk, m) = self.step_stated(side, u, a, t0, held, shown)?;
        if !self.bound_by(KIND_POSITION_LIQUIDATE, side, t0, &st.stater_key).step_end_right(&tk, &st.stater_key, &st.outs, held) {
            return no("its end would be answered wrong at the price it states");
        }
        Ok((st, tk, m))
    }

    /// The step of `side` cutting `u` at the price `a` of `t0` as `KpfBiStateBehind` takes it, its amount the fee of
    /// that cut: not held to its end (a test states the least and the cuts beside it).
    pub fn step_stated(&self, side: i64, u: i64, a: i64, t0: i64, held: i64, shown: Option<&Reserve>) -> Result<(Statement, PosWithdraw, Marked)> {
        self.check()?;
        if let Some(why) = self.part_refusal(u) {
            return no(why);
        }
        let (_, q) = self.mark_sides().ok_or_else(|| Error::Invalid("a step is of a position with one side behind".into()))?;
        let stater_key = self.x.key_of(q).ok_or_else(|| Error::Invalid("the side behind's key".into()))?;
        let l = self.x.legs[0];
        let rows = self.x.trace_cut_at(&[a], t0, 1, u);
        let fee = step_fee(worth(u, rows[0].a, l.scale), rows[0].wa.max(rows[0].wb), self.x.t.liq_fee_bps, STEP_FEE_MIN_BEHIND);
        let tk = PosWithdraw::of_cut(side, fee, rows, 1, l.scale, u);
        let b = self.bound_by(KIND_POSITION_LIQUIDATE, side, t0, &stater_key);
        let m = b.step_next_at(side, fee, u, &tk.rows, held, t0).ok_or_else(|| Error::Invalid("the step leaves the side's margin below nothing".into()))?;
        let outs = b.mark_outs(&m, &tk.rows[0].h);
        let asked = m.gain.max(0);
        if let Some(why) = self.state_refusal(KIND_POSITION_LIQUIDATE, t0, &tk, &outs, q, asked, &stater_key, held, shown) {
            return no(format!("KpfBiStateBehind refuses it: {why}"));
        }
        let rh = shown.filter(|r| r.sid == self.sid_of(q)).map(|r| r.held);
        let bond = self.bond_of_end_shown(KIND_POSITION_LIQUIDATE, side, q, asked, &stater_key, rh);
        if bond == i64::MAX {
            return no("its bond is beyond what is counted");
        }
        Ok((Statement { position: b.hash(), dispute_period: self.x.dispute_period, max_delay: self.x.t.late_daa, kind: KIND_POSITION_LIQUIDATE, t0, arg: tk.arg(), outs, bond, stater_key, held }, tk, m))
    }

    /// What the other side's tool states on `side` at the price `a` of `t0` (docs/DESIGN-LAYOUT-W3.md, 2.1): the least
    /// step where one restores, else the whole. `Ok(None)` where the side is not below its line.
    pub fn liq_or_step(&self, side: i64, a: i64, t0: i64, held: i64, shown: Option<&Reserve>) -> Result<Option<(Statement, PosWithdraw, Option<EitherEnd>)>> {
        let rows = self.x.trace_without_at(&[a], 0, t0);
        let below = self.mark_sides().is_some_and(|(p, _)| p == side) && rows.first().is_some_and(|r| self.margin_of(side) + if side == SIDE_A { r.gain } else { -r.gain } < self.mark_line(side, r));
        if !below {
            return Ok(None);
        }
        if self.least_step(side, &rows).is_some() {
            if let Ok((st, tk, _)) = self.stepped_by(side, a, t0, held, shown) {
                return Ok(Some((st, tk, None)));
            }
        }
        let (st, tk, e) = match shown {
            Some(r) => self.ends_by_shown(KIND_POSITION_LIQUIDATE, side, &[a], t0, held, r)?,
            None => self.ends_by(KIND_POSITION_LIQUIDATE, side, &[a], t0, held)?,
        };
        Ok(Some((st, tk, Some(e))))
    }
}

/// The first DAA a mark of `st`, whose object landed at `landed`, may be applied at (`KpfBiApplyWithdrawBehind`'s
/// `stood`, read from the lock time): its landing and a dispute period, or its landing where it landed late and does
/// not stand again (`Statement::applies_from`, decision 201 of docs/DESIGN-STAKE-CAP.md).
pub fn mark_first(st: &Statement, landed: i64) -> i64 {
    st.applies_from(landed)
}

/// The position a mark gives back: as the statement binds it (`bound`), its stater's time written again as `t0`, the
/// max delay, a dispute period and one more, made odd (review IR11-3: the first time the statement could surely have
/// been applied), so that the side closes at the next grid time.
pub fn mark_given_back(bound: &Either, side: i64, t0: i64) -> Either {
    mark_given_back_at(bound, Some(side), t0)
}

/// `mark_given_back` where the statement wrote its stater's time (`KpfBiApplyWithdrawBehind`'s give-back,
/// docs/DESIGN-LAYOUT-W3.md 2.3 and 4.3): at the side whose key is `stater_key` and whose time is the statement's (t0 and
/// twice the longest a statement lives, and one), B's where both are; none for a stranger's statement, whose position is
/// given back as it was bound.
pub fn mark_given_back_by(bound: &Either, stater_key: &[u8; 32], t0: i64) -> Either {
    let tw = bound.x.next_time(t0);
    let at = |s: i64| bound.x.key_of(s) == Some(*stater_key) && bound.x.time_of(s) == tw;
    let side = if at(SIDE_B) { Some(SIDE_B) } else if at(SIDE_A) { Some(SIDE_A) } else { None };
    mark_given_back_at(bound, side, t0)
}

fn mark_given_back_at(bound: &Either, side: Option<i64>, t0: i64) -> Either {
    let Some(side) = side else { return bound.clone() };
    let mut w = t0 + bound.x.t.late_daa + bound.x.dispute_period + 1;
    if w % 2 == 0 {
        w += 1;
    }
    let mut e = bound.clone();
    if side == SIDE_A {
        e.x.a_cooldown = w;
    } else {
        e.x.b_cooldown = w;
    }
    e
}

/// The mark's test and what it writes to the reserve `rs` behind side `q` of the leg `l` (its row `r`), the row stating
/// the price `e2`, A's gain `ga` and the second chain `h` (`KpfBiApplyWithdrawBehind.apply`'s arithmetic): the reserve
/// after and its side's gain where whole, the reason where the position is given back. The reserve's held and basis
/// move by its side's gain, so that its equity is the same at every price; the row's entries by the leg's, not below
/// nothing; its floors to the leg's new entry (out rounded down, in up). A reserve that pays holds, after it and with
/// every floor kept, what it owes and free the same move for every other row it keeps, of either side, and for the rest
/// of the leg's own row on the leg's side (review IR11-2).
pub fn mark_test(rs: &Reserve, q: i64, l: &XLeg, r: usize, e2: i64, ga: i64, h: &[u8; 32]) -> std::result::Result<(Reserve, i64), &'static str> {
    mark_test_fee(rs, q, l, None, 0, r, e2, ga, h)
}

/// The move a mark asks of the reserve's other rows (`KpfBiApplyWithdrawBehind.apply`, `pg`; review IR15-1), `gp` its
/// side's gain by the price and `gq` its whole gain, the fee among it: its loss by the price (`-gp`); and, where its
/// whole loss (`-gq`) passes the leg's floor (`c5`, the floor's rate of the entry rounded down, and `bd`, thirty days of
/// the fee: what a close of the leg is paid at once, called or not), that whole loss less the lesser of `bd` and `c5`
/// where it is the larger. Within the floor a close is paid the loss at once whatever the reserve holds, so the fee asks
/// nothing of the other rows. Beyond it a close is paid the loss whole only where the reserve passes the test of its own
/// move, the whole loss the move and the floor's part of the other rows a credit
/// (`own_move_calls_legs`): with this move the mark's test is the stricter of the two, so a mark pays no more, and no
/// sooner, than a close of the leg at the same time and price.
pub fn mark_move(gp: i64, gq: i64, c5: i64, bd: i64) -> i64 {
    let mut pg = gp.saturating_neg();
    let loss = gq.saturating_neg();
    if loss > c5.saturating_add(bd) {
        pg = pg.max(loss - c5).max(loss - bd);
    }
    pg
}

/// `mark_test` of a leg with the holding fee `f` (none: `mark_test`) marked at `t0` (docs/DESIGN-MARK-LIVE.md 3.8,
/// "As built, step 2: fee legs"): A's gain is the leg's by the price and its fee to `t0` (`HoldingFee::a_gain`), the
/// row's second chain the leg at its new entry with its clock moved by the whole ticks counted. The reserve's held moves
/// by its side's whole gain, its basis by its gain by the price alone (its entries and its floors as `mark_test`'s, the
/// fee's bound kept), so that its equity moves by the fee alone. The test of the other rows asks the same price move of
/// them, where the reserve pays: a fee is no move of the other rows while the reserve's whole loss is within the leg's
/// floor, which a close of the leg is paid at once; beyond it the move is its whole loss less the lesser of the fee's
/// bound and the floor's part of the entry, where that is the larger (`mark_move`, review IR15-1). What it returns is the
/// reserve after and its side's whole gain.
#[allow(clippy::too_many_arguments)]
pub fn mark_test_fee(rs: &Reserve, q: i64, l: &XLeg, f: Option<&HoldingFee>, t0: i64, r: usize, e2: i64, ga: i64, h: &[u8; 32]) -> std::result::Result<(Reserve, i64), &'static str> {
    mark_test_cut(rs, q, l, f, t0, r, e2, ga, h, 0)
}

/// The piece of a part of `u` units of the leg `l` (its holding fee `f`) marked at `e2`: `u` units entered at `e2`, as
/// it leaves every reserve behind (docs/DESIGN-PORTS-LIVE.md, "As built, parts on the 249 form (P2)").
pub fn part_piece(l: &XLeg, e2: i64, u: i64) -> XLeg {
    XLeg { size: u, entry: e2, ..*l }
}

/// A reserve behind side `s` after the piece of a part leaves it (`KpfBiApplyWithdrawBehind` and
/// `KpfResSettleBilateral`): `leave_fee` of the piece at the new entry (the row's units and gross less it, its entries
/// less its notional rounded down, the basis less its notional, a long's rounded down and a short's up, and its fee's
/// bound where `s` pays the fee), and its floor (`floor_out`, rounded down) off the floors `fl`, not below nothing.
/// The reserve with `fl` as it is where `u` is nothing.
fn piece_out(rs: &Reserve, s: i64, l: &XLeg, f: Option<&HoldingFee>, e2: i64, u: i64, fl: i64) -> std::result::Result<(Reserve, i64), &'static str> {
    if u == 0 {
        return Ok((*rs, fl));
    }
    let piece = part_piece(l, e2, u);
    let out = floor_out(&rs.t, s, &piece, f).ok_or("the piece's floor is beyond what is counted")?;
    let (after, _) = leave_fee(rs, s, &piece, f).map_err(|_| "the piece is not in the reserve's row")?;
    Ok((after, (fl - out).max(0)))
}

/// `mark_test_fee` of a part of `u` units (0: none; docs/DESIGN-PORTS-LIVE.md, "As built, parts on the 249 form (P2)"):
/// the mark's test with the leg's floor at `n - u` units (the piece's floor out of the floors before the free coins
/// are counted), and the piece out of the reserve after it (`piece_out`). A cut of the leg's size or more is none, as
/// `KpfBiApplyWithdrawBehind` reads it (`KpfBiStateBehind` states 1 to n - 1).
#[allow(clippy::too_many_arguments)]
pub fn mark_test_cut(rs: &Reserve, q: i64, l: &XLeg, f: Option<&HoldingFee>, t0: i64, r: usize, e2: i64, ga: i64, h: &[u8; 32], u: i64) -> std::result::Result<(Reserve, i64), &'static str> {
    let chain_u = u;
    let u = if u >= l.size || u < 0 { 0 } else { u };
    if r >= RESERVE_ROWS || rs.rows[r].head() != RowHead::of(l) {
        return Err("the leg is not in the reserve's row shown");
    }
    let (we, wp) = (worth(l.size, l.entry, l.scale), worth(l.size, e2, l.scale));
    let mut ga_price = wp - we;
    if l.dir != LONG {
        ga_price = -ga_price;
    }
    let (ga_fee, next) = match f {
        Some(f) => (f.a_gain(l, t0), fee_leg_bytes(&XLeg { entry: e2, size: l.size - chain_u, ..*l }, Some(&f.paid_to(l, t0).1))),
        None => (0, leg_bytes(&XLeg { entry: e2, size: l.size - chain_u, ..*l })),
    };
    let (gp, gq) = if q == SIDE_A { (ga_price, ga_price + ga_fee) } else { (-ga_price, -(ga_price + ga_fee)) };
    if e2 <= 0 || ga != ga_price + ga_fee || *h != blake2b(&[&[0u8; 32][..], &next].concat()) {
        return Err("the row does not state the leg's move at its price, its fee to the mark's time, and the leg at its new entry and clock");
    }
    if rs.called != 0 {
        return Err("the reserve is called: a mark is given back, and the side closes");
    }
    let fb = floor_bps(&rs.t);
    let down = (we / BPS) * fb + ((we % BPS) * fb) / BPS;
    let up = (wp / BPS) * fb + ((wp % BPS) * fb + BPS - 1) / BPS;
    let fl = (rs.floors() - down).max(0) + up;
    // (A part: the piece's floor leaves the floors before the free coins are counted; the test asks the rest as a mark.)
    let fl = if u != 0 { (fl - floor_out(&rs.t, q, &part_piece(l, e2, u), f).ok_or("the piece's floor is beyond what is counted")?).max(0) } else { fl };
    let free = rs.held + gq - rs.owed - fl;
    if free < 0 {
        return Err("the reserve would not hold what it owes and its floors, the leg's at its new entry: a mark never takes a floor");
    }
    // (Review IR15-1: the move asked of the other rows is the reserve's loss by the price, or, where its whole loss
    // passes the leg's floor (what a close of the leg is paid at once, called or not), that loss less the lesser of the
    // fee's bound and the floor's part of the entry where that is the larger: `mark_move`.)
    let pg = mark_move(gp, gq, down, f.map_or(0, |f| f.day(l).saturating_mul(FEE_HELD_DAYS)));
    if gq < 0 && pg > 0 {
        let u = units_as(q, l);
        let mut x: i64 = 0;
        for (i, row) in rs.rows.iter().enumerate().take(RESERVE_ROWS) {
            let (mut g2, mut a2, mut e3) = (row.gross, row.net, row.entered);
            if i == r {
                g2 -= l.size;
                a2 -= u;
                e3 = (e3 - we).max(0);
                if (a2 > 0) != (u > 0) {
                    a2 = 0;
                }
            }
            if g2 > 0 && a2 != 0 {
                x = x.saturating_add(net_part(e3, a2.abs(), g2).unwrap_or(i64::MAX));
            }
        }
        let k = (we + 1).max(x) / 3_000_000_000 + 1;
        let (a3, s3) = (x / k, we / k + 1);
        if a3 > 0 && (pg / s3 > free / a3 || (pg / s3).saturating_mul(a3).saturating_add(((pg % s3) * a3) / s3) > free) {
            return Err("the reserve would not hold free the same move for every other row it keeps, of either side (docs/DESIGN-MARK-LIVE.md, 3.5; review IR11-2): a mark pays from free coins only, and the side closes");
        }
    }
    let mut s = *rs;
    let ent = s.rows[r].entered + wp - we;
    s.rows[r].entered = ent.max(0);
    s.held += gq;
    s.basis += gp;
    // (The floors already hold the piece's out: `piece_out` writes the rest.)
    let (s, _) = piece_out(&s, q, l, f, e2, u, 0)?;
    Ok((s.with_floors(fl), gq))
}

/// `KpfBiApplyWithdrawBehind.apply` of the mark `st` (its trace `tk`) on `bound`, the position as it binds it, with the
/// reserve `rs` behind the side behind: applied where `mark_test` passes, the position given back otherwise.
pub fn mark_applied(bound: &Either, tk: &PosWithdraw, st: &Statement, rs: &Reserve) -> Result<MarkApplied> {
    let (_, q) = bound.mark_sides().ok_or_else(|| Error::Invalid("a mark of step 1 has one side behind".into()))?;
    let step = is_step(st.kind, tk);
    if (st.kind != KIND_POSITION_WITHDRAW && !step) || !st.outs.is_mark() || bound.hash() != st.position || tk.arg() != st.arg || tk.rows.len() != 1 || bound.x.legs.len() != 1 {
        return no("the statement is not a mark or a step of one leg on this position (as it binds it)");
    }
    if rs.sid != bound.sid_of(q) || rs.dispute_period != 0 {
        return no("the reserve shown is not the one behind the side behind, of a bilateral registry");
    }
    let l = bound.x.legs[0];
    let r = rs.rows.iter().take(RESERVE_ROWS).position(|x| x.head() == RowHead::of(&l)).ok_or_else(|| Error::Invalid("the leg is in no row of the reserve".into()))?;
    let row = tk.rows[0];
    match mark_test_cut(rs, q, &l, bound.x.fee_of(0).as_ref(), st.t0, r, row.a, row.gain, &row.h, tk.cut()) {
        Ok((after, gq)) => {
            let m = if step { bound.step_next_at(tk.side, tk.amount, tk.cut(), &tk.rows, st.held, st.t0) } else { bound.mark_next_at(tk.side, tk.amount, tk.cut(), &tk.rows, st.held, st.t0) }.ok_or_else(|| Error::Invalid("the mark's margins".into()))?;
            Ok(MarkApplied { whole: true, why: None, position: m.next, value: st.outs.list()[0].value, reserve: after, row: r, moved: gq, to_stater: tk.amount + st.bond })
        }
        Err(why) => Ok(MarkApplied { whole: false, why: Some(why), position: mark_given_back_by(bound, &st.stater_key, st.t0), value: st.held, reserve: *rs, row: r, moved: 0, to_stater: st.bond }),
    }
}

/// A's gain by a mark of the leg `l` (its holding fee `f`) at the price `e2` of `t0`, as `KpfBiApplyWithdrawBehind` and
/// `KpfResSettleBilateral` count it from the leg: by the price, and whole (its fee to `t0` among it).
pub fn mark_gain(l: &XLeg, f: Option<&HoldingFee>, t0: i64, e2: i64) -> (i64, i64) {
    let mut ga = worth(l.size, e2, l.scale) - worth(l.size, l.entry, l.scale);
    if l.dir != LONG {
        ga = -ga;
    }
    (ga, ga + f.map_or(0, |f| f.a_gain(l, t0)))
}

/// `KpfResSettleBilateral.settle`'s arithmetic, applied: the receiving reserve `ws` behind side `s` of the leg `l` (its
/// holding fee `f`, its row `r`), marked at the price `e2` of `t0`, after the mark, and its side's whole gain. Its
/// held moves by its whole gain, its basis by its gain by the price, its row's entries by the leg's (not below nothing),
/// its floors to the leg's new entry (out rounded down, in up; the fee's bound kept), as `mark_test_fee` writes a reserve
/// that is paid. Refused (the companion refuses the apply) where its gain is below nothing, it is called, or it would not
/// hold what it owes and its floors after it.
#[allow(clippy::too_many_arguments)]
pub fn mark_settle_fee(ws: &Reserve, s: i64, l: &XLeg, f: Option<&HoldingFee>, t0: i64, r: usize, e2: i64) -> std::result::Result<(Reserve, i64), &'static str> {
    mark_settle_cut(ws, s, l, f, t0, r, e2, 0)
}

/// `mark_settle_fee` of a part of `u` units (0: none): the piece's floor out of the floors before the receiving
/// reserve's floors are asked, and the piece out of it after (`piece_out`), as the paying reserve's.
#[allow(clippy::too_many_arguments)]
pub fn mark_settle_cut(ws: &Reserve, s: i64, l: &XLeg, f: Option<&HoldingFee>, t0: i64, r: usize, e2: i64, u: i64) -> std::result::Result<(Reserve, i64), &'static str> {
    if r >= RESERVE_ROWS || ws.rows[r].head() != RowHead::of(l) {
        return Err("the leg is not in the receiving reserve's row shown");
    }
    let (we, wp) = (worth(l.size, l.entry, l.scale), worth(l.size, e2, l.scale));
    let (ga, gw) = mark_gain(l, f, t0, e2);
    let (gp, gq) = if s == SIDE_A { (ga, gw) } else { (-ga, -gw) };
    if gq < 0 {
        return Err("the reserve beside the apply is the one paid: its side's gain is not below nothing");
    }
    if ws.called != 0 {
        return Err("the receiving reserve is called");
    }
    let fb = floor_bps(&ws.t);
    let down = (we / BPS) * fb + ((we % BPS) * fb) / BPS;
    let up = (wp / BPS) * fb + ((wp % BPS) * fb + BPS - 1) / BPS;
    let fl = (ws.floors() - down).max(0) + up;
    let fl = if u != 0 { (fl - floor_out(&ws.t, s, &part_piece(l, e2, u), f).ok_or("the piece's floor is beyond what is counted")?).max(0) } else { fl };
    if ws.held + gq - ws.owed - fl < 0 {
        return Err("the receiving reserve would not hold what it owes and its floors after it, the leg's at its new entry");
    }
    let mut w = *ws;
    w.rows[r].entered = (w.rows[r].entered + wp - we).max(0);
    w.held += gq;
    w.basis += gp;
    let (w, _) = piece_out(&w, s, l, f, e2, u, 0)?;
    Ok((w.with_floors(fl), gq))
}

/// The side whose reserve pays a mark on a position with both sides behind (`KpfBiApplyWithdrawBehind` is shown that
/// one): the side whose whole gain by the leg at the row's price is below nothing; the stater's other side where the
/// gain is nothing or the price stated is none.
pub fn mark_payer(bound: &Either, tk: &PosWithdraw, t0: i64) -> i64 {
    let other = 3 - tk.side;
    let (Some(l), Some(row)) = (bound.x.legs.first(), tk.rows.first()) else { return other };
    if row.a <= 0 {
        return other;
    }
    match mark_gain(l, bound.x.fee_of(0).as_ref(), t0, row.a).1 {
        g if g > 0 => SIDE_B,
        g if g < 0 => SIDE_A,
        _ => other,
    }
}

/// What a mark that stood on a position with both sides behind writes (cell c): `KpfBiApplyWithdrawBehind.apply`'s part
/// (`ma`: the position, the paying reserve, the stater) and `KpfResSettleBilateral.settle`'s (the receiving reserve after,
/// as it was where the position is given back; its row of the leg; what its output holds more).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarkBoth {
    pub ma: MarkApplied,
    pub settled: Reserve,
    pub settled_row: usize,
    pub settled_moved: i64,
}

/// `KpfBiApplyWithdrawBehind.apply` beside `KpfResSettleBilateral.settle` of the mark `st` (its trace `tk`) on `bound`,
/// both sides behind, with the reserves `ra` and `rb` behind sides A and B: applied where the paying reserve passes
/// `mark_test_fee` and the receiving one `mark_settle_fee`; the position and both reserves given back where the paying
/// reserve does not pay. Refused where it pays and the receiving reserve does not take it (called, or its floors): no
/// apply is then valid, and one grid step after the mark could first be applied anyone gives it back (`back`).
pub fn mark_applied_both(bound: &Either, tk: &PosWithdraw, st: &Statement, ra: &Reserve, rb: &Reserve) -> Result<MarkBoth> {
    if !bound.mark_both() {
        return no("a mark of both sides behind is of a position whose both sides are behind their own reserves");
    }
    if st.kind != KIND_POSITION_WITHDRAW || !st.outs.is_mark() || bound.hash() != st.position || tk.arg() != st.arg || tk.rows.len() != 1 || bound.x.legs.len() != 1 {
        return no("the statement is not a mark of one leg on this position (as it binds it)");
    }
    let qr = mark_payer(bound, tk, st.t0);
    let qw = 3 - qr;
    let (r, w) = if qr == SIDE_A { (ra, rb) } else { (rb, ra) };
    if r.sid != bound.sid_of(qr) || w.sid != bound.sid_of(qw) || r.dispute_period != 0 || w.dispute_period != 0 {
        return no("the reserves shown are not the two behind the position's sides, of a bilateral registry");
    }
    let l = bound.x.legs[0];
    let f = bound.x.fee_of(0);
    let row_in = |x: &Reserve| x.rows.iter().take(RESERVE_ROWS).position(|y| y.head() == RowHead::of(&l)).ok_or_else(|| Error::Invalid("the leg is in no row of a reserve shown".into()));
    let (rr, rw) = (row_in(r)?, row_in(w)?);
    let row = tk.rows[0];
    match mark_test_cut(r, qr, &l, f.as_ref(), st.t0, rr, row.a, row.gain, &row.h, tk.cut()) {
        Ok((after, gq)) => {
            let (wafter, gw) = mark_settle_cut(w, qw, &l, f.as_ref(), st.t0, rw, row.a, tk.cut()).map_err(|why| Error::Invalid(format!("{why}: KpfResSettleBilateral refuses the apply; one grid step after the mark could first be applied anyone gives it back (`back`, no reserve shown)")))?;
            let m = bound.mark_next_at(tk.side, tk.amount, tk.cut(), &tk.rows, st.held, st.t0).ok_or_else(|| Error::Invalid("the mark's position".into()))?;
            let ma = MarkApplied { whole: true, why: None, position: m.next, value: st.outs.list()[0].value, reserve: after, row: rr, moved: gq, to_stater: tk.amount + st.bond };
            Ok(MarkBoth { ma, settled: wafter, settled_row: rw, settled_moved: gw })
        }
        Err(why) => {
            let ma = MarkApplied { whole: false, why: Some(why), position: mark_given_back_by(bound, &st.stater_key, st.t0), value: st.held, reserve: *r, row: rr, moved: 0, to_stater: st.bond };
            Ok(MarkBoth { ma, settled: *w, settled_row: rw, settled_moved: 0 })
        }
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

/// The reserve `KpfResOpenBilateral` writes of the terms and the moving part it shows: no rows, no claims, no floors,
/// and at 36..69 a push of 32 bytes of nothing (rebuild D, 4.5).
pub fn reserve_opened_of(terms: &[u8], moving: &[u8]) -> Option<Reserve> {
    let rows: Vec<u8> = (0..RESERVE_ROWS).flat_map(|_| ReserveRow::EMPTY.bytes()).collect();
    let books = [i9(0), crate::reserve::Claims::default().bytes(), p33(&[0u8; 32])].concat();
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
                if rest.len() == 96 + 81 {
                    return Err(bad("an order of a library written before 8 December 2026 (nine numbers, no fee): this build sends nothing for it; it is cancelled with the tool of its build (docs/DESIGN-ONE-BOOK.md, 9)"));
                }
                if rest.len() == 96 + 90 {
                    return Err(bad(crate::bilateral::ORDER_TEN_NUMBERS));
                }
                if rest.len() == 96 + 99 {
                    return Err(bad(crate::bilateral::ORDER_ELEVEN_NUMBERS));
                }
                if rest.len() != 96 + 108 {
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
                // (A mark writes no note: its file keeps `NO_NOTE`, and its one output is flag 3.)
                let note_ok = if st.outs.is_mark() { note == NO_NOTE } else { st.outs.list().first().map(|o| o.to) == Some(note.hash()) };
                if st.position != on.hash() || st.arg != blake2b(&said) || PosWithdraw::read(&said).is_none() || !note_ok {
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
    /// position's, as an end's are. It asks the reserve nothing (rebuild D, docs/RESEARCH-RESERVE-EXPOSURE.md F1): a close
    /// by both moves only what the position holds, and a gain a reserve owes goes by a statement, whose price anyone may
    /// dispute.
    pub fn closed_both(&self, ns: i64, asked: i64) -> Result<EitherNote> {
        if (ns != SIDE_A && ns != SIDE_B) || !self.behind(ns) || asked < 0 {
            return no("a close by both writes the note of a side behind, asking nothing or more");
        }
        if asked != 0 {
            return no("a close by both asks a reserve nothing (rebuild D): it moves only what the position holds; a gain a reserve owes closes by a statement");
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

    /// The refusal of a merge of these two positions (`o`, the second, read turned where it is) that would put two legs
    /// of one market and one direction on the one position (docs/DESIGN-LAYOUT-W3.md, "STEP-LEGS", SL.4): every leg of
    /// the second against every leg of the first, by its market and its direction. Such a position takes no mark, part
    /// or step behind a reserve (the apply holds one leg a row) and no net joins it; the two stay apart, at no cost in
    /// margin (a reserve's floor is each leg's, shared or not).
    pub fn one_way_twice(e1: &Either, o: &Either) -> bool {
        o.x.legs.iter().any(|l2| e1.x.legs.iter().any(|l1| l1.market == l2.market && l1.dir == l2.dir))
    }

    /// `KpfBiMergeBehind`: two positions of this form of the same two keys and the same two reserves (the second read
    /// turned where its keys stand the other way round), `held` what each holds and `landed` when, made one by
    /// `KpfBiMerge`'s rules (who signs, the hold: `Bilateral::merge`); a side takes a side behind where it did in both.
    /// No two legs of one market and one direction stand in the one position (`one_way_twice`). With both sides behind,
    /// both sign (docs/DESIGN-LAYOUT-W3.md, "STEP-LEGS", SL.3: a position of several legs there takes no mark or part, so
    /// only both sides' own act makes one). The one position, and the second least of each side behind paid back to its
    /// key (A's first).
    #[allow(clippy::too_many_arguments)]
    pub fn merged(e1: &Either, held1: i64, landed1: i64, e2: &Either, held2: i64, landed2: i64, f_landed: i64, by: By) -> Result<(Either, Vec<([u8; 32], i64)>)> {
        let o = if (e2.x.a_key, e2.x.b_key) == (e1.x.a_key, e1.x.b_key) { e2.clone() } else { e2.turned() };
        if Either::one_way_twice(e1, &o) {
            return no("KpfBiMergeBehind refuses it: two legs of one market and one direction would stand in the one position, which no mark, part or step behind a reserve takes and no net joins; keep the two apart (a reserve counts each leg's floor, shared or not)");
        }
        if e1.mark_both() && by != By::Both {
            return no("KpfBiMergeBehind refuses it: with both sides behind, a merge is signed by both (a position of several legs there takes no mark or part, so a merge is both sides' own act)");
        }
        Either::merged_any(e1, held1, landed1, e2, held2, landed2, f_landed, by)
    }

    /// `merged`'s arithmetic whatever the legs' markets and directions and whoever signs a merge with both sides behind: what `KpfBiMergeBehind` would write where it took it (a test's forgeries of what it refuses).
    #[allow(clippy::too_many_arguments)]
    pub fn merged_any(e1: &Either, held1: i64, landed1: i64, e2: &Either, held2: i64, landed2: i64, f_landed: i64, by: By) -> Result<(Either, Vec<([u8; 32], i64)>)> {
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
        if crate::bilateral::Bilateral::head_of(&la) != crate::bilateral::Bilateral::head_of(&lb) {
            return bad("the two legs are of one market, its committee, scale and limit (review T42-5)");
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
        let o = if (e2.x.a_key, e2.x.b_key) == (e1.x.a_key, e1.x.b_key) { e2.clone() } else { e2.turned() };
        if Either::one_way_twice(e1, &o) {
            return no("KpfBiMergeHoldingFeeBehind refuses it: two legs of one market and one direction would stand in the one position, which no mark, part or step behind a reserve takes and no net joins; keep the two apart (a reserve counts each leg's floor, shared or not)");
        }
        Either::merged_fee_any(e1, held1, landed1, e2, held2, landed2, f_landed)
    }

    /// `merged_fee`'s arithmetic whatever the legs' markets and directions (a test's forgeries of what the script refuses).
    #[allow(clippy::too_many_arguments)]
    pub fn merged_fee_any(e1: &Either, held1: i64, landed1: i64, e2: &Either, held2: i64, landed2: i64, f_landed: i64) -> Result<(Either, Vec<([u8; 32], i64)>)> {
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
        let head = Bilateral::head_of(&e1.x.legs[e1.x.legs.len() - 1]);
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
    /// The script that hands `side` over: a leaver behind's own (`KpfBiHandOverBehind`, its reserve shown and the side that
    /// stays signing), or the one of both forms, which takes the fixed part by its hash (docs/DESIGN-H3-H4.md, 2.1).
    pub fn hand_over_by(&self, side: i64) -> &'static str {
        if self.behind(side) { "KpfBiHandOverBehind" } else { "KpfBiHandOver" }
    }

    /// The script that takes `side` where it stands offered (`hand_over_by`; 2.2).
    pub fn offer_take_by(&self, side: i64) -> &'static str {
        if self.behind(side) { "KpfOfferTakeBehind" } else { "KpfOfferTakeBilateral" }
    }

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
    /// (`NONE`: in the position): neither key of the position; never behind a reserve (rebuild D, 4.6: that cell took a
    /// leg into a new reserve at the leg's old entry; the plain form serves, a close and a match); in the position,
    /// facing a side behind (the position keeps one: a 249-byte position never becomes 183).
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
            return bad("a newcomer behind a reserve does not take a side by hand-over or offer (rebuild D, docs/DESIGN-RESERVE-SOUND.md 4.6, review IR6-3): the leaver closes and the newcomer enters by a match");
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
