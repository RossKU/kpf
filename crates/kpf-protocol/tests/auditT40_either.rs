//! Review T40 at the engine: the position with a switch a side (249 bytes) as built at 29f5ce8, the three steps since
//! review T39 (docs/DESIGN-RESERVE-EITHER-SIDE.md, "Corrections of review T39", "Several legs", "The holding fee", "A
//! hand-over and an offered side"). The scripts run in the rusty-kaspa engine by the builders of `either_build`, as
//! `either_engine.rs` runs them; the harness below is that file's. The last test is the model's alone (`either`): one
//! long random sequence of entries, merges, nets, hand-overs, ends, notes and withdrawals, every coin and every
//! reserve's books held to what the positions and notes back.
//!
//! A test that shows a fault asserts the faulty behaviour as found and says "to turn when corrected".

use std::cell::RefCell;

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_build::{self as tb};
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::{CommitteeParams, EpochTable, Member, EMPTY_TABLE};
use kpf_protocol::cross::{XLeg, XTerms, SIDE_A, SIDE_B};
use kpf_protocol::either::*;
use kpf_protocol::either_build::{self as eb, Behind};
use kpf_protocol::oracle_build::{OBuilt, OLive, OPlan, OSigned};
use kpf_protocol::reserve::{Reserve, NOTE_MIN};
use kpf_protocol::thin_build::{self as thb, hash_spk, Anchor, LibScript, Payer};
use kpf_protocol::tx::{bv, KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
/// 10 KAS a unit.
const P10: i64 = 1_000_000_000;
/// 5 KAS a unit.
const P5: i64 = 500_000_000;
const T0: i64 = 6_500;
const LANDED: u64 = 6_510;

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x40;
    TransactionOutpoint { transaction_id: TransactionId::from_bytes(b), index: 0 }
}
fn fund_at(key: [u8; 32], n: u32, daa: u64) -> KeyUtxo {
    KeyUtxo { outpoint: op(10_000 + n), amount: 1_000 * KAS as u64, daa, key }
}
fn coin(who: &Keypair, n: u32) -> Vec<KeyUtxo> {
    vec![fund_at(xk(who), n, 6_000)]
}
fn late_coin(who: &Keypair, n: u32) -> Vec<KeyUtxo> {
    vec![fund_at(xk(who), n, 6_200)]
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
    keys: KeySet,
    lib: [u8; 32],
    scripts: Vec<LibScript>,
    oid: Hash,
    market: CMarket,
    #[allow(dead_code)]
    chain: RefCell<Vec<(Hash, Hash)>>,
}

impl W {
    fn script(&self, name: &str) -> LibScript {
        kpf_protocol::split::any(&self.scripts, name).unwrap_or_else(|| panic!("{name}"))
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
}

fn world() -> W {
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
    let _table = OLive { s: EpochTable { members: table, total: 67 * KAS, from: 6_000, until: 9_000, quorum_bps: rp.quorum_bps, spread_bps: rp.spread_bps, pay: [0; 32] }, value: KAS as u64, id: Some(cid), op: op(20), daa: 6_000 };
    let funds = vec![KeyUtxo { amount: 2_000 * KAS as u64, ..fund_at(xk(&f), 1, 6_000) }];
    let (g, lib) = eb::either_lib_genesis(1, 13 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = eb::either_lib_scripts(&gs.tx, 6_000);
    W { a, b, c, f, w, keys, lib, scripts, oid: Hash::from_bytes([0x52; 32]), market, chain: RefCell::new(vec![]) }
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

fn ok(what: &str, b: &OBuilt, keys: &KeySet) -> OSigned {
    let sg = b.sign(keys).unwrap_or_else(|e| panic!("{what}: the builder: {e}"));
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    assert!(v.is_ok(), "{what}: refused at {:?}", (0..sg.tx.inputs.len()).filter(|i| !v.input_ok(*i)).collect::<Vec<_>>());
    sg
}
/// The engine refuses it, at input `i` among others.
fn refused(what: &str, b: &OBuilt, keys: &KeySet, i: usize) {
    let sg = b.sign(keys).unwrap_or_else(|e| panic!("{what}: the builder: {e}"));
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    assert!(!v.input_ok(i), "{what}: ACCEPTED");
}
/// The same transaction with the signature argument `i` of input `input` made 65 bytes of nothing (a signature not given).
fn unsigned(b: &OBuilt, input: usize, i: usize) -> OBuilt {
    let mut c = b.clone();
    match &mut c.plans[input] {
        OPlan::Contract { args, .. } => args[i] = bv(&[0u8; 65]),
        _ => panic!("input {input} is not a script"),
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

/// An order of side `way` (1 long, 2 short) that takes a side behind: behind `r` where given, else in the position
/// with `margin`.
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

/// The end `kind` on `side` at the price `p` (every leg's): stated, applied. The note written and the end.
fn end(w: &W, pos: &OLive<Either>, kind: i64, side: i64, p: i64, n: u32) -> (OLive<EitherNote>, EitherEnd) {
    let st_key = pos.s.x.key_of(stater_of(kind, side)).unwrap();
    let who = w.who_of(&st_key);
    let f = coin(who, n);
    let (b, st, _, e) = end_built1(&w.lib, pos, &w.script(pos.s.named("KpfBiStateBehind")), kind, side, p, T0, w.payer(who, &f)).expect("a statement");
    let sg = ok("a statement", &b, &w.keys);
    let live = nth(&sg, 0, st, LANDED);
    let f = coin(&w.f, n + 1);
    let sa = ok("a statement applied", &tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.f, &f)).expect("applied"), &w.keys);
    (find(w, &sa, &e.note.hash(), e.note, 6_600), e)
}

/// A note applied to its reserve by the payer of its legs' number: the transaction, what the model says, the reserve.
fn apply_e(w: &W, r: &OLive<Reserve>, note: &OLive<EitherNote>, legs: &[XLeg], n: u32) -> (OSigned, Applied, OLive<Reserve>) {
    let f = coin(&w.f, n);
    let (b, a) = eb::apply_behind(&w.lib, r, note, legs, &w.script(eb::payer_of(legs.len())), w.payer(&w.f, &f)).expect("a note applied");
    let sg = ok("a note applied", &b, &w.keys);
    let after = find(w, &sg, &a.reserve.hash(), a.reserve, 6_000);
    (sg, a, after)
}

fn withdraw(w: &W, r: &OLive<Reserve>, amount: i64, n: u32) -> OSigned {
    let who = w.who_of(&r.s.owner);
    let f = coin(who, n);
    let (b, _) = eb::withdraw_behind(&w.lib, r, &w.script("KpfResWithdrawBilateral"), amount, w.payer(who, &f)).expect("a withdrawal");
    ok("the owner's withdrawal", &b, &w.keys)
}

/// The note that offers `o`, placed by its leaver.
fn offer(w: &W, o: &BilateralOffer, n: u32) -> OLive<BilateralOffer> {
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let who = w.who_of(&o.key);
    let f = coin(who, n);
    let b = tb::bilateral_offer_place(&w.lib, &anchor, &w.script("KpfOfferPlaceBilateral"), o, o.least() as u64, w.payer(who, &f)).expect("a note placed");
    let sg = ok("an offer placed", &b, &w.keys);
    find(w, &sg, &o.hash(), *o, 6_000)
}

// ---------------------------------------------------------------- T40-1: the staying side is not asked

/// T40-1 (high), the cell "behind to in the position", by a hand-over. Turned (corrected): refused without the side that stays; the plain form pays it in full.
///
/// A's reserve (300 KAS) backs A long 10 at 10 against B behind its reserve (300 KAS). The price falls to 5: B's
/// reserve is owed 50 KAS, which A's reserve holds (the model's end shows it paid in full). A hands its side to C (A's
/// second key) in the position: `KpfBiHandOverBehind` asks the leaver's and the newcomer's signatures, not B's. C
/// brings the counter margin B asked at the match (5 KAS, 5 % of the notional at the entry), not one at the market. A's
/// note takes the leg out of A's reserve asking nothing, and A's owner then withdraws all of it at once (nothing is
/// kept: no leg). B's liquidation of C brings B's reserve C's 5 KAS: B is paid 5 KAS of the 50 it was owed, and A has
/// left its loss of 45 KAS on B.
#[test]
fn t40_1_a_losing_side_behind_handed_to_its_own_key_in_the_position() {
    let w = world();
    let n = 10 * SC;
    let oa = open(&w, &w.a, 300 * KAS, 4_000);
    let ob = open(&w, &w.b, 300 * KAS, 4_001);
    let long = place(&w, &order(&w, &w.a, Some(&oa), 1, n, P10, 0), 4_002);
    let short = place(&w, &order(&w, &w.b, Some(&ob), 2, n, P10, 0), 4_003);
    let e = enter(&w, &long, &short, Some(&oa), Some(&ob), n, P10, 4_004);
    let (ra, rb) = (e.ra.clone().unwrap(), e.rb.clone().unwrap());
    let leg = e.pos.s.x.legs[0];

    // Before: B's close at 5 has A's reserve pay 50 KAS into B's, in full.
    let (_, _, before) = ends_seen(&e.pos.s, KIND_POSITION_CLOSE, SIDE_B, &[P5], T0, e.pos.value as i64).expect("B's close at 5");
    assert_eq!((before.note.sid, before.note.asked, before.note.payee), (ra.s.sid, 50 * KAS, rb.s.sid));
    let pays = kpf_protocol::either::apply(&ra.s, &before.note, &[leg], before.note_value).expect("applied");
    assert_eq!((pays.paid, pays.claim.is_none()), (50 * KAS, true), "A's reserve would pay B's 50 KAS in full");

    // The hand-over changes what backs A's side (a reserve for coins): B, the side that stays, signs too (corrected,
    // T40-1). Without B's signature it is refused at the script; with it, it is B's own choice.
    let ask = e.pos.s.ask_of(SIDE_A);
    assert_eq!(ask, 5 * KAS);
    assert!(e.pos.s.backing_changes(SIDE_A, false));
    let f = late_coin(&w.c, 4_006);
    let (b, _) = eb::hand_over_behind(&w.lib, &e.pos, &w.script(e.pos.s.hand_over_by(SIDE_A)), SIDE_A, xk(&w.c), Some(&ra), ask, 0, 0, w.payer(&w.c, &f)).expect("a hand-over");
    refused("A's side handed to C, B not signing", &unsigned(&b, 1, 13), &w.keys, 1);
    ok("A's side handed to C, B signing", &b, &w.keys);
    // The plain form, which B need not sign: A closes its leg at 5 by its own key, and C enters at the market as anyone
    // does. A's reserve pays B's the 50 KAS in full: B is paid everything it was owed.
    let (note, en) = end(&w, &e.pos, KIND_POSITION_CLOSE, SIDE_A, P5, 4_008);
    assert_eq!((en.note.sid, en.note.asked, en.note.payee), (ra.s.sid, 50 * KAS, rb.s.sid));
    let (sa, pa, _) = apply_e(&w, &ra, &note, &[leg], 4_010);
    assert_eq!((pa.paid, pa.claim.is_none()), (50 * KAS, true), "A's reserve pays B's in full");
    let (pn, pv) = pa.payee_note.expect("B's reserve's note");
    let pn = find(&w, &sa, &pn.hash(), pn, 6_000);
    let (_, ab, _) = apply_e(&w, &rb, &pn, &[leg], 4_012);
    assert_eq!(ab.reserve.held - rb.s.held, pv - NOTE_MIN, "B's reserve takes in the 50 KAS and its least");
    assert_eq!(pv, 50 * KAS + BEHIND_LEAST);
}

/// T40-1 (high), the cell "in the position to behind", by an offered side the newcomer takes alone. Turned
/// (corrected): refused without the side that stays; the plain form pays it in full. Closed further by rebuild D
/// (docs/DESIGN-RESERVE-SOUND.md, 4.6): a newcomer behind a reserve takes no offered side at all, whoever signs; the
/// model and the builder refuse it, and the script, shown a taking that writes C's reserve at the side, refuses it.
///
/// A is long 10 at 10 in the position with 60 KAS against B behind its reserve (B's order took a side behind, so a
/// newcomer behind may come in on A's side). The price falls to 5: B's reserve is owed 50 KAS of A's 60. A offers its
/// side at the base (60 KAS); C (A's second key) takes it behind a reserve of 9 KAS, which the take gates at the leg's
/// entry (8.63 KAS asked), not at the market. `KpfOfferTakeBehind` asks C's signature alone: A is paid its 60 KAS back.
/// B closes at 5: C's reserve pays 9.8 KAS into B's, and B holds a claim of 40.2 KAS on a reserve that holds nothing.
/// Without the taking, B's close at 5 paid B's reserve 50 KAS from A's margin and A 10 KAS.
#[test]
fn t40_1b_a_losing_side_in_the_position_offered_to_a_reserve_gated_at_entry() {
    let w = world();
    let n = 10 * SC;
    let ob = open(&w, &w.b, 300 * KAS, 4_100);
    let oc = open(&w, &w.c, 9 * KAS, 4_101);
    let long = place(&w, &order(&w, &w.a, None, 1, n, P10, 60 * KAS), 4_102);
    let short = place(&w, &order(&w, &w.b, Some(&ob), 2, n, P10, 0), 4_103);
    let e = enter(&w, &long, &short, None, Some(&ob), n, P10, 4_104);
    let rb = e.rb.clone().unwrap();
    let leg = e.pos.s.x.legs[0];
    assert!(e.pos.s.stayer_takes_behind(SIDE_A), "B's order took a side behind");

    // Before: B's close at 5 pays B's reserve 50 KAS from A's margin, and A 10 KAS.
    let (_, _, before) = ends_seen(&e.pos.s, KIND_POSITION_CLOSE, SIDE_B, &[P5], T0, e.pos.value as i64).expect("B's close at 5");
    assert_eq!((before.note_value, before.due.map(|d| d.1)), (BEHIND_LEAST + 50 * KAS, Some(10 * KAS)));

    // A offers its side at its base; C would take it behind its reserve of 9 KAS: refused whoever signs (rebuild D).
    let note = offer(&w, &e.pos.s.offered(SIDE_A, 60 * KAS, 0, NONE, 0).expect("an offer"), 4_105);
    let o = note.s;
    assert!(e.pos.s.offer_taken(&o, xk(&w.c), oc.r.s.sid, 0, 6_000, 6_000, e.pos.value as i64, note.value as i64).is_err(), "the model refuses a newcomer behind a reserve");
    // The script: a taking by C in the position, its position output written with C's reserve at the side, is refused.
    let f = late_coin(&w.c, 4_106);
    let (b, h) = eb::offer_take_behind(&w.lib, &e.pos, &note, &w.script(e.pos.s.offer_take_by(note.s.side)), xk(&w.c), None, 60 * KAS, w.payer(&w.c, &f)).expect("a taking in the position");
    let mut forged = b.clone();
    let behind = Either { sid_a: oc.r.s.sid, ..h.position.clone() };
    let k = forged.tx.outputs.iter().position(|x| x.script_public_key == hash_spk(&w.lib, &h.position.hash())).expect("the position's output");
    forged.tx.outputs[k].script_public_key = hash_spk(&w.lib, &behind.hash());
    refused("A's side taken by C, the position written with C's reserve at the side", &forged, &w.keys, 1);
    // (A newcomer in the position after a side in the position changes no backing: the taking itself is taken.)
    ok("A's side taken by C in the position", &b, &w.keys);
    // The plain form, which B need not sign: A closes at 5 by its own key; B's reserve is paid 50 KAS of A's margin and A
    // 10 KAS; C enters at the market as anyone does.
    let (cn, ce) = end(&w, &e.pos, KIND_POSITION_CLOSE, SIDE_A, P5, 4_108);
    assert_eq!((ce.note.sid, ce.note_value, ce.due.map(|d| d.1)), (rb.s.sid, BEHIND_LEAST + 50 * KAS, Some(10 * KAS)));
    let (_, ab, _) = apply_e(&w, &rb, &cn, &[leg], 4_110);
    assert_eq!(ab.reserve.held - rb.s.held, 50 * KAS + BEHIND_LEAST - NOTE_MIN, "B's reserve is paid everything it was owed");
    let _ = (&before, &oc);
}

// ---------------------------------------------------------------- T40-2: a net's rounding reads the basis low

/// T40-2 (low): the rounding of a net's pieces leaves a reserve's basis LOW where the piece it rounds is one the
/// reserve is short. Turned (corrected): a short piece leaves rounded up, and the basis reads high.
///
/// A's reserve backs A long 0.75 at 10 and A short 1.5 at 10.00000001 (two positions against B in the position,
/// merged; the second's keys the other way round). Its basis is 7.5 KAS less 15.00000001 KAS. The net of 0.75 units
/// takes out each piece at its entry (7.5 KAS each, rounded down), the end the rest of the short (7.5 KAS): every row
/// empty and the basis -1 sompi. A reserve with legs open keeps a sompi less than each leg's other side can gain, once
/// a net; the paper's "the basis reads high, never low" holds of the fee's bound only.
#[test]
fn t40_2_a_net_leaves_the_basis_a_sompi_low() {
    let w = world();
    let (u1, u2, e2) = (75_000_000i64, 150_000_000i64, P10 + 1);
    let oa = open(&w, &w.a, 300 * KAS, 4_200);
    let l1 = place(&w, &order(&w, &w.a, Some(&oa), 1, u1, P10, 0), 4_201);
    let s1 = place(&w, &order(&w, &w.b, None, 2, u1, P10, 30 * KAS), 4_202);
    let x1 = enter(&w, &l1, &s1, Some(&oa), None, u1, P10, 4_203);
    let o2 = Opened { r: x1.ra.clone().unwrap(), seed: oa.seed };
    let l2 = place(&w, &order(&w, &w.b, None, 1, u2, e2, 30 * KAS), 4_204);
    let s2 = place(&w, &order(&w, &w.a, Some(&o2), 2, u2, e2, 0), 4_205);
    let x2 = enter(&w, &l2, &s2, None, Some(&o2), u2, e2, 4_206);
    let r = x2.rb.clone().unwrap();
    assert_eq!((worth(u1, P10, SC), worth(u2, e2, SC)), (750_000_000, 1_500_000_001));
    assert_eq!(r.s.basis, 750_000_000 - 1_500_000_001);
    let f = coin(&w.f, 4_207);
    let (b, m) = eb::merge_behind(&w.lib, &x1.pos, &x2.pos, &w.script("KpfBiMergeBehind"), By::Nobody, w.payer(&w.f, &f)).expect("a merge");
    let sg = ok("merged", &b, &w.keys);
    let pm = find(&w, &sg, &m.hash(), m.clone(), 6_100);
    let f = vec![fund_at(xk(&w.f), 4_208, 6_800)];
    let (b, after, note, _) = eb::net_behind(&w.lib, &pm, &w.script("KpfBiNetBehind"), 0, 1, By::Nobody, w.payer(&w.f, &f)).expect("a net");
    let sg = ok("netted", &b, &w.keys);
    let pn = find(&w, &sg, &after.hash(), after.clone(), 6_900);
    let nn = find(&w, &sg, &note.hash(), note, 6_900);
    let pieces = pm.s.net_pieces(0, 1).unwrap();
    let (_, a1, r1) = apply_e(&w, &r, &nn, &pieces, 4_210);
    assert_eq!(a1.reserve.basis, -750_000_000, "the short piece leaves rounded up");
    let (en, _) = end(&w, &pn, KIND_POSITION_CLOSE, SIDE_B, P10, 4_212);
    let (_, a2, _) = apply_e(&w, &r1, &en, &pn.s.x.legs, 4_214);
    assert!(a2.reserve.rows.iter().all(|x| x.net == 0 && x.gross == 0), "every row empty");
    assert_eq!(a2.reserve.basis, 1, "the basis reads a sompi high, never low (corrected, T40-2)");
}

// ---------------------------------------------------------------- E: one long random sequence, in the model

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + (self.next() % ((hi - lo + 1) as u64)) as i64
    }
    fn coin(&mut self) -> bool {
        self.next() % 2 == 0
    }
}

fn mtpl() -> BilateralTerms {
    BilateralTerms { t: terms(), market: [0x31; 32], committee: [0x32; 32], scale: SC, price_max: 100_000_000_000_000, dispute_period: 600, bond_bps: 1_000 }
}
fn mkey(n: u8) -> [u8; 32] {
    [n; 32]
}
fn mreserve(owner: u8, held: i64) -> Reserve {
    reserve_opened(terms(), mkey(owner), held, 1_000).seeded(&[owner ^ 0x55; 32], &mtpl().committee)
}
fn morder(owner: u8, r: Option<&Reserve>, way: i64, units: i64, limit: i64, margin: i64) -> EitherOrder {
    EitherOrder {
        tpl: known(mtpl().bytes()),
        owner: mkey(owner),
        sid: r.map(|r| r.sid).unwrap_or(NONE),
        direction: way + TAKES_BEHIND,
        left: units,
        price: limit,
        margin: if r.is_some() { BEHIND_LEAST } else { margin },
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
/// What a leg of a note not yet applied will take off its reserve's basis: `basis_of`, a leg the reserve is short of rounded
/// up (review T40-2).
fn basis_leaving(side: i64, l: &XLeg) -> i64 {
    let b = basis_of(side, l);
    let up = (l.size % l.scale) as i128 * (l.entry % l.scale) as i128 % l.scale as i128 != 0;
    if b < 0 && up {
        b - 1
    } else {
        b
    }
}
fn basis_of(side: i64, l: &XLeg) -> i64 {
    let we = worth(l.size, l.entry, l.scale);
    if units_as(side, l) > 0 {
        we
    } else {
        -we
    }
}

/// The model's world of the sequence: three owners of a reserve (keys 1 to 3) and two participants who keep their
/// margin in the position (keys 4 and 5).
struct M {
    rs: Vec<Reserve>,
    pos: Vec<(Either, i64)>,
    notes: Vec<(EitherNote, Vec<XLeg>, i64)>,
    /// Coins that came in from keys (and left to keys), beyond the reserves' openings.
    came: i64,
    left: i64,
    first: i64,
    nets: i64,
    low: i64,
    high: i64,
    done: std::collections::BTreeMap<&'static str, i64>,
}

impl M {
    fn at(&self, sid: &[u8; 32]) -> usize {
        self.rs.iter().position(|r| r.sid == *sid).expect("a reserve of the world")
    }
    fn coins(&self) -> i64 {
        self.rs.iter().map(|r| r.held).sum::<i64>() + self.pos.iter().map(|p| p.1).sum::<i64>() + self.notes.iter().map(|n| n.2).sum::<i64>()
    }
    /// Every coin accounted for; each reserve's row and owed what the positions and the notes back, its basis within
    /// the sompis of the nets so far (the low and high marks kept).
    fn check(&mut self, what: &str) {
        assert_eq!(self.coins(), self.first + self.came - self.left, "{what}: every coin is accounted for");
        for i in 0..self.rs.len() {
            let sid = self.rs[i].sid;
            let (mut net, mut gross, mut basis, mut owed) = (0i64, 0i64, 0i64, 0i64);
            for (p, _) in &self.pos {
                for s in [SIDE_A, SIDE_B] {
                    if p.sid_of(s) == sid {
                        for l in &p.x.legs {
                            net += units_as(s, l);
                            gross += l.size;
                            basis += basis_of(s, l);
                        }
                    }
                }
            }
            for (n, legs, _) in &self.notes {
                if legs.is_empty() {
                    // (A note with no leg and no key brings coins towards what is owed to its reserve: no claim.)
                    if n.sid == sid && n.key != NONE {
                        owed += n.asked;
                    }
                    continue;
                }
                for (who, s) in [(n.sid, n.side), (n.payee, 3 - n.side)] {
                    if who == sid {
                        for l in legs {
                            net += units_as(s, l);
                            gross += l.size;
                            basis += basis_leaving(s, l);
                        }
                    }
                }
            }
            let r = &self.rs[i];
            let (rn, rg): (i64, i64) = (r.rows.iter().map(|x| x.net).sum(), r.rows.iter().map(|x| x.gross).sum());
            assert_eq!((rn, rg, r.owed), (net, gross, owed), "{what}: reserve {i}'s row and owed are what it backs");
            // (The basis holds what the reserve still owes on claims, since a reserve that cannot pay in full; a leg it is
            // short of leaves it rounded up, review T40-2: never low, high by a sompi a leg or piece that left.)
            let d = r.basis - (r.owed - r.claims.paid1) - basis;
            assert!(d >= 0 && d <= 2 * self.nets + 300, "{what}: reserve {i}'s basis is {d} sompi from what it backs (never low), {} nets so far", self.nets);
            self.low = self.low.min(d);
            self.high = self.high.max(d);
        }
    }
    fn enter(&mut self, g: &mut Rng) {
        // (Mostly the same few pairs, so that positions of the same two keys and reserves merge.)
        let keys = [1u8, 1, 2, 2, 4, 3, 5];
        let la = keys[g.range(0, 6) as usize];
        let lb = loop {
            let k = keys[g.range(0, 6) as usize];
            if k != la {
                break k;
            }
        };
        let (mut ba, mut bb) = (la <= 3 && g.coin(), lb <= 3 && g.coin());
        if !ba && !bb {
            if la <= 3 {
                ba = true;
            } else if lb <= 3 {
                bb = true;
            } else {
                return;
            }
        }
        let n = g.range(1, 40) * SC / 4 + g.range(0, 3);
        let x = P10 + g.range(-300, 300) * 1_000_000 + g.range(0, 7);
        let margin = worth(n, x, SC) * 3 / 10 + KAS;
        let (ia, ib) = (la as usize - 1, lb as usize - 1);
        let long = morder(la, ba.then(|| &self.rs[ia]), 1, n, x, margin);
        let short = morder(lb, bb.then(|| &self.rs[ib]), 2, n, x, margin);
        let Ok(m) = either_match(&mtpl(), &long, long.value(), &short, short.value(), n, x) else { return };
        assert_eq!(m.value, m.position.pot(), "a match's position holds its margins and a least a side behind");
        let leg = m.position.x.legs[0];
        let ta = if ba { take(&self.rs[ia], SIDE_A, &leg, 0).ok() } else { None };
        let tb_ = if bb { take(&self.rs[ib], SIDE_B, &leg, 0).ok() } else { None };
        if (ba && ta.is_none()) || (bb && tb_.is_none()) {
            return;
        }
        if let Some(r) = ta {
            self.rs[ia] = r;
        }
        if let Some(r) = tb_ {
            self.rs[ib] = r;
        }
        self.came += m.value;
        *self.done.entry(["enter A behind", "enter B behind", "enter both behind"][ba as usize + 2 * bb as usize - 1]).or_insert(0) += 1;
        self.pos.push((m.position, m.value));
    }
    fn merge(&mut self, g: &mut Rng) {
        if self.pos.len() < 2 {
            return;
        }
        let s = g.range(0, self.pos.len() as i64 - 1) as usize;
        let l = self.pos.len();
        let Some((i, j, one, back)) = (0..l).flat_map(|a| (0..l).map(move |b| ((a + s) % l, b))).filter(|(a, b)| a != b).find_map(|(i, j)| {
            Either::merged(&self.pos[i].0, self.pos[i].1, 0, &self.pos[j].0, self.pos[j].1, 0, 6_000, By::Both).ok().map(|(one, back)| (i, j, one, back))
        }) else { return };
        let (v1, v2) = (self.pos[i].1, self.pos[j].1);
        *self.done.entry("merge").or_insert(0) += 1;
        let back: i64 = back.iter().map(|b| b.1).sum();
        let v = v1 + v2 - back;
        assert_eq!(v, one.pot(), "a merge's position holds its margins and a least a side behind");
        self.left += back;
        let (a, b) = (i.max(j), i.min(j));
        self.pos.remove(a);
        self.pos.remove(b);
        self.pos.push((one, v));
    }
    fn net(&mut self, g: &mut Rng) {
        let Some(i) = (0..self.pos.len()).find(|i| self.pos[*i].0.x.legs.len() >= 2 && g.coin()) else { return };
        let (e, v) = self.pos[i].clone();
        let k = e.x.legs.len();
        let Some((ia, ib)) = (0..k).flat_map(|a| (a + 1..k).map(move |b| (a, b))).find(|(a, b)| e.x.legs[*a].dir != e.x.legs[*b].dir) else { return };
        let Ok((after, note, least, moved)) = e.netted(v, ia, ib, 0, 6_000, By::Both) else { return };
        assert_eq!(least, NOTE_MIN + moved + if e.nb() == 2 { BEHIND_LEAST } else { 0 });
        self.came += least - moved;
        self.nets += 1;
        *self.done.entry("net").or_insert(0) += 1;
        let pieces = e.net_pieces(ia, ib).unwrap().to_vec();
        self.pos[i] = (after, v - moved);
        self.notes.push((note, pieces, least));
    }
    fn hand(&mut self, g: &mut Rng) {
        if self.pos.is_empty() {
            return;
        }
        let i = g.range(0, self.pos.len() as i64 - 1) as usize;
        let (e, v) = self.pos[i].clone();
        let side = if g.coin() { SIDE_A } else { SIDE_B };
        let k = g.range(1, 5) as u8;
        let behind = k <= 3 && g.coin();
        let to_sid = if behind { self.rs[k as usize - 1].sid } else { NONE };
        let lb = e.behind(side);
        let margin = e.ask_of(side) + g.range(0, 10) * KAS;
        let paid = if lb { g.range(0, 3) * KAS } else { 0 };
        let Ok(h) = e.handed(side, mkey(k), to_sid, margin, paid, 0, 6_000, v) else { return };
        if behind {
            let Ok(r) = take(&self.rs[k as usize - 1], side, &e.x.legs[0], 0) else { return };
            self.rs[k as usize - 1] = r;
        }
        // What the newcomer brings: a side's least behind, else after a side behind its margin; and what it pays a
        // leaver behind.
        let brings = if behind { BEHIND_LEAST } else if lb { margin } else { 0 } + paid;
        let nv = h.note.map(|n| n.1).unwrap_or(0);
        assert_eq!(h.value + nv + h.to_leaver, v + brings, "a hand-over moves only what the newcomer brings and the leaver is paid");
        self.came += brings;
        self.left += h.to_leaver;
        if let Some((n, nv)) = h.note {
            self.notes.push((n, e.x.legs.clone(), nv));
        }
        *self.done.entry(["hand-over in to in", "hand-over in to behind", "hand-over behind to in", "hand-over behind to behind"][behind as usize + 2 * lb as usize]).or_insert(0) += 1;
        self.pos[i] = (h.position, h.value);
    }
    fn end(&mut self, g: &mut Rng, p: Option<i64>) -> bool {
        if self.pos.is_empty() {
            return false;
        }
        let i = g.range(0, self.pos.len() as i64 - 1) as usize;
        let (e, v) = self.pos[i].clone();
        let p = p.unwrap_or_else(|| P10 * g.range(50, 200) / 100 + g.range(0, 99));
        let side = if g.coin() { SIDE_A } else { SIDE_B };
        let kind = if g.range(0, 3) == 0 { KIND_POSITION_LIQUIDATE } else { KIND_POSITION_CLOSE };
        let prices = vec![p; e.x.legs.len()];
        let Ok((_, _, end_)) = ends_seen(&e, kind, side, &prices, T0, v) else { return false };
        let due = end_.due.map(|d| d.1).unwrap_or(0);
        assert_eq!(end_.note_value + due, v, "an end pays out all the position holds");
        self.left += due;
        self.notes.push((end_.note, e.x.legs.clone(), end_.note_value));
        self.pos.remove(i);
        *self.done.entry(if kind == KIND_POSITION_LIQUIDATE { "liquidation" } else { "close" }).or_insert(0) += 1;
        true
    }
    fn apply(&mut self, i: usize) -> bool {
        let (n, legs, v) = self.notes[i].clone();
        let r = self.at(&n.sid);
        let Ok(a) = kpf_protocol::either::apply(&self.rs[r], &n, &legs, v) else { return false };
        self.rs[r] = a.reserve;
        self.left += a.to_key + a.to_applier;
        self.notes.remove(i);
        if let Some((pn, pv)) = a.payee_note {
            self.notes.push((pn, legs, pv));
        }
        if let Some((cn, cv)) = a.claim {
            self.notes.push((cn, vec![], cv));
        }
        true
    }
    fn withdraw(&mut self, g: &mut Rng) {
        let i = g.range(0, self.rs.len() as i64 - 1) as usize;
        let r = self.rs[i];
        let Some(k) = kept(&r) else { return };
        if r.owed != 0 || r.held <= k {
            return;
        }
        let amount = g.range(1, r.held - k);
        let after = withdrawn(&r, amount).expect("within what it keeps");
        self.left += amount;
        *self.done.entry("withdrawal").or_insert(0) += 1;
        self.rs[i] = after;
    }
}

/// E (coins and books): one long random sequence a seed, mixing entries in the three cells, merges, nets, hand-overs in
/// the four cells, ends at random prices (closes and liquidations), notes applied in any order (payee notes and
/// claims), and the owners' withdrawals to what they keep. After each step every coin is accounted for and each
/// reserve's row, gross and owed equal what the positions and notes back; its basis stays within two sompi a net of it.
/// At the end every position is closed and every note applied: every row empty, nothing stranded but the claims of a
/// reserve its note called, which wait for their share (as built since "The call, written again"). Prints how low and how high a basis read against what it backs (T40-2, corrected: never
/// low, high by a sompi a short leg or piece that left; it holds what is still owed on claims besides).
#[test]
fn e_one_long_random_sequence_in_the_model() {
    let (mut low, mut high, mut nets, mut steps) = (0i64, 0i64, 0i64, 0usize);
    let mut done: std::collections::BTreeMap<&'static str, i64> = Default::default();
    for seed in 1..=24u64 {
        let mut g = Rng(0x9e37_79b9_7f4a_7c15 ^ (seed * 0x1000_0001));
        let rs: Vec<Reserve> = (1..=3u8).map(|k| mreserve(k, 400 * KAS + k as i64 * 37)).collect();
        let first = rs.iter().map(|r| r.held).sum();
        let mut m = M { rs, pos: vec![], notes: vec![], came: 0, left: 0, first, nets: 0, low: 0, high: 0, done: Default::default() };
        for step in 0..260 {
            let act = g.range(0, 11);
            match act {
                0..=2 => m.enter(&mut g),
                3 => m.merge(&mut g),
                4 | 5 => m.net(&mut g),
                6 => m.hand(&mut g),
                7 => {
                    m.end(&mut g, None);
                }
                8 | 9 => {
                    if !m.notes.is_empty() {
                        let i = g.range(0, m.notes.len() as i64 - 1) as usize;
                        m.apply(i);
                    }
                }
                _ => m.withdraw(&mut g),
            }
            m.check(&format!("seed {seed} step {step} (act {act})"));
            steps += 1;
        }
        // Everything closed and every note applied (a claim where its reserve pays something).
        let mut rounds = 0;
        while !m.pos.is_empty() || m.notes.iter().any(|n| !n.1.is_empty()) {
            rounds += 1;
            assert!(rounds < 10_000, "seed {seed}: the sequence ends");
            if !m.pos.is_empty() {
                m.end(&mut g, Some(P10));
            }
            let mut i = 0;
            while i < m.notes.len() {
                if !m.apply(i) {
                    i += 1;
                }
            }
            m.check(&format!("seed {seed} closing"));
        }
        // The claims last, until none is paid more.
        loop {
            let before = m.notes.len();
            let mut i = 0;
            let mut paid = false;
            while i < m.notes.len() {
                if m.apply(i) {
                    paid = true;
                } else {
                    i += 1;
                }
            }
            m.check(&format!("seed {seed} claims"));
            if !paid && m.notes.len() == before {
                break;
            }
        }
        for (i, r) in m.rs.iter().enumerate() {
            assert!(r.rows.iter().all(|x| x.net == 0 && x.gross == 0), "seed {seed}: reserve {i}'s rows are empty");
            // (A reserve that could not pay a note is called by it: its claims wait for their share, paid by
            // KpfResCallPayBilateral once its rows are empty, which `either_model` and `either_engine` run.)
            if r.owed > 0 {
                assert!(r.called != 0, "seed {seed}: a claim is only of a called reserve");
            }
        }
        low = low.min(m.low);
        high = high.max(m.high);
        nets += m.nets;
        for (k, v) in &m.done {
            *done.entry(k).or_insert(0) += v;
        }
    }
    println!("E: {steps} steps, {nets} nets; a reserve's basis read from {low} to {high} sompi against what it backs; done: {done:?}");
    assert!(steps > 6_000);
}
