//! Review A24H (docs/audit/REVIEW-A24H-colluding-sides.md, "Fixed"), on the world and the walk of review A24C: closes nobody
//! disputes whose notes ask what no price gives. A24H-1 at every payer, with one side behind and with both, and the walk
//! with liars who own both sides.
#![allow(non_snake_case)]

use super::*;
use kpf_protocol::option_behind as obh;
use kpf_protocol::option_build as ob;

thread_local! {
    /// The notes a lie wrote.
    static LIES: RefCell<std::collections::HashSet<[u8; 32]>> = RefCell::new(Default::default());
}
pub fn is_lie(n: &EitherNote) -> bool {
    LIES.with(|m| m.borrow().contains(&n.hash()))
}

impl Walk {
    /// The close of the side `ns`, behind its reserve, by its owner's own key, at the market's price, its note asking `ask` of
    /// that reserve. Nobody disputes it. Whether it was stated (a side states no sooner than its time).
    pub(super) fn lie(&mut self, i: usize, ns: i64, ask: i64) -> bool {
        let p = self.pos[i].clone();
        let key = p.s.x.key_of(ns).unwrap();
        let (a, t0, held) = (self.prices(&p.s), self.t0(), p.value as i64);
        let r = self.rs[self.ri(&p.s.sid_of(ns)).unwrap()].r.s;
        let other = self.ri(&p.s.sid_of(3 - ns)).map(|k| self.rs[k].r.s);
        let stated = [Some(r), other].into_iter().flatten().find_map(|r| p.s.ends_by_shown(KIND_POSITION_CLOSE, ns, &a, t0, held, &r).ok());
        let Some((st, tk, _)) = stated else { return false };
        let note = EitherNote { sid: p.s.sid_of(ns), root: p.s.x.legs_root(), side: ns, payee: p.s.sid_of(3 - ns), key: p.s.x.key_of(3 - ns).unwrap(), asked: ask };
        LIES.with(|m| m.borrow_mut().insert(note.hash()));
        let mut v = st.outs.list().to_vec();
        v[0].to = note.hash();
        // (The bond counts no ask of the stater's own reserve.)
        let bond = p.s.bond_of_end_shown(KIND_POSITION_CLOSE, ns, ns, ask, &key, None);
        assert!(bond < 1_000 * KAS);
        let st = Statement { outs: Outs::of(&v).unwrap(), bond, ..st };
        let who = *self.w.who_of(&key);
        let f = self.coin(&who);
        let b = eb::state_behind(&self.w.lib, &p, &self.w.script(p.s.named("KpfBiStateBehind")), &st, &tk.said(), ns, ask, self.w.payer(&who, &f)).expect("built");
        let sg = self.took("a lie stated", &b);
        let live = nth(&sg, 0, st, self.now);
        self.now += 1_000;
        let f = self.coin(&who);
        let sa = self.took("a lie applied", &tb::bilateral_apply(&self.w.lib, &live, &self.w.script("KpfStmtApply"), self.w.payer(&who, &f)).expect("applied"));
        let n = find(&self.w, &sa, &note.hash(), note, self.now);
        self.notes.push(ANote { n, legs: p.s.x.legs.clone(), fees: p.s.x.fees.clone() });
        self.pos.swap_remove(i);
        self.did("a lie");
        true
    }

    /// The same of a written option at its day: its row says the holder gained `ask`.
    pub(super) fn opt_lie(&mut self, i: usize, ask: i64) -> bool {
        let p = self.ex.opts[i].clone();
        let l = p.s.legs[0];
        if !p.s.writer_behind() {
            return false;
        }
        let ri = self.ri(&p.s.sid_b).unwrap();
        let r = self.rs[ri].r.clone();
        let key = p.s.x.key_of(SIDE_B).unwrap();
        let x = self.px[(l.market != self.w.tpl().market) as usize];
        let Ok(s) = obh::close_by(&p.s, SIDE_B, x, self.t0(), p.value as i64, key, Some(&r.s)) else { return false };
        let mut tk = s.tk;
        tk.rows[0].gain = ask;
        let note = obh::written_note(&p.s, ask);
        LIES.with(|m| m.borrow_mut().insert(note.hash()));
        let mut v = s.st.outs.list().to_vec();
        v[0].to = note.hash();
        let st = Statement { arg: tk.arg(), outs: Outs::of(&v).unwrap(), ..s.st };
        let who = *self.w.who_of(&key);
        let f = self.coin(&who);
        let sg = self.took("an option's lie stated", &ob::option_state_shown(&self.w.lib, &p, &self.w.script("KpfBiStateOptionBehind"), &st, &tk.said(), Some(&r), self.w.payer(&who, &f)).expect("built"));
        self.set_r(&sg, r.s);
        let live = nth(&sg, 0, st, self.now);
        self.now += 1_000;
        let f = self.coin(&who);
        let sa = self.took("an option's lie applied", &tb::bilateral_apply(&self.w.lib, &live, &self.w.script("KpfStmtApply"), self.w.payer(&who, &f)).expect("applied"));
        let n = find(&self.w, &sa, &note.hash(), note, self.now);
        self.ex.push_note(n, l);
        self.ex.drop_opt(i);
        self.did("an option's lie");
        true
    }

    /// The true close of the position `i` by the side `side`'s own key.
    fn close_true(&mut self, i: usize, side: i64) {
        let p = self.pos[i].clone();
        let (a, t0, held) = (self.prices(&p.s), self.t0(), p.value as i64);
        let who = *self.w.who_of(&p.s.x.key_of(side).unwrap());
        let f = self.coin(&who);
        let script = self.w.script(p.s.named("KpfBiStateBehind"));
        let shown = p.s.end_shows(KIND_POSITION_CLOSE, side, &a, t0, held).and_then(|ns| self.ri(&p.s.sid_of(ns)));
        let (b, st, _, e) = match shown {
            Some(ri) => eb::end_behind_shown(&self.w.lib, &p, &self.rs[ri].r, &script, KIND_POSITION_CLOSE, side, &a, t0, self.w.payer(&who, &f)),
            None => eb::end_behind_at(&self.w.lib, &p, &script, KIND_POSITION_CLOSE, side, &a, t0, self.w.payer(&who, &f)),
        }
        .expect("a true close");
        let sg = self.took("a true close stated", &b);
        if let Some(ri) = shown {
            let r = self.rs[ri].r.s;
            self.set_r(&sg, r);
        }
        let live = nth(&sg, 0, st, self.now);
        self.now += 1_000;
        let f = self.coin(&who);
        let sa = self.took("a true close applied", &tb::bilateral_apply(&self.w.lib, &live, &self.w.script("KpfStmtApply"), self.w.payer(&who, &f)).unwrap());
        let n = find(&self.w, &sa, &e.note.hash(), e.note, self.now);
        self.notes.push(ANote { n, legs: p.s.x.legs.clone(), fees: p.s.x.fees.clone() });
        self.pos.swap_remove(i);
    }
}

/// What a position of the scenario is: its legs (the market, the way of the side facing R, the fee of its order), and
/// whether the facing side is behind a reserve of its own too.
type Shape = (&'static str, &'static [(usize, i64, i64)], bool);

/// A24H-1 of one shape: B's reserve R faces A (honest) and C (B's second key) with a position of the shape each, and C once
/// more. C's two are closed by lies asking `ask`; then A closes at the true price. A's note is taken, its legs' floors are
/// paid at once and all the rest of its gain is a claim.
fn payer_of_shape((name, legs, both): Shape, ask: i64) {
    let mut k = Walk::new(1, [900 * KAS, 100 * KAS, 900 * KAS], false);
    let (a, b, c) = (0usize, 1usize, 2usize);
    let mut one = |k: &mut Walk, who: usize| -> usize {
        let from = k.pos.len();
        for (m, way, fee) in legs {
            let x = k.px[*m];
            let n = 3 * SC;
            let mg = worth(n, x) * 60 / 100;
            // `fee` is what R's side pays: the long's order carries what the long pays.
            let (own, back, f) = if *way == 1 { ([who, b], [both, true], -fee) } else { ([b, who], [true, both], *fee) };
            k.enter_as(own, back, *m, n, x, f, mg);
        }
        assert_eq!(k.pos.len(), from + legs.len(), "{name}: every match is taken");
        while k.pos.len() > from + 1 {
            // (A merged position's cooldown: two max delays from the landings.)
            k.now += 5_000;
            let (p, q) = (k.pos[from].clone(), k.pos.pop().unwrap());
            let f = k.coin(&k.w.a.clone());
            let flagged = |e: &Either| e.x.count % 10_000 / 1_000 >= 2;
            let (bt, m) = if flagged(&p.s) || flagged(&q.s) { eb::merge_behind_fee(&k.w.lib, &p, &q, &k.w.script("KpfBiMergeHoldingFeeBehind"), k.w.payer(&k.w.a, &f)) } else { eb::merge_behind(&k.w.lib, &p, &q, &k.w.script("KpfBiMergeBehind"), By::Both, k.w.payer(&k.w.a, &f)) }.expect("a merge");
            let sg = k.took("a merge", &bt);
            k.pos[from] = find(&k.w, &sg, &m.hash(), m, k.now);
        }
        from
    };
    let (_, _, _) = (one(&mut k, a), one(&mut k, c), one(&mut k, c));
    k.check("entered");
    k.now += 5_000;
    for i in [2, 1] {
        let p = &k.pos[i].s;
        let ns = if p.x.key_of(SIDE_A) == Some(xk(&k.w.b)) { SIDE_A } else { SIDE_B };
        assert!(k.lie(i, ns, ask), "{name}: the lie is stated");
    }
    while !k.notes.is_empty() {
        k.apply_note(0);
        k.check("a lie's note");
    }
    let r = k.rs[b].r.s;
    println!("{name}: two lies of {ask}: R owes {} KAS", r.owed as f64 / 1e8);
    assert!(r.called != 0 && r.owed + r.basis.abs() < ASKS_MAX);
    // A gains in the first market.
    k.now += if legs.iter().any(|l| l.2 != 0) { 5_000_000 } else { 5_000 };
    k.px[0] = if legs[0].1 == 1 { P10 * 16 / 10 } else { P10 * 4 / 10 };
    k.close_true(0, if k.pos[0].s.x.key_of(SIDE_A) == Some(xk(&k.w.a)) { SIDE_A } else { SIDE_B });
    let n = k.notes[0].n.s;
    let floors = floors_out(&r.t, n.side, &k.notes[0].legs, &k.notes[0].fees).unwrap();
    assert!(n.sid == r.sid && n.asked > floors, "{name}: A gained {} KAS, more than its floors", n.asked as f64 / 1e8);
    let had = k.claims.len();
    k.apply_note(0);
    assert_eq!(k.claims.len(), had + 1);
    assert_eq!(k.claims[had].s.asked, n.asked - floors, "{name}: the floors at once, the rest a claim");
    k.check("A's note");
    if both {
        k.apply_note(0);
        k.check("A's own reserve: its leg left");
        assert_eq!(k.rs[a].r.s.gross_sum(), 0, "{name}: A's reserve is free of its leg");
    }
    let (b2, sp) = eb::call_pay_behind(&k.w.lib, &k.rs[b].r, &k.claims[had], &k.w.script("KpfResCallPayBilateral"), k.w.payer(&k.w.f, &[fund_at(xk(&k.w.f), 990_000, k.now)])).expect("A's share");
    k.took("A's share", &b2);
    println!("{name}: A asked {}, {} at once and {} of its claim", n.asked as f64 / 1e8, floors as f64 / 1e8, sp.paid as f64 / 1e8);
    assert!(sp.paid > 0);
}

/// The payers of futures' notes: one leg, two, more; with a holding fee, one leg and several; one side behind and both.
#[test]
fn auditA24H_1_every_payer_pays_a_floor_beside_any_lie() {
    let shapes: [Shape; 7] = [
        ("one leg", &[(0, 1, 0)], false),
        ("one leg, R long", &[(0, 2, 0)], false),
        ("two legs", &[(0, 1, 0), (1, 1, 0)], false),
        ("three legs", &[(0, 1, 0), (1, 1, 0), (1, 2, 0)], false),
        ("one leg with a fee", &[(0, 1, 2_000)], false),
        ("several legs, one with a fee", &[(0, 1, 2_000), (1, 1, 0)], false),
        ("both behind", &[(0, 1, 0)], true),
    ];
    for s in shapes {
        for ask in [i64::MAX, i64::MAX / 2, 1_000_000 * KAS] {
            payer_of_shape(s, ask);
        }
    }
}

/// The same of written options (`KpfResApplyLeftOptionBilateral`): options of B's reserve, all but the last closed at their
/// day by lies.
#[test]
fn auditA24H_1_the_option_payer_too() {
    let mut k = Walk::new(0xA24_0110, [150 * KAS; 3], false);
    for _ in 0..200 {
        if k.ex.count() < 7 {
            k.opt_enter(true);
        }
    }
    assert!(k.ex.count() >= 5, "{}", k.ex.count());
    k.now = k.ex.last_day() as u64 + 5_000;
    k.px = [P10 * 25 / 10, P10 / 5];
    let (mut lies, mut kept) = (0, std::collections::HashSet::new());
    let mut i = 0;
    while i < k.ex.count() {
        let sid = k.ex.sid_b(i);
        // (The first of each reserve stays honest.)
        if kept.insert(sid) || !k.opt_lie(i, i64::MAX) {
            i += 1;
            continue;
        }
        lies += 1;
    }
    assert!(lies >= 2, "{lies} lies");
    while k.ex.notes() > 0 {
        k.opt_note(0);
        k.check("an option's note");
    }
    while k.ex.count() > 0 {
        k.now += 5_000;
        let n = k.ex.count();
        for _ in 0..12 {
            if k.ex.count() == n {
                k.opt_close(0);
            }
        }
        assert!(k.ex.count() < n);
        while k.ex.notes() > 0 {
            k.opt_note(0);
            k.check("an honest option's note");
        }
    }
    println!("{:?}", k.did);
    assert!(k.rs.iter().any(|r| r.r.s.called != 0));
}

/// The takes: what a reserve's rows can ask at their limits is `ASKS_MAX` at the most, exact, at the engine.
#[test]
fn auditA24H_1_a_take_at_the_edge_of_what_can_be_asked() {
    let w = world();
    let o = open(&w, &w.b, 900 * KAS, 100);
    let n = 2_000_000_000;
    let t = BilateralTerms { price_max: ASKS_MAX / 8 / 21, ..w.tpl() };
    let try_at = |t: &BilateralTerms, k: u32| {
        let tpl = known(t.bytes());
        let l = place(&w, &EitherOrder { tpl, ..order(&w, &w.a, None, 1, n, P10, 40 * KAS, true) }, k);
        let s = place(&w, &EitherOrder { tpl, ..order(&w, &w.b, Some(&o), 2, n, P10, 0, true) }, k + 1);
        let (t1, _) = w.takes();
        let b = Behind { reserve: &o.r, seed: o.seed, row: 0, take: &t1 };
        let f = coin(&w.f, k + 2);
        let m = {
            let mut m = either_match_at(t, &l.s, l.value as i64, &s.s, s.value as i64, n, P10, [l.daa as i64, s.daa as i64]).expect("the match itself");
            m.position.x = m.position.x.stamped(kpf_protocol::bilateral::match_stamp(l.daa, s.daa));
            m
        };
        // What the take writes, its refusal aside: taken at a lower limit, the row then of the true one.
        let small = XLegOf(&t.leg(n, P10), P10 * 4);
        let mut r = take(&o.r.s, SIDE_B, &small, 0).expect("a take");
        r.rows[0].price_max = t.price_max;
        let bt = eb::match_behind_as(&w.lib, &t.bytes(), &l, &s, None, Some(&b), &w.script("KpfOrderMatchBehind"), n, P10, &m, None, Some(&r), w.payer(&w.f, &f)).expect("built");
        (bt, take(&o.r.s, SIDE_B, &t.leg(n, P10), 0))
    };
    let (b, m) = try_at(&t, 110);
    m.expect("the model takes it at the edge");
    ok("eight times the worth at the limit is ASKS_MAX", &b, &w.keys);
    let (b, m) = try_at(&BilateralTerms { price_max: t.price_max + 1, ..t }, 120);
    assert!(m.expect_err("past it").to_string().contains("A24H-1"));
    refused_at("a sompi a unit past it", &b, &w.keys, 4);
}
#[allow(non_snake_case)]
fn XLegOf(l: &kpf_protocol::cross::XLeg, price_max: i64) -> kpf_protocol::cross::XLeg {
    kpf_protocol::cross::XLeg { price_max, ..*l }
}

/// No honest ask is cut (`ask_most`): closes and nets at the largest sizes, the entries and prices at both ends, the fees at
/// a 200th of the limit a day for the longest time counted, counted here in 128 bits.
#[test]
fn auditA24H_1_no_honest_ask_is_above_the_bound() {
    let mut seed = 7u64;
    let mut rnd = |m: i128| -> i128 {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((seed >> 20) as i128).rem_euclid(m.max(1))
    };
    let w = |n: i128, x: i128, sc: i128| n * x / sc;
    let base = world().tpl().leg(SC, P10);
    let (mut near, mut nets) = (0f64, 0f64);
    for i in 0..400_000 {
        let sc: i128 = [1, 1_000, 100_000_000, 1_000_000_000][rnd(4) as usize];
        let lim: i128 = [1, 199, 200, 1_000_000_007, 100_000_000_000_000][rnd(5) as usize] + rnd(3);
        let fee_on = i % 2 == 1 && lim >= 200 && lim <= 100_000_000_000_000;
        // (The match's bound of a leg, an eighth of it with a fee.)
        let most = ((kpf_protocol::cross::MARGIN_MAX as i128 / lim - 1) / if fee_on { 8 } else { 1 }).max(0) * sc + sc - 1;
        let n = (if rnd(2) == 0 { most } else { rnd(most) }).clamp(1, 2_000_000_000 * 6);
        let price = |z: i128| [1, lim, 1 + z % lim][(z % 3) as usize];
        let (e1, e2) = (price(rnd(1 << 40)), price(rnd(1 << 40)));
        let leg = kpf_protocol::cross::XLeg { scale: sc as i64, price_max: lim as i64, size: n as i64, entry: e1 as i64, ..base };
        let gain = (w(n, e2, sc) - w(n, e1, sc)).abs();
        let day = if fee_on { w(n, lim / 200, sc) } else { 0 };
        let fee = |d: i128| (d * 1_000_000 + 999) / 1_000;
        let ask = gain + fee(day);
        let cap = ask_most(&[leg], fee_on) as i128;
        assert!(ask <= cap, "a close asks {ask} of {cap}: {leg:?}");
        near = near.max(ask as f64 / cap.max(1) as f64);
        // A net of two such legs: the entries' difference, one leg's fee to the other's clock, both from there.
        let net = gain + fee(day) + (2 * day * 1_000_000) / 1_000;
        let cap = ask_most(&[leg, leg], fee_on) as i128;
        assert!(net <= cap, "a net asks {net} of {cap}: {leg:?}");
        nets = nets.max(net as f64 / cap.max(1) as f64);
    }
    println!("the most a close asks of its bound {near:.4}, a net {nets:.4}");
}

/// The walk of review A24F with liars: any key closes any side of its own behind a reserve by a statement nobody disputes,
/// asking anything. Every note is applied, no honest ask is cut, every count is what the walk counts itself, and every
/// position and note ends.
#[test]
fn auditA24H_walk_with_liars() {
    let seeds: u64 = std::env::var("A24H_SEEDS").ok().and_then(|v| v.parse().ok()).unwrap_or(10);
    let acts: usize = std::env::var("A24H_ACTS").ok().and_then(|v| v.parse().ok()).unwrap_or(120);
    let mut all: BTreeMap<&'static str, usize> = BTreeMap::new();
    for s in 0..seeds {
        let mut k = Walk::new(0xA24B_0000 + s, [900 * KAS, 600 * KAS, 400 * KAS], s % 2 == 1);
        for _ in 0..acts {
            match k.rnd(12) {
                0 if !k.pos.is_empty() => {
                    k.now += 5_000;
                    let i = k.rnd(k.pos.len() as i64) as usize;
                    let ns = [SIDE_A, SIDE_B][k.rnd(2) as usize];
                    let ns = if k.pos[i].s.behind(ns) { ns } else { 3 - ns };
                    let ask = [i64::MAX, i64::MAX / 2, ASKS_MAX, 1 + k.rnd(1 << 30) * KAS, k.rnd(500 * KAS)][k.rnd(5) as usize];
                    k.lie(i, ns, ask);
                    k.check("a lie");
                }
                1 if k.ex.count() > 0 => {
                    k.now += 5_000;
                    let i = k.rnd(k.ex.count() as i64) as usize;
                    k.opt_lie(i, i64::MAX);
                    k.check("an option's lie");
                }
                2 | 3 => {
                    // The liar's key writes its claim off, so that the reserve goes on.
                    if let Some(i) = k.claims.iter().position(|c| c.s.asked > 60 * KAS && c.s.payee == NONE) {
                        k.claim(i, true);
                        k.check("a claim ended by its key");
                    }
                }
                _ => k.step2(),
            }
        }
        // Every position and every note ends, whatever was asked.
        for _ in 0..600 {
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
    assert!(all["a lie"] >= 40 && all["an honest ask of a called reserve"] >= 10);
}
