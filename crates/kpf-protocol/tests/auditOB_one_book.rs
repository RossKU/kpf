//! One book a market (docs/DESIGN-ONE-BOOK.md), at the engine: every order of a market, a side in the position or behind
//! a reserve, with a holding fee or without, of one form (tag 32, ten numbers, the fee the last) and one 201-byte
//! template, crossing each other. The order whose output landed first rests (the long at one DAA score) and the match
//! writes its fee alone; the other order's number is the most it pays. A fee of nothing writes a position of no fee.
//!
//! - `ob_1_*`: a resting order of no fee taken by a crossing order willing to pay, and a resting order that pays taken
//!   by a crossing order of no fee.
//! - `ob_2_*`: a resting order's fee refused by a crossing order whose bound is short by one, taken at the bound.
//! - `ob_3_*`: the fee written is the resting order's: the sender's forgeries of any other refused.
//! - `ob_4_*`: the landings decide who rests; a tie to the long.
//! - `ob_5_*`: each cell (both in the position, A behind, B behind, both behind) matched across fee numbers, and a
//!   reserve that pays the fee holding thirty days of it.
//! - `ob_6_*`: a zero fee writes a position of no fee; a fee that rounds to nothing a unit is refused.
//! - `ob_7_*`: every line of the match a sompi off refused, in both matches.
//! - `ob_8_*`: the five scripts' sizes, and the deepest stack each asked here, of 244.
//! - `ob_9_*`: the fee's bound of 500 bp a day (50,000) and one past it, placed and matched; above a tenth of the
//!   market's limit the unit's fee held to the limit over 200.
//!
//! The scaffolding is `auditIR10_ir9.rs`'s, cut down (each test file of this crate is its own crate).

#![allow(dead_code)]

use std::cell::RefCell;

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_build::{self as tb};
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::cross::{XTerms, SIDE_A, SIDE_B};
use kpf_protocol::either::*;
use kpf_protocol::either_build::{self as eb, Behind};
use kpf_protocol::oracle_build::{OBuilt, OLive, OSigned};
use kpf_protocol::reserve::Reserve;
use kpf_protocol::thin_build::{self as thb, hash_spk, Anchor, LibScript, Payer};
use kpf_protocol::tx::{KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

mod stack;

const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
/// 10 KAS a unit.
const P10: i64 = 1_000_000_000;
const CID: [u8; 32] = [0x63; 32];

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x6b;
    TransactionOutpoint { transaction_id: TransactionId::from_bytes(b), index: 0 }
}
fn coin(who: &Keypair, n: u32) -> Vec<KeyUtxo> {
    vec![KeyUtxo { outpoint: op(10_000 + n), amount: 1_000 * KAS as u64, daa: 6_000, key: xk(who) }]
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
    most: RefCell<std::collections::BTreeMap<String, usize>>,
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
        [&self.a, &self.b, &self.c, &self.f].into_iter().find(|k| xk(k) == *key).expect("a key of the world")
    }
    fn stack_of(&self, name: &str, sg: &OSigned) -> usize {
        let d = (0..sg.tx.inputs.len()).filter(|i| sg.input_labels.get(*i).is_some_and(|l| kpf_protocol::split::whole_label(l) == kpf_protocol::split::whole_label(name))).map(|i| stack::deepest_at(sg, i).1).max().unwrap_or(0);
        let mut m = self.most.borrow_mut();
        let e = m.entry(kpf_protocol::split::whole_label(name)).or_insert(0);
        *e = (*e).max(d);
        d
    }
}

impl Drop for W {
    fn drop(&mut self) {
        println!("the deepest stack each script asked here, of 244: {:?}", self.most.borrow());
    }
}

fn world() -> W {
    let (a, b, c, f) = (kp(1), kp(2), kp(3), kp(9));
    let mut keys = KeySet::new();
    for k in [&a, &b, &c, &f] {
        keys.add_keypair(*k);
    }
    let market = CMarket::testnet(Hash::from_bytes(CID).as_bytes(), [0xc0; 32]);
    let funds = vec![KeyUtxo { amount: 2_000 * KAS as u64, ..coin(&f, 1)[0] }];
    let (g, lib) = tb::bilateral_lib_genesis(1, 13 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = tb::bilateral_lib_scripts(&gs.tx, 6_000);
    W { a, b, c, f, keys, lib, scripts, oid: Hash::from_bytes([0x62; 32]), market, most: RefCell::new(Default::default()) }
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
fn ok(what: &str, b: &OBuilt, keys: &KeySet) -> OSigned {
    // (Every other part of its source refuses what this one takes: docs/DESIGN-SPLIT.md, decision 267.)
    b.refused_by_other_parts(keys).unwrap_or_else(|e| panic!("{what}: {e}"));
    let sg = b.sign(keys).unwrap_or_else(|e| panic!("{what}: the builder: {e}"));
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    assert!(v.is_ok(), "{what}: refused at {:?} {:?}", (0..sg.tx.inputs.len()).filter(|i| !v.input_ok(*i)).collect::<Vec<_>>(), v.tx_errors);
    sg
}
/// The engine refuses it, at one input at the least.
fn refused(what: &str, b: &OBuilt, keys: &KeySet) {
    let sg = b.sign(keys).unwrap_or_else(|e| panic!("{what}: the builder: {e}"));
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    assert!(!v.is_ok(), "{what}: ACCEPTED");
}

#[derive(Clone)]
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

/// An order of side `way` (1 long, 2 short) that may face a side behind, with the fee `fee`: behind `r` where given,
/// else in the position with `margin`.
fn order(w: &W, owner: &Keypair, r: Option<&Opened>, way: i64, units: i64, limit: i64, margin: i64, fee: i64) -> EitherOrder {
    EitherOrder {
        tpl: w.tpl().hash(),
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
        fee,
        first: 0,
        seed: [0; 8],
    }
}

/// `o` placed by `KpfOrderPlace` (a reserve's order its terms whole): it landed at `daa`.
fn place_at(w: &W, o: &EitherOrder, n: u32, daa: u64) -> OLive<EitherOrder> {
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let f = coin(w.who_of(&o.owner), n);
    let b = eb::place_behind(&w.lib, &anchor, &w.script("KpfOrderPlace"), o, &w.tpl().bytes(), w.payer(w.who_of(&o.owner), &f)).expect("a placement");
    let sg = ok("an order placed", &b, &w.keys);
    w.stack_of("KpfOrderPlace", &sg);
    find(w, &sg, &o.hash(), *o, daa)
}

/// An order of a side in the position, as `KpfOrderMatch`'s builder takes it (the same state, the same output).
fn side(o: &OLive<EitherOrder>, daa: u64) -> OLive<BilateralOrder> {
    OLive { s: o.s.in_position().expect("an order of a side in the position"), value: o.value, id: o.id, op: o.op, daa }
}

/// Two sides in the position: the long and the short, landed at `dl` and `ds`, matched by `KpfOrderMatch` for `n` at `x`.
fn match183(w: &W, l: &OLive<EitherOrder>, s: &OLive<EitherOrder>, dl: u64, ds: u64, n: i64, x: i64, k: u32) -> kpf_protocol::error::Result<(OBuilt, BilateralMatched)> {
    let f = coin(&w.f, k);
    tb::bilateral_match(&w.lib, &w.tpl(), &side(l, dl), &side(s, ds), &w.script("KpfOrderMatch"), n, x, w.payer(&w.f, &f))
}

/// The same with what is written as given (a test's forgery), born of the two orders shown at their landings
/// (docs/DESIGN-LAYOUT-W3.md, "As built, build BIRTH": a forgery of one match's position shown other orders or landings is
/// refused for what it forges, not for its births).
fn match183_as(w: &W, l: &OLive<EitherOrder>, s: &OLive<EitherOrder>, dl: u64, ds: u64, n: i64, x: i64, m: &BilateralMatched, k: u32) -> OBuilt {
    match183_as_kept(w, l, s, dl, ds, n, x, &m.clone().born([l.s.seed, s.s.seed], [dl as i64, ds as i64]), k)
}

/// The same with the births as given (a forgery of a birth or of a rest's seed).
#[allow(clippy::too_many_arguments)]
fn match183_as_kept(w: &W, l: &OLive<EitherOrder>, s: &OLive<EitherOrder>, dl: u64, ds: u64, n: i64, x: i64, m: &BilateralMatched, k: u32) -> OBuilt {
    let f = coin(&w.f, k);
    tb::bilateral_match_as(&w.lib, &w.tpl().bytes(), &side(l, dl), &side(s, ds), &w.script("KpfOrderMatch"), n, x, m, w.payer(&w.f, &f)).expect("built")
}

/// A side behind or both: the long and the short, with each side behind's reserve, matched by `KpfOrderMatchBehind`.
#[allow(clippy::too_many_arguments)]
fn match249(w: &W, l: &OLive<EitherOrder>, s: &OLive<EitherOrder>, a: Option<&Opened>, b: Option<&Opened>, n: i64, x: i64, k: u32) -> kpf_protocol::error::Result<(OBuilt, eb::MatchedBehind)> {
    let (t1, t2) = w.takes();
    let ba = a.map(|o| Behind { reserve: &o.r, seed: o.seed, row: 0, take: &t1 });
    let bb = b.map(|o| Behind { reserve: &o.r, seed: o.seed, row: 0, take: if a.is_some() { &t2 } else { &t1 } });
    let f = coin(&w.f, k);
    eb::match_behind(&w.lib, &w.tpl(), l, s, ba.as_ref(), bb.as_ref(), &w.script("KpfOrderMatchBehind"), n, x, w.payer(&w.f, &f))
}

/// The same with the position, the takes and the fee written as given (a test's forgery), born of the two orders shown
/// (docs/DESIGN-LAYOUT-W3.md, "As built, build BIRTH").
#[allow(clippy::too_many_arguments)]
fn match249_as(w: &W, l: &OLive<EitherOrder>, s: &OLive<EitherOrder>, a: Option<&Opened>, b: Option<&Opened>, n: i64, x: i64, m: &EitherMatched, ra: Option<&Reserve>, rb: Option<&Reserve>, fee: Option<(i64, i64)>, k: u32) -> OBuilt {
    match249_as_kept(w, l, s, a, b, n, x, &m.clone().born([l.s.seed, s.s.seed], [l.daa as i64, s.daa as i64]), ra, rb, fee, k)
}

/// The same with the births as given (a forgery of a birth or of a rest's seed).
#[allow(clippy::too_many_arguments)]
fn match249_as_kept(w: &W, l: &OLive<EitherOrder>, s: &OLive<EitherOrder>, a: Option<&Opened>, b: Option<&Opened>, n: i64, x: i64, m: &EitherMatched, ra: Option<&Reserve>, rb: Option<&Reserve>, fee: Option<(i64, i64)>, k: u32) -> OBuilt {
    let (t1, t2) = w.takes();
    let ba = a.map(|o| Behind { reserve: &o.r, seed: o.seed, row: 0, take: &t1 });
    let bb = b.map(|o| Behind { reserve: &o.r, seed: o.seed, row: 0, take: if a.is_some() { &t2 } else { &t1 } });
    let f = coin(&w.f, k);
    eb::match_built(&w.lib, &w.tpl().bytes(), l, s, ba.as_ref(), bb.as_ref(), &w.script("KpfOrderMatchBehind"), n, x, m, ra, rb, fee, w.payer(&w.f, &f)).expect("built")
}

fn stacks249(w: &W, sg: &OSigned) {
    w.stack_of("KpfResTakeLeg", sg);
    w.stack_of("KpfOrderMatchBehind", sg);
}

// ---------------------------------------------------------------- the tests

/// A resting order of no fee taken by a crossing order willing to pay 3 bp a day: no fee is written, a position of no
/// fee (111-byte leg, no flag). The reverse: a resting order that pays 1 bp a day taken by a crossing order of no fee
/// (it pays nothing and may be paid): the resting order's fee is written, the leg of 129 bytes and the flag.
#[test]
fn ob_1_a_resting_order_of_no_fee_and_one_that_pays_each_taken_across_fee_numbers() {
    let w = world();
    let n = 10 * SC;
    // (The long rests at no fee; the short crosses, willing to pay 3 bp.)
    let l = place_at(&w, &order(&w, &w.a, None, 1, n, P10, 20 * KAS, 0), 11, 6_000);
    let s = place_at(&w, &order(&w, &w.b, None, 2, n, P10, 20 * KAS, 300), 12, 6_100);
    let (b, m) = match183(&w, &l, &s, 6_000, 6_100, n, P10, 13).expect("a match");
    let sg = ok("a resting order of no fee taken by one willing to pay", &b, &w.keys);
    w.stack_of("KpfOrderMatch", &sg);
    assert!(!m.position.has_fee() && !m.position.flagged(), "no fee is written: the resting order asked none");
    assert_eq!(m.position.count, 1, "one leg, no flag (the long faces either: unmarked)");
    // (The reverse: the long rests paying 1 bp a day; the short crosses, of no fee: it pays nothing and is paid.)
    let l = place_at(&w, &order(&w, &w.a, None, 1, n, P10, 20 * KAS, 100), 21, 6_000);
    let s = place_at(&w, &order(&w, &w.b, None, 2, n, P10, 20 * KAS, 0), 22, 6_100);
    let (b, m) = match183(&w, &l, &s, 6_000, 6_100, n, P10, 23).expect("a match");
    let sg = ok("a resting order that pays taken by one of no fee", &b, &w.keys);
    w.stack_of("KpfOrderMatch", &sg);
    let f = m.position.fee_of(0).expect("the resting order's fee is written");
    assert_eq!(f.fee, unit_fee(P10, 100).unwrap(), "the long pays 1 bp a day of the price a unit");
    assert!(f.fee > 0, "above zero: the long pays the short");
    assert_eq!(f.from, 6_100, "counted from the later landing");
    assert!(m.position.flagged() && m.position.count == 1 + FEE_FLAG * MARK, "the flag of a holding fee");
    assert_eq!(fee_leg_bytes(&m.position.legs[0], Some(&f)).len(), FEE_LEG_LEN, "the leg of 129 bytes");
}

/// A resting short asks to be paid 1 bp a day (its number -100: it pays minus one basis point). A crossing long whose
/// number is 99 (it pays at most 0.99 bp) is refused by the model, and by the script where the sender forges it; at 100
/// it is taken, and the long pays 1 bp a day.
#[test]
fn ob_2_a_resting_fee_refused_by_a_crossing_bound_short_by_one() {
    let w = world();
    let n = 10 * SC;
    let s = place_at(&w, &order(&w, &w.b, None, 2, n, P10, 20 * KAS, -100), 31, 6_000);
    let l99 = place_at(&w, &order(&w, &w.a, None, 1, n, P10, 20 * KAS, 99), 32, 6_100);
    let short = match183(&w, &l99, &s, 6_100, 6_000, n, P10, 33);
    assert!(short.is_err(), "the model refuses a crossing bound short by one");
    assert!(fee_written(99, -100, [6_100, 6_000]).is_err(), "the two numbers sum below nothing");
    // (The sender forges it: the position the resting short asks, the long's bound 99.)
    let l100 = place_at(&w, &order(&w, &w.a, None, 1, n, P10, 20 * KAS, 100), 34, 6_100);
    let (_, m) = match183(&w, &l100, &s, 6_100, 6_000, n, P10, 35).expect("a match at the bound");
    refused("the match of a crossing long that pays at most 0.99 bp, the resting short asking 1", &match183_as(&w, &l99, &s, 6_100, 6_000, n, P10, &BilateralMatched { long: BilateralRest::Nothing, ..m.clone() }, 36), &w.keys);
    let (b, m) = match183(&w, &l100, &s, 6_100, 6_000, n, P10, 37).expect("a match at the bound");
    ok("the crossing long at its bound", &b, &w.keys);
    assert_eq!(m.position.fee_of(0).map(|f| f.fee), Some(unit_fee(P10, 100).unwrap()), "the long pays the 1 bp the resting short asked");
    // (The same of a side behind: a reserve's resting short that asks to be paid 1 bp, a crossing long in the position
    // whose bound is short by one.)
    let r = open(&w, &w.c, 200 * KAS, 38);
    let rs = place_at(&w, &order(&w, &w.c, Some(&r), 2, n, P10, 0, -100), 39, 6_000);
    let l99 = place_at(&w, &order(&w, &w.a, None, 1, n, P10, 20 * KAS, 99), 40, 6_100);
    assert!(match249(&w, &l99, &rs, None, Some(&r), n, P10, 41).is_err(), "the model refuses it behind a reserve too");
    let l100 = place_at(&w, &order(&w, &w.a, None, 1, n, P10, 20 * KAS, 100), 42, 6_100);
    let (b, mb) = match249(&w, &l100, &rs, None, Some(&r), n, P10, 43).expect("a match at the bound");
    let forged = match249_as(&w, &l99, &rs, None, Some(&r), n, P10, &mb.m, None, mb.b.as_ref(), mb.m.position.x.fee_of(0).map(|f| (f.fee, f.from)), 44);
    refused("the match behind of a crossing long short by one", &forged, &w.keys);
    let sg = ok("the match behind at the bound", &b, &w.keys);
    stacks249(&w, &sg);
}

/// The fee written is the resting order's. The long rests paying 2 bp a day; the short crosses paying at most 0.5
/// bp (so it may be paid anything from minus 0.5 to 2 bp). Every other fee in that band, the short's own number, and no
/// fee at all, forged by the sender, is refused; only the long's 2 bp is taken.
#[test]
fn ob_3_the_fee_written_is_the_resting_orders_never_the_senders() {
    let w = world();
    let n = 10 * SC;
    let l = place_at(&w, &order(&w, &w.a, None, 1, n, P10, 20 * KAS, 200), 51, 6_000);
    let s = place_at(&w, &order(&w, &w.b, None, 2, n, P10, 20 * KAS, 50), 52, 6_100);
    let (b, m) = match183(&w, &l, &s, 6_000, 6_100, n, P10, 53).expect("a match");
    let f = m.position.fee_of(0).expect("a fee");
    assert_eq!(f.fee, unit_fee(P10, 200).unwrap(), "the resting long's 2 bp");
    for (k, what) in [(100, "1 bp, within both bounds"), (-50, "the crossing short's own number"), (199, "a hundredth of a basis point less")] {
        let mut x = m.clone();
        x.position.fees = vec![Some(HoldingFee { fee: unit_fee(P10, k).unwrap(), from: f.from })];
        refused(&format!("the sender's fee: {what}"), &match183_as(&w, &l, &s, 6_000, 6_100, n, P10, &x, 54), &w.keys);
    }
    let mut none = m.clone();
    none.position.fees = vec![];
    none.position.count = 1;
    refused("no fee at all, where the resting order asked one", &match183_as(&w, &l, &s, 6_000, 6_100, n, P10, &none, 55), &w.keys);
    ok("the resting order's fee", &b, &w.keys);
    // (Behind a reserve: the reserve's long rests paying 2 bp, its take holding thirty days of it; the sender's 1 bp is
    // refused by the match and the take alike.)
    let r = open(&w, &w.c, 200 * KAS, 56);
    let rl = place_at(&w, &order(&w, &w.c, Some(&r), 1, n, P10, 0, 200), 57, 6_000);
    let s = place_at(&w, &order(&w, &w.b, None, 2, n, P10, 20 * KAS, 50), 58, 6_100);
    let (b, mb) = match249(&w, &rl, &s, Some(&r), None, n, P10, 59).expect("a match behind");
    let f = mb.m.position.x.fee_of(0).expect("a fee");
    assert_eq!(f.fee, unit_fee(P10, 200).unwrap(), "the resting reserve's 2 bp");
    let mut x = mb.m.clone();
    x.position.x.fees = vec![Some(HoldingFee { fee: unit_fee(P10, 100).unwrap(), from: f.from })];
    let leg = w.tpl().leg(n, P10);
    let ra = take_fee(&r.r.s, SIDE_A, &leg, x.position.x.fee_of(0).as_ref(), 0).expect("the forged take");
    refused("the sender's 1 bp behind a reserve", &match249_as(&w, &rl, &s, Some(&r), None, n, P10, &x, Some(&ra), None, Some((x.position.x.fee_of(0).unwrap().fee, f.from)), 60), &w.keys);
    let sg = ok("the resting reserve's fee", &b, &w.keys);
    stacks249(&w, &sg);
}

/// The same two orders, the long paying at most 2 bp, the short at most 0.5: where the long landed first its 2 bp are
/// written; where the short did, its 0.5 bp (the short pays, `k` below zero); at one DAA score the long rests. Each
/// landing's position is refused at the other's.
#[test]
fn ob_4_the_landings_decide_who_rests_a_tie_to_the_long() {
    let w = world();
    let n = 10 * SC;
    let l = place_at(&w, &order(&w, &w.a, None, 1, n, P10, 20 * KAS, 200), 61, 6_000);
    let s = place_at(&w, &order(&w, &w.b, None, 2, n, P10, 20 * KAS, 50), 62, 6_000);
    let (b1, m1) = match183(&w, &l, &s, 6_000, 6_100, n, P10, 63).expect("the long first");
    let (b2, m2) = match183(&w, &l, &s, 6_100, 6_000, n, P10, 64).expect("the short first");
    let (b3, m3) = match183(&w, &l, &s, 6_050, 6_050, n, P10, 65).expect("one DAA score");
    assert_eq!(m1.position.fee_of(0).unwrap().fee, unit_fee(P10, 200).unwrap(), "the long landed first: its 2 bp, the long pays");
    assert_eq!(m2.position.fee_of(0).unwrap().fee, unit_fee(P10, -50).unwrap(), "the short landed first: its 0.5 bp, the short pays");
    assert_eq!(m3.position.fee_of(0).unwrap().fee, unit_fee(P10, 200).unwrap(), "a tie: the long rests");
    assert!(long_rests([6_050, 6_050]) && long_rests([6_000, 6_100]) && !long_rests([6_100, 6_000]));
    for (b, what) in [(&b1, "the long first"), (&b2, "the short first"), (&b3, "a tie")] {
        let sg = ok(what, b, &w.keys);
        w.stack_of("KpfOrderMatch", &sg);
    }
    refused("the long's fee where the short landed first", &match183_as(&w, &l, &s, 6_100, 6_000, n, P10, &BilateralMatched { position: m1.position.stamped(match_stamp(6_100, 6_000)), ..m1.clone() }, 66), &w.keys);
    refused("the short's fee where the long landed first", &match183_as(&w, &l, &s, 6_000, 6_100, n, P10, &BilateralMatched { position: m2.position.stamped(match_stamp(6_000, 6_100)), ..m2.clone() }, 67), &w.keys);
}

/// Each cell matched across fee numbers: both in the position (the long rests asking to be paid 1 bp, the short
/// crosses at 3); A behind (the reserve's long rests paying 1.5 bp, a crossing short of no fee: the reserve holds thirty
/// days of it); B behind (a long in the position rests paying 2 bp, the reserve's short crosses asking at least 1:
/// nothing held); both behind (the short's reserve rests paying 1 bp, the long's crosses of no fee).
#[test]
fn ob_5_each_cell_matched_across_fee_numbers() {
    let w = world();
    let n = 10 * SC;
    let leg = w.tpl().leg(n, P10);
    // Both in the position.
    let l = place_at(&w, &order(&w, &w.a, None, 1, n, P10, 20 * KAS, -100), 71, 6_000);
    let s = place_at(&w, &order(&w, &w.b, None, 2, n, P10, 20 * KAS, 300), 72, 6_100);
    let (b, m) = match183(&w, &l, &s, 6_000, 6_100, n, P10, 73).expect("both in the position");
    let sg = ok("both in the position", &b, &w.keys);
    w.stack_of("KpfOrderMatch", &sg);
    assert_eq!(m.position.fee_of(0).unwrap().fee, unit_fee(P10, -100).unwrap(), "the short pays the 1 bp the resting long asked");
    // A behind.
    let ra = open(&w, &w.c, 300 * KAS, 74);
    let rl = place_at(&w, &order(&w, &w.c, Some(&ra), 1, n, P10, 0, 150), 75, 6_000);
    let s = place_at(&w, &order(&w, &w.b, None, 2, n, P10, 20 * KAS, 0), 76, 6_100);
    let (b, mb) = match249(&w, &rl, &s, Some(&ra), None, n, P10, 77).expect("A behind");
    let sg = ok("A behind", &b, &w.keys);
    stacks249(&w, &sg);
    let f = mb.m.position.x.fee_of(0).expect("the reserve's fee");
    assert_eq!(f.fee, unit_fee(P10, 150).unwrap(), "the reserve's long pays 1.5 bp");
    let held = bound_of(SIDE_A, &leg, Some(&f)).unwrap();
    assert!(held > 0, "the reserve pays: thirty days of the fee held");
    assert_eq!(mb.a.unwrap().basis - ra.r.s.basis, worth(n, P10, SC) + held, "the basis takes the leg's entry and thirty days of its fee");
    assert!(mb.m.position.flagged(), "the flag of a holding fee on the 249 form");
    // B behind.
    let rb = open(&w, &w.c, 300 * KAS, 78);
    let l = place_at(&w, &order(&w, &w.a, None, 1, n, P10, 20 * KAS, 200), 79, 6_000);
    let rs = place_at(&w, &order(&w, &w.c, Some(&rb), 2, n, P10, 0, -100), 80, 6_100);
    let (b, mb) = match249(&w, &l, &rs, None, Some(&rb), n, P10, 81).expect("B behind");
    let sg = ok("B behind", &b, &w.keys);
    stacks249(&w, &sg);
    let f = mb.m.position.x.fee_of(0).expect("the long's fee");
    assert_eq!(f.fee, unit_fee(P10, 200).unwrap(), "the resting long pays its 2 bp to the reserve's short");
    assert_eq!(bound_of(SIDE_B, &leg, Some(&f)), Some(0), "the reserve is paid: nothing held");
    // Both behind.
    let r1 = open(&w, &w.a, 300 * KAS, 82);
    let r2 = open(&w, &w.b, 300 * KAS, 83);
    let l = place_at(&w, &order(&w, &w.a, Some(&r1), 1, n, P10, 0, 0), 84, 6_100);
    let s = place_at(&w, &order(&w, &w.b, Some(&r2), 2, n, P10, 0, 100), 85, 6_000);
    let (b, mb) = match249(&w, &l, &s, Some(&r1), Some(&r2), n, P10, 86).expect("both behind");
    let sg = ok("both behind", &b, &w.keys);
    stacks249(&w, &sg);
    let f = mb.m.position.x.fee_of(0).expect("the short's fee");
    assert_eq!(f.fee, unit_fee(P10, -100).unwrap(), "the resting short pays 1 bp");
    assert!(bound_of(SIDE_B, &leg, Some(&f)).unwrap() > 0 && bound_of(SIDE_A, &leg, Some(&f)) == Some(0), "the short's reserve holds thirty days; the long's nothing");
}

/// A resting order of no fee, a crossing order willing to pay 5 bp: a position of no fee, the leg of 111 bytes and no
/// flag, which every script of no fee follows (a merge of no fee takes it). A resting fee that rounds to no sompi a unit
/// at the match's price is refused by the model and the script.
#[test]
fn ob_6_a_zero_fee_writes_a_position_of_no_fee() {
    let w = world();
    let n = 10 * SC;
    let s = place_at(&w, &order(&w, &w.b, None, 2, n, P10, 20 * KAS, 0), 91, 6_000);
    let l = place_at(&w, &order(&w, &w.a, None, 1, n, P10, 20 * KAS, 500), 92, 6_100);
    let (b, m) = match183(&w, &l, &s, 6_100, 6_000, n, P10, 93).expect("a match");
    ok("a zero fee", &b, &w.keys);
    assert!(m.position.fees.iter().all(|f| f.is_none()) && !m.position.flagged(), "no fee, no flag");
    assert_eq!(m.position.leg_bytes_at(0).len(), 111, "the leg of 111 bytes");
    // (Behind a reserve: the same.)
    let r = open(&w, &w.c, 200 * KAS, 94);
    let rs = place_at(&w, &order(&w, &w.c, Some(&r), 2, n, P10, 0, 0), 95, 6_000);
    let l = place_at(&w, &order(&w, &w.a, None, 1, n, P10, 20 * KAS, 500), 96, 6_100);
    let (b, mb) = match249(&w, &l, &rs, None, Some(&r), n, P10, 97).expect("a match behind");
    ok("a zero fee behind", &b, &w.keys);
    assert!(!mb.m.position.x.has_fee() && !mb.m.position.flagged(), "no fee, no flag");
    // (A fee that rounds to nothing: 1 bp of 5,000 sompi a unit is half a sompi.)
    let tiny = 5_000;
    let s = place_at(&w, &order(&w, &w.b, None, 2, n, tiny, 20 * KAS, -100), 98, 6_000);
    let l = place_at(&w, &order(&w, &w.a, None, 1, n, tiny, 20 * KAS, 100), 99, 6_100);
    assert!(match183(&w, &l, &s, 6_100, 6_000, n, tiny, 100).is_err(), "the model refuses a fee of no sompi a unit");
    let zero = place_at(&w, &order(&w, &w.b, None, 2, n, tiny, 20 * KAS, 0), 101, 6_000);
    let (_, m0) = match183(&w, &l, &zero, 6_100, 6_000, n, tiny, 102).expect("the same at no fee");
    refused("a fee that rounds to nothing written as no fee", &match183_as(&w, &l, &s, 6_100, 6_000, n, tiny, &m0, 103), &w.keys);
}

/// Every line of each match a sompi off: the margins, the counter margins, the birth (a byte off at either end), the
/// fee, its clock, the count, each side's time, the rests' fields (the fee among them) and the position's value, in
/// `KpfOrderMatch`; the fee, its clock, the count and the birth in `KpfOrderMatchBehind` and its take.
#[test]
fn ob_7_every_line_a_sompi_off_refused() {
    let w = world();
    // (Units of 5: what rests of each order is a part.)
    let n = 5 * SC;
    let l = place_at(&w, &order(&w, &w.a, None, 1, 2 * n, P10, 40 * KAS, 100), 111, 6_000);
    let s = place_at(&w, &order(&w, &w.b, None, 2, 3 * n, P10, 60 * KAS, 0), 112, 6_101);
    let (b, m) = match183(&w, &l, &s, 6_000, 6_101, n, P10, 113).expect("a match");
    ok("the match as built", &b, &w.keys);
    let f = m.position.fee_of(0).unwrap();
    let off: Vec<(&str, Box<dyn Fn(&mut BilateralMatched)>)> = vec![
        ("A's margin", Box::new(|x: &mut BilateralMatched| x.position.a_margin += 1)),
        ("B's margin", Box::new(|x: &mut BilateralMatched| x.position.b_margin -= 1)),
        ("A's counter margin", Box::new(|x: &mut BilateralMatched| x.position.a_counter_margin += 1)),
        ("B's counter margin", Box::new(|x: &mut BilateralMatched| x.position.b_counter_margin -= 1)),
        ("A's birth's first byte", Box::new(|x: &mut BilateralMatched| x.position.birth[0][0] ^= 1)),
        ("B's birth's last byte", Box::new(|x: &mut BilateralMatched| x.position.birth[1][7] ^= 1)),
        ("the long's rest's seed", Box::new(|x: &mut BilateralMatched| if let BilateralRest::Order(o, _) = &mut x.long { o.seed[0] ^= 1 })),
        ("the short's rest's seed, the order's own kept", Box::new(|x: &mut BilateralMatched| if let BilateralRest::Order(o, _) = &mut x.short { o.seed = [0; 8] })),
        ("the fee a unit", Box::new(move |x: &mut BilateralMatched| x.position.fees = vec![Some(HoldingFee { fee: f.fee + 1, from: f.from })])),
        ("the fee's clock", Box::new(move |x: &mut BilateralMatched| x.position.fees = vec![Some(HoldingFee { fee: f.fee, from: f.from - 1 })])),
        ("the count", Box::new(|x: &mut BilateralMatched| x.position.count += 1)),
        ("A's time", Box::new(|x: &mut BilateralMatched| x.position.a_cooldown += 2)),
        ("the long's rest", Box::new(|x: &mut BilateralMatched| if let BilateralRest::Order(o, v) = &mut x.long { o.margin -= 1; *v += 1 })),
        ("the short's rest's fee", Box::new(|x: &mut BilateralMatched| if let BilateralRest::Order(o, _) = &mut x.short { o.fee += 1 })),
        ("the short's rest's left", Box::new(|x: &mut BilateralMatched| if let BilateralRest::Order(o, _) = &mut x.short { o.left += 1 })),
    ];
    for (what, g) in &off {
        let mut x = m.clone();
        g(&mut x);
        refused(&format!("KpfOrderMatch, {what} a sompi off"), &match183_as_kept(&w, &l, &s, 6_000, 6_101, n, P10, &x, 114), &w.keys);
    }
    // (KpfOrderMatchBehind and its take: the reserve's long rests paying 1 bp.)
    let r = open(&w, &w.c, 300 * KAS, 115);
    let rl = place_at(&w, &order(&w, &w.c, Some(&r), 1, n, P10, 0, 100), 116, 6_000);
    let s = place_at(&w, &order(&w, &w.b, None, 2, n, P10, 20 * KAS, 0), 117, 6_101);
    let (b, mb) = match249(&w, &rl, &s, Some(&r), None, n, P10, 118).expect("a match behind");
    ok("the match behind as built", &b, &w.keys);
    let f = mb.m.position.x.fee_of(0).unwrap();
    let leg = w.tpl().leg(n, P10);
    for (what, fee, count) in [("the fee a unit", HoldingFee { fee: f.fee + 1, from: f.from }, 0), ("the fee's clock", HoldingFee { fee: f.fee, from: f.from + 1 }, 0), ("the count", f, 1)] {
        let mut x = mb.m.clone();
        x.position.x.fees = vec![Some(fee)];
        x.position.x.count += count;
        let ra = take_fee(&r.r.s, SIDE_A, &leg, Some(&fee), 0).expect("the take of the forgery");
        refused(&format!("KpfOrderMatchBehind, {what} a sompi off"), &match249_as(&w, &rl, &s, Some(&r), None, n, P10, &x, Some(&ra), None, Some((fee.fee, fee.from)), 119), &w.keys);
    }
    // (A birth a byte off: the take is shown the moving part the match writes, so both refuse it.)
    for k in [0usize, 15] {
        let mut x = mb.m.clone();
        x.position.x.birth[k / 8][k % 8] ^= 1;
        let ra = take_fee(&r.r.s, SIDE_A, &leg, Some(&f), 0).expect("the take");
        refused(&format!("KpfOrderMatchBehind, the birth's byte {k} off"), &match249_as_kept(&w, &rl, &s, Some(&r), None, n, P10, &x, Some(&ra), None, Some((f.fee, f.from)), 121), &w.keys);
    }
    // (The take shown a fee of nothing where the match writes one, and the reverse.)
    let ra0 = take(&r.r.s, SIDE_A, &leg, 0).expect("a take of no fee");
    refused("the take of no fee beside a match of a fee", &match249_as(&w, &rl, &s, Some(&r), None, n, P10, &mb.m, Some(&ra0), None, None, 120), &w.keys);
}

/// The fee's bound raised to 500 bp a day (docs/DESIGN-ONE-BOOK.md, 14), on a market whose limit is 100 KAS a unit. An
/// order of 50,000 either way is placed; 50,001 is refused by the model and by `KpfOrderPlace` where the sender forges
/// it. At 10 KAS a unit (a tenth of the limit) a resting long paying 500 bp is matched by both matches, the unit's fee a
/// twentieth of the price, the limit over 200 exactly, and a reserve that pays it holds thirty days: 150 % of the
/// notional. At 11 KAS the same number would write a unit's fee above the limit over 200: refused by the model, and by
/// both matches where the sender forges it; 45,454, the most that fits there (`max_fee_at`), is matched.
#[test]
fn ob_9_the_fee_bound_of_500_bp_a_day_and_one_past_it() {
    let mut w = world();
    w.market.p.price_max = 10 * P10;
    let pm = w.tpl().price_max;
    let n = 10 * SC;
    // (The placement at the bound either way, and one past it.)
    let l = place_at(&w, &order(&w, &w.a, None, 1, n, P10, 20 * KAS, FEE_K_MAX), 131, 6_000);
    let s = place_at(&w, &order(&w, &w.b, None, 2, n, P10, 20 * KAS, -FEE_K_MAX), 132, 6_100);
    for past in [FEE_K_MAX + 1, -FEE_K_MAX - 1] {
        let o = order(&w, &w.a, None, 1, n, P10, 20 * KAS, past);
        let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(133), daa: 6_000 };
        let f = coin(&w.a, 133);
        assert!(o.check().is_err(), "the model refuses {past}");
        let forged = eb::place_behind_shown(&w.lib, &anchor, &w.script("KpfOrderPlace"), &o, &w.tpl().bytes(), w.payer(&w.a, &f)).expect("built");
        refused(&format!("an order of {past}"), &forged, &w.keys);
    }
    // (At a tenth of the limit: the long rests paying 500 bp; the unit's fee x / 20, the limit over 200.)
    let leg = w.tpl().leg(n, P10);
    let (b, m) = match183(&w, &l, &s, 6_000, 6_100, n, P10, 134).expect("a match at 500 bp");
    ok("a match at 500 bp a day", &b, &w.keys);
    let fee = m.position.fees[0].expect("the long's fee");
    assert_eq!((fee.fee, fee.fee), (P10 / 20, pm / FEE_PM), "a twentieth of the price, the limit over 200");
    assert!(fee_leg_ok(&leg, &fee), "within every fee script's bounds");
    // (A reserve's long rests paying 500 bp: thirty days held, 150 % of the notional of 100 KAS.)
    let r = open(&w, &w.c, 400 * KAS, 135);
    let rl = place_at(&w, &order(&w, &w.c, Some(&r), 1, n, P10, 0, FEE_K_MAX), 136, 6_000);
    let s2 = place_at(&w, &order(&w, &w.b, None, 2, n, P10, 20 * KAS, -FEE_K_MAX), 137, 6_100);
    let (b, mb) = match249(&w, &rl, &s2, Some(&r), None, n, P10, 138).expect("a match behind at 500 bp");
    let sg = ok("a match behind at 500 bp a day", &b, &w.keys);
    stacks249(&w, &sg);
    let f = mb.m.position.x.fee_of(0).expect("the reserve's fee");
    assert_eq!(f.fee, pm / FEE_PM);
    assert_eq!(bound_of(SIDE_A, &leg, Some(&f)), Some(150 * KAS), "thirty days of 5 KAS a day");
    // (At 11 KAS: 500 bp is 0.55 KAS a unit, above the limit over 200 (0.5).)
    let x = 11 * P10 / 10;
    let most = max_fee_at(x, pm);
    assert_eq!(most, 45_454, "the most that fits at 11 KAS");
    assert!(unit_fee(x, most + 1).unwrap() > pm / FEE_PM && unit_fee(x, most).unwrap() <= pm / FEE_PM);
    let l11 = place_at(&w, &order(&w, &w.a, None, 1, n, x, 20 * KAS, FEE_K_MAX), 139, 6_000);
    let s11 = place_at(&w, &order(&w, &w.b, None, 2, n, x, 20 * KAS, -FEE_K_MAX), 140, 6_100);
    assert!(match183(&w, &l11, &s11, 6_000, 6_100, n, x, 141).is_err(), "the model refuses 500 bp at 11 KAS");
    let lm = place_at(&w, &order(&w, &w.a, None, 1, n, x, 20 * KAS, most), 142, 6_000);
    let sm = place_at(&w, &order(&w, &w.b, None, 2, n, x, 20 * KAS, -most), 143, 6_100);
    let (b, mm) = match183(&w, &lm, &sm, 6_000, 6_100, n, x, 144).expect("the most that fits");
    ok("a match at 45,454 at 11 KAS", &b, &w.keys);
    let fm = mm.position.fees[0].expect("the fee");
    assert_eq!(fm.fee, unit_fee(x, most).unwrap());
    let big = HoldingFee { fee: unit_fee(x, FEE_K_MAX).unwrap(), from: fm.from };
    let mut forged = mm.clone();
    forged.position.fees = vec![Some(big)];
    refused("KpfOrderMatch writing 500 bp at 11 KAS", &match183_as(&w, &l11, &s11, 6_000, 6_100, n, x, &forged, 145), &w.keys);
    // (The same behind a reserve.)
    let leg = w.tpl().leg(n, x);
    let r2 = open(&w, &w.c, 400 * KAS, 146);
    let rl11 = place_at(&w, &order(&w, &w.c, Some(&r2), 1, n, x, 0, FEE_K_MAX), 147, 6_000);
    let sb11 = place_at(&w, &order(&w, &w.b, None, 2, n, x, 20 * KAS, -FEE_K_MAX), 148, 6_100);
    assert!(match249(&w, &rl11, &sb11, Some(&r2), None, n, x, 149).is_err(), "the model refuses 500 bp at 11 KAS behind");
    let rlm = place_at(&w, &order(&w, &w.c, Some(&r2), 1, n, x, 0, most), 150, 6_000);
    let sbm = place_at(&w, &order(&w, &w.b, None, 2, n, x, 20 * KAS, -most), 151, 6_100);
    let (b, mbm) = match249(&w, &rlm, &sbm, Some(&r2), None, n, x, 152).expect("the most that fits behind");
    ok("a match behind at 45,454 at 11 KAS", &b, &w.keys);
    let fb = mbm.m.position.x.fee_of(0).expect("the fee");
    let big = HoldingFee { fee: unit_fee(x, FEE_K_MAX).unwrap(), from: fb.from };
    let mut xm = mbm.m.clone();
    xm.position.x.fees = vec![Some(big)];
    let ra = take_fee(&r2.r.s, SIDE_A, &leg, Some(&big), 0).expect("the take of the forgery");
    refused("KpfOrderMatchBehind writing 500 bp at 11 KAS", &match249_as(&w, &rl11, &sb11, Some(&r2), None, n, x, &xm, Some(&ra), None, Some((big.fee, big.from)), 153), &w.keys);
}

/// The five scripts' sizes as pinned, and the deepest stack each asked over this file's runs, below the budget of 230:
/// the placement, the cancel and the refund of an order of a side in the position, the firm end of a reserve's order,
/// the two matches and the take.
#[test]
fn ob_8_sizes_and_stacks() {
    let w = world();
    let len = |n: &str| kpf_protocol::split::most_len(n);
    // (Build BIRTH, docs/DESIGN-LAYOUT-W3.md, "As built, build BIRTH": the order's seed, its twelfth number, and each side's
    // birth of its order's seed and landing, chained into what rests, in place of the prices promised and of the
    // sentinels: KpfOrderPlace 1,000 to 1,018, KpfOrderCancel 1,603 to 1,647, KpfOrderMatch 3,029 to 3,022,
    // KpfOrderMatchBehind 4,530 to 4,594; KpfResTakeLeg reads the twelve numbers in the same 3,771.)
    let sizes = [("KpfOrderPlace", 626), ("KpfOrderCancelOwner", 549), ("KpfOrderCancelRefund", 620), ("KpfOrderMatch", 2_362), ("KpfOrderMatchBehind", 2_811), ("KpfResTakeLeg", 2_408)];
    for (n, b) in sizes {
        assert_eq!(len(n), b, "{n}'s bytes");
    }
    println!("the five scripts: {sizes:?}, {} bytes in all (the ten of three books: 26,828)", sizes.iter().map(|x| x.1).sum::<usize>());
    for n in ["KpfOrderPlaceBehind", "KpfOrderCancelBehind", "KpfOrderMatchHoldingFee", "KpfOrderMatchBehindFee", "KpfResTakeLegFee"] {
        assert!(tb::code_of(n).is_err() && !tb::bilateral_lib_names().contains(&n), "{n} is retired");
    }
    let n = 5 * SC;
    // (A placement, a cancel, a refund at the expiry of an order of a side in the position.)
    let o = EitherOrder { expiry: 7_000, ..order(&w, &w.a, None, 1, n, P10, 20 * KAS, 100) };
    let lo = place_at(&w, &o, 121, 6_000);
    let f = coin(&w.a, 122);
    let sg = ok("a cancel", &eb::cancel_behind(&w.lib, &lo, None, &w.script("KpfOrderCancel"), w.payer(&w.a, &f)).expect("a cancel"), &w.keys);
    w.stack_of("KpfOrderCancel", &sg);
    let late = vec![KeyUtxo { daa: 7_000, ..coin(&w.c, 123)[0] }];
    let (b, _) = eb::refund_behind(&w.lib, &lo, None, &w.script("KpfOrderCancel"), w.payer(&w.c, &late)).expect("a refund");
    let sg = ok("a refund at the expiry", &b, &w.keys);
    w.stack_of("KpfOrderCancel", &sg);
    // (The firm end of a reserve's order: its owner's cancel in a copy of the match beside a copy of the take.)
    let r = open(&w, &w.c, 200 * KAS, 124);
    let ro = place_at(&w, &order(&w, &w.c, Some(&r), 2, n, P10, 0, -50), 125, 6_000);
    let take = w.takes().0;
    let terms = w.tpl().bytes();
    let f = coin(&w.c, 126);
    let sg = ok("the firm end", &eb::cancel_behind(&w.lib, &ro, Some(&eb::Firm { reserve: &r.r, take: &take, end: &w.script("KpfOrderEndFirmBehind"), terms: &terms }), &w.script("KpfOrderMatchBehind"), w.payer(&w.c, &f)).expect("a firm end"), &w.keys);
    let end = stack::deepest_at(&sg, 1).1;
    // (A match of two sides in the position, both resting a part; of two sides behind, a fee held.)
    let l = place_at(&w, &order(&w, &w.a, None, 1, 2 * n, P10, 40 * KAS, 300), 127, 6_000);
    let s = place_at(&w, &order(&w, &w.b, None, 2, 3 * n, P10, 60 * KAS, -100), 128, 6_100);
    let (b, _) = match183(&w, &l, &s, 6_000, 6_100, n, P10, 129).expect("a match");
    let sg = ok("a match, both resting a part", &b, &w.keys);
    w.stack_of("KpfOrderMatch", &sg);
    let r1 = open(&w, &w.a, 300 * KAS, 130);
    let r2 = open(&w, &w.b, 300 * KAS, 131);
    let l = place_at(&w, &order(&w, &w.a, Some(&r1), 1, 2 * n, P10, 2 * KAS, 200), 132, 6_000);
    let s = place_at(&w, &order(&w, &w.b, Some(&r2), 2, 3 * n, P10, 2 * KAS, 0), 133, 6_100);
    let (b, _) = match249(&w, &l, &s, Some(&r1), Some(&r2), n, P10, 134).expect("both behind, both resting a part");
    let sg = ok("both behind, both resting a part", &b, &w.keys);
    stacks249(&w, &sg);
    let most = w.most.borrow().clone();
    println!("the deepest stacks, of 244: {most:?}; the firm end's {end}; the whole match behind of two reserves {} bytes", sg.mass.size);
    for (n, d) in &most {
        assert!(*d < 230, "{n}'s deepest stack {d} is within the budget of 230");
    }
    assert!(end < 230, "the firm end's stack {end}");
    // (Pinned as measured: the ten of three books asked 71 (KpfOrderPlaceBehind), 119 (KpfOrderMatch, 25 arguments),
    // 129 (KpfOrderMatchBehind) and 167 and 174 (the two takes). The corrections of review IR20 (the first landing, the
    // price at the resting order's limit): KpfOrderCancel 83 to 87, KpfOrderMatch 91 to 93, KpfOrderMatchBehind 115 to
    // 117, KpfOrderPlace 74 to 76; the take 166 on these paths, 169 where it reads other rows: auditIR20_one_book. Build
    // BIRTH, docs/DESIGN-LAYOUT-W3.md: KpfOrderCancel 87 to 89, KpfOrderMatch 93 as it was, KpfOrderMatchBehind 117
    // to 119, KpfOrderPlace 76 to 77, the seed and the births in place of the prices promised and of the sentinels.)
    // (89, 93, 119, 77, 166 and the firm end 47 before the library was compiled for size, docs/SIZE-V23.md.)
    let pinned = [("KpfOrderCancel", 31), ("KpfOrderMatch", 44), ("KpfOrderMatchBehind", 50), ("KpfOrderPlace", 24), ("KpfResTakeLeg", 38)];
    for (n, d) in pinned {
        assert_eq!(most.get(n).copied(), Some(d), "{n}'s deepest stack");
    }
    assert_eq!(end, 18, "the firm end's deepest stack");
}
