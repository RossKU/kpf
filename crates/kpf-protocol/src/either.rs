//! A reserve on either side, the first piece (docs/DESIGN-RESERVE-EITHER-SIDE.md, section 9): the shape's entry and
//! end, uncalled, with part payments to a key. A bilateral position whose sides each keep their margin in it or behind
//! a reserve of their own: the 183 bytes of a bilateral position and two pushes, each side's reserve id or 32 zero
//! bytes (249 bytes; both zero is the 183-byte form, which nothing here touches). The model of an order of this form
//! (tag 32), of the match that writes such a position (`KpfOrderMatchBehind`) and of each reserve's take of the leg
//! (`KpfResTakeLeg`), of a close and a liquidation and their end (`KpfBiStateBehind`, `KpfBiAnswerCloseBehind`), of
//! the note an end writes (kind 33) and of its payer (`KpfResApplyLeftBilateral`). Every amount a script checks is
//! computed here with the scripts' integer arithmetic, so that a test holds the two to each other.

use crate::bilateral::{rate_up, share, stater_of, worth, Bilateral, BilateralTerms, PAY_MIN, RATE_MAX};
use crate::committee::blake2b;
use crate::cross::{XLeg, MARGIN_MAX, SIDE_A, SIDE_B};
use crate::error::{Error, Result};
use crate::reserve::{gross_rate_up, Reserve, ReserveRow, RowHead, NOTE_MIN, RESERVE_ROWS};
use crate::state::{sm8, BPS, LOCK_TIME_THRESHOLD, LONG, SHORT};
use crate::thin::{leg_bytes, Out, Outs, PosWithdraw, Row, Statement, KIND_POSITION_CLOSE, KIND_POSITION_LIQUIDATE, ORDER_SIZE_MAX};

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
/// The moving part of a position of this form.
pub const EITHER_MOVING_LEN: usize = 249;
/// What the count adds where side A's order took a side behind, and where side B's did.
pub const K_A: i64 = 10_000;
pub const K_B: i64 = 20_000;
/// No reserve: a side in the position.
pub const NONE: [u8; 32] = [0; 32];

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

    /// Whether it takes a side behind (21 or 22).
    pub fn takes_behind(&self) -> bool {
        self.direction > TAKES_BEHIND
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

    /// `KpfOrderPlaceBehind`'s checks: a direction of 1, 2, 21 or 22; a side in the position takes a side behind (an
    /// order that does not is of tag 26); the ranges.
    pub fn check(&self) -> Result<()> {
        if ![1, 2, 21, 22].contains(&self.direction) {
            return no("an order of this form is long (1) or short (2), or long (21) or short (22) taking a side behind");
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

    pub fn hash(&self) -> [u8; 32] {
        blake2b(&[p33(&self.x.fixed_hash()), self.moving()].concat())
    }

    /// What its output holds: the margins and a least for each side behind.
    pub fn pot(&self) -> i64 {
        self.x.a_margin + self.x.b_margin + BEHIND_LEAST * self.nb()
    }

    /// The form's own rules: one or two ids, not the same; no margin of a side behind; one leg.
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
        if self.x.legs.len() != 1 || self.x.count % 1000 != 1 {
            return no("a position of this form has one leg in the first piece");
        }
        Ok(())
    }

    /// The position as a statement of `kind` on `side` at `t0` binds it: the stater's time written.
    pub fn bound(&self, kind: i64, side: i64, t0: i64) -> Either {
        Either { x: self.x.bound(kind, side, t0), ..self.clone() }
    }

    /// What a file keeps of it: the terms (90 bytes), the one leg (111) and the moving part (249).
    pub fn file_bytes(&self) -> Vec<u8> {
        [self.x.terms(), leg_bytes(&self.x.legs[0]), self.moving()].concat()
    }

    /// The position a file keeps, read back (refused where the bytes are not a position of this form).
    pub fn from_file_bytes(b: &[u8]) -> Result<Either> {
        let bad = |why: &str| Error::Decode(format!("not a position with a side behind a reserve: {why}"));
        if b.len() != 90 + 111 + EITHER_MOVING_LEN {
            return Err(bad("it is 450 bytes"));
        }
        let t = crate::bilateral::terms_read(&b[..90]).ok_or_else(|| bad("the terms"))?;
        let v = |at: usize| crate::state::int8(&b[at..at + 8]);
        let k = |at: usize| -> [u8; 32] { b[at..at + 32].try_into().expect("32") };
        let leg = XLeg { market: k(91), committee: k(124), scale: v(157), price_max: v(166), size: v(175), dir: v(184), entry: v(193) };
        let m = 201;
        let x = Bilateral {
            t,
            legs: vec![leg],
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
            fees: vec![],
        };
        let p = Either { x, sid_a: k(m + 184), sid_b: k(m + 217) };
        if p.file_bytes() != b || v(m + 94) != t.late_daa {
            return Err(bad("its bytes"));
        }
        p.check()?;
        Ok(p)
    }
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
    if ![1, 21].contains(&long.direction) || ![2, 22].contains(&short.direction) {
        return no("the long order is of direction 1 or 21 and the short one of 2 or 22");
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
    let count = 1 + K_A * long.takes_behind() as i64 + K_B * short.takes_behind() as i64;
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

/// The upper requirement of a row of `net` and `gross` units at the price `p` (`KpfBackedOpenLeg`'s gate).
fn need_up(net: i64, gross: i64, l: &XLeg, t: &crate::cross::XTerms) -> i64 {
    let wn = worth(net.abs(), l.entry, l.scale);
    let wg = worth(gross, l.entry, l.scale);
    rate_up(wn, t.mmr_bps + t.g_bps) + rate_up(wg, gross_rate_up(t))
}

/// `KpfResTakeLeg`'s ledger: the reserve with the leg it backs as `side` in its row `r`, refused as the script refuses
/// it (not called; the row the leg's market's, or one of no market where the market has none; within bounds; the gate:
/// what it holds less what it owes covers the row's upper requirement with the leg at the leg's entry, or the leg
/// asks no more of the row). Its time is not written.
pub fn take(rs: &Reserve, side: i64, l: &XLeg, r: usize) -> Result<Reserve> {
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
    let basis = basis_as(side, l).and_then(|b| rs.basis.checked_add(b));
    let (Some(net), Some(gross), Some(basis)) = (net, gross, basis) else { return no("its books are beyond what is counted") };
    let (need, before) = (need_up(net, gross, l, &rs.t), need_up(row.net, row.gross, l, &rs.t));
    if rs.held - rs.owed < need && need > before {
        return no("the row's gate: what the reserve holds, less what it owes, is below the upper requirement of the leg's row with the leg, and the leg raises it");
    }
    let mut s = *rs;
    s.rows[r] = ReserveRow { entered: row.entered, ..ReserveRow::of(head, net, gross) };
    s.basis = basis;
    Ok(s)
}

/// `KpfResApplyLeftBilateral`'s ledger: the reserve with the leg it backs as `side` out of its row.
pub fn leave(rs: &Reserve, side: i64, l: &XLeg) -> Result<(Reserve, usize)> {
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
    s.basis -= basis_as(side, l).ok_or_else(|| Error::Invalid("beyond what is counted".into()))?;
    Ok((s, r))
}

/// `KpfResWithdrawBilateral`: the owner of a reserve of this form takes `amount` of what it holds, at once, while it
/// backs no leg and owes nothing. A reserve of this form takes no statement (its dispute period is nothing).
pub fn withdrawn(rs: &Reserve, amount: i64) -> Result<Reserve> {
    if rs.dispute_period != 0 || rs.gross_sum() != 0 || rs.owed != 0 || rs.called != 0 {
        return no("a reserve of a bilateral registry is withdrawn from while it backs no leg and owes nothing (close its legs, and apply their notes and claims, first)");
    }
    if amount <= 0 || amount > rs.held {
        return no("the amount is above nothing and no more than the reserve holds");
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
    blake2b(&[&[0u8; 32][..], &leg_bytes(l)].concat())
}

/// What `KpfResApplyLeftBilateral` writes: the reserve after; the payment to the note's key; the payee's note and
/// what it holds; the claim and what it holds; what the applier keeps of the note's coins.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Applied {
    pub reserve: Reserve,
    pub row: Option<usize>,
    pub paid: i64,
    pub to_key: i64,
    pub payee_note: Option<(EitherNote, i64)>,
    pub claim: Option<(EitherNote, i64)>,
    pub to_applier: i64,
    /// What came into the reserve of the note's coins.
    pub came: i64,
}

/// `KpfResApplyLeftBilateral.apply` of the note `n` (holding `value`) to the reserve `rs`, the leg shown where it has
/// one: called or not (9.6). Refused as the script refuses it.
pub fn apply(rs: &Reserve, n: &EitherNote, leg: Option<&XLeg>, value: i64) -> Result<Applied> {
    let no = |why: &str| Err(Error::Invalid(format!("the note is not applied: {why}")));
    if n.sid != rs.sid {
        return no("it is to another reserve");
    }
    if n.asked < 0 {
        return no("what it asks is nothing or more");
    }
    let (mut s, row) = match leg {
        Some(l) => {
            if root_of(l) != n.root || (n.side != SIDE_A && n.side != SIDE_B) || (l.dir != LONG && l.dir != SHORT) || l.size <= 0 || l.scale <= 0 || l.entry <= 0 {
                return no("its leg is the root's, a futures leg, of side a (1) or b (2)");
            }
            let (s, r) = leave(rs, n.side, l)?;
            (s, Some(r))
        }
        None => {
            if !n.is_claim() || n.side != 0 || n.payee != NONE {
                return no("a note with no leg is a claim: no side, no payee");
            }
            (*rs, None)
        }
    };
    let to_reserve = n.payee != NONE;
    if to_reserve && leg.is_none() {
        return no("a payee reserve is paid with the leg");
    }
    let came = value - NOTE_MIN - if to_reserve { BEHIND_LEAST } else { 0 };
    if came < 0 {
        return no("the note holds less than its least");
    }
    s.held += came;
    if n.is_claim() && n.asked > s.owed {
        // (A claim never counted: spent, and nothing paid.)
        return Ok(Applied { reserve: s, row, paid: 0, to_key: 0, payee_note: None, claim: None, to_applier: NOTE_MIN, came });
    }
    let paid = n.asked.min(s.held);
    if n.is_claim() && paid <= 0 {
        return no("a claim is applied where the reserve pays something of it");
    }
    s.held -= paid;
    let rest = n.asked - paid;
    if n.is_claim() {
        s.owed -= paid;
    } else {
        s.owed += rest;
    }
    let payee_note = to_reserve.then(|| (EitherNote { sid: n.payee, root: n.root, side: 3 - n.side, payee: NONE, key: NONE, asked: 0 }, paid + BEHIND_LEAST));
    let claim = (rest > 0).then(|| (EitherNote { sid: rs.sid, root: NONE, side: 0, payee: NONE, key: n.key, asked: rest }, NOTE_MIN));
    Ok(Applied { reserve: s, row, paid, to_key: if to_reserve { 0 } else { paid }, payee_note, claim, to_applier: if rest > 0 { 0 } else { NOTE_MIN }, came })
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
    /// `KpfBiAnswerCloseBehind`'s arithmetic of an end of kind 3 or 4 on `side` stated by `stater_key`, the trace
    /// `rows` (one row): the end, or `None` where its rule does not let the position end so. `self` is the position
    /// as the statement binds it; `held` what it held when stated.
    pub fn ended(&self, kind: i64, side: i64, skip: i64, rows: &[Row], stater_key: &[u8; 32], held: i64) -> Option<EitherEnd> {
        let last = rows.last()?;
        if (side != SIDE_A && side != SIDE_B) || rows.len() != 1 || last.g != self.x.legs_root() || last.wa < 0 || last.wb < 0 || self.x.count % 1000 != 1 || skip != 1 || held < self.pot() {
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
        if !self.end_right(kind, tk, stater_key, outs, held) {
            return Some(0);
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
        if a.len() != 1 {
            return no("an end states one price, of the one leg");
        }
        let stater_key = self.x.key_of(stater_of(kind, side)).ok_or_else(|| Error::Invalid("an end is of side a (1) or b (2)".into()))?;
        let rows = self.x.trace_without_at(a, 1, t0);
        let b = self.bound(kind, side, t0);
        let e = b.ended(kind, side, 1, &rows, &stater_key, held).ok_or_else(|| {
            Error::Invalid(if kind == KIND_POSITION_LIQUIDATE { "a side behind is never liquidated, and a side in the position only below its maintenance less the tolerance, its whole gain counted".into() } else { "no close: the stater is not the side's key".into() })
        })?;
        let l = &self.x.legs[0];
        let tk = PosWithdraw { side, amount: e.fee, rows, skip: 1, leave: Some((crate::reserve::Head::of(l), crate::reserve::units_of(l))) };
        let outs = self.end_outs(&e);
        if let Some(why) = self.state_refusal(kind, t0, &tk, &outs, e.note.side, e.note.asked, &stater_key, held) {
            return no(format!("KpfBiStateBehind refuses it: {why}"));
        }
        let st = Statement { position: b.hash(), dispute_period: self.x.dispute_period, max_delay: self.x.t.late_daa, kind, t0, arg: tk.arg(), outs, bond: self.x.bond_of(stater_of(kind, side)), stater_key, held };
        Ok((st, tk, e))
    }
}
