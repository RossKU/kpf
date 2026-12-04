//! Review T38b: the holding fee of a position with one side behind a reserve, as built (docs/DESIGN-SWITCHES.md, B.5
//! and "As built, B.5"), attacked at the engine. The reviewer's tests; the report is the reviewer's.
//!
//! A test named `t38b_N_...` shows the finding T38b-N as it stands: it passes while the finding is open, and is to turn
//! when it is corrected. A test named `t38b_held_...` is of what was attacked and held. Words as B.5's: side A is the
//! side whose margin is in the position, side B the side behind the reserve.
#![allow(dead_code, unused_imports, unused_variables, clippy::too_many_arguments, clippy::type_complexity)]

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::backed::{fee_bound, fee_end, leg_entered, leg_entered_until, leg_more, FEE_TERM};
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::cross::{XLeg, XTerms};
use kpf_protocol::holding;
use kpf_protocol::ledger::{Key, Ledger, OF_CALLS};
use kpf_protocol::oracle_build::{OBuilt, OLive, OSigned};
use kpf_protocol::reserve::{Left, Reserve, ReserveRow, RowHead, CALL_HOLD, NOTE_LEFT, NOTE_MIN, RESERVE_CARRIER};
use kpf_protocol::state::{LONG, SHORT};
use kpf_protocol::thin::Position;
use kpf_protocol::thin_build::*;
use kpf_protocol::tx::{KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

mod stack;

const KAS1: i64 = 100_000_000;
const T0: i64 = 6_500;
const P10: i64 = 1_000_000_000;
const SEED: [u8; 32] = [0x5e; 32];
const DAY: i64 = 864_000;

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u8) -> TransactionOutpoint {
    TransactionOutpoint { transaction_id: TransactionId::from_bytes([n; 32]), index: 0 }
}
fn op2(a: u8, b: u8) -> TransactionOutpoint {
    let mut x = [a; 32];
    x[0] = b;
    x[1] = 0x38;
    TransactionOutpoint { transaction_id: TransactionId::from_bytes(x), index: 0 }
}
fn fund(key: [u8; 32], n: u8) -> KeyUtxo {
    KeyUtxo { outpoint: op(n), amount: 1_000 * KAS1 as u64, daa: T0 as u64, key }
}
fn fund_at(key: [u8; 32], a: u8, b: u8, daa: i64) -> KeyUtxo {
    KeyUtxo { outpoint: op2(a, b), amount: 1_000 * KAS1 as u64, daa: daa as u64, key }
}
fn accepted(b: &OBuilt, keys: &KeySet) -> bool {
    match b.sign(keys) {
        Ok(sg) => kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok(),
        Err(_) => false,
    }
}
/// A transaction signed and taken by the engine.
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
    fn head(&self, i: usize) -> RowHead {
        let m = &self.markets[i];
        RowHead { key: Key::futures(m.id()), scale: m.p.scale, price_max: m.p.price_max }
    }
}

/// The world of `holding_engine.rs`, copied.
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

/// A reserve of 100 KAS with no leg, whose id is what an entry holds it to.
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
/// A futures leg of market `i` as it is said before it enters: with its reserve's committee.
fn fleg(w: &World, i: usize, units: i64, dir: i64, entry: i64) -> XLeg {
    let m = &w.markets[i];
    XLeg { market: m.id(), committee: m.committee_id, scale: m.p.scale, price_max: m.p.price_max, size: units * m.p.scale, dir, entry }
}
fn left_note(reserve: &OLive<Reserve>, n: &Left, a: u8, b: u8) -> OLive<Left> {
    OLive { s: n.clone(), value: NOTE_MIN as u64, id: reserve.id, op: op2(a, b), daa: 6_200 }
}
fn out_to(sg: &OSigned, w: &World, h: &[u8; 32]) -> usize {
    sg.tx.outputs.iter().position(|o| o.script_public_key == hash_spk(&w.lib, h)).expect("the output")
}

struct Rng(u64);
impl Rng {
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

fn units_of(l: &XLeg) -> i64 {
    l.size / l.scale
}
fn bounds(v: &[XLeg]) -> i64 {
    v.iter().map(|l| holding::bound(l).unwrap()).sum()
}
fn bases(v: &[XLeg]) -> i64 {
    v.iter().map(|l| holding::basis_of(l).unwrap()).sum()
}

// ---------------------------------------------------------------- point 1: the basis over long sequences

/// Point 1, at the engine. Long random sequences over one reserve: entries of both signs and of none (many of one end,
/// so that their legs net), each by `KpfBackedOpenLeg`; nets of two legs of one market and direction by `KpfBackedNet`
/// (refused where two payers or two ends, as built); parts of a leg at whole units (the leg as `KpfOfferTakePart` and
/// the two part fills write it: its 34..85 kept, its size parted; modelled, for the reserve is not shown); leavings
/// of one to three legs, by `KpfResApplyLeft` / `KpfResApplyLeftMany` on a reserve not called and by their `Called`
/// twins on one called. Every leaving takes off the basis exactly the model's `basis_of` of its legs as they stand
/// (the script's output is the model's); a net or a part never raises the sum of the bounds; and once every leg has
/// left, what stays in the basis is the rounding of the nets and parts alone, within its bound (never below nothing
/// but a sompi a part of a long's notional, which is not the fee's and was so before B.5).
#[test]
fn t38b_held_the_basis_over_entries_nets_parts_and_leavings_called_or_not() {
    let w = world();
    let enter = w.script("KpfBackedOpenLeg");
    let netter = w.script("KpfBackedNet");
    let mut rng = Rng(0x0738_b001);
    let (mut entries, mut nets, mut refused, mut parts, mut leavings, mut called_leavings) = (0, 0, 0, 0, 0, 0);
    let mut stuck_all: Vec<(i64, i64)> = vec![];
    for run in 0..3u8 {
        let base = seeded(&w);
        let mut res = live(&base, Reserve { held: 20_000 * KAS1, ..base.s });
        let mut held: Vec<XLeg> = vec![];
        let mut t0 = T0;
        let common = T0 + FEE_TERM;
        // (What the rounding of nets and parts may leave in the basis, by the paper's own bound, and below nothing.)
        let (mut allowed, mut low) = (0i64, 0i64);
        let mut gap = 0i64;
        for step in 0..26u8 {
            let roll = rng.below(10);
            if held.len() < 3 || roll < 4 {
                t0 += 400;
                let price = P10 / 2 + rng.below(P10);
                let unit = match rng.below(5) {
                    0 => 0,
                    1 | 2 => -(1 + rng.below(price / 200)),
                    _ => 1 + rng.below(price / 200),
                };
                let end = if unit == 0 { 0 } else if rng.below(3) != 0 { common } else { t0 + 1 + rng.below(FEE_TERM) };
                let leg = fleg(&w, rng.below(2) as usize, 1 + rng.below(12), if rng.below(2) == 0 { LONG } else { SHORT }, price);
                let pos = OLive { op: op2(run, step), ..cov(&w, &res, &[], 200 * KAS1) };
                let fu = [fund_at(xk(&w.w), 1 + run, step, t0)];
                let (b, _, said, _, _, next) = open_leg_state_until(&w.lib, &pos, &res, &enter, SEED, leg, unit, end, 0, &[], t0, w.payer(&w.w, &fu)).unwrap();
                let sg = signed("an entry", &b, &w.keys);
                assert_eq!(next.basis - res.s.basis, holding::basis_of(&said.leg).unwrap());
                res = nth(&sg, out_to(&sg, &w, &next.hash()), next, t0 as u64);
                held.push(said.leg);
                entries += 1;
            } else if roll < 6 {
                // A net: the first pair of one market and direction, as side A alone sends it.
                let pair = (0..held.len()).flat_map(|i| (i + 1..held.len()).map(move |k| (i, k))).find(|(i, k)| (held[*i].market, held[*i].dir) == (held[*k].market, held[*k].dir) && holding::merged(&held[*i], &held[*k], held[*i].size + held[*k].size, 0).is_ok());
                let Some((i, k)) = pair else { continue };
                let (la, lb) = (held[i], held[k]);
                let pos = OLive { op: op2(run, 100 + step), ..cov(&w, &res, &[la, lb], 40 * KAS1) };
                let fw = [fund_at(xk(&w.w), 40 + run, step, t0)];
                match position_net(&w.lib, &pos, &netter, 0, 1, w.payer(&w.w, &fw)) {
                    Ok((b, next)) => {
                        signed("a net", &b, &w.keys);
                        let one = next.legs[0];
                        assert!(holding::bound(&one).unwrap() <= holding::bound(&la).unwrap() + holding::bound(&lb).unwrap(), "a net raised the bounds");
                        let before = holding::basis_of(&la).unwrap() + holding::basis_of(&lb).unwrap();
                        let after = holding::basis_of(&one).unwrap();
                        assert!(before >= after, "a net read the basis low: {before} to {after}");
                        gap += before - after;
                        // (A sompi a unit a day for 30 days, a tick's fee of the two, and the notional's rounding.)
                        allowed += 31 * (units_of(&one) + 1) + units_of(&one) + 4 + (holding::day(&la).unwrap() + holding::day(&lb).unwrap()) / 1000 + 1;
                        held.remove(k);
                        held[i] = one;
                        nets += 1;
                    }
                    Err(_) => refused += 1,
                }
            } else if roll < 7 {
                // A part at whole units.
                let Some(i) = (0..held.len()).find(|i| units_of(&held[*i]) >= 2) else { continue };
                let l = held[i];
                let k = 1 + rng.below(units_of(&l) - 1);
                let (p1, p2) = (XLeg { size: k * l.scale, ..l }, XLeg { size: l.size - k * l.scale, ..l });
                let before = holding::basis_of(&l).unwrap();
                let after = holding::basis_of(&p1).unwrap() + holding::basis_of(&p2).unwrap();
                assert!(holding::bound(&p1).unwrap() + holding::bound(&p2).unwrap() <= holding::bound(&l).unwrap(), "a part raised the bound");
                gap += before - after;
                allowed += 33;
                low += 1;
                held[i] = p1;
                held.push(p2);
                parts += 1;
            } else {
                // A leaving of one to three legs; on a called reserve half the time.
                let k = 1 + rng.below(3.min(held.len() as i64)) as usize;
                let legs: Vec<XLeg> = (0..k).map(|_| held.remove(rng.below(held.len() as i64) as usize)).collect();
                let called = rng.below(2) == 1;
                let on = if called { live(&res, Reserve { called: t0, ..res.s }) } else { res.clone() };
                let note = left_note(&on, &Left { sid: on.s.sid, legs: legs.clone(), key: xk(&w.w), asked: 0 }, 70 + run, step);
                let ff = [fund_at(xk(&w.f), 80 + run, step, t0)];
                let script = w.script(left_script_on(&on.s, k));
                let (b, next) = if called {
                    let (b, next, _) = apply_left_called(&w.lib, &on, &note, NOTE_LEFT, 0, &script, w.payer(&w.f, &ff)).unwrap();
                    (b, next)
                } else {
                    let (b, next, _) = apply_left(&w.lib, &on, &note, &script, w.payer(&w.f, &ff)).unwrap();
                    (b, next)
                };
                let sg = signed(if called { "a leaving, called" } else { "a leaving" }, &b, &w.keys);
                assert_eq!(on.s.basis - next.basis, bases(&legs), "the script took off what the model's basis_of says");
                res = nth(&sg, 0, Reserve { called: 0, ..next }, res.daa + 1);
                leavings += 1;
                called_leavings += called as usize;
            }
            assert_eq!(res.s.basis - bases(&held), gap, "run {run}, step {step}");
            assert!(gap >= -low, "run {run}, step {step}: the basis reads low by {}", -gap);
        }
        // Every leg leaves, six at the most a note.
        while !held.is_empty() {
            let k = held.len().min(6);
            let legs: Vec<XLeg> = held.drain(..k).collect();
            let note = left_note(&res, &Left { sid: res.s.sid, legs: legs.clone(), key: xk(&w.w), asked: 0 }, 90 + run, held.len() as u8);
            let ff = [fund_at(xk(&w.f), 95 + run, held.len() as u8, t0)];
            let (b, next, _) = apply_left(&w.lib, &res, &note, &w.script(left_script_on(&res.s, k)), w.payer(&w.f, &ff)).unwrap();
            let sg = signed("the last leavings", &b, &w.keys);
            res = nth(&sg, 0, next, res.daa + 1);
        }
        assert_eq!(res.s.basis, gap);
        assert!(gap >= -low && gap <= allowed, "run {run}: {gap} stays in the basis, of {allowed} allowed");
        stuck_all.push((gap, allowed));
    }
    println!("{entries} entries, {nets} nets ({refused} refused), {parts} parts, {leavings} leavings ({called_leavings} called) at the engine; what stayed in the basis and its bound, by run: {stuck_all:?}");
    assert!(entries > 20 && nets > 3 && leavings > 8 && called_leavings > 2);
}

// ---------------------------------------------------------------- point 4: the net's rounding

/// T38b-1 (low), at the engine. Corrected: a net rounds against side A, who alone sends it. Found: in a market whose
/// unit is priced low (400 sompi, its limit 10,000: a legal leg, 1 sompi a unit a day is 25 basis points), side A's
/// net of two legs, 1 and 2 sompi a unit a day on 10^9 units each, wrote a merged unit of 1: the merged bound 600 KAS
/// where the two held 900 (300 KAS held in side B's basis for good where side B pays; side A's fee cut by a third
/// where side A pays), and a fee leg of 1 sompi a unit a day netted with one unit of no fee was forgiven whole. Now
/// the merged unit is the least that charges no less, 2: where side B pays, its clock is counted at its own day and
/// it owes at its end the 900 KAS the two owe, nothing left in the basis; where side A pays, at the two's day rounded
/// up, 1,200 KAS, the price of side A's own rounding. The fee leg netted with a leg of no fee keeps a unit of 1 and owes
/// no less; a net written with no fee where the two charge one is refused at the engine.
#[test]
fn t38b_1_a_net_of_a_cheap_unit_forgives_nothing() {
    let w = world();
    let base = seeded(&w);
    let m = &w.markets[0];
    let netter = w.script("KpfBackedNet");
    let fw = [fund(xk(&w.w), 61)];
    let cheap = |units: i64, dir: i64, unit: i64| {
        let l = XLeg { market: m.id(), committee: m.committee_id, scale: m.p.scale, price_max: 10_000, size: units * m.p.scale, dir, entry: 400 };
        if unit == 0 { leg_entered(&l, 6_000) } else { leg_entered_until(&l, 6_000, unit, 6_000 + FEE_TERM) }
    };
    let n = 1_000_000_000;
    for (dir, sign, who, owes) in [(LONG, -1, "side B pays", 900), (LONG, 1, "side A pays", 1_200)] {
        let (la, lb) = (cheap(n, dir, sign), cheap(n, dir, 2 * sign));
        assert!(holding::entry_ok(&la, 6_000) && holding::entry_ok(&lb, 6_000), "legs an entry takes");
        let pos = cov(&w, &base, &[la, lb], 40 * KAS1);
        let (b, next) = position_net(&w.lib, &pos, &netter, 0, 1, w.payer(&w.w, &fw)).unwrap();
        signed("a net of a cheap unit", &b, &w.keys);
        let one = next.legs[0];
        let (two, merged) = (holding::count(&la, la_end(&la)).unwrap() + holding::count(&lb, la_end(&lb)).unwrap(), holding::count(&one, la_end(&one)).unwrap());
        assert_eq!((holding::unit(&one).abs(), two, merged), (2, 900 * KAS1, owes * KAS1), "{who}");
        if sign < 0 {
            assert_eq!(bounds(&[la, lb]) - bounds(&[one]), 0, "nothing of side B's basis held for a fee nobody owes");
        }
        println!("{who}: two legs owing {} KAS to their end net to one owing {} KAS", two / KAS1, merged / KAS1);
    }
    // A fee leg of 1 sompi a unit a day and a leg of no fee of one unit: the merged leg keeps the fee.
    let (la, lb) = (cheap(1, LONG, 0), cheap(n, LONG, 1));
    let pos = cov(&w, &base, &[la, lb], 40 * KAS1);
    let (b, next) = position_net(&w.lib, &pos, &netter, 0, 1, w.payer(&w.w, &fw)).unwrap();
    signed("a fee leg netted with one unit of no fee", &b, &w.keys);
    assert_eq!(holding::unit(&next.legs[0]), 1, "the fee side A owes is kept");
    assert!(holding::count(&next.legs[0], la_end(&lb)).unwrap() >= holding::count(&lb, la_end(&lb)).unwrap(), "and owed no less");
    // The same net written with no fee (the merged unit nothing while the two charge something): refused.
    let mut nofee = next.clone();
    nofee.legs[0] = XLeg { committee: leg_more(kpf_protocol::backed::leg_time(&next.legs[0]), 0, 0, 0), ..next.legs[0] };
    let t = position_net_as(&w.lib, &pos, &netter, 0, 1, &nofee, w.payer(&w.w, &fw));
    assert!(t.is_err() || !accepted(&t.unwrap(), &w.keys), "a net that writes no fee where the two charge one");
}
fn la_end(l: &XLeg) -> i64 {
    holding::end(l).max(1)
}

/// T38b-1 (low), at the engine and by the model. Corrected: the net's clock, counted back from the end, is rounded up
/// where side A pays (`K = ceil(1000 S / c)`), so a leg side A pays is cut by nothing at a part and net of its own.
/// Found: rounded down, a leg of 1,000 units at 12.35 KAS, 50 bp a day (61.73 KAS a day), its end 29,999 ticks after its
/// clock, lost a tick's fee at each cycle (a part at whole units as `KpfOfferTakePart` or `KpfBidHitPart` writes it,
/// the two positions merged by `KpfBackedMerge`, the two legs netted by `KpfBackedNet`: side A's alone), 61.67 KAS over
/// 999 cycles. Now one cycle at the engine and 1,000 by the model the script is held to owe to the end what the leg
/// owed, never less; over random legs of either payer, sizes and ends, each part and net leaves what side A pays to the
/// end no lower than the part's own rounding (a sompi a part), and the net itself never lowers it.
#[test]
fn t38b_1_parts_and_nets_of_ones_own_leg_gain_nothing_over_a_thousand_cycles() {
    let w = world();
    let base = seeded(&w);
    let netter = w.script("KpfBackedNet");
    let fw = [fund(xk(&w.w), 62)];
    let e = 1_234_567_891;
    let u = e * 5_000 / 1_000_000;
    let leg = leg_entered_until(&fleg(&w, 0, 1_000, LONG, e), 6_000, u, 6_000 + 29_999 * 864);
    assert!(holding::entry_ok(&leg, 6_000) && !holding::paid_by_b(&leg));
    let end = holding::end(&leg);
    let part = |l: &XLeg, k: i64| (XLeg { size: k * l.scale, ..*l }, XLeg { size: l.size - k * l.scale, ..*l });
    // One cycle at the engine.
    let (p1, p2) = part(&leg, 1);
    let pos = cov(&w, &base, &[p1, p2], 2_000 * KAS1);
    let (b, next) = position_net(&w.lib, &pos, &netter, 0, 1, w.payer(&w.w, &fw)).unwrap();
    signed("a leg's own two parts netted", &b, &w.keys);
    let one = next.legs[0];
    assert!(holding::count(&one, end).unwrap() >= holding::count(&leg, end).unwrap(), "no less to the end");
    // A thousand cycles, by the model the script was held to above.
    let mut l = one;
    for _ in 0..1_000 {
        let (a, b) = part(&l, 1);
        let (unit, back, e2) = holding::merged(&a, &b, l.size, kpf_protocol::backed::leg_time(&l)).unwrap();
        let m = XLeg { committee: leg_more(kpf_protocol::backed::leg_time(&l), back, unit, e2), ..l };
        assert!(holding::count(&m, end).unwrap() >= holding::count(&l, end).unwrap(), "a cycle cut the fee to the end");
        l = m;
    }
    println!("1,000 cycles: {} KAS to the end, where the leg owed {} KAS", holding::count(&l, end).unwrap() as f64 / KAS1 as f64, holding::count(&leg, end).unwrap() as f64 / KAS1 as f64);
    assert!(holding::count(&l, end).unwrap() >= holding::count(&leg, end).unwrap());
    // Random legs of either payer: what side A pays (signed) to the end after a part and a net, never below what it
    // paid before but the part's own rounding; the net alone never lowers it.
    let mut x = Rng(0x0738_b1c1);
    for _ in 0..1_000 {
        let units = 2 + x.below(1_400);
        let entry = 1_000_000_000 + x.below(1_000_000_000);
        let fee = 1 + x.below(entry / 200);
        let sign = if x.below(2) == 0 { 1 } else { -1 };
        let dir = if x.below(2) == 0 { LONG } else { SHORT };
        let t0 = 6_000 + x.below(1_000_000);
        let l = leg_entered_until(&fleg(&w, 0, units, dir, entry), t0, sign * fee, t0 + 1 + x.below(FEE_TERM));
        let end = holding::end(&l);
        let (a, b) = part(&l, 1 + x.below(units - 1));
        let (unit, back, e2) = holding::merged(&a, &b, l.size, t0).unwrap();
        let m = XLeg { committee: leg_more(t0, back, unit, e2), ..l };
        let signed_end = |y: &XLeg| holding::signed(y, end).unwrap();
        let parts = signed_end(&a) + signed_end(&b);
        assert!(signed_end(&m) >= parts, "the net lowered what side A pays to the end: {l:?}");
        assert!(signed_end(&m) >= signed_end(&l) - 1, "a part and a net cut side A's fee beyond the part's sompi: {l:?}");
    }
}

// ---------------------------------------------------------------- point 3: the count past the end

/// Point 3, at the engine: a call 100 days after a leg's end counts its fee to the end and no more (side B pays:
/// side A's gain at a constant price is the bound, 15 KAS), and a call before the leg's clock counts nothing; the
/// note applied takes the bound off. Held.
#[test]
fn t38b_held_a_call_past_the_end_counts_to_the_end() {
    let w = world();
    let base = seeded(&w);
    let ff = [fund(xk(&w.f), 36)];
    let l1 = leg_entered_until(&fleg(&w, 0, 10, SHORT, P10), 0, P10 / 200, FEE_TERM);
    let reserve = live(&base, Reserve { held: 300 * KAS1, ..base.s.booked(&l1).unwrap() });
    let a1 = cov(&w, &reserve, &[l1], 5 * KAS1);
    for (t, want) in [(FEE_TERM + 100 * DAY, 15 * KAS1), (FEE_TERM - 864, holding::count(&l1, FEE_TERM - 864).unwrap())] {
        let (called, call) = reserve.s.called_at([P10, 0, 0, 0], t, reserve.s.t.keeper_fee_min);
        let call = OLive { s: call, value: CALL_HOLD as u64, id: reserve.id, op: op(91), daa: t as u64 };
        let (b, step) = call_close(&w.lib, &a1, &a1.s, None, &call, &w.script("KpfResCallClose"), w.payer(&w.f, &ff)).unwrap();
        signed("a call close", &b, &w.keys);
        assert_eq!(step.gain, want, "the call at {t}");
    }
    assert_eq!(fee_bound(&l1), Some(15 * KAS1));
}

// ---------------------------------------------------------------- point 5: KpfBackedOpenLeg's stack

/// Point 5, at the engine: `KpfBackedOpenLeg`'s stack on every branch an entry takes: no fee, a fee side A pays, a
/// fee side B pays; a row the reserve does not have yet (the loop over the four rows and the market's numbers) and
/// one it has; the gate passed by what the reserve holds and by a leg that lowers its row's requirement (a reserve of
/// next to nothing); a position of no leg and of five. The deepest is said; every one is under 244.
#[test]
fn t38b_held_openleg_stack_on_every_branch() {
    let w = world();
    let base = seeded(&w);
    let enter = w.script("KpfBackedOpenLeg");
    let u = P10 / 400;
    let mut deepest: Vec<(String, usize)> = vec![];
    let mut k = 0u8;
    let mut measure = |what: String, pos: &OLive<Position>, res: &OLive<Reserve>, leg: XLeg, unit: i64, a: &[i64]| {
        k += 1;
        let f = [fund_at(xk(&w.w), 120, k, T0)];
        let end = if unit == 0 { 0 } else { T0 + FEE_TERM };
        let (b, ..) = open_leg_state_until(&w.lib, pos, res, &enter, SEED, leg, unit, end, 0, a, T0, w.payer(&w.w, &f)).unwrap_or_else(|e| panic!("{what}: {e}"));
        let sg = signed(&what, &b, &w.keys);
        let d = (0..sg.tx.inputs.len()).map(|i| stack::deepest_at(&sg, i)).map(|(failed, d)| {
            assert!(!failed, "{what}");
            d
        }).max().unwrap();
        deepest.push((what, d));
    };
    let rich = live(&base, Reserve { held: 2_000 * KAS1, ..base.s });
    let five: Vec<XLeg> = (0..5).map(|i| leg_entered(&fleg(&w, i % 2, 1 + i as i64, if i % 2 == 0 { LONG } else { SHORT }, P10), 6_000)).collect();
    let mut booked = rich.s;
    for l in &five {
        booked = booked.booked(l).unwrap();
    }
    let with_rows = live(&base, Reserve { held: 2_000 * KAS1, ..booked });
    for (dir, unit, who) in [(LONG, 0, "no fee"), (LONG, u, "side A pays"), (SHORT, u, "side B pays"), (LONG, -u, "side B pays, long")] {
        let pos0 = cov(&w, &rich, &[], 20 * KAS1);
        measure(format!("{who}, a new row, no leg"), &pos0, &rich, fleg(&w, 2, 10, dir, P10), unit, &[]);
        let pos5 = cov(&w, &with_rows, &five, 200 * KAS1);
        measure(format!("{who}, its row, five legs"), &pos5, &with_rows, fleg(&w, 0, 1, dir, P10), unit, &[P10; 5]);
        measure(format!("{who}, a new row, five legs"), &pos5, &with_rows, fleg(&w, 3, 1, dir, P10), unit, &[P10; 5]);
    }
    // The gate passed by a leg that lowers its row's requirement: a reserve of 0.01 KAS whose row is 20 units of side
    // B short, and a leg that takes 20 back, its fee paid by side B.
    let l0 = leg_entered(&fleg(&w, 0, 20, LONG, P10), 6_000);
    let poor = live(&base, Reserve { held: KAS1 / 100, ..rich.s.booked(&l0).unwrap() });
    let pos = cov(&w, &poor, &[], 20 * KAS1);
    measure("side B pays, the gate passed by a leg that lowers its row".into(), &pos, &poor, fleg(&w, 0, 20, SHORT, P10), P10 / 100_000, &[]);
    for (what, d) in &deepest {
        println!("KpfBackedOpenLeg, {what}: {d} items at the most");
    }
    let most = deepest.iter().map(|x| x.1).max().unwrap();
    println!("KpfBackedOpenLeg: {most} of 244 at the most over {} branches", deepest.len());
    assert!(most < 244);
}

// ---------------------------------------------------------------- point 6: the heaviest payer's mass

fn key_of(w: &World, strike: i64, day: i64) -> Key {
    Key { market: w.head(0).key.market, day, of: OF_CALLS, strike }
}
fn listed(w: &World, s: Reserve, b: &Ledger, k: Key) -> (Reserve, Ledger) {
    let h = w.head(0);
    let free: Vec<usize> = (0..64).filter(|i| b.leaves[*i].is_none()).collect();
    let stands = b.row(&Key::day_of(k.market, k.day)).is_some();
    s.row_in(b, k, h.scale, h.price_max, 0, free[0], (!stands).then_some(free[1])).expect("a series is listed")
}

/// Point 6, at the engine: the heaviest transaction of the 17, `KpfResApplyLeftManyOptionCalled` (13,487 bytes, 858
/// more) applying a note of six legs, five written calls and a futures leg whose fee side B pays, and its twin not
/// called: each taken, its masses said and within a block's limits (compute and storage 500,000, transient
/// 1,000,000). Held.
#[test]
fn t38b_held_the_heaviest_option_payer_fits_a_block() {
    let w = world();
    let base = seeded(&w);
    let ff = [fund(xk(&w.f), 36)];
    let day = T0 + 1_000_000;
    let k1 = key_of(&w, P10 / 10 * 11, day);
    let (s0, b0) = listed(&w, Reserve { held: 5_000 * KAS1, ..base.s }, &Ledger::opened(), k1);
    let long = leg_entered_until(&fleg(&w, 0, 10, LONG, P10), T0, -(P10 / 400), T0 + FEE_TERM);
    let c4 = leg_entered(&XLeg { dir: 4, committee: leg_more(6_000, day, k1.strike, KAS1 / 2), ..fleg(&w, 0, 3, LONG, P10) }, T0);
    let mut s = s0.entered(&long, 0, T0).unwrap();
    let mut b = b0;
    for _ in 0..5 {
        let (s2, b2) = Reserve { cooldown: 0, ..s }.entered_d(&b, &c4, T0).unwrap();
        s = s2;
        b = b2;
    }
    for called in [0, T0] {
        let reserve = live(&base, Reserve { called, ..s });
        let legs = vec![c4, c4, c4, c4, c4, long];
        let note = left_note(&reserve, &Left { sid: s.sid, legs, key: xk(&w.w), asked: 0 }, 7, called as u8);
        let (tx, next) = if called == 0 {
            let (tx, next, _, _) = apply_left_option(&w.lib, &reserve, &b, &note, &w.script("KpfResApplyLeftManyOption"), w.payer(&w.f, &ff)).unwrap();
            (tx, next)
        } else {
            let (tx, next, _, _) = apply_left_option_called(&w.lib, &reserve, &b, &note, NOTE_LEFT, 0, &w.script("KpfResApplyLeftManyOptionCalled"), w.payer(&w.f, &ff)).unwrap();
            (tx, next)
        };
        let sg = signed("six legs applied", &tx, &w.keys);
        let d = stack::deepest("the heaviest payer", &sg);
        let m = sg.mass;
        println!("KpfResApplyLeftManyOption{}, six legs: {} bytes, compute {}, transient {}, storage {}, stack {d}", if called == 0 { "" } else { "Called" }, m.size, m.compute, m.transient, m.storage);
        assert!(m.within_block_limits(), "{m:?}");
        assert_eq!(reserve.s.basis - next.basis, holding::basis_of(&long).unwrap() + 5 * Reserve::book_of_option(&c4).unwrap().2);
    }
}
