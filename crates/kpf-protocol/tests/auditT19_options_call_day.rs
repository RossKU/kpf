//! Review T19: options under a call and at their day (docs 17.8j, steps C and D). The reviewer's tests. A test of
//! an open finding passes while the defect stands ("XN is open:"); a test of a closed one passes by showing the
//! attack refused or the loss gone ("XN is closed:"). The helpers are `thin_withdraw.rs`'s. Every transaction named
//! "engine" is built, signed and run through `verify::verify`; what is said of the model alone is marked so.
//! Second round: X1 to X3 are turned to their fixes (D4 taken back; the IOU; no withdrawal over an ended
//! row with a unit), and X6 to X8 are of the fix. X9 and X10 were turned to their fixes by review T20
//! (`auditT20_offer.rs`, `docs/audit/REVIEW-T20-offer-and-step-E.md`).

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::ledger::{Ledger, Key, OF_CALLS, OF_PUTS};
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::backed::CallClose;
use kpf_protocol::cross::{XLeg, XTerms};
use kpf_protocol::oracle_build::{OBuilt, OLive, OSigned};
use kpf_protocol::reserve::{trace_dated_point, Called, Draw, Left, RowHead, Reserve, ReserveRow, Traced, CALL_HOLD, KIND_CALL, NOTE_MIN, RESERVE_CARRIER};
use kpf_protocol::state::LONG;
use kpf_protocol::thin::{Position, Out, Outs, Statement, KIND_RESERVE_WITHDRAW};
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
    /// A statement stated on the reserve (its bytes `said`), landed at 6,510.
    fn stated(&self, reserve: &OLive<Reserve>, st: &Statement, said: &[u8]) -> OLive<Statement> {
        let who = if st.stater_key == xk(&self.c) { &self.c } else { &self.w };
        let f = [fund(xk(who), 30)];
        let s = &reserve.s;
        let b = state_raw(&self.lib, reserve, &s.fixed_hash(), &s.moving(), st, said, s.form(), &self.script("KpfStmtState"), self.payer(who, &f)).unwrap();
        let sg = b.sign(&self.keys).expect("stated");
        let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
        assert!(v.is_ok(), "the statement is stated: {:?}", v.errors());
        nth(&sg, 0, *st, 6_510)
    }
    fn pointed(&self, st: &OLive<Statement>, point: i64) -> OLive<kpf_protocol::thin::Pointed> {
        let f = [fund(xk(&self.w), 31)];
        let (b, q) = point_dispute(&self.lib, st, &self.script("KpfStmtDisputePoint"), xk(&self.w), point, self.payer(&self.w, &f)).unwrap();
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
    let funds = if cfg!(feature = "legacy") { vec![fund(xk(&f), 200), fund(xk(&f), 251)] } else { vec![fund(xk(&f), 200)] };
    let (g, lib) = lib_genesis(1, 10 * KAS1 as u64, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).unwrap();
    let gs = g.sign(&keys).expect("genesis");
    World { c, w, f, keys, markets, lib, scripts: lib_scripts(&gs.tx, 6_000) }
}

/// A reserve of no leg whose id is what an entry holds it to (`thin_withdraw.rs`'s `seeded`).
fn seeded(w: &World) -> OLive<Reserve> {
    let s = Reserve { t: w.terms(), rows: [ReserveRow::EMPTY; 4].into(), owner: xk(&w.c), held: 100 * KAS1, cooldown: 0, dispute_period: 600, bond_bps: 1_000, sid: [0x5d; 32], basis: 0, called: 0, owed: 0, claims: Default::default(), root: Reserve::root_opened(), dgross: 0 }.seeded(&SEED, &w.markets[0].committee_id);
    let sid = kpf_protocol::reserve::reserve_sid(&SEED, &w.markets[0].committee_id, &s.terms(), &s.moving()[93..120]);
    OLive { s: Reserve { sid, ..s }, value: (s.held + RESERVE_CARRIER) as u64, id: Some(Hash::from_bytes([0x73; 32])), op: op(12), daa: 6_100 }
}
fn live(base: &OLive<Reserve>, s: Reserve) -> OLive<Reserve> {
    OLive { s, value: (s.held + RESERVE_CARRIER) as u64, ..base.clone() }
}
fn cov(w: &World, reserve: &OLive<Reserve>, legs: &[XLeg], coins: i64) -> OLive<Position> {
    let s = Position { t: w.terms(), legs: legs.to_vec(), a_key: xk(&w.w), b_key: xk(&w.c), a_margin: coins, b_margin: 0, cooldown: 0, dispute_period: 600, bond_bps: 1_000, a_counter_margin: legs.len() as i64, b_counter_margin: 0, reserve: Some(reserve.s.sid) };
    OLive { s, value: coins as u64, id: reserve.id, op: op(80), daa: 6_100 }
}
/// An option of `units` at `strike`, of the day 6,400, entered at 10 at the time 6,000 with a premium of half a KAS
/// a unit: `way` 3 a call held, 4 written, 5 a put held.
fn opt(w: &World, way: i64, units: i64, strike: i64) -> XLeg {
    let m = &w.markets[0];
    XLeg { market: m.id(), committee: kpf_protocol::backed::leg_more(6_000, DAY, strike, KAS1 / 2), scale: m.p.scale, price_max: m.p.price_max, size: units * m.p.scale, dir: way, entry: P10 }
}
/// The reserve that holds `held` with the series listed and the call held by one position and written by another;
/// its books; the two legs.
fn pair(w: &World, base: &OLive<Reserve>, units: i64, strike: i64, held: i64) -> (Reserve, Ledger, XLeg, XLeg) {
    let h = w.head();
    let key = Key { market: h.key.market, day: DAY, of: OF_CALLS, strike };
    let (hc, wc) = (opt(w, 3, units, strike), opt(w, 4, units, strike));
    let (s1, b1) = base.s.row_in(&Ledger::opened(), key, h.scale, h.price_max, 0, 1, Some(2)).unwrap();
    // (The entries are made while the reserve holds much: the row's gate. What it holds after is `held`.)
    let (s3, b3) = Reserve { held: 100_000 * KAS1, cooldown: 0, ..s1 }.entered_d(&b1, &hc, 6_000).unwrap();
    let (s4, b4) = Reserve { cooldown: 0, ..s3 }.entered_d(&b3, &wc, 6_000).unwrap();
    (Reserve { held, cooldown: 0, ..s4 }, b4, hc, wc)
}
/// A withdraw or a call stated on the reserve over the trace `t` (the T17 audit's `statement`).
fn statement(w: &World, reserve: &OLive<Reserve>, call: bool, t: &Traced) -> Statement {
    let s = &reserve.s;
    let held = reserve.value as i64;
    let stater_key = if call { xk(&w.w) } else { s.owner };
    let draw_outs = |amount: i64| Outs::of(&[Out { key: false, to: s.drawn(amount, T0).hash(), value: held - amount }, Out { key: true, to: s.owner, value: amount }]);
    let outs = if call { s.call_trace_outs(t, &stater_key, T0, held).or_else(|| draw_outs(KAS1)) } else { draw_outs(t.amount).or_else(|| draw_outs(KAS1)) }.expect("outputs");
    Statement { position: s.hash(), dispute_period: s.dispute_period, max_delay: s.t.late_daa, kind: if call { KIND_CALL } else { KIND_RESERVE_WITHDRAW }, t0: T0, arg: t.arg(), outs, bond: if call { s.call_bond() } else { s.bond() }, stater_key, held }
}
/// Every dated row's point of the stated trace is answered right at the engine, and wrong by nobody.
fn dated_rows_right(w: &World, what: &str, live_st: &OLive<Statement>, s: &Reserve, b: &Ledger, t: &Traced) {
    let f = [fund(xk(&w.w), 32)];
    for k in 1..=t.dated.len() as i64 + 1 {
        let q = w.pointed(live_st, trace_dated_point(k as usize));
        let (bb, right) = reserve_answer_row_option(&w.lib, &q, s, b, t, k, &w.script("KpfResAnswerRowOption"), xk(&w.w), w.payer(&w.w, &f), None).unwrap();
        assert!(right, "{what}: the dated row {k}");
        signed(&format!("{what}: the dated row {k} answered right"), &bb, &w.keys);
        let forced = reserve_answer_row_option(&w.lib, &q, s, b, t, k, &w.script("KpfResAnswerRowOption"), xk(&w.w), w.payer(&w.w, &f), Some(false));
        assert!(forced.is_err() || !accepted(&forced.unwrap().0, &w.keys), "{what}: the dated row {k} answered wrong");
    }
}
fn prices(p: i64) -> Draw {
    Draw { amount: 0, prices: [p, 0, 0, 0].into() }
}
/// The reserve called at `ctime` at the price `p` (as an object: the model's call made with its books), and its call.
fn called(base: &OLive<Reserve>, s: &Reserve, b: &Ledger, ctime: i64, p: i64) -> (OLive<Reserve>, OLive<Called>) {
    let (cs, call) = s.called_at_with(b, [p, 0, 0, 0], ctime, 0);
    (OLive { s: cs, value: (cs.held + RESERVE_CARRIER) as u64, ..base.clone() }, OLive { s: call, value: CALL_HOLD as u64, id: base.id, op: op(91), daa: ctime as u64 + 10 })
}
/// Whether a call's step takes the position's legs as they are, with the outcome the model has for the same legs of
/// a day to come (the engine: the step is built for `legs_later` and run over the position's own legs).
fn step_forced(w: &World, reserve: &OLive<Reserve>, call: &OLive<Called>, leg: XLeg, strike: i64, coins: i64) -> bool {
    let f = [fund(xk(&w.f), 36)];
    let later = XLeg { committee: kpf_protocol::backed::leg_more(6_000, 1_000_000, strike, KAS1 / 2), ..leg };
    let pos_later = cov(w, reserve, &[later], coins);
    let Ok((_, st)) = call_close(&w.lib, &pos_later, &pos_later.s, None, call, &w.script("KpfResCallClose"), w.payer(&w.f, &f)) else { panic!("a step of the same leg of a day to come") };
    let forged = CallClose { note: Left { legs: vec![leg], ..st.note.clone() }, ..st.clone() };
    let pos = cov(w, reserve, &[leg], coins);
    call_close_as(&w.lib, &pos, &pos.s, None, call, &forged, &w.script("KpfResCallClose"), w.payer(&w.f, &f)).is_ok_and(|b| accepted(&b, &w.keys))
}

/// X1, closed (engine; the model for the call's verdict). Ten calls at 11, held by one position and written by
/// another; the reserve holds 20 KAS; the leaf says 10. The written leg is ended and pays nothing. The price goes to
/// 14. First round: the reserve was called over the held leg's row and the leg was a claim of 30 KAS. Now a call's
/// trace counts the row by its leaf (worth nothing): the call's rows are answered right and its end wrong; under a
/// call the step takes no ended leg; and the leg leaves a called reserve at its day's price, paying its premium.
#[test]
fn t19_x1_one_leg_of_a_pair_ends_at_its_days_price_and_the_other_is_a_claim_at_the_calls() {
    let w = world();
    let base = seeded(&w);
    let h = w.head();
    let (p11, p14) = (P10 / 10 * 11, P10 / 10 * 14);
    let (s4, b4, held_call, written_call) = pair(&w, &base, 10, p11, 20 * KAS1);
    let f = [fund(xk(&w.f), 36)];
    let (s5, b5, _) = s4.day_in(&b4, h.key.market, DAY, Some(P10)).unwrap();
    let reserve = live(&base, s5);
    let pos_b = cov(&w, &reserve, &[written_call], 40 * KAS1);
    let (b, next, after, _, delta, _) = expire_leg(&w.lib, &reserve, &b5, &pos_b, 0, &w.script("KpfBackedExpireLeg"), w.payer(&w.f, &f)).unwrap();
    let sg = signed("X1: the written call ended at its day's price", &b, &w.keys);
    assert_eq!((delta, next.held), (0, 20 * KAS1));
    let reserve2 = nth(&sg, 0, next, 6_450);
    // A call at 14: the row is counted by its leaf, and the reserve is not called.
    let tc = next.traced_with(&after, &prices(p14), true, T0).expect("a call's trace");
    assert_eq!(next.call_trace_end_judged(&tc, T0, reserve2.value as i64).map(|x| x.0), Some(false), "X1 is closed: by its leaf the row is worth nothing, and the reserve is not called at 14");
    let live_st = w.stated(&reserve2, &statement(&w, &reserve2, true, &tc), &tc.said());
    dated_rows_right(&w, "X1: the call", &live_st, &next, &after, &tc);
    let q = w.pointed(&live_st, 0);
    let f2 = [fund(xk(&w.w), 32)];
    let (bb, right) = answer_call_t(&w.lib, &q, &next, &tc, &w.script("KpfResAnswerCall"), xk(&w.w), w.payer(&w.w, &f2), None).unwrap();
    assert!(!right && accepted(&bb, &w.keys), "X1 is closed: the engine answers the call's end wrong");
    // Were the reserve called all the same: the step takes no ended leg, and the leg leaves at its day's price.
    let (reserve_c, call) = called(&base, &next, &after, T0, p14);
    assert!(!step_forced(&w, &reserve_c, &call, held_call, p11, 6 * KAS1), "X1 is closed: a call's step takes no leg of a day at or before the call's time");
    let pos_a = cov(&w, &reserve_c, &[held_call], 6 * KAS1);
    let (b, next_c, _, a_end, d_end, claim) = expire_leg(&w.lib, &reserve_c, &after, &pos_a, 0, &w.script("KpfBackedExpireLeg"), w.payer(&w.f, &f)).unwrap();
    signed("X1: the held call leaves the called reserve at its day's price", &b, &w.keys);
    assert_eq!((d_end, a_end.a_margin, next_c.held - reserve_c.s.held, claim), (-5 * KAS1, KAS1, 5 * KAS1, None), "X1 is closed: the leg that ended worth nothing asks nothing and pays its premium");
}

/// X1 with no move of the price, closed (engine for the two ends; the model for the levels). 1,000 calls at 5; the
/// reserve holds the least a withdrawal leaves it before the day. With the written leg ended at 10 the reserve is not
/// called at 10.05, and the held leg pays its premium of 500 KAS where it is ended.
#[test]
fn t19_x1_with_no_move_of_the_price_the_pair_takes_the_tolerance_and_the_premium() {
    let w = world();
    let base = seeded(&w);
    let h = w.head();
    let (p5, pc) = (P10 / 2, P10 + P10 / 200);
    let (s4, b4, held_call, written_call) = pair(&w, &base, 1_000, p5, 0);
    let draws = |held: i64| {
        let s = Reserve { held: held + KAS1, ..s4 };
        s.traced_with(&b4, &Draw { amount: KAS1, ..prices(P10) }, false, 6_300).is_some_and(|t| s.draw_trace_end_judged(&t, &s.owner, 6_300) == Some(true))
    };
    let least = (0..5_000).map(|k| k * KAS1).find(|x| draws(*x)).expect("a level");
    let (s5, b5, _) = Reserve { held: least, ..s4 }.day_in(&b4, h.key.market, DAY, Some(P10)).unwrap();
    let reserve = live(&base, s5);
    let f = [fund(xk(&w.f), 36)];
    let pos_b = cov(&w, &reserve, &[written_call], 600 * KAS1);
    let (b, next, after, _, delta, _) = expire_leg(&w.lib, &reserve, &b5, &pos_b, 0, &w.script("KpfBackedExpireLeg"), w.payer(&w.f, &f)).unwrap();
    let sg = signed("X1 (no move): the written call ended at its day's price", &b, &w.keys);
    assert_eq!((delta, next.held), (0, least));
    for p in [P10, pc, P10 / 10 * 14] {
        let t = next.traced_with(&after, &prices(p), true, T0).unwrap();
        assert_eq!(next.call_trace_end_judged(&t, T0, next.held + RESERVE_CARRIER).map(|x| x.0), Some(false), "X1 is closed: the end of the written leg alone makes no call at {p}");
    }
    let reserve2 = nth(&sg, 0, next, 6_450);
    let pos_a = cov(&w, &reserve2, &[held_call], 505 * KAS1);
    let (b, next2, _, a2, d2, claim) = expire_leg(&w.lib, &reserve2, &after, &pos_a, 0, &w.script("KpfBackedExpireLeg"), w.payer(&w.f, &f)).unwrap();
    signed("X1 (no move): the held call ended at its day's price", &b, &w.keys);
    assert_eq!((d2, a2.a_margin, next2.held, claim), (-500 * KAS1, 5 * KAS1, least + 500 * KAS1, None), "X1 is closed: the premium of 500 KAS is paid");
}

/// X2, closed (engine for the two ends; the model for the call). The leaf says 15; the writer's position of 5 KAS
/// pays 4.8; the reserve holds 24.8 and the holder gained 35. A call at 10 is now the rule's by the leaf; and the
/// leg is ended: 24.8 KAS into the position and an IOU of 10.2 to the user's key, which the reserve owes.
#[test]
fn t19_x2_a_leg_that_gained_more_than_its_reserve_holds_is_not_ended_and_its_reserve_is_not_called() {
    let w = world();
    let base = seeded(&w);
    let h = w.head();
    let (p11, p15) = (P10 / 10 * 11, P10 / 10 * 15);
    let (s4, b4, held_call, written_call) = pair(&w, &base, 10, p11, 20 * KAS1);
    let f = [fund(xk(&w.f), 36)];
    let script = w.script("KpfBackedExpireLeg");
    let (s5, b5, _) = s4.day_in(&b4, h.key.market, DAY, Some(p15)).unwrap();
    let reserve = live(&base, s5);
    let poor = cov(&w, &reserve, &[written_call], 5 * KAS1);
    let (b, next, after, poor2, delta, _) = expire_leg(&w.lib, &reserve, &b5, &poor, 0, &script, w.payer(&w.f, &f)).unwrap();
    let sg = signed("X2: the written call of a position of 5 KAS ended", &b, &w.keys);
    assert_eq!((delta, poor2.b_margin, next.held), (-(5 * KAS1 - NOTE_MIN), 40 * KAS1 - (5 * KAS1 - NOTE_MIN), 25 * KAS1 - NOTE_MIN));
    let reserve2 = nth(&sg, 0, next, 6_450);
    let tc = next.traced_with(&after, &prices(P10), true, T0).expect("a call's trace");
    assert_eq!(next.call_trace_end_judged(&tc, T0, reserve2.value as i64).map(|x| x.0), Some(true), "X2 is closed: by its leaf the reserve that owes 40 and holds 24.8 is called at 10");
    let pos_a = cov(&w, &reserve2, &[held_call], 6 * KAS1);
    let (b, next2, after2, a2, d2, claim) = expire_leg(&w.lib, &reserve2, &after, &pos_a, 0, &script, w.payer(&w.f, &f)).unwrap();
    let sg2 = signed("X2: the held call ended: what the reserve holds, and an IOU", &b, &w.keys);
    let claim = claim.expect("an IOU");
    assert_eq!((d2, a2.a_margin, a2.legs.len(), next2.held, next2.owed, next2.dgross, claim.amount1, claim.key), (next.held, 6 * KAS1 + next.held, 0, 0, 35 * KAS1 - next.held, 0, 35 * KAS1 - next.held, xk(&w.w)), "X2 is closed: the leg is ended with what the reserve holds paid and the rest owed");
    assert!(sg2.tx.outputs.iter().any(|o| o.script_public_key == hash_spk(&w.lib, &claim.hash()) && o.value >= NOTE_MIN as u64));
    assert_eq!(after2.row(&Key { market: h.key.market, day: DAY, of: OF_CALLS, strike: p11 }).unwrap().gross, 0);
    // (A KAS less owed, or the leg ended with no note: refused.)
    for (what, n, c) in [("a KAS less owed", Reserve { owed: next2.owed - KAS1, ..next2 }, Some(claim)), ("no IOU", next2, None)] {
        let t = expire_leg_as(&w.lib, &reserve2, &after, &pos_a, 0, n, &a2, d2, c, &script, w.payer(&w.f, &f));
        assert!(t.is_err() || !accepted(&t.unwrap(), &w.keys), "{what}");
    }
}

/// X3, closed (engine for the row's point; the model for the traces). Both legs in the row, the leaf written with
/// 15, the reserve holds 50 KAS. No withdrawal is traced; a withdrawal stated with the words of a trace is answered wrong at the
/// row's point; once both legs are out the owner withdraws what is left.
#[test]
fn t19_x3_a_withdrawal_takes_all_a_reserve_holds_while_the_legs_of_an_ended_row_are_not_ended() {
    let w = world();
    let base = seeded(&w);
    let h = w.head();
    let (p11, p15) = (P10 / 10 * 11, P10 / 10 * 15);
    let (s4, b4, held_call, written_call) = pair(&w, &base, 10, p11, 50 * KAS1);
    let (s5, b5, _) = s4.day_in(&b4, h.key.market, DAY, Some(p15)).unwrap();
    let reserve = live(&base, s5);
    for a in [KAS1, 50 * KAS1] {
        assert!(s5.traced_with(&b5, &Draw { amount: a, ..prices(p15) }, false, T0).is_none(), "X3 is closed: no withdrawal is traced over a row of an ended day with a unit");
    }
    // (The words of a call's trace, stated as a withdrawal of all 50: wrong at the row's point.)
    let lie = s5.traced_with(&b5, &Draw { amount: 50 * KAS1, ..prices(p15) }, true, T0).expect("a call's trace");
    let live_st = w.stated(&reserve, &statement(&w, &reserve, false, &lie), &lie.said());
    let q = w.pointed(&live_st, trace_dated_point(2));
    let f = [fund(xk(&w.w), 32)];
    let (bb, right) = reserve_answer_row_option(&w.lib, &q, &s5, &b5, &lie, 2, &w.script("KpfResAnswerRowOption"), xk(&w.w), w.payer(&w.w, &f), None).unwrap();
    assert!(!right && accepted(&bb, &w.keys), "X3 is closed: the engine answers the withdrawal wrong at the row of the ended day");
    let forced = reserve_answer_row_option(&w.lib, &q, &s5, &b5, &lie, 2, &w.script("KpfResAnswerRowOption"), xk(&w.w), w.payer(&w.w, &f), Some(true));
    assert!(forced.is_err() || !accepted(&forced.unwrap().0, &w.keys), "X3 is closed: nobody answers it right");
    // (The model.) Both legs out: the writer pays 4.8, the holder is paid 35; the owner withdraws of the 19.8 left.
    let poor = cov(&w, &reserve, &[written_call], 5 * KAS1);
    let (n1, b1, _, _, _) = s5.day_end(&b5, &poor.s, 0, poor.value as i64, poor.daa as i64).unwrap();
    let pos_a = cov(&w, &reserve, &[held_call], 6 * KAS1);
    let (n2, b2, _, d2, claim) = n1.day_end(&b1, &pos_a.s, 0, pos_a.value as i64, pos_a.daa as i64).unwrap();
    assert_eq!((d2, claim, n2.held), (35 * KAS1, None, 20 * KAS1 - NOTE_MIN));
    let t = n2.traced_with(&b2, &Draw { amount: 19 * KAS1, ..prices(p15) }, false, T0).expect("a withdrawal's trace");
    assert_eq!(n2.draw_trace_end_judged(&t, &n2.owner, T0), Some(true), "once the legs are out the owner withdraws");
}

/// X6, open (engine). A called reserve holds 40 KAS and owes claims of the first class of 30. An ended held call
/// that gained 35 is taken out by `KpfBackedExpireLeg`: the 35 are paid whole into its position, at once, and 5 KAS are
/// left for the claims, which a call pays at one share (of 40 over 65: 18.5 for the 30, 21.5 for the 35).
#[test]
fn t19_x6_an_ended_leg_of_a_called_reserve_is_paid_whole_ahead_of_the_calls_claims() {
    let w = world();
    let base = seeded(&w);
    let h = w.head();
    let (p11, p15) = (P10 / 10 * 11, P10 / 10 * 15);
    let (s4, b4, held_call, _) = pair(&w, &base, 10, p11, 40 * KAS1);
    let (s5, b5, _) = s4.day_in(&b4, h.key.market, DAY, Some(p15)).unwrap();
    let reserve = live(&base, Reserve { called: 6_450, owed: 30 * KAS1, ..s5 });
    let f = [fund(xk(&w.f), 36)];
    let pos_a = cov(&w, &reserve, &[held_call], 6 * KAS1);
    let (b, next, _, a2, d2, claim) = expire_leg(&w.lib, &reserve, &b5, &pos_a, 0, &w.script("KpfBackedExpireLeg"), w.payer(&w.f, &f)).unwrap();
    signed("X6: an ended held call taken out of a called reserve", &b, &w.keys);
    // (Third round: nothing is paid out of a called reserve; the gain is an IOU, first class.)
    let claim = claim.expect("an IOU");
    assert_eq!((d2, a2.a_margin, next.held, next.owed, next.called, claim.amount1, claim.amount2), (0, 6 * KAS1, 40 * KAS1, 65 * KAS1, 6_450, 35 * KAS1, 0), "X6 is closed: under a call the leg is paid nothing at once; its 35 KAS are a claim beside the 30");
    let (n_p, _, a_p, d_p, _) = Reserve { called: 0, ..reserve.s }.day_end(&b5, &pos_a.s, 0, pos_a.value as i64, pos_a.daa as i64).unwrap();
    let t = expire_leg_as(&w.lib, &reserve, &b5, &pos_a, 0, Reserve { called: 6_450, ..n_p }, &a_p, d_p, None, &w.script("KpfBackedExpireLeg"), w.payer(&w.f, &f));
    assert!(d_p == 35 * KAS1 && (t.is_err() || !accepted(&t.unwrap(), &w.keys)), "X6 is closed: the 35 KAS paid whole out of the called reserve is refused");
}

/// X9, open (engine; the other order by the model). Third round. A called reserve; a position of 26 KAS holds a
/// spread of one day: a call held at 11 and a call written at 9, ten units each. The leaf says 15: the held one
/// gained 35 net, the written one (entered at 10) lost 50. Whoever ends the held leg first has its 35 KAS as a note
/// to the user's key (nothing is owed yet, so nothing is set off); then the written leg takes the position's 25.8
/// and 24.2 are owed by a position of no leg. Ended in the other order the note is of 10.8 KAS.
/// Turned round by review T20 (engine): closed as it was stated. The held leg first: no note, its 35 KAS are held
/// in the position (its owed below nothing) and counted in what the reserve owes; the outcome as it stood, a note of
/// 35 to the key, is refused. Then the written leg: the 35 pay first, the coins 15, nothing is owed and the reserve
/// owes nothing more than before. The other order leaves the same since T20's second round (Y3); where the reserve
/// is not called and holds less than the gain, this finding stands again (T20, Y9).
#[test]
fn t19_x9_of_two_ended_legs_of_one_position_the_gain_is_noted_before_the_loss_is_owed() {
    let w = world();
    let base = seeded(&w);
    let h = w.head();
    let (p9, p11, p15) = (P10 / 10 * 9, P10 / 10 * 11, P10 / 10 * 15);
    let key = |strike: i64| Key { market: h.key.market, day: DAY, of: OF_CALLS, strike };
    let (held11, written9) = (opt(&w, 3, 10, p11), opt(&w, 4, 10, p9));
    let (s1, b1) = base.s.row_in(&Ledger::opened(), key(p11), h.scale, h.price_max, 0, 1, Some(2)).unwrap();
    let (s2, b2) = s1.row_in(&b1, key(p9), h.scale, h.price_max, 0, 3, None).unwrap();
    let (s3, b3) = Reserve { held: 100_000 * KAS1, cooldown: 0, ..s2 }.entered_d(&b2, &held11, 6_000).unwrap();
    let (s4, b4) = Reserve { cooldown: 0, ..s3 }.entered_d(&b3, &written9, 6_000).unwrap();
    let (s5, b5, _) = Reserve { held: 40 * KAS1, cooldown: 0, called: 6_450, ..s4 }.day_in(&b4, h.key.market, DAY, Some(p15)).unwrap();
    let reserve = live(&base, s5);
    let f = [fund(xk(&w.f), 36)];
    let script = w.script("KpfBackedExpireLeg");
    let pos = cov(&w, &reserve, &[held11, written9], 26 * KAS1);
    // The held leg first: all it gained a note to the key.
    let (b, n1, bk1, a1, d1, c1) = expire_leg(&w.lib, &reserve, &b5, &pos, 0, &script, w.payer(&w.f, &f)).unwrap();
    signed("X9: the held call of the spread ended first", &b, &w.keys);
    assert_eq!((d1, a1.a_margin, a1.b_margin, c1, n1.owed - s5.owed), (0, 26 * KAS1, -35 * KAS1, None, 35 * KAS1), "X9 is closed: what the held leg gained is held in the position and counted in what the reserve owes; no note leaves");
    // (The outcome as it stood, the 35 KAS an IOU to the key and the position owing nothing, is refused.)
    let noted = kpf_protocol::reserve::Claim { sid: s5.sid, key: xk(&w.w), amount1: 35 * KAS1, paid1: 0, amount2: 0, paid2: 0 };
    let old = expire_leg_as(&w.lib, &reserve, &b5, &pos, 0, n1, &Position { b_margin: 0, ..a1.clone() }, 0, Some(noted), &script, w.payer(&w.f, &f));
    assert!(old.is_err() || !accepted(&old.unwrap(), &w.keys), "X9 is closed: the gain noted to the key while another ended leg is left is refused");
    // Then the written leg: the credit pays first, then the coins; nothing is owed either way.
    let pos1 = OLive { s: a1.clone(), value: a1.a_margin as u64, id: reserve.id, op: op(81), daa: 6_600 };
    let (b, n2, _, a2, d2, c2) = expire_leg(&w.lib, &live(&base, n1), &bk1, &pos1, 0, &script, w.payer(&w.f, &f)).unwrap();
    signed("X9: the written call of the spread ended after", &b, &w.keys);
    assert_eq!((d2, a2.legs.len(), a2.a_margin, a2.b_margin, n2.owed - s5.owed, c2), (-15 * KAS1, 0, 11 * KAS1, 0, 0, None), "X9 is closed: the 35 KAS pay the loss first, the coins 15; the key is owed nothing and the position owes nothing");
    // (The model.) The other order: the loss first is owed whole and takes no coin while the other leg is left; the
    // gain is set off and the last leg settles: the same 11 KAS of coins, no note. (T20, Y3, closed in its second
    // round; the first round's fix left 0.2 KAS and a claim of 10.8 here.)
    let (m1, mb1, ma1, _, _) = s5.day_end(&b5, &pos.s, 1, pos.value as i64, pos.daa as i64).unwrap();
    assert_eq!((ma1.a_margin, ma1.b_margin, m1.held - s5.held), (26 * KAS1, 50 * KAS1, 0));
    let (m2, _, ma2, _, mc) = m1.day_end(&mb1, &ma1, 0, ma1.a_margin, 6_600).unwrap();
    assert_eq!((mc.map(|c| c.amount1), ma2.a_margin, ma2.b_margin, m2.owed - s5.owed, m2.held - s5.held), (None, 11 * KAS1, 0, 0, 15 * KAS1), "the other order leaves the same");
}

/// X7, open (engine). The call's time is 6,390, the option's day 6,400: the day falls in the call. The call's price
/// is 10; the leaf, written while the reserve is called, says 15. Each leg has two ways out: the step (its day is
/// after the call's time) at 10, and `KpfBackedExpireLeg` (its leaf is written) at 15. The writer is liquidated at 10 and pays
/// nothing; the holder is ended at 15 and is paid 35 KAS whole. Ended at 15 the writer would have paid 40.
#[test]
fn t19_x7_a_leg_whose_day_falls_in_the_call_leaves_at_the_calls_price_or_at_its_days() {
    let w = world();
    let base = seeded(&w);
    let h = w.head();
    let (p11, p15, ctime) = (P10 / 10 * 11, P10 / 10 * 15, DAY - 10);
    let (s4, b4, held_call, written_call) = pair(&w, &base, 10, p11, 40 * KAS1);
    let (reserve_c, call) = called(&base, &s4, &b4, ctime, P10);
    let (s5, b5, _) = reserve_c.s.day_in(&b4, h.key.market, DAY, Some(p15)).unwrap();
    let reserve = live(&base, s5);
    let f = [fund(xk(&w.f), 36)];
    // The writer by the step, at the call's 10: nothing lost. (By its day's 15 it lost 40: the model.)
    let pos_b = cov(&w, &reserve, &[written_call], 60 * KAS1);
    let (b, step_b) = call_close(&w.lib, &pos_b, &pos_b.s, None, &call, &w.script("KpfResCallClose"), w.payer(&w.f, &f)).unwrap();
    signed("X7: the written call liquidated at the call's price", &b, &w.keys);
    assert_eq!((step_b.note.asked, step_b.pay), (0, 0));
    assert_eq!(Reserve { called: 0, ..s5 }.day_end(&b5, &pos_b.s, 0, pos_b.value as i64, pos_b.daa as i64).unwrap().3, -40 * KAS1);
    assert!(s5.day_end(&b5, &pos_b.s, 0, pos_b.value as i64, pos_b.daa as i64).is_err());
    // The holder by `KpfBackedExpireLeg`, at its day's 15: 35 KAS, whole. (By the step it asks nothing: also taken.)
    let pos_a = cov(&w, &reserve, &[held_call], 6 * KAS1);
    // (Third round: `KpfBackedExpireLeg` takes no leg of a day after the call's time out of a called reserve: the model
    // refuses, and the outcome of the same end under a call of the day's time is refused at the engine.)
    assert!(expire_leg(&w.lib, &reserve, &b5, &pos_a, 0, &w.script("KpfBackedExpireLeg"), w.payer(&w.f, &f)).is_err(), "X7 is closed: the model ends no leg of a day after the call's time");
    let (n_l, _, a_l, d_l, c_l) = Reserve { called: DAY, ..s5 }.day_end(&b5, &pos_a.s, 0, pos_a.value as i64, pos_a.daa as i64).unwrap();
    let t = expire_leg_as(&w.lib, &reserve, &b5, &pos_a, 0, Reserve { called: ctime, ..n_l }, &a_l, d_l, c_l, &w.script("KpfBackedExpireLeg"), w.payer(&w.f, &f));
    assert!(c_l.is_some_and(|c| c.amount1 == 35 * KAS1) && (t.is_err() || !accepted(&t.unwrap(), &w.keys)), "X7 is closed: the holder does not leave at its day's 15 under a call of a time before its day");
    let (b, step_a) = call_close(&w.lib, &pos_a, &pos_a.s, None, &call, &w.script("KpfResCallClose"), w.payer(&w.f, &f)).unwrap();
    assert!(accepted(&b, &w.keys) && step_a.note.asked == 0, "X7 is closed: the step, at the call's 10, is its one way out");
}

/// X8, open (engine; the long's loss is arithmetic). A position holds 6 KAS, a long of ten from 10 and a held put at
/// 11. The leaf says 2: the put gained 80 less 5 of premium, and the long has lost 80. The reserve holds 10 KAS at
/// that moment (the writers' legs are not ended yet): 10 go into the position and 65 are an IOU to the
/// user's key, out of the position, whose 16 KAS stand against the long's 80. Had the reserve held the 75, all of it
/// would be the position's coins, which the long's step takes.
#[test]
fn t19_x8_the_note_of_the_rest_takes_a_gain_out_of_a_position_whose_other_leg_lost_more_than_its_coins() {
    let w = world();
    let base = seeded(&w);
    let h = w.head();
    let (p11, p2) = (P10 / 10 * 11, P10 / 5);
    let key = Key { market: h.key.market, day: DAY, of: OF_PUTS, strike: p11 };
    let m = &w.markets[0];
    let long = kpf_protocol::backed::leg_entered(&XLeg { market: m.id(), committee: m.committee_id, scale: m.p.scale, price_max: m.p.price_max, size: 10 * m.p.scale, dir: LONG, entry: P10 }, 6_000);
    let put = opt(&w, 5, 10, p11);
    let (s1, b1) = base.s.row_in(&Ledger::opened(), key, h.scale, h.price_max, 0, 1, Some(2)).unwrap();
    let s2 = s1.entered(&long, 0, 6_000).unwrap();
    let (s3, b3) = Reserve { held: 100_000 * KAS1, cooldown: 0, ..s2 }.entered_d(&b1, &put, 6_000).unwrap();
    let (s5, b5, _) = Reserve { held: 10 * KAS1, cooldown: 0, ..s3 }.day_in(&b3, h.key.market, DAY, Some(p2)).unwrap();
    let reserve = live(&base, s5);
    let f = [fund(xk(&w.f), 36)];
    let pos = cov(&w, &reserve, &[long, put], 6 * KAS1);
    // (Third round: no IOU while a futures leg stays in the position. The model refuses; the second
    // round's outcome, 10 into the position and a note of 65 to the key, is refused at the engine.)
    assert!(expire_leg(&w.lib, &reserve, &b5, &pos, 1, &w.script("KpfBackedExpireLeg"), w.payer(&w.f, &f)).is_err(), "X8 is closed: the model writes no IOU beside a leg that stays");
    let (n_r, _, rich, d_r, c_r) = Reserve { held: 100 * KAS1, ..s5 }.day_end(&b5, &pos.s, 1, pos.value as i64, pos.daa as i64).unwrap();
    assert_eq!((d_r, rich.a_margin, c_r), (75 * KAS1, 81 * KAS1, None));
    let note = kpf_protocol::reserve::Claim { sid: s5.sid, key: xk(&w.w), amount1: 65 * KAS1, paid1: 0, amount2: 0, paid2: 0 };
    let t = expire_leg_as(&w.lib, &reserve, &b5, &pos, 1, Reserve { held: 0, owed: 65 * KAS1, ..n_r }, &Position { a_margin: 16 * KAS1, ..rich.clone() }, 10 * KAS1, Some(note), &w.script("KpfBackedExpireLeg"), w.payer(&w.f, &f));
    assert!(t.is_err() || !accepted(&t.unwrap(), &w.keys), "X8 is closed: 65 KAS of the gain as a note to the user's key beside a long that lost 80 is refused");
    // (By a reserve that holds the gain the leg is ended, all 75 the position's coins: the engine.)
    let rich_reserve = live(&base, Reserve { held: 100 * KAS1, ..s5 });
    let (b, _, _, a2, d2, claim) = expire_leg(&w.lib, &rich_reserve, &b5, &cov(&w, &rich_reserve, &[long, put], 6 * KAS1), 1, &w.script("KpfBackedExpireLeg"), w.payer(&w.f, &f)).unwrap();
    signed("X8: the held put ended by a reserve that holds what it gained", &b, &w.keys);
    assert_eq!((d2, a2.a_margin, a2.legs.clone(), claim), (75 * KAS1, 81 * KAS1, vec![long], None));
}

/// X10, open, low (engine). Third round: the step's path for a leg that stays. Under a call a position of 6 KAS has
/// a long of ten from 10 and an ended call it wrote at 11; the call's price and the leaf say 2. The step takes the
/// long: it lost 80, the coins pay 4.8, and a KAS is kept back for the leg that stays (as for a token leg, which is
/// sold: an ended option is not). The ended leg leaves with nothing gained or lost. What is left: a position of no
/// leg that owes 75.2 KAS and holds the KAS, which neither its user (it owes) nor a step (no leg) takes.
/// Turned round by review T20 (engine): closed. The ended leg's leaving pays what the position holds above a note's
/// least against what it owes (0.8 of the KAS kept back), and the outcome as it stood is refused.
#[test]
fn t19_x10_the_kas_kept_back_for_an_ended_leg_stays_in_a_position_that_owes() {
    let w = world();
    let base = seeded(&w);
    let h = w.head();
    let (p11, p2) = (P10 / 10 * 11, P10 / 5);
    let m = &w.markets[0];
    let long = kpf_protocol::backed::leg_entered(&XLeg { market: m.id(), committee: m.committee_id, scale: m.p.scale, price_max: m.p.price_max, size: 10 * m.p.scale, dir: LONG, entry: P10 }, 6_000);
    let (s4, b4, _, written_call) = pair(&w, &base, 10, p11, 40 * KAS1);
    let (reserve_c, call) = called(&base, &s4, &b4, T0, p2);
    let (s5, b5, _) = reserve_c.s.day_in(&b4, h.key.market, DAY, Some(p2)).unwrap();
    let reserve = live(&base, s5);
    let f = [fund(xk(&w.f), 36)];
    let pos = cov(&w, &reserve, &[long, written_call], 6 * KAS1);
    let (b, step) = call_close(&w.lib, &pos, &pos.s, None, &call, &w.script("KpfResCallClose"), w.payer(&w.f, &f)).unwrap();
    signed("X10: a position of a long and an ended written call liquidated under the call", &b, &w.keys);
    let after = step.after.clone().expect("the position goes on with the leg that stays");
    assert_eq!((step.pay, after.legs.clone(), after.b_margin), (5 * KAS1 - NOTE_MIN, vec![written_call], 75 * KAS1 + NOTE_MIN), "the step takes the long, the ended leg stays, and what the coins did not pay is owed");
    let pos1 = OLive { s: after.clone(), value: (after.a_margin.max(KAS1)) as u64, id: reserve.id, op: op(81), daa: 6_600 };
    let (b, n2, _, a2, d2, claim) = expire_leg(&w.lib, &reserve, &b5, &pos1, 0, &w.script("KpfBackedExpireLeg"), w.payer(&w.f, &f)).unwrap();
    signed("X10: the ended written call leaves after the step", &b, &w.keys);
    println!("X10: after the step the position holds {} sompi; after the end {} sompi, owing {}", after.a_margin, a2.a_margin, a2.b_margin);
    let more = after.a_margin - NOTE_MIN;
    assert!(more > 0 && d2 == -more && claim.is_none() && a2.legs.is_empty() && a2.a_margin == NOTE_MIN && a2.b_margin == after.b_margin - more && n2.held == reserve.s.held + more, "X10 is closed: the position left with no leg pays what it holds above a note's least against what it owes");
    // (The outcome as it stood, the KAS kept in a position of no leg that owes 75.2, is refused.)
    let old = expire_leg_as(&w.lib, &reserve, &b5, &pos1, 0, Reserve { held: n2.held - more, ..n2 }, &Position { a_margin: after.a_margin, b_margin: after.b_margin, ..a2.clone() }, 0, None, &w.script("KpfBackedExpireLeg"), w.payer(&w.f, &f));
    assert!(old.is_err() || !accepted(&old.unwrap(), &w.keys), "X10 is closed: the KAS kept back in a position of no leg that owes is refused");
}

/// Held (engine): the two branches of `KpfResVoidLeftOption` that 17.8j says were not run. A note whose option leg is no
/// leg at all (no entry), one of another limit and one of another scale than its leaf are spent; the note the
/// tree takes is not.
#[test]
fn t19_held_a_note_of_a_leg_that_is_no_leg_or_of_another_limit_or_scale_is_spent() {
    use kpf_protocol::reserve::NOTE_LEFT;
    let w = world();
    let base = seeded(&w);
    let p11 = P10 / 10 * 11;
    let (s4, b4, _, written_call) = pair(&w, &base, 10, p11, 50 * KAS1);
    let reserve = live(&base, s4);
    let f = [fund(xk(&w.f), 36)];
    let script = w.script("KpfResVoidLeftOption");
    let void = |n: &Left| void_left_option(&w.lib, &reserve, &b4, &OLive { s: n.clone(), value: NOTE_MIN as u64, id: reserve.id, op: op(67), daa: 6_200 }, n, n.hash(), NOTE_LEFT, 0, 0, &script, w.payer(&w.f, &f));
    let note = |l: XLeg| Left { sid: reserve.s.sid, legs: vec![l], key: xk(&w.w), asked: 0 };
    for (what, l) in [("no entry", XLeg { entry: 0, ..written_call }), ("another limit", XLeg { price_max: written_call.price_max - 1, ..written_call }), ("another scale", XLeg { scale: written_call.scale + 1, ..written_call })] {
        let n = note(l);
        assert_eq!(reserve.s.gone_at_d(&b4, &n), Some(0), "{what}");
        let b = void(&n).unwrap_or_else(|e| panic!("{what}: {e:?}"));
        signed(&format!("held: a note spent: {what}"), &b, &w.keys);
    }
    let good = note(written_call);
    assert_eq!(reserve.s.gone_at_d(&b4, &good), None);
    let t = void(&good);
    assert!(t.is_err() || !accepted(&t.unwrap(), &w.keys), "a note the tree takes is not spent");
}
