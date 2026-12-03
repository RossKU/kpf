//! docs/DESIGN-SWITCHES.md, B.5, at the engine: the holding fee of a position with one side behind a reserve, of either
//! sign, with its end, and its bound in the reserve's basis, against the model (`holding`). And a leg with no fee,
//! written as it was before.

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::backed::{leg_entered, Bid, KIND_C_LEG_CLOSE};
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::blake2b;
use kpf_protocol::cross::{XLeg, XTerms};
use kpf_protocol::ledger::Key;
use kpf_protocol::oracle_build::{OBuilt, OLive, OSigned};
use kpf_protocol::reserve::{Left, Reserve, ReserveRow, RowHead, NOTE_MIN, RESERVE_CARRIER};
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
#[allow(dead_code)]
fn accepted(b: &OBuilt, keys: &KeySet) -> bool {
    match b.sign(keys) {
        Ok(sg) => kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok(),
        Err(_) => false,
    }
}
/// A transaction signed and taken by the engine; the most items its stacks held is said, under 244.
fn signed(what: &str, b: &OBuilt, keys: &KeySet) -> OSigned {
    let sg = b.sign(keys).unwrap_or_else(|e| panic!("{what}: {e}"));
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    assert!(v.is_ok(), "{what}: {:?}", v.errors());
    stack::deepest(what, &sg);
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
    #[allow(dead_code)]
    fn head(&self, i: usize) -> RowHead {
        let m = &self.markets[i];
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
fn left_note(reserve: &OLive<Reserve>, n: &Left, k: u8) -> OLive<Left> {
    OLive { s: n.clone(), value: NOTE_MIN as u64, id: reserve.id, op: op(60 + k), daa: 6_200 }
}
fn opened(w: &World, reserve: &OLive<Reserve>, bid: &Bid, v: i64, n: u8) -> OLive<Bid> {
    let ff = [fund(xk(&w.f), n)];
    let anchor: Anchor = OLive { s: (), value: KAS1 as u64, id: reserve.id, op: op(n + 100), daa: 6_000 };
    let b = bid_place(&w.lib, &anchor, &w.script("KpfBidPlace"), bid, v as u64, w.payer(&w.f, &ff)).unwrap();
    let sg = signed("a bid opened", &b, &w.keys);
    let at = sg.tx.outputs.iter().position(|o| o.script_public_key == hash_spk(&w.lib, &bid.hash())).expect("the bid");
    nth(&sg, at, *bid, 6_010)
}
fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// A leg with no fee is written as it was before B.5: an entry, a leaving stated and its note applied, two legs made
/// one, a call close and a bid's fill make the same objects, statements and arguments, to the byte, as the code of the
/// commit before the scripts changed (the digests below were taken there). The library's id differs, as every
/// library's does with its scripts, so the outputs' scripts are not compared: what is is the state each output pays to
/// and its value, what each statement says, and the numbers the builders gave the scripts.
#[test]
fn b5_a_leg_with_no_fee_is_written_as_it_was_before() {
    let w = world();
    let base = seeded(&w);
    let fw = [fund(xk(&w.w), 41)];
    let mut parts: Vec<Vec<u8>> = vec![];
    // (The values of the outputs but the change, which is less by the fee of the transaction's mass.)
    let outs = |b: &OBuilt| -> Vec<u8> { b.tx.outputs.iter().enumerate().filter(|(k, _)| Some(*k) != b.change).flat_map(|(_, o)| o.value.to_le_bytes()).collect() };
    // An entry.
    let pos = cov(&w, &base, &[], 20 * KAS1);
    let (b, st, said, marked, after, next) = open_leg_state(&w.lib, &pos, &base, &w.script("KpfBackedOpenLeg"), SEED, fleg(&w, 0, 10, LONG, P10), 5 * KAS1, &[], T0, w.payer(&w.w, &fw)).unwrap();
    let sg = signed("an entry of no fee", &b, &w.keys);
    println!("an entry of no fee: {} bytes, storage mass {}", sg.mass.size, sg.mass.storage);
    parts.push([st.position.to_vec(), st.arg.to_vec(), st.outs.hash().to_vec(), st.bond.to_le_bytes().to_vec(), said.said(), marked.hash().to_vec(), after.hash().to_vec(), next.hash().to_vec(), next.basis.to_le_bytes().to_vec(), outs(&b)].concat());
    // A leaving of one of two legs, stated; its note applied.
    let (l1, l2) = (leg_entered(&fleg(&w, 0, 10, LONG, P10), 6_000), leg_entered(&fleg(&w, 1, 4, SHORT, P10), 6_000));
    let reserve = live(&base, base.s.booked(&l1).unwrap().booked(&l2).unwrap());
    let two = cov(&w, &reserve, &[l1, l2], 40 * KAS1);
    let a = [P10 * 11 / 10, P10 * 9 / 10];
    let (b, st, s, o) = backed_state(&w.lib, &two, &w.script("KpfStmtState"), KIND_C_LEG_CLOSE, 0, 1, &a, T0, xk(&w.w), w.payer(&w.w, &fw)).unwrap();
    let sg = signed("a leaving of no fee stated", &b, &w.keys);
    println!("a leaving of no fee stated: {} bytes, storage mass {}", sg.mass.size, sg.mass.storage);
    let note = o.note.clone().expect("a note");
    parts.push([st.position.to_vec(), st.arg.to_vec(), st.outs.hash().to_vec(), s.said(), note.hash().to_vec(), note.asked.to_le_bytes().to_vec(), outs(&b)].concat());
    let nl = left_note(&reserve, &note, 1);
    let (b, after, _) = apply_left(&w.lib, &reserve, &nl, &w.script(left_script_on(&reserve.s, 1)), w.payer(&w.f, &[fund(xk(&w.f), 42)])).unwrap();
    let sg = signed("a note of no fee applied", &b, &w.keys);
    println!("a note of no fee applied: {} bytes, storage mass {}", sg.mass.size, sg.mass.storage);
    parts.push([after.hash().to_vec(), after.basis.to_le_bytes().to_vec(), outs(&b)].concat());
    // Two legs made one.
    let (n1, n2) = (leg_entered(&fleg(&w, 0, 10, LONG, P10), 5_000), leg_entered(&fleg(&w, 0, 7, LONG, P10 / 10 * 11), 6_050));
    let pn = cov(&w, &reserve, &[n1, n2], 40 * KAS1);
    let (b, next) = position_net(&w.lib, &pn, &w.script("KpfBackedNet"), 0, 1, w.payer(&w.w, &fw)).unwrap();
    let sg = signed("two legs of no fee made one", &b, &w.keys);
    println!("two legs of no fee made one: {} bytes, storage mass {}", sg.mass.size, sg.mass.storage);
    parts.push([next.hash().to_vec(), outs(&b)].concat());
    // A call close.
    let p13 = [P10 * 13 / 10, P10, 0, 0];
    let called = live(&reserve, Reserve { held: 20 * KAS1, ..reserve.s });
    let fee = called.s.t.keeper_fee_min.min(called.s.held);
    let (cr, call) = called.s.called_at(&p13, T0, fee);
    let call = OLive { s: call, value: kpf_protocol::reserve::CALL_HOLD as u64, id: reserve.id, op: op(91), daa: 6_600 };
    let _ = cr;
    let a1 = cov(&w, &reserve, &[leg_entered(&fleg(&w, 0, 10, LONG, P10), 0)], 20 * KAS1);
    let (b, step) = call_close(&w.lib, &a1, &a1.s, None, &call, &w.script("KpfResCallClose"), w.payer(&w.f, &[fund(xk(&w.f), 36)])).unwrap();
    let sg = signed("a call close of no fee", &b, &w.keys);
    println!("a call close of no fee: {} bytes, storage mass {}", sg.mass.size, sg.mass.storage);
    parts.push([step.note_hash().to_vec(), step.gain.to_le_bytes().to_vec(), step.user.to_le_bytes().to_vec(), outs(&b)].concat());
    // A bid's fill.
    let lb = leg_entered(&fleg(&w, 0, 10, LONG, P10), 6_000);
    let rb = live(&base, base.s.booked(&lb).unwrap());
    let pb = cov(&w, &rb, &[lb], 20 * KAS1);
    let bid = Bid { sid: rb.s.sid, key: xk(&w.f), tpl: Bid::template(&pb.s.terms(), &lb), direction: LONG, price: P10 / 10 * 12, left: 12 * lb.scale, cmax: 3 * KAS1, floor: KAS1, fmax: 0, upto: 6_000 + 3 * 864_000 };
    let lbid = opened(&w, &rb, &bid, 100 * KAS1, 62);
    let (b, mine, after, pay) = bid_hit(&w.lib, &pb, &lbid, &w.script("KpfBidHit"), w.payer(&w.w, &fw)).unwrap();
    let sg = signed("a bid's fill of no fee", &b, &w.keys);
    println!("a bid's fill of no fee: {} bytes, storage mass {}", sg.mass.size, sg.mass.storage);
    parts.push([mine.hash().to_vec(), after.hash().to_vec(), pay.to_le_bytes().to_vec(), outs(&b)].concat());
    let got: Vec<String> = parts.iter().map(|p| hex(&blake2b(p))).collect();
    let want: [&str; 6] = ["30d8789e7a77477c542889b0442862b2b0533062e3534194d061d392530df7c3", "8790ea48cc92949a33a093aea3aa71717c00af75039bb477bc22ff305f5275c5", "d11b276bcafb728478c3e58ffe876e0141af2d6aca84d3255706412e52e804cd", "9ef8a0975862a5abf61f71043320d0c22bc9e54892f5fd7e49022ec8de391336", "df13262b7afb70fb68959e1eba2435fcb141010db47bd0b3f4170a8b80994532", "2c863c1e193bfbb0ebddfb9bd768266365c3f58b7f5bc2adf0f8a81e8540c3ca"];
    assert_eq!(got, want.map(String::from).to_vec());
}

// ---------------------------------------------------------------- B.5 at the engine

use kpf_protocol::backed::{fee_bound, leg_entered_until, leg_more, CEnterSaid, Marked, FEE_TERM};
use kpf_protocol::holding;
use kpf_protocol::thin::Statement;

/// The output of a transaction that pays to the state `h`.
fn out_to(sg: &OSigned, w: &World, h: &[u8; 32]) -> usize {
    sg.tx.outputs.iter().position(|o| o.script_public_key == hash_spk(&w.lib, h)).expect("the output")
}

/// B.5, items 1, 2 and 5. A futures leg enters with a fee of either sign and an end after the entry and at most 30
/// days on: `KpfBackedOpenLeg` takes it, and the reserve after holds the leg's bound in its basis where side B pays (a
/// long at a fee below nothing, a short at one above), nothing more where side A pays. Refused where written by hand:
/// the bound left out of the basis or a sompi more in it, a fee with no end, an end at the entry or a DAA beyond 30
/// days, an end with no fee, a fee above the cap below nothing.
#[test]
fn b5_an_entry_of_either_sign_says_its_end_and_holds_its_bound_in_the_basis() {
    let w = world();
    let reserve = seeded(&w);
    let pos = cov(&w, &reserve, &[], 20 * KAS1);
    let f = [fund(xk(&w.w), 33)];
    let enter = w.script("KpfBackedOpenLeg");
    let u = P10 / 400;
    for (dir, unit, end) in [(LONG, u, T0 + FEE_TERM), (LONG, -u, T0 + FEE_TERM), (SHORT, u, T0 + 1), (SHORT, -u, T0 + 864_000), (SHORT, u, T0 + FEE_TERM)] {
        let (b, _, said, _, _, next) = open_leg_state_until(&w.lib, &pos, &reserve, &enter, SEED, fleg(&w, 0, 10, dir, P10), unit, end, 5 * KAS1, &[], T0, w.payer(&w.w, &f)).unwrap();
        let sg = signed(&format!("an entry: way {dir}, {unit} a unit a day to {end}"), &b, &w.keys);
        let b_pays = (dir == LONG) == (unit < 0);
        let count = holding::count(&said.leg, end).unwrap();
        assert_eq!((said.leg.committee, fee_bound(&said.leg), next.basis - reserve.s.basis), (leg_more(T0, 0, unit, end), Some(if b_pays { count } else { 0 }), holding::basis_of(&said.leg).unwrap()));
        assert!(count > 0 || end == T0 + 1);
        sg.tx.outputs.get(out_to(&sg, &w, &next.hash())).expect("the reserve after");
        println!("an entry, way {dir}, {unit} a unit a day to {end}: {} bytes, bound {}", sg.mass.size, fee_bound(&said.leg).unwrap());
    }
    // By hand: an entry whose leg says another fee or end, or a reserve after of another basis.
    let (_, st, said, _, _, next) = open_leg_state_until(&w.lib, &pos, &reserve, &enter, SEED, fleg(&w, 0, 10, LONG, P10), -u, T0 + FEE_TERM, 5 * KAS1, &[], T0, w.payer(&w.w, &f)).unwrap();
    let by_hand = |more: [u8; 32], off: i64| {
        let lied = XLeg { committee: more, ..said.leg };
        let marked = Marked(Position { legs: vec![lied], a_counter_margin: 1, a_margin: pos.s.a_margin + said.add, ..pos.s.clone() });
        let said2 = CEnterSaid { leg: lied, ..said.clone() };
        let st2 = Statement { position: marked.hash(), arg: said2.arg(), ..st };
        let next2 = Reserve { basis: reserve.s.basis + holding::basis_of(&lied).unwrap() + off, ..next };
        open_leg_state_as(&w.lib, &pos, &reserve, &enter, SEED, w.markets[0].committee_id, &st2, &said2, &next2, w.payer(&w.w, &f)).is_ok_and(|t| accepted(&t, &w.keys))
    };
    let honest = leg_more(T0, 0, -u, T0 + FEE_TERM);
    assert!(by_hand(honest, 0), "as the builder writes it");
    let b = holding::bound(&said.leg).unwrap();
    for (what, more, off) in [
        ("the bound left out of the basis", honest, -b),
        ("a sompi more in the basis", honest, 1),
        ("a fee with no end", leg_more(T0, 0, -u, 0), 0),
        ("an end at the entry", leg_more(T0, 0, -u, T0), 0),
        ("an end a DAA beyond 30 days", leg_more(T0, 0, -u, T0 + FEE_TERM + 1), 0),
        ("an end with no fee", leg_more(T0, 0, 0, T0 + 1), 0),
        ("a fee above the cap, below nothing", leg_more(T0, 0, -(P10 / 200) - 1, T0 + FEE_TERM), 0),
    ] {
        assert!(!by_hand(more, off), "{what}");
    }
}

/// B.5, item 7. The gate of an entry asks the leg's bound beside its row: a reserve that holds the row's requirement
/// with the leg takes a leg whose fee side A pays, and not the same leg whose fee side B pays until it holds the bound
/// more. Written by hand without the gate, the script refuses it.
#[test]
fn b5_the_gate_of_an_entry_asks_the_legs_bound_beside_its_row() {
    let w = world();
    let base = seeded(&w);
    let pos = cov(&w, &base, &[], 20 * KAS1);
    let f = [fund(xk(&w.w), 33)];
    let enter = w.script("KpfBackedOpenLeg");
    let leg = fleg(&w, 0, 10, SHORT, P10);
    let u = P10 / 400;
    let end = T0 + FEE_TERM;
    let at = |h: i64| live(&base, Reserve { held: h, ..base.s });
    let b = fee_bound(&leg_entered_until(&leg, T0, u, end)).unwrap();
    let least = (1..).map(|k| k * KAS1 / 10).find(|h| at(*h).s.entered(&leg_entered(&leg, T0), 0, T0).is_ok()).unwrap();
    let ok = |h: i64, unit: i64| open_leg_state_until(&w.lib, &pos, &at(h), &enter, SEED, leg, unit, end, 5 * KAS1, &[], T0, w.payer(&w.w, &f)).is_ok_and(|t| accepted(&t.0, &w.keys));
    assert!(b > 0 && ok(least, -u) && !ok(least, u) && ok(least + b, u), "least {least}, bound {b}");
    let h = least + b - KAS1 / 10;
    let x = at(h);
    let (st, said, _, _) = pos.s.c_enter_until(leg, u, end, 5 * KAS1, 0, &[], T0, pos.value as i64).unwrap();
    let next = Reserve { held: h, ..at(least + b).s.entered(&said.leg, 0, T0).unwrap() };
    let t = open_leg_state_as(&w.lib, &pos, &x, &enter, SEED, w.markets[0].committee_id, &st, &said, &next, w.payer(&w.w, &f));
    assert!(t.is_err() || !accepted(&t.unwrap(), &w.keys), "the gate without the leg's bound");
}

/// B.5, item 8. Two legs of one payer and one end are made one by `KpfBackedNet` with the model's unit, clock and end,
/// for each of the four ways the sign falls; a unit a sompi more or less, a clock a tick off, another end or no fee
/// said are refused. Two legs of two payers, or of two ends, are made one by no builder and refused by the script.
#[test]
fn b5_two_legs_of_one_payer_and_one_end_are_made_one_and_no_other() {
    let w = world();
    let base = seeded(&w);
    let script = w.script("KpfBackedNet");
    let fw = [fund(xk(&w.w), 61)];
    let with = |l: XLeg, t: i64, back: i64, unit: i64, end: i64| XLeg { committee: leg_more(t, back, unit, end), ..l };
    let end = 5_000 + FEE_TERM;
    let refused = |pos: &OLive<Position>, next: &Position, what: &str| {
        let t = position_net_as(&w.lib, pos, &script, 0, 1, next, w.payer(&w.w, &fw));
        assert!(t.is_err() || !accepted(&t.unwrap(), &w.keys), "{what}");
    };
    for (dir, s) in [(LONG, 1), (LONG, -1), (SHORT, 1), (SHORT, -1)] {
        let la = with(fleg(&w, 0, 10, dir, P10), 5_000, 0, s * P10 / 40, end);
        let lb = with(fleg(&w, 0, 7, dir, P10 / 10 * 11), 6_050, 865_000, s * P10 / 100, end);
        let pos = cov(&w, &base, &[la, lb], 40 * KAS1);
        let (b, next) = position_net(&w.lib, &pos, &script, 0, 1, w.payer(&w.w, &fw)).unwrap();
        let sg = signed(&format!("two legs made one, way {dir}, sign {s}"), &b, &w.keys);
        let one = next.legs[0];
        let (u, bk, e) = holding::merged(&la, &lb, la.size + lb.size, 6_050).unwrap();
        assert_eq!((one.committee, e), (leg_more(6_050, bk, u, e), end));
        assert!(fee_bound(&one).unwrap() <= fee_bound(&la).unwrap() + fee_bound(&lb).unwrap());
        println!("a net, way {dir}, sign {s}: {} bytes; the merged unit {u}, before {bk}; bounds {} and {} to {}", sg.mass.size, fee_bound(&la).unwrap(), fee_bound(&lb).unwrap(), fee_bound(&one).unwrap());
        for (what, db, du, de) in [("a unit's fee a sompi more", 0, s, 0), ("a sompi less", 0, -s, 0), ("a tick more back", 864, 0, 0), ("a tick less back", -864, 0, 0), ("another end", 0, 0, -1), ("no fee said", -bk, -u, -e)] {
            let mut wrong = next.clone();
            wrong.legs[0] = with(one, 6_050, bk + db, u + du, e + de);
            refused(&pos, &wrong, what);
        }
        // Two payers: the second leg's fee of the other sign. Two ends: the second's a DAA earlier.
        for (what, lb2) in [("two payers", with(lb, 6_050, 865_000, -s * P10 / 100, end)), ("two ends", with(lb, 6_050, 865_000, s * P10 / 100, end - 1))] {
            let pos2 = cov(&w, &base, &[la, lb2], 40 * KAS1);
            assert!(position_net(&w.lib, &pos2, &script, 0, 1, w.payer(&w.w, &fw)).is_err(), "{what}: no builder");
            refused(&pos2, &next, what);
        }
    }
    // A fee leg and one of no fee: the fee leg's end.
    let la = with(fleg(&w, 0, 10, SHORT, P10), 5_000, 0, P10 / 40, end);
    let lb = with(fleg(&w, 0, 3, SHORT, P10), 6_020, 0, 0, 0);
    let pos = cov(&w, &base, &[la, lb], 40 * KAS1);
    let (b, next) = position_net(&w.lib, &pos, &script, 0, 1, w.payer(&w.w, &fw)).unwrap();
    signed("a leg with a fee and one without made one", &b, &w.keys);
    assert_eq!(kpf_protocol::backed::fee_end(&next.legs[0]), end);
}

/// B.5, items 5 and 6, over random sequences at the engine. Entries of legs with fees of either sign or none, each by
/// `KpfBackedOpenLeg`, and leavings of one to three of them, each a note applied by `KpfResApplyLeft` or
/// `KpfResApplyLeftMany`: after every step the reserve's basis is the sum, over the legs it holds, of their notional at
/// entry as side B's and of the bound of each whose fee side B pays.
#[test]
fn b5_the_basis_after_every_entry_and_leaving_holds_the_bounds_of_the_legs_side_b_pays() {
    let w = world();
    let enter = w.script("KpfBackedOpenLeg");
    let mut x = 0x00b5_e001u64;
    let mut below = |n: i64| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x % n.max(1) as u64) as i64
    };
    let (mut entries, mut leavings, mut bounded) = (0, 0, 0);
    for run in 0..3u8 {
        let base = seeded(&w);
        let mut res = live(&base, Reserve { held: 2_000 * KAS1, ..base.s });
        let mut held: Vec<XLeg> = vec![];
        let mut t0 = T0;
        for step in 0..14u8 {
            let n = 30 * run + step;
            if held.len() < 2 || below(3) != 0 {
                t0 += 200;
                let price = P10 / 2 + below(P10);
                let unit = match below(4) {
                    0 => 0,
                    1 => -(1 + below(price / 200)),
                    _ => 1 + below(price / 200),
                };
                let end = if unit == 0 { 0 } else { t0 + 1 + below(FEE_TERM) };
                let leg = fleg(&w, below(2) as usize, 1 + below(20), if below(2) == 0 { LONG } else { SHORT }, price);
                let pos = OLive { op: op(110 + n % 100), ..cov(&w, &res, &[], 200 * KAS1) };
                let fu = [KeyUtxo { daa: t0 as u64, ..fund(xk(&w.w), 1 + n % 100) }];
                let (b, _, said, _, _, next) = open_leg_state_until(&w.lib, &pos, &res, &enter, SEED, leg, unit, end, 0, &[], t0, w.payer(&w.w, &fu)).unwrap();
                let sg = signed("an entry of the sequence", &b, &w.keys);
                res = nth(&sg, out_to(&sg, &w, &next.hash()), next, t0 as u64);
                bounded += (fee_bound(&said.leg).unwrap() > 0) as usize;
                held.push(said.leg);
                entries += 1;
            } else {
                let k = 1 + below(3.min(held.len() as i64)) as usize;
                let legs: Vec<XLeg> = (0..k).map(|_| held.remove(below(held.len() as i64) as usize)).collect();
                let note = left_note(&res, &Left { sid: res.s.sid, legs, key: xk(&w.w), asked: 0 }, n % 100);
                let ff = [fund(xk(&w.f), 101 + n % 100)];
                let (b, next, _) = apply_left(&w.lib, &res, &note, &w.script(left_script_on(&res.s, k)), w.payer(&w.f, &ff)).unwrap();
                let sg = signed("a leaving of the sequence", &b, &w.keys);
                res = nth(&sg, 0, next, res.daa + 1);
                leavings += 1;
            }
            let want: i64 = held.iter().map(|l| holding::basis_of(l).unwrap()).sum();
            assert_eq!(res.s.basis, want, "run {run}, step {step}");
        }
    }
    println!("{entries} entries ({bounded} of them with a bound) and {leavings} leavings at the engine");
    assert!(entries > 20 && leavings > 5 && bounded > 5);
}

/// B.5, items 7 and 10. A reserve whose own fees bring it below its lower level is called, and the call is answered
/// right by `KpfResAnswerCall` (the same reserve with no fee is not callable, and its call is answered wrong). Its
/// position is closed under the call: its leg is paid its fee to the call's time, as a gain, by `KpfResCallClose`; the
/// note applied by `KpfResApplyLeftCalled` takes the leg's bound off the basis with its entry.
#[test]
fn b5_a_reserve_made_callable_by_its_own_fees_is_called_and_its_legs_paid_as_a_call_pays() {
    use kpf_protocol::reserve::{Draw, NOTE_LIQUIDATE, CALL_HOLD};
    let w = world();
    let base = seeded(&w);
    let (ff, fw) = ([fund(xk(&w.f), 36)], [fund(xk(&w.w), 37)]);
    // Two positions, each of ten units short from 10 (side B long) at 50 bps a day for 30 days from 0: side B pays
    // 0.5 KAS a day, 15 KAS each. The reserve holds 30 KAS.
    let l = |k: i64| leg_entered_until(&fleg(&w, 0, 10, SHORT, P10), 0, k * P10 / 200, if k == 0 { 0 } else { FEE_TERM });
    let (l1, l0) = (l(1), l(0));
    let reserve = live(&base, Reserve { held: 30 * KAS1, ..base.s.booked(&l1).unwrap().booked(&l1).unwrap().booked(&l1).unwrap() });
    let plain = live(&base, Reserve { held: 30 * KAS1, ..base.s.booked(&l0).unwrap().booked(&l0).unwrap().booked(&l0).unwrap() });
    assert_eq!((fee_bound(&l1), reserve.s.basis - plain.s.basis), (Some(15 * KAS1), 45 * KAS1));
    let p = [P10, 0, 0, 0];
    assert!(reserve.s.call_due(&p) && !plain.s.call_due(&p), "callable by its fees alone");
    let fee = reserve.s.t.keeper_fee_min;
    let judged = |on: &OLive<Reserve>| -> bool {
        let (b, st, d) = reserve_call(&w.lib, on, &w.script("KpfStmtState"), p, T0, xk(&w.w), w.payer(&w.w, &fw)).unwrap_or_else(|_| {
            let d = Draw { amount: 0, prices: p.into() };
            let (next, call) = on.s.called_at(&p, T0, fee);
            let outs = kpf_protocol::thin::Outs::with_notes(&[(kpf_protocol::thin::Out { key: false, to: next.hash(), value: on.value as i64 - fee - CALL_HOLD }, false), (kpf_protocol::thin::Out { key: false, to: call.hash(), value: CALL_HOLD }, true), (kpf_protocol::thin::Out { key: true, to: xk(&w.w), value: fee }, false)]).unwrap();
            let st = Statement { position: on.s.hash(), dispute_period: on.s.dispute_period, max_delay: on.s.t.late_daa, kind: kpf_protocol::reserve::KIND_CALL, t0: T0, arg: blake2b(&on.s.traced(&d, true).unwrap().said()), outs, bond: on.s.call_bond(), stater_key: xk(&w.w), held: on.value as i64 };
            let s = &on.s;
            let b = state_raw(&w.lib, on, &s.fixed_hash(), &s.moving(), &st, &s.traced(&d, true).unwrap().said(), s.form(), &w.script("KpfStmtState"), w.payer(&w.w, &fw)).unwrap();
            (b, st, d)
        });
        let sg = signed("a call stated", &b, &w.keys);
        let stated = nth(&sg, 0, st, 6_510);
        let (pb, q) = point_dispute(&w.lib, &stated, &w.script("KpfStmtDisputePoint"), xk(&w.f), 0, w.payer(&w.f, &ff)).unwrap();
        let q = nth(&signed("the call's end disputed", &pb, &w.keys), 0, q, 6_520);
        let (ab, right) = answer_call(&w.lib, &q, &on.s, &d, &w.script("KpfResAnswerCall"), xk(&w.f), w.payer(&w.f, &ff), None).unwrap();
        signed("the call's end answered", &ab, &w.keys);
        let forced = answer_call(&w.lib, &q, &on.s, &d, &w.script("KpfResAnswerCall"), xk(&w.f), w.payer(&w.f, &ff), Some(!right));
        assert!(forced.is_err() || !accepted(&forced.unwrap().0, &w.keys), "answered the other way");
        right
    };
    assert!(judged(&reserve) && !judged(&plain), "the call is right of the reserve that pays the fees, wrong of the one that does not");
    // The call, and a position closed under it at 10, the call's time 6,500: its leg's fee to then.
    let (called, call) = reserve.s.called_at(&p, T0, fee);
    let called = OLive { s: called, value: reserve.value - fee as u64 - CALL_HOLD as u64, op: op(90), daa: 6_600, ..reserve.clone() };
    let call = OLive { s: call, value: CALL_HOLD as u64, id: reserve.id, op: op(91), daa: 6_600 };
    let a1 = cov(&w, &reserve, &[l1], 5 * KAS1);
    let (b, step) = call_close(&w.lib, &a1, &a1.s, None, &call, &w.script("KpfResCallClose"), w.payer(&w.f, &ff)).unwrap();
    let sg = signed("a position closed under the call, paid its fee", &b, &w.keys);
    let owed = holding::count(&l1, T0).unwrap();
    assert_eq!((step.gain, step.note.asked), (owed, owed), "its gain is the fee to the call's time");
    let note = nth(&sg, out_to(&sg, &w, &step.note_hash()), step.note.clone(), 6_610);
    let (b, next, _) = apply_left_called(&w.lib, &called, &note, NOTE_LIQUIDATE, step.young, &w.script(left_script_on(&called.s, 1)), w.payer(&w.f, &ff)).unwrap();
    signed("the note applied to the called reserve", &b, &w.keys);
    assert_eq!(called.s.basis - next.basis, holding::basis_of(&l1).unwrap(), "the leg's entry and its bound off the basis");
    // The same under `KpfResCallCloseOneLeg`.
    let (b, one) = call_close(&w.lib, &a1, &a1.s, None, &call, &w.script("KpfResCallCloseOneLeg"), w.payer(&w.f, &ff)).unwrap();
    signed("a position of one leg closed under the call", &b, &w.keys);
    assert_eq!(one.gain, owed);
    // A position of two such legs: its note of two applied by `KpfResApplyLeftManyCalled`, both bounds off.
    let a2 = OLive { op: op(81), ..cov(&w, &reserve, &[l1, l1], 5 * KAS1) };
    let (b, two) = call_close(&w.lib, &a2, &a2.s, None, &call, &w.script("KpfResCallClose"), w.payer(&w.f, &ff)).unwrap();
    let sg = signed("a position of two legs closed under the call", &b, &w.keys);
    assert_eq!(two.gain, 2 * owed);
    let note2 = nth(&sg, out_to(&sg, &w, &two.note_hash()), two.note.clone(), 6_620);
    let after = OLive { s: next, op: op(92), ..called.clone() };
    let (b, last, _) = apply_left_called(&w.lib, &after, &note2, NOTE_LIQUIDATE, two.young, &w.script(left_script_on(&after.s, 2)), w.payer(&w.f, &ff)).unwrap();
    signed("the note of two applied to the called reserve", &b, &w.keys);
    assert_eq!(after.s.basis - last.basis, 2 * holding::basis_of(&l1).unwrap());
}

/// B.5, item 9. A bid's most fee is signed. A bid that asks to be paid at least a unit a day (`fmax` below nothing) is
/// placed by `KpfBidPlace`; a position whose leg side B pays fills it, whole and in part, and its user is paid its
/// coins, what its leg gained and the fee owed to it to the bid's time. A leg that pays the bidder less than it asks,
/// or one the bidder would pay, fills no such bid.
#[test]
fn b5_a_bid_that_asks_to_be_paid_takes_a_leg_that_pays_it_and_counts_the_fee() {
    let w = world();
    let base = seeded(&w);
    let fw = [fund(xk(&w.w), 63)];
    let mut only_w = KeySet::new();
    only_w.add_keypair(w.w);
    let u = P10 / 40;
    let l1 = leg_entered_until(&fleg(&w, 0, 10, LONG, P10), 6_000, -u, 6_000 + FEE_TERM);
    let reserve = live(&base, base.s.booked(&l1).unwrap());
    let a1 = cov(&w, &reserve, &[l1], 20 * KAS1);
    let upto = 6_000 + 3 * 864_000;
    let bid = Bid { sid: reserve.s.sid, key: xk(&w.f), tpl: Bid::template(&a1.s.terms(), &l1), direction: LONG, price: P10 / 10 * 12, left: 12 * l1.scale, cmax: 3 * KAS1, floor: KAS1, fmax: -u, upto };
    let live_bid = opened(&w, &reserve, &bid, 100 * KAS1, 62);
    // Whole: 20 KAS of coins, 20 gained at 12, and three days of 2.5 KAS owed to the position.
    let (b, _, after, pay) = bid_hit(&w.lib, &a1, &live_bid, &w.script("KpfBidHit"), w.payer(&w.w, &fw)).unwrap();
    signed("a position paid a fee, handed to a bid that asks one", &b, &only_w);
    assert_eq!((pay, after.left), (40 * KAS1 + 75 * KAS1 / 10, 2 * l1.scale));
    let (b, _, _, _, pay) = bid_hit_part(&w.lib, &a1, &live_bid, &w.script("KpfBidHitPart"), 4 * l1.scale, w.payer(&w.w, &fw)).unwrap();
    signed("a part of it", &b, &only_w);
    assert_eq!(pay, 8 * KAS1 + 8 * KAS1 + 3 * KAS1);
    // A leg that pays less than the bid asks, or that side A pays: no fill.
    for (what, unit) in [("a sompi a unit a day less", -u + 1), ("a fee side A pays", u)] {
        let l2 = leg_entered_until(&fleg(&w, 0, 10, LONG, P10), 6_000, unit, 6_000 + FEE_TERM);
        let r2 = live(&base, base.s.booked(&l2).unwrap());
        let a2 = cov(&w, &r2, &[l2], 20 * KAS1);
        let b2 = Bid { tpl: Bid::template(&a2.s.terms(), &l2), ..bid };
        let lb2 = opened(&w, &r2, &b2, 100 * KAS1, 64);
        assert!(bid_hit(&w.lib, &a2, &lb2, &w.script("KpfBidHit"), w.payer(&w.w, &fw)).is_err(), "{what}");
    }
}
