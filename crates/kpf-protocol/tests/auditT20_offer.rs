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

/// Y1, open, high (engine). `KpfTOffer.take` pays the user "in the last output", wherever its account stands among
/// the inputs; every other script of the family pays at the place `outputs - 1 - 4j` of its object at the input j,
/// which for an object at the input 0 is the last output too. One transaction, of anyone's: the note of the rest
/// that another shard owes the same key is paid (`KpfTRest`, the shard at the input 0), and the offered account is
/// taken (`KpfTOffer.take`, the account at the input 3). One output of 7.2 KAS to the user's key is the 5 KAS the
/// other shard owed it and the 7.2 KAS of the offer: the user is paid 7.2 for 12.2, and whoever takes the account
/// has it for 2.2 KAS of its own.
#[test]
fn t20_y1_one_last_output_pays_the_price_of_a_taken_account_and_a_note_of_the_rest_of_another_shard() {
    let w = world();
    let base = seeded(&w);
    let l1 = fleg(&w, 0, 10, LONG, P10);
    let shard = live(&base, base.s.booked(&l1).unwrap());
    let a1 = cov(&w, &shard, &[l1], 20 * KAS1);
    let script = w.script("KpfTOffer");
    let ff = [fund(xk(&w.f), 36)];
    // The user offers its account for 7 KAS (engine).
    let (b, offered, offer) = account_offer(&w.lib, &a1, &script, 7 * KAS1, w.payer(&w.f, &ff)).unwrap();
    let sg = signed("Y1: an account offered", &b, &w.keys);
    let landed = a1.daa + 10;
    let (acct, note) = (nth(&sg, 0, offered.clone(), landed), nth(&sg, 2, offer, landed));
    let coin = [KeyUtxo { daa: offered.expiry as u64, ..fund(xk(&w.f), 38) }];
    let (take, mine) = offer_take(&w.lib, &acct, &note, &script, xk(&w.f), w.payer(&w.f, &coin)).unwrap();
    let alone = signed("Y1: the account taken alone", &take, &w.keys);
    let to_user = |sg: &OSigned| -> Vec<u64> { sg.tx.outputs.iter().filter(|o| o.script_public_key == p2pk_spk(&xk(&w.w))).map(|o| o.value).collect() };
    assert_eq!(to_user(&alone), vec![(7 * KAS1 + NOTE_MIN) as u64]);
    // Another shard, under another id, owes the same key 5 KAS by a note of the rest, which anyone pays (engine).
    let other = shard_of(&w, &[0x6e; 32], 0x74, 13);
    let other = OLive { s: Shard { owed: 5 * KAS1, ..other.s }, ..other };
    assert!(other.s.sid != shard.s.sid && other.id != shard.id);
    let r = Rest { sid: other.s.sid, key: xk(&w.w), amount: 5 * KAS1 };
    let rnote = OLive { s: r, value: r.value() as u64, id: other.id, op: op(14), daa: 6_100 };
    let (rest, next, left) = rest_apply(&w.lib, &other, &rnote, &w.script("KpfTRest"), w.payer(&w.f, &ff)).unwrap();
    assert!(left.is_none() && next.held == other.s.held - 5 * KAS1);
    assert_eq!(to_user(&signed("Y1: the note of the rest paid alone", &rest, &w.keys)), vec![5 * KAS1 as u64]);
    // Both in one transaction. Inputs: 0 the other shard, 1 KpfTRest, 2 the note of the rest, 3 the account,
    // 4 KpfTOffer, 5 the offer's note, 6 the taker's coin. Outputs: 0 the other shard, 1 KpfTRest, 2 the account,
    // 3 a filler, 4 KpfTOffer, 5 the change, 6 a filler, 7 the one payment to the user's key.
    let mut m = take.clone();
    m.tx.inputs = [&rest.tx.inputs[..3], &take.tx.inputs[..4]].concat();
    m.entries = [&rest.entries[..3], &take.entries[..4]].concat();
    m.plans = [&rest.plans[..3], &take.plans[..4]].concat();
    m.input_labels = [&rest.input_labels[..3], &take.input_labels[..4]].concat();
    *args_of(&mut m, 3) = vec![iv(4), iv(0)];
    *args_of(&mut m, 5) = vec![iv(4), iv(1)];
    let a = args_of(&mut m, 4);
    a[0] = who(3, 5, 5);
    a[7] = iv(6);
    let filler = kaspa_consensus_core::tx::TransactionOutput { value: KAS1 as u64, script_public_key: p2pk_spk(&xk(&w.f)), covenant: None };
    let mut account_out = take.tx.outputs[0].clone();
    account_out.covenant.as_mut().expect("under the account's id").authorizing_input = 3;
    let mut offer_copy = take.tx.outputs[1].clone();
    offer_copy.covenant.as_mut().expect("under the library's id").authorizing_input = 4;
    let change = kaspa_consensus_core::tx::TransactionOutput { value: 0, ..filler.clone() };
    let pay = kaspa_consensus_core::tx::TransactionOutput { value: (7 * KAS1 + NOTE_MIN) as u64, script_public_key: p2pk_spk(&xk(&w.w)), covenant: None };
    m.tx.outputs = vec![rest.tx.outputs[0].clone(), rest.tx.outputs[1].clone(), account_out, filler.clone(), offer_copy, change, filler, pay];
    m.output_labels = ["shard", "KpfTRest", "account", "filler", "KpfTOffer", "change", "filler", "the one payment"].iter().map(|s| s.to_string()).collect();
    m.created = vec![];
    m.change = Some(5);
    let both = signed("Y1: the note of the rest paid and the account taken in one transaction", &m, &w.keys);
    assert_eq!(both.tx.outputs[2].script_public_key, hash_spk(&w.lib, &mine.hash()), "the account is the taker's");
    assert_eq!(both.tx.outputs[0].script_public_key, hash_spk(&w.lib, &next.hash()), "the other shard owes the key nothing more");
    assert_eq!(both.tx.outputs[0].value, other.value - 5 * KAS1 as u64, "and holds 5 KAS less");
    assert_eq!(to_user(&both), vec![(7 * KAS1 + NOTE_MIN) as u64], "Y1 is open: the user's key is paid 7.2 KAS once for the 7.2 KAS of its offer and the 5 KAS another shard owed it");
    // (A sompi less in that output is refused: it is the larger of the two that is asked, not their sum.)
    let mut t = m.clone();
    t.tx.outputs[7].value -= 1;
    assert!(!accepted(&t, &w.keys));
}

/// Y2, open, medium (engine for each step; that the call is stated with a time before the day, within a lateness
/// after it, is by reading). The fix of X9 holds what an ended leg gained as a number below nothing where the
/// account's owed is written, while another ended option leg is left; `KpfTCStep` takes no account whose owed is
/// below nothing, and under a call `KpfTDayLeg` takes no leg of a day after the call's time. A shard that is not
/// called holds 20 KAS; an account that landed after the day has a call held and a call written, both ended. The
/// held one is ended first: 20 KAS into the account, 15 held as a credit. Then the shard is called with a time
/// ten before the day: the written leg is one a step takes (its day is after the call's time), no step takes the
/// account, and no end takes the leg. Its row keeps its units, and a called shard pays no claim and ends no call
/// while a row has a unit (`KpfTCallPay`).
#[test]
fn t20_y2_an_account_that_holds_a_credit_and_a_leg_of_a_day_after_a_calls_time_is_left_by_no_script() {
    let w = world();
    let base = seeded(&w);
    let h = w.head();
    let (p9, p11, p15) = (P10 / 10 * 9, P10 / 10 * 11, P10 / 10 * 15);
    let key = |strike: i64| Key { market: h.key.market, day: DAY, of: OF_CALLS, strike };
    let (held11, written9) = (opt(&w, 3, 10, p11), opt(&w, 4, 10, p9));
    let (s1, b1) = base.s.row_in(&Books::opened(), key(p11), h.scale, h.price_max, 0, 1, Some(2)).unwrap();
    let (s2, b2) = s1.row_in(&b1, key(p9), h.scale, h.price_max, 0, 3, None).unwrap();
    let (s3, b3) = Shard { held: 100_000 * KAS1, expiry: 0, ..s2 }.entered_d(&b2, &held11, 6_000).unwrap();
    let (s4, b4) = Shard { expiry: 0, ..s3 }.entered_d(&b3, &written9, 6_000).unwrap();
    let (s5, b5, _) = Shard { held: 20 * KAS1, expiry: 0, ..s4 }.day_in(&b4, h.key.market, DAY, Some(p15)).unwrap();
    let shard = live(&base, s5);
    let f = [fund(xk(&w.f), 36)];
    let script = w.script("KpfTDayLeg");
    // (The account's output landed after the day: both legs are ended ones by its clock.)
    let acct = OLive { daa: 6_450, ..cov(&w, &shard, &[held11, written9], 26 * KAS1) };
    let (b, n1, bk1, a1, d1, c1) = day_end(&w.lib, &shard, &b5, &acct, 0, &script, w.payer(&w.f, &f)).unwrap();
    signed("Y2: the held call ended first, the shard not called", &b, &w.keys);
    assert_eq!((d1, a1.a_margin, a1.b_margin, c1, n1.held, n1.owed - s5.owed), (20 * KAS1, 46 * KAS1, -15 * KAS1, None, 0, 15 * KAS1), "the shard's 20 KAS into the account, 15 a credit held in it");
    // The shard is called at a time before the day (the model's call, as the T19 tests make one).
    let ctime = DAY - 10;
    let (shard_c, call) = called(&base, &n1, &bk1, ctime, P10);
    let acct1 = OLive { s: a1.clone(), value: a1.a_margin as u64, id: shard.id, op: op(81), daa: 6_600 };
    // No end: the model refuses, and the end as a call of the day's time would have it is refused at the engine.
    assert!(day_end(&w.lib, &shard_c, &bk1, &acct1, 0, &script, w.payer(&w.f, &f)).is_err(), "the model ends no leg of a day after the call's time");
    let (n_l, _, a_l, d_l, c_l) = Shard { called: DAY, ..shard_c.s }.day_end(&bk1, &acct1.s, 0, acct1.value as i64, acct1.daa as i64).unwrap();
    let t = day_end_as(&w.lib, &shard_c, &bk1, &acct1, 0, Shard { called: ctime, ..n_l }, &a_l, d_l, c_l, &script, w.payer(&w.f, &f));
    assert!(t.is_err() || !accepted(&t.unwrap(), &w.keys), "the engine ends no leg of a day after the call's time");
    // No step: the model has none for an account whose owed is below nothing; the same account owing nothing is
    // stepped (engine), and that step run over the account as it is, is refused (engine).
    let step = w.script("KpfTCStep");
    let direct = call_step(&w.lib, &acct1, &acct1.s, None, &call, &step, w.payer(&w.f, &f));
    assert!(direct.is_err() || !accepted(&direct.unwrap().0, &w.keys), "Y2 is open: no step takes the account that holds a credit");
    let zero = Account { b_margin: 0, ..a1.clone() };
    let acct0 = OLive { s: zero.clone(), ..acct1.clone() };
    let (b0, st) = call_step(&w.lib, &acct0, &zero, None, &call, &step, w.payer(&w.f, &f)).expect("the same account owing nothing is stepped");
    signed("Y2: the same account, owing nothing, stepped under the call", &b0, &w.keys);
    let forced = call_step_as(&w.lib, &acct1, &acct1.s, None, &call, &st, &step, w.payer(&w.f, &f));
    assert!(forced.is_err() || !accepted(&forced.unwrap(), &w.keys), "Y2 is open: the step of the account owing nothing is refused over the account that holds a credit");
    // The row of the written leg keeps its ten units: the called shard's sum of dated units is not nothing.
    assert!(shard_c.s.dgross > 0, "Y2 is open: a row of the called shard keeps a unit that no script takes out");
}

/// Y3, open, low to medium (engine, both orders). What is left of X9. Under a call an account of 26 KAS has a call
/// held that gained 35 and a call written that lost 50, both ended. The gain first: it is held as a credit, the
/// loss takes it first and 15 KAS of the coins: the user has 11 KAS of coins and no claim. The loss first: the
/// coins pay 25.8 into the called shard and 24.2 are owed; then the gain is set off and 10.8 KAS are a claim on
/// the called shard, which pays claims at a share. Anyone ends a leg, in the order it likes.
#[test]
fn t20_y3_under_a_call_the_order_of_two_ended_legs_decides_between_coins_and_a_claim() {
    let w = world();
    let base = seeded(&w);
    let h = w.head();
    let (p9, p11, p15) = (P10 / 10 * 9, P10 / 10 * 11, P10 / 10 * 15);
    let key = |strike: i64| Key { market: h.key.market, day: DAY, of: OF_CALLS, strike };
    let (held11, written9) = (opt(&w, 3, 10, p11), opt(&w, 4, 10, p9));
    let (s1, b1) = base.s.row_in(&Books::opened(), key(p11), h.scale, h.price_max, 0, 1, Some(2)).unwrap();
    let (s2, b2) = s1.row_in(&b1, key(p9), h.scale, h.price_max, 0, 3, None).unwrap();
    let (s3, b3) = Shard { held: 100_000 * KAS1, expiry: 0, ..s2 }.entered_d(&b2, &held11, 6_000).unwrap();
    let (s4, b4) = Shard { expiry: 0, ..s3 }.entered_d(&b3, &written9, 6_000).unwrap();
    let (s5, b5, _) = Shard { held: 40 * KAS1, expiry: 0, called: 6_450, ..s4 }.day_in(&b4, h.key.market, DAY, Some(p15)).unwrap();
    let shard = live(&base, s5);
    let f = [fund(xk(&w.f), 36)];
    let script = w.script("KpfTDayLeg");
    let acct = cov(&w, &shard, &[held11, written9], 26 * KAS1);
    let run = |first: usize| {
        let (b, n1, bk1, a1, _, c1) = day_end(&w.lib, &shard, &b5, &acct, first, &script, w.payer(&w.f, &f)).unwrap();
        signed("Y3: the first ended leg", &b, &w.keys);
        assert!(c1.is_none());
        let acct1 = OLive { s: a1.clone(), value: a1.a_margin as u64, id: shard.id, op: op(81), daa: 6_600 };
        let (b, n2, _, a2, _, c2) = day_end(&w.lib, &live(&base, n1), &bk1, &acct1, 0, &script, w.payer(&w.f, &f)).unwrap();
        signed("Y3: the second ended leg", &b, &w.keys);
        (a2.a_margin, a2.b_margin, c2.map(|c| c.amount1), n2.held - s5.held, n2.owed - s5.owed)
    };
    let gain_first = run(0);
    let loss_first = run(1);
    assert_eq!(gain_first, (11 * KAS1, 0, None, 15 * KAS1, 0), "the gain first: 11 KAS of coins, no claim");
    assert_eq!(loss_first, (NOTE_MIN, 0, Some(11 * KAS1 - NOTE_MIN), 26 * KAS1 - NOTE_MIN, 11 * KAS1 - NOTE_MIN), "Y3 is open: the loss first: 0.2 KAS of coins and a claim of 10.8 KAS on a called shard");
}

/// Y4, open, medium (the number by running; the refusal by reading `acmds.rs`, `aload_at`). The command line loads
/// an object's file only where its output holds `AObj::least_value` at the least, which for an account is its
/// coins and what it owes. A covered account that owes holds its coins and no more (`KpfTDayLeg`, `KpfTCStep`): its
/// file is refused by every command (`acct-day-end`, `acct-call-step`, ...), so what X10 fixed is not reached from
/// the command line. And one that holds a credit (below nothing: X9) is loaded with its output holding that much
/// less than its coins.
#[test]
fn t20_y4_the_least_value_of_a_covered_account_counts_what_it_owes_as_coins() {
    let w = world();
    let base = seeded(&w);
    let owing = Account { a_margin: KAS1, b_margin: 75 * KAS1 + NOTE_MIN, ..cov(&w, &base, &[opt(&w, 4, 10, P10 / 10 * 11)], KAS1).s };
    assert_eq!(AObj::Account(owing.clone()).least_value(), 76 * KAS1 + NOTE_MIN, "Y4 is open: an account that holds its 1 KAS of coins and owes 75.2 is said to hold 76.2 at the least");
    let credit = Account { a_margin: 46 * KAS1, b_margin: -15 * KAS1, ..owing };
    assert_eq!(AObj::Account(credit).least_value(), 31 * KAS1, "Y4 is open: an account of 46 KAS of coins that holds a credit of 15 is taken as whole with 31 KAS in its output");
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
