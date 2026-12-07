//! Review T23, part 1 (docs/ARCHITECTURE.md 17.8f): the upper rate on the gross at the engine, on terms the
//! reserves of the other tests never had, and what the claim of S1 holds. The reviewer's file; the world and the helpers
//! are `auditT18_option_entry.rs`'s, copied.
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
    XLeg { market: m.id(), committee: unfee(m.committee_id), scale: m.p.scale, price_max: m.p.price_max, size: units * m.p.scale, dir, entry }
}

/// A leg's 32 bytes as these tests had them: the committee's first sixteen, and nothing after, so that a leg said
/// before its entry says no holding fee and no end where a leg that stands says them (docs/DESIGN-SWITCHES.md, B.5).
fn unfee(mut c: [u8; 32]) -> [u8; 32] {
    c[16..].fill(0);
    c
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
// Review T23, part 1: the rate on the gross, the same function everywhere.

use kpf_protocol::reserve::{gross_rate, gross_rate_up};

const B: i128 = 10_000;

/// The paper's rule (docs 17.8f), in wide numbers and with the division of the engine and of Rust (toward zero).
fn rg_up_paper(mmr: i128, g: i128) -> i128 {
    let lo = ((mmr - 3 * g) / 2).max(0);
    if mmr - g >= lo + 2 * g {
        (lo + (mmr - g) + 1) / 2
    } else {
        lo + g
    }
}
fn up_paper(w: i128, r: i128) -> i128 {
    (w / B) * r + ((w % B) * r + B - 1) / B
}

/// The script's arithmetic for the rates of `KpfBackedOpenLeg` and `KpfResAnswerWithdraw`, step by step in 64 bits as the engine
/// does it: `None` where a step does not fit (the script fails). Returns (the rate on the net, upper; the rate on
/// the gross, upper).
fn rates_as_the_scripts(mmr: i64, g: i64) -> Option<(i64, i64)> {
    let rn = mmr.checked_add(g)?;
    let mut rg = mmr.checked_sub(g.checked_mul(3)?)? / 2;
    if rg < 0 {
        rg = 0;
    }
    let lhs = rn.checked_sub(g)?.checked_sub(g)?;
    let rhs = rg.checked_add(g)?.checked_add(g)?;
    if lhs >= rhs {
        rg = rg.checked_add(rn)?.checked_sub(g)?.checked_sub(g)?.checked_add(1)? / 2;
    } else {
        rg = rg.checked_add(g)?;
    }
    Some((rn, rg))
}

/// `(w / BPS) * r + ((w % BPS) * r + BPS - 1) / BPS` as the script writes it, in 64 bits.
fn up_as_the_script(w: i64, r: i64) -> Option<i64> {
    (w / BPS).checked_mul(r)?.checked_add((w % BPS).checked_mul(r)?.checked_add(BPS - 1)? / BPS)
}

/// Pairs whose half of the upper rate on the gross has an odd numerator below zero (where a floor would round
/// differently from the engine and from Rust).
const ODD_NEG: [(i64, i64); 8] = [(-500, -200), (-500, -196), (-499, -198), (-499, -194), (-500, -180), (-499, -186), (-500, -172), (-499, -178)];

fn t_of(w: &World, mmr: i64, g: i64) -> XTerms {
    XTerms { mmr_bps: mmr, g_bps: g, ..w.terms() }
}

/// The reserve of `base` with the terms `t` (its id is of them).
fn with_terms(base: &OLive<Reserve>, w: &World, t: XTerms) -> OLive<Reserve> {
    OLive { s: Reserve { t, ..base.s }.seeded(&SEED, &w.markets[0].committee_id), ..base.clone() }
}

fn cov_t(w: &World, reserve: &OLive<Reserve>, legs: &[XLeg], coins: i64) -> OLive<Position> {
    let s = Position { t: reserve.s.t, legs: legs.to_vec(), a_key: xk(&w.w), b_key: xk(&w.c), a_margin: coins, b_margin: 0, cooldown: 0, dispute_period: 600, bond_bps: 1_000, a_counter_margin: legs.len() as i64, b_counter_margin: 0, reserve: Some(reserve.s.sid) };
    OLive { s, value: coins as u64, id: reserve.id, op: op(80), daa: 6_100 }
}

/// A. The function itself. `gross_rate_up` is the paper's for every (maintenance rate, tolerance) of a grid that
/// has the negative ones, the ones below three tolerances and below the tolerance, and of random pairs; the scripts'
/// 64-bit steps give the paper's value wherever they fit; and the engine's division of a negative is Rust's (toward
/// zero), which the paper's `/` is too: the places where a floor would differ are counted.
#[test]
fn t23_a_the_rate_on_the_gross_is_the_papers_for_every_terms() {
    let w = world();
    let (mut n, mut neg_odd, mut script_none, mut up_lt_lo) = (0u64, 0u64, 0u64, 0u64);
    let mut check = |mmr: i64, g: i64| {
        let t = t_of(&w, mmr, g);
        let (m, gg) = (mmr as i128, g as i128);
        let want = rg_up_paper(m, gg);
        assert_eq!(gross_rate_up(&t) as i128, want, "mmr {mmr} g {g}");
        assert_eq!(gross_rate(&t) as i128, ((m - 3 * gg) / 2).max(0), "mmr {mmr} g {g}: the lower rate");
        match rates_as_the_scripts(mmr, g) {
            Some((rn, rg)) => {
                assert_eq!((rn as i128, rg as i128), (m + gg, want), "mmr {mmr} g {g}: the scripts' steps");
            }
            None => script_none += 1,
        }
        // Where a floor would round differently from the engine: the numerator of the half is odd and below zero.
        let lo = ((m - 3 * gg) / 2).max(0);
        if mmr - g >= lo as i64 + 2 * g && (lo + (m - gg) + 1) < 0 && (lo + (m - gg) + 1) % 2 != 0 {
            neg_odd += 1;
        }
        if want < gross_rate(&t) as i128 {
            up_lt_lo += 1;
        }
        n += 1;
    };
    for mmr in -700..=1_600i64 {
        for g in -300..=700i64 {
            check(mmr, g);
        }
    }
    let mut r = Rng(0x23_0001);
    for _ in 0..200_000 {
        let span = [1_000i64, 20_000, 1 << 20, 1 << 40, i64::MAX / 8][r.below(5) as usize];
        check(r.range(-span, span), r.range(-span, span));
    }
    for (mmr, g) in ODD_NEG {
        let (m, gg) = (mmr as i128, g as i128);
        let lo = ((m - 3 * gg) / 2).max(0);
        let num = lo + (m - gg) + 1;
        assert!(m - gg >= lo + 2 * gg && num < 0 && num % 2 != 0, "({mmr}, {g}) is a pair of a negative odd half: {num}");
        // The engine's and Rust's division toward zero gives num / 2; a floor would give one less.
        assert_eq!(gross_rate_up(&t_of(&w, mmr, g)) as i128, num / 2);
        assert_eq!(num / 2, (num + 1) / 2, "toward zero is the ceiling here");
    }
    println!("T23 A: {n} pairs; the scripts' steps do not fit in {script_none}; a negative odd half in {neg_odd}; the upper rate below the lower in {up_lt_lo}");
}

/// A. The Rust function at the ends: `gross_rate` and `gross_rate_up` multiply and add terms unchecked, where the
/// scripts' steps are checked (they fail). In this build (overflow checks on) a tolerance of 3.1e18 panics the model.
#[test]
fn t23_a_the_models_rate_at_the_ends_of_64_bits_where_the_scripts_fail() {
    let w = world();
    let big = i64::MAX / 2;
    let t = t_of(&w, 500, big);
    assert!(rates_as_the_scripts(500, big).is_none(), "the scripts' steps do not fit");
    let r = std::panic::catch_unwind(|| gross_rate_up(&t));
    println!("T23 A: gross_rate_up at a tolerance of i64::MAX/2: {}", if r.is_err() { "PANICS (unchecked arithmetic)" } else { "returns" });
    let t2 = t_of(&w, i64::MAX - 5, 10);
    println!("T23 A: the scripts' steps at mmr i64::MAX-5, g 10: {:?}", rates_as_the_scripts(i64::MAX - 5, 10));
    let r2 = std::panic::catch_unwind(|| gross_rate_up(&t2));
    println!("T23 A: gross_rate_up at mmr i64::MAX-5, g 10: {}", if r2.is_err() { "PANICS" } else { "returns" });
}

/// B. `KpfBackedOpenLeg`'s gate on terms of every sort: a reserve holding what the paper asks of the row with the leg, to
/// the sompi, takes it; a sompi less, it does not (the second arm, that the row is asked no more, being the other
/// way in). The paper is written here in wide numbers and, where a step of the script's 64 bits does not fit, the
/// engine refuses whatever is held.
// (Of the 171-byte family, moved to contracts/legacy/ on 7 December 2026.)
#[cfg(feature = "legacy")]
#[test]
fn t23_b_the_entry_gate_at_other_terms_is_the_papers_and_the_models() {
    let w = world();
    let base = w.bare();
    let committee = w.markets[0].committee_id;
    let scale = w.markets[0].p.scale;
    let enter = w.script("KpfBackedOpenLeg");
    let f = [KeyUtxo { amount: 100_000 * KAS1 as u64, ..fund(xk(&w.w), 33) }];
    let mut r = Rng(0x23_0002);
    let pm = [0i64, 1, 99, 100, 149, 150, 151, 249, 250, 500, 501, 1_000, 4_999, 9_999, 10_000, 20_000, -1, -249, -250, -251, -500, -10_000, 1 << 40];
    let pg = [0i64, 1, 7, 50, 99, 100, 249, 333, 1_000, 5_000, 9_999, 10_000, -1, -50, -100, -5_000, 1 << 40];
    let (mut taken, mut refused, mut skipped, mut script_failed, mut second_arm) = (0, 0, 0, 0, 0);
    let mut kinds = std::collections::BTreeMap::<&str, (u32, u32)>::new();
    for case in 0..260 {
        let (mmr, g) = match r.below(5) {
            0 => (500, 50),
            1 => (pm[r.below(pm.len() as i64) as usize], pg[r.below(pg.len() as i64) as usize]),
            2 => ODD_NEG[r.below(ODD_NEG.len() as i64) as usize],
            _ => (pm[r.below(pm.len() as i64) as usize], r.range(-300, 600)),
        };
        let kind = if g < 0 { "g<0" } else if g == 0 { "g=0" } else if mmr < 0 { "mmr<0" } else if mmr < g { "mmr<g" } else if mmr < 3 * g { "mmr<3g" } else if mmr > 1 << 30 || g > 1 << 30 { "huge" } else { "mmr>=3g" };
        let t = t_of(&w, mmr, g);
        let sh = with_terms(&base, &w, t);
        let gross = if r.below(4) == 0 { 0 } else { r.range(1, 3_000) * scale / 4 };
        let net = if gross == 0 { 0 } else { r.range(-gross, gross) };
        let rows = if gross == 0 { [ReserveRow::EMPTY; 4] } else { [ReserveRow::of(w.head(0), net, gross), ReserveRow::EMPTY, ReserveRow::EMPTY, ReserveRow::EMPTY] };
        let size = match r.below(6) { 0 => 1, 1 => r.range(1, scale), _ => r.range(1, 2_000) * scale / 4 };
        let entry = match r.below(6) { 0 => 1, 1 => r.range(1, 1_000), _ => r.range(1, 500) * P10 / 100 };
        let leg = XLeg { size, entry, ..fleg(&w, 0, 1, if r.below(2) == 0 { LONG } else { SHORT }, P10) };
        let owed = if r.below(3) == 0 { 3 * KAS1 } else { 0 };
        let ledger = Reserve { rows: rows.into(), owed, ..sh.s };
        // The paper, in wide numbers.
        let (m, gg, sc, e) = (mmr as i128, g as i128, leg.scale as i128, leg.entry as i128);
        let worth = |n: i128| (n / sc) * e + (n % sc) * (e / sc) + ((n % sc) * (e % sc)) / sc;
        let (rn, rg) = (m + gg, rg_up_paper(m, gg));
        let need = |n: i128, gr: i128| up_paper(worth(n.abs()), rn) + up_paper(worth(gr), rg);
        let units = if leg.dir == LONG { -(leg.size as i128) } else { leg.size as i128 };
        let (row_net, row_gross) = (ledger.rows[0].net as i128, ledger.rows[0].gross as i128);
        let (with, without) = (need(row_net + units, row_gross + leg.size as i128), need(row_net, row_gross));
        // Whether every step of the script fits in 64 bits.
        let fits = (|| {
            let (rn6, rg6) = rates_as_the_scripts(mmr, g)?;
            let wl = |n: i64| -> Option<i64> { (n / leg.scale).checked_mul(leg.entry)?.checked_add((n % leg.scale).checked_mul(leg.entry / leg.scale)?)?.checked_add((n % leg.scale).checked_mul(leg.entry % leg.scale)? / leg.scale) };
            let (nn, gr) = (ledger.rows[0].net - if leg.dir == LONG { leg.size } else { -leg.size }, ledger.rows[0].gross + leg.size);
            for (nv, gv) in [(nn.abs(), gr), (ledger.rows[0].net.abs(), ledger.rows[0].gross)] {
                up_as_the_script(wl(nv)?, rn6)?;
                up_as_the_script(wl(gv)?, rg6)?;
            }
            Some(())
        })()
        .is_some();
        let w64 = with.clamp(-(1i128 << 58), 1i128 << 58) as i64;
        let held = match r.below(6) { 0 => 0, 1 => w64 + owed - 1, 2 => w64 + owed, 3 => w64 + owed + 1, 4 => w64 / 2, _ => w64.saturating_mul(3).saturating_add(50 * KAS1) }.clamp(0, 1 << 59);
        let hand = fits && (((held - owed) as i128 >= with) || with <= without);
        // The position's statement: the model may refuse it for these terms (the user does not stand).
        let reserve = live(&sh, Reserve { held, ..ledger });
        let pos = cov_t(&w, &reserve, &[], 200_000 * KAS1);
        let Ok((st, said, _, _)) = pos.s.c_enter(leg, 0, 0, &[], T0, pos.value as i64) else {
            skipped += 1;
            continue;
        };
        let rich = match (std::panic::catch_unwind(|| Reserve { held: i64::MAX / 4, ..reserve.s }.entered(&leg, 0, T0))).ok().and_then(|x| x.ok()) {
            Some(x) => x,
            None => {
                // (No reserve after to write: the model has none where a sum is beyond 64 bits.)
                skipped += 1;
                continue;
            }
        };
        let next = Reserve { held, ..rich };
        let model = std::panic::catch_unwind(|| reserve.s.entered(&leg, 0, T0)).map(|x| x.is_ok());
        let b = open_leg_state_as(&w.lib, &pos, &reserve, &enter, SEED, committee, &st, &said, &next, w.payer(&w.w, &f)).unwrap();
        let engine = accepted(&b, &w.keys);
        assert_eq!(engine, hand, "case {case} ({kind}): mmr {mmr} g {g}, the leg {} of {size} at {entry}, row {net}/{gross}, held {held} owed {owed}: asked {with} with the leg, {without} without; the script's steps fit: {fits}", if leg.dir == LONG { "long" } else { "short" });
        match model {
            Ok(m) if fits => assert_eq!(m, hand, "case {case} ({kind}): the model: mmr {mmr} g {g}"),
            Ok(m) => {
                // (The model's checked sums say None where a sum does not fit: refuses as the engine does.)
                assert!(!m || !fits, "case {case} ({kind}): the model takes what the script's steps cannot compute");
            }
            Err(_) => println!("case {case}: the model PANICS at mmr {mmr} g {g}"),
        }
        let e0 = kinds.entry(kind).or_default();
        if engine {
            taken += 1;
            e0.0 += 1;
            if ((held - owed) as i128) < with {
                second_arm += 1;
            }
        } else {
            refused += 1;
            e0.1 += 1;
            if !fits {
                script_failed += 1;
            }
        }
    }
    println!("T23 B: {taken} taken ({second_arm} by the second arm), {refused} refused ({script_failed} of them where the script's steps do not fit), {skipped} skipped (the position's side refuses these terms); by kind (taken, refused): {kinds:?}");
    assert!(taken >= 40 && refused >= 40, "{taken} {refused}");
}

/// A withdrawal stated on a reserve, whether or not the rule allows it (the outputs are the rule's).
fn forced_draw(reserve: &OLive<Reserve>, amount: i64, prices: [i64; 4], stater_key: [u8; 32]) -> Option<(Statement, Draw)> {
    let s = &reserve.s;
    let d = Draw { amount, prices: prices.into() };
    let held = reserve.value as i64;
    let after = Reserve { held: s.held.checked_sub(amount)?, cooldown: s.draw_time(T0).unwrap_or(s.cooldown), ..*s };
    let outs = Outs::of(&[Out { key: false, to: after.hash(), value: held.checked_sub(amount)? }, Out { key: true, to: stater_key, value: amount }])?;
    let t = s.traced(&d, false)?;
    Some((Statement { position: s.hash(), dispute_period: s.dispute_period, max_delay: s.t.late_daa, kind: kpf_protocol::thin::KIND_RESERVE_WITHDRAW, t0: T0, arg: blake2b(&t.said()), outs, bond: s.bond(), stater_key, held }, d))
}

/// The end of a withdrawal (point 0) answered right and answered wrong at the engine: (right is taken, wrong is taken).
fn end_taken(w: &World, reserve: &OLive<Reserve>, st: &Statement, d: &Draw) -> Option<(bool, bool)> {
    let s = &reserve.s;
    let t = s.traced(d, false)?;
    let who = if st.stater_key == xk(&w.c) { &w.c } else { &w.w };
    let f = [fund(xk(who), 71)];
    let b = state_raw(&w.lib, reserve, &s.fixed_hash(), &s.moving(), st, &t.said(), s.form(), &w.script("KpfStmtState"), w.payer(who, &f)).ok()?;
    let sg = b.sign(&w.keys).ok()?;
    if !kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok() {
        return None;
    }
    let live_st = nth(&sg, 0, *st, 6_510);
    let q = OLive { daa: live_st.daa + 10, ..w.pointed(&live_st, 0) };
    let take = |v: bool| {
        let f = [fund(xk(&w.f), 72)];
        reserve_answer_withdraw_t(&w.lib, &q, s, &t, &w.script("KpfResAnswerWithdraw"), xk(&w.f), w.payer(&w.f, &f), Some(v)).is_ok_and(|b| accepted(&b.0, &w.keys))
    };
    Some((take(true), take(false)))
}

/// C. `KpfResAnswerWithdraw` on terms of every sort, at the engine: the end of a withdrawal is right where the paper says (the
/// equity after the withdrawal at least the requirement with the rate on the gross at its upper level), to the sompi, and
/// the engine and the model's `draw_end_judged` agree; where a step of the script's 64 bits does not fit it takes
/// neither verdict.
// (Of the 171-byte family, moved to contracts/legacy/ on 7 December 2026.)
#[cfg(feature = "legacy")]
#[test]
fn t23_c_the_end_of_a_withdrawal_at_other_terms_is_the_papers_to_the_sompi() {
    let w = world();
    let owner = xk(&w.c);
    let mut r = Rng(0x23_0003);
    let pm = [0i64, 1, 99, 100, 149, 150, 151, 249, 250, 500, 501, 1_000, 4_999, 9_999, 10_000, 20_000, -1, -249, -250, -251, -500, -10_000, 1 << 40, i64::MAX / 4];
    let pg = [0i64, 1, 7, 50, 99, 100, 249, 333, 1_000, 5_000, 9_999, 10_000, -1, -50, -100, -5_000, 1 << 40, i64::MAX / 8];
    let (mut right, mut wrong, mut none, mut unstated, mut odd_neg_done) = (0, 0, 0, 0, 0);
    let mut kinds = std::collections::BTreeMap::<&str, (u32, u32, u32)>::new();
    for case in 0..240 {
        let (mmr, g) = match r.below(6) {
            0 => (500, 50),
            1 => (pm[r.below(pm.len() as i64) as usize], pg[r.below(pg.len() as i64) as usize]),
            2 => ODD_NEG[r.below(ODD_NEG.len() as i64) as usize],
            3 => ([1i64 << 40, 5_000_000_000_000, i64::MAX / 4, i64::MAX / 3, 777][r.below(5) as usize], [50i64, 1 << 40, i64::MAX / 8, -(1 << 40), 1 << 30][r.below(5) as usize]),
            _ => (pm[r.below(pm.len() as i64) as usize], r.range(-300, 600)),
        };
        let kind = if g < 0 { "g<0" } else if g == 0 { "g=0" } else if mmr < 0 { "mmr<0" } else if mmr < g { "mmr<g" } else if mmr < 3 * g { "mmr<3g" } else if mmr > 1 << 30 || g > 1 << 30 { "huge" } else { "mmr>=3g" };
        let h = w.head(0);
        let small = mmr.abs() > 1 << 30 || g.abs() > 1 << 30;
        let gross = if small { r.range(1, 3) * h.scale / 4 } else { r.range(1, 3_000) * h.scale / 4 };
        let net = r.range(-gross, gross);
        let p = [P10 / 100 * r.range(50, 150), 0, 0, 0];
        let t = t_of(&w, mmr, g);
        let amount0 = r.range(1, 500) * KAS1 / 10;
        // The paper: the worth of the rows at p, what is asked, what the reserve holds after.
        let sc = h.scale as i128;
        let worth = |n: i128| (n / sc) * p[0] as i128 + (n % sc) * (p[0] as i128 / sc) + ((n % sc) * (p[0] as i128 % sc)) / sc;
        let (wn, wg) = (worth((net as i128).abs()), worth(gross as i128));
        let sn = if net < 0 { -wn } else { wn };
        let (rn, rg) = (mmr as i128 + g as i128, rg_up_paper(mmr as i128, g as i128));
        let need = up_paper(wn, rn) + up_paper(wg, rg);
        // The reserve holds so that its equity after the withdrawal is `need` plus `delta`.
        let delta = [-1i128, 0, 1, -5 * KAS1 as i128, 50 * KAS1 as i128][r.below(5) as usize];
        let basis = [0i64, 100 * KAS1, -100 * KAS1][r.below(3) as usize];
        let mut want_held = need + delta + amount0 as i128 - sn + basis as i128;
        if small && (want_held < 1 || want_held > (1i128 << 59)) {
            // (Terms so large that what the reserve is asked is beyond what it can hold: it holds what it likes, and the
            // script's steps are what decide whether it takes a verdict.)
            want_held = 100 * KAS1 as i128;
        }
        if want_held < 1 || want_held > (1i128 << 59) {
            unstated += 1;
            continue;
        }
        let held = want_held as i64;
        let s = Reserve { t, rows: [ReserveRow::of(h, net, gross), ReserveRow::EMPTY, ReserveRow::EMPTY, ReserveRow::EMPTY].into(), owner, held, cooldown: 0, dispute_period: 600, bond_bps: 1_000, sid: [0x5d; 32], basis, called: 0, owed: 0, claims: Default::default(), root: Reserve::root_opened(), dgross: 0 };
        let reserve = OLive { s, value: (s.held + RESERVE_CARRIER) as u64, id: Some(Hash::from_bytes([0x73; 32])), op: op(12), daa: 6_100 };
        let Some((st, d)) = forced_draw(&reserve, amount0, p, owner) else {
            unstated += 1;
            continue;
        };
        // The script's own 64-bit steps for the end.
        let script_fits = (|| {
            let (rn6, rg6) = rates_as_the_scripts(mmr, g)?;
            let w6 = |n: i64| -> Option<i64> { let (sc6, p6) = (h.scale, p[0]); (n / sc6).checked_mul(p6)?.checked_add((n % sc6).checked_mul(p6 / sc6)?)?.checked_add((n % sc6).checked_mul(p6 % sc6)? / sc6) };
            let (wn6, wg6) = (w6(net.abs())?, w6(gross)?);
            up_as_the_script(wn6, rn6)?.checked_add(up_as_the_script(wg6, rg6)?)?;
            let has = held.checked_sub(amount0)?;
            has.checked_add(if net < 0 { -wn6 } else { wn6 })?.checked_sub(basis)?;
            Some(())
        })()
        .is_some();
        let paper_right = held >= amount0 && (held - amount0) as i128 + sn - basis as i128 >= need;
        let model = std::panic::catch_unwind(|| s.draw_end_judged(&d, &owner, T0));
        let taken = end_taken(&w, &reserve, &st, &d);
        let Some((tr, tw)) = taken else {
            unstated += 1;
            continue;
        };
        let e0 = kinds.entry(kind).or_default();
        if script_fits {
            assert_eq!((tr, tw), (paper_right, !paper_right), "case {case} ({kind}): mmr {mmr} g {g}: engine (right, wrong) against the paper: needs {need}, equity after {} (delta {delta})", (held - amount0) as i128 + sn - basis as i128);
            match model {
                Ok(m) => assert_eq!(m, Some(paper_right), "case {case} ({kind}): the model's end against the paper"),
                Err(_) => println!("case {case}: the model PANICS at mmr {mmr} g {g}"),
            }
            if paper_right { right += 1; e0.0 += 1 } else { wrong += 1; e0.1 += 1 }
            if ODD_NEG.contains(&(mmr, g)) {
                odd_neg_done += 1;
            }
        } else {
            assert_eq!((tr, tw), (false, false), "case {case} ({kind}): mmr {mmr} g {g}: a step of the script does not fit and the engine takes a verdict");
            none += 1;
            e0.2 += 1;
        }
    }
    println!("T23 C: the end of a withdrawal: {right} right and {wrong} wrong by the paper (engine agrees to the sompi), {none} with no verdict (a step of the script does not fit; neither is taken), {unstated} not stated; by kind (right, wrong, none): {kinds:?}");
    println!("T23 C: of them {odd_neg_done} on the pairs whose half of the rate on the gross is an odd number below zero (a floor would round it the other way)");
    assert!(right >= 30 && wrong >= 30 && odd_neg_done >= 4, "{right} {wrong} {odd_neg_done}");
}

// ================================================================================================================
// D. KpfBackedOpenLegOption's gate at other terms.

/// What a dated row is asked alone at the price `e`, at the upper rate, with the paper's rate on its gross (and not
/// `reserve::gross_rate_up`, which the other tests read it by).
fn gate_paper(s: &Reserve, row: &Row, e: i64) -> i64 {
    let (_, wg, asked) = s.dated_adds(row, e, false).expect("the row's sums");
    let rg = rg_up_paper(s.t.mmr_bps as i128, s.t.g_bps as i128);
    (asked as i128 + up_paper(wg as i128, rg)) as i64
}

// (Of the 171-byte family, moved to contracts/legacy/ on 7 December 2026.)
#[cfg(feature = "legacy")]
#[test]
fn t23_d_the_dated_rows_gate_at_other_terms_is_the_papers_and_the_models() {
    let w = world();
    let h = w.head(0);
    let (scale, limit) = (h.scale, h.price_max);
    let base = w.bare();
    let committee = w.markets[0].committee_id;
    let enter = w.script("KpfBackedOpenLegOption");
    let f = [KeyUtxo { amount: 100_000 * KAS1 as u64, ..fund(xk(&w.w), 33) }, KeyUtxo { amount: 100_000 * KAS1 as u64, ..fund(xk(&w.w), 34) }];
    let mut r = Rng(0x23_0004);
    let pm = [500i64, 100, 149, 150, 151, 249, 250, 1_000, 4_999, 0, -250];
    let pg = [50i64, 1, 99, 100, 333, 0, -50, 1_000];
    let (mut taken, mut refused, mut second, mut skipped) = (0, 0, 0, 0);
    let mut kinds = std::collections::BTreeMap::<&str, (u32, u32)>::new();
    for case in 0..160 {
        let (mmr, g) = match r.below(4) {
            0 => (500, 50),
            1 => ODD_NEG[r.below(ODD_NEG.len() as i64) as usize],
            _ => (pm[r.below(pm.len() as i64) as usize], pg[r.below(pg.len() as i64) as usize]),
        };
        let kind = if g < 0 { "g<0" } else if g == 0 { "g=0" } else if mmr < 0 { "mmr<0" } else if mmr < g { "mmr<g" } else if mmr < 3 * g { "mmr<3g" } else { "mmr>=3g" };
        let sh = with_terms(&base, &w, t_of(&w, mmr, g));
        let calls = r.below(2) == 0;
        let strike = P10 / 100 * r.range(50, 150);
        let day = T0 + r.range(200_000, 3_000_000);
        let key = key_of(&w, calls, strike, day);
        let (s1, b1) = listed(&w, sh.s, &Ledger::opened(), key);
        let (s1, b1) = listed(&w, s1, &b1, Key { strike: strike + 7, ..key });
        let gross_u = if r.below(4) == 0 { 0 } else { r.range(1, 300) };
        let net_u = if gross_u == 0 { 0 } else { r.range(-gross_u, gross_u) };
        let ent = if gross_u == 0 { 0 } else { r.range(-50, 50) * KAS1 + r.range(0, 99) };
        let (s2, b2) = row_set(s1, &b1, &key, net_u * scale, gross_u * scale, ent);
        let row = b2.row(&key).unwrap();
        let way = if calls { 3 + r.below(2) } else { 5 + r.below(2) };
        let size = r.range(1, 200) * scale + if r.below(3) == 0 { r.range(0, scale - 1) } else { 0 };
        let e = match r.below(5) { 0 => strike, 1 => strike + r.range(-3, 3), _ => P10 / 100 * r.range(60, 140) + r.range(0, 999) };
        let premium = match r.below(4) { 0 => 0, 1 => r.range(0, 99), _ => r.range(0, 3 * KAS1) };
        let leg = XLeg { dir: way, committee: leg_more(0, day, strike, premium), size, entry: e, ..fleg(&w, 0, 1, LONG, e) };
        let entered = leg_entered(&leg, T0);
        let (_, units, basis) = Reserve::book_of_option(&entered).unwrap();
        let with = Row { net: row.net + units, gross: row.gross + size, entered: row.entered + basis, ..row };
        let (need, before) = (gate_paper(&s2, &with, e), gate_paper(&s2, &row, e));
        let free = match r.below(7) { 0 => 0, 1 => need - 1, 2 => need, 3 => need + 1, 4 => r.range(0, need.max(1)), 5 => before, _ => 20_000 * KAS1 };
        let owes = if r.below(3) == 0 { r.range(1, 50) * KAS1 } else { 0 };
        let (holds, owes) = if free >= 0 { (free + owes, owes) } else { (0, -free) };
        let reserve = live(&sh, Reserve { held: holds, owed: owes, ..s2 });
        let expect = free >= need || need <= before;
        let model = reserve.s.entered_d(&b2, &entered, T0);
        assert_eq!(model.is_ok(), expect, "case {case} ({kind}) mmr {mmr} g {g}: the gate of the paper and the model's (way {way}, need {need}, before {before}, free {free})");
        let (as_if, _) = as_if_entered(&reserve.s, &b2, &entered, T0);
        let pos = cov_t(&w, &reserve, &[], 50_000 * KAS1);
        let add = if way % 2 == 0 { Marked::premium_added(&entered).unwrap() } else { r.range(0, 5) * KAS1 };
        let Ok((st, said, _, _)) = pos.s.c_enter(leg, add, 0, &[], T0, pos.value as i64) else {
            skipped += 1;
            continue;
        };
        let b = open_leg_option_state_as(&w.lib, &pos, &reserve, &b2, &enter, SEED, committee, &st, &said, &as_if, w.payer(&w.w, &f)).unwrap();
        let engine = accepted(&b, &w.keys);
        assert_eq!(engine, expect, "case {case} ({kind}) mmr {mmr} g {g}: the engine and the paper (way {way}, size {size}, strike {strike}, entry {e}, row {} over {}, need {need}, before {before}, free {free})", row.net, row.gross);
        let e0 = kinds.entry(kind).or_default();
        if engine {
            taken += 1;
            e0.0 += 1;
            if free < need {
                second += 1;
            }
        } else {
            refused += 1;
            e0.1 += 1;
        }
    }
    println!("T23 D: an option's entry at other terms: {taken} taken ({second} by the second arm), {refused} refused by the gate, {skipped} skipped (the position's side refuses); by kind (taken, refused): {kinds:?}");
    assert!(taken >= 20 && refused >= 20, "{taken} {refused}");
}

// ================================================================================================================
// F. KpfBackedOpenLeg at its deepest path.

/// The entry of `leg` (a futures leg with the fee a unit a day `unit`, `add` coins more) into row `r` of `shard`, at
/// the engine; whether the engine takes it, and whether the model does.
fn entry_at_engine(w: &World, reserve: &OLive<Reserve>, leg: XLeg, unit: i64, add: i64, r: usize) -> Option<(bool, bool)> {
    let f = [KeyUtxo { amount: 100_000 * KAS1 as u64, ..fund(xk(&w.w), 33) }];
    let pos = cov_t(w, reserve, &[], 20_000 * KAS1);
    let (st, said, _, _) = pos.s.c_enter_fee(leg, unit, add, r as i64, &[], T0, pos.value as i64).ok()?;
    let rich = Reserve { held: i64::MAX / 4, ..reserve.s }.entered(&said.leg, r, T0).ok()?;
    let next = Reserve { held: reserve.s.held, ..rich };
    let model = reserve.s.entered(&said.leg, r, T0);
    let b = open_leg_state_as(&w.lib, &pos, reserve, &w.script("KpfBackedOpenLeg"), SEED, w.markets[0].committee_id, &st, &said, &next, w.payer(&w.w, &f)).unwrap();
    Some((accepted(&b, &w.keys), model.is_ok()))
}

/// F. An entry at the path with the most of the stack: four rows of four markets, a leg into the fourth, its fee a
/// unit a day (the optional part of the leg), coins added, at the reserve's upper rate on the gross taken by each of
/// the two branches of the new rule (the half, and the tolerance more), by the first arm of the gate and by the
/// second; and the leg that opens the fourth row of three (the new row's checks). The engine takes each as the
/// model does: no entry runs the script out of its 244 places.
// (Of the 171-byte family, moved to contracts/legacy/ on 7 December 2026.)
#[cfg(feature = "legacy")]
#[test]
fn t23_f_the_entry_still_runs_at_its_deepest_path_with_the_new_rule() {
    let w = world();
    let base = w.bare();
    let scale = w.markets[0].p.scale;
    let sorted: Vec<usize> = (0..4).collect();
    let (mut cases, mut skipped) = (0, 0);
    for (mmr, g) in [(500i64, 50i64), (100, 50), (149, 50), (151, 50), (0, 1), (-500, -200)] {
        let sh = with_terms(&base, &w, t_of(&w, mmr, g));
        // Four rows, one of each market: a long of 40 units in each (net 40, gross 40).
        let rows4: Vec<ReserveRow> = sorted.iter().map(|i| ReserveRow::of(w.head(*i), 40 * scale, 40 * scale)).collect();
        let four = Reserve { rows: [rows4[0], rows4[1], rows4[2], rows4[3]].into(), basis: -4 * 40 * 10 * KAS1, ..sh.s };
        // The leg: market 3, 7 units, a fee a unit a day of 1 sompi, 300 sompi... a thousandth of its entry.
        let long = fleg(&w, 3, 7, LONG, P10);
        let short = fleg(&w, 3, 7, SHORT, P10);
        let unit = P10 / 1_000;
        // First arm: the reserve holds plenty. Second arm: it holds nothing, and the leg is the side that sets off.
        // (The rows are long for the reserve, B: a user's long leg lowers the row's net, a short raises it.)
        for (what, held, leg, add) in [("first arm, short into the row", 5_000 * KAS1, short, 3 * KAS1), ("second arm, a long that lowers the row's net, the reserve holding nothing", 0, long, 2 * KAS1), ("a reserve holding nothing, a short: refused", 0, short, 1)] {
            let reserve = live(&sh, Reserve { held, ..four });
            let Some((taken, model)) = entry_at_engine(&w, &reserve, leg, unit, add, 3) else {
                skipped += 1;
                continue;
            };
            assert_eq!(taken, model, "{what}: mmr {mmr} g {g}: the engine and the model");
            if what.starts_with("first") || what.starts_with("second") {
                assert!(taken, "{what}: mmr {mmr} g {g}: taken");
            } else {
                assert!(!taken, "{what}: mmr {mmr} g {g}: refused");
            }
            cases += 1;
        }
        // Three rows and the leg opens the fourth: a new row of its own market.
        let rows3 = Reserve { rows: [rows4[0], rows4[1], rows4[2], ReserveRow::EMPTY].into(), basis: -3 * 40 * 10 * KAS1, ..sh.s };
        let reserve = live(&sh, Reserve { held: 5_000 * KAS1, ..rows3 });
        let Some((taken, model)) = entry_at_engine(&w, &reserve, long, unit, 3 * KAS1, 3) else {
            skipped += 1;
            continue;
        };
        assert_eq!(taken, model, "a new fourth row: mmr {mmr} g {g}");
        assert!(taken, "a new fourth row: mmr {mmr} g {g}: taken");
        cases += 1;
    }
    println!("T23 F: {cases} entries at the engine (four rows and a new fourth row, a fee a unit a day, coins added), {skipped} skipped where the position's side refuses the terms: each is the model's, and the first arm, the second arm and the refused are as they should be");
    assert!(cases >= 10, "{cases}");
}

// ================================================================================================================
// E. S1: what a reserve that held its upper requirement holds after legs leave.

use kpf_protocol::backed::{CSaid, ALL, KIND_C_LEG_CLOSE};

fn entered_legs(legs: &[XLeg], t: i64) -> Vec<XLeg> {
    legs.iter().map(|l| leg_entered(l, t)).collect()
}
fn out_of<'a>(sg: &'a OSigned, spk: &kaspa_consensus_core::tx::ScriptPublicKey) -> (usize, u64) {
    let k = sg.tx.outputs.iter().position(|o| &o.script_public_key == spk).expect("the output");
    (k, sg.tx.outputs[k].value)
}
/// A position of the reserve's holder's own (both keys the owner's) with one leg, as an output stands on the chain.
fn own_pos(w: &World, reserve: &OLive<Reserve>, legs: &[XLeg], coins: i64, n: u8) -> OLive<Position> {
    let x = cov_t(w, reserve, legs, coins);
    OLive { s: Position { a_key: xk(&w.c), ..x.s.clone() }, op: op(n), ..x }
}

/// The leg `leg` (booked in the reserve) leaves by its own statement at the price `price`, stated and settled at the
/// engine, its note applied to the reserve at the engine: the reserve after.
fn leave_leg(w: &World, reserve: &OLive<Reserve>, leg: XLeg, price: i64, n: u8) -> OLive<Reserve> {
    let pos = own_pos(w, reserve, &entered_legs(&[leg], T0 - 400), 800 * KAS1, n);
    let fc = [fund(xk(&w.c), 33)];
    let (b, st, _, o) = backed_state(&w.lib, &pos, &w.script("KpfStmtState"), KIND_C_LEG_CLOSE, 0, ALL, &[price], T0, xk(&w.c), w.payer(&w.c, &fc)).expect("the statement of the leaving");
    let sg = signed("a leaving stated", &b, &w.keys);
    let live_st = nth(&sg, 0, st, 6_510);
    let b = stated_apply(&w.lib, &live_st, &w.script("KpfStmtApply"), w.payer(&w.c, &fc)).expect("settled");
    let sg = signed("a leaving settled", &b, &w.keys);
    let note = o.note.clone().expect("the note that the leg left");
    let k = out_of(&sg, &hash_spk(&w.lib, &note.hash())).0;
    let nl = nth(&sg, k, note, 6_600);
    let ff = [fund(xk(&w.f), 36)];
    let (b, next, claim) = apply_left_called(&w.lib, reserve, &nl, NOTE_LEFT, 0, &w.script(left_script_on(&reserve.s, nl.s.legs.len())), w.payer(&w.f, &ff)).expect("the note applied");
    signed("the note applied", &b, &w.keys);
    assert!(claim.is_none(), "an uncalled reserve pays what it holds or owes it: the claim is of the first class and the reserve pays");
    OLive { s: next, value: (next.held + RESERVE_CARRIER) as u64, ..reserve.clone() }
}

/// The prices of the rows of `s`, a price for each market (by the markets of the tests, 0 to 3).
fn p_for(w: &World, s: &Reserve, by_market: &[(usize, i64)]) -> [i64; 4] {
    let mut p = [0i64; 4];
    for (k, row) in s.rows.iter().enumerate() {
        for (i, price) in by_market {
            if row.key.market == w.head(*i).key.market && row.scale != 0 {
                p[k] = *price;
            }
        }
    }
    p
}

fn slack(s: &Reserve, p: [i64; 4]) -> (i64, i64, i64) {
    let (e, l) = (s.equity(&p).unwrap(), s.level(&p, false).unwrap());
    (e, l, e - l)
}

/// E1. The claim of S1 at the engine, for a leaving of the LONG side of a set-off pair and of the SHORT, at the withdrawal's
/// price and at another within the tolerance (and a percent), one side and the other. The pair: the owner's long of
/// 1,000 units entered at 12.935 and short of 1,000 entered at 13.065, beside a user's long of 5; the reserve withdrawn
/// to its upper requirement at 13. Each leaving is stated, settled and its note applied at the engine; the reserve
/// after is the one the engine wrote.
// (Of the 171-byte family, moved to contracts/legacy/ on 7 December 2026.)
#[cfg(feature = "legacy")]
#[test]
fn t23_e1_one_side_of_a_pair_leaving_at_the_draws_price_and_at_others() {
    let w = world();
    let base = w.bare();
    let p13 = P10 * 13 / 10;
    let (lo, hi) = (p13 / 1_000 * 995, p13 / 1_000 * 1_005);
    let (user, own_long, own_short) = (fleg(&w, 0, 5, LONG, P10), fleg(&w, 0, 1_000, LONG, lo), fleg(&w, 0, 1_000, SHORT, hi));
    let ledger = base.s.booked(&user).unwrap().booked(&own_long).unwrap().booked(&own_short).unwrap();
    let hedged = Reserve { held: 3_000 * KAS1, cooldown: 0, ..ledger };
    let p = p_for(&w, &hedged, &[(0, p13)]);
    let can = hedged.draw_max(&p);
    let drawn = Reserve { held: hedged.held - can, ..hedged };
    let (eq0, up0) = (drawn.equity(&p).unwrap(), drawn.requirement(&p).unwrap());
    assert_eq!(eq0, up0, "the reserve holds its upper requirement exactly");
    let live0 = OLive { s: drawn, value: (drawn.held + RESERVE_CARRIER) as u64, ..base.clone() };
    println!("T23 E1: the hedged reserve holds its upper requirement {} KAS at 13 (lower level {} KAS)", up0 / KAS1, drawn.level(&p, false).unwrap() / KAS1);
    let prices = [("-1 %", p13 / 100 * 99), ("-0.5 %", lo), ("the withdrawal's price", p13), ("+0.5 %", hi), ("+1 %", p13 / 100 * 101)];
    let mut rows = vec![];
    for (side, leg) in [("short", own_short), ("long", own_long)] {
        for (pn, a) in prices {
            let after = leave_leg(&w, &live0, leg, a, 82);
            let (eq_d, low_d, s_d) = slack(&after.s, p);
            let pa = p_for(&w, &after.s, &[(0, a)]);
            let (eq_a, low_a, s_a) = slack(&after.s, pa);
            println!("T23 E1: the {side} leaves at {pn} ({a}): at the withdrawal's price equity {} lower {} slack {} KAS; at its own price equity {} lower {} slack {} KAS; call due at the withdrawal's price: {}, at its own: {}", eq_d / KAS1, low_d / KAS1, s_d / KAS1, eq_a / KAS1, low_a / KAS1, s_a / KAS1, after.s.call_due(&p), after.s.call_due(&pa));
            rows.push((side, pn, a, s_d, s_a, after.s.call_due(&p), after.s.call_due(&pa)));
        }
    }
    // The claim, at the same price: holds for either side.
    for r in rows.iter().filter(|r| r.1 == "the withdrawal's price") {
        assert!(r.3 >= 0 && !r.5, "the {} leaving at the withdrawal's price: slack {} (call due {})", r.0, r.3, r.5);
    }
    // At another price the claim is not made. The numbers: the side that leaves gains or loses the move of the price
    // from the withdrawal's. The reserve is below its lower level at the withdrawal's price when the leaving user gained more.
    let below: Vec<_> = rows.iter().filter(|r| r.3 < 0).map(|r| (r.0, r.1, r.3 / KAS1)).collect();
    println!("T23 E1: below the lower level at the withdrawal's price after a leaving at another price: {below:?}");
}

/// E2. Several rows, in any order: two markets, each a set-off pair of 1,000 units (and a user's leg in the first);
/// the reserve withdrawn to its upper requirement at the prices of both; the four legs leave one after another by their
/// own statements at the withdrawal's prices, in six orders; after each the reserve is at or above its lower level and
/// no call is due. Every statement, settlement and note at the engine. And a row not set off (a long of 1,000
/// against a short of 400): the short leaves, then the long; the long first.
// (Of the 171-byte family, moved to contracts/legacy/ on 7 December 2026.)
#[cfg(feature = "legacy")]
#[test]
fn t23_e2_several_rows_legs_leaving_in_any_order_at_the_draws_prices() {
    let w = world();
    let base = w.bare();
    let p13 = P10 * 13 / 10;
    let (lo, hi) = (p13 / 1_000 * 995, p13 / 1_000 * 1_005);
    let user = fleg(&w, 0, 5, LONG, P10);
    let legs = [("long0", fleg(&w, 0, 1_000, LONG, lo)), ("short0", fleg(&w, 0, 1_000, SHORT, hi)), ("long1", fleg(&w, 1, 1_000, LONG, lo)), ("short1", fleg(&w, 1, 1_000, SHORT, hi))];
    let mut ledger = base.s.booked(&user).unwrap();
    for (_, l) in &legs {
        ledger = ledger.booked(l).unwrap();
    }
    let hedged = Reserve { held: 6_000 * KAS1, cooldown: 0, ..ledger };
    let by = [(0usize, p13), (1usize, p13)];
    let p = p_for(&w, &hedged, &by);
    let drawn = Reserve { held: hedged.held - hedged.draw_max(&p), ..hedged };
    assert_eq!(drawn.equity(&p).unwrap(), drawn.requirement(&p).unwrap());
    let live0 = OLive { s: drawn, value: (drawn.held + RESERVE_CARRIER) as u64, ..base.clone() };
    let orders: [[usize; 4]; 6] = [[1, 3, 0, 2], [0, 2, 1, 3], [1, 0, 3, 2], [3, 1, 2, 0], [0, 3, 1, 2], [2, 1, 3, 0]];
    let mut worst = i64::MAX;
    for (oi, order) in orders.iter().enumerate() {
        let mut cur = live0.clone();
        let mut line = vec![];
        for (step, k) in order.iter().enumerate() {
            cur = leave_leg(&w, &cur, legs[*k].1, if legs[*k].0.ends_with('0') { p13 } else { p13 }, 82 + step as u8);
            let (e, l, s) = slack(&cur.s, p_for(&w, &cur.s, &by));
            assert!(s >= 0 && !cur.s.call_due(&p_for(&w, &cur.s, &by)), "order {order:?}, after {}: equity {e} lower {l}", legs[*k].0);
            worst = worst.min(s);
            line.push(format!("{} {}", legs[*k].0, s / KAS1));
        }
        println!("T23 E2: order {oi}: slack in KAS after each leaving: {}", line.join(", "));
    }
    println!("T23 E2: the least slack over six orders of four leavings: {} sompi", worst);
}

/// E3. A dated row beside, at the model (the engine runs the pieces in the tests of reviews T17 to T19; the reserve
/// after a leaving with a tree of dated rows is `left_d`'s, and the call's verdict is `call_trace_end_judged` over
/// `traced_with`): the clearing side holds 50 calls of a day to come at the money, beside the set-off pair of E1;
/// withdrawn to the upper requirement (trace of the withdrawal with the dated row's part); one side of the pair leaves at the
/// withdraw's price; is a call due (over the call's own trace, the tolerance in the reserve's favour and the lower
/// rates), and by how much does the reserve hold more than the least it needs to be not due?
// (Of the 171-byte family, moved to contracts/legacy/ on 7 December 2026.)
#[cfg(feature = "legacy")]
#[test]
fn t23_e3_a_dated_row_beside_the_pair() {
    let w = world();
    let base = w.bare();
    let p13 = P10 * 13 / 10;
    let (lo, hi) = (p13 / 1_000 * 995, p13 / 1_000 * 1_005);
    let owner = xk(&w.c);
    let (user, own_long, own_short) = (fleg(&w, 0, 5, LONG, P10), fleg(&w, 0, 1_000, LONG, lo), fleg(&w, 0, 1_000, SHORT, hi));
    let scale = w.markets[0].p.scale;
    let day = T0 + 1_000_000;
    let mut report = vec![];
    for (what, net_units, strike) in [("no dated row", 0i64, p13), ("50 calls held at the money", 50, p13), ("50 calls written at the money", -50, p13), ("50 calls held deep in the money", 50, p13 / 2)] {
        let key = key_of(&w, true, strike, day);
        let (s1, b1) = listed(&w, base.s, &Ledger::opened(), key);
        let (s2, b2) = if net_units == 0 { (s1, b1) } else { row_set(s1, &b1, &key, net_units * scale, net_units.abs() * scale, 20 * KAS1) };
        let ledger = s2.booked(&user).unwrap().booked(&own_long).unwrap().booked(&own_short).unwrap();
        let hedged = Reserve { held: 3_000 * KAS1, cooldown: 0, ..ledger };
        let p = [p13, 0, 0, 0];
        // The most the owner withdraws: the largest amount whose trace is right.
        let right = |s: &Reserve, b: &Ledger, a: i64| -> bool {
            let d = Draw { amount: a, prices: p.into() };
            s.traced_with(b, &d, false, T0).is_some_and(|t| s.draw_trace_end_judged(&t, &owner, T0) == Some(true))
        };
        assert!(right(&hedged, &b2, 1), "{what}: the reserve can be withdrawn from");
        let (mut l, mut h) = (1i64, hedged.held);
        while l < h {
            let m = l + (h - l + 1) / 2;
            if right(&hedged, &b2, m) { l = m } else { h = m - 1 }
        }
        let drawn = Reserve { held: hedged.held - l, ..hedged };
        assert!(!right(&drawn, &b2, 1), "{what}: withdrawn to the upper requirement");
        let live0 = OLive { s: drawn, value: (drawn.held + RESERVE_CARRIER) as u64, ..base.clone() };
        let due = |s: &Reserve, b: &Ledger, held_out: i64| -> bool {
            let t = s.traced_with(b, &Draw { amount: 0, prices: p.into() }, true, T0).expect("the call's trace");
            s.call_trace_end_judged(&t, T0, held_out).map_or(false, |x| x.0)
        };
        // (What is least the reserve holds not to be due: bisect on its coins.)
        let least_not_due = |s: &Reserve, b: &Ledger| -> i64 {
            let (mut l, mut h) = (0i64, 1i64 << 50);
            while l < h {
                let m = l + (h - l) / 2;
                let t = Reserve { held: m, ..*s };
                if due(&t, b, m + RESERVE_CARRIER) { l = m + 1 } else { h = m }
            }
            l
        };
        assert!(!due(&drawn, &b2, drawn.held + RESERVE_CARRIER), "{what}: not due before");
        let before = drawn.held - least_not_due(&drawn, &b2);
        for (side, leg) in [("short", own_short), ("long", own_long)] {
            let pos = own_pos(&w, &live0, &entered_legs(&[leg], T0 - 400), 800 * KAS1, 82);
            let (_, _, o) = pos.s.c_state(KIND_C_LEG_CLOSE, 0, ALL, &[p13], T0, pos.value as i64, owner).expect("the statement of the leaving");
            let note = o.note.clone().unwrap();
            let (after, books_after, _, _, claim) = drawn.left_d_class(&b2, &note, kpf_protocol::reserve::NOTE_LEFT, 0, note.value()).expect("the note applied");
            assert!(claim.is_none());
            let slack = after.held - least_not_due(&after, &books_after);
            report.push((what, side, before / KAS1, slack / KAS1, due(&after, &books_after, after.held + RESERVE_CARRIER)));
        }
    }
    for r in &report {
        println!("T23 E3: {}: the {} leaves at the withdrawal's price: before it the reserve holds {} KAS above the least not to be called; after it {} KAS (due: {})", r.0, r.1, r.2, r.3, r.4);
    }
    assert!(report.iter().all(|r| !r.4), "{report:?}");
    let below: Vec<_> = report.iter().filter(|r| r.3 < 0).collect();
    println!("T23 E3: the reserve is below the least not to be called after a leaving in {} of {}: {below:?}", below.len(), report.len());
}

/// E1b. The same at the pure case: a set-off pair entered at the price the reserve is withdrawn at (no gain or loss in it
/// to give slack), nothing else in the books. The reserve is withdrawn to its upper requirement at 13; one side leaves, by
/// its own statement, at the engine, at the withdrawal's price, and at a price within the tolerance (0.5 %) of it, and
/// within twice the tolerance of it (a withdrawal at one edge of the committee's price and a leaving at the other).
/// For each: the reserve's equity less its lower level at the withdrawal's price, at the leaving's own price, and whether a
/// call is due at either (`call_due`: the call's price is moved the tolerance in the reserve's favour).
// (Of the 171-byte family, moved to contracts/legacy/ on 7 December 2026.)
#[cfg(feature = "legacy")]
#[test]
fn t23_e1b_a_pair_entered_at_the_draws_price_and_one_side_leaving_at_a_price_within_the_tolerance() {
    let w = world();
    let base = w.bare();
    let p13 = P10 * 13 / 10;
    let (own_long, own_short) = (fleg(&w, 0, 1_000, LONG, p13), fleg(&w, 0, 1_000, SHORT, p13));
    let ledger = base.s.booked(&own_long).unwrap().booked(&own_short).unwrap();
    let hedged = Reserve { held: 3_000 * KAS1, cooldown: 0, ..ledger };
    let p = p_for(&w, &hedged, &[(0, p13)]);
    let drawn = Reserve { held: hedged.held - hedged.draw_max(&p), ..hedged };
    assert_eq!(drawn.equity(&p).unwrap(), drawn.requirement(&p).unwrap());
    let live0 = OLive { s: drawn, value: (drawn.held + RESERVE_CARRIER) as u64, ..base.clone() };
    println!("T23 E1b: the pair 1,000 against 1,000 units entered at 13: the reserve holds its upper requirement {} KAS (the lower level of the pair {} KAS)", drawn.requirement(&p).unwrap() / KAS1, drawn.level(&p, false).unwrap() / KAS1);
    let mut table = vec![];
    for (side, leg) in [("short", own_short), ("long", own_long)] {
        for (pn, a) in [("the withdrawal's price", p13), ("+0.5 %", p13 / 1_000 * 1_005), ("-0.5 %", p13 / 1_000 * 995), ("+1 %", p13 / 100 * 101), ("-1 %", p13 / 100 * 99)] {
            let after = leave_leg(&w, &live0, leg, a, 82);
            let (eq_d, low_d, s_d) = slack(&after.s, p);
            let pa = p_for(&w, &after.s, &[(0, a)]);
            let (_, _, s_a) = slack(&after.s, pa);
            let (due_d, due_a) = (after.s.call_due(&p), after.s.call_due(&pa));
            println!("T23 E1b: the {side} leaves at {pn}: at the withdrawal's price equity {} lower {} -> slack {} sompi; at its own price slack {} sompi; call due at the withdrawal's price {due_d}, at its own {due_a}", eq_d / KAS1, low_d / KAS1, s_d, s_a);
            table.push((side, pn, s_d, s_a, due_d, due_a));
        }
    }
    // At the same price the claim holds (the slack is the 0.01 % the rate leaves: 1.3 KAS here).
    for r in table.iter().filter(|r| r.1 == "the withdrawal's price") {
        assert!(r.2 >= 0 && !r.4, "{r:?}");
    }
    let below = table.iter().filter(|r| r.2 < 0 || r.3 < 0).count();
    let due = table.iter().filter(|r| r.4 || r.5).count();
    println!("T23 E1b: of {} leavings {below} leave the reserve below its lower level (at the withdrawal's price or at the leaving's own), {due} make a call due", table.len());
}
