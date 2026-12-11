impl Either {
    /// Whether `KpfBiAnswerWithdrawBehind` fails on the end of a mark or a step (`kind` 2 or 3) whatever verdict it is
    /// given (review IR24-1), as `Bilateral::withdraw_end_fails` of the 183 form: `mark_end_script` gives no verdict. No
    /// verdict answers such an end; a row of its trace is wrong, and `wrong_point_band` names it. Of a trace whose last
    /// row does not carry the position's root no number of it is read (review IR25-1: the row is zeros, and the piece and
    /// the amount the side in the position pays are read only of a trace found right so far), so that such an end is
    /// answered WRONG.
    pub fn mark_end_fails(&self, kind: i64, tk: &PosWithdraw, stater_key: &[u8; 32], held: i64) -> bool {
        self.mark_end_script(kind, tk, stater_key, None, held).is_none()
    }

    /// `KpfBiAnswerWithdrawBehind.answer` of point 0 of a mark (`kind` 2, a part and a leg out among them) or a step
    /// (`kind` 3 that names no leg and cuts one), of one leg or several, on this position as the statement binds it
    /// (`self`, the stater's time written), holding `held`, stated by `stater_key`: what the script computes and checks,
    /// line by line in its order, on `said` as the statement shows it (review IR26-1). `None` where the script fails
    /// whatever verdict it is given (a sum, a difference, a product or a quotient past 64 bits, a division by nothing, a
    /// slice beyond `said`, a `require` not met); else its verdict (`ok`). `outs`: the outputs the statement shows; `None`
    /// compares none (the twin, `mark_end_fails`), the outputs' arithmetic made all the same, as the script makes it
    /// before it hashes them. The time a step writes is the statement's, read from the stater's place
    /// (`Bilateral::stated_t0`).
    fn mark_end_script(&self, kind: i64, tk: &PosWithdraw, stater_key: &[u8; 32], outs: Option<&Outs>, held: i64) -> Option<bool> {
        use crate::bilateral::engine::{add, div, last_entry, mul, rate_down, rate_up, rem, scaled_up, split, sub, worth};
        let x = &self.x;
        let mv = self.moving();
        let tb = x.terms();
        let root = x.legs_root();
        let said = tk.said();
        let z32 = [0u8; 32];
        // (The position: its count of legs, less its marks, says whether its fixed part carries the mark of several.)
        let nl = at8(&mv, 157)? % 1000;
        let tg = if nl < 2 { vec![] } else { i9(LEGS_TAG) };
        // (What is stated; the kind, a mark or a step.)
        if said.len() < 116 {
            return None;
        }
        let mut side = at8(&said, 0)?;
        let amount = at8(&said, 8)?;
        if kind != KIND_POSITION_WITHDRAW && kind != KIND_POSITION_LIQUIDATE {
            return None;
        }
        if kind == KIND_POSITION_LIQUIDATE && (at8(&said, 16)? != 0 || at8(&said, 108)? == 0) {
            return None;
        }
        // (The trace: a row a leg; the last row read only where its chain is the root, zeros otherwise.)
        let mut ok = true;
        let mut n = ((said.len() - 116) / 112) as i64;
        if said.len() as i64 != 116 + 112 * n || n < 1 || nl != n {
            ok = false;
            n = 1;
        }
        let zero = [0u8; 112];
        let row: Vec<u8> = {
            let ext = [&said[..], &zero[..]].concat();
            let s = (4 + 112 * n) as usize;
            let last = &ext[s..s + 112];
            if last[48..80] == root { last.to_vec() } else { zero.to_vec() }
        };
        let rd = |at: usize| crate::state::int8(&row[at..at + 8]);
        if row[48..80] != root {
            ok = false;
        }
        if rd(16) < 0 || rd(24) < 0 {
            ok = false;
        }
        let mut ko = at8(&said, 16)?;
        if ko < 0 || ko > n || (ko > 0 && n < 2) {
            ok = false;
            ko = 0;
        }
        if side != SIDE_A && side != SIDE_B {
            ok = false;
            side = SIDE_B;
        }
        // (The sides: q behind, p in the position, or both behind, q the side said.)
        let sid_at = |s: i64| &mv[(151 + 33 * s) as usize..(183 + 33 * s) as usize];
        let key_at = |s: i64| &mv[(33 * s - 32) as usize..(33 * s) as usize];
        let mut q = if mv[184..216] == z32 { SIDE_B } else { SIDE_A };
        let mut p = 3 - q;
        let mut both = 0;
        if sid_at(p) != z32 {
            both = 1;
            q = side;
            p = 3 - side;
        }
        if sid_at(q) == z32 {
            ok = false;
        }
        if held < add(add(add(at8(&mv, 67)?, at8(&mv, 76)?)?, BEHIND_LEAST)?, mul(BEHIND_LEAST, both)?)? {
            ok = false;
        }
        // (A part, or a leg out: the piece read only of a trace found right so far.)
        let mut u = mul(at8(&said, 108)?, ok as i64)?;
        if ko > 0 && u < 0 {
            u = sub(0, u)?;
        }
        if ko > 0 && u == 0 {
            ok = false;
        }
        let (mut ca, mut cb) = (at8(&mv, 121)?, at8(&mv, 130)?);
        let (mut wu, mut wv, mut nk, mut mk) = (0, 0, 1, 1);
        if u != 0 {
            let kc = add(mul(at8(&said, 100)?, sub(1, div(add(ko, 5)?, 6)?)?)?, ko)?;
            if kc < 1 {
                return None;
            }
            let xp = at8(&said, add(4, mul(112, kc)?)?)?;
            let sc = at8(&said, 91)?;
            wu = worth(u, xp, sc)?;
            wv = worth(sub(u, 1)?, xp, sc)?;
            (nk, mk) = split(rd(16), wu)?;
            ca = scaled_up(ca, nk, mk)?;
            cb = scaled_up(cb, nk, mk)?;
        }
        // (The stater: the side's key, or another's through the side's ticket, of a part alone.)
        let mut ticket = false;
        if key_at(side) != stater_key {
            ticket = true;
            if u == 0 {
                ok = false;
            }
        }
        // (The gain, and what the position pays of the amount: read only of a trace found right so far.)
        let g = rd(8);
        let gp = if p == SIDE_B { sub(0, g)? } else { g };
        let moved = if both == 1 { 0 } else { gp };
        let mut mp = add(at8(&mv, 58 + 9 * p)?, moved)?;
        let due = mp;
        let mut pa = 0;
        if side == p {
            pa = mul(amount, ok as i64)?;
            mp = sub(mp, pa)?;
        }
        if mp < 0 {
            ok = false;
        }
        let mut f = 0;
        if u != 0 {
            let d = sub(side, p)?;
            f = mul(mul(sub(sub(mp, mul(div(mp, nk)?, mk)?)?, div(sub(add(mul(rem(mp, nk)?, mk)?, nk)?, 1)?, nk)?)?, d)?, d)?;
            if f < PAY_MIN {
                f = 0;
            }
        }
        // (The amount: nothing, or a payment; a side behind's its ticket's fee alone; nothing stated by a side that won
        // the least gain at least, but of a part.)
        let mut mine = gp;
        if side == q {
            mine = sub(0, gp)?;
            if amount != 0 && !ticket {
                ok = false;
            }
        }
        if amount != 0 && amount < PAY_MIN && kind == KIND_POSITION_WITHDRAW {
            ok = false;
        }
        let wk_row = rd(16).max(rd(24));
        if amount == 0 && u == 0 {
            let mut least = rate_up(wk_row, at8(&tb, 19)?)?;
            if least < SETTLE_LEAST {
                least = SETTLE_LEAST;
            }
            if mine < least {
                ok = false;
            }
        }
        // (The floors, and the rule of a step.)
        {
            let (ws, es) = (rd((8 + 8 * p) as usize), rd((24 + 8 * p) as usize));
            let (mmr, gt) = (at8(&tb, 10)?, at8(&tb, 19)?);
            let mut rate = sub(mmr, gt)?;
            if rate < 0 {
                rate = 0;
            }
            let lo = add(rate_up(ws, rate)?, es)?;
            if kind == KIND_POSITION_LIQUIDATE {
                if both == 1 || side != p {
                    ok = false;
                }
                if key_at(q) != stater_key {
                    ok = false;
                }
                if due >= lo {
                    ok = false;
                }
                rate = add(mmr, gt)?;
                let liq = at8(&tb, 28)?;
                let wk = rate_down(wk_row, liq)?;
                let f1 = rate_down(wu, liq)?.max(STEP_FEE_MIN_BEHIND).min(wk);
                let f0 = rate_down(wv, liq)?.max(STEP_FEE_MIN_BEHIND).min(wk);
                let (w1, w0) = (sub(ws, wu)?, sub(ws, wv)?);
                if amount != f1 {
                    ok = false;
                }
                if sub(due, f1)? < add(rate_up(w1, rate)?, es)? {
                    ok = false;
                }
                if sub(due, f0)? >= add(rate_up(w0, rate)?, es)? {
                    ok = false;
                }
            } else if side == p {
                if due < lo {
                    ok = false;
                }
                rate = add(mmr, gt)?;
                let mut floor = add(rate_up(sub(ws, wu)?, rate)?, es)?;
                let ask = if p == SIDE_B { ca } else { cb };
                if ask > floor {
                    floor = ask;
                }
                if floor > due {
                    floor = due;
                }
                if sub(due, amount)? < floor {
                    ok = false;
                }
            } else if both == 0 && mp < lo {
                ok = false;
            }
        }
        // (The outputs: the position as it goes on, flag 3, and of a part of the side behind its payment.)
        if ok {
            let na = sub(nl, div(add(ko, 5)?, 6)?)?;
            let count = sub(add(at8(&mv, 157)?, na)?, nl)?;
            let mut tail = [&mv[138..157], &sm8(count)[..], &mv[165..249]].concat();
            if kind == KIND_POSITION_LIQUIDATE {
                let t7 = add(add(add(x.stated_t0(q), at8(&mv, 94)?)?, at8(&mv, 103)?)?, 1)?;
                let at = (157 + 9 * q) as usize;
                tail = [&mv[138..at], &sm8(sub(add(t7, 1)?, rem(t7, 2)?)?)[..], &mv[at + 8..249]].concat();
            }
            let tl = mul(9, div(add(na, 4)?, 6)?)?;
            if tl < 0 || tl as usize > tg.len() {
                return None;
            }
            let fixed = blake2b(&[&tb[..], &[0x20], &row[80..112], &tg[..tl as usize]].concat());
            let pos = blake2b(&[&p33(&fixed)[..], &mv[..(58 + 9 * p) as usize], &sm8(sub(mp, f)?), &mv[(66 + 9 * p) as usize..121], &sm8(ca), &[0x08], &sm8(cb), &tail].concat());
            let value = sub(sub(add(held, moved)?, pa)?, f)?;
            last_entry(f)?;
            let el = mul(41, div(add(f, f)?, add(f, 1)?)?)? as usize;
            let entry = [&[0x01][..], key_at(p), &sm8(f)].concat();
            let due2 = [&[0x03][..], &pos[..], &sm8(value), &entry[..el]].concat();
            if outs.is_some_and(|o| blake2b(&due2) != o.hash()) {
                ok = false;
            }
        }
        Some(ok)
    }

    /// Whether `KpfBiAnswerCloseBehind` (one leg) or `KpfBiAnswerCloseLegsBehind` (several) fails on the end of a
    /// liquidation or a close (`kind` 3 or 4) whatever verdict it is given, as `mark_end_fails` of a mark:
    /// `close_end_script` gives no verdict. Of a trace whose last row does not carry the position's root no number of it
    /// is read (review IR25-1: the row is zeros, and the deepest step of several, the units and the scale of one, only of
    /// a trace found right so far, review IR25-3), so that such an end is answered WRONG.
    pub fn close_end_fails(&self, kind: i64, tk: &PosWithdraw, stater_key: &[u8; 32], outs: &Outs, held: i64) -> bool {
        self.close_end_script(kind, tk, stater_key, outs, held).is_none()
    }

    /// `KpfBiAnswerCloseBehind.answer` (one leg) or `KpfBiAnswerCloseLegsBehind.answer` (several, shown the position's
    /// legs where it is a liquidation of four at the most, as `either_build::close_legs_behind_shown` shows them) of
    /// point 0 of a liquidation or a close (`kind` 3 or 4) on this position as the statement binds it, holding `held`,
    /// stated by `stater_key`, its outputs `outs` shown: what the script computes and checks, line by line in its order,
    /// on `said` as the statement shows it (review IR26-1). `None` where the script fails whatever verdict it is given;
    /// else its verdict. Of one leg, the whole's refusal is of the units and the scale said (108..116 and 91..99) under
    /// `v` times `ok`, as the script reads them, not of the leg's own. Of several, the count is checked before the legs'
    /// deepest step is read (review IR26-4: a trace of more rows than legs read a row that is no leg's).
    fn close_end_script(&self, kind: i64, tk: &PosWithdraw, stater_key: &[u8; 32], outs: &Outs, held: i64) -> Option<bool> {
        use crate::bilateral::engine::{add, mul, rate_down, rate_up, sub, worth};
        let x = &self.x;
        let several = x.legs.len() >= 2;
        let mv = self.moving();
        let tb = x.terms();
        let root = x.legs_root();
        let said = tk.said();
        let ob = outs.bytes();
        let z32 = [0u8; 32];
        if said.len() < 116 {
            return None;
        }
        let mut side = at8(&said, 0)?;
        let amount = at8(&said, 8)?;
        let rows = &said[116..];
        // (A cut: a liquidation that says one is a step, which this script answers neither way; a close that does is
        // wrong.)
        let mut cuts = false;
        if at8(&said, 16)? == 0 && at8(&said, 108)? != 0 {
            if kind != KIND_POSITION_CLOSE {
                return None;
            }
            cuts = true;
        }
        if kind != KIND_POSITION_LIQUIDATE && kind != KIND_POSITION_CLOSE {
            return None;
        }
        // (The trace: the last row read only where its chain is the root, zeros otherwise; of one leg, one row.)
        let mut ok = !cuts;
        let zero = [0u8; 112];
        let n = (rows.len() / 112) as i64;
        let count = at8(&mv, 157)? % MARK;
        let row: &[u8] = if several {
            let s = 112 * (n.max(1) as usize - 1);
            if rows.len() as i64 == 112 * n && n >= 2 && rows[s + 48..s + 80] == root { &rows[s..s + 112] } else { &zero }
        } else if rows.len() == 112 && rows[48..80] == root {
            rows
        } else {
            &zero
        };
        let rd = |at: usize| crate::state::int8(&row[at..at + 8]);
        if row[48..80] != root {
            ok = false;
        }
        let (mut wd, mut two) = (0i64, true);
        if several {
            // (Review IR26-4: the count before the legs.)
            if count != n {
                ok = false;
            }
            // (The legs of a liquidation, of four at the most: the deepest step of each, read only of a trace found
            // right so far; `two` where two legs share a market.)
            if mul(kind, ok as i64)? == KIND_POSITION_LIQUIDATE && count <= 4 {
                two = false;
                let shown = x.legs.len() <= crate::either_legs::MARK_LEGS_MAX;
                let mut h = z32;
                let mut seen: Vec<Vec<u8>> = vec![];
                for i in 0..4usize {
                    if !shown || i >= x.legs.len() {
                        continue;
                    }
                    let l1 = x.leg_bytes_at(i);
                    h = blake2b(&[&h[..], &l1].concat());
                    let mt = l1[..33].to_vec();
                    if seen.iter().rev().take(3).any(|m| *m == mt) {
                        two = true;
                    }
                    seen.push(mt);
                    if (i as i64) < n {
                        let w = worth(sub(at8(&l1, 85)?, 1)?, at8(rows, 112 * i as i64)?, at8(&l1, 67)?)?;
                        if w > wd {
                            wd = w;
                        }
                    }
                }
                if !shown || x.legs.len() > 4 || h != root {
                    return None;
                }
            }
        }
        if rd(16) < 0 || rd(24) < 0 {
            ok = false;
        }
        if !several && count != 1 {
            ok = false;
        }
        if at8(&said, 16)? != if several { 0 } else { 1 } {
            ok = false;
        }
        if side != SIDE_A && side != SIDE_B {
            ok = false;
            side = SIDE_B;
        }
        let other = 3 - side;
        let key_at = |s: i64| &mv[(33 * s - 32) as usize..(33 * s) as usize];
        // (The switches, and what the position holds.)
        let ba = (mv[184..216] != z32) as i64;
        let bb = (mv[217..249] != z32) as i64;
        let bs = if side == SIDE_B { bb } else { ba };
        if held < add(add(at8(&mv, 67)?, at8(&mv, 76)?)?, mul(BEHIND_LEAST, ba + bb)?)? {
            ok = false;
        }
        // (The side's measure, and the fee.)
        let g = rd(8);
        let gs = if side == SIDE_B { sub(0, g)? } else { g };
        let m = at8(&mv, 58 + 9 * side)?;
        let mine = add(m, gs)?;
        let mut avail = m;
        if gs < 0 {
            avail = add(m, gs)?;
        }
        if avail < 0 {
            avail = 0;
        }
        let liq = at8(&tb, 28)?;
        let wk_row = rd(16).max(rd(24));
        let f0 = rate_down(wk_row, liq)?.min(avail);
        let mut fee = 0;
        // (The rule of the kind.)
        {
            let (ws, es) = (rd((8 + 8 * side) as usize), rd((24 + 8 * side) as usize));
            let (mmr, gt) = (at8(&tb, 10)?, at8(&tb, 19)?);
            let mut rate = sub(mmr, gt)?;
            if rate < 0 {
                rate = 0;
            }
            let lo = add(rate_up(ws, rate)?, es)?;
            rate = add(mmr, gt)?;
            let line = add(rate_up(ws, rate)?, es)?;
            if kind == KIND_POSITION_LIQUIDATE {
                if key_at(other) != stater_key {
                    ok = false;
                }
                if bs == 1 {
                    ok = false;
                }
                if mine >= lo {
                    ok = false;
                }
                fee = f0;
                // (The whole's refusal: of several the deepest step; of one the units and the scale said, read only of
                // a trace found right so far.)
                let w = if several {
                    let wk = rate_down(wk_row, liq)?;
                    (!two && wd > 0 && wk > STEP_FEE_MIN_BEHIND).then_some((wd, wk))
                } else {
                    let mut v = at8(&said, 108)?;
                    if v < 0 {
                        v = sub(0, v)?;
                    }
                    let v = mul(sub(v, 1)?, ok as i64)?;
                    let sc = at8(&said, 91)?;
                    let wk = rate_down(wk_row, liq)?;
                    if v >= 1 && sc > 0 && wk > STEP_FEE_MIN_BEHIND {
                        Some((worth(v, rd(0), sc)?, wk))
                    } else {
                        None
                    }
                };
                if let Some((w, wk)) = w {
                    let f1 = rate_down(w, liq)?.max(STEP_FEE_MIN_BEHIND).min(wk);
                    let w1 = sub(ws, w)?.max(0);
                    if sub(mine, f1)? >= add(rate_up(w1, rate)?, es)? {
                        ok = false;
                    }
                }
            } else if bs == 0 && mine < line {
                fee = f0;
                if key_at(side) != stater_key {
                    ok = false;
                }
            }
        }
        if amount != fee {
            ok = false;
        }
        // (The outputs: the note first, then the due of the side in the position, then an exit's fee.)
        if ok {
            let note = |q: i64, payee: &[u8], key: &[u8], asked: i64| blake2b(&[&i9(NOTE_TAG)[..], &mv[(150 + 33 * q) as usize..(183 + 33 * q) as usize], &i9(NOTE_BEHIND), &p33(&root), &i9(q), payee, key, &i9(asked)].concat());
            let mut xf = 0;
            let mut due2;
            if ba + bb == 2 {
                let (mut q, mut asked) = (SIDE_B, g);
                if g < 0 {
                    q = SIDE_A;
                    asked = sub(0, g)?;
                }
                let mut nv = mul(2, BEHIND_LEAST)?;
                if kind == KIND_POSITION_CLOSE && ob.len() == 82 {
                    xf = at8(&ob, 74)?;
                    nv = sub(nv, xf)?;
                    if side != q {
                        asked = sub(asked, xf)?;
                    }
                    if xf < PAY_MIN || nv < NOTE_MIN + BEHIND_LEAST || asked < 0 {
                        ok = false;
                    }
                }
                let h = note(q, &mv[(249 - 33 * q) as usize..(282 - 33 * q) as usize], &mv[(66 - 33 * q) as usize..(99 - 33 * q) as usize], asked);
                due2 = [&[0x00][..], &h[..], &sm8(nv)].concat();
            } else {
                let p = if ba == 1 { SIDE_B } else { SIDE_A };
                let q = 3 - p;
                let mp = at8(&mv, 58 + 9 * p)?;
                let gp = if p == SIDE_B { sub(0, g)? } else { g };
                let asked = if gp > 0 { gp } else { 0 };
                let mut c = if gp < 0 { sub(0, gp)? } else { 0 };
                if c > mp {
                    c = mp;
                }
                c = add(c, fee)?;
                let mut due = sub(mp, c)?;
                if due < PAY_MIN {
                    c = add(c, due)?;
                    due = 0;
                }
                let ne: usize = if due >= PAY_MIN { 82 } else { 41 };
                if kind == KIND_POSITION_CLOSE && ob.len() == ne + 41 {
                    xf = at8(&ob, ne as i64 + 33)?;
                    if side == p {
                        due = sub(due, xf)?;
                        if due < PAY_MIN {
                            ok = false;
                        }
                    } else {
                        c = sub(c, xf)?;
                        if add(BEHIND_LEAST, c)? < NOTE_MIN {
                            ok = false;
                        }
                    }
                    if xf < PAY_MIN {
                        ok = false;
                    }
                }
                let h = note(q, &p33(&z32), &mv[(33 * p - 33) as usize..(33 * p) as usize], asked);
                due2 = [&[0x00][..], &h[..], &sm8(add(BEHIND_LEAST, c)?)].concat();
                if due >= PAY_MIN {
                    due2.extend([&[0x01][..], key_at(p), &sm8(due)].concat());
                }
            }
            if xf > 0 {
                due2.extend([&[0x01][..], &stater_key[..], &sm8(xf)].concat());
            }
            if ob != due2 {
                ok = false;
            }
        }
        Some(ok)
    }
}
