//! Review IR20 of one book a market (docs/DESIGN-ONE-BOOK.md and its "As built"), at the engine and in the model. A
//! test that shows a defect passes by asserting the behaviour as built, and says AS BUILT where it does.
//!
//! - `ir20_1_*`: after any match that leaves a part of both orders, the two rests land at one DAA score, so the long
//!   rests: a split match writes the crossing long's number (and, by the tool's default, its limit) on all but its first
//!   piece (AS BUILT).
//! - `ir20_1b_*`: the owner of a resting long fills a unit of it from a key of its own; what rests lands after the
//!   crossing short, which then rests: its own number is written (AS BUILT).
//! - `ir20_3_*`: the sender picks the price within both limits, and the unit's fee follows the price: at 500 bp a day the
//!   fee's part of what a sender moves is ten times what it was at 50 (AS BUILT, SW-4).
//! - `ir20_4_*`: a resting order that pays a hundredth of a basis point a day makes a default order's position a fee
//!   position: no part on the 183 form, no merge without both signatures (AS BUILT).
//! - `ir20_5_*`: the proof of section 14 (a leg's fee a day at most `MARGIN_MAX / 1,600`) holds only where the price
//!   limit is below a ninth of `MARGIN_MAX`: at a limit of `MARGIN_MAX` a match writes, at 50 bp as at 500, a leg whose
//!   fee a day is `MARGIN_MAX / 200`; two of them over 800 days pass `i64::MAX` (AS BUILT).
//! - `ir20_checked_*`: the fee at its extremes on the reference market through both matches and the take (no
//!   overflow); the deepest stacks over deeper paths than `auditOB_one_book` ran (a take reading three other rows, a
//!   fee it pays).
//!
//! The scaffolding is `auditOB_one_book.rs`'s.

#![allow(dead_code)]

use std::cell::RefCell;

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_build::{self as tb};
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::cross::{XLeg, XTerms, MARGIN_MAX, SIDE_A};
use kpf_protocol::either::*;
use kpf_protocol::either_build::{self as eb, Behind};
use kpf_protocol::oracle_build::{OBuilt, OLive, OSigned};
use kpf_protocol::reserve::Reserve;
use kpf_protocol::state::LONG;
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
    b[31] = 0x6c;
    TransactionOutpoint { transaction_id: TransactionId::from_bytes(b), index: 0 }
}
fn coin(who: &Keypair, n: u32) -> Vec<KeyUtxo> {
    vec![KeyUtxo { outpoint: op(10_000 + n), amount: 1_000 * KAS as u64, daa: 6_000, key: xk(who) }]
}
/// A coin of `amount` sompi.
fn big(who: &Keypair, n: u32, amount: u64) -> Vec<KeyUtxo> {
    vec![KeyUtxo { outpoint: op(20_000 + n), amount, daa: 6_000, key: xk(who) }]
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
    /// The terms of a market `i` of the same committee (another market id): `i` 0 is the world's.
    fn tpl_of(&self, i: u8) -> BilateralTerms {
        let m = CMarket::testnet(Hash::from_bytes(CID).as_bytes(), [0xc0 + i; 32]);
        BilateralTerms { market: m.id(), price_max: self.market.p.price_max, ..self.tpl() }
    }
    fn who_of(&self, key: &[u8; 32]) -> &Keypair {
        [&self.a, &self.b, &self.c, &self.f].into_iter().find(|k| xk(k) == *key).expect("a key of the world")
    }
    fn stack_of(&self, name: &str, sg: &OSigned) -> usize {
        let d = (0..sg.tx.inputs.len()).filter(|i| sg.input_labels.get(*i).is_some_and(|l| l == name)).map(|i| stack::deepest_at(sg, i).1).max().unwrap_or(0);
        let mut m = self.most.borrow_mut();
        let e = m.entry(name.to_string()).or_insert(0);
        *e = (*e).max(d);
        d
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
    let (g, lib) = tb::bilateral_lib_genesis(1, 11 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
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
    let sg = b.sign(keys).unwrap_or_else(|e| panic!("{what}: the builder: {e}"));
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    assert!(v.is_ok(), "{what}: refused at {:?} {:?}", (0..sg.tx.inputs.len()).filter(|i| !v.input_ok(*i)).map(|i| (i, sg.input_labels.get(i).cloned(), v.inputs[i].clone())).collect::<Vec<_>>(), v.tx_errors);
    sg
}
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

fn open_with(w: &W, owner: &Keypair, held: i64, n: u32, funds: u64) -> Opened {
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let f = big(owner, n, funds);
    let (b, r) = eb::reserve_open_bilateral(&w.lib, &anchor, &w.script("KpfResOpenBilateral"), terms(), w.tpl().committee, xk(owner), held, 1_000, w.payer(owner, &f)).expect("an opening");
    let sg = ok("a reserve opened", &b, &w.keys);
    Opened { r: find(w, &sg, &r.hash(), r, 6_000), seed: thb::reserve_seed(&anchor) }
}

/// An order of the terms `tpl` of side `way` (1 long, 2 short) that may face a side behind, with the number `fee`: behind
/// `r` where given, else in the position with `margin`; its least fill nothing (`order place`'s default is the units whose
/// share of the margin is 5 KAS).
#[allow(clippy::too_many_arguments)]
fn order_in(tpl: &BilateralTerms, owner: &Keypair, r: Option<&Opened>, way: i64, units: i64, limit: i64, margin: i64, fee: i64) -> EitherOrder {
    EitherOrder {
        tpl: tpl.hash(),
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
    }
}

/// `o` of the terms `tpl` placed by `KpfOrderPlace` from a coin of `funds` sompi: it landed at `daa`.
fn place_in(w: &W, tpl: &BilateralTerms, o: &EitherOrder, n: u32, daa: u64, funds: u64) -> OLive<EitherOrder> {
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let f = big(w.who_of(&o.owner), n, funds);
    let b = eb::place_behind(&w.lib, &anchor, &w.script("KpfOrderPlace"), o, &tpl.bytes(), w.payer(w.who_of(&o.owner), &f)).expect("a placement");
    let sg = ok("an order placed", &b, &w.keys);
    w.stack_of("KpfOrderPlace", &sg);
    find(w, &sg, &o.hash(), *o, daa)
}
fn place_at(w: &W, o: &EitherOrder, n: u32, daa: u64) -> OLive<EitherOrder> {
    place_in(w, &w.tpl(), o, n, daa, 1_000 * KAS as u64)
}

/// An order of a side in the position, as `KpfOrderMatch`'s builder takes it, landed at `daa`.
fn side(o: &OLive<EitherOrder>, daa: u64) -> OLive<BilateralOrder> {
    OLive { s: o.s.in_position().expect("an order of a side in the position"), value: o.value, id: o.id, op: o.op, daa }
}

/// `KpfOrderMatch` of the long `l` and the short `s` (their landings in their `daa`) for `n` at `x`.
fn m183(w: &W, l: &OLive<BilateralOrder>, s: &OLive<BilateralOrder>, n: i64, x: i64, k: u32) -> kpf_protocol::error::Result<(OBuilt, BilateralMatched)> {
    m183_in(w, &w.tpl(), l, s, n, x, &coin(&w.f, k))
}
fn m183_in(w: &W, tpl: &BilateralTerms, l: &OLive<BilateralOrder>, s: &OLive<BilateralOrder>, n: i64, x: i64, f: &[KeyUtxo]) -> kpf_protocol::error::Result<(OBuilt, BilateralMatched)> {
    tb::bilateral_match(&w.lib, tpl, l, s, &w.script("KpfOrderMatch"), n, x, w.payer(&w.f, f))
}
/// The same with what is written as given (a forgery).
#[allow(clippy::too_many_arguments)]
fn m183_as(w: &W, l: &OLive<BilateralOrder>, s: &OLive<BilateralOrder>, n: i64, x: i64, m: &BilateralMatched, k: u32) -> OBuilt {
    let f = coin(&w.f, k);
    tb::bilateral_match_as(&w.lib, &w.tpl().bytes(), l, s, &w.script("KpfOrderMatch"), n, x, m, w.payer(&w.f, &f)).expect("built")
}
/// What rests of an order after a match, found among the match's outputs, landed at `daa` (the match's DAA score).
fn rest_of(w: &W, sg: &OSigned, r: &BilateralRest, daa: u64) -> OLive<BilateralOrder> {
    let BilateralRest::Order(o, _) = r else { panic!("a part of the order rests") };
    find(w, sg, &o.hash(), *o, daa)
}

/// A side behind or both, of the terms `tpl`, each reserve at its row.
#[allow(clippy::too_many_arguments)]
fn m249_in(w: &W, tpl: &BilateralTerms, l: &OLive<EitherOrder>, s: &OLive<EitherOrder>, a: Option<(&Opened, usize)>, b: Option<(&Opened, usize)>, n: i64, x: i64, f: &[KeyUtxo]) -> kpf_protocol::error::Result<(OBuilt, eb::MatchedBehind)> {
    let (t1, t2) = w.takes();
    let ba = a.map(|(o, row)| Behind { reserve: &o.r, seed: o.seed, row, take: &t1 });
    let bb = b.map(|(o, row)| Behind { reserve: &o.r, seed: o.seed, row, take: if a.is_some() { &t2 } else { &t1 } });
    eb::match_behind(&w.lib, tpl, l, s, ba.as_ref(), bb.as_ref(), &w.script("KpfOrderMatchBehind"), n, x, w.payer(&w.f, f))
}
fn stacks249(w: &W, sg: &OSigned) {
    w.stack_of("KpfResTakeLeg", sg);
    w.stack_of("KpfOrderMatchBehind", sg);
}

/// KAS with eight places, as text.
fn kas(v: i64) -> String {
    format!("{}.{:08}", v / KAS, (v % KAS).abs())
}

// ---------------------------------------------------------------- IR20-1

/// IR20-1, AS BUILT. A short S rests from 6,000 asking to be paid 1 bp a day (its number -100) at 10 KAS; a long L
/// crosses from 6,100 paying at most 3 bp (its number 300) at a limit of 10.10 KAS; ten units each, no least fill. One
/// match of the ten writes S's 1 bp. Split: a first match of one unit writes S's 1 bp and leaves nine of each, both
/// written by that match and so landed at one DAA score (6,200); the second match of the nine finds a tie, the long
/// rests, and L's 3 bp is written (the price L's limit, as `order match` takes it at a tie); S's 1 bp is refused there.
#[test]
fn ir20_1_a_split_match_writes_the_crossing_longs_number_and_limit() {
    let w = world();
    let n = 10 * SC;
    let xl = P10 + P10 / 100;
    let s = place_at(&w, &order_in(&w.tpl(), &w.b, None, 2, n, P10, 20 * KAS, -100), 11, 6_000);
    let l = place_at(&w, &order_in(&w.tpl(), &w.a, None, 1, n, xl, 20 * KAS, 300), 12, 6_100);
    let (ls, ss) = (side(&l, 6_100), side(&s, 6_000));
    // (One match of the ten: the short rests, its 1 bp, at its limit.)
    let (b, whole) = m183(&w, &ls, &ss, n, P10, 13).expect("one match");
    ok("one match of the ten", &b, &w.keys);
    assert_eq!(whole.position.fee_of(0).map(|f| f.fee), Some(unit_fee(P10, 100).unwrap()), "the resting short's 1 bp");
    // (Split: one unit first.)
    let (b1, m1) = m183(&w, &ls, &ss, SC, P10, 14).expect("the first unit");
    let sg1 = ok("the first unit", &b1, &w.keys);
    assert_eq!(m1.position.fee_of(0).map(|f| f.fee), Some(unit_fee(P10, 100).unwrap()), "the first unit at the short's 1 bp");
    let (lr, sr) = (rest_of(&w, &sg1, &m1.long, 6_200), rest_of(&w, &sg1, &m1.short, 6_200));
    assert_eq!((lr.s.left, sr.s.left, lr.s.fee, sr.s.fee), (9 * SC, 9 * SC, 300, -100), "nine of each rest, their numbers kept");
    assert!(long_rests([6_200, 6_200]) && fee_written(300, -100, [6_200, 6_200]).unwrap() == 300, "a tie: the long rests, its 3 bp");
    // (The nine: the long's 3 bp at the long's limit, accepted.)
    let (b2, m2) = m183(&w, &lr, &sr, 9 * SC, xl, 15).expect("the nine");
    ok("the nine at the long's number and limit (AS BUILT)", &b2, &w.keys);
    let f2 = m2.position.fee_of(0).expect("a fee");
    assert_eq!(f2.fee, unit_fee(xl, 300).unwrap(), "the crossing long's 3 bp is written (AS BUILT)");
    // (The short's 1 bp, which it asked and rested at, refused on the nine.)
    let mut asked = m2.clone();
    asked.position.fees = vec![Some(HoldingFee { fee: unit_fee(xl, 100).unwrap(), from: f2.from })];
    refused("the resting short's 1 bp on the nine", &m183_as(&w, &lr, &sr, 9 * SC, xl, &asked, 16), &w.keys);
    // (What the split moves to the short, on the nine.)
    let day_whole = worth(9 * SC, unit_fee(P10, 100).unwrap(), SC);
    let day_split = worth(9 * SC, f2.fee, SC);
    let price = worth(9 * SC, xl - P10, SC);
    println!("IR20-1: on the nine units, one match: the long pays 10 KAS a unit and {} KAS a day; split: {} KAS a unit more ({} KAS) and {} KAS a day ({} KAS more a day, {} KAS over thirty days)", kas(day_whole), kas(xl - P10), kas(price), kas(day_split), kas(day_split - day_whole), kas(30 * (day_split - day_whole)));
    assert_eq!((price, day_whole, day_split), (90_000_000, 900_000, 2_727_000));
}

/// IR20-1b, AS BUILT. A long L rests from 6,000 asking to be paid 1 bp a day (its number -100: the short pays); a short S
/// crosses from 6,100 paying at most 3 bp (its number 300). L's owner, from a key of its own (C), places a short of one
/// unit at 6,050 and fills a unit of L with it: what rests of L lands at 6,200, after S. Matched then, S rests and its own
/// 3 bp is written; L's 1 bp is refused.
#[test]
fn ir20_1b_the_resting_longs_owner_refreshes_it_and_the_crossing_shorts_number_is_written() {
    let w = world();
    let n = 10 * SC;
    let l = place_at(&w, &order_in(&w.tpl(), &w.a, None, 1, n, P10, 20 * KAS, -100), 21, 6_000);
    let s = place_at(&w, &order_in(&w.tpl(), &w.b, None, 2, n, P10, 20 * KAS, 300), 22, 6_100);
    let (ls, ss) = (side(&l, 6_000), side(&s, 6_100));
    let (_, honest) = m183(&w, &ls, &ss, n, P10, 23).expect("the honest match");
    assert_eq!(honest.position.fee_of(0).map(|f| f.fee), Some(unit_fee(P10, -100).unwrap()), "L rests: the short pays 1 bp");
    // (The refresh: C's short of one unit, at 6,050, fills a unit of L.)
    let own = place_at(&w, &order_in(&w.tpl(), &w.c, None, 2, SC, P10, 3 * KAS, 100), 24, 6_050);
    let (b1, m1) = m183(&w, &ls, &side(&own, 6_050), SC, P10, 25).expect("a unit of L filled by its owner's other key");
    let sg1 = ok("the refresh", &b1, &w.keys);
    let lr = rest_of(&w, &sg1, &m1.long, 6_200);
    // (Now S landed first: it rests, its 3 bp.)
    let (b2, m2) = m183(&w, &lr, &ss, 9 * SC, P10, 26).expect("the match after the refresh");
    ok("S's own number written (AS BUILT)", &b2, &w.keys);
    let f2 = m2.position.fee_of(0).expect("a fee");
    assert_eq!(f2.fee, unit_fee(P10, -300).unwrap(), "the crossing short pays its own 3 bp (AS BUILT)");
    let mut asked = m2.clone();
    asked.position.fees = vec![Some(HoldingFee { fee: unit_fee(P10, -100).unwrap(), from: f2.from })];
    refused("L's 1 bp after the refresh", &m183_as(&w, &lr, &ss, 9 * SC, P10, &asked, 27), &w.keys);
    println!("IR20-1b: S pays {} KAS a day on the nine where L asked {} (the refresh: one match and a position of one unit between L's owner's two keys)", kas(worth(9 * SC, -f2.fee, SC)), kas(worth(9 * SC, unit_fee(P10, 100).unwrap(), SC)));
}

// ---------------------------------------------------------------- IR20-3 (SW-4)

/// IR20-3, AS BUILT. A short rests asking 500 bp a day at 10 KAS; a long crosses paying at most 500 at 10.10. The sender
/// picks the price: both 10 and 10.10 are taken, and the unit's fee follows it (0.5 and 0.505 KAS a unit a day). The
/// short's owner sending at 10.10 moves 1 KAS on ten units at entry and 0.05 KAS a day of fee; at 50 bp a day the fee's
/// part was a tenth of that.
#[test]
fn ir20_3_the_sender_picks_the_price_and_the_fee_follows_it() {
    let w = world();
    let n = 10 * SC;
    let xl = P10 + P10 / 100;
    let s = place_at(&w, &order_in(&w.tpl(), &w.b, None, 2, n, P10, 20 * KAS, -FEE_K_MAX), 31, 6_000);
    let l = place_at(&w, &order_in(&w.tpl(), &w.a, None, 1, n, xl, 20 * KAS, FEE_K_MAX), 32, 6_100);
    let (ls, ss) = (side(&l, 6_100), side(&s, 6_000));
    let (b_lo, m_lo) = m183(&w, &ls, &ss, n, P10, 33).expect("at the short's limit");
    ok("at 10", &b_lo, &w.keys);
    let (b_hi, m_hi) = m183(&w, &ls, &ss, n, xl, 34).expect("at the long's limit");
    ok("at 10.10 (AS BUILT: the sender's pick)", &b_hi, &w.keys);
    let (f_lo, f_hi) = (m_lo.position.fee_of(0).unwrap().fee, m_hi.position.fee_of(0).unwrap().fee);
    assert_eq!((f_lo, f_hi), (50_000_000, 50_500_000), "the unit's fee a day at each price");
    let (day_lo, day_hi) = (worth(n, f_lo, SC), worth(n, f_hi, SC));
    let price = worth(n, xl - P10, SC);
    assert_eq!((price, day_hi - day_lo), (KAS, 5_000_000));
    let at50 = worth(n, unit_fee(xl, 5_000).unwrap(), SC) - worth(n, unit_fee(P10, 5_000).unwrap(), SC);
    assert_eq!(at50, 500_000, "at 50 bp a day the fee's part was 0.005 KAS a day");
    println!("IR20-3: the sender's pick moves {} KAS at entry and {} KAS a day of fee at 500 bp ({} over thirty days; {} a day at 50 bp)", kas(price), kas(day_hi - day_lo), kas(30 * (day_hi - day_lo)), kas(at50));
}

// ---------------------------------------------------------------- IR20-4

/// IR20-4, AS BUILT. A short rests paying a hundredth of a basis point a day (its number 1); a default long (0) crosses.
/// The position is a fee position (the flag, a leg of 129 bytes, the short paying 1,000 sompi a unit a day at 10 KAS:
/// 0.0001 KAS a day on ten units): it has no part on the 183 form and no merge by KpfBiMerge (only by both signatures).
#[test]
fn ir20_4_a_default_order_made_a_fee_position_for_a_hundredth_of_a_basis_point() {
    let w = world();
    let n = 10 * SC;
    let s = place_at(&w, &order_in(&w.tpl(), &w.b, None, 2, 2 * n, P10, 40 * KAS, 1), 41, 6_000);
    let l = place_at(&w, &order_in(&w.tpl(), &w.a, None, 1, n, P10, 20 * KAS, 0), 42, 6_100);
    let (b, m) = m183(&w, &side(&l, 6_100), &side(&s, 6_000), n, P10, 43).expect("a match");
    let sg = ok("a default long taking a line that pays it 0.01 bp", &b, &w.keys);
    let f = m.position.fee_of(0).expect("a fee position (AS BUILT)");
    assert_eq!(f.fee, -1_000, "the short pays 1,000 sompi a unit a day");
    assert!(m.position.flagged(), "the flag of a holding fee, for good");
    assert_eq!(worth(n, 1_000, SC), 10_000, "0.0001 KAS a day on ten units");
    assert!(m.position.cut_refusal(SC).is_some(), "no part on the 183 form (AS BUILT)");
    // (A plain position of the same two keys: KpfBiMerge refuses the pair.)
    let s2 = place_at(&w, &order_in(&w.tpl(), &w.b, None, 2, n, P10, 20 * KAS, 0), 44, 6_000);
    let l2 = place_at(&w, &order_in(&w.tpl(), &w.a, None, 1, n, P10, 20 * KAS, 0), 45, 6_100);
    let (_, m2) = m183(&w, &side(&l2, 6_100), &side(&s2, 6_000), n, P10, 46).expect("a plain match");
    assert!(!m2.position.has_fee());
    let held = sg.tx.outputs.iter().map(|o| o.value as i64).max().unwrap_or(0);
    let why = merge_refusal(&Shown { x: &m.position, held, landed: 6_200 }, &Shown { x: &m2.position, held, landed: 6_200 }, 6_200, true);
    assert!(why.is_some_and(|y| y.contains("flag")), "KpfBiMerge refuses it: {why:?}");
    println!("IR20-4: the resting side pays {} KAS a day to make its taker's position a fee position: {}", kas(worth(n, 1_000, SC)), why.unwrap());
}

// ---------------------------------------------------------------- IR20-5

/// IR20-5, AS BUILT. Section 14's proof bounds a leg's fee a day by `MARGIN_MAX / 1,600` from the size bound
/// `n / scale <= (MARGIN_MAX / limit - 1) / 8` and the unit's fee `<= limit / 200`; but `n` may be up to a scale less one
/// above that bound. At a limit of `MARGIN_MAX` the bound is 0 and a leg of `scale - 1` units has a fee a day of nearly
/// `limit / 200`, eight times the proof's; at a ninth of `MARGIN_MAX`, 1.78 times. `fee_leg_ok` takes it, and
/// `KpfOrderMatch` writes it at 50 bp a day (before the raise) as at 500. One such leg's thousand days are 5 `MARGIN_MAX`;
/// two pass `i64::MAX`.
#[test]
fn ir20_5_the_fee_proof_is_short_at_limits_above_a_ninth_of_margin_max() {
    let mut w = world();
    let proof = MARGIN_MAX / 1_600;
    for (q, pm) in [(1, MARGIN_MAX), (2, MARGIN_MAX / 2), (4, MARGIN_MAX / 4), (9, MARGIN_MAX / 9), (17, MARGIN_MAX / 17), (100, MARGIN_MAX / 100), (11_529, MARGIN_MAX / 11_529)] {
        let bound = (MARGIN_MAX / pm - 1) / 8;
        let size = (bound + 1) * SC - 1;
        let leg = XLeg { market: w.market.id(), committee: w.market.committee_id, scale: SC, price_max: pm, size, dir: LONG, entry: pm };
        let fee = HoldingFee { fee: pm / 200, from: 0 };
        assert!(fee_leg_ok(&leg, &fee), "every fee script's bounds take it");
        let day = fee.day(&leg);
        println!("IR20-5: limit MARGIN_MAX / {q}: the size bound {bound}, a leg of {size} base units, its fee a day {day}: {:.3} times MARGIN_MAX / 1,600", day as f64 / proof as f64);
        assert!(day > proof, "above the proof's bound at MARGIN_MAX / {q}");
    }
    let leg = XLeg { market: w.market.id(), committee: w.market.committee_id, scale: SC, price_max: MARGIN_MAX, size: SC - 1, dir: LONG, entry: MARGIN_MAX };
    let day = HoldingFee { fee: MARGIN_MAX / 200, from: 0 }.day(&leg);
    assert!(day > 7 * proof, "nearly eight times the proof's");
    let thousand = day.checked_mul(1_000).expect("one leg's thousand days fit");
    assert!(thousand > 4 * MARGIN_MAX, "one leg's thousand days, 5 MARGIN_MAX: {thousand}");
    assert!(thousand.checked_add(thousand).is_none(), "two such legs' thousand days pass i64::MAX (AS BUILT)");
    let days_to_pass = i64::MAX / (2 * day);
    println!("IR20-5: two such legs' fees pass i64::MAX after {days_to_pass} days unpaid ({} with the notional beside)", (i64::MAX - 2 * MARGIN_MAX) / (2 * day));
    // (At the engine: a market whose limit is MARGIN_MAX; a long and a short of scale - 1 at the limit, 50 bp a day.)
    w.market.p.price_max = MARGIN_MAX;
    let tpl = w.tpl();
    assert!(tpl.script_check().is_ok(), "the terms are within the scripts' ranges");
    println!("IR20-5: the tool's check of these terms: {:?}", tpl.tool_check().err().map(|e| e.to_string()));
    let n = SC - 1;
    let m = 6 * MARGIN_MAX / 100;
    let l = place_in(&w, &tpl, &order_in(&tpl, &w.a, None, 1, n, MARGIN_MAX, m, 5_000), 51, 6_000, (m + KAS) as u64);
    let s = place_in(&w, &tpl, &order_in(&tpl, &w.b, None, 2, n, MARGIN_MAX, m, -5_000), 52, 6_100, (m + KAS) as u64);
    let (b, mm) = m183_in(&w, &tpl, &side(&l, 6_000), &side(&s, 6_100), n, MARGIN_MAX, &coin(&w.f, 53)).expect("a match at the limit");
    ok("a fee leg of MARGIN_MAX / 200 a unit at 50 bp a day (AS BUILT)", &b, &w.keys);
    let f = mm.position.fee_of(0).expect("a fee");
    assert_eq!(f.fee, MARGIN_MAX / 200, "the unit's fee is the limit over 200");
    assert_eq!(f.day(&mm.position.legs[0]), day, "the leg's fee a day");
}

// ---------------------------------------------------------------- Checked

/// Checked: the fee at its extremes on the reference market's limit (10^14 sompi, the most the tool writes): the largest
/// leg with a fee (`n / scale` = 1,441, a scale less one above it; at a scale of 10^6, so that an order's 2 x 10^9 units
/// hold it), 500 bp a day at a tenth of the limit (the unit's fee the limit over 200), matched by `KpfOrderMatch` and by `KpfOrderMatchBehind` with a reserve that pays it (its take holding
/// thirty days, 150 % of the notional): no sum passes 64 bits; the take's bound and floor as the model's.
#[test]
fn ir20_checked_the_fee_at_its_extremes_through_both_matches_and_the_take() {
    let w = world();
    let sc = 1_000_000;
    let tpl = BilateralTerms { scale: sc, ..w.tpl() };
    let pm = tpl.price_max;
    assert_eq!(pm, 100_000_000_000_000);
    let bound = (MARGIN_MAX / pm - 1) / 8;
    let n = (bound + 1) * sc - 1;
    let x = pm / 10;
    let note = worth(n, x, sc);
    let margin = note / 10;
    println!("checked: the largest fee leg on the reference market: {n} base units (n / scale = {}), at {} KAS a unit, a notional of {} KAS", n / sc, kas(x), kas(note));
    let funds = (2 * margin + KAS) as u64;
    let l = place_in(&w, &tpl, &order_in(&tpl, &w.a, None, 1, n, x, margin, FEE_K_MAX), 61, 6_000, funds);
    let s = place_in(&w, &tpl, &order_in(&tpl, &w.b, None, 2, n, x, margin, -FEE_K_MAX), 62, 6_100, funds);
    let (b, m) = m183_in(&w, &tpl, &side(&l, 6_000), &side(&s, 6_100), n, x, &coin(&w.f, 63)).expect("the largest fee leg");
    ok("KpfOrderMatch at the extremes", &b, &w.keys);
    let f = m.position.fee_of(0).unwrap();
    assert_eq!(f.fee, pm / 200);
    let day = f.day(&m.position.legs[0]);
    assert!(day <= MARGIN_MAX / 1_600 + pm / 200, "the leg's fee a day within the proof (and its rounding) at this limit");
    // (A reserve's long pays it: thirty days held.)
    let leg = tpl.leg(n, x);
    let held_bound = bound_of(SIDE_A, &leg, Some(&f)).unwrap();
    let held = 2 * held_bound;
    let r = open_with(&w, &w.c, held, 64, (held + 10 * KAS) as u64);
    let rl = place_in(&w, &tpl, &order_in(&tpl, &w.c, Some(&r), 1, n, x, 0, FEE_K_MAX), 65, 6_000, (10 * KAS) as u64);
    let s2 = place_in(&w, &tpl, &order_in(&tpl, &w.b, None, 2, n, x, margin, -FEE_K_MAX), 66, 6_100, funds);
    let (b, mb) = m249_in(&w, &tpl, &rl, &s2, Some((&r, 0)), None, n, x, &coin(&w.f, 67)).expect("the largest fee leg behind a reserve that pays it");
    let sg = ok("KpfOrderMatchBehind and the take at the extremes", &b, &w.keys);
    stacks249(&w, &sg);
    let after = mb.a.expect("the reserve took the leg");
    assert_eq!(after.basis - r.r.s.basis, note + held_bound, "the basis takes the notional and thirty days");
    assert_eq!(held_bound, 30 * day, "thirty days of the leg's fee");
    println!("checked: thirty days held {} KAS ({:.4} of MARGIN_MAX), {:.1} % of the notional; the reserve's floors {} KAS", kas(held_bound), held_bound as f64 / MARGIN_MAX as f64, held_bound as f64 * 100.0 / note as f64, kas(after.floors()));
}

/// Checked: the deepest stacks over paths `auditOB_one_book` did not run: a take into a reserve that backs legs in three
/// other markets (the gate reads three other rows) with a fee the reserve pays, its row the fourth; and the take of the
/// other side's reserve (side B) with a fee it is paid, both behind and both resting a part. Each below the budget of 230.
#[test]
fn ir20_checked_stacks_on_deeper_paths() {
    let w = world();
    let n = 5 * SC;
    let funds = 100_000 * KAS as u64;
    let mut r = open_with(&w, &w.c, 3_000 * KAS, 71, funds);
    // (Rows 0 to 2: a short of R's in each of three other markets, a long in the position facing it, no fee.)
    for (i, k) in [(1u8, 72u32), (2, 76), (3, 80)] {
        let tpl = w.tpl_of(i);
        let ro = place_in(&w, &tpl, &order_in(&tpl, &w.c, Some(&r), 2, n, P10, 0, 0), k, 6_000, funds);
        let lo = place_in(&w, &tpl, &order_in(&tpl, &w.a, None, 1, n, P10, 20 * KAS, 0), k + 1, 6_100, funds);
        let (b, mb) = m249_in(&w, &tpl, &lo, &ro, None, Some((&r, (i - 1) as usize)), n, P10, &coin(&w.f, k + 2)).expect("a leg in another market");
        let sg = ok("a leg in another market", &b, &w.keys);
        stacks249(&w, &sg);
        let after = mb.b.expect("R took it");
        r = Opened { r: find(&w, &sg, &after.hash(), after, 6_000), seed: r.seed };
    }
    // (Row 3: R's long rests paying 2 bp, a crossing short in the position; the gate reads the three other rows.)
    let tpl = w.tpl();
    let ro = place_at(&w, &order_in(&tpl, &w.c, Some(&r), 1, 2 * n, P10, 2 * KAS, 200), 84, 6_000);
    let so = place_at(&w, &order_in(&tpl, &w.b, None, 2, 3 * n, P10, 60 * KAS, 0), 85, 6_100);
    let (b, mb) = m249_in(&w, &tpl, &ro, &so, Some((&r, 3)), None, n, P10, &coin(&w.f, 86)).expect("the fourth row, a fee R pays");
    let sg = ok("a take reading three other rows, a fee the reserve pays, both resting a part", &b, &w.keys);
    let deep = w.stack_of("KpfResTakeLeg", &sg);
    w.stack_of("KpfOrderMatchBehind", &sg);
    assert!(mb.a.unwrap().rows.0[..4].iter().all(|x| *x != kpf_protocol::reserve::ReserveRow::EMPTY), "four rows");
    // (Both behind, both resting a part: the short's reserve rests paying 3 bp; the long's reserve is paid.)
    let r1 = open_with(&w, &w.a, 300 * KAS, 87, funds);
    let r2 = open_with(&w, &w.b, 300 * KAS, 88, funds);
    let l = place_at(&w, &order_in(&tpl, &w.a, Some(&r1), 1, 2 * n, P10, 2 * KAS, 0), 89, 6_100);
    let s = place_at(&w, &order_in(&tpl, &w.b, Some(&r2), 2, 3 * n, P10, 2 * KAS, 300), 90, 6_000);
    let (b, _) = m249_in(&w, &tpl, &l, &s, Some((&r1, 0)), Some((&r2, 0)), n, P10, &coin(&w.f, 91)).expect("both behind");
    let sg = ok("both behind, both resting a part, the short's reserve paying", &b, &w.keys);
    stacks249(&w, &sg);
    let most = w.most.borrow().clone();
    println!("checked: the deepest stacks over these paths, of 244: {most:?}; the take reading three other rows {deep}");
    for (name, d) in &most {
        assert!(*d < 230, "{name}'s deepest stack {d} within the budget of 230");
    }
}
