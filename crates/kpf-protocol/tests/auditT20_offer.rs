//! Review T20: an order as an object (`KpfOfferPlace`, docs 15.13), the fixes of T19's X9 and X10 (`KpfBackedExpireLeg`), and
//! what the command line reads of a position (step E). The reviewer's tests. A test of an open finding passes while
//! the defect stands (its messages begin "YN is open:"). The helpers are `auditT19_options_call_day.rs`'s. Every
//! transaction named "engine" is built, signed and run through `verify::verify`; what is of the model alone is
//! marked so.

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::posobj::PosObj;
use kpf_protocol::ledger::{Ledger, Key, OF_CALLS};
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::cross::{XLeg, XTerms};
use kpf_protocol::oracle_build::{OBuilt, OLive, OPlan, OSigned};
use kpf_protocol::reserve::{Rest, RowHead, Reserve, ReserveRow, NOTE_MIN, RESERVE_CARRIER};
use kpf_protocol::state::{sm8, LONG};
use kpf_protocol::thin::Position;
use kpf_protocol::thin_build::*;
use kpf_protocol::tx::{p2pk_spk, Arg, KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};
use silverscript_abi::ArtifactValue;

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
    keys: KeySet,
    markets: Vec<CMarket>,
    lib: [u8; 32],
    scripts: Vec<LibScript>,
}

impl World {
    fn script(&self, name: &str) -> LibScript {
        kpf_protocol::split::any(&self.scripts, name).unwrap_or_else(|| panic!("{name}"))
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

/// A reserve of no leg that holds 100 KAS, opened by `seed`, under the covenant id of the byte `id`.
fn reserve_of(w: &World, seed: &[u8; 32], id: u8, n: u8) -> OLive<Reserve> {
    let s = Reserve { t: w.terms(), rows: [ReserveRow::EMPTY; 4].into(), owner: xk(&w.c), held: 100 * KAS1, cooldown: 0, dispute_period: 600, bond_bps: 1_000, sid: [0x5d; 32], basis: 0, called: 0, owed: 0, claims: Default::default(), root: Reserve::root_opened(), dgross: 0 }.seeded(seed, &w.markets[0].committee_id);
    OLive { s, value: (s.held + RESERVE_CARRIER) as u64, id: Some(Hash::from_bytes([id; 32])), op: op(n), daa: 6_100 }
}
fn seeded(w: &World) -> OLive<Reserve> {
    reserve_of(w, &SEED, 0x73, 12)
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
    XLeg { market: m.id(), committee: m.committee_id, scale: m.p.scale, price_max: m.p.price_max, size: units * m.p.scale, dir, entry }
}
/// An option of `units` at `strike`, of the day 6,400, entered at 10 at the time 6,000 with a premium of half a KAS
/// a unit: `way` 3 a call held, 4 written.
fn opt(w: &World, way: i64, units: i64, strike: i64) -> XLeg {
    let m = &w.markets[0];
    XLeg { market: m.id(), committee: kpf_protocol::backed::leg_more(6_000, DAY, strike, KAS1 / 2), scale: m.p.scale, price_max: m.p.price_max, size: units * m.p.scale, dir: way, entry: P10 }
}
fn iv(v: i64) -> Arg {
    Arg::V(ArtifactValue::Int(v))
}
fn who(a: i64, b: i64, c: i64) -> Arg {
    Arg::V(ArtifactValue::Bytes([a, b, c].iter().flat_map(|x| sm8(*x)).collect()))
}
/// The arguments of the contract input `i` of a built transaction.
fn args_of(b: &mut OBuilt, i: usize) -> &mut Vec<Arg> {
    match &mut b.plans[i] {
        OPlan::Contract { args, .. } => args,
        OPlan::Key { .. } | OPlan::Raw { .. } => panic!("input {i} is a plain coin"),
    }
}

/// As `world`, with a library of `copies` copies of each script.
fn world_of(copies: usize) -> World {
    let (c, w, f) = (kp(2), kp(3), kp(9));
    let mut keys = KeySet::new();
    for k in [&c, &w, &f] {
        keys.add_keypair(*k);
    }
    let rid = Hash::from_bytes([0x52; 32]);
    let mut markets: Vec<CMarket> = (0..4u8).map(|i| CMarket::testnet(rid.as_bytes(), [0xc0 + i; 32])).collect();
    markets.sort_by_key(|m| Key::futures(m.id()).numbers());
    let funds = vec![KeyUtxo { amount: 10_000 * KAS1 as u64, ..fund(xk(&f), 200) }];
    let (g, lib) = lib_genesis(copies, 10 * copies as u64 * KAS1 as u64, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).unwrap();
    let gs = g.sign(&keys).expect("genesis");
    World { c, w, f, keys, markets, lib, scripts: lib_scripts(&gs.tx, 6_000) }
}

fn plain(key: &[u8; 32], value: i64) -> kaspa_consensus_core::tx::TransactionOutput {
    kaspa_consensus_core::tx::TransactionOutput { value: value as u64, script_public_key: p2pk_spk(key), covenant: None }
}

/// One transaction of two operations, each built alone as: inputs 0 an object, 1 its script, 2 a note, 3 a coin;
/// outputs 0 the object, 1 the script. `first` keeps its places (its object at the input 0); `take`, an
/// `offer_take`, has its position at the input 3, `KpfOfferTake` at 4, the note at 5; the coin of `take` is the input 6
/// and funds all. Outputs: 0 and 1 `first`'s, 2 the position, 3 a filler, 4 `KpfOfferTake`, 5 the change, then `tail`.
fn merged(w: &World, first: &OBuilt, first_is_take: bool, take: &OBuilt, tail: Vec<kaspa_consensus_core::tx::TransactionOutput>) -> OBuilt {
    let mut m = take.clone();
    m.tx.inputs = [&first.tx.inputs[..3], &take.tx.inputs[..4]].concat();
    m.entries = [&first.entries[..3], &take.entries[..4]].concat();
    m.plans = [&first.plans[..3], &take.plans[..4]].concat();
    m.input_labels = [&first.input_labels[..3], &take.input_labels[..4]].concat();
    if first_is_take {
        args_of(&mut m, 1)[7] = iv(6);
    }
    *args_of(&mut m, 3) = vec![iv(4), iv(0)];
    *args_of(&mut m, 5) = vec![iv(4), iv(1)];
    let a = args_of(&mut m, 4);
    a[0] = who(3, 5, 5);
    a[7] = iv(6);
    let mut position_out = take.tx.outputs[0].clone();
    position_out.covenant.as_mut().expect("under the position's id").authorizing_input = 3;
    let mut offer_copy = take.tx.outputs[1].clone();
    offer_copy.covenant.as_mut().expect("under the library's id").authorizing_input = 4;
    m.tx.outputs = [vec![first.tx.outputs[0].clone(), first.tx.outputs[1].clone(), position_out, plain(&xk(&w.f), KAS1), offer_copy, plain(&xk(&w.f), 0)], tail].concat();
    m.output_labels = (0..m.tx.outputs.len()).map(|i| format!("output {i}")).collect();
    m.created = vec![];
    m.change = Some(5);
    m
}

/// The outputs after the change of a merged transaction of `n` outputs: fillers, and a payment to the user's key
/// at each place given.
fn tail_of(w: &World, n: usize, pays: &[(usize, i64)]) -> Vec<kaspa_consensus_core::tx::TransactionOutput> {
    (6..n).map(|i| pays.iter().find(|(at, _)| *at == i).map(|(_, v)| plain(&xk(&w.w), *v)).unwrap_or_else(|| plain(&xk(&w.f), KAS1))).collect()
}

fn to_user(w: &World, sg: &OSigned) -> Vec<u64> {
    sg.tx.outputs.iter().filter(|o| o.script_public_key == p2pk_spk(&xk(&w.w))).map(|o| o.value).collect()
}

/// Y1, closed in the second round (engine). First round: `KpfOfferTake.take` paid the user "in the last output"
/// wherever its position stood, and one output of 7.2 KAS was the 5 KAS an IOU of another reserve paid
/// the same key and the 7.2 KAS of an offer taken. Now `take` pays at `outputs - 1 - 4j` of its position at the
/// input j: that one output is refused; with the position at the input 3, of twenty outputs the last is the note's
/// and the eighth the offer's, and each a sompi less is refused.
#[test]
fn t20_y1_one_last_output_pays_the_price_of_a_taken_position_and_a_note_of_the_rest_of_another_reserve() {
    let w = world();
    let base = seeded(&w);
    let l1 = fleg(&w, 0, 10, LONG, P10);
    let reserve = live(&base, base.s.booked(&l1).unwrap());
    let a1 = cov(&w, &reserve, &[l1], 20 * KAS1);
    let script = w.script("KpfOfferPlace");
    let take_script = w.script("KpfOfferTake");
    let ff = [fund(xk(&w.f), 36)];
    let (b, offered, offer) = offer_place(&w.lib, &a1, &script, 7 * KAS1, w.payer(&w.f, &ff)).unwrap();
    let sg = signed("Y1: a position offered", &b, &w.keys);
    let landed = a1.daa + 10;
    let (pos, note) = (nth(&sg, 0, offered.clone(), landed), nth(&sg, 2, offer, landed));
    let coin = [KeyUtxo { daa: offered.cooldown as u64, ..fund(xk(&w.f), 38) }];
    let (take, mine) = offer_take(&w.lib, &pos, &note, &take_script, xk(&w.f), w.payer(&w.f, &coin)).unwrap();
    assert_eq!(to_user(&w, &signed("Y1: the position taken alone", &take, &w.keys)), vec![(7 * KAS1 + NOTE_MIN) as u64]);
    // Another reserve, under another id, owes the same key 5 KAS by an IOU, which anyone pays.
    let other = reserve_of(&w, &[0x6e; 32], 0x74, 13);
    let other = OLive { s: Reserve { owed: 5 * KAS1, ..other.s }, ..other };
    let r = Rest { sid: other.s.sid, key: xk(&w.w), amount: 5 * KAS1 };
    let rnote = OLive { s: r, value: r.value() as u64, id: other.id, op: op(14), daa: 6_100 };
    let (rest, next, _) = pay_iou(&w.lib, &other, &rnote, &w.script("KpfResPayIou"), w.payer(&w.f, &ff)).unwrap();
    assert_eq!(to_user(&w, &signed("Y1: the IOU paid alone", &rest, &w.keys)), vec![5 * KAS1 as u64]);
    // The first round's transaction: eight outputs, the last the one payment. Refused.
    let one = merged(&w, &rest, false, &take, tail_of(&w, 8, &[(7, 7 * KAS1 + NOTE_MIN)]));
    assert!(!accepted(&one, &w.keys), "Y1 is closed: one output is not the offer's price and the note's payment");
    // Twenty outputs: the note's payment the last (its reserve at the input 0), the offer's at 19 - 12.
    let two = merged(&w, &rest, false, &take, tail_of(&w, 20, &[(19, 5 * KAS1), (7, 7 * KAS1 + NOTE_MIN)]));
    let both = signed("Y1: the IOU paid and the position taken in one transaction, two payments", &two, &w.keys);
    assert_eq!(both.tx.outputs[2].script_public_key, hash_spk(&w.lib, &mine.hash()));
    assert_eq!(both.tx.outputs[0].script_public_key, hash_spk(&w.lib, &next.hash()));
    assert_eq!(to_user(&w, &both), vec![(7 * KAS1 + NOTE_MIN) as u64, 5 * KAS1 as u64], "Y1 is closed: the user's key is paid both");
    for at in [7usize, 19] {
        let mut t = two.clone();
        t.tx.outputs[at].value -= 1;
        assert!(!accepted(&t, &w.keys), "a sompi less at the output {at}");
    }
    // (The offer's payment at any other place than its position's is refused: at the last but one, say.)
    let moved = merged(&w, &rest, false, &take, tail_of(&w, 20, &[(19, 5 * KAS1), (18, 7 * KAS1 + NOTE_MIN)]));
    assert!(!accepted(&moved, &w.keys));
}

/// Y1, closed (engine): two takes in one transaction, by a library of two copies. Two positions of one user under
/// two ids, offered for 7 and 9 KAS; the first at the input 0, the second at the input 3. One output for both is
/// refused; each is paid at its own place.
#[test]
fn t20_y1_two_withdrawals_in_one_transaction_pay_at_two_places() {
    let w = world_of(2);
    let copies: Vec<LibScript> = w.scripts.iter().filter(|s| s.s == "KpfOfferPlace").cloned().collect();
    let take_copies: Vec<LibScript> = w.scripts.iter().filter(|s| s.s == "KpfOfferTake").cloned().collect();
    assert_eq!(copies.len(), 2);
    assert_eq!(take_copies.len(), 2);
    let l1 = fleg(&w, 0, 10, LONG, P10);
    let (base, other) = (seeded(&w), reserve_of(&w, &[0x6e; 32], 0x74, 13));
    let mut takes = vec![];
    for (i, (sh, price)) in [(&base, 7i64), (&other, 9)].into_iter().enumerate() {
        let reserve = live(sh, sh.s.booked(&l1).unwrap());
        let a = OLive { op: op(80 + i as u8), ..cov(&w, &reserve, &[l1], 20 * KAS1) };
        let ff = [fund(xk(&w.f), 36 + i as u8)];
        let (b, offered, offer) = offer_place(&w.lib, &a, &copies[i], price * KAS1, w.payer(&w.f, &ff)).unwrap();
        let sg = signed("Y1: a position offered", &b, &w.keys);
        let (pos, note) = (nth(&sg, 0, offered.clone(), a.daa + 10), nth(&sg, 2, offer, a.daa + 10));
        let coin = [KeyUtxo { daa: offered.cooldown as u64, ..fund(xk(&w.f), 40 + i as u8) }];
        let (take, _) = offer_take(&w.lib, &pos, &note, &take_copies[i], xk(&w.f), w.payer(&w.f, &coin)).unwrap();
        signed("Y1: taken alone", &take, &w.keys);
        takes.push(take);
    }
    let one = merged(&w, &takes[0], true, &takes[1], tail_of(&w, 8, &[(7, 9 * KAS1 + NOTE_MIN)]));
    assert!(!accepted(&one, &w.keys), "Y1 is closed: one output is not the price of two positions");
    let two = merged(&w, &takes[0], true, &takes[1], tail_of(&w, 20, &[(19, 7 * KAS1 + NOTE_MIN), (7, 9 * KAS1 + NOTE_MIN)]));
    let sg = signed("Y1: two positions taken in one transaction", &two, &w.keys);
    assert_eq!(to_user(&w, &sg), vec![(9 * KAS1 + NOTE_MIN) as u64, (7 * KAS1 + NOTE_MIN) as u64]);
    for at in [7usize, 19] {
        let mut t = two.clone();
        t.tx.outputs[at].value -= 1;
        assert!(!accepted(&t, &w.keys), "a sompi less at the output {at}");
    }
}

/// A reserve with a dated row of calls of the day 6,400 for each leg (`way` 3 held, 4 written; its strike), the legs
/// entered, the day's leaf written at 15; it holds `held`, called at `called` or not. The reserve, its books, the legs.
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

/// What is left when the ended legs of `acct` (a position of `legs`, its output landed at `node daa`) leave in `order`:
/// its coins, what it owes, the sum of the IOUs written, what the reserve holds more, and owes more.
/// Each end at the engine where `engine`, else by the model.
#[allow(clippy::too_many_arguments)]
fn ends(w: &World, base: &OLive<Reserve>, s0: &Reserve, b0: &Ledger, legs: &[XLeg], pos: &Position, daa: u64, order: &[usize], engine: bool) -> (i64, i64, i64, i64, i64) {
    let f = [fund(xk(&w.f), 36)];
    let (mut s, mut b, mut a, mut noted, mut landed) = (*s0, b0.clone(), pos.clone(), 0i64, daa);
    for (n, i) in order.iter().enumerate() {
        let k = a.legs.iter().position(|l| *l == legs[*i]).expect("the leg is in the position");
        let live_a = OLive { s: a.clone(), value: a.a_margin as u64, id: base.id, op: op(80 + n as u8), daa: landed };
        let (s2, b2, a2, _, c) = if engine {
            let (t, s2, b2, a2, d, c) = expire_leg(&w.lib, &live(base, s), &b, &live_a, k, &w.script("KpfBackedExpireLeg"), w.payer(&w.f, &f)).unwrap();
            signed("an ended leg leaves", &t, &w.keys);
            (s2, b2, a2, d, c)
        } else {
            s.day_end(&b, &a, k, a.a_margin, landed as i64).unwrap()
        };
        noted += c.map(|c| c.amount1).unwrap_or(0);
        (s, b, a, landed) = (s2, b2, a2, 6_600 + n as u64);
    }
    assert!(a.legs.is_empty());
    (a.a_margin, a.b_margin, noted, s.held - s0.held, s.owed - s0.owed)
}

/// Y2, closed (engine). Of a reserve that is not called and holds 20 KAS, the held call that gained 35 does not
/// leave while the written one is left (third round, Y9): the model refuses, and at the engine both outcomes of
/// the rounds before are refused: the 15 KAS as a credit in the position (first round: the state no script took
/// under a call of an earlier time), and the 15 KAS as an IOU at once (second round). No position of a
/// reserve that is not called is written with what it is owed.
#[test]
fn t20_y2_a_position_that_holds_a_credit_and_a_leg_of_a_day_after_a_calls_time_is_left_by_no_script() {
    let w = world();
    let base = seeded(&w);
    let (p9, p11) = (P10 / 10 * 9, P10 / 10 * 11);
    let (s5, b5, legs) = spread(&w, &base, &[(3, p11), (4, p9)], 20 * KAS1, 0);
    let reserve = live(&base, s5);
    let f = [fund(xk(&w.f), 36)];
    let script = w.script("KpfBackedExpireLeg");
    let pos = OLive { daa: 6_450, ..cov(&w, &reserve, &legs, 26 * KAS1) };
    assert!(expire_leg(&w.lib, &reserve, &b5, &pos, 0, &script, w.payer(&w.f, &f)).is_err(), "the model: the leg that gained waits");
    // (The reserve's books and the position's legs after, from the same end by a reserve that holds the gain.)
    let (n_r, _, a_r, _, _) = Reserve { held: 100 * KAS1, ..s5 }.day_end(&b5, &pos.s, 0, pos.value as i64, pos.daa as i64).unwrap();
    let next = Reserve { held: 0, owed: s5.owed + 15 * KAS1, ..n_r };
    let credit = expire_leg_as(&w.lib, &reserve, &b5, &pos, 0, next, &Position { a_margin: 46 * KAS1, b_margin: -15 * KAS1, ..a_r.clone() }, 20 * KAS1, None, &script, w.payer(&w.f, &f));
    assert!(credit.is_err() || !accepted(&credit.unwrap(), &w.keys), "Y2 is closed: a credit in a position of a reserve that is not called is refused");
    let note = kpf_protocol::reserve::Claim { sid: s5.sid, key: xk(&w.w), amount1: 15 * KAS1, paid1: 0, amount2: 0, paid2: 0 };
    let noted = expire_leg_as(&w.lib, &reserve, &b5, &pos, 0, next, &Position { a_margin: 46 * KAS1, b_margin: 0, ..a_r.clone() }, 20 * KAS1, Some(note), &script, w.payer(&w.f, &f));
    assert!(noted.is_err() || !accepted(&noted.unwrap(), &w.keys), "Y9 is closed: the IOU while another ended option leg is left is refused");
}

/// Y3, closed in the second round (engine, both orders). Under a call a position of 26 KAS has a call held that
/// gained 35 and a call written that lost 50. Either order now leaves 11 KAS of coins, nothing owed, no claim, and
/// 15 KAS more in the reserve: the leg that lost, first, takes no coin and is owed whole; the last one settles.
#[test]
fn t20_y3_under_a_call_the_order_of_two_ended_legs_decides_between_coins_and_a_claim() {
    let w = world();
    let base = seeded(&w);
    let (p9, p11) = (P10 / 10 * 9, P10 / 10 * 11);
    let (s5, b5, legs) = spread(&w, &base, &[(3, p11), (4, p9)], 40 * KAS1, 6_450);
    let pos = cov(&w, &live(&base, s5), &legs, 26 * KAS1);
    let fair = (11 * KAS1, 0, 0, 15 * KAS1, 0);
    assert_eq!(ends(&w, &base, &s5, &b5, &legs, &pos.s, pos.daa, &[0, 1], true), fair, "the gain first");
    assert_eq!(ends(&w, &base, &s5, &b5, &legs, &pos.s, pos.daa, &[1, 0], true), fair, "Y3 is closed: the loss first leaves the same");
}

/// Held (the model for every order and case; the engine for two orders of the first case). Under a call, three
/// ended legs that pay their premium whole or lose (a call held that gained 35, one that gained 15, a call written
/// that lost 50), in each of the six orders, for a position that owed nothing, one that already owed 10 KAS, and
/// one whose coins do not pay what it owes in the end: one outcome a case.
#[test]
fn t20_held_under_a_call_three_ended_legs_leave_the_same_in_every_order() {
    let w = world();
    let base = seeded(&w);
    let (p9, p11, p13) = (P10 / 10 * 9, P10 / 10 * 11, P10 / 10 * 13);
    let (s5, b5, legs) = spread(&w, &base, &[(3, p11), (4, p9), (3, p13)], 40 * KAS1, 6_450);
    let orders = [[0usize, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]];
    for (coins, owed, want) in [(26 * KAS1, 0, (26 * KAS1, 0, 0, 0, 0)), (26 * KAS1, 10 * KAS1, (16 * KAS1, 0, 0, 10 * KAS1, 0)), (5 * KAS1, 10 * KAS1, (NOTE_MIN, 5 * KAS1 + NOTE_MIN, 0, 5 * KAS1 - NOTE_MIN, 0))] {
        let pos = Position { b_margin: owed, ..cov(&w, &live(&base, s5), &legs, coins).s };
        for order in &orders {
            assert_eq!(ends(&w, &base, &s5, &b5, &legs, &pos, 6_500, order, false), want, "coins {coins}, owed {owed}, the order {order:?}");
        }
    }
    let pos = cov(&w, &live(&base, s5), &legs, 26 * KAS1).s;
    for order in [[0usize, 1, 2], [1, 2, 0]] {
        assert_eq!(ends(&w, &base, &s5, &b5, &legs, &pos, 6_500, &order, true), (26 * KAS1, 0, 0, 0, 0), "at the engine, the order {order:?}");
    }
}

/// Y8, closed in the third round (engine, both orders). Under a call a position of 1 KAS has a call held at 16
/// (the day says 15: nothing gained, 5 KAS of premium due) and a call written at 17 (nothing lost). Second round:
/// the held one last owed nothing, the held one first 4.2 KAS. Now under a call the premium is owed whole
/// whichever leg is the last: 0.8 KAS paid and 4.2 owed in both orders.
#[test]
fn t20_y8_under_a_call_the_order_decides_whether_a_premium_the_coins_do_not_pay_is_owed() {
    let w = world();
    let base = seeded(&w);
    let (p16, p17) = (P10 / 10 * 16, P10 / 10 * 17);
    let (s5, b5, legs) = spread(&w, &base, &[(3, p16), (4, p17)], 40 * KAS1, 6_450);
    let pos = cov(&w, &live(&base, s5), &legs, KAS1);
    let one = (NOTE_MIN, 4 * KAS1 + NOTE_MIN, 0, KAS1 - NOTE_MIN, 0);
    assert_eq!(ends(&w, &base, &s5, &b5, &legs, &pos.s, pos.daa, &[1, 0], true), one, "Y8 is closed: the held leg last");
    assert_eq!(ends(&w, &base, &s5, &b5, &legs, &pos.s, pos.daa, &[0, 1], true), one, "Y8 is closed: the held leg first");
}

/// Y12, open, low (engine, both orders). Y8's rule is the called reserve's alone. Of a reserve that is not called a leg
/// owes its loss and not its premium, each leg by itself, so the order decides what the coins pay first. An
/// position of 3 KAS, landed after the day, has a call held at 16 (5 KAS of premium, nothing gained) and a call
/// written at 14 that lost 10. The held one first: the 2.8 KAS pay premium and the loss is owed whole, 10. The
/// written one first: the 2.8 pay the loss, 7.2 are owed, and the premium is nobody's debt. The reserve has 2.8 KAS
/// either way; whoever ends the legs (the user) chooses what the position owes.
/// (Turned round by review T21, after `s587`: closed. What a leg owes is owed whole, its premium as well, of a
/// reserve that is not called too: both orders pay the 2.8 KAS and leave 12.2 owed, the 10 lost and the 5 of
/// premium less what was paid.)
#[test]
fn t20_y12_of_a_reserve_not_called_the_order_decides_what_a_position_owes_beside_a_premium() {
    let w = world();
    let base = seeded(&w);
    let (p14, p16) = (P10 / 10 * 14, P10 / 10 * 16);
    let (s5, b5, legs) = spread(&w, &base, &[(3, p16), (4, p14)], 40 * KAS1, 0);
    let pos = cov(&w, &live(&base, s5), &legs, 3 * KAS1);
    let held_first = ends(&w, &base, &s5, &b5, &legs, &pos.s, 6_450, &[0, 1], true);
    let loss_first = ends(&w, &base, &s5, &b5, &legs, &pos.s, 6_450, &[1, 0], true);
    let one = (NOTE_MIN, 12 * KAS1 + NOTE_MIN, 0, 3 * KAS1 - NOTE_MIN, 0);
    assert_eq!(held_first, one, "Y12 is closed: the held leg first: the coins pay of its premium, and the rest of it and the loss are owed");
    assert_eq!(loss_first, one, "Y12 is closed: the written leg first leaves the same");
}

/// Y9, closed in the third round (engine). A reserve that is not called holds 20 KAS; a position of 26 KAS has a
/// call held that gained 35 and a call written that lost 50. Second round: the gain first left the key a note of
/// 15 KAS and the position owing 4.2. Now the gain does not leave first (the model here; the engine in `t20_y2`),
/// whether the position's output landed after the day or before; the loss leaves, and then the gain: the position
/// pays the 15 KAS it owes on the whole and keeps 11.
#[test]
fn t20_y9_of_a_reserve_not_called_that_holds_less_than_a_gain_the_gain_is_noted_before_the_loss_is_owed() {
    let w = world();
    let base = seeded(&w);
    let (p9, p11) = (P10 / 10 * 9, P10 / 10 * 11);
    let (s5, b5, legs) = spread(&w, &base, &[(3, p11), (4, p9)], 20 * KAS1, 0);
    let pos = cov(&w, &live(&base, s5), &legs, 26 * KAS1);
    for landed in [6_100, 6_450] {
        assert!(s5.day_end(&b5, &pos.s, 0, 26 * KAS1, landed).is_err(), "Y9 is closed: the gain does not leave first (the position landed at {landed})");
    }
    assert_eq!(ends(&w, &base, &s5, &b5, &legs, &pos.s, 6_450, &[1, 0], true), (11 * KAS1, 0, 0, 15 * KAS1, 0), "the loss first, then the gain");
}

/// Held (the model for the refusals, the engine for each way out). What Y9's fix costs: two legs of one position
/// that both gained (35 and 15 KAS), of a reserve that is not called and holds 10. Neither leaves. Each of three
/// things, none of them the user's alone, lets them out: the reserve is added to (50: both paid whole; 20: the
/// smaller is paid whole and the last one's rest is a note of 30); or the reserve is called (both a claim, of 50).
#[test]
fn t20_held_two_legs_that_gained_wait_for_coins_or_a_call_and_leave_by_either() {
    let w = world();
    let base = seeded(&w);
    let (p11, p13) = (P10 / 10 * 11, P10 / 10 * 13);
    let (s5, b5, legs) = spread(&w, &base, &[(3, p11), (3, p13)], 10 * KAS1, 0);
    let pos = cov(&w, &live(&base, s5), &legs, 26 * KAS1).s;
    for k in [0, 1] {
        assert!(s5.day_end(&b5, &pos, k, 26 * KAS1, 6_450).is_err(), "the leg {k} waits");
    }
    let rich = Reserve { held: 50 * KAS1, ..s5 };
    assert_eq!(ends(&w, &base, &rich, &b5, &legs, &pos, 6_450, &[0, 1], true), (76 * KAS1, 0, 0, -50 * KAS1, 0), "the reserve added to: both paid whole");
    let some = Reserve { held: 20 * KAS1, ..s5 };
    assert!(some.day_end(&b5, &pos, 0, 26 * KAS1, 6_450).is_err(), "the larger still waits");
    assert_eq!(ends(&w, &base, &some, &b5, &legs, &pos, 6_450, &[1, 0], true), (46 * KAS1, 0, 30 * KAS1, -20 * KAS1, 30 * KAS1), "the smaller paid whole, then the last one's rest a note");
    let (c5, cb5, clegs) = spread(&w, &base, &[(3, p11), (3, p13)], 10 * KAS1, 6_450);
    assert_eq!(ends(&w, &base, &c5, &cb5, &clegs, &pos, 6_500, &[0, 1], true), (26 * KAS1, 0, 50 * KAS1, 0, 50 * KAS1), "the reserve called: both a claim");
}

/// Y4, closed in the second round (by running the number; `aload_at` by reading). A reserve-backed position's least value
/// is its coins, whatever it owes or is owed; a marked position's too.
#[test]
fn t20_y4_the_least_value_of_a_reserve_backed_position_counts_what_it_owes_as_coins() {
    let w = world();
    let base = seeded(&w);
    let owing = Position { a_margin: KAS1, b_margin: 75 * KAS1 + NOTE_MIN, ..cov(&w, &base, &[opt(&w, 4, 10, P10 / 10 * 11)], KAS1).s };
    assert_eq!(PosObj::Position(owing.clone()).least_value(), KAS1, "Y4 is closed: a position that owes holds its coins");
    assert_eq!(PosObj::Marked(kpf_protocol::backed::Marked(owing.clone())).least_value(), KAS1);
    let credit = Position { a_margin: 46 * KAS1, b_margin: -15 * KAS1, ..owing };
    assert_eq!(PosObj::Position(credit).least_value(), 46 * KAS1, "Y4 is closed: a position that is owed holds its coins");
}

/// Y6, open, low (engine). A note of an offer says the hash of a state, and a state names no output: two positions
/// of one user in one state (a clearing party's stock of round sizes: the same legs, coins and times, offered in
/// one block) have one hash. The user offers the first for 7 KAS and the second for 9; then it offers the first
/// again for 10, which by 15.13 leaves the note of 7 "of no account". The note of 7 takes the second.
#[test]
fn t20_y6_the_note_of_a_position_that_changed_takes_another_position_of_the_same_state() {
    let w = world();
    let base = seeded(&w);
    let l1 = fleg(&w, 0, 10, LONG, P10);
    let reserve = live(&base, base.s.booked(&l1).unwrap().booked(&l1).unwrap());
    let first = cov(&w, &reserve, &[l1], 20 * KAS1);
    let second = OLive { op: op(82), ..first.clone() };
    let script = w.script("KpfOfferPlace");
    let take_script = w.script("KpfOfferTake");
    let offer = |a: &OLive<Position>, price: i64, n: u8| {
        let ff = [fund(xk(&w.f), n)];
        let (b, offered, note) = offer_place(&w.lib, a, &script, price * KAS1, w.payer(&w.f, &ff)).unwrap();
        let sg = signed("Y6: a position offered", &b, &w.keys);
        (nth(&sg, 0, offered, a.daa + 10), nth(&sg, 2, note, a.daa + 10))
    };
    let (first1, note7) = offer(&first, 7, 36);
    let (second1, note9) = offer(&second, 9, 37);
    assert!(first1.op != second1.op && first1.s.hash() == second1.s.hash() && note7.s.hash() != note9.s.hash());
    // The first is offered again, for 10: the note of 7 is not of the first position any more.
    let again = OLive { daa: first1.s.cooldown as u64, ..first1.clone() };
    let (first2, _) = offer(&again, 10, 39);
    let coin = [KeyUtxo { daa: second1.s.cooldown as u64, ..fund(xk(&w.f), 38) }];
    assert!(offer_take(&w.lib, &first2, &note7, &take_script, xk(&w.f), w.payer(&w.f, &coin)).is_err(), "the note of 7 is not of the first position as it is");
    // It takes the second, which its user offered for 9.
    let (b, _) = offer_take(&w.lib, &second1, &note7, &take_script, xk(&w.f), w.payer(&w.f, &coin)).unwrap();
    let sg = signed("Y6: the second position taken by the first one's note", &b, &w.keys);
    let to_user: Vec<u64> = sg.tx.outputs.iter().filter(|o| o.script_public_key == p2pk_spk(&xk(&w.w))).map(|o| o.value).collect();
    assert_eq!(to_user, vec![(7 * KAS1 + NOTE_MIN) as u64], "Y6 is open: the position offered for 9 KAS is taken for 7 by the note of another position, which its user had left by offering that one again");
}

/// Y13, open, medium (the model; the refusals are `KpfBackedExpireLeg`'s as in `t20_held_two_legs_...`). Y9's wait is not
/// always ended by a call. Two calls held by one position, both ended and both gained (35 and 15 KAS); the reserve
/// is not called and holds 10. Neither leg leaves. Beside them the reserve's books have a long of another position
/// that lost (twenty units from 10, the price at 6): by the rows the reserve is above its level and **no call is
/// due** (without that long one is, at every price). The coins the reserve is good for are in the other position
/// until its user leaves; the reserve's holder, who owes, need not add. Until one of the two acts the position
/// leaves nothing, and states nothing (a position with an ended leg: X4), its coins with it. One leg alone in an
/// position leaves such a reserve at once, with a note. Neither of these held legs can come to owe anything.
/// (Turned round by review T21, after `s587`: closed for a position whose output landed a max delay after the day.
/// The reserve is as it was: no call is due, and it holds 10. Within a max delay of the day neither leg leaves; an
/// position that landed a max delay after it has the first leave, what the reserve does not pay held in the position,
/// and the last write the note of 40: both orders, the model on the reserve with the other position's long and the
/// engine on the reserve without it. What is left of the wait is review T21's Z4: a position that landed before.)
#[test]
fn t20_y13_two_legs_that_gained_wait_on_a_reserve_that_is_short_of_coins_and_due_no_call() {
    use kpf_protocol::reserve::Draw;
    let w = world();
    let base = seeded(&w);
    let (p11, p13) = (P10 / 10 * 11, P10 / 10 * 13);
    let (s5, b5, legs) = spread(&w, &base, &[(3, p11), (3, p13)], 10 * KAS1, 0);
    let m = &w.markets[0];
    let long = kpf_protocol::backed::leg_entered(&XLeg { market: m.id(), committee: m.committee_id, scale: m.p.scale, price_max: m.p.price_max, size: 20 * m.p.scale, dir: LONG, entry: P10 }, 6_000);
    let s6 = Reserve { held: 10 * KAS1, ..Reserve { held: 100_000 * KAS1, cooldown: 0, ..s5 }.entered(&long, 0, 6_000).unwrap() };
    let pos = cov(&w, &live(&base, s6), &legs, 26 * KAS1).s;
    let late = pos.t.late_daa;
    for k in [0, 1] {
        assert!(s6.day_end(&b5, &pos, k, 26 * KAS1, DAY + late - 1).is_err(), "within a max delay of the day the leg {k} waits");
    }
    let due = |s: &Reserve, p: i64| {
        let t = s.traced_with(&b5, &Draw { amount: 0, prices: [P10 / 10 * p, 0, 0, 0].into() }, true, T0).expect("a call's trace");
        s.call_trace_outs(&t, &xk(&w.w), T0, s.held + RESERVE_CARRIER).is_some()
    };
    assert!(!due(&s6, 6) && !due(&s6, 2), "no call is due");
    let at = DAY + late;
    let (s7, b7, a7, d, c) = s6.day_end(&b5, &pos, 0, 26 * KAS1, at).unwrap();
    assert_eq!((d, a7.b_margin, c.is_none(), s7.owed - s6.owed), (10 * KAS1, -25 * KAS1, true, 25 * KAS1), "Y13 is closed: the first leaves, and what the reserve did not pay is held in the position");
    let (s8, _, a8, d2, c2) = s7.day_end(&b7, &a7, 0, 36 * KAS1, at + 10).unwrap();
    assert_eq!((d2, a8.b_margin, a8.a_margin, c2.map(|c| c.amount1), s8.owed - s6.owed), (0, 0, 36 * KAS1, Some(40 * KAS1), 40 * KAS1), "the last writes the IOU");
    let one = (36 * KAS1, 0, 40 * KAS1, -10 * KAS1, 40 * KAS1);
    let plain = cov(&w, &live(&base, s5), &legs, 26 * KAS1).s;
    assert_eq!(ends(&w, &base, &s5, &b5, &legs, &plain, at as u64, &[0, 1], true), one, "at the engine, the larger first");
    assert_eq!(ends(&w, &base, &s5, &b5, &legs, &plain, at as u64, &[1, 0], true), one, "at the engine, the smaller first");
}

/// Docs 15.21, engine. An offer's note may hold more than a note's least: it is its user's own, and whoever takes
/// the position pays it back with the price. A note of 5 KAS is written by `KpfOfferPlace.place` and the taking pays
/// the price and those 5 KAS; one of less than the least is written by no builder.
#[test]
fn docs_15_21_an_offers_note_holds_what_its_user_puts_there_and_the_taker_pays_it_back() {
    let w = world();
    let base = seeded(&w);
    let l1 = fleg(&w, 0, 10, LONG, P10);
    let reserve = live(&base, base.s.booked(&l1).unwrap());
    let a1 = cov(&w, &reserve, &[l1], 20 * KAS1);
    let script = w.script("KpfOfferPlace");
    let take_script = w.script("KpfOfferTake");
    let ff = [fund(xk(&w.f), 36)];
    let (b, offered, offer) = offer_place_holding(&w.lib, &a1, &script, 7 * KAS1, 5 * KAS1, w.payer(&w.f, &ff)).unwrap();
    let sg = signed("a position offered, its note holding 5 KAS", &b, &w.keys);
    assert_eq!(sg.tx.outputs[2].value, 5 * KAS1 as u64);
    let landed = a1.daa + 10;
    let (pos, note) = (nth(&sg, 0, offered.clone(), landed), nth(&sg, 2, offer, landed));
    let coin = [KeyUtxo { daa: offered.cooldown as u64, ..fund(xk(&w.f), 38) }];
    let (take, _) = offer_take(&w.lib, &pos, &note, &take_script, xk(&w.f), w.payer(&w.f, &coin)).unwrap();
    assert_eq!(to_user(&w, &signed("the position taken: the price and what the note held", &take, &w.keys)), vec![(7 * KAS1 + 5 * KAS1) as u64]);
    assert!(offer_place_holding(&w.lib, &a1, &script, 7 * KAS1, NOTE_MIN - 1, w.payer(&w.f, &ff)).is_err());
}

/// Live run 29. A taking paid from several coins carries fillers (the payer's own plain outputs, written so that
/// the payment stands at the place the script reads it at): they and the change share what is left in equal
/// parts, the least that sum can weigh (a plain output weighs 10^12 over its value of a block's 500,000). The
/// run's buy carried three fillers of 1 KAS: 30,000 of its 30,318.
#[test]
fn live29_the_fillers_and_the_change_share_what_is_left_in_equal_parts() {
    let w = world();
    let base = seeded(&w);
    let l1 = fleg(&w, 0, 10, LONG, P10);
    let reserve = live(&base, base.s.booked(&l1).unwrap());
    let a1 = cov(&w, &reserve, &[l1], 20 * KAS1);
    let script = w.script("KpfOfferPlace");
    let take_script = w.script("KpfOfferTake");
    let ff = [fund(xk(&w.f), 36)];
    let (b, offered, offer) = offer_place(&w.lib, &a1, &script, 7 * KAS1, w.payer(&w.f, &ff)).unwrap();
    let sg = signed("a position offered", &b, &w.keys);
    let landed = a1.daa + 10;
    let (pos, note) = (nth(&sg, 0, offered.clone(), landed), nth(&sg, 2, offer, landed));
    let coins: Vec<KeyUtxo> = (38..42).map(|n| KeyUtxo { daa: offered.cooldown as u64, ..fund(xk(&w.f), n) }).collect();
    let (take, _) = offer_take(&w.lib, &pos, &note, &take_script, xk(&w.f), w.payer(&w.f, &coins)).unwrap();
    let fill: Vec<u64> = (0..take.tx.outputs.len()).filter(|k| take.output_labels[*k] == "filler").map(|k| take.tx.outputs[k].value).collect();
    let change = take.tx.outputs[take.change.unwrap()].value;
    assert!(!fill.is_empty() && fill.iter().all(|v| *v == fill[0]) && change >= fill[0] && change - fill[0] <= fill.len() as u64, "the fillers {fill:?} and the change {change}");
    let sg = signed("the position taken, paid from four coins", &take, &w.keys);
    let after: Vec<u64> = (0..sg.tx.outputs.len()).filter(|k| take.output_labels[*k] == "filler").map(|k| sg.tx.outputs[k].value).collect();
    assert!(after.iter().all(|v| *v == after[0]) && sg.tx.outputs[take.change.unwrap()].value >= after[0], "and so with the fee paid: {after:?}");
}

