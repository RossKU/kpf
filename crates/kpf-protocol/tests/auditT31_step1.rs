//! Review T31 of step 1 (docs/DESIGN-STEP1-HARDENING.md), at the engine: `KpfStmtState` (the least dispute period,
//! who states, a call's floor), `KpfStmtDisputePoint` (a lapse's half burned), `KpfResOpen` (the least period), against the
//! model, with a generator and seeds of this file's own. Every transaction is built, signed and run through
//! `verify::verify`. A test that documents a defect as it stands PASSES while it asserts the defective behaviour, and
//! a comment names the finding (T31-n).
#![cfg_attr(not(feature = "legacy"), allow(dead_code, unused_imports, unused_variables, unused_macros))]

use std::collections::BTreeMap;

use kaspa_consensus_core::subnets::SUBNETWORK_ID_NATIVE;
use kaspa_consensus_core::tx::{Transaction, TransactionId, TransactionInput, TransactionOutpoint, TransactionOutput, UtxoEntry};
use kaspa_consensus_core::Hash;
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::*;
use kpf_protocol::backed::{leg_entered, KIND_C_LEG_CLOSE, KIND_C_MARK, KIND_C_LIQUIDATE, KIND_C_WITHDRAW, KIND_C_TOK_SOLD};
use kpf_protocol::cross::{XLeg, XTerms, SIDE_A};
use kpf_protocol::oracle_build::{OBuilt, OLive, OSigned};
use kpf_protocol::reserve::{note_back, reserve_sid, Left, Reserve, ReserveRow, DRAW_BOND_MIN, KIND_CALL, NOTE_BACK, NOTE_MIN, RESERVE_CARRIER};
use kpf_protocol::state::LONG;
use kpf_protocol::thin::{may_state, Position, Out, Outs, Pointed, Statement, DISPUTE_MIN, GRID, KIND_RESERVE_WITHDRAW, ORACLE_FEE};
use kpf_protocol::thin_build::*;
use kpf_protocol::tx::{p2pk_spk, KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

const KAS1: i64 = 100_000_000;
const T0: i64 = 6_500;
const P10: i64 = 1_000_000_000;
const SEED: [u8; 32] = [0x31; 32];
/// The mark of a statement that stands again: `KpfStmtState` takes a max delay below it.
const LATE_AGAIN: i64 = 499_999_999_999;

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
    KeyUtxo { outpoint: op(n), amount: 1_000_000 * KAS1 as u64, daa: T0 as u64, key }
}
fn accepted(b: &OBuilt, keys: &KeySet) -> bool {
    match b.sign(keys) {
        Ok(sg) => kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok(),
        Err(_) => false,
    }
}
/// Signed and run; with `each`, a sompi less at each output but the change is refused.
fn signed_as(what: &str, b: &OBuilt, keys: &KeySet, each: bool) -> OSigned {
    let sg = b.sign(keys).unwrap_or_else(|e| panic!("{what}: {e}"));
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    assert!(v.is_ok(), "{what}: {:?}", v.errors());
    if each {
        for k in 0..b.tx.outputs.len() {
            if Some(k) == b.change || b.output_labels[k] == "filler" {
                continue;
            }
            let mut t = b.clone();
            t.tx.outputs[k].value -= 1;
            assert!(!accepted(&t, keys), "{what}: a sompi less at output {k} ({}) is accepted", b.output_labels[k]);
        }
    }
    sg
}
fn signed(what: &str, b: &OBuilt, keys: &KeySet) -> OSigned {
    signed_as(what, b, keys, true)
}
fn nth<T>(sg: &OSigned, i: usize, s: T, daa: u64) -> OLive<T> {
    let o = &sg.tx.outputs[i];
    OLive { s, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: i as u32 }, daa }
}
fn out_of(sg: &OSigned, spk: &kaspa_consensus_core::tx::ScriptPublicKey) -> (usize, u64) {
    let k = sg.tx.outputs.iter().position(|o| &o.script_public_key == spk).expect("the output");
    (k, sg.tx.outputs[k].value)
}
fn paid_to(sg: &OSigned, key: &[u8; 32]) -> i64 {
    sg.tx.outputs.iter().filter(|o| o.script_public_key == p2pk_spk(key)).map(|o| o.value as i64).sum()
}
fn kas(v: i64) -> f64 {
    v as f64 / KAS1 as f64
}

/// This file's generator (xorshift64*), seeded per test.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }
    fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + (self.next() % ((hi - lo + 1) as u64)) as i64
    }
    fn pick<T: Copy>(&mut self, v: &[T]) -> T {
        v[(self.next() % v.len() as u64) as usize]
    }
    fn bytes32(&mut self) -> [u8; 32] {
        let mut b = [0u8; 32];
        for c in b.chunks_mut(8) {
            c.copy_from_slice(&self.next().to_le_bytes());
        }
        b
    }
}

struct World {
    /// The reserve's holder.
    c: Keypair,
    /// A user.
    w: Keypair,
    /// A stranger, and the watch.
    f: Keypair,
    /// An attacker, and its second key.
    z: Keypair,
    z2: Keypair,
    /// A key a reserve's holder hands its reserve to.
    c2: Keypair,
    keys: KeySet,
    markets: Vec<CMarket>,
    lib: [u8; 32],
    scripts: Vec<LibScript>,
    anchor: Anchor,
}

impl World {
    fn script(&self, name: &str) -> LibScript {
        kpf_protocol::split::any(&self.scripts, name).unwrap_or_else(|| panic!("{name}"))
    }
    fn payer<'a>(&self, who: &Keypair, funds: &'a [KeyUtxo]) -> Payer<'a> {
        Payer { funds, change_to: xk(who), rate: MIN_FEE_RATE }
    }
    fn rid(&self) -> Hash {
        self.anchor.id.expect("the registry's id")
    }
    fn terms(&self) -> XTerms {
        let p = &self.markets[0].p;
        XTerms { term: p.term, mmr_bps: p.mmr_bps, g_bps: p.g_bps, liq_fee_bps: p.liq_fee_bps, keeper_fee_min: p.keeper_fee_min, carrier: p.carrier, idle_daa: p.idle_daa, grace_daa: p.grace_daa, late_daa: p.late_daa, quiet_daa: p.quiet_daa }
    }
    fn committee(&self) -> [u8; 32] {
        self.markets[0].committee_id
    }
    fn reserve_of(&self, seed: [u8; 32], n: u8, held: i64, period: i64) -> OLive<Reserve> {
        let s = Reserve { t: self.terms(), rows: [ReserveRow::EMPTY; 4].into(), owner: xk(&self.c), held, cooldown: 0, dispute_period: period, bond_bps: 1_000, sid: [0; 32], basis: 0, called: 0, owed: 0, claims: Default::default(), root: Reserve::root_opened(), dgross: 0 }.seeded(&seed, &self.committee());
        OLive { s, value: (s.held + RESERVE_CARRIER) as u64, id: Some(self.rid()), op: op(n), daa: 6_100 }
    }
    fn cov(&self, reserve: &OLive<Reserve>, user: &Keypair, legs: &[XLeg], coins: i64, n: u8) -> OLive<Position> {
        let s = Position { t: self.terms(), legs: legs.to_vec(), a_key: xk(user), b_key: xk(&self.c), a_margin: coins, b_margin: 0, cooldown: 0, dispute_period: reserve.s.dispute_period, bond_bps: 1_000, a_counter_margin: legs.len() as i64, b_counter_margin: 0, reserve: Some(reserve.s.sid) };
        OLive { s, value: coins as u64, id: reserve.id, op: op(n), daa: 6_100 }
    }
    fn leg(&self, i: usize, units: i64, entry: i64) -> XLeg {
        let m = &self.markets[i];
        let l = XLeg { market: m.id(), committee: m.committee_id, scale: m.p.scale, price_max: m.p.price_max, size: units * m.p.scale, dir: LONG, entry };
        leg_entered(&l, 0)
    }
    fn key_of(&self, x: &[u8; 32]) -> &Keypair {
        [&self.c, &self.w, &self.f, &self.z, &self.z2, &self.c2].into_iter().find(|k| xk(k) == *x).expect("a key of the world")
    }
    /// `KpfStmtState.state` of `st` on any object (nothing checked by the builder), paid by its stater.
    fn raw<T>(&self, obj: &OLive<T>, fixed: &[u8; 32], moving: &[u8], form: Vec<u8>, st: &Statement, said: &[u8]) -> OBuilt {
        let f = [fund(st.stater_key, 34)];
        state_raw(&self.lib, obj, fixed, moving, st, said, form, &self.script("KpfStmtState"), self.payer(self.key_of(&st.stater_key), &f)).unwrap()
    }
    fn pos_raw(&self, pos: &OLive<Position>, st: &Statement, said: &[u8]) -> OBuilt {
        let a = &pos.s;
        self.raw(pos, &a.fixed_hash(), &a.moving(), if st.kind >= 2 { a.form() } else { vec![] }, st, said)
    }
    fn reserve_raw(&self, reserve: &OLive<Reserve>, st: &Statement, said: &[u8]) -> OBuilt {
        let s = &reserve.s;
        self.raw(reserve, &s.fixed_hash(), &s.moving(), s.form(), st, said)
    }
    fn settled(&self, what: &str, live: &OLive<Statement>, who: &Keypair) -> OSigned {
        let f = [fund(xk(who), 35)];
        signed(what, &stated_apply(&self.lib, live, &self.script("KpfStmtApply"), self.payer(who, &f)).unwrap(), &self.keys)
    }
}

fn world() -> World {
    let (c, w, f, z, z2, c2) = (kp(2), kp(3), kp(9), kp(7), kp(11), kp(13));
    let mut keys = KeySet::new();
    for k in [&c, &w, &f, &z, &z2, &c2] {
        keys.add_keypair(*k);
    }
    let rid = Hash::from_bytes([0x53; 32]);
    let mut markets: Vec<CMarket> = (0..4u8).map(|i| CMarket::testnet(rid.as_bytes(), [0xd0 + i; 32])).collect();
    markets.sort_by_key(|m| kpf_protocol::ledger::Key::futures(m.id()).numbers());
    let funds = vec![fund(xk(&f), 200)];
    let (g, lib) = lib_genesis(1, 10 * KAS1 as u64, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).unwrap();
    let gs = g.sign(&keys).expect("genesis");
    let scripts = lib_scripts(&gs.tx, 6_000);
    let rf = vec![fund(xk(&z), 0x77)];
    let (rg, _) = registry_genesis(&lib, 2, KAS1 as u64, Payer { funds: &rf, change_to: xk(&z), rate: MIN_FEE_RATE }).unwrap();
    let rs = rg.sign(&keys).expect("a registry's genesis");
    assert!(kpf_protocol::verify::verify(&rs.tx, &rs.entries).is_ok());
    let anchor = registry_anchors(&rs.tx, &lib, 6_000).remove(0);
    World { c, w, f, z, z2, c2, keys, markets, lib, scripts, anchor }
}

/// The bytes a kind shows where `KpfStmtState` reads only their length (and, for kinds 2 to 4, four push bytes; for a
/// sale, its first number).
fn said_for(kind: i64, amount: i64, rows: usize) -> Vec<u8> {
    match kind {
        1 => vec![0u8; 32],
        2..=4 => {
            let mut s = vec![0u8; 116 + 112 * rows];
            s[24] = 0x20;
            s[57] = 0x20;
            s[90] = 0x08;
            s[99] = 0x08;
            s
        }
        5 | 11 => vec![0u8; 184 + 56 * rows.min(4)],
        _ => {
            let mut s = vec![0u8; 80 + 256 * rows];
            s[..8].copy_from_slice(&amount.to_le_bytes());
            s
        }
    }
}

// ================================================================ 7 (with 1 and 2): every kind, model against engine

/// The model of what `KpfStmtState` takes, as step 1 says it (`docs/DESIGN-STEP1-HARDENING.md` A.1 to A.3) with the
/// rules it kept: the period, who states (`thin::may_state`), the kinds of each form, a debt's kinds, the max delay,
/// and the bond the model's functions give (`c_bond_for`, `Reserve::bond`, `Reserve::call_bond`, `Position::bond`). And,
/// since T31's stop was settled, the members' grid: a time that is a multiple of `GRID` (the times of T0 + 37 below,
/// taken before, are refused).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Form {
    Backed,
    Reserve,
    Plain,
}

/// 6,000 statements on forged positions and reserves (4,000 before the grid was held: a third of them are of a time off
/// it, T0 + 37, now refused, so that as many are taken as were): periods around 600 and far from it, each key (the
/// user, the position's second key as the owner, the attacker or the user itself, a stranger), every kind 1 to 15,
/// bonds of the model and a sompi off it, calls on reserves around the floor of a hundredth and the cap, max delay at
/// its edges. The engine takes exactly the cases the model takes, at the model's bond to the sompi, and refuses the
/// bond a sompi off.
// (Of the 171-byte family, moved to contracts/legacy/ on 7 December 2026.)
#[cfg(feature = "legacy")]
#[test]
fn r7_every_kind_by_every_key_on_forged_objects_is_taken_where_the_model_takes_it() {
    let w = world();
    let mut g = Rng(0x7331_0001_5eed_c0de);
    let all = [&w.w, &w.c, &w.z, &w.f];
    let periods = [0i64, 1, 50, 599, 600, 600, 600, 601, 700, 1_200, 100_000];
    let mut tally: BTreeMap<(Form, i64), (usize, usize)> = BTreeMap::new();
    let (mut n, mut taken, mut off_refused, mut by_second) = (0usize, 0usize, 0usize, 0usize);
    let mut floor_won = 0usize;
    while n < 6_000 {
        n += 1;
        let form = match g.range(0, 99) {
            0..=59 => Form::Backed,
            60..=87 => Form::Reserve,
            _ => Form::Plain,
        };
        let period = if g.range(0, 3) == 0 { g.range(0, 1_300) } else { g.pick(&periods) };
        let late = match g.range(0, 39) {
            0 => 0,
            1 => LATE_AGAIN - 1,
            2 => LATE_AGAIN,
            3 => -1,
            _ => g.pick(&[100, 50, 1_000]),
        };
        let fee = match g.range(0, 9) {
            0 => 0,
            1 => -KAS1,
            2 => i64::MAX / 100 + 1,
            _ => g.pick(&[w.terms().keeper_fee_min, KAS1 / 100, KAS1]),
        };
        let t = XTerms { late_daa: late, keeper_fee_min: fee, ..w.terms() };
        let bps = if g.range(0, 2) == 0 { g.range(0, 10_000) } else { g.pick(&[0, 1, 500, 1_000, 10_000]) };
        let stater_key = g.pick(&all);
        let t0 = g.pick(&[T0, T0 + 37, 0]);
        let late_ok = (0..LATE_AGAIN).contains(&late);
        let (ok, bond, b) = match form {
            Form::Backed | Form::Plain => {
                let first = &w.w;
                let second = g.pick(&[&w.c, &w.z, &w.w]);
                let a_margin = if g.range(0, 2) == 0 { g.range(0, 20_000 * KAS1) } else { g.pick(&[0, 1, NOTE_MIN, 5 * KAS1, 2_000 * KAS1]) };
                let b_margin = if g.range(0, 4) == 0 { g.range(-10 * KAS1, 10 * KAS1) } else { 0 };
                let pos = Position { t, legs: vec![], a_key: xk(first), b_key: xk(second), a_margin, b_margin, cooldown: 0, dispute_period: period, bond_bps: bps, a_counter_margin: 0, b_counter_margin: 0, reserve: if form == Form::Backed { Some([0x77; 32]) } else { None } };
                let value = a_margin.max(NOTE_MIN) + g.range(0, KAS1);
                let live = OLive { s: pos.clone(), value: value as u64, id: Some(w.rid()), op: op(81), daa: 6_100 };
                let kind = if form == Form::Backed { g.pick(&[7, 8, 9, 12, 13, 14, 15, 9, 15, 7, 1, 2, 5, 6, 10, 11]) } else { g.pick(&[1, 2, 3, 4, 7, 9]) };
                let amount = if kind == KIND_C_TOK_SOLD { g.range(-KAS1, 1_000_000 * KAS1) } else { g.range(0, 100 * KAS1) };
                let said = said_for(kind, amount, g.range(0, 1) as usize);
                if kind == KIND_C_TOK_SOLD {
                    assert_eq!(kpf_protocol::state::int8(&said[..8]), amount);
                }
                let bond = if form == Form::Backed && kind >= 7 { pos.c_bond_for(kind, if kind == KIND_C_TOK_SOLD { amount } else { 0 }) } else { pos.bond() };
                let kinds_ok = match form {
                    Form::Backed => [7, 8, 9, 12, 13, 14, 15].contains(&kind) && (b_margin == 0 || kind == KIND_C_LIQUIDATE || kind == KIND_C_TOK_SOLD),
                    _ => (1..=4).contains(&kind),
                };
                let ok = period >= DISPUTE_MIN && late_ok && kinds_ok && may_state(kind, &pos.a_key, &pos.b_key, &xk(stater_key)) && bond > 0 && t0 % GRID == 0;
                if ok && kind >= 9 && xk(stater_key) != xk(first) {
                    by_second += 1;
                }
                let st = Statement { position: pos.hash(), dispute_period: period, max_delay: late, kind, t0, arg: blake2b(&said), outs: Outs::of(&[Out { key: false, to: pos.hash(), value }]).unwrap(), bond, stater_key: xk(stater_key), held: value };
                let st = Statement { bond: bond.max(1), ..st };
                let b = w.pos_raw(&live, &st, &said);
                let off = Statement { bond: if bond > 1 { bond + g.pick(&[1, -1]) } else { 2 }, ..st };
                let boff = w.pos_raw(&live, &off, &said);
                let e = tally.get(&(form, kind)).copied().unwrap_or_default();
                tally.insert((form, kind), (e.0 + ok as usize, e.1 + !ok as usize));
                (ok, bond, (b, boff, value))
            }
            Form::Reserve => {
                let held = if g.range(0, 2) == 0 { g.range(0, 30_000 * KAS1) } else { g.pick(&[0, 100 * KAS1, 999 * KAS1, 1_000 * KAS1, 1_001 * KAS1, 5_000 * KAS1, 20_000 * KAS1]) };
                let owed = if g.range(0, 4) == 0 { g.range(-10 * KAS1, 10 * KAS1) } else { 0 };
                let s = Reserve { t, rows: [ReserveRow::EMPTY; 4].into(), owner: xk(&w.c), held, cooldown: 0, dispute_period: period, bond_bps: bps, sid: [0; 32], basis: 0, called: 0, owed, claims: Default::default(), root: Reserve::root_opened(), dgross: 0 }.seeded(&SEED, &w.committee());
                let live = OLive { s, value: (held + RESERVE_CARRIER) as u64, id: Some(w.rid()), op: op(82), daa: 6_100 };
                let kind = g.pick(&[KIND_RESERVE_WITHDRAW, KIND_CALL, KIND_RESERVE_WITHDRAW, KIND_CALL, KIND_C_LIQUIDATE, KIND_C_WITHDRAW, 1, 2]);
                let said = said_for(kind, 0, g.range(0, 4) as usize);
                let bond = if kind == KIND_CALL { s.call_bond() } else { s.bond() };
                if kind == KIND_CALL && fee <= i64::MAX / 100 && held / 100 > 100 * fee.max(0) && bond == held / 100 {
                    floor_won += 1;
                }
                let ok = period >= DISPUTE_MIN && late_ok && (kind == KIND_RESERVE_WITHDRAW || kind == KIND_CALL) && may_state(kind, &s.owner, &[0; 32], &xk(stater_key)) && bond > 0 && t0 % GRID == 0;
                let st = Statement { position: s.hash(), dispute_period: period, max_delay: late, kind, t0, arg: blake2b(&said), outs: Outs::of(&[Out { key: false, to: s.hash(), value: live.value as i64 }]).unwrap(), bond, stater_key: xk(stater_key), held: live.value as i64 };
                let st = Statement { bond: bond.max(1), ..st };
                let b = w.reserve_raw(&live, &st, &said);
                let off = Statement { bond: if bond > 1 { bond + g.pick(&[1, -1]) } else { 2 }, ..st };
                let boff = w.reserve_raw(&live, &off, &said);
                let e = tally.get(&(form, kind)).copied().unwrap_or_default();
                tally.insert((form, kind), (e.0 + ok as usize, e.1 + !ok as usize));
                (ok, bond, (b, boff, live.value as i64))
            }
        };
        let (b, boff, value) = b;
        let got = accepted(&b, &w.keys);
        assert_eq!(got, ok, "case {n}: {form:?}, the model says {ok}, the engine {got} (period {period}, late {late}, bond {bond})");
        if ok {
            taken += 1;
            assert_eq!(b.tx.outputs[0].value as i64, value + bond, "case {n}: the object holds the bond more");
            // (The bond a sompi off the model's is not the script's: the change's hash differs.)
            if n % 3 == 0 {
                assert!(!accepted(&boff, &w.keys), "case {n}: a bond a sompi off the model's is taken");
                off_refused += 1;
            }
        }
    }
    for ((form, kind), (t, r)) in &tally {
        println!("r7 {form:?} kind {kind}: taken {t}, refused {r}");
    }
    println!("r7: {n} statements, {taken} taken (each at the model's bond to the sompi; {by_second} by a key other than the first), {off_refused} a sompi off refused; calls whose floor of a hundredth won over the cap: {floor_won}");
    assert!(taken >= 500 && by_second >= 40 && floor_won >= 5, "{taken} {by_second} {floor_won}");
}

/// 320 lapses of points nobody answered, forged (each kind 2 to 15 but 6, bonds from the least up, a note's coins in
/// kinds 8 and 13, any disputer, the stater itself among them, sent by the stater, the disputer or a third party):
/// every output to the sompi as the model's `point_lapse` and `lapse_burned` say, and a sompi less at any output is
/// refused (every fourth case). The copy gains the operation's fee and nothing more.
// (Of the 171-byte family, moved to contracts/legacy/ on 7 December 2026.)
#[cfg(feature = "legacy")]
#[test]
fn r7_lapses_of_every_kind_pay_and_burn_what_the_model_says_to_the_sompi() {
    let w = world();
    let mut g = Rng(0x7331_0002_1a95_e5ed);
    let burn = kpf_protocol::lock::burn_spk();
    let point = w.script("KpfStmtDisputePoint");
    let keys = [&w.w, &w.c, &w.f, &w.z];
    let (mut burned_total, mut least_storage, mut most_storage) = (0i64, 0u64, 0u64);
    let mut by_kind: BTreeMap<i64, usize> = BTreeMap::new();
    for case in 0..320 {
        let kind = g.pick(&[2, 3, 4, 5, 7, 8, 9, 10, 11, 12, 13, 14, 15]);
        let least = match kind {
            5 => DRAW_BOND_MIN,
            8 | 13 => NOTE_MIN + NOTE_BACK,
            2..=4 | 10 => NOTE_MIN,
            _ => NOTE_MIN,
        };
        let bond = if case % 8 == 0 { least } else { least + g.range(0, if case % 3 == 0 { 300 * KAS1 } else { 3 * KAS1 }) };
        let stater_key = g.pick(&keys);
        let disputer = g.pick(&keys);
        let window = g.pick(&[600, 601, 1_200]);
        let late = g.pick(&[100, 0, 1_000]);
        let held = g.range(NOTE_MIN, 1_000 * KAS1);
        let st = Statement { position: g.bytes32(), dispute_period: window, max_delay: late, kind, t0: T0, arg: g.bytes32(), outs: Outs::of(&[Out { key: true, to: xk(&w.f), value: held }]).unwrap(), bond, stater_key: xk(stater_key), held };
        let q = Pointed { st, disputer: xk(disputer), point: g.range(0, 9) };
        let extra = g.range(0, KAS1);
        let value = held + 2 * bond + extra;
        let live = OLive { s: q, value: value as u64, id: Some(w.rid()), op: op(90), daa: (T0 + g.range(0, late + window)) as u64 };
        let sender = g.pick(&[stater_key, disputer, &w.c2]);
        let f = [fund(xk(sender), 91)];
        let b = point_lapse(&w.lib, &live, &point, w.payer(sender, &f)).unwrap();
        let sg = signed_as(&format!("lapse {case}: kind {kind}, bond {bond}"), &b, &w.keys, case % 4 == 0);
        let n = sg.tx.outputs.len();
        assert_eq!((sg.tx.outputs[0].value as i64, &sg.tx.outputs[0].script_public_key), (value - 2 * bond, &hash_spk(&w.lib, &st.position)), "lapse {case}: the object again");
        assert_eq!(sg.tx.outputs[1].value, point.value + ORACLE_FEE as u64, "lapse {case}: the copy gains the fee alone");
        let back = note_back(kind, bond);
        let half = (bond - back) / 2;
        if kind >= KIND_RESERVE_WITHDRAW && kind != 10 {
            let burned = lapse_burned(&st);
            assert_eq!(burned, bond - back - half);
            assert_eq!((&sg.tx.outputs[n - 2].script_public_key, sg.tx.outputs[n - 2].value as i64), (&burn, burned), "lapse {case}: the burn before the disputer's");
            assert_eq!((&sg.tx.outputs[n - 1].script_public_key, sg.tx.outputs[n - 1].value as i64), (&p2pk_spk(&xk(disputer)), bond + half), "lapse {case}: the disputer last");
            if back > 0 {
                assert_eq!((&sg.tx.outputs[n - 3].script_public_key, sg.tx.outputs[n - 3].value as i64), (&p2pk_spk(&xk(stater_key)), back), "lapse {case}: the note's coins back");
            }
            burned_total += burned;
            if bond == least && kind != 5 && back == 0 {
                least_storage = least_storage.max(sg.mass.storage);
            }
        } else {
            assert!(sg.tx.outputs.iter().all(|o| o.script_public_key != burn), "lapse {case}: kind {kind} burns nothing");
            assert_eq!(sg.tx.outputs[n - 1].value as i64, bond);
            assert_eq!(sg.tx.outputs[n - 2].value as i64, bond);
        }
        most_storage = most_storage.max(sg.mass.storage);
        *by_kind.entry(kind).or_default() += 1;
        // (The burn swapped for a payment to the sender, or moved a place: refused.)
        if kind >= KIND_RESERVE_WITHDRAW && kind != 10 && case % 5 == 0 {
            let mut t = b.clone();
            t.tx.outputs[n - 2].script_public_key = p2pk_spk(&xk(sender));
            assert!(!accepted(&t, &w.keys), "lapse {case}: the burned half to the sender");
            let mut u = b.clone();
            u.tx.outputs.swap(n - 2, n - 1);
            assert!(!accepted(&u, &w.keys), "lapse {case}: the burn and the disputer swapped");
        }
    }
    println!("r7 lapses: {by_kind:?}; burned {:.4} KAS in all; storage mass at the least bond (0.1 KAS burned) {least_storage} grams, the most {most_storage}, of a block's 500,000", kas(burned_total));
    assert!(least_storage > 100_000 && least_storage < 500_000, "{least_storage}");
}

// ================================================================ 2: who states, its two limits

/// T31-1 (high; X15 (i) with a clock; DEFECT KEPT until step 4). The attacker's own position under the registry,
/// opened by `KpfBackedOpen` with its two keys (user z2, second key z), a seed of its own and a period of 600. A step
/// (kind 9) stated by its SECOND key, "the owner" as `KpfStmtState` reads it, writes a note naming S2, another reserve of
/// the registry it does not own, asking 150 KAS. Nobody disputes it in 600 DAA: settled, and `KpfResApplyLeft` applies the
/// note to S2 and pays the attacker. No script holds the position's second key to S2's owner, nor the note's reserve to
/// the position's own: the second key is whatever the opening's two signers chose. Bond 0.2 KAS, given back.
// (Of the 171-byte family, moved to contracts/legacy/ on 7 December 2026.)
#[cfg(feature = "legacy")]
#[test]
fn t31_1_a_liquidation_by_a_positions_own_second_key_names_another_reserve_and_is_paid_where_nobody_disputes() {
    let w = world();
    let honest = w.leg(0, 10, P10);
    let s2 = {
        let x = w.reserve_of([0x22; 32], 12, 100 * KAS1, DISPUTE_MIN);
        OLive { s: x.s.booked(&honest).unwrap(), ..x }
    };
    let own_seed = [0xa6; 32];
    let mut a = Position { t: w.terms(), legs: vec![], a_key: xk(&w.z2), b_key: xk(&w.z), a_margin: KAS1, b_margin: 0, cooldown: 0, dispute_period: DISPUTE_MIN, bond_bps: 0, a_counter_margin: 0, b_counter_margin: 0, reserve: None };
    a.reserve = Some(reserve_sid(&own_seed, &w.committee(), &a.terms(), &a.periods()));
    assert_ne!(a.reserve, Some(s2.s.sid));
    let f = [fund(xk(&w.z), 40)];
    let ob = position_open(&w.lib, &w.anchor, &w.script("KpfBackedOpen"), &a, own_seed, w.committee(), w.payer(&w.z, &f)).unwrap();
    let opened = signed("T31-1: the attacker's position opened, its two keys, period 600", &ob, &w.keys);
    let (k, _) = out_of(&opened, &hash_spk(&w.lib, &a.hash()));
    let pos = nth(&opened, k, a.clone(), 6_200);
    let note = Left { sid: s2.s.sid, legs: vec![honest], key: xk(&w.z), asked: 150 * KAS1 };
    let outs = Outs::with_notes(&[(Out { key: true, to: xk(&w.z2), value: KAS1 }, false), (Out { key: false, to: note.hash(), value: NOTE_MIN }, true)]).unwrap();
    let said = said_for(KIND_C_LIQUIDATE, 0, 0);
    let st = Statement { position: a.hash(), dispute_period: DISPUTE_MIN, max_delay: a.t.late_daa, kind: KIND_C_LIQUIDATE, t0: T0, arg: blake2b(&said), outs, bond: a.c_bond_for(KIND_C_LIQUIDATE, 0), stater_key: xk(&w.z), held: pos.value as i64 };
    assert_eq!(st.bond, NOTE_MIN);
    assert!(may_state(KIND_C_LIQUIDATE, &a.a_key, &a.b_key, &st.stater_key), "the model lets the second key step");
    let sg = signed("T31-1: a step by the position's second key, a note to S2", &w.pos_raw(&pos, &st, &said), &w.keys);
    let live = nth(&sg, 0, st, (T0 + 10) as u64);
    let ap = w.settled("T31-1: applied, nobody disputed it in 600 DAA", &live, &w.z);
    let (k, _) = out_of(&ap, &hash_spk(&w.lib, &note.hash()));
    let nl = nth(&ap, k, note.clone(), (T0 + 10 + DISPUTE_MIN + 10) as u64);
    let fz = [fund(xk(&w.z), 41)];
    let (lb, next, rest) = apply_left(&w.lib, &s2, &nl, &w.script(left_script_on(&s2.s, 1)), w.payer(&w.z, &fz)).unwrap();
    let lsg = signed("T31-1: S2 applies the note: it pays the attacker", &lb, &w.keys);
    let took = paid_to(&lsg, &xk(&w.z)) - lb.change.map_or(0, |k| lsg.tx.outputs[k].value as i64);
    assert!(took >= 99 * KAS1, "S2 paid {took}");
    println!("T31-1 (KEPT, step 4): a step by the position's second key (the attacker's own) writes a note to S2; undisputed for 600 DAA it is applied: S2 pays {:.2} KAS (its held {} -> {}), rest owed {:?}; bond 0.2 KAS, given back", kas(took), kas(s2.s.held), kas(next.held), rest.map(|r| kas(r.amount)));
}

/// T31-8 (low). A reserve's holder changed by its own withdraw (the only way: no script hands a reserve on), while its positions
/// keep the old key as their second: the NEW owner states no step on them; the OLD key still does. And kinds 1 to 4,
/// 6 and 10 on a reserve-backed position or a reserve are refused whoever states them (kinds 1 to 4 are of an object of 138
/// bytes alone, which no script of the default library opens, and are held to no key there).
// (Of the 171-byte family, moved to contracts/legacy/ on 7 December 2026.)
#[cfg(feature = "legacy")]
#[test]
fn t31_8_after_the_owners_own_withdrawal_rewrites_its_key_the_old_key_liquidates_the_positions_and_the_new_does_not() {
    let w = world();
    let leg = w.leg(0, 1, P10);
    let reserve = {
        let x = w.reserve_of(SEED, 12, 100 * KAS1, DISPUTE_MIN);
        OLive { s: x.s.booked(&leg).unwrap(), ..x }
    };
    let s = reserve.s;
    let handed = Reserve { owner: xk(&w.c2), ..s };
    let said = said_for(KIND_RESERVE_WITHDRAW, 0, 0);
    let draw = Statement { position: s.hash(), dispute_period: s.dispute_period, max_delay: s.t.late_daa, kind: KIND_RESERVE_WITHDRAW, t0: T0, arg: blake2b(&said), outs: Outs::of(&[Out { key: false, to: handed.hash(), value: reserve.value as i64 }]).unwrap(), bond: s.bond(), stater_key: xk(&w.c), held: reserve.value as i64 };
    let sg = signed("T31-8: the owner's withdrawal writes the reserve as c2's", &w.reserve_raw(&reserve, &draw, &said), &w.keys);
    let ap = w.settled("T31-8: applied", &nth(&sg, 0, draw, (T0 + 10) as u64), &w.c);
    assert_eq!(ap.tx.outputs[0].script_public_key, hash_spk(&w.lib, &handed.hash()));
    // A position entered under the reserve while c owned it.
    let pos = w.cov(&reserve, &w.w, &[leg], 5 * KAS1, 85);
    let ssaid = said_for(KIND_C_LIQUIDATE, 0, 0);
    let step = |who: &Keypair| Statement { position: pos.s.hash(), dispute_period: DISPUTE_MIN, max_delay: pos.s.t.late_daa, kind: KIND_C_LIQUIDATE, t0: T0, arg: blake2b(&ssaid), outs: Outs::of(&[Out { key: false, to: pos.s.hash(), value: pos.value as i64 }]).unwrap(), bond: pos.s.c_bond_for(KIND_C_LIQUIDATE, 0), stater_key: xk(who), held: pos.value as i64 };
    assert!(!accepted(&w.pos_raw(&pos, &step(&w.c2), &ssaid), &w.keys), "the new owner's step");
    assert!(accepted(&w.pos_raw(&pos, &step(&w.c), &ssaid), &w.keys), "the old owner's step");
    // Kinds that are not a reserve-backed position's own, a withdrawal's or a call's: refused on either object, by any key.
    for kind in [1, 2, 3, 4, 6, 10] {
        for who in [&w.w, &w.c] {
            let said = said_for(kind, 0, 0);
            let on_pos = Statement { kind, arg: blake2b(&said), bond: pos.s.bond().max(1), stater_key: xk(who), ..step(who) };
            assert!(!accepted(&w.pos_raw(&pos, &on_pos, &said), &w.keys), "kind {kind} on a reserve-backed position");
            let on_reserve = Statement { position: s.hash(), dispute_period: s.dispute_period, kind, arg: blake2b(&said), bond: s.bond(), stater_key: xk(who), outs: draw.outs, held: reserve.value as i64, ..on_pos };
            assert!(!accepted(&w.reserve_raw(&reserve, &on_reserve, &said), &w.keys), "kind {kind} on a reserve");
        }
    }
    println!("T31-8: after the owner's own withdraw names c2, c2 states no step on the reserve's positions and c still does; kinds 1-4, 6, 10 refused on both forms");
}

// ================================================================ 3: a call

/// T31-2 (medium; NEW with the floor). A RIGHT call's price point disputed by the reserve's holder and not cited in its
/// period lapses at the caller's cost, half to the owner and half burned: the floor of a hundredth raised what a
/// silence costs a caller (X14, K2 for calls) from 10 KAS at the most to a hundredth of the reserve. The party a call
/// is against is the natural disputer. Numbers at 100, 1,000, 5,000 and 20,000 KAS, at the testnet's fee of 0.1 KAS.
// (Of the 171-byte family, moved to contracts/legacy/ on 7 December 2026.)
#[cfg(feature = "legacy")]
#[test]
fn t31_2_a_calls_floor_is_what_a_silence_takes_from_a_right_caller() {
    let w = world();
    let point = w.script("KpfStmtDisputePoint");
    let cap = 100 * w.terms().keeper_fee_min;
    for (n, held) in [(60u8, 100 * KAS1), (61, 1_000 * KAS1), (62, 5_000 * KAS1), (63, 20_000 * KAS1)] {
        let reserve = w.reserve_of(SEED, n, held, DISPUTE_MIN);
        let s = reserve.s;
        let bond = s.call_bond();
        assert_eq!(bond, (held / 10).min(cap).max(held / 100).max(NOTE_MIN));
        let said = said_for(KIND_CALL, 0, 0);
        let call = Statement { position: s.hash(), dispute_period: s.dispute_period, max_delay: s.t.late_daa, kind: KIND_CALL, t0: T0, arg: blake2b(&said), outs: Outs::of(&[Out { key: false, to: s.hash(), value: reserve.value as i64 }]).unwrap(), bond, stater_key: xk(&w.w), held: reserve.value as i64 };
        let sg = signed_as(&format!("T31-2: a call on {} KAS", held / KAS1), &w.reserve_raw(&reserve, &call, &said), &w.keys, false);
        let live = nth(&sg, 0, call, (T0 + 10) as u64);
        let fo = [fund(xk(&w.c), 64)];
        let (pb, q) = point_dispute(&w.lib, &live, &point, xk(&w.c), 5, w.payer(&w.c, &fo)).unwrap();
        let ps = signed_as("T31-2: the owner disputes the call's price", &pb, &w.keys, false);
        let ql = nth(&ps, 0, q, (T0 + 20) as u64);
        let ls = signed_as("T31-2: nobody cited: lapsed", &point_lapse(&w.lib, &ql, &point, w.payer(&w.c, &fo)).unwrap(), &w.keys, false);
        let to_owner = paid_to(&ls, &xk(&w.c));
        assert!(to_owner >= bond + bond / 2);
        println!("T31-2: a reserve of {:>6} KAS: a call's bond {:>6.2} KAS (cap alone: {:.2}); a silence on its price point: the caller loses {:.2}, the owner nets {:.2}, burned {:.2}", held / KAS1, kas(bond), kas(cap.max(NOTE_MIN).min(bond.max(cap))), kas(bond), kas(bond / 2), kas(bond - bond / 2));
    }
}

// ================================================================ 4: the burn

/// The burn script is unspendable: an output of `P2SH(OP_RETURN)` spent with its redeem script, with nothing, or with
/// another script is refused by the engine; it is the script `KpfCommittee` burns to (`lock::burn_spk`).
#[test]
fn r4_the_burn_output_is_spent_by_nothing() {
    let burn = kpf_protocol::lock::burn_spk();
    assert_eq!(burn, kaspa_txscript::pay_to_script_hash_script(&[0x6a]));
    let entry = UtxoEntry::new(KAS1 as u64, burn.clone(), 6_000, false, None);
    let to = p2pk_spk(&xk(&kp(9)));
    for (what, sig) in [("its redeem script (OP_RETURN)", vec![0x01u8, 0x6a]), ("nothing", vec![]), ("a true script (OP_1)", vec![0x01, 0x51]), ("OP_RETURN and data", vec![0x02, 0x6a, 0x51])] {
        let tx = Transaction::new(0, vec![TransactionInput::new(op(5), sig, 0, 1)], vec![TransactionOutput::new((KAS1 / 2) as u64, to.clone())], 0, SUBNETWORK_ID_NATIVE, 0, vec![]);
        let v = kpf_protocol::verify::verify(&tx, std::slice::from_ref(&entry));
        assert!(!v.input_ok(0), "the burn spent with {what}");
    }
}

/// The lapse of a leaving (kind 8: a note's 5 KAS back to the stater) and of the least bond of a covered statement
/// (0.2 KAS: 0.1 burned), sent by the disputer, by the stater and by a third party: each taken, the burn the same.
/// A burn larger than asked is taken (the sender's own coins). K1 and K2 after step 1, in numbers.
// (Of the 171-byte family, moved to contracts/legacy/ on 7 December 2026.)
#[cfg(feature = "legacy")]
#[test]
fn r4_a_lapse_is_sent_by_anyone_and_burns_the_same_and_k1_k2_numbers() {
    let w = world();
    let point = w.script("KpfStmtDisputePoint");
    let burn = kpf_protocol::lock::burn_spk();
    for (kind, bond) in [(KIND_C_LEG_CLOSE, NOTE_MIN + NOTE_BACK), (KIND_C_WITHDRAW, NOTE_MIN), (KIND_C_MARK, 10 * KAS1 + NOTE_BACK), (KIND_C_LIQUIDATE, 10 * KAS1)] {
        let st = Statement { position: [0x41; 32], dispute_period: DISPUTE_MIN, max_delay: 100, kind, t0: T0, arg: [0x42; 32], outs: Outs::of(&[Out { key: true, to: xk(&w.w), value: KAS1 }]).unwrap(), bond, stater_key: xk(&w.w), held: 5 * KAS1 };
        let q = Pointed { st, disputer: xk(&w.f), point: 2 };
        let live = OLive { s: q, value: (5 * KAS1 + 2 * bond) as u64, id: Some(w.rid()), op: op(92), daa: (T0 + 20) as u64 };
        let mut storage = 0;
        for sender in [&w.f, &w.w, &w.c] {
            let f = [fund(xk(sender), 93)];
            let b = point_lapse(&w.lib, &live, &point, w.payer(sender, &f)).unwrap();
            let sg = signed_as("a lapse", &b, &w.keys, false);
            assert_eq!(out_of(&sg, &burn).1 as i64, lapse_burned(&st));
            storage = sg.mass.storage;
            // (More burned than asked, of the sender's own: taken.)
            let mut t = b.clone();
            let k = t.tx.outputs.iter().position(|o| o.script_public_key == burn).unwrap();
            t.tx.outputs[k].value += KAS1 as u64 / 10;
            let ch = t.change.unwrap();
            t.tx.outputs[ch].value -= KAS1 as u64 / 10;
            assert!(accepted(&t, &w.keys), "a larger burn");
        }
        let back = note_back(kind, bond);
        let half = (bond - back) / 2;
        println!("r4 kind {kind}, bond {:.2} KAS: the disputer nets {:.3}, burned {:.3}, back {:.2}, the copy +{} sompi (the operation's fee alone); storage mass {storage} of 500,000", kas(bond), kas(half), kas(bond - back - half), kas(back), ORACLE_FEE);
    }
}

// ================================================================ 1 and 5: the floor's objects, KpfBackedOpen unchanged

/// A position of 50 DAA opened by `KpfBackedOpen` (unchanged), with the seed and the terms of a reserve of 600: its id is
/// not the reserve's (the id binds the periods), so no leg enters it; it takes no statement; its user ends it and its
/// coins leave (`KpfBackedCloseEmpty`); coins are added to it (`KpfBackedDeposit`). Nothing is frozen, and it attacks nothing.
// (Of the 171-byte family, moved to contracts/legacy/ on 7 December 2026.)
#[cfg(feature = "legacy")]
#[test]
fn r5_a_position_below_600_takes_no_leg_and_no_statement_and_its_coins_leave() {
    let w = world();
    let f = [fund(xk(&w.c), 50)];
    let (sb, reserve) = reserve_open(&w.lib, &w.anchor, &w.script("KpfResOpen"), w.terms(), w.committee(), xk(&w.c), 100 * KAS1, 0, DISPUTE_MIN, 1_000, w.payer(&w.c, &f)).unwrap();
    let ssg = signed("r5: a reserve of 600", &sb, &w.keys);
    let (k, _) = out_of(&ssg, &hash_spk(&w.lib, &reserve.hash()));
    let live_reserve = nth(&ssg, k, reserve, 6_200);
    let seed = reserve_seed(&w.anchor);
    for period in [50, DISPUTE_MIN] {
        let mut a = Position { t: w.terms(), legs: vec![], a_key: xk(&w.w), b_key: xk(&w.c), a_margin: 5 * KAS1, b_margin: 0, cooldown: 0, dispute_period: period, bond_bps: 1_000, a_counter_margin: 0, b_counter_margin: 0, reserve: None };
        a.reserve = Some(reserve_sid(&seed, &w.committee(), &a.terms(), &a.periods()));
        assert_eq!(a.reserve == Some(reserve.sid), period == DISPUTE_MIN, "the id binds the period");
        let fw = [fund(xk(&w.w), 51)];
        let ob = position_open(&w.lib, &w.anchor, &w.script("KpfBackedOpen"), &a, seed, w.committee(), w.payer(&w.w, &fw)).unwrap();
        let osg = signed(&format!("r5: a position of {period} opened (KpfBackedOpen unchanged)"), &ob, &w.keys);
        let (k, _) = out_of(&osg, &hash_spk(&w.lib, &a.hash()));
        let pos = nth(&osg, k, a.clone(), 6_300);
        // An entry of a leg.
        let m = &w.markets[0];
        let raw_leg = XLeg { market: m.id(), committee: m.committee_id, scale: m.p.scale, price_max: m.p.price_max, size: m.p.scale, dir: LONG, entry: P10 };
        let entry = open_leg_state(&w.lib, &pos, &live_reserve, &w.script("KpfBackedOpenLeg"), seed, raw_leg, 0, &[], T0, w.payer(&w.w, &fw));
        if let Err(e) = &entry {
            println!("r5: the builder refuses the entry into a position of {period}: {e}");
        }
        let entered = entry.as_ref().is_ok_and(|x| accepted(&x.0, &w.keys));
        assert_eq!(entered, period == DISPUTE_MIN, "an entry into a position of {period}");
        // A statement (the user's withdrawal of a KAS).
        let (st, said, _) = a.c_state(KIND_C_WITHDRAW, KAS1, 0, &[], T0, pos.value as i64, xk(&w.w)).unwrap();
        assert_eq!(accepted(&w.pos_raw(&pos, &st, &said.said()), &w.keys), period == DISPUTE_MIN);
        // Coins added, and the position ended by its user.
        let (ab, _) = position_deposit(&w.lib, &pos, &w.script("KpfBackedDeposit"), SIDE_A, KAS1, w.payer(&w.w, &fw)).unwrap();
        assert!(accepted(&ab, &w.keys), "coins added to a position of {period}");
        let eb = close_empty(&w.lib, &pos, &w.script("KpfBackedCloseEmpty"), SIDE_A, w.payer(&w.w, &fw)).unwrap();
        let esg = signed(&format!("r5: the position of {period} ended by its user"), &eb, &w.keys);
        assert!(paid_to(&esg, &xk(&w.w)) >= 5 * KAS1);
    }
    println!("r5: a position of 50 DAA under a reserve's seed: another id, no entry, no statement; its coins added to and paid out: nothing frozen");
}

// ================================================================ 8: the end's own check, which the migration moved

/// The migration turned the tests of a stranger's statement "answered wrong at its end" into "refused when stated".
/// The end's own check is then unreachable through `KpfStmtState`, and tested nowhere: here a stranger's withdrawal (kind 7)
/// is forged past `KpfStmtState` (the object made by hand, as a test may) and its end answered: `KpfBackedAnswerWithdrawClose` still finds
/// it wrong, at the model's verdict (T31-6: keep one such test per end script).
// (Of the 171-byte family, moved to contracts/legacy/ on 7 December 2026.)
#[cfg(feature = "legacy")]
#[test]
fn r8_the_ends_own_check_of_the_claimer_still_answers_a_strangers_take_wrong() {
    let w = world();
    let leg = w.leg(0, 1, P10);
    let reserve = {
        let x = w.reserve_of(SEED, 12, 100 * KAS1, DISPUTE_MIN);
        OLive { s: x.s.booked(&leg).unwrap(), ..x }
    };
    let pos = w.cov(&reserve, &w.w, &[leg], 5 * KAS1, 86);
    let (st0, said, _) = pos.s.c_state(KIND_C_WITHDRAW, KAS1, 0, &[P10], T0, pos.value as i64, xk(&w.w)).unwrap();
    for (who, want) in [(&w.w, true), (&w.f, false)] {
        let st = Statement { stater_key: xk(who), ..st0 };
        assert_eq!(accepted(&w.pos_raw(&pos, &st, &said.said()), &w.keys), want, "stated by {}", if want { "the user" } else { "a stranger" });
        let q = Pointed { st, disputer: xk(&w.c), point: 0 };
        let ql = OLive { s: q, value: (pos.value as i64 + 2 * st.bond) as u64, id: reserve.id, op: op(87), daa: (T0 + 20) as u64 };
        let f = [fund(xk(&w.c), 52)];
        let (b, right) = backed_answer_withdraw_close(&w.lib, &ql, &pos.s, &said, &w.script("KpfBackedAnswerWithdrawClose"), xk(&w.c), w.payer(&w.c, &f), None).unwrap();
        assert_eq!(right, want, "the model's verdict of the end");
        signed_as("r8: the end answered at the model's verdict", &b, &w.keys, false);
        let (b2, _) = backed_answer_withdraw_close(&w.lib, &ql, &pos.s, &said, &w.script("KpfBackedAnswerWithdrawClose"), xk(&w.c), w.payer(&w.c, &f), Some(!want)).unwrap();
        assert!(!accepted(&b2, &w.keys), "the other verdict");
    }
}

// ================================================================ 6: the grid (the STOP)

/// T31-3 (medium, the tool) and the STOP, turned round where this review's corrections close them (docs/DESIGN-
/// STEP1-HARDENING.md, "T31's findings corrected"): `KpfStmtState` takes a time of the members' grid alone, a withdrawal of T0
/// taken and of T0 + 20, T0 + 1 and T0 + 99 refused. And the tool's two ways to a time, computed as `reserve_cmds.rs` now has
/// them (docs: the testnet's max delay 100 DAA, ticks of 20 DAA, acceptance 3 to 5 s = 30 to 50 DAA at 10 a second):
/// neither lands late.
// (Of the 171-byte family, moved to contracts/legacy/ on 7 December 2026.)
#[cfg(feature = "legacy")]
#[test]
fn t31_3_the_grid_is_held_by_the_script_and_the_tools_tick_path_lands_in_time() {
    let w = world();
    let reserve = w.reserve_of(SEED, 12, 100 * KAS1, DISPUTE_MIN);
    let s = reserve.s;
    let said = said_for(KIND_RESERVE_WITHDRAW, 0, 0);
    for t0 in [T0, T0 + 20, T0 + 1, T0 + 99] {
        let st = Statement { position: s.hash(), dispute_period: s.dispute_period, max_delay: s.t.late_daa, kind: KIND_RESERVE_WITHDRAW, t0, arg: blake2b(&said), outs: Outs::of(&[Out { key: false, to: s.hash(), value: reserve.value as i64 }]).unwrap(), bond: s.bond(), stater_key: xk(&w.c), held: reserve.value as i64 };
        assert_eq!(accepted(&w.reserve_raw(&reserve, &st, &said), &w.keys), t0 % GRID == 0, "a withdrawal of t0 {t0}: taken on the grid alone");
    }
    // The tool (reserve_cmds.rs `stated_t0`, `grid_tick_pick`): with a node alone, the last grid time if the chain is no more
    // than late - 60 past it, else the next, waited for; with --feed-log, the last tick of the grid where it is no
    // more than late - 60 old, else the next, waited for in the log (it was: read within 8 s, refused where the chain
    // is more than late - 30 past it). Landing = how far past + acceptance.
    let late = 100i64;
    let (mut node_late, mut node_wait, mut tick_late, mut tick_refused, mut cases) = (0, 0i64, 0, 0, 0);
    for now_off in 0..100i64 {
        for accept in [30i64, 40, 50] {
            cases += 1;
            // Node path: now = below + now_off + 10 (below is of now - 10).
            let past = now_off + 10;
            let (t_past, wait) = if past <= late - 60 { (past, 0) } else { (5, 100 - past + 5) };
            node_wait += wait;
            node_late += (t_past + accept > late) as i32;
            // Tick path: a grid tick's age when read is now_off (the feed reads at the tick); one older than late - 60
            // is passed over for the next, taken as the feed reads it (age about 2). None is refused.
            let age = if now_off > late - 60 { 2 } else { now_off };
            if age > late - 30 {
                tick_refused += 1;
            } else if age + accept > late {
                tick_late += 1;
            }
        }
    }
    println!(
        "T31-3 corrected: node path: {node_late} of {cases} land late, mean wait {:.1} DAA; tick path: {tick_refused} of {cases} refused (run again), {tick_late} of {cases} land late and lose their bond (half to an ender, half burned: KpfStmtVoid)",
        node_wait as f64 / cases as f64
    );
    assert_eq!(node_late, 0);
    assert_eq!((tick_late, tick_refused), (0, 0), "T31-3 corrected: the tick path lands in time");
}

// ================================================================ 9: the loop's `answer` and a hostile trace

/// The tool's `executor run --do answer` answers any disputed end of any statement in its folder by running the
/// model (`statement answer`), and only `rebuilt_wrong` (its `dispute`) is wrapped in `catch_unwind`. `KpfStmtState` checks
/// only the length of what a reserve-backed position's statement shows, so its bytes are anybody's. Here 600 covered
/// statements of random bytes (rows more or fewer than the legs, a leg named beyond them, numbers at their limits)
/// are given to the model's end (`backed_answer_withdraw_close`, `c_wrong_point`): whether any panics. T31-7 (low): `c_wrong_point` did
/// (kinds 14 and 15 with no row and a leg: an index out of bounds), and `show --prices` and `statement dispute` run
/// it unguarded. Turned round where it is corrected: a trace of fewer rows than legs is wrong at its first missing row
/// (`rows.get(i)`), and nothing panics.
// (Of the 171-byte family, moved to contracts/legacy/ on 7 December 2026.)
#[cfg(feature = "legacy")]
#[test]
fn r9_the_models_end_on_hostile_bytes_of_a_backed_statement() {
    let w = world();
    let mut g = Rng(0x7331_0009_bad5_a1d0);
    let reserve = w.reserve_of(SEED, 12, 100 * KAS1, DISPUTE_MIN);
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let (mut cases, mut read, mut panics) = (0usize, 0usize, Vec::new());
    for case in 0..600 {
        let n = g.range(0, 3) as usize;
        let legs: Vec<XLeg> = (0..n).map(|i| w.leg(i % 4, g.range(1, 50), g.range(1, 3) * P10 / 2)).collect();
        let coins = g.pick(&[NOTE_MIN, 5 * KAS1, 500 * KAS1]);
        let pos = w.cov(&reserve, &w.w, &legs, coins, 88);
        let kind = g.pick(&[7i64, 8, 9, 12, 13, 14, 15]);
        let rows = g.range(0, 4) as usize;
        let mut said = vec![0u8; 80 + 256 * rows];
        for c in said.chunks_mut(8) {
            let v: i64 = match g.range(0, 5) {
                0 => g.pick(&[i64::MAX, i64::MIN, -1, 0, 1]),
                1 => g.range(-3, 8),
                2 => g.range(0, 1_000 * KAS1),
                _ => g.next() as i64,
            };
            let k = c.len();
            c.copy_from_slice(&v.to_le_bytes()[..k]);
        }
        cases += 1;
        let Some(s) = kpf_protocol::backed::CSaid::read(&said) else { continue };
        read += 1;
        let x = pos.s.clone();
        let prices: Vec<i64> = (0..n).map(|_| g.range(1, 3) * P10 / 2).collect();
        let outs = Outs::of(&[Out { key: false, to: x.hash(), value: coins }]).unwrap();
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _ = x.c_end(kind, &s, &x.a_key, coins, T0);
        }));
        let r2 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _ = x.c_wrong_point(kind, &s, &x.a_key, &outs, coins, T0, &prices);
        }));
        for (at, r) in [("c_end", r), ("c_wrong_point", r2)] {
            if let Err(e) = r {
                let why = e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|x| x.to_string())).unwrap_or_default();
                panics.push((case, kind, n, s.rows.len(), at, why));
            }
        }
    }
    std::panic::set_hook(hook);
    let mut kinds: BTreeMap<(i64, &str, String), usize> = BTreeMap::new();
    for p in &panics {
        *kinds.entry((p.1, p.4, p.5.chars().take(90).collect())).or_default() += 1;
    }
    println!("r9: {cases} hostile covered statements, {read} read as a trace; the model panicked {} times: {kinds:?}", panics.len());
    // T31-7 (low), corrected: neither `c_wrong_point` nor `backed_answer_withdraw_close` panics on bytes `KpfStmtState` takes.
    assert!(panics.is_empty() && read > 0, "T31-7: {panics:?}");
}

// ================================================================ round 2: the corrections of T31 (HEAD 40eacad)

/// Round 2, (1) and (4): 1,500 statements whose time is on the members' grid or off it (random multiples of 100,
/// random times, 0, the last multiple below the lock time's threshold, the threshold itself, a DAA off each), on
/// reserve-backed positions, reserves and plain positions, by keys their kinds allow and at the model's bond: the engine takes
/// exactly those the model takes, and the model's `statable_time` is `KpfStmtState`'s rule.
// (Of the 171-byte family, moved to contracts/legacy/ on 7 December 2026.)
#[cfg(feature = "legacy")]
#[test]
fn r10_times_on_and_off_the_grid_model_against_engine() {
    let w = world();
    let mut g = Rng(0x7331_0010_9e1d_7105);
    let (mut n, mut taken, mut off_grid_refused) = (0usize, 0usize, 0usize);
    let edges = [0i64, 1, 99, 100, 101, 6_500, 6_537, 6_599, 6_600, 499_999_999_900, 499_999_999_901, 499_999_999_999, 500_000_000_000];
    while n < 1_500 {
        n += 1;
        let t0 = match g.range(0, 3) {
            0 => g.pick(&edges),
            1 => g.range(0, 5_000_000) * GRID,
            _ => g.range(0, 500_000_000),
        };
        let model_time = kpf_protocol::thin::statable_time(t0);
        assert_eq!(model_time, (0..500_000_000_000).contains(&t0) && t0 % 100 == 0, "the model's rule at {t0}");
        let (ok, b) = match g.range(0, 2) {
            0 => {
                let kind = g.pick(&[7i64, 8, 9, 12, 13, 14, 15]);
                let pos = Position { t: w.terms(), legs: vec![], a_key: xk(&w.w), b_key: xk(&w.c), a_margin: g.range(NOTE_MIN, 500 * KAS1), b_margin: 0, cooldown: 0, dispute_period: DISPUTE_MIN, bond_bps: 1_000, a_counter_margin: 0, b_counter_margin: 0, reserve: Some([0x78; 32]) };
                let value = pos.a_margin;
                let live = OLive { s: pos.clone(), value: value as u64, id: Some(w.rid()), op: op(83), daa: 6_100 };
                let said = said_for(kind, 0, 0);
                let who = if kind == KIND_C_LIQUIDATE { g.pick(&[&w.w, &w.c]) } else { &w.w };
                let st = Statement { position: pos.hash(), dispute_period: DISPUTE_MIN, max_delay: pos.t.late_daa, kind, t0, arg: blake2b(&said), outs: Outs::of(&[Out { key: false, to: pos.hash(), value }]).unwrap(), bond: pos.c_bond_for(kind, 0), stater_key: xk(who), held: value };
                (model_time, w.pos_raw(&live, &st, &said))
            }
            1 => {
                let reserve = w.reserve_of(SEED, 84, g.range(0, 30_000) * KAS1, DISPUTE_MIN);
                let s = reserve.s;
                let kind = g.pick(&[KIND_RESERVE_WITHDRAW, KIND_CALL]);
                let said = said_for(kind, 0, 0);
                let who = if kind == KIND_RESERVE_WITHDRAW { &w.c } else { g.pick(&[&w.c, &w.f]) };
                let st = Statement { position: s.hash(), dispute_period: DISPUTE_MIN, max_delay: s.t.late_daa, kind, t0, arg: blake2b(&said), outs: Outs::of(&[Out { key: false, to: s.hash(), value: reserve.value as i64 }]).unwrap(), bond: if kind == KIND_CALL { s.call_bond() } else { s.bond() }, stater_key: xk(who), held: reserve.value as i64 };
                (model_time, w.reserve_raw(&reserve, &st, &said))
            }
            _ => {
                let kind = g.pick(&[1i64, 2, 3, 4]);
                let pos = Position { t: w.terms(), legs: vec![], a_key: xk(&w.w), b_key: xk(&w.c), a_margin: g.range(KAS1, 500 * KAS1), b_margin: 0, cooldown: 0, dispute_period: DISPUTE_MIN, bond_bps: 1_000, a_counter_margin: 0, b_counter_margin: 0, reserve: None };
                let live = OLive { s: pos.clone(), value: pos.a_margin as u64, id: Some(w.rid()), op: op(85), daa: 6_100 };
                let said = said_for(kind, 0, 0);
                let st = Statement { position: pos.hash(), dispute_period: DISPUTE_MIN, max_delay: pos.t.late_daa, kind, t0, arg: blake2b(&said), outs: Outs::of(&[Out { key: false, to: pos.hash(), value: pos.a_margin }]).unwrap(), bond: pos.bond(), stater_key: xk(g.pick(&[&w.f, &w.z])), held: pos.a_margin };
                (model_time, w.pos_raw(&live, &st, &said))
            }
        };
        let got = accepted(&b, &w.keys);
        assert_eq!(got, ok, "statement {n} of t0 {t0}: the model {ok}, the engine {got}");
        taken += got as usize;
        off_grid_refused += (!got && (0..500_000_000_000).contains(&t0)) as usize;
    }
    println!("r10: {n} statements, {taken} taken (every one of a time of the grid), {off_grid_refused} refused for a time off it alone");
    assert!(taken >= 400 && off_grid_refused >= 400);
}

/// Round 2, (2) and (4): 260 statements ended late (`KpfStmtVoid`) and 260 disputes dismissed (`KpfStmtDisputePoint.dismiss`),
/// on objects made by hand (any form: the scripts read the change's hash alone, so the two-form's 183 bytes are the
/// same to them), every kind, bonds from the least of each kind up, the note's 5 KAS in kinds 8 and 13, sent by the
/// stater, the ender or a third party: every output to the sompi as the builders say (`void_burned`,
/// `dismiss_burned`), the copy its fee alone; a sompi less at any output (every fifth), the burn paid to the sender,
/// or the burn and the last output swapped: refused. And bonds of 1 to 6 sompi (no script asks one).
// (Of the 171-byte family, moved to contracts/legacy/ on 7 December 2026.)
#[cfg(feature = "legacy")]
#[test]
fn r11_late_ends_and_dismissals_burn_what_the_model_says_to_the_sompi() {
    let w = world();
    let mut g = Rng(0x7331_0011_1a7e_d15a);
    let burn = kpf_protocol::lock::burn_spk();
    let late_s = w.script("KpfStmtVoid");
    let point = w.script("KpfStmtDisputePoint");
    let keys = [&w.w, &w.c, &w.f, &w.z];
    let viable = kpf_protocol::oracle::VIABLE_OUTPUT_MIN as i64;
    let (mut most_storage, mut least_storage) = (0u64, 0u64);
    for case in 0..520 {
        let dismiss = case % 2 == 1;
        let kind = g.pick(&[1i64, 2, 3, 4, 5, 7, 8, 9, 10, 11, 12, 13, 14, 15]);
        let least = match kind {
            5 => DRAW_BOND_MIN,
            8 | 13 => NOTE_MIN + NOTE_BACK,
            _ => NOTE_MIN,
        };
        let bond = if case % 7 == 0 { least } else { least + g.range(0, if case % 3 == 0 { 300 * KAS1 } else { 2 * KAS1 }) };
        let stater_key = g.pick(&keys);
        let held = g.range(NOTE_MIN, 1_000 * KAS1);
        let late = g.pick(&[100i64, 1_000]);
        let st = Statement { position: g.bytes32(), dispute_period: g.pick(&[600, 700]), max_delay: late, kind, t0: T0, arg: g.bytes32(), outs: Outs::of(&[Out { key: true, to: xk(&w.f), value: held }]).unwrap(), bond, stater_key: xk(stater_key), held };
        // (Since 3 December 2026 a statement of kinds 2 to 4 is ended with the position it binds shown: here one of 138
        // bytes, shown in 171, which loses its stake as every form but a bilateral position. DESIGN-STEP3-OFFERED.md,
        // its last section.)
        let shown: Vec<u8> = if (2..=4).contains(&kind) { vec![0x5c ^ case as u8; 171] } else { vec![] };
        let st = if shown.is_empty() { st } else { Statement { position: blake2b(&shown), ..st } };
        let sender = g.pick(&[stater_key, &w.c2, &w.f]);
        let f = [fund(xk(sender), 94)];
        let (b, what) = if !dismiss {
            // Landed before its time, or after its max delay.
            let daa = if g.range(0, 1) == 0 { T0 - g.range(1, 50) } else { T0 + late + g.range(1, 500) };
            let live = OLive { s: st, value: (held + bond) as u64, id: Some(w.rid()), op: op(95), daa: daa as u64 };
            (stated_void_shown(&w.lib, &live, &shown, &late_s, xk(sender), w.payer(sender, &f)).unwrap(), "late")
        } else {
            let q = Pointed { st, disputer: xk(g.pick(&keys)), point: g.range(0, 9) };
            let live = OLive { s: q, value: (held + 2 * bond) as u64, id: Some(w.rid()), op: op(96), daa: (st.last_dispute() + g.range(1, 300)) as u64 };
            (point_dismiss(&w.lib, &live, &point, xk(sender), w.payer(sender, &f)).unwrap(), "dismissed")
        };
        let sg = signed_as(&format!("{what} {case}: kind {kind}, bond {bond}"), &b, &w.keys, case % 5 == 0);
        let n = sg.tx.outputs.len();
        assert_eq!(sg.tx.outputs[1].value, (if dismiss { &point } else { &late_s }).value + ORACLE_FEE as u64, "{what} {case}: the copy its fee alone");
        let pay = |k: usize| (sg.tx.outputs[k].script_public_key.clone(), sg.tx.outputs[k].value as i64);
        if !dismiss {
            assert_eq!(pay(0), (hash_spk(&w.lib, &st.position), held), "late {case}: the object again, the bond less");
            let back = note_back(kind, bond);
            let half = (bond - back) / 2;
            assert_eq!(pay(n - 1), (p2pk_spk(&xk(sender)), half), "late {case}: the ender last");
            assert_eq!(pay(n - 2), (burn.clone(), void_burned(&st).max(viable)), "late {case}: the burn before it");
            assert_eq!(void_burned(&st), bond - back - half);
            if back > 0 {
                assert_eq!(pay(n - 3), (p2pk_spk(&st.stater_key), back), "late {case}: the note's coins back");
            }
        } else {
            assert_eq!(pay(0), (hash_spk(&w.lib, &st.marked(kpf_protocol::thin::MARKS_ALL).hash()), held + bond), "dismissed {case}: the statement again");
            let split = bond / 4 >= 10_000_000;
            let part = if split { bond / 4 } else { bond / 2 };
            assert_eq!(pay(n - 1), (p2pk_spk(&st.stater_key), part), "dismissed {case}: the stater last");
            assert_eq!(pay(n - 2), (burn.clone(), dismiss_burned(&st).max(viable)), "dismissed {case}: the burn before it");
            assert_eq!(dismiss_burned(&st), bond - part - if split { part } else { 0 });
            if split {
                assert_eq!(pay(n - 3), (p2pk_spk(&xk(sender)), part), "dismissed {case}: whoever dismissed it");
            }
        }
        most_storage = most_storage.max(sg.mass.storage);
        if bond == least && kind != 5 && kind != 8 && kind != 13 {
            least_storage = least_storage.max(sg.mass.storage);
        }
        if case % 4 == 0 {
            let mut t = b.clone();
            t.tx.outputs[n - 2].script_public_key = p2pk_spk(&xk(sender));
            assert!(!accepted(&t, &w.keys), "{what} {case}: the burn paid to the sender");
            let mut u = b.clone();
            u.tx.outputs.swap(n - 2, n - 1);
            assert!(!accepted(&u, &w.keys), "{what} {case}: the burn and the last output swapped");
        }
    }
    // Bonds no script asks (kinds 1 to 4 of 138 bytes, a rate on a pot of a few sompi): which a builder makes.
    let mut tiny = vec![];
    for bond in [1i64, 2, 3, 6, 1_000_000, 5_000_000, 10_000_000, 15_000_000, 19_999_999, NOTE_MIN] {
        let shown = vec![0x61u8; 171];
        let st = Statement { position: blake2b(&shown), dispute_period: 600, max_delay: 100, kind: 2, t0: T0, arg: [0x62; 32], outs: Outs::of(&[Out { key: true, to: xk(&w.f), value: KAS1 }]).unwrap(), bond, stater_key: xk(&w.w), held: KAS1 };
        let live = OLive { s: st, value: (KAS1 + bond) as u64, id: Some(w.rid()), op: op(97), daa: (T0 + 500) as u64 };
        let f = [fund(xk(&w.f), 98)];
        let late_ok = stated_void_shown(&w.lib, &live, &shown, &late_s, xk(&w.f), w.payer(&w.f, &f)).is_ok_and(|b| accepted(&b, &w.keys));
        let q = OLive { s: Pointed { st, disputer: xk(&w.c), point: 2 }, value: (KAS1 + 2 * bond) as u64, id: Some(w.rid()), op: op(99), daa: (st.last_dispute() + 5) as u64 };
        let dismiss_ok = point_dismiss(&w.lib, &q, &point, xk(&w.f), w.payer(&w.f, &f)).is_ok_and(|b| accepted(&b, &w.keys));
        tiny.push((bond, late_ok, dismiss_ok));
    }
    println!("r11: 260 late ends and 260 dismissals to the sompi; storage mass at the least bond {least_storage}, the most {most_storage} of 500,000; (bond, late end made and taken, dismissal made and taken): {tiny:?}");
    assert!(least_storage < 500_000 && most_storage < 500_000);
    // (Every bond a script of the default library asks, 0.2 KAS and up, is ended late and dismissed by the builders.)
    assert!(tiny.iter().filter(|t| t.0 >= NOTE_MIN).all(|t| t.1 && t.2));
}

/// Round 2, (1) and (3): T31-11 (medium, the tool). An entry is now of the last time of the grid before its coin
/// (`reserve_cmds::entry_t0`); with `--submit` and a node the funder first sends itself a coin when the chain is 10 to 20 DAA
/// past a time of the grid (`after_grid`), sees it (polled every 0.7 s), and builds the entry where the chain is no
/// more than 60 DAA past that time (`entry_t0`), and 70 (`enter_in_time`). Two acceptances (the coin, then the entry)
/// must then fit in one max delay of 100 DAA. Computed over acceptances of 30 to 50 DAA each: the share refused (run
/// again) and the share that lands late (`KpfStmtVoid`: the entry's whole bond lost, half to whoever ends it, half
/// burned), beside the same with the coin sent 30 to 20 DAA BEFORE a time of the grid.
// (Of the 171-byte family, moved to contracts/legacy/ on 7 December 2026.)
#[cfg(feature = "legacy")]
#[test]
fn t31_11_an_entry_of_the_grid_time_before_its_coin_is_often_refused_or_late() {
    let late = 100i64;
    let run = |send_at: i64| {
        let (mut cases, mut refused, mut landed_late, mut early) = (0i64, 0i64, 0i64, 0i64);
        for s in send_at..=send_at + 10 {
            for acc in [30i64, 35, 40, 45, 50] {
                for seen in [0i64, 2, 4, 7] {
                    for acc2 in [30i64, 35, 40, 45, 50] {
                        cases += 1;
                        // (The grid time is 0; the coin is sent at s and lands after acc; the entry is built 2 DAA
                        // after the coin is seen, and lands acc2 after.)
                        let coin = s + acc;
                        let now = coin + seen;
                        let t0 = (coin.min(now) - 10).div_euclid(100) * 100;
                        if t0 < 0 {
                            early += 1;
                            refused += 1;
                            continue;
                        }
                        if now - t0 > late - 40 || now + 2 - t0 > late - 30 {
                            refused += 1;
                            continue;
                        }
                        if now + 2 + acc2 - t0 > late {
                            landed_late += 1;
                        }
                    }
                }
            }
        }
        (cases, refused, landed_late, early)
    };
    let (c1, r1, l1, _) = run(10);
    let (c2, r2, l2, e2) = run(-30);
    println!("T31-11: coin sent 10-20 DAA after a grid time (as built): {r1} of {c1} refused, {l1} of {c1} land late; coin sent 30-20 DAA before one: {r2} of {c2} refused ({e2} of them landed before it), {l2} land late");
    // As it stands: refused a quarter of the time or more, and late at times.
    assert!(r1 * 4 > c1 && l1 > 0);
}
