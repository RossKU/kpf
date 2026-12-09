//! Review T42 at the engine: the position with a switch a side (249 bytes) as built at e9dcf5f, what it gained since
//! review T41 (docs/DESIGN-RESERVE-EITHER-SIDE.md, "The loop's duties on a call, run from the chain", "Legs of several
//! markets (as built)", "Corrections of review T41"). The scripts run in the rusty-kaspa engine by the builders of
//! `either_build` and `thin_build`, as `either_engine.rs` runs them; the harness below is that file's (by way of
//! `auditT41_either.rs`). The last tests are the model's alone.
//!
//! A test that shows a fault asserts the faulty behaviour as found and says "to turn when corrected". T42-1 to T42-3 are
//! TURNED by the call written again (docs/DESIGN-RESERVE-EITHER-SIDE.md, "The call, written again"): a reserve is called
//! by the note it cannot pay and its positions end one by one, so no statement carries prices for a whole reserve.

use std::cell::RefCell;

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_build::{self as tb};
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::cite;
use kpf_protocol::committee::{blake2b, sign_price, Attestation, CommitteeParams, EpochTable, Member, SignedPrice, EMPTY_TABLE};
use kpf_protocol::cross::{XLeg, XTerms, SIDE_A, SIDE_B};
use kpf_protocol::either::*;
use kpf_protocol::either_build::{self as eb, Behind};
use kpf_protocol::oracle_build::{OBuilt, OLive, OSigned};
use kpf_protocol::reserve::{Priced, Reserve, ReserveRow};
use kpf_protocol::state::{LONG, SHORT};
use kpf_protocol::thin_build::{self as thb, hash_spk, Anchor, Cited, LibScript, Payer};
use kpf_protocol::tx::{KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
/// 10 KAS a unit.
const P10: i64 = 1_000_000_000;
/// 13 KAS a unit.
const P13: i64 = 1_300_000_000;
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
    b[31] = 0x42;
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
    /// The terms of a second market of the same committee.
    fn tpl_of(&self, m: &CMarket) -> BilateralTerms {
        BilateralTerms { market: m.id(), price_max: m.p.price_max, ..self.tpl() }
    }
    fn who_of(&self, key: &[u8; 32]) -> &Keypair {
        [&self.a, &self.b, &self.c, &self.f, &self.w].into_iter().find(|k| xk(k) == *key).expect("a key of the world")
    }
    /// The committee's price of the market for `T0`, written as a note and accepted by a chain block: its citation
    /// (`either_engine.rs`'s).
    fn cited(&self, price: i64) -> Cited {
        let market = self.market.id();
        let cid = Hash::from_bytes(CID);
        let signed: Vec<SignedPrice> = self.members.iter().map(|k| sign_price(k, &cid.as_bytes(), &market, T0, price)).collect();
        let att = Attestation::collect(&self.table.s, &cid.as_bytes(), &market, T0, &signed).expect("a quorum");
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
    let (a, b, c, f, w) = (kp(1), kp(2), kp(3), kp(9), kp(5));
    let members = [kp(101), kp(102), kp(103)];
    let mut keys = KeySet::new();
    for k in [&a, &b, &c, &f, &w] {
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
    W { a, b, c, f, w, keys, lib, scripts, oid: Hash::from_bytes([0x52; 32]), market, members, table, chain: RefCell::new(vec![]) }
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
fn writes(w: &W, sg: &OSigned, h: &[u8; 32]) -> bool {
    let spk = hash_spk(&w.lib, h);
    sg.tx.outputs.iter().any(|o| o.script_public_key == spk)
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

/// An order of side `way` (1 long, 2 short) of the terms `t`, marked or not, that takes a side behind: behind `r` where
/// given, else in the position with `margin`.
#[allow(clippy::too_many_arguments)]
fn order_in(t: &BilateralTerms, owner: &Keypair, r: Option<&Opened>, way: i64, units: i64, limit: i64, margin: i64, marked: bool) -> EitherOrder {
    EitherOrder {
        tpl: known(t.bytes()),
        owner: xk(owner),
        sid: r.map(|o| o.r.s.sid).unwrap_or(NONE),
        direction: way + TAKES_BEHIND + if marked { ORDER_MARK } else { 0 },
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
fn order(w: &W, owner: &Keypair, r: Option<&Opened>, way: i64, units: i64, limit: i64, margin: i64) -> EitherOrder {
    order_in(&w.tpl(), owner, r, way, units, limit, margin, false)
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
fn enter_in(w: &W, t: &BilateralTerms, long: &OLive<EitherOrder>, short: &OLive<EitherOrder>, a: Option<&Opened>, b: Option<&Opened>, row: usize, n: i64, x: i64, k: u32) -> Entered {
    let (t1, t2) = w.takes();
    let ba = a.map(|o| Behind { reserve: &o.r, seed: o.seed, row, take: &t1 });
    let bb = b.map(|o| Behind { reserve: &o.r, seed: o.seed, row, take: if a.is_some() { &t2 } else { &t1 } });
    let f = coin(&w.f, k);
    let (bt, mb) = eb::match_behind(&w.lib, t, long, short, ba.as_ref(), bb.as_ref(), &w.script("KpfOrderMatchBehind"), n, x, w.payer(&w.f, &f)).expect("a match");
    let sg = ok("a match", &bt, &w.keys);
    let pos = find(w, &sg, &mb.m.position.hash(), mb.m.position.clone(), 6_000);
    let ra = mb.a.map(|r| find(w, &sg, &r.hash(), r, 6_000));
    let rb = mb.b.map(|r| find(w, &sg, &r.hash(), r, 6_000));
    Entered { pos, ra, rb }
}
#[allow(clippy::too_many_arguments)]
fn enter(w: &W, long: &OLive<EitherOrder>, short: &OLive<EitherOrder>, a: Option<&Opened>, b: Option<&Opened>, n: i64, x: i64, k: u32) -> Entered {
    enter_in(w, &w.tpl(), long, short, a, b, 0, n, x, k)
}

/// A note applied to its reserve by the payer of its legs' number: the transaction, what the model says, the reserve.
fn apply_e(w: &W, r: &OLive<Reserve>, note: &OLive<EitherNote>, legs: &[XLeg], n: u32) -> (OSigned, Applied, OLive<Reserve>) {
    let f = coin(&w.f, n);
    let (b, a) = eb::apply_behind(&w.lib, r, note, legs, &w.script(eb::payer_of(legs.len())), w.payer(&w.f, &f)).expect("a note applied");
    let sg = ok("a note applied", &b, &w.keys);
    let after = find(w, &sg, &a.reserve.hash(), a.reserve, 6_000);
    (sg, a, after)
}

/// R (A's reserve, 12 KAS) short 10 at 10 behind, against B long in the position with 20 KAS: as `either_cli`'s call.
fn short_book(w: &W, k: u32) -> (Entered, OLive<Reserve>) {
    let n = 10 * SC;
    let oa = open(w, &w.a, 12 * KAS, k);
    let long = place(w, &order(w, &w.b, None, 1, n, P10, 20 * KAS), k + 1);
    let short = place(w, &order(w, &w.a, Some(&oa), 2, n, P10, 0), k + 2);
    let e = enter(w, &long, &short, None, Some(&oa), n, P10, k + 3);
    let rb = e.rb.clone().unwrap();
    (e, rb)
}

/// The market that stands first in a list's order of two (its 32 bytes as four numbers).
fn first_of(a: &BilateralTerms, b: &BilateralTerms) -> bool {
    let n = |m: &[u8; 32]| Priced { market: *m, limit: 0, day: 0, price: 0 }.numbers();
    n(&a.market) < n(&b.market)
}

/// The end `kind` on `side` at the prices `a` (a price a leg), stated by that end's key, the statement as it landed.
fn stated(w: &W, pos: &OLive<Either>, kind: i64, side: i64, a: &[i64], n: u32) -> (OLive<Statement>, PosWithdraw, EitherEnd) {
    let key = pos.s.x.key_of(stater_of(kind, side)).unwrap();
    let who = w.who_of(&key);
    let f = coin(who, n);
    let (b, st, tk, e) = end_built(&w.lib, pos, &w.script(pos.s.named("KpfBiStateBehind")), kind, side, a, T0, w.payer(who, &f)).expect("a statement");
    (nth(&ok("a statement", &b, &w.keys), 0, st, LANDED), tk, e)
}

/// A statement that stood, applied: its note.
fn applied(w: &W, live: &OLive<Statement>, e: &EitherEnd, n: u32) -> OLive<EitherNote> {
    let f = coin(&w.f, n);
    let sa = ok("a statement applied", &tb::bilateral_apply(&w.lib, live, &w.script("KpfStmtApply"), w.payer(&w.f, &f)).expect("applied"), &w.keys);
    find(w, &sa, &e.note.hash(), e.note, 6_600)
}

// ---------------------------------------------------------------- A: no list of prices for a whole reserve

/// T42-1 (critical), TURNED by the call written again (docs/DESIGN-RESERVE-EITHER-SIDE.md, "The call, written again"):
/// no statement carries prices for a whole reserve, so there is no list in which to hide an entry. A close states one
/// price a leg of its own position, and its trace is held to those legs: R (A's reserve, 300 KAS) backs A short 10 at 10
/// against B in the position. B's close at the market's price with a second trace row, of no leg, at 100, is taken by
/// the statement and wrong at its end: disputed at point 0 by R's owner, answered WRONG by
/// `KpfBiAnswerCloseBehind`, the position again. A stranger states nothing on R's positions while R is not called.
#[test]
fn t42_1_a_first_entry_of_a_market_no_row_has_hides_a_false_price() {
    let w = world();
    let n = 10 * SC;
    let oa = open(&w, &w.a, 300 * KAS, 4_600);
    let long = place(&w, &order(&w, &w.b, None, 1, n, P10, 20 * KAS), 4_601);
    let short = place(&w, &order(&w, &w.a, Some(&oa), 2, n, P10, 0), 4_602);
    let e = enter(&w, &long, &short, None, Some(&oa), n, P10, 4_603);
    let rb = e.rb.clone().unwrap();
    assert!(e.pos.s.closed_by_anyone(SIDE_B, &[10 * P10], T0, e.pos.value as i64, xk(&w.c), &rb.s).is_err(), "no stranger closes a position of a reserve not called");
    let (st, tk, en) = ends_seen(&e.pos.s, KIND_POSITION_CLOSE, SIDE_A, &[P10], T0, e.pos.value as i64).unwrap();
    // The forgery: a second row, of no leg of the position, at 100.
    let mut lie = tk.clone();
    let mut extra = lie.rows.last().unwrap().clone();
    extra.a = 10 * P10;
    lie.rows.push(extra);
    let on = e.pos.s.bound(KIND_POSITION_CLOSE, SIDE_A, T0);
    let st2 = Statement { arg: lie.arg(), ..st };
    assert!(!on.end_right(KIND_POSITION_CLOSE, &lie, &st2.stater_key, &st2.outs, st2.held), "a trace of a row more than the legs is wrong at its end");
    let fb = coin(&w.b, 4_604);
    let b = eb::state_behind(&w.lib, &e.pos, &w.script("KpfBiStateBehind"), &st2, &lie.said(), en.note.side, en.note.asked, w.payer(&w.b, &fb)).unwrap();
    let live = nth(&ok("B's close with a row more", &b, &w.keys), 0, st2, LANDED);
    let fa = coin(&w.a, 4_605);
    let (bp, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.a), 0, w.payer(&w.a, &fa)).unwrap();
    let q = nth(&ok("R's owner disputes its end", &bp, &w.keys), 0, q, DISPUTED);
    let ff = coin(&w.f, 4_606);
    let (ba, right) = eb::answer_close_behind(&w.lib, &q, &on, &lie, &w.script("KpfBiAnswerCloseBehind"), xk(&w.f), w.payer(&w.f, &ff), None).unwrap();
    assert!(!right);
    let sa = ok("answered WRONG", &ba, &w.keys);
    assert!(writes(&w, &sa, &e.pos.s.hash()) || writes(&w, &sa, &on.hash()), "the position again: R untouched");
}

// ---------------------------------------------------------------- A: a dust row stops nothing

/// T42-2 (medium), TURNED: a dust row keeps no reserve from its call, since the call reads no row. R (A's reserve, 12
/// KAS) is short 10 at 10 in X against B in the position, and long one sub-unit in Y against C (a resting order of A's of
/// min fill nothing). At 13 KAS in X B closes; its note asks 30 KAS of R's 12.8 and calls it. A stranger closes C's dust
/// position at its own price in Y; its note leaves R's row of Y; R's rows are empty and B's claim is paid its share.
/// Rebuild D: B's note pays the leg's floor (5 KAS) at once and the rest, 25 KAS, is B's claim (was nothing paid and
/// 30 KAS); the dust leg's floor is nothing.
#[test]
fn t42_2_a_dust_leg_in_a_later_market_keeps_a_reserve_from_any_call() {
    let w = world();
    let n = 10 * SC;
    let m2 = CMarket::testnet(CID, [0xc1; 32]);
    let (t1, t2) = (w.tpl(), w.tpl_of(&m2));
    let (tx, ty) = if first_of(&t1, &t2) { (t1, t2) } else { (t2, t1) };
    let half = P10 / 20;
    let mut r = open(&w, &w.a, 12 * KAS, 4_700);
    let long = place(&w, &order_in(&tx, &w.b, None, 1, n, P10, 20 * KAS, true), 4_701);
    let short = place(&w, &order_in(&tx, &w.a, Some(&r), 2, n, P10, 0, true), 4_702);
    let e1 = enter_in(&w, &tx, &long, &short, None, Some(&r), 0, n, P10, 4_703);
    r = Opened { r: e1.rb.clone().unwrap(), seed: r.seed };
    let long = place(&w, &order_in(&ty, &w.a, Some(&r), 1, n, half, 2 * BEHIND_LEAST, true), 4_704);
    let short = place(&w, &order_in(&ty, &w.c, None, 2, 1, half, KAS, true), 4_705);
    let e2 = enter_in(&w, &ty, &long, &short, Some(&r), None, 1, 1, half, 4_706);
    let rs = e2.ra.clone().unwrap();
    assert_eq!((rs.s.rows[0].gross, rs.s.rows[1].gross), (n, 1), "R: 10 units in X, one sub-unit in Y");
    let (live, _, en) = stated(&w, &e1.pos, KIND_POSITION_CLOSE, SIDE_A, &[P13], 4_707);
    let note = applied(&w, &live, &en, 4_708);
    let (s1, a1, rl) = apply_e(&w, &rs, &note, &e1.pos.s.x.legs, 4_709);
    assert_eq!((a1.paid, rl.s.called, rl.s.owed), (5 * KAS, CALLED, 25 * KAS), "B's note calls R, its dust row read by nobody: the leg's floor paid at once, the rest a claim");
    let (claim, _) = a1.claim.unwrap();
    let claim = find(&w, &s1, &claim.hash(), claim, 6_900);
    let fs = coin(&w.f, 4_710);
    let (b, st, _, e) = eb::close_by_anyone(&w.lib, &e2.pos, &rl, &w.script("KpfBiStateBehind"), SIDE_A, &[half], T0, xk(&w.f), w.payer(&w.f, &fs)).expect("a stranger closes the dust position");
    let sg = ok("the dust position closed by a stranger", &b, &w.keys);
    let rl = find(&w, &sg, &rl.s.hash(), rl.s, 6_900);
    let note2 = applied(&w, &nth(&sg, 0, st, LANDED), &e, 4_711);
    let (_, _, rl) = apply_e(&w, &rl, &note2, &e2.pos.s.x.legs, 4_712);
    assert!(rl.s.rows.iter().all(|x| x.gross == 0), "R's rows empty");
    let fp = coin(&w.f, 4_713);
    let (b, sp) = eb::call_pay_behind(&w.lib, &rl, &claim, &w.script("KpfResCallPayBilateral"), w.payer(&w.f, &fp)).expect("B's share");
    ok("B's claim paid its share", &b, &w.keys);
    assert_eq!(sp.paid, rl.s.held, "B, the one claim, is paid all R held");
}

// ---------------------------------------------------------------- C: nothing to lapse for profit

/// T42-3 (high), TURNED: a short reserve has no call to lapse; its note is a fact. R (A's, 12 KAS) is short 10 at 10
/// against B in the position; at 13 B closes. R's owner disputes the close's price: B, the stater, answers it with the
/// committee's price of 13, RIGHT; the close stands, is applied, and its note calls R. What stays (the paper's "Unsafe
/// as built"): a price unanswered within the dispute period lapses, as for every end, and the loop answers rows, not
/// prices. Rebuild D: the note pays the leg's floor (5 KAS) at once and R owes the rest, 25 KAS (was nothing paid and
/// 30 KAS owed).
#[test]
fn t42_3_a_right_call_disputed_at_its_price_lapses_for_the_owner() {
    let w = world();
    let (e, rb) = short_book(&w, 4_800);
    let (live, tk, en) = stated(&w, &e.pos, KIND_POSITION_CLOSE, SIDE_A, &[P13], 4_801);
    let fa = coin(&w.a, 4_802);
    let (bp, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.a), 2, w.payer(&w.a, &fa)).unwrap();
    let q = nth(&ok("R's owner disputes the close's price", &bp, &w.keys), 0, q, DISPUTED);
    let cited = w.cited(P13);
    let fb = coin(&w.b, 4_803);
    let (ba, right) = eb::answer_price_behind(&w.lib, &q, &e.pos.s.bound(KIND_POSITION_CLOSE, SIDE_A, T0), &tk, &w.script("KpfBiAnswerPriceBehind"), (&w.script("KpfPriceCite"), &cited), xk(&w.b), w.payer(&w.b, &fb), None).unwrap();
    assert!(right, "the committee's price");
    let sa = ok("answered RIGHT by B", &ba, &w.keys);
    let again = find(&w, &sa, &live.s.again().hash(), live.s.again(), LANDED);
    let note = applied(&w, &again, &en, 4_804);
    let (_, a, rl) = apply_e(&w, &rb, &note, &e.pos.s.x.legs, 4_805);
    assert_eq!((a.paid, rl.s.called, rl.s.owed), (5 * KAS, CALLED, 25 * KAS), "R called by the note, the leg's floor paid first");
}

// ---------------------------------------------------------------- B: the payers' row map

/// B, checked (no finding): the payers' map of rows, two bits a leg. A's reserve backs A long 5 at 10 in X (row 0) and
/// short 5 at 10 in Y (row 1), against B in the position, merged across markets (both orders marked); B closes at 10 in
/// both. The note applied with the map swapped (each leg out of the other market's row: the books it would write
/// computed as the script writes them, so that only the market's check can refuse it), with both legs in row 0, and
/// with a bit beyond the legs: each refused at the script. The true map is taken.
#[test]
fn t42_b_the_payers_row_map_forged() {
    let w = world();
    let n = 5 * SC;
    let m2 = CMarket::testnet(CID, [0xc1; 32]);
    let (tx, ty) = (w.tpl(), w.tpl_of(&m2));
    let mut r = open(&w, &w.a, 300 * KAS, 4_900);
    let long = place(&w, &order_in(&tx, &w.a, Some(&r), 1, n, P10, 0, true), 4_901);
    let short = place(&w, &order_in(&tx, &w.b, None, 2, n, P10, 30 * KAS, true), 4_902);
    let e1 = enter_in(&w, &tx, &long, &short, Some(&r), None, 0, n, P10, 4_903);
    r = Opened { r: e1.ra.clone().unwrap(), seed: r.seed };
    let long = place(&w, &order_in(&ty, &w.b, None, 1, n, P10, 30 * KAS, true), 4_904);
    let short = place(&w, &order_in(&ty, &w.a, Some(&r), 2, n, P10, 0, true), 4_905);
    // (B long in Y is side A there; turned in the merge.)
    let e2 = enter_in(&w, &ty, &long, &short, None, Some(&r), 1, n, P10, 4_906);
    r = Opened { r: e2.rb.clone().unwrap(), seed: r.seed };
    let f = coin(&w.f, 4_907);
    let (b, m) = eb::merge_behind(&w.lib, &e1.pos, &e2.pos, &w.script("KpfBiMergeBehind"), By::Nobody, w.payer(&w.f, &f)).expect("a merge across markets");
    let sg = ok("two markets merged", &b, &w.keys);
    let pos = find(&w, &sg, &m.hash(), m, 6_000);
    // T42-5, CORRECTED: the model refuses a net of A's long leg in X against its short leg in Y, as the script does
    // (`KpfBiNetBehind`: the two legs' 84 bytes of head equal). (A position as merged, its second leg of 3 units, so that
    // the two do not cancel whole.)
    assert_ne!(pos.s.x.legs[0].market, pos.s.x.legs[1].market);
    let mut fx = pos.s.clone();
    fx.x.legs[1].size = 3 * SC;
    let fpos = OLive { s: fx, op: op(4_913), ..pos.clone() };
    let f = vec![fund_at(xk(&w.f), 4_912, 20_000)];
    assert!(eb::net_behind(&w.lib, &fpos, &w.script("KpfBiNetBehind"), 0, 1, By::Both, w.payer(&w.f, &f)).is_err(), "CORRECTED: the model refuses a net of two markets");
    let fb = coin(&w.b, 4_908);
    let (b, st, _, en) = end_built(&w.lib, &pos, &w.script(pos.s.named("KpfBiStateBehind")), KIND_POSITION_CLOSE, SIDE_B, &[P10, P10], T0, w.payer(&w.b, &fb)).expect("a close at a price a market");
    let sg = ok("B's close", &b, &w.keys);
    let live = nth(&sg, 0, st, LANDED);
    let f = coin(&w.f, 4_909);
    let sa = ok("the close applied", &tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.f, &f)).unwrap(), &w.keys);
    let note = find(&w, &sa, &en.note.hash(), en.note, 6_600);
    let legs = pos.s.x.legs.clone();
    let rs = r.r.s;
    let honest = apply(&rs, &note.s, &legs, note.value as i64).expect("the note applies");
    let script = w.script(eb::payer_of(legs.len()));
    // Each leg's row, as the script would write it under a map `map` (no market's check).
    let written = |map: &[usize]| -> Reserve {
        let mut s = honest.reserve;
        s.rows = rs.rows;
        for (i, l) in legs.iter().enumerate() {
            let q = map[i];
            let row = s.rows[q];
            let (rn, rg) = (row.net - units_as(note.s.side, l), row.gross - l.size);
            // (What the row's legs were entered at loses the leg's, not below nothing, nothing where its gross is:
            // rebuild C, E4 (4a).)
            let ent = row.entered - worth(l.size, l.entry, l.scale);
            let ent = if ent < 0 || rg == 0 { 0 } else { ent };
            s.rows[q] = if rn == 0 && rg == 0 { ReserveRow::EMPTY } else { ReserveRow { net: rn, gross: rg, entered: ent, ..row } };
        }
        s
    };
    let ix = |m: &[u8; 32]| rs.rows.iter().position(|x| x.key.market == *m).unwrap();
    let true_map: Vec<usize> = legs.iter().map(|l| ix(&l.market)).collect();
    assert_eq!(written(&true_map), honest.reserve, "the script's books under the true map are the model's");
    let packed = |map: &[usize]| map.iter().enumerate().map(|(i, q)| q << (2 * i)).sum::<usize>();
    let swapped: Vec<usize> = true_map.iter().map(|q| 1 - q).collect();
    for (what, map, extra) in [("swapped", swapped.clone(), 0usize), ("both in row 0", vec![0, 0], 0), ("a bit beyond the legs", true_map.clone(), 1 << 4)] {
        let forged = Applied { reserve: written(&map), row: Some(packed(&map) + extra), ..honest.clone() };
        if what == "swapped" {
            assert_ne!(forged.reserve, honest.reserve, "the swapped map would write other books");
        }
        let f = coin(&w.f, 4_910);
        refused(&format!("the note applied with the rows {what}"), &eb::apply_behind_as(&w.lib, &r.r, &note, &legs, &forged, &script, w.payer(&w.f, &f)).unwrap(), &w.keys, 1);
    }
    let f = coin(&w.f, 4_911);
    ok("the true map", &eb::apply_behind_as(&w.lib, &r.r, &note, &legs, &honest, &script, w.payer(&w.f, &f)).unwrap(), &w.keys);
}

// ---------------------------------------------------------------- B: the model over three markets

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

const MARKETS: [[u8; 32]; 3] = [[0x31; 32], [0x41; 32], [0x51; 32]];
fn mtpl(k: usize) -> BilateralTerms {
    BilateralTerms { t: terms(), market: MARKETS[k], committee: [0x32; 32], scale: SC, price_max: 100_000_000_000_000, dispute_period: 600, bond_bps: 1_000 }
}
fn mkey(n: u8) -> [u8; 32] {
    [n; 32]
}
fn mreserve(owner: u8, held: i64) -> Reserve {
    reserve_opened(terms(), mkey(owner), held, 1_000).seeded(&[owner ^ 0x55; 32], &mtpl(0).committee)
}
fn morder(k: usize, owner: u8, r: Option<&Reserve>, way: i64, units: i64, limit: i64, margin: i64, marked: bool) -> EitherOrder {
    EitherOrder {
        tpl: known(mtpl(k).bytes()),
        owner: mkey(owner),
        sid: r.map(|r| r.sid).unwrap_or(NONE),
        direction: way + TAKES_BEHIND + if marked { ORDER_MARK } else { 0 },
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
/// The row a reserve takes a leg of `m` in: the market's own, else the first of no market.
fn row_for(rs: &Reserve, m: &[u8; 32]) -> Option<usize> {
    rs.rows.iter().position(|x| x.key.market == *m).or_else(|| rs.rows.iter().position(|x| *x == ReserveRow::EMPTY))
}

struct M {
    rs: Vec<Reserve>,
    pos: Vec<(Either, i64)>,
    notes: Vec<(EitherNote, Vec<XLeg>, i64)>,
    came: i64,
    left: i64,
    first: i64,
    /// Entries a reserve took while, at the entry's price in every row, a call of it was due (the gate reads one row).
    short_after: i64,
    entries: i64,
    done: std::collections::BTreeMap<&'static str, i64>,
}

impl M {
    fn at(&self, sid: &[u8; 32]) -> usize {
        self.rs.iter().position(|r| r.sid == *sid).expect("a reserve of the world")
    }
    fn coins(&self) -> i64 {
        self.rs.iter().map(|r| r.held).sum::<i64>() + self.pos.iter().map(|p| p.1).sum::<i64>() + self.notes.iter().map(|n| n.2).sum::<i64>()
    }
    /// Every coin accounted for; each reserve's row of each market what the positions and notes back in that market,
    /// and no market in two rows.
    fn check(&self, what: &str) {
        assert_eq!(self.coins(), self.first + self.came - self.left, "{what}: every coin is accounted for");
        for (i, r) in self.rs.iter().enumerate() {
            for m in &MARKETS {
                let (mut net, mut gross) = (0i64, 0i64);
                for (p, _) in &self.pos {
                    for s in [SIDE_A, SIDE_B] {
                        if p.sid_of(s) == r.sid {
                            for l in p.x.legs.iter().filter(|l| l.market == *m) {
                                net += units_as(s, l);
                                gross += l.size;
                            }
                        }
                    }
                }
                for (n, legs, _) in &self.notes {
                    for (who, s) in [(n.sid, n.side), (n.payee, 3 - n.side)] {
                        if who == r.sid && !legs.is_empty() {
                            for l in legs.iter().filter(|l| l.market == *m) {
                                net += units_as(s, l);
                                gross += l.size;
                            }
                        }
                    }
                }
                let rows: Vec<&ReserveRow> = r.rows.iter().filter(|x| x.key.market == *m).collect();
                assert!(rows.len() <= 1, "{what}: reserve {i} has one row a market at the most");
                let (rn, rg) = rows.first().map(|x| (x.net, x.gross)).unwrap_or((0, 0));
                assert_eq!((rn, rg), (net, gross), "{what}: reserve {i}'s row of market {:x} is what it backs there", m[0]);
            }
        }
    }
    fn enter(&mut self, g: &mut Rng) {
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
        let k = g.range(0, 2) as usize;
        let n = g.range(1, 40) * SC / 4 + g.range(0, 3);
        let x = P10 * (k as i64 + 1) + g.range(-300, 300) * 1_000_000 + g.range(0, 7);
        let margin = worth(n, x, SC) * 3 / 10 + KAS;
        let marked = g.range(0, 9) > 0;
        let (ia, ib) = (la as usize - 1, lb as usize - 1);
        let long = morder(k, la, ba.then(|| &self.rs[ia]), 1, n, x, margin, marked);
        let short = morder(k, lb, bb.then(|| &self.rs[ib]), 2, n, x, margin, marked || g.range(0, 4) == 0);
        let Ok(m) = either_match(&mtpl(k), &long, long.value(), &short, short.value(), n, x) else { return };
        let leg = m.position.x.legs[0];
        let take_at = |rs: &Reserve, side: i64| row_for(rs, &leg.market).and_then(|r| take(rs, side, &leg, r).ok());
        let ta = if ba { take_at(&self.rs[ia], SIDE_A) } else { None };
        let tb_ = if bb { take_at(&self.rs[ib], SIDE_B) } else { None };
        if (ba && ta.is_none()) || (bb && tb_.is_none()) {
            return;
        }
        for (i, t) in [(ia, ta), (ib, tb_)] {
            if let Some(r) = t {
                self.rs[i] = r;
                self.entries += 1;
                let p: Vec<i64> = r.rows.iter().map(|row| if row.key.market == [0; 32] { 0 } else { P10 * (MARKETS.iter().position(|m| *m == row.key.market).unwrap() as i64 + 1) }).collect();
                if r.call_due([p[0], p[1], p[2], p[3]]) {
                    self.short_after += 1;
                }
            }
        }
        self.came += m.value;
        *self.done.entry("enter").or_insert(0) += 1;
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
        let mk: std::collections::BTreeSet<[u8; 32]> = one.x.legs.iter().map(|l| l.market).collect();
        assert!(mk.len() == 1 || (self.pos[i].0.marked() && self.pos[j].0.marked()), "a merge across markets only of two marked positions");
        *self.done.entry(if mk.len() > 1 { "merge across markets" } else { "merge" }).or_insert(0) += 1;
        let (v1, v2) = (self.pos[i].1, self.pos[j].1);
        let back: i64 = back.iter().map(|b| b.1).sum();
        let v = v1 + v2 - back;
        assert_eq!(v, one.pot());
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
        // (T42-5, corrected: the model nets no two markets, as the script nets none.)
        assert_eq!(e.x.legs[ia].market, e.x.legs[ib].market, "a net of one market");
        self.came += least - moved;
        *self.done.entry("net").or_insert(0) += 1;
        let pieces = e.net_pieces(ia, ib).unwrap().to_vec();
        self.pos[i] = (after, v - moved);
        self.notes.push((note, pieces, least));
    }
    fn end(&mut self, g: &mut Rng, at: Option<i64>) -> bool {
        if self.pos.is_empty() {
            return false;
        }
        let i = g.range(0, self.pos.len() as i64 - 1) as usize;
        let (e, v) = self.pos[i].clone();
        let mp: Vec<i64> = (0..3).map(|k| at.map(|p| p * (k + 1)).unwrap_or_else(|| P10 * (k + 1) * g.range(50, 200) / 100 + g.range(0, 99))).collect();
        let prices: Vec<i64> = e.x.legs.iter().map(|l| mp[MARKETS.iter().position(|m| *m == l.market).unwrap()]).collect();
        let side = if g.coin() { SIDE_A } else { SIDE_B };
        let kind = if g.range(0, 3) == 0 { KIND_POSITION_LIQUIDATE } else { KIND_POSITION_CLOSE };
        let Ok((_, _, end_)) = ends_seen(&e, kind, side, &prices, T0, v) else { return false };
        let due = end_.due.map(|d| d.1).unwrap_or(0);
        assert_eq!(end_.note_value + due, v);
        self.left += due;
        self.notes.push((end_.note, e.x.legs.clone(), end_.note_value));
        self.pos.remove(i);
        *self.done.entry("end").or_insert(0) += 1;
        true
    }
    fn apply(&mut self, i: usize) -> bool {
        let (n, legs, v) = self.notes[i].clone();
        let r = self.at(&n.sid);
        let Ok(a) = apply(&self.rs[r], &n, &legs, v) else { return false };
        if let Some(packed) = a.row.filter(|_| !legs.is_empty()) {
            for (k, l) in legs.iter().enumerate() {
                let q = (packed >> (2 * k)) & 3;
                assert_eq!(self.rs[r].rows[q].key.market, l.market, "the map names each leg's own market's row");
            }
        }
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
}

/// B (model): random sequences over three markets of one committee, orders marked nine times in ten: entries in every
/// cell, merges (across markets only of marked positions), nets (of one market only), ends at a price a market, notes
/// applied in any order. After each step every coin is accounted for and each reserve's row of each market equals what
/// the positions and notes back in that market; each payer's map names each leg's own row. Counts the entries a
/// reserve took while a call of it was due at the entries' prices (the gate reads one row: SC-2, listed as unsafe).
#[test]
fn t42_e_rows_by_market_over_three_markets_in_the_model() {
    let (mut steps, mut short_after, mut entries) = (0usize, 0i64, 0i64);
    let mut done: std::collections::BTreeMap<&'static str, i64> = Default::default();
    for seed in 1..=16u64 {
        let mut g = Rng(0x2545_f491_4f6c_dd1d ^ (seed * 0x1000_0003));
        let rs: Vec<Reserve> = (1..=3u8).map(|k| mreserve(k, 150 * KAS + k as i64 * 37)).collect();
        let first = rs.iter().map(|r| r.held).sum();
        let mut m = M { rs, pos: vec![], notes: vec![], came: 0, left: 0, first, short_after: 0, entries: 0, done: Default::default() };
        for step in 0..240 {
            let act = g.range(0, 9);
            match act {
                0..=2 => m.enter(&mut g),
                3 | 4 => m.merge(&mut g),
                5 => m.net(&mut g),
                6 => {
                    m.end(&mut g, None);
                }
                _ => {
                    if !m.notes.is_empty() {
                        let i = g.range(0, m.notes.len() as i64 - 1) as usize;
                        m.apply(i);
                    }
                }
            }
            m.check(&format!("seed {seed} step {step} (act {act})"));
            steps += 1;
        }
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
        for (i, r) in m.rs.iter().enumerate() {
            assert!(r.rows.iter().all(|x| x.net == 0 && x.gross == 0), "seed {seed}: reserve {i}'s rows are empty");
        }
        short_after += m.short_after;
        entries += m.entries;
        for (k, v) in &m.done {
            *done.entry(k).or_insert(0) += v;
        }
    }
    println!("T42-E: {steps} steps over three markets; {short_after} of {entries} takes left the reserve with a call due at the entries' prices; done: {done:?}");
    assert!(done.get("merge across markets").copied().unwrap_or(0) > 20, "merges across markets were made");
}

/// B (model), the gate reads one row, with numbers, TURNED by rebuild C (docs/DESIGN-IR-CORRECTIONS.md E4 (4a)). As
/// found, a reserve of 100 KAS took one-sided legs of 1,150 KAS in three markets, each passing its row's gate (the row's
/// upper requirement, 8.63 % of the leg's notional, within 100 KAS); after the third its lower level was about 2.2 times
/// what it held, and a call of it was due at the very entry prices. Now the take's gate reads every row, each other row
/// at what its legs were entered at: the first market's leg is taken (99.245 KAS of 100); the second market's of the
/// same size is refused (the two rows ask twice what the reserve holds); a leg within what is left (half a unit, 0.4315
/// KAS) is taken; no call is due at the entry prices. `either_engine`'s and `auditIR4_rebuildB`'s gate over every row
/// is the same rule at the engine.
#[test]
fn t42_4_the_gate_reads_every_row_refused() {
    let mut rs = mreserve(1, 100 * KAS);
    let leg = |k: usize, units: i64| XLeg { dir: SHORT, ..mtpl(k).leg(units, P10) };
    let _ = LONG;
    rs = take(&rs, SIDE_A, &leg(0, 115 * SC), row_for(&rs, &MARKETS[0]).unwrap()).expect("the first market's leg");
    assert_eq!(rows_need(&rs), Some(9_924_500_000), "its row at its entries: 99.245 KAS");
    let r1 = row_for(&rs, &MARKETS[1]).unwrap();
    let why = take(&rs, SIDE_A, &leg(1, 115 * SC), r1).expect_err("the second market's leg of the same size");
    assert!(why.to_string().contains("every row"), "{why}");
    assert!(take(&rs, SIDE_A, &leg(1, SC), r1).is_err(), "a unit there (0.863 KAS) is beyond the 0.755 KAS left");
    rs = take(&rs, SIDE_A, &leg(1, SC / 2), r1).expect("half a unit (0.4315 KAS) fits");
    assert!(take(&rs, SIDE_A, &leg(2, SC / 2), row_for(&rs, &MARKETS[2]).unwrap()).is_err(), "and nothing more in a third market");
    assert!(rows_need(&rs).unwrap() <= rs.held);
    println!("T42-4 turned: held {} sompi; the rows at their entries {:?}; a call due at the entry prices: {}", rs.held, rows_need(&rs), rs.call_due([P10, P10, P10, 0]));
    assert!(!rs.call_due([P10, P10, P10, 0]), "no call due at the very prices it entered at");
}
