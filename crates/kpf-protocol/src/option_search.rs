//! The proof of `found`, the number of the companion's head that says whether some cut restores a side a whole
//! liquidation is stated on (docs/DESIGN-SPLIT.md, "The search shown"): what `KpfBiRiskOptionSearch` and
//! `KpfBiRiskOptionLegsSearch` check in place of trying every cut, as `KpfBiRiskOptionAll` and
//! `KpfBiRiskOptionLegsAll` do.
//!
//! - That one does: the cut itself, named by the leg, the corner it stands beside and its place there, so that the cuts
//!   that can be named are the ones the search tries.
//! - That none does: four weights a leg. What a cut of c units leaves short of what the side is due is
//!   `max(0, x, y) + max(0, e) + min(most, max(FEE_MIN, g)) - due`, where x, y, e and g run on a line in c, each number
//!   within a few sompi of it. With weights of 0 to 1 it is at least `p0 x + p1 y + p2 e + FEE_MIN + p3 (g - FEE_MIN) -
//!   due`, which runs on a line itself: where that is above nothing at a cut of one unit and at a cut of all but one,
//!   every cut leaves the side short. The weights are those of the least of the convex function (its dual).
//!
//! A search neither shows, one that comes within the rounding of restoring, is left to the script that tries them all.

use crate::bilateral::engine;
use crate::option_stmt::{corner, FEE_MIN};

/// The weights are of this (`WHOLE`), and a proof shows more than this many sompi (`SLACK`).
pub const WHOLE: i64 = 1 << 30;
pub const SLACK: i64 = 32;

/// One leg's search: its units, what the side is due less what the rest of the position asks, the fee's most, the cuts'
/// corners, and what a cut of c units leaves (`short`).
#[derive(Clone, Debug)]
pub struct Line {
    pub size: i64,
    pub due: i64,
    pub most: i64,
    /// (units, numerator, denominator) of each corner, in the companion's order.
    pub corners: Vec<(i64, i64, i64)>,
    pub numbers: Numbers,
    pub liq: i64,
}

/// How the four numbers of a cut are found: of a position of one leg by the leg's gains (`legAt`), of several by the
/// leg's multiples and its group's sums.
#[derive(Clone, Debug)]
pub enum Numbers {
    One(crate::option_stmt::OneLeg),
    Legs { sc: i64, a: i64, kk: i64, pl: i64, pu: i64, c: [i64; 6], bl: i64, bu: i64, be: i64 },
}

impl Line {
    /// The two losses, the line's part and the fee before its least and most, of a cut of c units.
    pub fn short(&self, c: i64) -> Option<(i64, i64, i64, i64)> {
        use engine::{add, mul, rate_down, sub};
        let m = sub(self.size, c)?;
        let q = |n: i64, sc: i64, p: i64| crate::option_stmt::qe(n, sc, p);
        match &self.numbers {
            Numbers::One(o) => o.short(m, c, self.liq),
            Numbers::Legs { sc, a, kk, pl, pu, c: k, bl, bu, be } => {
                let (wa, wk, wl, wu) = (q(m, *sc, *a)?, q(m, *sc, *kk)?, q(m, *sc, *pl)?, q(m, *sc, *pu)?);
                let x = sub(sub(sub(*bl, mul(k[0], wa)?)?, mul(k[2], wk)?)?, mul(k[1], wl)?)?;
                let y = sub(sub(sub(*bu, mul(k[0], wa)?)?, mul(k[4], wk)?)?, mul(k[3], wu)?)?;
                let e = add(*be, mul(k[5], sub(wa, wk)?)?)?;
                Some((x, y, e, rate_down(q(c, *sc, *a)?, self.liq)?))
            }
        }
    }

    /// Whether a cut of c units restores the side.
    fn restores(&self, c: i64) -> Option<bool> {
        let (x, y, e, g) = self.short(c)?;
        let fee = g.max(FEE_MIN).min(self.most);
        Some(engine::sub(self.due, fee)? >= engine::add(x.max(y).max(0), e.max(0))?)
    }

    /// Where a restoring cut stands: its corner and its place beside it, or an end (`corners.len()`, a cut of one unit;
    /// one more, of all but one).
    fn hit(&self) -> Option<(i64, i64)> {
        let within = |c: i64| c >= 1 && c < self.size;
        let n = self.corners.len() as i64;
        for (q, c) in [(n, 1), (n + 1, self.size - 1)] {
            if within(c) && self.restores(c) == Some(true) {
                return Some((q, 0));
            }
        }
        for (q, (cm, cn, cd)) in self.corners.iter().enumerate() {
            let c = corner(*cm, *cn, *cd)?;
            for d in -1..=2 {
                let c = c.checked_add(d)?;
                if within(c) && self.restores(c) == Some(true) {
                    return Some((q as i64, d));
                }
            }
        }
        None
    }

    /// Whether the weights show that no cut restores, as the script checks them.
    pub fn held(&self, w: &[i64; 4]) -> bool {
        if w[0] < 0 || w[1] < 0 || w[0] + w[1] > WHOLE || !(0..=WHOLE).contains(&w[2]) || !(0..=WHOLE).contains(&w[3]) {
            return false;
        }
        [1, self.size - 1].into_iter().all(|c| {
            self.short(c).is_some_and(|(x, y, e, g)| {
                let mut by = FEE_MIN.min(self.most) as i128 - self.due as i128;
                if w[3] > 0 {
                    if FEE_MIN > self.most || g > self.most {
                        return false;
                    }
                    by += share(g - FEE_MIN, w[3]) as i128;
                }
                share(x, w[0]) as i128 + share(y, w[1]) as i128 + share(e, w[2]) as i128 + by > SLACK as i128
            })
        })
    }

    /// The weights of the least of what the cuts leave short, where they show it above nothing.
    fn weights(&self) -> Option<[i64; 4]> {
        let ends = (self.short(1)?, self.short(self.size - 1)?);
        // Each number as a line in t, 0 at a cut of one unit and 1 at a cut of all but one: (at 0, slope).
        let line = |a: i64, b: i64| (a as f64, b as f64 - a as f64);
        let x = line(ends.0 .0, ends.1 .0);
        let y = line(ends.0 .1, ends.1 .1);
        let e = line(ends.0 .2, ends.1 .2);
        let g = line(ends.0 .3, ends.1 .3);
        // (The fee is counted by its rate only where it never comes to its most.)
        let rated = FEE_MIN <= self.most && ends.0 .3.max(ends.1 .3) <= self.most;
        let zero = (0.0, 0.0);
        let floor = (FEE_MIN.min(self.most) as f64, 0.0);
        let terms: Vec<Vec<(f64, f64)>> = vec![vec![zero, x, y], vec![zero, e], if rated { vec![floor, g] } else { vec![floor] }];
        let at = |l: (f64, f64), t: f64| l.0 + l.1 * t;
        let total = |t: f64| terms.iter().map(|m| m.iter().map(|l| at(*l, t)).fold(f64::NEG_INFINITY, f64::max)).sum::<f64>();
        let mut ts = vec![0.0, 1.0];
        for m in &terms {
            for i in 0..m.len() {
                for j in 0..i {
                    let (p, q) = (m[i], m[j]);
                    if p.1 != q.1 {
                        let t = (q.0 - p.0) / (p.1 - q.1);
                        if t > 0.0 && t < 1.0 {
                            ts.push(t);
                        }
                    }
                }
            }
        }
        let t = ts.into_iter().min_by(|a, b| total(*a).total_cmp(&total(*b)))?;
        // The pieces of each term that hold at t on its two sides: of those within the rounding of the greatest, the one
        // that falls most from the left and the one that rises most to the right.
        let mut left = vec![];
        let mut right = vec![];
        for m in &terms {
            let top = m.iter().map(|l| at(*l, t)).fold(f64::NEG_INFINITY, f64::max);
            let near = |l: &(f64, f64)| at(*l, t) >= top - (top.abs() * 1e-12).max(4.0);
            let of = |least: bool| (0..m.len()).filter(|i| near(&m[*i])).min_by(|a, b| if least { m[*a].1.total_cmp(&m[*b].1) } else { m[*b].1.total_cmp(&m[*a].1) });
            left.push(of(true)?);
            right.push(of(false)?);
        }
        let slope = |v: &[usize]| v.iter().zip(&terms).map(|(i, m)| m[*i].1).sum::<f64>();
        let (sl, sr) = (slope(&left), slope(&right));
        // The share of the pieces on the left, so that the weighted sum runs level; at an end, those of its one side.
        let theta = if t <= 0.0 || sr <= sl { 0.0 } else if t >= 1.0 { 1.0 } else { (sr / (sr - sl)).clamp(0.0, 1.0) };
        let weigh = |term: usize, piece: usize| ((theta * f64::from(left[term] == piece) + (1.0 - theta) * f64::from(right[term] == piece)) * WHOLE as f64).floor().clamp(0.0, WHOLE as f64) as i64;
        let mut w = [weigh(0, 1), weigh(0, 2), weigh(1, 1), if rated { weigh(2, 1) } else { 0 }];
        if w[0] + w[1] > WHOLE {
            w[1] = WHOLE - w[0];
        }
        self.held(&w).then_some(w)
    }
}

/// The weight's share of v, rounded towards nothing (the script's `share`).
fn share(v: i64, p: i64) -> i64 {
    (v / WHOLE) * p + ((v % WHOLE) * p) / WHOLE
}

/// The bytes a companion's `proof` takes for this search, `None` where neither proof shows it. `lines` are the legs in
/// order, `None` for a leg that is not cut (ended, or of one unit); a position of one leg has one, and its proof names no
/// leg.
pub fn proof(lines: &[Option<Line>], one: bool) -> Option<Vec<u8>> {
    let sm = |v: &[i64]| v.iter().flat_map(|x| crate::state::sm8(*x)).collect::<Vec<u8>>();
    for (k, l) in lines.iter().enumerate() {
        if let Some((q, d)) = l.as_ref().and_then(Line::hit) {
            return Some(if one { sm(&[q, d, 0, 0]) } else { sm(&[k as i64, q, d, 0]) });
        }
    }
    let mut out = vec![];
    for l in lines {
        out.extend(sm(&match l {
            Some(l) => l.weights()?,
            None => [0; 4],
        }));
    }
    Some(out)
}
