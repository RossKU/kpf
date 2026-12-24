//! Review A24H (docs/audit/REVIEW-A24H-colluding-sides.md): what a statement that nobody disputes can reach, where one
//! owner holds both sides, at the engine. No script is changed: a test named for a finding shows it as it is.
//!
//! - `auditA24H_1_*`: a note that asks 2^63 - 1 sompi makes every later note of its reserve fail, so another side is not
//!   paid the floor of its leg.
//! - `auditA24H_2_*`: the sort's out puts a stranger into a position whose leg no reader opens; a false close of it stands.
//! - `auditA24H_3_*`: a cut worth more than the notional said leaves one side a margin with no coins behind it.
//! - `auditA24H_4_*`: a ticket of one leg closes every leg of a position of 249 bytes.
#![allow(dead_code, unused_imports)]

mod stack;
#[path = "a24h/behind.rs"]
mod behind;
#[path = "a24h/out.rs"]
mod out;

use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_build as tb;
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
        Err(why) => {
            println!("the tool: {why}");
            // What the payer would write, were its sums not past 64 bits: the reserve that owes 1,000 KAS less.
            let mut less = r.s;
            less.owed -= 1_000 * KAS;
            less.basis -= 1_000 * KAS;
            let mut a = kpf_protocol::either::apply(&less, &an.s, &[leg], an.value as i64).expect("written");
            a.reserve.owed = a.reserve.owed.wrapping_add(1_000 * KAS);
            a.reserve.basis = a.reserve.basis.wrapping_add(1_000 * KAS);
            assert_eq!(a.to_key, 5 * KAS, "A's floor, which it is to be paid at once, called or not");
            let f = coin(&w.f, 132);
            let b = eb::apply_behind_as(&w.lib, &r, &an, &[leg], &a, &w.script("KpfResApplyLeftBilateral"), w.payer(&w.f, &f)).unwrap();
            refused_at("A's note", &b, &w.keys, 1);
            let sg = b.sign(&w.keys).unwrap();
            println!("the engine: {}", kpf_protocol::verify::verify(&sg.tx, &sg.entries).inputs.iter().filter_map(|i| i.clone().err()).collect::<Vec<_>>().join("; "));
            None
        }
    };
    // C's claim is paid its share of all R holds beyond the floors.
    let f = coin(&w.f, 133);
    let (b, sp) = eb::call_pay_behind(&w.lib, &r, &claim, &w.script("KpfResCallPayBilateral"), w.payer(&w.f, &f)).expect("a share");
    ok("C's share", &b, &w.keys);
    got_c += sp.paid;
    (got_a, got_c, sp.reserve.held, sp.reserve.floors())
}

#[test]
fn auditA24H_1_a_note_past_64_bits_keeps_another_side_from_its_floor() {
    let (a, c, held, floors) = a24h_1(i64::MAX);
    println!("2^63 - 1: A is paid {:?}, C {} KAS; R holds {} KAS, its floors {}", a, kas(c), kas(held), kas(floors));
    assert_eq!(a, None, "A's note is applied by no script: it has neither its floor nor a claim");
    assert_eq!(floors, 5 * KAS, "and A's floor stays in R for as long as C's claim stands");
    assert!(c >= 200 * KAS && held > 90 * KAS, "C, B's second key, has its share, and what is left waits with A's floor");
    // A lie the counts hold: A is paid its floor, as promise P1 of docs/DESIGN-RESERVE-SOUND.md says.
    let (a, c, held, _) = a24h_1(i64::MAX / 2);
    println!("2^62: A is paid {:?}, C {} KAS; R holds {} KAS", a, kas(c), kas(held));
    assert_eq!(a.unwrap().0, 5 * KAS);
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

#[test]
fn auditA24H_2_an_out_puts_a_stranger_into_a_position_no_reader_opens() {
    use out::*;
    let w = world();
    let (k, x, y) = (xk(&w.k), xk(&w.x), xk(&w.y));
    // K and X are the liar's keys. P: K long 10 at 10.00 against X. Q: K short 10 at 10.02 against Y, honest, whose order
    // carried the mark (the tool's default). Y is long.
    let (p, q) = pq(&w, &example());
    let (sx, bx) = (SIDE_B, p.b_key);
    assert_eq!((bx, q.a_key), (x, y));
    let (lp, lq) = (w.at(&p, 100), w.at(&q, 101));
    // X states a withdrawal of 0.1 KAS from P. Every number is true but the root after it: the leg with one push byte off.
    let (st, mut tk) = p.take(sx, 10_000_000, &[P10], T0, lp.value as i64).expect("a withdrawal");
    let mut after = p.bound_by(KIND_POSITION_WITHDRAW, sx, T0, &x);
    after.b_margin -= 10_000_000;
    let mut outs = st.outs.list().to_vec();
    assert_eq!(outs[0].to, after.hash(), "the position after, as an honest statement writes it");
    let mut bad = leg_bytes(&after.legs[0]);
    assert_eq!(bad[84], 0x08);
    bad[84] = 0x09;
    assert!(leg_read(&bad).is_none(), "no reader of the tool opens such a leg");
    let (root, fixed, h) = raw(&after, &bad);
    tk.rows.last_mut().unwrap().h = root;
    outs[0].to = h;
    let st = Statement { arg: tk.arg(), outs: Outs::of(&outs).unwrap(), ..st };
    let f = [fund_at(x, 110, crate::LANDED)];
    let b = tb::bilateral_state(&w.lib, &lp, &w.script("KpfBiState"), &st, &tk.said(), w.payer(&x, &f)).expect("built");
    let sg = ok(&w, "X's lie of the root", &b);
    let live = OLive { s: st, value: sg.tx.outputs[0].value, id: Some(w.oid), op: kaspa_consensus_core::tx::TransactionOutpoint { transaction_id: sg.tx.id(), index: 0 }, daa: crate::LANDED };
    let f = [fund_at(x, 111, crate::LANDED)];
    let sg = ok(&w, "applied, undisputed", &tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&x, &f)).unwrap());
    assert_eq!(sg.tx.outputs[0].script_public_key, hash_spk(&w.lib, &h));
    let lp = OLive { s: after.clone(), value: sg.tx.outputs[0].value, id: Some(w.oid), op: kaspa_consensus_core::tx::TransactionOutpoint { transaction_id: sg.tx.id(), index: 0 }, daa: 7_200 };

    // K takes itself out: X and Y face each other. Nobody asks Y.
    let (b, o) = w.out(&lp, &lq, Default::default(), 112).expect("the out");
    let (_, rfixed, rh) = raw(&o.r, &bad);
    let b = object_at(&w.lib, &b, 0, &h);
    let b = with_arg(&b, 2, 5, arg(bad.clone()));
    let b = set_spk(&w, &b, 0, &rh);
    let sg = ok(&w, "the out, signed by K alone", &b);
    assert_ne!(sg.tx.outputs[0].script_public_key, hash_spk(&w.lib, &o.r.hash()), "what a reader rebuilds of the out is not what stands");
    let mut enc = BilateralObj::Position(o.r.clone()).encode();
    let at = enc.windows(111).position(|z| z == &leg_bytes(&o.r.legs[0])[..]).unwrap();
    enc[at + 84] = 0x09;
    assert!(BilateralObj::decode(&enc).is_err(), "nor is a file of it read");
    let ym = if o.r.a_key == y { o.r.a_margin } else { o.r.b_margin };

    // X closes its side of R at 9.00 while the market is at 10: Y is long and has everything to lose.
    let side = if o.r.a_key == x { SIDE_A } else { SIDE_B };
    let t0 = (o.r.time_of(side).unwrap() + 99) / 100 * 100;
    let t0 = t0.max(sg.tx.lock_time as i64 / 100 * 100 + 100);
    let lr = OLive { s: o.r.clone(), value: sg.tx.outputs[0].value, id: Some(w.oid), op: kaspa_consensus_core::tx::TransactionOutpoint { transaction_id: sg.tx.id(), index: 0 }, daa: 7_900 };
    let (st, tk, _) = o.r.leave(side, &[P10 * 9 / 10], t0, lr.value as i64).expect("a close");
    let bound = o.r.bound_by(KIND_POSITION_CLOSE, side, t0, &x);
    let st = Statement { position: raw(&bound, &bad).2, ..st };
    let f = [fund_at(x, 113, t0 as u64)];
    let b = tb::bilateral_state(&w.lib, &lr, &w.script("KpfBiState"), &st, &tk.said(), w.payer(&x, &f)).expect("built");
    let b = object_at(&w.lib, &b, 0, &rh);
    let b = with_arg(&b, 1, 3, arg(rfixed.to_vec()));
    let form = [o.r.terms(), raw(&o.r, &bad).0.to_vec()].concat();
    let b = with_arg(&b, 1, 10, arg(form));
    let sg = ok(&w, "X's false close of R", &b);
    let live = OLive { s: st, value: sg.tx.outputs[0].value, id: Some(w.oid), op: kaspa_consensus_core::tx::TransactionOutpoint { transaction_id: sg.tx.id(), index: 0 }, daa: t0 as u64 + 10 };
    let f = [fund_at(x, 114, t0 as u64)];
    let sg = ok(&w, "applied", &tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&x, &f)).unwrap());
    let got = |key: &[u8; 32]| sg.tx.outputs.iter().filter(|z| z.script_public_key == p2pk_spk(key)).map(|z| z.value as i64).sum::<i64>();
    println!("Y brought {} KAS into R and is paid {} KAS; {} DAA from the first lie to the close's time; X's bond of {} KAS is back", kas(ym), kas(got(&y)), t0 - T0, kas(st.bond));
    assert_eq!(got(&y), 0);
    assert!(ym >= 9 * KAS);
    let _ = k;
}

/// The same door for a number: an ask below nothing, which a lie writes and the out carries, is read by no tool either.
#[test]
fn auditA24H_2_an_out_carries_an_ask_below_nothing() {
    use out::*;
    let w = world();
    let (mut p, q) = pq(&w, &example());
    p.b_counter_margin = -1;
    let (lp, lq) = (w.at(&p, 100), w.at(&q, 101));
    let o = kpf_protocol::sort::out_written(&shown(&lp), &shown(&lq), 0).unwrap();
    let b = w.out_as(&lp, &lq, &o, Default::default(), kpf_protocol::sort::out_lock(&lp, &lq), 102);
    ok(&w, "the out of an ask of -1", &b);
    assert!(o.r.check().is_err() && BilateralObj::decode(&BilateralObj::Position(o.r.clone()).encode()).is_err(), "{:?}", o.r.check());
}

// ================================================================ 3. a cut worth more than the notional said

#[test]
fn auditA24H_3_a_side_is_sold_whose_margin_has_no_coins() {
    use out::*;
    let w = world();
    let (a, b2) = (xk(&w.k), xk(&w.x));
    let mut p = w.matched(&w.m1, &a, &b2, 10 * SC, P10, true);
    (p.a_margin, p.b_margin) = (100 * KAS, 100 * KAS);
    let lp = w.at(&p, 100);
    let held = lp.value as i64;
    // A's part of one unit, worth 10 KAS. Its row says a notional of 5 KAS where the position has 100.
    let (st, mut tk) = p.take_cut(SIDE_A, 0, 1, SC, &[P10], T0, held).expect("a part");
    let (piece, n) = (10 * KAS, 5 * KAS);
    let row = tk.rows.last_mut().unwrap();
    row.wa = n;
    // KpfBiState's own arithmetic.
    let mk = n - piece;
    let up = |v: i64| (v / n) * mk + ((v % n) * mk + n - 1) / n;
    let mo = p.b_margin;
    let mut f = mo - (mo / n) * mk - ((mo % n) * mk + n - 1) / n;
    f = f.min(p.pot() - 20_000_000);
    let mut after = p.bound_by(KIND_POSITION_WITHDRAW, SIDE_A, T0, &a);
    after.legs[0].size -= SC;
    (after.a_counter_margin, after.b_counter_margin) = (up(p.a_counter_margin), up(p.b_counter_margin));
    after.b_margin -= f;
    let outs = Outs::of(&[Paid { key: false, to: after.hash(), value: held - f }, Paid { key: true, to: b2, value: f }]).unwrap();
    let st = Statement { arg: tk.arg(), outs, ..st };
    let fu = [fund_at(a, 110, crate::LANDED)];
    let sg = ok(&w, "a part whose piece is above the notional", &tb::bilateral_state(&w.lib, &lp, &w.script("KpfBiState"), &st, &tk.said(), w.payer(&a, &fu)).unwrap());
    let live = OLive { s: st, value: sg.tx.outputs[0].value, id: Some(w.oid), op: kaspa_consensus_core::tx::TransactionOutpoint { transaction_id: sg.tx.id(), index: 0 }, daa: crate::LANDED };
    let fu = [fund_at(a, 111, crate::LANDED)];
    let sg = ok(&w, "applied, undisputed", &tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&a, &fu)).unwrap());
    let i = sg.tx.outputs.iter().position(|z| z.script_public_key == hash_spk(&w.lib, &after.hash())).unwrap();
    let pos = OLive { s: after.clone(), value: sg.tx.outputs[i].value, id: Some(w.oid), op: kaspa_consensus_core::tx::TransactionOutpoint { transaction_id: sg.tx.id(), index: i as u32 }, daa: 7_200 };
    println!("A's margin {} KAS, B's {} KAS, the coins there {} KAS", kas(after.a_margin), kas(after.b_margin), kas(pos.value as i64));
    assert!(after.a_margin == 100 * KAS && after.b_margin < 0 && (pos.value as i64) < KAS);
    // The script that sells a side asks that the coins hold the two margins' sum, and takes it.
    let o = BilateralOffer { h: after.offer_hash(SIDE_A).unwrap(), key: a, side: SIDE_A, base: after.a_margin, price: 100 * KAS, gift: 0, to: [0; 32], expiry: 0 };
    let note = OLive { s: o, value: 20_000_000, id: Some(w.oid), op: op(120), daa: 7_200 };
    let y = xk(&w.y);
    let fu = [fund_at(y, 121, 12_000)];
    let (b, _) = tb::bilateral_offer_take(&w.lib, &pos, &note, &w.script("KpfOfferTakeBilateral"), y, 0, w.payer(&y, &fu)).expect("built");
    let sg = ok(&w, "A's side bought for 100 KAS", &b);
    let to_a: i64 = sg.tx.outputs.iter().filter(|z| z.script_public_key == p2pk_spk(&a)).map(|z| z.value as i64).sum();
    assert!(to_a >= 100 * KAS);
    // What stands in the way is the tool: it reads no position with a margin below nothing.
    assert!(BilateralObj::decode(&BilateralObj::Position(after).encode()).is_err());
}

// ================================================================ 4. a ticket of one leg on several, 249 bytes

#[test]
fn auditA24H_4_a_ticket_of_one_leg_closes_every_leg_behind_a_reserve() {
    use behind::*;
    use kpf_protocol::exit;
    let w = world();
    let m2 = CMarket::testnet(w.cid.as_bytes(), [0xc1; 32]);
    let t2 = BilateralTerms { market: m2.id(), price_max: m2.p.price_max, ..w.tpl() };
    let marked = |o: EitherOrder, k: u8| EitherOrder { direction: o.direction + 10, seed: [k; 8], ..o };
    let in2 = |o: EitherOrder| EitherOrder { tpl: known(t2.bytes()), ..o };
    let o = open(&w, &w.b, 400 * KAS, 100);
    let n = 10 * SC;
    // A, in the position, long 10 in each of two markets against B behind its reserve; merged.
    let l = place(&w, &marked(order(&w, &w.a, None, 1, n, P10, 40 * KAS, true), 1), 101);
    let s = place(&w, &marked(order(&w, &w.b, Some(&o), 2, n, P10, 0, true), 2), 102);
    let e1 = enter(&w, &l, &s, None, Some(&o), n, P10);
    let o = Opened { r: e1.rb.clone().unwrap(), seed: o.seed };
    let l = place(&w, &marked(in2(order(&w, &w.a, None, 1, n, P10, 40 * KAS, true)), 3), 103);
    let s = place(&w, &marked(in2(order(&w, &w.b, Some(&o), 2, n, P10, 0, true)), 4), 104);
    let e2 = enter_in(&w, &t2, &l, &s, None, Some(&o), 1, n, P10);
    let f = coin(&w.f, 105);
    let (b, m) = eb::merge_behind(&w.lib, &e1.pos, &e2.pos, &w.script("KpfBiMergeBehind"), By::Nobody, w.payer(&w.f, &f)).expect("a merge");
    let sg = ok("merged", &b, &w.keys);
    let pos = find(&w, &sg, &m.hash(), m, 6_100);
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
    let sg = ok("a stranger closes both legs through the ticket of one", &b, &w.keys);
    let live = nth(&sg, 0, st, crate::LANDED);
    let f = coin(&w.f, 108);
    let sa = ok("applied", &tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.f, &f)).unwrap(), &w.keys);
    println!("A had 10 in a market at 9 and 10 in one at 11: both are closed, A is paid {} KAS, the stranger its fee of {}", kas(paid(&sa, &xk(&w.a))), kas(fee));
    find(&w, &sa, &e.note.hash(), e.note, 6_600);
}

fn i9(v: i64) -> Vec<u8> {
    [&[0x08u8][..], &v.to_le_bytes()[..]].concat()
}

fn arg(v: Vec<u8>) -> Arg {
    kpf_protocol::tx::bv(&v)
}
