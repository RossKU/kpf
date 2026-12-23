//! Review IR20 of one book a market (docs/DESIGN-ONE-BOOK.md and its "As built"), at the engine and in the model, as
//! corrected (docs/DESIGN-ONE-BOOK.md, "As built, the corrections of review IR20"): each order carries its first
//! landing, and the price is the resting order's limit.
//!
//! - `ir20_1_*`: a match split in two (one unit, then the rest) writes the resting short's number and limit on every
//!   unit, as one match does; the crossing long's are refused, by the model and by the script where forged.
//! - `ir20_1b_*`: a self-fill of a resting long from a second key leaves what rests of it carrying its first landing:
//!   it still rests, its number and limit written.
//! - `ir20_7_*`: the tie made by real matches: two orders landed at one DAA score (the long rests), and their rests
//!   after a part, which carry one first landing (the long rests again).
//! - `ir20_3_*`: the price is the resting order's limit; the sender's pick within both limits is refused.
//! - `ir20_4_*`: on chain, by design, an order of no fee may still be crossed into a fee position (the tool's `buy`
//!   and `sell` take no such line with no `--fee-bps`: `auditIR20_cli.rs`).
//! - `ir20_5_*`: a fee leg is written only on a market whose limit is `PRICE_CAP` or below, where a leg's fee a day is
//!   within 0.061 % of `MARGIN_MAX / 1,600`; above it refused by the model and by `KpfOrderMatch`.
//! - `ir20_checked_*`: the fee at its extremes on the reference market through both matches and the take (no
//!   overflow); the take's stack pinned on every path run (a take reading three other rows, a fee it pays).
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
    /// The terms of a market `i` of the same committee (another market id): `i` 0 is the world's.
    fn tpl_of(&self, i: u8) -> BilateralTerms {
        let m = CMarket::testnet(Hash::from_bytes(CID).as_bytes(), [0xc0 + i; 32]);
        BilateralTerms { market: m.id(), price_max: self.market.p.price_max, ..self.tpl() }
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
        first: 0,
        seed: [0; 8],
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
/// The same with what is written as given (a forgery), born of the two orders shown at their landings
/// (docs/DESIGN-LAYOUT-W3.md, "As built, build BIRTH"), so that a forgery is refused for what it forges, not for its births.
#[allow(clippy::too_many_arguments)]
fn m183_as(w: &W, l: &OLive<BilateralOrder>, s: &OLive<BilateralOrder>, n: i64, x: i64, m: &BilateralMatched, k: u32) -> OBuilt {
    let f = coin(&w.f, k);
    let m = m.clone().born([l.s.seed, s.s.seed], [l.daa as i64, s.daa as i64]);
    tb::bilateral_match_as(&w.lib, &w.tpl().bytes(), l, s, &w.script("KpfOrderMatch"), n, x, &m, w.payer(&w.f, &f)).expect("built")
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

/// The same order with no first landing: so that a forgery's position is computed at landings the test chooses.
fn unfirst(o: &OLive<BilateralOrder>) -> BilateralOrder {
    BilateralOrder { first: 0, ..o.s }
}

/// IR20-1, corrected. A short S rests from 6,000 asking to be paid 1 bp a day (its number -100) at 10 KAS; a long L
/// crosses from 6,100 paying at most 3 bp (its number 300) at a limit of 10.10 KAS; ten units each, no least fill. One
/// match of the ten writes S's 1 bp at S's 10 KAS. Split: a first match of one unit writes the same and leaves nine of
/// each, both written by that match, so both land at one DAA score (6,200), each carrying the first landing of the order
/// it is a part of (6,000 and 6,100). The second match of the nine finds S resting still: its 1 bp and its limit are
/// written; L's 3 bp and L's limit are refused, by the model and by `KpfOrderMatch` where the sender forges them.
#[test]
fn ir20_1_a_split_match_keeps_the_resting_shorts_number_and_limit() {
    let w = world();
    let n = 10 * SC;
    let xl = P10 + P10 / 100;
    let s = place_at(&w, &order_in(&w.tpl(), &w.b, None, 2, n, P10, 20 * KAS, -100), 11, 6_000);
    let l = place_at(&w, &order_in(&w.tpl(), &w.a, None, 1, n, xl, 20 * KAS, 300), 12, 6_100);
    let (ls, ss) = (side(&l, 6_100), side(&s, 6_000));
    // (One match of the ten: the short rests, its 1 bp, at its limit; the long's limit refused.)
    let (b, whole) = m183(&w, &ls, &ss, n, P10, 13).expect("one match");
    ok("one match of the ten", &b, &w.keys);
    assert_eq!(whole.position.fee_of(0).map(|f| f.fee), Some(unit_fee(P10, 100).unwrap()), "the resting short's 1 bp");
    assert!(m183(&w, &ls, &ss, n, xl, 13).is_err(), "the price is the resting short's limit");
    // (Split: one unit first. The two rests land at one DAA score, each carrying its order's first landing.)
    let (b1, m1) = m183(&w, &ls, &ss, SC, P10, 14).expect("the first unit");
    let sg1 = ok("the first unit", &b1, &w.keys);
    assert_eq!(m1.position.fee_of(0).map(|f| f.fee), Some(unit_fee(P10, 100).unwrap()), "the first unit at the short's 1 bp");
    let (lr, sr) = (rest_of(&w, &sg1, &m1.long, 6_200), rest_of(&w, &sg1, &m1.short, 6_200));
    assert_eq!((lr.s.left, sr.s.left, lr.s.fee, sr.s.fee), (9 * SC, 9 * SC, 300, -100), "nine of each rest, their numbers kept");
    assert_eq!((lr.s.first, sr.s.first), (6_100, 6_000), "each rest carries the first landing of the order it is a part of");
    let first = [first_landing(lr.s.first, 6_200), first_landing(sr.s.first, 6_200)];
    assert!(!long_rests(first) && fee_written(300, -100, first).unwrap() == 100, "the rests' outputs tie at 6,200; their first landings do not: the short rests, the long pays its 1 bp");
    // (The nine: the short's 1 bp at its limit, as one match of the ten.)
    let (b2, m2) = m183(&w, &lr, &sr, 9 * SC, P10, 15).expect("the nine");
    ok("the nine at the resting short's number and limit", &b2, &w.keys);
    let f2 = m2.position.fee_of(0).expect("a fee");
    assert_eq!((f2.fee, m2.position.legs[0].entry), (unit_fee(P10, 100).unwrap(), P10), "the resting short's 1 bp and 10 KAS on the nine");
    assert!(m183(&w, &lr, &sr, 9 * SC, xl, 16).is_err(), "the long's limit on the nine: refused by the model");
    // (Forged: the long's 3 bp at its limit, the position a long resting would write; and the long's 3 bp at the short's limit.)
    let forged = bilateral_match_at(&w.tpl(), &unfirst(&lr), lr.value as i64, &unfirst(&sr), sr.value as i64, 9 * SC, xl, [6_200, 6_200]).expect("the position a resting long would write");
    let forged = BilateralMatched { position: forged.position.stamped(match_stamp(6_200, 6_200)), ..forged };
    refused("the crossing long's number and limit on the nine", &m183_as(&w, &lr, &sr, 9 * SC, xl, &forged, 16), &w.keys);
    let mut asked = m2.clone();
    asked.position.fees = vec![Some(HoldingFee { fee: unit_fee(P10, 300).unwrap(), from: f2.from })];
    refused("the crossing long's 3 bp at the short's limit", &m183_as(&w, &lr, &sr, 9 * SC, P10, &asked, 17), &w.keys);
    let day = worth(9 * SC, f2.fee, SC);
    println!("IR20-1: split, the nine units at 10 KAS and {} KAS a day, as one match of the ten (before the correction: 10.10 KAS and 0.02727 KAS a day)", kas(day));
    assert_eq!(day, 900_000);
}

/// IR20-1b, corrected. A long L rests from 6,000 asking to be paid 1 bp a day (its number -100: the short pays); a short
/// S crosses from 6,100 paying at most 3 bp (its number 300). A short of one unit from a second key (C) placed at 6,050
/// fills a unit of L: what rests of L lands at 6,200, after S, carrying L's first landing, 6,000. Matched then, L still
/// rests: its 1 bp and its limit are written; S's 3 bp is refused.
#[test]
fn ir20_1b_a_self_fill_from_a_second_key_changes_nothing() {
    let w = world();
    let n = 10 * SC;
    let l = place_at(&w, &order_in(&w.tpl(), &w.a, None, 1, n, P10, 20 * KAS, -100), 21, 6_000);
    let s = place_at(&w, &order_in(&w.tpl(), &w.b, None, 2, n, P10 - P10 / 100, 20 * KAS, 300), 22, 6_100);
    let (ls, ss) = (side(&l, 6_000), side(&s, 6_100));
    let (_, honest) = m183(&w, &ls, &ss, n, P10, 23).expect("the honest match");
    assert_eq!(honest.position.fee_of(0).map(|f| f.fee), Some(unit_fee(P10, -100).unwrap()), "L rests: the short pays 1 bp");
    // (The self-fill: C's short of one unit, at 6,050, fills a unit of L.)
    let own = place_at(&w, &order_in(&w.tpl(), &w.c, None, 2, SC, P10, 3 * KAS, 100), 24, 6_050);
    let (b1, m1) = m183(&w, &ls, &side(&own, 6_050), SC, P10, 25).expect("a unit of L filled from a second key");
    let sg1 = ok("the self-fill", &b1, &w.keys);
    let lr = rest_of(&w, &sg1, &m1.long, 6_200);
    assert_eq!(lr.s.first, 6_000, "what rests of L carries its first landing");
    // (L still landed first: it rests, its 1 bp at its limit.)
    let (b2, m2) = m183(&w, &lr, &ss, 9 * SC, P10, 26).expect("the match after the self-fill");
    ok("L's own number and limit written", &b2, &w.keys);
    let f2 = m2.position.fee_of(0).expect("a fee");
    assert_eq!((f2.fee, m2.position.legs[0].entry), (unit_fee(P10, -100).unwrap(), P10), "the short pays L's 1 bp, at L's limit");
    let mut asked = m2.clone();
    asked.position.fees = vec![Some(HoldingFee { fee: unit_fee(P10, -300).unwrap(), from: f2.from })];
    refused("S's 3 bp after the self-fill", &m183_as(&w, &lr, &ss, 9 * SC, P10, &asked, 27), &w.keys);
    assert!(m183(&w, &lr, &ss, 9 * SC, P10 - P10 / 100, 27).is_err(), "S's limit after the self-fill: refused");
    println!("IR20-1b: after a self-fill from a second key S pays {} KAS a day on the nine, L's 1 bp (before the correction: its own 3 bp)", kas(worth(9 * SC, -f2.fee, SC)));
}

/// IR20-7, corrected: the tie made by real matches. A long L (its number 300, a limit of 10.10 KAS) and a short S (-100,
/// 10 KAS) placed in one block, both landed at 6,000: the long rests, its number and its limit are written, the short's
/// refused. A match of one unit leaves both rests at 6,200 carrying 6,000 each: a tie again, the long rests again.
#[test]
fn ir20_7_a_tie_through_real_matches() {
    let w = world();
    let n = 10 * SC;
    let xl = P10 + P10 / 100;
    let l = place_at(&w, &order_in(&w.tpl(), &w.a, None, 1, n, xl, 20 * KAS, 300), 31, 6_000);
    let s = place_at(&w, &order_in(&w.tpl(), &w.b, None, 2, n, P10, 20 * KAS, -100), 32, 6_000);
    let (ls, ss) = (side(&l, 6_000), side(&s, 6_000));
    assert!(m183(&w, &ls, &ss, n, P10, 33).is_err(), "a tie: the short's limit refused");
    let (b1, m1) = m183(&w, &ls, &ss, SC, xl, 33).expect("a tie: the long's limit");
    let sg1 = ok("a unit at a tie of placements: the long rests", &b1, &w.keys);
    assert_eq!(m1.position.fee_of(0).map(|f| f.fee), Some(unit_fee(xl, 300).unwrap()), "the long's 3 bp");
    let (lr, sr) = (rest_of(&w, &sg1, &m1.long, 6_200), rest_of(&w, &sg1, &m1.short, 6_200));
    assert_eq!((lr.s.first, sr.s.first), (6_000, 6_000), "both rests carry 6,000");
    let (b2, m2) = m183(&w, &lr, &sr, 9 * SC, xl, 34).expect("the nine");
    ok("the nine at a tie of first landings: the long rests", &b2, &w.keys);
    assert_eq!((m2.position.fee_of(0).map(|f| f.fee), m2.position.legs[0].entry), (Some(unit_fee(xl, 300).unwrap()), xl));
    let forged = bilateral_match_at(&w.tpl(), &unfirst(&lr), lr.value as i64, &unfirst(&sr), sr.value as i64, 9 * SC, P10, [6_201, 6_200]).expect("the position a resting short would write");
    let forged = BilateralMatched { position: forged.position.stamped(match_stamp(6_200, 6_200)), ..forged };
    refused("the short's number and limit at a tie", &m183_as(&w, &lr, &sr, 9 * SC, P10, &forged, 35), &w.keys);
    println!("IR20-7: a tie of placements and a tie of first landings after a part: the long rests both times");
}

// ---------------------------------------------------------------- IR20-3 (SW-4)

/// IR20-3, corrected. A short rests asking 500 bp a day at 10 KAS; a long crosses paying at most 500 at 10.10. The price
/// is the resting short's limit: 10 KAS is written, its unit's fee 0.5 KAS a day; 10.10 is refused by the model and by
/// `KpfOrderMatch` where the sender forges it. The sender picks the units alone.
#[test]
fn ir20_3_the_price_is_the_resting_orders_limit() {
    let w = world();
    let n = 10 * SC;
    let xl = P10 + P10 / 100;
    let s = place_at(&w, &order_in(&w.tpl(), &w.b, None, 2, n, P10, 20 * KAS, -FEE_K_MAX), 41, 6_000);
    let l = place_at(&w, &order_in(&w.tpl(), &w.a, None, 1, n, xl, 20 * KAS, FEE_K_MAX), 42, 6_100);
    let (ls, ss) = (side(&l, 6_100), side(&s, 6_000));
    let (b_lo, m_lo) = m183(&w, &ls, &ss, n, P10, 43).expect("at the short's limit");
    ok("at 10, the resting short's limit", &b_lo, &w.keys);
    assert_eq!(m_lo.position.fee_of(0).unwrap().fee, 50_000_000, "the unit's fee a day at 10 KAS");
    let why = m183(&w, &ls, &ss, n, xl, 44).err().expect("at the long's limit: refused by the model").to_string();
    assert!(why.contains("the resting order's limit"), "{why}");
    let forged = bilateral_match_at(&w.tpl(), &ls.s, ls.value as i64, &ss.s, ss.value as i64, n, xl, [5_999, 6_000]).expect("the position at 10.10");
    let forged = BilateralMatched { position: forged.position.stamped(match_stamp(6_100, 6_000)), ..forged };
    refused("at 10.10, the sender's pick", &m183_as(&w, &ls, &ss, n, xl, &forged, 44), &w.keys);
    println!("IR20-3: the price is the resting order's limit, its unit's fee {} KAS a day; the sender's pick of 10.10 refused ({why})", kas(m_lo.position.fee_of(0).unwrap().fee));
}

// ---------------------------------------------------------------- IR20-4

/// IR20-4: on chain, by design (one number cannot say "no fee at all"), a resting order that pays a hundredth of a basis
/// point a day still makes an order of no fee that crosses it a fee position: the flag, a leg of 129 bytes, no part on
/// the 183 form, no merge by KpfBiMerge. The correction is the tool's: `buy` and `sell` with no `--fee-bps` take no such
/// line (`auditIR20_cli.rs`).
#[test]
fn ir20_4_on_chain_an_order_of_no_fee_may_still_be_crossed_into_a_fee_position() {
    let w = world();
    let n = 10 * SC;
    let s = place_at(&w, &order_in(&w.tpl(), &w.b, None, 2, 2 * n, P10, 40 * KAS, 1), 51, 6_000);
    let l = place_at(&w, &order_in(&w.tpl(), &w.a, None, 1, n, P10, 20 * KAS, 0), 52, 6_100);
    let (b, m) = m183(&w, &side(&l, 6_100), &side(&s, 6_000), n, P10, 53).expect("a match");
    let sg = ok("an order of no fee taking a line that pays it 0.01 bp", &b, &w.keys);
    let f = m.position.fee_of(0).expect("a fee position");
    assert_eq!(f.fee, -1_000, "the short pays 1,000 sompi a unit a day");
    assert!(m.position.flagged(), "the flag of a holding fee, for good");
    assert_eq!(worth(n, 1_000, SC), 10_000, "0.0001 KAS a day on ten units");
    assert!(m.position.cut_refusal(1, SC).is_none(), "a part of a fee leg on the 183 form, since the statement layout (docs/DESIGN-LAYOUT-W3.md, 3.1)");
    let s2 = place_at(&w, &order_in(&w.tpl(), &w.b, None, 2, n, P10, 20 * KAS, 0), 54, 6_000);
    let l2 = place_at(&w, &order_in(&w.tpl(), &w.a, None, 1, n, P10, 20 * KAS, 0), 55, 6_100);
    let (_, m2) = m183(&w, &side(&l2, 6_100), &side(&s2, 6_000), n, P10, 56).expect("a plain match");
    assert!(!m2.position.has_fee());
    let held = sg.tx.outputs.iter().map(|o| o.value as i64).max().unwrap_or(0);
    let why = merge_refusal(&Shown { x: &m.position, held, landed: 6_200 }, &Shown { x: &m2.position, held, landed: 6_200 }, 6_200, true);
    assert!(why.is_some_and(|y| y.contains("flag")), "KpfBiMerge refuses it: {why:?}");
    println!("IR20-4: on chain the resting side pays {} KAS a day to make its taker's position a fee position; the tool's buy and sell with no --fee-bps take no such line", kas(worth(n, 1_000, SC)));
}

// ---------------------------------------------------------------- IR20-5

/// IR20-5, corrected. A leg with a fee is written only on a market whose limit is `PRICE_CAP` (10^14 sompi, a million KAS
/// a unit, the most the tool writes) or below: there the size bound `n / scale <= B`, `B = (MARGIN_MAX / limit - 1) / 8`,
/// lets a leg reach `(B + 1) scale - 1` units, so its fee a day is at most `(B + 1) limit / 200 <= (MARGIN_MAX + 7 limit)
/// / 1,600`, within 0.061 % of `MARGIN_MAX / 1,600`, and two legs' thousand days stay far within `i64::MAX`. Above it the
/// model and `KpfOrderMatch` refuse the fee leg (forged by the sender too); the same market's leg of no fee is matched.
#[test]
fn ir20_5_a_fee_leg_is_written_only_within_price_cap() {
    let mut w = world();
    let proof = MARGIN_MAX / 1_600;
    let cap = kpf_protocol::state::PRICE_CAP;
    let most = (MARGIN_MAX + 7 * cap) / 1_600;
    for (q, pm) in [(1, cap), (10, cap / 10), (1_000, cap / 1_000), (100_000, cap / 100_000)] {
        let bound = (MARGIN_MAX / pm - 1) / 8;
        let size = (bound + 1) * SC - 1;
        let leg = XLeg { market: w.market.id(), committee: w.market.committee_id, scale: SC, price_max: pm, size, dir: LONG, entry: pm };
        let fee = HoldingFee { fee: pm / 200, from: 0 };
        let day = fee.day(&leg);
        println!("IR20-5: limit PRICE_CAP / {q}: the size bound {bound}, a leg of {size} base units, its fee a day {day}: {:.5} times MARGIN_MAX / 1,600", day as f64 / proof as f64);
        assert!(day <= most, "within (MARGIN_MAX + 7 PRICE_CAP) / 1,600");
        let two = day.checked_mul(1_000).and_then(|t| t.checked_mul(2)).expect("two legs' thousand days");
        assert!(two < 2 * MARGIN_MAX, "two legs' thousand days below 2 MARGIN_MAX: {two}");
    }
    assert_eq!((most - proof) * 100_000 / proof, 60, "0.061 % above MARGIN_MAX / 1,600 at the most");
    // (Above PRICE_CAP: a market whose limit is MARGIN_MAX.)
    w.market.p.price_max = MARGIN_MAX;
    let tpl = w.tpl();
    assert!(tpl.script_check().is_ok(), "the terms are within the scripts' ranges");
    let n = SC - 1;
    let m = 6 * MARGIN_MAX / 100;
    let l = place_in(&w, &tpl, &order_in(&tpl, &w.a, None, 1, n, MARGIN_MAX, m, 5_000), 61, 6_000, (m + KAS) as u64);
    let s = place_in(&w, &tpl, &order_in(&tpl, &w.b, None, 2, n, MARGIN_MAX, m, -5_000), 62, 6_100, (m + KAS) as u64);
    let why = m183_in(&w, &tpl, &side(&l, 6_000), &side(&s, 6_100), n, MARGIN_MAX, &coin(&w.f, 63)).err().expect("refused by the model").to_string();
    assert!(why.contains("PRICE_CAP") || why.contains("a million KAS"), "{why}");
    // (Of no fee, the same market's leg is matched; forged with the fee, KpfOrderMatch refuses it.)
    let l0 = place_in(&w, &tpl, &order_in(&tpl, &w.a, None, 1, n, MARGIN_MAX, m, 0), 64, 6_000, (m + KAS) as u64);
    let s0 = place_in(&w, &tpl, &order_in(&tpl, &w.b, None, 2, n, MARGIN_MAX, m, 0), 65, 6_100, (m + KAS) as u64);
    let (b0, m0) = m183_in(&w, &tpl, &side(&l0, 6_000), &side(&s0, 6_100), n, MARGIN_MAX, &coin(&w.f, 66)).expect("a leg of no fee at MARGIN_MAX");
    ok("a leg of no fee at a limit of MARGIN_MAX", &b0, &w.keys);
    let mut forged = m0.clone();
    forged.position.fees = vec![Some(HoldingFee { fee: MARGIN_MAX / 200, from: 6_100 })];
    forged.position.count += FEE_FLAG * MARK;
    forged.position.birth = [kpf_protocol::bilateral::side_birth(&l.s.seed, 6_000), kpf_protocol::bilateral::side_birth(&s.s.seed, 6_100)];
    let f = coin(&w.f, 67);
    let b = tb::bilateral_match_as(&w.lib, &tpl.bytes(), &side(&l, 6_000), &side(&s, 6_100), &w.script("KpfOrderMatch"), n, MARGIN_MAX, &forged, w.payer(&w.f, &f)).expect("built");
    refused("a fee leg of MARGIN_MAX / 200 a unit above PRICE_CAP", &b, &w.keys);
    println!("IR20-5: above PRICE_CAP a fee leg is refused ({why}); within it a leg's fee a day is at most {:.5} MARGIN_MAX / 1,600", most as f64 / proof as f64);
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
    // (The take's deepest stack on each path, pinned: review IR20-7.)
    let mut paths: Vec<(String, usize)> = vec![];
    // (Rows 0 to 2: a short of R's in each of three other markets, a long in the position facing it, no fee.)
    for (i, k) in [(1u8, 72u32), (2, 76), (3, 80)] {
        let tpl = w.tpl_of(i);
        let ro = place_in(&w, &tpl, &order_in(&tpl, &w.c, Some(&r), 2, n, P10, 0, 0), k, 6_000, funds);
        let lo = place_in(&w, &tpl, &order_in(&tpl, &w.a, None, 1, n, P10, 20 * KAS, 0), k + 1, 6_100, funds);
        let (b, mb) = m249_in(&w, &tpl, &lo, &ro, None, Some((&r, (i - 1) as usize)), n, P10, &coin(&w.f, k + 2)).expect("a leg in another market");
        let sg = ok("a leg in another market", &b, &w.keys);
        stacks249(&w, &sg);
        paths.push((format!("no fee, side B, {} other row(s)", i - 1), w.stack_of("KpfResTakeLeg", &sg)));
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
    paths.push(("a fee the reserve pays, side A, three other rows, both resting a part".into(), deep));
    assert!(mb.a.unwrap().rows.0[..4].iter().all(|x| *x != kpf_protocol::reserve::ReserveRow::EMPTY), "four rows");
    // (Both behind, both resting a part: the short's reserve rests paying 3 bp; the long's reserve is paid.)
    let r1 = open_with(&w, &w.a, 300 * KAS, 87, funds);
    let r2 = open_with(&w, &w.b, 300 * KAS, 88, funds);
    let l = place_at(&w, &order_in(&tpl, &w.a, Some(&r1), 1, 2 * n, P10, 2 * KAS, 0), 89, 6_100);
    let s = place_at(&w, &order_in(&tpl, &w.b, Some(&r2), 2, 3 * n, P10, 2 * KAS, 300), 90, 6_000);
    let (b, _) = m249_in(&w, &tpl, &l, &s, Some((&r1, 0)), Some((&r2, 0)), n, P10, &coin(&w.f, 91)).expect("both behind");
    let sg = ok("both behind, both resting a part, the short's reserve paying", &b, &w.keys);
    stacks249(&w, &sg);
    paths.push(("both behind, a fee the short's reserve pays".into(), w.stack_of("KpfResTakeLeg", &sg)));
    for (what, d) in &paths {
        println!("checked: the take's deepest stack, {what}: {d}");
    }
    // (Pinned, of 244: no other row read 166; one, two or three other rows read 169, with a fee the reserve pays too; both
    // sides behind 166. The match of a side behind 117 at its deepest here; 119 since build BIRTH, docs/DESIGN-LAYOUT-W3.md
    // (each side's birth of its order's seed and landing).)
    assert_eq!(paths.iter().map(|p| p.1).collect::<Vec<_>>(), vec![38, 38, 38, 38, 38], "the take's stack on each path");
    assert_eq!(w.most.borrow().get("KpfOrderMatchBehind").copied(), Some(50));
    let most = w.most.borrow().clone();
    println!("checked: the deepest stacks over these paths, of 244: {most:?}; the take reading three other rows {deep}");
    for (name, d) in &most {
        assert!(*d < 230, "{name}'s deepest stack {d} within the budget of 230");
    }
}
