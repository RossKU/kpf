//! Build OUT (docs/DESIGN-LEG-OUT.md), at the engine: a leg out, a withdrawal (kind 2) that names leg k at said's 16..24
//! and takes it out whole, the position going on with its other legs, on the 183 form (`KpfBiState`, its end
//! `KpfBiAnswerWithdraw`, its rows `KpfStmtAnswerRow` and `KpfBiAnswerRowHoldingFee`, applied by `KpfStmtApply`) and on the
//! 249 form of several legs behind a reserve, cells a and b (`KpfBiStateLegsBehind`, `KpfBiAnswerWithdrawBehind`,
//! `KpfBiApplyWithdrawLegsBehind`). A ticket is of its leg: on several legs a level that keeps nothing, and its time, take
//! its leg out; a close through it is refused where a leg out is built.
//!
//! - `legs_out_of_two_to_six_legs`: the 183 form, 2 to 6 legs, k first, middle and last, a fee leg among them; the side's
//!   own leg out (nothing out, and the most), each side's; stated, its end and row k answered RIGHT, applied: n - 1 legs,
//!   the root without leg k, the count less one with its mark, the asks scaled, `f` and the amount paid.
//! - `the_book_p12`: the paper's E1 to the sompi, through A's ticket of M2 by a stranger; the close through it refused,
//!   another k refused, a level that keeps units with a leg named refused, the time takes the leg out, one leg the
//!   close as built; after the apply the ticket of M1 fires and the one of M2 fires on nothing; the side's own leg out
//!   ends its tickets.
//! - `e2_the_other_side_below_its_line`: the paper's E2: WRONG at 19.40 (B below its line), RIGHT at 19.10.
//! - `wrong_or_refused_183`: a leg out of one leg refused (and WRONG at the end, forged); 16..24 of a liquidation of
//!   several legs WRONG at `KpfBiAnswerClose`; the head or the units lied (row k WRONG); the count not lowered or lowered
//!   by two, `f` a sompi off, the floor on what stays passed, the stater below its line (point 0 WRONG).
//! - `a_merge_by_nobody_then_a_stop_of_one_market`: two marked positions of two markets merged by nobody's signature; A's
//!   stop of market 1 that keeps nothing, through a stranger, takes market 1's leg out alone.
//! - `legs_out_behind_applied`: the 249 form, 2 to 4 legs, cells a and b, k first and last, a fee leg among them: the
//!   side in the position's own leg out and the side behind's, a ticket's of each; RIGHT at the end; applied with the
//!   reserve behind, its numbers computed apart (`expected`); two legs to one: the fixed part without the mark of several
//!   legs, and the next statement goes through `KpfBiStateBehind`.
//! - `p12_behind_a_reserve`: the paper's P12-249 to the sompi: R's held, its M2 row, `F`, its free coins.
//! - `legs_out_behind_given_back`: the reserve called gives the leg out back, and `back` after a grid step.
//! - `no_leg_out_where_none_is_built`: both sides behind, and five legs: the ticket's close of the whole taken, a leg out
//!   refused; two to four legs, one side behind: the ticket's close refused.
//! - `random_books_of_legs_out`: 2,000 random books behind a reserve: every leg out applied keeps `held - owed >= F` and
//!   the reserve computed apart.
//! - `sizes_stacks_and_masses`: the five scripts' bytes and deepest stacks pinned, and the heaviest transactions' masses.

#![allow(dead_code)]

use std::cell::RefCell;
use std::collections::BTreeMap;

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_build::{self as tb, code_of};
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::{blake2b, CommitteeParams, EpochTable, Member, EMPTY_TABLE};
use kpf_protocol::cross::{XLeg, XTerms, SIDE_A, SIDE_B};
use kpf_protocol::either::*;
use kpf_protocol::either_build::{self as eb, Behind};
use kpf_protocol::either_legs as el;
use kpf_protocol::exit::{self, ExitNote};
use kpf_protocol::oracle_build::{OBuilt, OLive, OPlan, OSigned};
use kpf_protocol::reserve::{Head, Reserve, RowHead};
use kpf_protocol::state::{LONG, SHORT};
use kpf_protocol::thin_build::{hash_spk, Anchor, LibScript, Payer};
use kpf_protocol::tx::{p2pk_spk, Arg, KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

mod stack;

const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
/// 10 KAS a unit.
const P10: i64 = 1_000_000_000;
const T0: i64 = 6_500;
const LANDED: u64 = 6_510;
const DISPUTED: u64 = 6_520;
/// The fee's clock of the fee legs built here.
const CLOCK: i64 = 500;
/// The project's budget of the engine's 244 stack items.
const BUDGET: usize = 230;
/// Every ticket's fee here: 0.2 KAS.
const FEE: i64 = 20_000_000;
const TICKET: i64 = exit::TICKET_VALUE_DEFAULT;

// The five scripts' bytes as built (docs/DESIGN-LEG-OUT.md, "As built"), and the deepest stack each asked over this file's
// paths. With the corrections of review IR23 (docs/audit/REVIEW-IR23-leg-out.md): KpfBiState 4,049 to 4,052 (the named
// leg one of the count's), KpfBiAnswerWithdraw 3,948 to 3,964 (a leg beyond the rows WRONG, its piece unread),
// KpfBiStateLegsBehind 4,767 to 4,773 (the named leg one of the n), KpfBiApplyWithdrawLegsBehind 14,048 to 14,088 (a row
// that keeps a unit keeps its head; an emptied row's entries nothing). With the corrections of review IR24
// (docs/audit/REVIEW-IR24-legout-fixes.md): KpfBiState 4,052 to 4,068 and KpfBiStateLegsBehind 4,773 to 4,789 (the scale
// said and the cut held). With the corrections of review IR25 (docs/audit/REVIEW-IR25-scale-fixes.md):
// KpfBiAnswerWithdraw 3,964 to 3,972 and KpfBiAnswerWithdrawBehind 4,512 to 4,535 (a trace not the position's read no further).
const STATE_LEN: usize = 2_183;
const ANSWER_LEN: usize = 2_456;
const STATE_LEGS_LEN: usize = 2_821;
const ANSWER_B_LEN: usize = 2_582;
const APPLY_LEGS_LEN: usize = 7_573;

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x4f;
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
    let _ = (CommitteeParams::testnet(), EMPTY_TABLE, Member { key: [0; 32], weight: 0 }, None::<EpochTable>);
    let funds = vec![KeyUtxo { amount: 2_000 * KAS as u64, ..fund_at(xk(&f), 1, 6_000) }];
    let (g, lib) = eb::either_lib_genesis(1, 13 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = eb::either_lib_scripts(&gs.tx, 6_000);
    W { a, b, c, d, f, keys, lib, scripts, oid: Hash::from_bytes([0x4f; 32]), markets, most: RefCell::new(BTreeMap::new()), n: RefCell::new(100) }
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
    // (Every other part of its source refuses what this one takes: docs/DESIGN-SPLIT.md, decision 267.)
    b.refused_by_other_parts(&w.keys).unwrap_or_else(|e| panic!("{what}: {e}"));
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

fn with_arg(b: &OBuilt, input: usize, i: usize, a: Arg) -> OBuilt {
    let mut c = b.clone();
    match &mut c.plans[input] {
        OPlan::Contract { args, .. } => args[i] = a,
        _ => panic!("input {input} is not a script"),
    }
    c
}

fn paid_to(sg: &OSigned, key: &[u8; 32]) -> i64 {
    let spk = p2pk_spk(key);
    sg.tx.outputs.iter().filter(|o| o.script_public_key == spk).map(|o| o.value as i64).sum()
}

fn grid_after(t: i64) -> i64 {
    (t + 99) / 100 * 100
}

// ================================================================================================================ 183

/// A position of 183 bytes from the model's match (A long at 10, its orders landed at 6,000), its legs replaced by `legs`
/// (units, direction, entry, market index), the margins `am` and `bm`, the count marked; a fee leg where `fee` names
/// it (its fee a unit a day, its clock `CLOCK`).
fn pos_legs(w: &W, legs: &[(i64, i64, i64, usize)], am: i64, bm: i64, fee: Option<usize>, n: u32) -> OLive<Bilateral> {
    let t = w.tpl(0);
    let long = BilateralOrder { tpl: t.hash(), owner: xk(&w.a), direction: 1, left: 10 * SC, price: P10, margin: am, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
    let short = BilateralOrder { owner: xk(&w.b), direction: 2, margin: bm, ..long };
    let m = bilateral_match(&t, &long, long.value(), &short, short.value(), 10 * SC, P10).expect("the model's match");
    let mut x = m.position.stamped(match_stamp(6_000, 6_000));
    let l0 = x.legs[0];
    x.legs = legs.iter().map(|&(u, d, e, mk)| XLeg { size: u, dir: d, entry: e, market: w.markets[mk].id(), ..l0 }).collect();
    x.count = legs.len() as i64 + MARK;
    if let Some(i) = fee {
        x.fees = (0..legs.len()).map(|j| (j == i).then_some(HoldingFee { fee: P10 / 1_000, from: CLOCK })).collect();
        x.count += 2 * MARK;
    }
    x.check().expect("a position of these legs");
    OLive { s: x.clone(), value: x.pot() as u64, id: Some(w.oid), op: op(n), daa: 6_000 }
}

/// A statement `tk` by `stater` with `KpfBiState`'s outputs (`take_outs_of`), stated through `note` where given:
/// `KpfBiState` reads no leg and no line, so what a row or the end says wrongly lands, and is answered.
fn stated(w: &W, pos: &OLive<Bilateral>, tk: &PosWithdraw, stater: &Keypair, note: Option<&OLive<ExitNote>>, t0: i64) -> (OSigned, Statement) {
    let held = pos.value as i64;
    let key = xk(stater);
    let outs = Outs::read(&take_outs_of(&pos.s, tk.side, t0, &tk.said(), &key, held).expect("KpfBiState's outputs")).expect("entries");
    let on = pos.s.bound_by(KIND_POSITION_WITHDRAW, tk.side, t0, &key);
    let st = Statement { position: on.hash(), dispute_period: pos.s.dispute_period, max_delay: pos.s.t.late_daa, kind: KIND_POSITION_WITHDRAW, t0, arg: tk.arg(), outs, bond: pos.s.bond_of(tk.side), stater_key: key, held };
    let f = coin(stater, w.k());
    let b = match note {
        None => tb::bilateral_state(&w.lib, pos, &w.script("KpfBiState"), &st, &tk.said(), w.payer(stater, &f)),
        Some(nt) => tb::bilateral_state_exit(&w.lib, pos, nt, &w.script("KpfBiState"), &st, &tk.said(), w.payer(stater, &f)),
    }
    .expect("built");
    (ok(w, "a statement as its stater writes it", &b), st)
}

/// The statement `st` (its words `tk`, on `on` as it binds the position) disputed at `point` by C, landed: the point.
fn disputed(w: &W, st: &Statement, value: u64, point: i64) -> OLive<Pointed> {
    let live = OLive { s: *st, value, id: Some(w.oid), op: op(w.k()), daa: LANDED };
    let fd = coin(&w.c, w.k());
    let (bp, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.c), point, w.payer(&w.c, &fd)).expect("a dispute");
    nth(&ok(w, "a point disputed", &bp), 0, q, DISPUTED)
}

/// Point 0 of `st` answered by D: the model's verdict taken by the engine, the other refused.
fn end_answered(w: &W, on: &Bilateral, st: &Statement, value: u64, tk: &PosWithdraw) -> bool {
    let q = disputed(w, st, value, 0);
    let script = if st.kind == KIND_POSITION_WITHDRAW || is_step(st.kind, tk) { "KpfBiAnswerWithdraw" } else { "KpfBiAnswerClose" };
    let fa = coin(&w.d, w.k());
    let (b, right) = tb::bilateral_answer_withdraw(&w.lib, &q, on, tk, &w.script(script), xk(&w.d), w.payer(&w.d, &fa), None).expect("an answer");
    ok(w, if right { "the end answered RIGHT" } else { "the end answered WRONG" }, &b);
    let fa = coin(&w.d, w.k());
    let (forced, _) = tb::bilateral_answer_withdraw(&w.lib, &q, on, tk, &w.script(script), xk(&w.d), w.payer(&w.d, &fa), Some(!right)).expect("built");
    assert!(!refused(w, &forced).is_empty(), "the other verdict is refused");
    right
}

/// Row k of `st` answered by D: the model's verdict taken, the other refused.
fn row_answered(w: &W, x: &Bilateral, st: &Statement, value: u64, tk: &PosWithdraw, k: i64) -> bool {
    let point = 2 * k - 1;
    let q = disputed(w, st, value, point);
    let i = k as usize;
    let prev = x.chain_before(i - 1);
    let on = x.bound_by(KIND_POSITION_WITHDRAW, tk.side, st.t0, &st.stater_key);
    let answer = |force: Option<bool>| {
        let fc = coin(&w.d, w.k());
        if x.fee_of(i - 1).is_some() {
            tb::bilateral_answer_row_fee(&w.lib, &q, &on, tk, point, &prev, &w.script("KpfBiAnswerRowHoldingFee"), xk(&w.d), w.payer(&w.d, &fc), force)
        } else {
            tb::bilateral_answer_row(&w.lib, &q, tk, point, &prev, &x.legs[i - 1], &w.script("KpfStmtAnswerRow"), xk(&w.d), w.payer(&w.d, &fc), force)
        }
        .expect("an answer")
    };
    let (ba, right) = answer(None);
    ok(w, if right { "row k answered RIGHT" } else { "row k answered WRONG" }, &ba);
    let (forced, _) = answer(Some(!right));
    assert!(!refused(w, &forced).is_empty(), "the other verdict is refused");
    right
}

/// The statement `st` (landed in `sg` at output 0) applied by `KpfStmtApply`: the position written and what it holds.
fn applied(w: &W, sg: &OSigned, st: &Statement) -> OSigned {
    let fc = coin(&w.c, w.k());
    let ab = tb::bilateral_apply(&w.lib, &nth(sg, 0, *st, LANDED), &w.script("KpfStmtApply"), w.payer(&w.c, &fc)).expect("an apply");
    ok(w, "the leg out applied", &ab)
}

/// A note of `side` of `x` naming leg `k`, with the levels, keeps and time given, placed by the side's key.
#[allow(clippy::too_many_arguments)]
fn note(w: &W, x: &Bilateral, side: i64, k: i64, lo: i64, hi: i64, keep_lo: i64, keep_hi: i64, after: i64) -> OLive<ExitNote> {
    let hu = exit::ticket_h_183(x, side, k, keep_lo, keep_hi).expect("the ticket's h");
    placed(w, ExitNote { hu, key: x.key_of(side).unwrap(), side, lo, hi, after, expiry: 0, fee: FEE, k, keep_lo, keep_hi })
}

fn placed(w: &W, nt: ExitNote) -> OLive<ExitNote> {
    nt.check(TICKET).expect("an exit note place takes");
    let n = w.k();
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let who = w.who_of(&nt.key);
    let f = coin(who, n);
    let b = tb::bilateral_offer_place_noted(&w.lib, &anchor, &w.script("KpfOfferPlaceBilateral"), &nt.offer(), TICKET as u64, w.payer(who, &f), exit::ticket_payload(&[nt])).expect("a placement");
    let sg = ok(w, "a ticket placed", &b);
    find(w, &sg, &nt.hash(), nt, 6_000)
}

/// A close of `side` at `a` of `t0` by `by` through a ticket of fee `FEE`, as the model's arithmetic writes it (no
/// refusal checked).
fn forged_close(x: &Bilateral, side: i64, a: &[i64], t0: i64, held: i64, by: [u8; 32]) -> (Statement, PosWithdraw) {
    let named = x.end_named();
    let rows = x.trace_without_at(a, named, t0);
    let b = x.bound_by(KIND_POSITION_CLOSE, side, t0, &by);
    let e = b.ended(KIND_POSITION_CLOSE, side, named, &rows, &by).expect("an end");
    let e = b.exit_end(&e, side, &by, FEE).expect("the fee");
    let mut list = b.end_outs(&e, &by).expect("entries").list().to_vec();
    list.push(Out { key: true, to: by, value: FEE });
    let outs = Outs::of(&list).expect("entries");
    let leave = (named == 1).then(|| (Head::of(&x.legs[0]), kpf_protocol::reserve::units_of(&x.legs[0])));
    let tk = PosWithdraw { side, amount: e.fee, rows, skip: named, leave };
    (Statement { position: b.hash(), dispute_period: x.dispute_period, max_delay: x.t.late_daa, kind: KIND_POSITION_CLOSE, t0, arg: tk.arg(), outs, bond: x.bond_of(side), stater_key: by, held }, tk)
}

/// The position a leg out of leg `k` writes, computed apart from the model's \`took_out_at\`: the bound position with every
/// leg but k entered again at its price (a fee leg's clock moved by its whole ticks), leg k gone with its fee, the gain
/// at the last row in A's margin, the amount out of the side's, both asks and the other side's margin scaled by the
/// notional that stays (exact: the script's arithmetic below 2^31 sompi per unit of N), the count one less.
fn out_apart(on: &Bilateral, side: i64, amount: i64, k: usize, a: &[i64], t0: i64) -> (Bilateral, i64) {
    let rows = on.trace_without_at(a, k as i64, t0);
    let last = *rows.last().unwrap();
    let mut x = on.clone();
    x.a_margin += last.gain;
    x.b_margin -= last.gain;
    if side == SIDE_A {
        x.a_margin -= amount;
    } else {
        x.b_margin -= amount;
    }
    let n = last.wa;
    let w = worth(on.legs[k - 1].size, a[k - 1], on.legs[k - 1].scale);
    let up = |c: i64| -> i64 {
        let kk = n / (1 << 31) + 1;
        let nk = n / kk;
        let mk = ((n - w + kk - 1) / kk).min(nk);
        (c / nk) * mk + ((c % nk) * mk + nk - 1) / nk
    };
    x.a_counter_margin = up(on.a_counter_margin);
    x.b_counter_margin = up(on.b_counter_margin);
    let mo = x.margin_of(3 - side);
    let mut f = mo - up(mo);
    f = f.min(x.a_margin + x.b_margin - NOTE_MIN);
    if f < PAY_MIN {
        f = 0;
    }
    if side == SIDE_A {
        x.b_margin -= f;
    } else {
        x.a_margin -= f;
    }
    let fees: Vec<Option<HoldingFee>> = (0..on.legs.len()).map(|i| on.fee_of(i).map(|fe| fe.paid_to(&on.legs[i], t0).1)).collect();
    x.legs = on.legs.iter().zip(a).map(|(l, p)| XLeg { entry: *p, ..*l }).collect();
    x.legs.remove(k - 1);
    if on.has_fee() {
        let mut fs = fees;
        fs.remove(k - 1);
        x.fees = if fs.iter().all(|f| f.is_none()) { vec![] } else { fs };
    }
    x.count -= 1;
    (x, f)
}

/// Positions of 2 to 6 legs of three markets, alternately long and short, a fee leg among them where `fee`; each side's
/// own leg out of leg 1, the middle and the last, taking nothing out and then the most: stated, row k and the end RIGHT,
/// applied, the position after and the payments as computed apart.
#[test]
fn legs_out_of_two_to_six_legs() {
    let w = world();
    let mut leg_out_tx = 0;
    for n in 2..=6usize {
        for fee in [None, Some(n - 1)] {
            let legs: Vec<(i64, i64, i64, usize)> = (0..n).map(|i| ((2 + i as i64) * SC, if i % 2 == 0 { LONG } else { SHORT }, P10 + 10_000_000 * i as i64, i % 3)).collect();
            let pos = pos_legs(&w, &legs, 40 * KAS, 40 * KAS, fee, w.k());
            let a: Vec<i64> = legs.iter().enumerate().map(|(i, l)| l.2 + if i % 2 == 0 { 20_000_000 } else { -10_000_000 }).collect();
            for (k, side) in [(1usize, SIDE_A), ((n + 1) / 2, SIDE_B), (n, SIDE_A)] {
                for most in [false, true] {
                    let x = &pos.s;
                    let held = pos.value as i64;
                    let amount = if most { x.take_max_out_at(side, &a, T0, k as i64) } else { 0 };
                    let who = w.who_of(&x.key_of(side).unwrap());
                    let f = coin(who, w.k());
                    let (b, st, tk) = tb::bilateral_leg_out(&w.lib, &pos, &w.script("KpfBiState"), side, amount, k as i64, &a, T0, w.payer(who, &f)).unwrap_or_else(|m| panic!("{n} legs, leg {k} of side {side}, most {most}: {m}"));
                    assert_eq!((tk.leg_out(), tk.out_units()), (k as i64, legs[k - 1].0), "said's 16..24 names leg k, 108..116 its units");
                    let sg = ok(&w, "a leg out stated", &b);
                    leg_out_tx = leg_out_tx.max(sg.mass.size);
                    let on = x.bound_by(KIND_POSITION_WITHDRAW, side, T0, &xk(who));
                    assert_eq!(st.position, on.hash(), "the side's own key writes its time");
                    if !most || k == n {
                        assert!(row_answered(&w, x, &st, sg.tx.outputs[0].value, &tk, k as i64), "row k RIGHT: the leg named, its head and units, the chain passing it by");
                        assert!(end_answered(&w, &on, &st, sg.tx.outputs[0].value, &tk), "the end RIGHT");
                    }
                    let sa = applied(&w, &sg, &st);
                    let (want, fpaid) = out_apart(&on, side, amount, k, &a, T0);
                    let after = on.after_of(&tk, T0).expect("the model's position after");
                    assert_eq!(after, want, "the position after as computed apart: {n} legs, leg {k}");
                    assert_eq!(after.legs.len(), n - 1);
                    assert_eq!(after.count % MARK, (n - 1) as i64, "the count one less");
                    assert_eq!(after.marked(), x.marked(), "the mark kept");
                    assert_eq!(after.flagged(), x.flagged(), "the fee's flag kept, once a fee leg was there");
                    assert_eq!(sa.tx.outputs[0].script_public_key, hash_spk(&w.lib, &after.hash()), "KpfStmtApply writes the position outs names");
                    let other = x.key_of(3 - side).unwrap();
                    assert_eq!(paid_to(&sa, &other), fpaid, "the other side paid its margin on the leg");
                    assert_eq!(paid_to(&sa, &xk(who)), amount + st.bond, "the stater paid its amount and its bond");
                    assert_eq!(sa.tx.outputs[0].value as i64, held - amount - fpaid, "the position holds the rest");
                }
            }
        }
    }
    println!("a leg out of six legs stated: {leg_out_tx} bytes at the most");
}

/// The book P12 (docs/DESIGN-LEG-OUT.md, the book P12 and section 6, E1): A long 10 of M1 at 10 and long 5 of M2 at 20
/// against B, merged, 20 KAS each, asks 4 KAS each. A's ticket of M2 stops at 19 keeping nothing; M2 at 18.9 and M1 at
/// 10.2; a stranger takes M2's leg out through it, the fee 0.2: A 16.3, B 12.1985 (23.5 scaled to 102 / 196.5), the asks
/// 2.0763, f 11.3015 to B, the pot 28.4985, to the sompi.
#[test]
fn the_book_p12() {
    let w = world();
    let mut pos = pos_legs(&w, &[(10 * SC, LONG, P10, 0), (5 * SC, LONG, 2 * P10, 1)], 20 * KAS, 20 * KAS, None, w.k());
    pos.s.a_counter_margin = 4 * KAS;
    pos.s.b_counter_margin = 4 * KAS;
    pos.s.check().expect("P12");
    let x = pos.s.clone();
    let held = pos.value as i64;
    let a = [1_020_000_000, 1_890_000_000];
    let stop2 = note(&w, &x, SIDE_A, 2, 1_900_000_000, 0, 0, 0, 0);
    let stop1 = note(&w, &x, SIDE_A, 1, 950_000_000, 0, 0, 0, 0);
    let script = w.script("KpfBiState");
    // The close through the ticket is refused on several legs, by the model and by KpfBiState.
    assert!(x.exit_by(SIDE_A, &a, T0, held, xk(&w.f), &stop2.s).is_err(), "the model refuses a ticket's close on two legs");
    let (stc, tkc) = forged_close(&x, SIDE_A, &a, T0, held, xk(&w.f));
    let f = coin(&w.f, w.k());
    let bc = tb::bilateral_state_exit(&w.lib, &pos, &stop2, &script, &stc, &tkc.said(), w.payer(&w.f, &f)).expect("built");
    assert_eq!(refused(&w, &bc), vec![1], "KpfBiState refuses a close through a ticket on two legs");
    // The leg out of M2 through it, by a stranger.
    let f = coin(&w.f, w.k());
    let (b, st, tk) = tb::bilateral_ticket_out(&w.lib, &pos, &stop2, &script, SIDE_A, &a, T0, xk(&w.f), w.payer(&w.f, &f)).expect("the ticket's leg out");
    let sg = ok(&w, "a stranger takes M2's leg out through A's ticket", &b);
    println!("a leg out through a ticket: {} bytes, compute mass {}, storage mass {}", sg.mass.size, sg.mass.compute, sg.mass.storage);
    assert_eq!(st.position, x.hash(), "a stranger writes no time");
    assert_eq!(find(&w, &sg, &stop2.s.hash(), stop2.s, LANDED).value, stop2.value, "the ticket written again as it was");
    assert!(end_answered(&w, &x, &st, sg.tx.outputs[0].value, &tk), "the end RIGHT");
    assert!(row_answered(&w, &x, &st, sg.tx.outputs[0].value, &tk, 2), "row 2 RIGHT");
    let sa = applied(&w, &sg, &st);
    let after = x.after_of(&tk, T0).expect("the position after");
    assert_eq!((after.a_margin, after.b_margin), (1_630_000_000, 1_219_847_329), "A 16.3; B 23.5 scaled to 102 / 196.5, rounded up");
    assert_eq!((after.a_counter_margin, after.b_counter_margin), (207_633_588, 207_633_588), "the asks 2.0763");
    assert_eq!(paid_to(&sa, &xk(&w.b)), 1_130_152_671, "f, 11.3015 KAS, to B");
    assert_eq!(paid_to(&sa, &xk(&w.f)), FEE + st.bond, "the stranger: the fee and its bond");
    assert_eq!(after.pot(), 2_849_847_329, "the pot 28.4985");
    assert_eq!((after.legs.len(), after.legs[0].entry, after.legs[0].market), (1, 1_020_000_000, w.markets[0].id()), "M1's leg goes on, entered again at 10.2");
    assert_eq!(sa.tx.outputs[0].script_public_key, hash_spk(&w.lib, &after.hash()));
    let rows = x.trace_without_at(&a, 2, T0);
    assert_eq!(x.floor_cut(SIDE_A, rows.last().unwrap(), 9_450_000_000), 561_000_000, "A's floor on what stays: 5.61");
    assert_eq!(x.line_at(SIDE_B, rows.last().unwrap()), (2_350_000_000, 884_250_000), "B's due 23.5 against its line 8.8425 on the whole");
    // After it: the ticket of M1 fits the position after and fires there; the one of M2 fits nothing.
    assert_eq!(stop1.s.on_183(&after).map(|n| n.k), Some(1), "the ticket of M1 stands on the leg that stays");
    assert!(stop2.s.on_183(&after).is_none(), "the ticket of M2 fires on nothing: its leg is gone");
    let live = find(&w, &sa, &after.hash(), after.clone(), (T0 + 700) as u64);
    let t1 = grid_after(T0 + 700);
    let f = coin(&w.f, w.k());
    let (b1, _, _, _) = tb::bilateral_exit(&w.lib, &live, &stop1, &script, SIDE_A, &[940_000_000], t1, xk(&w.f), w.payer(&w.f, &f)).expect("on one leg the ticket closes");
    ok(&w, "on the one leg left, the ticket of M1 closes the position, as built", &b1);
    // Another k: the leg out of leg 1 through the ticket of leg 2, refused.
    let tk1 = PosWithdraw::of_leg_out(SIDE_A, FEE, x.trace_without_at(&a, 1, T0), 1, &x.legs[0]);
    let held_outs = Outs::read(&take_outs_of(&x, SIDE_A, T0, &tk1.said(), &xk(&w.f), held).unwrap()).unwrap();
    let st1 = Statement { position: x.hash(), dispute_period: x.dispute_period, max_delay: x.t.late_daa, kind: KIND_POSITION_WITHDRAW, t0: T0, arg: tk1.arg(), outs: held_outs, bond: x.bond_of(SIDE_A), stater_key: xk(&w.f), held };
    let f = coin(&w.f, w.k());
    let b1 = tb::bilateral_state_exit(&w.lib, &pos, &stop2, &script, &st1, &tk1.said(), w.payer(&w.f, &f)).expect("built");
    assert_eq!(refused(&w, &b1), vec![1], "a leg out of another leg than the ticket's: refused");
    // A level that keeps units, the leg named: refused (it asks a part).
    let keep = note(&w, &x, SIDE_A, 2, 1_900_000_000, 0, 2 * SC, 0, 0);
    let f = coin(&w.f, w.k());
    let bk = tb::bilateral_state_exit(&w.lib, &pos, &keep, &script, &st, &tk.said(), w.payer(&w.f, &f)).expect("built");
    assert_eq!(refused(&w, &bk), vec![1], "a level that keeps units takes no leg out");
    assert!(x.out_by(SIDE_A, &a, T0, held, xk(&w.f), &keep.s).is_err(), "nor does the model");
    // The time takes the leg out: a ticket of M2 with no level and its time come.
    let timed = note(&w, &x, SIDE_A, 2, 0, 0, 0, 0, T0);
    let f = coin(&w.f, w.k());
    let (bt, _, tkt) = tb::bilateral_ticket_out(&w.lib, &pos, &timed, &script, SIDE_A, &[P10, 2 * P10], T0, xk(&w.f), w.payer(&w.f, &f)).expect("the time's leg out");
    ok(&w, "the ticket's time takes its leg out", &bt);
    assert_eq!(tkt.leg_out(), 2);
    let (stt, tkct) = forged_close(&x, SIDE_A, &[P10, 2 * P10], T0, held, xk(&w.f));
    let f = coin(&w.f, w.k());
    let btc = tb::bilateral_state_exit(&w.lib, &pos, &timed, &script, &stt, &tkct.said(), w.payer(&w.f, &f)).expect("built");
    assert_eq!(refused(&w, &btc), vec![1], "the time closes no position of two legs");
    // A's own leg out ends its tickets (its time written).
    let f = coin(&w.a, w.k());
    let (bo, sto, tko) = tb::bilateral_leg_out(&w.lib, &pos, &script, SIDE_A, 0, 2, &a, T0, w.payer(&w.a, &f)).expect("A's own leg out");
    let so = ok(&w, "A's own leg out", &bo);
    let on = x.bound_by(KIND_POSITION_WITHDRAW, SIDE_A, T0, &xk(&w.a));
    let after_own = on.after_of(&tko, T0).unwrap();
    assert!(stop1.s.on_183(&after_own).is_none(), "A's own leg out wrote A's time: its ticket of M1 ends");
    applied(&w, &so, &sto);
    // B's own leg out leaves A's ticket standing (B's time written, not A's).
    let f = coin(&w.b, w.k());
    let (bb, _, tkb) = tb::bilateral_leg_out(&w.lib, &pos, &script, SIDE_B, 0, 2, &a, T0, w.payer(&w.b, &f)).expect("B's own leg out");
    ok(&w, "B's own leg out", &bb);
    let after_b = x.bound_by(KIND_POSITION_WITHDRAW, SIDE_B, T0, &xk(&w.b)).after_of(&tkb, T0).unwrap();
    assert_eq!(stop1.s.on_183(&after_b).map(|n| n.k), Some(1), "the counterparty's leg out leaves A's ticket of M1 standing");
    // One leg: the ticket closes, as built; a leg out of it refused.
    let one = pos_legs(&w, &[(10 * SC, LONG, P10, 0)], 20 * KAS, 20 * KAS, None, w.k());
    let nt1 = note(&w, &one.s, SIDE_A, 1, 950_000_000, 0, 0, 0, 0);
    let f = coin(&w.f, w.k());
    let (bc1, _, _, _) = tb::bilateral_exit(&w.lib, &one, &nt1, &script, SIDE_A, &[940_000_000], T0, xk(&w.f), w.payer(&w.f, &f)).expect("the close of one leg");
    ok(&w, "a ticket closes a position of one leg", &bc1);
    assert!(one.s.out_by(SIDE_A, &[940_000_000], T0, one.value as i64, xk(&w.f), &nt1.s).is_err(), "no leg out of one leg");
}

/// E2 (docs/DESIGN-LEG-OUT.md, 6): P12 at M1 11.5 and M2 19.4, A's gain 12, B's due 8 against its line 9.54: A's stop of
/// M2 at 19.5 fires but the leg out is WRONG (the model refuses it; stated anyway, its end is WRONG). At 19.10 B stands
/// at its line (9.5 against 9.4725) and the leg out is RIGHT.
#[test]
fn e2_the_other_side_below_its_line() {
    let w = world();
    let mut pos = pos_legs(&w, &[(10 * SC, LONG, P10, 0), (5 * SC, LONG, 2 * P10, 1)], 20 * KAS, 20 * KAS, None, w.k());
    pos.s.a_counter_margin = 4 * KAS;
    pos.s.b_counter_margin = 4 * KAS;
    let x = pos.s.clone();
    let held = pos.value as i64;
    let stop2 = note(&w, &x, SIDE_A, 2, 1_950_000_000, 0, 0, 0, 0);
    let a = [1_150_000_000, 1_940_000_000];
    let rows = x.trace_without_at(&a, 2, T0);
    assert_eq!(x.line_at(SIDE_B, rows.last().unwrap()), (800_000_000, 954_000_000), "B's due 8 against its line 9.54");
    let why = x.out_by(SIDE_A, &a, T0, held, xk(&w.f), &stop2.s).err().expect("refused by the model").to_string();
    assert!(why.contains("other side stands below"), "said why: {why}");
    let tk = PosWithdraw::of_leg_out(SIDE_A, FEE, rows, 2, &x.legs[1]);
    let (sg, st) = stated(&w, &pos, &tk, &w.f, Some(&stop2), T0);
    assert!(!end_answered(&w, &x, &st, sg.tx.outputs[0].value, &tk), "WRONG while B is below its line");
    let a2 = [1_150_000_000, 1_910_000_000];
    let rows2 = x.trace_without_at(&a2, 2, T0);
    assert_eq!(x.line_at(SIDE_B, rows2.last().unwrap()), (950_000_000, 947_250_000), "B 9.5 against its line 9.4725");
    let f = coin(&w.f, w.k());
    let (b, st2, tk2) = tb::bilateral_ticket_out(&w.lib, &pos, &stop2, &w.script("KpfBiState"), SIDE_A, &a2, T0, xk(&w.f), w.payer(&w.f, &f)).expect("the leg out at 19.10");
    let sg2 = ok(&w, "the leg out at 19.10", &b);
    assert!(end_answered(&w, &x, &st2, sg2.tx.outputs[0].value, &tk2), "RIGHT once B stands at its line");
}

/// What is refused or answered WRONG on the 183 form (docs/DESIGN-LEG-OUT.md, 11).
#[test]
fn wrong_or_refused_183() {
    let w = world();
    let script = w.script("KpfBiState");
    // A leg out of one leg: refused by the model and by KpfBiState.
    let one = pos_legs(&w, &[(10 * SC, LONG, P10, 0)], 20 * KAS, 20 * KAS, None, w.k());
    assert!(one.s.take_out(SIDE_A, 0, 1, &[P10], T0, one.value as i64).is_err(), "the model refuses a leg out of one leg");
    let tk1 = PosWithdraw::of_leg_out(SIDE_A, 0, one.s.trace_without_at(&[P10], 1, T0), 1, &one.s.legs[0]);
    assert!(take_outs_of(&one.s, SIDE_A, T0, &tk1.said(), &xk(&w.a), one.value as i64).is_none(), "nor KpfBiState's outputs");
    // (Its outputs as if the count were two: KpfBiState refuses it before it reads them.)
    let plain = PosWithdraw { side: SIDE_A, amount: PAY_MIN, rows: one.s.trace_at(&[P10], T0), skip: 0, leave: None };
    let o = Outs::read(&take_outs_of(&one.s, SIDE_A, T0, &plain.said(), &xk(&w.a), one.value as i64).unwrap()).unwrap();
    let on1 = one.s.bound_by(KIND_POSITION_WITHDRAW, SIDE_A, T0, &xk(&w.a));
    let st1 = Statement { position: on1.hash(), dispute_period: one.s.dispute_period, max_delay: one.s.t.late_daa, kind: KIND_POSITION_WITHDRAW, t0: T0, arg: tk1.arg(), outs: o, bond: one.s.bond_of(SIDE_A), stater_key: xk(&w.a), held: one.value as i64 };
    let f = coin(&w.a, w.k());
    let b = tb::bilateral_state(&w.lib, &one, &script, &st1, &tk1.said(), w.payer(&w.a, &f)).expect("built");
    assert_eq!(refused(&w, &b), vec![1], "KpfBiState refuses a leg out of one leg");
    assert!(!end_answered(&w, &on1, &st1, (one.value as i64 + st1.bond) as u64, &tk1), "and its end, forged, is WRONG");
    // A position of three legs, two markets.
    let pos = pos_legs(&w, &[(10 * SC, LONG, P10, 0), (5 * SC, SHORT, 2 * P10, 1), (3 * SC, LONG, P10, 0)], 30 * KAS, 30 * KAS, None, w.k());
    let x = pos.s.clone();
    let held = pos.value as i64;
    let a = [1_010_000_000, 1_990_000_000, 1_010_000_000];
    let on = x.bound_by(KIND_POSITION_WITHDRAW, SIDE_A, T0, &xk(&w.a));
    let good = PosWithdraw::of_leg_out(SIDE_A, 0, x.trace_without_at(&a, 2, T0), 2, &x.legs[1]);
    // 16..24 of a liquidation of several legs: a whole naming leg 2, WRONG at KpfBiAnswerClose.
    let liq = PosWithdraw { side: SIDE_A, amount: PAY_MIN, ..good.clone() };
    let onl = x.bound(KIND_POSITION_LIQUIDATE, SIDE_A, T0);
    let stl = Statement { position: onl.hash(), dispute_period: x.dispute_period, max_delay: x.t.late_daa, kind: KIND_POSITION_LIQUIDATE, t0: T0, arg: liq.arg(), outs: Outs::of(&[Out { key: true, to: xk(&w.a), value: held }]).unwrap(), bond: x.bond_of(SIDE_B), stater_key: xk(&w.b), held };
    assert!(!end_answered(&w, &onl, &stl, (held + stl.bond) as u64, &liq), "a liquidation that names a leg of several: WRONG");
    // The head lied (the scale), the units lied: KpfBiState takes them, row 2 WRONG.
    for lie in 0..2 {
        let mut tk = good.clone();
        let (h, u) = tk.leave.unwrap();
        tk.leave = Some(if lie == 0 { (Head { scale: h.scale + 1, ..h }, u) } else { (h, u + 1) });
        let (sg, st) = stated(&w, &pos, &tk, &w.a, None, T0);
        assert!(!row_answered(&w, &x, &st, sg.tx.outputs[0].value, &tk, 2), "row 2 WRONG: the head or the units lied");
    }
    // Point 0 forged WRONG: the count not lowered, lowered by two, f a sompi off.
    let right = Outs::read(&take_outs_of(&x, SIDE_A, T0, &good.said(), &xk(&w.a), held).unwrap()).unwrap();
    let after = on.after_of(&good, T0).unwrap();
    let f_paid = right.list().iter().skip(1).map(|o| o.value).sum::<i64>();
    for (what, mut y, fp) in [("the count not lowered", after.clone(), f_paid), ("the count lowered by two", after.clone(), f_paid), ("f a sompi more", after.clone(), f_paid + 1)] {
        match what {
            "the count not lowered" => y.count += 1,
            "the count lowered by two" => y.count -= 1,
            _ => y.b_margin -= 1,
        }
        let mut list = vec![Out { key: false, to: y.hash(), value: held - fp }];
        if fp > 0 {
            list.push(Out { key: true, to: xk(&w.b), value: fp });
        }
        let st = Statement { position: on.hash(), dispute_period: x.dispute_period, max_delay: x.t.late_daa, kind: KIND_POSITION_WITHDRAW, t0: T0, arg: good.arg(), outs: Outs::of(&list).unwrap(), bond: x.bond_of(SIDE_A), stater_key: xk(&w.a), held };
        assert!(!end_answered(&w, &on, &st, (held + st.bond) as u64, &good), "{what}: WRONG");
    }
    // The floor on what stays passed: an amount above the most, stated anyway, WRONG.
    let most = x.take_max_out_at(SIDE_A, &a, T0, 2);
    assert!(x.take_out(SIDE_A, most + PAY_MIN, 2, &a, T0, held).is_err(), "the model refuses more than the most");
    let over = PosWithdraw { amount: most + PAY_MIN, ..good.clone() };
    let (sg, st) = stated(&w, &pos, &over, &w.a, None, T0);
    assert!(!end_answered(&w, &on, &st, sg.tx.outputs[0].value, &over), "above the floor on what stays: WRONG");
    // The stater below its own line: A at a loss below its line, its own leg out stated anyway, WRONG.
    let low = [920_000_000, 2_220_000_000, 920_000_000];
    let rl = x.trace_without_at(&low, 2, T0);
    assert!(x.below_line(SIDE_A, rl.last().unwrap()), "A below its line");
    assert!(x.take_out(SIDE_A, 0, 2, &low, T0, held).is_err(), "the model refuses it");
    let tl = PosWithdraw::of_leg_out(SIDE_A, 0, rl, 2, &x.legs[1]);
    let (sg, st) = stated(&w, &pos, &tl, &w.a, None, T0);
    assert!(!end_answered(&w, &on, &st, sg.tx.outputs[0].value, &tl), "the stater below its line: WRONG");
    // A leg out names its leg: the 16..24 of a part is nothing; a stater that is not the side's key, without a ticket: refused.
    let f = coin(&w.f, w.k());
    let ost = Statement { stater_key: xk(&w.f), ..st };
    let b = tb::bilateral_state(&w.lib, &pos, &script, &ost, &tl.said(), w.payer(&w.f, &f)).expect("built");
    assert!(refused(&w, &b).contains(&1), "a leg out by a key of no side without its ticket: refused");
}

/// Two marked positions of two markets merged by nobody's signature (as a stranger sends it): A's ticket of market 1
/// keeping nothing, its input the later, stands on the merged position; at its stop a stranger takes market 1's leg
/// out alone, market 2's leg going on.
#[test]
fn a_merge_by_nobody_then_a_stop_of_one_market() {
    let w = world();
    let p1 = pos_legs(&w, &[(10 * SC, LONG, P10, 0)], 20 * KAS, 20 * KAS, None, w.k());
    let mut p2 = pos_legs(&w, &[(5 * SC, LONG, 2 * P10, 1)], 20 * KAS, 20 * KAS, None, w.k());
    p2.daa = 5_900;
    let stop1 = note(&w, &p1.s, SIDE_A, 1, 950_000_000, 0, 0, 0, 0);
    let f = vec![fund_at(xk(&w.f), w.k(), 6_400)];
    let (bm, m) = tb::bilateral_merge(&w.lib, &p1, &p2, &w.script("KpfBiMerge"), By::Nobody, w.payer(&w.f, &f)).expect("a merge by nobody across markets");
    let sm = ok(&w, "merged by nobody's signature", &bm);
    let merged = find(&w, &sm, &m.hash(), m.clone(), 6_500);
    let k1 = stop1.s.on_183(&m).map(|n| n.k).expect("A's ticket of market 1 stands on the merged position");
    let a: Vec<i64> = m.legs.iter().map(|l| if l.market == w.markets[0].id() { 940_000_000 } else { 2 * P10 }).collect();
    let f = coin(&w.f, w.k());
    let (b, st, tk) = tb::bilateral_ticket_out(&w.lib, &merged, &stop1, &w.script("KpfBiState"), SIDE_A, &a, T0, xk(&w.f), w.payer(&w.f, &f)).expect("the stop's leg out");
    let sg = ok(&w, "the stop of market 1 takes market 1's leg out", &b);
    let after = m.after_of(&tk, T0).unwrap();
    assert_eq!(tk.leg_out(), k1);
    assert_eq!(after.legs.iter().map(|l| l.market).collect::<Vec<_>>(), vec![w.markets[1].id()], "market 2's leg goes on alone");
    applied(&w, &sg, &st);
}

// ================================================================================================================ 249

/// `held - owed >= F` (rebuild D, 4.1).
fn floors_kept(r: &Reserve) {
    assert!(r.held - r.owed >= r.floors(), "the reserve holds what it owes and its floors: held {} owed {} F {}", r.held, r.owed, r.floors());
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

#[allow(clippy::too_many_arguments)]
fn order(tpl: [u8; 32], owner: &Keypair, r: Option<&Opened>, way: i64, units: i64, limit: i64, margin: i64, fee: i64) -> EitherOrder {
    EitherOrder { tpl, owner: xk(owner), sid: r.map(|o| o.r.s.sid).unwrap_or(NONE), direction: way + TAKES_BEHIND + 10, left: units, price: limit, margin: if r.is_some() { margin.max(BEHIND_LEAST) } else { margin }, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee, first: 0, seed: [0; 8] }
}

fn place(w: &W, o: &EitherOrder, daa: u64) -> OLive<EitherOrder> {
    let n = w.k();
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let who = w.who_of(&o.owner);
    let f = coin(who, n);
    let b = eb::place_behind(&w.lib, &anchor, &w.script("KpfOrderPlace"), o, &shown(&o.tpl), w.payer(who, &f)).expect("a placement");
    let sg = ok(w, "an order placed", &b);
    find(w, &sg, &o.hash(), *o, daa)
}

/// A leg of a position built here: its market (and the reserve's row), the direction of the side in the position (1
/// long), its units, its price and its holding fee.
#[derive(Clone, Copy)]
struct Spec {
    market: usize,
    way: i64,
    n: i64,
    x: i64,
    fee: Option<i64>,
}

fn spec(market: usize, way: i64, units: i64, x: i64) -> Spec {
    Spec { market, way, n: units * SC, x, fee: None }
}

/// `who` in the position on side `way` of market `s.market` with `margin`, against `owner` behind R: the position and R
/// after its take; or, `both`, `who` behind its own reserve `rw` too.
fn facing(w: &W, r: &Opened, owner: &Keypair, who: &Keypair, rw: Option<&Opened>, margin: i64, s: Spec) -> (OLive<Either>, Opened, Option<Opened>) {
    let tpl = known(w.tpl(s.market).bytes());
    let daa = if s.fee.is_some() { CLOCK as u64 } else { 6_000 };
    let k = s.fee.unwrap_or(0);
    let fee_of = |way: i64| if way == 1 { k } else { -k };
    let mine = place(w, &order(tpl, who, rw, s.way, s.n, s.x, margin, fee_of(s.way)), daa);
    let theirs = place(w, &order(tpl, owner, Some(r), 3 - s.way, s.n, s.x, 0, fee_of(3 - s.way)), daa);
    let (long, short) = if s.way == 1 { (&mine, &theirs) } else { (&theirs, &mine) };
    let t1 = w.take();
    let t2 = w.take();
    let behind = Behind { reserve: &r.r, seed: r.seed, row: s.market, take: &t1 };
    let mine_behind = rw.map(|o| Behind { reserve: &o.r, seed: o.seed, row: s.market, take: &t2 });
    let (ba, bb) = if s.way == 1 { (mine_behind.as_ref(), Some(&behind)) } else { (Some(&behind), mine_behind.as_ref()) };
    let f = coin(&w.f, w.k());
    let (bt, mb) = eb::match_behind(&w.lib, &w.tpl(s.market), long, short, ba, bb, &w.script("KpfOrderMatchBehind"), s.n, s.x, w.payer(&w.f, &f)).expect("a match");
    let sg = ok(w, "a match", &bt);
    let pos = find(w, &sg, &mb.m.position.hash(), mb.m.position.clone(), 6_000);
    let (ra, rb) = (mb.a.map(|x| find(w, &sg, &x.hash(), x, 6_000)), mb.b.map(|x| find(w, &sg, &x.hash(), x, 6_000)));
    let (theirs_r, mine_r) = if s.way == 1 { (rb, ra) } else { (ra, rb) };
    (pos, Opened { r: theirs_r.expect("R took the leg"), seed: r.seed }, rw.map(|o| Opened { r: mine_r.expect("the other reserve took it"), seed: o.seed }))
}

/// `who` in the position (or behind its own reserve where `both`) a leg against `owner` behind R, a position of `specs`
/// merged (by nobody; by both where a fee leg is among them or both sides are behind): the position, R and `who`'s.
fn legs_pos(w: &W, owner: &Keypair, held: i64, who: &Keypair, margin: i64, specs: &[Spec], both: bool) -> (OLive<Either>, Opened, Option<Opened>) {
    let mut r = open(w, owner, held);
    let mut rw = both.then(|| open(w, who, held));
    let mut pos: Option<OLive<Either>> = None;
    for (i, s) in specs.iter().enumerate() {
        let (p, r2, rw2) = facing(w, &r, owner, who, rw.as_ref(), margin, *s);
        r = r2;
        rw = rw2;
        let landed = 6_000 + 300 * i as u64;
        pos = Some(match pos {
            None => p,
            Some(q) => {
                let f = vec![fund_at(xk(&w.f), w.k(), landed)];
                let fee = q.s.flagged() || p.s.flagged();
                let (b, m) = if fee {
                    eb::merge_behind_fee(&w.lib, &q, &p, &w.script("KpfBiMergeHoldingFeeBehind"), w.payer(&w.f, &f)).expect("a merge with a fee leg")
                } else {
                    eb::merge_behind(&w.lib, &q, &p, &w.script("KpfBiMergeBehind"), if both { By::Both } else { By::Nobody }, w.payer(&w.f, &f)).expect("a merge across markets")
                };
                let sg = ok(w, "legs merged", &b);
                find(w, &sg, &m.hash(), m, landed)
            }
        });
    }
    (pos.expect("a leg"), r, rw)
}

/// A leg out stated on several legs behind a reserve, landed 10 DAA after its time.
struct Stated {
    st: OLive<Statement>,
    tk: PosWithdraw,
    m: Marked,
    on: Either,
    r: OLive<Reserve>,
}

/// `side`'s own leg out of leg `k` of `pos` (R behind) at `a` of `t0`, taking out `amount`; or through the side's ticket
/// `nt` by `by`.
#[allow(clippy::too_many_arguments)]
fn out_behind(w: &W, pos: &OLive<Either>, r: &OLive<Reserve>, side: i64, amount: i64, k: i64, a: &[i64], t0: i64, nt: Option<(&OLive<ExitNote>, &Keypair)>) -> Stated {
    let shows = pos.s.legs_mark_shows(side, a, t0, pos.value as i64).is_some();
    let script = w.script("KpfBiStateLegsBehind");
    let (sg, st, tk, m, by) = match nt {
        None => {
            let who = w.who_of(&pos.s.x.key_of(side).unwrap());
            let f = coin(who, w.k());
            let (b, st, tk, m) = eb::leg_out_behind(&w.lib, pos, &script, side, amount, k, a, t0, shows.then_some(r), w.payer(who, &f)).unwrap_or_else(|e| panic!("a leg out behind a reserve: {e}"));
            (ok(w, "a leg out behind a reserve stated", &b), st, tk, m, xk(who))
        }
        Some((n, by)) => {
            let f = coin(by, w.k());
            let (b, st, tk, m) = eb::ticket_out_legs_behind(&w.lib, pos, n, &script, side, a, t0, xk(by), shows.then_some(r), w.payer(by, &f)).unwrap_or_else(|e| panic!("a ticket's leg out behind a reserve: {e}"));
            (ok(w, "a ticket's leg out behind a reserve stated", &b), st, tk, m, xk(by))
        }
    };
    let on = pos.s.bound_by(KIND_POSITION_WITHDRAW, side, t0, &by);
    let r = if shows { find(w, &sg, &r.s.hash(), r.s, t0 as u64) } else { r.clone() };
    Stated { st: nth(&sg, 0, st, t0 as u64 + 10), tk, m, on, r }
}

/// What an apply left.
struct After {
    sg: OSigned,
    ma: MarkApplied,
    pos: OLive<Either>,
    r: OLive<Reserve>,
}

fn applied_behind(w: &W, s: &Stated) -> After {
    let f = coin(&w.c, w.k());
    let first = mark_first(&s.st.s, s.st.daa as i64) as u64 + 10;
    let (b, ma) = eb::apply_mark_legs_behind(&w.lib, &s.st, &s.on, &s.tk, &s.r, &w.script("KpfBiApplyWithdrawLegsBehind"), w.payer(&w.c, &f)).expect("an apply");
    let sg = ok(w, if ma.whole { "a leg out applied with the reserve behind" } else { "a leg out given back" }, &b);
    assert_eq!(sg.tx.outputs[2].script_public_key, hash_spk(&w.lib, &ma.reserve.hash()), "the reserve's output is the model's");
    assert_eq!(sg.tx.outputs[0].value as i64, ma.value, "the position holds what the model says");
    assert_eq!(sg.tx.outputs[2].value as i64, s.r.value as i64 + ma.moved, "the reserve's output moves by its side's gain");
    assert_eq!(paid_to(&sg, &s.st.s.stater_key), ma.to_stater, "the stater is paid its amount and its bond");
    assert_eq!(sg.tx.outputs[0].script_public_key, hash_spk(&w.lib, &ma.position.hash()), "the position written is the model's");
    if ma.whole {
        assert_eq!(ma.position.hash(), s.st.s.outs.list()[0].to, "the position the leg out names");
    }
    let pos = nth(&sg, 0, ma.position.clone(), first);
    let r = nth(&sg, 2, ma.reserve, first);
    After { sg, ma, pos, r }
}

/// The reserve a leg out writes, computed apart from `either_legs`: each leg's row entered again at its price (`F` its
/// floor out at its entry, rounded down, and in at its price, rounded up), the held and basis by the side's gains, a fee
/// leg's fee to `t0` in the held alone; leg `k` whole out as a payer takes a leg out at the new entry (`leave_fee`), its
/// floor (`floor_out`) off `F`; the ticket's fee `fa` out of the held.
#[allow(clippy::too_many_arguments)]
fn expected(r0: &Reserve, q: i64, legs: &[XLeg], fees: &[Option<HoldingFee>], a: &[i64], t0: i64, k: i64, fa: i64) -> Reserve {
    let mut r = *r0;
    let mut f = r0.floors();
    for (i, l) in legs.iter().enumerate() {
        let row = r.rows.iter().position(|x| x.head() == RowHead::of(l)).expect("the leg's row");
        let (we, wp) = (worth(l.size, l.entry, l.scale), worth(l.size, a[i], l.scale));
        let fee = fees.get(i).copied().flatten();
        let moved = XLeg { entry: a[i], ..*l };
        f = f - floor_out(&r.t, q, l, None).unwrap() + floor_in(&r.t, q, &moved, None).unwrap();
        let (ga, gw) = mark_gain(l, fee.as_ref(), t0, a[i]);
        let (gp, gq) = if q == SIDE_A { (ga, gw) } else { (-ga, -gw) };
        r.held += gq;
        r.basis += gp;
        r.rows[row].entered = (r.rows[row].entered + wp - we).max(0);
        if i as i64 + 1 == k {
            f -= floor_out(&r.t, q, &moved, fee.as_ref()).unwrap();
            r = leave_fee(&r, q, &moved, fee.as_ref()).unwrap().0;
        }
    }
    r.held -= fa;
    r.with_floors(f.max(0))
}

/// A note of `side` of the 249 position `e` naming leg `k`, keeping nothing at its low level `lo`, placed by its key.
fn note_behind(w: &W, e: &Either, side: i64, k: i64, lo: i64, hi: i64, after: i64) -> OLive<ExitNote> {
    let hu = exit::ticket_h_249(e, side, k, 0, 0).expect("the ticket's h");
    placed(w, ExitNote { hu, key: e.x.key_of(side).unwrap(), side, lo, hi, after, expiry: 0, fee: FEE, k, keep_lo: 0, keep_hi: 0 })
}

/// 2, 3 and 4 legs of as many markets, cell a (A in the position) and cell b (B in the position, A behind), a fee leg among
/// them; leg 1 and the last taken out by the side in the position's own key (the most), by the side behind's own key,
/// and through each side's ticket by a stranger: stated, the end RIGHT, applied with R; R's numbers as computed apart,
/// `held - owed >= F`; two legs to one: the fixed part of one leg, and the next statement through `KpfBiStateBehind`.
#[test]
fn legs_out_behind_applied() {
    let w = world();
    let mut heaviest = (0, 0u64);
    for n in 2..=4usize {
        for cell_b in [false, true] {
            for fee in [false, true] {
                // (Cell b: B in the position, A behind; the specs' ways are of the side in the position. The position's side A
                // is the long side of its first leg, so in cell b B is short in leg 1.)
                let mut specs: Vec<Spec> = (0..n).map(|i| spec(i, if (i % 2 == 0) != cell_b { 1 } else { 2 }, 3 + i as i64, P10 * (1 + i as i64))).collect();
                if fee {
                    specs[n - 1].fee = Some(2_000);
                }
                let (pin, back) = if cell_b { (SIDE_B, SIDE_A) } else { (SIDE_A, SIDE_B) };
                let (owner, who) = if cell_b { (&w.a, &w.b) } else { (&w.b, &w.a) };
                let (pos, r, _) = legs_pos(&w, owner, 600 * KAS, who, 60 * KAS, &specs, false);
                let a: Vec<i64> = specs.iter().enumerate().map(|(i, s)| s.x + if i % 2 == 0 { s.x / 50 } else { -s.x / 100 }).collect();
                for (k, by) in [(1i64, 0usize), (n as i64, 1), (1, 2), (n as i64, 3)] {
                    let x = &pos.s;
                    let t0 = T0;
                    let (s, fa) = match by {
                        0 => {
                            let most = x.legs_mark_max_out(pin, &a, t0, k);
                            (out_behind(&w, &pos, &r.r, pin, if most >= PAY_MIN { most } else { 0 }, k, &a, t0, None), 0)
                        }
                        1 => (out_behind(&w, &pos, &r.r, back, 0, k, &a, t0, None), 0),
                        2 => {
                            // (A low level a hundredth above row k's price fires: a level that keeps nothing.)
                            let nt = note_behind(&w, x, pin, k, a[k as usize - 1] + a[k as usize - 1] / 100, 0, 0);
                            (out_behind(&w, &pos, &r.r, pin, 0, k, &a, t0, Some((&nt, &w.f))), 0)
                        }
                        _ => {
                            let nt = note_behind(&w, x, back, k, 0, a[k as usize - 1] - a[k as usize - 1] / 100, 0);
                            (out_behind(&w, &pos, &r.r, back, 0, k, &a, t0, Some((&nt, &w.f))), FEE)
                        }
                    };
                    assert_eq!((s.tk.leg_out(), s.tk.out_units()), (k, x.x.legs[k as usize - 1].size));
                    assert!(s.on.mark_end_right(&s.tk, &s.st.s.stater_key, &s.st.s.outs, s.st.s.held), "the model's end RIGHT");
                    if by == 0 || by == 3 {
                        let fd = coin(&w.c, w.k());
                        let (bp, q) = tb::bilateral_point(&w.lib, &s.st, &w.script("KpfStmtDisputePoint"), xk(&w.c), 0, w.payer(&w.c, &fd)).expect("a dispute");
                        let q = nth(&ok(&w, "the end disputed", &bp), 0, q, s.st.daa + 10);
                        let fa2 = coin(&w.d, w.k());
                        let (ba, right) = eb::answer_withdraw_behind(&w.lib, &q, &s.on, &s.tk, &w.script("KpfBiAnswerWithdrawBehind"), xk(&w.d), w.payer(&w.d, &fa2), None).expect("an answer");
                        assert!(right, "the end RIGHT");
                        ok(&w, "the end answered RIGHT", &ba);
                        let fa2 = coin(&w.d, w.k());
                        let (bw, _) = eb::answer_withdraw_behind(&w.lib, &q, &s.on, &s.tk, &w.script("KpfBiAnswerWithdrawBehind"), xk(&w.d), w.payer(&w.d, &fa2), Some(false)).expect("built");
                        assert!(!refused(&w, &bw).is_empty(), "WRONG refused");
                    }
                    let af = applied_behind(&w, &s);
                    assert!(af.ma.whole, "applied: {n} legs, cell b {cell_b}, fee {fee}, leg {k}, by {by}");
                    if af.sg.mass.size > heaviest.1 {
                        heaviest = (n, af.sg.mass.size);
                    }
                    let fees: Vec<Option<HoldingFee>> = (0..n).map(|i| x.x.fee_of(i)).collect();
                    let want = expected(&r.r.s, back, &x.x.legs, &fees, &a, t0, k, fa);
                    assert_eq!(af.r.s, want, "R as computed apart: {n} legs, cell b {cell_b}, fee {fee}, leg {k}, by {by}");
                    floors_kept(&af.r.s);
                    let after = &af.pos.s;
                    assert_eq!(after.x.legs.len(), n - 1, "one leg less");
                    assert_eq!(after.x.count % MARK, (n - 1) as i64, "the count one less");
                    assert!(!after.x.legs.iter().any(|l| l.market == x.x.legs[k as usize - 1].market), "leg k is gone");
                    assert_eq!(after.x.flagged(), x.x.flagged(), "the fee's flag kept");
                    if n == 2 {
                        let fixed = blake2b(&[after.x.terms(), [&[0x20u8][..], &after.x.legs_root()[..]].concat()].concat());
                        assert_eq!(after.fixed(), fixed, "of one leg the fixed part without the mark of several legs");
                        assert_eq!(after.named("KpfBiStateBehind"), "KpfBiStateBehind");
                        if by == 0 && !fee {
                            // The next statement on the position of one leg goes through KpfBiStateBehind: a plain mark of
                            // the side in the position, its time come.
                            let t1 = grid_after(after.x.time_of(pin).unwrap_or(0).max(t0 + 800));
                            // (A move of a twentieth in the side's favour, a gain it settles taking nothing out.)
                            let left = (2 - k) as usize;
                            let pin_long = (pin == SIDE_A) == (after.x.legs[0].dir == LONG);
                            let px = if pin_long { a[left] + a[left] / 20 } else { a[left] - a[left] / 20 };
                            let shows = after.mark_shows(pin, px, t1, af.pos.value as i64).is_some();
                            let who2 = w.who_of(&after.x.key_of(pin).unwrap());
                            let f = coin(who2, w.k());
                            let (bm, _, _, _) = eb::part_behind(&w.lib, &af.pos, &w.script("KpfBiStateBehind"), pin, 0, 0, px, t1, shows.then_some(&af.r), w.payer(who2, &f)).expect("a mark of the one leg left");
                            ok(&w, "a mark of the one leg left, through KpfBiStateBehind", &bm);
                        }
                    }
                }
            }
        }
    }
    println!("the heaviest apply of a leg out: {} legs, {} bytes", heaviest.0, heaviest.1);
}

/// P12-249 (docs/DESIGN-LEG-OUT.md, 6): A in the position with 20 KAS, B behind R; A's ticket of M2 keeping nothing at
/// 19, M2 at 18.9 and M1 at 10.2, the fee 0.2 by a stranger. A 16.3; R's held up by its gain 3.5; its M2 row loses B's 5
/// short units, net and gross, and the 100 KAS they were entered at, and is left the empty row; `F` less 4.9 (M2's
/// floor 5 out, 0.1 more on M1); R's free coins up by 8.4. No `f`: B keeps no margin in the position.
#[test]
fn p12_behind_a_reserve() {
    let w = world();
    let specs = [spec(0, 1, 10, P10), spec(1, 1, 5, 2 * P10)];
    let (pos, r, _) = legs_pos(&w, &w.b, 300 * KAS, &w.a, 10 * KAS, &specs, false);
    let a = [1_020_000_000, 1_890_000_000];
    assert_eq!(pos.s.x.a_margin, 20 * KAS, "A in the position with 20 KAS");
    let nt = note_behind(&w, &pos.s, SIDE_A, 2, 1_900_000_000, 0, 0);
    let s = out_behind(&w, &pos, &r.r, SIDE_A, 0, 2, &a, T0, Some((&nt, &w.f)));
    let af = applied_behind(&w, &s);
    let (r0, r1) = (&r.r.s, &af.r.s);
    let at = |m: usize| r0.rows.iter().position(|x| x.head() == RowHead::of(&pos.s.x.legs[m])).unwrap();
    assert_eq!(af.pos.s.x.a_margin, 2 * 815_000_000, "A 16.3");
    assert_eq!(r1.held - r0.held, 350_000_000, "R's held up by its gain, 3.5");
    let (m2a, m2b) = (r0.rows[at(1)], r1.rows[at(1)]);
    assert_eq!((m2a.net, m2a.gross, m2a.entered), (-5 * SC, 5 * SC, 100 * KAS), "M2's row before: B's 5 short units, entered at 100 KAS");
    assert_eq!(m2b, kpf_protocol::reserve::ReserveRow::EMPTY, "M2's row loses them, net, gross and entries, and is the empty row: R backed no other leg of M2");
    assert_eq!(r0.floors() - r1.floors(), 490_000_000, "F less 4.9: M2's floor 5 out, 0.1 more on M1 at 10.2");
    assert_eq!((r1.held - r1.owed - r1.floors()) - (r0.held - r0.owed - r0.floors()), 840_000_000, "R's free coins up by 8.4");
    assert_eq!(paid_to(&af.sg, &xk(&w.a)), 0, "no f: B keeps no margin in the position");
}

/// A leg out given back: R called (anyone gives it back at the apply), and `back` one grid step after it could first be
/// applied, not before.
#[test]
fn legs_out_behind_given_back() {
    let w = world();
    let specs = [spec(0, 1, 10, P10), spec(1, 2, 5, 2 * P10)];
    let (pos, r, _) = legs_pos(&w, &w.b, 300 * KAS, &w.a, 30 * KAS, &specs, false);
    let a = [1_010_000_000, 1_990_000_000];
    let s = out_behind(&w, &pos, &r.r, SIDE_A, 0, 2, &a, T0, None);
    let mut called = s.r.clone();
    called.s.called = 1;
    let sc = Stated { r: called, ..s };
    let af = applied_behind(&w, &sc);
    assert!(!af.ma.whole, "a called reserve gives the leg out back");
    assert_eq!(af.pos.s.x.legs.len(), 2, "the position given back has its two legs");
    let s = out_behind(&w, &pos, &r.r, SIDE_A, 0, 2, &a, T0, None);
    let first = mark_first(&s.st.s, s.st.daa as i64);
    let f = coin(&w.f, w.k());
    let b = eb::give_back_mark_at(&w.lib, &s.st, &s.on, &s.tk, &w.script("KpfBiGiveBackBehind"), xk(&w.f), first + 99, w.payer(&w.f, &f)).expect("built");
    assert!(!refused(&w, &b).is_empty(), "not before a grid step");
    let f = coin(&w.f, w.k());
    let b = eb::give_back_mark_at(&w.lib, &s.st, &s.on, &s.tk, &w.script("KpfBiGiveBackBehind"), xk(&w.f), first + 100, w.payer(&w.f, &f)).expect("built");
    ok(&w, "given back by `back` a grid step after", &b);
}

/// Where no leg out is built the ticket closes the whole (docs/DESIGN-LEG-OUT.md, 13, question 4): both sides behind, and
/// five legs (two of one market, opposite directions); a leg out refused there. On two legs with one side behind the
/// ticket's close is refused.
#[test]
fn no_leg_out_where_none_is_built() {
    let w = world();
    let script = w.script("KpfBiStateLegsBehind");
    // Both behind, two markets (merged by both).
    let specs = [spec(0, 1, 10, P10), spec(1, 2, 5, 2 * P10)];
    let (both, rb, ra) = legs_pos(&w, &w.b, 300 * KAS, &w.a, 30 * KAS, &specs, true);
    assert!(both.s.mark_both() && !both.s.legs_out_built(), "no leg out with both sides behind");
    let a = [940_000_000, 2 * P10];
    let nt = note_behind(&w, &both.s, SIDE_A, 1, 950_000_000, 0, 0);
    let f = coin(&w.f, w.k());
    let shown = None;
    let (b, stb, tkb, _) = eb::exit_behind(&w.lib, &both, &nt, &script, SIDE_A, &a, T0, xk(&w.f), shown, w.payer(&w.f, &f)).expect("the ticket's close with both behind");
    let sb = ok(&w, "both behind: the ticket closes the whole", &b);
    // Its end, the fee out of the side's own share (review IR14-1), answered RIGHT by KpfBiAnswerCloseLegsBehind.
    let q = disputed(&w, &stb, sb.tx.outputs[0].value, 0);
    let onb = both.s.bound_by(KIND_POSITION_CLOSE, SIDE_A, T0, &xk(&w.f));
    let fa = coin(&w.d, w.k());
    let (ba, right) = eb::answer_close_behind(&w.lib, &q, &onb, &tkb, &w.script(onb.named("KpfBiAnswerCloseBehind")), xk(&w.d), w.payer(&w.d, &fa), None).expect("an answer");
    assert!(right, "the exit's end of two legs with both behind: RIGHT");
    ok(&w, "the exit's end answered RIGHT", &ba);
    assert!(both.s.legs_out_by(SIDE_A, &a, T0, both.value as i64, xk(&w.f), &nt.s, None).is_err(), "the model refuses a leg out with both behind");
    let _ = (rb, ra);
    // Five legs behind a reserve: four markets and a fifth leg of market 0 the other way.
    let specs5 = [spec(0, 1, 10, P10), spec(1, 2, 5, 2 * P10), spec(2, 1, 4, 3 * P10), spec(3, 2, 2, 4 * P10), spec(0, 2, 3, P10)];
    let (five, r5, _) = legs_pos(&w, &w.b, 900 * KAS, &w.a, 30 * KAS, &specs5, false);
    assert!(!five.s.legs_out_built(), "no leg out of five legs");
    let a5 = [940_000_000, 2 * P10, 3 * P10, 4 * P10, 940_000_000];
    let nt5 = note_behind(&w, &five.s, SIDE_A, 1, 950_000_000, 0, 0);
    let f = coin(&w.f, w.k());
    let (b5, _, _, _) = eb::exit_behind(&w.lib, &five, &nt5, &script, SIDE_A, &a5, T0, xk(&w.f), None, w.payer(&w.f, &f)).expect("the ticket's close of five legs");
    ok(&w, "five legs: the ticket closes the whole", &b5);
    assert!(five.s.legs_taken_out(SIDE_A, 0, 1, &a5, T0, five.value as i64, None).is_err(), "the model refuses a leg out of five legs");
    let _ = r5;
    // Two legs, one side behind: the ticket's close refused by the model and by KpfBiStateLegsBehind.
    let (two, r2, _) = legs_pos(&w, &w.b, 300 * KAS, &w.a, 30 * KAS, &specs, false);
    let nt2 = note_behind(&w, &two.s, SIDE_A, 1, 950_000_000, 0, 0);
    assert!(two.s.legs_out_built());
    assert!(two.s.exit_by(SIDE_A, &a, T0, two.value as i64, xk(&w.f), &nt2.s, None).is_err(), "the model refuses the close");
    // (Forged from the close of both behind's arithmetic on this position: KpfBiStateLegsBehind refuses it before its
    // outputs are read.)
    let named = two.s.x.end_named();
    let rows = two.s.x.trace_without_at(&a, named, T0);
    let bnd = two.s.bound_by(KIND_POSITION_CLOSE, SIDE_A, T0, &xk(&w.f));
    let e = bnd.ended(KIND_POSITION_CLOSE, SIDE_A, named, &rows, &xk(&w.f), two.value as i64).expect("an end");
    let mut list = bnd.end_outs(&e).list().to_vec();
    list.push(Out { key: true, to: xk(&w.f), value: FEE });
    let tk = PosWithdraw { side: SIDE_A, amount: e.fee, rows, skip: named, leave: None };
    let st = Statement { position: bnd.hash(), dispute_period: two.s.x.dispute_period, max_delay: two.s.x.t.late_daa, kind: KIND_POSITION_CLOSE, t0: T0, arg: tk.arg(), outs: Outs::of(&list).unwrap(), bond: two.s.bond_of_end(KIND_POSITION_CLOSE, SIDE_A, e.note.side, e.note.asked, &xk(&w.f)), stater_key: xk(&w.f), held: two.value as i64 };
    let f = coin(&w.f, w.k());
    let b = eb::state_behind_note(&w.lib, &two, &script, &st, &tk.said(), e.note.side, e.note.asked, None, Some(&nt2), w.payer(&w.f, &f)).expect("built");
    assert!(refused(&w, &b).contains(&1), "KpfBiStateLegsBehind refuses a ticket's close of two legs with one side behind");
    let _ = r2;
}

/// 2,000 random books behind a reserve: two to four legs of distinct markets, either side behind, random sizes, entries
/// and prices, a random leg out by the side in the position (taking out nothing) or the side behind; every one the model
/// takes and applies keeps `held - owed >= F`, and R is as computed apart.
#[test]
fn random_books_of_legs_out() {
    let mut seed: u64 = 0x4c45_474f_5554;
    let mut next = |m: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % m
    };
    let base_t = terms();
    let mut applied_n = 0;
    for book in 0..2_000 {
        let n = 2 + next(3) as usize;
        let q = if next(2) == 0 { SIDE_A } else { SIDE_B };
        let mut rs = reserve_opened(base_t, [7; 32], 200 * KAS + next(400) as i64 * KAS, 1_000);
        let mut legs = vec![];
        let mut fees = vec![];
        for i in 0..n {
            let l = XLeg { market: [0xc0 + i as u8; 32], committee: [0x53; 32], scale: SC, price_max: 100_000 * KAS, size: (1 + next(20) as i64) * SC / 2, dir: if next(2) == 0 { LONG } else { SHORT }, entry: (5 + next(30) as i64) * P10 / 10 };
            let f = (next(3) == 0).then_some(HoldingFee { fee: P10 / 2_000, from: CLOCK });
            rs = match take_fee(&rs, q, &l, f.as_ref(), i) {
                Ok(r) => r,
                Err(_) => break,
            };
            legs.push(l);
            fees.push(f);
        }
        if legs.len() < 2 {
            continue;
        }
        let n = legs.len();
        let at: Vec<usize> = (0..n).collect();
        let prices: Vec<i64> = legs.iter().map(|l| l.entry + (next(40) as i64 - 20) * l.entry / 200).collect();
        let k = 1 + next(n as u64) as i64;
        let fa = if next(2) == 0 { 0 } else { FEE };
        // (A's gain over the rows and the second chain the legs that stay at their new entries, as the rows write them.)
        let mut ga = 0;
        let mut h = [0u8; 32];
        for (i, l) in legs.iter().enumerate() {
            let (gp, gw) = mark_gain(l, fees[i].as_ref(), T0, prices[i]);
            let _ = gp;
            ga += gw;
            if i as i64 + 1 != k {
                let nf = fees[i].map(|f| f.paid_to(l, T0).1);
                h = blake2b(&[&h[..], &fee_leg_bytes(&XLeg { entry: prices[i], ..*l }, nf.as_ref())].concat());
            }
        }
        let size_k = legs[k as usize - 1].size;
        match el::mark_test_legs_piece(&rs, q, &legs, &fees, T0, &at, &prices, ga, &h, k, size_k, true, fa) {
            Ok((after, _)) => {
                applied_n += 1;
                floors_kept(&after);
                let want = expected(&rs, q, &legs, &fees, &prices, T0, k, fa);
                assert_eq!(after, want, "book {book}: R as computed apart");
            }
            Err(el::LegsRefused::Back(_)) => {}
            Err(el::LegsRefused::Apply(why)) => panic!("book {book}: the apply refuses to run: {why}"),
        }
    }
    assert!(applied_n > 500, "the books reach the apply: {applied_n}");
}

/// The five scripts' bytes, their deepest stacks over this file's paths (`ok` keeps them), the heaviest transactions'
/// masses, each under 100,000.
#[test]
fn sizes_stacks_and_masses() {
    let size = |n: &str| kpf_protocol::split::most_len(n);
    assert_eq!([size("KpfBiState"), size("KpfBiAnswerWithdraw"), size("KpfBiStateLegsBehind"), size("KpfBiAnswerWithdrawBehind"), size("KpfBiApplyWithdrawLegsBehind")], [STATE_LEN, ANSWER_LEN, STATE_LEGS_LEN, ANSWER_B_LEN, APPLY_LEGS_LEN], "the five scripts' bytes (docs/DESIGN-LEG-OUT.md, \"As built\")");
    let w = world();
    // The heaviest apply: four legs, two with a fee, the side behind's ticket's leg out paying the side in the position f.
    let mut specs: Vec<Spec> = (0..4).map(|i| spec(i, if i % 2 == 0 { 1 } else { 2 }, 3 + i as i64, P10 * (1 + i as i64))).collect();
    specs[1].fee = Some(2_000);
    specs[3].fee = Some(2_000);
    let (pos, r, _) = legs_pos(&w, &w.b, 900 * KAS, &w.a, 300 * KAS, &specs, false);
    let a: Vec<i64> = specs.iter().map(|s| s.x + s.x / 50).collect();
    let nt = note_behind(&w, &pos.s, SIDE_B, 4, a[3] + a[3] / 100, 0, 0);
    let s = out_behind(&w, &pos, &r.r, SIDE_B, 0, 4, &a, T0, Some((&nt, &w.f)));
    let af = applied_behind(&w, &s);
    let m = &af.sg.mass;
    println!("the apply of a leg out of four legs, two with a fee: {} bytes, compute {}, transient {}, storage {}", m.size, m.compute, m.transient, m.storage);
    assert!(m.compute < 100_000 && m.transient < 100_000 && m.storage < 100_000, "every mass under 100,000");
    let deep = w.most.borrow().clone();
    println!("the deepest stacks: {deep:?}");
    // (The compiler's deepest of each, by padding: docs/DESIGN-LEG-OUT.md, "As built".)
    for (name, most) in [("KpfBiStateLegsBehind", 129), ("KpfBiAnswerWithdrawBehind", 121), ("KpfBiApplyWithdrawLegsBehind", 195)] {
        if let Some(d) = deep.get(name) {
            assert!(*d <= most, "{name}: {d} deep over these paths, the compiler's deepest {most}");
        }
    }
}
