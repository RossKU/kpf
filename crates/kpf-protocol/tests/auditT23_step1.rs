//! Review T23, part 2 (docs/ARCHITECTURE.md 15.22): `KpfResCallCloseOneLeg` beside `KpfResCallClose`, at the engine, for the
//! positions the existing test of round 54 does not make: a token leg alone, an option leg alone before and after its
//! day, a position whose count says what the legs shown do not. The reviewer's file; the world and the helpers are
//! `auditT7_second.rs`'s, copied.
#![allow(dead_code, unused_imports)]

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::cite;
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::*;
use kpf_protocol::cross::{XLeg, XTerms};
use kpf_protocol::oracle_build::{OBuilt, OLive, OSigned};
use kpf_protocol::reserve::{RowHead, Reserve, ReserveRow, NOTE_MIN, RESERVE_CARRIER};
use kpf_protocol::state::LONG;
use kpf_protocol::thin::{Position, Out, Outs, Pointed, Statement};
use kpf_protocol::thin_build::*;
use kpf_protocol::tx::{p2pk_spk, KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};
use std::cell::RefCell;
use kpf_protocol::reserve::Left;
use kpf_protocol::state::SHORT;
use kpf_protocol::backed::{CSaid, ALL, KIND_C_LEG_CLOSE};
use kpf_protocol::reserve::{Called, CALL_HOLD};
use kpf_protocol::backed::CallClose;
use kpf_protocol::backed::DIR_SPOT;

const KAS1: i64 = 100_000_000;
const T0: i64 = 6_500;
const P10: i64 = 1_000_000_000;

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u8) -> TransactionOutpoint {
    TransactionOutpoint { transaction_id: TransactionId::from_bytes([n; 32]), index: 0 }
}
fn fund(key: [u8; 32], n: u8) -> KeyUtxo {
    // (A coin that landed at the tests' time: an entry of that time, and what is done at will, show one.)
    KeyUtxo { outpoint: op(n), amount: 1_000 * KAS1 as u64, daa: T0 as u64, key }
}
fn accepted(b: &OBuilt, keys: &KeySet) -> bool {
    match b.sign(keys) {
        Ok(sg) => kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok(),
        Err(_) => false,
    }
}
fn signed(what: &str, b: &OBuilt, keys: &KeySet) -> OSigned {
    let sg = b.sign(keys).unwrap_or_else(|e| panic!("{what}: {e}"));
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    assert!(v.is_ok(), "{what}: {:?}", v.errors());
    for k in 0..b.tx.outputs.len() {
        if Some(k) == b.change || b.output_labels[k] == "filler" {
            continue;
        }
        let mut t = b.clone();
        t.tx.outputs[k].value -= 1;
        assert!(!accepted(&t, keys), "{what}: a sompi less at output {k} ({}) is accepted", b.output_labels[k]);
    }
    println!("{what}: {} bytes, fee {} sompi", sg.mass.size, sg.fee);
    sg
}
fn nth<T>(sg: &OSigned, i: usize, s: T, daa: u64) -> OLive<T> {
    let o = &sg.tx.outputs[i];
    OLive { s, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: i as u32 }, daa }
}

struct World {
    c: Keypair,
    w: Keypair,
    f: Keypair,
    members: [Keypair; 3],
    keys: KeySet,
    rid: Hash,
    markets: Vec<CMarket>,
    table: OLive<EpochTable>,
    lib: [u8; 32],
    scripts: Vec<LibScript>,
    chain: RefCell<Vec<(Hash, Hash)>>,
}

impl World {
    fn script(&self, name: &str) -> LibScript {
        self.scripts.iter().find(|s| s.s == name).cloned().unwrap_or_else(|| panic!("{name}"))
    }
    fn payer<'a>(&self, who: &Keypair, funds: &'a [KeyUtxo]) -> Payer<'a> {
        Payer { funds, change_to: xk(who), rate: MIN_FEE_RATE }
    }
    fn terms(&self) -> XTerms {
        let p = &self.markets[0].p;
        XTerms { term: p.term, mmr_bps: p.mmr_bps, g_bps: p.g_bps, liq_fee_bps: p.liq_fee_bps, keeper_fee_min: p.keeper_fee_min, carrier: p.carrier, idle_daa: p.idle_daa, grace_daa: p.grace_daa, late_daa: p.late_daa, quiet_daa: p.quiet_daa }
    }
    fn head(&self, i: usize) -> RowHead {
        let m = &self.markets[i];
        RowHead { key: kpf_protocol::ledger::Key::futures(m.id()), scale: m.p.scale, price_max: m.p.price_max }
    }
    /// The clearing party's reserve: 100 KAS; in market 0 it is 60 units short over 140 of legs, in market 1 it is
    /// 10 long over 30, every leg entered at 10 (what its legs were entered at: 500 KAS short); two rows are empty.
    fn reserve(&self) -> OLive<Reserve> {
        let scale = self.markets[0].p.scale;
        let rows = [ReserveRow::of(self.head(0), -60 * scale, 140 * scale), ReserveRow::of(self.head(1), 10 * scale, 30 * scale), ReserveRow::EMPTY, ReserveRow::EMPTY];
        let s = Reserve { t: self.terms(), rows: rows.into(), owner: xk(&self.c), held: 100 * KAS1, cooldown: 0, dispute_period: 600, bond_bps: 1_000, sid: [0x5d; 32], basis: -500 * KAS1, called: 0, owed: 0, claims: Default::default(), root: Reserve::root_opened(), dgross: 0 };
        OLive { s, value: (s.held + RESERVE_CARRIER) as u64, id: Some(Hash::from_bytes([0x73; 32])), op: op(12), daa: 6_100 }
    }
    fn cited(&self, i: usize, price: i64) -> Cited {
        let market = self.markets[i].id();
        let signed_prices: Vec<SignedPrice> = self.members.iter().map(|k| sign_price(k, &self.rid.as_bytes(), &market, T0, price)).collect();
        let att = Attestation::collect(&self.table.s, &self.rid.as_bytes(), &market, T0, &signed_prices).expect("a quorum");
        let funds = vec![fund(xk(&self.f), 90)];
        let (b, note) = price_write(&self.lib, &self.script("KpfPriceWrite"), (&self.table, &att), xk(&self.f), self.payer(&self.f, &funds)).unwrap();
        let s = b.sign(&self.keys).expect("the note's transaction");
        let h = |k: u64| Hash::from_bytes(blake2b(&[&s.tx.id().as_bytes()[..], &k.to_le_bytes()].concat()));
        let lane: Vec<(Hash, u16, u32)> = (0..5).map(|k| (if k == 3 { s.tx.id() } else { h(k) }, 1u16, k as u32 + 1)).collect();
        let (_, activity_path) = cite::merkle(&cite::activity_leaves(&lane), 3);
        let wit = cite::Witness { block: h(100), merge_idx: 4, activity_path, lane_key: cite::native_lane_key(), parent_ref: h(101), context: cite::context(1_700_000_000_000, 6_600, 6_500), blue_score: 6_500, lanes_path: vec![(h(102), false), (h(103), true)], inactivity_shortcut: h(104), payload_and_ctx: h(105), parent_commitment: h(106) };
        self.chain.borrow_mut().push((wit.block, wit.commitment(&s.tx.id(), 1)));
        kpf_protocol::verify::set_chain_view(self.chain.borrow().clone());
        Cited::of(&s.tx, &self.lib, note, wit).unwrap()
    }
    /// The withdraw `st` stated on the reserve (its bytes `said`), landed at 6,510.
    #[allow(dead_code)]
    fn stated(&self, reserve: &OLive<Reserve>, st: &Statement, said: &[u8]) -> OLive<Statement> {
        let who = if st.stater_key == xk(&self.c) { &self.c } else { &self.w };
        let f = [fund(xk(who), 30)];
        let s = &reserve.s;
        let b = state_raw(&self.lib, reserve, &s.fixed_hash(), &s.moving(), st, said, s.form(), &self.script("KpfStmtState"), self.payer(who, &f)).unwrap();
        let sg = b.sign(&self.keys).expect("stated");
        assert!(kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok(), "the withdrawal is stated");
        nth(&sg, 0, *st, 6_510)
    }
    fn pointed(&self, st: &OLive<Statement>, point: i64) -> OLive<Pointed> {
        let f = [fund(xk(&self.w), 31)];
        let (b, q) = point_dispute(&self.lib, st, &self.script("KpfStmtDisputePoint"), xk(&self.w), point, self.payer(&self.w, &f)).unwrap();
        let s = b.sign(&self.keys).expect("pointed");
        assert!(kpf_protocol::verify::verify(&s.tx, &s.entries).is_ok());
        nth(&s, 0, q, 6_520)
    }
}

fn world() -> World {
    let (c, w, f) = (kp(2), kp(3), kp(9));
    let members = [kp(101), kp(102), kp(103)];
    let mut keys = KeySet::new();
    for k in [&c, &w, &f] {
        keys.add_keypair(*k);
    }
    let rid = Hash::from_bytes([0x52; 32]);
    let rp = CommitteeParams::testnet();
    // (In the order of their keys: the rows a test puts at the places 0, 1, 2 are the first rows of a trace. Docs 17.8d.)
    let mut markets: Vec<CMarket> = (0..4u8).map(|i| CMarket::testnet(rid.as_bytes(), [0xc0 + i; 32])).collect();
    markets.sort_by_key(|m| kpf_protocol::ledger::Key::futures(m.id()).numbers());
    let mut table = EMPTY_TABLE;
    for (i, wt) in [30i64, 22, 15].iter().enumerate() {
        table[i] = Member { key: xk(&members[i]), weight: wt * KAS1 };
    }
    let table = OLive { s: EpochTable { members: table, total: 67 * KAS1, from: 6_000, until: 9_000, quorum_bps: rp.quorum_bps, spread_bps: rp.spread_bps, pay: [0; 32] }, value: KAS1 as u64, id: Some(rid), op: op(20), daa: 6_000 };
    let funds = if cfg!(feature = "legacy") { vec![fund(xk(&f), 200), fund(xk(&f), 251)] } else { vec![fund(xk(&f), 200)] };
    let (g, lib) = lib_genesis(1, 10 * KAS1 as u64, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).unwrap();
    let gs = g.sign(&keys).expect("genesis");
    World { c, w, f, members, keys, rid, markets, table, lib, scripts: lib_scripts(&gs.tx, 6_000), chain: RefCell::new(vec![]) }
}

fn fleg(w: &World, i: usize, units: i64, dir: i64, entry: i64) -> XLeg {
    let m = &w.markets[i];
    XLeg { market: m.id(), committee: m.committee_id, scale: m.p.scale, price_max: m.p.price_max, size: units * m.p.scale, dir, entry }
}

/// A reserve of 100 KAS with no leg, to book legs in by hand (the statement of an entry does it: stage 4).
fn bare(w: &World) -> OLive<Reserve> {
    let x = w.reserve();
    OLive { s: Reserve { rows: [ReserveRow::EMPTY; 4].into(), basis: 0, ..x.s }, ..x }
}

fn entered(legs: &[XLeg], t: i64) -> Vec<XLeg> {
    legs.iter().map(|l| if l.dir == kpf_protocol::backed::DIR_SPOT { *l } else { kpf_protocol::backed::leg_entered(l, t) }).collect()
}

fn cov(w: &World, reserve: &OLive<Reserve>, legs: &[XLeg], coins: i64) -> OLive<Position> {
    let s = Position { t: w.terms(), legs: legs.to_vec(), a_key: xk(&w.w), b_key: xk(&w.c), a_margin: coins, b_margin: 0, cooldown: 0, dispute_period: 600, bond_bps: 1_000, a_counter_margin: legs.len() as i64, b_counter_margin: 0, reserve: Some(reserve.s.sid) };
    OLive { s, value: coins as u64, id: reserve.id, op: op(80), daa: 6_100 }
}

/// The statement `st` stated on the position as it is given (what the script of a statement takes, it takes).
fn pos_stated(w: &World, pos: &OLive<Position>, st: &Statement, said: &[u8]) -> OLive<Statement> {
    let who = if st.stater_key == xk(&w.c) { &w.c } else if st.stater_key == xk(&w.f) { &w.f } else { &w.w };
    let f = [fund(xk(who), 34)];
    let b = position_state(&w.lib, pos, &w.script("KpfStmtState"), st, said, w.payer(who, &f)).unwrap();
    let sg = b.sign(&w.keys).expect("stated");
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    assert!(v.is_ok(), "the statement is stated: {:?}", v.errors());
    nth(&sg, 0, *st, 6_510)
}


/// A statement of the rule's on a reserve-backed position, stated (with `backed_state`), and applied after its dispute period.
#[allow(clippy::too_many_arguments)]
fn c_applied(w: &World, what: &str, pos: &OLive<Position>, kind: i64, amount: i64, skip: i64, a: &[i64], stater_key: &Keypair) -> (OLive<Statement>, CSaid, kpf_protocol::backed::COutcome, OSigned) {
    let f = [fund(xk(stater_key), 33)];
    let (b, st, s, o) = backed_state(&w.lib, pos, &w.script("KpfStmtState"), kind, amount, skip, a, T0, xk(stater_key), w.payer(stater_key, &f)).unwrap();
    let sg = signed(&format!("{what}: stated"), &b, &w.keys);
    assert_eq!(pos.s.c_wrong_point(kind, &s, &st.stater_key, &st.outs, pos.value as i64, T0, a), None, "{what}");
    let live = nth(&sg, 0, st, 6_510);
    let b = stated_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(stater_key, &f)).unwrap();
    let sg2 = signed(&format!("{what}: applied"), &b, &w.keys);
    (live, s, o, sg2)
}

fn out_of<'a>(sg: &'a OSigned, spk: &kaspa_consensus_core::tx::ScriptPublicKey) -> (usize, u64) {
    let k = sg.tx.outputs.iter().position(|o| &o.script_public_key == spk).expect("the output");
    (k, sg.tx.outputs[k].value)
}

/// Whether the transaction pays exactly `value` to the key (the payer's change goes to a key too).
fn pays(sg: &OSigned, key: &[u8; 32], value: i64) -> bool {
    sg.tx.outputs.iter().any(|o| o.script_public_key == p2pk_spk(key) && o.value == value as u64)
}

/// What the id of the reserve of these tests is the hash of beside its committee, its terms and its periods.
const SEED: [u8; 32] = [0x5e; 32];

/// A reserve of 100 KAS with no leg, whose id is what an entry holds it to: the hash of a seed, of the committee of
/// the markets, and of the terms and periods of the positions under it.
fn seeded(w: &World) -> OLive<Reserve> {
    let x = bare(w);
    let sid = kpf_protocol::reserve::reserve_sid(&SEED, &w.markets[0].committee_id, &x.s.terms(), &x.s.moving()[93..120]);
    OLive { s: Reserve { sid, ..x.s }, ..x }
}


/// The reserve called and its call, as objects (what the settlement of a call writes: the tests above).
fn called_objs(reserve: &OLive<Reserve>, prices: [i64; 4], daa: u64) -> (OLive<Reserve>, OLive<Called>) {
    let fee = reserve.s.t.keeper_fee_min.min(reserve.s.held);
    let (next, call) = reserve.s.called_at(&prices, T0, fee);
    (OLive { s: next, value: reserve.value - fee as u64 - CALL_HOLD as u64, id: reserve.id, op: op(90), daa }, OLive { s: call, value: CALL_HOLD as u64, id: reserve.id, op: op(91), daa })
}

/// A token leg: `units` of a token priced by market `i`, held by the vault `[0x99; 32]`, at a discount of 20 %.
fn tleg(w: &World, i: usize, units: i64) -> XLeg {
    let m = &w.markets[i];
    XLeg { market: m.id(), committee: [0x99; 32], scale: m.p.scale, price_max: m.p.price_max, size: units * m.p.scale, dir: DIR_SPOT, entry: 2_000 }
}

// ================================================================================================================
// Review T3: the reviewer's own helpers.

use kpf_protocol::backed::{leg_entered, leg_more, leg_time};
use kpf_protocol::oracle_build::OPlan;
use kpf_protocol::tx::Arg;
use silverscript_abi::ArtifactValue;

/// T of docs 17.9 with the terms of these tests: twice a max delay (100) and a dispute period (50): 300.
fn t_young(w: &World) -> i64 {
    2 * (w.terms().late_daa + 600)
}

/// The reserve called at the time `time` at `prices`, and its call, as objects (what the settlement of a call writes).
fn called_at(reserve: &OLive<Reserve>, prices: [i64; 4], time: i64, daa: u64) -> (OLive<Reserve>, OLive<Called>) {
    let fee = reserve.s.t.keeper_fee_min.min(reserve.s.held);
    let (next, call) = reserve.s.called_at(&prices, time, fee);
    (OLive { s: next, value: reserve.value - fee as u64 - CALL_HOLD as u64, id: reserve.id, op: op(90), daa }, OLive { s: call, value: CALL_HOLD as u64, id: reserve.id, op: op(91), daa })
}

/// A built transaction with its input `i` landed at `node daa` (what `OpTxInputDaaScore` reads of it).
fn landed(b: &OBuilt, i: usize, daa: u64) -> OBuilt {
    let mut t = b.clone();
    t.entries[i].block_daa_score = daa;
    t
}

/// The arguments of the contract input `i` (input 1 is the script's copy in every transaction of these tests).
fn args_of(b: &mut OBuilt, i: usize) -> &mut Vec<Arg> {
    let OPlan::Contract { args, .. } = &mut b.plans[i] else { panic!("input {i} is not a contract input") };
    args
}
fn with_arg(b: &OBuilt, i: usize, a: Arg) -> OBuilt {
    let mut t = b.clone();
    args_of(&mut t, 1)[i] = a;
    t
}
fn bytes_arg(b: &[u8]) -> Arg {
    Arg::V(ArtifactValue::Bytes(b.to_vec()))
}
/// Input `i` of a built transaction made the object whose state hashes to `h`.
fn object_made(b: &mut OBuilt, lib: &[u8; 32], i: usize, h: &[u8; 32]) {
    b.entries[i].script_public_key = hash_spk(lib, h);
    let OPlan::Contract { redeem, .. } = &mut b.plans[i] else { panic!("input {i} is not an object") };
    *redeem = kpf_protocol::thin_artifacts::kit().object(lib, h);
}

/// A position of the reserve's holder's own (both keys the owner's), as an output stands on the chain.
fn own_pos(w: &World, reserve: &OLive<Reserve>, legs: &[XLeg], coins: i64, n: u8) -> OLive<Position> {
    let x = cov(w, reserve, legs, coins);
    OLive { s: Position { a_key: xk(&w.c), ..x.s.clone() }, op: op(n), ..x }
}

// ================================================================================================================
// Review T23, part 2.

fn int_arg(v: i64) -> Arg {
    Arg::V(ArtifactValue::Int(v))
}

fn step_scripts(w: &World) -> (LibScript, LibScript) {
    (w.script("KpfResCallClose"), w.script("KpfResCallCloseOneLeg"))
}

/// A reserve called at `T0` whose call lists market 0 at the price `p`, with a futures row of market 0 booked.
fn called_world(w: &World, p: i64) -> (OLive<Reserve>, OLive<Called>) {
    let base = seeded(w);
    let held = Reserve { held: 400 * KAS1, ..base.s.booked(&fleg(w, 0, 100, LONG, P10)).unwrap() };
    let reserve = OLive { s: held, value: (held.held + RESERVE_CARRIER) as u64, ..base };
    called_objs(&reserve, [p, 0, 0, 0], 6_600)
}

/// The outputs of a signed step that two scripts must write alike: the call again (0), the note (2), the payments.
fn alike(a: &OSigned, b: &OSigned, what: &str, funder: &[u8; 32]) {
    assert_eq!(a.tx.outputs.len(), b.tx.outputs.len(), "{what}: as many outputs");
    for k in 0..a.tx.outputs.len() {
        // (The copy of the script, and the funder's change, which is the fee less: each script its own.)
        if k == 1 || a.tx.outputs[k].script_public_key == p2pk_spk(funder) {
            continue;
        }
        assert_eq!((a.tx.outputs[k].value, &a.tx.outputs[k].script_public_key), (b.tx.outputs[k].value, &b.tx.outputs[k].script_public_key), "{what}: output {k}");
    }
}

/// Both scripts on the same step of the same position: (the step taken by `KpfResCallClose`, by `KpfResCallCloseOneLeg`).
fn both(w: &World, pos: &OLive<Position>, position: &Position, call: &OLive<Called>, step: &CallClose) -> (Option<OSigned>, Option<OSigned>) {
    let ff = [fund(xk(&w.f), 36)];
    let (six, one) = step_scripts(w);
    let run = |s: &LibScript| -> Option<OSigned> {
        let b = call_close_as(&w.lib, pos, position, None, call, step, s, w.payer(&w.f, &ff)).ok()?;
        let sg = b.sign(&w.keys).ok()?;
        kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok().then_some(sg)
    };
    (run(&six), run(&one))
}

/// A step of the position `account` under `call`, by the model.
fn step_of(position: &Position, call: &OLive<Called>, v: i64) -> Option<CallClose> {
    position.call_close_at(&call.s, v, None, 6_100)
}

/// P2-a. A position of one futures leg: the control. Both scripts take the same step, in the same outputs, old leg
/// and young leg, a loss and a gain, coins at the edge of a note's least; and every position of one leg of the four
/// ways of an option (3 to 6) before its day: the same. A leg of a day at or before the call's time stays (as a
/// token leg does): the model has no step of it.
#[test]
fn t23_p2a_a_position_of_one_leg_is_liquidated_alike_by_both_scripts_whatever_the_leg() {
    let w = world();
    let (_, call) = called_world(&w, P10 * 12 / 10);
    let reserve = seeded(&w);
    let mut cases = 0;
    let mut check = |what: &str, leg: XLeg, coins: i64, expect_step: bool| {
        let pos = cov(&w, &reserve, &[leg], coins);
        let step = step_of(&pos.s, &call, pos.value as i64);
        assert_eq!(step.is_some(), expect_step, "{what}: the model's step");
        let Some(step) = step else { return };
        let (six, one) = both(&w, &pos, &pos.s, &call, &step);
        let (six, one) = (six.unwrap_or_else(|| panic!("{what}: KpfResCallClose refuses")), one.unwrap_or_else(|| panic!("{what}: KpfResCallCloseOneLeg refuses")));
        alike(&six, &one, what, &xk(&w.f));
        cases += 1;
    };
    for (what, dir, time) in [("a futures long, old", LONG, 0), ("a futures long, young", LONG, T0 - 100), ("a futures short, old", SHORT, 0), ("a futures short, young", SHORT, T0 - 100)] {
        for coins in [NOTE_MIN, 25_000_000, KAS1, 20 * KAS1] {
            check(what, leg_entered(&fleg(&w, 0, 10, dir, P10), time), coins, true);
        }
    }
    // An option leg of each way: of a day after the call's time (it leaves at the call's price), or at or before it.
    let strike = P10 * 11 / 10;
    for way in 3..=6i64 {
        for (day, expect) in [(T0 + 1, true), (T0 + 300, true), (T0, false), (T0 - 1, false)] {
            for time in [1_000, T0 - 100] {
                let l = XLeg { dir: way, committee: leg_more(time, day, strike, KAS1 / 4), ..fleg(&w, 0, 10, LONG, P10) };
                check(&format!("an option leg of way {way}, day {day}, entered {time}"), l, 20 * KAS1, expect);
            }
        }
    }
    println!("T23 P2a: {cases} positions of one leg liquidated alike by KpfResCallClose and KpfResCallCloseOneLeg (the call, the note and every payment the same)");
    assert!(cases >= 30, "{cases}");
}

/// P2-b. What neither script takes, at the engine, as the existing test does not make it: a token leg alone, and
/// an option leg alone whose day is at the call's time (both stay: a position with no leg that leaves is liquidated by
/// nothing); a position whose count says two and whose chain has one leg shown, or none, or seven; the count one
/// and two legs shown; a position of a futures leg and a token leg (two legs: `KpfResCallClose` takes it, `KpfResCallCloseOneLeg`
/// does not).
#[test]
fn t23_p2b_what_neither_takes_and_what_only_the_script_of_six_takes() {
    let w = world();
    let (_, call) = called_world(&w, P10 * 12 / 10);
    let reserve = seeded(&w);
    let fut = leg_entered(&fleg(&w, 0, 10, LONG, P10), 0);
    let tok = tleg(&w, 0, 10);
    let strike = P10 * 11 / 10;
    let ended_call = XLeg { dir: 3, committee: leg_more(1_000, T0, strike, KAS1 / 4), ..fleg(&w, 0, 10, LONG, P10) };
    let ff = [fund(xk(&w.f), 36)];
    // A step to hand to the builder where the model has none: the control's, with the position's own legs.
    let control = cov(&w, &reserve, &[fut], 20 * KAS1);
    let step0 = step_of(&control.s, &call, control.value as i64).expect("the control's step");

    // (1) A token leg alone, and an option leg of an ended day alone.
    for (what, leg) in [("a token leg alone", tok), ("an option leg of a day at the call's time, alone", ended_call)] {
        let pos = cov(&w, &reserve, &[leg], 20 * KAS1);
        assert!(step_of(&pos.s, &call, pos.value as i64).is_none(), "{what}: the model has no step");
        let forged = CallClose { note: Left { legs: vec![leg], ..step0.note.clone() }, ..step0.clone() };
        let (six, one) = both(&w, &pos, &pos.s, &call, &forged);
        assert!(six.is_none() && one.is_none(), "{what}: refused by both ({} {})", six.is_some(), one.is_some());
    }

    // (2) The count says what the chain shown does not.
    for (what, a_min_counter, legs) in [("the count says 2, one leg shown", 2, vec![fut]), ("the count says 0, one leg shown", 0, vec![fut]), ("the count says 1, two legs shown", 1, vec![fut, leg_entered(&fleg(&w, 1, 3, SHORT, P10), 0)]), ("the count says 7, one leg shown", 7, vec![fut])] {
        let real = cov(&w, &reserve, &legs, 20 * KAS1);
        let lied = OLive { s: Position { a_counter_margin: a_min_counter, ..real.s.clone() }, ..real.clone() };
        let (six, one) = both(&w, &lied, &lied.s, &call, &step0);
        assert!(six.is_none() && one.is_none(), "{what}: refused by both ({} {})", six.is_some(), one.is_some());
    }

    // (3) Two legs, a futures leg and a token leg: liquidated by the script of six; refused by the script of one (the
    // count), and the builder writes no such step by the script of one.
    let two = cov(&w, &reserve, &[fut, tok], 20 * KAS1);
    let step2 = step_of(&two.s, &call, two.value as i64).expect("a step of a futures leg and a token leg");
    assert!(step2.after.is_some());
    let (six, one) = both(&w, &two, &two.s, &call, &step2);
    assert!(six.is_some() && one.is_none(), "a futures leg and a token leg: six takes it ({}), one refuses it ({})", six.is_some(), one.is_none());
    assert!(call_close(&w.lib, &two, &two.s, None, &call, &w.script("KpfResCallCloseOneLeg"), w.payer(&w.f, &ff)).is_err(), "the builder writes no step of two legs by the script of one");
    // And the other way: the position of one leg by the builder with the script of one: taken (the control).
    assert!(call_close(&w.lib, &control, &control.s, None, &call, &w.script("KpfResCallCloseOneLeg"), w.payer(&w.f, &ff)).is_ok());
}

/// P2-c. A step of the control position with one thing changed is refused, and by both scripts alike: the rows
/// named another way, the call's time, the form, the user's payment a sompi less, the note a sompi less, a second
/// leg's bytes added to the legs shown.
#[test]
fn t23_p2c_the_same_changes_are_refused_by_both() {
    let w = world();
    let (_, call) = called_world(&w, P10 * 12 / 10);
    let reserve = seeded(&w);
    let pos = cov(&w, &reserve, &[leg_entered(&fleg(&w, 0, 10, LONG, P10), 0)], 20 * KAS1);
    let step = step_of(&pos.s, &call, pos.value as i64).unwrap();
    let ff = [fund(xk(&w.f), 36)];
    let (six, one) = step_scripts(&w);
    let mut agreed = 0;
    for (name, script) in [("KpfResCallClose", &six), ("KpfResCallCloseOneLeg", &one)] {
        let b = call_close_as(&w.lib, &pos, &pos.s, None, &call, &step, script, w.payer(&w.f, &ff)).unwrap();
        assert!(accepted(&b, &w.keys), "{name}: the control");
        // (Arguments of step: 4 the legs, 5 the rows, 6 the moving part, 7 the call's time, 8 its body, 9 the form.)
        let mut results = vec![];
        for change in 0..8 {
            let mut t = b.clone();
            match change {
                0 => args_of(&mut t, 1)[5] = bytes_arg(&[1u8, 0, 0, 0, 0, 0, 0, 0]),
                1 => args_of(&mut t, 1)[5] = bytes_arg(&[0u8; 16]),
                2 => args_of(&mut t, 1)[7] = int_arg(T0 + 1),
                3 => args_of(&mut t, 1)[9] = int_arg(1),
                4 => args_of(&mut t, 1)[9] = int_arg(3),
                5 => {
                    let k = t.tx.outputs.len() - 1;
                    t.tx.outputs[k].value -= 1;
                }
                6 => {
                    t.tx.outputs[2].value -= 1;
                }
                _ => {
                    let mut l = args_of(&mut t, 1)[4].clone();
                    if let Arg::V(ArtifactValue::Bytes(x)) = &mut l {
                        x.extend_from_slice(&[0u8; 111]);
                    }
                    args_of(&mut t, 1)[4] = l;
                }
            }
            results.push(accepted(&t, &w.keys));
        }
        assert!(results.iter().all(|r| !*r), "{name}: a change is taken: {results:?}");
        agreed += results.len();
    }
    println!("T23 P2c: {agreed} changed transactions refused, the same by both scripts");
}
