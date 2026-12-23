//! Positions of options of several legs, step O2 of docs/DESIGN-OPTIONS.md (3.4; "As built, O2"): the head
//! `KpfBiRiskOptionLegs` writes for a statement of two rows or more, as the script computes it; the merge of two positions
//! of both margins, one of them at least of options (`KpfBiMergeOption`); a futures position read as the merge reads it.
//!
//! R over several legs is `options::risk`'s (2.6): legs next to each other of one market and committee are a group priced
//! at one pair of prices, and the groups are summed. The companion computes it leg by leg, each priced at its own row
//! (the one-price rules make them one a group, else `fine` is 0), and a cut of a leg changes its group alone, so that a
//! cut is counted from the leg's multiples of its worth at four prices (`coef`): the companion's search tries every leg.

use crate::bilateral::{merged_side, parity_refusal, Bilateral, By, MARK};
use crate::committee::blake2b;
use crate::cross::{SIDE_A, SIDE_B};
use crate::error::{Error, Result};
use crate::option_artifacts::OPTION_LEGS_MAX;
use crate::bilateral::engine;
use crate::option_stmt::{corner, moved, qe, rd, RiskHead, FEE_MIN, KIND_LIQUIDATE};
use crate::options::{Leg, OptionBilateral};
use crate::state::BPS;
use crate::thin::P_PRICE;

fn no<T>(why: impl Into<String>) -> Result<T> {
    Err(Error::Invalid(why.into()))
}

/// What a leg is to the side `s` at its price `a` (`legOf`): whether it is unended; its gains to s and to o at the four
/// prices (the liquidation's L and U, then the line's); its lines' parts of s and of o; what s wrote of it at the
/// maintenance; then what the cuts read: its units, scale, price, strike, the line's prices, whether it is unended, its
/// day where it ended; its gains at the line's prices and its line's parts; of s and of o the multiples of its worth at
/// a, at the line's L, at K, at the line's U and at K, and of its line's part.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LegOf {
    pub open: i64,
    pub xs: [i64; 4],
    pub ys: [i64; 4],
    pub los: i64,
    pub loo: i64,
    pub ns: i64,
    pub size: i64,
    pub sc: i64,
    pub a: i64,
    pub kk: i64,
    pub pl: i64,
    pub pu: i64,
    pub dk: i64,
    pub cs: [i64; 6],
    pub co: [i64; 6],
}

/// `legOf` of `KpfBiRiskOptionLegs`, by the engine's arithmetic in its order: `None` where the companion fails on it
/// (review IR26-1, joined to the options: decision 70).
#[allow(clippy::too_many_arguments)]
pub fn leg_of(lg: &[u8], a: i64, s: i64, t0: i64, life: i64, rq: i64, rn: i64, mmr: i64) -> Option<LegOf> {
    use engine::{add, div, mul, rate_up, rem, sub};
    let int = |at: usize| rd(lg, at);
    let len = lg.len();
    let dir = int(94)?;
    let (mut oc, mut ended, mut ln, mut kk, mut dk) = (0, 0, 0, 0, 0);
    if len == 138 {
        oc = rem(dir, 8)?;
        kk = div(dir, 8)?;
        let day = int(112)?;
        if t0 >= day {
            ended = 1;
            dk = day;
        }
        if add(t0, life)? < day {
            ln = int(130)?;
        }
    }
    let (sc, size) = (int(67)?, int(85)?);
    let sg = if oc >= 5 { -1 } else { 1 };
    let ga = if dir != 1 { -1 } else { 1 };
    let hs = if rem(oc, 2)? == 1 { 1 } else { 2 };
    let wa = qe(size, sc, a)?;
    let wk = qe(size, sc, kk)?;
    let va = mul(sg, sub(wa, wk)?)?;
    let vc = va.max(0);
    let (pl, pu) = moved(a, rn)?;
    let (q0, q1) = moved(a, rq)?;
    let ps = [q0, q1, pl, pu];
    let open = sub(1, ended)?;
    let (mut xs, mut ys) = ([0; 4], [0; 4]);
    for (p, pp) in ps.iter().enumerate() {
        let wp = qe(size, sc, *pp)?;
        let mut x = mul(ga, sub(wp, wa)?)?;
        let mut y = sub(0, x)?;
        if oc != 0 {
            let vp = mul(sg, sub(wp, wk)?)?.max(0);
            x = sub(vc, vp)?;
            y = mul(mul(ln, sg)?, sub(wp, wa)?)?;
            if hs == 1 {
                y = x;
                x = mul(mul(ln, sg)?, sub(wp, wa)?)?;
            }
        }
        if s == SIDE_B {
            (x, y) = (y, x);
        }
        xs[p] = mul(x, open)?;
        ys[p] = mul(y, open)?;
    }
    let lo = mul(sub(vc, mul(ln, va)?)?, open)?;
    let (mut los, mut loo, mut ns) = (0, 0, 0);
    if oc != 0 {
        if hs == s {
            los = lo;
        }
        if hs != s {
            loo = lo;
            let n = qe(size, sc, add(kk, mul(int(121)?, sub(1, div(oc, 5)?)?)?)?)?;
            ns = mul(rate_up(n, mmr)?, open)?;
        }
    }
    let sa = i64::from(mul(sg, sub(a, kk)?)? > 0);
    let sl = i64::from(mul(sg, sub(pl, kk)?)? > 0);
    let su = i64::from(mul(sg, sub(pu, kk)?)? > 0);
    let coef = |sv: i64| -> Option<[i64; 6]> {
        let g = if sv == SIDE_B { sub(0, ga)? } else { ga };
        let mut c = [sub(0, g)?, g, 0, g, 0, 0];
        if oc != 0 {
            c = [mul(sa, sg)?, sub(0, mul(sl, sg)?)?, mul(sg, sub(sl, sa)?)?, sub(0, mul(su, sg)?)?, mul(sg, sub(su, sa)?)?, 0];
            if hs == sv {
                c = [sub(0, mul(ln, sg)?)?, mul(ln, sg)?, 0, mul(ln, sg)?, 0, mul(sg, sub(sa, ln)?)?];
            }
        }
        Some(c)
    };
    let cs = coef(s)?;
    let co = coef(add(s, mul(1, sub(sub(3, s)?, s)?)?)?)?;
    Some(LegOf { open, xs, ys, los, loo, ns, size, sc, a, kk, pl, pu, dk, cs, co })
}

/// What m units of a leg gain the side of the multiples `c` at the line's two prices, and its line's part (the
/// companion's evaluation of a cut, in plain arithmetic: the tool's, of the legs it states).
pub fn eval_at(l: &LegOf, c: &[i64; 6], m: i64) -> (i64, i64, i64) {
    let q = |n: i64, sc: i64, p: i64| crate::options::quote(n, sc, p) as i64;
    let (wa, wk, wl, wu) = (q(m, l.sc, l.a), q(m, l.sc, l.kk), q(m, l.sc, l.pl), q(m, l.sc, l.pu));
    (c[0] * wa + c[1] * wl + c[2] * wk, c[0] * wa + c[3] * wu + c[4] * wk, c[5] * (wa - wk))
}

/// `worstN`: the worse of nothing and a group's two losses, each a sompi a leg against the side.
fn worst_n(k: i64, gl: i64, gu: i64) -> Option<i64> {
    Some(engine::sub(k, gl)?.max(engine::sub(k, gu)?).max(0))
}

/// A group's sums at the line's prices of s and of o, its count, its worse losses there of s and of o, then at the
/// liquidation's of s and of o (`groupOf`).
fn group_of(gs: &[i64; 9]) -> Option<[i64; 9]> {
    let k = gs[8];
    Some([gs[2], gs[3], gs[6], gs[7], k, worst_n(k, gs[2], gs[3])?, worst_n(k, gs[6], gs[7])?, worst_n(k, gs[0], gs[1])?, worst_n(k, gs[4], gs[5])?])
}

/// `KpfBiRiskOptionLegs`'s head of a statement of `kind` at `t0` saying `said` on `on` (as it binds it), a position of
/// two legs to `OPTION_LEGS_MAX`, by the engine's arithmetic in the script's order: `None` where the companion fails
/// whatever head it is given (review IR24-1 and IR26-1, joined to the options: decision 70). A row is read only where
/// the trace has a row a leg and the row carries its leg's chain, the last row's gain and notionals only where it
/// carries the root (review IR25-1: decision 71); a trace of another count is read as no row, and answered WRONG
/// (decision 72).
pub fn risk_head_legs(on: &OptionBilateral, kind: i64, t0: i64, said: &[u8]) -> Option<RiskHead> {
    risk_searched_legs(on, kind, t0, said).map(|(hd, _)| hd)
}

/// The same, and of a whole liquidation each leg's search (`option_search::Line`; none for a leg that is not cut).
pub(crate) fn risk_searched_legs(on: &OptionBilateral, kind: i64, t0: i64, said: &[u8]) -> Option<(RiskHead, crate::option_stmt::Searches)> {
    use engine::{add, div, mul, rate_down, rem, sub};
    if said.len() < 116 || (said.len() - 116) % 112 != 0 {
        return None;
    }
    let n = (said.len() - 116) / 112;
    let c = rem(on.x.count, MARK)?;
    if !(2..=OPTION_LEGS_MAX as i64).contains(&c) || c as usize != on.legs.len() {
        return None;
    }
    let c = c as usize;
    let s = rd(said, 0)?;
    if s != SIDE_A && s != SIDE_B {
        return None;
    }
    let (mut u, mut kc) = (0, 1);
    if kind != crate::option_stmt::KIND_CLOSE && rd(said, 16)? == 0 {
        u = rd(said, 108)?;
        kc = rd(said, 100)?;
    }
    if kind == crate::option_stmt::KIND_WITHDRAW && rd(said, 16)? != 0 {
        // (A leg out: a cut of all its units, said as side B's.)
        u = rd(said, 108)?;
        if u < 0 {
            u = sub(0, u)?;
        }
        kc = rd(said, 16)?;
    }
    if kc < 1 || kc > c as i64 {
        kc = 1;
    }
    let t = &on.x.t;
    let mmr = t.mmr_bps;
    let rq = sub(mmr, t.g_bps)?.max(0);
    let rn = add(mmr, t.g_bps)?;
    let dp = on.x.dispute_period;
    let life = add(add(dp.max(P_PRICE), t.late_daa)?, dp)?;
    // (acc: R of s and o at both rates, the lines' parts, what s wrote, whether the prices are fine.)
    let (mut rsq, mut rsn, mut roq, mut ron, mut esk, mut eok, mut wsv, mut fine) = (0, 0, 0, 0, 0, 0, 0, 1);
    let mut seen: Vec<(Vec<u8>, i64, i64, i64)> = vec![];
    let mut gs = [0i64; 9];
    let mut gsum: Vec<[i64; 9]> = vec![];
    let mut dsc: Vec<(LegOf, usize)> = vec![];
    let mut root = [0u8; 32];
    for i in 0..c {
        let lg = on.legs[i].bytes();
        root = blake2b(&[&root[..], &lg].concat());
        let mut a = 0;
        if n == c && said[164 + 112 * i..196 + 112 * i] == root[..] {
            a = rd(said, 116 + 112 * i)?;
        }
        let mut bad = 0;
        if a <= 0 {
            bad = 1;
            a = 1;
        }
        let lr = leg_of(&lg, a, s, t0, life, rq, rn, mmr)?;
        let mc = lg[..66].to_vec();
        for (m, ea, eo, ed) in &seen {
            if *m == mc && (*eo, *ed) == (lr.open, lr.dk) && *ea != a {
                bad = 1;
            }
        }
        if i > 0 && seen[i - 1].0 != mc {
            let f = group_of(&gs)?;
            rsq = add(rsq, f[7])?;
            rsn = add(rsn, f[5])?;
            roq = add(roq, f[8])?;
            ron = add(ron, f[6])?;
            gsum.push(f);
            gs = [0; 9];
        }
        seen.push((mc, a, lr.open, lr.dk));
        for p in 0..4 {
            gs[p] = add(gs[p], lr.xs[p])?;
            gs[4 + p] = add(gs[4 + p], lr.ys[p])?;
        }
        gs[8] = add(gs[8], lr.open)?;
        esk = add(esk, lr.los)?;
        eok = add(eok, lr.loo)?;
        wsv = add(wsv, lr.ns)?;
        fine = mul(fine, sub(1, bad)?)?;
        dsc.push((lr, gsum.len()));
    }
    let f = group_of(&gs)?;
    rsq = add(rsq, f[7])?;
    rsn = add(rsn, f[5])?;
    roq = add(roq, f[8])?;
    ron = add(ron, f[6])?;
    gsum.push(f);
    // (The margins, by the last row where it is read.)
    let pot = add(on.x.a_margin, on.x.b_margin)?;
    let mut raw = on.x.a_margin;
    let mut wmax = 0;
    if n == c {
        let last = &said[4 + 112 * n..116 + 112 * n];
        if last[48..80] == root[..] {
            raw = add(raw, rd(last, 8)?)?;
            wmax = rd(last, 16)?.max(rd(last, 24)?);
        }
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
    let es0 = sub(esk, ups)?.max(0);
    let eo0 = sub(eok, upo)?.max(0);
    let mut cut = [add(rsn, es0)?, add(rsn, es0)?, add(ron, eo0)?];
    if u != 0 {
        let (d, gi) = &dsc[kc as usize - 1];
        let g = &gsum[*gi];
        if d.open == 1 {
            for z in 0..3 {
                let m = add(sub(d.size, u)?, z % 2)?;
                let o = z / 2 == 1;
                let cf = if o { &d.co } else { &d.cs };
                let (wa, wk, wl, wu) = (qe(m, d.sc, d.a)?, qe(m, d.sc, d.kk)?, qe(m, d.sc, d.pl)?, qe(m, d.sc, d.pu)?);
                let ca = mul(cf[0], wa)?;
                let ((gl, gu), (fl, fu)) = if o { ((g[2], g[3]), (d.ys[2], d.ys[3])) } else { ((g[0], g[1]), (d.xs[2], d.xs[3])) };
                let xl = add(add(add(sub(gl, fl)?, ca)?, mul(cf[1], wl)?)?, mul(cf[2], wk)?)?;
                let xu = add(add(add(sub(gu, fu)?, ca)?, mul(cf[3], wu)?)?, mul(cf[4], wk)?)?;
                let mut r = worst_n(g[4], xl, xu)?;
                let ex = mul(cf[5], sub(wa, wk)?)?;
                let mut e = sub(add(sub(esk, d.los)?, ex)?, ups)?;
                r = sub(add(r, rsn)?, g[5])?;
                if o {
                    e = sub(add(sub(eok, d.loo)?, mul(cf[5], sub(wa, wk)?)?)?, upo)?;
                    r = add(sub(sub(add(r, ron)?, rsn)?, g[6])?, g[5])?;
                }
                cut[z as usize] = add(r, e.max(0))?;
            }
        }
    }
    let mut found = 0;
    let mut lines = (kind == KIND_LIQUIDATE && u == 0).then(Vec::new);
    if kind == KIND_LIQUIDATE && u == 0 {
        let liq = t.liq_fee_bps;
        let most = rate_down(wmax, liq)?;
        for (d, gi) in &dsc {
            let g = &gsum[*gi];
            let size = d.size;
            let mut cs = vec![1, sub(size, 1)?];
            let l0 = sub(g[4], g[0])?;
            let u0 = sub(g[4], g[1])?;
            let l1 = add(l0, d.xs[2])?;
            let u1 = add(u0, d.xs[3])?;
            let mut corners = vec![];
            for q in 0..5 {
                let (cn0, cd0) = (sub(l0, u0)?, add(sub(sub(l0, u0)?, l1)?, u1)?);
                let (cm, cn, cd) = match q {
                    0 => (size, cn0, cd0),
                    1 => (size, l0, sub(l0, l1)?),
                    2 => (size, u0, sub(u0, u1)?),
                    3 => (size, sub(esk, ups)?, d.los),
                    _ => (d.sc, mul(FEE_MIN, BPS)?, mul(liq, d.a)?),
                };
                corners.push((cm, cn, cd));
                let c = corner(cm, cn, cd)?;
                cs.extend([sub(c, 1)?, c, add(c, 1)?, add(c, 2)?]);
            }
            if d.open == 0 || size < 2 {
                cs = vec![0];
            }
            let sc = d.sc;
            let (pa, pk, pl, pu) = (d.a, d.kk, d.pl, d.pu);
            let (pad, pam, pkd, pkm, pld, plm, pud, pum) = (div(pa, sc)?, rem(pa, sc)?, div(pk, sc)?, rem(pk, sc)?, div(pl, sc)?, rem(pl, sc)?, div(pu, sc)?, rem(pu, sc)?);
            let [ca, cl, kl, cu, ku, bt] = d.cs;
            let bl = add(sub(g[4], g[0])?, d.xs[2])?;
            let bu = add(sub(g[4], g[1])?, d.xs[3])?;
            let be = sub(sub(esk, d.los)?, ups)?;
            let bs = add(sub(due_s, rsn)?, g[5])?;
            if let Some(v) = &mut lines {
                let numbers = crate::option_search::Numbers::Legs { sc, a: pa, kk: pk, pl, pu, c: d.cs, bl, bu, be };
                v.push((d.open == 1 && size >= 2).then(|| crate::option_search::Line { size, due: bs, most, corners, numbers, liq }));
            }
            let mut hit = 0;
            for c in cs {
                if c >= 1 && c < size {
                    let (mq, mr) = (div(sub(size, c)?, sc)?, rem(sub(size, c)?, sc)?);
                    let part = |p: i64, pd: i64, pm: i64| -> Option<i64> { add(add(mul(mq, p)?, mul(mr, pd)?)?, div(mul(mr, pm)?, sc)?) };
                    let wa = part(pa, pad, pam)?;
                    let wk = part(pk, pkd, pkm)?;
                    let mut x = sub(sub(sub(bl, mul(ca, wa)?)?, mul(kl, wk)?)?, mul(cl, part(pl, pld, plm)?)?)?;
                    let y = sub(sub(sub(bu, mul(ca, wa)?)?, mul(ku, wk)?)?, mul(cu, part(pu, pud, pum)?)?)?;
                    if y > x {
                        x = y;
                    }
                    let x = x.max(0);
                    let e = add(be, mul(bt, sub(wa, wk)?)?)?.max(0);
                    let w = add(add(mul(div(c, sc)?, pa)?, mul(rem(c, sc)?, pad)?)?, div(mul(rem(c, sc)?, pam)?, sc)?)?;
                    let fee = rate_down(w, liq)?.max(FEE_MIN).min(most);
                    if sub(bs, fee)? >= add(x, e)? {
                        hit = 1;
                    }
                }
            }
            if hit == 1 {
                found = 1;
            }
        }
    }
    Some((RiskHead { lsq: add(rsq, es0)?, lsn: add(rsn, es0)?, loq: add(roq, eo0)?, lon: add(ron, eo0)?, ws: wsv, csu: cut[0], csv: cut[1], cou: cut[2], found, fine }, lines))
}

// ---------------------------------------------------------------- the merge (`KpfBiMergeOption`)

impl OptionBilateral {
    /// Bit i set where leg i is an option's (138 bytes): what the companion of several legs and the merge are shown.
    pub fn shape(&self) -> i64 {
        self.legs.iter().enumerate().filter(|(_, l)| l.is_option()).map(|(i, _)| 1i64 << i).sum()
    }

    /// A futures position of both margins (its legs of 111 bytes, no fee leg) as the merge reads it: its legs and its
    /// 183 bytes, no base. Its hash is `plain_hash`.
    pub fn of_futures(x: &Bilateral) -> Result<OptionBilateral> {
        if !x.fees.is_empty() || x.flagged() {
            return no("a position of a holding fee is not merged with options (docs/DESIGN-OPTIONS.md 2.5)");
        }
        let legs = x.legs.iter().map(|l| Leg::futures(l.market, l.committee, l.scale, l.size, l.dir == crate::state::LONG, l.entry).with_limit(l.price_max)).collect();
        Ok(OptionBilateral { x: Bilateral { legs: vec![], fees: vec![], ..x.clone() }, legs, base: 0, sid_a: [0; 32], sid_b: [0; 32] })
    }

    /// The hash of the position with its built fixed part (`blake2b(terms + push(root))`, no mark): a futures
    /// position's, `Bilateral::hash`.
    pub fn plain_hash(&self) -> [u8; 32] {
        let fixed = blake2b(&[self.terms(), [&[0x20][..], &self.legs_root()[..]].concat()].concat());
        blake2b(&[&[0x20][..], &fixed[..], &self.moving()].concat())
    }

    /// The position read the other way round (`KpfBiMergeOption`'s turn): its sides swapped, a futures leg's direction
    /// turned (3 - way), an option's code 3 or 5 made 4 or 6 and the reverse.
    pub fn turned(&self) -> OptionBilateral {
        let legs = self.legs.iter().map(|l| Leg { dir: if l.is_option() { l.dir + 2 * (l.dir % 2) - 1 } else { 3 - l.dir }, ..*l }).collect();
        OptionBilateral { x: self.x.turned(), legs, base: self.base, sid_a: [0; 32], sid_b: [0; 32] }
    }
}

/// What `KpfBiMergeOption` is shown of one position: the position (its legs, its 183 bytes, its base), whether it is
/// a position of options (its fixed part marked), what its output holds and the DAA it landed.
#[derive(Clone, Copy, Debug)]
pub struct MergeIn<'a> {
    pub pos: &'a OptionBilateral,
    pub marked: bool,
    pub held: i64,
    pub landed: i64,
}

impl MergeIn<'_> {
    pub fn hash(&self) -> [u8; 32] {
        if self.marked {
            self.pos.hash()
        } else {
            self.pos.plain_hash()
        }
    }
}

/// Why `KpfBiMergeOption` refuses to make one position of `x1` and `x2` with an input that landed at `f_landed`, signed
/// `by` (`None`: it takes it), in the script's order.
pub fn merge_refusal(x1: &MergeIn, x2: &MergeIn, f_landed: i64, by: By) -> Option<&'static str> {
    let (a, b) = (x1.pos, x2.pos);
    if a.terms() != b.terms() {
        return Some("the two positions are not of the same terms");
    }
    let turned = if (b.x.a_key, b.x.b_key) == (a.x.a_key, a.x.b_key) {
        false
    } else if (b.x.a_key, b.x.b_key) == (a.x.b_key, a.x.a_key) {
        true
    } else {
        return Some("the two positions are not of the same two keys");
    };
    if (a.x.t.late_daa, a.x.dispute_period, a.x.bond_bps) != (b.x.t.late_daa, b.x.dispute_period, b.x.bond_bps) {
        return Some("the max delay, the dispute period or the bond rate differs");
    }
    if !x1.marked && !x2.marked {
        return Some("neither position is of options: two futures positions are merged by KpfBiMerge");
    }
    for x in [x1, x2] {
        if !x.marked && (x.pos.base != 0 || x.pos.legs.iter().any(|l| l.is_option())) {
            return Some("a position that is not of options has legs of 111 bytes and no base");
        }
    }
    let (n1, n2) = (a.x.count % MARK, b.x.count % MARK);
    if n1 < 1 || n2 < 1 || (n1 + n2) as usize > OPTION_LEGS_MAX || n1 as usize != a.legs.len() || n2 as usize != b.legs.len() {
        return Some("each position has a leg or more, its count's, and the two together five at the most (decision 58)");
    }
    let mk = a.x.count / MARK;
    if b.x.count / MARK != mk || mk > 1 {
        return Some("the two marks differ, or a position carries the flag of a holding fee: only positions of equal marks, 0 or 1, are merged");
    }
    let head = a.legs[0].bytes()[..84].to_vec();
    if mk == 0 && a.legs.iter().chain(b.legs.iter()).any(|l| l.bytes()[..84] != head[..]) {
        return Some("without the mark the legs are of one market: every order behind a position said market-only");
    }
    if x1.held < a.pot() || x2.held < b.pot() {
        return Some("a position holds less than its two margins");
    }
    let o = if turned { b.turned() } else { b.clone() };
    if a.x.a_margin.checked_add(o.x.a_margin).is_none_or(|v| v > crate::cross::MARGIN_MAX) || a.x.b_margin.checked_add(o.x.b_margin).is_none_or(|v| v > crate::cross::MARGIN_MAX) {
        return Some("a summed margin is above MARGIN_MAX");
    }
    if let Some(why) = parity_refusal(a.x.a_cooldown % 2 != 0 || o.x.a_cooldown % 2 != 0, a.x.b_cooldown % 2 != 0 || o.x.b_cooldown % 2 != 0, by, "gather") {
        return Some(why);
    }
    if [a.x.cooldown, b.x.cooldown, a.x.a_cooldown, a.x.b_cooldown, b.x.a_cooldown, b.x.b_cooldown].iter().any(|t| f_landed < *t) {
        return Some("no input shown landed at or after both position cooldowns and the four side cooldowns");
    }
    let late2 = a.x.t.late_daa.saturating_mul(2);
    if by != By::Both && [(a.x.cooldown, x1.landed), (b.x.cooldown, x2.landed)].iter().any(|(w, l)| *w != 0 && f_landed < l.saturating_add(late2)) {
        return Some("no input shown landed two max delays after each position that carries a position cooldown did: only both signatures respend such a position sooner");
    }
    None
}

/// `KpfBiMergeOption`: `x1` and `x2` made one position of options (docs/DESIGN-OPTIONS.md 3.4) at the first's object:
/// the first's keys and periods, the first's legs and then the second's (turned where its keys stand the other way
/// round), each margin summed, the counter margins summed by a merge of one key or of none and each the greater of the
/// two by a merge both sign, the bases summed, the counts summed and the mark, each side's birth and time as
/// `KpfBiMerge` writes them.
pub fn option_merge(x1: &MergeIn, x2: &MergeIn, f_landed: i64, by: impl Into<By>) -> Result<OptionBilateral> {
    let by = by.into();
    if let Some(why) = merge_refusal(x1, x2, f_landed, by) {
        return no(format!("KpfBiMergeOption refuses it: {why}"));
    }
    let (a, b) = (x1.pos, x2.pos);
    let o = if (b.x.a_key, b.x.b_key) == (a.x.a_key, a.x.b_key) { b.clone() } else { b.turned() };
    let over = || Error::Invalid("the time overflows".into());
    let late2 = a.x.t.late_daa.checked_mul(2).ok_or_else(over)?;
    let will = a.x.cooldown.max(b.x.cooldown).max(x1.landed.checked_add(late2).ok_or_else(over)?).max(x2.landed.checked_add(late2).ok_or_else(over)?);
    let mut legs = a.legs.clone();
    legs.extend(o.legs.iter().copied());
    let ya = merged_side((a.x.birth[0], a.x.a_cooldown), (o.x.birth[0], o.x.a_cooldown), by.a_signs())?;
    let yb = merged_side((a.x.birth[1], a.x.b_cooldown), (o.x.birth[1], o.x.b_cooldown), by.b_signs())?;
    let both = by == By::Both;
    let ask = |p: i64, r: i64| -> Result<i64> {
        if both {
            Ok(p.max(r))
        } else {
            p.checked_add(r).ok_or_else(|| Error::Invalid("a counter margin overflows".into()))
        }
    };
    let x = Bilateral {
        a_margin: a.x.a_margin + o.x.a_margin,
        b_margin: a.x.b_margin + o.x.b_margin,
        cooldown: will,
        a_counter_margin: ask(a.x.a_counter_margin, o.x.a_counter_margin)?,
        b_counter_margin: ask(a.x.b_counter_margin, o.x.b_counter_margin)?,
        birth: [ya.0, yb.0],
        count: (legs.len() as i64) + MARK * (a.x.count / MARK),
        a_cooldown: ya.1,
        b_cooldown: yb.1,
        ..a.x.clone()
    };
    let base = a.base.checked_add(o.base).ok_or_else(|| Error::Invalid("the base overflows".into()))?;
    Ok(OptionBilateral { x, legs, base, sid_a: [0; 32], sid_b: [0; 32] })
}

// ---------------------------------------------------------------- an ended option dropped (`KpfBiMergeOption.drop`)

/// `KpfBiMergeOption.drop` (docs/DESIGN-OPTIONS.md 8.1, 5; decision 59): leg `k` (from 1) of `p` leaves it, by anyone,
/// where it is an option a statement at or after its day entered again (its line `ENTERED`, decision 216 of
/// docs/DESIGN-STAKE-CAP.md) at the price of its day note `note` (of its committee, market and day): it adds nothing more
/// to either side. An option at its strike that no statement entered again is not dropped by a note at the strike. The
/// position keeps one leg at the least; its count is one less, all else as it was.
pub fn option_drop(p: &OptionBilateral, k: usize, note: &crate::committee::DayNote) -> Result<OptionBilateral> {
    let n = p.legs.len();
    if k < 1 || k > n || n < 2 || p.x.count % MARK != n as i64 {
        return no("a leg of a position of two legs or more, from 1");
    }
    let l = &p.legs[k - 1];
    if !l.is_option() || (note.committee, note.market, note.day) != (l.committee, l.market, l.day) {
        return no("the leg is not an option of the day note's committee, market and day");
    }
    if l.line != crate::options::ENTERED {
        return no("the option was not entered again at or after its day by a statement: settle it first (a withdrawal of no amount at its day note's price, decision 216)");
    }
    if l.entry != note.price {
        return no(format!("the option entered again at {} sompi, not at its day note's price {}: settle it first (a withdrawal of no amount at the day note's price)", l.entry, note.price));
    }
    let mut q = p.clone();
    q.legs.remove(k - 1);
    q.x.count -= 1;
    Ok(q)
}
