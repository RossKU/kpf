//! Review IR14 of the exit build (docs/audit/REVIEW-IR14-exit-build.md), at the engine (`kpf_protocol::verify`), each
//! transaction from the tool's builders, or from the model's arithmetic where a test forges what no builder writes. As
//! corrected (docs/DESIGN-EXIT-ONE.md, "As built, the corrections of review IR14"): each test that showed a defect as
//! built now shows the corrected behaviour; the others check what holds.
//!
//! - `ir14_1_failed_executions_move_nothing_of_the_users` (IR14-1): on a position whose bond is 0.4 KAS the tool's bound
//!   on the fee is the late void's true cut of a stranger, 0.1 KAS. A stranger's exit dated two grid times back, voided
//!   by its own stater three rounds running, gives back the position exactly as it was each time (nothing beyond its
//!   margins), and the ticket, written again by the execution, stands: no renewal, nothing of the user's moved. The
//!   stranger loses 0.1 KAS a round. The counterparty's own close finds nothing of the user's to take: one more entry to
//!   itself beyond what the position holds is refused. An execution in time, applied, pays the fee out of the user's due.
//! - `ir14_1_the_counterpartys_late_execution_costs_it` (IR14-1): the counterparty's late execution of the user's ticket
//!   costs it 0.075 KAS (to the user's margin); the position holds no more than its margins; the ticket executes again.
//! - `ir14_1_the_fee_out_of_the_sides_share_on_249` (IR14-1): on the 249 form the fee comes out of the side's own share:
//!   the due of a side in the position; of a side behind, what its end's note brings its reserve; both behind, the
//!   winner's note asks the fee less. Point 0 of each is answered RIGHT, WRONG refused, and the stop applied.
//! - `ir14_2_one_ticket_fits_two_positions_of_one_stamp` (IR14-2): closed by the birth (docs/DESIGN-LAYOUT-W3.md, "As
//!   built, build BIRTH"): A's two positions of one stamp have two births of A; the engine takes A's ticket on the twin
//!   exactly where `exit::hu_183` says it fits, which is never once build L's `h` binds A's bytes 138..147.
//! - `ir14_3_half_the_tolerance_proves_the_crossing` (IR12-3 closed), `ir14_4_the_binding_holds` (IR12-6, IR12-9 closed).
//! - `ir14_5_ticket_transactions_rank_with_the_floor` (IR14-5): tickets of 1 KAS weigh 40,000 grams; nine fit one
//!   `placeMany`; a placement, a replace, a cancel and an exit each pay every mass the mempool ranks them by, so each
//!   ranks at the relay floor's rate or above.
//! - `ir14_6_a_strangers_late_exit_on_249_holds_nothing` (IR12-1, IR12-2 closed on 249): voided, the position again
//!   exactly as it was, the stranger's cut burned, the ticket standing, the user's own close at the next grid time.
//! - `sizes_and_stacks_ir14`: the six scripts this correction changed, their bytes and the deepest stack each asked over
//!   every path of this file on one world (of 244; the project's budget 230).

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
use kpf_protocol::either::*;
use kpf_protocol::either_build::{self as eb, Behind};
use kpf_protocol::exit::{self, ExitNote};
use kpf_protocol::oracle_build::{OBuilt, OLive, OSigned};
use kpf_protocol::reserve::Reserve;
use kpf_protocol::thin_build::{self as thb, hash_spk, Anchor, Cited, LibScript, Payer};
use kpf_protocol::tx::{p2pk_spk, KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

mod stack;

const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
/// 10 KAS a unit: the entry of every position here.
const P10: i64 = 1_000_000_000;
/// A stop at 9.60 and its line at half the tolerance (g = 50 bp, q = 25 bp): 9.576.
const STOP: i64 = 960_000_000;
const STOP_LINE: i64 = 957_600_000;
const T0: i64 = 6_500;
const LANDED: u64 = 6_510;
const DISPUTED: u64 = 6_520;
const CID: [u8; 32] = [0x53; 32];
/// The fee the tool writes where the bond allows it: 0.2 KAS (the note's gift).
const FEE: i64 = 20_000_000;
/// What a ticket holds: 1 KAS, the user's own coins (review IR14-5).
const TICKET: i64 = exit::TICKET_VALUE_DEFAULT;
/// What the late void pays whoever ends it, and the least cut it burns of a stranger (`KpfStmtVoid`).
const ENDER_PAY: i64 = 10_000_000;

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x6e;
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
        kpf_protocol::split::any(&self.scripts, name).unwrap_or_else(|| panic!("{name}"))
    }
    fn payer<'a>(&self, who: &Keypair, funds: &'a [KeyUtxo]) -> Payer<'a> {
        Payer { funds, change_to: xk(who), rate: MIN_FEE_RATE }
    }
    fn tpl(&self) -> BilateralTerms {
        BilateralTerms { t: terms(), market: self.market.id(), committee: self.market.committee_id, scale: SC, price_max: self.market.p.price_max, dispute_period: 600, bond_bps: 1_000 }
    }
    fn who_of(&self, key: &[u8; 32]) -> &Keypair {
        [&self.a, &self.b, &self.c, &self.f].into_iter().find(|k| xk(k) == *key).expect("a key of the world")
    }
    /// A price note of the market for `T0` whose members each signed `x`, written at the price `c` (the writer's choice
    /// within the spread of every signed price: review IR12-3), accepted by a chain block: its citation, or nothing where
    /// the note is refused (by the builder's model of the epoch table's attest, or by the engine).
    fn cited_at(&self, x: i64, c: i64) -> Option<Cited> {
        let market = self.market.id();
        let cid = Hash::from_bytes(CID);
        let signed: Vec<SignedPrice> = self.members.iter().map(|k| sign_price(k, &cid.as_bytes(), &market, T0, x)).collect();
        let mut att = Attestation::collect(&self.table.s, &cid.as_bytes(), &market, T0, &signed).expect("a quorum");
        att.p = c;
        let funds = vec![fund_at(xk(&self.f), 90 + self.chain.borrow().len() as u32, 6_000)];
        let (b, note) = thb::price_write(&self.lib, &self.script("KpfPriceWrite"), (&self.table, &att), xk(&self.f), self.payer(&self.f, &funds)).ok()?;
        let s = b.sign(&self.keys).expect("the note's transaction");
        let v = kpf_protocol::verify::verify(&s.tx, &s.entries);
        if !(0..s.tx.inputs.len()).all(|i| v.input_ok(i)) {
            return None;
        }
        let h = |k: u64| Hash::from_bytes(blake2b(&[&s.tx.id().as_bytes()[..], &k.to_le_bytes()].concat()));
        let lane: Vec<(Hash, u16, u32)> = (0..5).map(|k| (if k == 3 { s.tx.id() } else { h(k) }, 1u16, k as u32 + 1)).collect();
        let (_, activity_path) = cite::merkle(&cite::activity_leaves(&lane), 3);
        let wit = cite::Witness { block: h(100), merge_idx: 4, activity_path, lane_key: cite::native_lane_key(), parent_ref: h(101), context: cite::context(1_700_000_000_000, 6_600, 6_500), blue_score: 6_500, lanes_path: vec![(h(102), false), (h(103), true)], inactivity_shortcut: h(104), payload_and_ctx: h(105), parent_commitment: h(106) };
        self.chain.borrow_mut().push((wit.block, wit.commitment(&s.tx.id(), 1)));
        kpf_protocol::verify::set_chain_view(self.chain.borrow().clone());
        Some(Cited::of(&s.tx, &self.lib, note, wit).expect("a citation"))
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
    let (g, lib) = eb::either_lib_genesis(1, 13 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = eb::either_lib_scripts(&gs.tx, 6_000);
    W { a, b, c, f, keys, lib, scripts, oid: Hash::from_bytes([0x52; 32]), market, members, table, chain: RefCell::new(vec![]), most: RefCell::new(HashMap::new()) }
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
    // (Every other part of its source refuses what this one takes: docs/DESIGN-SPLIT.md, decision 267.)
    b.refused_by_other_parts(&w.keys).unwrap_or_else(|e| panic!("{what}: {e}"));
    let sg = b.sign(&w.keys).unwrap_or_else(|e| panic!("{what}: the builder: {e}"));
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    assert!(v.is_ok(), "{what}: refused at {:?}: {:?}", (0..sg.tx.inputs.len()).filter(|i| !v.input_ok(*i)).collect::<Vec<_>>(), v.errors());
    for (i, l) in b.input_labels.iter().enumerate() {
        if l.starts_with("Kpf") && l != "KpfObject" {
            let (_, d) = stack::deepest_at(&sg, i);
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

/// What the outputs of `sg` pay to `key`.
fn paid_to(sg: &OSigned, key: &[u8; 32]) -> i64 {
    let spk = p2pk_spk(key);
    sg.tx.outputs.iter().filter(|o| o.script_public_key == spk).map(|o| o.value as i64).sum()
}

// ---------------------------------------------------------------- the form of both margins (183 bytes)

/// A position of 183 bytes from the model's match: `long` long `units` (scaled) at 10 KAS against `short`, `margin`
/// each, its orders landed at `daa` (both times stamped with it, made even: E).
fn pos_m(w: &W, long: &Keypair, short: &Keypair, units: i64, margin: i64, daa: u64, n: u32) -> OLive<Bilateral> {
    let t = w.tpl();
    let lo = BilateralOrder { tpl: t.hash(), owner: xk(long), direction: 1, left: units, price: P10, margin, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
    let sh = BilateralOrder { owner: xk(short), direction: 2, ..lo };
    let m = bilateral_match(&t, &lo, lo.value(), &sh, sh.value(), units, P10).expect("the model's match");
    let x = m.position.stamped(match_stamp(daa, daa));
    OLive { s: x.clone(), value: x.pot() as u64, id: Some(w.oid), op: op(n), daa }
}

fn placed(w: &W, note: ExitNote, value: i64, n: u32) -> OLive<ExitNote> {
    note.check(value).expect("an exit note place takes");
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let who = w.who_of(&note.key);
    let f = coin(who, n);
    let b = tb::bilateral_offer_place_as(&w.lib, &anchor, &w.script("KpfOfferPlaceBilateral"), &note.offer(), value as u64, w.payer(who, &f)).expect("a placement");
    let sg = ok(w, "a ticket placed", &b);
    find(w, &sg, &note.hash(), note, 6_000)
}

/// The side's exit note of `x` of the fee `fee`, placed by its key through an anchor and holding `TICKET`.
fn ticket(w: &W, x: &Bilateral, side: i64, lo: i64, fee: i64, n: u32) -> OLive<ExitNote> {
    let note = ExitNote { hu: exit::hu_183(x, side).unwrap(), key: x.key_of(side).unwrap(), side, lo, hi: 0, after: 0, expiry: 0, fee, k: 1, keep_lo: 0, keep_hi: 0 };
    placed(w, note, TICKET, n)
}

fn exit183(w: &W, pos: &OLive<Bilateral>, note: &OLive<ExitNote>, side: i64, a: i64, t0: i64, by: &Keypair, n: u32) -> kpf_protocol::error::Result<(OBuilt, Statement, PosWithdraw, BilateralEnd)> {
    let f = coin(by, n);
    tb::bilateral_exit(&w.lib, pos, note, &w.script("KpfBiState"), side, &[a], t0, xk(by), w.payer(by, &f))
}

/// The late void's cut of a stranger's stake `r` (`KpfStmtVoid`, a stater of neither key): a quarter of what is left
/// after the ender's pay, the ender's pay at the least and the rest at the most.
fn stranger_cut(r: i64) -> i64 {
    ((r - ENDER_PAY) / 4).max(ENDER_PAY).min(r - ENDER_PAY)
}

// ---------------------------------------------------------------- IR14-1

/// IR14-1 corrected: on a position whose bond is 0.4 KAS, three late executions by a stranger, each voided by itself,
/// give back the position exactly as it was and leave the ticket standing (the execution writes it again); the
/// counterparty's own close finds nothing of the user's to take; an execution in time pays the fee out of the user's due.
#[test]
fn ir14_1_failed_executions_move_nothing_of_the_users() {
    ir14_1_failed_executions_move_nothing_of_the_users_in(&world());
}

fn ir14_1_failed_executions_move_nothing_of_the_users_in(w: &W) {
    // A long 2 units at 10 against B, 2 KAS each: maintenance 1 KAS, R = 2 x 2 x 10 % = 0.4 KAS.
    let pos = pos_m(w, &w.a, &w.b, 2 * SC, 2 * KAS, 6_000, 100);
    let r = pos.s.bond_of(SIDE_A);
    assert_eq!(r, 40_000_000, "the bond of A's close, and of any exit of A's side: 0.4 KAS");
    // The tool's bound on the fee is what a late execution costs a stranger on this bond (review IR14-1, correction 2):
    // 0.1 KAS here, the ender's pay at the least; the counterparty's own late execution costs it 0.075, to A's margin.
    let cap = exit::fee_cap(r);
    assert_eq!(cap, stranger_cut(r), "the tool's bound is the late void's cut of a stranger");
    assert_eq!(cap, ENDER_PAY);
    assert_eq!(exit::late_cost(r, true), 7_500_000);
    let mut note = ticket(w, &pos.s, SIDE_A, STOP, cap, 110);
    let mut cur = pos.clone();
    for k in 0..3u32 {
        let n = 120 + 10 * k;
        // D, a key of neither side, states A's close through the ticket at the line, dated two grid times before it lands.
        let (b, st, _, _) = exit183(w, &cur, &note, SIDE_A, STOP_LINE, T0, &w.f, n).expect("the stranger's exit");
        assert_eq!(st.bond, r, "a stranger's bond is the side's rule's");
        assert_eq!(st.held, cur.value as i64, "the statement holds the position's coins alone");
        let sg = ok(w, "a stranger's exit, late on purpose", &b);
        let again_note = find(w, &sg, &note.s.hash(), note.s, 6_800);
        assert_eq!(again_note.value, note.value, "the execution wrote the ticket again, holding its coins");
        let live = nth(&sg, 0, st.clone(), (T0 + 300) as u64);
        let on = cur.s.bound_by(KIND_POSITION_CLOSE, SIDE_A, T0, &xk(&w.f));
        assert_eq!(on.hash(), cur.s.hash(), "a stranger writes no time");
        // D voids it itself in the next block: its stake back but the cut, the ender's pay to itself.
        let fv = coin(&w.c, n + 1);
        let bv = tb::bilateral_void(&w.lib, &live, &on, &w.script("KpfStmtVoid"), xk(&w.f), w.payer(&w.c, &fv)).expect("its own void");
        let sv = ok(w, "the stranger voids its own late exit", &bv);
        assert_eq!(st.bond - paid_to(&sv, &xk(&w.f)), ENDER_PAY, "D loses 0.1 KAS a round (burned), and the fees");
        if k == 0 {
            println!("IR14-1 corrected, a round's fees: the exit {} bytes, fee {} sompi (storage {} grams); the void {} bytes, fee {} sompi", sg.mass.size, sg.fee, sg.mass.storage, sv.mass.size, sv.fee);
        }
        let again = find(w, &sv, &cur.s.hash(), cur.s.clone(), 7_000);
        assert_eq!(again.value, pos.value, "the position again exactly as it was: nothing of the user's beyond its margins");
        assert!(again_note.s.of_183(&again.s), "the ticket stands on it: nothing to renew");
        cur = again;
        note = again_note;
    }
    assert_eq!(cur.value as i64 - cur.s.pot(), 0, "three rounds: nothing beyond the margins");
    // B's own close at the market, with one more entry to itself of what IR14-1 found it could take (0.6 KAS): beyond
    // what the position holds, refused by the model and by KpfBiState.
    let t0b = 7_000;
    let held = cur.value as i64;
    let (st, tk, _) = cur.s.leave(SIDE_B, &[P10], t0b, held).expect("B's own close");
    let mut list = st.outs.list().to_vec();
    list.push(Out { key: true, to: xk(&w.b), value: 3 * FEE });
    let st2 = Statement { outs: Outs::of(&list).expect("three entries"), ..st };
    assert!(change_refusal(&cur.s, KIND_POSITION_CLOSE, t0b, &tk.said(), &st2.outs.bytes(), &xk(&w.b), held).is_some(), "the model refuses it");
    let fb = coin(&w.b, 200);
    let bb = tb::bilateral_state(&w.lib, &cur, &w.script("KpfBiState"), &st2, &tk.said(), w.payer(&w.b, &fb)).expect("built");
    assert_eq!(refused(w, &bb), vec![1], "KpfBiState refuses a close paying more than the position holds");
    // An execution in time (D, the next grid time but one), applied: D is paid its bond and the fee, A its due less the
    // fee; the ticket, written again, is of no position now, and its coins come back to A at a cancel.
    let t1 = T0 + 600;
    let (b, st, tk, e) = exit183(w, &cur, &note, SIDE_A, STOP_LINE, t1, &w.f, 210).expect("an execution in time");
    let plain = cur.s.ended(KIND_POSITION_CLOSE, SIDE_A, 1, &tk.rows, &xk(&w.f)).expect("the close's end");
    assert_eq!(e.pay_a, plain.pay_a - cap, "A's due less the fee");
    assert_eq!(e.pay_b, plain.pay_b, "B's due as it is");
    let sg = ok(w, "a stranger's exit in time", &b);
    let left = find(w, &sg, &note.s.hash(), note.s, (t1 + 10) as u64);
    let live = nth(&sg, 0, st.clone(), (t1 + 10) as u64);
    let fa = coin(&w.c, 211);
    let ab = tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.c, &fa)).expect("an apply");
    let sa = ok(w, "the exit applied", &ab);
    assert_eq!(paid_to(&sa, &xk(&w.f)), st.bond + cap, "D: its bond and the fee");
    assert_eq!(paid_to(&sa, &xk(&w.a)), plain.pay_a - cap, "A: its due less the fee, out of its own share");
    assert_eq!(paid_to(&sa, &xk(&w.b)), plain.pay_b, "B: its due, nothing of A's fee");
    let fk = coin(&w.a, 212);
    let old = OLive { s: left.s.offer(), value: left.value, id: left.id, op: left.op, daa: left.daa };
    let bc = tb::bilateral_offer_cancel(&w.lib, &old, &w.script("KpfOfferPlaceBilateral"), w.payer(&w.a, &fk)).expect("a cancel");
    let sc = ok(w, "the dead ticket cancelled", &bc);
    assert!(paid_to(&sc, &xk(&w.a)) >= TICKET, "the ticket's coins back to A");
    // Point 0 of an exit on 183 bytes, at the engine: the fee's entry out of A's due, answered RIGHT; WRONG refused.
    let p2 = pos_m(w, &w.a, &w.b, 10 * SC, 10 * KAS, 6_000, 220);
    let n2 = ticket(w, &p2.s, SIDE_A, STOP, FEE, 221);
    let (b, st, tk, _) = exit183(w, &p2, &n2, SIDE_A, STOP_LINE, T0, &w.f, 222).expect("a stranger's stop");
    let live = nth(&ok(w, "a stranger's stop", &b), 0, st, LANDED);
    let fd = coin(&w.a, 223);
    let (bp, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.a), 0, w.payer(&w.a, &fd)).expect("a dispute");
    let q = nth(&ok(w, "A disputes its end", &bp), 0, q, DISPUTED);
    let on = p2.s.bound_by(KIND_POSITION_CLOSE, SIDE_A, T0, &xk(&w.f));
    let fc = coin(&w.c, 224);
    let (ba, right) = tb::bilateral_answer_withdraw(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerClose"), xk(&w.c), w.payer(&w.c, &fc), None).expect("an answer");
    assert!(right, "the fee's entry out of A's due: right");
    ok(w, "point 0 of an exit answered RIGHT", &ba);
    let fc = coin(&w.c, 225);
    let (forced, _) = tb::bilateral_answer_withdraw(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerClose"), xk(&w.c), w.payer(&w.c, &fc), Some(false)).expect("built");
    assert!(!refused(w, &forced).is_empty(), "WRONG of it is refused");
    // The fee beside A's whole due (as built before the correction, the coins of the note paid on top) is answered WRONG.
    let plain = on.ended(KIND_POSITION_CLOSE, SIDE_A, 1, &tk.rows, &xk(&w.f)).expect("the end");
    let mut l = on.end_outs(&plain, &xk(&w.f)).expect("entries").list().to_vec();
    l.push(Out { key: true, to: xk(&w.f), value: FEE });
    assert!(!on.end_right(KIND_POSITION_CLOSE, &tk, &xk(&w.f), &Outs::of(&l).expect("entries"), p2.value as i64 + FEE), "the fee on top of A's due: wrong");
}

/// IR14-1 corrected: the counterparty's late execution of the user's ticket costs it 0.075 KAS (to the user's margin);
/// the position holds no more than its margins, so the counterparty's own close has nothing of the user's to take; the
/// ticket stands and executes again.
#[test]
fn ir14_1_the_counterpartys_late_execution_costs_it() {
    ir14_1_the_counterpartys_late_execution_costs_it_in(&world());
}

fn ir14_1_the_counterpartys_late_execution_costs_it_in(w: &W) {
    let pos = pos_m(w, &w.a, &w.b, 2 * SC, 2 * KAS, 6_000, 300);
    let r = pos.s.bond_of(SIDE_A);
    let note = ticket(w, &pos.s, SIDE_A, STOP, exit::fee_cap(r), 310);
    let (b, st, _, _) = exit183(w, &pos, &note, SIDE_A, STOP_LINE, T0, &w.b, 311).expect("B's exit of A's ticket");
    let sg = ok(w, "B executes A's ticket, late on purpose", &b);
    let note = find(w, &sg, &note.s.hash(), note.s, 6_800);
    let live = nth(&sg, 0, st.clone(), (T0 + 300) as u64);
    let on = pos.s.bound_by(KIND_POSITION_CLOSE, SIDE_A, T0, &xk(&w.b));
    assert_eq!((on.a_cooldown, on.b_cooldown), (pos.s.a_cooldown, pos.s.next_time(T0).unwrap()), "B writes its own time, not A's");
    let fv = coin(&w.c, 312);
    let bv = tb::bilateral_void(&w.lib, &live, &on, &w.script("KpfStmtVoid"), xk(&w.b), w.payer(&w.c, &fv)).expect("B's own void");
    let sv = ok(w, "B voids its own late exit", &bv);
    let cut = (st.bond - ENDER_PAY) / 4;
    assert_eq!(cut, exit::late_cost(r, true));
    assert_eq!(st.bond - paid_to(&sv, &xk(&w.b)), cut, "B loses 0.075 KAS, credited to A's margin");
    let again_x = on.voided(&st, (T0 + 300) as u64);
    assert_eq!(again_x.a_margin, pos.s.a_margin + cut);
    let again = find(w, &sv, &again_x.hash(), again_x.clone(), 7_000);
    assert_eq!(again.value as i64 - again.s.pot(), 0, "nothing beyond the margins: the ticket's coins never came into the position");
    assert!(note.s.of_183(&again.s), "A's ticket stands");
    // B's own close at its next time, with one more entry of a ticket's fee to itself: beyond what the position holds.
    let t0b = 9_200;
    let held = again.value as i64;
    let (st2, tk2, _) = again.s.leave(SIDE_B, &[P10], t0b, held).expect("B's own close");
    let mut list = st2.outs.list().to_vec();
    list.push(Out { key: true, to: xk(&w.b), value: FEE });
    let st3 = Statement { outs: Outs::of(&list).expect("entries"), ..st2 };
    let fb = coin(&w.b, 313);
    let bb = tb::bilateral_state(&w.lib, &again, &w.script("KpfBiState"), &st3, &tk2.said(), w.payer(&w.b, &fb)).expect("built");
    assert_eq!(refused(w, &bb), vec![1], "nothing of A's to take");
    // A stranger executes A's ticket at a later grid time on the position again: taken.
    let (bx, ..) = exit183(w, &again, &note, SIDE_A, STOP_LINE, T0 + 600, &w.f, 314).expect("the ticket again");
    ok(w, "A's ticket executed after B's late execution voided", &bx);
}

// ---------------------------------------------------------------- IR14-2

/// Whether A's ticket's `h` (`exit::hu_183`) binds A's birth: build L's binding of the owner's side's 9 bytes, 138..147
/// for A (docs/DESIGN-LAYOUT-W3.md, 4.2 and "As built, build BIRTH"), which `KpfBiState` checks with it. Before L lands,
/// `hu` and the state script bind the fixed part and the side's time alone; after, the side's birth too.
fn h_binds_birth(x: &Bilateral) -> bool {
    exit::hu_183(&Bilateral { birth: [[0xb1; 8], x.birth[1]], ..x.clone() }, SIDE_A).unwrap() != exit::hu_183(&Bilateral { birth: [[0xb2; 8], x.birth[1]], ..x.clone() }, SIDE_A).unwrap()
}

/// A stranger's execution of `note` on `pos` at `a`, dated `t0`, at the engine: the statement a note of `pos` would make,
/// `note` itself shown. Whether the engine takes it.
fn executed_on(w: &W, pos: &OLive<Bilateral>, note: &OLive<ExitNote>, a: i64, t0: i64, n: u32) -> bool {
    let fitted = ExitNote { hu: exit::hu_183(&pos.s, note.s.side).unwrap(), ..note.s };
    let (st, tk, _) = pos.s.exit_by(note.s.side, &[a], t0, pos.value as i64, xk(&w.f), &fitted).expect("an exit of a note that fits");
    let f = coin(&w.f, n);
    let b = tb::bilateral_state_exit(&w.lib, pos, note, &w.script("KpfBiState"), &st, &tk.said(), w.payer(&w.f, &f)).expect("built");
    refused(w, &b).is_empty()
}

/// IR14-2 at the engine, closed by the birth (docs/DESIGN-LAYOUT-W3.md, "As built, build BIRTH"): A's two orders landed
/// at 7,001 and 7,002, matched with B's and with C's (landed before), give two positions stamped 7,002 whose fixed parts
/// are alike; A's birth on each is of its order's seed and that order's landing, so they differ. A ticket's `h` binds
/// its side's birth (build L, 4.2): A's ticket of the one is refused on the other. The engine is held to the tool's `exit::hu_183` either way (it
/// takes the ticket on the twin exactly where `hu` says it fits), and `hu` leaves the birth out only until build L's
/// binding lands; with it, neither ticket fits the other position.
#[test]
fn ir14_2_one_ticket_fits_two_positions_of_one_stamp() {
    let w = world();
    let t = w.tpl();
    let long = BilateralOrder { tpl: t.hash(), owner: xk(&w.a), direction: 1, left: 10 * SC, price: P10, margin: 10 * KAS, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
    let short_b = BilateralOrder { owner: xk(&w.b), direction: 2, ..long };
    let short_c = BilateralOrder { owner: xk(&w.c), direction: 2, ..long };
    let place = |o: &BilateralOrder, who: &Keypair, n: u32, daa: u64| {
        let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
        let f = coin(who, n);
        let b = tb::bilateral_place(&w.lib, &anchor, &w.script("KpfOrderPlace"), o, w.payer(who, &f)).expect("a placement");
        find(&w, &ok(&w, "an order placed", &b), &o.hash(), *o, daa)
    };
    let matched = |l: &OLive<BilateralOrder>, s: &OLive<BilateralOrder>, n: u32| {
        let f = coin(&w.f, n);
        let (bm, m) = tb::bilateral_match(&w.lib, &t, l, s, &w.script("KpfOrderMatch"), 10 * SC, P10, w.payer(&w.f, &f)).expect("a match");
        (find(&w, &ok(&w, "a match", &bm), &m.position.hash(), m.position.clone(), 7_010), [kpf_protocol::bilateral::side_birth(&l.s.seed, l.daa as i64), kpf_protocol::bilateral::side_birth(&s.s.seed, s.daa as i64)])
    };
    let (p1, b1) = matched(&place(&long, &w.a, 400, 7_001), &place(&short_b, &w.b, 401, 6_900), 402);
    let (p2, b2) = matched(&place(&long, &w.a, 403, 7_002), &place(&short_c, &w.c, 404, 6_950), 405);
    assert_eq!((p1.s.a_cooldown, p2.s.a_cooldown), (7_002, 7_002), "at the engine: two landings, one stamp");
    assert_ne!(p1.s.b_key, p2.s.b_key, "two counterparties");
    assert_eq!(p1.s.fixed_hash(), p2.s.fixed_hash(), "the fixed part binds no key");
    assert_eq!((p1.s.birth, p2.s.birth), (b1, b2), "each side's birth: of its order's seed and landing");
    assert_ne!(b1[0], b2[0], "A's two births: the chain tells the two apart");
    let binds = h_binds_birth(&p1.s);
    assert!(binds, "build L, merged: a ticket's `h` binds its side's birth");
    let n1 = ticket(&w, &p1.s, SIDE_A, STOP, FEE, 410);
    assert_eq!(n1.s.of_183(&p2.s), !binds, "the tool: the ticket of the position against B fits the one against C exactly where `hu` leaves the birth out");
    assert_eq!(executed_on(&w, &p2, &n1, STOP_LINE, 7_100, 411), n1.s.of_183(&p2.s), "the engine: P1's ticket on P2 as the tool says");
    assert!(executed_on(&w, &p1, &n1, STOP_LINE, 7_100, 412), "P1's ticket on P1 executes");
    // P2's ticket at 9.30 on P1, the same.
    let n2 = ticket(&w, &p2.s, SIDE_A, 930_000_000, FEE, 413);
    assert_eq!(n2.s.of_183(&p1.s), !binds, "P2's ticket at 9.30 lives on P1 exactly where `hu` leaves the birth out");
    println!("IR14-2: two births {} and {}; the ticket's `h` binds them: {binds} (build L's binding)", kpf_protocol::bilateral::births_hex(&b1), kpf_protocol::bilateral::births_hex(&b2));
}

// ---------------------------------------------------------------- IR12-3

/// IR12-3 closed at the engine: a stranger's stop stated at its line, 9.576 (half the tolerance below 9.60), with the
/// testnet's spread of 10 basis points. The lowest note members who signed `x` allow is `ceil(x B / (B + s))`. Before
/// the band (build BAND, review IR13-11, docs/DESIGN-PRICE-BAND.md) that note's writer moved the verdict: at x =
/// 9.59517116 (5.0 basis points below the level) the lowest note, 9.58558558, answered the stop RIGHT. With the band an
/// answer judges by the members' prices themselves, whatever note's `p`: at that x the stop is WRONG by the lowest note
/// too; it stands only where every included price is within the spread above the line, x at most 9.58558558 (15 basis
/// points below the level), and a sompi more is WRONG; at x = 9.60 WRONG; and a note a sompi below the lowest is refused
/// when written. So a stop that stands at its line proves the quorum signed at least q - s below the level, whoever
/// answers first and whatever note it cites.
#[test]
fn ir14_3_half_the_tolerance_proves_the_crossing() {
    let w = world();
    let s = w.table.s.spread_bps;
    assert_eq!(s, 10, "the testnet's spread");
    let lowest = |x: i64| (x * 10_000 + 10_000 + s - 1) / (10_000 + s);
    let most = STOP_LINE * 10_000 / (10_000 - s);
    assert_eq!(most, 958_558_558, "the most the members may sign for the line to stand: 15 basis points below the level");
    for (k, (x, want)) in [(959_517_116i64, false), (most, true), (most + 1, false), (STOP, false)].into_iter().enumerate() {
        let n = 500 + 20 * k as u32;
        let pos = pos_m(&w, &w.a, &w.b, 10 * SC, 10 * KAS, 6_000, n);
        let note = ticket(&w, &pos.s, SIDE_A, STOP, FEE, n + 1);
        let (b, st, tk, _) = exit183(&w, &pos, &note, SIDE_A, STOP_LINE, T0, &w.f, n + 2).expect("the stop at its line");
        let live = nth(&ok(&w, "a stranger's stop at the line", &b), 0, st, LANDED);
        let fd = coin(&w.a, n + 3);
        let (bp, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.a), 2, w.payer(&w.a, &fd)).unwrap();
        let q = nth(&ok(&w, "A disputes the price", &bp), 0, q, DISPUTED);
        let c = lowest(x);
        let cited = w.cited_at(x, c).unwrap_or_else(|| panic!("members at {x}: the note at {c} is written"));
        let on = pos.s.bound_by(KIND_POSITION_CLOSE, SIDE_A, T0, &xk(&w.f));
        let fc = coin(&w.c, n + 4);
        let (ba, right) = tb::bilateral_answer_price(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerPrice"), (&w.script("KpfPriceCite"), &cited), xk(&w.c), w.payer(&w.c, &fc), None).unwrap();
        assert_eq!(right, want, "members at {x}, the lowest note {c}: the stop at the line");
        ok(&w, "the price answered", &ba);
        let fc = coin(&w.c, n + 5);
        let (forced, _) = tb::bilateral_answer_price(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerPrice"), (&w.script("KpfPriceCite"), &cited), xk(&w.c), w.payer(&w.c, &fc), Some(!want)).unwrap();
        assert!(!refused(&w, &forced).is_empty(), "the other verdict is refused");
    }
    // Below the lowest note members at 9.60 allow, the note is refused when it is written (the attest's spread rule).
    assert!(w.cited_at(STOP, lowest(STOP) - 1).is_none(), "a note one sompi below the spread of every signed price is not written");
    assert!(959_517_116 * 10_000 < STOP * (10_000 - 5) + 1, "the quorum's price that lets the line stand is 5 basis points below the level");
}

// ---------------------------------------------------------------- the binding

/// The binding holds (IR12-6, IR12-9): what is not the user's own leaves the ticket alive and executable; the user's own
/// hand-over away and back ends it.
#[test]
fn ir14_4_the_binding_holds() {
    let w = world();
    let pos = pos_m(&w, &w.a, &w.b, 10 * SC, 10 * KAS, 6_000, 600);
    let note = ticket(&w, &pos.s, SIDE_A, STOP, FEE, 601);
    let live_on = |p: &OLive<Bilateral>, what: &str, t0: i64, n: u32| {
        assert!(note.s.of_183(&p.s), "{what}: the ticket still fits");
        let (b, ..) = exit183(&w, p, &note, SIDE_A, STOP_LINE, t0, &w.f, n).unwrap_or_else(|e| panic!("{what}: {e}"));
        ok(&w, &format!("the ticket executed after {what}"), &b);
    };
    // An addition to A's margin, by anyone.
    let f = coin(&w.c, 602);
    let (bd, added) = tb::bilateral_deposit(&w.lib, &pos, &w.script("KpfBiDeposit"), SIDE_A, KAS, w.payer(&w.c, &f)).expect("an addition");
    let added = find(&w, &ok(&w, "C adds to A's margin", &bd), &added.hash(), added.clone(), 6_100);
    live_on(&added, "an addition", T0, 603);
    // B's own close, late, voided: B's time written, A's margin credited; A's side as it was.
    let fb = coin(&w.b, 610);
    let (bc, st, _, _) = tb::bilateral_close(&w.lib, &pos, &w.script("KpfBiState"), SIDE_B, &[P10], T0, w.payer(&w.b, &fb)).expect("B's close");
    let live = nth(&ok(&w, "B's own close", &bc), 0, st.clone(), (T0 + 300) as u64);
    let on = pos.s.bound(KIND_POSITION_CLOSE, SIDE_B, T0);
    let fv = coin(&w.c, 611);
    let bv = tb::bilateral_void(&w.lib, &live, &on, &w.script("KpfStmtVoid"), xk(&w.c), w.payer(&w.c, &fv)).expect("a void");
    let ax = on.voided(&st, (T0 + 300) as u64);
    let again = find(&w, &ok(&w, "B's late close voided", &bv), &ax.hash(), ax.clone(), 7_000);
    live_on(&again, "the counterparty's late statement voided", T0 + 100, 612);
    // B hands its side to C, and C back to B: A's side untouched.
    let f = vec![fund_at(xk(&w.b), 620, 6_100)];
    let (bh, to_c) = tb::bilateral_hand_over(&w.lib, &pos, &w.script("KpfBiHandOver"), SIDE_B, xk(&w.c), 0, w.payer(&w.b, &f)).expect("B to C");
    let to_c = find(&w, &ok(&w, "B hands its side to C", &bh), &to_c.hash(), to_c.clone(), 6_100);
    let f = vec![fund_at(xk(&w.c), 621, 6_300)];
    let (bh2, to_b) = tb::bilateral_hand_over(&w.lib, &to_c, &w.script("KpfBiHandOver"), SIDE_B, xk(&w.b), 0, w.payer(&w.c, &f)).expect("C back to B");
    let to_b = find(&w, &ok(&w, "C hands it back to B", &bh2), &to_b.hash(), to_b.clone(), 6_300);
    live_on(&to_b, "the counterparty's hand-over away and back", T0, 622);
    // A hands its side to C, and C back to A: A's time rises; the ticket never fits again.
    let f = vec![fund_at(xk(&w.a), 630, 6_100)];
    let (ba, a_to_c) = tb::bilateral_hand_over(&w.lib, &pos, &w.script("KpfBiHandOver"), SIDE_A, xk(&w.c), 0, w.payer(&w.a, &f)).expect("A to C");
    let a_to_c = find(&w, &ok(&w, "A hands its side to C", &ba), &a_to_c.hash(), a_to_c.clone(), 6_100);
    let f = vec![fund_at(xk(&w.c), 631, 6_300)];
    let (ba2, a_back) = tb::bilateral_hand_over(&w.lib, &a_to_c, &w.script("KpfBiHandOver"), SIDE_A, xk(&w.a), 0, w.payer(&w.c, &f)).expect("C back to A");
    let a_back = find(&w, &ok(&w, "C hands it back to A", &ba2), &a_back.hash(), a_back.clone(), 6_300);
    assert_eq!(a_back.s.a_key, pos.s.a_key);
    assert!(a_back.s.a_cooldown > pos.s.a_cooldown, "A's time rose");
    assert!(!note.s.of_183(&a_back.s), "the user's own hand-over away and back ends the ticket");
    assert!(exit183(&w, &a_back, &note, SIDE_A, STOP_LINE, 7_000, &w.f, 632).is_err());
    // 249: B's mark (behind its reserve) given back: B's time written, A's side as it was; A's ticket executes.
    let (p, rb) = p249(&w, 640);
    let n249 = ticket249(&w, &p.s, SIDE_A, STOP, FEE, 650);
    let fm = coin(&w.b, 651);
    let script = w.script("KpfBiStateBehind");
    let down = 970_000_000;
    let shows = p.s.mark_shows(SIDE_B, down, T0, p.value as i64).is_some();
    let (bm, stm, tkm, _) = eb::mark_behind(&w.lib, &p, &script, SIDE_B, 0, down, T0, shows.then_some(&rb), w.payer(&w.b, &fm)).expect("B's mark");
    let live = nth(&ok(&w, "B's mark", &bm), 0, stm.clone(), LANDED);
    let on = p.s.bound(KIND_POSITION_WITHDRAW, SIDE_B, T0);
    let fg = coin(&w.c, 652);
    let bg = eb::give_back_mark(&w.lib, &live, &on, &tkm, &w.script("KpfBiGiveBackBehind"), xk(&w.c), w.payer(&w.c, &fg)).expect("given back");
    let gx = mark_given_back(&on, SIDE_B, T0);
    let given = find(&w, &ok(&w, "B's mark given back", &bg), &gx.hash(), gx.clone(), 7_300);
    assert_eq!(given.s.x.a_cooldown, p.s.x.a_cooldown, "A's time as it was");
    assert!(n249.s.of_249(&given.s), "the counterparty's mark given back leaves A's ticket alive");
    let ff = coin(&w.f, 653);
    let shows = given.s.end_shows(KIND_POSITION_CLOSE, SIDE_A, &[STOP_LINE], 7_400, given.value as i64).is_some();
    let rbo = shows.then_some(&rb);
    let (bx, ..) = eb::exit_behind(&w.lib, &given, &n249, &script, SIDE_A, &[STOP_LINE], 7_400, xk(&w.f), rbo, w.payer(&w.f, &ff)).expect("A's ticket after B's mark given back");
    ok(&w, "A's ticket executed after B's mark given back", &bx);
}

// ---------------------------------------------------------------- IR14-5: storage mass and the mempool's rank

/// The rate the mempool ranks a transaction by (`FeerateTransactionKey::from_tx`): its fee over the greatest of its
/// compute, normalized transient and storage masses.
fn ranked(sg: &OSigned) -> u64 {
    sg.fee / sg.mass.compute.max(sg.mass.transient_normalized).max(sg.mass.storage).max(1)
}

/// IR14-5 corrected: a ticket holds 1 KAS of the user's own coins (40,000 grams); nine fit one `placeMany` within a
/// block's storage mass; a placement, a `replace`, a cancel and an exit each pay every mass the mempool ranks them by.
#[test]
fn ir14_5_ticket_transactions_rank_with_the_floor() {
    ir14_5_ticket_transactions_rank_with_the_floor_in(&world());
}

fn ir14_5_ticket_transactions_rank_with_the_floor_in(w: &W) {
    let script = w.script("KpfOfferPlaceBilateral");
    let xs: Vec<OLive<Bilateral>> = (0..9).map(|i| pos_m(w, &w.a, &w.b, (10 + i) * SC, 10 * KAS, 6_000, 700 + i as u32)).collect();
    let note_of = |p: &OLive<Bilateral>| ExitNote { hu: exit::hu_183(&p.s, SIDE_A).unwrap(), key: xk(&w.a), side: SIDE_A, lo: STOP, hi: 0, after: 0, expiry: 0, fee: FEE, k: 1, keep_lo: 0, keep_hi: 0 };
    let tickets = |v: u64| -> Vec<(BilateralOffer, u64)> { xs.iter().map(|p| (note_of(p).offer(), v)).collect() };
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(720), daa: 6_000 };
    let f = coin(&w.a, 721);
    let b9 = tb::bilateral_offer_place_many(&w.lib, &anchor, &script, &tickets(TICKET as u64), w.payer(&w.a, &f)).expect("nine of 1 KAS");
    let s9 = ok(w, "nine tickets of 1 KAS placed", &b9);
    assert!(s9.mass.storage < 500_000, "nine of 1 KAS within a block's storage mass");
    let mut rows: Vec<(&str, OSigned)> = vec![("placeMany of nine at 1 KAS", s9.clone())];
    // One placement.
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(722), daa: 6_000 };
    let f = coin(&w.a, 723);
    let one = note_of(&xs[0]);
    let bp = tb::bilateral_offer_place(&w.lib, &anchor, &script, &one.offer(), TICKET as u64, w.payer(&w.a, &f)).expect("a placement");
    let sp = ok(w, "one ticket placed", &bp);
    let placed1 = find(w, &sp, &one.hash(), one, 6_000);
    rows.push(("place one at 1 KAS", sp));
    // A replace of one into one (a stop moved), and a cancel.
    let old = OLive { s: one.offer(), value: placed1.value, id: placed1.id, op: placed1.op, daa: placed1.daa };
    let moved = ExitNote { lo: STOP - 10_000_000, ..one };
    let f = coin(&w.a, 724);
    let br = tb::bilateral_offer_replace(&w.lib, &[old.clone()], &[(moved.offer(), TICKET as u64)], &script, w.payer(&w.a, &f)).expect("a replace");
    rows.push(("replace one into one", ok(w, "a stop moved in one transaction", &br)));
    let f = coin(&w.a, 725);
    let bc = tb::bilateral_offer_cancel(&w.lib, &old, &script, w.payer(&w.a, &f)).expect("a cancel");
    rows.push(("cancel one", ok(w, "a ticket cancelled", &bc)));
    // An exit by a stranger: the ticket written again.
    let (bx, ..) = exit183(w, &xs[0], &placed1, SIDE_A, STOP_LINE, T0, &w.f, 726).expect("an exit");
    rows.push(("an exit (183), the ticket written again", ok(w, "an exit", &bx)));
    for (what, sg) in &rows {
        let r = ranked(sg);
        println!("IR14-5 corrected: {what}: {} bytes, compute {}, storage {} grams, fee {} sompi: {r} sompi a gram by the mempool's measure (the floor: {MIN_FEE_RATE})", sg.mass.size, sg.mass.compute, sg.mass.storage, sg.fee);
        assert!(r >= MIN_FEE_RATE, "{what}: ranks with the transactions that pay the floor");
    }
    // Ten are refused by the builder: the script takes nine.
    let mut ten = tickets(TICKET as u64);
    ten.push(ten[0]);
    let f = coin(&w.a, 727);
    assert!(tb::bilateral_offer_place_many(&w.lib, &anchor, &script, &ten, w.payer(&w.a, &f)).is_err());
    // A ticket must hold its fee and a note's least (KpfOfferPlaceBilateral.place): 0.4 KAS at a fee of 0.2.
    assert!(one.check(FEE + 20_000_000).is_ok() && one.check(FEE + 20_000_000 - 1).is_err());
}

// ---------------------------------------------------------------- the form of 249 bytes

struct Opened {
    r: OLive<Reserve>,
    seed: [u8; 32],
}

fn open(w: &W, owner: &Keypair, held: i64, n: u32) -> Opened {
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let f = coin(owner, n);
    let (b, r) = eb::reserve_open_bilateral(&w.lib, &anchor, &w.script("KpfResOpenBilateral"), terms(), w.tpl().committee, xk(owner), held, 1_000, w.payer(owner, &f)).expect("an opening");
    let sg = ok(w, "a reserve opened", &b);
    Opened { r: find(w, &sg, &r.hash(), r, 6_000), seed: thb::reserve_seed(&anchor) }
}

thread_local! {
    static TERMS: RefCell<HashMap<[u8; 32], Vec<u8>>> = RefCell::new(Default::default());
}
fn known(b: Vec<u8>) -> [u8; 32] {
    let h = blake2b(&b);
    TERMS.with(|m| m.borrow_mut().insert(h, b));
    h
}
fn shown(h: &[u8; 32]) -> Vec<u8> {
    TERMS.with(|m| m.borrow().get(h).cloned()).unwrap_or_else(|| h.to_vec())
}

fn order(w: &W, owner: &Keypair, r: Option<&Opened>, way: i64, units: i64, margin: i64) -> EitherOrder {
    EitherOrder { tpl: known(w.tpl().bytes()), owner: xk(owner), sid: r.map(|o| o.r.s.sid).unwrap_or(NONE), direction: way + TAKES_BEHIND, left: units, price: P10, margin: if r.is_some() { margin.max(BEHIND_LEAST) } else { margin }, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] }
}

fn place_e(w: &W, o: &EitherOrder, n: u32) -> OLive<EitherOrder> {
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let who = w.who_of(&o.owner);
    let f = coin(who, n);
    let b = eb::place_behind(&w.lib, &anchor, &w.script("KpfOrderPlace"), o, &shown(&o.tpl), w.payer(who, &f)).expect("a placement");
    find(w, &ok(w, "an order placed", &b), &o.hash(), *o, 6_000)
}

/// P249-1: A long 10 at 10 in the position with 10 KAS against B short behind a reserve of 300 KAS.
fn p249(w: &W, n: u32) -> (OLive<Either>, OLive<Reserve>) {
    let units = 10 * SC;
    let r = open(w, &w.b, 300 * KAS, n);
    let long = place_e(w, &order(w, &w.a, None, 1, units, 10 * KAS), n + 1);
    let short = place_e(w, &order(w, &w.b, Some(&r), 2, units, 0), n + 2);
    let takes: Vec<LibScript> = w.scripts.iter().filter(|s| s.s == "KpfResTakeLeg").cloned().collect();
    let bb = Behind { reserve: &r.r, seed: r.seed, row: 0, take: &takes[0] };
    let f = coin(&w.f, n + 3);
    let (bt, mb) = eb::match_behind(&w.lib, &w.tpl(), &long, &short, None, Some(&bb), &w.script("KpfOrderMatchBehind"), units, P10, w.payer(&w.f, &f)).expect("a match");
    let sg = ok(w, "a match of one side behind", &bt);
    let pos = find(w, &sg, &mb.m.position.hash(), mb.m.position.clone(), 6_000);
    let rb = find(w, &sg, &mb.b.as_ref().unwrap().hash(), mb.b.clone().unwrap(), 6_000);
    (pos, rb)
}

fn ticket249(w: &W, e: &Either, side: i64, lo: i64, fee: i64, n: u32) -> OLive<ExitNote> {
    ticket249_at(w, e, side, lo, 0, fee, n)
}

fn ticket249_at(w: &W, e: &Either, side: i64, lo: i64, hi: i64, fee: i64, n: u32) -> OLive<ExitNote> {
    let note = ExitNote { hu: exit::hu_249(e, side).unwrap(), key: e.x.key_of(side).unwrap(), side, lo, hi, after: 0, expiry: 0, fee, k: 1, keep_lo: 0, keep_hi: 0 };
    placed(w, note, TICKET, n)
}

/// Point 0 of a statement on a position of 249 bytes, disputed by `by` and answered by C: the verdict found, taken, and
/// the other refused.
fn point_zero_249(w: &W, live: &OLive<Statement>, on: &Either, tk: &PosWithdraw, by: &Keypair, want: bool, n: u32) {
    let fd = coin(by, n);
    let (bp, q) = tb::bilateral_point(&w.lib, live, &w.script("KpfStmtDisputePoint"), xk(by), 0, w.payer(by, &fd)).expect("a dispute");
    let q = nth(&ok(w, "point 0 disputed", &bp), 0, q, DISPUTED);
    let fc = coin(&w.c, n + 1);
    let script = w.script(on.named("KpfBiAnswerCloseBehind"));
    let (ba, right) = eb::answer_close_behind(&w.lib, &q, on, tk, &script, xk(&w.c), w.payer(&w.c, &fc), None).expect("an answer");
    assert_eq!(right, want, "point 0 of an exit on 249 bytes");
    ok(w, "point 0 answered", &ba);
    let fc = coin(&w.c, n + 2);
    let (forced, _) = eb::answer_close_behind(&w.lib, &q, on, tk, &script, xk(&w.c), w.payer(&w.c, &fc), Some(!want)).expect("built");
    assert!(!refused(w, &forced).is_empty(), "the other verdict is refused");
}

/// IR14-1 corrected on the 249 form: the fee comes out of the side's own share. P249-1's B (behind its reserve, short):
/// its stop's note brings B's reserve the fee less, A's due as it is. Both behind: A's take-profit (A won) has the
/// loser's note ask A's gain less the fee and hold the fee less, so that B pays nothing of it; A's stop (A lost) has A's
/// note hold the fee less. Each answered RIGHT at point 0, WRONG refused; B's stop applied, the fee to the stater.
#[test]
fn ir14_1_the_fee_out_of_the_sides_share_on_249() {
    ir14_1_the_fee_out_of_the_sides_share_on_249_in(&world());
}

fn ir14_1_the_fee_out_of_the_sides_share_on_249_in(w: &W) {
    let script = w.script("KpfBiStateBehind");
    let hi = 1_040_000_000;
    let hi_line = (hi * 10_025 + 9_999) / 10_000;
    // (a) P249-1: B, behind its reserve, short: its stop is the high level, 10.40; a stranger closes B at the line.
    let (pos, _) = p249(w, 2_000);
    let e = &pos.s;
    let note = ticket249_at(w, e, SIDE_B, 0, hi, FEE, 2_010);
    let f = coin(&w.f, 2_011);
    let (b, st, tk, en) = eb::exit_behind(&w.lib, &pos, &note, &script, SIDE_B, &[hi_line], T0, xk(&w.f), None, w.payer(&w.f, &f)).expect("a stranger's stop of B, behind");
    let plain = e.ended(KIND_POSITION_CLOSE, SIDE_B, 1, &tk.rows, &xk(&w.f), pos.value as i64).expect("the close's end");
    assert_eq!(en.note_value, plain.note_value - FEE, "B's reserve pays the fee: its note brings it the fee less");
    assert_eq!((en.due, en.note.asked), (plain.due, plain.note.asked), "A's due and what the note asks, as they are");
    let sg = ok(w, "a stranger's stop of a side behind", &b);
    assert_eq!(find(w, &sg, &note.s.hash(), note.s, LANDED).value, note.value, "the ticket written again");
    let live = nth(&sg, 0, st.clone(), LANDED);
    let on = e.bound_by(KIND_POSITION_CLOSE, SIDE_B, T0, &xk(&w.f));
    point_zero_249(w, &live, &on, &tk, &w.b, true, 2_012);
    let fa = coin(&w.c, 2_016);
    let ab = tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.c, &fa)).expect("an apply");
    let sa = ok(w, "B's stop applied", &ab);
    assert_eq!(paid_to(&sa, &xk(&w.f)), st.bond + FEE, "the stater: its bond and the fee");
    // (b) Both behind: A and B each behind its own reserve, A long 10 at 10.
    let ra = open(w, &w.a, 300 * KAS, 2_100);
    let rb = open(w, &w.b, 300 * KAS, 2_101);
    let long = place_e(w, &order(w, &w.a, Some(&ra), 1, 10 * SC, 0), 2_102);
    let short = place_e(w, &order(w, &w.b, Some(&rb), 2, 10 * SC, 0), 2_103);
    let takes: Vec<LibScript> = w.scripts.iter().filter(|s| s.s == "KpfResTakeLeg").cloned().collect();
    let ba = Behind { reserve: &ra.r, seed: ra.seed, row: 0, take: &takes[0] };
    let bb = Behind { reserve: &rb.r, seed: rb.seed, row: 0, take: &takes[1] };
    let fm = coin(&w.f, 2_104);
    let (bt, mb) = eb::match_behind(&w.lib, &w.tpl(), &long, &short, Some(&ba), Some(&bb), &w.script("KpfOrderMatchBehind"), 10 * SC, P10, w.payer(&w.f, &fm)).expect("a match of both behind");
    let sm = ok(w, "a match of both behind", &bt);
    let both = find(w, &sm, &mb.m.position.hash(), mb.m.position.clone(), 6_000);
    let rae = find(w, &sm, &mb.a.as_ref().unwrap().hash(), mb.a.clone().unwrap(), 6_000);
    let rbe = find(w, &sm, &mb.b.as_ref().unwrap().hash(), mb.b.clone().unwrap(), 6_000);
    let held = both.value as i64;
    for (k, (lo, hi, at, won)) in [(0, hi, hi_line, true), (STOP, 0, STOP_LINE, false)].into_iter().enumerate() {
        let n = 2_200 + 20 * k as u32;
        let note = ticket249_at(w, &both.s, SIDE_A, lo, hi, FEE, n);
        let rows = both.s.x.trace_without_at(&[at], 1, T0);
        let plain = both.s.ended(KIND_POSITION_CLOSE, SIDE_A, 1, &rows, &xk(&w.f), held).expect("the close's end");
        // (A stranger's close shows the reserve its note asks where it asks more than the position holds: IR5-3.)
        let shown = (plain.note.asked > held).then(|| if plain.note.side == SIDE_A { &rae } else { &rbe });
        let f = coin(&w.f, n + 1);
        let (b, st, tk, en) = eb::exit_behind(&w.lib, &both, &note, &script, SIDE_A, &[at], T0, xk(&w.f), shown, w.payer(&w.f, &f)).expect("a stranger's exit, both behind");
        assert_eq!(en.note_value, plain.note_value - FEE, "the note holds the fee less");
        if won {
            assert_eq!(en.note.side, SIDE_B, "A won: the note is B's");
            assert_eq!(en.note.asked, plain.note.asked - FEE, "and asks A's gain less the fee: B pays nothing of it");
        } else {
            assert_eq!(en.note.side, SIDE_A, "A lost: the note is A's");
            assert_eq!(en.note.asked, plain.note.asked, "it asks B's gain whole: A's reserve pays the fee");
        }
        let sg = ok(w, "a stranger's exit, both behind", &b);
        let live = nth(&sg, 0, st, LANDED);
        let on = both.s.bound_by(KIND_POSITION_CLOSE, SIDE_A, T0, &xk(&w.f));
        point_zero_249(w, &live, &on, &tk, &w.b, true, n + 2);
    }
}

/// The legs form (`KpfBiStateLegsBehind`, `KpfBiAnswerCloseLegsBehind`): two positions of A behind its reserve against B
/// in the position (A long 10 at 10 and short 5 at 11: two legs of one market and one direction are not merged behind a
/// reserve, docs/DESIGN-LAYOUT-W3.md "STEP-LEGS", SL.4), merged; B's stop executed by a stranger at the line, every leg
/// at that price, the fee out of B's due; point 0 answered RIGHT.
#[test]
fn ir14_1_the_legs_forms_point_zero() {
    ir14_1_the_legs_forms_point_zero_in(&world());
}

fn ir14_1_the_legs_forms_point_zero_in(w: &W) {
    let u = |k: i64| k * SC;
    let p11 = P10 * 11 / 10;
    let oa = open(w, &w.a, 300 * KAS, 2_300);
    let enter = |l: &OLive<EitherOrder>, s: &OLive<EitherOrder>, o: &Opened, n: i64, x: i64, k: u32, a_long: bool| {
        let takes: Vec<LibScript> = w.scripts.iter().filter(|s| s.s == "KpfResTakeLeg").cloned().collect();
        let ba = Behind { reserve: &o.r, seed: o.seed, row: 0, take: &takes[0] };
        let f = coin(&w.f, k);
        let (bl, bs) = if a_long { (Some(&ba), None) } else { (None, Some(&ba)) };
        let (bt, mb) = eb::match_behind(&w.lib, &w.tpl(), l, s, bl, bs, &w.script("KpfOrderMatchBehind"), n, x, w.payer(&w.f, &f)).expect("a match");
        let sg = ok(w, "a match of A behind", &bt);
        let ra = mb.a.clone().or(mb.b.clone()).unwrap();
        (find(w, &sg, &mb.m.position.hash(), mb.m.position.clone(), 6_000), find(w, &sg, &ra.hash(), ra, 6_000))
    };
    let l1 = place_e(w, &EitherOrder { price: P10, ..order(w, &w.a, Some(&oa), 1, u(10), 0) }, 2_301);
    let s1 = place_e(w, &EitherOrder { price: P10, ..order(w, &w.b, None, 2, u(10), 30 * KAS) }, 2_302);
    let (e1, ra) = enter(&l1, &s1, &oa, u(10), P10, 2_303, true);
    let o2 = Opened { r: ra, seed: oa.seed };
    let s2 = place_e(w, &EitherOrder { price: p11, ..order(w, &w.a, Some(&o2), 2, u(5), 0) }, 2_304);
    let l2 = place_e(w, &EitherOrder { price: p11, ..order(w, &w.b, None, 1, u(5), 20 * KAS) }, 2_305);
    let (e2, _) = enter(&l2, &s2, &o2, u(5), p11, 2_306, false);
    let f = coin(&w.f, 2_307);
    let (b, m12) = eb::merge_behind(&w.lib, &e1, &e2, &w.script("KpfBiMergeBehind"), By::Nobody, w.payer(&w.f, &f)).expect("a merge");
    let sg = ok(w, "two positions merged", &b);
    let pos = find(w, &sg, &m12.hash(), m12.clone(), 6_100);
    assert_eq!(pos.s.named("KpfBiStateBehind"), "KpfBiStateLegsBehind");
    let hi = 1_050_000_000;
    let line = (hi * 10_025 + 9_999) / 10_000;
    let note = ticket249_at(w, &pos.s, SIDE_B, 0, hi, FEE, 2_310);
    let ff = coin(&w.f, 2_311);
    // (Build OUT, docs/DESIGN-LEG-OUT.md: on two legs with one side behind a level that keeps nothing takes the ticket's leg
    // out, so a close through the ticket is refused there; two legs of one market take no leg out at the apply, which
    // holds one leg a row, so a stranger's execution waits for their net. B's own close of the whole stands, its end
    // answered RIGHT here; an exit's close of several legs through a ticket, both sides behind or five legs, is in
    // legout_w3.)
    assert!(pos.s.legs_out_built() && !pos.s.legs_markable(), "two legs of one market, one side behind");
    assert!(eb::exit_behind(&w.lib, &pos, &note, &w.script("KpfBiStateLegsBehind"), SIDE_B, &[line, line], T0, xk(&w.f), None, w.payer(&w.f, &ff)).is_err(), "no close of two legs through a ticket");
    assert!(pos.s.legs_out_by(SIDE_B, &[line, line], T0, pos.value as i64, xk(&w.f), &note.s, None).is_err(), "nor a leg out the apply would not take");
    let fb = coin(&w.b, 2_313);
    let (bx, st, tk, _) = eb::end_behind_at(&w.lib, &pos, &w.script("KpfBiStateLegsBehind"), KIND_POSITION_CLOSE, SIDE_B, &[line, line], T0, w.payer(&w.b, &fb)).expect("B's own close on the legs form");
    let sx = ok(w, "B's own close on the legs form", &bx);
    let live = nth(&sx, 0, st, LANDED);
    let on = pos.s.bound(KIND_POSITION_CLOSE, SIDE_B, T0);
    point_zero_249(w, &live, &on, &tk, &w.a, true, 2_312);
}

/// IR12-1 and IR12-2 closed on the 249 form, with IR14-1's correction: a stranger's exit landed late is voided; the
/// position comes back exactly as it was (its own hash, no time written, nothing beyond its margins and leasts); the
/// stranger's whole stake is counted and its cut burned; the ticket stands; A's own close passes at the next grid time.
#[test]
fn ir14_6_a_strangers_late_exit_on_249_holds_nothing() {
    ir14_6_a_strangers_late_exit_on_249_holds_nothing_in(&world());
}

fn ir14_6_a_strangers_late_exit_on_249_holds_nothing_in(w: &W) {
    let (pos, rb) = p249(w, 800);
    let e = &pos.s;
    let note = ticket249(w, e, SIDE_A, STOP, FEE, 810);
    let script = w.script("KpfBiStateBehind");
    let shows = e.end_shows(KIND_POSITION_CLOSE, SIDE_A, &[STOP_LINE], T0, pos.value as i64).is_some();
    let f = coin(&w.f, 811);
    let (b, st, _, _) = eb::exit_behind(&w.lib, &pos, &note, &script, SIDE_A, &[STOP_LINE], T0, xk(&w.f), shows.then_some(&rb), w.payer(&w.f, &f)).expect("a stranger's exit on 249");
    let sg = ok(w, "a stranger's exit on 249, late on purpose", &b);
    assert_eq!(st.position, e.hash(), "a stranger writes no time");
    let note = find(w, &sg, &note.s.hash(), note.s, 6_800);
    let live = nth(&sg, 0, st.clone(), (T0 + 300) as u64);
    let fv = coin(&w.c, 812);
    let bv = thb::stated_void_shown(&w.lib, &live, &e.shown(), &w.script("KpfStmtVoid"), xk(&w.f), w.payer(&w.c, &fv)).expect("a void");
    let sv = ok(w, "the late exit voided", &bv);
    let again = find(w, &sv, &e.hash(), e.clone(), 7_000);
    assert_eq!(again.value, pos.value, "the position again, exactly as it was: nothing of the ticket in it");
    let back = paid_to(&sv, &xk(&w.f));
    assert_eq!(st.bond - back, stranger_cut(st.bond), "the stranger's whole stake counted, its cut burned");
    println!("249: a stranger's late exit costs it {} of a bond of {}", st.bond - back, st.bond);
    assert!(note.s.of_249(&again.s), "the ticket stands");
    let fa = coin(&w.a, 813);
    let (bc, ..) = eb::end_behind_at(&w.lib, &again, &script, KIND_POSITION_CLOSE, SIDE_A, &[P10], T0 + 100, w.payer(&w.a, &fa)).expect("A's own close");
    ok(w, "A's own close at the next grid time", &bc);
}

// ---------------------------------------------------------------- sizes and stacks

/// The six scripts this correction changed: their bytes against the exit's build, and the deepest stack each asked over
/// every path of this file on one world (of 244; the project's budget 230).
#[test]
fn sizes_and_stacks_ir14() {
    let w = world();
    ir14_1_failed_executions_move_nothing_of_the_users_in(&w);
    ir14_1_the_counterpartys_late_execution_costs_it_in(&w);
    ir14_1_the_fee_out_of_the_sides_share_on_249_in(&w);
    ir14_1_the_legs_forms_point_zero_in(&w);
    ir14_5_ticket_transactions_rank_with_the_floor_in(&w);
    ir14_6_a_strangers_late_exit_on_249_holds_nothing_in(&w);
    let before: [(&str, usize); 6] = [("KpfBiState", 2_822), ("KpfBiStateBehind", 3_491), ("KpfBiStateLegsBehind", 3_108), ("KpfBiAnswerClose", 3_307), ("KpfBiAnswerCloseBehind", 2_958), ("KpfBiAnswerCloseLegsBehind", 3_047)];
    for (name, was) in before {
        let now = kpf_protocol::split::most_len(name);
        let d = w.most.borrow().get(name).copied();
        println!("{name}: {was} -> {now} bytes ({:+}); deepest stack here {d:?} of 244", now as i64 - was as i64);
        assert!(d.is_some(), "{name}: run on a path of this file");
    }
    for (name, d) in w.most.borrow().iter() {
        assert!(*d < 230, "{name}: the stack held {d} items (the project's budget is 230 of the engine's 244)");
    }
}
