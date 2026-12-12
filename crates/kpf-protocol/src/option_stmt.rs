//! Statements on a position of both margins with an option leg, step O1 of docs/DESIGN-OPTIONS.md (3.1; "As built, O1"):
//! the trace a statement shows (`KpfStmtAnswerRow` of a futures row, `KpfBiAnswerRowOption` of an option row), the head
//! `KpfBiRiskOption` writes, the outputs `KpfBiStateOption` and the two ends hold, and the verdicts of
//! `KpfBiAnswerWithdrawOption` and `KpfBiAnswerCloseOption`, each as the script computes it; then the tool's statements,
//! each refused where its own end would answer it wrong.
//!
//! `KpfBiRiskOption` takes a position of one leg, as the match writes it; a position of several legs, which a merge
//! writes (step O2), is answered beside `KpfBiRiskOptionLegs` (`option_legs`). `options::risk` is the model of R over
//! several legs, and the tests hold both to it.

use crate::bilateral::{two_bond, NOTE_MIN, PAY_MIN, PART_LEAST};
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
/// `quoteAt` in 64 bits, as a script computes it where it does not fail.
fn q(n: i64, sc: i64, p: i64) -> i64 {
    quote(n, sc, p) as i64
}
fn rate_up(w: i64, r: i64) -> i64 {
    (w / BPS) * r + ((w % BPS) * r + BPS - 1) / BPS
}
fn rate_down(w: i64, r: i64) -> i64 {
    (w / BPS) * r + ((w % BPS) * r) / BPS
}
fn scaled(c: i64, nk: i64, mk: i64) -> i64 {
    (c / nk) * mk + ((c % nk) * mk + nk - 1) / nk
}

// ---------------------------------------------------------------- the position as the scripts are shown it

impl OptionBilateral {
    pub fn terms(&self) -> Vec<u8> {
        self.x.terms()
    }

    pub fn moving(&self) -> Vec<u8> {
        self.x.moving()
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
    /// withdrawal writes of each option it holds (`None`: each leg's own).
    pub fn trace(&self, a: &[i64], t0: i64, skip: i64, cut: (i64, i64), line: Option<(i64, i64)>) -> Vec<Row> {
        let mut rows: Vec<Row> = vec![];
        for (i, (l, p)) in self.legs.iter().zip(a).enumerate() {
            let before = rows.last().copied().unwrap_or(Row::ZERO);
            let u = if cut.0 == i as i64 + 1 { cut.1 } else { 0 };
            let ln = match line {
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

/// `legAt`: what `m` units of the leg gain A and B from `a` to `p`, and what the holder's line leaves out at `a`.
fn leg_at(f: &Lf, m: i64, a: i64, p: i64) -> (i64, i64, i64) {
    let (wa, wp) = (q(m, f.sc, a), q(m, f.sc, p));
    let (mut ga, mut gb) = (wp - wa, -(wp - wa));
    if f.dir != 1 {
        (ga, gb) = (gb, ga);
    }
    let mut lo = 0;
    if f.oc != 0 {
        let wk = q(m, f.sc, f.kk);
        let (mut vp, mut va) = (wp - wk, wa - wk);
        if f.oc >= 5 {
            vp = -vp;
            va = -va;
        }
        let mut hv = 0;
        lo = va.max(0);
        if f.ln == 1 {
            hv = vp - va;
            lo -= va;
        }
        let (vp, va) = (vp.max(0), va.max(0));
        ga = va - vp;
        gb = hv;
        if f.hs == 1 {
            ga = hv;
            gb = va - vp;
        }
    }
    (ga, gb, lo)
}

fn worst(gl: i64, gu: i64) -> i64 {
    (1 - gl).max(1 - gu).max(0)
}

/// The companion's corner: `m num / den` rounded down, exact below 2^32, else within two units; -10 for none.
pub fn corner(m: i64, num: i64, den: i64) -> i64 {
    let (num, den) = if den < 0 { (-num, -den) } else { (num, den) };
    if den > 0 && num >= 0 {
        if num / den < WIDE {
            let k = den / WIDE + 1;
            m * (num / den) + (m * ((num % den) / k)) / (den / k)
        } else {
            FAR
        }
    } else {
        -10
    }
}

/// `KpfBiRiskOption`'s head of a statement of `kind` at `t0` saying `said` on `on`, the position as the statement binds
/// it (one leg, or none with no row); of two rows or more, `KpfBiRiskOptionLegs`'s (`option_legs::risk_head_legs`, step
/// O2). `None` where the companion refuses (a side that is neither, a row not a leg's).
pub fn risk_head(on: &OptionBilateral, kind: i64, t0: i64, said: &[u8]) -> Option<RiskHead> {
    if said.len() > 228 {
        return crate::option_legs::risk_head_legs(on, kind, t0, said);
    }
    if said.len() != 116 && said.len() != 228 {
        return None;
    }
    let int = |b: &[u8], at: usize| crate::state::int8(&b[at..at + 8]);
    let s = int(said, 0);
    if s != SIDE_A && s != SIDE_B {
        return None;
    }
    let u = if int(said, 16) == 0 { int(said, 108) } else { 0 };
    let leg = if said.len() == 228 { Some(*on.legs.first()?) } else { None };
    if (said.len() == 228) != (on.legs.len() == 1) && !(said.len() == 116 && on.legs.is_empty()) {
        return None;
    }
    let t = &on.x.t;
    let mmr = t.mmr_bps;
    let rq = (mmr - t.g_bps).max(0);
    let rn = mmr + t.g_bps;
    let life = on.x.dispute_period.max(P_PRICE) + t.late_daa + on.x.dispute_period;
    let pot = on.pot();
    let mut raw = on.x.a_margin;
    if leg.is_some() {
        raw += int(said, 124);
    }
    let mut due_s = raw.clamp(0, pot);
    let (mut ups, mut upo) = (raw - pot, -raw);
    if s == SIDE_B {
        due_s = pot - due_s;
        (ups, upo) = (-raw, raw - pot);
    }
    let (ups, upo) = (ups.max(0), upo.max(0));
    let mut fine = 1;
    let mut a = if leg.is_some() { int(said, 116) } else { 1 };
    if a <= 0 {
        fine = 0;
        a = 1;
    }
    let (mut ended, mut size, mut f) = (true, 0, Lf { oc: 0, dir: 0, hs: 0, ln: 0, sc: 1, kk: 0 });
    if let Some(l) = leg {
        let oc = if l.is_option() { l.dir % 8 } else { 0 };
        ended = l.is_option() && t0 >= l.day;
        let ln = if l.is_option() && t0 + life < l.day { l.line } else { 0 };
        let hs = if oc % 2 == 1 { 1 } else { 2 };
        size = l.size;
        f = Lf { oc, dir: l.dir, hs, ln, sc: l.scale, kk: l.dir / 8 };
    }
    let ps = [a * (BPS - rq) / BPS, (a * (BPS + rq) + BPS - 1) / BPS, a * (BPS - rn) / BPS, (a * (BPS + rn) + BPS - 1) / BPS];
    let swap = |(x, y, l): (i64, i64, i64)| if s == SIDE_B { (y, x, l) } else { (x, y, l) };
    let (mut rsq, mut rsn, mut roq, mut ron, mut esk, mut eok, mut wsv) = (0, 0, 0, 0, 0, 0, 0);
    if !ended {
        let g: Vec<(i64, i64, i64)> = ps.iter().map(|p| swap(leg_at(&f, size, a, *p))).collect();
        rsq = worst(g[0].0, g[1].0);
        rsn = worst(g[2].0, g[3].0);
        roq = worst(g[0].1, g[1].1);
        ron = worst(g[2].1, g[3].1);
        if f.oc != 0 {
            let lo = g[0].2;
            let l = leg.expect("a leg");
            let ns = if f.oc <= 4 { q(size, f.sc, f.kk + l.premium) } else { q(size, f.sc, f.kk) };
            if f.hs == s {
                esk = lo;
            } else {
                eok = lo;
                wsv = rate_up(ns, mmr);
            }
        }
    }
    let es0 = (esk - ups).max(0);
    let eo0 = (eok - upo).max(0);
    let (mut csu, mut csv, mut cou) = (0, 0, 0);
    if u != 0 {
        (csu, csv, cou) = (rsn + es0, rsn + es0, ron + eo0);
        if !ended {
            for z in 0..2 {
                let m = size - u + z;
                let (x1, y1, l1) = swap(leg_at(&f, m, a, ps[2]));
                let (x2, y2, _) = swap(leg_at(&f, m, a, ps[3]));
                let e = (if f.oc != 0 && f.hs == s { l1 } else { 0 } - ups).max(0);
                let r = worst(x1, x2);
                if z == 0 {
                    csu = r + e;
                    let e = (if f.oc != 0 && f.hs != s { l1 } else { 0 } - upo).max(0);
                    cou = worst(y1, y2) + e;
                } else {
                    csv = r + e;
                }
            }
        }
    }
    let mut found = 0;
    if kind == KIND_LIQUIDATE && u == 0 && !ended {
        let liq = t.liq_fee_bps;
        let wmax = int(said, 132).max(int(said, 140));
        let most = rate_down(wmax, liq);
        let ek = if f.oc != 0 && f.hs == s { esk } else { 0 };
        let mut cs = vec![1, size - 1];
        for (cm, cn, cd) in [(size, esk - ups, ek), (f.sc, FEE_MIN * BPS, liq * a), (f.sc, wmax, a)] {
            let c = corner(cm, cn, cd);
            cs.extend([c - 1, c, c + 1, c + 2]);
        }
        for c in cs {
            if c >= 1 && c < size {
                let (x1, _, l1) = swap(leg_at(&f, size - c, a, ps[2]));
                let (x2, _, _) = swap(leg_at(&f, size - c, a, ps[3]));
                let e = (if f.oc != 0 && f.hs == s { l1 } else { 0 } - ups).max(0);
                let r = worst(x1, x2);
                let fee = rate_down(q(c, f.sc, a), liq).max(FEE_MIN).min(most);
                if due_s - fee >= r + e {
                    found = 1;
                }
            }
        }
    }
    Some(RiskHead { lsq: rsq + es0, lsn: rsn + es0, loq: roq + eo0, lon: ron + eo0, ws: wsv, csu, csv, cou, found, fine })
}

// ---------------------------------------------------------------- the ends

/// What `KpfBiAnswerWithdrawOption` finds of a withdrawal (kind 2) or a step (kind 3 with a cut) of `t0` on `on`, the
/// position as the statement binds it, with its head `hd`: `None` where a rule but the outputs' fails; else the outputs
/// it holds the statement to and the position the first of them is (the legs entered again at their rows' prices, a cut
/// leg u fewer, an option's line as its row wrote it; the margins moved and `f` paid; the counter margins and the base
/// scaled; a step's stater's time written).
pub fn withdraw_end(on: &OptionBilateral, kind: i64, t0: i64, tk: &PosWithdraw, stater_key: &[u8; 32], held: i64, hd: &RiskHead, line: Option<(i64, i64)>) -> Option<(Outs, OptionBilateral)> {
    let x = &on.x;
    let side = tk.side;
    if side != SIDE_A && side != SIDE_B {
        return None;
    }
    let n = tk.rows.len();
    let row = tk.rows.last().copied().unwrap_or(Row::ZERO);
    if !(n >= 1 && tk.skip == 0 && row.g == on.legs_root() && row.wa >= 0 && row.wb >= 0 && x.count % MARK == n as i64 && hd.fine == 1) {
        return None;
    }
    let pot = x.pot();
    let mut am = x.a_margin + row.gain;
    let mut bm = pot - am;
    let mut due = am.clamp(0, pot);
    if held < pot {
        return None;
    }
    let nw = row.wa.max(row.wb);
    let u = tk.cut();
    let amount = tk.amount;
    let (mut ca, mut cb, mut bs, mut f, mut wu, mut wv) = (x.a_counter_margin, x.b_counter_margin, on.base, 0, 0, 0);
    if u != 0 {
        let kc = tk.cut_k();
        let sc = tk.cut_scale();
        if kc < 1 || sc <= 0 || nw <= 0 {
            return None;
        }
        let r = tk.rows.get(kc as usize - 1)?;
        wu = q(u, sc, r.a);
        wv = q(u - 1, sc, r.a);
        let k = nw / (1 << 31) + 1;
        let nk = nw / k;
        let mk = ((nw - wu + k - 1) / k).min(nk);
        ca = scaled(ca, nk, mk);
        cb = scaled(cb, nk, mk);
        bs = scaled(bs, nk, mk);
        let mo = bm * (2 - side) + am * (side - 1);
        f = mo - scaled(mo, nk, mk);
        let due_o = if side == SIDE_A { pot - due } else { due };
        f = f.min(due_o - hd.cou).max(0).min(pot - amount - NOTE_MIN);
        if f + (kind - 2) * amount < PAY_MIN {
            f = (2 - kind) * amount;
        }
    }
    let mut floor = if u != 0 { hd.csu } else { hd.lsn }.max(hd.ws);
    let (key, ask) = if side == SIDE_A { (x.a_key, cb) } else { (x.b_key, ca) };
    if side == SIDE_A {
        am -= amount;
    } else {
        due = pot - due;
        bm -= amount;
    }
    floor = floor.max(ask).min(due);
    if key != *stater_key && u == 0 {
        return None;
    }
    if amount < PAY_MIN && kind == KIND_WITHDRAW && amount != 0 {
        return None;
    }
    if am < 0 || bm < 0 {
        return None;
    }
    if kind == KIND_WITHDRAW {
        if due - amount < floor || pot - due < hd.loq || due < hd.lsq {
            return None;
        }
    } else {
        let other = if side == SIDE_A { x.b_key } else { x.a_key };
        let liq = x.t.liq_fee_bps;
        let most = rate_down(nw, liq);
        let fee = |w: i64| rate_down(w, liq).max(FEE_MIN).min(most);
        if other != *stater_key || due >= hd.lsq || amount != fee(wu) || due - fee(wu) < hd.csu || due - fee(wv) >= hd.csv {
            return None;
        }
    }
    let mut after = on.clone();
    if kind == KIND_LIQUIDATE {
        let t7 = t0 + x.t.late_daa + x.dispute_period + 1;
        let t7 = t7 + 1 - t7 % 2;
        if side == SIDE_A {
            after.x.b_cooldown = t7;
        } else {
            after.x.a_cooldown = t7;
        }
    }
    after.x.a_margin = am - f * (side - 1);
    after.x.b_margin = bm - f * (2 - side);
    after.x.a_counter_margin = ca;
    after.x.b_counter_margin = cb;
    after.base = bs;
    for (i, l) in after.legs.iter_mut().enumerate() {
        l.entry = tk.rows[i].a;
        if tk.cut_k() == i as i64 + 1 {
            l.size -= u;
        }
        if let Some((holder, ln)) = line {
            if l.is_option() && l.holder() == holder {
                l.line = ln;
            }
        }
    }
    if after.legs_root() != row.h {
        return None;
    }
    let mut v = vec![Out { key: false, to: after.hash(), value: held - amount - f }];
    if kind == KIND_WITHDRAW && amount != 0 {
        v.push(Out { key: true, to: *stater_key, value: amount });
    }
    let fp = f + (kind - 2) * amount;
    if fp > 0 {
        v.push(Out { key: true, to: if side == SIDE_A { x.b_key } else { x.a_key }, value: fp });
    }
    Some((Outs::of(&v)?, after))
}

/// What `KpfBiAnswerCloseOption` finds of a liquidation (kind 3) or a close (kind 4) that cuts nothing, on `on` as the
/// statement binds it, with its head `hd`: `None` where a rule but the outputs' fails; else the end's payments (A's due,
/// B's due, the fee), before an exit's fee.
pub fn close_end(on: &OptionBilateral, kind: i64, tk: &PosWithdraw, stater_key: &[u8; 32], held: i64, hd: &RiskHead) -> Option<(i64, i64, i64)> {
    let x = &on.x;
    let side = tk.side;
    if tk.skip == 0 && tk.cut() != 0 {
        return None;
    }
    let n = tk.rows.len();
    let row = tk.rows.last().copied().unwrap_or(Row::ZERO);
    let named = if n == 1 { 1 } else { 0 };
    let pot = x.pot();
    if !(n >= 1 && row.g == on.legs_root() && row.wa >= 0 && row.wb >= 0 && x.count % MARK == n as i64 && hd.fine == 1 && tk.skip == named && (side == SIDE_A || side == SIDE_B)) || held < pot {
        return None;
    }
    let wk = row.wa.max(row.wb);
    let mut am = (x.a_margin + row.gain).clamp(0, pot);
    let mut bm = pot - am;
    let mine = if side == SIDE_A { am } else { bm };
    let mut fee = 0;
    if kind == KIND_LIQUIDATE {
        let other = if side == SIDE_A { x.b_key } else { x.a_key };
        let whole = rate_down(wk, x.t.liq_fee_bps);
        fee = whole.min(mine);
        if other != *stater_key || mine >= hd.lsq || (whole > FEE_MIN && hd.found != 0) {
            return None;
        }
    } else if mine < hd.lsn && pot - mine >= hd.loq {
        return None;
    }
    if tk.amount != fee {
        return None;
    }
    if side == SIDE_A {
        am -= fee;
    } else {
        bm -= fee;
    }
    if am < PAY_MIN {
        bm += am;
        am = 0;
    }
    if bm < PAY_MIN {
        am += bm;
        bm = 0;
    }
    Some((am, bm, fee))
}

/// The entries of an end (`close_end`'s payments): A's due, B's due and the fee to the stater, each where it is a
/// payment; of a close through the side's exit note, its fee `exit` the last, out of the side's due (`None` where that
/// due cannot pay it so).
pub fn close_outs(on: &OptionBilateral, side: i64, (am, bm, fee): (i64, i64, i64), stater_key: &[u8; 32], exit: Option<i64>) -> Option<Outs> {
    let (mut am, mut bm) = (am, bm);
    if let Some(x) = exit {
        let ds = if side == SIDE_A { am } else { bm };
        if x < PAY_MIN || ds - x < PAY_MIN {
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

/// The verdict of point 0 of a statement of `kind` at `t0` on `on` (as it binds it), by its end with the companion's
/// head of the same statement: `KpfBiAnswerWithdrawOption` of a withdrawal or a step, `KpfBiAnswerCloseOption` of a whole
/// liquidation or a close. `line`: the line the holder's own withdrawal writes (as its rows wrote it).
pub fn end_right(on: &OptionBilateral, kind: i64, t0: i64, tk: &PosWithdraw, stater_key: &[u8; 32], outs: &Outs, held: i64, line: Option<(i64, i64)>) -> bool {
    let Some(hd) = risk_head(on, kind, t0, &tk.said()) else { return false };
    if kind == KIND_WITHDRAW || is_step(kind, tk) {
        return withdraw_end(on, kind, t0, tk, stater_key, held, &hd, line).is_some_and(|(w, _)| w == *outs);
    }
    if kind != KIND_LIQUIDATE && kind != KIND_CLOSE {
        return false;
    }
    let Some(e) = close_end(on, kind, tk, stater_key, held, &hd) else { return false };
    let plain = close_outs(on, tk.side, e, stater_key, None);
    if plain.is_some_and(|p| p == *outs) {
        return true;
    }
    let o = outs.list();
    kind == KIND_CLOSE && plain.is_some_and(|p| o.len() == p.list().len() + 1) && close_outs(on, tk.side, e, stater_key, Some(o[o.len() - 1].value)).is_some_and(|w| w == *outs)
}

/// The line a holder's own withdrawal wrote of its options, read from the trace's second chains (`None`: each leg's own).
pub fn line_written(on: &OptionBilateral, kind: i64, tk: &PosWithdraw, stater_key: &[u8; 32], t0: i64) -> Option<(i64, i64)> {
    let side = tk.side;
    let held = on.legs.iter().any(|l| l.is_option() && l.holder() == side);
    if kind != KIND_WITHDRAW || !held || on.key_of(side) != Some(*stater_key) {
        return None;
    }
    let a: Vec<i64> = tk.rows.iter().map(|r| r.a).collect();
    (0..=1).find(|ln| on.trace(&a, t0, tk.skip, (tk.cut_k(), tk.cut()), Some((side, *ln))) == tk.rows).map(|ln| (side, ln))
}

// ---------------------------------------------------------------- the rows' and prices' verdicts

/// `KpfBiAnswerRowOption`'s and `KpfStmtAnswerRow`'s verdict of row `i` (from 0) of a statement of `kind` at `t0` on `on`
/// (as it binds it), stated by `stater_key`: the row is the one its answer computes from the row before and the leg, and
/// the day's rules hold of an option (no close before its day but where the called mark is said, no part of it before
/// its day, no step of it at or after).
pub fn row_right(on: &OptionBilateral, kind: i64, t0: i64, tk: &PosWithdraw, stater_key: &[u8; 32], i: usize) -> bool {
    let Some(l) = on.legs.get(i) else { return true };
    let Some(row) = tk.rows.get(i) else { return true };
    let before = if i == 0 { Row::ZERO } else { tk.rows[i - 1] };
    if before.g != on.chain_before(i) || row.g == [0; 32] {
        return false;
    }
    let skip = tk.skip % CALLED;
    let called = tk.skip / CALLED;
    let u = if tk.skip == 0 && tk.cut_k() == i as i64 + 1 { tk.cut() } else { 0 };
    if row.a <= 0 || row.a > l.price_max {
        return false;
    }
    if l.is_option() {
        if !l.ended(t0) {
            if (kind == KIND_CLOSE && called == 0) || (kind == KIND_WITHDRAW && u != 0) {
                return false;
            }
        } else if kind == KIND_LIQUIDATE && u != 0 {
            return false;
        }
    }
    if skip == i as i64 + 1 {
        let (h, units) = leave_of(l);
        if tk.leave != Some((h, units)) {
            return false;
        }
    }
    if u != 0 && (u <= 0 || u >= l.size || tk.cut_scale() != l.scale) {
        return false;
    }
    let own = l.is_option() && kind == KIND_WITHDRAW && tk.side == l.holder() && on.key_of(l.holder()) == Some(*stater_key);
    let lines: Vec<i64> = if own { vec![l.line, 1 - l.line] } else { vec![l.line] };
    lines.iter().any(|ln| row_after(&before, l, row.a, t0, skip == i as i64 + 1, u, *ln) == *row)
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
    /// of an option, from its day), and, where `side` holds an option and states with its own key, writing its line
    /// `line`. Refused where its end would answer it wrong.
    #[allow(clippy::too_many_arguments)]
    pub fn take(&self, side: i64, amount: i64, a: &[i64], t0: i64, held: i64, cut: (i64, i64), line: Option<i64>) -> Result<Stated> {
        if a.len() != self.legs.len() {
            return no("a price a leg");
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
            if w.checked_mul(BPS).is_none_or(|x| x < nw.saturating_mul(self.x.t.g_bps)) || w < PART_LEAST {
                return no("a part cuts at least the tolerance's share of the greater notional and a piece worth 0.2 KAS (review IR19-3)");
            }
        }
        let hd = risk_head(&bound, KIND_WITHDRAW, t0, &tk.said()).ok_or_else(|| Error::Invalid("no companion takes the position: one leg, or two to five (decision 58 of docs/DESIGN-OPTIONS.md)".into()))?;
        let Some((outs, after)) = withdraw_end(&bound, KIND_WITHDRAW, t0, &tk, &key, held, &hd, ln) else {
            return no(format!("its end would answer it wrong: the side keeps its floor (its line {} at the line's rate, what it wrote {}, the ask) and neither side may be below its line", hd.lsn, hd.ws));
        };
        if !(0..=1).all(|i| i >= tk.rows.len() || row_right(&bound, KIND_WITHDRAW, t0, &tk, &key, i)) {
            return no("a row would be wrong: a part of an option before its day is an exercise before the day (docs/DESIGN-OPTIONS.md 2.7)");
        }
        let st = self.statement_of(KIND_WITHDRAW, &tk, outs, t0, held, key);
        Ok(Stated { st, tk, after: Some(after), line: ln })
    }

    /// The most `side` withdraws at the prices `a` of `t0`, nothing cut: its due less its floor.
    pub fn take_max(&self, side: i64, a: &[i64], t0: i64) -> i64 {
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
        if pot - due < hd.loq || due < hd.lsq {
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

fn option_position_read(b: &[u8]) -> Result<(OptionBilateral, usize)> {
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
    Ok((OptionBilateral { x, legs, base }, at + 183))
}

impl OptionObj {
    pub fn hash(&self) -> [u8; 32] {
        match self {
            OptionObj::Position(p) => p.hash(),
            OptionObj::Statement { st, .. } => st.hash(),
            OptionObj::Pointed { q, .. } => q.hash(),
        }
    }

    pub fn kind(&self) -> &'static str {
        match self {
            OptionObj::Position(_) => "option position",
            OptionObj::Statement { .. } => "option statement",
            OptionObj::Pointed { .. } => "disputed option statement",
        }
    }

    /// Kind 1 an option position; 2 a statement on one (the position as it binds it, the statement, the words); 3 the
    /// same disputed at a point (the disputer's key and the point before the words).
    pub fn encode(&self) -> Vec<u8> {
        match self {
            OptionObj::Position(p) => [vec![1], option_position_bytes(p)].concat(),
            OptionObj::Statement { on, st, said } => [vec![2], option_position_bytes(on), crate::bilateral::stated_bytes(st), said.clone()].concat(),
            OptionObj::Pointed { on, q, said } => [vec![3], option_position_bytes(on), crate::bilateral::stated_bytes(&q.st), q.disputer.to_vec(), sm8(q.point).to_vec(), said.clone()].concat(),
        }
    }

    pub fn decode(b: &[u8]) -> Result<OptionObj> {
        let bad = |why: &str| Error::Decode(format!("not the state of an option object: {why}"));
        let (kind, rest) = b.split_first().ok_or_else(|| bad("empty"))?;
        let (on, at) = option_position_read(rest)?;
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
                if st.stater_key == self.x.a_key {
                    x.x.b_margin += credit;
                } else {
                    x.x.a_margin += credit;
                }
            }
        }
        x
    }
}
