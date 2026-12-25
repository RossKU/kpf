use kpf_protocol::thin::Outs;

const I: i128 = i64::MAX as i128;
fn fit(x: i128) -> Option<i128> {
    (x.abs() <= I).then_some(x)
}
fn i9(v: i64) -> Vec<u8> {
    [&[8u8][..], &kpf_protocol::state::sm8(v)].concat()
}
fn p33(h: &[u8]) -> Vec<u8> {
    [&[0x20u8][..], h].concat()
}
fn num(b: &[u8], at: usize) -> i128 {
    let v = u64::from_le_bytes(b[at..at + 8].try_into().unwrap());
    let m = (v & (u64::MAX >> 1)) as i128;
    if v >> 63 == 1 { -m } else { m }
}
fn put(b: &mut [u8], at: usize, v: i64) {
    b[at..at + 8].copy_from_slice(&kpf_protocol::state::sm8(v));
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

/// A token position whose chain before the token leg may be any 32 bytes.
#[derive(Clone)]
struct Raw {
    terms: Vec<u8>,
    pre: [u8; 32],
    tl: TokenLeg,
    mv: Vec<u8>,
    s: TokenPosition,
    value: u64,
    op: TransactionOutpoint,
    daa: u64,
}
impl Raw {
    fn of(p: &OLive<TokenPosition>) -> Raw {
        let f = p.s.form();
        Raw { terms: f[..90].to_vec(), pre: f[90..122].try_into().unwrap(), tl: p.s.tl, mv: p.s.moving(), s: p.s.clone(), value: p.value, op: p.op, daa: p.daa }
    }
    fn root(&self) -> [u8; 32] {
        blake2b(&[&self.pre[..], &self.tl.bytes()].concat())
    }
    fn fixed(&self) -> [u8; 32] {
        blake2b(&[&i9(35)[..], &self.terms, &p33(&self.root())].concat())
    }
    fn state(&self, mv: &[u8]) -> [u8; 32] {
        blake2b(&[&p33(&self.fixed())[..], mv].concat())
    }
    fn margins(&self) -> [i128; 2] {
        [num(&self.mv, 67), num(&self.mv, 76)]
    }
}
fn scaled(v: i128, mk: i128, nk: i128) -> Option<i128> {
    fit(fit((v / nk) * mk)? + fit(fit(fit((v % nk) * mk)? + nk)? - 1)? / nk)
}

/// What a statement by a side's own key writes, from the text of `KpfBiStateTokenWithdraw` and `KpfBiStateToken`: its outputs,
/// its bond, the position it binds, what goes on (its moving part and the leg's units; no leg where the token leaves), the
/// units a note pays the other side, and its note's state.
struct Taken {
    outs: Vec<u8>,
    bond: i64,
    bound: [u8; 32],
    after: Option<(Vec<u8>, Option<i64>)>,
    note: Option<([u8; 32], i64, bool)>,
}
fn state_by_text(r: &Raw, kind: i64, t0: i64, said: &[u8], stater: &[u8; 32], pays: &[(Keypair, i64)], u_note: i64) -> Option<Taken> {
    let req = |b: bool| b.then_some(());
    let mv = &r.mv;
    let m = |at: usize| num(mv, at);
    let held = r.value as i128;
    req((2..=4).contains(&kind) && t0 % 100 == 0)?;
    req(said.len() >= 116 && (said.len() - 116) % 112 == 0 && said.len() <= 788)?;
    let n = (said.len() - 116) / 112;
    let (side, amount, skip, sc, kc, u) = (num(said, 0), num(said, 8), num(said, 16), num(said, 91), num(said, 100), num(said, 108));
    req(side == 1 || side == 2)?;
    let who = if kind == 3 { 3 - side } else { side } as usize;
    let time = 166 + 9 * (who - 1);
    req(&mv[33 * who - 32..33 * who] == stater && t0 as i128 >= m(time))?;
    let tl = &r.tl;
    let (ts, amt) = (tl.side as i128, tl.amount as i128);
    let mut lesser = m(67).min(m(76)).max(m(130 - 9 * (who - 1)));
    lesser = fit(2 * lesser)?;
    let wc = amt * tl.cap as i128 / tl.scale as i128;
    let bond = (lesser / 10_000 * m(112) + lesser % 10_000 * m(112) / 10_000).max(20_000_000) + wc * (10_000 - tl.h as i128) / 10_000 / 5;
    let (late, dp) = (m(94), m(103));
    let mut bound = mv.clone();
    put(&mut bound, time, (t0 as i128 + 2 * (late + 2 * dp) + 1) as i64);
    let bh = r.state(&bound);
    let lh = blake2b(&[&[0u8; 32][..], &tl.bytes()].concat());
    let (own, other) = (&mv[33 * tl.side as usize - 32..33 * tl.side as usize], &mv[67 - 33 * tl.side as usize..99 - 33 * tl.side as usize]);
    let entry = |f: u8, to: &[u8], v: i128| [&[f][..], to, &kpf_protocol::state::sm8(v as i64)].concat();
    let whole = |u: i64| blake2b(&[&i9(12)[..], &i9(36), &p33(&lh), &p33(other), &i9(u), &p33(own)].concat());
    if kind == 4 || (kind == 3 && u == 0) {
        // An end: payments to anybody, and the vault note.
        req(u == 0 && u_note >= 0 && u_note as i128 <= amt && !pays.is_empty() && pays.len() <= 3)?;
        let mut outs = vec![];
        let mut sum = 100_000_000;
        for (k, v) in pays {
            req(*v >= 10_000_000)?;
            sum = fit(sum + *v as i128)?;
            outs.extend(entry(1, &xk(k), *v as i128));
        }
        req(sum <= held)?;
        let h = whole(u_note);
        outs.extend(entry(2, &h, 100_000_000));
        return Some(Taken { outs, bond: fit(bond)? as i64, bound: bh, after: None, note: Some((h, u_note, true)) });
    }
    req(n >= 2)?;
    let cut = u != 0;
    let mut out = 0;
    if skip != 0 {
        req(!cut && skip == n as i128 && side == ts)?;
        out = 1;
    }
    let row = &said[said.len() - 112..];
    let mut mg = [fit(m(67) + num(row, 8))?, fit(m(76) - num(row, 8))?];
    let (me, ot) = (side as usize - 1, 2 - side as usize);
    mg[me] = fit(mg[me] - amount)?;
    let (mut fc, mut v) = (amount, 0);
    if kind == 3 {
        v = num(said, 25);
        if v != 0 {
            req(v > 0 && v < amt && side == ts && mg[me] < 0)?;
            fc = fit(amount + mg[me])?.max(0);
            mg[ot] = fit(fit(m(67) + m(76))? - fc - 20_000_000)?;
            mg[me] = 0;
        }
    }
    req(mg[0] >= 0 && mg[1] >= 0)?;
    let step = (kind == 3) as i128;
    let first = amount != 0 && step == 0;
    req(amount != 0 || out == 1 || cut)?;
    req(!first || amount >= 10_000_000)?;
    let (mut ca, mut cb, mut f) = (m(121), m(130), 0);
    if cut {
        req(kc >= 1 && kc < n as i128 && sc != 0 && 1_000_000_000 / sc > 0 && u > 0)?;
        let x = num(said, (4 + 112 * kc) as usize);
        let w = fit(fit(fit((u / sc) * x)? + fit((u % sc) * (x / sc))?)? + fit((u % sc) * (x % sc))? / sc)?;
        let nw = num(row, 16);
        req(nw > 0 && w <= nw)?;
        // (The script computes both sides of the least of a part, of a step too: A24J-5.)
        let least = fit(w * 10_000)? >= fit(nw * num(&r.terms, 19))?;
        req(step == 1 || (least && w >= 20_000_000))?;
        let k = nw / (1 << 31) + 1;
        let nk = nw / k;
        let mk = (fit(nw - w + k - 1)? / k).min(nk);
        ca = scaled(ca, mk, nk)?;
        cb = scaled(cb, mk, nk)?;
        f = (mg[ot] - scaled(mg[ot], mk, nk)?).min(mg[0] + mg[1] - 20_000_000);
        if f + step * fc < 10_000_000 {
            f = -step * fc;
        }
        req(step == 0 || mg[0] + mg[1] - f >= 10_000_000)?;
    }
    let on = TokenLeg { amount: (amt - v) as i64, ..*tl };
    let before = &said[said.len() - 144..said.len() - 112];
    req(row[80..112] == blake2b(&[before, &on.bytes()].concat()))?;
    let nv = if v > 0 { 20_000_000 } else { out * 100_000_000 };
    let hv = fit(held - fc - f - nv)?;
    req(hv >= 20_000_000)?;
    mg[ot] = fit(mg[ot] - f)?;
    let mut aft = bound.clone();
    if step == 1 {
        let t7 = t0 as i128 + late + dp + 1;
        aft = mv.clone();
        put(&mut aft, time, (t7 + 1 - t7 % 2) as i64);
    }
    for (at, v) in [(67, mg[0]), (76, mg[1]), (121, ca), (130, cb), (157, m(157) - out)] {
        put(&mut aft, at, v as i64);
    }
    let fixed = if out == 1 { [&r.terms[..], &p33(before)].concat() } else { [&i9(35)[..], &r.terms, &p33(&row[80..112])].concat() };
    let next = blake2b(&[&p33(&blake2b(&fixed))[..], &aft].concat());
    let mut outs = entry(0, &next, hv);
    if first {
        outs.extend(entry(1, stater, amount));
    }
    let fp = f + step * fc;
    if fp > 0 {
        outs.extend(entry(1, &mv[67 - 33 * side as usize..99 - 33 * side as usize], fp));
    } else {
        req(fp == 0)?;
    }
    let mut note = None;
    if v > 0 {
        let h = blake2b(&[&i9(12)[..], &i9(40), &p33(&lh), &p33(other), &i9(v as i64)].concat());
        outs.extend(entry(2, &h, 20_000_000));
        note = Some((h, v as i64, false));
    } else if out == 1 {
        let h = whole(0);
        outs.extend(entry(2, &h, 100_000_000));
        note = Some((h, 0, true));
    }
    Some(Taken { outs, bond: fit(bond)? as i64, bound: bh, after: Some((aft, (out == 0).then_some((amt - v) as i64))), note })
}

fn run_of(w: &W, b: &OBuilt) -> Option<OSigned> {
    let sg = b.sign(&w.keys).ok()?;
    kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok().then_some(sg)
}

/// Positions with a token as a margin, both keys one owner's, each act a true statement with one word told wrong (or none);
/// nobody disputes. The scripts take what their text read here says. Whatever is taken, the coins are the position's own, and
/// every unit of its vault, and none of another's, is paid by its notes, each once, to its two keys.
#[test]
fn auditA24J_walk_of_lies_on_tokens() {
    let seeds: u64 = std::env::var("A24J_SEEDS").ok().and_then(|v| v.parse().ok()).unwrap_or(300);
    let w = world();
    // Somebody else's position, with its vault: what no note below may be paid from.
    let victim = attackers_of(&w, &w.a, &w.b, 77_777);
    let mut did: BTreeMap<String, usize> = BTreeMap::new();
    let mut bump = |k: String| *did.entry(k).or_insert(0) += 1;
    let mut below = 0;
    for seed in 0..seeds {
        let mut z = Dice(0xA24_5000 + seed);
        let units = z.of(&[2i64, 999, 100_000, 3_000_000]);
        let (c, f) = if z.d(2) == 0 { (w.c, w.f) } else { (w.f, w.c) };
        let d = attackers_of(&w, &c, &f, units);
        let mut r = Raw::of(&d.pos);
        let (mut vault, mut custody) = (d.vault.clone(), d.custody.clone());
        let (mut paid_units, mut waits): (i64, Vec<OLive<PartNoteLive>>) = (0, vec![]);
        let mut now = 9_000i64;
        for _ in 0..40 {
            now += 100 * (1 + z.d(50));
            let t0 = now;
            // Notes of parts, in their order.
            if !waits.is_empty() && z.d(3) == 0 {
                let n = waits.remove(0);
                let (v2, c2, _) = part_paid(&w, &vault, &custody, &n, now as u64);
                (vault, custody) = (v2, c2);
                paid_units += n.s.v;
                bump("a part paid".into());
                continue;
            }
            let kind = z.of(&[2, 2, 3, 3, 3, 4]);
            let side = 1 + z.d(2);
            let stater: [u8; 32] = {
                let k = if kind == 3 { 3 - side } else { side } as usize;
                r.mv[33 * k - 32..33 * k].try_into().unwrap()
            };
            let mut said = vec![0u8; 340];
            (said[24], said[57], said[90], said[99]) = (0x20, 0x20, 8, 8);
            let known = r.pre == r.s.x.legs_root();
            let (fx, p) = (P10 * (60 + z.d(90)) / 100, 1 + z.d(CAP));
            let v = if kind == 3 && z.d(2) == 0 { 1 + z.d(r.tl.amount) } else { 0 };
            let cut = (kind == 3 && z.d(4) > 0) || (kind == 2 && z.d(2) == 0);
            let u = if cut { 1 + z.d(5 * SC) } else { 0 };
            put(&mut said, 0, side);
            if known {
                // The true rows at these prices.
                let mut q = r.s.clone();
                q.tl = r.tl;
                let rows = q.trace_step_at(&[fx], p, t0, if cut { 1 } else { 0 }, u, v);
                said.truncate(116);
                said.extend(rows.iter().flat_map(|r| [&kpf_protocol::state::sm8(r.a)[..], &kpf_protocol::state::sm8(r.gain), &kpf_protocol::state::sm8(r.wa), &kpf_protocol::state::sm8(r.wb), &kpf_protocol::state::sm8(r.ea), &kpf_protocol::state::sm8(r.eb), &r.g, &r.h].concat()));
            } else {
                for (at, x) in [(116, fx), (124, z.d(6 * KAS) - 3 * KAS), (132, 100 * KAS), (140, 100 * KAS), (228, p), (236, z.d(6 * KAS) - 3 * KAS), (244, 100 * KAS), (252, 100 * KAS)] {
                    put(&mut said, at, x);
                }
            }
            if cut {
                put(&mut said, 91, SC);
                put(&mut said, 100, 1);
                put(&mut said, 108, u);
            }
            if v > 0 {
                put(&mut said, 25, v);
            }
            if kind == 2 && !cut && side == r.tl.side && z.d(2) == 0 {
                put(&mut said, 16, 2);
            }
            let mine = r.margins()[side as usize - 1] as i64;
            // (Of a step that pays units the side has less than its fee.)
            put(&mut said, 8, if kind == 3 { if v > 0 { mine + z.d(3 * KAS) } else { z.d(KAS) } } else { z.of(&[0, 10_000_000, mine / 3]) });
            let mut what = "nothing wrong".to_string();
            match z.d(10) {
                0 | 1 => {}
                2..=4 => {
                    let at = z.of(&[0usize, 8, 8, 16, 25, 91, 100, 108]);
                    let x = wrong(&mut z, num(&said, at) as i64);
                    put(&mut said, at, x);
                    what = format!("said {at}");
                }
                5..=7 => {
                    let at = z.of(&[116usize, 124, 228, 236, 236, 244, 252, 260, 268]);
                    let x = wrong(&mut z, num(&said, at) as i64);
                    put(&mut said, at, x);
                    what = format!("row {} at {}", (at - 4) / 112, (at - 4) % 112);
                }
                _ => {
                    // The chain before the token's row is of nothing; the last goes on from it, or has another's leg.
                    let h = blake2b(&z.d(1 << 40).to_le_bytes());
                    said[196..228].copy_from_slice(&h);
                    what = "the chain before the token's".into();
                    if z.d(3) == 0 {
                        said[308..340].copy_from_slice(&blake2b(&[&h[..], &victim.pos.s.tl.bytes()].concat()));
                        what = "another's token leg".into();
                    }
                }
            }
            if z.d(4) > 0 && what != "another's token leg" {
                // (The last chain made true to the chain before it, so that the lie reaches further.)
                let v = if kind == 3 { num(&said, 25) as i64 } else { 0 };
                let on = TokenLeg { amount: r.tl.amount.saturating_sub(v), ..r.tl };
                let h = blake2b(&[&said[196..228], &on.bytes()].concat());
                said[308..340].copy_from_slice(&h);
            }
            let pays: Vec<(Keypair, i64)> = (0..1 + z.d(3)).map(|_| (z.of(&[w.c, w.f, w.a]), z.of(&[10_000_000, r.value as i64 / 4, r.value as i64 / 2]))).collect();
            let u_note = z.of(&[0, 1, r.tl.amount / 2, r.tl.amount, r.tl.amount + 1, -1]);
            let end = kind == 4 || (kind == 3 && num(&said, 108) == 0);
            let Some(t) = state_by_text(&r, kind, t0, &said, &stater, &pays, u_note) else {
                bump(format!("refused, kind {kind}: {what}"));
                continue;
            };
            // (An end writes no root: its vault note is of the leg shown, the position's own.)
            assert!(end || what != "another's token leg", "a root of another's leg is taken");
            // Drawn: the builders' transaction of the last true position, its object and its words put right.
            let outs = Outs::read(&t.outs).expect("entries");
            let st = Statement { position: t.bound, dispute_period: 600, max_delay: 100, kind, t0, arg: blake2b(&said), outs, bond: t.bond, stater_key: stater, held: r.value as i64 };
            let live = OLive { s: r.s.clone(), value: r.value, id: Some(w.oid), op: r.op, daa: r.daa };
            let who = if stater == xk(&w.c) { w.c } else { w.f };
            let funds = vec![KeyUtxo { amount: 10_000_000 * KAS as u64, daa: t0 as u64, ..w.coin(&who)[0].clone() }];
            let b = if end { tkb::token_state(&w.lib, &live, &w.script("KpfBiStateToken"), &st, &said, u_note, w.payer(&who, &funds)) } else { tkb::token_take_state(&w.lib, &live, &w.script("KpfBiStateTokenWithdraw"), &st, &said, w.payer(&who, &funds)) }.expect("drawn");
            let mut b = set_object(&w, &b, 0, &r.state(&r.mv));
            for (at, v) in [(3, r.fixed().to_vec()), (4, r.mv.clone()), (10, [&r.terms[..], &r.pre, &r.tl.bytes()].concat())] {
                b = set_arg(&b, 1, at, v);
            }
            let Some(sg) = run_of(&w, &b) else { panic!("seed {seed}: the text takes what the engine refuses: kind {kind}, {what}: {:?}", [0, 8, 16, 25, 91, 100, 108].map(|a| num(&said, a))) };
            bump(format!("taken, kind {kind}{}: {what}", if end { " whole" } else { "" }));
            now = t0 + 1_000;
            let sa = applied_at(&w, &sg, &st, t0 as u64 + 10);
            let reg: Vec<(i128, _)> = sa.tx.outputs.iter().filter(|o| o.covenant.is_some_and(|c| c.covenant_id == w.oid)).map(|o| (o.value as i128, o.script_public_key.clone())).collect();
            let keys: i128 = t.outs.chunks(41).filter(|e| e[0] == 1).map(|e| num(e, 33)).sum();
            assert_eq!(reg.len(), t.after.is_some() as usize + t.note.is_some() as usize, "the position and its note, and nothing else");
            let sum = reg.iter().map(|x| x.0).sum::<i128>() + keys;
            assert!(if end { sum <= r.value as i128 } else { sum == r.value as i128 }, "seed {seed}: coins made or lost");
            match (t.after, t.note) {
                (after, Some((_, u, true))) => {
                    // The parts written before it are paid first; then the rest of the vault goes by the one note.
                    for n in waits.drain(..) {
                        let (v2, c2, _) = part_paid(&w, &vault, &custody, &n, now as u64);
                        (vault, custody) = (v2, c2);
                        paid_units += n.s.v;
                    }
                    assert_eq!(vault.s.amount, r.tl.amount);
                    let other: [u8; 32] = r.mv[67 - 33 * r.tl.side as usize..99 - 33 * r.tl.side as usize].try_into().unwrap();
                    let owner: [u8; 32] = r.mv[33 * r.tl.side as usize - 32..33 * r.tl.side as usize].try_into().unwrap();
                    let n = VaultNoteLive { leg: r.tl, to: other, u, owner };
                    let n = find(&w, &sa, &n.hash(), n, now as u64);
                    let fc = w.coin(&w.a);
                    let theirs = OLive { s: VaultNoteLive { leg: victim.pos.s.tl, u: u.min(victim.pos.s.tl.amount), ..n.s.clone() }, ..n.clone() };
                    let (b, _) = tkb::token_pay_vault(&w.lib, &victim.vault, &theirs, &victim.custody, &w.script("KpfBiPayVaultNote"), w.payer(&w.a, &fc)).expect("drawn");
                    let at = b.entries.iter().position(|e| e.covenant_id == Some(w.oid)).expect("the note's input");
                    assert!(run_of(&w, &set_object(&w, &b, at, &n.s.hash())).is_none(), "another's vault is paid by it");
                    let (b, states) = tkb::token_pay_vault(&w.lib, &vault, &n, &custody, &w.script("KpfBiPayVaultNote"), w.payer(&w.a, &fc)).expect("a payment");
                    let sv = w.ok("the vault note", &b);
                    let out: i64 = states.iter().map(|s| s.amount).sum();
                    assert_eq!(sv.tx.outputs.iter().filter(|o| o.covenant.is_some_and(|c| c.covenant_id == Hash::from_bytes(TOKEN_ID))).count(), states.len());
                    assert_eq!(out + paid_units, units, "seed {seed}: every unit once");
                    assert_eq!(after.is_some(), kind == 2);
                    bump("a vault emptied to its keys".into());
                    break;
                }
                (Some((mv, Some(left))), part) => {
                    if let Some((_, v, _)) = part {
                        let other: [u8; 32] = r.mv[67 - 33 * r.tl.side as usize..99 - 33 * r.tl.side as usize].try_into().unwrap();
                        let n = PartNoteLive { leg: r.tl, to: other, v };
                        waits.push(find(&w, &sa, &n.hash(), n, now as u64));
                    }
                    let next = Raw { pre: said[196..228].try_into().unwrap(), tl: TokenLeg { amount: left, ..r.tl }, mv, value: reg[0].0 as u64, op: TransactionOutpoint { transaction_id: sa.tx.id(), index: 0 }, daa: now as u64, ..r.clone() };
                    assert_eq!(reg[0].1, hash_spk(&w.lib, &next.state(&next.mv)));
                    let (was, is) = (r.margins(), next.margins());
                    let to_note = if part.is_some() { 20_000_000 } else { 0 };
                    assert_eq!(is[0] + is[1], was[0] + was[1] - keys - to_note, "seed {seed}: the margins' sum less what is paid");
                    if is[0] < 0 || is[1] < 0 {
                        assert!(kind == 3 && num(&said, 8) < 0, "seed {seed}: a margin below nothing by {what}");
                        below += 1;
                    }
                    assert_eq!(vault.s.amount, left + waits.iter().map(|n| n.s.v).sum::<i64>(), "the vault holds the leg's units and those its notes ask");
                    let mut s = next.s.clone();
                    if next.pre != s.x.legs_root() && known {
                        // (Entered again at its price: a reader follows it where it is true.)
                        s.x.legs[0].entry = num(&said, 116) as i64;
                        s.x.legs[0].size -= if cut { num(&said, 108) as i64 } else { 0 };
                        if s.x.legs_root() != next.pre {
                            s = next.s.clone();
                        }
                    }
                    r = Raw { s, ..next };
                }
                _ => unreachable!(),
            }
        }
    }
    for (k, n) in &did {
        println!("{n:6} {k}");
    }
    println!("{below} positions with a margin below nothing");
}

/// `a` (side A, `units` of the token its margin) against `b`, 10 KAS a side.
fn attackers_of(w: &W, a: &Keypair, b: &Keypair, units: i64) -> Dep {
    let mut pos = pos183(w, 10 * KAS, 10 * KAS);
    (pos.s.a_key, pos.s.b_key) = (xk(a), xk(b));
    let mine = tokens_of(xk(a), units + 50, w.k());
    let fw = w.coin(&w.f);
    let (bt, d) = tkb::token_deposit(&w.lib, &pos, &w.script("KpfBiDepositToken"), &mine, SIDE_A, units, TSC, CAP, H, None, w.payer(&w.f, &fw)).expect("a deposit");
    let sg = w.ok("a deposit of tokens", &bt);
    Dep { pos: nth(&sg, 0, d.position, 6_100), vault: nth(&sg, 2, d.vault, 6_100), custody: nth(&sg, 3, d.custody, 6_100), sg }
}

/// A24J-3 on a token position (`KpfBiStateTokenWithdraw`): a step whose fee is below nothing.
#[test]
fn auditA24J_3_the_same_step_on_a_token_position() {
    let w = world();
    let d = attackers_of(&w, &w.c, &w.f, 100_000);
    let r = Raw::of(&d.pos);
    let t0 = 9_000;
    let rows = d.pos.s.trace_step_at(&[P10], CAP, t0, 1, SC, 0);
    let mut said = PosWithdraw::of_cut(1, -100 * KAS, rows, 1, SC, SC).said();
    put(&mut said, 25, 0);
    let t = state_by_text(&r, 3, t0, &said, &xk(&w.f), &[], 0).expect("the text takes it");
    let st = Statement { position: t.bound, dispute_period: 600, max_delay: 100, kind: 3, t0, arg: blake2b(&said), outs: Outs::read(&t.outs).unwrap(), bond: t.bond, stater_key: xk(&w.f), held: r.value as i64 };
    let f = vec![KeyUtxo { daa: t0 as u64, ..w.coin(&w.f)[0].clone() }];
    let sg = w.ok("the step", &tkb::token_take_state(&w.lib, &d.pos, &w.script("KpfBiStateTokenWithdraw"), &st, &said, w.payer(&w.f, &f)).expect("drawn"));
    applied_at(&w, &sg, &st, t0 as u64 + 10);
    let (mv, _) = t.after.unwrap();
    assert_eq!((num(&mv, 67), num(&mv, 76)), (110 * KAS as i128, -90 * KAS as i128));
}
