//! Review IR14 of the exit build (docs/audit/REVIEW-IR14-exit-build.md), at the engine (`kpf_protocol::verify`), each
//! transaction from the tool's builders, or from the model's arithmetic where a test forges what no builder writes.
//!
//! A test that shows a defect PASSES by asserting the behaviour as built, and says so where it asserts it ("AS BUILT,
//! the defect"). The others check what holds.
//!
//! - `ir14_1_late_exits_drain_a_small_positions_tickets` (IR14-1, the defect): on a position whose bond is below 0.9 KAS
//!   the late void's cut of a stranger is 0.1 KAS, below the least ticket the tool writes (0.2 KAS). A stranger's exit
//!   dated two grid times back is voided at once by its own stater; the ticket's coins stay in the position; the
//!   counterparty's own close takes them all with one more entry to itself, answered RIGHT.
//! - `ir14_1_the_counterpartys_own_late_exit_pays_it` (IR14-1, the defect): the counterparty's late execution of the
//!   user's ticket on that position costs it 0.075 KAS (credited to the user) and leaves the ticket's 0.2 in the
//!   position for its own close.
//! - `ir14_2_one_ticket_fits_two_positions_of_one_stamp` (IR14-2, the defect): two positions of the user with two
//!   counterparties, born of orders whose later landings are 7,001 and 7,002, are stamped alike (made even); the ticket
//!   of one is executed on the other.
//! - `ir14_3_half_the_tolerance_proves_the_crossing` (IR12-3 closed): members signing 9.5951 KAS let a stranger's stop
//!   at its line (9.576) be answered RIGHT with the lowest note they allow; members signing the level, 9.60, do not:
//!   the lowest note they allow answers it WRONG, and a note one sompi lower is refused when written.
//! - `ir14_4_the_binding_holds` (IR12-6, IR12-9 closed): an addition, the counterparty's late statement voided, its
//!   hand-over away and back, and its mark given back leave the ticket alive and executable; the user's hand-over away
//!   and back ends it.
//! - `ir14_5_storage_mass_and_one_copy` (IR14-5, IR14-6, measured): three tickets a placement need 0.27 KAS each; a
//!   `replace` of one note into one, the cheapest use of the offer script's copy, and a placement, each with its size,
//!   storage mass and fee.
//! - `ir14_6_a_strangers_late_exit_on_249_holds_nothing` (IR12-1, IR12-2 closed on 249): voided, the position again
//!   exactly as it was holding the ticket's coins, the stranger's cut burned, the user's own close at the next grid time.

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
/// The least ticket the tool writes, and its default: 0.2 KAS.
const FEE: i64 = 20_000_000;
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
    let (g, lib) = eb::either_lib_genesis(1, 11 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = eb::either_lib_scripts(&gs.tx, 6_000);
    W { a, b, c, f, keys, lib, scripts, oid: Hash::from_bytes([0x52; 32]), market, members, table, chain: RefCell::new(vec![]) }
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

/// Built, signed and run: taken by every input, or the test fails.
fn ok(w: &W, what: &str, b: &OBuilt) -> OSigned {
    let sg = b.sign(&w.keys).unwrap_or_else(|e| panic!("{what}: the builder: {e}"));
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    assert!(v.is_ok(), "{what}: refused at {:?}: {:?}", (0..sg.tx.inputs.len()).filter(|i| !v.input_ok(*i)).collect::<Vec<_>>(), v.errors());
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
    let lo = BilateralOrder { tpl: t.hash(), owner: xk(long), direction: 1, left: units, price: P10, margin, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0 };
    let sh = BilateralOrder { owner: xk(short), direction: 2, ..lo };
    let m = bilateral_match(&t, &lo, lo.value(), &sh, sh.value(), units, P10).expect("the model's match");
    let x = m.position.stamped(match_stamp(daa, daa));
    OLive { s: x.clone(), value: x.pot() as u64, id: Some(w.oid), op: op(n), daa }
}

fn placed(w: &W, note: ExitNote, fee: i64, n: u32) -> OLive<ExitNote> {
    note.check(fee).expect("an exit note place takes");
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let who = w.who_of(&note.key);
    let f = coin(who, n);
    let b = tb::bilateral_offer_place_as(&w.lib, &anchor, &w.script("KpfOfferPlaceBilateral"), &note.offer(), fee as u64, w.payer(who, &f)).expect("a placement");
    let sg = ok(w, "a ticket placed", &b);
    find(w, &sg, &note.hash(), note, 6_000)
}

/// The side's exit note of `x`, placed by its key through an anchor and holding `fee`.
fn ticket(w: &W, x: &Bilateral, side: i64, lo: i64, fee: i64, n: u32) -> OLive<ExitNote> {
    let note = ExitNote { hu: exit::hu_183(x, side).unwrap(), key: x.key_of(side).unwrap(), side, lo, hi: 0, after: 0, expiry: 0 };
    placed(w, note, fee, n)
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

/// AS BUILT, the defect (IR14-1): the stranger's late exit costs it the cut, 0.1 KAS, and moves the user's 0.2 into the
/// position; the counterparty takes every such 0.2 by its own close with one more entry to itself.
#[test]
fn ir14_1_late_exits_drain_a_small_positions_tickets() {
    let w = world();
    // A long 2 units at 10 against B, 2 KAS each: maintenance 1 KAS, R = 2 x 2 x 10 % = 0.4 KAS.
    let pos = pos_m(&w, &w.a, &w.b, 2 * SC, 2 * KAS, 6_000, 100);
    let r = pos.s.bond_of(SIDE_A);
    assert_eq!(r, 40_000_000, "the bond of A's close, and of any exit of A's side: 0.4 KAS");
    // The tool's bound on F: `exit::fee_cap` gives the least ticket, 0.2 KAS. The late void's cut of a stranger's stake of
    // 0.4 KAS is 0.1 KAS: half the ticket.
    assert_eq!(exit::fee_cap(r), FEE, "AS BUILT: the tool lets this side hold a ticket of 0.2 KAS");
    assert_eq!(stranger_cut(r), ENDER_PAY, "the cut a stranger's late exit loses: 0.1 KAS");
    let mut cur = pos.clone();
    let rounds = 3u32;
    for k in 0..rounds {
        let n = 110 + 20 * k;
        // The user's loop renews the ticket (a side with none gets one: the job exits, at the folder's levels).
        let note = ticket(&w, &cur.s, SIDE_A, STOP, FEE, n);
        // D, a key of neither side, states A's close through it at the line, dated two grid times before it lands:
        // the trigger is checked against the price D states, not the market's, and a late statement is judged by nobody.
        let (b, st, _, _) = exit183(&w, &cur, &note, SIDE_A, STOP_LINE, T0, &w.f, n + 1).expect("the stranger's exit");
        assert_eq!(st.bond, r, "a stranger's bond is the side's rule's");
        let sg = ok(&w, "a stranger's exit, late on purpose", &b);
        let live = nth(&sg, 0, st.clone(), (T0 + 300) as u64);
        let on = cur.s.bound_by(KIND_POSITION_CLOSE, SIDE_A, T0, &xk(&w.f));
        assert_eq!(on.hash(), cur.s.hash(), "a stranger writes no time (IR12-1 closed)");
        // D voids it itself in the next block: its stake back but the cut, the ender's pay to itself.
        let fv = coin(&w.c, n + 2);
        let bv = tb::bilateral_void(&w.lib, &live, &on, &w.script("KpfStmtVoid"), xk(&w.f), w.payer(&w.c, &fv)).expect("its own void");
        let sv = ok(&w, "the stranger voids its own late exit", &bv);
        let back = paid_to(&sv, &xk(&w.f));
        assert_eq!(st.bond - back, ENDER_PAY, "D loses 0.1 KAS a round (burned), and the fees");
        if k == 0 {
            println!("IR14-1 a round's fees: the exit {} bytes, fee {} sompi; the void {} bytes, fee {} sompi; each copy keeps 200,000 sompi", sg.mass.size, sg.fee, sv.mass.size, sv.fee);
        }
        let again = find(&w, &sv, &cur.s.hash(), cur.s.clone(), 7_000);
        assert_eq!(again.value, cur.value + FEE as u64, "AS BUILT: the position again holds the ticket's 0.2 KAS");
        cur = again;
    }
    let surplus = cur.value as i64 - cur.s.pot();
    assert_eq!(surplus, rounds as i64 * FEE, "three rounds: 0.6 KAS of the user's tickets in the position, beyond its margins");
    // B's own close at the market, with one more entry to itself: what the position holds beyond its margins.
    let t0b = 7_000;
    let held = cur.value as i64;
    let (st, tk, e) = cur.s.leave(SIDE_B, &[P10], t0b, held).expect("B's own close");
    let mut list = st.outs.list().to_vec();
    list.push(Out { key: true, to: xk(&w.b), value: surplus });
    let st2 = Statement { outs: Outs::of(&list).expect("three entries"), ..st };
    let on_b = cur.s.bound(KIND_POSITION_CLOSE, SIDE_B, t0b);
    assert!(on_b.end_right(KIND_POSITION_CLOSE, &tk, &xk(&w.b), &st2.outs, held), "AS BUILT: the model answers B's close with the user's tickets in it RIGHT");
    let fb = coin(&w.b, 200);
    let bb = tb::bilateral_state(&w.lib, &cur, &w.script("KpfBiState"), &st2, &tk.said(), w.payer(&w.b, &fb)).expect("built");
    let sb = ok(&w, "AS BUILT: KpfBiState takes B's close with one more payment to itself", &bb);
    let live = nth(&sb, 0, st2.clone(), 7_010);
    // Disputed at its end by A: KpfBiAnswerClose answers it RIGHT, and refuses WRONG.
    let fd = coin(&w.a, 201);
    let (bp, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.a), 0, w.payer(&w.a, &fd)).expect("a dispute");
    let q = nth(&ok(&w, "A disputes B's end", &bp), 0, q, 7_020);
    let fc = coin(&w.c, 202);
    let (ba, right) = tb::bilateral_answer_withdraw(&w.lib, &q, &on_b, &tk, &w.script("KpfBiAnswerClose"), xk(&w.c), w.payer(&w.c, &fc), None).expect("an answer");
    assert!(right, "AS BUILT: B's close holding the user's tickets is RIGHT");
    ok(&w, "point 0 answered RIGHT", &ba);
    let fc = coin(&w.c, 203);
    let (forced, _) = tb::bilateral_answer_withdraw(&w.lib, &q, &on_b, &tk, &w.script("KpfBiAnswerClose"), xk(&w.c), w.payer(&w.c, &fc), Some(false)).expect("built");
    assert!(!refused(&w, &forced).is_empty(), "WRONG of it is refused");
    // Undisputed, applied: B is paid its due, the user's 0.6 KAS and its bond.
    let fa = coin(&w.c, 204);
    let ab = tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.c, &fa)).expect("an apply");
    let sa = ok(&w, "B's close applied", &ab);
    assert!(paid_to(&sa, &xk(&w.b)) >= e.pay_b + surplus + st2.bond, "B is paid its due, the 0.6 KAS and its bond");
    // In numbers: the user lost 0.6 KAS of tickets; D burned 0.3 KAS; B gained 0.6 KAS. D and B one party: +0.3 KAS less
    // fees, for three rounds the user's loop renews at once, with no limit.
    println!("IR14-1: R {r} sompi; per round the user loses {FEE}, a stranger burns {}, the counterparty's own close takes {FEE}", stranger_cut(r));
}

/// AS BUILT, the defect (IR14-1): the counterparty's own late exit of the user's ticket. On 183 bytes its cut is credited to
/// the user's margin with no least (0.075 KAS of a bond of 0.4), the ticket's 0.2 stays in the position, and B's own
/// close later takes it: B +0.125 KAS a round, the user -0.125.
#[test]
fn ir14_1_the_counterpartys_own_late_exit_pays_it() {
    let w = world();
    let pos = pos_m(&w, &w.a, &w.b, 2 * SC, 2 * KAS, 6_000, 300);
    let note = ticket(&w, &pos.s, SIDE_A, STOP, FEE, 310);
    let (b, st, _, _) = exit183(&w, &pos, &note, SIDE_A, STOP_LINE, T0, &w.b, 311).expect("B's exit of A's ticket");
    let sg = ok(&w, "B executes A's ticket, late on purpose", &b);
    let live = nth(&sg, 0, st.clone(), (T0 + 300) as u64);
    let on = pos.s.bound_by(KIND_POSITION_CLOSE, SIDE_A, T0, &xk(&w.b));
    assert_eq!((on.a_cooldown, on.b_cooldown), (pos.s.a_cooldown, pos.s.next_time(T0).unwrap()), "B writes its own time, not A's");
    let fv = coin(&w.c, 312);
    let bv = tb::bilateral_void(&w.lib, &live, &on, &w.script("KpfStmtVoid"), xk(&w.b), w.payer(&w.c, &fv)).expect("B's own void");
    let sv = ok(&w, "B voids its own late exit", &bv);
    let back = paid_to(&sv, &xk(&w.b));
    let cut = (st.bond - ENDER_PAY) / 4;
    assert_eq!(cut, 7_500_000);
    assert_eq!(st.bond - back, cut, "B loses 0.075 KAS, credited to A's margin");
    let again_x = on.voided(&st, (T0 + 300) as u64);
    assert_eq!(again_x.a_margin, pos.s.a_margin + cut);
    let again = find(&w, &sv, &again_x.hash(), again_x.clone(), 7_000);
    let surplus = again.value as i64 - again.s.pot();
    assert_eq!(surplus, FEE, "AS BUILT: the ticket's 0.2 KAS stays in the position, beyond its margins");
    // B's own close at its next time takes it: one more entry to itself.
    let t0b = 9_200;
    let held = again.value as i64;
    let (st2, tk2, _) = again.s.leave(SIDE_B, &[P10], t0b, held).expect("B's own close");
    let mut list = st2.outs.list().to_vec();
    list.push(Out { key: true, to: xk(&w.b), value: surplus });
    let st3 = Statement { outs: Outs::of(&list).expect("entries"), ..st2 };
    assert!(again.s.bound(KIND_POSITION_CLOSE, SIDE_B, t0b).end_right(KIND_POSITION_CLOSE, &tk2, &xk(&w.b), &st3.outs, held));
    let fb = coin(&w.b, 313);
    let bb = tb::bilateral_state(&w.lib, &again, &w.script("KpfBiState"), &st3, &tk2.said(), w.payer(&w.b, &fb)).expect("built");
    ok(&w, "AS BUILT: B's close takes the ticket's 0.2 KAS", &bb);
    println!("IR14-1: the counterparty's late execution: it loses {cut} (to the user) and takes {FEE} by its own close: {} a round", FEE - cut);
}

// ---------------------------------------------------------------- IR14-2

/// AS BUILT, the defect (IR14-2): A's two orders landed at 7,001 and 7,002, matched with B's and with C's (landed before):
/// both positions are stamped 7,002 (the later landing, made even); their fixed parts are alike, so A's ticket of the
/// position against B is executed on the position against C.
#[test]
fn ir14_2_one_ticket_fits_two_positions_of_one_stamp() {
    let w = world();
    let t = w.tpl();
    let long = BilateralOrder { tpl: t.hash(), owner: xk(&w.a), direction: 1, left: 10 * SC, price: P10, margin: 10 * KAS, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0 };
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
        find(&w, &ok(&w, "a match", &bm), &m.position.hash(), m.position.clone(), 7_010)
    };
    let p1 = matched(&place(&long, &w.a, 400, 7_001), &place(&short_b, &w.b, 401, 6_900), 402);
    let p2 = matched(&place(&long, &w.a, 403, 7_002), &place(&short_c, &w.c, 404, 6_950), 405);
    assert_eq!((p1.s.a_cooldown, p2.s.a_cooldown), (7_002, 7_002), "AS BUILT: two landings, one stamp");
    assert_ne!(p1.s.b_key, p2.s.b_key, "two counterparties");
    assert_eq!(p1.s.fixed_hash(), p2.s.fixed_hash(), "the fixed part binds no key");
    let n1 = ticket(&w, &p1.s, SIDE_A, STOP, FEE, 410);
    assert!(n1.s.of_183(&p2.s), "AS BUILT: the ticket of the position against B fits the position against C");
    let (b, st, _, _) = exit183(&w, &p2, &n1, SIDE_A, STOP_LINE, 7_100, &w.f, 411).expect("a stranger executes it on the other position");
    ok(&w, "AS BUILT: P1's ticket executed on P2", &b);
    assert_eq!(st.position, p2.s.hash());
    // Both tickets stand on both positions: each executes either, and a ticket moved on one (`--replace` of P1's) leaves
    // the other (P2's, at the old levels) live on P1.
    let n2 = ticket(&w, &p2.s, SIDE_A, 930_000_000, FEE, 412);
    assert!(n2.s.of_183(&p1.s), "P2's ticket at 9.30 is live on P1 too");
}

// ---------------------------------------------------------------- IR12-3

/// IR12-3 closed at the engine: a stranger's stop stated at its line, 9.576 (half the tolerance below 9.60), with the
/// testnet's spread of 10 basis points. The lowest note members who signed `x` allow is `ceil(x B / (B + s))`. At x =
/// 9.59517116 (5.0 basis points below the level) that note, 9.58558558, answers the stop RIGHT; at x = 9.60 the lowest
/// note, 9.5904096, answers it WRONG, and a note a sompi lower is refused when written. So a stop that stands at its line
/// proves the quorum signed below the level, whoever answers first.
#[test]
fn ir14_3_half_the_tolerance_proves_the_crossing() {
    let w = world();
    let s = w.table.s.spread_bps;
    assert_eq!(s, 10, "the testnet's spread");
    let lowest = |x: i64| (x * 10_000 + 10_000 + s - 1) / (10_000 + s);
    for (k, (x, want)) in [(959_517_116i64, true), (STOP, false)].into_iter().enumerate() {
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
    let bg = eb::give_back_mark(&w.lib, &live, &on, &tkm, &w.script("KpfBiApplyWithdrawBehind"), xk(&w.c), w.payer(&w.c, &fg)).expect("given back");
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

// ---------------------------------------------------------------- storage mass, one copy

/// Measured: tickets a placement by their coins (a covenant output of v sompi weighs 4 x 10^12 / v grams); `replace` of
/// one note into one, the cheapest transaction through the offer script's copy; one placement.
#[test]
fn ir14_5_storage_mass_and_one_copy() {
    let w = world();
    let script = w.script("KpfOfferPlaceBilateral");
    let xs: Vec<OLive<Bilateral>> = (0..3).map(|i| pos_m(&w, &w.a, &w.b, (10 + i) * SC, 10 * KAS, 6_000, 700 + i as u32)).collect();
    let tickets = |v: u64| -> Vec<(BilateralOffer, u64)> { xs.iter().map(|p| (ExitNote { hu: exit::hu_183(&p.s, SIDE_A).unwrap(), key: xk(&w.a), side: SIDE_A, lo: STOP, hi: 0, after: 0, expiry: 0 }.offer(), v)).collect() };
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(720), daa: 6_000 };
    let f = coin(&w.a, 721);
    assert!(tb::bilateral_offer_place_many(&w.lib, &anchor, &script, &tickets(26_000_000), w.payer(&w.a, &f)).is_err(), "three of 0.26 KAS: beyond a block's storage mass");
    let b3 = tb::bilateral_offer_place_many(&w.lib, &anchor, &script, &tickets(27_000_000), w.payer(&w.a, &f)).expect("three of 0.27 KAS");
    let s3 = ok(&w, "three tickets of 0.27 KAS placed", &b3);
    println!("placeMany of three at 0.27 KAS: {} bytes, storage mass {}, fee {} sompi", s3.mass.size, s3.mass.storage, s3.fee);
    assert!(s3.mass.storage < 500_000);
    let b2 = tb::bilateral_offer_place_many(&w.lib, &anchor, &script, &tickets(FEE as u64)[..2], w.payer(&w.a, &f)).expect("two of 0.2 KAS");
    let s2 = ok(&w, "two tickets of 0.2 KAS placed", &b2);
    println!("placeMany of two at 0.2 KAS: {} bytes, storage mass {}, fee {} sompi", s2.mass.size, s2.mass.storage, s2.fee);
    // One ticket, then the cheapest spend of the copy: its own note replaced by itself, the low level a sompi lower.
    let one = ticket(&w, &xs[0].s, SIDE_A, STOP, FEE, 722);
    let old = OLive { s: one.s.offer(), value: one.value, id: one.id, op: one.op, daa: one.daa };
    let f = coin(&w.a, 723);
    let br = tb::bilateral_offer_replace(&w.lib, &[old], &[(BilateralOffer { base: STOP - 1, ..one.s.offer() }, one.value)], &script, w.payer(&w.a, &f)).expect("a spin");
    let sr = ok(&w, "one note replaced by one", &br);
    println!("replace of one note into one: {} bytes, compute {}, storage mass {}, fee {} sompi, and 200,000 sompi left in the copy", sr.mass.size, sr.mass.compute, sr.mass.storage, sr.fee);
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(724), daa: 6_000 };
    let f = coin(&w.a, 725);
    let bp = tb::bilateral_offer_place_as(&w.lib, &anchor, &script, &one.s.offer(), FEE as u64, w.payer(&w.a, &f)).expect("a placement");
    let sp = ok(&w, "one ticket placed", &bp);
    println!("place of one ticket: {} bytes, compute {}, storage mass {}, fee {} sompi; the offer script {} bytes", sp.mass.size, sp.mass.compute, sp.mass.storage, sp.fee, tb::code_of("KpfOfferPlaceBilateral").unwrap().len());
    assert_eq!(tb::code_of("KpfOfferPlaceBilateral").unwrap().len(), 8_241);
    // AS BUILT (IR14-5): a ticket of 0.2 KAS weighs 200,000 grams of storage, and is paid at the relay floor of its compute
    // and transient masses alone. The mempool ranks a transaction by its fee over the greatest of its normalized masses,
    // storage among them: a placement, a spin and a replace of tickets so rank at a thirteenth of the floor's rate.
    for (what, sg) in [("a placement", &sp), ("a spin", &sr), ("placeMany of two", &s2)] {
        let rate = sg.fee / sg.mass.compute.max(sg.mass.transient_normalized).max(sg.mass.storage);
        println!("{what}: {rate} sompi a gram by the mempool's measure (the floor: {MIN_FEE_RATE})");
        assert!(rate * 10 < MIN_FEE_RATE, "AS BUILT: {what} ranks below a tenth of the relay floor's rate");
    }
    assert!(sr.mass.storage > 200_000, "AS BUILT: a spin of a note of 0.2 KAS weighs as much as a placement (the funder's coin outweighs the note it spends)");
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
    EitherOrder { tpl: known(w.tpl().bytes()), owner: xk(owner), sid: r.map(|o| o.r.s.sid).unwrap_or(NONE), direction: way + TAKES_BEHIND, left: units, price: P10, margin: if r.is_some() { margin.max(BEHIND_LEAST) } else { margin }, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0 }
}

fn place_e(w: &W, o: &EitherOrder, n: u32) -> OLive<EitherOrder> {
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let who = w.who_of(&o.owner);
    let f = coin(who, n);
    let b = eb::place_behind(&w.lib, &anchor, &w.script("KpfOrderPlaceBehind"), o, &shown(&o.tpl), w.payer(who, &f)).expect("a placement");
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
    let note = ExitNote { hu: exit::hu_249(e, side).unwrap(), key: e.x.key_of(side).unwrap(), side, lo, hi: 0, after: 0, expiry: 0 };
    placed(w, note, fee, n)
}

/// IR12-1 and IR12-2 closed on the 249 form: a stranger's exit landed late is voided; the position comes back with its
/// own hash (no time written) holding the ticket's coins; the stranger's whole stake is counted and its cut burned; A's
/// own close passes at the next grid time.
#[test]
fn ir14_6_a_strangers_late_exit_on_249_holds_nothing() {
    let w = world();
    let (pos, rb) = p249(&w, 800);
    let e = &pos.s;
    let note = ticket249(&w, e, SIDE_A, STOP, FEE, 810);
    let script = w.script("KpfBiStateBehind");
    let shows = e.end_shows(KIND_POSITION_CLOSE, SIDE_A, &[STOP_LINE], T0, pos.value as i64).is_some();
    let f = coin(&w.f, 811);
    let (b, st, _, _) = eb::exit_behind(&w.lib, &pos, &note, &script, SIDE_A, &[STOP_LINE], T0, xk(&w.f), shows.then_some(&rb), w.payer(&w.f, &f)).expect("a stranger's exit on 249");
    let sg = ok(&w, "a stranger's exit on 249, late on purpose", &b);
    assert_eq!(st.position, e.hash(), "a stranger writes no time");
    let live = nth(&sg, 0, st.clone(), (T0 + 300) as u64);
    let fv = coin(&w.c, 812);
    let bv = thb::stated_void_shown(&w.lib, &live, &e.shown(), &w.script("KpfStmtVoid"), xk(&w.f), w.payer(&w.c, &fv)).expect("a void");
    let sv = ok(&w, "the late exit voided", &bv);
    let again = find(&w, &sv, &e.hash(), e.clone(), 7_000);
    assert_eq!(again.value, pos.value + FEE as u64, "the position again, exactly as it was, holding the ticket's coins");
    let back = paid_to(&sv, &xk(&w.f));
    assert_eq!(st.bond - back, stranger_cut(st.bond), "the stranger's whole stake counted, its cut burned");
    println!("249: a stranger's late exit costs it {} of a bond of {}", st.bond - back, st.bond);
    let fa = coin(&w.a, 813);
    let (bc, ..) = eb::end_behind_at(&w.lib, &again, &script, KIND_POSITION_CLOSE, SIDE_A, &[P10], T0 + 100, w.payer(&w.a, &fa)).expect("A's own close");
    ok(&w, "A's own close at the next grid time", &bc);
}
