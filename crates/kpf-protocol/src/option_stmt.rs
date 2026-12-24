//! Statements on a position of both margins with an option leg, step O1 of docs/DESIGN-OPTIONS.md (3.1; "As built, O1"):
//! the trace a statement shows (`KpfStmtAnswerRow` of a futures row, `KpfBiAnswerRowOption` of an option row), the head
//! `KpfBiRiskOption` writes, the outputs `KpfBiStateOption` and the two ends hold, and the verdicts of
//! `KpfBiAnswerWithdrawOption` and `KpfBiAnswerCloseOption`, each as the script computes it; then the tool's statements,
//! each refused where its own end would answer it wrong.
//!
//! `KpfBiRiskOption` takes a position of one leg, as the match writes it; a position of several legs, which a merge
//! writes (step O2), is answered beside `KpfBiRiskOptionLegs` (`option_legs`). `options::risk` is the model of R over
//! several legs, and the tests hold both to it.

use crate::bilateral::{engine, two_bond, NOTE_MIN, PAY_MIN, PART_LEAST};
use crate::committee::blake2b;
use crate::cross::{XLeg, SIDE_A, SIDE_B};
use crate::error::{Error, Result};
use crate::options::{quote, Leg, OptionBilateral};
use crate::reserve::Head;
use crate::state::{sm8, BPS, LONG};
use crate::thin::{Out, Outs, PosWithdraw, Row, Statement, FUTURES_TAG, OPTION_TAG, P_PRICE};

pub const KIND_WITHDRAW: i64 = 2;
pub const KIND_LIQUIDATE: i64 = 3;
pub const KIND_CLOSE: i64 = 4;
/// The least fee of a step (`FEE_MIN` of the option ends and the companion).
pub const FEE_MIN: i64 = 1_960_000;
/// The called mark in `said`'s 16..24 (2.7): only a statement of the 249 form writes it (O3); the 183 form's refuses it.
pub const CALLED: i64 = 1_000;
/// The mark in the count of legs.
const MARK: i64 = 1_000;
/// 2^32: below it the companion's corner is exact.
const WIDE: i64 = 4_294_967_296;
/// A cut beyond any leg's units.
const FAR: i64 = 4_611_686_018_427_387_904;

fn i9(v: i64) -> Vec<u8> {
    [&[0x08][..], &sm8(v)].concat()
}
fn p33(h: &[u8; 32]) -> Vec<u8> {
    [&[0x20][..], &h[..]].concat()
}
fn no<T>(why: impl Into<String>) -> Result<T> {
    Err(Error::Invalid(why.into()))
}
/// `quoteAt` in 64 bits, as a script computes it where it does not fail (the tool's, of the prices it states; a
/// verdict counts by the engine's arithmetic, `qe`).
fn q(n: i64, sc: i64, p: i64) -> i64 {
    quote(n, sc, p) as i64
}
fn rate_down(w: i64, r: i64) -> i64 {
    (w / BPS) * r + ((w % BPS) * r) / BPS
}

// ---------------------------------------------------------------- the position as the scripts are shown it

impl OptionBilateral {
    pub fn terms(&self) -> Vec<u8> {
        self.x.terms()
    }

    /// The moving part: the 183 bytes, and on the 249 form (a side behind) `push(sid_a)` and `push(sid_b)`.
    pub fn moving(&self) -> Vec<u8> {
        if self.behind() {
            [self.x.moving(), p33(&self.sid_a), p33(&self.sid_b)].concat()
        } else {
            self.x.moving()
        }
    }

    /// What a statement shows (`KpfBiStateOption`'s `form`): the terms and the root of the legs, 122 bytes.
    pub fn form(&self) -> Vec<u8> {
        [self.terms(), self.legs_root().to_vec()].concat()
    }

    /// The legs one after the other, as the companion is shown them.
    pub fn legs_bytes(&self) -> Vec<u8> {
        self.legs.iter().flat_map(|l| l.bytes()).collect()
    }

    /// The chain of the first `k` legs: what opens the row of leg `k + 1`.
    pub fn chain_before(&self, k: usize) -> [u8; 32] {
        self.legs[..k].iter().fold([0u8; 32], |g, l| blake2b(&[&g[..], &l.bytes()].concat()))
    }

    /// What `KpfStmtVoid` is shown of the position: the push of its fixed part's hash and its 183 bytes.
    pub fn shown(&self) -> Vec<u8> {
        [p33(&self.fixed_hash()), self.moving()].concat()
    }

    pub fn pot(&self) -> i64 {
        self.x.pot()
    }

    pub fn key_of(&self, side: i64) -> Option<[u8; 32]> {
        self.x.key_of(side)
    }

    /// The position a statement of `kind` on `side` at `t0` by `stater_key` binds: the stater's time written
    /// (`Bilateral::bound_by`).
    pub fn bound_by(&self, kind: i64, side: i64, t0: i64, stater_key: &[u8; 32]) -> OptionBilateral {
        OptionBilateral { x: self.x.bound_by(kind, side, t0, stater_key), ..self.clone() }
    }

    /// The bond of a statement by `who` (1 or 2) on this position, and of its dispute (2.4, 5; S1): twice the greatest of
    /// the lesser margin, the counter margin asked of `who` and the base, at the bond rate, 0.2 KAS at the least.
    pub fn bond_of(&self, who: i64) -> i64 {
        two_bond(self.x.a_margin, self.x.b_margin, self.x.counter_margin_of(who).max(self.base), self.x.bond_bps)
    }

    /// The trace of a statement at the prices `a` (one a leg) of `t0`: a row a leg, each its answer's arithmetic. `skip`
    /// the leg left out (1-based, 0 none), `cut` the leg k cut by u (0 none), `line` the line the holder's own
    /// withdrawal writes of each option it holds (`None`: each leg's own). An ended option of a position of both
    /// margins is written `ENTERED` (decision 216).
    pub fn trace(&self, a: &[i64], t0: i64, skip: i64, cut: (i64, i64), line: Option<(i64, i64)>) -> Vec<Row> {
        let mut rows: Vec<Row> = vec![];
        for (i, (l, p)) in self.legs.iter().zip(a).enumerate() {
            let before = rows.last().copied().unwrap_or(Row::ZERO);
            let u = if cut.0 == i as i64 + 1 { cut.1 } else { 0 };
            let ln = match line {
                _ if l.ended(t0) && !self.behind() => crate::options::ENTERED,
                Some((holder, ln)) if l.is_option() && l.holder() == holder => ln,
                _ => l.line,
            };
            rows.push(row_after(&before, l, *p, t0, skip == i as i64 + 1, u, ln));
        }
        rows
    }
}

/// The row after `before` for the leg `l` at the price `p` of a statement of `t0`, as its row's answer computes it: a
/// futures leg as `KpfStmtAnswerRow` (A's gain by its direction, its worth to both notionals); an option as
/// `KpfBiAnswerRowOption` (A's gain by its worth exercised, A's where A holds it; unended, its worth to its writer's
/// notional and its worth exercised kept whole by its holder; ended, neither). The second chain carries the leg at the
/// price, `cut` units fewer, an option's tail with the line `line`; a leg left out is passed by.
pub fn row_after(before: &Row, l: &Leg, p: i64, t0: i64, left_out: bool, cut: i64, line: i64) -> Row {
    let worth = q(l.size, l.scale, p);
    let we = q(l.size, l.scale, l.entry);
    let (mut d, mut ua, mut ub, mut xa, mut xb) = (worth - we, worth, worth, 0, 0);
    if !l.is_option() {
        if l.dir != LONG {
            d = -d;
        }
    } else {
        let wk = q(l.size, l.scale, l.strike());
        let (mut va, mut ve) = (worth - wk, we - wk);
        if l.code() >= 5 {
            va = -va;
            ve = -ve;
        }
        let (va, ve) = (va.max(0), ve.max(0));
        d = va - ve;
        if l.code() % 2 == 0 {
            d = -d;
            ub = 0;
            xb = va;
        } else {
            ua = 0;
            xa = va;
        }
        if l.ended(t0) {
            (ua, ub, xa, xb) = (0, 0, 0, 0);
        }
    }
    let b = l.bytes();
    let g = blake2b(&[&before.g[..], &b].concat());
    let h = if left_out {
        before.h
    } else {
        let mut body = [&before.h[..], &b[..85], &sm8(l.size - cut), &b[93..103], &sm8(p)].concat();
        if l.is_option() {
            body.extend_from_slice(&b[111..129]);
            body.extend(i9(line));
        }
        blake2b(&body)
    };
    Row { a: p, gain: before.gain + d, wa: before.wa + ua, wb: before.wb + ub, ea: before.ea + xa, eb: before.eb + xb, tk: 0, g, h }
}

/// What an end that names its one leg says of it at 24..116 (as the row answers hold it): the leg's market as a row of
/// its kind names it (options tag 13, futures 14), and side B's units (an option's size; a futures leg's, below zero
/// where A is long).
pub fn leave_of(l: &Leg) -> (Head, i64) {
    let tag = if l.is_option() { OPTION_TAG } else { FUTURES_TAG };
    let market = blake2b(&[i9(tag), p33(&l.market)].concat());
    let units = if !l.is_option() && l.dir == LONG { -l.size } else { l.size };
    (Head { market, committee: l.committee, scale: l.scale, price_max: l.price_max }, units)
}

/// The leg as the built scripts' arithmetic reads its first 111 bytes (for a price's limit).
pub fn as_xleg(l: &Leg) -> XLeg {
    XLeg { market: l.market, committee: l.committee, scale: l.scale, price_max: l.price_max, size: l.size, dir: l.dir, entry: l.entry }
}

// ---------------------------------------------------------------- the companion's head

/// The ten numbers `KpfBiRiskOption` holds at its head, for a statement of a side s (`said`'s side) and o the other.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RiskHead {
    /// s's line at the liquidation's rate and at the line's.
    pub lsq: i64,
    pub lsn: i64,
    /// o's line at the liquidation's rate and at the line's.
    pub loq: i64,
    pub lon: i64,
    /// W of s: what it wrote at the maintenance's rate of N_s.
    pub ws: i64,
    /// Of a cut by u: s's line at the line's rate after u and after u - 1, o's after u.
    pub csu: i64,
    pub csv: i64,
    pub cou: i64,
    /// Of a whole liquidation: 1 where some cut restores s.
    pub found: i64,
    /// 1 where the row's price is above nothing.
    pub fine: i64,
}

impl RiskHead {
    pub fn nums(&self) -> [i64; 10] {
        [self.lsq, self.lsn, self.loq, self.lon, self.ws, self.csu, self.csv, self.cou, self.found, self.fine]
    }
}

/// The hash a head is of: the position, the kind, the time and `said` (the ends hold it to their own).
pub fn head_hash(position: &[u8; 32], kind: i64, t0: i64, said: &[u8]) -> [u8; 32] {
    blake2b(&[p33(position), i9(kind), i9(t0), p33(&blake2b(said))].concat())
}

/// What the leg is, as the companion's `legAt` reads it: its code, direction, holder, counted line, scale and strike.
#[derive(Clone, Copy, Debug)]
struct Lf {
    oc: i64,
    dir: i64,
    hs: i64,
    ln: i64,
    sc: i64,
    kk: i64,
}

/// The number 8 bytes at `at` of `b`, as a script reads it; `None` where the slice is beyond `b` (the script fails).
pub(crate) fn rd(b: &[u8], at: usize) -> Option<i64> {
    b.get(at..at.checked_add(8)?).map(crate::state::int8)
}

/// `quoteAt(n, sc, r)` as the scripts compute it, by the engine's arithmetic: `None` where a product, a sum or a
/// quotient of it fails (review IR24-1, joined to the options).
pub(crate) fn qe(n: i64, sc: i64, r: i64) -> Option<i64> {
    engine::worth(n, r, sc)
}

/// A price `a` moved by the rate `r` down (`a (BPS - r) / BPS`) and up (`(a (BPS + r) + BPS - 1) / BPS`), as the
/// companions compute them.
pub(crate) fn moved(a: i64, r: i64) -> Option<(i64, i64)> {
    use engine::{add, div, mul, sub};
    Some((div(mul(a, sub(BPS, r)?)?, BPS)?, div(sub(add(mul(a, add(BPS, r)?)?, BPS)?, 1)?, BPS)?))
}

/// `legAt`: what `m` units of the leg gain A and B from `a` to `p`, and what the holder's line leaves out at `a`; by
/// the engine's arithmetic, `None` where the companion fails.
fn leg_at(f: &Lf, m: i64, a: i64, p: i64) -> Option<(i64, i64, i64)> {
    use engine::sub;
    let (wa, wp) = (qe(m, f.sc, a)?, qe(m, f.sc, p)?);
    let mut ga = sub(wp, wa)?;
    let mut gb = sub(0, ga)?;
    if f.dir != 1 {
        gb = ga;
        ga = sub(0, ga)?;
    }
    let mut lo = 0;
    if f.oc != 0 {
        let wk = qe(m, f.sc, f.kk)?;
        let (mut vp, mut va) = (sub(wp, wk)?, sub(wa, wk)?);
        if f.oc >= 5 {
            vp = sub(0, vp)?;
            va = sub(0, va)?;
        }
        let mut hv = 0;
        lo = va.max(0);
        if f.ln == 1 {
            hv = sub(vp, va)?;
            lo = sub(lo, va)?;
        }
        let (vp, va) = (vp.max(0), va.max(0));
        ga = sub(va, vp)?;
        gb = hv;
        if f.hs == 1 {
            ga = hv;
            gb = sub(va, vp)?;
        }
    }
    Some((ga, gb, lo))
}

/// The worse of nothing and the two losses, each a sompi against the side (`worst`).
fn worst(gl: i64, gu: i64) -> Option<i64> {
    Some(engine::sub(1, gl)?.max(engine::sub(1, gu)?).max(0))
}

/// The companion's corner: `m num / den` rounded down, exact below 2^32, else within two units; -10 for none; by the
/// engine's arithmetic, `None` where the companion fails on it.
pub fn corner(m: i64, num: i64, den: i64) -> Option<i64> {
    use engine::{add, div, mul, rem, sub};
    let (num, den) = if den < 0 { (sub(0, num)?, sub(0, den)?) } else { (num, den) };
    if den > 0 && num >= 0 {
        if div(num, den)? < WIDE {
            let k = add(div(den, WIDE)?, 1)?;
            return add(mul(m, div(num, den)?)?, div(mul(m, div(rem(num, den)?, k)?)?, div(den, k)?)?);
        }
        return Some(FAR);
    }
    Some(-10)
}

/// The head of a statement of `kind` at `t0` saying `said` on `on`, the position as the statement binds it: of a
/// position of one leg `KpfBiRiskOption`'s, of two legs or more `KpfBiRiskOptionLegs`'s (`option_legs::risk_head_legs`,
/// step O2). The companion is chosen by the position's legs, not by the rows said, so that a trace of another count is
/// answered too (WRONG: decision 72 of docs/DESIGN-OPTIONS.md). `None` where the companion fails, whatever head it is
/// given: a side that is neither, or a number of its arithmetic past 64 bits (review IR24-1 and IR26-1, joined to the
/// options: the engine's arithmetic, never a panic). It reads a row only where the trace has a row a leg and the row
/// carries its leg's chain, and the last row's gain and notionals only where it carries the root (review IR25-1:
/// decision 71).
pub fn risk_head(on: &OptionBilateral, kind: i64, t0: i64, said: &[u8]) -> Option<RiskHead> {
    risk_searched(on, kind, t0, said).map(|(hd, _)| hd)
}

/// What the companion's `found` is shown by, where a proof shows it: the bytes of its `proof` (`option_search::proof`), of
/// a whole liquidation. `None` of any other statement, and of a search that comes within the rounding of restoring: that
/// one is answered beside the companion that tries every cut.
pub fn search_proof(on: &OptionBilateral, kind: i64, t0: i64, said: &[u8]) -> Option<Vec<u8>> {
    let (_, lines) = risk_searched(on, kind, t0, said)?;
    crate::option_search::proof(&lines?, on.legs.len() == 1)
}

/// The leg of a position of one leg, as a cut of it is counted: `legAt` at the line's two prices for the side `s`.
#[derive(Clone, Debug)]
pub struct OneLeg {
    f: Lf,
    a: i64,
    lower: i64,
    upper: i64,
    side_b: bool,
    /// Whether s holds the option: its line's part is counted.
    held: bool,
    ups: i64,
}

impl OneLeg {
    /// The two losses, a sompi against the side each, the line's part above what the pot cannot pay, and the fee's rate
    /// of the cut, with m units left of the leg and c cut.
    pub(crate) fn short(&self, m: i64, c: i64, liq: i64) -> Option<(i64, i64, i64, i64)> {
        use engine::{rate_down, sub};
        let of = |(x, y, l): (i64, i64, i64)| (if self.side_b { y } else { x }, l);
        let (g1, l) = of(leg_at(&self.f, m, self.a, self.lower)?);
        let (g2, _) = of(leg_at(&self.f, m, self.a, self.upper)?);
        Some((sub(1, g1)?, sub(1, g2)?, sub(if self.held { l } else { 0 }, self.ups)?, rate_down(qe(c, self.f.sc, self.a)?, liq)?))
    }
}

/// The searches of a whole liquidation, a leg each (`None` for one that is not cut); nothing of another statement.
pub type Searches = Option<Vec<Option<crate::option_search::Line>>>;

fn risk_searched(on: &OptionBilateral, kind: i64, t0: i64, said: &[u8]) -> Option<(RiskHead, Searches)> {
    if on.legs.len() != 1 {
        return crate::option_legs::risk_searched_legs(on, kind, t0, said);
    }
    use engine::{add, div, mul, rate_down, rate_up, rem, sub};
    let s = rd(said, 0)?;
    if s != SIDE_A && s != SIDE_B {
        return None;
    }
    let mut u = 0;
    if kind != KIND_CLOSE && rd(said, 16)? == 0 {
        u = rd(said, 108)?;
    }
    let l = on.legs[0];
    let lb = l.bytes();
    if lb.len() != 111 && lb.len() != 138 {
        return None;
    }
    // (The row: read where the trace is one row whose chain is the root, else no row.)
    let own = said.len() == 228 && said[164..196] == on.legs_root()[..];
    let t = &on.x.t;
    let mmr = t.mmr_bps;
    let rq = sub(mmr, t.g_bps)?.max(0);
    let rn = add(mmr, t.g_bps)?;
    let dp = on.x.dispute_period;
    let life = add(add(dp.max(P_PRICE), t.late_daa)?, dp)?;
    let pot = add(on.x.a_margin, on.x.b_margin)?;
    let mut raw = on.x.a_margin;
    if own {
        raw = add(raw, rd(said, 124)?)?;
    }
    let mut due_s = raw.max(0);
    if due_s > pot {
        due_s = pot;
    }
    let (mut ups, mut upo) = (sub(raw, pot)?, sub(0, raw)?);
    if s == SIDE_B {
        due_s = sub(pot, due_s)?;
        ups = sub(0, raw)?;
        upo = sub(raw, pot)?;
    }
    let (ups, upo) = (ups.max(0), upo.max(0));
    let mut fine = 1;
    let mut a = if own { rd(said, 116)? } else { 0 };
    if a <= 0 {
        fine = 0;
        a = 1;
    }
    let size = l.size;
    let (mut ended, mut oc, mut ln) = (false, 0, 0);
    if lb.len() == 138 {
        oc = rem(l.dir, 8)?;
        ended = t0 >= l.day;
        if add(t0, life)? < l.day {
            ln = l.line;
        }
    }
    let hs = if rem(oc, 2)? == 1 { 1 } else { 2 };
    let f = Lf { oc, dir: l.dir, hs, ln, sc: l.scale, kk: div(l.dir, 8)? };
    let (q0, q1) = moved(a, rq)?;
    let (n0, n1) = moved(a, rn)?;
    let ps = [q0, q1, n0, n1];
    let swap = |(x, y, l): (i64, i64, i64)| if s == SIDE_B { (y, x, l) } else { (x, y, l) };
    let (mut rsq, mut rsn, mut roq, mut ron, mut esk, mut eok, mut wsv) = (0, 0, 0, 0, 0, 0, 0);
    if !ended {
        let mut g = vec![];
        for p in ps {
            g.push(swap(leg_at(&f, size, a, p)?));
        }
        rsq = worst(g[0].0, g[1].0)?;
        rsn = worst(g[2].0, g[3].0)?;
        roq = worst(g[0].1, g[1].1)?;
        ron = worst(g[2].1, g[3].1)?;
        if oc != 0 {
            let lo = g[0].2;
            let mut ns = qe(size, f.sc, f.kk)?;
            if oc <= 4 {
                ns = qe(size, f.sc, add(f.kk, l.premium)?)?;
            }
            if hs == s {
                esk = lo;
            } else {
                eok = lo;
                wsv = rate_up(ns, mmr)?;
            }
        }
    }
    let es0 = sub(esk, ups)?.max(0);
    let eo0 = sub(eok, upo)?.max(0);
    let (mut csu, mut csv, mut cou) = (0, 0, 0);
    if u != 0 {
        csu = add(rsn, es0)?;
        csv = csu;
        cou = add(ron, eo0)?;
        if !ended {
            for z in 0..2 {
                let m = add(sub(size, u)?, z)?;
                let (x1, y1, l1) = swap(leg_at(&f, m, a, ps[2])?);
                let (x2, y2, _) = swap(leg_at(&f, m, a, ps[3])?);
                let e = sub(if oc != 0 && hs == s { l1 } else { 0 }, ups)?.max(0);
                let r = worst(x1, x2)?;
                if z == 0 {
                    csu = add(r, e)?;
                    let e = sub(if oc != 0 && hs != s { l1 } else { 0 }, upo)?.max(0);
                    cou = add(worst(y1, y2)?, e)?;
                } else {
                    csv = add(r, e)?;
                }
            }
        }
    }
    let mut found = 0;
    let mut lines = (kind == KIND_LIQUIDATE && u == 0).then(|| vec![None]);
    if kind == KIND_LIQUIDATE && u == 0 && !ended {
        let liq = t.liq_fee_bps;
        let mut wmax = 0;
        if own {
            wmax = rd(said, 132)?.max(rd(said, 140)?);
        }
        let most = rate_down(wmax, liq)?;
        let ek = if oc != 0 && hs == s { esk } else { 0 };
        let mut cs = vec![1, sub(size, 1)?];
        let cn0 = sub(esk, ups)?;
        let corners = vec![(size, cn0, ek), (f.sc, mul(FEE_MIN, BPS)?, mul(liq, a)?), (f.sc, wmax, a)];
        if size > 1 {
            let one = OneLeg { f, a, lower: ps[2], upper: ps[3], side_b: s == SIDE_B, held: oc != 0 && hs == s, ups };
            lines = Some(vec![Some(crate::option_search::Line { size, due: due_s, most, corners: corners.clone(), numbers: crate::option_search::Numbers::One(one), liq })]);
        }
        for (cm, cn, cd) in corners {
            let c = corner(cm, cn, cd)?;
            cs.extend([sub(c, 1)?, c, add(c, 1)?, add(c, 2)?]);
        }
        for c in cs {
            if c >= 1 && c < size {
                let m = sub(size, c)?;
                let (x1, _, l1) = swap(leg_at(&f, m, a, ps[2])?);
                let (x2, _, _) = swap(leg_at(&f, m, a, ps[3])?);
                let e = if oc != 0 && hs == s { sub(l1, ups)? } else { sub(0, ups)? }.max(0);
                let r = worst(x1, x2)?;
                let fee = rate_down(qe(c, f.sc, a)?, liq)?.max(FEE_MIN).min(most);
                if sub(due_s, fee)? >= add(r, e)? {
                    found = 1;
                }
            }
        }
    }
    Some((RiskHead { lsq: add(rsq, es0)?, lsn: add(rsn, es0)?, loq: add(roq, eo0)?, lon: add(ron, eo0)?, ws: wsv, csu, csv, cou, found, fine }, lines))
}

// ---------------------------------------------------------------- the ends

/// What `KpfBiAnswerWithdrawOption` makes of a statement, by its arithmetic in its order (the engine's: review IR26-1,
/// joined to the options): `ok` the verdict found before the outputs' hash, and where it is 1 the outputs' bytes it
/// holds the statement to (`due2`) with what the position after is made of.
#[derive(Clone, Debug)]
struct WithdrawMade {
    ok: bool,
    due2: Vec<u8>,
    am: i64,
    bm: i64,
    ca: i64,
    cb: i64,
    bs: i64,
    t7: Option<i64>,
    u: i64,
    root: [u8; 32],
}

/// `KpfBiAnswerWithdrawOption` (and `KpfBiAnswerWithdrawOptionLegs`, the same source) on a statement of `kind` at `t0`
/// saying `tk` on `on` (as it binds it), with the companion's head `hd`: `None` where the script fails whatever verdict
/// it is given (a slice beyond the bytes, a division by nothing, a number past 64 bits), else what it makes. The last
/// row is read only where its chain is the root, zeros otherwise, and the cut only of a trace found right so far (review
/// IR25-1: decision 71).
fn withdraw_made(on: &OptionBilateral, kind: i64, t0: i64, tk: &PosWithdraw, stater_key: &[u8; 32], held: i64, hd: &RiskHead) -> Option<WithdrawMade> {
    use engine::{add, div, mul, rate_down, rem, scaled_up, sub};
    let x = &on.x;
    let said = tk.said();
    let (side, amount, skip) = (tk.side, tk.amount, tk.skip);
    if kind != KIND_WITHDRAW && kind != KIND_LIQUIDATE {
        return None;
    }
    if kind == KIND_LIQUIDATE && (skip != 0 || rd(&said, 108)? == 0) {
        return None;
    }
    let mv = x.moving();
    let n = tk.rows.len();
    let root = on.legs_root();
    let row = tk.rows.last().copied().filter(|r| r.g == root).unwrap_or(Row::ZERO);
    let mut ok = skip >= 0 && skip <= n as i64 && (skip == 0 || n >= 2) && row.g == root && row.wa >= 0 && row.wb >= 0 && rem(x.count, MARK)? == n as i64 && hd.fine == 1;
    let pot = add(x.a_margin, x.b_margin)?;
    let mut am = add(x.a_margin, row.gain)?;
    let mut bm = sub(pot, am)?;
    let mut due = am.max(0);
    if due > pot {
        due = pot;
    }
    if held < pot {
        ok = false;
    }
    let nw = row.wa.max(row.wb);
    let mut u = mul(rd(&said, 108)?, ok as i64)?;
    if ok && skip != 0 {
        // (A leg out: its units side B's, below nothing where A is long; an option that ended, which the rows count in no
        // notional, leaves with nothing scaled.)
        if u < 0 {
            u = sub(0, u)?;
        }
        if u == 0 {
            ok = false;
        }
        let k = skip as usize;
        let before = if k > 1 { tk.rows[k - 2].wa } else { 0 };
        if tk.rows[k - 1].wa == before {
            u = 0;
        }
    }
    let (mut ca, mut cb, mut bs, mut f, mut wu, mut wv) = (x.a_counter_margin, x.b_counter_margin, on.base, 0, 0, 0);
    let oside = sub(3, side)?;
    if u != 0 {
        let kc = if skip != 0 { skip } else { rd(&said, 100)? };
        if kc < 1 {
            return None;
        }
        let at = add(4, mul(112, kc)?)?;
        let xp = rd(&said, usize::try_from(at).ok()?)?;
        let sc = rd(&said, 91)?;
        wu = engine::worth(u, xp, sc)?;
        wv = engine::worth(sub(u, 1)?, xp, sc)?;
        let k = add(div(nw, 2_147_483_648)?, 1)?;
        let nk = div(nw, k)?;
        let mk = div(sub(add(sub(nw, wu)?, k)?, 1)?, k)?.min(nk);
        ca = scaled_up(ca, nk, mk)?;
        cb = scaled_up(cb, nk, mk)?;
        bs = scaled_up(bs, nk, mk)?;
        let mo = add(mul(bm, sub(2, side)?)?, mul(am, sub(side, 1)?)?)?;
        f = sub(sub(mo, mul(div(mo, nk)?, mk)?)?, div(sub(add(mul(rem(mo, nk)?, mk)?, nk)?, 1)?, nk)?)?;
        let due_o = if oside == SIDE_B { sub(pot, due)? } else { due };
        let room = sub(due_o, hd.cou)?;
        if f > room {
            f = room;
        }
        if f < 0 {
            f = 0;
        }
        let least = sub(sub(pot, amount)?, NOTE_MIN)?;
        if f > least {
            f = least;
        }
        if add(f, mul(sub(kind, 2)?, amount)?)? < PAY_MIN {
            f = mul(sub(2, kind)?, amount)?;
        }
    }
    let mut floor = if u != 0 { hd.csu } else { hd.lsn };
    if hd.ws > floor {
        floor = hd.ws;
    }
    let (mut key, mut ask) = (x.a_key, cb);
    if side == SIDE_A {
        am = sub(am, amount)?;
    } else {
        if side != SIDE_B {
            ok = false;
        }
        key = x.b_key;
        ask = ca;
        due = sub(pot, due)?;
        bm = sub(bm, amount)?;
    }
    if ask > floor {
        floor = ask;
    }
    if floor > due {
        floor = due;
    }
    if key != *stater_key && u == 0 && skip == 0 {
        ok = false;
    }
    if amount < PAY_MIN && kind == KIND_WITHDRAW && amount != 0 {
        ok = false;
    }
    if am < 0 || bm < 0 {
        ok = false;
    }
    // (The other side's key: 32 bytes of the moving part at 67 - 33 side, as the script slices it.)
    let other = |side: i64| -> Option<Vec<u8>> {
        let from = usize::try_from(sub(67, mul(33, side)?)?).ok()?;
        let to = usize::try_from(sub(99, mul(33, side)?)?).ok()?;
        mv.get(from..to).map(|b| b.to_vec())
    };
    if kind == KIND_WITHDRAW {
        if sub(due, amount)? < floor || sub(pot, due)? < hd.loq || due < hd.lsq {
            ok = false;
        }
    } else {
        if other(side)? != stater_key[..] {
            ok = false;
        }
        if due >= hd.lsq {
            ok = false;
        }
        let liq = x.t.liq_fee_bps;
        let most = rate_down(nw, liq)?;
        let fee = |w: i64| -> Option<i64> { Some(rate_down(w, liq)?.max(FEE_MIN).min(most)) };
        let f1 = fee(wu)?;
        if amount != f1 || sub(due, f1)? < hd.csu || sub(due, fee(wv)?)? >= hd.csv {
            ok = false;
        }
    }
    let mut made = WithdrawMade { ok, due2: vec![], am, bm, ca, cb, bs, t7: None, u, root: row.h };
    if ok {
        let mut tail = [mv[138..157].to_vec(), sm8(sub(rd(&mv, 157)?, (skip != 0) as i64)?).to_vec(), mv[165..183].to_vec()].concat();
        let mut pl = 41;
        if amount == 0 {
            pl = 0;
        }
        if kind == KIND_LIQUIDATE {
            let t7 = add(add(add(t0, rd(&mv, 94)?)?, rd(&mv, 103)?)?, 1)?;
            let t7 = sub(add(t7, 1)?, rem(t7, 2)?)?;
            let cut = |a: i64, b: i64| -> Option<Vec<u8>> { mv.get(usize::try_from(a).ok()?..usize::try_from(b).ok()?).map(|v| v.to_vec()) };
            tail = [cut(138, sub(184, mul(9, side)?)?)?, sm8(t7).to_vec(), cut(sub(192, mul(9, side)?)?, 183)?].concat();
            made.t7 = Some(t7);
            pl = 0;
        }
        let fp = add(f, mul(sub(kind, 2)?, amount)?)?;
        let fx = blake2b(&[i9(crate::options::OPTION_MARK), i9(bs), x.terms(), vec![0x20], row.h.to_vec()].concat());
        let a2 = sub(am, mul(f, sub(side, 1)?)?)?;
        let b2 = sub(bm, mul(f, sub(2, side)?)?)?;
        let pos = blake2b(&[p33(&fx), mv[..67].to_vec(), sm8(a2).to_vec(), vec![0x08], sm8(b2).to_vec(), mv[84..121].to_vec(), sm8(ca).to_vec(), vec![0x08], sm8(cb).to_vec(), tail].concat());
        let mut due2 = [vec![0x00], pos.to_vec(), sm8(sub(sub(held, amount)?, f)?).to_vec()].concat();
        due2.extend_from_slice(&[vec![0x01], stater_key.to_vec(), sm8(amount).to_vec()].concat()[..pl]);
        let q = div(add(fp, fp)?, add(fp, 1)?)?;
        if !(0..=1).contains(&q) {
            return None;
        }
        due2.extend_from_slice(&[vec![0x01], other(side)?, sm8(fp).to_vec()].concat()[..41 * q as usize]);
        made.due2 = due2;
        (made.am, made.bm) = (a2, b2);
    }
    Some(made)
}

/// What `KpfBiAnswerWithdrawOption` finds of a withdrawal (kind 2) or a step (kind 3 with a cut) of `t0` on `on`, the
/// position as the statement binds it, with its head `hd`: `None` where a rule but the outputs' fails (or the script
/// fails); else the outputs it holds the statement to and the position the first of them is (the legs entered again at
/// their rows' prices, a cut leg u fewer, an option's line as its row wrote it; the margins moved and `f` paid; the
/// counter margins and the base scaled; a step's stater's time written). Its arithmetic is the script's
/// (`withdraw_made`), never a panic.
#[allow(clippy::too_many_arguments)]
pub fn withdraw_end(on: &OptionBilateral, kind: i64, t0: i64, tk: &PosWithdraw, stater_key: &[u8; 32], held: i64, hd: &RiskHead, line: Option<(i64, i64)>) -> Option<(Outs, OptionBilateral)> {
    if on.behind() {
        // (A side behind its reserve: `KpfBiAnswerWithdrawOptionBehind`; of the holder behind, step O3a, the leg never
        // entered again; of the writer behind, step O3b, the holder's mark, one entry of flag 3.)
        let (ok, due2, after) = crate::option_behind::withdraw_made(on, kind, t0, tk, stater_key, held, hd)?;
        return if ok { Some((Outs::read_249(&due2)?, after)) } else { None };
    }
    let m = withdraw_made(on, kind, t0, tk, stater_key, held, hd)?;
    if !m.ok {
        return None;
    }
    let side = tk.side;
    let mut after = on.clone();
    if let Some(t7) = m.t7 {
        if side == SIDE_A {
            after.x.b_cooldown = t7;
        } else {
            after.x.a_cooldown = t7;
        }
    }
    after.x.a_margin = m.am;
    after.x.b_margin = m.bm;
    after.x.a_counter_margin = m.ca;
    after.x.b_counter_margin = m.cb;
    after.base = m.bs;
    after.legs = legs_after(on, tk, t0, line)?;
    after.x.count = on.x.count - (tk.skip != 0) as i64;
    let _ = m.u;
    if after.legs_root() != m.root {
        return None;
    }
    let outs = Outs::read(&m.due2)?;
    (outs.list().first().map(|o| o.to) == Some(after.hash())).then_some((outs, after))
}

/// What `KpfBiAnswerCloseOption` (one leg) or `KpfBiAnswerCloseOptionLegs` (two or more) makes of a statement, by its
/// arithmetic in its order: `ok`, and the end's payments before an exit's fee.
#[derive(Clone, Copy, Debug)]
struct CloseMade {
    ok: bool,
    am: i64,
    bm: i64,
    fee: i64,
}

/// `KpfBiAnswerCloseOption` or `KpfBiAnswerCloseOptionLegs` (by the position's legs) on a liquidation (kind 3) or a
/// close (kind 4) of `tk` on `on` (as it binds it), with the companion's head `hd` and the outputs shown `ob` (`None`:
/// none read, the tool's own end): `None` where the script fails whatever verdict it is given. The last row is read only
/// where its chain is the root, zeros otherwise (review IR25-1: decision 71).
fn close_made(on: &OptionBilateral, kind: i64, tk: &PosWithdraw, stater_key: &[u8; 32], held: i64, hd: &RiskHead, ob: Option<&[u8]>) -> Option<CloseMade> {
    use engine::{add, rate_down, rem, sub};
    let x = &on.x;
    let said = tk.said();
    let (side, amount, skip) = (tk.side, tk.amount, tk.skip);
    let mut cuts = false;
    if skip == 0 && rd(&said, 108)? != 0 {
        if kind != KIND_CLOSE {
            return None;
        }
        cuts = true;
    }
    if kind != KIND_LIQUIDATE && kind != KIND_CLOSE {
        return None;
    }
    let n = tk.rows.len() as i64;
    let root = on.legs_root();
    let row = tk.rows.last().copied().filter(|r| r.g == root).unwrap_or(Row::ZERO);
    let (worth, worth2) = (row.wa, row.wb);
    let named = if n == 1 { 1 } else { 0 };
    let mut ok = !cuts && row.g == root && worth >= 0 && worth2 >= 0 && rem(x.count, MARK)? == n && hd.fine == 1 && skip == named && (side == SIDE_A || side == SIDE_B);
    let wk = worth.max(worth2);
    let pot = add(x.a_margin, x.b_margin)?;
    if held < pot {
        ok = false;
    }
    let mut am = add(x.a_margin, row.gain)?;
    if am > pot {
        am = pot;
    }
    if am < 0 {
        am = 0;
    }
    let mut bm = sub(pot, am)?;
    let mine = if side == SIDE_B { bm } else { am };
    if kind == KIND_LIQUIDATE {
        let other = if side == SIDE_A { x.b_key } else { x.a_key };
        if other != *stater_key {
            ok = false;
        }
    }
    let mut fee = 0;
    if kind == KIND_LIQUIDATE {
        if mine >= hd.lsq {
            ok = false;
        }
        let whole = rate_down(wk, x.t.liq_fee_bps)?;
        fee = whole.min(mine);
        if whole > FEE_MIN {
            if on.legs.len() == 1 && n != 1 {
                ok = false;
            }
            if hd.found != 0 {
                ok = false;
            }
        }
    } else if mine < hd.lsn && sub(pot, mine)? >= hd.loq {
        ok = false;
    }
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
    let made = CloseMade { ok, am, bm, fee };
    let Some(ob) = ob else { return Some(made) };
    if ok {
        let (mut am, mut bm) = (am, bm);
        let mut xf = 0;
        let ne = 41 * ((am >= PAY_MIN) as usize + (bm >= PAY_MIN) as usize + (fee >= PAY_MIN) as usize);
        if kind == KIND_CLOSE && ob.len() == ne + 41 {
            xf = rd(ob, ne + 33)?;
            let ds = if side == SIDE_A { am } else { bm };
            if side == SIDE_A {
                am = sub(am, xf)?;
            } else {
                bm = sub(bm, xf)?;
            }
            if xf < PAY_MIN || sub(ds, xf)? < PAY_MIN {
                ok = false;
            }
        }
        let mut due2 = vec![];
        if am >= PAY_MIN {
            due2.extend([vec![0x01], x.a_key.to_vec(), sm8(am).to_vec()].concat());
        }
        if bm >= PAY_MIN {
            due2.extend([vec![0x01], x.b_key.to_vec(), sm8(bm).to_vec()].concat());
        }
        if fee >= PAY_MIN {
            due2.extend([vec![0x01], stater_key.to_vec(), sm8(fee).to_vec()].concat());
        }
        if xf > 0 {
            due2.extend([vec![0x01], stater_key.to_vec(), sm8(xf).to_vec()].concat());
        }
        if ob != due2.as_slice() {
            ok = false;
        }
    }
    Some(CloseMade { ok, ..made })
}

/// What `KpfBiAnswerCloseOption` finds of a liquidation (kind 3) or a close (kind 4) that cuts nothing, on `on` as the
/// statement binds it, with its head `hd`: `None` where a rule but the outputs' fails (or the script fails); else the
/// end's payments (A's due, B's due, the fee), before an exit's fee. Its arithmetic is the script's (`close_made`).
pub fn close_end(on: &OptionBilateral, kind: i64, tk: &PosWithdraw, stater_key: &[u8; 32], held: i64, hd: &RiskHead) -> Option<(i64, i64, i64)> {
    if tk.skip == 0 && tk.cut() != 0 {
        return None;
    }
    if on.behind() {
        // (The holder behind, step O3a: what the note to its reserve holds beyond its least, the writer's due and the
        // fee; `close_outs` writes them so.)
        let (ok, c, due, fee) = crate::option_behind::close_made(on, kind, tk, stater_key, held, hd)?;
        return ok.then_some((c, due, fee));
    }
    let m = close_made(on, kind, tk, stater_key, held, hd, None)?;
    m.ok.then_some((m.am, m.bm, m.fee))
}

/// The entries of an end (`close_end`'s payments): A's due, B's due and the fee to the stater, each where it is a
/// payment; of a close through the side's exit note, its fee `exit` the last, out of the side's due (`None` where that
/// due cannot pay it so).
pub fn close_outs(on: &OptionBilateral, side: i64, (am, bm, fee): (i64, i64, i64), stater_key: &[u8; 32], exit: Option<i64>) -> Option<Outs> {
    if on.behind() {
        // (Steps O3a and O3b: `close_end` gave what the note holds beyond its least and the due of the side in the
        // position, and of the cell b what the note asks the writer's reserve; no exit note.)
        let asked = if on.writer_behind() { fee } else { 0 };
        return if exit.is_some() { None } else { crate::option_behind::close_outs_asking(on, am, bm, asked) };
    }
    let (mut am, mut bm) = (am, bm);
    if let Some(x) = exit {
        let ds = if side == SIDE_A { am } else { bm };
        if x < PAY_MIN || ds.checked_sub(x)? < PAY_MIN {
            return None;
        }
        if side == SIDE_A {
            am -= x;
        } else {
            bm -= x;
        }
    }
    let mut v = vec![];
    if am >= PAY_MIN {
        v.push(Out { key: true, to: on.x.a_key, value: am });
    }
    if bm >= PAY_MIN {
        v.push(Out { key: true, to: on.x.b_key, value: bm });
    }
    if fee >= PAY_MIN {
        v.push(Out { key: true, to: *stater_key, value: fee });
    }
    if let Some(x) = exit {
        v.push(Out { key: true, to: *stater_key, value: x });
    }
    Outs::of(&v)
}

/// Whether a statement of `kind` on `on` (as it binds it) is a step: a liquidation that names no leg and cuts one.
pub fn is_step(kind: i64, tk: &PosWithdraw) -> bool {
    kind == KIND_LIQUIDATE && tk.skip == 0 && tk.cut() != 0
}

/// The verdict of point 0 of a statement of `kind` at `t0` on `on` (as it binds it), as its end and the companion
/// count it (review IR24-1, IR25-1 and IR26-1, joined to the options: decision 70): `KpfBiAnswerWithdrawOption` of a
/// withdrawal or a step, `KpfBiAnswerCloseOption` of a whole liquidation or a close (of two legs or more, the ends of
/// several legs beside `KpfBiRiskOptionLegs`). `None` where the end or its companion fails whatever verdict it is given
/// (a number of the stater's past 64 bits): no answer of point 0 stands there, and the statement is answered at a row of
/// its trace (`wrong_row`).
pub fn end_judged(on: &OptionBilateral, kind: i64, t0: i64, tk: &PosWithdraw, stater_key: &[u8; 32], outs: &Outs, held: i64) -> Option<bool> {
    let hd = risk_head(on, kind, t0, &tk.said())?;
    if on.behind() {
        return crate::option_behind::end_judged(on, kind, t0, tk, stater_key, outs, held, &hd);
    }
    if kind == KIND_WITHDRAW || is_step(kind, tk) {
        let m = withdraw_made(on, kind, t0, tk, stater_key, held, &hd)?;
        return Some(m.ok && m.due2 == outs.bytes());
    }
    Some(close_made(on, kind, tk, stater_key, held, &hd, Some(&outs.bytes()))?.ok)
}

/// The verdict of point 0 (`end_judged`): wrong where it has none. `_line`, the line a holder's own withdrawal wrote,
/// is read from the trace by the end itself (the position after is its last row's second chain).
#[allow(clippy::too_many_arguments)]
pub fn end_right(on: &OptionBilateral, kind: i64, t0: i64, tk: &PosWithdraw, stater_key: &[u8; 32], outs: &Outs, held: i64, _line: Option<(i64, i64)>) -> bool {
    end_judged(on, kind, t0, tk, stater_key, outs, held) == Some(true)
}

/// The line a holder's own withdrawal wrote of its options, read from the trace's second chains (`None`: each leg's own).
pub fn line_written(on: &OptionBilateral, kind: i64, tk: &PosWithdraw, stater_key: &[u8; 32], t0: i64) -> Option<(i64, i64)> {
    let side = tk.side;
    let held = on.legs.iter().any(|l| l.is_option() && l.holder() == side);
    if kind != KIND_WITHDRAW || !held || on.key_of(side) != Some(*stater_key) || tk.rows.len() != on.legs.len() {
        return None;
    }
    let _ = t0;
    let last = tk.rows.last()?;
    (0..=1).find(|ln| legs_after(on, tk, t0, Some((side, *ln))).is_some_and(|l| root_of(&l) == last.h)).map(|ln| (side, ln))
}

/// The legs a withdrawal or a step at `t0` leaves (its last row's second chain): entered again at their rows' prices, a
/// cut leg u fewer, a leg the statement takes out gone, the holder's options' line `line` where given, an ended option of
/// a position of both margins `ENTERED` (decision 216). `None` where a row is missing or the cut passes 64 bits.
fn legs_after(on: &OptionBilateral, tk: &PosWithdraw, t0: i64, line: Option<(i64, i64)>) -> Option<Vec<Leg>> {
    let mut legs = on.legs.clone();
    for (i, l) in legs.iter_mut().enumerate() {
        l.entry = tk.rows.get(i)?.a;
        if tk.cut_k() == i as i64 + 1 {
            l.size = engine::sub(l.size, tk.cut())?;
        }
        if l.ended(t0) && !on.behind() {
            l.line = crate::options::ENTERED;
        } else if let Some((holder, ln)) = line {
            if l.is_option() && l.holder() == holder {
                l.line = ln;
            }
        }
    }
    if tk.skip != 0 {
        let k = usize::try_from(tk.skip).ok()?;
        if k > legs.len() {
            return None;
        }
        legs.remove(k - 1);
    }
    Some(legs)
}

/// The root of the chain of `legs`.
fn root_of(legs: &[Leg]) -> [u8; 32] {
    legs.iter().fold([0u8; 32], |g, l| blake2b(&[&g[..], &l.bytes()].concat()))
}

// ---------------------------------------------------------------- the rows' and prices' verdicts

/// The chain and the leg (from 0) that open a row whose chain is `g`: the position's chain before that leg. The seed of
/// every chain (32 zero bytes) opens to no leg: `Some(None)`, a row wrong whatever is shown. `None`: no chain of the
/// position opens it (a leg of the stater's own making).
pub fn opening(on: &OptionBilateral, g: &[u8; 32]) -> Option<Option<(usize, [u8; 32])>> {
    if *g == [0; 32] {
        return Some(None);
    }
    (1..=on.legs.len()).find(|k| on.chain_before(*k) == *g).map(|k| Some((k - 1, on.chain_before(k - 1))))
}

/// `KpfBiAnswerRowOption`'s verdict (of an option leg `l`) or `KpfStmtAnswerRow`'s (of a futures leg) of the row at
/// place `i` (from 1) of a statement of `kind` at `t0` saying `tk` on `on` (as it binds it), stated by `stater_key`,
/// opened by the chain `prev` and the leg `l` shown: `None` where they do not open the row's chain or the script fails on
/// its numbers whatever verdict it is given (review IR26-1, joined to the options: the row answers' arithmetic in their
/// order, by the engine's). The day's rules hold of an option (no close before its day but where the called mark is
/// said, no part of it before its day, no step of it at or after).
#[allow(clippy::too_many_arguments)]
pub fn row_judged(on: &OptionBilateral, kind: i64, t0: i64, tk: &PosWithdraw, stater_key: &[u8; 32], i: usize, prev: &[u8; 32], l: &Leg) -> Option<bool> {
    use engine::{add, div, rem, sub};
    let row = *tk.rows.get(i.checked_sub(1)?)?;
    let before = if i == 1 { Row::ZERO } else { tk.rows[i - 2] };
    if !l.is_option() {
        let leave = (tk.skip == i as i64).then(|| tk.leave.unwrap_or((crate::reserve::Head::EMPTY, 0)));
        return crate::thin::row_judged_cut(crate::thin::KIND_POSITION_CLOSE, prev, &as_xleg(l), &before, &row, leave, tk.side, tk.cut_at(i - 1));
    }
    let said = tk.said();
    let lg = l.bytes();
    let mut ok = true;
    if row.g == [0; 32] {
        ok = false;
    } else if blake2b(&[&prev[..], &lg].concat()) != row.g {
        return None;
    }
    if *prev != before.g {
        ok = false;
    }
    let named = rd(&said, 16)?;
    let skip = rem(named, CALLED)?;
    let called = div(named, CALLED)?;
    let a = row.a;
    if a <= 0 || a > l.price_max {
        ok = false;
    }
    let dir = l.dir;
    let oc = rem(dir, 8)?;
    let strike = div(dir, 8)?;
    if dir < 8 || !(3..=6).contains(&oc) {
        ok = false;
    }
    let ended = t0 >= l.day;
    let holder = if rem(oc, 2)? == 1 { SIDE_A } else { SIDE_B };
    let mut own = kind == KIND_WITHDRAW && tk.side == holder && on.key_of(holder) == Some(*stater_key);
    // (Decision 216: an ended option of a position of both margins is written entered again at its day; before D a
    // line is worthless or exercised.)
    let mut wl = l.line;
    if ended && !on.behind() {
        wl = crate::options::ENTERED;
        own = false;
    }
    if !ended && l.line > 1 {
        ok = false;
    }
    let mut u = 0;
    if skip == 0 && rd(&said, 100)? == i as i64 {
        u = rd(&said, 108)?;
    }
    if kind == KIND_WITHDRAW && u != 0 {
        ok = false;
    }
    if !ended {
        if (kind == KIND_CLOSE && called == 0) || (kind == KIND_WITHDRAW && i as i64 == skip) {
            ok = false;
        }
    } else if kind == KIND_LIQUIDATE && u != 0 {
        ok = false;
    }
    if i as i64 == skip {
        let head = [vec![0x20], blake2b(&[i9(OPTION_TAG), lg[..33].to_vec()].concat()).to_vec(), lg[33..84].to_vec()].concat();
        if head[..] != said[24..108] || rd(&said, 108)? != l.size {
            ok = false;
        }
    }
    if ok {
        let (size, scale) = (l.size, l.scale);
        let worth = qe(size, scale, a)?;
        let we = qe(size, scale, l.entry)?;
        let wk = qe(size, scale, strike)?;
        let (mut va, mut ve) = (sub(worth, wk)?, sub(we, wk)?);
        if oc >= 5 {
            va = sub(0, va)?;
            ve = sub(0, ve)?;
        }
        let (va, ve) = (va.max(0), ve.max(0));
        let mut d = sub(va, ve)?;
        let (mut ua, mut ub, mut xa, mut xb) = (worth, worth, 0, 0);
        if rem(oc, 2)? == 0 {
            d = sub(0, d)?;
            ub = 0;
            xb = va;
        } else {
            ua = 0;
            xa = va;
        }
        if ended {
            (ua, ub, xa, xb) = (0, 0, 0, 0);
        }
        let sums = [(row.gain, before.gain, d), (row.wa, before.wa, ua), (row.wb, before.wb, ub), (row.ea, before.ea, xa), (row.eb, before.eb, xb)];
        for (r, b, m) in sums {
            if r != add(b, m)? {
                ok = false;
            }
        }
        let mut h = before.h;
        if i as i64 != skip {
            let mut left = size;
            if u != 0 {
                if u <= 0 || u >= size || said[91..99] != lg[67..75] {
                    ok = false;
                } else {
                    left = sub(size, u)?;
                }
            }
            let body = [&before.h[..], &lg[..85], &sm8(left), &lg[93..103], &sm8(a), &lg[111..129]].concat();
            h = blake2b(&[&body[..], &i9(wl)].concat());
            if own && h != row.h {
                h = blake2b(&[&body[..], &i9(sub(1, l.line)?)].concat());
            }
        }
        if h != row.h {
            ok = false;
        }
    }
    Some(ok)
}

/// The verdict of row `i` (from 0) of a statement of `kind` at `t0` on `on` (as it binds it), stated by `stater_key`,
/// opened by its place (the position's chain before leg `i` and that leg): its answer's verdict (`row_judged`), wrong
/// where its place's chain does not open it or its numbers fail the script. A row beyond the legs or the trace is right.
pub fn row_right(on: &OptionBilateral, kind: i64, t0: i64, tk: &PosWithdraw, stater_key: &[u8; 32], i: usize) -> bool {
    let Some(l) = on.legs.get(i) else { return true };
    if i >= tk.rows.len() {
        return true;
    }
    row_judged(on, kind, t0, tk, stater_key, i + 1, &on.chain_before(i), l) == Some(true)
}

/// The verdict of the row at place `i` (from 1), opened by its own chain whatever its place (review IR26-3 and IR26-4,
/// joined to the options): `Some(false)` of a row of the seed; `None` where no chain of the position opens it (its
/// stater's alone) or its script fails on its numbers.
pub fn row_by_chain(on: &OptionBilateral, kind: i64, t0: i64, tk: &PosWithdraw, stater_key: &[u8; 32], i: usize) -> Option<bool> {
    let row = tk.rows.get(i.checked_sub(1)?)?;
    match opening(on, &row.g)? {
        None => Some(false),
        Some((k, prev)) => row_judged(on, kind, t0, tk, stater_key, i, &prev, &on.legs[k]),
    }
}

/// The chain check of a trace (`thin::Position::rows_wrong_point_priced`'s, over this position's chains): counted from
/// the end, the last row that does not carry its own chain; of the seed, or the last row itself, that row (2k - 1);
/// else the row after it (2k + 1), which carries the position's own chain and is opened by that chain's own opening,
/// not the row before it: wrong. `None`: every row carries its own chain.
pub fn chain_wrong(on: &OptionBilateral, rows: &[Row]) -> Option<i64> {
    let (n, m) = (rows.len(), on.legs.len());
    let chain: Vec<[u8; 32]> = (0..=m).map(|k| on.chain_before(k)).collect();
    let own = |k: usize| -> Option<[u8; 32]> { (k + m >= n + 1).then(|| chain[k + m - n]) };
    let k = (1..=n).rev().find(|k| own(*k) != Some(rows[k - 1].g) || rows[k - 1].g == [0; 32])?;
    Some(if rows[k - 1].g == [0; 32] || k == n { 2 * k as i64 - 1 } else { 2 * k as i64 + 1 })
}

/// The first row of a statement's trace that is wrong, each opened by its own chain (review IR24-1 and IR25-1, joined
/// to the options): where its end is answered by neither verdict (`end_judged`), the point its dispute is answered at
/// (`KpfBiAnswerRowOption` and `KpfStmtAnswerRow` answer a point other than the one disputed where they answer it
/// WRONG). The chain check first (`chain_wrong`), then each row in order. `None`: every row is right, or the last row
/// carries neither the root nor the seed (no row of it is one the position's own chains open: its point 0, which the
/// ends answer WRONG of such a trace, reading no number of it).
pub fn wrong_row(on: &OptionBilateral, kind: i64, t0: i64, tk: &PosWithdraw, stater_key: &[u8; 32]) -> Option<i64> {
    let last = tk.rows.last()?;
    if last.g != on.legs_root() && last.g != [0; 32] {
        return None;
    }
    if let Some(p) = chain_wrong(on, &tk.rows) {
        return (row_by_chain(on, kind, t0, tk, stater_key, ((p + 1) / 2) as usize) == Some(false)).then_some(p);
    }
    // (A row the script answers by neither verdict is not named: its dispute would lapse. Nor a row the trace does not
    // have, which its answer takes as right.)
    for i in 0..on.legs.len().min(tk.rows.len()) {
        match row_by_chain(on, kind, t0, tk, stater_key, i + 1) {
            Some(true) => {}
            Some(false) => return Some(2 * i as i64 + 1),
            None => return None,
        }
    }
    None
}

/// The day note of a market at a day, as `KpfBiAnswerPriceOption` reads it: its price, spread and band.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DayBand {
    pub price: i64,
    pub spread: i64,
    pub lo: i64,
    pub hi: i64,
}

/// Whether a higher price favours the stater of row `i`'s leg (`KpfBiAnswerPriceOption`): side A where A is long in
/// the leg (a futures leg of direction 1, a call A holds, a put A wrote), else B; `None` for a key of neither side.
pub fn favours_up(on: &OptionBilateral, l: &Leg, stater_key: &[u8; 32]) -> Option<bool> {
    let is_a = if *stater_key == on.x.a_key {
        true
    } else if *stater_key == on.x.b_key {
        false
    } else {
        return None;
    };
    let along = l.dir == 1 || (l.dir >= 8 && (l.dir % 8 == 3 || l.dir % 8 == 6));
    Some(is_a == along)
}

/// Whether row `i`'s price is read from the day note (an option at or after its day) rather than a citation of `t0`.
pub fn priced_by_day(on: &OptionBilateral, i: usize, t0: i64) -> bool {
    on.legs.get(i).is_some_and(|l| l.is_option() && l.ended(t0))
}

/// The verdict of row `i`'s price by a band (a citation's or a day note's): right within the narrow bounds, wrong beyond
/// the wide ones, `None` between (`thin::price_verdict`, the favour by the leg's code).
pub fn price_verdict(on: &OptionBilateral, tk: &PosWithdraw, stater_key: &[u8; 32], i: usize, lo: i64, hi: i64, spread: i64) -> Option<bool> {
    let l = on.legs.get(i)?;
    let row = tk.rows.get(i)?;
    let before = if i == 0 { Row::ZERO } else { tk.rows[i - 1] };
    if before.g != on.chain_before(i) {
        return Some(false);
    }
    crate::thin::price_verdict(&as_xleg(l), row.a, lo, hi, on.x.t.g_bps, spread, favours_up(on, l, stater_key))
}

// ---------------------------------------------------------------- the tool's statements

/// A statement the tool makes on an option position: the statement, what it says, and (of a withdrawal, a part or a
/// step) the position it leaves where it stands.
#[derive(Clone, Debug)]
pub struct Stated {
    pub st: Statement,
    pub tk: PosWithdraw,
    pub after: Option<OptionBilateral>,
    pub line: Option<(i64, i64)>,
}

impl OptionBilateral {
    fn stater_side(kind: i64, side: i64) -> i64 {
        if kind == KIND_LIQUIDATE {
            3 - side
        } else {
            side
        }
    }

    fn statement_of(&self, kind: i64, tk: &PosWithdraw, outs: Outs, t0: i64, held: i64, stater_key: [u8; 32]) -> Statement {
        let bound = self.bound_by(kind, tk.side, t0, &stater_key);
        let who = OptionBilateral::stater_side(kind, tk.side);
        Statement { position: bound.hash(), dispute_period: self.x.dispute_period, max_delay: self.x.t.late_daa, kind, t0, arg: tk.arg(), outs, bond: self.bond_of(who), stater_key, held }
    }

    /// A withdrawal (kind 2) of `amount` by `side` at the prices `a` of `t0`, optionally cutting leg `k` by `u` (a part:
    /// of a futures leg, never of an option), and, where `side` holds an option and states with its own key, writing its line
    /// `line`. Refused where its end would answer it wrong.
    #[allow(clippy::too_many_arguments)]
    pub fn take(&self, side: i64, amount: i64, a: &[i64], t0: i64, held: i64, cut: (i64, i64), line: Option<i64>) -> Result<Stated> {
        if a.len() != self.legs.len() {
            return no("a price a leg");
        }
        if self.writer_behind() {
            // (Step O3b: the holder's mark out of the writer's reserve, its line worthless; the writer behind takes
            // nothing out here: its reserve's owner withdraws from the reserve.)
            if side != SIDE_A || cut.1 != 0 || line.is_some_and(|l| l != crate::options::WORTHLESS) {
                return no("with the writer behind its reserve the holder alone marks and withdraws, no part, its line worthless (docs/DESIGN-OPTIONS.md 4.3, decision 100)");
            }
            return crate::option_behind::mark_by(self, amount, *a.first().unwrap_or(&0), t0, held, None);
        }
        if self.behind() && (side != SIDE_B || cut.1 != 0 || line.is_some() || amount < PAY_MIN) {
            return no("with the holder behind its reserve the writer alone withdraws, an amount of 0.1 KAS or more and no part, and no line is written: the leg is never entered again (docs/DESIGN-OPTIONS.md 4.2)");
        }
        let key = self.key_of(side).ok_or_else(|| Error::Invalid("a side is a (1) or b (2)".into()))?;
        let bound = self.bound_by(KIND_WITHDRAW, side, t0, &key);
        let ln = line.map(|l| (side, l));
        let rows = self.trace(a, t0, 0, cut, ln);
        let tk = if cut.1 != 0 {
            let sc = self.legs.get((cut.0 - 1).max(0) as usize).map(|l| l.scale).unwrap_or(0);
            PosWithdraw::of_cut(side, amount, rows, cut.0, sc, cut.1)
        } else {
            PosWithdraw { side, amount, rows, skip: 0, leave: None }
        };
        if cut.1 != 0 {
            let w = tk.cut_worth();
            let nw = tk.rows.last().map(|r| r.wa.max(r.wb)).unwrap_or(0);
            if w.checked_mul(BPS).is_none_or(|x| x < nw.saturating_mul(self.x.t.g_bps)) || w < PART_LEAST || w > nw {
                return no("a part cuts at least the tolerance's share of the greater notional and a piece worth 0.2 KAS (review IR19-3)");
            }
        }
        let hd = risk_head(&bound, KIND_WITHDRAW, t0, &tk.said()).ok_or_else(|| Error::Invalid("no companion takes the position: one leg, or two to five (decision 58 of docs/DESIGN-OPTIONS.md)".into()))?;
        let Some((outs, after)) = withdraw_end(&bound, KIND_WITHDRAW, t0, &tk, &key, held, &hd, ln) else {
            return no(format!("its end would answer it wrong: the side keeps its floor (its line {} at the line's rate, what it wrote {}, the ask) and neither side may be below its line", hd.lsn, hd.ws));
        };
        if !(0..tk.rows.len()).all(|i| row_right(&bound, KIND_WITHDRAW, t0, &tk, &key, i)) {
            return no("a row would be wrong: no part cuts an option, before its day (an exercise before the day: docs/DESIGN-OPTIONS.md 2.7) or after (it counts in no notional: decision 279 of docs/DESIGN-SPLIT.md)");
        }
        let st = self.statement_of(KIND_WITHDRAW, &tk, outs, t0, held, key);
        Ok(Stated { st, tk, after: Some(after), line: ln })
    }

    /// The most `side` withdraws at the prices `a` of `t0`, nothing cut: its due less its floor.
    pub fn take_max(&self, side: i64, a: &[i64], t0: i64) -> i64 {
        if self.writer_behind() {
            // (Step O3b: the holder's due less its floor; the writer behind takes nothing out of the position.)
            return if side == SIDE_A { crate::option_behind::mark_max(self, *a.first().unwrap_or(&0), t0) } else { 0 };
        }
        let Some(key) = self.key_of(side) else { return 0 };
        let bound = self.bound_by(KIND_WITHDRAW, side, t0, &key);
        let rows = self.trace(a, t0, 0, (0, 0), None);
        let tk = PosWithdraw { side, amount: 0, rows, skip: 0, leave: None };
        let Some(hd) = risk_head(&bound, KIND_WITHDRAW, t0, &tk.said()) else { return 0 };
        let row = tk.rows.last().copied().unwrap_or(Row::ZERO);
        let pot = self.pot();
        let due_a = (self.x.a_margin + row.gain).clamp(0, pot);
        let due = if side == SIDE_A { due_a } else { pot - due_a };
        let ask = self.x.counter_margin_of(side);
        let floor = hd.lsn.max(hd.ws).max(ask).min(due);
        // (With the holder behind its reserve the writer alone withdraws, and the holder is never measured.)
        if self.behind() && side != SIDE_B {
            return 0;
        }
        if (!self.behind() && pot - due < hd.loq) || due < hd.lsq {
            return 0;
        }
        (due - floor).max(0)
    }

    /// An end (kind 3 or 4) of `side` at the prices `a` of `t0`: a close by its key, or a whole liquidation by the
    /// other's. Refused where its end would answer it wrong.
    pub fn end(&self, kind: i64, side: i64, a: &[i64], t0: i64, held: i64) -> Result<Stated> {
        if a.len() != self.legs.len() {
            return no("a price a leg");
        }
        let who = OptionBilateral::stater_side(kind, side);
        let key = self.key_of(who).ok_or_else(|| Error::Invalid("a side is a (1) or b (2)".into()))?;
        if self.writer_behind() {
            // (Step O3b: a close of either side by its own key, measured by nobody; no liquidation.)
            if kind != KIND_CLOSE {
                return no("with the writer behind its reserve no side is liquidated in the position: the holder is never below its line, and the writer's reserve is called by a note it cannot pay (docs/DESIGN-OPTIONS.md 4.3)");
            }
            return crate::option_behind::close_by(self, side, *a.first().unwrap_or(&0), t0, held, key, None);
        }
        let bound = self.bound_by(kind, side, t0, &key);
        let n = self.legs.len();
        let skip = if n == 1 { 1 } else { 0 };
        let rows = self.trace(a, t0, skip, (0, 0), None);
        let mut tk = PosWithdraw { side, amount: 0, rows, skip, leave: if n == 1 { Some(leave_of(&self.legs[0])) } else { None } };
        let hd = risk_head(&bound, kind, t0, &tk.said()).ok_or_else(|| Error::Invalid("no companion takes the position: one leg, or two to five (decision 58 of docs/DESIGN-OPTIONS.md)".into()))?;
        if kind == KIND_LIQUIDATE {
            let row = tk.rows.last().copied().unwrap_or(Row::ZERO);
            let pot = self.pot();
            let due_a = (self.x.a_margin + row.gain).clamp(0, pot);
            let mine = if side == SIDE_A { due_a } else { pot - due_a };
            tk.amount = rate_down(row.wa.max(row.wb), self.x.t.liq_fee_bps).min(mine);
        }
        for i in 0..n {
            if !row_right(&bound, kind, t0, &tk, &key, i) {
                return no("a row would be wrong: a close of an option before its day is an exercise before the day (docs/DESIGN-OPTIONS.md 2.7); before it the side sells its side or both sign a close");
            }
        }
        let e = close_end(&bound, kind, &tk, &key, held, &hd).ok_or_else(|| {
            Error::Invalid(if kind == KIND_LIQUIDATE { format!("its end would answer it wrong: the side is not below its line ({}), or a step of its leg restores it (a whole liquidation is refused where one does: docs/DESIGN-OPTIONS.md 2.7)", hd.lsq) } else { format!("its end would answer it wrong: the side is below its line ({}) and the other is not below its own", hd.lsn) })
        })?;
        let outs = close_outs(&bound, side, e, &key, None).ok_or_else(|| Error::Invalid("the end pays no entry of 0.1 KAS or more".into()))?;
        let st = self.statement_of(kind, &tk, outs, t0, held, key);
        Ok(Stated { st, tk, after: None, line: None })
    }

    /// A close (kind 4) by `side`'s key.
    pub fn close(&self, side: i64, a: &[i64], t0: i64, held: i64) -> Result<Stated> {
        self.end(KIND_CLOSE, side, a, t0, held)
    }

    /// What a ticket of `side` states at the prices `a` of `t0`, by `stater_key` (any key), through the side's exit note
    /// `n`, its k the leg's place here (`ExitNote::on_option`): a level that keeps units parts leg k (a futures leg) down
    /// to them; a level that keeps nothing, and the note's time, take leg k out whole, or close a position of one leg. So
    /// no leg the ticket does not name leaves by it, whatever merges made of its position (decision 277 of
    /// docs/DESIGN-SPLIT.md). A part's and a leg out's amount is the fee, a close's fee its last entry. Refused where the
    /// state script refuses it or an answer would find it wrong.
    pub fn by_ticket(&self, side: i64, a: &[i64], t0: i64, held: i64, stater_key: [u8; 32], n: &crate::exit::ExitNote) -> Result<Stated> {
        if a.len() != self.legs.len() {
            return no("a price a leg");
        }
        if n.side != side || n.on_option(self).map(|m| m.k) != Some(n.k) {
            return no("the ticket is not of this side of this position: the side stated on its own, handed over or merged into a position of a later time, or its leg is gone");
        }
        let k = n.k as usize;
        let l = self.legs[k - 1];
        let g = self.x.t.g_bps;
        if l.is_option() && (n.lo != 0 || n.hi != 0 || n.after < l.day) {
            return no("a ticket on an option's leg has no level, and its time is at the option's day or after");
        }
        let whole = n.close_fires(a[k - 1], t0, g);
        let part = if whole { None } else { n.part_keep(a[k - 1], g) };
        if !whole && part.is_none() {
            return no("no level of the ticket fires at its leg's price, nor has its time come");
        }
        let kind = if whole && self.legs.len() == 1 { KIND_CLOSE } else { KIND_WITHDRAW };
        let bound = self.bound_by(kind, side, t0, &stater_key);
        let tk = if let Some(keep) = part {
            if keep >= l.size {
                return no("the fired level keeps as many units as the leg has, or more: it cuts nothing (a level fires once)");
            }
            let u = l.size - keep;
            PosWithdraw::of_cut(side, n.fee, self.trace(a, t0, 0, (n.k, u), None), n.k, l.scale, u)
        } else {
            PosWithdraw { side, amount: if kind == KIND_CLOSE { 0 } else { n.fee }, rows: self.trace(a, t0, n.k, (0, 0), None), skip: n.k, leave: Some(leave_of(&l)) }
        };
        if part.is_some() {
            let w = tk.cut_worth();
            let nw = tk.rows.last().map(|r| r.wa.max(r.wb)).unwrap_or(0);
            if w.checked_mul(BPS).is_none_or(|x| x < nw.saturating_mul(g)) || w < PART_LEAST {
                return no("a part cuts at least the tolerance's share of the greater notional and a piece worth 0.2 KAS (review IR19-3)");
            }
        }
        if !(0..tk.rows.len()).all(|i| row_right(&bound, kind, t0, &tk, &stater_key, i)) {
            return no("a row would be wrong: a close of an option before its day is an exercise before the day (docs/DESIGN-OPTIONS.md 2.7)");
        }
        let hd = risk_head(&bound, kind, t0, &tk.said()).ok_or_else(|| Error::Invalid("no companion takes the position: one leg, or two to five (decision 58 of docs/DESIGN-OPTIONS.md)".into()))?;
        let wrong = || Error::Invalid("its end would answer it wrong: the side keeps its floor on what stays, the fee out of it, and neither side may be below its line".into());
        let (outs, after) = if kind == KIND_CLOSE {
            let e = close_end(&bound, kind, &tk, &stater_key, held, &hd).ok_or_else(wrong)?;
            (close_outs(&bound, side, e, &stater_key, Some(n.fee)).ok_or_else(|| Error::Invalid("the side's due cannot pay the ticket's fee and stay a payment (0.1 KAS)".into()))?, None)
        } else {
            let (o, p) = withdraw_end(&bound, kind, t0, &tk, &stater_key, held, &hd, None).ok_or_else(wrong)?;
            (o, Some(p))
        };
        let st = self.statement_of(kind, &tk, outs, t0, held, stater_key);
        Ok(Stated { st, tk, after, line: None })
    }

    /// A whole liquidation (kind 3) of `side` by the other side's key.
    pub fn liquidate(&self, side: i64, a: &[i64], t0: i64, held: i64) -> Result<Stated> {
        self.end(KIND_LIQUIDATE, side, a, t0, held)
    }

    /// A step (kind 3 with a cut) of `side` by the other side's key at the prices `a` of `t0`, cutting leg `k` by a u that
    /// restores the side where u - 1 does not, the least from below the least of the companion's candidates that
    /// restores. Refused where no cut restores it, or it is not below its line.
    pub fn step(&self, side: i64, k: i64, a: &[i64], t0: i64, held: i64) -> Result<Stated> {
        let key = self.key_of(3 - side).ok_or_else(|| Error::Invalid("a side is a (1) or b (2)".into()))?;
        let l = *self.legs.get((k - 1).max(0) as usize).ok_or_else(|| Error::Invalid("a step names its leg k".into()))?;
        let bound = self.bound_by(KIND_LIQUIDATE, side, t0, &key);
        let try_u = |u: i64| -> Option<Stated> {
            let rows = self.trace(a, t0, 0, (k, u), None);
            let mut tk = PosWithdraw::of_cut(side, 0, rows, k, l.scale, u);
            let nw = tk.rows.last().map(|r| r.wa.max(r.wb)).unwrap_or(0);
            let liq = self.x.t.liq_fee_bps;
            tk.amount = rate_down(q(u, l.scale, tk.rows[k as usize - 1].a), liq).max(FEE_MIN).min(rate_down(nw, liq));
            let hd = risk_head(&bound, KIND_LIQUIDATE, t0, &tk.said())?;
            let (outs, after) = withdraw_end(&bound, KIND_LIQUIDATE, t0, &tk, &key, held, &hd, None)?;
            if !(0..tk.rows.len()).all(|i| row_right(&bound, KIND_LIQUIDATE, t0, &tk, &key, i)) {
                return None;
            }
            let st = self.statement_of(KIND_LIQUIDATE, &tk, outs, t0, held, key);
            Some(Stated { st, tk, after: Some(after), line: None })
        };
        // (Whether u restores: the line after it at the line's rate holds the due less the fee.)
        let restores = |u: i64| -> bool {
            let rows = self.trace(a, t0, 0, (k, u), None);
            let tk = PosWithdraw::of_cut(side, 0, rows, k, l.scale, u);
            let Some(hd) = risk_head(&bound, KIND_LIQUIDATE, t0, &tk.said()) else { return false };
            let row = tk.rows.last().copied().unwrap_or(Row::ZERO);
            let pot = self.pot();
            let due_a = (self.x.a_margin + row.gain).clamp(0, pot);
            let due = if side == SIDE_A { due_a } else { pot - due_a };
            let nw = row.wa.max(row.wb);
            let liq = self.x.t.liq_fee_bps;
            let fee = rate_down(q(u, l.scale, row.a), liq).max(FEE_MIN).min(rate_down(nw, liq));
            due - fee >= hd.csu
        };
        let n = l.size;
        if n < 2 {
            return no("a step cuts a leg of two units or more");
        }
        let first = (1..n).step_by(1.max((n / 64) as usize)).chain([n - 1]).find(|u| restores(*u));
        let Some(c) = first else { return no("no step of the leg restores the side: a whole liquidation, or nothing") };
        let (mut lo, mut hi) = (0, c);
        while hi - lo > 1 {
            let m = lo + (hi - lo) / 2;
            if restores(m) {
                hi = m;
            } else {
                lo = m;
            }
        }
        try_u(hi).ok_or_else(|| Error::Invalid("its end would answer it wrong: the side is not below its line, or the cut found is not the least that restores it".into()))
    }

    /// What the other side's tool states on `side` below its line at the prices `a` of `t0`: a step where one restores,
    /// else the whole liquidation. `Ok(None)` where the side is not below its line.
    pub fn liq_or_step(&self, side: i64, a: &[i64], t0: i64, held: i64) -> Result<Option<Stated>> {
        // (Step O3b: with the writer behind its reserve no side is liquidated in the position.)
        if self.writer_behind() {
            return Ok(None);
        }
        // (Of several legs, the step of the leg whose least cut is worth least: its fee and what leaves are least.
        // Decision 61 of docs/DESIGN-OPTIONS.md.)
        let steps: Vec<Stated> = (1..=self.legs.len() as i64).filter_map(|k| self.step(side, k, a, t0, held).ok()).collect();
        if let Some(s) = steps.into_iter().min_by_key(|s| s.tk.cut_worth()) {
            return Ok(Some(s));
        }
        match self.liquidate(side, a, t0, held) {
            Ok(s) => Ok(Some(s)),
            Err(_) => Ok(None),
        }
    }
}

// ---------------------------------------------------------------- an option object, as a file holds it

/// Reads a leg of 111 or 138 bytes back (`Leg::bytes`), refusing anything that is not exactly one.
pub fn leg_read(b: &[u8]) -> Option<Leg> {
    if b.len() != 111 && b.len() != 138 {
        return None;
    }
    let int = |at: usize| crate::state::int8(&b[at..at + 8]);
    let h32 = |at: usize| -> [u8; 32] { b[at..at + 32].try_into().expect("32") };
    let opt = b.len() == 138;
    let l = Leg { market: h32(1), committee: h32(34), scale: int(67), size: int(85), dir: int(94), entry: int(103), day: if opt { int(112) } else { 0 }, premium: if opt { int(121) } else { 0 }, line: if opt { int(130) } else { 0 }, price_max: int(76) };
    (l.bytes() == b && l.is_option() == opt).then_some(l)
}

/// The position of both margins its terms (90 bytes) and its moving part (183) say, no leg in it: the option family
/// keeps its legs beside it.
pub fn bilateral_of(terms: &[u8], moving: &[u8]) -> Result<crate::bilateral::Bilateral> {
    let bad = |why: &str| Error::Decode(format!("not an option position: {why}"));
    if moving.len() != 183 || moving[0] != 0x20 || moving[33] != 0x20 || (0..13).any(|i| moving[66 + 9 * i] != 0x08) {
        return Err(bad("its moving part is 183 bytes of pushes"));
    }
    let t = crate::bilateral::terms_read(terms).ok_or_else(|| bad("its terms are ten pushed numbers"))?;
    let v = |i: usize| crate::state::int8(&moving[i..i + 8]);
    let x = crate::bilateral::Bilateral {
        t,
        legs: vec![],
        a_key: moving[1..33].try_into().expect("32"),
        b_key: moving[34..66].try_into().expect("32"),
        a_margin: v(67),
        b_margin: v(76),
        cooldown: v(85),
        dispute_period: v(103),
        bond_bps: v(112),
        a_counter_margin: v(121),
        b_counter_margin: v(130),
        birth: [moving[139..147].try_into().expect("8"), moving[148..156].try_into().expect("8")],
        count: v(157),
        a_cooldown: v(166),
        b_cooldown: v(175),
        fees: vec![],
    };
    if x.moving() != moving || v(94) != t.late_daa {
        return Err(bad("its bytes, or a max delay not the terms'"));
    }
    Ok(x)
}

/// An object of options on the form of both margins, as a file holds its state (the chain holds its hash): an option
/// position, a statement on one (the position as it binds it, the statement and its words), such a statement disputed at
/// a point.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OptionObj {
    Position(OptionBilateral),
    Statement { on: OptionBilateral, st: Statement, said: Vec<u8> },
    Pointed { on: OptionBilateral, q: crate::thin::Pointed, said: Vec<u8> },
    /// A statement that stands again, frozen by `KpfStmtHold` (docs/DESIGN-STAKE-CAP.md 5.2; decision 265): the option
    /// statement object it holds, the key F goes back to at a void, and F.
    Frozen { of: Box<OptionObj>, back: [u8; 32], f: i64 },
}

/// An option position's bytes in a file: its 90 bytes of terms, its base, the count of its legs, each leg's length and
/// bytes, and its 183 bytes.
fn option_position_bytes(p: &OptionBilateral) -> Vec<u8> {
    let mut v = [p.terms(), sm8(p.base).to_vec(), vec![p.legs.len() as u8]].concat();
    for l in &p.legs {
        let b = l.bytes();
        v.push(b.len() as u8);
        v.extend(b);
    }
    v.extend(p.moving());
    v
}

fn option_position_read(b: &[u8], wide: bool) -> Result<(OptionBilateral, usize)> {
    let bad = |why: &str| Error::Decode(format!("not the state of an option object: {why}"));
    let (p, at) = option_position_read183(b)?;
    if !wide {
        return Ok((p, at));
    }
    // (The 249 form: the holder's reserve pushed, then the writer's, one of them 32 zero bytes: steps O3a and O3b.)
    let tail = b.get(at..at + 66).ok_or_else(|| bad("the 249 form's two ids"))?;
    if tail[0] != 0x20 || tail[33] != 0x20 || (tail[34..66] == [0; 32]) == (tail[1..33] == [0; 32]) {
        return Err(bad("the 249 form of an option position: one side's reserve, and none for the other"));
    }
    Ok((OptionBilateral { sid_a: tail[1..33].try_into().expect("32"), sid_b: tail[34..66].try_into().expect("32"), ..p }, at + 66))
}

fn option_position_read183(b: &[u8]) -> Result<(OptionBilateral, usize)> {
    let bad = |why: &str| Error::Decode(format!("not the state of an option object: {why}"));
    let base = crate::state::int8(b.get(90..98).ok_or_else(|| bad("its base"))?);
    let k = *b.get(98).ok_or_else(|| bad("its legs"))? as usize;
    let mut at = 99;
    let mut legs = vec![];
    for _ in 0..k {
        let n = *b.get(at).ok_or_else(|| bad("a leg"))? as usize;
        legs.push(b.get(at + 1..at + 1 + n).and_then(leg_read).ok_or_else(|| bad("a leg"))?);
        at += 1 + n;
    }
    let moving = b.get(at..at + 183).ok_or_else(|| bad("its moving part"))?;
    let x = bilateral_of(&b[..90], moving)?;
    if legs.is_empty() || legs.len() > 6 || x.count % MARK != legs.len() as i64 || base < 0 {
        return Err(bad("one to six legs, its count's, and a base not below nothing"));
    }
    Ok((OptionBilateral { x, legs, base, sid_a: [0; 32], sid_b: [0; 32] }, at + 183))
}

impl OptionObj {
    pub fn hash(&self) -> [u8; 32] {
        match self {
            OptionObj::Position(p) => p.hash(),
            OptionObj::Statement { st, .. } => st.hash(),
            OptionObj::Pointed { q, .. } => q.hash(),
            OptionObj::Frozen { .. } => self.frozen().map(|f| f.hash()).unwrap_or([0; 32]),
        }
    }

    pub fn kind(&self) -> &'static str {
        match self {
            OptionObj::Position(_) => "option position",
            OptionObj::Statement { .. } => "option statement",
            OptionObj::Pointed { .. } => "disputed option statement",
            OptionObj::Frozen { .. } => "frozen option statement",
        }
    }

    /// The statement a statement object holds.
    pub fn stated(&self) -> Option<&Statement> {
        match self {
            OptionObj::Statement { st, .. } => Some(st),
            _ => None,
        }
    }

    /// A frozen statement's hold (`hold::Frozen`), of the statement its object holds.
    pub fn frozen(&self) -> Option<crate::hold::Frozen> {
        match self {
            OptionObj::Frozen { of, back, f } => of.stated().map(|st| crate::hold::Frozen { st: *st, back: *back, f: *f }),
            _ => None,
        }
    }

    /// The position the object is of: a statement's as it binds it, a frozen one's as its statement binds it.
    pub fn position(&self) -> &OptionBilateral {
        match self {
            OptionObj::Position(p) => p,
            OptionObj::Statement { on, .. } | OptionObj::Pointed { on, .. } => on,
            OptionObj::Frozen { of, .. } => of.position(),
        }
    }

    /// Kind 1 an option position; 2 a statement on one (the position as it binds it, the statement, the words); 3 the
    /// same disputed at a point (the disputer's key and the point before the words). Of a position of the 249 form (the
    /// holder behind its reserve, step O3a), 11, 12 and 13, its moving part of 249 bytes.
    pub fn encode(&self) -> Vec<u8> {
        let wide = |p: &OptionBilateral, k: u8| if p.behind() { k + 10 } else { k };
        match self {
            OptionObj::Position(p) => [vec![wide(p, 1)], option_position_bytes(p)].concat(),
            OptionObj::Statement { on, st, said } => [vec![wide(on, 2)], option_position_bytes(on), crate::bilateral::stated_bytes(st), said.clone()].concat(),
            OptionObj::Pointed { on, q, said } => [vec![wide(on, 3)], option_position_bytes(on), crate::bilateral::stated_bytes(&q.st), q.disputer.to_vec(), sm8(q.point).to_vec(), said.clone()].concat(),
            OptionObj::Frozen { of, back, f } => [vec![crate::hold::HOLD_TAG as u8], back.to_vec(), sm8(*f).to_vec(), of.encode()].concat(),
        }
    }

    pub fn decode(b: &[u8]) -> Result<OptionObj> {
        let bad = |why: &str| Error::Decode(format!("not the state of an option object: {why}"));
        let (kind, rest) = b.split_first().ok_or_else(|| bad("empty"))?;
        // (Kind 41, the hold's tag: a frozen statement, the key F goes back to and F before the statement object.)
        if *kind == crate::hold::HOLD_TAG as u8 {
            if rest.len() < 40 {
                return Err(bad("a frozen statement's key and F"));
            }
            let of = OptionObj::decode(&rest[40..])?;
            if of.stated().is_none_or(|st| !st.stands_again()) {
                return Err(bad("a frozen statement holds a statement that stands again"));
            }
            return Ok(OptionObj::Frozen { of: Box::new(of), back: rest[..32].try_into().expect("32"), f: crate::state::int8(&rest[32..40]) });
        }
        if *kind > 13 {
            return Err(bad("unknown kind"));
        }
        let (on, at) = option_position_read(rest, *kind > 10)?;
        let kind = &(kind % 10);
        match kind {
            1 if at == rest.len() => Ok(OptionObj::Position(on)),
            2 | 3 => {
                let (st, n) = crate::bilateral::stated_read(&rest[at..]).ok_or_else(|| bad("a statement"))?;
                let mut at = at + n;
                let q = if *kind == 3 {
                    let d = rest.get(at..at + 40).ok_or_else(|| bad("a disputed point"))?;
                    at += 40;
                    Some(crate::thin::Pointed { st, disputer: d[..32].try_into().expect("32"), point: crate::state::int8(&d[32..40]) })
                } else {
                    None
                };
                let said = rest[at..].to_vec();
                if st.position != on.hash() || st.arg != blake2b(&said) || PosWithdraw::read(&said).is_none() {
                    return Err(bad("the statement is not of the position and the words its file gives"));
                }
                Ok(match q {
                    Some(q) => OptionObj::Pointed { on, q, said },
                    None => OptionObj::Statement { on, st, said },
                })
            }
            _ => Err(bad("unknown kind")),
        }
    }
}

impl OptionBilateral {
    /// The position `KpfStmtVoid` writes again of `st`, a statement that binds this position, landed at `landed`
    /// (`Bilateral::voided`, shown as an option position is: its marked fixed part).
    pub fn voided(&self, st: &Statement, landed: u64) -> OptionBilateral {
        let shown = self.shown();
        let mut x = self.clone();
        if st.void_rule(landed, true) == crate::thin::VoidRule::LateBilateral {
            if let Some((_, _, credit)) = st.void_split_shown(landed, &shown) {
                // (On the 249 form the side behind has no margin: `KpfStmtVoid` credits the side in the position alone
                // where it did not state, `thin::void_credit_at`.)
                match crate::thin::void_credit_at(&shown, &st.stater_key) {
                    Some(at) if at == crate::thin::SHOWN_A_MARGIN_AT => x.x.a_margin += credit,
                    Some(_) => x.x.b_margin += credit,
                    None => {}
                }
            }
        }
        x
    }
}
