//! Build LEGS of docs/DESIGN-LAYOUT-W3.md (item 2 behind a reserve, item 3's part of several legs): a mark, a part and a
//! ticket's part of a position of 249 bytes of two to four legs, one side behind its reserve (cells a and b), stated by
//! `KpfBiStateLegsBehind` (kind 2), answered at point 0 by `KpfBiAnswerWithdrawBehind`, and applied with the reserve by
//! `KpfBiApplyWithdrawLegsBehind`, each leg in its own row of the reserve (one market a row), or the position given back.
//! Every amount the scripts check is computed here with their integer arithmetic.

use crate::bilateral::{fee_leg_bytes, liq_of, part_least_refusal, part_notional, part_paid, rate_up, worth, Bilateral, HoldingFee, MARK, PAY_MIN};
use crate::committee::blake2b;
use crate::cross::{XLeg, SIDE_A, SIDE_B};
use crate::either::*;
use crate::error::{Error, Result};
use crate::reserve::{Reserve, RowHead, RESERVE_ROWS};
use crate::state::{BPS, LOCK_TIME_THRESHOLD, LONG, SHORT};
use crate::thin::{Cut, Outs, PosWithdraw, Row, Statement, KIND_POSITION_LIQUIDATE, KIND_POSITION_WITHDRAW};

/// The most legs a mark of a position of several legs behind a reserve takes (`KpfBiApplyWithdrawLegsBehind.LEGS_MAX`):
/// one a row of the reserve, which has four.
pub const MARK_LEGS_MAX: usize = 4;

fn no<T>(why: impl Into<String>) -> Result<T> {
    Err(Error::Invalid(why.into()))
}

/// Each leg's row in the reserve `rs` (its market's, by its head), as `KpfBiApplyWithdrawLegsBehind` is shown them:
/// `None` where a leg is in no row, or two legs are in one (two legs of one market: the tool nets them first).
pub fn legs_rows(rs: &Reserve, legs: &[XLeg]) -> Option<Vec<usize>> {
    let mut v: Vec<usize> = vec![];
    for l in legs {
        let r = rs.rows.iter().take(RESERVE_ROWS).position(|x| x.head() == RowHead::of(l))?;
        if v.contains(&r) {
            return None;
        }
        v.push(r);
    }
    Some(v)
}

/// The apply's argument `r` of the rows `rows`: two bits a leg, from the first.
pub fn rows_code(rows: &[usize]) -> i64 {
    rows.iter().rev().fold(0i64, |c, r| c * 4 + *r as i64)
}

impl Either {
    /// Whether a mark of several legs is of this position (build LEGS): two to four legs, as many as its count says,
    /// one side behind alone (cell c of several legs is not built: its apply would show two reserves and weigh near a
    /// block's transient mass, docs/DESIGN-LAYOUT-W3.md 3.3).
    pub fn markable_legs(&self) -> bool {
        self.x.legs.len() <= MARK_LEGS_MAX && self.legs_behind_one()
    }

    /// Whether a mark or a step of several legs of this position is judged as `KpfBiStateLegsBehind` and
    /// `KpfBiAnswerWithdrawBehind` take it: two to six legs, as many as its count says, one side behind. The scripts read
    /// no reserve, so they take five and six legs too; only the apply holds four at the most (`markable_legs`, which the
    /// tool asks before it states one), and gives the rest back.
    pub fn legs_behind_one(&self) -> bool {
        let n = self.x.legs.len();
        (2..=LEGS_MAX).contains(&n) && self.x.count % MARK == n as i64 && self.mark_sides().is_some()
    }

    /// Why a mark of several legs is refused here for its markets (`None`: each leg is of a market of its own): two legs
    /// of one market are one row of the reserve behind, which the apply holds to one leg (docs/DESIGN-LAYOUT-W3.md,
    /// 3.2), so the tool nets them first.
    pub fn legs_market_refusal(&self) -> Option<&'static str> {
        let heads: Vec<RowHead> = self.x.legs.iter().map(RowHead::of).collect();
        let shared = heads.iter().enumerate().any(|(i, h)| heads[..i].contains(h));
        shared.then_some("two legs of one market: a mark of several legs takes one leg a market, each in its own row of the reserve; net them first (`leg net`)")
    }

    /// Why the cut `c` is no part of this position of several legs (`None`: it is one): leg k a futures leg of it, cut by
    /// 1 to n - 1 of its n units, of its scale (the row answers' test).
    pub fn part_refusal_legs(&self, c: &Cut) -> Option<&'static str> {
        if !self.markable_legs() {
            return Some("a part of several legs is of a position of two to four legs with one side behind its reserve (docs/DESIGN-LAYOUT-W3.md, 3.3)");
        }
        self.x.cut_refusal_of(c)
    }

    /// What a mark of several legs by `side` taking out `amount`, cutting as `cut` says (none: nothing), with the trace
    /// `rows` (a row a leg) writes, `self` as the statement binds it, the position holding `held`, stated at `t0`
    /// (`KpfBiStateLegsBehind` of kind 2): every leg entered again at its row's price, the cut leg with `n - u` units, a
    /// fee leg's clock moved by the whole ticks to `t0`; the margin of the side in the position moved by its gain at the
    /// last row and less the amount where it states; both counter margins scaled to the notional that stays; the other
    /// side's time raised; where the side behind states a part, the side in the position paid its margin on the cut
    /// notional. `None` where it is no such mark or a margin would fall below nothing.
    pub fn mark_next_legs(&self, side: i64, amount: i64, cut: Option<Cut>, rows: &[Row], held: i64, t0: i64) -> Option<Marked> {
        if !self.markable_legs() {
            return None;
        }
        self.legs_next(side, amount, cut, rows, held, t0)
    }

    /// `mark_next_legs` of a position the scripts judge (`legs_behind_one`: two to six legs).
    fn legs_next(&self, side: i64, amount: i64, cut: Option<Cut>, rows: &[Row], held: i64, t0: i64) -> Option<Marked> {
        let n = self.x.legs.len();
        if !self.legs_behind_one() || rows.len() != n {
            return None;
        }
        let (p, q) = self.mark_sides()?;
        let last = *rows.last()?;
        let gp = if p == SIDE_A { last.gain } else { last.gain.checked_neg()? };
        let mut mp = self.margin_of(p).checked_add(gp)?;
        if side == p {
            mp = mp.checked_sub(amount)?;
        }
        if mp < 0 {
            return None;
        }
        let mut next = self.clone();
        let fees = self.x.fees.clone();
        next.x.legs = self.x.legs.iter().zip(rows).enumerate().map(|(i, (l, r))| XLeg { entry: r.a, size: l.size - cut.filter(|c| c.k == i as i64 + 1).map(|c| c.u).unwrap_or(0), ..*l }).collect();
        if !fees.is_empty() {
            next.x.fees = (0..n).map(|i| self.x.fee_of(i).map(|f| f.paid_to(&self.x.legs[i], t0).1)).collect();
        }
        next.x = next.x.raised(3 - side, t0);
        if p == SIDE_A {
            next.x.a_margin = mp;
        } else {
            next.x.b_margin = mp;
        }
        let (mut paid, mut u) = (0, 0);
        if let Some(c) = cut.filter(|c| c.u != 0) {
            let (w, nt) = part_notional(rows, &c)?;
            u = c.u;
            (next.x.a_counter_margin, next.x.b_counter_margin) = self.x.cut_asks(nt, w);
            if side != p {
                paid = part_paid(mp, nt, w);
                if p == SIDE_A {
                    next.x.a_margin -= paid;
                } else {
                    next.x.b_margin -= paid;
                }
            }
        }
        let value = held.checked_add(gp)?.checked_sub(amount)?.checked_sub(paid)?;
        Some(Marked { next, value, behind: q, gain: gp, amount, cut: u, paid })
    }

    /// The floor of `p`, a side in the position, on what stays after the cut `cut` by the rows `rows`
    /// (`KpfBiAnswerWithdrawBehind`; none: the whole position): the maintenance and the tolerance of its notional at the
    /// last row less the piece's at row k's price, rounded up, with what it keeps whole, or the counter margin the other
    /// side asked of it, scaled to the notional that stays, where that is more.
    pub fn mark_floor_rows(&self, p: i64, rows: &[Row], cut: Option<Cut>) -> i64 {
        let Some(last) = rows.last() else { return 0 };
        let (ws, es) = last.asked(p);
        let t = &self.x.t;
        let Some((w, nt)) = cut.and_then(|c| part_notional(rows, &c)) else {
            return (rate_up(ws, t.mmr_bps + t.g_bps) + es).max(self.x.counter_margin_of(p));
        };
        let (ca, cb) = self.x.cut_asks(nt, w);
        (rate_up(ws - w, t.mmr_bps + t.g_bps) + es).max(if p == SIDE_A { cb } else { ca })
    }

    /// `KpfBiAnswerWithdrawBehind` of a mark of several legs on this position as the statement binds it, of the time
    /// `t0`: the trace a row a leg, its last row's chain the legs', the stater the side's key (or, of a part of the side
    /// in the position, any key: a ticket's), the amount nothing or a payment (nothing for the side behind, and nothing
    /// only of a side that won at least the least gain, or of a part), the stater in the position not below its own
    /// line on the whole position and keeping its floor on what stays, the side behind leaving the side in the position
    /// above its line, and `outs` exactly the position after (flag 3).
    pub fn mark_end_right_legs(&self, tk: &PosWithdraw, stater_key: &[u8; 32], outs: &Outs, held: i64, t0: i64) -> bool {
        let side = tk.side;
        let n = self.x.legs.len();
        if tk.rows.len() != n || self.x.count % MARK != n as i64 || tk.skip != 0 || (side != SIDE_A && side != SIDE_B) {
            return false;
        }
        let both = self.mark_both();
        let Some((p, q)) = (if both { Some((3 - side, side)) } else { self.mark_sides() }) else { return false };
        let row = *tk.rows.last().expect("n rows");
        let u = tk.cut();
        let cut = tk.cut_of();
        if cut.map(|c| part_notional(&tk.rows, &c)) == Some(None) {
            return false;
        }
        let keyed = self.x.key_of(side) == Some(*stater_key) || (u != 0 && side == p);
        if row.g != self.x.legs_root() || row.wa < 0 || row.wb < 0 || held < self.pot() || !keyed {
            return false;
        }
        let t = &self.x.t;
        let gp = if p == SIDE_A { row.gain } else { -row.gain };
        let due = self.margin_of(p) + if both { 0 } else { gp };
        let mp = due - if side == p { tk.amount } else { 0 };
        if mp < 0 || (tk.amount != 0 && tk.amount < PAY_MIN) || (side == q && tk.amount != 0) {
            return false;
        }
        let mine = if side == q { -gp } else { gp };
        if tk.amount == 0 && u == 0 && mine < rate_up(row.wa.max(row.wb), t.g_bps).max(SETTLE_LEAST) {
            return false;
        }
        if side == p {
            if due < self.mark_line(p, &row) || due - tk.amount < self.mark_floor_rows(p, &tk.rows, cut).min(due) {
                return false;
            }
        } else if !both && mp < self.mark_line(p, &row) {
            return false;
        }
        if both {
            // (Cell c of several legs is not built: no statement writes one, and its outputs are not computed here.)
            return false;
        }
        let Some(m) = self.mark_next_legs_said(side, tk.amount, cut, &tk.rows, held, t0) else { return false };
        *outs == self.mark_outs(&m, &row.h)
    }

    /// `mark_next_legs` as the answer computes it: no refusal of the cut's fit (the row answers hold it), the piece's
    /// notional by the scale said, of two to six legs (`legs_behind_one`: the scripts that judge it take them).
    pub(crate) fn mark_next_legs_said(&self, side: i64, amount: i64, cut: Option<Cut>, rows: &[Row], held: i64, t0: i64) -> Option<Marked> {
        match cut {
            Some(c) if c.k >= 1 && c.k as usize <= self.x.legs.len() && c.u > 0 && c.u < self.x.legs[c.k as usize - 1].size => self.legs_next(side, amount, Some(c), rows, held, t0),
            Some(c) => {
                let (w, nt) = part_notional(rows, &c)?;
                let mut m = self.legs_next(side, amount, None, rows, held, t0)?;
                let (p, _) = self.mark_sides()?;
                (m.next.x.a_counter_margin, m.next.x.b_counter_margin) = self.x.cut_asks(nt, w);
                if side != p {
                    let paid = part_paid(m.next.margin_of(p), nt, w);
                    if p == SIDE_A {
                        m.next.x.a_margin -= paid;
                    } else {
                        m.next.x.b_margin -= paid;
                    }
                    m.paid = paid;
                    m.value -= paid;
                }
                m.cut = c.u;
                Some(m)
            }
            None => self.legs_next(side, amount, None, rows, held, t0),
        }
    }

    /// `KpfBiStateLegsBehind`'s refusals of a mark (kind 2) of several legs (`None`: taken): one side behind, the side
    /// behind `ns`, `asked` the gain of the side in the position where it won, nothing otherwise; a row a leg; a cut of
    /// any leg k; `ticket`: through the side's ticket, by any key.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn mark_refusal_legs(&self, t0: i64, tk: &PosWithdraw, outs: &Outs, ns: i64, asked: i64, stater_key: &[u8; 32], held: i64, shown: Option<&Reserve>, ticket: bool) -> Option<&'static str> {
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
        if !self.markable_legs() {
            return Some("a mark of several legs is of two to four legs with one side behind its reserve: with both behind it is not built (docs/DESIGN-LAYOUT-W3.md, 3.3)");
        }
        if tk.rows.len() != self.x.legs.len() || tk.skip != 0 || (tk.leave.is_some() && tk.cut() == 0) {
            return Some("a mark of several legs shows a row a leg and names no leg that leaves");
        }
        if let Some(c) = tk.cut_said().filter(|c| c.u != 0 || c.k != 0) {
            if let Some(why) = self.part_refusal_legs(&c) {
                return Some(why);
            }
            let Some((w, nt)) = part_notional(&tk.rows, &c) else { return Some("the piece's notional passes what is counted") };
            if let Some(why) = part_least_refusal(w, nt, self.x.t.g_bps) {
                return Some(why);
            }
        }
        let Some((_, q)) = self.mark_sides() else { return Some("a mark of several legs is of a position with one side behind its reserve") };
        if ns != q {
            return Some("the side behind is the one whose reserve a mark moves");
        }
        if tk.amount != 0 && tk.amount < PAY_MIN {
            return Some("a mark takes out nothing (it settles only) or 0.1 KAS at the least");
        }
        if self.behind(side) && tk.amount != 0 {
            return Some("a side behind takes nothing out of the position: it marks to bank its gain in its reserve");
        }
        let b = self.bound_by(KIND_POSITION_WITHDRAW, side, t0, stater_key);
        let Some(m) = b.mark_next_legs(side, tk.amount, tk.cut_of(), &tk.rows, held, t0) else { return Some("no margin of a side in the position falls below nothing") };
        if asked != m.gain.max(0) {
            return Some("what a mark asks of the reserve behind is the gain of the side in the position where it won, and nothing otherwise");
        }
        if *outs != b.mark_outs(&m, &tk.rows[tk.rows.len() - 1].h) {
            return Some("a mark's one output is the position as it goes on (flag 3), computed from its last row");
        }
        let base = self.x.a_margin.min(self.x.b_margin).max(self.x.counter_margin_of(side));
        if self.x.key_of(ns) != Some(*stater_key) && asked > base && asked > held && shown.is_none() {
            return Some("a side's own statement whose note asks the other side's reserve more than the position holds shows that reserve (review IR5-3): give it");
        }
        None
    }

    /// The mark of several legs by `side`, taking out `amount` (nothing: it settles only), cutting as `cut` says (none:
    /// nothing; a part of leg k), at the prices `a` (one a leg, each its market's) of `t0`, the position holding `held`;
    /// `shown` the reserve behind, where the gain it is asked is beyond what the position holds. Refused where
    /// `KpfBiStateLegsBehind` or the end refuses it.
    #[allow(clippy::too_many_arguments)]
    pub fn marked_legs_by(&self, side: i64, amount: i64, cut: Option<Cut>, a: &[i64], t0: i64, held: i64, shown: Option<&Reserve>) -> Result<(Statement, PosWithdraw, Marked)> {
        self.check()?;
        let stater_key = self.x.key_of(side).ok_or_else(|| Error::Invalid("a mark is of side a (1) or b (2)".into()))?;
        if a.len() != self.x.legs.len() {
            return no("a mark of several legs states one price a leg");
        }
        if let Some(why) = self.legs_market_refusal() {
            return no(why);
        }
        if let Some(c) = cut {
            if let Some(why) = self.part_refusal_legs(&c) {
                return no(why);
            }
        }
        let rows = self.x.trace_cut_at(a, t0, cut);
        let tk = PosWithdraw::of_cut(side, amount, rows, cut);
        let b = self.bound(KIND_POSITION_WITHDRAW, side, t0);
        let m = b.mark_next_legs(side, amount, cut, &tk.rows, held, t0).ok_or_else(|| Error::Invalid(if self.markable_legs() { "no margin of a side in the position falls below nothing".into() } else { "a mark of several legs is of two to four legs with one side behind its reserve (docs/DESIGN-LAYOUT-W3.md, 3.3)".into() }))?;
        self.stated_legs(side, &stater_key, t0, held, shown, None, b, tk, m)
    }

    /// A ticket's part of several legs (docs/DESIGN-LAYOUT-W3.md, 4): the part of leg k of `side`, a side in the
    /// position, by `u` units, the units of the level of the ticket `n` that fires (its leg k), at the prices `a` of
    /// `t0`, stated by `stater_key` (any key) through the ticket: its amount the ticket's fee, paid to the stater at the
    /// apply out of the side's margin. Refused where `KpfBiStateLegsBehind` refuses it or its end would be answered wrong.
    #[allow(clippy::too_many_arguments)]
    pub fn exit_part_legs_by(&self, side: i64, u: i64, a: &[i64], t0: i64, held: i64, stater_key: [u8; 32], n: &crate::exit::ExitNote, shown: Option<&Reserve>) -> Result<(Statement, PosWithdraw, Marked)> {
        self.check()?;
        if self.behind(side) {
            return no("a side behind keeps tickets that close the whole: a part through a ticket is of a side in the position");
        }
        if a.len() != self.x.legs.len() {
            return no("a part of several legs states one price a leg");
        }
        if let Some(why) = self.legs_market_refusal() {
            return no(why);
        }
        let cut = self.x.cut_k(n.k, u);
        if let Some(why) = self.part_refusal_legs(&cut) {
            return no(why);
        }
        let rows = self.x.trace_cut_at(a, t0, Some(cut));
        let tk = PosWithdraw::of_cut(side, n.fee, rows, Some(cut));
        let b = self.bound_by(KIND_POSITION_WITHDRAW, side, t0, &stater_key);
        let m = b.mark_next_legs(side, n.fee, Some(cut), &tk.rows, held, t0).ok_or_else(|| Error::Invalid("the side's margin would fall below nothing at the prices, the fee out".into()))?;
        self.stated_legs(side, &stater_key, t0, held, shown, Some(n), b, tk, m)
    }

    #[allow(clippy::too_many_arguments)]
    fn stated_legs(&self, side: i64, stater_key: &[u8; 32], t0: i64, held: i64, shown: Option<&Reserve>, ticket: Option<&crate::exit::ExitNote>, b: Either, tk: PosWithdraw, m: Marked) -> Result<(Statement, PosWithdraw, Marked)> {
        let outs = b.mark_outs(&m, &tk.rows[tk.rows.len() - 1].h);
        let asked = m.gain.max(0);
        if let Some(why) = self.state_refusal_with(KIND_POSITION_WITHDRAW, t0, &tk, &outs, m.behind, asked, stater_key, held, shown, ticket) {
            return no(format!("KpfBiStateLegsBehind refuses it: {why}"));
        }
        if !b.mark_end_right_legs(&tk, stater_key, &outs, held, t0) {
            return no("its end is wrong (KpfBiAnswerWithdrawBehind): a stater in the position is not below its own line on the whole position and keeps its floor (of a part, on what stays), the side behind leaves the side in the position above its line, a mark that takes nothing out and cuts nothing settles a gain of at least the larger of 0.2 KAS and the tolerance of the notional");
        }
        let rh = shown.filter(|r| r.sid == self.sid_of(m.behind)).map(|r| r.held);
        let bond = self.bond_of_end_shown(KIND_POSITION_WITHDRAW, side, m.behind, asked, stater_key, rh);
        if bond == i64::MAX {
            return no("its bond is beyond what is counted");
        }
        let st = Statement { position: b.hash(), dispute_period: self.x.dispute_period, max_delay: self.x.t.late_daa, kind: KIND_POSITION_WITHDRAW, t0, arg: tk.arg(), outs, bond, stater_key: *stater_key, held };
        Ok((st, tk, m))
    }

    /// Whether a mark of several legs by `side` (in the position) at the prices `a` of `t0` shows the reserve behind:
    /// where the gain it asks of it is beyond what the position holds (`held`) and the position's own bound (the lesser
    /// margin, or the counter margin asked of the stater). `None` where it shows none.
    pub fn mark_shows_legs(&self, side: i64, a: &[i64], t0: i64, held: i64) -> Option<i64> {
        let (p, q) = self.mark_sides()?;
        if side != p || a.len() != self.x.legs.len() {
            return None;
        }
        let g = self.x.trace_without_at(a, 0, t0).last()?.gain;
        let gp = if p == SIDE_A { g } else { -g };
        let base = self.x.a_margin.min(self.x.b_margin).max(self.x.counter_margin_of(side));
        (gp > base && gp > held).then_some(q)
    }

    /// The most `side` (in the position) takes out by a mark of several legs at the prices `a` of `t0`, cutting as
    /// `cut` says: what it is due after its gain less its floor on what stays; nothing where it stands below its own line
    /// on the whole position.
    pub fn mark_max_legs(&self, side: i64, a: &[i64], t0: i64, cut: Option<Cut>) -> i64 {
        let Some((p, _)) = self.mark_sides() else { return 0 };
        if side != p || a.len() != self.x.legs.len() || cut.is_some_and(|c| self.part_refusal_legs(&c).is_some()) {
            return 0;
        }
        let rows = self.x.trace_cut_at(a, t0, cut);
        let Some(row) = rows.last() else { return 0 };
        let gp = if p == SIDE_A { row.gain } else { -row.gain };
        let due = self.margin_of(p) + gp;
        if due < self.mark_line(p, row) {
            return 0;
        }
        (due - self.mark_floor_rows(p, &rows, cut).min(due)).max(0)
    }

    // ------------------------------------------------------------ a step of several legs (build STEP-LEGS)

    /// A step of several legs (docs/DESIGN-LAYOUT-W3.md, 2; build STEP-LEGS): the liquidation (kind 3) of `side`, in the
    /// position, stated by the other side's key, behind its reserve, that names no leg and cuts leg `k` by the least
    /// units that bring `side` to its floor on what stays after the fee (`step_least_leg`, the rule read at the last row),
    /// at the prices `a` (a price a leg, each its market's at the one grid time) of `t0`, the position holding `held`.
    /// `KpfBiStateLegsBehind` states it as a mark of the side by the side behind (flag 3): its amount the liquidation fee
    /// on the piece's notional at row k's price, paid to the stater with its bond at the apply, every leg entered again
    /// at its row's price, the side's loss into the reserve behind and the piece out of leg k's row there
    /// (`KpfBiApplyWithdrawLegsBehind`). Refused where the position is not of two to four legs each of its own market
    /// with one side behind (the apply takes no other), the side is not below its line on the whole, no cut of leg k
    /// restores it, `KpfBiStateLegsBehind` refuses it or its end would be answered wrong.
    pub fn stepped_legs_by(&self, side: i64, k: i64, a: &[i64], t0: i64, held: i64) -> Result<(Statement, PosWithdraw, Marked)> {
        self.check()?;
        if !self.markable_legs() {
            return no("a step of several legs behind a reserve is of two to four legs with one side behind (docs/DESIGN-LAYOUT-W3.md, 3.3): its apply takes no other");
        }
        if a.len() != self.x.legs.len() {
            return no("a step of several legs states one price a leg");
        }
        if let Some(why) = self.legs_market_refusal() {
            return no(why);
        }
        if (side != SIDE_A && side != SIDE_B) || self.behind(side) {
            return no("a step is of the side in the position");
        }
        if k < 1 || k > a.len() as i64 {
            return no("a step cuts a leg k, 1 to the legs");
        }
        let other = 3 - side;
        let stater_key = self.x.key_of(other).ok_or_else(|| Error::Invalid("a step is stated by the other side's key".into()))?;
        let plain = self.x.trace_at(a, t0);
        let last = *plain.last().ok_or_else(|| Error::Invalid("a step states one price a leg".into()))?;
        let gp = if side == SIDE_A { last.gain } else { -last.gain };
        if self.margin_of(side).saturating_add(gp) >= self.mark_line(side, &last) {
            return no("the side is not below its maintenance less the tolerance on the whole position at the prices stated: no step");
        }
        let u = self.step_least_leg(side, k, &plain).ok_or_else(|| Error::Invalid(format!("no cut of leg {k} brings the side to its floor on what stays: the whole is liquidated")))?;
        let cut = self.x.cut_k(k, u);
        let rows = self.x.trace_cut_at(a, t0, Some(cut));
        let w = cut.worth_at(a[(k - 1) as usize]).ok_or_else(|| Error::Invalid("the piece's notional passes what is counted".into()))?;
        let tk = PosWithdraw::of_cut(side, liq_of(w, self.x.t.liq_fee_bps), rows, Some(cut));
        let b = self.bound(KIND_POSITION_LIQUIDATE, side, t0);
        let m = b.step_next(side, tk.amount, Some(cut), &tk.rows, held, t0).ok_or_else(|| Error::Invalid("the side's margin would fall below nothing at the prices, the fee out".into()))?;
        let outs = b.mark_outs(&m, &tk.rows[tk.rows.len() - 1].h);
        let asked = m.gain.max(0);
        if let Some(why) = self.state_refusal(KIND_POSITION_LIQUIDATE, t0, &tk, &outs, other, asked, &stater_key, held, None) {
            return no(format!("KpfBiStateLegsBehind refuses it: {why}"));
        }
        if !b.step_end_right_at(&tk, &stater_key, &outs, held, t0) {
            return no("its end would be answered wrong at the prices it states");
        }
        let bond = self.bond_of_end_shown(KIND_POSITION_LIQUIDATE, side, other, asked, &stater_key, None);
        if bond == i64::MAX {
            return no("its bond is beyond what is counted");
        }
        let st = Statement { position: b.hash(), dispute_period: self.x.dispute_period, max_delay: self.x.t.late_daa, kind: KIND_POSITION_LIQUIDATE, t0, arg: tk.arg(), outs, bond, stater_key, held };
        Ok((st, tk, m))
    }

    /// The step a liquidation of `side` at the prices `a` of `t0` is, where one restores (docs/DESIGN-LAYOUT-W3.md, 2.1):
    /// of one leg, `stepped_by`; of several, the step of the leg a liquidation of the whole names, its largest
    /// (`Bilateral::largest_leg_k`), whose step `KpfBiAnswerCloseLegsBehind` tests (`stepped_legs_by`). Refused where no
    /// step of that leg restores the side, or none could be applied: the whole is liquidated then (`ends_by`).
    pub fn stepped_at(&self, side: i64, a: &[i64], t0: i64, held: i64) -> Result<(Statement, PosWithdraw, Marked)> {
        if a.len() != self.x.legs.len() {
            return no("a step states one price a leg");
        }
        if self.x.legs.len() == 1 {
            return self.stepped_by(side, a[0], t0, held);
        }
        let k = Bilateral::largest_leg_k(&self.x.trace_at(a, t0));
        self.stepped_legs_by(side, k, a, t0, held)
    }
}

/// `KpfBiApplyWithdrawLegsBehind.apply`'s test and what it writes to the reserve `rs` behind side `q` of the legs `legs`
/// (their fees `fees`, empty for none), each in its row `rows[i]`, marked at `t0` by the trace `tk_rows` (a row a leg),
/// cutting as `cut` says: the reserve after and its side's whole gain, or why the position is given back.
///
/// Each leg is entered again at its row's price: the row's entries move by its notional, not below nothing; the
/// floors' part of the legs' entries leaves (rounded down, its sum) and comes back at the new ones (rounded up, its sum);
/// the cut piece of leg k, `u` units at its row's price, leaves its row as a payer takes a leg out (`leave_fee` at the
/// new entry) and its floor the floors. The reserve's held moves by its side's whole gain over the legs (fees among it),
/// its basis by its gain by the prices. It pays only where it is not called and holds what it owes and its floors after
/// it, and, where it pays, free the move `mark_move(gp, gq, fd, bd)` (its loss by the prices, or beyond the legs' floors
/// its whole loss less the lesser of the floors' part of their entries and the fees' bounds) of every row it keeps
/// without the legs, its net's part of their entries (each leg's own row without the leg, what stays on the leg's side),
/// over the legs' notional at their entries.
#[allow(clippy::too_many_arguments)]
pub fn mark_test_legs(rs: &Reserve, q: i64, legs: &[XLeg], fees: &[Option<HoldingFee>], t0: i64, rows: &[usize], tk_rows: &[Row], cut: Option<Cut>) -> std::result::Result<(Reserve, i64), &'static str> {
    let n = legs.len();
    if !(2..=MARK_LEGS_MAX).contains(&n) || rows.len() != n || tk_rows.len() != n {
        return Err("a mark of several legs is of two to four legs, a row a leg");
    }
    for (i, l) in legs.iter().enumerate() {
        if rows[i] >= RESERVE_ROWS || rs.rows[rows[i]].head() != RowHead::of(l) || rows[..i].contains(&rows[i]) || (l.dir != LONG && l.dir != SHORT) {
            return Err("a leg is not in its own row of the reserve shown");
        }
    }
    let big = "beyond what is counted";
    let (cu, kc) = cut.map(|c| (c.u, c.k)).unwrap_or((0, 0));
    let mut back: Option<&'static str> = None;
    if cu != 0 && (kc < 1 || kc > n as i64) {
        back = Some("the cut names no leg of the position: the mark is given back");
    }
    let fb = floor_bps(&rs.t);
    let down = |w: i64| (w / BPS) * fb + ((w % BPS) * fb) / BPS;
    let up = |w: i64| (w / BPS) * fb + ((w % BPS) * fb + BPS - 1) / BPS;
    let (mut ga, mut gpa, mut fd, mut fu, mut bd, mut ws) = (0i64, 0i64, 0i64, 0i64, 0i64, 0i64);
    let mut h = [0u8; 32];
    let (mut uc, mut ck) = (0i64, 0usize);
    let mut s = *rs;
    // (Each leg's own row without the leg, for the test: (gross, net, entries).)
    let mut without: Vec<(usize, i64, i64, i64)> = vec![];
    for (i, l) in legs.iter().enumerate() {
        let f = fees.get(i).copied().flatten();
        let e2 = tk_rows[i].a;
        if e2 <= 0 {
            back = back.or(Some("a row states no price above nothing: the mark is given back"));
        }
        let (we, wp) = (worth(l.size, l.entry, l.scale), worth(l.size, e2, l.scale));
        let mut g1 = wp.checked_sub(we).ok_or(big)?;
        if l.dir != LONG {
            g1 = -g1;
        }
        gpa = gpa.checked_add(g1).ok_or(big)?;
        ga = ga.checked_add(g1).ok_or(big)?;
        ws = ws.checked_add(we).ok_or(big)?;
        fd = fd.checked_add(down(we)).ok_or(big)?;
        fu = fu.checked_add(up(wp)).ok_or(big)?;
        let mut u = 0;
        if kc == i as i64 + 1 {
            if cu < 0 || cu >= l.size {
                back = back.or(Some("the cut is not 1 to its leg's size less one: the mark is given back"));
            } else {
                u = cu;
            }
            uc = u;
            ck = i;
        }
        let moved = match f {
            Some(f) => {
                let (owed, after) = f.paid_to(l, t0);
                bd = bd.checked_add(f.day(l).checked_mul(FEE_HELD_DAYS).ok_or(big)?).ok_or(big)?;
                ga = ga.checked_add(if f.a_pays(l) { -owed } else { owed }).ok_or(big)?;
                Some(after)
            }
            None => None,
        };
        h = blake2b(&[&h[..], &fee_leg_bytes(&XLeg { entry: e2, size: l.size - u, ..*l }, moved.as_ref())].concat());
        let row = rs.rows[rows[i]];
        let us = units_as(q, l);
        let mut a2 = row.net - us;
        if (a2 > 0) != (us > 0) {
            a2 = 0;
        }
        without.push((rows[i], row.gross - l.size, a2, (row.entered - we).max(0)));
        s.rows[rows[i]].entered = (row.entered + wp - we).max(0);
    }
    let last = tk_rows[n - 1];
    if last.gain != ga || last.h != h {
        back = back.or(Some("the last row does not state the legs' move at their prices, their fees to the mark's time, and the legs at their new entries and clocks"));
    }
    if rs.called != 0 {
        back = back.or(Some("the reserve is called: a mark is given back, and the side closes"));
    }
    if let Some(why) = back {
        return Err(why);
    }
    let (gp, gq) = if q == SIDE_A { (gpa, ga) } else { (-gpa, -ga) };
    let mut fl = (rs.floors() - fd).max(0) + fu;
    let mut pf = 0;
    if uc > 0 {
        let piece = part_piece(&legs[ck], tk_rows[ck].a, uc);
        pf = floor_out(&rs.t, q, &piece, fees.get(ck).copied().flatten().as_ref()).ok_or(big)?;
    }
    fl = (fl - pf).max(0);
    let free = rs.held + gq - rs.owed - fl;
    if free < 0 {
        return Err("the reserve would not hold what it owes and its floors, each leg's at its new entry: a mark never takes a floor");
    }
    let pg = mark_move(gp, gq, fd, bd);
    if gq < 0 && pg > 0 {
        let mut x: i64 = 0;
        for (i, row) in rs.rows.iter().enumerate().take(RESERVE_ROWS) {
            let (g2, a2, e3) = match without.iter().find(|w| w.0 == i) {
                Some(w) => (w.1, w.2, w.3),
                None => (row.gross, row.net, row.entered),
            };
            if g2 > 0 && a2 != 0 {
                x = x.saturating_add(net_part(e3, a2.abs(), g2).unwrap_or(i64::MAX));
            }
        }
        let k = (ws + 1).max(x) / 3_000_000_000 + 1;
        let (a3, s3) = (x / k, ws / k + 1);
        if a3 > 0 && (pg / s3 > free / a3 || (pg / s3).saturating_mul(a3).saturating_add(((pg % s3) * a3) / s3) > free) {
            return Err("the reserve would not hold free the same move, the legs' over their notional, for every other row it keeps (docs/DESIGN-LAYOUT-W3.md, 3.3): a mark pays from free coins only, and the side closes");
        }
    }
    s.held += gq;
    s.basis += gp;
    if uc > 0 {
        let (after, _) = piece_out(&s, q, &legs[ck], fees.get(ck).copied().flatten().as_ref(), tk_rows[ck].a, uc, 0)?;
        s = after;
    }
    Ok((s.with_floors(fl), gq))
}

/// `KpfBiApplyWithdrawLegsBehind.apply` of the mark `st` (its trace `tk`) of several legs on `bound`, the position as it
/// binds it, with the reserve `rs` behind the side behind: applied where `mark_test_legs` passes, the position given
/// back otherwise; and each leg's row in the reserve (the apply's `r`).
pub fn mark_applied_legs(bound: &Either, tk: &PosWithdraw, st: &Statement, rs: &Reserve) -> Result<(MarkApplied, Vec<usize>)> {
    let (_, q) = bound.mark_sides().ok_or_else(|| Error::Invalid("a mark of several legs has one side behind".into()))?;
    let n = bound.x.legs.len();
    if (st.kind != KIND_POSITION_WITHDRAW && st.kind != KIND_POSITION_LIQUIDATE) || !st.outs.is_mark() || bound.hash() != st.position || tk.arg() != st.arg || tk.rows.len() != n || !(2..=MARK_LEGS_MAX).contains(&n) {
        return no("the statement is not a mark of two to four legs on this position (as it binds it)");
    }
    if rs.sid != bound.sid_of(q) || rs.dispute_period != 0 {
        return no("the reserve shown is not the one behind the side behind, of a bilateral registry");
    }
    let rows = legs_rows(rs, &bound.x.legs).ok_or_else(|| Error::Invalid("each leg is in its own row of the reserve, one market a row: two legs of one market are netted first (docs/DESIGN-LAYOUT-W3.md, 3.2)".into()))?;
    let fees: Vec<Option<HoldingFee>> = (0..n).map(|i| bound.x.fee_of(i)).collect();
    let ma = match mark_test_legs(rs, q, &bound.x.legs, &fees, st.t0, &rows, &tk.rows, tk.cut_said()) {
        Ok((after, gq)) => {
            // (A step writes the side's time raised and its stater's `step_time`: build STEP-LEGS.)
            let m = if st.kind == KIND_POSITION_LIQUIDATE { bound.step_next(tk.side, tk.amount, tk.cut_of(), &tk.rows, st.held, st.t0) } else { bound.mark_next_legs_said(tk.side, tk.amount, tk.cut_of(), &tk.rows, st.held, st.t0) }.ok_or_else(|| Error::Invalid("the mark's margins".into()))?;
            MarkApplied { whole: true, why: None, position: m.next, value: st.outs.list()[0].value, reserve: after, row: rows[0], moved: gq, to_stater: tk.amount + st.bond }
        }
        Err(why) => MarkApplied { whole: false, why: Some(why), position: mark_given_back(bound, tk.side, st.t0), value: st.held, reserve: *rs, row: rows[0], moved: 0, to_stater: st.bond },
    };
    Ok((ma, rows))
}
