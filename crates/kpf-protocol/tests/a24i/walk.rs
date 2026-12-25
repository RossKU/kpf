//! Review A24I (docs/audit/REVIEW-A24I-fixes.md), on the world and the walk of review A24C, with the liars of A24H and
//! three things more: marks and parts at a price that never was, and parts whose notional is a lie, stated by a pair of one
//! owner and disputed by nobody; and the field at 130 of every reserve followed by a ledger of its own.
#![allow(non_snake_case)]

use super::*;

/// The field at 130 as the walk has seen it, and when the output it stands in landed.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Call {
    at: i64,
    landed: i64,
}

impl Walk {
    /// A mark of the position `i` at any price its margin bears, cutting it or not, its notional said as low as the piece's
    /// worth: nobody disputes it. Applied, or given back by whoever refuses it.
    fn lying_mark(&mut self, i: usize) {
        let p = self.pos[i].clone();
        if !p.s.markable() {
            return;
        }
        let both = p.s.nb() == 2;
        let side = if both || !p.s.behind(SIDE_A) { 1 + self.rnd(2) } else { [SIDE_A, SIDE_B][self.rnd(2) as usize] };
        let l = p.s.x.legs[0];
        let u = if self.rnd(3) == 0 { 0 } else { 1 + self.rnd(l.size - 1) };
        let (t0, held) = (self.t0(), p.value as i64);
        let key = p.s.x.key_of(side).unwrap();
        let x = [1, l.price_max, 1 + self.rnd(4 * P10), l.entry + self.rnd(P10 / 5) - P10 / 10, l.entry][self.rnd(5) as usize].max(1);
        let rows = p.s.x.trace_cut_at(&[x], t0, 1, u);
        let mut tk = kpf_protocol::thin::PosWithdraw::of_cut(side, 0, rows, 1, l.scale, u);
        if u > 0 && self.rnd(2) == 0 {
            let w = worth(u, x).max(1);
            tk.rows[0].wa = w + self.rnd((tk.rows[0].wa - w).max(1));
            tk.rows[0].wb = tk.rows[0].wa;
        }
        let b = p.s.bound_by(KIND_POSITION_WITHDRAW, side, t0, &key);
        let Some(m) = b.mark_next_at(side, 0, u, &tk.rows, held, t0) else { return self.did("a lying mark the margin does not bear") };
        let outs = b.mark_outs(&m, &tk.rows[0].h);
        let asked = m.gain.max(0);
        let shown = Some(self.ri(&p.s.sid_of(m.behind)).unwrap());
        let r = self.rs[shown.unwrap()].r.clone();
        let bond = p.s.bond_of_end_shown(KIND_POSITION_WITHDRAW, side, m.behind, asked, &key, Some(r.s.held));
        let st = Statement { position: b.hash(), dispute_period: p.s.x.dispute_period, max_delay: p.s.x.t.late_daa, kind: KIND_POSITION_WITHDRAW, t0, arg: tk.arg(), outs, bond, stater_key: key, held };
        let who = *self.w.who_of(&key);
        let f = self.coin(&who);
        let Ok(bt) = eb::state_behind_shown(&self.w.lib, &p, &self.w.script("KpfBiStateBehind"), &st, &tk.said(), m.behind, asked, Some(&r), self.w.payer(&who, &f)) else { return self.did("a lying mark not built") };
        // (What the script refuses of it, the builder does not say: a piece below the least, a side's time.)
        let Ok(sg) = run(&bt, &self.w.keys) else { return self.did("a lying mark the script refuses") };
        self.set_r(&sg, r.s);
        let live = nth(&sg, 0, st, self.now);
        self.now += 1_000;
        let on = b;
        let f = self.coin(&who);
        let s = self.w.script("KpfBiApplyWithdrawBehind");
        if both {
            let (ra, rb) = (self.ri(&p.s.sid_a).unwrap(), self.ri(&p.s.sid_b).unwrap());
            match eb::apply_mark_both(&self.w.lib, &live, &on, &tk, &self.rs[ra].r, &self.rs[rb].r, &s, &self.w.script("KpfResSettleBilateral"), self.w.payer(&who, &f)) {
                Ok((b, mb)) => {
                    let sg = self.took("a lying mark of both applied", &b);
                    self.set_r(&sg, mb.settled);
                    self.set_r(&sg, mb.ma.reserve);
                    self.pos[i] = find(&self.w, &sg, &mb.ma.position.hash(), mb.ma.position.clone(), self.now);
                    self.did(if mb.ma.whole { "a lying mark of both" } else { "a lying mark given back" });
                }
                Err(_) => {
                    self.now += 1_000;
                    let b = eb::give_back_mark(&self.w.lib, &live, &on, &tk, &self.w.script(eb::GIVE_BACK), xk(&who), self.w.payer(&who, &f)).expect("given back");
                    let sg = self.took("a lying mark given back", &b);
                    let back = mark_given_back_by(&on, &st_key(&live), t0);
                    self.pos[i] = find(&self.w, &sg, &back.hash(), back, self.now);
                    self.did("a lying mark given back by anyone");
                }
            }
            return;
        }
        let ri = self.ri(&p.s.sid_of(on.mark_sides().unwrap().1)).unwrap();
        let (b, ma) = eb::apply_mark_behind(&self.w.lib, &live, &on, &tk, &self.rs[ri].r, &s, self.w.payer(&who, &f)).expect("a lying mark's apply");
        let sg = self.took("a lying mark applied", &b);
        self.set_r(&sg, ma.reserve);
        self.pos[i] = find(&self.w, &sg, &ma.position.hash(), ma.position.clone(), self.now);
        self.did(if ma.whole { "a lying mark" } else { "a lying mark given back" });
    }

    fn calls(&self) -> Vec<Call> {
        self.rs.iter().map(|o| Call { at: o.r.s.called, landed: o.r.daa as i64 }).collect()
    }
}
fn st_key(l: &OLive<Statement>) -> [u8; 32] {
    l.s.stater_key
}

/// What may follow what at 130: nothing or 1 by a payer, the landing of the called output by the first step of `back`, once
/// a call; nothing by the second, no sooner than the wait after that time, or by the last claim paid.
fn follows(was: Call, is: Call, now: i64, backs: bool) {
    let ok = match (was.at, is.at) {
        (a, b) if a == b => true,
        (0, 1) => true,
        (1, t) if t > 1 => backs && t == was.landed && t <= now,
        (t, 0) if backs => t > 1 && now >= t + CALL_WAIT_DAA,
        (_, 0) => true,
        _ => false,
    };
    assert!(ok, "130: {was:?} then {is:?} at {now}");
}

#[test]
fn auditA24I_walk_with_lying_marks_and_the_calls_ledger() {
    let get = |n: &str, d: usize| std::env::var(n).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    let (seeds, acts) = (get("A24I_SEEDS", 12), get("A24I_ACTS", 200));
    let mut all: BTreeMap<&'static str, usize> = BTreeMap::new();
    for s in 0..seeds as u64 {
        let held = [[900 * KAS, 600 * KAS, 400 * KAS], [120 * KAS, 90 * KAS, 60 * KAS]][(s % 2) as usize];
        let mut k = Walk::new(0xA241_0000 + s, held, s % 4 >= 2);
        for _ in 0..acts {
            let was = k.calls();
            let (b0, b1) = (k.did.get("a reserve brought back").copied().unwrap_or(0), k.did.get("a call's time written").copied().unwrap_or(0));
            match k.rnd(20) {
                0..=2 if !k.pos.is_empty() => {
                    k.now += 5_000;
                    let i = k.rnd(k.pos.len() as i64) as usize;
                    k.lying_mark(i);
                    k.check("a lying mark");
                }
                3 if !k.pos.is_empty() => {
                    k.now += 5_000;
                    let i = k.rnd(k.pos.len() as i64) as usize;
                    let ns = if k.pos[i].s.behind(SIDE_A) { SIDE_A } else { SIDE_B };
                    let ask = [i64::MAX, 1 + k.rnd(1 << 24) * KAS, k.rnd(500 * KAS)][k.rnd(3) as usize];
                    k.lie(i, ns, ask);
                    k.check("a lie");
                }
                4 | 5 => {
                    // The next step of `back`, at the wait's last moment, or a moment before it at the engine.
                    let ri = k.rnd(3) as usize;
                    let from = back_from(&k.rs[ri].r.s) as u64;
                    if from > k.now && k.rnd(2) == 0 {
                        k.now = from;
                    }
                    if k.rnd(2) == 0 {
                        k.add(ri, 60 * KAS);
                    }
                    k.back(ri);
                    k.check("back");
                }
                6 => {
                    if let Some(i) = k.claims.iter().position(|c| c.s.payee == NONE) {
                        k.claim(i, true);
                        k.check("a claim ended by its key");
                    }
                }
                _ => k.step2(),
            }
            let backs = k.did.get("a reserve brought back").copied().unwrap_or(0) > b0 || k.did.get("a call's time written").copied().unwrap_or(0) > b1;
            for (a, b) in was.iter().zip(k.calls()) {
                // (An act that adds to the reserve first moves its landing to the act's own time.)
                let a = if backs && a.at == 1 && b.at > 1 && b.at != a.landed { Call { landed: b.at, ..*a } } else { *a };
                follows(a, b, k.now as i64, backs && a.at != b.at);
            }
        }
        for _ in 0..800 {
            k.now += 5_000;
            if !k.notes.is_empty() {
                k.apply_note(0);
            } else if k.ex.notes() > 0 {
                k.opt_note(0);
            } else if !k.pos.is_empty() {
                let n = k.pos.len();
                k.end(0, KIND_POSITION_CLOSE);
                if k.pos.len() == n {
                    k.pos.swap(0, n - 1);
                    if k.rnd(4) == 0 {
                        k.both(0);
                    }
                }
            } else {
                break;
            }
            k.check("drain");
        }
        assert!(k.pos.is_empty() && k.notes.is_empty() && k.ex.notes() == 0, "seed {s}: {} positions and {} notes that nothing ends", k.pos.len(), k.notes.len());
        for (a, n) in &k.did {
            *all.entry(a).or_insert(0) += n;
        }
    }
    println!("{seeds} walks of {acts} acts: {all:?}");
}

/// The arithmetic of a futures payer at the edges of what a take lets in, each step counted in 128 bits beside it: rows and
/// legs whose worth at the limit is up to a 16th of the bound, entries up to the limit, coins up to all there are, asks up to 2^63 - 1.
#[test]
fn auditA24I_a_payers_sums_at_the_edges_in_128_bits() {
    let mut seed = 11u64;
    let mut rnd = |m: i128| -> i128 {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((seed >> 1) as i128).rem_euclid(m.max(1))
    };
    let i64s = |v: i128, what: &str| {
        assert!(v >= i64::MIN as i128 && v <= i64::MAX as i128, "{what}: {v}");
        v
    };
    const COINS: i128 = 2_900_000_000_000_000_000;
    let (mut wholes, mut calls) = (0, 0);
    for i in 0..2_000_000 {
        // The worth at the limit of each row's units, eight times their sum and what it owes within the bound.
        let mut left = ASKS_MAX as i128;
        let owed = [0, rnd(left), left / 2][rnd(3) as usize];
        left -= owed;
        let mut worths = [0i128; 4];
        for w in worths.iter_mut() {
            *w = [left / 8, rnd(left / 8 + 1), 0][rnd(3) as usize];
            left -= 8 * *w;
        }
        let k = rnd(4) as usize;
        if worths[k] < 2 {
            continue;
        }
        let fee = i % 2 == 0;
        let most = [worths[k], 1 + rnd(worths[k])][rnd(2) as usize];
        let nn = [most, 1 + rnd(most)][rnd(2) as usize] + 1;
        let ask = (i64::MAX as i128).min(if fee { 8 * most } else { most });
        i64s(8 * most, "most");
        let fb = 500 + rnd(1_000);
        let el = nn / 10_000 * fb;
        let entered: i128 = worths.iter().map(|w| if *w > 0 { [*w, rnd(*w + 1)][(*w % 2) as usize] } else { 0 }).sum();
        let fl = entered / 10_000 * fb;
        let held = [COINS, rnd(COINS), fl][rnd(3) as usize];
        let mut fr = i64s(i64s(i64s(held - owed, "held - owed") - ask, "- ask") - fl, "- floors");
        let mut pay = ask;
        if fr >= 0 {
            let x = [entered, rnd(entered + 1)][rnd(2) as usize];
            fr = i64s(fr + x / 10_000 * fb + x % 10_000 * fb / 10_000, "the test's room");
            let m = nn.max(x) / 3_000_000_000 + 1;
            let (a3, s3) = (x / m, (nn - 1) / m + 1);
            let whole = a3 == 0 || (ask / s3 <= fr / a3 && {
                let v = i64s(i64s(ask / s3 * a3, "the move") + i64s(ask % s3 * a3, "its rest") / s3, "the move whole");
                v <= fr
            });
            if !whole {
                pay = pay.min(el);
            } else {
                wholes += 1;
            }
        } else {
            pay = pay.min(el);
        }
        if ask > pay {
            calls += 1;
        }
        let rest = ask - pay;
        i64s(owed + rest, "owed");
        assert!(owed + rest <= ASKS_MAX as i128, "what is owed stays within the takes' bound");
        i64s(entered + owed + rest, "basis");
    }
    println!("{wholes} paid whole, {calls} a claim");
    assert!(wholes > 1_000 && calls > 1_000);
}
