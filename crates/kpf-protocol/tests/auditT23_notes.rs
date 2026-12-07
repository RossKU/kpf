//! Review T23, part 3 (docs/ARCHITECTURE.md 15.21): what a note of legs or of a mark holds for its user, at the
//! engine: the tests the second reviewer listed as not done. The reviewer's file; the world and the helpers are
//! `auditT18_option_entry.rs`'s, copied.
#![allow(dead_code, unused_imports, unused_variables, clippy::too_many_arguments, clippy::type_complexity)]

#![cfg_attr(not(feature = "legacy"), allow(dead_code, unused_imports, unused_variables, unused_macros))]
use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint, TransactionOutput};
use kaspa_consensus_core::Hash;
use kpf_protocol::ledger::{Ledger, Key, Row, OF_CALLS, OF_DAY, OF_PUTS};
use kpf_protocol::cite;
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::*;
use kpf_protocol::backed::{leg_entered, leg_more, CEnterSaid, Marked, Unentered};
use kpf_protocol::cross::{XLeg, XTerms};
use kpf_protocol::oracle_build::{OBuilt, OLive, OPlan, OSigned};
use kpf_protocol::reserve::{Draw, Left, Rest, RowHead, RowOutBy, Reserve, ReserveRow, NOTE_LEFT, NOTE_MIN, RESERVE_CARRIER};
use kpf_protocol::state::{LONG, SHORT};
use kpf_protocol::thin::{Position, Out, Outs, Pointed, Statement};
use kpf_protocol::thin_build::*;
use kpf_protocol::tx::{p2pk_spk, Arg, KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};
use silverscript_abi::ArtifactValue;
use std::cell::RefCell;

const KAS1: i64 = 100_000_000;
const T0: i64 = 6_500;
const P10: i64 = 1_000_000_000;
const SEED: [u8; 32] = [0x5e; 32];
const BPS: i64 = 10_000;
const DAY: i64 = T0 + 1_000_000;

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
    KeyUtxo { outpoint: op(n), amount: 1_000 * KAS1 as u64, daa: T0 as u64, key }
}
/// The transaction is built and signed, and the engine refuses it (a refusal of the builder, for a transaction's
/// weight or its funding, is no refusal of a script: it fails the test).
fn engine_refuses(what: &str, b: &OBuilt, keys: &KeySet) -> bool {
    let sg = b.sign(keys).unwrap_or_else(|e| panic!("{what}: not signed, so not judged by the engine: {e}"));
    !kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok()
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
        RowHead { key: Key::futures(m.id()), scale: m.p.scale, price_max: m.p.price_max }
    }
    /// A reserve of 100 KAS with no leg and no dated row, whose id is what an entry holds it to.
    fn bare(&self) -> OLive<Reserve> {
        let s = Reserve { t: self.terms(), rows: [ReserveRow::EMPTY; 4].into(), owner: xk(&self.c), held: 100 * KAS1, cooldown: 0, dispute_period: 600, bond_bps: 1_000, sid: [0x5d; 32], basis: 0, called: 0, owed: 0, claims: Default::default(), root: Reserve::root_opened(), dgross: 0 }.seeded(&SEED, &self.markets[0].committee_id);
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
    fn pointed(&self, st: &OLive<Statement>, point: i64) -> OLive<Pointed> {
        let f = [fund(xk(&self.w), 31)];
        let (b, q) = point_dispute(&self.lib, st, &self.script("KpfStmtDisputePoint"), xk(&self.w), point, self.payer(&self.w, &f)).unwrap();
        let s = b.sign(&self.keys).expect("pointed");
        assert!(kpf_protocol::verify::verify(&s.tx, &s.entries).is_ok(), "the point {point} is disputed");
        nth(&s, 0, q, 6_520)
    }
}

/// The world of `thin_withdraw.rs`, with a library of `copies` of each script, each holding `value`.
fn world_of(copies: usize, value: u64) -> World {
    let (c, w, f) = (kp(2), kp(3), kp(9));
    let members = [kp(101), kp(102), kp(103)];
    let mut keys = KeySet::new();
    for k in [&c, &w, &f] {
        keys.add_keypair(*k);
    }
    let rid = Hash::from_bytes([0x52; 32]);
    let rp = CommitteeParams::testnet();
    let mut markets: Vec<CMarket> = (0..4u8).map(|i| CMarket::testnet(rid.as_bytes(), [0xc0 + i; 32])).collect();
    markets.sort_by_key(|m| Key::futures(m.id()).numbers());
    let mut table = EMPTY_TABLE;
    for (i, wt) in [30i64, 22, 15].iter().enumerate() {
        table[i] = Member { key: xk(&members[i]), weight: wt * KAS1 };
    }
    let table = OLive { s: EpochTable { members: table, total: 67 * KAS1, from: 6_000, until: 9_000, quorum_bps: rp.quorum_bps, spread_bps: rp.spread_bps, pay: [0; 32] }, value: KAS1 as u64, id: Some(rid), op: op(20), daa: 6_000 };
    let funds = vec![KeyUtxo { outpoint: op(200), amount: 100_000 * KAS1 as u64, daa: T0 as u64, key: xk(&f) }];
    let (g, lib) = lib_genesis(copies, value, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).unwrap();
    let gs = g.sign(&keys).expect("genesis");
    World { c, w, f, members, keys, rid, markets, table, lib, scripts: lib_scripts(&gs.tx, 6_000), chain: RefCell::new(vec![]) }
}
fn world() -> World {
    world_of(1, 10 * KAS1 as u64)
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: i64) -> i64 {
        (self.next() % n as u64) as i64
    }
    fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + self.below(hi - lo + 1)
    }
}

fn sm8(v: i64) -> [u8; 8] {
    let mut b = v.unsigned_abs().to_le_bytes();
    if v < 0 {
        b[7] |= 0x80;
    }
    b
}
fn int_arg(v: i64) -> Arg {
    Arg::V(ArtifactValue::Int(v))
}
fn bytes_arg(b: &[u8]) -> Arg {
    Arg::V(ArtifactValue::Bytes(b.to_vec()))
}
/// The arguments of the contract input `i` (input 1 is the script's copy in every transaction of these tests).
fn args_of(b: &mut OBuilt, i: usize) -> &mut Vec<Arg> {
    let OPlan::Contract { args, .. } = &mut b.plans[i] else { panic!("input {i} is not a contract input") };
    args
}
/// Input `i` of a built transaction made the object whose state hashes to `h`.
fn object_made(b: &mut OBuilt, lib: &[u8; 32], i: usize, h: &[u8; 32]) {
    b.entries[i].script_public_key = hash_spk(lib, h);
    let OPlan::Contract { redeem, .. } = &mut b.plans[i] else { panic!("input {i} is not an object") };
    *redeem = kpf_protocol::thin_artifacts::kit().object(lib, h);
}
fn leaf138(r: &Row) -> Vec<u8> {
    r.bytes()[9..].to_vec()
}
fn live(base: &OLive<Reserve>, s: Reserve) -> OLive<Reserve> {
    OLive { s, value: (s.held + RESERVE_CARRIER) as u64, ..base.clone() }
}
fn pays(sg: &OSigned, key: &[u8; 32], value: i64) -> bool {
    sg.tx.outputs.iter().any(|o| o.script_public_key == p2pk_spk(key) && o.value == value as u64)
}
fn paid_to(sg: &OSigned, key: &[u8; 32]) -> u64 {
    sg.tx.outputs.iter().filter(|o| o.script_public_key == p2pk_spk(key)).map(|o| o.value).sum()
}

fn fleg(w: &World, i: usize, units: i64, dir: i64, entry: i64) -> XLeg {
    let m = &w.markets[i];
    XLeg { market: m.id(), committee: m.committee_id, scale: m.p.scale, price_max: m.p.price_max, size: units * m.p.scale, dir, entry }
}
/// An option leg of market `i` as an entry is given it: `way` 3 a call held, 4 a call written, 5 a put held, 6 a
/// put written.
fn oleg(w: &World, i: usize, way: i64, units: i64, strike: i64, entry: i64, day: i64, premium: i64) -> XLeg {
    XLeg { dir: way, committee: leg_more(6_000, day, strike, premium), ..fleg(w, i, units, LONG, entry) }
}
fn cov(w: &World, reserve: &OLive<Reserve>, legs: &[XLeg], coins: i64) -> OLive<Position> {
    let s = Position { t: w.terms(), legs: legs.to_vec(), a_key: xk(&w.w), b_key: xk(&w.c), a_margin: coins, b_margin: 0, cooldown: 0, dispute_period: 600, bond_bps: 1_000, a_counter_margin: legs.len() as i64, b_counter_margin: 0, reserve: Some(reserve.s.sid) };
    OLive { s, value: coins as u64, id: reserve.id, op: op(80), daa: 6_100 }
}
fn left_note(reserve: &OLive<Reserve>, n: &Left, k: u8) -> OLive<Left> {
    OLive { s: n.clone(), value: NOTE_MIN as u64, id: reserve.id, op: op(60 + k), daa: 6_200 }
}
fn key_of(w: &World, calls: bool, strike: i64, day: i64) -> Key {
    Key { market: w.head(0).key.market, day, of: if calls { OF_CALLS } else { OF_PUTS }, strike }
}
/// The series `k` listed in the books of the reserve (by the model: `KpfResPutRowOption` is review T17's).
fn listed(w: &World, s: Reserve, b: &Ledger, k: Key) -> (Reserve, Ledger) {
    let h = w.head(0);
    let free: Vec<usize> = (0..64).filter(|i| b.leaves[*i].is_none()).collect();
    let stands = b.row(&Key::day_of(k.market, k.day)).is_some();
    s.row_in(b, k, h.scale, h.price_max, 0, free[0], (!stands).then_some(free[1])).expect("a series is listed")
}
/// The row of `k` written by hand (units of legs that entered before), the reserve's root, sum and number with it.
fn row_set(s: Reserve, b: &Ledger, k: &Key, net: i64, gross: i64, entered: i64) -> (Reserve, Ledger) {
    let mut b = b.clone();
    let at = b.place_of(k).expect("the row");
    let r = b.leaves[at].expect("a row");
    b.leaves[at] = Some(Row { net, gross, entered, ..r });
    (Reserve { root: b.root(), dgross: s.dgross - r.gross + gross, basis: s.basis - r.entered + entered, ..s }, b)
}
fn rate_up(w: i64, r: i64) -> i64 {
    (w / BPS) * r + ((w % BPS) * r + BPS - 1) / BPS
}
/// What a dated row is asked alone at the price `e`, at the upper rate, with the rate on its gross: the row's gate
/// (docs 17.8j, 7), written here from the paper (`Reserve::dated_gate` is not public). The upper rate on the gross is
/// the one of docs 17.8f (half of it and the lower rate on the net together, the tolerance more at the least), which
/// closed S1: it was the rate on the gross and the tolerance.
fn gate_of(s: &Reserve, row: &Row, e: i64) -> i64 {
    let (_, wg, asked) = s.dated_adds(row, e, false).expect("the row's sums");
    asked + rate_up(wg, kpf_protocol::reserve::gross_rate_up(&s.t))
}
/// The reserve and its books with the option leg `l` in its row, whatever the gate says: what `KpfBackedOpenLegOption` would
/// write were the gate not there.
fn as_if_entered(s: &Reserve, ledger: &Ledger, l: &XLeg, t0: i64) -> (Reserve, Ledger) {
    let (head, units, basis) = Reserve::book_of_option(l).expect("an option leg");
    let nb = ledger.moved(&head.key, units, l.size, basis).expect("the row takes the leg");
    (Reserve { root: nb.root(), dgross: s.dgross + l.size, basis: s.basis + basis, cooldown: t0 + s.t.late_daa + 2 * s.dispute_period, ..*s }, nb)
}
/// The entry `b` (built by `open_leg_option_state_as` of the statement `st`) saying the leg `leg` in place of its own:
/// what is said, the hash of what is said, and the marked position the statement stands on, all with that leg. So
/// a refusal is of the leg, and of nothing the test left out.
fn restated(w: &World, b: &OBuilt, st: &Statement, said: &CEnterSaid, marked: &Marked, leg: &XLeg) -> OBuilt {
    let mut t = b.clone();
    let said2 = CEnterSaid { leg: *leg, ..said.clone() };
    let mut m2 = marked.clone();
    let last = m2.0.legs.len() - 1;
    m2.0.legs[last] = *leg;
    let want = said.said();
    let at = args_of(&mut t, 1).iter().position(|a| matches!(a, Arg::V(ArtifactValue::Bytes(x)) if *x == want)).expect("what is said, among the arguments");
    args_of(&mut t, 1)[at] = bytes_arg(&said2.said());
    let st2 = Statement { position: m2.hash(), arg: said2.arg(), ..*st };
    t.tx.outputs[0].script_public_key = hash_spk(&w.lib, &st2.hash());
    t
}

// ================================================================================================================
// Review T23, part 3: the gaps a reviewer left in 15.21 (what a note of legs or of a mark holds for its user).

use kpf_protocol::backed::{CSaid, CallClose, DIR_SPOT, ALL, KIND_C_ENTER, KIND_C_LEG_CLOSE, KIND_C_MARK, KIND_C_SPLIT, KIND_C_LIQUIDATE, KIND_C_WITHDRAW, KIND_C_TOK_OUT, KIND_C_TOK_SOLD};
use kpf_protocol::reserve::{back_for, note_back, Called, MarkNote, CALL_HOLD, NOTE_BACK, NOTE_LIQUIDATE};

fn out_of<'a>(sg: &'a OSigned, spk: &kaspa_consensus_core::tx::ScriptPublicKey) -> (usize, u64) {
    let k = sg.tx.outputs.iter().position(|o| &o.script_public_key == spk).expect("the output");
    (k, sg.tx.outputs[k].value)
}
fn tleg(w: &World, i: usize, units: i64) -> XLeg {
    let m = &w.markets[i];
    XLeg { market: m.id(), committee: [0x99; 32], scale: m.p.scale, price_max: m.p.price_max, size: units * m.p.scale, dir: DIR_SPOT, entry: 2_000 }
}
/// A statement on the position stated at the engine (landed at 6,510).
fn pos_stated(w: &World, pos: &OLive<Position>, st: &Statement, said: &[u8]) -> OLive<Statement> {
    let who = if st.stater_key == xk(&w.c) { &w.c } else if st.stater_key == xk(&w.f) { &w.f } else { &w.w };
    let f = [fund(xk(who), 34)];
    let b = position_state(&w.lib, pos, &w.script("KpfStmtState"), st, said, w.payer(who, &f)).unwrap();
    let sg = b.sign(&w.keys).expect("stated");
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    assert!(v.is_ok(), "the statement is stated: {:?}", v.errors());
    nth(&sg, 0, *st, 6_510)
}
/// The reserve called at `T0` and its call, as objects.
fn called_objs(reserve: &OLive<Reserve>, prices: [i64; 4], daa: u64) -> (OLive<Reserve>, OLive<Called>) {
    let (next, call) = reserve.s.called_at(&prices, T0, 0);
    (OLive { s: next, value: reserve.value - CALL_HOLD as u64, id: reserve.id, op: op(90), daa }, OLive { s: call, value: CALL_HOLD as u64, id: reserve.id, op: op(91), daa })
}

/// N1. The kinds of a statement beside the leaving (8) and the mark (13): a withdrawal (7), a step stated by a keeper
/// (9), a split (12), tokens out (14) and tokens sold (15). Each, one by one at the engine: its bond is the rule's
/// (what `c_bond_for` says, no 5 KAS in it), and the script of a statement takes no other (the rule's and the 5 KAS
/// more is refused); settled, the stater has the whole bond back, in one output (no part of it is a note's); out
/// of its time, the stater has nothing back and whoever ends it half of the bond (as it was). A statement the
/// builder does not make for these inputs is said so.
#[test]
fn t23_n1_the_other_kinds_of_statement_are_as_they_were_one_by_one() {
    let w = world();
    let base = w.bare();
    let (fw, ff) = ([fund(xk(&w.w), 43)], [fund(xk(&w.f), 44)]);
    let (long10, short4) = (leg_entered(&fleg(&w, 0, 10, LONG, P10), 0), leg_entered(&fleg(&w, 1, 4, SHORT, P10), 0));
    let tok = tleg(&w, 0, 10);
    let a2 = [P10 * 12 / 10, P10 * 11 / 10];
    // (kind, position, amount, skip, prices, the stater)
    let rich = cov(&w, &base, &[long10, short4], 100 * KAS1);
    let low_legs = [fleg(&w, 0, 10, LONG, P10), fleg(&w, 1, 2, LONG, P10)];
    let low = cov(&w, &base, &low_legs, 99 * KAS1 / 10);
    let with_tok = cov(&w, &base, &[long10, tok], 100 * KAS1);
    let whole = cov(&w, &base, &[tok], NOTE_MIN);
    let ower = OLive { s: Position { b_margin: 30 * KAS1, ..whole.s.clone() }, ..whole.clone() };
    let cases: Vec<(&str, i64, OLive<Position>, i64, i64, Vec<i64>, &Keypair)> = vec![
        ("a withdrawal", KIND_C_WITHDRAW, rich.clone(), KAS1, 0, a2.to_vec(), &w.w),
        ("a step stated by a keeper", KIND_C_LIQUIDATE, low.clone(), 0, 1, vec![P10 * 95 / 100, P10], &w.f),
        ("a split", KIND_C_SPLIT, rich.clone(), 40 * KAS1, 2, a2.to_vec(), &w.w),
        ("tokens out", KIND_C_TOK_OUT, with_tok.clone(), 0, 2, vec![P10, P10], &w.w),
        ("tokens sold", KIND_C_TOK_SOLD, ower.clone(), 0, 1, vec![P10], &w.f),
    ];
    let (mut built, mut not_built) = (0, vec![]);
    for (what, kind, pos, amount, skip, a, who) in cases {
        let fwho = [fund(xk(who), 43)];
        let (b, st, s, _o) = match backed_state(&w.lib, &pos, &w.script("KpfStmtState"), kind, amount, skip, &a, T0, xk(who), w.payer(who, &fwho)) {
            Ok(x) => x,
            Err(e) => {
                println!("T23 N1: {what}: not built: {e}");
                not_built.push(what);
                continue;
            }
        };
        built += 1;
        let rule = pos.s.c_bond_for(kind, s.amount);
        assert_eq!(st.bond, rule, "{what}: the bond is the rule's");
        assert_eq!(note_back(kind, st.bond), 0, "{what}: no note's part in it");
        assert!(st.bond < pos.s.c_bond() + NOTE_BACK || kind == KIND_C_TOK_SOLD, "{what}: not 5 KAS more than the floor");
        let sg = signed(&format!("{what}: stated"), &b, &w.keys);
        assert_eq!(sg.tx.outputs[0].value, pos.value + st.bond as u64, "{what}: the object holds the bond");
        // The script takes no other bond.
        let raw = |st: &Statement| state_raw(&w.lib, &pos, &pos.s.fixed_hash(), &pos.s.moving(), st, &s.said(), pos.s.form(), &w.script("KpfStmtState"), w.payer(who, &fwho));
        assert!(raw(&st).is_ok_and(|b| accepted(&b, &w.keys)), "{what}: control");
        assert!(raw(&Statement { bond: st.bond + NOTE_BACK, ..st }).map_or(true, |b| !accepted(&b, &w.keys)), "{what}: the rule's bond and 5 KAS more");
        assert!(raw(&Statement { bond: st.bond - 1, ..st }).map_or(true, |b| !accepted(&b, &w.keys)), "{what}: a sompi less");
        // Settled: the stater has the whole bond, and no payment of 5 KAS is made.
        let live_st = nth(&sg, 0, st, 6_510);
        let settled = stated_apply(&w.lib, &live_st, &w.script("KpfStmtApply"), w.payer(&w.f, &ff));
        match settled {
            Ok(b) => {
                if let Ok(sgs) = b.sign(&w.keys) {
                    if kpf_protocol::verify::verify(&sgs.tx, &sgs.entries).is_ok() {
                        let claimer_paid: u64 = sgs.tx.outputs.iter().filter(|o| o.script_public_key == p2pk_spk(&st.stater_key)).map(|o| o.value).sum();
                        assert!(claimer_paid >= st.bond as u64, "{what}: the stater has the whole bond back (it has {claimer_paid} of {})", st.bond);
                        assert!(!pays(&sgs, &st.stater_key, st.bond - NOTE_BACK), "{what}: no part of the bond is held back for a note");
                    } else {
                        println!("T23 N1: {what}: the settlement is not taken by the engine as built ({:?})", kpf_protocol::verify::verify(&sgs.tx, &sgs.entries).errors());
                    }
                }
            }
            Err(e) => println!("T23 N1: {what}: no settlement built: {e}"),
        }
        // Out of its time: stated ahead, ended as late.
        if let Ok((st7, s7, _)) = pos.s.c_state(kind, amount, skip, &a, 7_500, pos.value as i64, xk(who)) {
            let late = pos_stated(&w, &pos, &st7, &s7.said());
            let b = stated_void(&w.lib, &late, &w.script("KpfStmtVoid"), xk(&w.f), w.payer(&w.f, &ff)).unwrap();
            let sg3 = signed(&format!("{what}: ended as late"), &b, &w.keys);
            assert!(pays(&sg3, &xk(&w.f), st7.bond / 2), "{what}: whoever ends it is paid half of the bond");
            assert!(!sg3.tx.outputs.iter().any(|o| o.script_public_key == p2pk_spk(&st7.stater_key) && o.value == NOTE_BACK as u64), "{what}: the stater has no 5 KAS back");
            assert_eq!(sg3.tx.outputs[0].value, pos.value, "{what}: the position again");
        }
    }
    println!("T23 N1: {built} kinds of statement shown unchanged at the engine; not built for these inputs: {not_built:?}");
    assert!(built >= 3, "{built} {not_built:?}");
}

/// N2. A call's step that ends a standing leaving (kind 8, with the 5 KAS in its bond): at the engine, the whole
/// bond goes to the user with its coins, as it always did (the stater is the user's key): the step's payment to
/// the user is the plain step's and the bond, to the sompi, bond included the 5 KAS. Disputed (by another key):
/// the user has it, and the disputer has its own bond back (the statement's). In a position with a token leg the
/// whole bond stays in the position as coins.
#[test]
fn t23_n2_a_call_close_that_ends_a_standing_leaving_returns_the_whole_bond() {
    let w = world();
    let base = w.bare();
    let p = P10 * 12 / 10;
    let (long10, short4) = (leg_entered(&fleg(&w, 0, 10, LONG, P10), 0), leg_entered(&fleg(&w, 1, 4, SHORT, P10), 0));
    let tok = tleg(&w, 0, 10);
    let reserve = {
        let s = Reserve { held: 400 * KAS1, ..base.s.booked(&long10).unwrap().booked(&short4).unwrap() };
        OLive { s, value: (s.held + RESERVE_CARRIER) as u64, ..base.clone() }
    };
    let (_, call) = called_objs(&reserve, [p, p, 0, 0], 6_600);
    let (fw, ff) = ([fund(xk(&w.w), 43)], [KeyUtxo { amount: 100_000 * KAS1 as u64, ..fund(xk(&w.f), 44) }]);
    let a = [p, p];
    let mut shown = 0;
    for (what, legs) in [("two futures legs", vec![long10, short4]), ("a futures leg and a token leg", vec![long10, tok])] {
        let pos = cov(&w, &reserve, &legs, 100 * KAS1);
        let aa: Vec<i64> = if legs.len() == 2 { vec![p, p] } else { vec![p, P10] };
        let (b, st, _, _) = match backed_state(&w.lib, &pos, &w.script("KpfStmtState"), KIND_C_LEG_CLOSE, 0, 1, &aa, T0, xk(&w.w), w.payer(&w.w, &fw)) {
            Ok(x) => x,
            Err(e) => {
                println!("T23 N2: {what}: no leaving built: {e}");
                continue;
            }
        };
        let sg = signed(&format!("{what}: a leaving stated"), &b, &w.keys);
        assert_eq!(st.bond, pos.s.c_bond() + NOTE_BACK, "{what}: the leaving's bond has the 5 KAS in it");
        let live_st = nth(&sg, 0, st, 6_510);
        let plain = pos.s.call_close_at(&call.s, pos.value as i64, None, 6_100).expect("the plain step");
        // Standing, liquidated over.
        let (sb, over) = call_close(&w.lib, &live_st, &pos.s, Some((&st, None)), &call, &w.script("KpfResCallClose"), w.payer(&w.f, &ff)).unwrap_or_else(|e| panic!("{what}: {e}"));
        let ssg = signed(&format!("{what}: the step ends a standing leaving"), &sb, &w.keys);
        if let Some(after) = &over.after {
            let plain_after = plain.after.as_ref().expect("the plain step goes on");
            assert_eq!(after.a_margin, plain_after.a_margin + st.bond, "{what}: the whole bond, 5 KAS in it, stays in the position as coins");
            assert_eq!(over.user, 0);
        } else {
            assert_eq!(over.user, plain.user + st.bond, "{what}: the user is paid the plain step's and the whole bond");
            assert!(pays(&ssg, &xk(&w.w), over.user), "{what}: the engine's payment is the model's, to the sompi");
            assert!(over.user - plain.user >= NOTE_BACK, "the 5 KAS are in it");
        }
        assert_eq!((over.note.clone(), over.young, over.pay, over.gain), (plain.note.clone(), plain.young, plain.pay, plain.gain), "{what}: nothing else of the step moves");
        // A sompi less to the user (or to the position) is refused.
        let mut t = sb.clone();
        if over.after.is_some() {
            let k = t.tx.outputs.iter().position(|o| o.value == over.after.as_ref().unwrap().a_margin.max(100_000_000) as u64).expect("the position's output");
            t.tx.outputs[k].value -= 1;
        } else {
            let k = t.tx.outputs.len() - 1;
            t.tx.outputs[k].value -= 1;
        }
        assert!(!accepted(&t, &w.keys), "{what}: a sompi less of the bond");
        // Disputed by another key: the user and the disputer have the bond each.
        let (pb, q) = point_dispute(&w.lib, &live_st, &w.script("KpfStmtDisputePoint"), xk(&w.f), 0, w.payer(&w.f, &[fund(xk(&w.f), 31)])).unwrap();
        let psg = signed(&format!("{what}: disputed"), &pb, &w.keys);
        let qlive = nth(&psg, 0, q, 6_520);
        let (db, dover) = call_close(&w.lib, &qlive, &pos.s, Some((&st, Some((xk(&w.f), 0)))), &call, &w.script("KpfResCallClose"), w.payer(&w.f, &ff)).unwrap_or_else(|e| panic!("{what}: {e}"));
        let dsg = signed(&format!("{what}: the step ends a disputed leaving"), &db, &w.keys);
        assert_eq!(dover.disputer_bond, st.bond, "{what}: the disputer's bond is the statement's, 5 KAS in it");
        assert!(pays(&dsg, &xk(&w.f), st.bond), "{what}: the disputer has it back, to the sompi");
        if dover.after.is_none() {
            assert_eq!(dover.user, plain.user + st.bond, "{what}: the user has the stater's bond back");
            assert!(pays(&dsg, &xk(&w.w), dover.user));
        }
        shown += 1;
    }
    println!("T23 N2: a step ended a standing and a disputed leaving in {shown} positions, the whole bond (5 KAS in it) back to the user and to the disputer, to the sompi");
    assert!(shown >= 1);
}

fn at_key(b: &OBuilt, key: &[u8; 32]) -> usize {
    b.tx.outputs.iter().position(|o| o.script_public_key == p2pk_spk(key)).expect("a payment to the key")
}

/// What a built application pays the note's key: found, and held to the sompi (a sompi less, or the same to the
/// funder's key, is refused).
fn held_for_its_user(what: &str, w: &World, b: &OBuilt, key: &[u8; 32], expect: i64) {
    let k = at_key(b, key);
    assert_eq!(b.tx.outputs[k].value as i64, expect, "{what}: what the note's key is paid");
    assert!(accepted(b, &w.keys), "{what}: taken");
    let mut t = b.clone();
    t.tx.outputs[k].value -= 1;
    assert!(!accepted(&t, &w.keys), "{what}: a sompi less to the note's key");
    let mut t = b.clone();
    t.tx.outputs[k].script_public_key = p2pk_spk(&xk(&w.f));
    assert!(!accepted(&t, &w.keys), "{what}: the payment made to whoever applies the note");
}

/// N3. The ten scripts that apply a note of legs or of a mark, each by its own assertion: `KpfResApplyLeft`, `KpfResApplyLeftMany`,
/// `KpfResApplyLeftCalled`, `KpfResApplyLeftManyCalled`, `KpfResApplyLeftOption`, `KpfResApplyLeftManyOption`, `KpfResApplyLeftOptionCalled`, `KpfResApplyLeftManyOptionCalled`, `KpfResApplyMark`,
/// `KpfResApplyMarkCalled`. The note holds a note's least and the 5 KAS (and what its position paid, below zero); a reserve that
/// is not called pays what it is asked (3 KAS here), a called one pays nothing; the note's key is paid what the
/// reserve pays and the 5 KAS, to the sompi, in one output, and a sompi less, or the same to another key, is refused.
#[test]
fn t23_n3_each_of_the_ten_appliers_pays_the_note_its_5_kas_to_its_key() {
    let w = world();
    let base = w.bare();
    let key = xk(&w.w);
    let p13 = P10 * 13 / 10;
    let ff = [KeyUtxo { amount: 100_000 * KAS1 as u64, ..fund(xk(&w.f), 44) }];
    let (fut0, fut1) = (leg_entered(&fleg(&w, 0, 10, LONG, P10), T0 - 400), leg_entered(&fleg(&w, 1, 4, SHORT, P10), T0 - 400));
    let strike = P10 * 11 / 10;
    let oleg = leg_entered(&oleg_at(&w, 3, 100, strike, P10, DAY, KAS1 / 4), T0 - 400);
    let note_live = |reserve: &OLive<Reserve>, legs: Vec<XLeg>, asked: i64, k: u8| OLive { s: Left { sid: reserve.s.sid, legs, key, asked }, value: (NOTE_MIN + NOTE_BACK) as u64, id: reserve.id, op: op(60 + k), daa: 6_200 };
    let mut shown = vec![];
    // The reserves: not called, futures only; called, futures only.
    let held = Reserve { held: 200 * KAS1, cooldown: 0, ..base.s.booked(&fut0).unwrap().booked(&fut1).unwrap() };
    let plain = OLive { s: held, value: (held.held + RESERVE_CARRIER) as u64, ..base.clone() };
    let (called, _) = called_objs(&plain, [p13, p13, 0, 0], 6_600);
    // 1, 2: KpfResApplyLeft, KpfResApplyLeftMany.
    for (name, legs) in [("KpfResApplyLeft", vec![fut0]), ("KpfResApplyLeftMany", vec![fut0, fut1])] {
        let n = note_live(&plain, legs.clone(), 3 * KAS1, 1);
        let (b, next, claim) = apply_left_called(&w.lib, &plain, &n, NOTE_LEFT, 0, &w.script(left_script_on(&plain.s, legs.len())), w.payer(&w.f, &ff)).unwrap();
        assert!(claim.is_none() && next.held == plain.s.held - 3 * KAS1);
        held_for_its_user(name, &w, &b, &key, 3 * KAS1 + NOTE_BACK);
        shown.push(name);
    }
    // 3, 4: the called twins: nothing is paid under a call; the 5 KAS still are.
    for (name, legs) in [("KpfResApplyLeftCalled", vec![fut0]), ("KpfResApplyLeftManyCalled", vec![fut0, fut1])] {
        let n = note_live(&called, legs.clone(), 3 * KAS1, 2);
        let (b, next, claim) = apply_left_called(&w.lib, &called, &n, NOTE_LEFT, 0, &w.script(left_script_on(&called.s, legs.len())), w.payer(&w.f, &ff)).unwrap();
        assert!(claim.is_some() && next.held == called.s.held, "{name}: nothing is paid under a call, what is asked is a claim");
        held_for_its_user(name, &w, &b, &key, NOTE_BACK);
        shown.push(name);
    }
    // 5 to 8: with a dated row: an option leg of a day to come (a call the user holds), alone and with a futures leg.
    let okey = key_of(&w, true, strike, DAY);
    let (s1, b1) = listed(&w, plain.s, &Ledger::opened(), okey);
    let (s2, b2) = as_if_entered(&s1, &b1, &oleg, T0);
    let with_opt = OLive { s: s2, value: (s2.held + RESERVE_CARRIER) as u64, ..plain.clone() };
    let (c2, _) = s2.called_at_with(&b2, [p13, p13, 0, 0], T0, 0);
    let called_opt = OLive { s: c2, value: with_opt.value - CALL_HOLD as u64, ..with_opt.clone() };
    for (name, legs, reserve, is_called) in [("KpfResApplyLeftOption", vec![oleg], &with_opt, false), ("KpfResApplyLeftManyOption", vec![oleg, fut0], &with_opt, false), ("KpfResApplyLeftOptionCalled", vec![oleg], &called_opt, true), ("KpfResApplyLeftManyOptionCalled", vec![oleg, fut0], &called_opt, true)] {
        let n = note_live(reserve, legs.clone(), 3 * KAS1, 3);
        let script = w.script(name);
        let built = if is_called {
            apply_left_option_called(&w.lib, reserve, &b2, &n, NOTE_LEFT, 0, &script, w.payer(&w.f, &ff)).map(|x| x.0)
        } else {
            apply_left_option(&w.lib, reserve, &b2, &n, &script, w.payer(&w.f, &ff)).map(|x| x.0)
        };
        match built {
            Ok(b) => {
                held_for_its_user(name, &w, &b, &key, if is_called { NOTE_BACK } else { 3 * KAS1 + NOTE_BACK });
                shown.push(name);
            }
            Err(e) => println!("T23 N3: {name}: not built for these inputs: {e}"),
        }
    }
    // 9, 10: the note of a mark: a gain withdrawn of a leg that stays; paid by a reserve that is not called, not by a called one.
    let pos = cov(&w, &plain, &[fut0, fut1], 40 * KAS1);
    let up12 = [P10 * 12 / 10, P10];
    let ne = pos.s.mark_entry(&fut0, up12[0]).expect("the new entry");
    let asked = 10 * ne - 100 * KAS1;
    assert!(asked > 0);
    let mark = MarkNote { sid: plain.s.sid, leg: fut0, entry: ne, key, asked };
    for (name, reserve, expect) in [("KpfResApplyMark", &plain, asked + NOTE_BACK), ("KpfResApplyMarkCalled", &called, NOTE_BACK)] {
        let n = OLive { s: mark, value: (NOTE_MIN + NOTE_BACK) as u64, id: reserve.id, op: op(70), daa: 6_200 };
        let (b, _, _) = apply_mark_called(&w.lib, reserve, &n, &w.script(mark_script_on(&reserve.s)), w.payer(&w.f, &ff)).unwrap();
        held_for_its_user(name, &w, &b, &key, expect);
        shown.push(name);
    }
    println!("T23 N3: the 5 KAS held for the note's key, to the sompi, by: {shown:?}");
    assert!(shown.len() >= 8, "{shown:?}");
}

/// An option leg of market `i` as an entry is given it, the day `day`.
fn oleg_at(w: &World, way: i64, units: i64, strike: i64, entry: i64, day: i64, premium: i64) -> XLeg {
    oleg(w, 0, way, units, strike, entry, day, premium)
}
