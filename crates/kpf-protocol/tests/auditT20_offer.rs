//! Review T20: an order as an object (`KpfTOffer`, docs 15.13), the fixes of T19's X9 and X10 (`KpfTDayLeg`), and
//! what the command line reads of an account (step E). The reviewer's tests. A test of an open finding passes while
//! the defect stands (its messages begin "YN is open:"). The helpers are `auditT19_options_call_day.rs`'s. Every
//! transaction named "engine" is built, signed and run through `verify::verify`; what is of the model alone is
//! marked so.

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::aobj::AObj;
use kpf_protocol::books::{Books, Key, OF_CALLS};
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::cross::{XLeg, XTerms};
use kpf_protocol::oracle_build::{OBuilt, OLive, OPlan, OSigned};
use kpf_protocol::reserve::{Called, Rest, RowHead, Shard, ShardRow, CALL_HOLD, NOTE_MIN, SHARD_CARRIER};
use kpf_protocol::state::{sm8, LONG};
use kpf_protocol::thin::Account;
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
    let funds = vec![fund(xk(&f), 200)];
    let (g, lib) = lib_genesis(1, 10 * KAS1 as u64, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).unwrap();
    let gs = g.sign(&keys).expect("genesis");
    World { c, w, f, keys, markets, lib, scripts: lib_scripts(&gs.tx, 6_000) }
}

/// A shard of no leg that holds 100 KAS, opened by `seed`, under the covenant id of the byte `id`.
fn shard_of(w: &World, seed: &[u8; 32], id: u8, n: u8) -> OLive<Shard> {
    let s = Shard { t: w.terms(), rows: [ShardRow::EMPTY; 4].into(), owner: xk(&w.c), held: 100 * KAS1, expiry: 0, dispute_daa: 50, bond_bps: 1_000, sid: [0x5d; 32], basis: 0, called: 0, owed: 0, claims: Default::default(), root: Shard::root_opened(), dgross: 0 }.seeded(seed, &w.markets[0].committee_id);
    OLive { s, value: (s.held + SHARD_CARRIER) as u64, id: Some(Hash::from_bytes([id; 32])), op: op(n), daa: 6_100 }
}
fn seeded(w: &World) -> OLive<Shard> {
    shard_of(w, &SEED, 0x73, 12)
}
fn live(base: &OLive<Shard>, s: Shard) -> OLive<Shard> {
    OLive { s, value: (s.held + SHARD_CARRIER) as u64, ..base.clone() }
}
fn cov(w: &World, shard: &OLive<Shard>, legs: &[XLeg], coins: i64) -> OLive<Account> {
    let s = Account { t: w.terms(), legs: legs.to_vec(), a_key: xk(&w.w), b_key: xk(&w.c), a_margin: coins, b_margin: 0, expiry: 0, dispute_daa: 50, bond_bps: 1_000, a_min_counter: legs.len() as i64, b_min_counter: 0, shard: Some(shard.s.sid) };
    OLive { s, value: coins as u64, id: shard.id, op: op(80), daa: 6_100 }
}
fn fleg(w: &World, i: usize, units: i64, dir: i64, entry: i64) -> XLeg {
    let m = &w.markets[i];
    XLeg { market: m.id(), committee: m.committee_id, scale: m.p.scale, price_max: m.p.price_max, size: units * m.p.scale, dir, entry }
}
/// An option of `units` at `strike`, of the day 6,400, entered at 10 at the time 6,000 with a premium of half a KAS
/// a unit: `way` 3 a call held, 4 written.
fn opt(w: &World, way: i64, units: i64, strike: i64) -> XLeg {
    let m = &w.markets[0];
    XLeg { market: m.id(), committee: kpf_protocol::covered::leg_more(6_000, DAY, strike, KAS1 / 2), scale: m.p.scale, price_max: m.p.price_max, size: units * m.p.scale, dir: way, entry: P10 }
}
/// The shard called at `ctime` at the price `p` (as an object: the model's call made with its books), and its call.
fn called(base: &OLive<Shard>, s: &Shard, b: &Books, ctime: i64, p: i64) -> (OLive<Shard>, OLive<Called>) {
    let (cs, call) = s.called_at_with(b, [p, 0, 0, 0], ctime, 0);
    (OLive { s: cs, value: (cs.held + SHARD_CARRIER) as u64, ..base.clone() }, OLive { s: call, value: CALL_HOLD as u64, id: base.id, op: op(91), daa: ctime as u64 + 10 })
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
        OPlan::Key { .. } => panic!("input {i} is a plain coin"),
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
/// `offer_take`, has its account at the input 3, `KpfTOffer` at 4, the note at 5; the coin of `take` is the input 6
/// and funds all. Outputs: 0 and 1 `first`'s, 2 the account, 3 a filler, 4 `KpfTOffer`, 5 the change, then `tail`.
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
    let mut account_out = take.tx.outputs[0].clone();
    account_out.covenant.as_mut().expect("under the account's id").authorizing_input = 3;
    let mut offer_copy = take.tx.outputs[1].clone();
    offer_copy.covenant.as_mut().expect("under the library's id").authorizing_input = 4;
    m.tx.outputs = [vec![first.tx.outputs[0].clone(), first.tx.outputs[1].clone(), account_out, plain(&xk(&w.f), KAS1), offer_copy, plain(&xk(&w.f), 0)], tail].concat();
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

/// Y1, closed in the second round (engine). First round: `KpfTOffer.take` paid the user "in the last output"
/// wherever its account stood, and one output of 7.2 KAS was the 5 KAS a note of the rest of another shard paid
/// the same key and the 7.2 KAS of an offer taken. Now `take` pays at `outputs - 1 - 4j` of its account at the
/// input j: that one output is refused; with the account at the input 3, of twenty outputs the last is the note's
/// and the eighth the offer's, and each a sompi less is refused.
#[test]
fn t20_y1_one_last_output_pays_the_price_of_a_taken_account_and_a_note_of_the_rest_of_another_shard() {
    let w = world();
    let base = seeded(&w);
    let l1 = fleg(&w, 0, 10, LONG, P10);
    let shard = live(&base, base.s.booked(&l1).unwrap());
    let a1 = cov(&w, &shard, &[l1], 20 * KAS1);
    let script = w.script("KpfTOffer");
    let ff = [fund(xk(&w.f), 36)];
    let (b, offered, offer) = account_offer(&w.lib, &a1, &script, 7 * KAS1, w.payer(&w.f, &ff)).unwrap();
    let sg = signed("Y1: an account offered", &b, &w.keys);
    let landed = a1.daa + 10;
    let (acct, note) = (nth(&sg, 0, offered.clone(), landed), nth(&sg, 2, offer, landed));
    let coin = [KeyUtxo { daa: offered.expiry as u64, ..fund(xk(&w.f), 38) }];
    let (take, mine) = offer_take(&w.lib, &acct, &note, &script, xk(&w.f), w.payer(&w.f, &coin)).unwrap();
    assert_eq!(to_user(&w, &signed("Y1: the account taken alone", &take, &w.keys)), vec![(7 * KAS1 + NOTE_MIN) as u64]);
    // Another shard, under another id, owes the same key 5 KAS by a note of the rest, which anyone pays.
    let other = shard_of(&w, &[0x6e; 32], 0x74, 13);
    let other = OLive { s: Shard { owed: 5 * KAS1, ..other.s }, ..other };
    let r = Rest { sid: other.s.sid, key: xk(&w.w), amount: 5 * KAS1 };
    let rnote = OLive { s: r, value: r.value() as u64, id: other.id, op: op(14), daa: 6_100 };
    let (rest, next, _) = rest_apply(&w.lib, &other, &rnote, &w.script("KpfTRest"), w.payer(&w.f, &ff)).unwrap();
    assert_eq!(to_user(&w, &signed("Y1: the note of the rest paid alone", &rest, &w.keys)), vec![5 * KAS1 as u64]);
    // The first round's transaction: eight outputs, the last the one payment. Refused.
    let one = merged(&w, &rest, false, &take, tail_of(&w, 8, &[(7, 7 * KAS1 + NOTE_MIN)]));
    assert!(!accepted(&one, &w.keys), "Y1 is closed: one output is not the offer's price and the note's payment");
    // Twenty outputs: the note's payment the last (its shard at the input 0), the offer's at 19 - 12.
    let two = merged(&w, &rest, false, &take, tail_of(&w, 20, &[(19, 5 * KAS1), (7, 7 * KAS1 + NOTE_MIN)]));
    let both = signed("Y1: the note of the rest paid and the account taken in one transaction, two payments", &two, &w.keys);
    assert_eq!(both.tx.outputs[2].script_public_key, hash_spk(&w.lib, &mine.hash()));
    assert_eq!(both.tx.outputs[0].script_public_key, hash_spk(&w.lib, &next.hash()));
    assert_eq!(to_user(&w, &both), vec![(7 * KAS1 + NOTE_MIN) as u64, 5 * KAS1 as u64], "Y1 is closed: the user's key is paid both");
    for at in [7usize, 19] {
        let mut t = two.clone();
        t.tx.outputs[at].value -= 1;
        assert!(!accepted(&t, &w.keys), "a sompi less at the output {at}");
    }
    // (The offer's payment at any other place than its account's is refused: at the last but one, say.)
    let moved = merged(&w, &rest, false, &take, tail_of(&w, 20, &[(19, 5 * KAS1), (18, 7 * KAS1 + NOTE_MIN)]));
    assert!(!accepted(&moved, &w.keys));
}

/// Y1, closed (engine): two takes in one transaction, by a library of two copies. Two accounts of one user under
/// two ids, offered for 7 and 9 KAS; the first at the input 0, the second at the input 3. One output for both is
/// refused; each is paid at its own place.
#[test]
fn t20_y1_two_takes_in_one_transaction_pay_at_two_places() {
    let w = world_of(2);
    let copies: Vec<LibScript> = w.scripts.iter().filter(|s| s.s == "KpfTOffer").cloned().collect();
    assert_eq!(copies.len(), 2);
    let l1 = fleg(&w, 0, 10, LONG, P10);
    let (base, other) = (seeded(&w), shard_of(&w, &[0x6e; 32], 0x74, 13));
    let mut takes = vec![];
    for (i, (sh, price)) in [(&base, 7i64), (&other, 9)].into_iter().enumerate() {
        let shard = live(sh, sh.s.booked(&l1).unwrap());
        let a = OLive { op: op(80 + i as u8), ..cov(&w, &shard, &[l1], 20 * KAS1) };
        let ff = [fund(xk(&w.f), 36 + i as u8)];
        let (b, offered, offer) = account_offer(&w.lib, &a, &copies[i], price * KAS1, w.payer(&w.f, &ff)).unwrap();
        let sg = signed("Y1: an account offered", &b, &w.keys);
        let (acct, note) = (nth(&sg, 0, offered.clone(), a.daa + 10), nth(&sg, 2, offer, a.daa + 10));
        let coin = [KeyUtxo { daa: offered.expiry as u64, ..fund(xk(&w.f), 40 + i as u8) }];
        let (take, _) = offer_take(&w.lib, &acct, &note, &copies[i], xk(&w.f), w.payer(&w.f, &coin)).unwrap();
        signed("Y1: taken alone", &take, &w.keys);
        takes.push(take);
    }
    let one = merged(&w, &takes[0], true, &takes[1], tail_of(&w, 8, &[(7, 9 * KAS1 + NOTE_MIN)]));
    assert!(!accepted(&one, &w.keys), "Y1 is closed: one output is not the price of two accounts");
    let two = merged(&w, &takes[0], true, &takes[1], tail_of(&w, 20, &[(19, 7 * KAS1 + NOTE_MIN), (7, 9 * KAS1 + NOTE_MIN)]));
    let sg = signed("Y1: two accounts taken in one transaction", &two, &w.keys);
    assert_eq!(to_user(&w, &sg), vec![(9 * KAS1 + NOTE_MIN) as u64, (7 * KAS1 + NOTE_MIN) as u64]);
    for at in [7usize, 19] {
        let mut t = two.clone();
        t.tx.outputs[at].value -= 1;
        assert!(!accepted(&t, &w.keys), "a sompi less at the output {at}");
    }
}

/// A shard with a dated row of calls of the day 6,400 for each leg (`way` 3 held, 4 written; its strike), the legs
/// entered, the day's leaf written at 15; it holds `held`, called at `called` or not. The shard, its books, the legs.
fn spread(w: &World, base: &OLive<Shard>, legs: &[(i64, i64)], held: i64, called: i64) -> (Shard, Books, Vec<XLeg>) {
    let h = w.head();
    let (mut s, mut b) = (base.s, Books::opened());
    for (i, (_, strike)) in legs.iter().enumerate() {
        let key = Key { market: h.key.market, day: DAY, of: OF_CALLS, strike: *strike };
        (s, b) = s.row_in(&b, key, h.scale, h.price_max, 0, if i == 0 { 1 } else { i + 2 }, if i == 0 { Some(2) } else { None }).unwrap();
    }
    let made: Vec<XLeg> = legs.iter().map(|(way, strike)| opt(w, *way, 10, *strike)).collect();
    for l in &made {
        (s, b) = Shard { held: 100_000 * KAS1, expiry: 0, ..s }.entered_d(&b, l, 6_000).unwrap();
    }
    let (s, b, _) = Shard { held, expiry: 0, called, ..s }.day_in(&b, h.key.market, DAY, Some(P10 / 10 * 15)).unwrap();
    (s, b, made)
}

/// What is left when the ended legs of `acct` (an account of `legs`, its output landed at `daa`) leave in `order`:
/// its coins, what it owes, the sum of the notes of the rest written, what the shard holds more, and owes more.
/// Each end at the engine where `engine`, else by the model.
#[allow(clippy::too_many_arguments)]
fn ends(w: &World, base: &OLive<Shard>, s0: &Shard, b0: &Books, legs: &[XLeg], acct: &Account, daa: u64, order: &[usize], engine: bool) -> (i64, i64, i64, i64, i64) {
    let f = [fund(xk(&w.f), 36)];
    let (mut s, mut b, mut a, mut noted, mut landed) = (*s0, b0.clone(), acct.clone(), 0i64, daa);
    for (n, i) in order.iter().enumerate() {
        let k = a.legs.iter().position(|l| *l == legs[*i]).expect("the leg is in the account");
        let live_a = OLive { s: a.clone(), value: a.a_margin as u64, id: base.id, op: op(80 + n as u8), daa: landed };
        let (s2, b2, a2, _, c) = if engine {
            let (t, s2, b2, a2, d, c) = day_end(&w.lib, &live(base, s), &b, &live_a, k, &w.script("KpfTDayLeg"), w.payer(&w.f, &f)).unwrap();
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

/// Y2, closed in the second round (engine). First round: of a shard that is not called and holds 20 KAS, the held
/// call ended first left 15 KAS as a credit in the account, and a call of a time before the day then found an
/// account no script took. Now the 15 KAS are the note of the rest at once, the account owes and is owed nothing,
/// and the call's step takes it. (What the note at once costs is Y9.)
#[test]
fn t20_y2_an_account_that_holds_a_credit_and_a_leg_of_a_day_after_a_calls_time_is_left_by_no_script() {
    let w = world();
    let base = seeded(&w);
    let (p9, p11) = (P10 / 10 * 9, P10 / 10 * 11);
    let (s5, b5, legs) = spread(&w, &base, &[(3, p11), (4, p9)], 20 * KAS1, 0);
    let shard = live(&base, s5);
    let f = [fund(xk(&w.f), 36)];
    let acct = OLive { daa: 6_450, ..cov(&w, &shard, &legs, 26 * KAS1) };
    let (b, n1, bk1, a1, d1, c1) = day_end(&w.lib, &shard, &b5, &acct, 0, &w.script("KpfTDayLeg"), w.payer(&w.f, &f)).unwrap();
    signed("Y2: the held call ended first, the shard not called", &b, &w.keys);
    assert_eq!((d1, a1.a_margin, a1.b_margin, c1.map(|c| c.amount1), n1.held, n1.owed - s5.owed), (20 * KAS1, 46 * KAS1, 0, Some(15 * KAS1), 0, 15 * KAS1), "Y2 is closed: of a shard that is not called no credit is written: the 15 KAS are the note of the rest");
    // (The credit of the first round, in the account of a shard that is not called, is refused.)
    let old = day_end_as(&w.lib, &shard, &b5, &acct, 0, n1, &Account { b_margin: -15 * KAS1, ..a1.clone() }, d1, None, &w.script("KpfTDayLeg"), w.payer(&w.f, &f));
    assert!(old.is_err() || !accepted(&old.unwrap(), &w.keys), "Y2 is closed: a credit in an account of a shard that is not called is refused");
    // The shard called at a time before the day: the account is one a step takes.
    let (_, call) = called(&base, &n1, &bk1, DAY - 10, P10);
    let acct1 = OLive { s: a1.clone(), value: a1.a_margin as u64, id: shard.id, op: op(81), daa: 6_600 };
    let (b, _) = call_step(&w.lib, &acct1, &acct1.s, None, &call, &w.script("KpfTCStep"), w.payer(&w.f, &f)).expect("Y2 is closed: the account is stepped");
    signed("Y2: the account stepped under a call of a time before the day", &b, &w.keys);
}

/// Y3, closed in the second round (engine, both orders). Under a call an account of 26 KAS has a call held that
/// gained 35 and a call written that lost 50. Either order now leaves 11 KAS of coins, nothing owed, no claim, and
/// 15 KAS more in the shard: the leg that lost, first, takes no coin and is owed whole; the last one settles.
#[test]
fn t20_y3_under_a_call_the_order_of_two_ended_legs_decides_between_coins_and_a_claim() {
    let w = world();
    let base = seeded(&w);
    let (p9, p11) = (P10 / 10 * 9, P10 / 10 * 11);
    let (s5, b5, legs) = spread(&w, &base, &[(3, p11), (4, p9)], 40 * KAS1, 6_450);
    let acct = cov(&w, &live(&base, s5), &legs, 26 * KAS1);
    let fair = (11 * KAS1, 0, 0, 15 * KAS1, 0);
    assert_eq!(ends(&w, &base, &s5, &b5, &legs, &acct.s, acct.daa, &[0, 1], true), fair, "the gain first");
    assert_eq!(ends(&w, &base, &s5, &b5, &legs, &acct.s, acct.daa, &[1, 0], true), fair, "Y3 is closed: the loss first leaves the same");
}

/// Held (the model for every order and case; the engine for two orders of the first case). Under a call, three
/// ended legs that pay their premium whole or lose (a call held that gained 35, one that gained 15, a call written
/// that lost 50), in each of the six orders, for an account that owed nothing, one that already owed 10 KAS, and
/// one whose coins do not pay what it owes in the end: one outcome a case.
#[test]
fn t20_held_under_a_call_three_ended_legs_leave_the_same_in_every_order() {
    let w = world();
    let base = seeded(&w);
    let (p9, p11, p13) = (P10 / 10 * 9, P10 / 10 * 11, P10 / 10 * 13);
    let (s5, b5, legs) = spread(&w, &base, &[(3, p11), (4, p9), (3, p13)], 40 * KAS1, 6_450);
    let orders = [[0usize, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]];
    for (coins, owed, want) in [(26 * KAS1, 0, (26 * KAS1, 0, 0, 0, 0)), (26 * KAS1, 10 * KAS1, (16 * KAS1, 0, 0, 10 * KAS1, 0)), (5 * KAS1, 10 * KAS1, (NOTE_MIN, 5 * KAS1 + NOTE_MIN, 0, 5 * KAS1 - NOTE_MIN, 0))] {
        let acct = Account { b_margin: owed, ..cov(&w, &live(&base, s5), &legs, coins).s };
        for order in &orders {
            assert_eq!(ends(&w, &base, &s5, &b5, &legs, &acct, 6_500, order, false), want, "coins {coins}, owed {owed}, the order {order:?}");
        }
    }
    let acct = cov(&w, &live(&base, s5), &legs, 26 * KAS1).s;
    for order in [[0usize, 1, 2], [1, 2, 0]] {
        assert_eq!(ends(&w, &base, &s5, &b5, &legs, &acct, 6_500, &order, true), (26 * KAS1, 0, 0, 0, 0), "at the engine, the order {order:?}");
    }
}

/// Y8, open, low (engine, both orders). What Y3's fix leaves to the order: a premium the coins do not pay. Under a
/// call an account of 1 KAS has a call held at 16 (the day says 15: nothing gained, 5 KAS of premium due) and a
/// call written at 17 (nothing lost). The held one last: the coins pay 0.8 and the rest of the premium is nobody's
/// debt (as an ended leg's premium always was). The held one first: the 5 KAS are owed whole, the last leg's
/// settling takes the 0.8, and an account of no leg owes 4.2 KAS (it is ended by nothing until that is paid, and a
/// token leg left in it is sold for it).
#[test]
fn t20_y8_under_a_call_the_order_decides_whether_a_premium_the_coins_do_not_pay_is_owed() {
    let w = world();
    let base = seeded(&w);
    let (p16, p17) = (P10 / 10 * 16, P10 / 10 * 17);
    let (s5, b5, legs) = spread(&w, &base, &[(3, p16), (4, p17)], 40 * KAS1, 6_450);
    let acct = cov(&w, &live(&base, s5), &legs, KAS1);
    let held_last = ends(&w, &base, &s5, &b5, &legs, &acct.s, acct.daa, &[1, 0], true);
    let held_first = ends(&w, &base, &s5, &b5, &legs, &acct.s, acct.daa, &[0, 1], true);
    assert_eq!(held_last, (NOTE_MIN, 0, 0, KAS1 - NOTE_MIN, 0), "the held leg last: the coins pay 0.8 of its premium and nothing is owed");
    assert_eq!(held_first, (NOTE_MIN, 4 * KAS1 + NOTE_MIN, 0, KAS1 - NOTE_MIN, 0), "Y8 is open: the held leg first: the same coins paid, and 4.2 KAS of premium owed by an account of no leg");
}

/// Y9, open, medium (engine). Y2's fix takes the credit away where the shard is not called, and with it X9's fix
/// there. A shard that is not called holds 20 KAS; an account of 26 KAS whose output landed after the day has a
/// call held that gained 35 and a call written that lost 50 (together it owes 15 of its 26). The gain first: 20
/// KAS into the account and 15 a note of the rest to the user's key, out of the account; then the loss takes the
/// 45.8 KAS of coins and 4.2 are owed by an account of no leg. The shard, which now holds the coins, pays the note
/// whole: the user has 15 KAS for the 11 it was left by the other order, and the shard is 4.2 short. Whoever ends
/// a leg chooses the order: the user. (An account's output lands after the day by any addition of its user's.)
#[test]
fn t20_y9_of_a_shard_not_called_that_holds_less_than_a_gain_the_gain_is_noted_before_the_loss_is_owed() {
    let w = world();
    let base = seeded(&w);
    let (p9, p11) = (P10 / 10 * 9, P10 / 10 * 11);
    let (s5, b5, legs) = spread(&w, &base, &[(3, p11), (4, p9)], 20 * KAS1, 0);
    let acct = cov(&w, &live(&base, s5), &legs, 26 * KAS1);
    let loss_first = ends(&w, &base, &s5, &b5, &legs, &acct.s, 6_450, &[1, 0], true);
    let gain_first = ends(&w, &base, &s5, &b5, &legs, &acct.s, 6_450, &[0, 1], true);
    assert_eq!(loss_first, (11 * KAS1, 0, 0, 15 * KAS1, 0), "the loss first: the account pays the 15 KAS it owes on the whole and keeps 11");
    assert_eq!(gain_first, (NOTE_MIN, 4 * KAS1 + NOTE_MIN, 15 * KAS1, 26 * KAS1 - NOTE_MIN, 15 * KAS1), "Y9 is open: the gain first: a note of 15 KAS to the key, and 4.2 KAS owed by an account of no leg");
    // The note is paid whole by the shard, out of the coins the loss brought (engine).
    let after = Shard { held: s5.held + gain_first.3, owed: s5.owed + gain_first.4, ..s5 };
    let shard = live(&base, after);
    let r = Rest { sid: s5.sid, key: xk(&w.w), amount: 15 * KAS1 };
    let rnote = OLive { s: r, value: r.value() as u64, id: shard.id, op: op(14), daa: 6_700 };
    let f = [fund(xk(&w.f), 36)];
    let (b, _, left) = rest_apply(&w.lib, &shard, &rnote, &w.script("KpfTRest"), w.payer(&w.f, &f)).unwrap();
    assert!(left.is_none() && to_user(&w, &signed("Y9: the note of the rest paid", &b, &w.keys)) == vec![15 * KAS1 as u64], "Y9 is open: the user's key is paid 15 KAS where the other order left it 11");
}

/// Y4, closed in the second round (by running the number; `aload_at` by reading). A covered account's least value
/// is its coins, whatever it owes or is owed; a marked account's too.
#[test]
fn t20_y4_the_least_value_of_a_covered_account_counts_what_it_owes_as_coins() {
    let w = world();
    let base = seeded(&w);
    let owing = Account { a_margin: KAS1, b_margin: 75 * KAS1 + NOTE_MIN, ..cov(&w, &base, &[opt(&w, 4, 10, P10 / 10 * 11)], KAS1).s };
    assert_eq!(AObj::Account(owing.clone()).least_value(), KAS1, "Y4 is closed: an account that owes holds its coins");
    assert_eq!(AObj::Marked(kpf_protocol::covered::Marked(owing.clone())).least_value(), KAS1);
    let credit = Account { a_margin: 46 * KAS1, b_margin: -15 * KAS1, ..owing };
    assert_eq!(AObj::Account(credit).least_value(), 46 * KAS1, "Y4 is closed: an account that is owed holds its coins");
}

/// Y6, open, low (engine). A note of an offer says the hash of a state, and a state names no output: two accounts
/// of one user in one state (a clearing party's stock of round sizes: the same legs, coins and times, offered in
/// one block) have one hash. The user offers the first for 7 KAS and the second for 9; then it offers the first
/// again for 10, which by 15.13 leaves the note of 7 "of no account". The note of 7 takes the second.
#[test]
fn t20_y6_the_note_of_an_account_that_changed_takes_another_account_of_the_same_state() {
    let w = world();
    let base = seeded(&w);
    let l1 = fleg(&w, 0, 10, LONG, P10);
    let shard = live(&base, base.s.booked(&l1).unwrap().booked(&l1).unwrap());
    let first = cov(&w, &shard, &[l1], 20 * KAS1);
    let second = OLive { op: op(82), ..first.clone() };
    let script = w.script("KpfTOffer");
    let offer = |a: &OLive<Account>, price: i64, n: u8| {
        let ff = [fund(xk(&w.f), n)];
        let (b, offered, note) = account_offer(&w.lib, a, &script, price * KAS1, w.payer(&w.f, &ff)).unwrap();
        let sg = signed("Y6: an account offered", &b, &w.keys);
        (nth(&sg, 0, offered, a.daa + 10), nth(&sg, 2, note, a.daa + 10))
    };
    let (first1, note7) = offer(&first, 7, 36);
    let (second1, note9) = offer(&second, 9, 37);
    assert!(first1.op != second1.op && first1.s.hash() == second1.s.hash() && note7.s.hash() != note9.s.hash());
    // The first is offered again, for 10: the note of 7 is not of the first account any more.
    let again = OLive { daa: first1.s.expiry as u64, ..first1.clone() };
    let (first2, _) = offer(&again, 10, 39);
    let coin = [KeyUtxo { daa: second1.s.expiry as u64, ..fund(xk(&w.f), 38) }];
    assert!(offer_take(&w.lib, &first2, &note7, &script, xk(&w.f), w.payer(&w.f, &coin)).is_err(), "the note of 7 is not of the first account as it is");
    // It takes the second, which its user offered for 9.
    let (b, _) = offer_take(&w.lib, &second1, &note7, &script, xk(&w.f), w.payer(&w.f, &coin)).unwrap();
    let sg = signed("Y6: the second account taken by the first one's note", &b, &w.keys);
    let to_user: Vec<u64> = sg.tx.outputs.iter().filter(|o| o.script_public_key == p2pk_spk(&xk(&w.w))).map(|o| o.value).collect();
    assert_eq!(to_user, vec![(7 * KAS1 + NOTE_MIN) as u64], "Y6 is open: the account offered for 9 KAS is taken for 7 by the note of another account, which its user had left by offering that one again");
}
