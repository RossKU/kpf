// ---------------------------------------------------------------- the risk number and the search, by a model of its own

use kpf_protocol::tx::Arg;

/// `n p / sc`, rounded down.
fn wo(n: i128, sc: i64, p: i128) -> i128 {
    n * p / sc as i128
}
fn up_bps(w: i128, r: i128) -> i128 {
    (w * r + 9_999) / 10_000
}

/// The position at a statement's prices, counted from docs/DESIGN-OPTIONS.md 2.6 in 128 bits.
struct Mine<'a> {
    on: &'a OptionBilateral,
    px: &'a [i64],
    t0: i64,
}
impl Mine<'_> {
    fn alive(&self, k: usize) -> bool {
        !self.on.legs[k].is_option() || self.t0 < self.on.legs[k].day
    }
    fn line(&self, l: &Leg) -> i128 {
        let x = &self.on.x;
        let life = x.dispute_period.max(1_800) + x.t.late_daa + x.dispute_period;
        if self.t0 + life < l.day { l.line as i128 } else { 0 }
    }
    /// What the `n` units of leg k gain `side` from its price to `p`; and what its line leaves out of what `side` holds.
    fn gains(&self, k: usize, n: i128, side: i64, p: i128) -> (i128, i128) {
        let l = &self.on.legs[k];
        let a = wo(n, l.scale, self.px[k] as i128);
        let to = wo(n, l.scale, p);
        if !l.is_option() {
            let long = (l.dir == 1) == (side == 1);
            return (if long { to - a } else { a - to }, 0);
        }
        let (code, strike) = (l.dir % 8, wo(n, l.scale, (l.dir / 8) as i128));
        let v = |w: i128| if code <= 4 { w - strike } else { strike - w };
        let holder = if code % 2 == 1 { 1 } else { 2 };
        if side == holder {
            let ln = self.line(l);
            (ln * (v(to) - v(a)), v(a).max(0) - ln * v(a))
        } else {
            (v(a).max(0) - v(to).max(0), 0)
        }
    }
    /// R's sum over the groups and the lines' part, at the rate `r`, leg `cut` with fewer units.
    fn risk(&self, side: i64, r: i64, cut: Option<(usize, i128)>) -> (i128, i128) {
        let l = &self.on.legs;
        let (mut sum, mut lines, mut i) = (0, 0, 0);
        while i < l.len() {
            let mut j = i;
            let mut loss = [0i128; 2];
            while j < l.len() && (l[j].market, l[j].committee) == (l[i].market, l[i].committee) {
                if self.alive(j) {
                    let n = l[j].size as i128 - cut.map_or(0, |(k, u)| if k == j { u } else { 0 });
                    let a = self.px[j] as i128;
                    for (z, p) in [(0, a * (10_000 - r) as i128 / 10_000), (1, up_bps(a, 10_000 + r as i128))] {
                        let (g, e) = self.gains(j, n, side, p);
                        loss[z] += 1 - g;
                        if z == 0 {
                            lines += e;
                        }
                    }
                }
                j += 1;
            }
            sum += loss[0].max(loss[1]).max(0);
            i = j;
        }
        (sum, lines)
    }
    /// A's gain since the legs' entries.
    fn gain(&self) -> i128 {
        self.on.legs.iter().zip(self.px).map(|(l, p)| {
            let w = |p: i64| wo(l.size as i128, l.scale, p as i128);
            if !l.is_option() {
                return if l.dir == 1 { w(*p) - w(l.entry) } else { w(l.entry) - w(*p) };
            }
            let v = |p: i64| (if l.dir % 8 <= 4 { w(p) - w(l.dir / 8) } else { w(l.dir / 8) - w(p) }).max(0);
            (v(*p) - v(l.entry)) * if l.dir % 2 == 1 { 1 } else { -1 }
        }).sum()
    }
    fn raw(&self, side: i64) -> i128 {
        let a = self.on.x.a_margin as i128 + self.gain();
        if side == 1 { a } else { self.pot() - a }
    }
    fn pot(&self) -> i128 {
        self.on.x.a_margin as i128 + self.on.x.b_margin as i128
    }
    fn line_of(&self, side: i64, r: i64, cut: Option<(usize, i128)>) -> i128 {
        let (sum, e) = self.risk(side, r, cut);
        sum + (e - (self.raw(side) - self.pot()).max(0)).max(0)
    }
    fn written(&self, side: i64) -> i128 {
        self.on.legs.iter().enumerate().filter(|(k, l)| l.is_option() && self.alive(*k) && (l.dir % 2 == 1) == (side == 2)).map(|(_, l)| up_bps(wo(l.size as i128, l.scale, (l.dir / 8 + if l.dir % 8 <= 4 { l.premium } else { 0 }) as i128), self.on.x.t.mmr_bps as i128)).sum()
    }
    /// The greater of the two notionals: the futures and what each side wrote, unended.
    fn notional(&self) -> i128 {
        [1i64, 2].iter().map(|s| self.on.legs.iter().enumerate().filter(|(k, l)| self.alive(*k) && (!l.is_option() || (l.dir % 2 == 1) == (*s == 2))).map(|(k, l)| wo(l.size as i128, l.scale, self.px[k] as i128)).sum::<i128>()).max().unwrap()
    }
    /// What a cut of `c` units of leg k asks the side to be due: its line after it and the fee.
    fn asks(&self, side: i64, k: usize, c: i128) -> i128 {
        let t = &self.on.x.t;
        let liq = t.liq_fee_bps as i128;
        let fee = (wo(c, self.on.legs[k].scale, self.px[k] as i128) * liq / 10_000).max(1_960_000).min(self.notional() * liq / 10_000);
        self.line_of(side, t.mmr_bps + t.g_bps, Some((k, c))) + fee
    }
    /// The least any cut asks, every cut tried.
    fn least(&self, side: i64) -> Option<i128> {
        (0..self.on.legs.len()).filter(|k| self.alive(*k)).flat_map(|k| (1..self.on.legs[k].size as i128).map(move |c| (k, c))).map(|(k, c)| self.asks(side, k, c)).min()
    }
    fn due(&self, side: i64) -> i128 {
        self.raw(side).clamp(0, self.pot())
    }
    fn head(&self, side: i64, cut: Option<(usize, i128)>, found: i64) -> RiskHead {
        let t = &self.on.x.t;
        let (q, n) = ((t.mmr_bps - t.g_bps).max(0), t.mmr_bps + t.g_bps);
        let z = |x: i128| i64::try_from(x).expect("within 64 bits");
        let at = |s: i64, r: i64| z(self.line_of(s, r, None));
        let (csu, csv, cou) = match cut {
            None => (0, 0, 0),
            Some((k, u)) if self.on.legs.len() > 1 || self.alive(k) => (z(self.line_of(side, n, Some((k, u)))), z(self.line_of(side, n, Some((k, u - 1)))), z(self.line_of(3 - side, n, Some((k, u))))),
            Some(_) => (at(side, n), at(side, n), at(3 - side, n)),
        };
        let mut h = RiskHead { lsq: at(side, q), lsn: at(side, n), loq: at(3 - side, q), lon: at(3 - side, n), ws: z(self.written(side)), csu, csv, cou, found, fine: 1 };
        if self.on.legs.len() > 1 && cut.is_none() {
            // (The companion of several legs writes the uncut lines there; the ends read them of a cut alone.)
            (h.csu, h.csv, h.cou) = (h.lsn, h.lsn, h.lon);
        }
        h
    }
}

fn name_of(on: &OptionBilateral, part: &str) -> String {
    format!("KpfBiRiskOption{}{part}", if on.legs.len() > 1 { "Legs" } else { "" })
}
fn with_proof(mut args: Vec<Arg>, proof: &[u8]) -> Vec<Arg> {
    *args.last_mut().unwrap() = Arg::V(silverscript_abi::ArtifactValue::Bytes(proof.to_vec()));
    args
}

/// A position of `n` legs in up to three markets, the sizes small enough that every cut is tried.
fn drawn_legs(w: &W, z: &mut Dice, base: &OptionBilateral, n: usize) -> (OptionBilateral, Vec<i64>) {
    let ta = w.terms();
    let unit = z.of(&[2_000, 300_000, 10_000_000, KAS, 10 * KAS]);
    let sc = z.of(&[1i64, 3, 1_000]);
    let px: Vec<i64> = (0..3).map(|_| unit / 2 + z.d(unit) + 1).collect();
    let mut legs = vec![];
    let mut prices = vec![];
    for _ in 0..n {
        let m = z.d(3) as usize;
        let mut market = ta.market;
        market[0] ^= m as u8;
        let most = z.of(&[3, 30, 60]);
        let size = 1 + z.d(most);
        let p = |z: &mut Dice| (px[m] * (60 + z.d(80)) / 100).max(1);
        // (A price of a scale of many units: the units are of the scale's size.)
        let size = if sc > 3 { size * 20 + z.d(20) } else { size };
        let near = z.d(4) == 0;
        let l = if z.d(3) == 0 {
            let e = p(z);
            Leg::futures(market, ta.committee, sc, size, z.d(2) == 0, e)
        } else {
            let day = if z.d(5) == 0 { T0 - 100 } else if near { T0 + 2_000 } else { T0 + 20_000 };
            let (k, x) = (if z.d(5) == 0 { px[m] } else { p(z) }, 1 + z.d(px[m] / 5 + 1));
            let mut l = Leg::option(market, ta.committee, sc, size, z.d(2) == 0, z.d(2) == 0, k, day, x);
            l.line = z.d(2);
            if z.d(3) == 0 {
                l.entry = p(z);
            }
            l
        };
        prices.push(if l.ended(T0) { px[m] * 11 / 10 } else { px[m] });
        legs.push(l.with_limit(ta.price_max));
    }
    let mut on = OptionBilateral { legs, ..base.clone() };
    on.x.count = n as i64;
    (on, prices)
}

/// The companions' numbers are the model's here, of one to five legs in three markets, to the sompi: each taken, and each a
/// sompi off refused. The search: where the least any cut asks is `d` sompi above or below what the side is due, some cut
/// restores or none; the part that tries the cuts finds the same as every cut tried here, a proof is only ever taken of
/// what is so, and where neither proof is there the part that tries them all answers.
#[test]
fn auditA24J_the_companions_against_a_model_of_their_own() {
    let rounds: usize = std::env::var("A24J_ROUNDS").ok().and_then(|v| v.parse().ok()).unwrap_or(260);
    let w = world();
    let base = optioned(&w, CALL, 10 * KAS, KAS / 2, 10 * SC, &w.q, 520_000_000, &w.p, 10 * KAS, 0).s;
    let mut z = Dice(0xA24_9001);
    let (mut heads, mut cuts, mut tried, mut proved, mut unproved, mut lies, mut missed) = (0, 0, 0, 0, [0usize; 2], 0, vec![]);
    for round in 0..rounds {
        let n = 1 + round % 5;
        let (mut on, px) = drawn_legs(&w, &mut z, &base, n);
        let side = 1 + z.d(2);
        let (ma, mb) = (1i64 << z.d(40), 1i64 << z.d(40));
        (on.x.a_margin, on.x.b_margin) = (z.d(ma), z.d(mb));
        let args = |on: &OptionBilateral, kind: i64, said: &[u8], h: &RiskHead| ob::risk_args(on, kind, T0, said, h);
        // Plain.
        let rows = on.trace(&px, T0, 0, (0, 0), None);
        let m = Mine { on: &on, px: &px, t0: T0 };
        assert_eq!(rows.last().unwrap().gain as i128, m.gain(), "round {round}: the gain");
        assert_eq!(rows.last().unwrap().wa.max(rows.last().unwrap().wb) as i128, m.notional(), "round {round}: the notional");
        let said = PosWithdraw { side, amount: 0, rows, skip: 0, leave: None }.said();
        let h = m.head(side, None, 0);
        assert!(companion_takes(&name_of(&on, "Plain"), &with_proof(args(&on, KIND_WITHDRAW, &said, &h), &[])), "round {round}: the numbers of a plain one: {h:?} {on:?} {px:?}");
        let off = z.of(&[1i64, -1]);
        for q in 0..5 {
            let mut g = h;
            *[&mut g.lsq, &mut g.lsn, &mut g.loq, &mut g.lon, &mut g.ws][q] += off;
            assert!(!companion_takes(&name_of(&on, "Plain"), &with_proof(args(&on, KIND_WITHDRAW, &said, &g), &[])), "round {round}: number {q} a sompi off");
        }
        heads += 1;
        // A cut.
        let k = z.d(n as i64) as usize;
        if on.legs[k].size > 1 {
            let u = 1 + z.d(on.legs[k].size - 1);
            let rows = on.trace(&px, T0, 0, (k as i64 + 1, u), None);
            let said = PosWithdraw::of_cut(side, 0, rows, k as i64 + 1, on.legs[k].scale, u).said();
            let h = m.head(side, Some((k, u as i128)), 0);
            assert!(companion_takes(&name_of(&on, "Cut"), &with_proof(args(&on, KIND_WITHDRAW, &said, &h), &[])), "round {round}: the numbers of a cut: {h:?}");
            for q in 0..3 {
                let mut g = h;
                *[&mut g.csu, &mut g.csv, &mut g.cou][q] += off;
                assert!(!companion_takes(&name_of(&on, "Cut"), &with_proof(args(&on, KIND_WITHDRAW, &said, &g), &[])), "round {round}: a cut's number {q} a sompi off");
            }
            cuts += 1;
        }
        // The search, the side due `d` above the least any cut asks.
        // (Of a pot that holds whatever the side is due.)
        (on.x.a_margin, on.x.b_margin) = (1 << 60, 1 << 60);
        let Some(least) = (Mine { on: &on, px: &px, t0: T0 }).least(side) else { continue };
        let won = (Mine { on: &on, px: &px, t0: T0 }).gain();
        for d in [-(1i128 << 40), -1_000, -40, -20, -2, -1, 0, 1, 2, 1_000, 1 << 40] {
            let mut on = on.clone();
            let due = least + d;
            if due < 0 {
                continue;
            }
            let mine = due - if side == 1 { won } else { -won };
            // (The other side's margin so that the pot holds what the side is due.)
            let other = (due - mine).max(0) + z.d(KAS) as i128;
            let (a, b) = if side == 1 { (mine, other) } else { (other, mine) };
            if a.abs() > I || b.abs() > I {
                continue;
            }
            (on.x.a_margin, on.x.b_margin) = (a as i64, b as i64);
            let m = Mine { on: &on, px: &px, t0: T0 };
            assert_eq!(m.due(side), due);
            let is = m.least(side).unwrap() <= due;
            assert_eq!(is, d >= 0);
            let rows = on.trace(&px, T0, 0, (0, 0), None);
            let said = PosWithdraw { side, amount: 0, rows, skip: 0, leave: None }.said();
            let (yes, no) = (m.head(side, None, 1), m.head(side, None, 0));
            let (tr, fa) = if is { (&yes, &no) } else { (&no, &yes) };
            let all = |h: &RiskHead| companion_takes(&name_of(&on, "All"), &with_proof(args(&on, KIND_LIQUIDATE, &said, h), &[]));
            tried += 1;
            if !all(tr) {
                assert!(is && all(fa), "round {round}, {d}: the part that tries every cut fails");
                missed.push((round, d));
                continue;
            }
            assert!(!all(fa));
            let shown = |h: &RiskHead, p: &[u8]| companion_takes(&name_of(&on, "Search"), &with_proof(args(&on, KIND_LIQUIDATE, &said, h), p));
            match os::search_proof(&on, KIND_LIQUIDATE, T0, &said) {
                Some(p) => {
                    assert!(shown(tr, &p), "round {round}, {d}: the builders' proof");
                    assert!(!shown(fa, &p));
                    proved += 1;
                }
                None => unproved[is as usize] += 1,
            }
            // Proofs of what is not so.
            for _ in 0..6 {
                let p: Vec<i64> = if is {
                    (0..4 * n).map(|_| z.of(&[0, 1 << 30, 1 << 29, 1, (1 << 30) - 1, z.0 as i64 & ((1 << 30) - 1)])).collect()
                } else if n == 1 {
                    vec![z.d(5), z.d(4) - 1, 0, 0]
                } else {
                    vec![z.d(n as i64), z.d(7), z.d(4) - 1, 0]
                };
                let p: Vec<u8> = p.iter().flat_map(|v| kpf_protocol::state::sm8(*v)).collect();
                assert!(!shown(fa, &p), "round {round}, {d}: a false proof is taken");
                lies += 1;
            }
        }
    }
    println!("{heads} heads and {cuts} cuts to the sompi; {tried} searches, {proved} proved, not proved {unproved:?} (none restores, one does), {lies} false proofs refused; a restoring cut the script does not find: {missed:?}");
    assert!(proved > 500 && lies > 3_000);
}

/// The dearest answer: a whole liquidation of five legs within a sompi of a step, which no proof shows, answered beside the
/// part that tries every cut. What it weighs.
#[test]
fn auditA24J_a_whole_of_five_legs_that_no_proof_shows() {
    let w = world();
    let base = optioned(&w, CALL, 10 * KAS, KAS / 2, 10 * SC, &w.q, 520_000_000, &w.p, 10 * KAS, 0).s;
    let mut z = Dice(0xA24_9002);
    let mut done = 0;
    for _ in 0..4_000 {
        let (mut on, px) = drawn_legs(&w, &mut z, &base, 5);
        let side = 1 + z.d(2);
        let m = Mine { on: &on, px: &px, t0: T0 };
        let Some(least) = m.least(side) else { continue };
        let mine = least - 1 - if side == 1 { m.gain() } else { -m.gain() };
        let other = (least - 1 - mine).max(0) + 3 * KAS as i128;
        if mine < 0 || mine > I || other > I || m.notional() * 50 / 10_000 <= 1_960_000 {
            continue;
        }
        (on.x.a_margin, on.x.b_margin) = if side == 1 { (mine as i64, other as i64) } else { (other as i64, mine as i64) };
        if on.pot() < 20_000_000 {
            continue;
        }
        let m = Mine { on: &on, px: &px, t0: T0 };
        let t = &on.x.t;
        if m.due(side) >= m.line_of(side, t.mmr_bps - t.g_bps, None) {
            continue;
        }
        let rows = on.trace(&px, T0, 0, (0, 0), None);
        let mut tk = PosWithdraw { side, amount: 0, rows, skip: 0, leave: None };
        let stater = if side == 1 { &w.p } else { &w.q };
        let key = on.key_of(3 - side).unwrap();
        tk.amount = (m.notional() * 50 / 10_000).min(m.due(side)) as i64;
        if os::search_proof(&on.bound_by(KIND_LIQUIDATE, side, T0, &key), KIND_LIQUIDATE, T0, &tk.said()).is_some() {
            continue;
        }
        let live = OLive { s: on.clone(), value: on.pot() as u64, id: Some(Hash::from_bytes(OID)), op: op(w.k()), daa: LANDED };
        let Ok(s) = on.liquidate(side, &px, T0, live.value as i64) else { continue };
        let q = stated_and_disputed(&w, &live, &s.st, &s.tk.said(), stater, 0, "five legs");
        let bound = on.bound_by(KIND_LIQUIDATE, side, T0, &key);
        end_answered(&w, &q, &bound, &s.tk, true, "five legs");
        done += 1;
        if done == 6 {
            break;
        }
    }
    let sizes = w.sizes.borrow();
    println!("{done} answered; the last one's (size, compute, storage): {:?}", sizes.get("five legs: point 0 RIGHT"));
    assert!(done > 0);
}

/// A24J-4: a leg of more units than an order holds (matches made one by `KpfBiNet`), beside an option. A corner of the search
/// passes 64 bits. The part that tries every cut fails on it; the part a proof is shown to does not, but the builders count
/// every corner before either, and so state no whole liquidation and answer none.
#[test]
fn auditA24J_4_a_leg_past_two_to_the_31_units_is_not_liquidated_by_the_tool() {
    let w = world();
    let t = w.terms();
    for units in [2_000_000_000i64, 6_000_000_000] {
        // P is long the futures at 10 and wrote the call: at 8.5 its margin is gone and no step restores it.
        let mut on = covered_call(&w, 10 * KAS).s;
        on.legs[0].size = units;
        let p = 850_000_000;
        let px = [p, p];
        let gain = (Mine { on: &on, px: &px, t0: T0 }).gain() as i64;
        on.x.a_margin = KAS / 100 - gain;
        on.x.b_margin = 30 * KAS;
        let m = Mine { on: &on, px: &px, t0: T0 };
        assert!(m.due(1) == KAS as i128 / 100 && m.line_of(1, 450, None) > m.due(1), "below its line");
        let rows = on.trace(&px, T0, 0, (0, 0), None);
        let said = PosWithdraw { side: 1, amount: 0, rows, skip: 0, leave: None }.said();
        let args = ob::risk_args(&on, KIND_LIQUIDATE, T0, &said, &m.head(1, None, 0));
        assert!(companion_takes("KpfBiRiskOptionLegsSearch", &with_proof(args.clone(), &[0; 64])), "{units}: that no cut restores is shown, by weights of nothing");
        assert!(!companion_takes("KpfBiRiskOptionLegsSearch", &with_proof(ob::risk_args(&on, KIND_LIQUIDATE, T0, &said, &m.head(1, None, 1)), &[0; 64])));
        let all = companion_takes("KpfBiRiskOptionLegsAll", &with_proof(args, &[]));
        let whole = on.liq_or_step(1, &px, T0, on.pot());
        println!("{units} units: tried by the script {all}, the builders {:?}", whole.as_ref().map(|s| s.is_some()).map_err(|e| e.to_string()));
        assert_eq!((all, whole.is_ok_and(|s| s.is_some())), if units <= 2_000_000_000 { (true, true) } else { (false, false) });
    }
    // `t` bounds a leg far above it.
    assert!(6_000_000_000 / SC <= kpf_protocol::cross::MARGIN_MAX / t.price_max - 1);
}
