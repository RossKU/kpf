//! The sort on the live forms, its first step S1 (docs/DESIGN-SORT-LIVE.md, 12.2 and "As built, S1"): `KpfBiOut`. A
//! participant K, long in one position and short in another of one market, both of both margins in the position (183
//! bytes), one leg each and no holding fee, against two other participants X and Y, leaves; X and Y face each other. P is
//! the position re-paired whole and Q the other, of P's units or more: R, the position of X and Y, is P with Y's key at
//! K's letter, and where Q has more units its rest stays a position of K and Y (Q'). No price is read.
//!
//! The model of what the script checks and writes (`out_refusal`, `out`), the pairs a middle's tool sends (`outs_of`)
//! and the builder (`bilateral_out`). The rules, in the script's order:
//!
//! - **The pot rule** (2.2): Y's margin in R at least K's margin in P, and X's margin less K's locked gain `diff` at least
//!   K's margin on the piece of Q, rounded up. Y's margin in R is what R holds beyond X's margin (K may add to it), and at
//!   least Y's margin on the piece less `diff`, so that Y is worth what it was at every price.
//! - **The asks** (12.3, review IR21-1): X's ask no more than K's ask of Y on the piece, or the floor a withdrawal asks of
//!   Y at its own entry (Q's) on the piece where that is more; Y's ask on the piece no more than K's ask of X, or X's floor
//!   at its own entry (P's, R's). Not R's entry for Y: P's entry is K's to choose.
//! - **The least** (IR18-1): where Q is split, Y's margin in R and in Q' each at least 1 KAS, unless Y signs.
//! - **The bound** (IR18-7): R's leg within its bound, its entry above nothing and at most the limit.
//! - **The rest**: the lock time `REST_DAA` after both positions landed and at or after both position cooldowns and K's
//!   side times in both (review IR21-2: K's key leaves its letter, and a key changes at a letter only after that side's
//!   time, as a hand-over waits it).
//! - **Who signs**: K always (its signature covers the whole transaction, so K's pay is where K sends it: the tool adds
//!   it to K's change); X where P lacks the mark; Y where Q lacks it, or to pass a piece below the least.
//! - **What is copied** (docs/DESIGN-LAYOUT-W3.md, "As built, build BIRTH", rule 5): R takes X's 9 bytes of birth and its
//!   time from P and Y's from Q; Q' takes Q's 18 bytes and both its times. So X's and Y's tickets follow R (Y's where its
//!   letter in R is its letter in Q), and Y's and K's of Q follow Q'.

use crate::bilateral::{worth, Bilateral, Shown, MARK};
use crate::bilateral_build::{copy_in, keep_out, slot_in};
use crate::cross::{MARGIN_MAX, SIDE_A, SIDE_B};
use crate::error::{Error, Result};
use crate::oracle_build::{OBuilt, ODraft, OLive};
use crate::state::{sm8, BPS};
use crate::thin::leg_bytes;
use crate::thin_artifacts as pinned;
use crate::thin_build::{hash_spk, LibScript, Payer};
use crate::tx::{Arg, FeeMode};
use silverscript_abi::ArtifactValue;

/// A position rests this long after it landed before an out takes it (600 DAA, a minute: 2.6).
pub const REST_DAA: i64 = 600;
/// The least of the split stayer's margin in each piece, unless that stayer signs (1 KAS, the 249 form's
/// `BEHIND_LEAST`: IR18-1).
pub const PIECE_LEAST: i64 = 100_000_000;
/// A piece's share is counted in units of Q divided by one more than its count of this, so that no product of the script
/// passes 64 bits (P1's `k` above 2^31).
const SHARE: i64 = 1 << 31;

/// The middle of two positions: K's letter in P and in Q (`SIDE_A` or `SIDE_B`), the three keys, and whether K is long
/// in P.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Middle {
    pub kp: i64,
    pub kq: i64,
    pub k: [u8; 32],
    pub x: [u8; 32],
    pub y: [u8; 32],
    pub long_in_p: bool,
}

/// Who K is in P and Q, as the script reads it: the key P and Q share (P's A where Q holds it, else P's B), the other key
/// of each, the three apart (`None` otherwise), and whether K is long in P (the leg's direction is A's).
pub fn middle_of(p: &Bilateral, q: &Bilateral) -> Option<Middle> {
    let kp = if p.a_key == q.a_key || p.a_key == q.b_key { SIDE_A } else { SIDE_B };
    let k = if kp == SIDE_A { p.a_key } else { p.b_key };
    let kq = if q.a_key == k {
        SIDE_A
    } else if q.b_key == k {
        SIDE_B
    } else {
        return None;
    };
    let x = if kp == SIDE_A { p.b_key } else { p.a_key };
    let y = if kq == SIDE_A { q.b_key } else { q.a_key };
    if x == k || y == k || x == y {
        return None;
    }
    let dir = p.legs.first().map(|l| l.dir).unwrap_or(0);
    let long_in_p = (kp == SIDE_A) == (dir == 1);
    Some(Middle { kp, kq, k, x, y, long_in_p })
}

/// Where either of K's lines stands below its line (the maintenance less the tolerance) at the price `x`: which ('P' or
/// 'Q'), and K's due and line there. K's tool and loop do not sign an out then (IR18-8): that position is its
/// counterparty's to liquidate, and the out would take K out of it at its straight worth.
pub fn k_below_line(p: &Bilateral, q: &Bilateral, x: i64) -> Option<(char, i64, i64)> {
    let m = middle_of(p, q)?;
    for (name, pos, side) in [('P', p, m.kp), ('Q', q, m.kq)] {
        if let Some(last) = pos.trace_at(&[x], 0).last() {
            let (due, line) = pos.line_at(side, last);
            if due < line {
                return Some((name, due, line));
            }
        }
    }
    None
}

/// The piece `u / n` of `m`, rounded down, and of `a`, rounded up, as the script counts it (both divided by
/// `n / 2^31 + 1` first).
pub fn piece(m: i64, u: i64, n: i64, up: bool) -> i64 {
    let k = n / SHARE + 1;
    let (nk, uk) = (n / k, u / k);
    if up {
        (m / nk) * uk + ((m % nk) * uk + nk - 1) / nk
    } else {
        (m / nk) * uk + ((m % nk) * uk) / nk
    }
}

/// K's locked gain on the `u` units of P: what it sold them at less what it bought them at, worth at the entries.
pub fn out_diff(p: &Bilateral, q: &Bilateral, long_in_p: bool) -> i64 {
    let (lp, lq) = (&p.legs[0], &q.legs[0]);
    let u = lp.size;
    let (wp, wq) = (worth(u, lp.entry, lp.scale), worth(u, lq.entry, lq.scale));
    if long_in_p {
        wq - wp
    } else {
        wp - wq
    }
}

/// The floor a withdrawal asks of the notional `w` under the terms of `x`: the maintenance and the tolerance, rounded up.
fn floor_of(x: &Bilateral, w: i64) -> i64 {
    let r = x.t.mmr_bps + x.t.g_bps;
    (w / BPS) * r + ((w % BPS) * r + BPS - 1) / BPS
}

/// X's floor: the floor a withdrawal asks at R's entry, which is X's own (P's): the maintenance and the tolerance of R's
/// notional, rounded up (12.3's `M`).
pub fn out_floor(p: &Bilateral) -> i64 {
    let l = &p.legs[0];
    floor_of(p, worth(l.size, l.entry, l.scale))
}

/// Y's floor (review IR21-1): the same of the piece, P's units, at Y's own entry, Q's. Not at R's entry: P's entry is K's
/// to choose (a position of two keys of its own, or a lie of its own on P nobody disputed), and the ask X carries into R
/// holds Y's withdrawals and is the least of Y's bond.
pub fn out_floor_y(p: &Bilateral, q: &Bilateral) -> i64 {
    let (lp, lq) = (&p.legs[0], &q.legs[0]);
    floor_of(q, worth(lp.size, lq.entry, lq.scale))
}

/// K's side times in P and in Q, by its letters (the later): the out waits them (review IR21-2).
pub fn out_k_time(p: &Bilateral, q: &Bilateral) -> i64 {
    middle_of(p, q).map(|m| p.time_of(m.kp).unwrap_or(0).max(q.time_of(m.kq).unwrap_or(0))).unwrap_or(0)
}

/// Who signs an out beside K: X, Y (each `true` where it signs).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OutSigns {
    pub x: bool,
    pub y: bool,
}

/// What an out writes.
#[derive(Clone, Debug, PartialEq)]
pub struct Out {
    /// The position of X and Y.
    pub r: Bilateral,
    /// What R holds: X's margin and Y's.
    pub r_value: i64,
    /// What stays of Q (Q'), where Q has more units than P.
    pub rest: Option<Bilateral>,
    /// What Q' holds: its two margins.
    pub rest_value: i64,
    /// What K is left of what P and Q hold, before the fees: K's two margins on the units that leave and its locked
    /// gain, less what it added to Y's margin, and what the two held beyond their margins. Below nothing, K's own coin
    /// pays it.
    pub pay: i64,
    /// K's locked gain on the units that leave.
    pub diff: i64,
    pub middle: Middle,
}

fn letter(side: i64) -> usize {
    (side == SIDE_B) as usize
}

/// Why `KpfBiOut` refuses the out of `p` (re-paired whole) and `q` (`None`: it takes it), sent at the lock time `lock`,
/// signed by K and by the stayers `signs`, K adding `top_up` to Y's margin in R. Its rows, in the script's order.
pub fn out_refusal(p: &Shown, q: &Shown, lock: i64, signs: OutSigns, top_up: i64) -> Option<String> {
    out_of(p, q, lock, signs, top_up).err().map(|e| e.to_string())
}

fn no<T>(why: &str) -> Result<T> {
    Err(Error::Invalid(format!("KpfBiOut refuses it: {why}")))
}

/// `KpfBiOut`: K out of the middle of `p` and `q` (`out_refusal`'s arguments). R at P's slot, Q' at Q's where Q has more
/// units, and what K is left.
pub fn out(p: &Shown, q: &Shown, lock: i64, signs: OutSigns, top_up: i64) -> Result<Out> {
    out_of(p, q, lock, signs, top_up)
}

/// The numbers an out reads of P and Q, by K's letters: K's margin in P, X's, K's in Q, Y's; X's ask, K's of X, Y's, K's
/// of Y; P's units and Q's.
struct Read {
    m: Middle,
    mkp: i64,
    mx: i64,
    mkq: i64,
    my: i64,
    ax: i64,
    bx: i64,
    ay: i64,
    by: i64,
    u: i64,
    nq: i64,
}

fn read(p: &Bilateral, q: &Bilateral) -> Result<Read> {
    if p.legs.len() != 1 || q.legs.len() != 1 || p.has_fee() || q.has_fee() || p.legs_n() != 1 || q.legs_n() != 1 {
        return no("each position has one leg and no holding fee (a fee leg is 129 bytes: S4)");
    }
    let Some(m) = middle_of(p, q) else {
        return no("P and Q share one key, K's, and their other keys X and Y differ from it and from each other");
    };
    let (xl, yl, kl, kql) = (letter(3 - m.kp), letter(3 - m.kq), letter(m.kp), letter(m.kq));
    let (mp, mq) = ([p.a_margin, p.b_margin], [q.a_margin, q.b_margin]);
    let (ap, aq) = ([p.a_counter_margin, p.b_counter_margin], [q.a_counter_margin, q.b_counter_margin]);
    Ok(Read { m, mkp: mp[kl], mx: mp[xl], mkq: mq[kql], my: mq[yl], ax: ap[xl], bx: ap[kl], ay: aq[yl], by: aq[kql], u: p.legs[0].size, nq: q.legs[0].size })
}

/// What `KpfBiOut` writes of `p` and `q`, its rules aside (a test's forgeries start from it): R, Q' where P has fewer
/// units, and K's pay, K adding `top_up` to Y's margin in R. Refused only where there is no middle or a position has
/// not one leg.
pub fn out_written(ps: &Shown, qs: &Shown, top_up: i64) -> Result<Out> {
    let (p, q) = (ps.x, qs.x);
    let d = read(p, q)?;
    let m = d.m;
    let (u, nq) = (d.u, d.nq);
    let (yl, kl, kql) = (letter(3 - m.kq), letter(m.kp), letter(m.kq));
    let (py, pk, qy, qk) = (piece(d.my, u, nq, false), piece(d.mkq, u, nq, false), piece(d.ay, u, nq, true), piece(d.by, u, nq, true));
    let diff = out_diff(p, q, m.long_in_p);
    // (Y's margin in R is what R holds beyond X's margin: its piece less `diff`, and what K adds, `top_up`. The tool
    // adds nothing: pairs that would need it are not sent.)
    let ym = py.saturating_sub(diff).saturating_add(top_up);
    let late2 = p.t.late_daa.saturating_mul(2);
    let will = p.cooldown.max(q.cooldown).max(ps.landed.saturating_add(late2)).max(qs.landed.saturating_add(late2));
    // R: P with Y's key, margin, ask, birth and time at K's letter.
    let mut r = p.clone();
    let qt = [q.a_cooldown, q.b_cooldown];
    if kl == 0 {
        (r.a_key, r.a_margin, r.a_counter_margin, r.birth[0], r.a_cooldown) = (m.y, ym, qy, q.birth[yl], qt[yl]);
    } else {
        (r.b_key, r.b_margin, r.b_counter_margin, r.birth[1], r.b_cooldown) = (m.y, ym, qy, q.birth[yl], qt[yl]);
    }
    r.cooldown = will;
    r.count = 1 + MARK * (p.count / MARK) * (q.count / MARK);
    r.fees = vec![];
    let rest = (u < nq).then(|| {
        let mut s = q.clone();
        s.legs[0].size = nq - u;
        let (mut mm, mut aa) = ([q.a_margin, q.b_margin], [q.a_counter_margin, q.b_counter_margin]);
        mm[kql] = d.mkq - pk;
        mm[yl] = d.my - py;
        aa[kql] = d.by - qk;
        aa[yl] = d.ay - qy;
        (s.a_margin, s.b_margin, s.a_counter_margin, s.b_counter_margin) = (mm[0], mm[1], aa[0], aa[1]);
        s.cooldown = will;
        s
    });
    let r_value = d.mx.saturating_add(ym);
    let rest_value = rest.as_ref().map(|s| s.pot()).unwrap_or(0);
    let pay = ps.held + qs.held - r_value - rest_value;
    Ok(Out { r, r_value, rest, rest_value, pay, diff, middle: m })
}

fn out_of(ps: &Shown, qs: &Shown, lock: i64, signs: OutSigns, top_up: i64) -> Result<Out> {
    let (p, q) = (ps.x, qs.x);
    if p.terms() != q.terms() {
        return no("the two positions are not of the same terms");
    }
    if !matches!(p.count, 1 | 1001) || !matches!(q.count, 1 | 1001) {
        return no("a count of one leg, marked or not, and no flag of a holding fee");
    }
    let d = read(p, q)?;
    if (p.t.late_daa, p.dispute_period, p.bond_bps) != (q.t.late_daa, q.dispute_period, q.bond_bps) {
        return no("the max delay, the dispute period or the bond rate differs");
    }
    let (lp, lq) = (&p.legs[0], &q.legs[0]);
    if Bilateral::head_of(lp) != Bilateral::head_of(lq) {
        return no("the legs are not of one market, committee, scale and limit");
    }
    if lock < p.cooldown.max(q.cooldown) {
        return no("the lock time is before a position cooldown");
    }
    if lock < out_k_time(p, q) {
        return no("the lock time is before the middle's side time in P or Q: its key leaves its letter, and a key changes at a letter only after that side's time, as a hand-over waits it (review IR21-2)");
    }
    if lock < ps.landed + REST_DAA || lock < qs.landed + REST_DAA {
        return no("a position has not rested 600 DAA since it landed (the lock time is earlier)");
    }
    let (u, nq) = (d.u, d.nq);
    if u <= 0 || u > nq {
        return no("P is the smaller: its units above nothing and at most Q's (the sender orders the two)");
    }
    if d.mkp < 0 || d.mx < 0 || d.mkq < 0 || d.my < 0 {
        return no("a margin is below nothing");
    }
    if ps.held < d.mkp + d.mx || qs.held < d.mkq + d.my {
        return no("a position holds less than its two margins");
    }
    let (sc, lim, ep) = (lp.scale, lp.price_max, lp.entry);
    if sc <= 0 || lim <= 0 || u / sc > MARGIN_MAX / lim - 1 || ep <= 0 || ep > lim {
        return no("R's leg is out of its bound, or its entry is not above nothing and within the limit");
    }
    let kdp = if d.m.kp == SIDE_A { lp.dir } else { 3 - lp.dir };
    let kdq = if d.m.kq == SIDE_A { lq.dir } else { 3 - lq.dir };
    if !(matches!(lp.dir, 1 | 2) && matches!(lq.dir, 1 | 2)) || kdp + kdq != 3 {
        return no("K is not long in one and short in the other");
    }
    let o = out_written(ps, qs, top_up)?;
    let (py, qy, qk) = (piece(d.my, u, nq, false), piece(d.ay, u, nq, true), piece(d.by, u, nq, true));
    let ym = o.r_value - d.mx;
    if top_up < 0 || ym < py - o.diff {
        return no("Y's margin in R is below its piece less K's locked gain: Y would be worth less at some price");
    }
    if ym < d.mkp {
        return no("the pot rule (i): Y's margin in R is below K's margin in P");
    }
    if ym > MARGIN_MAX {
        return no("Y's margin in R is above MARGIN_MAX");
    }
    if d.mx - o.diff < piece(d.mkq, u, nq, true) {
        return no("the pot rule (ii): X's margin less K's locked gain is below K's margin on the piece of Q");
    }
    let (fx, fy) = (out_floor(p), out_floor_y(p, q));
    // (Review A24H-2, decision 430: an ask below nothing, which a statement nobody disputed may have written, is read by
    // no tool, so no out carries one. The script holds the leg's push bytes too, which `leg_read` holds here.)
    if d.ax < 0 || qy < 0 {
        return no("the asks: one that R carries is below nothing (review A24H-2)");
    }
    if d.ax > qk.max(fy) {
        return no("the asks: X's ask is above K's ask of Y on the piece and Y's floor at its own entry (Q's, review IR21-1)");
    }
    if qy > d.bx.max(fx) {
        return no("the asks: Y's ask on the piece is above K's ask of X and X's floor at its own entry (P's, R's)");
    }
    if !p.marked() && !signs.x {
        return no("P lacks the mark: X signs");
    }
    if !q.marked() && !signs.y {
        return no("Q lacks the mark: Y signs");
    }
    if u < nq && !signs.y && (ym < PIECE_LEAST || d.my - py < PIECE_LEAST) {
        return no("the least: Q is split, and Y's margin in R or in Q' is below 1 KAS without Y's signature");
    }
    Ok(o)
}

/// The pairs (P, Q) a middle of the key `key` sends outs of in `positions` (live) at the node's DAA `now`, in the order
/// 4.2 takes them: equal units first, then the largest `u`; a position in one out a pass; a pair that has not rested
/// (`out_lock` after `now`) left for a later pass. Each with the lock time it is sent at (the earliest the rest and the
/// cooldowns allow) and the out it writes, K alone signing (the stayers' leave by the mark).
pub fn outs_of(positions: &[OLive<Bilateral>], key: &[u8; 32], now: i64) -> Vec<(usize, usize, i64, Out)> {
    let mut cands = vec![];
    for i in 0..positions.len() {
        for j in 0..positions.len() {
            if i == j {
                continue;
            }
            let (p, q) = (&positions[i], &positions[j]);
            let Some(m) = middle_of(&p.s, &q.s) else { continue };
            if m.k != *key {
                continue;
            }
            let lock = out_lock(p, q);
            if lock > now {
                continue;
            }
            if let Ok(o) = out(&shown(p), &shown(q), lock, OutSigns::default(), 0) {
                let (u, nq) = (p.s.legs[0].size, q.s.legs[0].size);
                cands.push(((u != nq) as i64, -u, i, j, lock, o));
            }
        }
    }
    cands.sort_by_key(|c| (c.0, c.1, c.2, c.3));
    let mut used = std::collections::BTreeSet::new();
    let mut v = vec![];
    for (_, _, i, j, lock, o) in cands {
        if used.contains(&i) || used.contains(&j) {
            continue;
        }
        used.insert(i);
        used.insert(j);
        v.push((i, j, lock, o));
    }
    v
}

/// The position as an out is shown it.
pub fn shown(x: &OLive<Bilateral>) -> Shown<'_> {
    Shown { x: &x.s, held: x.value as i64, landed: x.daa as i64 }
}

/// The earliest lock time an out of `p` and `q` may carry: `REST_DAA` after both landed, both position cooldowns and
/// K's side times in both (review IR21-2).
pub fn out_lock(p: &OLive<Bilateral>, q: &OLive<Bilateral>) -> i64 {
    (p.daa as i64 + REST_DAA).max(q.daa as i64 + REST_DAA).max(p.s.cooldown).max(q.s.cooldown).max(out_k_time(&p.s, &q.s))
}

fn iv(v: i64) -> Arg {
    Arg::V(ArtifactValue::Int(v))
}

fn bv(b: Vec<u8>) -> Arg {
    Arg::V(ArtifactValue::Bytes(b))
}

/// `KpfBiOut.out`: K out of the middle of `p` (input 0, re-paired whole) and `q` (input 1), the script at input 2, K's coins
/// after it (the payer's change is K's pay). Output 0 R at P's slot, holding X's and Y's margins; output 1 Q' where Q is
/// split, holding its two margins, else the change; output 2 the copy; then the change. The lock time the earliest the
/// rest and the cooldowns allow (`out_lock`), or `lock` where later. `signs`: the stayers that sign beside K. Returns the
/// transaction and the out.
pub fn bilateral_out(lib: &[u8; 32], p: &OLive<Bilateral>, q: &OLive<Bilateral>, script: &LibScript, signs: OutSigns, lock: i64, pay: Payer) -> Result<(OBuilt, Out)> {
    let lock = out_lock(p, q).max(lock);
    let o = out(&shown(p), &shown(q), lock, signs, 0)?;
    let b = bilateral_out_as(lib, p, q, script, &o, signs, lock, pay)?;
    Ok((b, o))
}

/// The same with what the out writes as given (a test's forgeries): nothing is checked here; what the script refuses is
/// refused when the transaction is run.
#[allow(clippy::too_many_arguments)]
pub fn bilateral_out_as(lib: &[u8; 32], p: &OLive<Bilateral>, q: &OLive<Bilateral>, script: &LibScript, o: &Out, signs: OutSigns, lock: i64, pay: Payer) -> Result<OBuilt> {
    let (ps, qs) = (&p.s, &q.s);
    let m = middle_of(ps, qs).unwrap_or(o.middle);
    let mut d = ODraft::new(pay.rate, FeeMode::Relay);
    let id = slot_in(&mut d, lib, p, &ps.hash(), 2, 0, "the position re-paired whole (P)", 0)?;
    let qid = slot_in(&mut d, lib, q, &qs.hash(), 2, 1, "the other position (Q)", 0)?;
    let who: Vec<u8> = [0i64, 1, 1].iter().flat_map(|w| sm8(*w)).collect();
    let none = || bv(vec![0; 65]);
    let args = vec![
        bv(who),
        bv(sm8(0).to_vec()),
        iv(pinned::kit().object_len() as i64),
        bv(ps.terms()),
        bv(ps.moving()),
        bv(leg_bytes(&ps.legs[0])),
        bv(qs.moving()),
        bv(leg_bytes(&qs.legs[0])),
        Arg::Sig(m.k),
        if signs.x { Arg::Sig(m.x) } else { none() },
        if signs.y { Arg::Sig(m.y) } else { none() },
    ];
    let (at, lid) = copy_in(&mut d, lib, script, "KpfBiOut", "out", args)?;
    debug_assert_eq!(at, 2);
    d.lock(lock.max(0) as u64);
    d.out(o.r_value as u64, hash_spk(lib, &o.r.hash()), Some((0, id)), "bilateral position (R: X and Y)", None);
    match &o.rest {
        Some(s) => {
            d.out(o.rest_value as u64, hash_spk(lib, &s.hash()), Some((1, qid)), "bilateral position (Q': K and Y)", None);
            keep_out(&mut d, script, 2, lid)?;
            d.fund(pay.funds, &pay.change_to);
        }
        None => {
            d.fund(pay.funds, &pay.change_to);
            keep_out(&mut d, script, 2, lid)?;
        }
    }
    d.finish()
}
