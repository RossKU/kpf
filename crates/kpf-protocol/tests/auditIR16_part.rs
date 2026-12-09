//! Review IR16 (docs/audit/REVIEW-IR16-parts-183.md): parts on the 183 form (P1), at the engine (`kpf_protocol::verify`)
//! and in the model, as corrected (docs/DESIGN-PORTS-LIVE.md, "As built, the corrections of review IR16"). The world and
//! its helpers are `auditP1_part.rs`'s, copied.
//!
//! - `ir16_1_a_side_below_its_line_is_answered_wrong`: a part, or a plain withdrawal, by a side below its own line on the
//!   whole leg at the stated price is answered WRONG (A at 9.05, the review's book: its part of 9 units taking nothing
//!   out; A and B each at their line RIGHT, a sompi past it WRONG), the other verdict refused, the model refusing it and
//!   its loop disputing point 0; the other side's liquidation stands.
//! - `ir16_2_the_part_pays_the_other_side_what_it_freed`: after A's honest part of 9 units the bond A's next statement
//!   stakes is 0.2 KAS (the script unchanged); the part itself pays B what it freed of B's margin (9 KAS) at its apply
//!   (review IR19-2; before it, B's loop withdrew it by a statement of its own); right after the apply A's false close of
//!   what stays takes B's 1 KAS against 0.2, the break-even 0.833 of the position as matched, and B's own close is
//!   possible at once (no time of B's own written).
//! - `ir16_3_the_lied_part_table_at_the_engine_to_one_base_unit`: section 3.4's book, every row stated, applied and ended
//!   at the engine: 5, 2 and 1 units and one base unit left net 2.37, 4.11, 4.68 and 5.26 KAS (break-even 0.542 to
//!   0.725), never past a lied close's 10 KAS (0.833); B paid its margin on the cut units at each part (review IR19-2),
//!   out of its own margin, so A's nets are unchanged.
//! - `ir16_5_below_the_least_the_part_takes_nothing_out`: where all above the floor on what stays is below 0.1 KAS it is
//!   no payment, and the part that takes nothing out is made (the tool's default since the correction), paying B its
//!   margin on the cut unit.
//! - `ir16_6_a_part_of_a_fee_leg_is_refused_by_kpf_bi_state`: the fee leg refused at the engine, not by the model alone.
//! - `ir16_sizes_and_stacks`: the two scripts' bytes, and the deepest stack each asked over this file's paths, pinned.
//! - `ir16_checked_a_part_by_side_b_at_its_floor`: B's part answered RIGHT at its floor on what stays, WRONG a sompi past
//!   it, the model agreeing.
//! - `ir16_checked_many_parts_keep_the_pot_and_the_asks_near_the_exact_share`: six parts of both sides in a row (two of
//!   them the least cut of the leg as it then is, review IR19-3, a base unit below it refused): the pot kept less what
//!   each part paid the other side (review IR19-2), each ask at or above the exact share of what is left and above it by
//!   a sompi a part at the most.

#![allow(dead_code)]

use std::cell::RefCell;
use std::collections::HashMap;

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_build as tb;
use kpf_protocol::cite;
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::{blake2b, sign_price, Attestation, CommitteeParams, EpochTable, Member, SignedPrice, EMPTY_TABLE};
use kpf_protocol::cross::{XTerms, SIDE_A, SIDE_B};
use kpf_protocol::either_build as eb;
use kpf_protocol::oracle_build::{OBuilt, OLive, OSigned};
use kpf_protocol::thin_build::{self as thb, hash_spk, Cited, LibScript, Payer};
use kpf_protocol::tx::{p2pk_spk, KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

mod stack;

const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
/// 10 KAS a unit: the entry of every position here.
const P10: i64 = 1_000_000_000;
const T0: i64 = 6_500;
const LANDED: u64 = 6_510;
const DISPUTED: u64 = 6_520;
const CID: [u8; 32] = [0x53; 32];

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x70;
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
/// A price of `hundredths` hundredths of a KAS a unit, in sompi.
fn px(hundredths: i64) -> i64 {
    hundredths * 1_000_000
}

struct W {
    a: Keypair,
    b: Keypair,
    c: Keypair,
    f: Keypair,
    keys: KeySet,
    lib: [u8; 32],
    scripts: Vec<LibScript>,
    oid: Hash,
    market: CMarket,
    members: [Keypair; 3],
    table: OLive<EpochTable>,
    chain: RefCell<Vec<(Hash, Hash)>>,
    /// The deepest stack each script input asked, over every transaction a test ran.
    most: RefCell<HashMap<String, usize>>,
}

impl W {
    fn script(&self, name: &str) -> LibScript {
        self.scripts.iter().find(|s| s.s == name).cloned().unwrap_or_else(|| panic!("{name}"))
    }
    fn payer<'a>(&self, who: &Keypair, funds: &'a [KeyUtxo]) -> Payer<'a> {
        Payer { funds, change_to: xk(who), rate: MIN_FEE_RATE }
    }
    fn tpl(&self) -> BilateralTerms {
        BilateralTerms { t: terms(), market: self.market.id(), committee: self.market.committee_id, scale: SC, price_max: self.market.p.price_max, dispute_period: 600, bond_bps: 1_000 }
    }
    /// A price note of the market for `T0` whose members each signed `x`, written at `x`, accepted by a chain block: its
    /// citation.
    fn cited_at(&self, x: i64) -> Cited {
        let market = self.market.id();
        let cid = Hash::from_bytes(CID);
        let signed: Vec<SignedPrice> = self.members.iter().map(|k| sign_price(k, &cid.as_bytes(), &market, T0, x)).collect();
        let att = Attestation::collect(&self.table.s, &cid.as_bytes(), &market, T0, &signed).expect("a quorum");
        let funds = vec![fund_at(xk(&self.f), 90 + self.chain.borrow().len() as u32, 6_000)];
        let (b, note) = thb::price_write(&self.lib, &self.script("KpfPriceWrite"), (&self.table, &att), xk(&self.f), self.payer(&self.f, &funds)).expect("a price note");
        let s = b.sign(&self.keys).expect("the note's transaction");
        let v = kpf_protocol::verify::verify(&s.tx, &s.entries);
        assert!((0..s.tx.inputs.len()).all(|i| v.input_ok(i)), "the price note is written");
        let h = |k: u64| Hash::from_bytes(blake2b(&[&s.tx.id().as_bytes()[..], &k.to_le_bytes()].concat()));
        let lane: Vec<(Hash, u16, u32)> = (0..5).map(|k| (if k == 3 { s.tx.id() } else { h(k) }, 1u16, k as u32 + 1)).collect();
        let (_, activity_path) = cite::merkle(&cite::activity_leaves(&lane), 3);
        let wit = cite::Witness { block: h(100), merge_idx: 4, activity_path, lane_key: cite::native_lane_key(), parent_ref: h(101), context: cite::context(1_700_000_000_000, 6_600, 6_500), blue_score: 6_500, lanes_path: vec![(h(102), false), (h(103), true)], inactivity_shortcut: h(104), payload_and_ctx: h(105), parent_commitment: h(106) };
        self.chain.borrow_mut().push((wit.block, wit.commitment(&s.tx.id(), 1)));
        kpf_protocol::verify::set_chain_view(self.chain.borrow().clone());
        Cited::of(&s.tx, &self.lib, note, wit).expect("a citation")
    }
}

fn world() -> W {
    let (a, b, c, f) = (kp(1), kp(2), kp(3), kp(9));
    let members = [kp(101), kp(102), kp(103)];
    let mut keys = KeySet::new();
    for k in [&a, &b, &c, &f] {
        keys.add_keypair(*k);
    }
    let cid = Hash::from_bytes(CID);
    let market = CMarket::testnet(cid.as_bytes(), [0xc0; 32]);
    let rp = CommitteeParams::testnet();
    let mut table = EMPTY_TABLE;
    for (i, wt) in [30i64, 22, 15].iter().enumerate() {
        table[i] = Member { key: xk(&members[i]), weight: wt * KAS };
    }
    let table = OLive { s: EpochTable { members: table, total: 67 * KAS, from: 6_000, until: 9_000, quorum_bps: rp.quorum_bps, spread_bps: rp.spread_bps, pay: [0; 32] }, value: KAS as u64, id: Some(cid), op: op(20), daa: 6_000 };
    let funds = vec![KeyUtxo { amount: 2_000 * KAS as u64, ..fund_at(xk(&f), 1, 6_000) }];
    let (g, lib) = eb::either_lib_genesis(1, 11 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = eb::either_lib_scripts(&gs.tx, 6_000);
    W { a, b, c, f, keys, lib, scripts, oid: Hash::from_bytes([0x54; 32]), market, members, table, chain: RefCell::new(vec![]), most: RefCell::new(HashMap::new()) }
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

/// Built, signed and run: taken by every input, or the test fails. The deepest stack of each script input is kept.
fn ok(w: &W, what: &str, b: &OBuilt) -> OSigned {
    let sg = b.sign(&w.keys).unwrap_or_else(|e| panic!("{what}: the builder: {e}"));
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    assert!(v.is_ok(), "{what}: refused at {:?}: {:?}", (0..sg.tx.inputs.len()).filter(|i| !v.input_ok(*i)).collect::<Vec<_>>(), v.errors());
    for (i, l) in b.input_labels.iter().enumerate() {
        if l.starts_with("Kpf") && l != "KpfObject" {
            let (_, d) = stack::deepest_at(&sg, i);
            let mut m = w.most.borrow_mut();
            let e = m.entry(l.clone()).or_insert(0);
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

/// What the outputs of `sg` pay to `key`.
fn paid_to(sg: &OSigned, key: &[u8; 32]) -> i64 {
    let spk = p2pk_spk(key);
    sg.tx.outputs.iter().filter(|o| o.script_public_key == spk).map(|o| o.value as i64).sum()
}

/// A position of 183 bytes from the model's match: A long `units` at 10 KAS against B, `margin` each, its orders landed
/// at 6,000 (both times stamped with it).
fn pos_m(w: &W, units: i64, margin: i64, n: u32) -> OLive<Bilateral> {
    let t = w.tpl();
    let lo = BilateralOrder { tpl: t.hash(), owner: xk(&w.a), direction: 1, left: units, price: P10, margin, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0 };
    let sh = BilateralOrder { owner: xk(&w.b), direction: 2, ..lo };
    let m = bilateral_match(&t, &lo, lo.value(), &sh, sh.value(), units, P10).expect("the model's match");
    let x = m.position.stamped(match_stamp(6_000, 6_000));
    OLive { s: x.clone(), value: x.pot() as u64, id: Some(w.oid), op: op(n), daa: 6_000 }
}

/// A part by `side` of `u` units at `p` and `t0`, taking out `amount`; stated (its stater's key signs), as the tool builds it.
#[allow(clippy::too_many_arguments)]
fn part(w: &W, pos: &OLive<Bilateral>, side: i64, amount: i64, u: i64, p: i64, t0: i64, n: u32) -> (OSigned, Statement, PosWithdraw) {
    let who = if side == SIDE_A { &w.a } else { &w.b };
    let f = coin(who, n);
    let (b, st, tk) = tb::bilateral_part(&w.lib, pos, &w.script("KpfBiState"), side, amount, u, &[p], t0, w.payer(who, &f)).unwrap_or_else(|e| panic!("a part of {u} at {p}: {e}"));
    (ok(w, "a part stated", &b), st, tk)
}

/// A statement applied once it stood (`KpfStmtApply`): what it paid.
fn apply(w: &W, live: &OLive<Statement>, n: u32) -> OSigned {
    let f = coin(&w.c, n);
    let b = tb::bilateral_apply(&w.lib, live, &w.script("KpfStmtApply"), w.payer(&w.c, &f)).expect("an apply");
    ok(w, "a statement applied", &b)
}

/// The outputs of a withdrawal by `side` that writes `after` and pays `amount` to the side's key (none where nothing).
fn outs_of(x: &Bilateral, side: i64, after: &Bilateral, value: i64, amount: i64) -> Outs {
    let mut l = vec![Out { key: false, to: after.hash(), value }];
    if amount != 0 {
        l.push(Out { key: true, to: x.key_of(side).unwrap(), value: amount });
    }
    Outs::of(&l).expect("entries")
}

/// `KpfBiState` given `st` (its outputs forged) and `said`: the inputs that refuse it.
fn state_refused(w: &W, pos: &OLive<Bilateral>, st: &Statement, said: &[u8], n: u32) -> Vec<usize> {
    let who = if st.stater_key == xk(&w.a) { &w.a } else { &w.b };
    let f = coin(who, n);
    let b = tb::bilateral_state(&w.lib, pos, &w.script("KpfBiState"), st, said, w.payer(who, &f)).expect("built");
    refused(w, &b)
}

/// The next grid time at or after `t`.
fn grid_after(t: i64) -> i64 {
    (t + 99) / 100 * 100
}

/// A's next grid time at which side `side` states: the later of its own time and `t`.
fn next_of(x: &Bilateral, side: i64, t: i64) -> i64 {
    grid_after(x.time_of(side).unwrap_or(0).max(t))
}


/// What a part of `u` units of the first leg says, its trace cut at row 1 (docs/DESIGN-LAYOUT-W3.md, 3.1): `u` 0 is a
/// withdrawal that cuts nothing.
fn part_tk(x: &Bilateral, side: i64, amount: i64, a: &[i64], t0: i64, u: i64) -> PosWithdraw {
    let c = (u != 0).then(|| x.cut_k(1, u));
    PosWithdraw::of_cut(side, amount, x.trace_cut_at(a, t0, c), c)
}

/// A part (or plain withdrawal, `u` 0) by `side` of `amount` at `p` and `t0` as the stater's key writes it whatever the
/// model says: `KpfBiState`'s outputs (`take_outs_of`), stated (the stater signs). `KpfBiState` reads no floor and no line:
/// what is wrong at the end lands, and is answered.
#[allow(clippy::too_many_arguments)]
fn forged(w: &W, pos: &OLive<Bilateral>, side: i64, amount: i64, u: i64, p: i64, t0: i64, n: u32) -> (OLive<Statement>, Statement, PosWithdraw) {
    let who = if side == SIDE_A { &w.a } else { &w.b };
    let held = pos.value as i64;
    let tk = part_tk(&pos.s, side, amount, &[p], t0, u);
    let outs = Outs::read(&take_outs_of(&pos.s, side, t0, &tk.said(), &xk(who), held).expect("KpfBiState's outputs")).expect("entries");
    let on = pos.s.bound(KIND_POSITION_WITHDRAW, side, t0);
    let st = Statement { position: on.hash(), dispute_period: pos.s.dispute_period, max_delay: pos.s.t.late_daa, kind: KIND_POSITION_WITHDRAW, t0, arg: tk.arg(), outs, bond: pos.s.bond_of(side), stater_key: xk(who), held };
    assert!(change_refusal(&pos.s, KIND_POSITION_WITHDRAW, t0, &tk.said(), &outs.bytes(), &xk(who), held).is_none(), "KpfBiState's rule");
    let f = coin(who, n);
    let b = tb::bilateral_state(&w.lib, pos, &w.script("KpfBiState"), &st, &tk.said(), w.payer(who, &f)).expect("built");
    (nth(&ok(w, "a statement as its stater writes it", &b), 0, st, LANDED), st, tk)
}

/// The end of `live` disputed by the other side and answered: the verdict found, the answer taken, the other verdict
/// refused.
fn answered(w: &W, pos: &OLive<Bilateral>, live: &OLive<Statement>, tk: &PosWithdraw, n: u32) -> bool {
    let on = pos.s.bound(KIND_POSITION_WITHDRAW, tk.side, live.s.t0);
    let other = if tk.side == SIDE_A { &w.b } else { &w.a };
    let fd = coin(other, n);
    let (bp, q) = tb::bilateral_point(&w.lib, live, &w.script("KpfStmtDisputePoint"), xk(other), 0, w.payer(other, &fd)).expect("a dispute");
    let q = nth(&ok(w, "its end disputed", &bp), 0, q, DISPUTED);
    let fc = coin(&w.c, n + 1);
    let (ba, right) = tb::bilateral_answer_withdraw(&w.lib, &q, &on, tk, &w.script("KpfBiAnswerWithdraw"), xk(&w.c), w.payer(&w.c, &fc), None).expect("an answer");
    ok(w, "its end answered", &ba);
    let fc = coin(&w.c, n + 2);
    let (forced, _) = tb::bilateral_answer_withdraw(&w.lib, &q, &on, tk, &w.script("KpfBiAnswerWithdraw"), xk(&w.c), w.payer(&w.c, &fc), Some(!right)).expect("built");
    assert!(!refused(w, &forced).is_empty(), "the other verdict is refused");
    right
}

// ---------------------------------------------------------------- IR16-1

/// IR16-1 (CORRECTED). A long 10 at 10 against B, 10 KAS each. A side below its own maintenance less the tolerance on the
/// whole leg at the stated price is the other side's to liquidate (`KpfBiAnswerClose`), and `KpfBiAnswerWithdraw` now
/// answers its withdrawal WRONG, a part that takes nothing out too (decision 1 applied to the stater):
///
/// - the review's book: at 9.05 A's due is 0.5 KAS, its line 4.0725; its part of 9 units taking nothing out (RIGHT as
///   built, and B's liquidation then refused) is refused by the model, answered WRONG at the engine, and B's loop at the
///   committee's 9.05 disputes point 0; B's liquidation of A at 9.05 stands, a step since build STEP (a cut of 9.895 of
///   the 10 units brings A to its floor, so the whole is answered wrong: docs/DESIGN-LAYOUT-W3.md, 2.1), its fee 0.5 %
///   of the cut notional, to B;
/// - the line exactly, of each side: A at the lowest price where it is not below its line (9.42408377, its due 4.2408377
///   KAS, its line to the sompi) RIGHT, a sompi lower WRONG; B at the highest (10.52631578, its due 4.7368422 KAS, its
///   line 4.73684211) RIGHT, a sompi higher WRONG;
/// - a plain withdrawal (no cut) has no such hole: of nothing `KpfBiState` refuses it (P1's `the_cuts_edges`), and of a
///   payment by a side below its line its floor answers it WRONG, as before.
#[test]
fn ir16_1_a_side_below_its_line_is_answered_wrong() {
    ir16_1_in(&world());
}

fn ir16_1_in(w: &W) {
    let (n, u, p) = (10 * SC, 9 * SC, px(905));
    let pos = pos_m(w, n, 10 * KAS, 1_000);
    let held = pos.value as i64;
    let last = *pos.s.trace_at(&[p], T0).last().unwrap();
    assert_eq!(pos.s.line_at(SIDE_A, &last), (KAS / 2, 407_250_000), "A's due and its line at 9.05");
    assert!(pos.s.liq(SIDE_A, &[p], T0, held).is_err(), "the whole at 9.05 is refused: a step restores");
    let (_, tk) = pos.s.step_at(SIDE_A, &[p], T0, held).expect("B's step of A at 9.05");
    assert_eq!((tk.cut(), tk.amount), (989_502_761, 44_774_999), "stepped: 9.895 of 10 units cut, the fee 0.5 % of their notional, to B");
    // The part of 9 units, nothing out: refused by the model, WRONG at the engine.
    let e = pos.s.take_cut(SIDE_A, 0, u, &[p], T0, held).expect_err("a part of a side below its line");
    assert!(e.to_string().contains("below its maintenance less the tolerance") && e.to_string().contains("IR16-1"), "{e}");
    let (live, st, tk) = forged(w, &pos, SIDE_A, 0, u, p, T0, 1_001);
    let on = pos.s.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0);
    assert!(!on.end_right(KIND_POSITION_WITHDRAW, &tk, &xk(&w.a), &st.outs, held), "the model's verdict: wrong");
    assert_eq!(on.wrong_point_at(KIND_POSITION_WITHDRAW, &tk, &st.stater_key, &st.outs, st.held, &[p], T0), Some(0), "B's loop at the committee's 9.05 disputes its end");
    assert!(!answered(w, &pos, &live, &tk, 1_002), "the part of a side below its line is WRONG");
    // A plain withdrawal of 0.1 KAS by A below its line: WRONG, by its floor, as before the correction.
    let (live, _, tk) = forged(w, &pos, SIDE_A, PAY_MIN, 0, p, T0, 1_010);
    assert!(!answered(w, &pos, &live, &tk, 1_011), "a plain withdrawal of a side below its floor is WRONG");
    // The line exactly. A long: below it at lower prices; B short: at higher ones.
    let below = |side: i64, x: i64| pos.s.below_line(side, pos.s.trace_at(&[x], T0).last().unwrap());
    let edge = |side: i64, mut ok_at: i64, mut bad_at: i64| {
        while (ok_at - bad_at).abs() > 1 {
            let mid = (ok_at + bad_at) / 2;
            if below(side, mid) {
                bad_at = mid;
            } else {
                ok_at = mid;
            }
        }
        (ok_at, bad_at)
    };
    for (k, side, (at, past)) in [(0u32, SIDE_A, edge(SIDE_A, P10, px(800))), (1, SIDE_B, edge(SIDE_B, P10, px(1_200)))] {
        let last = *pos.s.trace_at(&[at], T0).last().unwrap();
        let (due, line) = pos.s.line_at(side, &last);
        println!("IR16-1: side {side} at its line at {at} sompi a unit (its due {due}, its line {line}); a sompi past it, {past}, below");
        assert!(due >= line && due - line < 10, "at the line");
        for (x, want) in [(at, true), (past, false)] {
            let n = 1_100 + 100 * k + if want { 0 } else { 50 };
            assert_eq!(pos.s.take_cut(side, 0, u, &[x], T0, held).is_ok(), want, "the model at {x}");
            let (live, _, tk) = forged(w, &pos, side, 0, u, x, T0, n);
            assert_eq!(answered(w, &pos, &live, &tk, n + 1), want, "side {side}'s part at {x}");
        }
    }
    let (a_at, _) = edge(SIDE_A, P10, px(800));
    let (b_at, _) = edge(SIDE_B, P10, px(1_200));
    assert_eq!((a_at, b_at), (942_408_377, 1_052_631_578), "the lines at the engine: A long at 9.42408377, B short at 10.52631578");
}

// ---------------------------------------------------------------- IR16-2

/// IR16-2 (CORRECTED by the part itself, review IR19-2; `KpfBiState` pays it). A long 10 at 10 against B, 10 KAS each,
/// the bond rate 10 %. A's honest part of 9 units at 10 takes out all above its floor on what stays (9.45 KAS): both asks
/// scale to 0.5 KAS and A's next statement stakes 0.2 KAS, the least. The part pays B what it freed of B's margin, its
/// margin less its share of what stays, 10 - ceil(10 x 1/10) = 9 KAS, at the apply (the statement's third entry; the
/// position keeps 0.55 + 1 = 1.55 KAS, above a note's least, so nothing caps it), and B keeps 1 KAS on one unit, its
/// margin a unit. Before review IR19-2 B's loop withdrew the 9 KAS by a statement of its own, which wrote B's own time
/// 2,601 DAA on (review IR19-2's finding); now B states nothing, so its time is only raised by A's part, and B's own close
/// is taken at its first grid time after the apply, before A's own time comes. Measured at the engine right after the
/// apply: A's false close of what stays at 20, at its next time, takes B's 1 KAS against the 0.2 KAS it stakes:
/// break-even 1 / 1.2 = 0.833, the position's as matched (10 KAS against 2), where as built before IR16-2 it took B's
/// 10 KAS (0.980).
#[test]
fn ir16_2_the_part_pays_the_other_side_what_it_freed() {
    ir16_2_in(&world());
}

fn ir16_2_in(w: &W) {
    let (n, u, p1, lie) = (10 * SC, 9 * SC, P10, px(2_000));
    let pos = pos_m(w, n, 10 * KAS, 1_300);
    assert_eq!(pos.s.bond_of(SIDE_A), 2 * KAS, "before: twice the lesser margin at 10 %");
    let amount = pos.s.take_max_cut_at(SIDE_A, &[p1], T0, u);
    assert_eq!(amount, 10 * KAS - 55_000_000, "all above A's floor on one unit at 10 (0.55 KAS)");
    let (sg, st, tk) = part(w, &pos, SIDE_A, amount, u, p1, T0, 1_301);
    // What the part frees of B's margin, paid to B at the apply: 10 - ceil(10 x 1/10).
    let freed = 9 * KAS;
    assert_eq!(part_paid(10 * KAS, n, u), freed, "B's margin less its share of what stays");
    assert_eq!(st.outs.list().len(), 3, "the position, A's amount, B's margin on the cut units");
    assert_eq!(st.outs.list()[2], Out { key: true, to: xk(&w.b), value: freed }, "B's payment, the last entry");
    let sa = apply(w, &nth(&sg, 0, st.clone(), LANDED), 1_302);
    assert_eq!(paid_to(&sa, &xk(&w.a)), amount + st.bond, "A paid its amount and its bond back");
    assert_eq!(paid_to(&sa, &xk(&w.b)), freed, "B paid 9 KAS at the part's apply, by no statement of its own");
    let after = pos.s.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0).after_of(&tk, T0).expect("the position after the part");
    let cut = find(w, &sa, &after.hash(), after.clone(), (T0 + 700) as u64);
    assert_eq!((after.a_margin, after.b_margin, after.a_counter_margin, after.b_counter_margin), (55_000_000, KAS, KAS / 2, KAS / 2), "B keeps 1 KAS on one unit, its margin a unit");
    assert_eq!(cut.value as i64, 20 * KAS - amount - freed, "the position holds 1.55 KAS");
    assert_eq!(after.bond_of(SIDE_A), 20_000_000, "A's next statement stakes the least bond, 0.2 KAS (the script unchanged)");
    // B's time only raised (no statement of its own): its own close is possible at once, before A's own time.
    assert_eq!(after.b_cooldown, raised_time(pos.s.b_cooldown, T0), "B's time raised by A's part, not written");
    let tb_ = next_of(&after, SIDE_B, T0 + 700);
    let ta = next_of(&after, SIDE_A, T0);
    assert!(tb_ < after.time_of(SIDE_A).unwrap(), "B's close ({tb_}) comes before A's own time ({})", after.time_of(SIDE_A).unwrap());
    println!("IR16-2: A's part stated at {T0}, applied from {}; B may close at {tb_}; A states again from {} (grid {ta})", T0 + 600, after.time_of(SIDE_A).unwrap());
    let fb = coin(&w.b, 1_303);
    let (bb, _, _, _) = tb::bilateral_close(&w.lib, &cut, &w.script("KpfBiState"), SIDE_B, &[p1], tb_, w.payer(&w.b, &fb)).expect("B's own close");
    ok(w, "B's own close, at its first grid time after the apply", &bb);
    // A's false close of what stays at 20, at its next time, right after the apply: undisputed, it takes B's 1 KAS.
    let t2 = next_of(&after, SIDE_A, ta);
    let fa = coin(&w.a, 1_305);
    let (bc, scl, _, e) = tb::bilateral_close(&w.lib, &cut, &w.script("KpfBiState"), SIDE_A, &[lie], t2, w.payer(&w.a, &fa)).expect("A's false close");
    assert_eq!((scl.bond, e.pay_a, e.pay_b), (20_000_000, after.pot(), 0));
    let sg2 = ok(w, "A's false close stated", &bc);
    let sa2 = apply(w, &nth(&sg2, 0, scl.clone(), (t2 + 10) as u64), 1_306);
    assert_eq!(paid_to(&sa2, &xk(&w.a)), after.pot() + scl.bond, "A paid the pot and its bond back");
    assert_eq!(paid_to(&sa2, &xk(&w.b)), 0);
    let be = |gain: i64, bond: i64| gain as f64 / (gain + bond) as f64;
    let (before, as_built, now) = (be(10 * KAS, 2 * KAS), be(10 * KAS, 20_000_000), be(after.b_margin, scl.bond));
    println!("IR16-2: a false close of A's breaks even at {before:.3} on the position as matched, {as_built:.3} after the part as built before IR16-2, {now:.3} once the part paid B what it freed");
    assert_eq!(format!("{now:.3}"), "0.833");
    assert!(now <= before + 1e-9);
}

// ---------------------------------------------------------------- IR16-3

/// IR16-3 (the page corrected). Section 3.4's book on the 183 form: A states the highest price at which B is not below
/// its line on the whole leg (10.52631578), cuts, takes out all above its floor on what stays; undisputed, B liquidates
/// what stays at the truth, 10: by a step where one restores A, after which B closes what stays (docs/DESIGN-LAYOUT-W3.md,
/// 2.1; A's due there is below a payment, so it goes to B as the whole's did), else of the whole (A closes it where B may
/// not). Each row stated, applied and ended at the engine, what A is
/// paid read from the transactions: 5, 2 and 1 units and one base unit left net 2.36842096, 4.10526306, 4.68421043 and
/// 5.26315779 KAS, the last the gain at B's line less a sompi (break-even 0.725), still below a lied close's 10 KAS
/// (0.833).
///
/// B is paid its margin on the cut units at each part (review IR19-2), read from the part's apply: of its 4.7368422 KAS
/// after A's lied gain of 5.2631578, 2.3684211, 3.78947376 and 4.26315798 KAS with 5, 2 and 1 units left; with one base
/// unit left 4.53684221 KAS, capped so that the position keeps a note's least (A's floor of 1 sompi and B's 0.19999999
/// KAS: 0.2 KAS), not the 4.73684219 its share alone would pay. It comes out of B's own margin, which the liquidation of
/// what stays at the truth does not reach (A has lost there): what A takes out, gets back and nets, and the break-evens,
/// are as they were before IR19-2.
#[test]
fn ir16_3_the_lied_part_table_at_the_engine_to_one_base_unit() {
    let w = world();
    let pos = pos_m(&w, 10 * SC, 10 * KAS, 1_400);
    let x = &pos.s;
    let bond = x.bond_of(SIDE_A);
    let on = x.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0);
    let (mut lo, mut hi) = (P10, px(1_100));
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if on.leaves_liquidated(SIDE_A, x.trace_at(&[mid], T0).last().unwrap()) {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    let lie = lo;
    assert_eq!(lie, 1_052_631_578);
    let gain = x.legs[0].gain(lie);
    assert_eq!(gain, 526_315_780, "A's lied gain on 10 units");
    let mut nets = vec![];
    let mut to_b = vec![];
    for (k, left) in [5 * SC, 2 * SC, SC, 1].into_iter().enumerate() {
        let k = 1_410 + 10 * k as u32;
        let u = 10 * SC - left;
        let amount = x.take_max_cut_at(SIDE_A, &[lie], T0, u);
        let (sg, st, tk) = part(&w, &pos, SIDE_A, amount, u, lie, T0, k);
        let sa = apply(&w, &nth(&sg, 0, st.clone(), LANDED), k + 1);
        let out = paid_to(&sa, &xk(&w.a)) - st.bond;
        assert_eq!(out, amount, "A is paid what it took out");
        let after = on.after_of(&tk, T0).unwrap();
        let f = paid_to(&sa, &xk(&w.b));
        assert_eq!(f, x.part_pays(SIDE_A, amount, u, &tk.rows), "B paid its margin on the cut units at the part");
        assert_eq!(after.b_margin, 10 * KAS - gain - f, "B keeps the rest");
        if left == 1 {
            assert_eq!((after.pot(), after.a_margin), (NOTE_MIN, 1), "capped: the position keeps a note's least");
        }
        to_b.push(f);
        let cut = find(&w, &sa, &after.hash(), after.clone(), 7_200);
        // B liquidates what stays at 10, at its next time: the whole where no step restores, else a step
        // (docs/DESIGN-LAYOUT-W3.md, 2.1), applied, and then B's own close of what stays.
        let t1 = next_of(&after, SIDE_B, T0 + 700);
        let fb = coin(&w.b, k + 2);
        let (cut, t1, stepped) = match tb::bilateral_step(&w.lib, &cut, &w.script("KpfBiState"), SIDE_A, 0, &[P10], t1, w.payer(&w.b, &fb)) {
            Ok((b, s, tk)) => {
                let sg = ok(&w, "what stays stepped at 10", &b);
                let sa = apply(&w, &nth(&sg, 0, s.clone(), (s.t0 + 10) as u64), k + 5);
                assert_eq!(paid_to(&sa, &xk(&w.a)), 0, "a step pays A nothing");
                let y = cut.s.bound(KIND_POSITION_LIQUIDATE, SIDE_A, t1).step_after(&tk, t1).expect("after the step");
                let t2 = next_of(&y, SIDE_B, t1 + 100);
                (find(&w, &sa, &y.hash(), y, (t1 + 700) as u64), t2, true)
            }
            Err(_) => (cut, t1, false),
        };
        let fb = coin(&w.b, k + 3);
        let (b, s2, end) = if stepped {
            let (b, s, _, e) = tb::bilateral_close(&w.lib, &cut, &w.script("KpfBiState"), SIDE_B, &[P10], t1, w.payer(&w.b, &fb)).expect("B's close of what stays after the step");
            (b, s, e)
        } else {
            match tb::bilateral_liquidate(&w.lib, &cut, &w.script("KpfBiState"), SIDE_A, &[P10], t1, w.payer(&w.b, &fb)) {
                Ok((b, s, _, e)) => (b, s, e),
                Err(_) => {
                    let t1 = next_of(&after, SIDE_A, t1);
                    let fa = coin(&w.a, k + 6);
                    let (b, s, _, e) = tb::bilateral_close(&w.lib, &cut, &w.script("KpfBiState"), SIDE_A, &[P10], t1, w.payer(&w.a, &fa)).expect("A's close of what stays");
                    (b, s, e)
                }
            }
        };
        let sg2 = ok(&w, "what stays ended at 10", &b);
        let sa2 = apply(&w, &nth(&sg2, 0, s2.clone(), (s2.t0 + 10) as u64), k + 4);
        let back = paid_to(&sa2, &xk(&w.a)) - if s2.stater_key == xk(&w.a) { s2.bond } else { 0 };
        assert_eq!(back, end.pay_a);
        let net = out + back - 10 * KAS;
        println!("IR16-3: {left} base unit(s) left: A takes out {out}, back {back}; nets {net} sompi; break-even {:.3}; B paid {f} at the part", net as f64 / (net + bond) as f64);
        nets.push(net);
    }
    assert_eq!(nets, vec![236_842_096, 410_526_306, 468_421_043, 526_315_779], "5, 2, 1 units and one base unit left: as before review IR19-2");
    // B's 473,684,220 sompi less its share of the notional that stays, rounded up (the notional above 2^31 sompi split
    // as the counter margins are: since build L, docs/DESIGN-LAYOUT-W3.md 3.1, the second and third a sompi less than
    // the share of the units, 378,947,376 and 426,315,798); the last capped at the pot less a note's least,
    // 1 + 473,684,220 - 20,000,000.
    assert_eq!(to_b, vec![236_842_110, 378_947_375, 426_315_797, 453_684_221], "what each part paid B");
    assert!(to_b[3] < part_paid(10 * KAS - gain, 10 * SC, 10 * SC - 1), "the last capped, below B's share alone");
    assert_eq!(nets[3], gain - 1, "one base unit left nets the gain at B's line less a sompi");
    assert_eq!(format!("{:.3}", nets[3] as f64 / (nets[3] + bond) as f64), "0.725");
    assert!(nets.windows(2).all(|v| v[0] < v[1]) && nets[3] < 10 * KAS, "toward a lied close, never past it");
}

// ---------------------------------------------------------------- IR16-5

/// IR16-5 (CORRECTED in the tool). A cuts 1 unit of 10 at 9.47: its due 4.7 KAS, its floor on 9 units 4.68765 KAS (5.5 %
/// of 85.23), above its line on the whole leg (4.2615): all above the floor, 0.01235 KAS, is no payment (the model refuses
/// it), and `position exit --units` with no `--amount` takes nothing out instead, saying so (`parts_cli.rs`); the part
/// that takes nothing out is made at the engine. It pays B its margin on the cut unit (review IR19-2): B's margin after
/// A's loss of 5.3 KAS is 15.3 KAS, of which it keeps ceil(15.3 x 9/10) = 13.77, so 1.53 KAS to B's key, the position's
/// second entry (nothing to A). The review's own book (4 of 10 at 9.31, A's due 3.1 KAS) is now refused for IR16-1: A
/// stands below its line there (4.1895).
#[test]
fn ir16_5_below_the_least_the_part_takes_nothing_out() {
    let w = world();
    let pos = pos_m(&w, 10 * SC, 10 * KAS, 1_500);
    let held = pos.value as i64;
    let (u, p) = (SC, px(947));
    let most = pos.s.take_max_cut_at(SIDE_A, &[p], T0, u);
    assert_eq!(most, 1_235_000, "0.01235 KAS above A's floor on what stays");
    let e = pos.s.take_cut(SIDE_A, most, u, &[p], T0, held).expect_err("no payment");
    assert!(e.to_string().contains("below the least payment"), "{e}");
    let (sg, st, _) = part(&w, &pos, SIDE_A, 0, u, p, T0, 1_501);
    let f = 153_000_000;
    assert_eq!(part_paid(1_530_000_000, 10 * SC, u), f);
    assert_eq!(st.outs.list().len(), 2, "the part taking nothing out: the position, and B's margin on the cut unit");
    assert_eq!(st.outs.list()[1], Out { key: true, to: xk(&w.b), value: f });
    let sa = apply(&w, &nth(&sg, 0, st.clone(), LANDED), 1_502);
    assert_eq!((paid_to(&sa, &xk(&w.a)), paid_to(&sa, &xk(&w.b))), (st.bond, f), "A its bond back, B 1.53 KAS");
    let e = pos.s.take_cut(SIDE_A, 0, 4 * SC, &[px(931)], T0, held).expect_err("the review's book");
    assert!(e.to_string().contains("IR16-1"), "{e}");
}

// ---------------------------------------------------------------- IR16-6

/// IR16-6: a part of a fee leg is refused at the engine, not by the model alone. A position of one leg with a holding fee
/// (`bilateral_match_at` of two orders saying the fee, its leg 129 bytes with its clock): the model refuses a part of it; the part as its stater would
/// write it, the cut said with a withdrawal's outputs, is refused by `KpfBiState`: it asks the one leg in the form, 201
/// bytes, whose chain is the root, and no leg of 111 bytes chains to a fee leg's root.
#[test]
fn ir16_6_a_part_of_a_fee_leg_is_refused_by_kpf_bi_state() {
    let w = world();
    let lo = BilateralOrder { tpl: w.tpl().hash(), owner: xk(&w.a), direction: 1, left: 10 * SC, price: P10, margin: 10 * KAS, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 5_000, first: 0 };
    let sh = BilateralOrder { owner: xk(&w.b), direction: 2, fee: -5_000, ..lo };
    let m = bilateral_match_at(&w.tpl(), &lo, lo.value(), &sh, sh.value(), 10 * SC, P10, [6_000, 6_000]).expect("a fee match");
    let x = m.position.stamped(match_stamp(6_000, 6_000));
    assert!(x.has_fee() && x.legs.len() == 1, "one fee leg");
    let pos = OLive { s: x.clone(), value: x.pot() as u64, id: Some(w.oid), op: op(1_600), daa: 6_000 };
    let held = pos.value as i64;
    let p = px(1_020);
    // (A part of a fee leg is a part since the cut is written in the row, docs/DESIGN-LAYOUT-W3.md 3.1: its row answer,
    // KpfBiAnswerRowHoldingFee, cuts it. The model makes it and KpfBiState takes it.)
    let (stp, tkp) = x.take_cut(SIDE_A, KAS, SC, &[p], T0, held).expect("a part of a fee leg");
    assert!(state_refused(&w, &pos, &stp, &tkp.said(), 1_603).is_empty(), "KpfBiState takes a part of a fee leg");
    let (st, tk) = x.take(SIDE_A, KAS, &[p], T0, held).expect("a plain withdrawal of the fee leg");
    let cut = PosWithdraw::of_cut(SIDE_A, KAS, tk.rows.clone(), Some(x.cut_k(1, SC)));
    assert_eq!(x.form_for(KIND_POSITION_WITHDRAW, &cut.said()).len(), 122, "the form: the terms and the root");
    let stc = Statement { arg: cut.arg(), ..st };
    assert_eq!(state_refused(&w, &pos, &stc, &cut.said(), 1_601), vec![1], "KpfBiState refuses a cut said beside a plain withdrawal's outputs");
    // Its plain withdrawal is taken.
    let f = coin(&w.a, 1_602);
    let b = tb::bilateral_state(&w.lib, &pos, &w.script("KpfBiState"), &st, &tk.said(), w.payer(&w.a, &f)).expect("built");
    ok(&w, "the plain withdrawal of the fee leg", &b);
}

// ---------------------------------------------------------------- sizes and stacks

/// The two scripts' bytes (`KpfBiAnswerWithdraw` 2,820 before the correction, 2,894 after it; with the part's payment to
/// the other side and its least, review IR19-2 and IR19-3, `KpfBiState` 3,418 from 3,147 and `KpfBiAnswerWithdraw`
/// 3,094), and the deepest stack each asked over the paths of IR16-1 and IR16-2 on one world, pinned exactly (of the
/// engine's 244; the project's budget 230).
#[test]
fn ir16_sizes_and_stacks() {
    let w = world();
    ir16_1_in(&w);
    ir16_2_in(&w);
    let size = |name: &str| tb::code_of(name).map(|c| c.len()).unwrap_or(0);
    let most = w.most.borrow().clone();
    let mut names: Vec<_> = most.iter().collect();
    names.sort();
    for (name, d) in &names {
        println!("{name}: {} bytes; deepest stack here {d} of 244", size(name));
    }
    assert_eq!((size("KpfBiState"), size("KpfBiAnswerWithdraw")), (AFTER_STATE, AFTER_ANSWER), "KpfBiState 3,147 before review IR19, 3,418 before build L, 3,713 before build STEP; KpfBiAnswerWithdraw 2,820 before review IR16, 2,894 before review IR19, 3,094 before build L, 2,946 before build STEP");
    assert_eq!((most.get("KpfBiState").copied(), most.get("KpfBiAnswerWithdraw").copied()), (Some(STACK_STATE), Some(STACK_ANSWER)), "the deepest stacks here");
    for (name, d) in most.iter() {
        assert!(*d < 230, "{name}: the stack held {d} items (the project's budget is 230 of the engine's 244)");
    }
}

/// `KpfBiState`'s bytes with the part's payment to the other side and its least (review IR19-2, IR19-3): 3,147 before;
/// 3,713 before build STEP (docs/DESIGN-LAYOUT-W3.md, a step).
const AFTER_STATE: usize = 3_934;
/// `KpfBiAnswerWithdraw`'s bytes with the stater's line (review IR16-1; 2,820 before it, 2,894 after) and the part's
/// payment and least (review IR19-2, IR19-3); 2,946 before build STEP.
const AFTER_ANSWER: usize = 3_872;
/// The deepest stacks of `ir16_sizes_and_stacks`'s paths (122 and 121 before the part's payment and least, review IR19-2
/// and IR19-3; 138 and 122 before build STEP, docs/DESIGN-LAYOUT-W3.md, which writes the state script's times at once).
const STACK_STATE: usize = 128;
const STACK_ANSWER: usize = 124;

// ---------------------------------------------------------------- checked

/// Checked: a part by side B (short): A long 10 at 10 against B, 10 KAS each; at 9.80 B's due is 12 KAS, its floor on
/// the 6 units a cut of 4 leaves 5.5 % of 58.8 KAS (3.234), above A's ask of 5 scaled to 3. All above it is answered
/// RIGHT at point 0, a sompi more WRONG; the model's verdict the same; the other verdict refused each time.
#[test]
fn ir16_checked_a_part_by_side_b_at_its_floor() {
    let w = world();
    let (n, u, p) = (10 * SC, 4 * SC, px(980));
    let pos = pos_m(&w, n, 10 * KAS, 1_300);
    let held = pos.value as i64;
    let on = pos.s.bound(KIND_POSITION_WITHDRAW, SIDE_B, T0);
    let most = pos.s.take_max_cut_at(SIDE_B, &[p], T0, u);
    assert_eq!(most, 12 * KAS - 323_400_000, "B's due less its floor on what stays");
    for (k, (amt, want)) in [(most, true), (most + 1, false)].into_iter().enumerate() {
        let k = 1_310 + 10 * k as u32;
        let tk = part_tk(&pos.s, SIDE_B, amt, &[p], T0, u);
        let outs = Outs::read(&take_outs_of(&pos.s, SIDE_B, T0, &tk.said(), &xk(&w.b), held).expect("KpfBiState's outputs")).expect("entries");
        let st = Statement { position: on.hash(), dispute_period: pos.s.dispute_period, max_delay: pos.s.t.late_daa, kind: KIND_POSITION_WITHDRAW, t0: T0, arg: tk.arg(), outs, bond: pos.s.bond_of(SIDE_B), stater_key: xk(&w.b), held };
        assert!(change_refusal(&pos.s, KIND_POSITION_WITHDRAW, T0, &tk.said(), &outs.bytes(), &xk(&w.b), held).is_none());
        assert_eq!(on.end_right(KIND_POSITION_WITHDRAW, &tk, &xk(&w.b), &outs, held), want, "the model's verdict of {amt}");
        let f = coin(&w.b, k);
        let b = tb::bilateral_state(&w.lib, &pos, &w.script("KpfBiState"), &st, &tk.said(), w.payer(&w.b, &f)).expect("built");
        let live = nth(&ok(&w, "B's part at its floor, or a sompi past it", &b), 0, st, LANDED);
        let fd = coin(&w.a, k + 1);
        let (bp, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.a), 0, w.payer(&w.a, &fd)).expect("a dispute");
        let q = nth(&ok(&w, "A disputes its end", &bp), 0, q, DISPUTED);
        let fc = coin(&w.c, k + 2);
        let (ba, right) = tb::bilateral_answer_withdraw(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerWithdraw"), xk(&w.c), w.payer(&w.c, &fc), None).expect("an answer");
        assert_eq!(right, want);
        ok(&w, "B's part's end answered", &ba);
        let fc = coin(&w.c, k + 3);
        let (forced, _) = tb::bilateral_answer_withdraw(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerWithdraw"), xk(&w.c), w.payer(&w.c, &fc), Some(!want)).expect("built");
        assert!(!refused(&w, &forced).is_empty(), "the other verdict is refused");
    }
}

/// Checked: six parts in a row, of both sides, at six prices, taking nothing out (the model's `after_of`, which the tool,
/// the loop and the Indexer read). The pot is kept less what each part pays the other side of its margin on the cut
/// units (review IR19-2: the statement's entries after the position, the other side keeping its share); each ask is at
/// or above the exact share `ceil(c0 (n_k) / n0)` of what is left and above it by one sompi a part at the most. The
/// second cut, one base unit before review IR19-3, is now the least of the leg as it then is (the tolerance's share
/// `n g / 10,000` or the piece worth 0.2 KAS at the price, whichever asks more: the model's `part_least_refusal`,
/// searched), and the fifth, 17 base units before, that least and 17; at each a base unit below the least is refused.
#[test]
fn ir16_checked_many_parts_keep_the_pot_and_the_asks_near_the_exact_share() {
    let w = world();
    let pos = pos_m(&w, 10 * SC, 10 * KAS, 1_400);
    let mut x = pos.s.clone();
    let (c0, n0) = (x.b_counter_margin as i128, x.legs[0].size as i128);
    let g = x.t.g_bps;
    // The least cut of the one leg at `p`, by the model's rule (it holds from the least up to n).
    let least_of = |x: &Bilateral, p: i64| {
        let (mut lo, mut hi) = (0, x.legs[0].size);
        while hi - lo > 1 {
            let mid = (lo + hi) / 2;
            if part_least_refusal(worth(mid, p, x.legs[0].scale), worth(x.legs[0].size, p, x.legs[0].scale), g).is_some() {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        hi
    };
    let mut t = T0;
    let mut leasts = vec![];
    for (i, u) in [123_456_789i64, 0, 2 * SC + 7, 333_333_333, 17, SC / 3].into_iter().enumerate() {
        let side = if i % 2 == 0 { SIDE_A } else { SIDE_B };
        t = next_of(&x, side, t);
        let p = px(1_000 + 3 * i as i64);
        let u = if i == 1 || i == 4 {
            let least = least_of(&x, p);
            assert!(x.take_cut(side, 0, least - 1, &[p], t, x.pot()).is_err(), "part {i}: a base unit below the least is refused");
            leasts.push(least);
            least + u
        } else {
            u
        };
        let (st, tk) = x.take_cut(side, 0, u, &[p], t, x.pot()).expect("a part");
        let y = x.bound(KIND_POSITION_WITHDRAW, side, t).after_of(&tk, t).expect("after it");
        let paid: i64 = st.outs.list()[1..].iter().map(|o| o.value).sum();
        assert_eq!(paid, x.part_pays(side, 0, u, &tk.rows), "part {i}: the other side's payment, its last entry");
        assert_eq!(y.pot(), x.pot() - paid, "the pot kept less what the part paid the other side");
        let nk = y.legs[0].size as i128;
        let exact = ((c0 * nk + n0 - 1) / n0) as i64;
        for c in [y.a_counter_margin, y.b_counter_margin] {
            assert!(c >= exact && c <= exact + i as i64 + 1, "part {i}: {c} against the exact share {exact}");
        }
        x = y;
        t += 100;
    }
    println!("six parts: {} units left of {}, the asks {} and {}, the margins {} and {}; the leasts {leasts:?}", x.legs[0].size, n0, x.a_counter_margin, x.b_counter_margin, x.a_margin, x.b_margin);
    // The second cut: 876,543,211 base units at 10.03, the tolerance's share ceil(876,543,211 x 50 / 10,000) (its piece
    // worth 0.44 KAS). The fifth: 338,827,154 at 10.12, where the tolerance's share, 1,694,136, is worth below 0.2 KAS;
    // the least is the piece worth 0.2 KAS rounded down, 1,976,285 (1,976,284 is worth 19,999,994 sompi).
    assert_eq!(leasts, vec![4_382_717, 1_976_285], "the leasts: by the tolerance, then by the piece's worth");
}
