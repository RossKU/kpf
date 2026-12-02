//! Review T27: three open items of `docs/ARCHITECTURE-CLEARING.md`, written over the position family (the default
//! build runs them).
//!
//! - **A9** (T22's list): the tests of `lib_check`, `registry_check` and `sign_apart` were written over a position and
//!   ran only in the build with `legacy`. Here each is over a position, its reserve, and the transactions of the position
//!   family that two users sign (a hand-over, a position's opening, an entry).
//! - **Z4** (T21): "an addition to the account lands it again (not run)": a position that landed before the day, with two
//!   legs that gained and a reserve short of coins, waits for ever as it is, and leaves once an addition has landed it
//!   again a max delay after the day. Run at the engine.
//! - **L6** (T23): docs 15.21's kinds 9 (a step stated by a keeper) and 10 (an entry), each by a test of its own: the
//!   bond is the rule's, with no 5 KAS in it for a note, as it was.
//!
//! A test whose name begins `t27_` that passes pins what was read to be right. One marked `#[ignore = "T27-n ..."]` states
//! what should hold and does not (none here).

#![allow(dead_code, unused_imports, unused_variables, clippy::too_many_arguments, clippy::type_complexity)]

use kaspa_consensus_core::hashing::covenant_id::covenant_id;
use kaspa_consensus_core::tx::{CovenantBinding, ScriptPublicKey, Transaction, TransactionId, TransactionInput, TransactionOutpoint, TransactionOutput};
use kaspa_consensus_core::Hash;
use kpf_protocol::ledger::{Ledger, Key, OF_CALLS};
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::blake2b;
use kpf_protocol::backed::{leg_entered, leg_more, KIND_C_ENTER, KIND_C_LEG_CLOSE, KIND_C_MARK, KIND_C_LIQUIDATE};
use kpf_protocol::cross::{XLeg, XTerms, SIDE_A};
use kpf_protocol::oracle_build::{OBuilt, OLive, OPartial, OSigned};
use kpf_protocol::reserve::{note_back, RowHead, Reserve, ReserveRow, NOTE_BACK, NOTE_MIN, RESERVE_CARRIER};
use kpf_protocol::state::{LONG, SHORT};
use kpf_protocol::thin::{Position, Statement, TObj};
use kpf_protocol::thin_build::*;
use kpf_protocol::tx::{p2pk_spk, KeySet, KeyUtxo, MIN_FEE_RATE};
use kpf_protocol::verify::{run_raw, verify, Meter};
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
        Ok(sg) => verify(&sg.tx, &sg.entries).is_ok(),
        Err(_) => false,
    }
}
fn signed(what: &str, b: &OBuilt, keys: &KeySet) -> OSigned {
    let sg = b.sign(keys).unwrap_or_else(|e| panic!("{what}: {e}"));
    let v = verify(&sg.tx, &sg.entries);
    assert!(v.is_ok(), "{what}: {:?}", v.errors());
    sg
}
fn nth<T>(sg: &OSigned, i: usize, s: T, daa: u64) -> OLive<T> {
    let o = &sg.tx.outputs[i];
    OLive { s, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: i as u32 }, daa }
}
fn only_keys(ks: &[&Keypair]) -> KeySet {
    let mut s = KeySet::new();
    for k in ks {
        s.add_keypair(**k);
    }
    s
}
fn paid_to(sg: &OSigned, key: &[u8; 32]) -> u64 {
    sg.tx.outputs.iter().filter(|o| o.script_public_key == p2pk_spk(key)).map(|o| o.value).sum()
}
fn out_at(sg: &OSigned, spk: &ScriptPublicKey) -> usize {
    sg.tx.outputs.iter().position(|o| &o.script_public_key == spk).expect("the output")
}

struct World {
    c: Keypair,
    w: Keypair,
    f: Keypair,
    keys: KeySet,
    markets: Vec<CMarket>,
    lib: [u8; 32],
    scripts: Vec<LibScript>,
    /// The library's genesis, signed.
    genesis: Transaction,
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
    World { c, w, f, keys, markets, lib, scripts: lib_scripts(&gs.tx, 6_000), genesis: gs.tx }
}

/// A reserve of 100 KAS with no leg, owned by `owner`, whose id is what a position and an entry hold it to.
fn seeded_by(w: &World, owner: [u8; 32]) -> OLive<Reserve> {
    let s = Reserve { t: w.terms(), rows: [ReserveRow::EMPTY; 4].into(), owner, held: 100 * KAS1, cooldown: 0, dispute_period: 600, bond_bps: 1_000, sid: [0x5d; 32], basis: 0, called: 0, owed: 0, claims: Default::default(), root: Reserve::root_opened(), dgross: 0 }.seeded(&SEED, &w.markets[0].committee_id);
    OLive { s, value: (s.held + RESERVE_CARRIER) as u64, id: Some(Hash::from_bytes([0x73; 32])), op: op(12), daa: 6_100 }
}
fn seeded(w: &World) -> OLive<Reserve> {
    seeded_by(w, xk(&w.c))
}
fn live(base: &OLive<Reserve>, s: Reserve) -> OLive<Reserve> {
    OLive { s, value: (s.held + RESERVE_CARRIER) as u64, ..base.clone() }
}
/// A reserve-backed position of the user `a` under `shard`, the reserve's holder its side B, landed at 6,100.
fn cov_by(w: &World, reserve: &OLive<Reserve>, a: [u8; 32], b: [u8; 32], legs: &[XLeg], coins: i64) -> OLive<Position> {
    let s = Position { t: w.terms(), legs: legs.to_vec(), a_key: a, b_key: b, a_margin: coins, b_margin: 0, cooldown: 0, dispute_period: 600, bond_bps: 1_000, a_counter_margin: legs.len() as i64, b_counter_margin: 0, reserve: Some(reserve.s.sid) };
    OLive { s, value: coins as u64, id: reserve.id, op: op(80), daa: 6_100 }
}
fn cov(w: &World, reserve: &OLive<Reserve>, legs: &[XLeg], coins: i64) -> OLive<Position> {
    cov_by(w, reserve, xk(&w.w), xk(&w.c), legs, coins)
}
/// A futures leg of market `i`, as a statement says it (its entry time is not yet written: `leg_entered`).
fn fleg_raw(w: &World, i: usize, units: i64, dir: i64, entry: i64) -> XLeg {
    let m = &w.markets[i];
    XLeg { market: m.id(), committee: m.committee_id, scale: m.p.scale, price_max: m.p.price_max, size: units * m.p.scale, dir, entry }
}
/// An option of `units` at `strike`, of the day 6,400, entered at 10 at the time 6,000 with a premium of half a KAS a
/// unit: `way` 3 a call held, 4 written.
fn opt(w: &World, way: i64, units: i64, strike: i64) -> XLeg {
    let m = &w.markets[0];
    XLeg { market: m.id(), committee: leg_more(6_000, DAY, strike, KAS1 / 2), scale: m.p.scale, price_max: m.p.price_max, size: units * m.p.scale, dir: way, entry: P10 }
}

// ================================================================================================================
// A9. `lib_check`

fn rogue_spk() -> ScriptPublicKey {
    kaspa_txscript::pay_to_script_hash_script(&[0x6d, 0x51])
}
/// The transaction with every output under a covenant id bound again, to the id those outputs give at the authorizing
/// input `auth`: a genesis that is consistent in itself, whatever it writes.
fn regenesis(t: &Transaction, auth: u16) -> Transaction {
    let mut t = t.clone();
    let bare: Vec<(u32, TransactionOutput)> = t.outputs.iter().enumerate().filter(|(_, o)| o.covenant.is_some()).map(|(i, o)| (i as u32, TransactionOutput { covenant: None, ..o.clone() })).collect();
    let id = covenant_id(t.inputs[auth as usize].previous_outpoint, bare.iter().map(|(i, o)| (*i, o)).collect::<Vec<_>>().into_iter());
    for o in t.outputs.iter_mut().filter(|o| o.covenant.is_some()) {
        o.covenant = Some(CovenantBinding { authorizing_input: auth, covenant_id: id });
    }
    t
}

/// A9, `t1b_fixed_lib_check_refuses_what_is_not_a_library` over a position. `lib_check` takes a library's genesis
/// and nothing that is not one: an output more under the id (a script anybody spends, a key's, a position of the
/// family, a reserve), in the place of a script, under a second id, by another input; a script short; a genesis that
/// writes the scripts again; and an operation of the position family (an addition to a position: it spends a script
/// and writes it back beside the object).
#[test]
fn t27_a9_lib_check_takes_a_librarys_genesis_and_nothing_that_is_not_one_over_a_position() {
    let w = world();
    let (lib, good) = (w.lib, w.genesis.clone());
    assert_eq!(lib_check(&good).unwrap(), lib);
    let first = good.outputs.iter().position(|o| o.covenant.is_some()).unwrap();
    let auth = good.outputs[first].covenant.unwrap().authorizing_input;
    assert_eq!(regenesis(&good, auth).outputs, good.outputs, "the id is the covenant id of the outputs under it");
    let libh = Hash::from_bytes(lib);
    let under = |id: Hash, a: u16, spk: ScriptPublicKey| TransactionOutput { value: 10 * KAS1 as u64, script_public_key: spk, covenant: Some(CovenantBinding { authorizing_input: a, covenant_id: id }) };
    let with = |f: &dyn Fn(&mut Transaction)| {
        let mut t = good.clone();
        f(&mut t);
        t
    };
    let base = seeded(&w);
    let pos = cov(&w, &base, &[], 20 * KAS1);
    let other_id = Hash::from_bytes([0x5a; 32]);
    let mut cases: Vec<(String, Transaction)> = vec![];
    for (what, spk) in [("a script that anybody spends", rogue_spk()), ("a key's output", p2pk_spk(&xk(&kp(66)))), ("a position of the family", hash_spk(&lib, &pos.s.hash())), ("a reserve of the family", hash_spk(&lib, &base.s.hash()))] {
        // One output more under the id; the same with the id following (a genesis consistent in itself).
        let t = with(&|t| t.outputs.push(under(libh, auth, spk.clone())));
        cases.push((format!("one output more under the id: {what}"), t.clone()));
        cases.push((format!("one output more, the id following: {what}"), regenesis(&t, auth)));
        // In the place of one of the scripts.
        let t = with(&|t| t.outputs[first].script_public_key = spk.clone());
        cases.push((format!("in the place of a script: {what}"), t.clone()));
        cases.push((format!("in the place of a script, the id following: {what}"), regenesis(&t, auth)));
        // Under a second id, or under the id by another authorizing input.
        cases.push((format!("under a second id: {what}"), with(&|t| t.outputs.push(under(other_id, auth, spk.clone())))));
        cases.push((format!("under the id by another input: {what}"), with(&|t| t.outputs.push(under(libh, auth + 1, spk.clone())))));
    }
    // A copy more of a script of the family without the id following; a script under a second id.
    cases.push(("a copy more, the id not following".into(), with(&|t| t.outputs.push(under(libh, auth, script_spk("KpfBackedDeposit").unwrap())))));
    cases.push(("a script of the family under a second id".into(), with(&|t| t.outputs.push(under(other_id, auth, script_spk("KpfBackedDeposit").unwrap())))));
    // A script short: the id not following, and following.
    let t = with(&|t| {
        t.outputs.remove(first);
    });
    cases.push(("a script short".into(), t.clone()));
    cases.push(("a script short, the id following".into(), regenesis(&t, auth)));
    // The authorizing input out of range; no output under an id; a script's address under another version.
    cases.push(("an authorizing input that is not there".into(), with(&|t| t.outputs.iter_mut().for_each(|o| {
        if let Some(c) = &mut o.covenant {
            c.authorizing_input = 9;
        }
    }))));
    cases.push(("no output under an id".into(), with(&|t| t.outputs.iter_mut().for_each(|o| o.covenant = None))));
    cases.push(("a script's address under version 1".into(), with(&|t| t.outputs[first].script_public_key = ScriptPublicKey::new(1, t.outputs[first].script_public_key.script().to_vec().into()))));
    // Not a genesis: a transaction that spends a script of the library and writes the whole set again under the id.
    let spend = |i: usize| TransactionInput::new(TransactionOutpoint { transaction_id: good.id(), index: i as u32 }, vec![], 0, 0);
    cases.push(("a later transaction that writes the scripts again".into(), with(&|t| {
        t.inputs = vec![spend(first)];
        t.outputs.iter_mut().for_each(|o| {
            if let Some(c) = &mut o.covenant {
                c.authorizing_input = 0;
            }
        });
    })));
    // An operation of the family (it spends a script and writes it back beside the object): coins added to a position.
    let f = [fund(xk(&w.w), 36)];
    let (b, _) = position_deposit(&lib, &pos, &w.script("KpfBackedDeposit"), SIDE_A, KAS1, w.payer(&w.w, &f)).unwrap();
    cases.push(("an operation of the family".into(), signed("an addition to a position", &b, &w.keys).tx));
    for (what, t) in &cases {
        let r = lib_check(t);
        assert!(r.is_err(), "lib_check takes {what}: {r:?}");
    }
    println!("T27 A9: lib_check refused {} transactions that are not a library", cases.len());
    // What it does take beside the tool's own genesis: more copies (another id, as sound), in any order.
    let more = regenesis(&with(&|t| t.outputs.push(under(libh, auth, script_spk("KpfBackedHandOver").unwrap()))), auth);
    let id2 = lib_check(&more).expect("a library with a copy more is a library");
    assert_ne!(id2, lib);
    let mut swapped = good.clone();
    let n = swapped.outputs.len();
    swapped.outputs.swap(first, n - 1);
    assert_ne!(lib_check(&regenesis(&swapped, auth)).expect("the scripts in another order"), lib);
    assert!(lib_check(&swapped).is_err(), "the scripts in another order under the first order's id");
    // And the scripts are read by what they are: a key's output in the place of one is not named.
    let honest = lib_scripts(&good, 6_000);
    let t = with(&|t| t.outputs[first].script_public_key = p2pk_spk(&xk(&kp(66))));
    assert_eq!(lib_scripts(&t, 6_000).len(), honest.len() - 1);
    for s in &honest {
        assert_eq!(good.outputs[s.op.index as usize].script_public_key, script_spk(s.s).unwrap());
    }
}

// ================================================================================================================
// A9. `registry_check`

/// A9, `t1b_b2_registry_check_takes_only_a_genesis_of_anchors_of_one_library` over a position. `registry_check` takes a
/// transaction as a registry's genesis only if everything it writes under a covenant id is an anchor of the one
/// library, under one id, and that id is the id of those outputs. Consensus takes the other genesis transactions too:
/// only the check tells them apart (here: `run_raw`'s covenant rules say so for each).
#[test]
fn t27_a9_registry_check_takes_only_a_genesis_of_anchors_of_one_library_over_a_position() {
    let w = world();
    let lib = w.lib;
    let f = vec![fund(xk(&w.w), 77)];
    let (g, id) = registry_genesis(&lib, 3, KAS1 as u64, w.payer(&w.w, &f)).unwrap();
    let gs = signed("a registry's genesis", &g, &w.keys);
    assert_eq!(registry_check(&gs.tx, &lib).unwrap(), id);
    let anchors = registry_anchors(&gs.tx, &lib, 6_000);
    assert_eq!(anchors.len(), 3);
    let bound: Vec<usize> = (0..gs.tx.outputs.len()).filter(|i| gs.tx.outputs[*i].covenant.is_some()).collect();
    assert_eq!(bound.len(), 3);
    let cov0 = gs.tx.outputs[bound[0]].covenant.unwrap();
    let auth = cov0.authorizing_input;
    let base = seeded(&w);
    let pos = cov(&w, &base, &[], 20 * KAS1);
    // A position nobody opened, and a reserve nobody opened: objects of the family among the anchors.
    let fab = hash_spk(&lib, &pos.s.hash());
    let reserve_spk = hash_spk(&lib, &base.s.hash());
    let other_lib = [0x99u8; 32];
    let rules_take = |t: &Transaction| run_raw(t, &gs.entries, Meter::Free).is_ok();
    let mut refused = 0;
    let mut no = |why: &str, t: Transaction, a_genesis: bool| {
        assert!(registry_check(&t, &lib).is_err(), "registry_check takes {why}");
        assert_eq!(rules_take(&t), a_genesis, "{why}: the covenant rules");
        refused += 1;
    };
    // An anchor replaced by a position nobody opened, the id being the id of these outputs (a true genesis).
    let mut t = gs.tx.clone();
    t.outputs[bound[1]].script_public_key = fab.clone();
    no("a genesis that writes a position among the anchors", regenesis(&t, auth), true);
    // The same as one output more.
    let mut t = gs.tx.clone();
    t.outputs.push(TransactionOutput { value: KAS1 as u64, script_public_key: fab.clone(), covenant: Some(cov0) });
    no("a genesis that writes a position after the anchors", regenesis(&t, auth), true);
    // A reserve nobody opened (an object of any other state).
    let mut t = gs.tx.clone();
    t.outputs[bound[2]].script_public_key = reserve_spk.clone();
    no("a genesis that writes a reserve among the anchors", regenesis(&t, auth), true);
    // An anchor of another library among them (its scripts would write under the same id), and a registry of that other
    // library read as one of this.
    let mut t = gs.tx.clone();
    t.outputs[bound[1]].script_public_key = object_spk(&other_lib, &TObj::Anchor);
    let mixed = regenesis(&t, auth);
    assert!(registry_check(&mixed, &other_lib).is_err(), "a bilateral registry libraries, read as the other's");
    no("a genesis that writes the bilateral anchors libraries", mixed, true);
    let mut t = gs.tx.clone();
    for i in &bound {
        t.outputs[*i].script_public_key = object_spk(&other_lib, &TObj::Anchor);
    }
    no("another library's registry", regenesis(&t, auth), true);
    // A key's output under the id.
    let mut t = gs.tx.clone();
    t.outputs[bound[0]].script_public_key = p2pk_spk(&xk(&w.w));
    no("a genesis that writes a key's output under the id", regenesis(&t, auth), true);
    // Anchors under an id that is not the id of these outputs: not the genesis, what came before is not shown.
    let mut t = gs.tx.clone();
    for i in &bound {
        t.outputs[*i].covenant = Some(CovenantBinding { authorizing_input: auth, covenant_id: Hash::from_bytes([0x5A; 32]) });
    }
    no("anchors under an id that is not theirs", t, false);
    // Two ids.
    let mut t = gs.tx.clone();
    t.outputs[bound[2]].covenant = Some(CovenantBinding { authorizing_input: auth, covenant_id: Hash::from_bytes([0x5A; 32]) });
    no("outputs under two ids", t, false);
    // What is not a genesis at all: a position opened through an anchor of the registry (it spends the anchor and writes
    // it again), and a transaction that writes nothing under an id.
    let f2 = vec![fund(xk(&w.w), 79)];
    let pb = position_open(&lib, &anchors[0], &w.script("KpfBackedOpen"), &pos.s, SEED, w.markets[0].committee_id, w.payer(&w.w, &f2)).unwrap();
    let ps = signed("a position opened through an anchor", &pb, &w.keys);
    assert!(registry_check(&ps.tx, &lib).is_err(), "an opening through an anchor read as a registry's genesis");
    let mut t = gs.tx.clone();
    for x in t.outputs.iter_mut() {
        x.covenant = None;
    }
    assert!(registry_check(&t, &lib).is_err(), "a transaction that writes nothing under an id");
    println!("T27 A9 registry_check: {refused} transactions that are not a registry's genesis of this library refused (6 of them true genesis transactions to the covenant rules)");
}

// ================================================================================================================
// A9. `sign_apart`: the transactions of the position family that two users sign

/// The position with its two keys replaced (the twin of `sign_apart`), and its reserve's id as the twin's reserve gives it.
fn swap_position(x: &Position, f: Swap, sid: Option<[u8; 32]>) -> Position {
    Position { a_key: f(x.a_key), b_key: f(x.b_key), reserve: sid.or(x.reserve), ..x.clone() }
}

struct Apart<'a> {
    what: &'static str,
    mk: Box<dyn Fn(Swap) -> kpf_protocol::Result<OBuilt> + 'a>,
    /// The key of the first machine, the key it waits for, and the keys of the machines after it.
    first: Keypair,
    second: Keypair,
    rest: Vec<Keypair>,
}

/// The three transactions of the position family that two users sign, as `sign_apart` is given them: a hand-over
/// (`KpfBackedHandOver`: the user and the taker sign; the taker pays), a position's opening (`KpfBackedOpen`: the user and the
/// reserve's holder sign; the user pays), an entry stated (`KpfBackedOpenLeg`: the user and the reserve's holder sign; an executor
/// pays). A = kp(81), B = kp(82), the third user L = kp(83), the executor = kp(84).
fn apart_cases<'a>(w: &'a World, anchor: &'a Anchor) -> Vec<Apart<'a>> {
    let (a, b, ex) = (kp(81), kp(82), kp(84));
    let lib = w.lib;
    let committee = w.markets[0].committee_id;
    let base = seeded_by(w, xk(&b));
    let pos = cov_by(w, &base, xk(&a), xk(&b), &[], 20 * KAS1);
    let (fa, fb, fe) = (vec![fund(xk(&a), 0xA1)], vec![fund(xk(&b), 0xB1)], vec![fund(xk(&ex), 0xE1)]);
    let (s_pass, s_open, s_enter) = (w.script("KpfBackedHandOver"), w.script("KpfBackedOpen"), w.script("KpfBackedOpenLeg"));
    let leg = fleg_raw(w, 0, 10, LONG, P10);
    // The reserve and the position as the twin has them (the reserve's id follows its owner).
    let reserve_of = {
        let base = base.clone();
        move |f: Swap| -> OLive<Reserve> { OLive { s: Reserve { owner: f(base.s.owner), ..base.s }.seeded(&SEED, &committee), ..base.clone() } }
    };
    let position_of = {
        let (pos, reserve_of) = (pos.clone(), reserve_of.clone());
        move |f: Swap| -> OLive<Position> { OLive { s: swap_position(&pos.s, f, Some(reserve_of(f).s.sid)), ..pos.clone() } }
    };
    let pass = {
        let (position_of, fb) = (position_of.clone(), fb.clone());
        Apart {
            what: "a hand-over, the taker paying",
            // (The position says a time before which nothing is done on it at will, 6,400: the coin that shows it is an argument the
            // script holds to that time. With the time nothing, any input shows it, and a changed argument is no refusal.)
            mk: Box::new(move |f: Swap| {
                let x = position_of(f);
                position_hand_over(&lib, &OLive { s: Position { cooldown: 6_400, ..x.s.clone() }, ..x }, &s_pass, f(xk(&b)), 3 * KAS1, Payer { funds: &swap_funds(&fb, f), change_to: f(xk(&b)), rate: MIN_FEE_RATE }).map(|r| r.0)
            }),
            first: b,
            second: a,
            rest: vec![a],
        }
    };
    let open = {
        let (position_of, fa, anchor) = (position_of.clone(), fa.clone(), anchor.clone());
        Apart {
            what: "a position opened, its user paying",
            mk: Box::new(move |f: Swap| {
                let x = position_of(f);
                position_open(&lib, &anchor, &s_open, &x.s, SEED, committee, Payer { funds: &swap_funds(&fa, f), change_to: f(xk(&a)), rate: MIN_FEE_RATE })
            }),
            first: a,
            second: b,
            rest: vec![b],
        }
    };
    let enter = {
        let (position_of, reserve_of, fe) = (position_of.clone(), reserve_of.clone(), fe.clone());
        Apart {
            what: "an entry stated, an executor paying",
            mk: Box::new(move |f: Swap| open_leg_state(&lib, &position_of(f), &reserve_of(f), &s_enter, SEED, leg, 5 * KAS1, &[], T0, Payer { funds: &swap_funds(&fe, f), change_to: f(xk(&ex)), rate: MIN_FEE_RATE }).map(|r| r.0)),
            first: a,
            second: b,
            rest: vec![b, ex],
        }
    };
    vec![pass, open, enter]
}

/// A registry's anchor for `apart_cases`, from a genesis nobody else spends.
fn an_anchor(w: &World) -> Anchor {
    let f = vec![fund(xk(&w.w), 0x77)];
    let (g, _) = registry_genesis(&w.lib, 2, KAS1 as u64, w.payer(&w.w, &f)).unwrap();
    let gs = signed("a registry's genesis", &g, &w.keys);
    registry_anchors(&gs.tx, &w.lib, 6_000).remove(0)
}

fn chunks(s: &[u8]) -> Vec<std::ops::Range<usize>> {
    let (mut v, mut i) = (vec![], 0);
    while i < s.len() {
        let n = match s[i] {
            op @ 0x01..=0x4b => 1 + op as usize,
            0x4c => 2 + s[i + 1] as usize,
            0x4d => 3 + u16::from_le_bytes([s[i + 1], s[i + 2]]) as usize,
            0x4e => 5 + u32::from_le_bytes([s[i + 1], s[i + 2], s[i + 3], s[i + 4]]) as usize,
            _ => 1,
        };
        v.push(i..i + n);
        i += n;
    }
    v
}

/// A9, `t1b_r14_a_signature_made_apart_serves_its_transaction_and_its_place_only` over the position family. A signature
/// made by `sign_more` is the co-signer's signature of this transaction's input: wherever the file says to write it, it
/// serves nothing else.
///  - the place moved (the start of the signature script, a byte before or after, the script's own bytes at the end): the
///    co-signer signs, and the transaction is refused by the engine; a place beyond the script is not signed;
///  - the co-signer's signature asked for the OBJECT's input (which checks none): the transaction is refused;
///  - after every signature is in, any argument of the script changed (every push before the script itself, a bit
///    flipped): refused. The outputs are signed, and each entry holds its arguments to them;
///  - `finished()` is not a verdict (it returns a transaction whose script fails): `node verify` is, and the tool's last
///    signer runs it before it sends.
/// And the twin of `sign_apart` (c): no key of the twin is in what leaves the machine.
#[test]
fn t27_a9_a_signature_made_apart_serves_its_transaction_and_its_place_only_over_a_position() {
    let w = world();
    let anchor = an_anchor(&w);
    let (a, b, l, ex) = (kp(81), kp(82), kp(83), kp(84));
    let (mut moved, mut args, mut beyond, mut n) = (0, 0, 0, 0);
    for c in apart_cases(&w, &anchor) {
        let what = c.what;
        let (part, size) = sign_apart(c.mk.as_ref(), &only_keys(&[&c.first])).unwrap_or_else(|e| panic!("{what}: {e}"));
        let rest = only_keys(&c.rest.iter().collect::<Vec<_>>());
        let done = part.sign_more(&rest).unwrap().finished().unwrap();
        assert!(verify(&done.tx, &done.entries).is_ok(), "{what}: signed on two machines: {:?}", verify(&done.tx, &done.entries).errors());
        assert_eq!(size, done.mass.size, "{what}: the size the twin measured is the whole transaction's");
        let whole = (c.mk)(&|k| k).unwrap().sign(&only_keys(&[&a, &b, &ex])).unwrap_or_else(|e| panic!("{what}: {e}"));
        assert_eq!(done.tx, whole.tx, "{what}: the transaction of one machine, to the byte");
        let (si, at, key) = *part.open_sigs.iter().find(|(_, _, k)| *k == xk(&c.second)).expect("the co-signer's signature is waited for");
        let len = part.tx.inputs[si].signature_script.len();
        // The place moved.
        for off in [0usize, at - 1, at + 1, len - 65] {
            let mut p = part.clone();
            for s in p.open_sigs.iter_mut().filter(|(_, _, k)| *k == key) {
                s.1 = off;
            }
            let t = p.sign_more(&rest).unwrap().finished().unwrap();
            assert!(!verify(&t.tx, &t.entries).is_ok(), "{what}: the co-signer's signature written at {off} instead of {at}");
            moved += 1;
        }
        let mut p = part.clone();
        p.open_sigs.iter_mut().for_each(|s| s.1 = len - 64);
        assert!(p.sign_more(&rest).is_err(), "{what}: a place that ends beyond the signature script");
        beyond += 1;
        // The co-signer's signature asked for the object's input as well.
        let mut p = part.clone();
        p.open_sigs.push((0, 0, key));
        let t = p.sign_more(&rest).unwrap().finished().unwrap();
        assert!(!verify(&t.tx, &t.entries).is_ok(), "{what}: the co-signer's signature written into the object's own signature script");
        // Arguments changed after the signatures: every push before the script itself.
        let ss = done.tx.inputs[si].signature_script.clone();
        let ch = chunks(&ss);
        for j in 0..ch.len() - 1 {
            let mut t = done.clone();
            let mut d = ss[ch[j].clone()].to_vec();
            if d.len() <= 1 {
                // An empty push or a one-byte number: another one-byte number.
                d = if d == vec![0x51] { vec![0x52] } else { vec![0x51] };
            } else {
                let m = d.len();
                d[m - 1] ^= 1;
            }
            t.tx.inputs[si].signature_script = [&ss[..ch[j].start], &d[..], &ss[ch[j].end..]].concat();
            assert!(!verify(&t.tx, &t.entries).is_ok(), "{what}: argument {j} of the script changed after the signatures");
            args += 1;
        }
        // `finished` is not a verdict: a signature of the co-signer's spoiled, and it still returns a transaction.
        let mut spoiled = part.sign_more(&rest).unwrap();
        spoiled.tx.inputs[si].signature_script[at + 3] ^= 1;
        let t = spoiled.finished().expect("finished returns it");
        assert!(!verify(&t.tx, &t.entries).is_ok(), "{what}: and verify refuses it");
        // The twin: no twin key is in the file (the transaction, its entries).
        let bytes = serde_json::to_vec(&part).unwrap();
        for k in [&a, &b, &l, &ex] {
            let secret = blake2b(&[&b"kpf twin key"[..], &xk(k)[..]].concat());
            let twin = KeySet::new().add_secret(&secret).expect("a hash is a secret key");
            let spk = p2pk_spk(&twin);
            assert!(!part.entries.iter().any(|e| e.script_public_key == spk) && !part.tx.outputs.iter().any(|o| o.script_public_key == spk), "{what}: a twin key in the file");
            assert!(!part.tx.inputs.iter().any(|i| i.signature_script.windows(32).any(|x| x == twin)), "{what}: a twin key in a signature script");
        }
        n += 1;
    }
    println!("T27 A9: {n} transactions signed apart; the co-signer's signature written at {moved} other places, or into the object's input: refused by the engine each time; {beyond} places beyond the script not signed; {args} arguments changed after signing refused; finished() returns what verify refuses; no twin key leaves the machine");
    assert_eq!(n, 3);
}

/// A9, `t1b_r14_an_output_is_of_a_registry_only_if_the_transaction_gives_it_that_id` over the position family. An
/// object's output under an id the transaction does not give it is no object of that id to `OPartial::bound`, which is
/// what the co-signer's tool reads an output's registry from: the id of another registry, an id no input carries, an
/// authorizing input that is a plain coin the file puts under the id.
#[test]
fn t27_a9_an_output_is_of_a_registry_only_if_the_transaction_gives_it_that_id_over_a_position() {
    let w = world();
    let anchor = an_anchor(&w);
    let (a, b, ex) = (kp(81), kp(82), kp(84));
    let mut tried = 0;
    for c in apart_cases(&w, &anchor) {
        let what = c.what;
        let (part, _) = sign_apart(c.mk.as_ref(), &only_keys(&[&c.first])).unwrap();
        // The registry is the id of the object the transaction writes first.
        let registry = part.tx.outputs.iter().find_map(|o| o.covenant.map(|c| c.covenant_id)).expect("an output under an id");
        let under: Vec<usize> = (0..part.tx.outputs.len()).filter(|i| part.tx.outputs[*i].covenant.map(|c| c.covenant_id) == Some(registry)).collect();
        assert!(!under.is_empty());
        for i in &under {
            assert_eq!(part.bound(*i), Some(registry), "{what}: output {i} is of the registry");
            let other = Hash::from_bytes([0x5A; 32]);
            let mut p = part.clone();
            p.tx.outputs[*i].covenant = Some(CovenantBinding { authorizing_input: 0, covenant_id: other });
            assert_eq!(p.bound(*i), None, "{what}: an id no input carries");
            // The authorizing input a plain coin: of the first machine's, and the co-signer's open one, the file putting
            // each under the registry's id.
            for ci in (0..part.entries.len()).filter(|c| part.entries[*c].covenant_id.is_none()) {
                let mut p = part.clone();
                p.tx.outputs[*i].covenant = Some(CovenantBinding { authorizing_input: ci as u16, covenant_id: registry });
                assert_eq!(p.bound(*i), None, "{what}: authorized by the plain coin at input {ci}");
                if part.open.iter().any(|(j, _)| *j == ci) {
                    p.entries[ci].covenant_id = Some(registry);
                    assert_eq!(p.bound(*i), None, "{what}: authorized by the open coin at input {ci}, which the file puts under the id");
                }
                tried += 1;
            }
            tried += 1;
        }
    }
    println!("T27 A9 bound: {tried} outputs under an id the transaction does not give: no object of the registry");
    assert!(tried > 8);
}

/// A9, `t1b_fixed_f19_a_coin_is_not_signed_as_a_signature_a_script_waits_for` over the position family, on the entry an
/// executor pays for (the one transaction of the three with a coin left to another key). `sign_more` takes an `open_sigs`
/// entry only for an input that is not a plain coin. A file that lists the executor's own coin among the signatures a
/// script waits for (a push of 65 bytes as its signature script, the place 1) is refused and nothing is signed. Listed as
/// left to its key (`open`), the coin is signed as before, and an input left to a key that is not its coin's is refused.
/// (The original's second half, the first machine's coin listed as waited for, needs a transaction that has a coin of
/// each of the two machines; none of the three has.)
#[test]
fn t27_a9_a_coin_is_not_signed_as_a_signature_a_script_waits_for_over_a_position() {
    let w = world();
    let anchor = an_anchor(&w);
    let (a, b, ex) = (kp(81), kp(82), kp(84));
    let cases = apart_cases(&w, &anchor);
    let c = &cases[2];
    let (part, _) = sign_apart(c.mk.as_ref(), &only_keys(&[&c.first])).unwrap();
    assert_eq!(part.open.len(), 1, "{}: the executor's coin is left to it", c.what);
    let (ci, key) = part.open[0];
    assert_eq!(key, xk(&ex));
    let mut p = part.clone();
    p.open.clear();
    p.tx.inputs[ci].signature_script = [vec![65u8], vec![0xEE; 65]].concat();
    p.open_sigs.push((ci, 1, key));
    let r = p.sign_more(&only_keys(&[&b, &ex]));
    assert!(r.as_ref().err().is_some_and(|e| e.to_string().contains("is a plain coin, which the file lists among the signatures a script waits for")), "{:?}", r.map(|x| x.open_sigs));
    // As the file should list it, the coin is signed, and the transaction is whole.
    let honest = part.sign_more(&only_keys(&[&b, &ex])).unwrap().finished().unwrap();
    assert!(verify(&honest.tx, &honest.entries).is_ok());
    let mut q = part.clone();
    q.open[0].1 = xk(&a);
    assert!(q.sign_more(&only_keys(&[&a, &b])).is_err(), "an input left to a key that is not its coin's");
}

// ================================================================================================================
// Z4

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

/// Z4 (review T21), the way out run at the engine. The rule of `KpfBackedExpireLeg.expire` counts "a lateness old" from where
/// the position's output landed (`OpTxInputDaaScore` of the position). A position that holds two calls that gained, of a
/// reserve that does not hold the gain and is not called, and whose output landed before the day, is refused for good
/// however long it waits (the model, the builder, and the engine given the answer of a later landing). An addition
/// (`KpfBackedDeposit`, built by `position_deposit`) writes the position's output again: it lands at the time the addition lands, and
/// from there the rule counts. Landed a max delay after the day the first leg leaves, and the last writes the note;
/// landed a block before that, the position still waits. Each step at the engine.
#[test]
fn t27_z4_an_addition_lands_the_position_again_and_two_legs_that_gained_then_leave() {
    let w = world();
    let base = seeded(&w);
    let (p11, p13) = (P10 / 10 * 11, P10 / 10 * 13);
    let (s5, b5, legs) = spread(&w, &base, &[(3, p11), (3, p13)], 10 * KAS1, 0);
    let reserve = live(&base, s5);
    let pos = cov(&w, &reserve, &legs, 26 * KAS1);
    let late = pos.s.t.late_daa;
    assert!(late > 0 && pos.daa < DAY as u64, "the position landed before the day");
    let day_leg = w.script("KpfBackedExpireLeg");
    let ff = [fund(xk(&w.f), 36)];
    // As it stands: refused by the model and by the builder, whatever time it is tried at.
    for k in [0, 1] {
        assert!(s5.day_end(&b5, &pos.s, k, 26 * KAS1, pos.daa as i64).is_err(), "the model: the leg {k} waits");
        assert!(expire_leg(&w.lib, &reserve, &b5, &pos, k, &day_leg, w.payer(&w.f, &ff)).is_err(), "the builder: the leg {k} waits");
    }
    // At the engine: the answer the model gives for a position landed a max delay after the day, written into the
    // transaction of a position that landed before it, is refused; the same for a position that landed within a max delay
    // of the day; and taken by the position that landed a max delay after.
    let (n0, bk0, a0, d0, c0) = s5.day_end(&b5, &pos.s, 0, 26 * KAS1, DAY + late).expect("the model, landed a max delay after the day");
    let at = |daa: i64| OLive { daa: daa as u64, ..pos.clone() };
    for landed in [pos.daa as i64, DAY - 1, DAY, DAY + late - 1] {
        let t = expire_leg_as(&w.lib, &reserve, &b5, &at(landed), 0, n0, &a0, d0, c0.clone(), &day_leg, w.payer(&w.f, &ff)).unwrap();
        assert!(!accepted(&t, &w.keys), "Z4: the engine takes the first leg of a position that landed at {landed}");
    }
    let t = expire_leg_as(&w.lib, &reserve, &b5, &at(DAY + late), 0, n0, &a0, d0, c0.clone(), &day_leg, w.payer(&w.f, &ff)).unwrap();
    signed("the first leg leaves a position that landed a max delay after the day", &t, &w.keys);
    // The way out: an addition. It is built from the position as it stands (landed before the day), at the engine; its
    // output is the position again, with the coins added, at the time the addition lands.
    let fw = [fund(xk(&w.w), 37)];
    let delta = 2 * KAS1;
    let (ab, added) = position_deposit(&w.lib, &pos, &w.script("KpfBackedDeposit"), SIDE_A, delta, w.payer(&w.w, &fw)).expect("an addition to the position");
    let asg = signed("an addition to the position", &ab, &w.keys);
    assert_eq!((added.a_margin, added.legs.clone()), (28 * KAS1, legs.clone()), "the same position, the coins added");
    let k = out_at(&asg, &hash_spk(&w.lib, &added.hash()));
    assert_eq!(asg.tx.outputs[k].value, (28 * KAS1) as u64);
    // Landed again within a max delay of the day, or before it: the position still waits. A max delay after: it leaves.
    for landed in [DAY - 1, DAY, DAY + late - 1] {
        let again = nth(&asg, k, added.clone(), landed as u64);
        for leg in [0, 1] {
            assert!(s5.day_end(&b5, &again.s, leg, again.value as i64, landed).is_err(), "landed again at {landed} the leg {leg} still waits");
            assert!(expire_leg(&w.lib, &reserve, &b5, &again, leg, &day_leg, w.payer(&w.f, &ff)).is_err(), "the builder: landed again at {landed} the leg {leg} still waits");
        }
    }
    let at_day = (DAY + late) as u64;
    let again = nth(&asg, k, added.clone(), at_day);
    // Each of the two orders, at the engine: what is left is what the plain position (26 KAS) is left with, and the 2 KAS.
    let plain_ends = |order: &[usize]| {
        let (mut s, mut b, mut a, mut noted, mut landed) = (s5, b5.clone(), pos.s.clone(), 0i64, DAY + late);
        for i in order {
            let j = a.legs.iter().position(|l| *l == legs[*i]).expect("the leg");
            let (s2, b2, a2, _, c) = s.day_end(&b, &a, j, a.a_margin, landed).expect("the plain position leaves");
            noted += c.map(|c| c.amount1).unwrap_or(0);
            (s, b, a, landed) = (s2, b2, a2, landed + 10);
        }
        (a.a_margin, a.b_margin, noted, s.held - s5.held, s.owed - s5.owed)
    };
    for order in [[0usize, 1], [1, 0]] {
        let (mut s, mut b, mut cur, mut noted, mut daa) = (reserve.clone(), b5.clone(), again.clone(), 0i64, at_day);
        for (n, i) in order.iter().enumerate() {
            let j = cur.s.legs.iter().position(|l| *l == legs[*i]).expect("the leg is in the position");
            let (t, s2, b2, a2, d, c) = expire_leg(&w.lib, &s, &b, &cur, j, &day_leg, w.payer(&w.f, &ff)).unwrap_or_else(|e| panic!("the order {order:?}, leg {i}: {e}"));
            let sg = signed(&format!("an ended leg leaves, the order {order:?}, leg {i}"), &t, &w.keys);
            noted += c.map(|c| c.amount1).unwrap_or(0);
            let out = out_at(&sg, &hash_spk(&w.lib, &a2.hash()));
            cur = nth(&sg, out, a2, daa + 10);
            s = live(&base, s2);
            b = b2;
            daa += 10;
        }
        assert!(cur.s.legs.is_empty(), "both legs left");
        let plain = plain_ends(&order);
        assert_eq!((cur.s.a_margin, cur.s.b_margin, noted, s.s.held - s5.held, s.s.owed - s5.owed), (plain.0 + delta, plain.1, plain.2, plain.3, plain.4), "the order {order:?}: what the plain position is left with, and the addition");
    }
    println!("T27 Z4: an addition lands the position again; two legs that gained leave, in both orders, at the engine; landed a block before a max delay after the day they still wait");
}

// ================================================================================================================
// L6: kinds 9 and 10

/// L6, kind 9 (docs 15.21, "the kinds beside 8 and 13 shown unchanged one by one"; review T23 left it to a test of its
/// own): a step stated by a keeper on a position below its maintenance. At the engine: the bond is the rule's
/// (`c_bond_for`, no 5 KAS in it for a note: `note_back` says none), the script takes no other (the rule's and the 5 KAS
/// more is refused; a sompi less is refused); settled by a key that is nobody's party, the keeper has its whole bond and
/// the fee, in plain outputs, and the note of the leg that left holds what a note holds without the 5 KAS (a leaving of
/// the user's holds 5.2 KAS: kind 8); out of its time, the keeper has nothing and whoever ends it half of the bond.
#[test]
fn t27_l6_kind_9_a_liquidation_stated_by_a_keeper_holds_no_5_kas_for_a_note() {
    let w = world();
    let base = seeded(&w);
    // A long of 10 units at 10 (worth 100 KAS) with 3 KAS: below its maintenance at that price.
    let leg = leg_entered(&fleg_raw(&w, 0, 10, LONG, P10), 0);
    let pos = cov(&w, &base, &[leg], 3 * KAS1);
    // (Step 1, the founder's decision 5: a step is stated by the position's user or its reserve's holder, not by a keeper
    // of no key of the position. The owner states it here; the bond is what this test is of.)
    let keeper = &w.c;
    let fk = [fund(xk(keeper), 43)];
    let a = vec![P10];
    let (b, st, said, o) = backed_state(&w.lib, &pos, &w.script("KpfStmtState"), KIND_C_LIQUIDATE, 0, 1, &a, T0, xk(keeper), w.payer(keeper, &fk)).expect("a step is stated on a position below its maintenance");
    assert_eq!(st.kind, KIND_C_LIQUIDATE);
    assert_eq!(st.bond, pos.s.c_bond_for(KIND_C_LIQUIDATE, 0), "the bond is the rule's");
    assert_eq!(st.bond, pos.s.c_bond(), "the floor of a position's bonds, and nothing more");
    assert_eq!(note_back(KIND_C_LIQUIDATE, st.bond), 0, "no part of it is a note's");
    // A leaving of the same position (kind 8) has the 5 KAS in its bond: the difference this test is of.
    assert_eq!(pos.s.c_bond_for(KIND_C_LEG_CLOSE, 0) - st.bond, NOTE_BACK);
    let sg = signed("a step stated", &b, &w.keys);
    assert_eq!(sg.tx.outputs[0].value, pos.value + st.bond as u64, "the object holds the bond");
    // The script takes no other bond.
    let raw = |s: &Statement| state_raw(&w.lib, &pos, &pos.s.fixed_hash(), &pos.s.moving(), s, &said.said(), pos.s.form(), &w.script("KpfStmtState"), w.payer(keeper, &fk));
    assert!(raw(&st).is_ok_and(|b| accepted(&b, &w.keys)), "control");
    assert!(raw(&Statement { bond: st.bond + NOTE_BACK, ..st }).map_or(true, |b| !accepted(&b, &w.keys)), "the rule's bond and 5 KAS more");
    assert!(raw(&Statement { bond: st.bond - 1, ..st }).map_or(true, |b| !accepted(&b, &w.keys)), "a sompi less");
    // Settled by another key (the user's: the owner states it here): the keeper is paid its whole bond and the
    // step's fee, and the note holds no 5 KAS.
    let live_st = nth(&sg, 0, st, 6_510);
    let fc = [fund(xk(&w.w), 44)];
    let sb = stated_apply(&w.lib, &live_st, &w.script("KpfStmtApply"), w.payer(&w.w, &fc)).expect("the settlement is built");
    let ssg = signed("a step applied", &sb, &w.keys);
    assert_eq!(paid_to(&ssg, &xk(keeper)), (st.bond + o.fee) as u64, "the keeper has its whole bond and the fee back, to the sompi");
    assert!(!ssg.tx.outputs.iter().any(|x| x.script_public_key == p2pk_spk(&xk(keeper)) && x.value == (st.bond - NOTE_BACK) as u64), "no part of the bond is held back for a note");
    let note = o.note.clone().expect("a step writes the note of the leg that left");
    let nk = out_at(&ssg, &hash_spk(&w.lib, &note.hash()));
    assert_eq!((ssg.tx.outputs[nk].value as i64, note.value()), (NOTE_MIN + (-note.asked).max(0), NOTE_MIN + (-note.asked).max(0)), "the note holds what a note holds, with nothing of the bond (a leaving's holds 5 KAS more)");
    // Out of its time: stated ahead, ended as late. The keeper has nothing back and whoever ends it half of the bond.
    let (st7, s7, _) = pos.s.c_state(KIND_C_LIQUIDATE, 0, 1, &a, 7_500, pos.value as i64, xk(keeper)).expect("a step of a time ahead");
    let b7 = position_state(&w.lib, &pos, &w.script("KpfStmtState"), &st7, &s7.said(), w.payer(keeper, &fk)).unwrap();
    let sg7 = signed("a step stated of a time ahead", &b7, &w.keys);
    let late = nth(&sg7, 0, st7, 6_510);
    let lb = stated_void(&w.lib, &late, &w.script("KpfStmtVoid"), xk(&w.w), w.payer(&w.w, &fc)).unwrap();
    let lsg = signed("a step ended as late", &lb, &w.keys);
    assert!(lsg.tx.outputs.iter().any(|x| x.script_public_key == p2pk_spk(&xk(&w.w)) && x.value == (st7.bond / 2) as u64), "whoever ends it is paid half of the bond");
    assert!(!lsg.tx.outputs.iter().any(|x| x.script_public_key == p2pk_spk(&xk(keeper)) && x.value >= st7.bond as u64 / 2), "the keeper has nothing back");
    assert_eq!(lsg.tx.outputs[0].value, pos.value, "the position again");
    println!("T27 L6 kind 9: a step's bond is {} sompi (a leaving's of the same position {}); applied, the keeper is paid {} (bond and fee {}); the note holds {}", st.bond, pos.s.c_bond_for(KIND_C_LEG_CLOSE, 0), paid_to(&ssg, &xk(keeper)), st.bond + o.fee, ssg.tx.outputs[nk].value);
}

/// L6, kind 10 (docs 15.21, as kind 9 above): an entry, stated by `KpfBackedOpenLeg` with the reserve. At the engine: the bond is
/// the marked position's floor (`c_bond`), with no 5 KAS in it (`note_back` says none), and the script takes no other
/// (the rule's and the 5 KAS more is refused; a sompi less is refused); settled by a key that is nobody's party, the
/// position written by the entry is the entry's and its statement's bond is paid out whole (no 5 KAS is held back: the
/// payment to its stater, or the position's coins, is the bond in full); an entry whose bond is 5 KAS more is no entry.
#[test]
fn t27_l6_kind_10_an_entry_holds_no_5_kas_for_a_note() {
    let w = world();
    let base = seeded(&w);
    let pos = cov(&w, &base, &[], 20 * KAS1);
    let leg = fleg_raw(&w, 0, 10, LONG, P10);
    let fe = [fund(xk(&w.w), 31)];
    let committee = w.markets[0].committee_id;
    let (b, st, said, marked, after, next) = open_leg_state(&w.lib, &pos, &base, &w.script("KpfBackedOpenLeg"), SEED, leg, 5 * KAS1, &[], T0, w.payer(&w.w, &fe)).expect("an entry is stated");
    assert_eq!(st.kind, KIND_C_ENTER);
    assert_eq!(st.bond, marked.0.c_bond(), "the bond is the marked position's floor");
    assert!(st.bond < marked.0.c_bond() + NOTE_BACK && marked.0.c_bond_for(KIND_C_ENTER, 0) == st.bond, "no 5 KAS in it");
    assert_eq!(note_back(KIND_C_ENTER, st.bond), 0, "no part of it is a note's");
    assert_eq!(marked.0.c_bond_for(KIND_C_LEG_CLOSE, 0) - st.bond, NOTE_BACK, "a leaving of the same position has the 5 KAS in its bond");
    let sg = signed("an entry stated", &b, &w.keys);
    assert!(sg.tx.outputs[0].value as i64 >= pos.value as i64 + st.bond, "the object of the statement holds the position's coins and the bond: {} of {}", sg.tx.outputs[0].value, pos.value as i64 + st.bond);
    // The script takes no other bond (the same entry, stated with another).
    let with_bond = |bond: i64| open_leg_state_as(&w.lib, &pos, &base, &w.script("KpfBackedOpenLeg"), SEED, committee, &Statement { bond, ..st }, &said, &next, w.payer(&w.w, &fe));
    assert!(with_bond(st.bond).is_ok_and(|b| accepted(&b, &w.keys)), "control: the builder's own");
    assert!(with_bond(st.bond + NOTE_BACK).map_or(true, |b| !accepted(&b, &w.keys)), "the rule's bond and 5 KAS more");
    assert!(with_bond(st.bond - 1).map_or(true, |b| !accepted(&b, &w.keys)), "a sompi less");
    // Settled by a key that is nobody's: the bond comes out whole.
    let live_st = nth(&sg, 0, st, 6_510);
    let fc = [fund(xk(&w.c), 44)];
    let sb = stated_apply(&w.lib, &live_st, &w.script("KpfStmtApply"), w.payer(&w.c, &fc)).expect("the settlement is built");
    let ssg = signed("an entry applied", &sb, &w.keys);
    let stater_key = st.stater_key;
    let to_claimer = paid_to(&ssg, &stater_key);
    // (What the position holds above its coins and the coins added: the bond, where it is not paid out.)
    let in_position: i64 = ssg.tx.outputs.iter().find(|x| x.script_public_key == hash_spk(&w.lib, &after.hash())).map_or(0, |x| x.value as i64 - (pos.value as i64 + 5 * KAS1));
    assert_eq!(to_claimer as i64 + in_position, st.bond, "the bond comes out whole: {to_claimer} to the stater and {in_position} more in the position");
    assert!(!ssg.tx.outputs.iter().any(|x| x.script_public_key == p2pk_spk(&stater_key) && x.value == (st.bond - NOTE_BACK) as u64), "no part of the bond is held back for a note");
    println!("T27 L6 kind 10: an entry's bond is {} sompi (a leaving's of the same position {}); applied, {to_claimer} go to the stater and {in_position} stay in the position", st.bond, marked.0.c_bond_for(KIND_C_LEG_CLOSE, 0));
}
