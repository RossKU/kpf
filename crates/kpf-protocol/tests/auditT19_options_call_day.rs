//! Review T19: options under a call and at their day (docs 17.8j, steps C and D). The reviewer's tests: each test of
//! an open finding passes while the defect stands. The helpers are `thin_draw.rs`'s. Every transaction named
//! "engine" is built, signed and run through `verify::verify`; what is said of the model alone is marked so.

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::books::{Books, Key, OF_CALLS};
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::cross::{XLeg, XTerms};
use kpf_protocol::oracle_build::{OBuilt, OLive, OSigned};
use kpf_protocol::reserve::{trace_dated_point, Draw, RowHead, Shard, ShardRow, Traced, CALL_HOLD, KIND_CALL, NOTE_MIN, NOTE_STEP, SHARD_CARRIER};
use kpf_protocol::thin::{Account, Out, Outs, Stated, KIND_DRAW};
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
    /// A statement stated on the shard (its bytes `said`), landed at 6,510.
    fn stated(&self, shard: &OLive<Shard>, st: &Stated, said: &[u8]) -> OLive<Stated> {
        let who = if st.claimer == xk(&self.c) { &self.c } else { &self.w };
        let f = [fund(xk(who), 30)];
        let s = &shard.s;
        let b = state_raw(&self.lib, shard, &s.fixed_hash(), &s.moving(), st, said, s.form(), &self.script("KpfTChange"), self.payer(who, &f)).unwrap();
        let sg = b.sign(&self.keys).expect("stated");
        let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
        assert!(v.is_ok(), "the statement is stated: {:?}", v.errors());
        nth(&sg, 0, *st, 6_510)
    }
    fn pointed(&self, st: &OLive<Stated>, point: i64) -> OLive<kpf_protocol::thin::Pointed> {
        let f = [fund(xk(&self.w), 31)];
        let (b, q) = point_dispute(&self.lib, st, &self.script("KpfTPoint"), xk(&self.w), point, self.payer(&self.w, &f)).unwrap();
        let s = b.sign(&self.keys).expect("pointed");
        assert!(kpf_protocol::verify::verify(&s.tx, &s.entries).is_ok());
        nth(&s, 0, q, 6_520)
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

/// A shard of no leg whose id is what an entry holds it to (`thin_draw.rs`'s `seeded`).
fn seeded(w: &World) -> OLive<Shard> {
    let s = Shard { t: w.terms(), rows: [ShardRow::EMPTY; 4].into(), owner: xk(&w.c), held: 100 * KAS1, expiry: 0, dispute_daa: 50, bond_bps: 1_000, sid: [0x5d; 32], basis: 0, called: 0, owed: 0, claims: Default::default(), root: Shard::root_opened(), dgross: 0 }.seeded(&SEED, &w.markets[0].committee_id);
    let sid = kpf_protocol::reserve::shard_sid(&SEED, &w.markets[0].committee_id, &s.terms(), &s.moving()[93..120]);
    OLive { s: Shard { sid, ..s }, value: (s.held + SHARD_CARRIER) as u64, id: Some(Hash::from_bytes([0x73; 32])), op: op(12), daa: 6_100 }
}
fn live(base: &OLive<Shard>, s: Shard) -> OLive<Shard> {
    OLive { s, value: (s.held + SHARD_CARRIER) as u64, ..base.clone() }
}
fn cov(w: &World, shard: &OLive<Shard>, legs: &[XLeg], coins: i64) -> OLive<Account> {
    let s = Account { t: w.terms(), legs: legs.to_vec(), a_key: xk(&w.w), b_key: xk(&w.c), a_margin: coins, b_margin: 0, expiry: 0, dispute_daa: 50, bond_bps: 1_000, a_min_counter: legs.len() as i64, b_min_counter: 0, shard: Some(shard.s.sid) };
    OLive { s, value: coins as u64, id: shard.id, op: op(80), daa: 6_100 }
}
/// A call of `units` at `strike`, of the day 6,400, entered at 10 at the time 6,000 with a premium of half a KAS a
/// unit: `way` 3 held, 4 written.
fn opt(w: &World, way: i64, units: i64, strike: i64) -> XLeg {
    let m = &w.markets[0];
    XLeg { market: m.id(), committee: kpf_protocol::covered::leg_more(6_000, DAY, strike, KAS1 / 2), scale: m.p.scale, price_max: m.p.price_max, size: units * m.p.scale, dir: way, entry: P10 }
}
/// The shard that holds `held` with the series listed and the call held by one account and written by another;
/// its books; the two legs.
fn pair(w: &World, base: &OLive<Shard>, units: i64, strike: i64, held: i64) -> (Shard, Books, XLeg, XLeg) {
    let h = w.head();
    let key = Key { market: h.key.market, day: DAY, of: OF_CALLS, strike };
    let (hc, wc) = (opt(w, 3, units, strike), opt(w, 4, units, strike));
    let (s1, b1) = base.s.row_in(&Books::opened(), key, h.scale, h.price_max, 0, 1, Some(2)).unwrap();
    // (The entries are made while the shard holds much: the row's gate. What it holds after is `held`.)
    let (s3, b3) = Shard { held: 100_000 * KAS1, expiry: 0, ..s1 }.entered_d(&b1, &hc, 6_000).unwrap();
    let (s4, b4) = Shard { expiry: 0, ..s3 }.entered_d(&b3, &wc, 6_000).unwrap();
    (Shard { held, expiry: 0, ..s4 }, b4, hc, wc)
}
/// A draw or a call stated on the shard over the trace `t` (the T17 audit's `statement`).
fn statement(w: &World, shard: &OLive<Shard>, call: bool, t: &Traced) -> Stated {
    let s = &shard.s;
    let held = shard.value as i64;
    let claimer = if call { xk(&w.w) } else { s.owner };
    let draw_outs = |amount: i64| Outs::of(&[Out { key: false, to: s.drawn(amount, T0).hash(), value: held - amount }, Out { key: true, to: s.owner, value: amount }]);
    let outs = if call { s.call_trace_outs(t, &claimer, T0, held).or_else(|| draw_outs(KAS1)) } else { draw_outs(t.amount).or_else(|| draw_outs(KAS1)) }.expect("outputs");
    Stated { position: s.hash(), window: s.dispute_daa, late: s.t.late_daa, kind: if call { KIND_CALL } else { KIND_DRAW }, t0: T0, arg: t.arg(), outs, bond: if call { s.call_bond() } else { s.bond() }, claimer, held }
}
/// Every dated row's point of the stated trace is answered right at the engine, and wrong by nobody.
fn dated_rows_right(w: &World, what: &str, live_st: &OLive<Stated>, s: &Shard, b: &Books, t: &Traced) {
    let f = [fund(xk(&w.w), 32)];
    for k in 1..=t.dated.len() as i64 + 1 {
        let q = w.pointed(live_st, trace_dated_point(k as usize));
        let (bb, right) = shard_row_d(&w.lib, &q, s, b, t, k, &w.script("KpfTShardRowD"), xk(&w.w), w.payer(&w.w, &f), None).unwrap();
        assert!(right, "{what}: the dated row {k}");
        signed(&format!("{what}: the dated row {k} answered right"), &bb, &w.keys);
        let forced = shard_row_d(&w.lib, &q, s, b, t, k, &w.script("KpfTShardRowD"), xk(&w.w), w.payer(&w.w, &f), Some(false));
        assert!(forced.is_err() || !accepted(&forced.unwrap().0, &w.keys), "{what}: the dated row {k} answered wrong");
    }
}
fn prices(p: i64) -> Draw {
    Draw { amount: 0, prices: [p, 0, 0, 0].into() }
}

/// X1 (engine, and the model for what a draw would say). A call at 11 of ten units is held by one account and
/// written by another: nothing to the shard, which holds 20 KAS. Its day's leaf says 10: the option ended worth
/// nothing. The written leg is ended at the day's price (`KpfTDayLeg`): it pays nothing and keeps its premium. The
/// held leg is not ended. The price goes to 14. By its day's leaf the shard owes that row nothing (a draw of half
/// of what it holds is the rule's), yet a call's trace counts the ended row as of a day to come: the shard is
/// called, the call stands at every point of its dated rows and at its end, no leg is ended while it stands, and
/// the step takes the held leg at 14: a claim of the first class of 30 KAS, and no premium paid.
#[test]
fn t19_x1_one_leg_of_a_pair_ends_at_its_days_price_and_the_other_is_a_claim_at_the_calls() {
    let w = world();
    let base = seeded(&w);
    let h = w.head();
    let (p11, p14) = (P10 / 10 * 11, P10 / 10 * 14);
    let k11 = Key { market: h.key.market, day: DAY, of: OF_CALLS, strike: p11 };
    let (s4, b4, held_call, written_call) = pair(&w, &base, 10, p11, 20 * KAS1);
    let f = [fund(xk(&w.f), 36)];
    // The day's leaf: 10. The written leg ends there: nothing paid, its premium its own.
    let (s5, b5, _) = s4.day_in(&b4, h.key.market, DAY, Some(P10)).unwrap();
    let shard = live(&base, s5);
    let acct_b = cov(&w, &shard, &[written_call], 40 * KAS1);
    let (b, next, after, acct_b2, delta) = day_end(&w.lib, &shard, &b5, &acct_b, 0, &w.script("KpfTDayLeg"), w.payer(&w.f, &f)).unwrap();
    let sg = signed("X1: the written call ended at its day's price", &b, &w.keys);
    assert_eq!((delta, acct_b2.a_margin, next.held, after.row(&k11).unwrap().net, after.row(&k11).unwrap().gross), (0, 40 * KAS1, 20 * KAS1, -10 * h.scale, 10 * h.scale));
    let shard2 = nth(&sg, 0, next, 6_450);
    // (The model.) By its day's leaf the row owes nothing: the owner's draw of 10 of the 20 KAS is the rule's.
    let td = next.traced_with(&after, &Draw { amount: 10 * KAS1, ..prices(p14) }, false, T0).expect("a draw's trace");
    assert_eq!(next.draw_trace_end_judged(&td, &next.owner, T0), Some(true), "by its day's leaf the shard is above its requirement");
    // A call at 14 counts the ended row as of a day to come: the shard is called.
    let tc = next.traced_with(&after, &prices(p14), true, T0).expect("a call's trace");
    let (due, pay) = next.call_trace_end_judged(&tc, T0, shard2.value as i64).expect("a verdict");
    assert!(due, "X1 is open: a shard that owes its ended row nothing by its day's leaf is called over that row at the call's price");
    let st = statement(&w, &shard2, true, &tc);
    let live_st = w.stated(&shard2, &st, &tc.said());
    dated_rows_right(&w, "X1: the call", &live_st, &next, &after, &tc);
    let q = w.pointed(&live_st, 0);
    let f2 = [fund(xk(&w.w), 32)];
    let take = |v: bool| call_end_t(&w.lib, &q, &next, &tc, &w.script("KpfTCallEnd"), xk(&w.w), w.payer(&w.w, &f2), Some(v)).is_ok_and(|(bb, _)| accepted(&bb, &w.keys));
    assert_eq!((take(true), take(false)), (true, false), "X1 is open: the engine takes the call's end as right");
    // (By reading, not run: while the call stands the shard is an object of another state, which `KpfTDayLeg`
    // does not spend, lines 198 and 221; and it takes no leg out of a called shard, line 203.)
    let acct_a = cov(&w, &shard2, &[held_call], 6 * KAS1);
    // (Not under a statement, the same leg is ended, and pays its premium: 5 KAS.)
    let (b, _, _, a_end, d_end) = day_end(&w.lib, &shard2, &after, &acct_a, 0, &w.script("KpfTDayLeg"), w.payer(&w.f, &f)).unwrap();
    signed("X1: (were the shard not under a call) the held call ended at its day's price", &b, &w.keys);
    assert_eq!((d_end, a_end.a_margin), (-5 * KAS1, KAS1));
    // The shard called at 14: the step takes the held leg there.
    let (called_s, call_s) = next.called_at_with(&after, [p14, 0, 0, 0], T0, pay);
    let shard_c = OLive { s: called_s, value: (called_s.held + SHARD_CARRIER) as u64, ..base.clone() };
    let call = OLive { s: call_s, value: CALL_HOLD as u64, id: base.id, op: op(91), daa: 6_600 };
    let acct_a = cov(&w, &shard_c, &[held_call], 6 * KAS1);
    let (b, step_a) = call_step(&w.lib, &acct_a, &acct_a.s, None, &call, &w.script("KpfTCStep"), w.payer(&w.f, &f)).unwrap();
    let sg = signed("X1: the ended held call stepped at the call's price", &b, &w.keys);
    assert_eq!((step_a.note.asked, step_a.young, step_a.pay), (30 * KAS1, 0, 0), "X1 is open: the leg that ended worth nothing asks 30 KAS, and pays no premium");
    let note_a = nth(&sg, 2, step_a.note.clone(), 6_700);
    let (b, after_a, _, claim) = left_apply_dc(&w.lib, &shard_c, &after, &note_a, NOTE_STEP, step_a.young, &w.script("KpfTLeftDC"), w.payer(&w.f, &f)).unwrap();
    signed("X1: its note applied to the called shard", &b, &w.keys);
    let claim = claim.expect("a claim");
    assert_eq!((claim.amount1, claim.amount2, after_a.owed, after_a.dgross), (30 * KAS1, 0, 30 * KAS1, 0), "X1 is open: a claim of the first class of 30 KAS on a shard that holds {}", after_a.held);
    // (The written leg, had it not been ended first, would have paid the 30 under the same call.)
    let acct_b = cov(&w, &shard_c, &[written_call], 40 * KAS1);
    let (_, step_b) = call_step(&w.lib, &acct_b, &acct_b.s, None, &call, &w.script("KpfTCStep"), w.payer(&w.f, &f)).unwrap();
    assert_eq!(step_b.pay, 30 * KAS1);
    println!("X1: the pair paid the shard 0 and asks it 30 KAS; the shard held {} sompi", next.held);
}

/// X2 (engine for the end of the leg and the call's end; the model for the draw). The day's leaf says 15: the held
/// call gained 40 KAS and owes 5 of premium; the account that wrote it holds 5 KAS, pays 4.8 and owes the rest. The
/// shard holds 24.8: the held leg is not ended (nothing of what it gained is paid, and no note of the rest is
/// written). The price is back at 10: a call's trace counts the ended row at 10, where it is worth nothing, and the
/// call is answered wrong. A draw is wrong too. The account states nothing: nothing leaves this state.
#[test]
fn t19_x2_a_leg_that_gained_more_than_its_shard_holds_is_not_ended_and_its_shard_is_not_called() {
    let w = world();
    let base = seeded(&w);
    let h = w.head();
    let (p11, p15) = (P10 / 10 * 11, P10 / 10 * 15);
    let (s4, b4, held_call, written_call) = pair(&w, &base, 10, p11, 20 * KAS1);
    let f = [fund(xk(&w.f), 36)];
    let script = w.script("KpfTDayLeg");
    let (s5, b5, _) = s4.day_in(&b4, h.key.market, DAY, Some(p15)).unwrap();
    let shard = live(&base, s5);
    let poor = cov(&w, &shard, &[written_call], 5 * KAS1);
    let (b, next, after, poor2, delta) = day_end(&w.lib, &shard, &b5, &poor, 0, &script, w.payer(&w.f, &f)).unwrap();
    let sg = signed("X2: the written call of an account of 5 KAS ended", &b, &w.keys);
    assert_eq!((delta, poor2.b_margin, next.held), (-(5 * KAS1 - NOTE_MIN), 40 * KAS1 - (5 * KAS1 - NOTE_MIN), 25 * KAS1 - NOTE_MIN));
    let shard2 = nth(&sg, 0, next, 6_450);
    // The held leg gained 35 KAS net: the shard holds 24.8, and the leg is not ended, nor paid in part.
    let acct_a = cov(&w, &shard2, &[held_call], 6 * KAS1);
    assert!(day_end(&w.lib, &shard2, &after, &acct_a, 0, &script, w.payer(&w.f, &f)).is_err(), "the model ends no leg the shard does not hold the gain of");
    let (n_r, _, a_r, d_r) = Shard { held: 100 * KAS1, ..next }.day_end(&after, &acct_a.s, 0, acct_a.value as i64, acct_a.daa as i64).unwrap();
    assert_eq!(d_r, 35 * KAS1);
    let part = day_end_as(&w.lib, &shard2, &after, &acct_a, 0, Shard { held: 0, ..n_r }, &Account { a_margin: acct_a.s.a_margin + next.held, ..a_r.clone() }, next.held, &script, w.payer(&w.f, &f));
    assert!(part.is_err() || !accepted(&part.unwrap(), &w.keys), "X2 is open: the leg is not ended with what the shard holds paid");
    // A call at 10: the ended row is counted there, worth nothing, and the call is answered wrong.
    let tc = next.traced_with(&after, &prices(P10), true, T0).expect("a call's trace");
    assert_eq!(next.call_trace_end_judged(&tc, T0, shard2.value as i64).map(|x| x.0), Some(false), "X2 is open: the shard that owes 35 KAS and holds 24.8 is not called at 10");
    let live_st = w.stated(&shard2, &statement(&w, &shard2, true, &tc), &tc.said());
    let q = w.pointed(&live_st, 0);
    let f2 = [fund(xk(&w.w), 32)];
    let (bb, right) = call_end_t(&w.lib, &q, &next, &tc, &w.script("KpfTCallEnd"), xk(&w.w), w.payer(&w.w, &f2), None).unwrap();
    assert!(!right && accepted(&bb, &w.keys), "X2 is open: the engine answers the call's end wrong");
    // (The model.) A draw counts the row by its leaf: wrong. And at 15 the call is the rule's: the leg is then
    // stepped at whatever the call's price is.
    let td = next.traced_with(&after, &Draw { amount: KAS1, ..prices(P10) }, false, T0).expect("a draw's trace");
    assert_eq!(next.draw_trace_end_judged(&td, &next.owner, T0), Some(false));
    let t15 = next.traced_with(&after, &prices(p15), true, T0).unwrap();
    println!("X2: the call due at 15: {:?}; at 12: {:?}", next.call_trace_end_judged(&t15, T0, shard2.value as i64), next.call_trace_end_judged(&next.traced_with(&after, &prices(P10 / 10 * 12), true, T0).unwrap(), T0, shard2.value as i64));
}

/// X3 (the model for the draw's end and what follows; engine for the dated rows and the end of the draw). The pair
/// of X2 with both legs in the row, the shard holding 50 KAS, the leaf written with 15. Before the day the row asks
/// the rate on its gross. From the day it asks nothing (the row's net is nothing, and an ended row adds nothing to
/// the gross's worth): the owner draws all 50. Then the written leg pays 4.8 of the 40 it lost, and the held leg,
/// which gained 35, is not ended.
#[test]
fn t19_x3_a_draw_takes_all_a_shard_holds_while_the_legs_of_an_ended_row_are_not_ended() {
    let w = world();
    let base = seeded(&w);
    let h = w.head();
    let (p11, p15) = (P10 / 10 * 11, P10 / 10 * 15);
    let (s4, b4, held_call, written_call) = pair(&w, &base, 10, p11, 50 * KAS1);
    // (Before the day, at 6,300: what a draw may take.)
    let before = (0..=50).rev().find(|a| s4.traced_with(&b4, &Draw { amount: a * KAS1, ..prices(p15) }, false, 6_300).is_some_and(|t| s4.draw_trace_end_judged(&t, &s4.owner, 6_300) == Some(true)));
    println!("X3: before the day a draw at 15 takes at most {before:?} KAS of 50");
    let (s5, b5, _) = s4.day_in(&b4, h.key.market, DAY, Some(p15)).unwrap();
    let shard = live(&base, s5);
    let t = s5.traced_with(&b5, &Draw { amount: 50 * KAS1, ..prices(p15) }, false, T0).expect("a draw's trace");
    assert_eq!(s5.draw_trace_end_judged(&t, &s5.owner, T0), Some(true), "X3 is open: the owner draws all the shard holds over a row of two legs that are not ended");
    assert!(before.is_some_and(|a| a < 50), "before the day the same draw is not the rule's");
    let st = statement(&w, &shard, false, &t);
    let live_st = w.stated(&shard, &st, &t.said());
    dated_rows_right(&w, "X3: the draw", &live_st, &s5, &b5, &t);
    let q = w.pointed(&live_st, 0);
    let f = [fund(xk(&w.c), 32)];
    let take = |v: bool| shard_end_t(&w.lib, &q, &s5, &t, &w.script("KpfTShardEnd"), xk(&w.c), w.payer(&w.c, &f), Some(v)).is_ok_and(|(bb, _)| accepted(&bb, &w.keys));
    assert_eq!((take(true), take(false)), (true, false), "X3 is open: the engine takes the draw's end as right");
    // (The model.) After the draw: the written leg pays what its account has; the held leg is not ended.
    let drawn = Shard { expiry: 0, ..s5.drawn(50 * KAS1, T0) };
    assert_eq!(drawn.held, 0);
    let poor = cov(&w, &shard, &[written_call], 5 * KAS1);
    let (n1, b1, a1, _) = drawn.day_end(&b5, &poor.s, 0, poor.value as i64, poor.daa as i64).unwrap();
    assert_eq!((n1.held, a1.b_margin), (5 * KAS1 - NOTE_MIN, 35 * KAS1 + NOTE_MIN));
    let acct_a = cov(&w, &shard, &[held_call], 6 * KAS1);
    assert!(n1.day_end(&b1, &acct_a.s, 0, acct_a.value as i64, acct_a.daa as i64).is_err(), "X3 is open: the leg that gained 35 KAS is not ended: the shard holds 4.8");
}

/// X1, with no move of the price (engine for the end of the written leg, the call's end and the step; the model for
/// the levels). A call at 5 of 1,000 units, entered at 10, held by one account and written by another; the shard
/// holds the least a draw leaves it before the day. The leaf says 10. With both legs in the row the shard is not
/// called at 10.05 (the tolerance above). The written leg is ended at 10 and pays nothing: now the row is 1,000
/// calls the clearing side wrote, which a call's trace asks the move of, and the same shard is called at 10.05, in
/// the next transaction. The step takes the held leg at 10.05: 50 KAS of the first class, and its premium of 500
/// KAS, which the owner paid the writer at the entry, is not paid.
#[test]
fn t19_x1_with_no_move_of_the_price_the_pair_takes_the_tolerance_and_the_premium() {
    let w = world();
    let base = seeded(&w);
    let h = w.head();
    let (p5, pc) = (P10 / 2, P10 + P10 / 200);
    let (s4, b4, held_call, written_call) = pair(&w, &base, 1_000, p5, 0);
    // (The model.) The least the rule lets the owner hold before the day, by a draw of a KAS at 10.
    let draws = |held: i64| {
        let s = Shard { held: held + KAS1, ..s4 };
        s.traced_with(&b4, &Draw { amount: KAS1, ..prices(P10) }, false, 6_300).is_some_and(|t| s.draw_trace_end_judged(&t, &s.owner, 6_300) == Some(true))
    };
    let least = (0..5_000).map(|k| k * KAS1).find(|x| draws(*x)).expect("a level");
    let due = |s: &Shard, b: &Books, p: i64| {
        let t = s.traced_with(b, &prices(p), true, T0).unwrap();
        s.call_trace_end_judged(&t, T0, s.held + SHARD_CARRIER).unwrap()
    };
    let (s5, b5, _) = Shard { held: least, ..s4 }.day_in(&b4, h.key.market, DAY, Some(P10)).unwrap();
    assert!(!due(&s5, &b5, pc).0 && !due(&s5, &b5, P10).0, "with both legs in the row the shard is not called");
    let shard = live(&base, s5);
    let f = [fund(xk(&w.f), 36)];
    let acct_b = cov(&w, &shard, &[written_call], 600 * KAS1);
    let (b, next, after, acct_b2, delta) = day_end(&w.lib, &shard, &b5, &acct_b, 0, &w.script("KpfTDayLeg"), w.payer(&w.f, &f)).unwrap();
    let sg = signed("X1 (no move): the written call ended at its day's price", &b, &w.keys);
    assert_eq!((delta, acct_b2.a_margin, next.held), (0, 600 * KAS1, least));
    let shard2 = nth(&sg, 0, next, 6_450);
    let (is_due, pay) = due(&next, &after, pc);
    assert!(is_due, "X1 is open: the end of the written leg alone makes the shard one a call takes, at the price of the day and the tolerance");
    let tc = next.traced_with(&after, &prices(pc), true, T0).unwrap();
    let live_st = w.stated(&shard2, &statement(&w, &shard2, true, &tc), &tc.said());
    let q = w.pointed(&live_st, 0);
    let f2 = [fund(xk(&w.w), 32)];
    let take = |v: bool| call_end_t(&w.lib, &q, &next, &tc, &w.script("KpfTCallEnd"), xk(&w.w), w.payer(&w.w, &f2), Some(v)).is_ok_and(|(bb, _)| accepted(&bb, &w.keys));
    assert_eq!((take(true), take(false)), (true, false), "X1 is open: the engine takes the call's end as right");
    let (called_s, call_s) = next.called_at_with(&after, [pc, 0, 0, 0], T0, pay);
    let shard_c = OLive { s: called_s, value: (called_s.held + SHARD_CARRIER) as u64, ..base.clone() };
    let call = OLive { s: call_s, value: CALL_HOLD as u64, id: base.id, op: op(91), daa: 6_600 };
    let acct_a = cov(&w, &shard_c, &[held_call], 505 * KAS1);
    let (b, step_a) = call_step(&w.lib, &acct_a, &acct_a.s, None, &call, &w.script("KpfTCStep"), w.payer(&w.f, &f)).unwrap();
    signed("X1 (no move): the held call stepped at the call's price", &b, &w.keys);
    assert_eq!((step_a.note.asked, step_a.young, step_a.pay), (50 * KAS1, 0, 0), "X1 is open: 50 KAS asked of a shard that holds {least}, and the premium of 500 KAS not paid");
    println!("X1 (no move): the least a draw leaves the shard before the day: {least} sompi; the held leg asks {} sompi", step_a.note.asked);
}

/// Held (engine): the two branches of `KpfTLeftVoidD` that 17.8j says were not run. A note whose option leg is no
/// leg at all (no entry), one of another limit and one of another scale than its leaf are spent; the note the
/// tree takes is not.
#[test]
fn t19_held_a_note_of_a_leg_that_is_no_leg_or_of_another_limit_or_scale_is_spent() {
    use kpf_protocol::reserve::{Left, NOTE_LEFT};
    let w = world();
    let base = seeded(&w);
    let p11 = P10 / 10 * 11;
    let (s4, b4, _, written_call) = pair(&w, &base, 10, p11, 50 * KAS1);
    let shard = live(&base, s4);
    let f = [fund(xk(&w.f), 36)];
    let script = w.script("KpfTLeftVoidD");
    let void = |n: &Left| left_void_d(&w.lib, &shard, &b4, &OLive { s: n.clone(), value: NOTE_MIN as u64, id: shard.id, op: op(67), daa: 6_200 }, n, n.hash(), NOTE_LEFT, 0, 0, &script, w.payer(&w.f, &f));
    let note = |l: XLeg| Left { sid: shard.s.sid, legs: vec![l], key: xk(&w.w), asked: 0 };
    for (what, l) in [("no entry", XLeg { entry: 0, ..written_call }), ("another limit", XLeg { price_max: written_call.price_max - 1, ..written_call }), ("another scale", XLeg { scale: written_call.scale + 1, ..written_call })] {
        let n = note(l);
        assert_eq!(shard.s.gone_at_d(&b4, &n), Some(0), "{what}");
        let b = void(&n).unwrap_or_else(|e| panic!("{what}: {e:?}"));
        signed(&format!("held: a note spent: {what}"), &b, &w.keys);
    }
    let good = note(written_call);
    assert_eq!(shard.s.gone_at_d(&b4, &good), None);
    let t = void(&good);
    assert!(t.is_err() || !accepted(&t.unwrap(), &w.keys), "a note the tree takes is not spent");
}
