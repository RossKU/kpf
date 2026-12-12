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
use crate::option_stmt::{corner, RiskHead, FEE_MIN, KIND_LIQUIDATE};
use crate::options::{quote, Leg, OptionBilateral};
use crate::state::{int8, BPS};
use crate::thin::P_PRICE;

fn q(n: i64, sc: i64, p: i64) -> i64 {
    quote(n, sc, p) as i64
}
fn rate_down(w: i64, r: i64) -> i64 {
    (w / BPS) * r + ((w % BPS) * r) / BPS
}
fn worst_n(k: i64, gl: i64, gu: i64) -> i64 {
    (k - gl).max(k - gu).max(0)
}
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

/// `legOf` of `KpfBiRiskOptionLegs`.
#[allow(clippy::too_many_arguments)]
pub fn leg_of(lg: &[u8], a: i64, s: i64, t0: i64, life: i64, rq: i64, rn: i64, mmr: i64) -> LegOf {
    let int = |at: usize| int8(&lg[at..at + 8]);
    let len = lg.len();
    let dir = int(94);
    let (mut oc, mut ended, mut ln, mut kk, mut dk) = (0, 0, 0, 0, 0);
    if len == 138 {
        oc = dir % 8;
        kk = dir / 8;
        if t0 >= int(112) {
            ended = 1;
            dk = int(112);
        }
        if t0 + life < int(112) {
            ln = int(130);
        }
    }
    let (sc, size) = (int(67), int(85));
    let sg = if oc >= 5 { -1 } else { 1 };
    let ga = if dir != 1 { -1 } else { 1 };
    let hs = if oc % 2 == 1 { 1 } else { 2 };
    let wa = q(size, sc, a);
    let wk = q(size, sc, kk);
    let va = sg * (wa - wk);
    let vc = va.max(0);
    let pl = a * (BPS - rn) / BPS;
    let pu = (a * (BPS + rn) + BPS - 1) / BPS;
    let ps = [a * (BPS - rq) / BPS, (a * (BPS + rq) + BPS - 1) / BPS, pl, pu];
    let (mut xs, mut ys) = ([0; 4], [0; 4]);
    for (p, pp) in ps.iter().enumerate() {
        let wp = q(size, sc, *pp);
        let mut x = ga * (wp - wa);
        let mut y = -x;
        if oc != 0 {
            let vp = (sg * (wp - wk)).max(0);
            x = vc - vp;
            y = ln * sg * (wp - wa);
            if hs == 1 {
                y = x;
                x = ln * sg * (wp - wa);
            }
        }
        if s == SIDE_B {
            (x, y) = (y, x);
        }
        xs[p] = x * (1 - ended);
        ys[p] = y * (1 - ended);
    }
    let lo = (vc - ln * va) * (1 - ended);
    let (mut los, mut loo, mut ns) = (0, 0, 0);
    if oc != 0 {
        if hs == s {
            los = lo;
        } else {
            loo = lo;
            let n = q(size, sc, kk + int(121) * (1 - oc / 5));
            ns = ((n / BPS) * mmr + ((n % BPS) * mmr + BPS - 1) / BPS) * (1 - ended);
        }
    }
    let sa = i64::from(sg * (a - kk) > 0);
    let sl = i64::from(sg * (pl - kk) > 0);
    let su = i64::from(sg * (pu - kk) > 0);
    let coef = |sv: i64| -> [i64; 6] {
        let g = if sv == SIDE_B { -ga } else { ga };
        if oc == 0 {
            [-g, g, 0, g, 0, 0]
        } else if hs == sv {
            [-ln * sg, ln * sg, 0, ln * sg, 0, sg * (sa - ln)]
        } else {
            [sa * sg, -sl * sg, sg * (sl - sa), -su * sg, sg * (su - sa), 0]
        }
    };
    LegOf { open: 1 - ended, xs, ys, los, loo, ns, size, sc, a, kk, pl, pu, dk, cs: coef(s), co: coef(3 - s) }
}

/// What m units of a leg gain the side of the multiples `c` at the line's two prices, and its line's part (the
/// companion's evaluation of a cut).
pub fn eval_at(l: &LegOf, c: &[i64; 6], m: i64) -> (i64, i64, i64) {
    let (wa, wk, wl, wu) = (q(m, l.sc, l.a), q(m, l.sc, l.kk), q(m, l.sc, l.pl), q(m, l.sc, l.pu));
    (c[0] * wa + c[1] * wl + c[2] * wk, c[0] * wa + c[3] * wu + c[4] * wk, c[5] * (wa - wk))
}

/// A group's sums at the line's prices of s and of o, its count, its worse losses there of s and of o, then at the
/// liquidation's of s and of o (`groupOf`).
fn group_of(gs: &[i64; 9]) -> [i64; 9] {
    let k = gs[8];
    [gs[2], gs[3], gs[6], gs[7], k, worst_n(k, gs[2], gs[3]), worst_n(k, gs[6], gs[7]), worst_n(k, gs[0], gs[1]), worst_n(k, gs[4], gs[5])]
}

/// `KpfBiRiskOptionLegs`'s head of a statement of `kind` at `t0` saying `said` on `on` (as it binds it): two rows or
/// more, `OPTION_LEGS_MAX` at the most, a row a leg. `None` where the companion refuses.
pub fn risk_head_legs(on: &OptionBilateral, kind: i64, t0: i64, said: &[u8]) -> Option<RiskHead> {
    let int = |b: &[u8], at: usize| int8(&b[at..at + 8]);
    if said.len() < 340 || (said.len() - 116) % 112 != 0 {
        return None;
    }
    let n = (said.len() - 116) / 112;
    if n > OPTION_LEGS_MAX || n != on.legs.len() {
        return None;
    }
    let s = int(said, 0);
    if s != SIDE_A && s != SIDE_B {
        return None;
    }
    let (mut u, mut kc) = (0, 1);
    if int(said, 16) == 0 {
        u = int(said, 108);
        kc = int(said, 100);
    }
    if kc < 1 || kc > n as i64 {
        kc = 1;
    }
    let last = &said[4 + 112 * n..116 + 112 * n];
    let pot = on.x.a_margin + on.x.b_margin;
    let raw = on.x.a_margin + int(last, 8);
    let mut due_s = raw.clamp(0, pot);
    let (mut ups, mut upo) = (raw - pot, -raw);
    if s == SIDE_B {
        due_s = pot - due_s;
        (ups, upo) = (-raw, raw - pot);
    }
    let (ups, upo) = (ups.max(0), upo.max(0));
    let wmax = int(last, 16).max(int(last, 24));
    let t = &on.x.t;
    let mmr = t.mmr_bps;
    let rq = (mmr - t.g_bps).max(0);
    let rn = mmr + t.g_bps;
    let life = on.x.dispute_period.max(P_PRICE) + t.late_daa + on.x.dispute_period;
    // (acc: R of s and o at both rates, the lines' parts, what s wrote, whether the prices are fine.)
    let (mut rsq, mut rsn, mut roq, mut ron, mut esk, mut eok, mut wsv, mut fine) = (0, 0, 0, 0, 0, 0, 0, 1);
    let mut seen: Vec<(Vec<u8>, i64, i64, i64)> = vec![];
    let mut gs = [0i64; 9];
    let mut gsum: Vec<[i64; 9]> = vec![];
    let mut dsc: Vec<(LegOf, usize)> = vec![];
    for i in 0..n {
        let lg = on.legs[i].bytes();
        let mut a = int(said, 116 + 112 * i);
        let mut bad = 0;
        if a <= 0 {
            bad = 1;
            a = 1;
        }
        let lr = leg_of(&lg, a, s, t0, life, rq, rn, mmr);
        let mc = lg[..66].to_vec();
        for (m, ea, eo, ed) in &seen {
            if *m == mc && (*eo, *ed) == (lr.open, lr.dk) && *ea != a {
                bad = 1;
            }
        }
        if i > 0 && seen[i - 1].0 != mc {
            let f = group_of(&gs);
            rsq += f[7];
            rsn += f[5];
            roq += f[8];
            ron += f[6];
            gsum.push(f);
            gs = [0; 9];
        }
        seen.push((mc, a, lr.open, lr.dk));
        for p in 0..4 {
            gs[p] += lr.xs[p];
            gs[4 + p] += lr.ys[p];
        }
        gs[8] += lr.open;
        esk += lr.los;
        eok += lr.loo;
        wsv += lr.ns;
        fine *= 1 - bad;
        dsc.push((lr, gsum.len()));
    }
    let f = group_of(&gs);
    rsq += f[7];
    rsn += f[5];
    roq += f[8];
    ron += f[6];
    gsum.push(f);
    let es0 = (esk - ups).max(0);
    let eo0 = (eok - upo).max(0);
    let (mut csu, mut csv, mut cou) = (rsn + es0, rsn + es0, ron + eo0);
    if u != 0 {
        let (d, gi) = &dsc[kc as usize - 1];
        let g = &gsum[*gi];
        if d.open == 1 {
            let mut v = vec![];
            for z in 0..3 {
                let m = d.size - u + z % 2;
                let o = z / 2 == 1;
                let (c, full) = if o { (&d.co, (d.ys[2], d.ys[3], d.loo)) } else { (&d.cs, (d.xs[2], d.xs[3], d.los)) };
                let (xl, xu, l) = eval_at(d, c, m);
                let (gl, gu) = if o { (g[2], g[3]) } else { (g[0], g[1]) };
                let mut r = worst_n(g[4], gl - full.0 + xl, gu - full.1 + xu);
                let e = if o {
                    r += ron - g[6];
                    eok - full.2 + l - upo
                } else {
                    r += rsn - g[5];
                    esk - full.2 + l - ups
                };
                v.push(r + e.max(0));
            }
            (csu, csv, cou) = (v[0], v[1], v[2]);
        }
    }
    let mut found = 0;
    if kind == KIND_LIQUIDATE && u == 0 {
        let liq = t.liq_fee_bps;
        let most = rate_down(wmax, liq);
        for (d, gi) in &dsc {
            let g = &gsum[*gi];
            let size = d.size;
            if d.open != 1 || size < 2 {
                continue;
            }
            let (l0, u0) = (g[4] - g[0], g[4] - g[1]);
            let (l1, u1) = (l0 + d.xs[2], u0 + d.xs[3]);
            let mut cs = vec![1, size - 1];
            for (cm, cn, cd) in [(size, l0 - u0, l0 - u0 - l1 + u1), (size, l0, l0 - l1), (size, u0, u0 - u1), (size, esk - ups, d.los), (d.sc, FEE_MIN * BPS, liq * d.a)] {
                let c = corner(cm, cn, cd);
                cs.extend([c - 1, c, c + 1, c + 2]);
            }
            for c in cs {
                if c >= 1 && c < size {
                    let (xl, xu, l) = eval_at(d, &d.cs, size - c);
                    let r = worst_n(g[4], g[0] - d.xs[2] + xl, g[1] - d.xs[3] + xu);
                    let e = (esk - d.los + l - ups).max(0);
                    let fee = rate_down(q(c, d.sc, d.a), liq).max(FEE_MIN).min(most);
                    if due_s - fee >= r + rsn - g[5] + e {
                        found = 1;
                    }
                }
            }
        }
    }
    Some(RiskHead { lsq: rsq + es0, lsn: rsn + es0, loq: roq + eo0, lon: ron + eo0, ws: wsv, csu, csv, cou, found, fine })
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
        Ok(OptionBilateral { x: Bilateral { legs: vec![], fees: vec![], ..x.clone() }, legs, base: 0 })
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
        OptionBilateral { x: self.x.turned(), legs, base: self.base }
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
    Ok(OptionBilateral { x, legs, base })
}

// ---------------------------------------------------------------- an ended option dropped (`KpfBiMergeOption.drop`)

/// `KpfBiMergeOption.drop` (docs/DESIGN-OPTIONS.md 8.1, 5; decision 59): leg `k` (from 1) of `p` leaves it, by anyone,
/// where it is an option entered again at the price of its day note `note` (of its committee, market and day): it adds
/// nothing more to either side. The position keeps one leg at the least; its count is one less, all else as it was.
pub fn option_drop(p: &OptionBilateral, k: usize, note: &crate::committee::DayNote) -> Result<OptionBilateral> {
    let n = p.legs.len();
    if k < 1 || k > n || n < 2 || p.x.count % MARK != n as i64 {
        return no("a leg of a position of two legs or more, from 1");
    }
    let l = &p.legs[k - 1];
    if !l.is_option() || (note.committee, note.market, note.day) != (l.committee, l.market, l.day) {
        return no("the leg is not an option of the day note's committee, market and day");
    }
    if l.entry != note.price {
        return no(format!("the option entered again at {} sompi, not at its day note's price {}: settle it first (a withdrawal of no amount at the day note's price)", l.entry, note.price));
    }
    let mut q = p.clone();
    q.legs.remove(k - 1);
    q.x.count -= 1;
    Ok(q)
}
