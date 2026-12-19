//! Review T39 at the engine: the position with a switch a side (249 bytes) as built at 7b85453
//! (docs/DESIGN-RESERVE-EITHER-SIDE.md, section 9 and its "As built" sections). The scripts run in the rusty-kaspa
//! engine by the builders of `either_build`, as `either_engine.rs` runs them; the harness below is that file's.
//!
//! A test that shows a fault asserts the faulty behaviour as found and says "to turn when corrected".

use std::cell::RefCell;

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint, UtxoEntry};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_build::{self as tb};
use kpf_protocol::cite;
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::{blake2b, sign_price, Attestation, CommitteeParams, EpochTable, Member, SignedPrice, EMPTY_TABLE};
use kpf_protocol::cross::{XTerms, SIDE_A, SIDE_B};
use kpf_protocol::either::*;
use kpf_protocol::either_build::{self as eb, Behind};
use kpf_protocol::oracle_build::{OBuilt, OLive, OPlan, OSigned};
use kpf_protocol::reserve::Reserve;
use kpf_protocol::thin_build::{self as thb, hash_spk, Anchor, Cited, LibScript, Payer};
use kpf_protocol::tx::{KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
/// 10 KAS a unit.
const P10: i64 = 1_000_000_000;
const T0: i64 = 6_500;
const LANDED: u64 = 6_510;
const DISPUTED: u64 = 6_520;

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x39;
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
    w: Keypair,
    members: [Keypair; 3],
    keys: KeySet,
    lib: [u8; 32],
    scripts: Vec<LibScript>,
    oid: Hash,
    cid: Hash,
    market: CMarket,
    table: OLive<EpochTable>,
    chain: RefCell<Vec<(Hash, Hash)>>,
}

impl W {
    fn script(&self, name: &str) -> LibScript {
        self.scripts.iter().find(|s| s.s == name).cloned().unwrap_or_else(|| panic!("{name}"))
    }
    fn takes(&self) -> (LibScript, LibScript) {
        let v: Vec<&LibScript> = self.scripts.iter().filter(|s| s.s == "KpfResTakeLeg").collect();
        (v[0].clone(), v[1].clone())
    }
    fn payer<'a>(&self, who: &Keypair, funds: &'a [KeyUtxo]) -> Payer<'a> {
        Payer { funds, change_to: xk(who), rate: MIN_FEE_RATE }
    }
    fn tpl(&self) -> BilateralTerms {
        BilateralTerms { t: terms(), market: self.market.id(), committee: self.market.committee_id, scale: SC, price_max: self.market.p.price_max, dispute_period: 600, bond_bps: 1_000 }
    }
    fn who_of(&self, key: &[u8; 32]) -> &Keypair {
        [&self.a, &self.b, &self.c, &self.f, &self.w].into_iter().find(|k| xk(k) == *key).expect("a key of the world")
    }
    /// The committee's price of the market for `T0`, written as a note and accepted by a chain block: its citation.
    fn cited(&self, price: i64) -> Cited {
        let market = self.market.id();
        let signed: Vec<SignedPrice> = self.members.iter().map(|k| sign_price(k, &self.cid.as_bytes(), &market, T0, price)).collect();
        let att = Attestation::collect(&self.table.s, &self.cid.as_bytes(), &market, T0, &signed).expect("a quorum");
        let funds = vec![fund_at(xk(&self.f), 90, 6_000)];
        let (b, note) = thb::price_write(&self.lib, &self.script("KpfPriceWrite"), (&self.table, &att), xk(&self.f), self.payer(&self.f, &funds)).expect("a note");
        let s = b.sign(&self.keys).expect("the note's transaction");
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
    world_of(&tb::bilateral_lib_names())
}

/// The world on a library of the live forms written before 8 December 2026 (`bilateral_lib_names_before`: with the 171
/// family's fifty-seven and the eight shared scripts no live object reaches).
fn world_before() -> W {
    world_of(&tb::bilateral_lib_names_before())
}

fn world_of(names: &[&'static str]) -> W {
    let (a, b, c, f, w) = (kp(1), kp(2), kp(3), kp(9), kp(5));
    let members = [kp(101), kp(102), kp(103)];
    let mut keys = KeySet::new();
    for k in [&a, &b, &c, &f, &w] {
        keys.add_keypair(*k);
    }
    let cid = Hash::from_bytes([0x53; 32]);
    let market = CMarket::testnet(cid.as_bytes(), [0xc0; 32]);
    let rp = CommitteeParams::testnet();
    let mut table = EMPTY_TABLE;
    for (i, wt) in [30i64, 22, 15].iter().enumerate() {
        table[i] = Member { key: xk(&members[i]), weight: wt * KAS };
    }
    let table = OLive { s: EpochTable { members: table, total: 67 * KAS, from: 6_000, until: 9_000, quorum_bps: rp.quorum_bps, spread_bps: rp.spread_bps, pay: [0; 32] }, value: KAS as u64, id: Some(cid), op: op(20), daa: 6_000 };
    let funds = vec![KeyUtxo { amount: 2_000 * KAS as u64, ..fund_at(xk(&f), 1, 6_000) }];
    let (g, lib) = tb::bilateral_lib_genesis_of(names, 1, 11 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = eb::either_lib_scripts(&gs.tx, 6_000);
    W { a, b, c, f, w, members, keys, lib, scripts, oid: Hash::from_bytes([0x52; 32]), cid, market, table, chain: RefCell::new(vec![]) }
}

fn nth<T>(sg: &OSigned, i: usize, s: T, daa: u64) -> OLive<T> {
    let o = &sg.tx.outputs[i];
    OLive { s, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: i as u32 }, daa }
}
fn find<T: 'static>(w: &W, sg: &OSigned, h: &[u8; 32], s: T, daa: u64) -> OLive<T> {
    let spk = hash_spk(&w.lib, h);
    let i = sg.tx.outputs.iter().position(|o| o.script_public_key == spk).expect("the object is written");
    let o = nth(sg, i, s, daa);
    saw(&o);
    o
}

// (Review IR5-3: a side's own close whose note asks the other side's reserve more than the position holds shows that
// reserve. The helpers show it as they last wrote it: the engine reads the state shown, and its bond counts what that
// state holds.)
thread_local! {
    static SEEN: RefCell<std::collections::HashMap<[u8; 32], OLive<Reserve>>> = RefCell::new(std::collections::HashMap::new());
}
/// A reserve a helper wrote, kept as the last of its id.
fn saw<T: 'static>(o: &OLive<T>) {
    if let Some(r) = (o as &dyn std::any::Any).downcast_ref::<OLive<Reserve>>() {
        SEEN.with(|m| m.borrow_mut().insert(r.s.sid, r.clone()));
    }
}
/// The reserve of id `sid` as a helper last wrote it.
fn seen(sid: &[u8; 32]) -> Option<OLive<Reserve>> {
    SEEN.with(|m| m.borrow().get(sid).cloned())
}
/// `Either::ends_by`, showing the note's reserve as last written where the end must (review IR5-3).
fn ends_seen(pos: &Either, kind: i64, side: i64, a: &[i64], t0: i64, held: i64) -> kpf_protocol::error::Result<(Statement, PosWithdraw, EitherEnd)> {
    match pos.end_shows(kind, side, a, t0, held).and_then(|ns| seen(&pos.sid_of(ns))) {
        Some(r) => pos.ends_by_shown(kind, side, a, t0, held, &r.s),
        None => pos.ends_by(kind, side, a, t0, held),
    }
}
/// `either_build::end_behind_at`, showing the note's reserve as last written where the end must (review IR5-3).
#[allow(clippy::too_many_arguments)]
fn end_built(lib: &[u8; 32], pos: &OLive<Either>, script: &LibScript, kind: i64, side: i64, a: &[i64], t0: i64, p: Payer) -> kpf_protocol::error::Result<(OBuilt, Statement, PosWithdraw, EitherEnd)> {
    match pos.s.end_shows(kind, side, a, t0, pos.value as i64).and_then(|ns| seen(&pos.s.sid_of(ns))) {
        Some(r) => eb::end_behind_shown(lib, pos, &r, script, kind, side, a, t0, p),
        None => eb::end_behind_at(lib, pos, script, kind, side, a, t0, p),
    }
}
/// `either_build::end_behind` (every leg at `a`), as `end_built`.
#[allow(clippy::too_many_arguments)]
fn end_built1(lib: &[u8; 32], pos: &OLive<Either>, script: &LibScript, kind: i64, side: i64, a: i64, t0: i64, p: Payer) -> kpf_protocol::error::Result<(OBuilt, Statement, PosWithdraw, EitherEnd)> {
    end_built(lib, pos, script, kind, side, &vec![a; pos.s.x.legs.len()], t0, p)
}

#[derive(Debug)]
enum No {
    Builder(String),
    Engine(Vec<usize>),
}
fn run(b: &OBuilt, keys: &KeySet) -> Result<OSigned, No> {
    let sg = b.sign(keys).map_err(|e| No::Builder(e.to_string()))?;
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    if v.is_ok() {
        Ok(sg)
    } else {
        Err(No::Engine((0..sg.tx.inputs.len()).filter(|i| !v.input_ok(*i)).collect()))
    }
}
fn ok(what: &str, b: &OBuilt, keys: &KeySet) -> OSigned {
    run(b, keys).unwrap_or_else(|e| panic!("{what}: {e:?}"))
}
fn refused_at(what: &str, b: &OBuilt, keys: &KeySet, i: usize) {
    match run(b, keys) {
        Err(No::Engine(inputs)) => assert!(inputs.contains(&i), "{what}: refused at {inputs:?}, not at {i}"),
        Err(No::Builder(m)) => panic!("{what}: the builder, not the engine, refused it: {m}"),
        Ok(_) => panic!("{what}: ACCEPTED"),
    }
}
/// Input `i`, an object, made the object of the state `h`.
fn set_object(w: &W, b: &OBuilt, i: usize, h: &[u8; 32]) -> OBuilt {
    let mut c = b.clone();
    let redeem = kpf_protocol::thin_artifacts::kit().object(&w.lib, h);
    c.entries[i] = UtxoEntry::new(c.entries[i].amount, kaspa_txscript::pay_to_script_hash_script(&redeem), c.entries[i].block_daa_score, false, c.entries[i].covenant_id);
    match &mut c.plans[i] {
        OPlan::Contract { redeem: r, .. } => *r = redeem,
        _ => panic!("input {i} is not an object"),
    }
    c
}
fn paid_to(sg: &OSigned, key: &[u8; 32]) -> u64 {
    sg.tx.outputs.iter().filter(|o| o.script_public_key == kpf_protocol::tx::p2pk_spk(key)).map(|o| o.value).sum()
}

// ---------------------------------------------------------------- the steps

struct Opened {
    r: OLive<Reserve>,
    seed: [u8; 32],
}

fn open(w: &W, owner: &Keypair, held: i64, n: u32) -> Opened {
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let f = coin(owner, n);
    let (b, r) = eb::reserve_open_bilateral(&w.lib, &anchor, &w.script("KpfResOpenBilateral"), terms(), w.tpl().committee, xk(owner), held, 1_000, w.payer(owner, &f)).expect("an opening");
    let sg = ok("a reserve opened", &b, &w.keys);
    Opened { r: find(w, &sg, &r.hash(), r, 6_000), seed: thb::reserve_seed(&anchor) }
}

#[allow(clippy::too_many_arguments)]
fn order(w: &W, owner: &Keypair, r: Option<&Opened>, way: i64, units: i64, limit: i64, margin: i64) -> EitherOrder {
    EitherOrder {
        tpl: known(w.tpl().bytes()),
        owner: xk(owner),
        sid: r.map(|o| o.r.s.sid).unwrap_or(NONE),
        direction: way + TAKES_BEHIND,
        left: units,
        price: limit,
        margin: if r.is_some() { margin.max(BEHIND_LEAST) } else { margin },
        tip: 0,
        counter_margin: 0,
        margin_cap: 0,
        min_fill: 0,
        expiry: 0,
        fee: 0,
        first: 0,
        seed: [0; 8],
    }
}


// (The exposure rule, docs/RESEARCH-RESERVE-EXPOSURE.md: an order behind a reserve shows its terms whole at its
// placement. The terms of each order this file makes, kept by their hash.)
thread_local! {
    static TERMS: std::cell::RefCell<std::collections::HashMap<[u8; 32], Vec<u8>>> = std::cell::RefCell::new(Default::default());
}
/// The hash of the terms `b`, kept so that a placement shows them.
fn known(b: Vec<u8>) -> [u8; 32] {
    let h = kpf_protocol::committee::blake2b(&b);
    TERMS.with(|m| m.borrow_mut().insert(h, b));
    h
}
/// The terms of the hash `h`, whole where this file made them.
fn shown(h: &[u8; 32]) -> Vec<u8> {
    TERMS.with(|m| m.borrow().get(h).cloned()).unwrap_or_else(|| h.to_vec())
}

fn place(w: &W, o: &EitherOrder, n: u32) -> OLive<EitherOrder> {
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let who = w.who_of(&o.owner);
    let f = coin(who, n);
    let b = eb::place_behind(&w.lib, &anchor, &w.script("KpfOrderPlace"), o, &shown(&o.tpl), w.payer(who, &f)).expect("a placement");
    let sg = ok("an order placed", &b, &w.keys);
    find(w, &sg, &o.hash(), *o, 6_000)
}

struct Entered {
    pos: OLive<Either>,
    ra: Option<OLive<Reserve>>,
    rb: Option<OLive<Reserve>>,
}

#[allow(clippy::too_many_arguments)]
fn enter(w: &W, long: &OLive<EitherOrder>, short: &OLive<EitherOrder>, a: Option<&Opened>, b: Option<&Opened>, n: i64, x: i64, k: u32) -> Entered {
    let (t1, t2) = w.takes();
    let ba = a.map(|o| Behind { reserve: &o.r, seed: o.seed, row: 0, take: &t1 });
    let bb = b.map(|o| Behind { reserve: &o.r, seed: o.seed, row: 0, take: if a.is_some() { &t2 } else { &t1 } });
    let f = coin(&w.f, k);
    let (bt, mb) = eb::match_behind(&w.lib, &w.tpl(), long, short, ba.as_ref(), bb.as_ref(), &w.script("KpfOrderMatchBehind"), n, x, w.payer(&w.f, &f)).expect("a match");
    let sg = ok("a match", &bt, &w.keys);
    let pos = find(w, &sg, &mb.m.position.hash(), mb.m.position.clone(), 6_000);
    let ra = mb.a.map(|r| find(w, &sg, &r.hash(), r, 6_000));
    let rb = mb.b.map(|r| find(w, &sg, &r.hash(), r, 6_000));
    Entered { pos, ra, rb }
}

/// The end `kind` on `side` at the price `p`: stated, applied. The note written, the end, the application.
fn end(w: &W, pos: &OLive<Either>, kind: i64, side: i64, p: i64, n: u32) -> (OLive<EitherNote>, EitherEnd, OSigned) {
    let st_key = pos.s.x.key_of(stater_of(kind, side)).unwrap();
    let who = w.who_of(&st_key);
    let f = coin(who, n);
    let (b, st, _, e) = end_built1(&w.lib, pos, &w.script(pos.s.named("KpfBiStateBehind")), kind, side, p, T0, w.payer(who, &f)).expect("a statement");
    let sg = ok("a statement", &b, &w.keys);
    let live = nth(&sg, 0, st, LANDED);
    let f = coin(&w.f, n + 1);
    let sa = ok("a statement applied", &tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.f, &f)).expect("applied"), &w.keys);
    let note = find(w, &sa, &e.note.hash(), e.note, 6_600);
    (note, e, sa)
}

fn apply(w: &W, r: &OLive<Reserve>, note: &OLive<EitherNote>, leg: Option<&kpf_protocol::cross::XLeg>, n: u32) -> (OSigned, Applied, OLive<Reserve>) {
    let f = coin(&w.f, n);
    let legs: Vec<kpf_protocol::cross::XLeg> = leg.into_iter().copied().collect();
    let (b, a) = eb::apply_behind(&w.lib, r, note, &legs, &w.script(eb::payer_of(legs.len())), w.payer(&w.f, &f)).expect("a note applied");
    let sg = ok("a note applied", &b, &w.keys);
    let after = find(w, &sg, &a.reserve.hash(), a.reserve, 6_000);
    (sg, a, after)
}

// ---------------------------------------------------------------- T39-1

/// T39-1 (high), turned: a reserve's owner withdrew, by a statement, coins its claims were owed (`KpfResStateBilateral`
/// and the built `KpfResAnswerWithdraw` read nothing of what it owes). Corrected: no withdrawal is stated on this form,
/// and `KpfResWithdrawBilateral` refuses one while the reserve owes.
///
/// A's reserve (12 KAS) backs A short 10 at 10 against B long in the position, and A long 10 at 10 against C short in
/// the position (20 KAS). At 13 KAS B closes: its note asks 30 KAS; applied, A's reserve pays the leg's floor (5 KAS) at
/// once and owes B a claim of the rest, 25 KAS (rebuild D; was nothing paid and a claim of 30 KAS). C closes: its note
/// brings C's 20 KAS into A's reserve. A's withdrawal is refused while it owes, the statement's twin is out of the
/// library, and B's claim is paid from C's coins.
#[test]
fn t39_1_a_withdrawal_stated_while_claims_are_owed() {
    let w = world();
    let n = 10 * SC;
    let p13 = P10 * 13 / 10;
    let leg = w.tpl().leg(n, P10);
    let oa = open(&w, &w.a, 12 * KAS, 3_900);
    // P1: B long in the position, A short behind its reserve.
    let l1 = place(&w, &order(&w, &w.b, None, 1, n, P10, 20 * KAS), 3_901);
    let s1 = place(&w, &order(&w, &w.a, Some(&oa), 2, n, P10, 0), 3_902);
    let e1 = enter(&w, &l1, &s1, None, Some(&oa), n, P10, 3_903);
    let ra1 = Opened { r: e1.rb.clone().expect("A's reserve"), seed: oa.seed };
    // P2: A long behind the same reserve, C short in the position.
    let l2 = place(&w, &order(&w, &w.a, Some(&ra1), 1, n, P10, 0), 3_904);
    let s2 = place(&w, &order(&w, &w.c, None, 2, n, P10, 20 * KAS), 3_905);
    let e2 = enter(&w, &l2, &s2, Some(&ra1), None, n, P10, 3_906);
    let r = e2.ra.clone().expect("A's reserve after both");
    assert_eq!((r.s.rows[0].net, r.s.rows[0].gross), (0, 2 * n), "hedged: no net, two legs");
    // B closes at 13 (side A of P1, in the position): its note asks 30 KAS of A's reserve.
    let (note1, en1, _) = end(&w, &e1.pos, KIND_POSITION_CLOSE, SIDE_A, p13, 3_910);
    assert_eq!(en1.note.asked, 30 * KAS);
    let (sg1, a1, r1) = apply(&w, &r, &note1, Some(&leg), 3_912);
    let (claim, _) = a1.claim.expect("a claim of the rest");
    assert_eq!(claim.key, xk(&w.b));
    let owed = claim.asked;
    // (Since "The call, written again": the note it cannot pay calls A's reserve. Since rebuild D it pays the leg's
    // floor, 5 KAS, at once, and the rest, 25 KAS, is a claim.)
    assert_eq!((owed, r1.s.owed, a1.paid, r1.s.called), (25 * KAS, 25 * KAS, 5 * KAS, CALLED));
    // C closes at 13 (side B of P2, in the position): C's margin comes into A's reserve.
    let (note2, _, _) = end(&w, &e2.pos, KIND_POSITION_CLOSE, SIDE_B, p13, 3_914);
    let (_, _, r2) = apply(&w, &r1, &note2, Some(&leg), 3_916);
    assert_eq!(r2.s.gross_sum(), 0, "no leg is open");
    assert!(r2.s.held > 20 * KAS, "C's 20 KAS and the least came in: {}", r2.s.held);
    assert_eq!(r2.s.owed, owed, "and B is still owed its claim");
    // The withdrawal at once is refused while it owes (the model and the script).
    assert!(withdrawn(&r2.s, r2.s.held).is_err());
    let f = coin(&w.a, 3_918);
    let forced = eb::withdraw_behind_as(&w.lib, &r2, &w.script("KpfResWithdrawBilateral"), r2.s.held, &Reserve { held: 0, ..r2.s }, w.payer(&w.a, &f)).expect("built");
    refused_at("KpfResWithdrawBilateral of a reserve that owes", &forced, &w.keys, 1);
    // No withdrawal is stated on this form: its twin of the statement is out of the library.
    assert!(!tb::bilateral_lib_names().contains(&"KpfResStateBilateral") && w.scripts.iter().all(|s| s.s != "KpfResStateBilateral"));
    // B's claim is paid from C's coins, in full: its share of a called reserve whose rows are empty, the whole of it,
    // which ends the call.
    let claim_live = find(&w, &sg1, &claim.hash(), claim, 6_000);
    let f = coin(&w.f, 3_920);
    let (b3, sp) = eb::call_pay_behind(&w.lib, &r2, &claim_live, &w.script("KpfResCallPayBilateral"), w.payer(&w.f, &f)).expect("B's share");
    let s3 = b3.sign(&w.keys).expect("signed");
    assert!(kpf_protocol::verify::verify(&s3.tx, &s3.entries).is_ok(), "the share is taken");
    assert_eq!((sp.paid, sp.reserve.owed, sp.reserve.called), (owed, 0, 0), "B is paid its claim whole; the call ends");
}

// ---------------------------------------------------------------- T39-2

/// T39-2 (high), turned: the watch disputed a lying withdrawal at the wrong point (a false price at a row's point, false
/// sums at the end). Corrected: no withdrawal is stated on a reserve of this form, so there is no such lie to dispute.
/// `KpfStmtState` refuses a withdrawal stated on it (its dispute period is nothing: the same statement on the same
/// reserve with a period of 600 is taken), and its twin is out of the library. (The second half, false sums, goes with
/// it: `t39_2b` is gone.)
///
/// Rebuild D: a reserve of this form keeps its level at 36..69 (32 bytes of nothing as opened), where the 171 family
/// keeps the root of its option rows, and that family's builder of a withdrawal (`thin_build::reserve_withdraw`) asks
/// that root of an empty tree. So the control is the reserve with that family's empty tree and a period of 600; the
/// same statement is then built by `thin_build::state_raw` on the reserve of this form, its own state shown (refused),
/// and on the control with a period of nothing, its one difference (refused).
#[test]
fn t39_2_no_withdrawal_is_stated_on_this_form() {
    // (A library written before 8 December 2026: a new one holds no copy of the scripts of the 171 family or of the eight.)
    let w = world_before();
    let oa = open(&w, &w.a, 30 * KAS, 3_930);
    let f = coin(&w.a, 3_931);
    let shown = OLive { s: Reserve { dispute_period: 600, root: Reserve::root_opened(), ..oa.r.s }, ..oa.r.clone() };
    let (b, st, d) = thb::reserve_withdraw(&w.lib, &shown, &w.script("KpfStmtState"), 10 * KAS, [P10, 0, 0, 0], T0, w.payer(&w.a, &f)).expect("a withdrawal stated of a reserve of 600 DAA");
    ok("the same statement on a reserve with a dispute period of 600", &b, &w.keys);
    let said = shown.s.traced(&d, false).expect("a trace").said();
    for (what, r) in [("a withdrawal stated on a reserve of this form", oa.r.s), ("the same, of a period of nothing alone", Reserve { dispute_period: 0, ..shown.s })] {
        let on = OLive { s: r, ..oa.r.clone() };
        let st_r = Statement { position: r.hash(), dispute_period: r.dispute_period, ..st };
        let b = thb::state_raw(&w.lib, &on, &r.fixed_hash(), &r.moving(), &st_r, &said, r.form(), &w.script("KpfStmtState"), w.payer(&w.a, &f)).expect("built");
        refused_at(what, &b, &w.keys, 1);
    }
    for n in ["KpfResStateBilateral", "KpfResVoidWithdrawBilateral"] {
        assert!(!tb::bilateral_lib_names().contains(&n) && w.scripts.iter().all(|s| s.s != n), "{n} is out of the library");
    }
}

// ---------------------------------------------------------------- T39-3

/// T39-3 (high), turned: the withdrawal rule counted a gain against a side in the position at the market, beyond what that side
/// can pay (its margin). A's reserve (150 KAS) backs A long 10 at 10 against B short in the position with the least it
/// may bring (5 KAS, 5 %), and A short 10 at 10 against C long in the position. At 20 KAS (B's loss 100, of which 5 can
/// be paid; nobody but A's key liquidates B) the row nets to nothing and the rule asks only the gross part: A withdraws
/// all but 12.5 KAS at the TRUE price, answered RIGHT, and C's gain of 100 KAS was paid about 13 KAS. Turned: the owner's
/// withdrawal keeps what every unit is worth at the market's limit, and counts no gain; C is paid in full.
#[test]
fn t39_3_a_withdrawal_against_a_gain_the_other_side_cannot_pay() {
    let w = world();
    let n = 10 * SC;
    let p20 = 2 * P10;
    let leg = w.tpl().leg(n, P10);
    let oa = open(&w, &w.a, 150 * KAS, 3_950);
    // P1: A long behind its reserve, B short in the position with 5 KAS (the counter margin asked: the maintenance).
    let l1 = place(&w, &order(&w, &w.a, Some(&oa), 1, n, P10, 0), 3_951);
    let s1 = place(&w, &order(&w, &w.b, None, 2, n, P10, 5 * KAS), 3_952);
    let e1 = enter(&w, &l1, &s1, Some(&oa), None, n, P10, 3_953);
    assert_eq!(e1.pos.s.x.b_margin, 5 * KAS);
    let ra1 = Opened { r: e1.ra.clone().unwrap(), seed: oa.seed };
    // P2: C long in the position, A short behind the same reserve.
    let l2 = place(&w, &order(&w, &w.c, None, 1, n, P10, 20 * KAS), 3_954);
    let s2 = place(&w, &order(&w, &w.a, Some(&ra1), 2, n, P10, 0), 3_955);
    let e2 = enter(&w, &l2, &s2, None, Some(&ra1), n, P10, 3_956);
    let r = e2.rb.clone().expect("A's reserve after both");
    // At 20 the rule of the 171 family would let A take all but the gross part. Refused: the reserve keeps what its
    // twenty units are worth at the market's limit, no gain counted (the model and the script).
    let most = r.s.draw_max([p20, 0, 0, 0]);
    assert!(most > 135 * KAS, "{most}");
    assert!(withdrawn(&r.s, most).is_err());
    let f = coin(&w.a, 3_958);
    let forged = eb::withdraw_behind_as(&w.lib, &r, &w.script("KpfResWithdrawBilateral"), most, &Reserve { held: r.s.held - most, ..r.s }, w.payer(&w.a, &f)).expect("built");
    refused_at("the reviewer's withdrawal of 137.48 KAS at the true price", &forged, &w.keys, 1);
    // C closes at 20: its note asks 100 KAS, and A's reserve pays it in full.
    let (note2, en2, _) = end(&w, &e2.pos, KIND_POSITION_CLOSE, SIDE_A, p20, 3_966);
    assert_eq!(en2.note.asked, 100 * KAS);
    let (sg, a2, _) = apply(&w, &r, &note2, Some(&leg), 3_968);
    assert_eq!((paid_to(&sg, &xk(&w.c)), a2.claim), (100 * KAS as u64, None), "C is paid its whole gain");
}

// ---------------------------------------------------------------- T39-4

/// T39-4 (medium), turned: withdrawals stated back to back held every note of a reserve. Corrected: a withdrawal is
/// never stated on this form; the owner's at once holds nothing. On a market whose limit is 20 KAS a unit, A's reserve
/// of 300 KAS backs A long 10 at 10 (it keeps 100 KAS, the leg's entry): two withdrawals of 10 KAS back to back, and B's note is applied
/// at once after them.
#[test]
fn t39_4_withdrawals_hold_no_note() {
    let mut w = world();
    w.market.p.price_max = 2 * P10;
    let n = 10 * SC;
    let oa = open(&w, &w.a, 300 * KAS, 3_980);
    let long = place(&w, &order(&w, &w.a, Some(&oa), 1, n, P10, 0), 3_981);
    let short = place(&w, &order(&w, &w.b, None, 2, n, P10, 20 * KAS), 3_982);
    let e = enter(&w, &long, &short, Some(&oa), None, n, P10, 3_983);
    let mut r = e.ra.clone().unwrap();
    assert_eq!(kept(&r.s), Some(100 * KAS));
    for k in 0..2u32 {
        let f = coin(&w.a, 3_984 + k);
        let (b, next) = eb::withdraw_behind(&w.lib, &r, &w.script("KpfResWithdrawBilateral"), 10 * KAS, w.payer(&w.a, &f)).expect("a withdrawal at once");
        let sg = ok("a withdrawal at once, its leg open", &b, &w.keys);
        r = find(&w, &sg, &next.hash(), next, 6_000);
    }
    let (note, _, _) = end(&w, &e.pos, KIND_POSITION_CLOSE, SIDE_B, P10, 3_990);
    let (_, _, after) = apply(&w, &r, &note, Some(&w.tpl().leg(n, P10)), 3_992);
    assert_eq!(after.s.gross_sum(), 0, "B's note applied at once: no leg left");
    assert!(after.s.held >= 280 * KAS, "{}", after.s.held);
}

// ---------------------------------------------------------------- RE-2 boundaries

/// RE-2 at its boundaries, both ways: a side in the position facing a side behind is liquidated only below its
/// maintenance less the tolerance with its whole gain counted. Around the price where it crosses, the engine's verdict
/// on a liquidation stated by the side behind is the model's, sompi by sompi; and a close by the side in the position
/// pays the fee exactly where the model says (below its maintenance and the tolerance more).
#[test]
fn re2_boundaries_at_the_engine() {
    let w = world();
    let n = 10 * SC;
    let mut k = 4_100u32;
    for in_pos in [SIDE_A, SIDE_B] {
        k += 100;
        let behind = 3 - in_pos;
        let ob = open(&w, if behind == SIDE_A { &w.a } else { &w.b }, 500 * KAS, k);
        let wv = worth(n, P10, SC);
        let m = rate_up(wv, 500);
        let (la, lb) = if in_pos == SIDE_A { (None, Some(&ob)) } else { (Some(&ob), None) };
        let long = place(&w, &order(&w, &w.a, la, 1, n, P10, m), k + 1);
        let short = place(&w, &order(&w, &w.b, lb, 2, n, P10, m), k + 2);
        let e = enter(&w, &long, &short, la, lb, n, P10, k + 3);
        let held = e.pos.value as i64;
        let liq_ok = |p: i64| ends_seen(&e.pos.s, KIND_POSITION_LIQUIDATE, in_pos, &[p], T0, held).is_ok();
        // The price where a liquidation first stands: against the side in the position (down for a long, up for a short).
        let (mut lo, mut hi) = if in_pos == SIDE_A { (P10 / 2, P10) } else { (P10, 2 * P10) };
        // Search the edge: in_pos A, liq_ok(lo) and !liq_ok(hi); in_pos B, !liq_ok(lo) and liq_ok(hi).
        while hi - lo > 1 {
            let mid = (lo + hi) / 2;
            if liq_ok(mid) == (in_pos == SIDE_A) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        for p in [lo - 1, lo, hi, hi + 1] {
            let model = liq_ok(p);
            // The liquidation stated with the outputs of the close by the side in the position and a fee: what a
            // side behind that lies says where the rule does not let it.
            let (st, tk, en) = match ends_seen(&e.pos.s, KIND_POSITION_LIQUIDATE, in_pos, &[p], T0, held) {
                Ok(x) => x,
                Err(_) => {
                    let (st, tk, en) = ends_seen(&e.pos.s, KIND_POSITION_CLOSE, in_pos, &[p], T0, held).expect("a close");
                    let bound = e.pos.s.bound(KIND_POSITION_LIQUIDATE, in_pos, T0);
                    let tk3 = PosWithdraw { amount: en.fee.max(1), ..tk };
                    (Statement { kind: KIND_POSITION_LIQUIDATE, stater_key: e.pos.s.x.key_of(behind).unwrap(), position: bound.hash(), arg: tk3.arg(), bond: e.pos.s.x.bond_of(behind), ..st }, tk3, en)
                }
            };
            let who = w.who_of(&st.stater_key);
            k += 10;
            let f = coin(who, k);
            let b = eb::state_behind(&w.lib, &e.pos, &w.script("KpfBiStateBehind"), &st, &tk.said(), behind, en.note.asked, w.payer(who, &f)).expect("built");
            let sg = ok("a liquidation stated", &b, &w.keys);
            let live = nth(&sg, 0, st, LANDED);
            let f = coin(&w.w, k + 1);
            let (bp, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.w), 0, w.payer(&w.w, &f)).unwrap();
            let q = nth(&ok("disputed", &bp, &w.keys), 0, q, DISPUTED);
            let bound = e.pos.s.bound(KIND_POSITION_LIQUIDATE, in_pos, T0);
            let f = coin(&w.c, k + 2);
            let (ba, right) = eb::answer_close_behind(&w.lib, &q, &bound, &tk, &w.script("KpfBiAnswerCloseBehind"), xk(&w.c), w.payer(&w.c, &f), None).unwrap();
            assert_eq!(right, model, "the answer's verdict is the model's at {p}");
            ok("the model's verdict", &ba, &w.keys);
            let (bf, _) = eb::answer_close_behind(&w.lib, &q, &bound, &tk, &w.script("KpfBiAnswerCloseBehind"), xk(&w.c), w.payer(&w.c, &f), Some(!model)).unwrap();
            refused_at("the other verdict", &bf, &w.keys, 1);
            // The side in the position is never liquidated while it wins.
            let g = e.pos.s.x.trace_without_at(&[p], 1, T0)[0].gain;
            let gain = if in_pos == SIDE_A { g } else { -g };
            assert!(!(model && gain > 0), "liquidated while winning at {p}");
        }
        println!("RE-2: side {in_pos} in the position, a liquidation first stands at {} sompi a unit (entry {P10})", if in_pos == SIDE_A { lo } else { hi });
    }
}

// ---------------------------------------------------------------- the owner's addition by a 171 script

/// A reserve of this form is written by `KpfBackedDeposit` (the 171 family's addition, its owner's signature): the
/// engine takes it. The tool says `reserve deposit` is not built, and the chain reader (`bwatch_either::candidates`)
/// rebuilds no reserve after this script: by reading.
#[test]
fn backed_deposit_writes_a_reserve_of_this_form() {
    let w = world();
    let oa = open(&w, &w.a, 50 * KAS, 4_400);
    let f = coin(&w.a, 4_401);
    let (b, next) = thb::reserve_deposit(&w.lib, &oa.r, &w.script("KpfBackedDeposit"), 5 * KAS, w.payer(&w.a, &f)).expect("an addition");
    let sg = ok("KpfBackedDeposit on a reserve of a bilateral registry", &b, &w.keys);
    let after = find(&w, &sg, &next.hash(), next, 6_100);
    assert_eq!((after.s.held, after.s.dispute_period), (55 * KAS, 0));
    // Not without the owner's key: B's signature in its place is refused.
    let fb = coin(&w.b, 4_402);
    let shown = OLive { s: Reserve { owner: xk(&w.b), ..oa.r.s }, ..oa.r.clone() };
    let (bb, _) = thb::reserve_deposit(&w.lib, &shown, &w.script("KpfBackedDeposit"), 5 * KAS, w.payer(&w.b, &fb)).expect("built");
    refused_at("another key's addition", &set_object(&w, &bb, 0, &oa.r.s.hash()), &w.keys, 1);
}

// ---------------------------------------------------------------- the library's genesis

/// Item 6: the genesis of the library (56 names since build LEGS, docs/DESIGN-LAYOUT-W3.md; 55 since one book a market,
/// docs/DESIGN-ONE-BOOK.md, 60 before it since marks with both sides behind, 59 since 8 December 2026, nothing of the 171
/// family: the ten shared, the eighteen and the twenty-eight; 66 copies at one copy each, four of the dispute and of
/// KpfBiState since rebuild C, two of each of RACE_COPIES) at 11 and 12 KAS a copy, with and without the fee pool of a
/// committee, and with one script more (a third copy of `KpfResTakeLeg` standing for a 57th), and the 119 of a library
/// written before: its bytes and storage mass, against a block's 500,000.
#[test]
fn library_genesis_masses() {
    let w = world();
    let names = tb::bilateral_lib_names();
    assert_eq!(names.len(), 91, "the hold last (docs/DESIGN-STAKE-CAP.md, \"As built\"), the four of the silence before it (docs/DESIGN-SILENCE.md, \"As built\"); before them: the sort's out among the nineteen (the review line, joined), the three of O3b after the four of O3a after the four of O2 after the seven of options (docs/DESIGN-OPTIONS.md, \"As built, O1\") after 67: 56, the five of token collateral (docs/DESIGN-TOKEN-LIVE.md, \"As built, T1\"), the three of the 249 form (\"As built, T2\"), the two of a withdrawal of a token position and the hand-over of one of the 249 form (\"As built, T3\")");
    let mut more = names.clone();
    more.push("KpfResTakeLeg");
    let before = tb::bilateral_lib_names_before();
    assert_eq!(before.len(), 119);
    let funds = vec![KeyUtxo { amount: 3_000 * KAS as u64, ..fund_at(xk(&w.f), 4_500, 6_000) }];
    let cmt = Some([0x53; 32]);
    let mut seen = vec![];
    for (what, list, committee) in [("57", &names, None), ("57 and a fee pool", &names, cmt), ("58 and a fee pool", &more, cmt), ("58", &more, None), ("119, written before", &before, None), ("119 and a fee pool, written before", &before, cmt)] {
        for value in [11i64, 12] {
            let r = tb::bilateral_lib_genesis_of(list, 1, (value * KAS) as u64, committee, w.payer(&w.f, &funds));
            let at = r.map(|(g, _)| run(&g, &w.keys).map(|s| (s.tx.outputs.len(), s.mass.size, s.mass.storage)));
            match &at {
                Ok(Ok((outs, size, storage))) => {
                    println!("{what} at {value} KAS a copy: {outs} outputs, {size} bytes, storage mass {storage} of 500,000");
                    seen.push((what, value, *storage));
                }
                other => println!("{what} at {value} KAS a copy: not taken ({})", format!("{other:?}").chars().take(120).collect::<String>()),
            }
        }
    }
    println!("the tool's least: {} sompi a copy", tb::bilateral_lib_copy_least(1));
    for (what, value, storage) in &seen {
        if *value == 12 {
            assert!(*storage < 500_000, "{what} at 12 KAS: {storage}");
        }
    }
}
