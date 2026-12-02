//! Review T21: the book (docs/ARCHITECTURE-CLEARING.md 15.13 to 15.16) and the rule of an ended leg after review
//! T20's third round (17.8j). `KpfTBid*`, `KpfOfferTakePart.take`, `KpfBackedNet`, `KpfBackedExpireLeg`, and what a payload
//! publishes. A test named `t21_zN_...` asserts an open defect (its message begins "ZN is open:"); one named
//! `t21_held_...` is something that was tried and held. The report: docs/audit/REVIEW-T21-board.md.

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::posobj::PosObj;
use kpf_protocol::ledger::{Ledger, Key, OF_CALLS};
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::backed::{leg_entered, leg_time, Bid};
use kpf_protocol::cross::{XLeg, XTerms, MARGIN_MAX};
use kpf_protocol::oracle_build::{OBuilt, OLive, OSigned};
use kpf_protocol::reserve::{RowHead, Reserve, ReserveRow, NOTE_MIN, RESERVE_CARRIER};
use kpf_protocol::state::{LONG, SHORT};
use kpf_protocol::thin::Position;
use kpf_protocol::thin_build::*;
use kpf_protocol::tx::{KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

const KAS1: i64 = 100_000_000;
const T0: i64 = 6_500;
const P10: i64 = 1_000_000_000;
const SEED: [u8; 32] = [0x5e; 32];
const DAY: i64 = 6_400;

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
    keys: KeySet,
    markets: Vec<CMarket>,
    lib: [u8; 32],
    scripts: Vec<LibScript>,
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
    fn head(&self) -> RowHead {
        let m = &self.markets[0];
        RowHead { key: Key::futures(m.id()), scale: m.p.scale, price_max: m.p.price_max }
    }
}

fn world() -> World {
    let (c, w, f) = (kp(2), kp(3), kp(9));
    let mut keys = KeySet::new();
    for k in [&c, &w, &f] {
        keys.add_keypair(*k);
    }
    let rid = Hash::from_bytes([0x52; 32]);
    let mut markets: Vec<CMarket> = (0..4u8).map(|i| CMarket::testnet(rid.as_bytes(), [0xc0 + i; 32])).collect();
    markets.sort_by_key(|m| Key::futures(m.id()).numbers());
    let funds = if cfg!(feature = "legacy") { vec![fund(xk(&f), 200), fund(xk(&f), 251)] } else { vec![fund(xk(&f), 200)] };
    let (g, lib) = lib_genesis(1, 10 * KAS1 as u64, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).unwrap();
    let gs = g.sign(&keys).expect("genesis");
    World { c, w, f, keys, markets, lib, scripts: lib_scripts(&gs.tx, 6_000) }
}

fn seeded(w: &World) -> OLive<Reserve> {
    let s = Reserve { t: w.terms(), rows: [ReserveRow::EMPTY; 4].into(), owner: xk(&w.c), held: 100 * KAS1, cooldown: 0, dispute_period: 600, bond_bps: 1_000, sid: [0x5d; 32], basis: 0, called: 0, owed: 0, claims: Default::default(), root: Reserve::root_opened(), dgross: 0 }.seeded(&SEED, &w.markets[0].committee_id);
    OLive { s, value: (s.held + RESERVE_CARRIER) as u64, id: Some(Hash::from_bytes([0x73; 32])), op: op(12), daa: 6_100 }
}
fn live(base: &OLive<Reserve>, s: Reserve) -> OLive<Reserve> {
    OLive { s, value: (s.held + RESERVE_CARRIER) as u64, ..base.clone() }
}
fn cov(w: &World, reserve: &OLive<Reserve>, legs: &[XLeg], coins: i64) -> OLive<Position> {
    let s = Position { t: w.terms(), legs: legs.to_vec(), a_key: xk(&w.w), b_key: xk(&w.c), a_margin: coins, b_margin: 0, cooldown: 0, dispute_period: 600, bond_bps: 1_000, a_counter_margin: legs.len() as i64, b_counter_margin: 0, reserve: Some(reserve.s.sid) };
    OLive { s, value: coins as u64, id: reserve.id, op: op(80), daa: 6_100 }
}
fn fleg(w: &World, i: usize, units: i64, dir: i64, entry: i64) -> XLeg {
    let m = &w.markets[i];
    XLeg { market: m.id(), committee: held(&m.committee_id), scale: m.p.scale, price_max: m.p.price_max, size: units * m.p.scale, dir, entry }
}
/// An option of `units` at `strike`, of the day 6,400, entered at 10 at the time 6,000 with a premium of half a KAS
/// a unit: `way` 3 a call held, 4 written.
fn opt(w: &World, way: i64, units: i64, strike: i64) -> XLeg {
    let m = &w.markets[0];
    XLeg { market: m.id(), committee: kpf_protocol::backed::leg_more(6_000, DAY, strike, KAS1 / 2), scale: m.p.scale, price_max: m.p.price_max, size: units * m.p.scale, dir: way, entry: P10 }
}
/// A bid opened through an anchor of the reserve's id, holding `v`.
fn opened(w: &World, reserve: &OLive<Reserve>, bid: &Bid, v: i64, n: u8) -> OLive<Bid> {
    let ff = [fund(xk(&w.f), n)];
    let anchor: Anchor = OLive { s: (), value: KAS1 as u64, id: reserve.id, op: op(n + 100), daa: 6_000 };
    let b = bid_place(&w.lib, &anchor, &w.script("KpfBidPlace"), bid, v as u64, w.payer(&w.f, &ff)).unwrap();
    let sg = signed("a bid opened", &b, &w.keys);
    let at = sg.tx.outputs.iter().position(|o| o.script_public_key == hash_spk(&w.lib, &bid.hash())).expect("the bid");
    nth(&sg, at, *bid, 6_010)
}

struct Xs(u64);
impl Xs {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: i64) -> i64 {
        (self.next() % n.max(1) as u64) as i64
    }
}

// ---------------------------------------------------------------- KpfTBid*

/// The 32 bytes of a futures leg as it stands in a reserve-backed position: its time, then nothing (no fee: docs 17.2,
/// 15.19). The time is the first eight bytes of the test's committee, as these legs had it before a leg said a fee.
fn held(c: &[u8; 32]) -> [u8; 32] {
    let mut b = [0u8; 32];
    b[..8].copy_from_slice(&c[..8]);
    b
}

/// The leg as it is said before it enters: with its reserve's committee, where it then says its time and its fee.
#[allow(dead_code)]
fn raw(c: [u8; 32], l: XLeg) -> XLeg {
    XLeg { committee: c, ..l }
}

/// Z1, open, low (engine). `fill` pays the position's user the coins the position's state says (`P = c + g`) out of
/// the bid, and holds the position's output only to what its input held. Nothing holds the input to `c`. A position
/// whose output holds a note's least and whose state says 20 KAS is handed over by its user's signature alone: the
/// bid pays 40 KAS, and the bidder has an output of 0.2 KAS. (No script read in this review writes such a position:
/// `KpfBackedOpen` holds the output to the coins. `KpfResCallClose` and `KpfBackedExpireLeg` are written for one that holds less.)
#[test]
fn t21_z1_a_bid_pays_the_coins_a_position_says_and_its_output_does_not_hold() {
    let w = world();
    let base = seeded(&w);
    let l1 = fleg(&w, 0, 10, LONG, P10);
    let reserve = live(&base, base.s.booked(&l1).unwrap());
    let a1 = cov(&w, &reserve, &[l1], 20 * KAS1);
    let bid = Bid { sid: reserve.s.sid, key: xk(&w.f), tpl: Bid::template(&a1.s.terms(), &l1), direction: LONG, price: P10 / 10 * 12, left: 12 * l1.scale, cmax: 3 * KAS1, floor: KAS1, fmax: 0, upto: 0 };
    let live_bid = opened(&w, &reserve, &bid, 100 * KAS1, 36);
    let thin = OLive { value: NOTE_MIN as u64, ..a1.clone() };
    let fw = [fund(xk(&w.w), 37)];
    // (Turned round by the author after `s619`; not read by the reviewer. The builder refuses the position, and the
    // script refuses the same transaction where the position's input is made to hold less than its coins.)
    assert!(bid_hit(&w.lib, &thin, &live_bid, &w.script("KpfBidHit"), w.payer(&w.w, &fw)).is_err(), "Z1 is closed: no bid is filled by a position whose output holds less than it says");
    let (mut b, mine, _, pay) = bid_hit(&w.lib, &a1, &live_bid, &w.script("KpfBidHit"), w.payer(&w.w, &fw)).unwrap();
    let mut only_w = KeySet::new();
    only_w.add_keypair(w.w);
    signed("a position that holds what it says, handed to a bid", &b, &only_w);
    assert_eq!((pay, mine.a_margin), (40 * KAS1, 20 * KAS1));
    b.entries[0].amount = NOTE_MIN as u64;
    b.tx.outputs[0].value = NOTE_MIN as u64;
    assert!(!b.sign(&only_w).is_ok_and(|sg| kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok()), "Z1 is closed: the script holds the position's input to the coins its state says");
}

/// Z3, open, low (engine for the openings, the model for the fills). `open` writes bids that no `fill` meets: a
/// price above the limit of the leg its template is of (the template is a hash: the script cannot read the limit,
/// and `bid place` at the command line, which has the market, does not either); and a `cmax` (or a `floor`) whose
/// product with a position's units is beyond 64 bits: "no bound on the coins" written as the largest number makes
/// a bid that takes no account of eight units or more. Such a bid holds a note's least twice and stands on a
/// book at any price for any units (Z2 is what the command line makes of one).
#[test]
fn t21_z3_a_bid_is_opened_that_no_position_fills() {
    let w = world();
    let base = seeded(&w);
    let l1 = fleg(&w, 0, 10, LONG, P10);
    let reserve = live(&base, base.s.booked(&l1).unwrap());
    let a1 = cov(&w, &reserve, &[l1], 20 * KAS1);
    let bid = Bid { sid: reserve.s.sid, key: xk(&w.f), tpl: Bid::template(&a1.s.terms(), &l1), direction: LONG, price: P10 / 10 * 12, left: 12 * l1.scale, cmax: 3 * KAS1, floor: KAS1, fmax: 0, upto: 0 };
    let fw = [fund(xk(&w.w), 37)];
    let script = w.script("KpfBidHit");
    let no = |bd: &OLive<Bid>| bid_hit(&w.lib, &a1, bd, &script, w.payer(&w.w, &fw)).is_err();
    assert!(!no(&opened(&w, &reserve, &bid, 100 * KAS1, 36)), "the bid of the tests takes the position");
    let over = opened(&w, &reserve, &Bid { price: l1.price_max + 1, ..bid }, 100 * KAS1, 38);
    assert!(no(&over), "Z3 is open: a bid of a price above its leg's limit is opened, and no position fills it");
    let wide = opened(&w, &reserve, &Bid { cmax: MARGIN_MAX, ..bid }, 100 * KAS1, 39);
    assert!(no(&wide), "Z3 is open: a bid whose most coins a unit is the largest number takes no account of ten units");
    let one = cov(&w, &reserve, &[fleg(&w, 0, 1, LONG, P10)], 2 * KAS1);
    assert!(bid_hit(&w.lib, &one, &wide, &script, w.payer(&w.w, &fw)).is_ok(), "(it takes one of one unit)");
    // The cheapest: 0.4 KAS, a price at the limit, every unit there is, no coin a unit.
    let junk = opened(&w, &reserve, &Bid { price: l1.price_max, left: MARGIN_MAX, cmax: 0, floor: 0, ..bid }, 2 * NOTE_MIN, 40);
    assert_eq!(junk.value, 2 * NOTE_MIN as u64);
    assert!(no(&junk), "Z3 is open: a bid of 0.4 KAS at the limit price for every unit there is, which takes nothing");
}

/// Held (engine). A bid under another id than the position's takes nothing; the position's user alone signs; a bid
/// whose every unit is taken is filled no more (the model), and its key spends it.
#[test]
fn t21_held_a_bid_under_another_id_takes_no_position() {
    let w = world();
    let base = seeded(&w);
    let l1 = fleg(&w, 0, 10, LONG, P10);
    let reserve = live(&base, base.s.booked(&l1).unwrap());
    let a1 = cov(&w, &reserve, &[l1], 20 * KAS1);
    let bid = Bid { sid: reserve.s.sid, key: xk(&w.f), tpl: Bid::template(&a1.s.terms(), &l1), direction: LONG, price: P10 / 10 * 12, left: 10 * l1.scale, cmax: 3 * KAS1, floor: KAS1, fmax: 0, upto: 0 };
    let live_bid = opened(&w, &reserve, &bid, 100 * KAS1, 36);
    let fw = [fund(xk(&w.w), 37)];
    let script = w.script("KpfBidHit");
    let off_script = w.script("KpfBidCancel");
    let other = OLive { id: Some(Hash::from_bytes([0x74; 32])), ..live_bid.clone() };
    let t = bid_hit(&w.lib, &a1, &other, &script, w.payer(&w.w, &fw));
    assert!(t.is_err() || !accepted(&t.unwrap().0, &w.keys), "a bid under another id");
    let elsewhere = OLive { id: Some(Hash::from_bytes([0x74; 32])), ..a1.clone() };
    let t = bid_hit(&w.lib, &elsewhere, &live_bid, &script, w.payer(&w.w, &fw));
    assert!(t.is_err() || !accepted(&t.unwrap().0, &w.keys), "a position under another id");
    let (b, _, after, _) = bid_hit(&w.lib, &a1, &live_bid, &script, w.payer(&w.w, &fw)).unwrap();
    let sg = signed("filled to its last unit", &b, &w.keys);
    assert_eq!(after.left, 0);
    let done = nth(&sg, 2, after, 6_200);
    assert!(bid_hit(&w.lib, &a1, &done, &script, w.payer(&w.w, &fw)).is_err());
    let ff = [fund(xk(&w.f), 41)];
    signed("spent by its key", &bid_cancel(&w.lib, &done, &off_script, w.payer(&w.f, &ff)).unwrap(), &w.keys);
}

// ---------------------------------------------------------------- KpfOfferTakePart.take

/// Held (engine). An offered position whose leg is two units and a half and a sompi's worth more, with coins and a
/// price that do not divide: two units are taken. The coins of the part are rounded down and its price up; the two
/// legs are to the reserve's books what the one was, to the sompi; the two outputs hold what the one held; the other
/// rounding of the coins, and a sompi less paid, are refused. What is left, under a unit, has no part.
#[test]
fn t21_held_a_part_of_an_offered_position_whose_units_are_not_whole() {
    let w = world();
    let base = seeded(&w);
    let sc = w.markets[0].p.scale;
    let l1 = XLeg { size: 2 * sc + sc / 2 + 1, ..fleg(&w, 0, 1, LONG, P10 + 3) };
    let reserve = live(&base, base.s.booked(&l1).unwrap());
    let a1 = cov(&w, &reserve, &[l1], 20 * KAS1 + 7);
    let script = w.script("KpfOfferPlace");
    let part_script = w.script("KpfOfferTakePart");
    let ff = [fund(xk(&w.f), 36)];
    let (b, offered, offer) = offer_place(&w.lib, &a1, &script, 33 * KAS1 + 1, w.payer(&w.f, &ff)).unwrap();
    let sg = signed("a position offered", &b, &w.keys);
    let landed = a1.daa + 10;
    let (pos, note) = (nth(&sg, 0, offered.clone(), landed), nth(&sg, 2, offer, landed));
    let c1 = [KeyUtxo { daa: offered.cooldown as u64, ..fund(xk(&w.f), 38) }];
    let (b, part, rest, note2, paid) = offer_take_part(&w.lib, &pos, &note, &part_script, 2 * sc, xk(&w.f), w.payer(&w.f, &c1)).unwrap();
    let sg2 = signed("a part of it taken", &b, &w.keys);
    let (coins, price, size, u) = (a1.s.a_margin as i128, offer.price as i128, l1.size as i128, 2 * sc as i128);
    let (want_c, want_p) = ((coins * u / size) as i64, ((price * u + size - 1) / size) as i64);
    assert!(coins * u % size != 0 && price * u % size != 0, "neither divides");
    assert_eq!((part.a_margin, rest.a_margin, paid, note2.price), (want_c, a1.s.a_margin - want_c, want_p, offer.price - want_p));
    assert_eq!((part.legs[0].size, rest.legs[0].size), (2 * sc, sc / 2 + 1));
    assert_eq!(base.s.booked(&part.legs[0]).unwrap().booked(&rest.legs[0]).unwrap(), reserve.s, "the books are what they were");
    assert_eq!(sg2.tx.outputs[0].value + sg2.tx.outputs[2].value, a1.value);
    assert_eq!(note2.position, rest.hash());
    let last = b.tx.outputs.len() - 1;
    let mut t = b.clone();
    t.tx.outputs[last].value -= 1;
    assert!(!accepted(&t, &w.keys), "the price's part rounded down");
    let mut t = b.clone();
    t.tx.outputs[0].script_public_key = hash_spk(&w.lib, &Position { a_margin: want_c + 1, ..part.clone() }.hash());
    t.tx.outputs[0].value += 1;
    t.tx.outputs[2].script_public_key = hash_spk(&w.lib, &Position { a_margin: rest.a_margin - 1, ..rest.clone() }.hash());
    t.tx.outputs[2].value -= 1;
    assert!(!accepted(&t, &w.keys), "the coins' part rounded up");
    let mut t = b.clone();
    t.tx.outputs.swap(0, 2);
    assert!(!accepted(&t, &w.keys), "the part and the rest in the other order");
    assert!(rest.parted(sc).is_err() && a1.s.parted(sc / 2).is_err() && a1.s.parted(2 * sc + 1).is_err());
}

// ---------------------------------------------------------------- KpfBackedNet

fn worth_of(n: i64, sc: i64, p: i64) -> i128 {
    n as i128 * p as i128 / sc as i128
}

/// Held (the model, 4,000 random pairs). The merged entry is the least price at which the sum is worth no less
/// than the two (a long), the greatest at which it is worth no more (a short); the time is the later; the reserve's
/// number of the one leg is never above that of the two, and below by less than a sompi a unit and one; and what
/// the one leg gains at any price is never more than the two gained by more than a sompi (a long: the floors of
/// two worths against one; a short never gains).
#[test]
fn t21_held_on_random_pairs_a_merged_entry_is_the_rounding_against_the_user() {
    let w = world();
    let base = seeded(&w);
    let m = &w.markets[0];
    let (sc, lim) = (m.p.scale, m.p.price_max);
    let mut x = Xs(0x21_5eed_0001);
    let (mut made, mut best, mut most) = (0, 0i128, 0i128);
    for n in 0..4_000 {
        let dir = if n % 2 == 0 { LONG } else { SHORT };
        let size = |x: &mut Xs| match x.below(4) {
            0 => 1 + x.below(sc),
            1 => sc * (1 + x.below(50)),
            2 => sc * x.below(1_000) + 1 + x.below(sc),
            _ => sc * (1 + x.below(1_000_000)),
        };
        let entry = |x: &mut Xs| match x.below(4) {
            0 => 1 + x.below(50),
            1 => P10 / 2 + x.below(P10),
            2 => lim - x.below(1_000),
            _ => 1 + x.below(lim),
        };
        let la = leg_entered(&XLeg { size: size(&mut x), ..fleg(&w, 0, 1, dir, entry(&mut x)) }, 6_000 + x.below(90));
        let lb = leg_entered(&XLeg { size: size(&mut x), ..fleg(&w, 0, 1, dir, entry(&mut x)) }, 6_000 + x.below(90));
        let pos = cov(&w, &base, &[la, lb], 40 * KAS1).s;
        let Ok(next) = pos.merged(0, 1, 6_100) else { continue };
        made += 1;
        let one = next.legs[0];
        let size = la.size + lb.size;
        let before = worth_of(la.size, sc, la.entry) + worth_of(lb.size, sc, lb.entry);
        let at = |e: i64| worth_of(size, sc, e);
        assert_eq!((next.legs.len(), one.size, leg_time(&one)), (1, size, leg_time(&la).max(leg_time(&lb))));
        assert!(one.entry > 0 && one.entry <= lim);
        if dir == LONG {
            assert!(at(one.entry) >= before && at(one.entry - 1) < before, "a long: the least price, {la:?} {lb:?}");
        } else {
            assert!(at(one.entry) <= before && at(one.entry + 1) > before, "a short: the greatest price, {la:?} {lb:?}");
        }
        if let (Ok(two), Ok(with)) = (base.s.booked(&la).and_then(|s| s.booked(&lb)), base.s.booked(&one)) {
            let lower = (two.basis - with.basis) as i128;
            assert!(lower >= 0 && lower <= (size / sc) as i128 + 1, "the reserve's number of the one against the two: {lower}");
            assert_eq!((two.rows[0].net, two.rows[0].gross), (with.rows[0].net, with.rows[0].gross));
            most = most.max(lower);
        }
        let p = 1 + x.below(lim);
        let gain = |l: &XLeg| if dir == LONG { worth_of(l.size, sc, p) - worth_of(l.size, sc, l.entry) } else { worth_of(l.size, sc, l.entry) - worth_of(l.size, sc, p) };
        let more = gain(&one) - gain(&la) - gain(&lb);
        assert!(more <= if dir == LONG { 1 } else { 0 }, "the one leg gains {more} more than the two at {p}");
        best = best.max(more);
    }
    println!("merged: {made} of 4000; the most a merge gave its user at a later price: {best} sompi; the most the reserve's number moved: {most} sompi");
    assert!(made > 2_000, "{made}");
}

/// Held (engine). In a position of six legs every pair that is one market's and one way's is made one where the
/// first was, the count five; the merged leg written where the second was is refused (the chain); legs of units
/// that are not whole are made one; two option legs that are the same in everything are not made one.
#[test]
fn t21_held_legs_are_made_one_at_any_place_of_six_and_no_option_leg_is() {
    let w = world();
    let base = seeded(&w);
    let sc = w.markets[0].p.scale;
    let at = |l: XLeg, t0: i64| leg_entered(&l, t0);
    let script = w.script("KpfBackedNet");
    let fw = [fund(xk(&w.w), 36)];
    let legs = [
        at(fleg(&w, 0, 10, LONG, P10), 6_000),
        at(fleg(&w, 1, 5, SHORT, P10), 6_010),
        at(XLeg { size: 3 * sc + 7, ..fleg(&w, 0, 1, LONG, P10 / 10 * 13 + 1) }, 6_050),
        at(fleg(&w, 0, 7, SHORT, P10), 6_020),
        at(XLeg { size: sc / 3, ..fleg(&w, 0, 1, SHORT, P10 / 10 * 11 + 1) }, 5_900),
        at(XLeg { size: sc / 2 + 1, ..fleg(&w, 0, 1, LONG, P10 / 10 * 9 + 5) }, 6_060),
    ];
    let a6 = cov(&w, &base, &legs, 80 * KAS1);
    for (i, k) in [(0usize, 2usize), (0, 5), (2, 5), (3, 4)] {
        let (b, next) = position_net(&w.lib, &a6, &script, i, k, w.payer(&w.w, &fw)).unwrap();
        signed(&format!("the legs {i} and {k} of six made one"), &b, &w.keys);
        assert_eq!((next.legs.len(), next.a_counter_margin, next.legs[i].size, next.a_margin), (5, 5, legs[i].size + legs[k].size, 80 * KAS1));
        let others: Vec<XLeg> = (0..6).filter(|n| *n != i && *n != k).map(|n| legs[n]).collect();
        let kept: Vec<XLeg> = (0..5).filter(|n| *n != i).map(|n| next.legs[n]).collect();
        assert_eq!(others, kept, "the other legs, in their order");
        let mut t = b.clone();
        t.tx.outputs[0].value -= 1;
        assert!(!accepted(&t, &w.keys));
    }
    for (i, k) in [(0usize, 1usize), (0, 3), (1, 3), (2, 4), (4, 5)] {
        assert!(position_net(&w.lib, &a6, &script, i, k, w.payer(&w.w, &fw)).is_err(), "the legs {i} and {k}");
    }
    // The merged leg where the second was: the leg between them is given the merged entry, so that what the
    // script is told is right and the chain alone is wrong.
    let m02 = a6.s.merged(0, 2, a6.daa as i64).unwrap().legs[0];
    let mid = at(fleg(&w, 1, 5, SHORT, m02.entry), 6_010);
    let a3 = cov(&w, &base, &[legs[0], mid, legs[2]], 40 * KAS1);
    let right = a3.s.merged(0, 2, a3.daa as i64).unwrap();
    assert_eq!(right.legs, vec![m02, mid]);
    signed("made one, the first's place", &position_net_as(&w.lib, &a3, &script, 0, 2, &right, w.payer(&w.w, &fw)).unwrap(), &w.keys);
    let wrong = Position { legs: vec![mid, m02], ..right.clone() };
    let t = position_net_as(&w.lib, &a3, &script, 0, 2, &wrong, w.payer(&w.w, &fw));
    assert!(t.is_err() || !accepted(&t.unwrap(), &w.keys), "the merged leg where the second was");
    // Two calls held, the same in everything: the sum at their entry is what the rounding asks of futures legs.
    let o = opt(&w, 3, 10, P10 / 10 * 11);
    let a2 = cov(&w, &base, &[o, o], 40 * KAS1);
    assert!(a2.s.merged(0, 1, a2.daa as i64).is_err());
    let late = a2.s.t.late_daa;
    let one = Position { legs: vec![XLeg { size: 2 * o.size, ..o }], a_counter_margin: 1, cooldown: a2.daa as i64 + late, ..a2.s.clone() };
    let t = position_net_as(&w.lib, &a2, &script, 0, 1, &one, w.payer(&w.w, &fw));
    assert!(t.is_err() || !accepted(&t.unwrap(), &w.keys), "two option legs made one");
    // (The same with two futures legs is taken: the refusal above is of the way.)
    let f = at(fleg(&w, 0, 10, LONG, P10), 6_000);
    let a2 = cov(&w, &base, &[f, f], 40 * KAS1);
    let one = Position { legs: vec![XLeg { size: 2 * f.size, ..f }], a_counter_margin: 1, cooldown: a2.daa as i64 + late, ..a2.s.clone() };
    signed("two futures legs that are the same", &position_net_as(&w.lib, &a2, &script, 0, 1, &one, w.payer(&w.w, &fw)).unwrap(), &w.keys);
}

// ---------------------------------------------------------------- KpfBackedExpireLeg after the third round

/// A reserve with a dated row of calls of the day 6,400 for each leg (`way` 3 held, 4 written; its strike), the legs
/// entered, the day's leaf written at 15; it holds `held`, called at `called` or not. (As review T20's.)
fn spread(w: &World, base: &OLive<Reserve>, legs: &[(i64, i64)], held: i64, called: i64) -> (Reserve, Ledger, Vec<XLeg>) {
    let h = w.head();
    let (mut s, mut b) = (base.s, Ledger::opened());
    for (i, (_, strike)) in legs.iter().enumerate() {
        let key = Key { market: h.key.market, day: DAY, of: OF_CALLS, strike: *strike };
        (s, b) = s.row_in(&b, key, h.scale, h.price_max, 0, if i == 0 { 1 } else { i + 2 }, if i == 0 { Some(2) } else { None }).unwrap();
    }
    let made: Vec<XLeg> = legs.iter().map(|(way, strike)| opt(w, *way, 10, *strike)).collect();
    for l in &made {
        (s, b) = Reserve { held: 100_000 * KAS1, cooldown: 0, ..s }.entered_d(&b, l, 6_000).unwrap();
    }
    let (s, b, _) = Reserve { held, cooldown: 0, called, ..s }.day_in(&b, h.key.market, DAY, Some(P10 / 10 * 15)).unwrap();
    (s, b, made)
}

/// What is left when the ended legs leave in `order` (the model), the position's output landed at `node daa` and ten
/// later after each: its coins, what it owes (below nothing: is owed), the IOUs, what the reserve holds
/// more and owes more. `None`: a leg of the order does not leave.
fn ends_m(s0: &Reserve, b0: &Ledger, legs: &[XLeg], pos: &Position, daa: i64, order: &[usize]) -> Option<(i64, i64, i64, i64, i64)> {
    let (mut s, mut b, mut a, mut noted, mut landed) = (*s0, b0.clone(), pos.clone(), 0i64, daa);
    for i in order {
        let k = a.legs.iter().position(|l| *l == legs[*i])?;
        let (s2, b2, a2, _, c) = s.day_end(&b, &a, k, a.a_margin, landed).ok()?;
        noted += c.map(|c| c.amount1).unwrap_or(0);
        (s, b, a, landed) = (s2, b2, a2, landed + 10);
    }
    Some((a.a_margin, a.b_margin, noted, s.held - s0.held, s.owed - s0.owed))
}

const ORDERS: [[usize; 3]; 6] = [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]];

/// Held (the model; 2 sets of three legs, 5 reserves, 4 positions, 3 debts, called and not: 240 cases of six orders).
/// Of a reserve that is not called, a position whose output landed a max delay after the day: three ended legs leave
/// in every order and leave the same: the coins, what is owed either way, the note, the reserve. Under a call the
/// same. And the sum is kept: what the position has and is owed after is what it had and what the legs made.
#[test]
fn t21_held_three_ended_legs_leave_the_same_in_every_order_called_or_not() {
    let w = world();
    let base = seeded(&w);
    let p = |x: i64| P10 / 10 * x;
    let late = w.terms().late_daa;
    let mut cases = 0;
    for set in [[(3, p(11)), (4, p(9)), (3, p(13))], [(3, p(16)), (4, p(17)), (3, p(11))]] {
        for called in [0, DAY + 50] {
            for held in [0, 10, 20, 40, 100] {
                let (s5, b5, legs) = spread(&w, &base, &set, held * KAS1, called);
                for coins in [1, 5, 26, 60] {
                    for debt in [0, 10 * KAS1, -7 * KAS1] {
                        // (A position that is owed is one the reserve counts as owing.)
                        let s = Reserve { owed: s5.owed + (-debt).max(0), ..s5 };
                        let pos = Position { b_margin: debt, ..cov(&w, &live(&base, s), &legs, coins * KAS1).s };
                        let all: Vec<_> = ORDERS.iter().map(|o| ends_m(&s, &b5, &legs, &pos, DAY + late, o)).collect();
                        assert!(all[0].is_some(), "the legs {set:?}, called {called}, the reserve {held}, coins {coins}, debt {debt}: no leg leaves");
                        for (o, x) in ORDERS.iter().zip(&all) {
                            assert_eq!(*x, all[0], "the legs {set:?}, called {called}, the reserve {held}, coins {coins}, debt {debt}: the order {o:?}");
                        }
                        cases += 1;
                    }
                }
            }
        }
    }
    println!("{cases} cases of six orders");
}

/// Z4, open, low (the model; `KpfBackedExpireLeg` reads the same number, the DAA score of the position's input). The
/// third round's rule counts "a lateness old" from where the position's output landed, not from the present. An
/// position that holds two calls that gained, of a reserve that does not hold the gain and is not called, and whose
/// output landed before the day (every position that held its options to their day) or within a max delay after it,
/// is refused for good, however long it waits: the other leg is counted as one that may lose, or as fresh. What
/// lets it out is its user writing the position again a max delay after the day by a script that has nothing to do
/// with the day (read, not run: an offer and its `off`, or an addition), which neither 17.8j nor the refusal says.
/// Landed a max delay after the day, the first leaves and is held in the position, and the last writes the note.
#[test]
fn t21_z4_the_wait_of_two_legs_that_gained_is_counted_from_where_the_position_landed() {
    let w = world();
    let base = seeded(&w);
    let (p11, p13) = (P10 / 10 * 11, P10 / 10 * 13);
    let (s5, b5, legs) = spread(&w, &base, &[(3, p11), (3, p13)], 10 * KAS1, 0);
    let pos = cov(&w, &live(&base, s5), &legs, 26 * KAS1).s;
    let late = pos.t.late_daa;
    assert!(late > 0);
    for landed in [6_100, DAY - 1, DAY, DAY + late - 1] {
        for k in [0, 1] {
            assert!(s5.day_end(&b5, &pos, k, 26 * KAS1, landed).is_err(), "Z4 is open: landed at {landed}, the leg {k} does not leave, at whatever time it is tried");
        }
    }
    let one = Some((36 * KAS1, 0, 40 * KAS1, -10 * KAS1, 40 * KAS1));
    assert_eq!(ends_m(&s5, &b5, &legs, &pos, DAY + late, &[0, 1]), one);
    assert_eq!(ends_m(&s5, &b5, &legs, &pos, DAY + late, &[1, 0]), one);
    let (_, _, held_in, d, c) = s5.day_end(&b5, &pos, 0, 26 * KAS1, DAY + late).unwrap();
    assert_eq!((d, held_in.b_margin, c.is_none()), (10 * KAS1, -25 * KAS1, true), "what the reserve did not pay is held in the position");
}

// ---------------------------------------------------------------- what a payload publishes

/// Held (20,000 payloads). The states of a position of three legs, a reserve and a bid, published, read back as they
/// were; with one to three bytes changed, or cut short, a payload is read without a panic, and so is every state it
/// gives: its hash, its least value, its kind, its bytes again.
#[test]
fn t21_held_a_payload_of_any_bytes_is_read_without_a_panic() {
    let w = world();
    let base = seeded(&w);
    let l1 = leg_entered(&fleg(&w, 0, 10, LONG, P10), 6_000);
    let pos = cov(&w, &base, &[l1, opt(&w, 3, 10, P10 / 10 * 11), leg_entered(&fleg(&w, 1, 5, SHORT, P10), 6_010)], 20 * KAS1).s;
    let bid = Bid { sid: base.s.sid, key: xk(&w.f), tpl: Bid::template(&pos.terms(), &l1), direction: LONG, price: P10 / 10 * 12, left: 12 * l1.scale, cmax: 3 * KAS1, floor: KAS1, fmax: 0, upto: 0 };
    let objs = vec![PosObj::Position(pos), PosObj::Reserve(base.s), PosObj::Bid(bid)];
    let good = kpf_protocol::posobj::publish(&objs);
    let back = kpf_protocol::posobj::published(&good);
    assert_eq!(back.iter().map(|o| o.hash()).collect::<Vec<_>>(), objs.iter().map(|o| o.hash()).collect::<Vec<_>>());
    let mut x = Xs(0x21_5eed_0002);
    let mut read = 0usize;
    for n in 0..20_000 {
        let mut p = good.clone();
        for _ in 0..1 + n % 3 {
            let at = x.below(p.len() as i64) as usize;
            p[at] = if n % 5 == 0 { 0xff } else { x.next() as u8 };
        }
        if n % 7 == 0 {
            p.truncate(x.below(p.len() as i64) as usize);
        }
        let r = std::panic::catch_unwind(move || {
            let v = kpf_protocol::posobj::published(&p);
            for o in &v {
                let _ = (o.hash(), o.least_value(), o.kind(), o.encode(), format!("{o:?}"));
            }
            v.len()
        });
        assert!(r.is_ok(), "the payload {n} is not read");
        read += r.unwrap();
    }
    assert!(read > 20_000, "{read}");
}

// ---------------------------------------------------------------- Docs 15.19: a leg's fee for being held

/// Engine. Two legs with a fee made one: the merged leg says the fee a unit a day and the time back the model's
/// rule gives, and `KpfBackedNet` takes it; a unit's fee one more or one less, or a time back a tick more or less,
/// it refuses. A leg with a fee and one without are made one; two without say nothing, as before.
#[test]
fn docs_15_19_two_legs_with_a_fee_are_made_one_by_the_rule_and_no_other() {
    use kpf_protocol::backed::{fee_at, fee_back, fee_day, fee_unit, leg_more};
    let w = world();
    let base = seeded(&w);
    let script = w.script("KpfBackedNet");
    let fw = [fund(xk(&w.w), 61)];
    let with = |l: XLeg, t: i64, back: i64, unit: i64| XLeg { committee: leg_more(t, back, unit, 0), ..l };
    // Ten units charged 0.25 KAS a day each from 5,000, and seven charged 0.1 KAS a day each from a day and
    // 1,000 before 6,050.
    let la = with(fleg(&w, 0, 10, LONG, P10), 5_000, 0, P10 / 40);
    let lb = with(fleg(&w, 0, 7, LONG, P10 / 10 * 11), 6_050, 865_000, P10 / 100);
    let pos = cov(&w, &base, &[la, lb], 40 * KAS1);
    let (b, next) = position_net(&w.lib, &pos, &script, 0, 1, w.payer(&w.w, &fw)).unwrap();
    signed("two legs with a fee made one", &b, &w.keys);
    let one = next.legs[0];
    // (3.2 KAS a day over 17 units: 18,823,530 a unit a day, the least that charges no less. Counted from the later
    // of the two times, 5,000, less the earlier leg's part, 0.7 of 3.2, of the 1,000 ticks between, rounded up.)
    assert_eq!((fee_day(&la), fee_day(&lb), fee_unit(&one), fee_day(&one)), (Some(250_000_000), Some(70_000_000), 18_823_530, Some(320_000_010)));
    assert_eq!((kpf_protocol::backed::leg_time(&one), fee_back(&one)), (6_050, 6_050 - (5_000 - 864 * 219)));
    for t in [6_100, 100_000, 5_000_000, 900_000_000] {
        let (two, got) = (fee_at(&la, t).unwrap() + fee_at(&lb, t).unwrap(), fee_at(&one, t).unwrap());
        assert!(got >= two - 1 && got <= two + 2 * 320_000 + 2 + 10 * ((t - 5_000 + 864 * 219) / 864).min(1_000_000) / 1_000, "at {t}: {got} against {two}");
    }
    for (what, back, unit) in [("a unit's fee one more", 0, 1), ("a unit's fee one less", 0, -1), ("a tick more back", 864, 0), ("a tick less back", -864, 0), ("no fee said", -fee_back(&one), -fee_unit(&one))] {
        let mut wrong = next.clone();
        wrong.legs[0] = with(one, 6_050, fee_back(&one) + back, fee_unit(&one) + unit);
        let t = position_net_as(&w.lib, &pos, &script, 0, 1, &wrong, w.payer(&w.w, &fw));
        assert!(t.is_err() || !accepted(&t.unwrap(), &w.keys), "{what}");
    }
    // One with a fee and one without: the units of both are charged what the one was.
    let plain = with(fleg(&w, 0, 3, LONG, P10), 6_020, 0, 0);
    let pos = cov(&w, &base, &[plain, lb], 40 * KAS1);
    let (b, next) = position_net(&w.lib, &pos, &script, 0, 1, w.payer(&w.w, &fw)).unwrap();
    signed("a leg with a fee and one without made one", &b, &w.keys);
    // (Counted from the leg that owes' own time, to the tick: the ticks between rounded up, 758 DAA earlier.)
    assert_eq!((fee_day(&next.legs[0]), fee_unit(&next.legs[0]), fee_back(&next.legs[0])), (Some(70_000_000), 7_000_000, 865_758));
    // Two without: nothing said, and a fee said for them is refused.
    let pos = cov(&w, &base, &[plain, with(fleg(&w, 0, 4, LONG, P10), 6_000, 0, 0)], 40 * KAS1);
    let (b, next) = position_net(&w.lib, &pos, &script, 0, 1, w.payer(&w.w, &fw)).unwrap();
    signed("two legs with no fee made one", &b, &w.keys);
    assert_eq!(next.legs[0].committee, leg_more(6_020, 0, 0, 0));
    let mut wrong = next.clone();
    wrong.legs[0] = with(next.legs[0], 6_020, 0, 1);
    let t = position_net_as(&w.lib, &pos, &script, 0, 1, &wrong, w.payer(&w.w, &fw));
    assert!(t.is_err() || !accepted(&t.unwrap(), &w.keys), "a fee said for two legs that had none");
}

/// Engine. A bid says the most a fee a unit a day it takes and the time its fills count a leg's fee to. A position
/// whose leg owes is handed to it whole and in part: its user is paid its coins and what the leg gained less the
/// fee to that time, by `KpfBidHit` and `KpfBidHitPart`; a transaction that takes a sompi more of the bid is refused; the builder fills
/// no bid whose most is below the leg's (the script's line for that is run by no test: no builder writes it).
#[test]
fn docs_15_19_a_bid_pays_less_by_the_fee_to_its_time_and_takes_no_leg_above_its_most() {
    use kpf_protocol::backed::{fee_at, leg_more};
    let w = world();
    let base = seeded(&w);
    // Ten units long from 10, charged 0.25 KAS a day each from 6,000.
    let l1 = XLeg { committee: leg_more(6_000, 0, P10 / 40, 0), ..fleg(&w, 0, 10, LONG, P10) };
    let reserve = live(&base, base.s.booked(&l1).unwrap());
    let a1 = cov(&w, &reserve, &[l1], 20 * KAS1);
    let upto = 6_000 + 3 * 864_000;
    let bid = Bid { sid: reserve.s.sid, key: xk(&w.f), tpl: Bid::template(&a1.s.terms(), &l1), direction: LONG, price: P10 / 10 * 12, left: 12 * l1.scale, cmax: 3 * KAS1, floor: KAS1, fmax: P10 / 40, upto };
    let live_bid = opened(&w, &reserve, &bid, 100 * KAS1, 62);
    let fw = [fund(xk(&w.w), 63)];
    let mut only_w = KeySet::new();
    only_w.add_keypair(w.w);
    // Whole: 20 KAS of coins, 20 gained at 12, less three days of 2.5 KAS.
    assert_eq!(fee_at(&l1, upto), Some(75 * KAS1 / 10));
    let (b, mine, after, pay) = bid_hit(&w.lib, &a1, &live_bid, &w.script("KpfBidHit"), w.payer(&w.w, &fw)).unwrap();
    signed("a position whose leg owes, handed to a bid", &b, &only_w);
    assert_eq!((pay, mine.legs[0], after), (40 * KAS1 - 75 * KAS1 / 10, l1, Bid { left: 2 * l1.scale, ..bid }));
    // (The bid keeps all but that: a sompi more out of it, as a fee counted a sompi lower would pay, is refused.)
    let mut t = b.clone();
    t.tx.outputs[2].value -= 1;
    assert!(!accepted(&t, &only_w), "a fill that takes a sompi more of the bid than its price less the fee");
    // In part: four units of ten, their coins and their gain, less their part of the fee.
    let (b, part, rest, after, pay) = bid_hit_part(&w.lib, &a1, &live_bid, &w.script("KpfBidHitPart"), 4 * l1.scale, w.payer(&w.w, &fw)).unwrap();
    signed("a part of a position whose leg owes, handed to a bid", &b, &only_w);
    assert_eq!((pay, after.left), (8 * KAS1 + 8 * KAS1 - 3 * KAS1, 8 * l1.scale));
    assert_eq!((fee_at(&part.legs[0], upto), fee_at(&rest.legs[0], upto)), (Some(3 * KAS1), Some(45 * KAS1 / 10)), "the part and the rest owe what the whole owed");
    // A bid that takes a lower fee a unit a day: no fill by the builder, and none at the engine.
    let low = Bid { fmax: P10 / 40 - 1, ..bid };
    let live_low = opened(&w, &reserve, &low, 100 * KAS1, 64);
    assert!(bid_hit(&w.lib, &a1, &live_low, &w.script("KpfBidHit"), w.payer(&w.w, &fw)).is_err() && bid_hit_part(&w.lib, &a1, &live_low, &w.script("KpfBidHitPart"), 4 * l1.scale, w.payer(&w.w, &fw)).is_err());
    // A bid of a fee below nothing, or of a time that is none, is not opened.
    for (what, other) in [("a most below nothing", Bid { fmax: -1, ..bid }), ("a time below nothing", Bid { upto: -1, ..bid })] {
        assert!(!other.opens(), "{what}");
    }
}

/// A position of ten units long from 10, holding 20 KAS, offered by its user (`w.w`) at `ask`; a bid of `bidder`
/// at 12 a unit for twelve units, holding 100 KAS: it pays 40 KAS for this position. The position and the note as
/// the offer's transaction wrote them, the bid, and the time from which a meeting is taken.
fn crossing(w: &World, ask: i64, bidder: [u8; 32]) -> (OLive<Position>, OLive<kpf_protocol::backed::Offer>, OLive<Bid>, u64) {
    crossing_of(w, ask, bidder, 12)
}

/// As `crossing`, the bid for `units` units.
fn crossing_of(w: &World, ask: i64, bidder: [u8; 32], units: i64) -> (OLive<Position>, OLive<kpf_protocol::backed::Offer>, OLive<Bid>, u64) {
    let base = seeded(w);
    let l1 = fleg(w, 0, 10, LONG, P10);
    let reserve = live(&base, base.s.booked(&l1).unwrap());
    let a1 = cov(w, &reserve, &[l1], 20 * KAS1);
    let fw = [fund(xk(&w.w), 30)];
    let (b, offered, offer) = offer_place(&w.lib, &a1, &w.script("KpfOfferPlace"), ask, w.payer(&w.w, &fw)).unwrap();
    let sg = signed("a position offered", &b, &w.keys);
    let landed = a1.daa + 10;
    let (pos, note) = (nth(&sg, 0, offered.clone(), landed), nth(&sg, 2, offer, landed));
    let bid = Bid { sid: reserve.s.sid, key: bidder, tpl: Bid::template(&a1.s.terms(), &l1), direction: LONG, price: P10 / 10 * 12, left: units * l1.scale, cmax: 3 * KAS1, floor: KAS1, fmax: 0, upto: 0 };
    (pos, note, opened(w, &reserve, &bid, 100 * KAS1, 36), offered.cooldown as u64)
}

fn only(k: &Keypair) -> KeySet {
    let mut s = KeySet::new();
    s.add_keypair(*k);
    s
}

/// Docs 15.24. An offer and a bid that cross are met by anyone: `KpfBidMatch.match`, which nobody signs but whoever
/// pays for the transaction. The position's user is paid what it asked and what its note held; the bid is written
/// again less what the user asked and a fee, the terms' least fee of a keeper, which is what the transaction
/// leaves whoever sent it; the position is the bidder's. A sompi less to the user, a sompi less left in the bid,
/// the position to another key, an ask or a fee that is not the rule's, a note of another position, an offer that
/// asks more than the bid pays: each refused.
#[test]
fn docs_15_24_an_offer_and_a_bid_that_cross_are_met_by_anyone() {
    let w = world();
    let (ask, keeper) = (35 * KAS1, w.terms().keeper_fee_min);
    assert!(keeper > 0 && keeper <= NOTE_MIN, "the terms of these tests have a keeper's fee a note's least or less: {keeper}");
    let (pos, note, bid, at) = crossing(&w, ask, xk(&w.f));
    let script = w.script("KpfBidMatch");
    // Whoever sends: the key `c`, which is neither the user's nor the bidder's, with a coin that landed late enough.
    let coins = [KeyUtxo { daa: at, ..fund(xk(&w.c), 41) }];
    let (b, met) = bid_match(&w.lib, &pos, &bid, &note, &script, false, w.payer(&w.c, &coins)).unwrap();
    assert_eq!((met.pay, met.ask, met.fee, met.paid(), met.less()), (40 * KAS1, ask, keeper, ask, ask + keeper));
    let sg = signed("an offer and a bid met, signed by whoever sends and by nobody else", &b, &only(&w.c));
    println!("a meeting: {} bytes, fee {} sompi, {} inputs and {} outputs", sg.mass.size, sg.fee, sg.tx.inputs.len(), sg.tx.outputs.len());
    let out = |k: usize| (sg.tx.outputs[k].value, sg.tx.outputs[k].script_public_key.clone());
    assert_eq!(out(0), (20 * KAS1 as u64, hash_spk(&w.lib, &met.next.hash())), "the position, the bidder's");
    assert_eq!((met.next.a_key, met.after.left), (xk(&w.f), 2 * w.markets[0].p.scale));
    assert_eq!(out(2), ((100 * KAS1 - ask - keeper) as u64, hash_spk(&w.lib, &met.after.hash())), "the bid again, less the ask and the fee");
    let last = sg.tx.outputs.len() - 1;
    assert_eq!(out(last), ((ask as u64) + note.value, kpf_protocol::tx::p2pk_spk(&xk(&w.w))), "the user: what it asked and what its note held");
    // What whoever sent has: its coin, the fee, less the network's fee and what the copy keeps.
    let change: u64 = sg.tx.outputs.iter().filter(|o| o.script_public_key == kpf_protocol::tx::p2pk_spk(&xk(&w.c))).map(|o| o.value).sum();
    assert_eq!(change as i64, coins[0].amount as i64 + keeper - sg.fee as i64 - 200_000, "the sender has the keeper's fee and no more");

    // Each of the transaction's lines, a sompi off.
    for (what, k, dv) in [("the user paid a sompi less", last, -1i64), ("the bid left a sompi less", 2, -1)] {
        let mut t = b.clone();
        t.tx.outputs[k].value = (t.tx.outputs[k].value as i64 + dv) as u64;
        assert!(!accepted(&t, &only(&w.c)), "{what}");
    }
    let mut t = b.clone();
    t.tx.outputs[0].script_public_key = hash_spk(&w.lib, &Position { a_key: xk(&w.c), ..met.next.clone() }.hash());
    assert!(!accepted(&t, &only(&w.c)), "the position to the sender's key");
    // An outcome that is not the rule's, written by the builder that takes one.
    for (what, m2) in [
        ("a fee a sompi more", kpf_protocol::backed::Met { fee: keeper + 1, ..met.clone() }),
        ("an ask a sompi more than the note's", kpf_protocol::backed::Met { ask: ask + 1, ..met.clone() }),
        ("an ask a sompi less than the note's", kpf_protocol::backed::Met { ask: ask - 1, ..met.clone() }),
        ("the bid left with a unit more", kpf_protocol::backed::Met { after: Bid { left: met.after.left + w.markets[0].p.scale, ..met.after }, ..met.clone() }),
    ] {
        let t = bid_match_as(&w.lib, &pos, &bid, &note, &m2, &script, w.payer(&w.c, &coins)).unwrap();
        assert!(!accepted(&t, &only(&w.c)), "{what}");
    }
    // `bid hit` asks the user's signature: whoever sends cannot say it is the user's own.
    let own = kpf_protocol::backed::Met { own: true, ..met.clone() };
    let t = bid_match_as(&w.lib, &pos, &bid, &note, &own, &w.script("KpfBidHitOffered"), w.payer(&w.c, &coins)).unwrap();
    assert!(!accepted(&t, &only(&w.c)), "the user's own meeting without the user's signature");

    // An offer that asks more than the bid pays is met by nothing.
    let (pos2, note2, bid2, at2) = crossing(&w, 40 * KAS1 + 1, xk(&w.f));
    let coins2 = [KeyUtxo { daa: at2, ..fund(xk(&w.c), 42) }];
    assert!(bid_match(&w.lib, &pos2, &bid2, &note2, &script, false, w.payer(&w.c, &coins2)).is_err(), "the rule's builder writes none");
    let forced = kpf_protocol::backed::Met { ask: 40 * KAS1 + 1, fee: 0, ..met.clone() };
    let t = bid_match_as(&w.lib, &pos2, &bid2, &note2, &forced, &script, w.payer(&w.c, &coins2)).unwrap();
    assert!(!accepted(&t, &only(&w.c)), "an ask above what the bid pays");
    // At exactly what the bid pays the two meet, and nobody has a fee.
    let (pos3, note3, bid3, at3) = crossing(&w, 40 * KAS1, xk(&w.f));
    let coins3 = [KeyUtxo { daa: at3, ..fund(xk(&w.c), 43) }];
    let (b3, met3) = bid_match(&w.lib, &pos3, &bid3, &note3, &script, false, w.payer(&w.c, &coins3)).unwrap();
    assert_eq!(met3.fee, 0);
    signed("an ask at exactly what the bid pays", &b3, &only(&w.c));

    // The note of another position (the same but for its coins) with this one.
    let other = Position { a_margin: 21 * KAS1, ..pos.s.clone() };
    let pos_o = OLive { s: other.clone(), value: 21 * KAS1 as u64, ..pos.clone() };
    assert!(bid_match(&w.lib, &pos_o, &bid, &note, &script, false, w.payer(&w.c, &coins)).is_err());
    let (next_o, after_o, pay_o) = other.filled(&bid.s, bid.value as i64, pos.daa as i64).unwrap();
    let m_o = kpf_protocol::backed::Met { next: next_o, after: after_o, pay: pay_o, ask, fee: keeper, own: false };
    let t = bid_match_as(&w.lib, &pos_o, &bid, &note, &m_o, &script, w.payer(&w.c, &coins)).unwrap();
    assert!(!accepted(&t, &only(&w.c)), "a note of another position's state");

    // Before the position's time nothing is done on it at will: a coin that landed a block early.
    let early = [KeyUtxo { daa: at - 1, ..fund(xk(&w.c), 44) }];
    assert!(bid_match(&w.lib, &pos, &bid, &note, &script, false, w.payer(&w.c, &early)).is_err(), "no input landed at or after the position's time");
}

/// Docs 15.24. A bid and an offer of one key are met, and whoever sends has no fee for it; and the user's own
/// meeting (`bid hit`, which it signs) pays it what the bid pays, where a sender's pays it what it asked.
#[test]
fn docs_15_24_a_user_met_with_itself_pays_no_fee_and_its_own_meeting_pays_it_what_the_bid_pays() {
    let w = world();
    let script = w.script("KpfBidMatch");
    let hit_script = w.script("KpfBidHitOffered");
    let ask = 35 * KAS1;
    // One key behind both.
    let (pos, note, bid, at) = crossing(&w, ask, xk(&w.w));
    let coins = [KeyUtxo { daa: at, ..fund(xk(&w.c), 41) }];
    let (b, met) = bid_match(&w.lib, &pos, &bid, &note, &script, false, w.payer(&w.c, &coins)).unwrap();
    assert_eq!((met.fee, met.less()), (0, ask));
    let sg = signed("a user met with itself", &b, &only(&w.c));
    assert_eq!(sg.tx.outputs[2].value, (100 * KAS1 - ask) as u64);
    let fee1 = kpf_protocol::backed::Met { fee: 1, ..met.clone() };
    let t = bid_match_as(&w.lib, &pos, &bid, &note, &fee1, &script, w.payer(&w.c, &coins)).unwrap();
    assert!(!accepted(&t, &only(&w.c)), "a sompi of a fee for meeting a user with itself");

    // The user's own meeting.
    let (pos, note, bid, at) = crossing(&w, ask, xk(&w.f));
    let mine = [KeyUtxo { daa: at, ..fund(xk(&w.w), 45) }];
    let (b, met) = bid_match(&w.lib, &pos, &bid, &note, &hit_script, true, w.payer(&w.w, &mine)).unwrap();
    assert_eq!((met.fee, met.paid(), met.less()), (0, 40 * KAS1, 40 * KAS1));
    let sg = signed("the user's own meeting, signed by the user", &b, &only(&w.w));
    let last = sg.tx.outputs.len() - 1;
    assert_eq!((sg.tx.outputs[last].value, sg.tx.outputs[2].value), (40 * KAS1 as u64 + note.value, 60 * KAS1 as u64));
    let mut t = b.clone();
    t.tx.outputs[last].value -= 1;
    assert!(!accepted(&t, &only(&w.w)), "the user's own meeting paying it a sompi less than the bid pays");
}

/// Docs 15.24: the script, and that the scripts beside it take none of its transactions. A taking and a fill
/// count two inputs under the position's id and a meeting three.
#[test]
fn docs_15_24_the_script_of_a_meeting() {
    let k = kpf_protocol::thin_artifacts::kit();
    assert_eq!(k.script("KpfBidMatch").unwrap().len(), 2_027);
    assert_eq!(k.script("KpfBidHitOffered").unwrap().len(), 2_093);
    assert!(kpf_protocol::thin_artifacts::SCRIPTS.contains(&"KpfBidMatch") && kpf_protocol::thin_artifacts::SCRIPTS.contains(&"KpfBidHitOffered"));
    let w = world();
    let (pos, note, bid, at) = crossing(&w, 35 * KAS1, xk(&w.f));
    // The position filled by its user's own hand while its note stands: a fill of two inputs, the note left.
    let fw = [KeyUtxo { daa: at, ..fund(xk(&w.w), 46) }];
    let (b, _, _, pay) = bid_hit(&w.lib, &pos, &bid, &w.script("KpfBidHit"), w.payer(&w.w, &fw)).unwrap();
    signed("a fill beside a standing note", &b, &only(&w.w));
    assert_eq!(pay, 40 * KAS1);
    let _ = note;
}

/// Docs 15.24, a part. A bid that still takes six units meets an offered position of ten: `KpfBidMatchPart.match`,
/// which nobody signs and whose units are the bid's own (whoever sends chooses none). Six units go to the bidder
/// with six tenths of the coins; four stay the user's, offered for the rest of the price by a note that is
/// written; the user is paid six tenths of what it asked, rounded up; the bid is less by that and by a meeting's
/// fee, and takes no more. Each line a sompi off is refused.
#[test]
fn docs_15_24_a_bid_that_takes_fewer_units_is_met_by_a_part_of_the_position() {
    let w = world();
    let (ask, keeper, scale) = (35 * KAS1, w.terms().keeper_fee_min, w.markets[0].p.scale);
    let (pos, note, bid, at) = crossing_of(&w, ask, xk(&w.f), 6);
    let script = w.script("KpfBidMatchPart");
    let coins = [KeyUtxo { daa: at, ..fund(xk(&w.c), 41) }];
    // (The script of the whole refuses it, and so does its builder: the bid takes fewer units than the position has.)
    assert!(bid_match(&w.lib, &pos, &bid, &note, &w.script("KpfBidMatch"), false, w.payer(&w.c, &coins)).is_err());
    let (b, met) = bid_match_part(&w.lib, &pos, &bid, &note, &script, w.payer(&w.c, &coins)).unwrap();
    let fee = keeper;
    assert_eq!((met.pay, met.ask, met.fee), (24 * KAS1, 21 * KAS1, fee), "the bid pays 12 of coins and 12 of the six units' gain; six tenths of 35 asked; a meeting's fee");
    assert_eq!((met.part.legs[0].size, met.part.a_margin, met.part.a_key), (6 * scale, 12 * KAS1, xk(&w.f)));
    assert_eq!((met.rest.legs[0].size, met.rest.a_margin, met.rest.a_key), (4 * scale, 8 * KAS1, xk(&w.w)));
    assert_eq!((met.after.left, met.note.price, met.note.position), (0, 14 * KAS1, met.rest.hash()));
    let sg = signed("a part of an offer met with a bid, signed by whoever sends and by nobody else", &b, &only(&w.c));
    println!("a meeting of a part: {} bytes, fee {} sompi, {} inputs and {} outputs", sg.mass.size, sg.fee, sg.tx.inputs.len(), sg.tx.outputs.len());
    let out = |k: usize| (sg.tx.outputs[k].value, sg.tx.outputs[k].script_public_key.clone());
    assert_eq!(out(0), (12 * KAS1 as u64, hash_spk(&w.lib, &met.part.hash())), "the part, the bidder's");
    assert_eq!(out(2), (8 * KAS1 as u64, hash_spk(&w.lib, &met.rest.hash())), "the rest, its user's");
    assert_eq!(out(3), ((100 * KAS1 - 21 * KAS1 - fee) as u64, hash_spk(&w.lib, &met.after.hash())), "the bid, less the part's price and the fee");
    assert_eq!(out(4), (note.value, hash_spk(&w.lib, &met.note.hash())), "the IOU, holding what the note held");
    let last = sg.tx.outputs.len() - 1;
    assert_eq!(out(last), (21 * KAS1 as u64, kpf_protocol::tx::p2pk_spk(&xk(&w.w))), "the user: the part of what it asked");
    let change: u64 = sg.tx.outputs.iter().filter(|o| o.script_public_key == kpf_protocol::tx::p2pk_spk(&xk(&w.c))).map(|o| o.value).sum();
    assert_eq!(change as i64, coins[0].amount as i64 + fee - sg.fee as i64 - 200_000, "the sender has the keeper's fee and no more");

    for (what, k, dv) in [("the user paid a sompi less", last, -1i64), ("the bid left a sompi less", 3, -1), ("the part a sompi short", 0, -1), ("the rest a sompi short", 2, -1), ("the IOU a sompi short", 4, -1)] {
        let mut t = b.clone();
        t.tx.outputs[k].value = (t.tx.outputs[k].value as i64 + dv) as u64;
        assert!(!accepted(&t, &only(&w.c)), "{what}");
    }
    let mut t = b.clone();
    t.tx.outputs[2].script_public_key = hash_spk(&w.lib, &Position { a_key: xk(&w.c), ..met.rest.clone() }.hash());
    assert!(!accepted(&t, &only(&w.c)), "the rest to the sender's key");
    for (what, m2) in [
        ("a fee a sompi more", kpf_protocol::backed::MetPart { fee: fee + 1, ..met.clone() }),
        ("the user paid a sompi less by the rule's own builder", kpf_protocol::backed::MetPart { ask: met.ask - 1, fee: met.fee + 1, ..met.clone() }),
        ("the IOU at a price a sompi less", kpf_protocol::backed::MetPart { note: kpf_protocol::backed::Offer { price: met.note.price - 1, ..met.note }, ..met.clone() }),
        ("the bid left with a unit", kpf_protocol::backed::MetPart { after: Bid { left: scale, ..met.after }, ..met.clone() }),
        ("a unit more to the bidder", kpf_protocol::backed::MetPart { part: Position { legs: vec![kpf_protocol::cross::XLeg { size: 7 * scale, ..met.part.legs[0] }], ..met.part.clone() }, ..met.clone() }),
    ] {
        let t = bid_match_part_as(&w.lib, &pos, &bid, &note, &m2, &script, w.payer(&w.c, &coins)).unwrap();
        assert!(!accepted(&t, &only(&w.c)), "{what}");
    }
    // One key behind both: no fee.
    let (pos, note, bid, at) = crossing_of(&w, ask, xk(&w.w), 6);
    let coins = [KeyUtxo { daa: at, ..fund(xk(&w.c), 42) }];
    let (b, met) = bid_match_part(&w.lib, &pos, &bid, &note, &script, w.payer(&w.c, &coins)).unwrap();
    assert_eq!(met.fee, 0);
    signed("a part met with a bid of its user's own", &b, &only(&w.c));
    // A bid that takes as many units as the position has, or more, is no part's.
    let (pos, note, bid, at) = crossing_of(&w, ask, xk(&w.f), 10);
    let coins = [KeyUtxo { daa: at, ..fund(xk(&w.c), 43) }];
    assert!(bid_match_part(&w.lib, &pos, &bid, &note, &script, w.payer(&w.c, &coins)).is_err());
    assert!(bid_match(&w.lib, &pos, &bid, &note, &w.script("KpfBidMatch"), false, w.payer(&w.c, &coins)).is_ok(), "it is met whole");
    assert_eq!(kpf_protocol::thin_artifacts::kit().script("KpfBidMatchPart").unwrap().len(), 2_363);
}

