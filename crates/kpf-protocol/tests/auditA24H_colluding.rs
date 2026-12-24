//! Review A24H (docs/audit/REVIEW-A24H-colluding-sides.md): what a statement that nobody disputes can reach, where one
//! owner holds both sides, at the engine. Each test keeps the attack of its finding and shows it closed ("Fixed"), beside a
//! control that is taken.
//!
//! - `auditA24H_1_*`: a note that asks 2^63 - 1 sompi leaves another side its floor and its claim (every payer:
//!   `a24h/liars.rs`, run by `auditA24C_reserves.rs`).
//! - `auditA24H_2_*`: the sort's out carries no leg that no reader opens and no ask below nothing.
//! - `auditA24H_3_*`: a cut's piece is no more than the notional said.
//! - `auditA24H_4_*`: a ticket of one leg closes no other, on 249 bytes.
#![allow(dead_code, unused_imports, non_snake_case)]

mod stack;
#[path = "a24h/behind.rs"]
mod behind;
#[path = "a24h/out.rs"]
mod out;

use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_build as tb;
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::blake2b;
use kpf_protocol::cross::{SIDE_A, SIDE_B};
use kpf_protocol::either::*;
use kpf_protocol::either_build as eb;
use kpf_protocol::oracle_build::{OBuilt, OLive, OPlan, OSigned};
use kpf_protocol::thin::{leg_bytes, leg_read, Out as Paid, Outs, PosWithdraw, Statement, KIND_POSITION_CLOSE, KIND_POSITION_WITHDRAW};
use kpf_protocol::thin_build::hash_spk;
use kpf_protocol::tx::{p2pk_spk, Arg};

const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
const P10: i64 = 1_000_000_000;
const T0: i64 = 6_500;
const LANDED: u64 = 6_510;

fn p33(h: &[u8; 32]) -> Vec<u8> {
    [&[0x20u8][..], &h[..]].concat()
}
fn kas(v: i64) -> f64 {
    v as f64 / 1e8
}

// ================================================================ 1. a note of 2^63 - 1

/// R, B's reserve of 300 KAS, faces A (10 at 10, honest) and C (20 at 10, B's second key). B closes C's position by a
/// statement whose note asks `lie`, which nobody disputes. A then closes at 14, due 40 KAS. What A is paid at once of
/// it, or `None` where its note is taken by no script; what C is paid; what R holds after.
fn a24h_1(lie: i64) -> (Option<(i64, i64)>, i64, i64, i64) {
    use behind::*;
    let w = world();
    let o = open(&w, &w.b, 300 * KAS, 100);
    let (na, nc) = (10 * SC, 20 * SC);
    let l = place(&w, &order(&w, &w.a, None, 1, na, P10, 50 * KAS, true), 101);
    let s = place(&w, &order(&w, &w.b, Some(&o), 2, na, P10, 0, true), 102);
    let ea = enter(&w, &l, &s, None, Some(&o), na, P10);
    let o = Opened { r: ea.rb.clone().unwrap(), seed: o.seed };
    let l = place(&w, &order(&w, &w.c, None, 1, nc, P10, 40 * KAS, true), 103);
    let s = place(&w, &order(&w, &w.b, Some(&o), 2, nc, P10, 0, true), 104);
    let ec = enter(&w, &l, &s, None, Some(&o), nc, P10);
    let r = ec.rb.clone().unwrap();

    // B states the close of its own side at the entry's price, where C gains nothing, and a note that asks `lie`. B's bond
    // counts no ask of its own reserve.
    let (st, tk, e) = ec.pos.s.ends_by(KIND_POSITION_CLOSE, SIDE_B, &[P10], T0, ec.pos.value as i64).expect("a close");
    let note = EitherNote { asked: lie, ..e.note };
    let mut v = st.outs.list().to_vec();
    v[0].to = note.hash();
    let st = Statement { outs: Outs::of(&v).unwrap(), ..st };
    let f = coin(&w.b, 110);
    let b = eb::state_behind(&w.lib, &ec.pos, &w.script("KpfBiStateBehind"), &st, &tk.said(), SIDE_B, lie, w.payer(&w.b, &f)).expect("built");
    let sg = ok("the lie stated", &b, &w.keys);
    let live = nth(&sg, 0, st, LANDED);
    let f = coin(&w.f, 111);
    let sa = ok("nobody disputes it", &tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.f, &f)).unwrap(), &w.keys);
    let cn = find(&w, &sa, &note.hash(), note, 6_600);
    let (sg, a) = apply(&w, &r, &cn, Some(&w.tpl().leg(nc, P10)), 112);
    let mut got_c = paid(&sg, &xk(&w.c));
    println!("the note asks {lie}: R is called, owes {}, B's bond was {} KAS and comes back", a.reserve.owed, kas(st.bond));
    let mut r = find(&w, &sg, &a.reserve.hash(), a.reserve, 6_700);
    let (claim, _) = a.claim.expect("the rest is a claim");
    let claim = find(&w, &sg, &claim.hash(), claim, 6_700);

    // A's own close, at the true price of 14.
    let (an, _, _) = end(&w, &ea.pos, KIND_POSITION_CLOSE, SIDE_A, P10 * 14 / 10, 120);
    assert_eq!(an.s.asked, 40 * KAS);
    let leg = w.tpl().leg(na, P10);
    let got_a = match eb::apply_behind(&w.lib, &r, &an, &[leg], &w.script("KpfResApplyLeftBilateral"), w.payer(&w.f, &coin(&w.f, 130))) {
        Ok(_) => {
            let (sg, a) = apply(&w, &r, &an, Some(&leg), 131);
            r = find(&w, &sg, &a.reserve.hash(), a.reserve, 6_800);
            // The rest of A's gain is a claim, paid its share.
            let (cn, _) = a.claim.expect("a claim");
            let cn = find(&w, &sg, &cn.hash(), cn, 6_800);
            let (b, sp) = eb::call_pay_behind(&w.lib, &r, &cn, &w.script("KpfResCallPayBilateral"), w.payer(&w.f, &coin(&w.f, 134))).expect("A's share");
            let sg = ok("A's share", &b, &w.keys);
            r = find(&w, &sg, &sp.reserve.hash(), sp.reserve, 6_900);
            Some((a.to_key, sp.paid))
        }
        Err(why) => panic!("the tool: {why}"),
    };
    // C's claim is paid its share of all R holds beyond the floors.
    let f = coin(&w.f, 133);
    let (b, sp) = eb::call_pay_behind(&w.lib, &r, &claim, &w.script("KpfResCallPayBilateral"), w.payer(&w.f, &f)).expect("a share");
    ok("C's share", &b, &w.keys);
    got_c += sp.paid;
    (got_a, got_c, sp.reserve.held, sp.reserve.floors())
}

#[test]
fn auditA24H_1_a_note_past_64_bits_leaves_another_side_its_floor_and_claim() {
    for lie in [i64::MAX, i64::MAX / 2] {
        let (a, c, held, _) = a24h_1(lie);
        println!("{lie}: A is paid {a:?}, C {} KAS; R holds {} KAS", kas(c), kas(held));
        let (floor, rest) = a.expect("A's note is applied");
        assert_eq!((floor, floor + rest), (5 * KAS, 40 * KAS), "its floor at once, and its gain whole");
    }
}

// ================================================================ 2. the sort's out into a leg nobody reads

/// Input `i`, an object, of the state `h`.
fn object_at(lib: &[u8; 32], b: &OBuilt, i: usize, h: &[u8; 32]) -> OBuilt {
    let mut c = b.clone();
    c.entries[i].script_public_key = hash_spk(lib, h);
    match &mut c.plans[i] {
        OPlan::Contract { redeem, .. } => *redeem = kpf_protocol::thin_artifacts::kit().object(lib, h),
        _ => panic!("input {i} is not an object"),
    }
    c
}

/// The fixed part's hash and the state of the position `x` with the one leg's bytes `leg`.
fn raw(x: &Bilateral, leg: &[u8]) -> ([u8; 32], [u8; 32], [u8; 32]) {
    let root = blake2b(&[&[0u8; 32][..], leg].concat());
    let fixed = blake2b(&[x.terms(), p33(&root)].concat());
    (root, fixed, blake2b(&[p33(&fixed), x.moving()].concat()))
}

/// X's withdrawal of 0.1 KAS from P, true but for the root it writes (`root`), stated and applied undisputed: P after it.
fn withdrawn_to(w: &out::W, lp: &OLive<Bilateral>, x: [u8; 32], root: Option<[u8; 32]>) -> OLive<Bilateral> {
    use out::*;
    let (st, mut tk) = lp.s.take(SIDE_B, 10_000_000, &[P10], T0, lp.value as i64).expect("a withdrawal");
    let mut after = lp.s.bound_by(KIND_POSITION_WITHDRAW, SIDE_B, T0, &x);
    after.b_margin -= 10_000_000;
    let mut outs = st.outs.list().to_vec();
    assert_eq!(outs[0].to, after.hash(), "the position after, as an honest statement writes it");
    if let Some(root) = root {
        tk.rows.last_mut().unwrap().h = root;
        outs[0].to = blake2b(&[p33(&blake2b(&[after.terms(), p33(&root)].concat())), after.moving()].concat());
    }
    let to = outs[0].to;
    let st = Statement { arg: tk.arg(), outs: Outs::of(&outs).unwrap(), ..st };
    let f = [fund_at(x, 110, crate::LANDED)];
    let sg = ok(w, "X's withdrawal", &tb::bilateral_state(&w.lib, lp, &w.script("KpfBiState"), &st, &tk.said(), w.payer(&x, &f)).expect("built"));
    let live = object(w, &sg, 0, st, crate::LANDED);
    let f = [fund_at(x, 111, crate::LANDED)];
    let sg = ok(w, "applied, undisputed", &tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&x, &f)).unwrap());
    assert_eq!(sg.tx.outputs[0].script_public_key, hash_spk(&w.lib, &to));
    object(w, &sg, 0, after, 7_200)
}
fn object<T>(w: &out::W, sg: &OSigned, i: usize, s: T, daa: u64) -> OLive<T> {
    OLive { s, value: sg.tx.outputs[i].value, id: Some(w.oid), op: kaspa_consensus_core::tx::TransactionOutpoint { transaction_id: sg.tx.id(), index: i as u32 }, daa }
}

/// The attack: K and X are the liar's keys, Y is honest. X writes into P a leg with one push byte off, which nobody disputes
/// and no reader opens, and K alone sends the out that puts Y beside it. The lie still stands on P, the liar's own; the out
/// refuses it. The same out of the same withdrawal told true is taken.
#[test]
fn auditA24H_2_an_out_carries_no_leg_a_reader_does_not_open() {
    use out::*;
    let w = world();
    let x = xk(&w.x);
    let (p, q) = pq(&w, &example());
    let (lp, lq) = (w.at(&p, 100), w.at(&q, 101));
    let good = leg_bytes(&p.legs[0]);
    for (at, wrong) in [(0, 0), (84, 0x09), (93, 0x07), (102, 0x4c)] {
        let mut leg = good.clone();
        if at > 0 {
            leg[at] = wrong;
            assert!(leg_read(&leg).is_none(), "no reader of the tool opens such a leg");
        }
        let root = blake2b(&[&[0u8; 32][..], &leg].concat());
        let lp = withdrawn_to(&w, &lp, x, (at > 0).then_some(root));
        let (b, o) = w.out(&lp, &lq, Default::default(), 112).expect("the out");
        if at == 0 {
            ok(&w, "the control: the out of a true withdrawal", &b);
            continue;
        }
        let b = object_at(&w.lib, &b, 0, &raw(&lp.s, &leg).2);
        let b = with_arg(&b, 2, 5, arg(leg.clone()));
        let b = set_spk(&w, &b, 0, &raw(&o.r, &leg).2);
        refused_at(&w, &format!("the leg's byte {at}"), &b, 2);
    }
}

/// An ask below nothing, from the lie that wrote it to the out. X states a cut of P whose piece is worth twice the notional
/// it says; K's margin in P is nothing, so nothing is paid and both margins stay sound: only the asks fall below nothing.
/// Before the fixes both steps were taken (seen with the scripts of `c528e6d1`). Now the statement is refused (A24H-3), and
/// so is the out of a position that has such an ask however it came there (A24H-2).
#[test]
fn auditA24H_2_an_ask_below_nothing_is_neither_written_nor_carried() {
    use out::*;
    let w = world();
    let x = xk(&w.x);
    let mut c = example();
    (c.up, c.uq, c.mkp, c.mx) = (11 * SC, 10 * SC, 0, 40 * KAS);
    let (p, q) = pq(&w, &c);
    let (lp, lq) = (w.at(&p, 100), w.at(&q, 101));
    let (s, after) = cut_said(&p, SIDE_B, SC, 5 * KAS, x);
    assert!(after.b_counter_margin < 0 && after.a_margin == 0 && after.b_margin == 40 * KAS);
    let f = [fund_at(x, 110, crate::LANDED)];
    let stated = tb::bilateral_state(&w.lib, &lp, &w.script("KpfBiState"), &s.0, &s.1.said(), w.payer(&x, &f)).expect("built");
    let written = accepted(&w, &stated);
    let lp = OLive { s: after.clone(), daa: 7_200, op: op(140), ..lp };
    let o = kpf_protocol::sort::out_written(&shown(&lp), &shown(&lq), 0).unwrap();
    let lock = kpf_protocol::sort::out_lock(&lp, &lq);
    let out = |p: &OLive<Bilateral>, q: &OLive<Bilateral>| {
        let o = kpf_protocol::sort::out_written(&shown(p), &shown(q), 0).unwrap();
        w.out_as(p, q, &o, Default::default(), kpf_protocol::sort::out_lock(p, q), 102)
    };
    let carried = accepted(&w, &out(&lp, &lq));
    assert_eq!((written, carried), (false, false), "the lie written, and the out that carries it to Y");
    assert!(kpf_protocol::sort::out_refusal(&shown(&lp), &shown(&lq), lock, Default::default(), 0).is_some_and(|m| m.contains("A24H-2")));
    assert!(BilateralObj::decode(&BilateralObj::Position(o.r).encode()).is_err(), "what Y would stand in is read by no tool");
    // At nothing the out is taken; a sompi below it is not. (Y's is carried as a piece, rounded up: a sompi below nothing is
    // nothing in R.) X's ask in P, and Y's in Q, where Q is the liar's and X honest.
    let (p, q) = pq(&w, &example());
    for (ax, ay, taken) in [(0, 0, true), (0, -1, true), (-1, 0, false), (0, -KAS, false)] {
        let (mut p, mut q) = (p.clone(), q.clone());
        (p.b_counter_margin, q.a_counter_margin) = (ax, ay);
        let b = out(&w.at(&p, 150), &w.at(&q, 151));
        if taken { ok(&w, "asks of nothing", &b); } else { refused_at(&w, &format!("asks of {ax} and {ay}"), &b, 2); }
    }
}

/// `v` scaled to `(n - w) / n` as the state scripts scale it, whatever `n` and `w` are.
fn cut_as_scripts(v: i64, n: i64, w: i64) -> i64 {
    let k = n / 2_147_483_648 + 1;
    let nk = n / k;
    let mk = ((n - w + k - 1) / k).min(nk);
    (v / nk) * mk + ((v % nk) * mk + nk - 1) / nk
}

/// `KpfBiState`'s own arithmetic of a cut of `u` units of the one leg of `p` by `side`'s own key, at the entry's price, whose
/// row says the notional `n`: the statement and the position after it. Nothing is checked.
fn cut_said(p: &Bilateral, side: i64, u: i64, n: i64, key: [u8; 32]) -> ((Statement, PosWithdraw), Bilateral) {
    let mut roomy = p.clone();
    (roomy.a_margin, roomy.b_margin) = (p.a_margin + 1_000 * KAS, p.b_margin + 1_000 * KAS);
    let held = p.pot();
    let (st, mut tk) = roomy.take_cut(side, 0, 1, u, &[p.legs[0].entry], T0, roomy.pot()).expect("a part");
    tk.rows.last_mut().unwrap().wa = n;
    let w = worth(u, p.legs[0].entry, SC);
    let up = |v: i64| cut_as_scripts(v, n, w);
    let mo = if side == SIDE_A { p.b_margin } else { p.a_margin };
    let f = (mo - up(mo)).min(held - 20_000_000);
    let f = if f < 10_000_000 { 0 } else { f };
    let mut after = p.bound_by(KIND_POSITION_WITHDRAW, side, T0, &key);
    after.legs[0].size -= u;
    (after.a_counter_margin, after.b_counter_margin) = (up(p.a_counter_margin), up(p.b_counter_margin));
    if side == SIDE_A { after.b_margin -= f } else { after.a_margin -= f }
    let mut v = vec![Paid { key: false, to: after.hash(), value: held - f }];
    if f > 0 {
        v.push(Paid { key: true, to: if side == SIDE_A { p.b_key } else { p.a_key }, value: f });
    }
    let bond = p.bond_of(side);
    let position = p.bound_by(KIND_POSITION_WITHDRAW, side, T0, &key).hash();
    ((Statement { position, arg: tk.arg(), outs: Outs::of(&v).unwrap(), bond, held, ..st }, tk), after)
}

// ================================================================ 3. a cut worth more than the notional said

/// The part of the finding: A's piece of 10 KAS of a notional said to be 5 pays B more than its margin and leaves A one with
/// no coins behind it. Refused now, exact: a notional of the piece is taken, and a sompi below it is not.
#[test]
fn auditA24H_3_a_cut_above_the_notional_said_is_refused() {
    use out::*;
    let w = world();
    let a = xk(&w.k);
    let mut p = w.matched(&w.m1, &a, &xk(&w.x), 10 * SC, P10, true);
    (p.a_margin, p.b_margin) = (100 * KAS, 100 * KAS);
    let lp = w.at(&p, 100);
    for (n, taken) in [(100 * KAS, true), (10 * KAS, true), (10 * KAS - 1, false), (5 * KAS, false)] {
        let (s, after) = cut_said(&p, SIDE_A, SC, n, a);
        assert_eq!(after.a_margin.min(after.b_margin) >= 0 && after.a_counter_margin >= 0, taken, "{after:?}");
        let f = [fund_at(a, 110, crate::LANDED)];
        let b = tb::bilateral_state(&w.lib, &lp, &w.script("KpfBiState"), &s.0, &s.1.said(), w.payer(&a, &f)).expect("built");
        if taken { ok(&w, "a cut", &b); } else { refused_at(&w, &format!("a piece of 10 KAS of {n}"), &b, 1); }
    }
}

/// The same of a mark that cuts, on 249 bytes, of one leg and of two: A cuts one unit, worth 10 KAS, of its leg.
#[test]
fn auditA24H_3_a_mark_that_cuts_above_the_notional_said_is_refused() {
    use behind::*;
    let w = world();
    let (one, two) = two_markets(&w);
    for pos in [one, two] {
        let held = pos.value as i64;
        let several = pos.s.x.legs.len() > 1;
        let f = coin(&w.a, 120);
        let s = w.script(pos.s.named("KpfBiStateBehind"));
        let (_, st, tk, m) = if several { eb::part_legs_behind(&w.lib, &pos, &s, SIDE_A, 0, 1, SC, &[P10, P10], T0, None, w.payer(&w.a, &f)) } else { eb::part_behind(&w.lib, &pos, &s, SIDE_A, 0, SC, P10, T0, None, w.payer(&w.a, &f)) }.expect("a part");
        let (whole, piece, honest) = (tk.rows.last().unwrap().wa, 10 * KAS, st);
        assert_eq!(st.outs.list()[0].to, m.next.hash(), "the model's own position after");
        for (n, taken) in [(whole, true), (piece, true), (piece - 1, false), (5 * KAS, false)] {
            let mut tk = tk.clone();
            tk.rows.last_mut().unwrap().wa = n;
            let up = |v: i64| cut_as_scripts(v, n, piece);
            let mut next = m.next.clone();
            (next.x.a_counter_margin, next.x.b_counter_margin) = (up(pos.s.x.a_counter_margin), up(pos.s.x.b_counter_margin));
            if n == whole {
                let asks = |e: &Either| (e.x.a_counter_margin, e.x.b_counter_margin);
                assert_eq!(asks(&next), asks(&m.next), "the honest cut of {:?} by {piece} of {n}", asks(&pos.s));
            }
            let st = Statement { arg: tk.arg(), outs: Outs::mark_paying(next.hash(), m.value, None), ..st };
            if n == whole {
                assert_eq!(st.hash(), honest.hash(), "the honest statement");
            }
            assert_eq!((st.held, m.paid), (held, 0));
            let b = eb::state_behind(&w.lib, &pos, &s, &st, &tk.said(), m.behind, 0, w.payer(&w.a, &f)).expect("built");
            let what = format!("{} leg(s), a piece of 10 KAS of {n}", pos.s.x.legs.len());
            if taken { ok(&what, &b, &w.keys); } else { refused_at(&what, &b, &w.keys, 1); }
        }
    }
}

// ================================================================ 4. a ticket of one leg on several, 249 bytes

/// A, in the position, long 10 in each of two markets against B behind its reserve: the first alone, and the two merged.
fn two_markets(w: &behind::W) -> (OLive<Either>, OLive<Either>) {
    use behind::*;
    let m2 = CMarket::testnet(w.cid.as_bytes(), [0xc1; 32]);
    let t2 = BilateralTerms { market: m2.id(), price_max: m2.p.price_max, ..w.tpl() };
    let marked = |o: EitherOrder, k: u8| EitherOrder { direction: o.direction + 10, seed: [k; 8], ..o };
    let in2 = |o: EitherOrder| EitherOrder { tpl: known(t2.bytes()), ..o };
    let o = open(w, &w.b, 400 * KAS, 100);
    let n = 10 * SC;
    // A, in the position, long 10 in each of two markets against B behind its reserve; merged.
    let l = place(w, &marked(order(w, &w.a, None, 1, n, P10, 40 * KAS, true), 1), 101);
    let s = place(w, &marked(order(w, &w.b, Some(&o), 2, n, P10, 0, true), 2), 102);
    let e1 = enter(w, &l, &s, None, Some(&o), n, P10);
    let o = Opened { r: e1.rb.clone().unwrap(), seed: o.seed };
    let l = place(w, &marked(in2(order(w, &w.a, None, 1, n, P10, 40 * KAS, true)), 3), 103);
    let s = place(w, &marked(in2(order(w, &w.b, Some(&o), 2, n, P10, 0, true)), 4), 104);
    let e2 = enter_in(w, &t2, &l, &s, None, Some(&o), 1, n, P10);
    let f = coin(&w.f, 105);
    let (b, m) = eb::merge_behind(&w.lib, &e1.pos, &e2.pos, &w.script("KpfBiMergeBehind"), By::Nobody, w.payer(&w.f, &f)).expect("a merge");
    let sg = ok("merged", &b, &w.keys);
    let pos = find(w, &sg, &m.hash(), m, 6_100);
    (e1.pos, pos)
}

#[test]
fn auditA24H_4_a_ticket_of_one_leg_closes_no_other_behind_a_reserve() {
    use behind::*;
    let w = world();
    let (_, pos) = two_markets(&w);
    assert_eq!(pos.s.x.legs.len(), 2);

    // A's stop: leg 1 at or below 9.5, the whole of it. The first market falls to 9, the second stands at 11.
    let fee = 20_000_000;
    let nt = ticket(&w, &pos, SIDE_A, P10 * 95 / 100, 0, fee, KAS, 106);
    let prices = [P10 * 9 / 10, P10 * 11 / 10];
    let me = xk(&w.w);
    let held = pos.value as i64;
    let said_no = pos.s.exit_by(SIDE_A, &prices, T0, held, me, &nt.s, None).expect_err("the tool and KpfBiStateLegsBehind ask the leg out");
    println!("the tool: {said_no}");
    // The close of both legs, as the end's rule writes it with the ticket's fee.
    let rows = pos.s.x.trace_without_at(&prices, 0, T0);
    let on = pos.s.bound_by(KIND_POSITION_CLOSE, SIDE_A, T0, &me);
    let e = on.ended(KIND_POSITION_CLOSE, SIDE_A, 0, &rows, &me, held).unwrap();
    let e = on.exit_end(&e, SIDE_A, fee).unwrap();
    let tk = PosWithdraw { side: SIDE_A, amount: e.fee, rows, skip: 0, leave: None };
    let mut list = pos.s.end_outs(&e).list().to_vec();
    list.push(Paid { key: true, to: me, value: fee });
    let outs = Outs::of(&list).unwrap();
    assert!(on.end_right(KIND_POSITION_CLOSE, &tk, &me, &outs, held), "disputed, its end is answered RIGHT");
    let bond = pos.s.bond_of_end_shown(KIND_POSITION_CLOSE, SIDE_A, e.note.side, e.note.asked, &me, None);
    let st = Statement { position: on.hash(), dispute_period: pos.s.x.dispute_period, max_delay: pos.s.x.t.late_daa, kind: KIND_POSITION_CLOSE, t0: T0, arg: tk.arg(), outs, bond, stater_key: me, held };
    // KpfBiStateBehind, the script of one leg, is shown the root and the mark of several legs after it: 131 bytes of form,
    // which hash to the fixed part. (The builder names the script by the count of legs: built of one, then shown the two.)
    let mut one = pos.clone();
    one.s.x.legs.truncate(1);
    let f = coin(&w.w, 107);
    let b = eb::state_behind_note(&w.lib, &one, &w.script("KpfBiStateBehind"), &st, &tk.said(), e.note.side, e.note.asked, None, Some(&nt), w.payer(&w.w, &f)).expect("built");
    let b = set_object(&w, &b, 0, &pos.s.hash());
    let b = with_arg(&b, 1, 3, arg(pos.s.fixed().to_vec()));
    let b = with_arg(&b, 1, 4, arg(pos.s.moving()));
    let form = [pos.s.x.terms(), pos.s.x.legs_root().to_vec(), i9(34)].concat();
    assert_eq!(form.len(), 131);
    let b = with_arg(&b, 1, 10, arg(form));
    let b = with_arg(&b, 1, 15, arg(nt.s.xn_249(&pos.s)));
    refused_at("a stranger closes both legs through the ticket of one", &b, &w.keys, 1);
    // The control: the ticket takes its own leg out, by the script of several legs.
    let f = coin(&w.w, 108);
    let (b, ..) = eb::ticket_out_legs_behind(&w.lib, &pos, &nt, &w.script(pos.s.named("KpfBiStateBehind")), SIDE_A, &prices, T0, me, None, w.payer(&w.w, &f)).expect("the leg out");
    ok("the ticket's own leg leaves", &b, &w.keys);
}

fn i9(v: i64) -> Vec<u8> {
    [&[0x08u8][..], &v.to_le_bytes()[..]].concat()
}

fn arg(v: Vec<u8>) -> Arg {
    kpf_protocol::tx::bv(&v)
}
