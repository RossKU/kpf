//! Several legs behind a reserve (build LEGS, docs/DESIGN-LAYOUT-W3.md, 3.3, 3.4 and "As built, build LEGS"): a mark
//! (kind 2) or a part of leg k on a position of 249 bytes of two to four legs, one side behind its reserve and the other
//! in the position (cells a and b), stated by `KpfBiStateLegsBehind`, its end answered by `KpfBiAnswerWithdrawBehind`
//! (which reads up to six rows), applied with the reserve behind by `KpfBiApplyWithdrawLegsBehind`, its legs one a
//! market, each in its own row of the reserve. A ticket's part of leg k on such a position is stated through the side's
//! note by anyone, its fee out of the side's margin where it is in the position, out of its reserve at the apply where
//! it is behind. Both sides behind (cell c) of several legs is not built (the founder's decision 5): the tool keeps one
//! market a position there. Every amount a script checks is computed here with the scripts' integer arithmetic.
//!
//! A step of such a position (build STEP-LEGS, docs/DESIGN-LAYOUT-W3.md, 2 and "STEP-LEGS"): the liquidation (kind 3)
//! of the side in the position by the key of the side behind that names no leg and cuts leg k by the least that leaves
//! the side at its floor on what stays after the fee, written as a part of that side (`KpfBiStateLegsBehind`), answered
//! by `KpfBiAnswerWithdrawBehind`, applied by `KpfBiApplyWithdrawLegsBehind`. The whole is refused where a step restores
//! and the apply takes it (`legs_whole_refused`, `KpfBiAnswerCloseLegsBehind`).
//!
//! A leg out (build OUT, docs/DESIGN-LEG-OUT.md): a mark (kind 2) that names leg k at said's 16..24 and takes it out
//! whole, a part whose piece is all of the leg's units, with no piece least; the position after has one leg less, and of
//! one leg its fixed part is without the mark of several legs (it goes on under `KpfBiStateBehind`). By the side's own
//! key, or by anyone through the side's ticket where a level that keeps nothing fires or its time has come.

use crate::bilateral::{deepest_step_at, is_step, least_of, part_paid, rate_down, rate_up, step_fee, step_time, worth, HoldingFee, MARK, PAY_MIN};
use crate::committee::blake2b;
use crate::cross::{XLeg, SIDE_A, SIDE_B};
use crate::either::{floor_bps, mark_given_back_by, mark_move, net_part, units_as, Either, EitherEnd, MarkApplied, Marked, FEE_HELD_DAYS, LEGS_TAG, SETTLE_LEAST, STEP_FEE_MIN_BEHIND};
use crate::error::{Error, Result};
use crate::reserve::{Reserve, ReserveRow, RowHead, RESERVE_ROWS};
use crate::state::{BPS, LONG, SHORT};
use crate::thin::{Outs, PosWithdraw, Row, Statement, KIND_POSITION_LIQUIDATE, KIND_POSITION_WITHDRAW};

/// The most legs a mark behind a reserve takes: one a market, each in its own row of the reserve's four
/// (`KpfBiApplyWithdrawLegsBehind`'s legs, and `KpfBiStateLegsBehind`'s count of a mark).
pub const MARK_LEGS_MAX: usize = 4;

fn no<T>(why: impl Into<String>) -> Result<T> {
    Err(Error::Invalid(why.into()))
}

fn p33(h: &[u8; 32]) -> Vec<u8> {
    [&[0x20u8][..], h].concat()
}

fn i9(v: i64) -> Vec<u8> {
    [&[0x08u8][..], &v.to_le_bytes()].concat()
}

/// Why `KpfBiApplyWithdrawLegsBehind` refuses to run at all on a mark of these legs (no apply is valid: one grid step
/// after the mark could first be applied, anyone gives it back by `back`), against why it gives the position back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LegsRefused {
    /// The apply fails: no transaction applies or gives back with this reserve; `back` gives it back after its grid step.
    Apply(&'static str),
    /// The apply gives the position back, the reserve as it was, the stater its bond.
    Back(&'static str),
}

impl Either {
    /// Why this position is not one a mark of several legs behind a reserve takes (`None`: it is one): two to four
    /// legs, as many as its count says, one side behind its reserve and the other in the position (cells a and b),
    /// each leg of its own market (each in its own row of the reserve behind: the apply holds one leg a row). Two legs of
    /// one market and opposite directions are netted first (`leg net`); two of one direction no net joins where a side
    /// is behind, and such a position is closed whole ("As built, build LEGS", its second limit).
    pub fn legs_mark_why(&self) -> Option<&'static str> {
        let n = self.x.legs.len();
        if n < 2 {
            return Some("a position of one leg is marked by KpfBiStateBehind and applied by KpfBiApplyWithdrawBehind");
        }
        if n > MARK_LEGS_MAX || self.x.count % MARK != n as i64 {
            return Some("a mark behind a reserve is of four legs at the most, as many as the position's count says: a reserve keeps four rows, one market each");
        }
        if self.mark_both() {
            return Some("a mark of several legs with both sides behind is not built (the founder's decision 5, docs/DESIGN-LAYOUT-W3.md \"As built, build LEGS\"): close it whole, or keep one market a position");
        }
        if self.mark_sides().is_none() {
            return Some("a mark is of a position with a side behind its reserve");
        }
        let heads: Vec<RowHead> = self.x.legs.iter().map(RowHead::of).collect();
        if (1..n).any(|i| heads[..i].contains(&heads[i])) || self.x.legs.iter().any(|l| l.dir != LONG && l.dir != SHORT) {
            return Some("a mark behind a reserve holds one futures leg a market, each in its own row of the reserve (KpfBiApplyWithdrawLegsBehind): net two legs of one market and opposite directions first (`leg net`); two of one direction no net joins where a side is behind, so such a position is closed whole");
        }
        None
    }

    /// Whether a mark of several legs behind a reserve takes this position (`legs_mark_why`).
    pub fn legs_markable(&self) -> bool {
        self.legs_mark_why().is_none()
    }

    /// Why a part of `u` units of leg `k` is no part of this position of several legs (`None`: it is one): leg k is one
    /// of its legs, cut by 1 to n - 1 of its n units.
    pub fn legs_part_refusal(&self, k: i64, u: i64) -> Option<&'static str> {
        if let Some(why) = self.legs_mark_why() {
            return Some(why);
        }
        let Some(l) = (k >= 1).then(|| self.x.legs.get(k as usize - 1)).flatten() else { return Some("a part cuts leg k, one of the position's legs (said's 100..108, 1 to n)") };
        if u <= 0 || u >= l.size {
            return Some("a part cuts 1 to n - 1 units of the leg's n: all of them is the leg out");
        }
        None
    }

    /// Why leg `k` is no leg out of this position of several legs (`None`: it is one; docs/DESIGN-LEG-OUT.md, 4.2): the
    /// position is one a mark of several legs takes (`legs_mark_why`), and leg k one of its legs.
    pub fn legs_out_refusal(&self, k: i64) -> Option<&'static str> {
        if let Some(why) = self.legs_mark_why() {
            return Some(why);
        }
        if k < 1 || k as usize > self.x.legs.len() {
            return Some("a leg out names its leg k, one of the position's legs (said's 16..24, 1 to n)");
        }
        None
    }

    /// Whether `KpfBiStateLegsBehind` takes a leg out of this position, and so refuses a close through a ticket
    /// (docs/DESIGN-LEG-OUT.md, 2.3): several legs, four at the most as its count says, one side behind. Where it does not
    /// (one leg, both sides behind, five or six legs), a ticket's level that keeps nothing and its time close the whole.
    /// (Two legs of one market of opposite directions take a leg out at the script, and no apply: it waits for their
    /// net, as a mark does.)
    pub fn legs_out_built(&self) -> bool {
        self.x.legs.len() >= 2 && self.x.count % MARK <= MARK_LEGS_MAX as i64 && !self.mark_both()
    }

    /// What a mark of several legs writes (`KpfBiStateLegsBehind` of kind 2; `KpfBiAnswerWithdrawBehind`), of the trace
    /// and the cut `tk` says (its side, amount, rows, leg k, the scale it says of leg k and u), `self` as the statement
    /// binds it, the position holding `held`, stated at `t0`: every leg at its row's price, a fee leg's clock moved by
    /// the whole ticks to `t0`, leg k cut by u; the margin of the side in the position moved by its gain at the last
    /// row and less the amount where it states; of a part, both counter margins scaled to `(N - w) / N` rounded up, N the
    /// last row's notional and w the piece (u at row k's price by the scale said), and where the side said is behind,
    /// the side in the position's margin scaled the same, the rest paid to its key (review IR19-2). `None` where it is
    /// no mark of this position or a margin would fall below nothing.
    pub fn legs_mark_next_tk(&self, tk: &PosWithdraw, held: i64, t0: i64) -> Option<Marked> {
        if !self.legs_markable() {
            return None;
        }
        self.legs_mark_next_scripted(tk, held, t0)
    }

    /// `legs_mark_next_tk` as the scripts compute it, whatever the legs' markets: the state script and the end hold no
    /// leg to its row (the apply does), so a mark of two legs of one market is stated and answered all the same, and
    /// never applied.
    fn legs_mark_next_scripted(&self, tk: &PosWithdraw, held: i64, t0: i64) -> Option<Marked> {
        let n = self.x.legs.len();
        // (A leg out, docs/DESIGN-LEG-OUT.md 2: the piece is leg k whole, said at 16..24.)
        let out = tk.skip > 0;
        let (side, amount) = (tk.side, tk.amount);
        let (k, u, sc) = tk.piece();
        if !(2..=MARK_LEGS_MAX).contains(&n) || self.x.count % MARK != n as i64 || tk.rows.len() != n || tk.skip < 0 || (out && u == 0) {
            return None;
        }
        if u != 0 && (k < 1 || k > n as i64 || u <= 0 || u > self.x.legs[k as usize - 1].size || (u == self.x.legs[k as usize - 1].size && !out)) {
            return None;
        }
        let (p, q) = self.mark_sides()?;
        let last = tk.rows[n - 1];
        let gp = if p == SIDE_A { last.gain } else { last.gain.checked_neg()? };
        let mut mp = self.margin_of(p).checked_add(gp)?;
        // (The side said pays its amount out of its margin where it is in the position; a side behind's amount is its
        // ticket's fee, which its reserve pays at the apply: docs/DESIGN-LAYOUT-W3.md, 4.1.)
        let pa = if self.behind(side) { 0 } else { amount };
        if side == p {
            mp = mp.checked_sub(pa)?;
        }
        if mp < 0 {
            return None;
        }
        let mut next = self.clone();
        next.x.legs = self.x.legs.iter().zip(&tk.rows).map(|(l, r)| XLeg { entry: r.a, ..*l }).collect();
        if self.x.has_fee() {
            next.x.fees = (0..n).map(|i| self.x.fee_of(i).map(|f| f.paid_to(&self.x.legs[i], t0).1)).collect();
        }
        // (The other side's time as it was: docs/DESIGN-LAYOUT-W3.md, 4.1, EXIT-ONE's (D) retired.)
        if p == SIDE_A {
            next.x.a_margin = mp;
        } else {
            next.x.b_margin = mp;
        }
        let mut paid = 0;
        if u != 0 {
            let kk = k as usize - 1;
            // (Review IR25-2: the row's price and the scale are the stater's; past 64 bits, no position after.)
            let w = crate::bilateral::worth_checked(u, tk.rows[kk].a, sc)?;
            next.x.legs[kk].size -= u;
            if out {
                // (The leg leaves with its fee: the count one less, its fee's flag kept.)
                next.x.legs.remove(kk);
                if !next.x.fees.is_empty() {
                    next.x.fees.remove(kk);
                    if next.x.fees.iter().all(|f| f.is_none()) {
                        next.x.fees.clear();
                    }
                }
                next.x.count -= 1;
            }
            (next.x.a_counter_margin, next.x.b_counter_margin) = self.x.cut_asks(last.wa, w);
            if side != p {
                paid = part_paid(mp, last.wa, w);
                if p == SIDE_A {
                    next.x.a_margin -= paid;
                } else {
                    next.x.b_margin -= paid;
                }
            }
        }
        let value = held.checked_add(gp)?.checked_sub(pa)?.checked_sub(paid)?;
        Some(Marked { next, value, behind: q, gain: gp, amount, cut: u, paid })
    }

    /// A mark of several legs' one output (flag 3), as `KpfBiStateLegsBehind` and `KpfBiAnswerWithdrawBehind` hash it:
    /// the position `m` writes, its fixed part its terms, the last row's second chain `h` and the mark of several legs;
    /// of a part of the side behind, its payment to the side in the position after it (review IR19-2).
    pub fn legs_mark_outs(&self, m: &Marked, h: &[u8; 32]) -> Outs {
        // (Of one leg after a leg out, the fixed part of a position of one leg: docs/DESIGN-LEG-OUT.md, 3.)
        let tag = if m.next.x.legs.len() >= 2 { i9(LEGS_TAG) } else { vec![] };
        let fixed = blake2b(&[self.x.terms(), p33(h), tag].concat());
        let to = blake2b(&[p33(&fixed), m.next.moving()].concat());
        let pay = (m.paid != 0).then(|| (self.x.key_of(3 - m.behind).unwrap_or([0; 32]), m.paid));
        Outs::mark_paying(to, m.value, pay)
    }

    /// The floor of `p`, a side in the position, on what stays after a part whose piece is `w` (nothing: none) by the
    /// last row `last` (`KpfBiAnswerWithdrawBehind`): the maintenance and the tolerance of its notional less the piece,
    /// rounded up, with what it keeps whole, or the counter margin the other side asked of it (of a part, scaled to what
    /// stays) where that is more.
    pub fn legs_mark_floor(&self, p: i64, last: &Row, w: i64) -> i64 {
        let (ws, es) = last.asked(p);
        let t = &self.x.t;
        let (ca, cb) = if w == 0 { (self.x.a_counter_margin, self.x.b_counter_margin) } else { self.x.cut_asks(last.wa, w) };
        (rate_up(ws - w, t.mmr_bps + t.g_bps) + es).max(if p == SIDE_A { cb } else { ca })
    }

    /// `KpfBiStateLegsBehind`'s refusals of a mark (kind 2) on this position of several legs (`None`: taken): one side
    /// behind (`ns`) and the other in the position, four legs at the most, a row a leg, no leg named; the amount nothing
    /// or a payment (of a side behind, only a ticket's fee); `asked` the gain of the side in the position where it won;
    /// of a part, leg k one of the legs and the piece at least the least; the one output the position as it goes on.
    /// (`ticket`: stated through the side's note, whose checks `state_refusal_with` made.)
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn legs_mark_refusal(&self, t0: i64, tk: &PosWithdraw, outs: &Outs, ns: i64, asked: i64, stater_key: &[u8; 32], held: i64, shown: Option<&Reserve>, ticket: bool) -> Option<&'static str> {
        if t0 < 0 || t0 >= crate::state::LOCK_TIME_THRESHOLD || t0 % 100 != 0 {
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
        let n = self.x.legs.len();
        if n > MARK_LEGS_MAX || self.x.count % MARK != n as i64 {
            return Some("a mark behind a reserve is of four legs at the most, as many as the position's count says");
        }
        if tk.rows.len() != n || tk.skip < 0 || tk.skip > n as i64 || (tk.skip == 0 && tk.leave.is_some() && tk.cut() == 0) || (tk.skip > 0 && tk.out_units() == 0) {
            return Some("a mark of several legs shows a row a leg, and names a leg only to take it out, its units said (docs/DESIGN-LEG-OUT.md, 3)");
        }
        if let Some(why) = crate::either::piece_said_refusal(tk) {
            return Some(why);
        }
        if (ns != SIDE_A && ns != SIDE_B) || !self.behind(ns) || asked < 0 {
            return Some("the side behind is the one whose reserve a mark moves, asking nothing or more");
        }
        if self.behind(3 - ns) {
            return Some("a mark of several legs with both sides behind is not built (the founder's decision 5)");
        }
        if tk.cut() != 0 {
            let k = tk.cut_k();
            if k < 1 || k > n as i64 {
                return Some("a part cuts leg k, one of the position's legs (said's 100..108, 1 to n)");
            }
            if let Some(why) = crate::bilateral::part_least_refusal_w(tk.cut_worth(), tk.rows[n - 1].wa, self.x.t.g_bps) {
                return Some(why);
            }
        }
        if tk.amount != 0 && tk.amount < PAY_MIN {
            return Some("a mark takes out nothing (it settles only) or 0.1 KAS at the least");
        }
        if self.behind(side) && tk.amount != 0 && !ticket {
            return Some("a side behind takes nothing out of the position: it marks to bank its gain in its reserve (its ticket's fee alone, out of its reserve)");
        }
        let b = self.bound_by(KIND_POSITION_WITHDRAW, side, t0, stater_key);
        let Some(m) = b.legs_mark_next_scripted(tk, held, t0) else { return Some("no margin of a side in the position falls below nothing") };
        if asked != m.gain.max(0) {
            return Some("what a mark asks of the reserve behind is the gain of the side in the position where it won, and nothing otherwise (review IR11-5)");
        }
        if *outs != b.legs_mark_outs(&m, &tk.rows[n - 1].h) {
            return Some("a mark's one output is the position as it goes on (flag 3), computed from its last row");
        }
        let base = self.x.a_margin.min(self.x.b_margin).max(self.x.counter_margin_of(side));
        if self.x.key_of(ns) != Some(*stater_key) && asked > base && asked > held && shown.is_none() {
            return Some("a side's own statement whose note asks the other side's reserve more than the position holds shows that reserve (review IR5-3): give it");
        }
        None
    }

    /// `KpfBiAnswerWithdrawBehind`: whether the end of a mark of several legs is right on this position as the statement
    /// binds it (`self`, the stater's time written), holding `held` when stated, one side behind.
    pub(crate) fn legs_mark_end_right(&self, tk: &PosWithdraw, stater_key: &[u8; 32], outs: &Outs, held: i64) -> bool {
        let n = self.x.legs.len();
        let side = tk.side;
        if tk.rows.len() != n || self.x.count % MARK != n as i64 || tk.skip < 0 || tk.skip > n as i64 || (side != SIDE_A && side != SIDE_B) {
            return false;
        }
        let Some((p, q)) = self.mark_sides() else { return false };
        let last = tk.rows[n - 1];
        // (A leg out, docs/DESIGN-LEG-OUT.md 2: the piece is leg k whole, of two rows or more, its units said.)
        let (k, u, sc) = tk.piece();
        if tk.skip > 0 && (n < 2 || u == 0) {
            return false;
        }
        let ticket = self.x.key_of(side) != Some(*stater_key);
        if last.g != self.x.legs_root() || last.wa < 0 || last.wb < 0 || held < self.pot() || (ticket && u == 0) {
            return false;
        }
        let t = &self.x.t;
        let gp = if p == SIDE_A { last.gain } else { -last.gain };
        let due = self.margin_of(p) + gp;
        let mp = due - if side == p { tk.amount } else { 0 };
        if mp < 0 || (tk.amount != 0 && tk.amount < PAY_MIN) || (side == q && tk.amount != 0 && !ticket) {
            return false;
        }
        if u != 0 && (k < 1 || k > n as i64) {
            return false;
        }
        let mine = if side == q { -gp } else { gp };
        if tk.amount == 0 && u == 0 && mine < rate_up(last.wa.max(last.wb), t.g_bps).max(SETTLE_LEAST) {
            return false;
        }
        let Some(w) = (if u != 0 { crate::bilateral::worth_checked(u, tk.rows[k as usize - 1].a, sc) } else { Some(0) }) else { return false };
        if side == p {
            // (Review IR16-1: a stater in the position below its own line on the whole is the other side's to
            // liquidate: its mark, a part above all, is wrong.)
            if due < self.mark_line(p, &last) || due - tk.amount < self.legs_mark_floor(p, &last, w).min(due) {
                return false;
            }
        } else if mp < self.mark_line(p, &last) {
            return false;
        }
        let Some(m) = self.legs_mark_next_scripted(tk, held, self.x.stated_t0(side)) else { return false };
        *outs == self.legs_mark_outs(&m, &last.h)
    }

    /// The mark of several legs by `side`, taking out `amount` (nothing: it settles only) and cutting leg `k` by `u`
    /// units (0: none), at the prices `a` (one a leg) of `t0`, the position holding `held`; `shown` the reserve behind,
    /// where the gain it is asked is beyond what the position holds (review IR5-3). Refused where
    /// `KpfBiStateLegsBehind`, the end or the apply's rule of one leg a row refuses it.
    #[allow(clippy::too_many_arguments)]
    pub fn legs_parted_by(&self, side: i64, amount: i64, k: i64, u: i64, a: &[i64], t0: i64, held: i64, shown: Option<&Reserve>) -> Result<(Statement, PosWithdraw, Marked)> {
        let stater_key = self.x.key_of(side).ok_or_else(|| Error::Invalid("a mark is of side a (1) or b (2)".into()))?;
        self.legs_parted_through(side, amount, k, u, a, t0, held, shown, stater_key, None)
    }

    /// A ticket's part on a position of several legs behind a reserve (docs/DESIGN-LAYOUT-W3.md, 4): the mark of `side`
    /// through its exit note `n` that cuts the note's leg k to the units its fired level keeps, at the prices `a` (one a
    /// leg, row k's the trigger) of `t0`, stated by `stater_key` (any key), its amount the note's fee: out of the side's
    /// margin where it is in the position, out of its reserve at the apply where it is behind.
    #[allow(clippy::too_many_arguments)]
    pub fn legs_part_by(&self, side: i64, a: &[i64], t0: i64, held: i64, stater_key: [u8; 32], n: &crate::exit::ExitNote, shown: Option<&Reserve>) -> Result<(Statement, PosWithdraw, Marked)> {
        let k = n.k;
        let Some(l) = (k >= 1).then(|| self.x.legs.get(k as usize - 1)).flatten() else { return no("the ticket names no leg of this position") };
        let pk = *a.get(k as usize - 1).ok_or_else(|| Error::Invalid("a price a leg".into()))?;
        let keep = n.part_keep(pk, self.x.t.g_bps).ok_or_else(|| Error::Invalid("no level of the ticket that keeps units fires at row k's price".into()))?;
        if keep >= l.size {
            return no("the fired level keeps as many units of leg k as it has, or more: it cuts nothing (a level fires once)");
        }
        self.legs_parted_through(side, n.fee, k, l.size - keep, a, t0, held, shown, stater_key, Some(n))
    }

    #[allow(clippy::too_many_arguments)]
    fn legs_parted_through(&self, side: i64, amount: i64, k: i64, u: i64, a: &[i64], t0: i64, held: i64, shown: Option<&Reserve>, stater_key: [u8; 32], note: Option<&crate::exit::ExitNote>) -> Result<(Statement, PosWithdraw, Marked)> {
        self.check()?;
        if let Some(why) = self.legs_mark_why() {
            return no(why);
        }
        if a.len() != self.x.legs.len() {
            return no("a mark of several legs states one price a leg");
        }
        if u != 0 {
            if let Some(why) = self.legs_part_refusal(k, u) {
                return no(why);
            }
        }
        let (k, sc) = if u != 0 { (k, self.x.legs[k as usize - 1].scale) } else { (0, 0) };
        let rows = self.x.trace_cut_at(a, t0, k, u);
        let tk = PosWithdraw::of_cut(side, amount, rows, k, sc, u);
        let b = self.bound_by(KIND_POSITION_WITHDRAW, side, t0, &stater_key);
        let m = b.legs_mark_next_tk(&tk, held, t0).ok_or_else(|| Error::Invalid("no margin of a side in the position falls below nothing".into()))?;
        let last = tk.rows[tk.rows.len() - 1];
        let outs = b.legs_mark_outs(&m, &last.h);
        let asked = m.gain.max(0);
        if let Some(why) = self.state_refusal_with(KIND_POSITION_WITHDRAW, t0, &tk, &outs, m.behind, asked, &stater_key, held, shown, note) {
            return no(format!("KpfBiStateLegsBehind refuses it: {why}"));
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

    /// A leg out of several legs behind a reserve (docs/DESIGN-LEG-OUT.md, 2): the mark by `side`'s own key that takes leg
    /// `k` out whole at the prices `a` (one a leg) of `t0`, taking out `amount` (nothing, or for the side in the
    /// position up to what is above its floor on what stays: `legs_mark_max_out`; nothing for a side behind), the
    /// position holding `held`; `shown` the reserve behind where the gain it is asked is beyond what the position holds.
    /// The reserve behind takes the leg out at the apply. Refused where `KpfBiStateLegsBehind`, the end or the apply's
    /// rule of one leg a row refuses it.
    #[allow(clippy::too_many_arguments)]
    pub fn legs_taken_out(&self, side: i64, amount: i64, k: i64, a: &[i64], t0: i64, held: i64, shown: Option<&Reserve>) -> Result<(Statement, PosWithdraw, Marked)> {
        let stater_key = self.x.key_of(side).ok_or_else(|| Error::Invalid("a leg out is of side a (1) or b (2)".into()))?;
        self.legs_out_through(side, amount, k, a, t0, held, shown, stater_key, None)
    }

    /// A ticket's leg out on a position of several legs behind a reserve (docs/DESIGN-LEG-OUT.md, 2.3): the mark of `side`
    /// through its exit note `n` that takes the note's leg k out whole, where row k's price is past a level that keeps
    /// nothing or the note's time has come, at the prices `a` of `t0`, stated by `stater_key` (any key), its amount the
    /// note's fee: out of the side's margin where it is in the position, out of its reserve at the apply where it is
    /// behind.
    #[allow(clippy::too_many_arguments)]
    pub fn legs_out_by(&self, side: i64, a: &[i64], t0: i64, held: i64, stater_key: [u8; 32], n: &crate::exit::ExitNote, shown: Option<&Reserve>) -> Result<(Statement, PosWithdraw, Marked)> {
        let k = n.k;
        let pk = *a.get((k as usize).wrapping_sub(1)).ok_or_else(|| Error::Invalid("the ticket names no leg of this position".into()))?;
        if !n.out_fires(pk, t0, self.x.t.g_bps) {
            return no("neither a level of the ticket that keeps nothing fires at row k's price, nor has its time come");
        }
        self.legs_out_through(side, n.fee, k, a, t0, held, shown, stater_key, Some(n))
    }

    #[allow(clippy::too_many_arguments)]
    fn legs_out_through(&self, side: i64, amount: i64, k: i64, a: &[i64], t0: i64, held: i64, shown: Option<&Reserve>, stater_key: [u8; 32], note: Option<&crate::exit::ExitNote>) -> Result<(Statement, PosWithdraw, Marked)> {
        self.check()?;
        if let Some(why) = self.legs_out_refusal(k) {
            return no(why);
        }
        if a.len() != self.x.legs.len() {
            return no("a leg out of several legs states one price a leg");
        }
        let rows = self.x.trace_without_at(a, k, t0);
        let tk = PosWithdraw::of_leg_out(side, amount, rows, k, &self.x.legs[k as usize - 1]);
        let b = self.bound_by(KIND_POSITION_WITHDRAW, side, t0, &stater_key);
        let m = b.legs_mark_next_tk(&tk, held, t0).ok_or_else(|| Error::Invalid("no margin of a side in the position falls below nothing".into()))?;
        let last = tk.rows[tk.rows.len() - 1];
        let outs = b.legs_mark_outs(&m, &last.h);
        let asked = m.gain.max(0);
        if let Some(why) = self.state_refusal_with(KIND_POSITION_WITHDRAW, t0, &tk, &outs, m.behind, asked, &stater_key, held, shown, note) {
            return no(format!("KpfBiStateLegsBehind refuses it: {why}"));
        }
        if !b.mark_end_right(&tk, &stater_key, &outs, held) {
            return no("its end is wrong (KpfBiAnswerWithdrawBehind): a stater in the position is not below its own line and keeps its floor on what stays, and a side behind leaves the side in the position at its line (docs/DESIGN-LEG-OUT.md, 13, question 5: the leg out waits while it is below it)");
        }
        let rh = shown.filter(|r| r.sid == self.sid_of(m.behind)).map(|r| r.held);
        let bond = self.bond_of_end_shown(KIND_POSITION_WITHDRAW, side, m.behind, asked, &stater_key, rh);
        if bond == i64::MAX {
            return no("its bond is beyond what is counted");
        }
        let st = Statement { position: b.hash(), dispute_period: self.x.dispute_period, max_delay: self.x.t.late_daa, kind: KIND_POSITION_WITHDRAW, t0, arg: tk.arg(), outs, bond, stater_key, held };
        Ok((st, tk, m))
    }

    /// The most `side` takes out by its own leg out of leg `k` at the prices `a` of `t0`: what it is due after its gain
    /// less its floor on what stays (`legs_mark_floor` of a piece of the whole leg); nothing for a side behind, or where
    /// it stands below its own line (review IR16-1), or where it is no leg out of this position.
    pub fn legs_mark_max_out(&self, side: i64, a: &[i64], t0: i64, k: i64) -> i64 {
        let Some((p, _)) = self.mark_sides() else { return 0 };
        if side != p || a.len() != self.x.legs.len() || self.legs_out_refusal(k).is_some() {
            return 0;
        }
        let rows = self.x.trace_without_at(a, k, t0);
        let Some(last) = rows.last() else { return 0 };
        let gp = if p == SIDE_A { last.gain } else { -last.gain };
        let due = self.margin_of(p) + gp;
        if due < self.mark_line(p, last) {
            return 0;
        }
        let l = &self.x.legs[k as usize - 1];
        let w = worth(l.size, a[k as usize - 1], l.scale);
        (due - self.legs_mark_floor(p, last, w).min(due)).max(0)
    }

    /// Review IR5-3 of a mark of several legs: the side behind, whose reserve a mark by `side` (in the position) at the
    /// prices `a` of `t0` shows, where the gain it asks of that reserve is beyond what the position holds (`held`) and
    /// the position's own bound; `None` where it shows none.
    pub fn legs_mark_shows(&self, side: i64, a: &[i64], t0: i64, held: i64) -> Option<i64> {
        let (p, q) = self.mark_sides()?;
        if side != p || a.len() != self.x.legs.len() {
            return None;
        }
        let g = self.x.trace_without_at(a, 0, t0).last()?.gain;
        let gp = if p == SIDE_A { g } else { -g };
        let base = self.x.a_margin.min(self.x.b_margin).max(self.x.counter_margin_of(side));
        (gp > base && gp > held).then_some(q)
    }

    /// The most `side` takes out by a mark of several legs that cuts leg `k` by `u` (0: none) at the prices `a` of `t0`:
    /// what it is due after its gain less its floor on what stays (`legs_mark_floor`); nothing for a side behind, or
    /// where it stands below its own line (review IR16-1).
    pub fn legs_mark_max_cut(&self, side: i64, a: &[i64], t0: i64, k: i64, u: i64) -> i64 {
        let Some((p, _)) = self.mark_sides() else { return 0 };
        if side != p || a.len() != self.x.legs.len() || (u != 0 && self.legs_part_refusal(k, u).is_some()) {
            return 0;
        }
        let rows = self.x.trace_without_at(a, 0, t0);
        let Some(last) = rows.last() else { return 0 };
        let gp = if p == SIDE_A { last.gain } else { -last.gain };
        let due = self.margin_of(p) + gp;
        if due < self.mark_line(p, last) {
            return 0;
        }
        let w = if u != 0 { worth(u, a[k as usize - 1], self.x.legs[k as usize - 1].scale) } else { 0 };
        (due - self.legs_mark_floor(p, last, w).min(due)).max(0)
    }

    // ------------------------------------------------------------ a step of several legs (build STEP-LEGS)

    /// Whether the side in the position, due `due` by the last row `last`, stands at its floor on what stays after a
    /// step whose piece is `w` and its fee (`KpfBiAnswerWithdrawBehind`'s step, of the last row's sums).
    fn legs_restores(&self, p: i64, due: i64, last: &Row, w: i64) -> bool {
        self.step_restores(p, due, last, w)
    }

    /// The due of `side` by the last row `last`: its margin and its whole gain (the fees to t0 among it).
    fn legs_due(&self, side: i64, last: &Row) -> Option<i64> {
        self.margin_of(side).checked_add(if side == SIDE_A { last.gain } else { last.gain.checked_neg()? })
    }

    /// Whether `side`, in the position with the other side behind, stands below its line on the whole by the trace `rows`
    /// (its due, its margin and its whole gain, below the maintenance less the tolerance of its notional with what it
    /// keeps whole): the other side's to liquidate or step.
    pub fn legs_below_line(&self, side: i64, rows: &[Row]) -> bool {
        let Some(last) = rows.last() else { return false };
        self.mark_sides().is_some_and(|(p, _)| p == side) && self.legs_due(side, last).is_some_and(|d| d < self.mark_line(side, last))
    }

    /// The least step of leg `k` of `side`, in the position with the other side behind, at the trace `rows` (a row a
    /// leg, cutting nothing; docs/DESIGN-LAYOUT-W3.md, 2.1 and "STEP-LEGS", SL.1): `None` where the side is not below its
    /// line on the whole, the position is none a step of several legs is applied on (`legs_mark_why`), or no cut of
    /// leg k restores.
    pub fn legs_least_step(&self, side: i64, k: i64, rows: &[Row]) -> Option<i64> {
        if !self.legs_markable() || rows.len() != self.x.legs.len() {
            return None;
        }
        let (p, _) = self.mark_sides()?;
        let l = (k >= 1).then(|| self.x.legs.get(k as usize - 1)).flatten()?;
        let row = rows[k as usize - 1];
        let last = rows[rows.len() - 1];
        let due = self.legs_due(p, &last)?;
        if p != side || due >= self.mark_line(p, &last) {
            return None;
        }
        least_of(l.size, &|u| self.legs_restores(p, due, &last, worth(u, row.a, l.scale)))
    }

    /// `KpfBiAnswerCloseLegsBehind`'s refusal of a whole liquidation of `side` by these rows (docs/DESIGN-LAYOUT-W3.md,
    /// "STEP-LEGS", SL.2): where the apply takes a step (four legs at the most, no two of one market), the whole's fee
    /// is above `STEP_FEE_MIN_BEHIND` and the deepest step where it is worth the most (`deepest_step_at`) leaves the side
    /// at its floor on what stays after its fee.
    pub fn legs_whole_refused(&self, side: i64, rows: &[Row]) -> bool {
        let legs = &self.x.legs;
        let n = legs.len();
        let Some(last) = rows.last() else { return false };
        if n > MARK_LEGS_MAX || (1..n).any(|i| legs[..i].iter().any(|l| l.market == legs[i].market)) {
            return false;
        }
        let (w, _) = deepest_step_at(legs, rows);
        if w <= 0 || rate_down(last.wa.max(last.wb), self.x.t.liq_fee_bps) <= STEP_FEE_MIN_BEHIND {
            return false;
        }
        self.legs_due(side, last).is_some_and(|due| self.legs_restores(side, due, last, w))
    }

    /// What a step of several legs writes (`KpfBiStateLegsBehind` of kind 3 with a cut): the part `tk` of the side in
    /// the position (`legs_mark_next_scripted`), its amount the fee, with the stater's time, the side behind's, at
    /// `step_time`.
    pub fn legs_step_next(&self, tk: &PosWithdraw, held: i64, t0: i64) -> Option<Marked> {
        let mut m = self.legs_mark_next_scripted(tk, held, t0)?;
        let t = step_time(t0, self.x.t.late_daa, self.x.dispute_period);
        if m.behind == SIDE_A {
            m.next.x.a_cooldown = t;
        } else {
            m.next.x.b_cooldown = t;
        }
        Some(m)
    }

    /// `KpfBiStateLegsBehind`'s refusals of a step of several legs (kind 3 that names no leg and cuts leg k): of the side
    /// in the position, one side behind, by the key of the side behind at its time; four legs at the most, a row a leg,
    /// leg k one of them; no piece least; `ns` the side behind and `asked` the side's gain where it won; its one output
    /// the position after (flag 3).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn legs_step_refusal(&self, t0: i64, tk: &PosWithdraw, outs: &Outs, ns: i64, asked: i64, stater_key: &[u8; 32], held: i64, shown: Option<&Reserve>) -> Option<&'static str> {
        if t0 < 0 || t0 >= crate::state::LOCK_TIME_THRESHOLD || t0 % 100 != 0 {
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
        let n = self.x.legs.len();
        if n > MARK_LEGS_MAX || self.x.count % MARK != n as i64 || tk.rows.len() != n || tk.skip != 0 {
            return Some("a step of several legs behind a reserve is of four legs at the most, a row a leg, naming no leg");
        }
        let k = tk.cut_k();
        if k < 1 || k > n as i64 {
            return Some("a step cuts leg k, one of the position's legs (said's 100..108, 1 to n)");
        }
        if let Some(why) = crate::either::piece_said_refusal(tk) {
            return Some(why);
        }
        if ns != q {
            return Some("the side behind is the one whose reserve a step moves");
        }
        let b = self.bound_by(KIND_POSITION_LIQUIDATE, side, t0, stater_key);
        let Some(m) = b.legs_step_next(tk, held, t0) else { return Some("no margin of a side in the position falls below nothing") };
        if asked != m.gain.max(0) {
            return Some("what a step asks of the reserve behind is the gain of the side in the position where it won, and nothing otherwise");
        }
        if *outs != b.legs_mark_outs(&m, &tk.rows[n - 1].h) {
            return Some("a step's one output is the position as it goes on (flag 3), computed from its last row");
        }
        None
    }

    /// `KpfBiAnswerWithdrawBehind` of a step of several legs: whether its end is right on this position as it binds it,
    /// holding `held` when stated (docs/DESIGN-LAYOUT-W3.md, 2.3 and "STEP-LEGS", SL.1): the stater the side behind's
    /// key, the side in the position below its line on the whole, u the least of leg k (at u it restores, at u - 1 not),
    /// the fee its amount, and the outputs.
    pub(crate) fn legs_step_end_right(&self, tk: &PosWithdraw, stater_key: &[u8; 32], outs: &Outs, held: i64) -> bool {
        let n = self.x.legs.len();
        let side = tk.side;
        let Some((p, q)) = self.mark_sides() else { return false };
        if tk.rows.len() != n || self.x.count % MARK != n as i64 || tk.skip != 0 || side != p || self.x.key_of(q) != Some(*stater_key) {
            return false;
        }
        let last = tk.rows[n - 1];
        let (u, k) = (tk.cut(), tk.cut_k());
        if last.g != self.x.legs_root() || last.wa < 0 || last.wb < 0 || held < self.pot() || u == 0 || k < 1 || k > n as i64 {
            return false;
        }
        let l = self.x.legs[k as usize - 1];
        if u < 0 || u >= l.size {
            return false;
        }
        let Some(due) = self.legs_due(p, &last) else { return false };
        if due >= self.mark_line(p, &last) || due - tk.amount < 0 {
            return false;
        }
        let (x, sc) = (tk.rows[k as usize - 1].a, tk.cut_scale());
        if sc <= 0 {
            return false;
        }
        let (Some(wu), Some(wv)) = (crate::bilateral::worth_checked(u, x, sc), u.checked_sub(1).and_then(|v| crate::bilateral::worth_checked(v, x, sc))) else { return false };
        if tk.amount != step_fee(wu, last.wa.max(last.wb), self.x.t.liq_fee_bps, STEP_FEE_MIN_BEHIND) || !self.legs_restores(p, due, &last, wu) || self.legs_restores(p, due, &last, wv) {
            return false;
        }
        let Some(m) = self.legs_step_next(tk, held, self.x.stated_t0(q)) else { return false };
        *outs == self.legs_mark_outs(&m, &last.h)
    }

    /// A step of several legs (docs/DESIGN-LAYOUT-W3.md, 2 and "STEP-LEGS"): the liquidation of `side`, in the position,
    /// at the prices `a` (one a leg) of `t0` by the key of the side behind, cutting leg `k` by the least that leaves it at
    /// its floor on what stays after the fee (`legs_least_step`); the fee its amount, paid to the stater at the apply
    /// with its bond. Refused where the side is not below its line, no cut of leg k restores, the apply takes no step of
    /// this position, or `KpfBiStateLegsBehind` or its end refuses it.
    #[allow(clippy::too_many_arguments)]
    pub fn legs_stepped_by(&self, side: i64, k: i64, a: &[i64], t0: i64, held: i64, shown: Option<&Reserve>) -> Result<(Statement, PosWithdraw, Marked)> {
        if let Some(why) = self.legs_mark_why() {
            return no(why);
        }
        if a.len() != self.x.legs.len() {
            return no("a step of several legs states one price a leg");
        }
        let rows = self.x.trace_without_at(a, 0, t0);
        let u = self.legs_least_step(side, k, &rows).ok_or_else(|| Error::Invalid("the side is not below its line in the position with the other side behind, or no cut of this leg leaves it at its floor on what stays: no step of this leg".into()))?;
        let (st, tk, m) = self.legs_step_stated(side, k, u, a, t0, held, shown)?;
        if !self.bound_by(KIND_POSITION_LIQUIDATE, side, t0, &st.stater_key).legs_step_end_right(&tk, &st.stater_key, &st.outs, held) {
            return no("its end would be answered wrong at the prices it states");
        }
        Ok((st, tk, m))
    }

    /// The step of `side` cutting leg `k` by `u` at the prices `a` of `t0` as `KpfBiStateLegsBehind` takes it, its amount
    /// the fee of that cut: not held to its end (a test states the least and the cuts beside it).
    #[allow(clippy::too_many_arguments)]
    pub fn legs_step_stated(&self, side: i64, k: i64, u: i64, a: &[i64], t0: i64, held: i64, shown: Option<&Reserve>) -> Result<(Statement, PosWithdraw, Marked)> {
        self.check()?;
        if let Some(why) = self.legs_part_refusal(k, u) {
            return no(why);
        }
        if a.len() != self.x.legs.len() {
            return no("a step of several legs states one price a leg");
        }
        let (_, q) = self.mark_sides().ok_or_else(|| Error::Invalid("a step is of a position with one side behind".into()))?;
        let stater_key = self.x.key_of(q).ok_or_else(|| Error::Invalid("the side behind's key".into()))?;
        let l = self.x.legs[k as usize - 1];
        let rows = self.x.trace_cut_at(a, t0, k, u);
        let last = rows[rows.len() - 1];
        let fee = step_fee(worth(u, rows[k as usize - 1].a, l.scale), last.wa.max(last.wb), self.x.t.liq_fee_bps, STEP_FEE_MIN_BEHIND);
        let tk = PosWithdraw::of_cut(side, fee, rows, k, l.scale, u);
        let b = self.bound_by(KIND_POSITION_LIQUIDATE, side, t0, &stater_key);
        let m = b.legs_step_next(&tk, held, t0).ok_or_else(|| Error::Invalid("the step leaves the side's margin below nothing".into()))?;
        let outs = b.legs_mark_outs(&m, &last.h);
        let asked = m.gain.max(0);
        if let Some(why) = self.state_refusal(KIND_POSITION_LIQUIDATE, t0, &tk, &outs, q, asked, &stater_key, held, shown) {
            return no(format!("KpfBiStateLegsBehind refuses it: {why}"));
        }
        let rh = shown.filter(|r| r.sid == self.sid_of(q)).map(|r| r.held);
        let bond = self.bond_of_end_shown(KIND_POSITION_LIQUIDATE, side, q, asked, &stater_key, rh);
        if bond == i64::MAX {
            return no("its bond is beyond what is counted");
        }
        Ok((Statement { position: b.hash(), dispute_period: self.x.dispute_period, max_delay: self.x.t.late_daa, kind: KIND_POSITION_LIQUIDATE, t0, arg: tk.arg(), outs, bond, stater_key, held }, tk, m))
    }

    /// The legs in the order the tool steps them (docs/DESIGN-LAYOUT-W3.md, 2.1): by what each adds to either side's
    /// notional in the trace `rows`, the largest first, the first of equals first (cutting the largest narrows the
    /// side's exposure most, where a smaller leg may be its hedge).
    pub fn legs_step_order(rows: &[Row]) -> Vec<i64> {
        let mut order: Vec<(i64, i64)> = rows
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let before = if i == 0 { Row::ZERO } else { rows[i - 1] };
                ((r.wa - before.wa).max(r.wb - before.wb), i as i64 + 1)
            })
            .collect();
        order.sort_by(|x, y| y.0.cmp(&x.0).then(x.1.cmp(&y.1)));
        order.into_iter().map(|(_, k)| k).collect()
    }

    /// What the other side's tool states on `side` of a position of several legs behind a reserve at the prices `a` of
    /// `t0` (docs/DESIGN-LAYOUT-W3.md, 2.1 and "STEP-LEGS", SL.1): the least step of the largest leg whose step restores
    /// (`legs_step_order`), else the whole (where no step restores, the apply takes none, or none can be stated).
    /// `Ok(None)` where the side is not below its line.
    pub fn legs_liq_or_step(&self, side: i64, a: &[i64], t0: i64, held: i64, shown: Option<&Reserve>) -> Result<Option<(Statement, PosWithdraw, Option<EitherEnd>)>> {
        if a.len() != self.x.legs.len() {
            return no("a liquidation of several legs states one price a leg");
        }
        let rows = self.x.trace_without_at(a, 0, t0);
        if !self.legs_below_line(side, &rows) {
            return Ok(None);
        }
        for k in Either::legs_step_order(&rows) {
            if self.legs_least_step(side, k, &rows).is_some() {
                if let Ok((st, tk, _)) = self.legs_stepped_by(side, k, a, t0, held, shown) {
                    return Ok(Some((st, tk, None)));
                }
            }
        }
        let (st, tk, e) = match shown {
            Some(r) => self.ends_by_shown(KIND_POSITION_LIQUIDATE, side, a, t0, held, r)?,
            None => self.ends_by(KIND_POSITION_LIQUIDATE, side, a, t0, held)?,
        };
        Ok(Some((st, tk, Some(e))))
    }
}

/// Each leg's row in the reserve `rs`: its market's (`None` where a leg is in no row, or two legs share one).
pub fn legs_rows_of(rs: &Reserve, legs: &[XLeg]) -> Option<Vec<usize>> {
    let at: Vec<usize> = legs.iter().map(|l| rs.rows.iter().take(RESERVE_ROWS).position(|x| x.head() == RowHead::of(l))).collect::<Option<_>>()?;
    (1..at.len()).all(|i| !at[..i].contains(&at[i])).then_some(at)
}

/// The legs' rows as `KpfBiApplyWithdrawLegsBehind` reads its argument `r`: two bits a leg, the first leg's lowest.
pub fn rows_packed(at: &[usize]) -> i64 {
    at.iter().enumerate().map(|(i, r)| (*r as i64) << (2 * i)).sum()
}

/// The mark's test and what it writes to the reserve `rs` behind side `q` of the legs `legs` (their holding fees
/// `fees`, one a leg or none), each in its row `at`, the rows stating the prices `prices`, A's whole gain `ga` and the
/// second chain `h` at the last, marked at `t0`, leg `k` cut by `u` (0: none), the reserve paying `fa` of a ticket's
/// fee of its side (`KpfBiApplyWithdrawLegsBehind.apply`'s arithmetic). For each leg: its notional at its entry `we`
/// and at its price `wp`, rounded down; A's gain by the price and by the fee to `t0`; the floors less the leg's floor
/// at its entry (rounded down) and more at its price (rounded up); of the cut leg the piece (u at its price) out of its
/// row, the floors (its floor and, where the reserve pays the fee, its bound), the ledger's gross and the basis (a
/// long's rounded down, a short's up), as a payer takes a leg out at the new entry; its row's entries moved by its move
/// less the piece, not below nothing. The floors, summed so, not below nothing. The test of the rows: each row with
/// none of the legs whole, of either side, and the rest of each leg's row on that leg's side, `x` (each its net's part
/// of what its legs were entered at, rounded up), would ask as much of that as the move asks of the legs' notional at
/// their entries (`wet`, a sompi more): `x G / wet`, G the reserve's loss by the prices, or beyond the legs' floor its
/// whole loss less the lesser of the fees' bound and the floor's part of the entries where larger (`mark_move`). The
/// reserve after (its held by its whole gain less `fa`, its basis by its gain by the prices) and its side's whole gain;
/// `LegsRefused::Apply` where the script fails, `LegsRefused::Back` where it gives the position back.
#[allow(clippy::too_many_arguments)]
pub fn mark_test_legs(rs: &Reserve, q: i64, legs: &[XLeg], fees: &[Option<HoldingFee>], t0: i64, at: &[usize], prices: &[i64], ga_said: i64, h_said: &[u8; 32], k: i64, u: i64, fa: i64) -> std::result::Result<(Reserve, i64), LegsRefused> {
    mark_test_legs_piece(rs, q, legs, fees, t0, at, prices, ga_said, h_said, k, u, false, fa)
}

/// `mark_test_legs` of a mark that takes leg `k` out whole where `out` (docs/DESIGN-LEG-OUT.md, 4.2: said's 16..24 names
/// it; `u` is not read, as the script reads the leg's size): the piece is all its units, as a payer takes a leg out at the new entry, and the second
/// chain passes the leg by. Else the part of `u` units of leg `k` (0: none).
#[allow(clippy::too_many_arguments)]
pub fn mark_test_legs_piece(rs: &Reserve, q: i64, legs: &[XLeg], fees: &[Option<HoldingFee>], t0: i64, at: &[usize], prices: &[i64], ga_said: i64, h_said: &[u8; 32], k: i64, u: i64, out: bool, fa: i64) -> std::result::Result<(Reserve, i64), LegsRefused> {
    use LegsRefused::{Apply, Back};
    let n = legs.len();
    if !(2..=MARK_LEGS_MAX).contains(&n) || at.len() != n || prices.len() != n || (!fees.is_empty() && fees.len() != n) {
        return Err(Apply("a mark of several legs behind a reserve is of two to four legs, a row and a price each"));
    }
    let fb = floor_bps(&rs.t);
    let down = |w: i64| (w / BPS) * fb + ((w % BPS) * fb) / BPS;
    let up = |w: i64| (w / BPS) * fb + ((w % BPS) * fb + BPS - 1) / BPS;
    let mut s = *rs;
    let mut fl = rs.floors();
    let (mut gp, mut gq, mut bd, mut wet, mut x, mut ga) = (0i64, 0i64, 0i64, 0i64, 0i64, 0i64);
    let mut h2 = [0u8; 32];
    for (i, l) in legs.iter().enumerate() {
        let r = at[i];
        if r >= RESERVE_ROWS || at[..i].contains(&r) {
            return Err(Apply("each leg is in its own row of the reserve: two legs of one market are not applied (net them first)"));
        }
        let row = rs.rows[r];
        if row.head() != RowHead::of(l) {
            return Err(Apply("a leg is not in the reserve's row shown for it"));
        }
        if (l.dir != LONG && l.dir != SHORT) || l.scale <= 0 || l.size <= 0 || l.entry <= 0 || prices[i] <= 0 {
            return Err(Apply("a futures leg, of a scale, units and an entry above nothing, at a price above nothing"));
        }
        let (sc, size, e2) = (l.scale, l.size, prices[i]);
        let (we, wp) = (worth(size, l.entry, sc), worth(size, e2, sc));
        let mut g1 = wp - we;
        if l.dir != LONG {
            g1 = -g1;
        }
        let f = fees.get(i).copied().flatten();
        let (gf, next_fee) = match f {
            Some(f) => {
                bd += f.day(l) * FEE_HELD_DAYS;
                (f.a_gain(l, t0), Some(f.paid_to(l, t0).1))
            }
            None => (0, None),
        };
        ga += g1 + gf;
        let uu = if i as i64 + 1 == k { if out { size } else { u } } else { 0 };
        if uu != 0 && (uu <= 0 || uu > size || (uu == size && !out)) {
            return Err(Apply("a part cuts 1 to n - 1 units of leg k"));
        }
        if uu < size {
            h2 = blake2b(&[&h2[..], &crate::bilateral::fee_leg_bytes(&XLeg { entry: e2, size: size - uu, ..*l }, next_fee.as_ref())].concat());
        }
        if q == SIDE_B {
            gp -= g1;
            gq -= g1 + gf;
        } else {
            gp += g1;
            gq += g1 + gf;
        }
        {
            // (The rest of the leg's row on the leg's side.)
            let ul = units_as(q, l);
            let g2 = row.gross - size;
            let mut a2 = row.net - ul;
            let e3 = (row.entered - we).max(0);
            if (a2 > 0) != (ul > 0) {
                a2 = 0;
            }
            let a2 = a2.abs();
            if g2 > 0 && a2 > 0 {
                x = x.saturating_add(net_part(e3, a2, g2).unwrap_or(i64::MAX));
            }
        }
        wet += we;
        fl = fl - down(we) + up(wp);
        let wu = worth(uu, e2, sc);
        let bu = match f {
            Some(f) if (f.a_pays(l) == (q == SIDE_A)) => worth(uu, f.fee.saturating_abs(), sc) * FEE_HELD_DAYS,
            _ => 0,
        };
        fl = fl - down(wu) - bu;
        let (du, pb) = if units_as(q, l) > 0 { (uu, -wu - bu) } else { (-uu, wu - bu + ((uu % sc) * (e2 % sc) % sc != 0) as i64) };
        s.basis += pb;
        let ent = (row.entered + wp - we - wu).max(0);
        s.rows[r].net = row.net - du;
        s.rows[r].gross = row.gross - uu;
        s.rows[r].entered = ent;
        // (A row left with no unit is the empty row, as a payer leaves it, its entries nothing: a leg out may take a row's
        // last leg, after a part or a step left its entries a sompi above the leg's (review IR23-3). A row that keeps a
        // unit keeps its head: review IR23-2.)
        if s.rows[r].gross == 0 {
            s.rows[r] = ReserveRow { net: s.rows[r].net, entered: 0, ..ReserveRow::EMPTY };
        }
    }
    let fl = fl.max(0);
    for (i, row) in rs.rows.iter().enumerate().take(RESERVE_ROWS) {
        if !at.contains(&i) && row.gross > 0 && row.net != 0 {
            x = x.saturating_add(net_part(row.entered, row.net.abs(), row.gross).unwrap_or(i64::MAX));
        }
    }
    if ga != ga_said || *h_said != h2 {
        return Err(Back("the last row does not state the legs' move at their prices, their fees to the mark's time, and the legs at their new entries and clocks"));
    }
    if rs.called != 0 {
        return Err(Back("the reserve is called: a mark is given back, and the side closes"));
    }
    let free = rs.held + gq - fa - rs.owed - fl;
    if free < 0 {
        return Err(Back("the reserve would not hold what it owes and its floors, the legs' at their new entries (and a ticket's fee it pays): a mark never takes a floor"));
    }
    if gq < 0 {
        let pg = mark_move(gp, gq, down(wet), bd);
        let m = (wet + 1).max(x) / 3_000_000_000 + 1;
        let (a3, s3) = (x / m, wet / m + 1);
        if a3 > 0 && (pg / s3 > free / a3 || (pg / s3).saturating_mul(a3).saturating_add(((pg % s3) * a3) / s3) > free) {
            return Err(Back("the reserve would not hold free the same move for every other row it keeps, of either side (docs/DESIGN-MARK-LIVE.md, 3.5; review IR11-2): a mark pays from free coins only, and the side closes"));
        }
    }
    s.held += gq - fa;
    s.basis += gp;
    Ok((s.with_floors(fl), gq))
}

/// `KpfBiApplyWithdrawLegsBehind.apply` of the mark `st` (its trace `tk`) on `bound`, the position of several legs as it
/// binds it, with the reserve `rs` behind its side behind: applied where `mark_test_legs` passes, the position given
/// back where it gives it back; refused where no apply is valid (`back` gives it back one grid step after it could
/// first be applied). A step (kind 3 with a cut, flag 3) is applied as a part of the side in the position, its fee
/// paid to the stater with its bond (docs/DESIGN-LAYOUT-W3.md, "STEP-LEGS", SL.1). `MarkApplied::row` holds the legs'
/// rows packed (`rows_packed`).
pub fn mark_applied_legs(bound: &Either, tk: &PosWithdraw, st: &Statement, rs: &Reserve) -> Result<MarkApplied> {
    let n = bound.x.legs.len();
    let (_, q) = bound.mark_sides().ok_or_else(|| Error::Invalid("a mark of several legs has one side behind its reserve and the other in the position".into()))?;
    let step = is_step(st.kind, tk);
    if (st.kind != KIND_POSITION_WITHDRAW && !step) || !st.outs.is_mark() || bound.hash() != st.position || tk.arg() != st.arg || tk.rows.len() != n || !(2..=MARK_LEGS_MAX).contains(&n) {
        return no("the statement is not a mark or a step of several legs on this position (as it binds it)");
    }
    if rs.sid != bound.sid_of(q) || rs.dispute_period != 0 {
        return no("the reserve shown is not the one behind the side behind, of a bilateral registry");
    }
    let at = legs_rows_of(rs, &bound.x.legs).ok_or_else(|| Error::Invalid("each leg is in its own row of the reserve: a leg in no row, or two legs of one market (net them first)".into()))?;
    let fees: Vec<Option<HoldingFee>> = (0..n).map(|i| bound.x.fee_of(i)).collect();
    let prices: Vec<i64> = tk.rows.iter().map(|r| r.a).collect();
    let last = tk.rows[n - 1];
    // (A side behind pays its ticket's fee out of its reserve: docs/DESIGN-LAYOUT-W3.md 4.1.)
    let fa = if tk.side == q { tk.amount } else { 0 };
    let packed = rows_packed(&at) as usize;
    // (A leg out, docs/DESIGN-LEG-OUT.md 4.2: its leg's piece is all its units.)
    let (k, u, _) = tk.piece();
    match mark_test_legs_piece(rs, q, &bound.x.legs, &fees, st.t0, &at, &prices, last.gain, &last.h, k, u, tk.skip > 0, fa) {
        Ok((after, gq)) => {
            let m = if step { bound.legs_step_next(tk, st.held, st.t0) } else { bound.legs_mark_next_scripted(tk, st.held, st.t0) }.ok_or_else(|| Error::Invalid("the mark's margins".into()))?;
            Ok(MarkApplied { whole: true, why: None, position: m.next, value: st.outs.list()[0].value, reserve: after, row: packed, moved: gq - fa, to_stater: tk.amount + st.bond })
        }
        Err(LegsRefused::Apply(why)) => no(format!("{why}: KpfBiApplyWithdrawLegsBehind refuses to run; one grid step after the mark could first be applied anyone gives it back (`back`, no reserve shown)")),
        Err(LegsRefused::Back(why)) => Ok(MarkApplied { whole: false, why: Some(why), position: mark_given_back_by(bound, &st.stater_key, st.t0), value: st.held, reserve: *rs, row: packed, moved: 0, to_stater: st.bond }),
    }
}
