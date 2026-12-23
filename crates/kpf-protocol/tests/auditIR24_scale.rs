//! Review IR24 (docs/audit/REVIEW-IR24-legout-fixes.md): a scale or a cut a stater writes into a part, a leg out or a
//! step past what any leg has, at the engine and in the model. The world and the steps are `auditIR23_legout.rs`'s,
//! copied; IR24's own helpers and tests follow them.
//!
//! - `ir24_1_the_review_step_and_leg_out_183`: the review's two statements on the 183 form, a step of A's leg 1 with a
//!   scale and a cut of 10^18 and a leg out of leg 2 of three with a scale and units of 10^18, their outputs as
//!   `KpfBiState` computes them: refused by `KpfBiState` and by the model; judged without a panic, their end answered by
//!   neither verdict and row k named; at the engine, held as a library written before would hold them, point 0 disputed,
//!   its answer refused both ways, and row k answered WRONG on that dispute.
//! - `ir24_1_the_scale_and_the_cut_183`: an honest step of one leg, its said scale made `SCALE_MAX` (taken, its end
//!   answered WRONG), `SCALE_MAX` + 1, nothing or below nothing, or its cut below nothing (each refused by the script and
//!   by the model).
//! - `ir24_1_the_scale_and_the_cut_249`: the same of a step of one leg behind a reserve (`KpfBiStateBehind`), of a step of
//!   two legs and of a leg out of two (`KpfBiStateLegsBehind`), the asks nothing so that the outputs do not hang on the
//!   piece; and a step of 10^18 units at a scale of 10^18 judged at its row 1, as on the 183 form.
//! - `ir24_1_the_model_judges_every_number_without_a_panic`: statements of every kind on both forms with numbers at the
//!   edges of 64 bits in what the stater writes: the model's verdicts made, none panics, and an end answered by neither
//!   verdict is named at a row or at point 0.

#![allow(dead_code)]

use std::cell::RefCell;
use std::collections::BTreeMap;

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_build::{self as tb};
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::blake2b;
use kpf_protocol::cross::{XLeg, XTerms, SIDE_A, SIDE_B};
use kpf_protocol::either::*;
use kpf_protocol::either_build::{self as eb, Behind};
use kpf_protocol::oracle_build::{OBuilt, OLive, OSigned};
use kpf_protocol::reserve::{Head, Reserve};
use kpf_protocol::state::{LONG, SCALE_MAX, SHORT};
use kpf_protocol::thin_build::{hash_spk, Anchor, LibScript, Payer};
use kpf_protocol::tx::{KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

mod stack;

const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
/// 10 KAS a unit.
const P10: i64 = 1_000_000_000;
const T0: i64 = 6_500;
const LANDED: u64 = 6_510;
const DISPUTED: u64 = 6_520;
/// The project's budget of the engine's 244 stack items.
const BUDGET: usize = 230;
/// The review's scale and cut.
const E18: i64 = 1_000_000_000_000_000_000;

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x24;
    TransactionOutpoint { transaction_id: TransactionId::from_bytes(b), index: 0 }
}
fn fund_at(key: [u8; 32], n: u32, daa: u64) -> KeyUtxo {
    KeyUtxo { outpoint: op(10_000 + n), amount: 1_000 * KAS as u64, daa, key }
}
fn coin(who: &Keypair, n: u32) -> Vec<KeyUtxo> {
    vec![fund_at(xk(who), n, 6_000)]
}
fn terms() -> XTerms {
    XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 }
}
fn p33(h: &[u8; 32]) -> Vec<u8> {
    [&[0x20u8][..], &h[..]].concat()
}

struct W {
    a: Keypair,
    b: Keypair,
    c: Keypair,
    d: Keypair,
    f: Keypair,
    keys: KeySet,
    lib: [u8; 32],
    scripts: Vec<LibScript>,
    oid: Hash,
    markets: Vec<CMarket>,
    most: RefCell<BTreeMap<String, usize>>,
    n: RefCell<u32>,
}

impl W {
    fn script(&self, name: &str) -> LibScript {
        kpf_protocol::split::any(&self.scripts, name).unwrap_or_else(|| panic!("{name}"))
    }
    fn take(&self) -> LibScript {
        self.script("KpfResTakeLeg")
    }
    fn payer<'a>(&self, who: &Keypair, funds: &'a [KeyUtxo]) -> Payer<'a> {
        Payer { funds, change_to: xk(who), rate: MIN_FEE_RATE }
    }
    /// The terms of market `i`'s one book.
    fn tpl(&self, i: usize) -> BilateralTerms {
        let m = &self.markets[i];
        BilateralTerms { t: terms(), market: m.id(), committee: m.committee_id, scale: SC, price_max: m.p.price_max, dispute_period: 600, bond_bps: 1_000 }
    }
    fn who_of(&self, key: &[u8; 32]) -> &Keypair {
        [&self.a, &self.b, &self.c, &self.d, &self.f].into_iter().find(|k| xk(k) == *key).expect("a key of the world")
    }
    fn k(&self) -> u32 {
        let mut n = self.n.borrow_mut();
        *n += 7;
        *n
    }
}

impl Drop for W {
    fn drop(&mut self) {
        println!("the deepest stack each script asked here, of 244: {:?}", self.most.borrow());
    }
}

fn world() -> W {
    let (a, b, c, d, f) = (kp(1), kp(2), kp(3), kp(4), kp(9));
    let mut keys = KeySet::new();
    for k in [&a, &b, &c, &d, &f] {
        keys.add_keypair(*k);
    }
    let cid = Hash::from_bytes([0x53; 32]);
    let markets: Vec<CMarket> = (0..4u8).map(|i| CMarket::testnet(cid.as_bytes(), [0xc0 + i; 32])).collect();
    let funds = vec![KeyUtxo { amount: 2_000 * KAS as u64, ..fund_at(xk(&f), 1, 6_000) }];
    let (g, lib) = eb::either_lib_genesis(1, 13 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = eb::either_lib_scripts(&gs.tx, 6_000);
    W { a, b, c, d, f, keys, lib, scripts, oid: Hash::from_bytes([0x24; 32]), markets, most: RefCell::new(BTreeMap::new()), n: RefCell::new(100) }
}

fn nth<T>(sg: &OSigned, i: usize, s: T, daa: u64) -> OLive<T> {
    let o = &sg.tx.outputs[i];
    OLive { s, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: i as u32 }, daa }
}
fn find<T>(w: &W, sg: &OSigned, h: &[u8; 32], s: T, daa: u64) -> OLive<T> {
    let spk = hash_spk(&w.lib, h);
    let i = sg.tx.outputs.iter().position(|o| o.script_public_key == spk).expect("the object is written");
    nth(sg, i, s, daa)
}

/// Built, signed and run: taken by every input, or the test fails. The deepest stack of each script input is kept, and
/// held to the project's budget.
fn ok(w: &W, what: &str, b: &OBuilt) -> OSigned {
    let sg = b.sign(&w.keys).unwrap_or_else(|e| panic!("{what}: the builder: {e}"));
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    assert!(v.is_ok(), "{what}: refused at {:?}: {:?}", (0..sg.tx.inputs.len()).filter(|i| !v.input_ok(*i)).collect::<Vec<_>>(), v.errors());
    for (i, l) in b.input_labels.iter().enumerate() {
        if l.starts_with("Kpf") && l != "KpfObject" {
            let (_, d) = stack::deepest_at(&sg, i);
            assert!(d <= BUDGET, "{what}: {l} held {d} stack items, beyond the project's budget of {BUDGET}");
            let mut m = w.most.borrow_mut();
            let e = m.entry(kpf_protocol::split::whole_label(l)).or_insert(0);
            *e = (*e).max(d);
        }
    }
    sg
}

/// The inputs that refuse `b`, signed.
fn refused(w: &W, b: &OBuilt) -> Vec<usize> {
    let sg = b.sign(&w.keys).unwrap_or_else(|e| panic!("the builder: {e}"));
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    (0..sg.tx.inputs.len()).filter(|i| !v.input_ok(*i)).collect()
}

// ================================================================================================================ 183

/// A position of 183 bytes from the model's match (A long at 10, its orders landed at 6,000), its legs replaced by `legs`
/// (units, direction, entry, market index), the margins `am` and `bm`, the count marked where the markets differ.
fn pos_legs(w: &W, legs: &[(i64, i64, i64, usize)], am: i64, bm: i64) -> OLive<Bilateral> {
    let t = w.tpl(0);
    let long = BilateralOrder { tpl: t.hash(), owner: xk(&w.a), direction: 1, left: 10 * SC, price: P10, margin: am, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
    let short = BilateralOrder { owner: xk(&w.b), direction: 2, margin: bm, ..long };
    let m = bilateral_match(&t, &long, long.value(), &short, short.value(), 10 * SC, P10).expect("the model's match");
    let mut x = m.position.stamped(match_stamp(6_000, 6_000));
    let l0 = x.legs[0];
    x.legs = legs.iter().map(|&(u, d, e, mk)| XLeg { size: u, dir: d, entry: e, market: w.markets[mk].id(), ..l0 }).collect();
    x.count = legs.len() as i64 + if legs.len() > 1 { MARK } else { 0 };
    (x.a_margin, x.b_margin) = (am, bm);
    x.check().expect("a position of these legs");
    OLive { s: x.clone(), value: x.pot() as u64, id: Some(w.oid), op: op(w.k()), daa: 6_000 }
}

/// The statement `st` held as a library written before review IR24 took it (no state script asked here: the object is
/// written as its statement), disputed at `point` by C: the point.
fn disputed(w: &W, st: &Statement, value: u64, point: i64) -> OLive<Pointed> {
    let live = OLive { s: *st, value, id: Some(w.oid), op: op(w.k()), daa: LANDED };
    let fd = coin(&w.c, w.k());
    let (bp, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.c), point, w.payer(&w.c, &fd)).expect("a dispute");
    nth(&ok(w, "a point disputed", &bp), 0, q, DISPUTED)
}

/// The outputs `KpfBiState` holds a withdrawal (kind 2: a part, or a leg out where 16..24 names a leg) or a step (kind 3
/// that names no leg and cuts) to, computed apart from the model with the state script's own arithmetic on what is
/// said, whatever its scale and cut: the position bound with the stater's time (of a step its time t0, the max delay, a
/// dispute period and one, made odd), every leg at its row's price (the last row's second chain), A's gain moved, the
/// amount out of the side's margin; the asks and the other side's margin scaled by the piece `w` (u at row k's price by
/// the scale said) of the notional N; the rest `f` paid to the other side's key with a step's fee.
fn outs_183(x: &Bilateral, tk: &PosWithdraw, kind: i64, t0: i64, stater: [u8; 32], held: i64) -> Outs {
    let step = kind == KIND_POSITION_LIQUIDATE;
    let side = tk.side;
    let last = *tk.rows.last().expect("rows");
    let (mut am, mut bm) = (x.a_margin + last.gain, x.b_margin - last.gain);
    if side == SIDE_A {
        am -= tk.amount;
    } else {
        bm -= tk.amount;
    }
    assert!(am >= 0 && bm >= 0, "no margin below nothing");
    let (head, units) = tk.leave.expect("a piece");
    let lo = if kind == KIND_POSITION_WITHDRAW { tk.skip } else { 0 };
    let u = if lo > 0 { units.abs() } else { units };
    let kc = if lo > 0 { lo } else { head.price_max };
    let w = worth_checked(u, tk.rows[kc as usize - 1].a, head.scale).expect("the piece within 64 bits");
    let n = last.wa;
    let mo = if side == SIDE_A { bm } else { am };
    let mut f = mo - cut_scaled(mo, n, w);
    if f > am + bm - NOTE_MIN {
        f = am + bm - NOTE_MIN;
    }
    let sa = if step { tk.amount } else { 0 };
    if f + sa < PAY_MIN {
        f = -sa;
    }
    let mut b = x.bound_by(kind, side, t0, &stater);
    b.a_margin = am - if side == SIDE_B { f } else { 0 };
    b.b_margin = bm - if side == SIDE_A { f } else { 0 };
    (b.a_counter_margin, b.b_counter_margin) = (cut_scaled(x.a_counter_margin, n, w), cut_scaled(x.b_counter_margin, n, w));
    if lo > 0 {
        b.count -= 1;
    }
    if step {
        let t = step_time(t0, x.t.late_daa, x.dispute_period);
        if side == SIDE_A {
            b.b_cooldown = t;
        } else {
            b.a_cooldown = t;
        }
    }
    let to = blake2b(&[p33(&blake2b(&[x.terms(), p33(&last.h)].concat())), b.moving()].concat());
    let fp = f + sa;
    let mut list = vec![Out { key: false, to, value: held - tk.amount - f }];
    if tk.amount != 0 && !step {
        list.push(Out { key: true, to: stater, value: tk.amount });
    }
    if fp > 0 {
        list.push(Out { key: true, to: x.key_of(3 - side).expect("a key"), value: fp });
    }
    Outs::of(&list).expect("entries")
}

/// The statement of `kind` saying `tk` on `x` by `stater` at `T0`, its outputs `outs`.
fn statement(x: &Bilateral, kind: i64, tk: &PosWithdraw, stater: [u8; 32], outs: Outs, held: i64) -> Statement {
    let b = x.bound_by(kind, tk.side, T0, &stater);
    Statement { position: b.hash(), dispute_period: x.dispute_period, max_delay: x.t.late_daa, kind, t0: T0, arg: tk.arg(), outs, bond: x.bond_of(stater_of(kind, tk.side)), stater_key: stater, held }
}

/// `tk` with its piece's scale said `sc` and its cut (or a leg out's units) `u`.
fn said_as(tk: &PosWithdraw, sc: i64, u: i64) -> PosWithdraw {
    let (head, _) = tk.leave.expect("a piece");
    PosWithdraw { leave: Some((Head { scale: sc, ..head }, u)), ..tk.clone() }
}

/// Point 0 of `st` disputed (held as a library written before would hold it) and answered at the engine by
/// `KpfBiAnswerWithdraw`: both verdicts refused, where its numbers pass 64 bits. Then row `k` answered WRONG on that same
/// dispute by `KpfStmtAnswerRow` (a point other than the one disputed, answered where it is wrong): taken.
fn answered_at_row(w: &W, x: &Bilateral, st: &Statement, tk: &PosWithdraw, k: usize, what: &str) {
    let on = x.bound_by(st.kind, tk.side, st.t0, &st.stater_key);
    let q = disputed(w, st, (st.held + st.bond) as u64, 0);
    for v in [false, true] {
        let fa = coin(&w.d, w.k());
        let (b, _) = tb::bilateral_answer_withdraw(&w.lib, &q, &on, tk, &w.script("KpfBiAnswerWithdraw"), xk(&w.d), w.payer(&w.d, &fa), Some(v)).expect("an answer built");
        assert!(!refused(w, &b).is_empty(), "{what}: point 0 is answered by neither verdict (asked {v})");
    }
    let fa = coin(&w.d, w.k());
    let prev = x.chain_before(k - 1);
    let (b, right) = tb::bilateral_answer_row(&w.lib, &q, tk, 2 * k as i64 - 1, &prev, &x.legs[k - 1], &w.script("KpfStmtAnswerRow"), xk(&w.d), w.payer(&w.d, &fa), None).expect("a row's answer built");
    assert!(!right, "{what}: row {k} is WRONG");
    ok(w, &format!("{what}: row {k} answered WRONG on the dispute of point 0"), &b);
}

/// IR24-1 (high): the review's two statements on the 183 form. P: A long 10 of M0 at 10 and short 5 of M1 at 20, A 6 KAS
/// and B 30 KAS, M0 at 9.5 and M1 at 20 (A below its line). B states a step of A's leg 1 with a scale and a cut of 10^18,
/// its fee 0.0196 KAS; on three legs, A 30 KAS and B 30 KAS at the prices entered, A states a leg out of leg 2 with a
/// scale and units of 10^18 and an amount of 25 KAS. Each with the outputs `KpfBiState` computes of it: refused by
/// `KpfBiState` (the review's engine took both), and by the model, which writes no outputs of it. Judged without a
/// panic: the end answered by neither verdict (the piece at u - 1 passes 64 bits), wrong at row k. At the engine, held as
/// a library written before held it: point 0 disputed, refused both ways; row k answered WRONG on that dispute.
#[test]
fn ir24_1_the_review_step_and_leg_out_183() {
    let w = world();
    let script = w.script("KpfBiState");
    // The step.
    let pos = pos_legs(&w, &[(10 * SC, LONG, P10, 0), (5 * SC, SHORT, 2 * P10, 1)], 6 * KAS, 30 * KAS);
    let (x, held) = (pos.s.clone(), pos.value as i64);
    let a = [950_000_000, 2 * P10];
    let rows = x.trace_at(&a, T0);
    assert!(x.below_line(SIDE_A, rows.last().expect("rows")), "A is below its line at 9.5 and 20");
    let tk = PosWithdraw::of_cut(SIDE_A, STEP_FEE_MIN, rows, 1, E18, E18);
    let st = statement(&x, KIND_POSITION_LIQUIDATE, &tk, xk(&w.b), outs_183(&x, &tk, KIND_POSITION_LIQUIDATE, T0, xk(&w.b), held), held);
    let f = coin(&w.b, w.k());
    let b = tb::bilateral_state(&w.lib, &pos, &script, &st, &tk.said(), w.payer(&w.b, &f)).expect("built");
    assert_eq!(refused(&w, &b), vec![1], "KpfBiState refuses a scale said past SCALE_MAX");
    let why = change_refusal(&x, KIND_POSITION_LIQUIDATE, T0, &tk.said(), &st.outs.bytes(), &xk(&w.b), held);
    assert!(why.is_some_and(|y| y.contains("1 to 1,000,000,000")), "the model refuses it: {why:?}");
    assert!(step_outs_of(&x, SIDE_A, T0, &tk.said(), &xk(&w.b), held).is_none(), "the model writes no outputs of it");
    let on = x.bound_by(KIND_POSITION_LIQUIDATE, SIDE_A, T0, &xk(&w.b));
    assert!(on.withdraw_end_fails(KIND_POSITION_LIQUIDATE, &tk, held), "the piece at u - 1 passes 64 bits");
    assert_eq!(on.end_judged(KIND_POSITION_LIQUIDATE, &tk, &xk(&w.b), &st.outs, held), None, "no verdict answers its end");
    assert!(!on.step_end_right(&tk, &xk(&w.b), &st.outs, held), "its end is not right");
    assert_eq!(on.wrong_point_at(KIND_POSITION_LIQUIDATE, &tk, &xk(&w.b), &st.outs, held, &a, T0), Some(1), "named at row 1");
    answered_at_row(&w, &x, &st, &tk, 1, "the step");

    // The leg out.
    let pos = pos_legs(&w, &[(10 * SC, LONG, P10, 0), (5 * SC, SHORT, 2 * P10, 1), (3 * SC, LONG, P10, 0)], 30 * KAS, 30 * KAS);
    let (x, held) = (pos.s.clone(), pos.value as i64);
    let a: Vec<i64> = x.legs.iter().map(|l| l.entry).collect();
    let tk = PosWithdraw { side: SIDE_A, amount: 25 * KAS, rows: x.trace_at(&a, T0), skip: 2, leave: Some((Head { scale: E18, ..Head::of(&x.legs[1]) }, E18)) };
    let st = statement(&x, KIND_POSITION_WITHDRAW, &tk, xk(&w.a), outs_183(&x, &tk, KIND_POSITION_WITHDRAW, T0, xk(&w.a), held), held);
    let f = coin(&w.a, w.k());
    let b = tb::bilateral_state(&w.lib, &pos, &script, &st, &tk.said(), w.payer(&w.a, &f)).expect("built");
    assert_eq!(refused(&w, &b), vec![1], "KpfBiState refuses a leg out's scale said past SCALE_MAX");
    let why = change_refusal(&x, KIND_POSITION_WITHDRAW, T0, &tk.said(), &st.outs.bytes(), &xk(&w.a), held);
    assert!(why.is_some_and(|y| y.contains("1 to 1,000,000,000")), "the model refuses it: {why:?}");
    assert!(take_outs_of(&x, SIDE_A, T0, &tk.said(), &xk(&w.a), held).is_none(), "the model writes no outputs of it");
    let on = x.bound_by(KIND_POSITION_WITHDRAW, SIDE_A, T0, &xk(&w.a));
    assert_eq!(on.end_judged(KIND_POSITION_WITHDRAW, &tk, &xk(&w.a), &st.outs, held), None, "no verdict answers its end");
    assert!(!on.take_end_right(&tk, &xk(&w.a), &st.outs, held), "its end is not right");
    assert_eq!(on.wrong_point_at(KIND_POSITION_WITHDRAW, &tk, &xk(&w.a), &st.outs, held, &a, T0), Some(3), "named at row 2");
    answered_at_row(&w, &x, &st, &tk, 2, "the leg out");
}

/// IR24-1 on the 183 form, the edges: P183 (A long 10 at 10 against B, 10 KAS each), B's step of A at 9.42, taken; the
/// same with its scale said `SCALE_MAX` (taken, and its end answered WRONG: a scale not the leg's is no step of it), and
/// with its scale said `SCALE_MAX` + 1, nothing or below nothing, or its cut below nothing: each refused by `KpfBiState`
/// and by the model, its outputs computed as the state script computes them.
#[test]
fn ir24_1_the_scale_and_the_cut_183() {
    let w = world();
    let script = w.script("KpfBiState");
    let pos = pos_legs(&w, &[(10 * SC, LONG, P10, 0)], 10 * KAS, 10 * KAS);
    let (x, held) = (pos.s.clone(), pos.value as i64);
    let (st, tk) = x.step(SIDE_A, 1, &[942_000_000], T0, held).expect("B's step at 9.42");
    assert_eq!(outs_183(&x, &tk, KIND_POSITION_LIQUIDATE, T0, xk(&w.b), held), st.outs, "the outputs computed here are the model's of an honest step");
    let state = |st: &Statement, tk: &PosWithdraw| {
        let f = coin(&w.b, w.k());
        tb::bilateral_state(&w.lib, &pos, &script, st, &tk.said(), w.payer(&w.b, &f)).expect("built")
    };
    ok(&w, "the honest step", &state(&st, &tk));
    let u = tk.cut();
    for (sc, cut, taken) in [(SCALE_MAX, u, true), (SCALE_MAX + 1, u, false), (0, u, false), (-SC, u, false), (SC, -u, false), (-SC, -u, false)] {
        let what = format!("the step said at the scale {sc}, its cut {cut}");
        let t2 = said_as(&tk, sc, cut);
        let outs = if sc == 0 { st.outs } else { outs_183(&x, &t2, KIND_POSITION_LIQUIDATE, T0, xk(&w.b), held) };
        let s2 = statement(&x, KIND_POSITION_LIQUIDATE, &t2, xk(&w.b), outs, held);
        let why = change_refusal(&x, KIND_POSITION_LIQUIDATE, T0, &t2.said(), &s2.outs.bytes(), &xk(&w.b), held);
        let on = x.bound_by(KIND_POSITION_LIQUIDATE, SIDE_A, T0, &xk(&w.b));
        // (Judged without a panic, whatever was said.)
        let pt = on.wrong_point_at(KIND_POSITION_LIQUIDATE, &t2, &xk(&w.b), &s2.outs, held, &[942_000_000], T0);
        assert!(pt.is_some(), "{what}: wrong somewhere");
        if taken {
            let sg = ok(&w, &format!("{what}: taken"), &state(&s2, &t2));
            assert_eq!(why, None, "{what}: the model takes it too");
            assert_eq!(on.end_judged(KIND_POSITION_LIQUIDATE, &t2, &xk(&w.b), &s2.outs, held), Some(false), "{what}: its end is answered, WRONG");
            let q = OLive { daa: DISPUTED, ..disputed_landed(&w, &sg, &s2) };
            let fa = coin(&w.d, w.k());
            let (b, right) = tb::bilateral_answer_withdraw(&w.lib, &q, &on, &t2, &w.script("KpfBiAnswerWithdraw"), xk(&w.d), w.payer(&w.d, &fa), None).expect("an answer");
            assert!(!right);
            ok(&w, &format!("{what}: its end answered WRONG"), &b);
        } else {
            assert_eq!(refused(&w, &state(&s2, &t2)), vec![1], "{what}: KpfBiState refuses it");
            assert!(why.is_some(), "{what}: the model refuses it");
        }
    }
}

/// Point 0 of the statement `st` landed in `sg` (output 0), disputed by C.
fn disputed_landed(w: &W, sg: &OSigned, st: &Statement) -> OLive<Pointed> {
    let live = nth(sg, 0, *st, LANDED);
    let fd = coin(&w.c, w.k());
    let (bp, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.c), 0, w.payer(&w.c, &fd)).expect("a dispute");
    nth(&ok(w, "point 0 disputed", &bp), 0, q, DISPUTED)
}

// ================================================================================================================ 249

thread_local! {
    static TERMS: RefCell<std::collections::HashMap<[u8; 32], Vec<u8>>> = RefCell::new(Default::default());
}
fn known(b: Vec<u8>) -> [u8; 32] {
    let h = blake2b(&b);
    TERMS.with(|m| m.borrow_mut().insert(h, b));
    h
}
fn shown(h: &[u8; 32]) -> Vec<u8> {
    TERMS.with(|m| m.borrow().get(h).cloned()).unwrap_or_else(|| h.to_vec())
}

#[derive(Clone)]
struct Opened {
    r: OLive<Reserve>,
    seed: [u8; 32],
}

fn open(w: &W, owner: &Keypair, held: i64) -> Opened {
    let n = w.k();
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let f = coin(owner, n);
    let (b, r) = eb::reserve_open_bilateral(&w.lib, &anchor, &w.script("KpfResOpenBilateral"), terms(), w.tpl(0).committee, xk(owner), held, 1_000, w.payer(owner, &f)).expect("an opening");
    let sg = ok(w, "a reserve opened", &b);
    Opened { r: find(w, &sg, &r.hash(), r, 6_000), seed: kpf_protocol::thin_build::reserve_seed(&anchor) }
}

#[allow(clippy::too_many_arguments)]
fn order(tpl: [u8; 32], owner: &Keypair, r: Option<&Opened>, way: i64, units: i64, limit: i64, margin: i64) -> EitherOrder {
    EitherOrder { tpl, owner: xk(owner), sid: r.map(|o| o.r.s.sid).unwrap_or(NONE), direction: way + TAKES_BEHIND + 10, left: units, price: limit, margin: if r.is_some() { margin.max(BEHIND_LEAST) } else { margin }, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] }
}

fn place(w: &W, o: &EitherOrder) -> OLive<EitherOrder> {
    let n = w.k();
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let who = w.who_of(&o.owner);
    let f = coin(who, n);
    let b = eb::place_behind(&w.lib, &anchor, &w.script("KpfOrderPlace"), o, &shown(&o.tpl), w.payer(who, &f)).expect("a placement");
    let sg = ok(w, "an order placed", &b);
    find(w, &sg, &o.hash(), *o, 6_000)
}

/// A leg: its market, the direction of the side in the position (1 long), its units in base units and its price.
#[derive(Clone, Copy)]
struct Spec {
    market: usize,
    way: i64,
    n: i64,
    x: i64,
}

/// `who` in the position on side `way` of market `s.market` with `margin`, against `owner` behind R (its market's row):
/// the position and R after its take.
fn facing(w: &W, r: &Opened, owner: &Keypair, who: &Keypair, margin: i64, s: Spec) -> (OLive<Either>, Opened) {
    let tpl = known(w.tpl(s.market).bytes());
    let mine = place(w, &order(tpl, who, None, s.way, s.n, s.x, margin));
    let theirs = place(w, &order(tpl, owner, Some(r), 3 - s.way, s.n, s.x, 0));
    let (long, short) = if s.way == 1 { (&mine, &theirs) } else { (&theirs, &mine) };
    let t1 = w.take();
    let behind = Behind { reserve: &r.r, seed: r.seed, row: s.market, take: &t1 };
    let (ba, bb) = if s.way == 1 { (None, Some(&behind)) } else { (Some(&behind), None) };
    let f = coin(&w.f, w.k());
    let (bt, mb) = eb::match_behind(&w.lib, &w.tpl(s.market), long, short, ba, bb, &w.script("KpfOrderMatchBehind"), s.n, s.x, w.payer(&w.f, &f)).expect("a match");
    let sg = ok(w, "a match", &bt);
    let pos = find(w, &sg, &mb.m.position.hash(), mb.m.position.clone(), 6_000);
    let (ra, rb) = (mb.a.map(|x| find(w, &sg, &x.hash(), x, 6_000)), mb.b.map(|x| find(w, &sg, &x.hash(), x, 6_000)));
    let theirs_r = if s.way == 1 { rb } else { ra };
    (pos, Opened { r: theirs_r.expect("R took the leg"), seed: r.seed })
}

/// A long in the position a leg against B behind R, the legs `specs` merged by nobody: the position, its asks set to
/// nothing (so that a piece moves no output of a mark or a step: the asks scaled stay nothing, and the margin scaled is
/// of no side behind), held as a position (its object written as its state).
fn behind_pos(w: &W, specs: &[Spec]) -> OLive<Either> {
    let mut r = open(w, &w.b, 900 * KAS);
    let mut pos: Option<OLive<Either>> = None;
    for (i, s) in specs.iter().enumerate() {
        let (p, r2) = facing(w, &r, &w.b, &w.a, 10 * KAS, *s);
        r = r2;
        let landed = 6_000 + 300 * i as u64;
        pos = Some(match pos {
            None => p,
            Some(q) => {
                let f = vec![fund_at(xk(&w.f), w.k(), landed)];
                let (b, m) = eb::merge_behind(&w.lib, &q, &p, &w.script("KpfBiMergeBehind"), By::Nobody, w.payer(&w.f, &f)).expect("a merge across markets");
                let sg = ok(w, "legs merged", &b);
                find(w, &sg, &m.hash(), m, landed)
            }
        });
    }
    let pos = pos.expect("a leg");
    let mut e = pos.s.clone();
    (e.x.a_counter_margin, e.x.b_counter_margin) = (0, 0);
    OLive { s: e, op: op(w.k()), ..pos }
}

/// The statement `st` saying `tk` on `pos` through `script`, the side behind `ns` asked `asked`: built.
fn state_249(w: &W, pos: &OLive<Either>, script: &str, st: &Statement, tk: &PosWithdraw, ns: i64, asked: i64) -> OBuilt {
    let who = w.who_of(&st.stater_key);
    let f = coin(who, w.k());
    eb::state_behind(&w.lib, pos, &w.script(script), st, &tk.said(), ns, asked, w.payer(who, &f)).expect("built")
}

/// The honest statement `st` (`tk`, its side behind `ns` asked `asked`) on `pos` taken by `script`; then its piece said at
/// each scale and cut of `edges` (`true`: taken): refused by the script and the model, or taken. The outputs are the
/// honest ones: with the asks nothing they do not hang on the piece, so that the scale or the cut alone is refused.
#[allow(clippy::too_many_arguments)]
fn edges_249(w: &W, pos: &OLive<Either>, script: &str, st: &Statement, tk: &PosWithdraw, ns: i64, asked: i64, edges: &[(i64, i64, bool)], what: &str) {
    ok(w, &format!("{what}: honest"), &state_249(w, pos, script, st, tk, ns, asked));
    for &(sc, u, taken) in edges {
        let t2 = said_as(tk, sc, u);
        let s2 = Statement { arg: t2.arg(), ..*st };
        let label = format!("{what} said at the scale {sc}, its cut {u}");
        let why = pos.s.state_refusal(st.kind, st.t0, &t2, &s2.outs, ns, asked, &st.stater_key, st.held, None);
        let b = state_249(w, pos, script, &s2, &t2, ns, asked);
        if taken {
            ok(w, &format!("{label}: taken"), &b);
        } else {
            assert_eq!(refused(w, &b), vec![1], "{label}: {script} refuses it");
            assert!(why.is_some(), "{label}: the model refuses it");
        }
        // (Judged without a panic, whatever was said.)
        let on = pos.s.bound_by(st.kind, tk.side, st.t0, &st.stater_key);
        let own: Vec<i64> = t2.rows.iter().map(|r| r.a).collect();
        let _ = (on.end_judged(st.kind, &t2, &st.stater_key, &s2.outs, st.held), on.wrong_point_at(st.kind, &t2, &st.stater_key, &s2.outs, st.held, &own, st.t0));
    }
}

/// IR24-1 behind a reserve: B behind R, A long in the position, the asks nothing. A step of one leg (10 units at 10, at
/// 9.40) through `KpfBiStateBehind`; a step of the first of two legs (10 of M0 at 10 and 5 of M1 at 20, at 8.80 and 20)
/// and the leg out of the second at the prices entered through `KpfBiStateLegsBehind`: each taken, and taken with its
/// scale said `SCALE_MAX`; refused with its scale said `SCALE_MAX` + 1, nothing or below nothing, or its cut below
/// nothing. A step of one leg with a scale and a cut of 10^18 (refused now): judged at its row 1, its end answered by
/// neither verdict at the engine, row 1 answered WRONG on a dispute of point 0.
#[test]
fn ir24_1_the_scale_and_the_cut_249() {
    let w = world();
    let edges = |u: i64| [(SCALE_MAX, u, true), (SCALE_MAX + 1, u, false), (0, u, false), (-SC, u, false), (SC, -u, false)];
    // One leg.
    let pos = behind_pos(&w, &[Spec { market: 0, way: 1, n: 10 * SC, x: P10 }]);
    let held = pos.value as i64;
    let (st, tk, m) = pos.s.stepped_by(SIDE_A, 940_000_000, T0, held, None).expect("B's step of A at 9.40");
    edges_249(&w, &pos, "KpfBiStateBehind", &st, &tk, m.behind, m.gain.max(0), &edges(tk.cut()), "a step of one leg");
    // The review's scale and cut on it: refused; held as a library written before held it, judged at row 1.
    let t2 = said_as(&tk, E18, E18);
    let s2 = Statement { arg: t2.arg(), ..st };
    assert_eq!(refused(&w, &state_249(&w, &pos, "KpfBiStateBehind", &s2, &t2, m.behind, m.gain.max(0))), vec![1], "a scale of 10^18 refused");
    let on = pos.s.bound_by(KIND_POSITION_LIQUIDATE, SIDE_A, T0, &st.stater_key);
    assert!(on.mark_end_fails(KIND_POSITION_LIQUIDATE, &t2, &st.stater_key, held), "the piece at u - 1 passes 64 bits");
    assert_eq!(on.end_judged(KIND_POSITION_LIQUIDATE, &t2, &st.stater_key, &s2.outs, held), None);
    assert!(!on.step_end_right(&t2, &st.stater_key, &s2.outs, held));
    assert_eq!(on.wrong_point_at(KIND_POSITION_LIQUIDATE, &t2, &st.stater_key, &s2.outs, held, &[940_000_000], T0), Some(1), "named at row 1");
    let q = disputed(&w, &s2, (held + s2.bond) as u64, 0);
    for v in [false, true] {
        let fa = coin(&w.d, w.k());
        let (b, _) = eb::answer_withdraw_behind(&w.lib, &q, &on, &t2, &w.script("KpfBiAnswerWithdrawBehind"), xk(&w.d), w.payer(&w.d, &fa), Some(v)).expect("an answer built");
        assert!(!refused(&w, &b).is_empty(), "point 0 is answered by neither verdict (asked {v})");
    }
    let fa = coin(&w.d, w.k());
    let (b, right) = kpf_protocol::thin_build::answer_row_at(&w.lib, &q, &t2, 1, &on.x.chain_before(0), &on.x.legs[0], &w.script("KpfStmtAnswerRow"), xk(&w.d), w.payer(&w.d, &fa), None).expect("row 1's answer built");
    assert!(!right);
    ok(&w, "row 1 answered WRONG on the dispute of point 0", &b);

    // Two legs.
    let pos = behind_pos(&w, &[Spec { market: 0, way: 1, n: 10 * SC, x: P10 }, Spec { market: 1, way: 1, n: 5 * SC, x: 2 * P10 }]);
    let held = pos.value as i64;
    let a = [880_000_000, 2 * P10];
    let (st, tk, m) = pos.s.legs_stepped_by(SIDE_A, 1, &a, T0, held, None).expect("B's step of A's leg 1 at 8.80 and 20");
    edges_249(&w, &pos, "KpfBiStateLegsBehind", &st, &tk, m.behind, m.gain.max(0), &edges(tk.cut()), "a step of two legs");
    let entries: Vec<i64> = pos.s.x.legs.iter().map(|l| l.entry).collect();
    let fo = coin(&w.a, w.k());
    let (_, st, tk, m) = eb::leg_out_behind(&w.lib, &pos, &w.script("KpfBiStateLegsBehind"), SIDE_A, 0, 2, &entries, T0, None, w.payer(&w.a, &fo)).expect("A's leg out of leg 2");
    let units = tk.leave.expect("its units").1;
    edges_249(&w, &pos, "KpfBiStateLegsBehind", &st, &tk, m.behind, m.gain.max(0), &[(SCALE_MAX, units, true), (SCALE_MAX + 1, units, false), (E18, units, false), (-SC, units, false)], "a leg out of two legs");
}

// ================================================================================================================ the model

/// The numbers a stater may write at the edges of 64 bits.
const EDGES: [i64; 8] = [0, 1, -1, 1_000_000_000, i64::MAX / 2, i64::MAX, -i64::MAX, i64::MAX / 10_000 + 1];

/// A trace `rows` and a piece (scale `SC`, cut `3 SC` of leg 1) with the number `v` written at `place`: the last row's
/// gain (0), A's and B's notionals (1, 2), what A and B keep whole (3, 4), row 1's price (5), the scale said (6), the
/// cut (7), a leg out of the last leg of `v` units (8), the amount (9), the scale and the cut both (10), the last row's
/// notionals and row 1's price all (11).
fn written(rows: &[Row], l0: &XLeg, kind: i64, amount: i64, v: i64, place: usize) -> PosWithdraw {
    let mut r = rows.to_vec();
    let n = r.len();
    let (mut sc, mut u, mut skip, mut amount) = (SC, 3 * SC, 0, amount);
    match place {
        0 => r[n - 1].gain = v,
        1 => r[n - 1].wa = v,
        2 => r[n - 1].wb = v,
        3 => r[n - 1].ea = v,
        4 => r[n - 1].eb = v,
        5 => r[0].a = v,
        6 => sc = v,
        7 => u = v,
        8 => (skip, u) = (n as i64, v),
        9 => amount = v,
        10 => (sc, u) = (v, v),
        _ => {
            (r[n - 1].wa, r[n - 1].wb, r[0].a) = (v, v, v);
        }
    }
    let skip = if kind == KIND_POSITION_WITHDRAW || place == 8 { skip } else { 0 };
    PosWithdraw { side: SIDE_A, amount, rows: r, skip, leave: Some((Head { scale: sc, price_max: 1, ..Head::of(l0) }, u)) }
}

/// IR24-1 in the model: on P (the review's two legs) and P183 of one leg on the 183 form, and on the same legs behind a
/// reserve (B behind, built in the model), statements of kinds 2, 3 and 4 with every number of `EDGES` written in turn
/// at each place of `written`: `end_judged`, `end_right`, `wrong_point_at` and the state script's refusal are made
/// without a panic (the test profile keeps the overflow checks), and where no verdict answers the end the statement is
/// named at a row or at point 0.
#[test]
fn ir24_1_the_model_judges_every_number_without_a_panic() {
    let w = world();
    let p = pos_legs(&w, &[(10 * SC, LONG, P10, 0), (5 * SC, SHORT, 2 * P10, 1)], 6 * KAS, 30 * KAS).s;
    let one = pos_legs(&w, &[(10 * SC, LONG, P10, 0)], 10 * KAS, 10 * KAS).s;
    let outs = Outs::of(&[Out { key: false, to: [7; 32], value: NOTE_MIN }]).expect("an entry");
    let (mut judged, mut dead) = (0, 0);
    for x in [&p, &one] {
        let a: Vec<i64> = x.legs.iter().map(|l| l.entry * 95 / 100).collect();
        let rows = x.trace_at(&a, T0);
        let held = x.pot();
        for kind in [KIND_POSITION_WITHDRAW, KIND_POSITION_LIQUIDATE, KIND_POSITION_CLOSE] {
            for v in EDGES {
                for place in 0..12 {
                    let tk = written(&rows, &x.legs[0], kind, if kind == KIND_POSITION_WITHDRAW { KAS } else { STEP_FEE_MIN }, v, place);
                    let stater = x.key_of(stater_of(kind, SIDE_A)).expect("a key");
                    let on = x.bound_by(kind, SIDE_A, T0, &stater);
                    let end = on.end_judged(kind, &tk, &stater, &outs, held);
                    assert_eq!(end.unwrap_or(false), on.end_right(kind, &tk, &stater, &outs, held), "the end's verdict, none where it fails");
                    let _ = change_refusal(x, kind, T0, &tk.said(), &outs.bytes(), &stater, held);
                    let pt = on.wrong_point_at(kind, &tk, &stater, &outs, held, &a, T0);
                    if end.is_none() {
                        assert!(pt.is_some_and(|p| p == 0 || p % 2 == 1), "kind {kind}, {v} at {place}: named at a row or at point 0, not {pt:?}");
                        dead += 1;
                    }
                    judged += 1;
                }
            }
        }
    }
    let sid = [0x5b; 32];
    for x in [&one, &p] {
        let e = Either { x: Bilateral { b_margin: 0, ..(*x).clone() }, sid_a: NONE, sid_b: sid };
        let a: Vec<i64> = x.legs.iter().map(|l| l.entry * 95 / 100).collect();
        let rows = x.trace_at(&a, T0);
        let held = e.pot();
        for kind in [KIND_POSITION_WITHDRAW, KIND_POSITION_LIQUIDATE, KIND_POSITION_CLOSE] {
            for v in EDGES {
                for place in 0..12 {
                    let tk = written(&rows, &x.legs[0], kind, if kind == KIND_POSITION_WITHDRAW { 0 } else { STEP_FEE_MIN_BEHIND }, v, place);
                    let stater = e.x.key_of(stater_of(kind, SIDE_A)).expect("a key");
                    let on = e.bound_by(kind, SIDE_A, T0, &stater);
                    let end = on.end_judged(kind, &tk, &stater, &outs, held);
                    assert_eq!(end.unwrap_or(false), on.end_right(kind, &tk, &stater, &outs, held), "the end's verdict, none where it fails");
                    let _ = e.state_refusal(kind, T0, &tk, &outs, SIDE_B, 0, &stater, held, None);
                    let pt = on.wrong_point_at(kind, &tk, &stater, &outs, held, &a, T0);
                    if end.is_none() {
                        assert!(pt.is_some_and(|p| p == 0 || p % 2 == 1), "behind, kind {kind}, {v} at {place}: named at a row or at point 0, not {pt:?}");
                        dead += 1;
                    }
                    judged += 1;
                }
            }
        }
    }
    println!("{judged} statements judged without a panic, {dead} of them with an end answered by neither verdict");
    assert!(dead > 0, "some ends fail");
}
