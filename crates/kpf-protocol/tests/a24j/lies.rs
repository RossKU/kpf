// ---------------------------------------------------------------- one owner on both sides lies in every field in turn

use kpf_protocol::thin::Outs;

const I: i128 = i64::MAX as i128;
/// The number, where 64 bits hold it: the engine fails on any other.
fn fit(x: i128) -> Option<i128> {
    (x.abs() <= I).then_some(x)
}
fn i9(v: i64) -> Vec<u8> {
    [&[8u8][..], &kpf_protocol::state::sm8(v)].concat()
}
fn p33(h: &[u8]) -> Vec<u8> {
    [&[0x20u8][..], h].concat()
}
/// The 8 bytes at `at` as a script's number: sign and magnitude, little-endian.
fn num(b: &[u8], at: usize) -> i128 {
    let v = u64::from_le_bytes(b[at..at + 8].try_into().unwrap());
    let m = (v & (u64::MAX >> 1)) as i128;
    if v >> 63 == 1 { -m } else { m }
}
fn put(b: &mut [u8], at: usize, v: i64) {
    b[at..at + 8].copy_from_slice(&kpf_protocol::state::sm8(v));
}

/// A position of options whose root may be any 32 bytes: what the chain holds of it. `legs` where a reader could open it.
#[derive(Clone)]
struct Raw {
    terms: Vec<u8>,
    base: i64,
    root: [u8; 32],
    mv: Vec<u8>,
    legs: Option<Vec<Leg>>,
    /// The fields as the builders hold them, to draw a transaction with.
    s: OptionBilateral,
    value: u64,
    op: TransactionOutpoint,
    daa: u64,
}

impl Raw {
    fn of(p: &OLive<OptionBilateral>) -> Raw {
        let f = p.s.form();
        Raw { terms: f[..90].to_vec(), base: p.s.base, root: f[90..].try_into().unwrap(), mv: p.s.moving(), legs: Some(p.s.legs.clone()), s: p.s.clone(), value: p.value, op: p.op, daa: p.daa }
    }
    fn state(&self) -> [u8; 32] {
        state_of(&self.terms, self.base as i128, &self.root, &self.mv).unwrap()
    }
    fn margins(&self) -> [i128; 2] {
        [num(&self.mv, 67), num(&self.mv, 76)]
    }
    /// The builders' position with these numbers (its legs, and so its hash, may be another's: put right after).
    fn drawn(&self) -> OLive<OptionBilateral> {
        let g = |at: usize| num(&self.mv, at) as i64;
        let mut s = self.s.clone();
        s.base = self.base;
        (s.x.a_margin, s.x.b_margin, s.x.cooldown) = (g(67), g(76), g(85));
        (s.x.a_counter_margin, s.x.b_counter_margin) = (g(121), g(130));
        (s.x.count, s.x.a_cooldown, s.x.b_cooldown) = (g(157), g(166), g(175));
        if let Some(l) = &self.legs {
            s.legs = l.clone();
        }
        OLive { s, value: self.value, id: Some(Hash::from_bytes(OID)), op: self.op, daa: self.daa }
    }
}
fn state_of(terms: &[u8], base: i128, root: &[u8], mv: &[u8]) -> Option<[u8; 32]> {
    let fixed = blake2b(&[&i9(38)[..], &i9(base as i64), terms, &p33(root)].concat());
    Some(blake2b(&[&p33(&fixed)[..], mv].concat()))
}

/// `ceil(v mk / nk)` as the scripts scale, of numbers that may be anything 64 bits hold.
fn scaled(v: i128, mk: i128, nk: i128) -> Option<i128> {
    fit(fit((v / nk) * mk)? + fit(fit(fit((v % nk) * mk)? + nk)? - 1)? / nk)
}

/// What `KpfBiStateOption` does with a statement by a side's own key, from its text: the outputs it asks (`paid` is what the
/// last entry of a part or a step says, `ends` the whole outputs of an end), its bond, and the position after. `None`: refused.
struct Taken {
    outs: Vec<u8>,
    bond: i64,
    bound: [u8; 32],
    after: Option<(Vec<u8>, i128, [u8; 32])>,
}
#[allow(clippy::too_many_arguments)]
fn option_state_by_text(r: &Raw, kind: i64, t0: i64, said: &[u8], stater: &[u8; 32], paid: Option<i64>, ends: &[u8]) -> Option<Taken> {
    let req = |b: bool| b.then_some(());
    let mv = &r.mv;
    let m = |at: usize| num(mv, at);
    let held = r.value as i128;
    req((2..=4).contains(&kind) && r.base >= 0 && t0 >= 0 && t0 % 100 == 0)?;
    req(said.len() >= 116 && (said.len() - 116) % 112 == 0 && said.len() <= 788)?;
    req(said[24] == 0x20 && said[57] == 0x20 && said[90] == 8 && said[99] == 8)?;
    let (side, amount, skip, sc, kc, u) = (num(said, 0), num(said, 8), num(said, 16), num(said, 91), num(said, 100), num(said, 108));
    req(side == 1 || side == 2)?;
    req((0..=1).contains(&skip))?;
    let who = if kind == 3 { 3 - side } else { side } as usize;
    req(&mv[33 * who - 32..33 * who] == stater)?;
    let time = 166 + 9 * (who - 1);
    req(t0 as i128 >= m(time))?;
    let whole = kind == 4 || (kind == 3 && u == 0);
    // The bond.
    let mut lesser = m(67).min(m(76)).max(m(130 - 9 * (who - 1))).max(r.base as i128);
    lesser = fit(2 * lesser)?;
    let bond = (lesser / 10_000 * m(112) + lesser % 10_000 * m(112) / 10_000).max(20_000_000);
    let (late, dp) = (m(94), m(103));
    let mut bound = mv.clone();
    put(&mut bound, time, (t0 as i128 + 2 * (late + 2 * dp) + 1) as i64);
    let bound_h = state_of(&r.terms, r.base as i128, &r.root, &bound)?;
    if whole {
        req(skip != 0 || u == 0)?;
        req(ends.len() >= 41 && ends.len() <= 164 && ends.len() % 41 == 0)?;
        let mut sum = 0;
        for e in ends.chunks(41) {
            req(e[0] == 1 && num(e, 33) >= 10_000_000)?;
            sum = fit(sum + num(e, 33))?;
        }
        req(sum <= held)?;
        return Some(Taken { outs: ends.to_vec(), bond: bond as i64, bound: bound_h, after: None });
    }
    req(said.len() >= 228 && skip == 0)?;
    let step = (kind == 3) as i128;
    let row = &said[said.len() - 112..];
    let mut mg = [fit(m(67) + num(row, 8))?, fit(m(76) - num(row, 8))?];
    let (me, ot) = (side as usize - 1, 2 - side as usize);
    mg[me] = fit(mg[me] - amount)?;
    req(mg[0] >= 0 && mg[1] >= 0)?;
    let first = amount != 0 && step == 0;
    let (mut ca, mut cb, mut bs) = (m(121), m(130), r.base as i128);
    let fp = paid.unwrap_or(0) as i128;
    let f = fit(fp - step * amount)?;
    if u == 0 {
        req(paid.is_none())?;
    } else {
        req(kc >= 1 && 116 + 112 * kc <= said.len() as i128 && sc != 0 && 1_000_000_000 / sc > 0 && u > 0)?;
        let x = num(said, (4 + 112 * kc) as usize);
        let w = fit(fit(fit((u / sc) * x)? + fit((u % sc) * (x / sc))?)? + fit((u % sc) * (x % sc))? / sc)?;
        let n = num(row, 16).max(num(row, 24));
        req(n > 0 && w <= n)?;
        // (The script computes both sides of the least of a part, of a step too: A24J-5.)
        let least = fit(w * 10_000)? >= fit(n * num(&r.terms, 19))?;
        req(step == 1 || (least && w >= 20_000_000))?;
        let k = n / (1 << 31) + 1;
        let nk = n / k;
        let mk = (fit(n - w + k - 1)? / k).min(nk);
        ca = scaled(ca, mk, nk)?;
        cb = scaled(cb, mk, nk)?;
        bs = scaled(bs, mk, nk)?;
        let most = (mg[ot] - scaled(mg[ot], mk, nk)?).min(mg[0] + mg[1] - 20_000_000);
        if paid.is_some() {
            req(f >= 0 && f <= most)?;
        }
    }
    mg[ot] = fit(mg[ot] - f)?;
    let mut aft = bound.clone();
    if step == 1 {
        let t7 = t0 as i128 + late + dp + 1;
        aft = mv.clone();
        put(&mut aft, time, (t7 + 1 - t7 % 2) as i64);
    }
    for (at, v) in [(67, mg[0]), (76, mg[1]), (121, ca), (130, cb)] {
        put(&mut aft, at, v as i64);
    }
    let on = fit(held - amount - f)?;
    let root: [u8; 32] = row[80..112].try_into().unwrap();
    let mut outs = [&[0u8][..], &state_of(&r.terms, bs, &root, &aft)?, &kpf_protocol::state::sm8(on as i64)].concat();
    if first {
        outs.extend([&[1u8][..], stater, &kpf_protocol::state::sm8(amount as i64)].concat());
    }
    if paid.is_some() {
        outs.extend([&[1u8][..], &mv[67 - 33 * side as usize..99 - 33 * side as usize], &kpf_protocol::state::sm8(fp as i64)].concat());
    }
    let mut sum = 0;
    for e in outs.chunks(41) {
        req(num(e, 33) >= 10_000_000)?;
        sum = fit(sum + num(e, 33))?;
    }
    req(on >= 20_000_000 && sum <= held)?;
    // (A payment there is only where the script finds one: the text's `nl`.)
    Some(Taken { outs, bond: bond as i64, bound: bound_h, after: Some((aft, bs, root)) })
}

/// The statement drawn as a transaction on the raw position.
fn drawn(w: &W, r: &Raw, kind: i64, t0: i64, said: &[u8], stater: [u8; 32], outs: &[u8], bound: [u8; 32], bond: i64) -> Option<(OBuilt, Statement)> {
    let outs = Outs::read(outs)?;
    let st = Statement { position: bound, dispute_period: num(&r.mv, 103) as i64, max_delay: num(&r.mv, 94) as i64, kind, t0, arg: blake2b(said), outs, bond, stater_key: stater, held: r.value as i64 };
    let p = r.drawn();
    let f = w.coin(t0 as u64);
    let b = ob::option_state(&w.lib, &p, &w.script("KpfBiStateOption"), &st, said, w.payer(&f)).ok()?;
    let b = set_object(w, &b, 0, &r.state());
    Some((set_arg(&b, 1, 10, [&r.terms[..], &r.root].concat()), st))
}

fn runs(w: &W, b: &OBuilt) -> Option<OSigned> {
    let sg = b.sign(&w.keys).ok()?;
    kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok().then_some(sg)
}

struct Dice(u64);
impl Dice {
    fn d(&mut self, m: i64) -> i64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 24) as i64 & i64::MAX).rem_euclid(m.max(1))
    }
    fn of<T: Copy>(&mut self, v: &[T]) -> T {
        v[self.d(v.len() as i64) as usize]
    }
}

/// The word `v` told wrong: its neighbours, its opposite, its double, the ends of 64 bits, or some coins more or less.
fn wrong(z: &mut Dice, v: i64) -> i64 {
    match z.d(9) {
        0 => v.saturating_add(1),
        1 => v.saturating_sub(1),
        2 => -v,
        3 => v.saturating_mul(2),
        4 => 0,
        5 => z.of(&[i64::MAX, -i64::MAX, 1 << 62, 1 << 31]),
        6 => v.saturating_add(z.d(20 * KAS)),
        7 => v.saturating_sub(z.d(20 * KAS)),
        _ => z.d(60 * KAS),
    }
}

/// The market prices of the walk's legs at `t0`; an ended option's is its day's.
fn at_prices(legs: &[Leg], w: &W, px: [i64; 2], t0: i64) -> Vec<i64> {
    legs.iter().map(|l| if l.ended(t0) { day_px(l) } else if l.market == w.market.id() { px[0] } else { px[1] }).collect()
}
fn day_px(l: &Leg) -> i64 {
    KAS * (6 + (l.day / 864_000 * 7 + l.market[0] as i64) % 11)
}

/// Positions of options and futures of two keys of one owner, 183 bytes. Each act is a true statement with one word told
/// wrong (or none), a merge or a drop; no statement is disputed. The script takes a lie where its text read here says so and
/// nowhere else. Whatever it takes, the coins of the one position alone move: what goes on and what is paid are what it held,
/// the margins keep the sum they had less what is paid, and nothing is written but the position and payments to keys.
#[test]
fn auditA24J_walk_of_lies_on_options() {
    let seeds: u64 = std::env::var("A24J_SEEDS").ok().and_then(|v| v.parse().ok()).unwrap_or(40);
    let w = world();
    let mut did: BTreeMap<String, usize> = BTreeMap::new();
    let mut bump = |k: &str| *did.entry(k.to_string()).or_insert(0) += 1;
    let mut below = 0;
    for s in 0..seeds {
        let mut z = Dice(0xA24_7000 + s);
        let mut now = LANDED as i64 + 2_000;
        let px = [KAS * (7 + z.d(8)), KAS * (7 + z.d(8))];
        // Two to four positions, joined where a merge takes them.
        let mut pool: Vec<Raw> = vec![];
        for _ in 0..2 + z.d(3) {
            let (h, wr) = if z.d(2) == 0 { (&w.p, &w.q) } else { (&w.q, &w.p) };
            let n = (1 + z.d(10)) * SC + z.d(SC);
            let p = if z.d(3) > 0 {
                let k = KAS * (7 + z.d(8));
                optioned(&w, z.of(&[CALL, PUT]), k, KAS * (1 + z.d(9)) / 10, n, h, n / SC * KAS + 2 * KAS, wr, n / SC * 3 * KAS + 30 * KAS, z.of(&[0, 1_000]))
            } else {
                let m = if z.d(3) == 0 { &w.other } else { &w.market };
                futures(&w, m, h, 30 * KAS, wr, 30 * KAS, n, KAS * (7 + z.d(8)), (z.d(3) * KAS, z.d(3) * KAS)).0
            };
            let mut p = p;
            p.s.x.count += 1_000;
            pool.push(Raw::of(&p));
        }
        let marked = |r: &Raw| r.base != 0 || r.legs.as_ref().is_none_or(|l| l.iter().any(|l| l.is_option()));
        for _ in 0..60 {
            now += 100 * (1 + z.d(70));
            // (A side's own time lets it state again: 2,601 DAA after its last.)
            let t0 = now / 100 * 100;
            if pool.is_empty() {
                break;
            }
            let i = z.d(pool.len() as i64) as usize;
            // A merge, of two whose legs are known; or a drop.
            if pool.len() > 1 && z.d(6) == 0 {
                let j = (i + 1) % pool.len();
                let (a, b) = (pool[i].clone(), pool[j].clone());
                if a.legs.is_none() || b.legs.is_none() || !(marked(&a) || marked(&b)) {
                    continue;
                }
                let (la, lb) = (a.drawn(), b.drawn());
                let c = w.coin(now as u64 + 40_000);
                if let Ok((bt, out)) = ob::option_merge_tx(&w.lib, &Merged { live: &la, marked: marked(&a) }, &Merged { live: &lb, marked: marked(&b) }, &w.script("KpfBiMergeOption"), By::Both, w.payer(&c)) {
                    let Some(sg) = runs(&w, &bt) else { bump("a merge refused by the script"); continue };
                    now += 40_000;
                    let one = Raw::of(&nth(&sg, 0, out, now as u64));
                    let t = (la.s.x.a_key != lb.s.x.a_key) as usize;
                    for k in 0..2 {
                        assert_eq!(one.margins()[k], a.margins()[k] + b.margins()[(k + t) % 2], "a merge sums the margins");
                    }
                    assert_eq!(one.value, a.value + b.value);
                    pool[i] = one;
                    pool.swap_remove(j);
                    bump("a merge");
                }
                continue;
            }
            let r = pool[i].clone();
            if !marked(&r) {
                continue;
            }
            if let Some(k) = r.legs.as_ref().and_then(|l| l.iter().position(|l| l.is_option() && l.line == 2)).filter(|_| z.d(3) == 0) {
                let l = r.legs.as_ref().unwrap()[k];
                let c = w.coin(now as u64);
                let n = note_of(&w, &l, l.entry);
                if let Ok((bt, out)) = ob::option_drop_tx(&w.lib, &r.drawn(), &w.script("KpfBiMergeOption"), k + 1, &n, w.payer(&c)) {
                    let sg = runs(&w, &bt).expect("the drop");
                    let one = Raw::of(&nth(&sg, 0, out, now as u64));
                    assert_eq!((one.margins(), one.value), (r.margins(), r.value), "a drop moves nothing");
                    pool[i] = one;
                    bump("a drop");
                }
                continue;
            }
            // A statement: true rows where the legs are known, else rows of anything.
            let kind = z.of(&[2, 2, 2, 3, 3, 4]);
            let side = 1 + z.d(2);
            let nl = r.legs.as_ref().map_or(1 + z.d(5) as usize, |l| l.len());
            let step = kind == 3 && z.d(4) > 0;
            let cut = step || (kind == 2 && z.d(2) == 0);
            let kc = 1 + z.d(nl as i64);
            let mut said = vec![0u8; 116 + 112 * nl];
            (said[24], said[57], said[90], said[99]) = (0x20, 0x20, 8, 8);
            put(&mut said, 0, side);
            if let Some(l) = &r.legs {
                let u = if cut { 1 + z.d(l[kc as usize - 1].size) } else { 0 };
                let rows = r.drawn().s.trace(&at_prices(l, &w, px, t0), t0, 0, (if cut { kc } else { 0 }, u), None);
                let tk = if cut { PosWithdraw::of_cut(side, 0, rows, kc, SC, u) } else { PosWithdraw { side, amount: 0, rows, skip: 0, leave: None } };
                said = tk.said();
            } else {
                for k in 0..nl {
                    for (at, v) in [(0, KAS * 10), (8, z.d(4 * KAS) - 2 * KAS), (16, 50 * KAS), (24, 60 * KAS)] {
                        put(&mut said, 116 + 112 * k + at, v);
                    }
                }
                if cut {
                    put(&mut said, 91, SC);
                    put(&mut said, 100, kc);
                    put(&mut said, 108, 1 + z.d(5 * SC));
                }
            }
            let mine = r.margins()[side as usize - 1] as i64;
            put(&mut said, 8, if step { 1_960_000 + z.d(KAS) } else { z.of(&[0, 10_000_000, mine / 3, mine]) });
            // The lie: one word of what is said, of its head or of a row; the chain after is a root of the liar's choosing.
            let mut what = "nothing wrong".to_string();
            let mut legs = None;
            match z.d(10) {
                0 => {}
                1..=3 => {
                    let at = z.of(&[0usize, 8, 8, 16, 91, 100, 108]);
                    let v = wrong(&mut z, num(&said, at) as i64);
                    put(&mut said, at, v);
                    what = format!("said {at}");
                }
                4..=7 => {
                    let k = if z.d(2) == 0 { nl - 1 } else { z.d(nl as i64) as usize };
                    let at = z.of(&[0usize, 8, 8, 16, 24, 32, 40]);
                    let v = wrong(&mut z, num(&said, 116 + 112 * k + at) as i64);
                    put(&mut said, 116 + 112 * k + at, v);
                    what = format!("row {at}");
                }
                _ => {
                    let at = said.len() - 32;
                    if z.d(3) == 0 {
                        let h = blake2b(&z.d(1 << 40).to_le_bytes());
                        said[at..].copy_from_slice(&h);
                        what = "the root, of nothing".into();
                    } else {
                        // Legs nobody entered: any size, side, entry, day, line and market.
                        let m = if z.d(2) == 0 { &w.market } else { &w.other };
                        let t = w.terms_of(m);
                        let v: Vec<Leg> = (0..1 + z.d(5)).map(|_| {
                            let n = z.of(&[1, SC, 9 * SC, 2_000_000_000]);
                            let e = z.of(&[1, 10 * KAS, t.price_max]);
                            if z.d(3) == 0 {
                                Leg::futures(t.market, t.committee, SC, n, z.d(2) == 0, e)
                            } else {
                                let mut l = Leg::option(t.market, t.committee, SC, n, z.d(2) == 0, z.d(2) == 0, KAS * (7 + z.d(8)), w.day() + (z.d(3) - 1) * DAY_DAA, KAS);
                                (l.line, l.entry) = (z.d(3), if z.d(2) == 0 { e } else { day_px(&l) });
                                l
                            }
                            .with_limit(t.price_max)
                        }).collect();
                        said[at..].copy_from_slice(&Raw::of(&OLive { s: OptionBilateral { legs: v.clone(), ..r.s.clone() }, value: 0, id: None, op: r.op, daa: 0 }).root);
                        legs = Some(v);
                        what = "the root, of legs nobody entered".into();
                    }
                }
            }
            let stater: [u8; 32] = {
                let k = if kind == 3 { 3 - side } else { side } as usize;
                r.mv[33 * k - 32..33 * k].try_into().unwrap()
            };
            // What the last entry says: the most the script takes, a sompi more, or none; an end pays anything.
            let whole = kind == 4 || (kind == 3 && num(&said, 108) == 0);
            let ends: Vec<u8> = (0..1 + z.d(4)).flat_map(|_| [&[1u8][..], &xk(z.of(&[&w.p, &w.q, &w.c])), &kpf_protocol::state::sm8(z.of(&[10_000_000, r.value as i64 / 3, r.value as i64 / 2, 9_999_999]))].concat()).collect();
            let try_at = |paid: Option<i64>| option_state_by_text(&r, kind, t0, &said, &stater, paid, &ends);
            let mut paid = None;
            if !whole && num(&said, 108) != 0 {
                // (The greatest payment taken, by halving.)
                let am = num(&said, 8) as i64;
                let (mut lo, mut hi) = (if kind == 3 { am.clamp(10_000_000, I as i64 / 4) } else { 10_000_000 }, 1i64 << 50);
                if try_at(Some(lo)).is_some() && z.d(4) > 0 {
                    while hi - lo > 1 {
                        let mid = lo + (hi - lo) / 2;
                        if try_at(Some(mid)).is_some() { lo = mid } else { hi = mid }
                    }
                    paid = Some(if z.d(5) == 0 { lo + 1 } else { lo });
                }
            }
            let t = try_at(paid);
            let engine = match &t {
                Some(t) => drawn(&w, &r, kind, t0, &said, stater, &t.outs, t.bound, t.bond).and_then(|(b, st)| Some((runs(&w, &b)?, st))),
                None => {
                    // Refused by the text: nothing the liar could write is tried but what the text would have asked with its
                    // last bound left out, so the outputs are those of the same words without the lie's refusal: skipped.
                    bump(&format!("refused: {what}"));
                    continue;
                }
            };
            let t = t.unwrap();
            let Some((sg, st)) = engine else { panic!("seed {s}: the text takes what the engine refuses: kind {kind}, {what}, {:?}", (num(&said, 0), num(&said, 8), num(&said, 91), num(&said, 100), num(&said, 108), paid)) };
            bump(&format!("taken, kind {kind}{}: {what}", if whole { " whole" } else { "" }));
            // Applied by anyone.
            now = t0 + 1_000;
            let obj = nth(&sg, 0, st, t0 as u64 + 10);
            let c = w.coin(now as u64);
            let sa = runs(&w, &tb::bilateral_apply(&w.lib, &obj, &w.script("KpfStmtApply"), w.payer(&c)).expect("the apply")).expect("applied");
            let of_reg = |tx: &kaspa_consensus_core::tx::Transaction| tx.outputs.iter().filter(|o| o.covenant.is_some_and(|c| c.covenant_id == Hash::from_bytes(OID))).map(|o| o.value as i128).collect::<Vec<_>>();
            let gone: i128 = t.outs.chunks(41).filter(|e| e[0] == 1).map(|e| num(e, 33)).sum();
            match t.after {
                None => {
                    assert!(of_reg(&sa.tx).is_empty() && gone <= r.value as i128, "an end pays what the position held at the most");
                    pool.swap_remove(i);
                }
                Some((mv, base, root)) => {
                    let on = of_reg(&sa.tx);
                    assert_eq!(on.len(), 1, "one object goes on");
                    assert_eq!(on[0] + gone, r.value as i128, "seed {s}: coins made or lost");
                    let known = if root == r.root { r.legs.clone() } else if legs.is_some() { legs } else {
                        // (A true chain: the legs the builders' trace went on with, entered again.)
                        r.legs.as_ref().map(|l| {
                            let px = at_prices(l, &w, px, t0);
                            l.iter().zip(px).enumerate().map(|(q, (l, p))| {
                                let mut l = *l;
                                l.entry = p;
                                if cut && kc == q as i64 + 1 { l.size -= num(&said, 108) as i64 }
                                if l.is_option() && l.ended(t0) { l.line = 2 }
                                l
                            }).collect::<Vec<_>>()
                        })
                    };
                    let mut next = Raw { base: base as i64, root, mv, legs: known, value: on[0] as u64, op: TransactionOutpoint { transaction_id: sa.tx.id(), index: 0 }, daa: now as u64, ..r.clone() };
                    let drawn = next.drawn().s;
                    if next.legs.is_some() && drawn.form()[90..] != next.root {
                        next.legs = None;
                    }
                    let count = num(&next.mv, 157) % 1_000;
                    if next.legs.as_ref().is_some_and(|l| l.len() as i128 != count) {
                        // (A root of another number of legs than the count: nobody opens it again.)
                        next.legs = None;
                    }
                    let (was, is) = (r.margins(), next.margins());
                    assert_eq!(is[0] + is[1], was[0] + was[1] - gone, "seed {s}: the margins' sum less what is paid");
                    for at in [121usize, 130] {
                        assert!((0..=num(&r.mv, at).max(0)).contains(&num(&next.mv, at)), "seed {s}: an ask grew or fell below nothing");
                    }
                    assert!(next.base >= 0 && next.base <= r.base, "the base");
                    assert_eq!((&next.mv[..67], &next.mv[84..121], &next.mv[138..165]), (&r.mv[..67], &r.mv[84..121], &r.mv[138..165]), "keys, periods, births and count as they were");
                    assert_eq!(sa.tx.outputs[0].script_public_key, thb::hash_spk(&w.lib, &next.state()));
                    if is[0] < 0 || is[1] < 0 {
                        // A24J-3.
                        assert!(kind == 3 && num(&said, 8) < 0, "seed {s}: a margin below nothing by {what}");
                        below += 1;
                    }
                    pool[i] = next;
                }
            }
        }
    }
    for (k, n) in &did {
        println!("{n:6} {k}");
    }
    println!("{below} positions with a margin below nothing");
}

/// A24J-3: a step that says a fee below nothing. The script takes the sum of the margins to be kept and no more: the side
/// stepped has in its margin what the other side's lacks, below nothing. Then its side sells as if the coins were there.
#[test]
fn auditA24J_3_a_step_with_a_fee_below_nothing_writes_a_margin_with_no_coins() {
    let w = world();
    let pos = covered_call(&w, 10 * KAS);
    let r = Raw::of(&pos);
    let (am, bm) = (pos.s.x.a_margin, pos.s.x.b_margin);
    let p = 10 * KAS;
    let rows = pos.s.trace(&[p, p], T0, 0, (1, SC), None);
    let try_fee = |fee: i64| {
        let said = PosWithdraw::of_cut(1, fee, rows.clone(), 1, SC, SC).said();
        let t = option_state_by_text(&r, 3, T0, &said, &xk(&w.q), None, &[])?;
        let (b, st) = drawn(&w, &r, 3, T0, &said, xk(&w.q), &t.outs, t.bound, t.bond)?;
        let sg = runs(&w, &b)?;
        let c = w.coin(T0 as u64 + 1_000);
        runs(&w, &tb::bilateral_apply(&w.lib, &nth(&sg, 0, st, T0 as u64 + 10), &w.script("KpfStmtApply"), w.payer(&c)).ok()?)?;
        let (mv, _, _) = t.after?;
        Some((num(&mv, 67) as i64, num(&mv, 76) as i64))
    };
    let gain = rows.last().unwrap().gain;
    println!("{:?}", try_fee(1_960_000));
    let x = 100 * KAS;
    let got = try_fee(-x).expect("taken");
    assert_eq!(got, (am + gain + x, bm - gain - x), "A's margin 100 more than its coins, B's below nothing");
    assert!(got.1 < 0);
    println!("A's margin {}, B's {}, the coins {}", got.0 as f64 / 1e8, got.1 as f64 / 1e8, pos.value as f64 / 1e8);
}

/// The same on futures alone, `KpfBiState`: review A24H-3 closed the cut above the notional, and this is the other way.
#[test]
fn auditA24J_3_the_same_step_on_a_position_of_futures() {
    let w = world();
    let (pos, x) = futures(&w, &w.market, &w.p, 20 * KAS, &w.q, 20 * KAS, 10 * SC, 10 * KAS, (0, 0));
    let rows = pos.s.trace(&[10 * KAS], T0, 0, (1, SC), None);
    let fee = 100 * KAS;
    let said = PosWithdraw::of_cut(1, -fee, rows.clone(), 1, SC, SC).said();
    // Q states a step of P, its fee 100 KAS below nothing.
    let mut bound = x.moving();
    put(&mut bound, 175, T0 + 2 * (100 + 2 * 600) + 1);
    let mut aft = x.moving();
    put(&mut aft, 175, T0 + 100 + 600 + 1);
    put(&mut aft, 67, 20 * KAS + fee);
    put(&mut aft, 76, 20 * KAS - fee);
    let form = x.form();
    let state = |root: &[u8], mv: &[u8]| blake2b(&[&p33(&blake2b(&[&form[..90], &p33(root)].concat()))[..], mv].concat());
    let next = state(&rows[0].h, &aft);
    let outs = Outs::read(&[&[0u8][..], &next, &kpf_protocol::state::sm8(pos.value as i64)].concat()).unwrap();
    let st = Statement { position: state(&form[90..], &bound), dispute_period: 600, max_delay: 100, kind: 3, t0: T0, arg: blake2b(&said), outs, bond: 400_000_000, stater_key: xk(&w.q), held: pos.value as i64 };
    let live = OLive { s: x.clone(), value: pos.value, id: pos.id, op: pos.op, daa: pos.daa };
    let c = w.coin(T0 as u64);
    let sg = w.ok("the step", &tb::bilateral_state(&w.lib, &live, &w.script("KpfBiState"), &st, &said, w.payer(&c)).expect("drawn"));
    let c = w.coin(T0 as u64 + 1_000);
    let sa = w.ok("applied", &tb::bilateral_apply(&w.lib, &nth(&sg, 0, st, T0 as u64 + 10), &w.script("KpfStmtApply"), w.payer(&c)).expect("the apply"));
    assert_eq!(sa.tx.outputs[0].script_public_key, thb::hash_spk(&w.lib, &next), "P's margin 120, Q's 80 below nothing, 40 KAS of coins");
}

/// A24J-5: a step whose piece is worth more than 2^63 / 10,000 sompi, 9.22 million KAS. The state scripts compute the least
/// of a part, `w * BPS`, of a step as well, and fail past 64 bits; and the whole is wrong where a step restores. So the side
/// is liquidated by nobody. Futures alone and beside an option; a step of a tenth of it is taken.
#[test]
fn auditA24J_5_a_step_worth_more_than_nine_million_kas_is_not_stated() {
    let w = world();
    let p = 850_000_000;
    for (units, taken) in [(200_000i64, true), (2_000_000, false)] {
        // One match of a market whose scale is a unit and whose limit is 40: 2 or 20 million KAS at 10.
        let limit = 40 * KAS;
        assert!(units <= 2_000_000_000 && units <= kpf_protocol::cross::MARGIN_MAX / limit - 1);
        let rich = || vec![KeyUtxo { amount: 40_000_000 * KAS as u64, ..w.coin(T0 as u64)[0].clone() }];
        // P's margin its loss at 8.5 and 2 % of the notional there: below its line, and a cut of some two thirds restores it.
        let loss = units * (10 * KAS - p);
        let mut one = covered_call(&w, 10 * KAS);
        (one.s.legs[0].scale, one.s.legs[0].size) = (1, units);
        one.s.legs.iter_mut().for_each(|l| l.price_max = limit);
        (one.s.x.a_margin, one.s.x.b_margin) = (loss + units * (p / 50), loss);
        one.value = one.s.pot() as u64;
        let px = [p, p];
        assert!(one.s.end(KIND_LIQUIDATE, 1, &px, T0, one.value as i64).is_err(), "the whole is wrong: a step restores");
        let s = one.s.step(1, 1, &px, T0, one.value as i64).expect("the builders' step");
        let f = rich();
        let b = ob::option_state(&w.lib, &one, &w.script("KpfBiStateOption"), &s.st, &s.tk.said(), w.payer(&f)).expect("drawn");
        let piece = s.tk.cut_worth();
        println!("beside an option: a step worth {} KAS, taken {}", piece as f64 / 1e8, runs(&w, &b).is_some());
        assert_eq!(runs(&w, &b).is_some(), taken);

        let (mut fut, mut x) = futures(&w, &w.market, &w.p, 0, &w.q, 0, SC, 10 * KAS, (0, 0));
        (x.legs[0].scale, x.legs[0].size, x.legs[0].price_max) = (1, units, limit);
        (x.a_margin, x.b_margin) = (loss + units * (p / 50), loss);
        fut.value = x.pot() as u64;
        let (st, tk, _) = x.liq_or_step(1, &[p], T0, fut.value as i64).expect("the builders").expect("a step");
        assert!(tk.cut_worth() > 0);
        let live = OLive { s: x.clone(), value: fut.value, id: fut.id, op: fut.op, daa: fut.daa };
        let f = rich();
        let b = tb::bilateral_state(&w.lib, &live, &w.script("KpfBiState"), &st, &tk.said(), w.payer(&f)).expect("drawn");
        println!("futures alone: a step worth {} KAS, taken {}", tk.cut_worth() as f64 / 1e8, runs(&w, &b).is_some());
        assert_eq!(runs(&w, &b).is_some(), taken);
    }
}
