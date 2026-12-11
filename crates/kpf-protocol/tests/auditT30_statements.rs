//! Review T30 (docs/DESIGN-STATEMENT-HARDENING.md) and step 1 of the whole design (docs/DESIGN-STEP1-HARDENING.md):
//! what a false statement that nobody disputes takes, at the engine. Every transaction is built, signed and run
//! through `verify::verify` (and, through `signed`, a sompi less at each output is refused). Harness copied from
//! `thin_withdraw.rs`.
//!
//! Turned round by step 1 (each now asserts the attack REFUSED when stated):
//! (i)   a lie on a position of a dispute period below 600 DAA (H1): `KpfStmtState` takes no statement on it;
//! (ii)  a stranger's withdrawal (kind 5): a withdrawal is its reserve's holder's;
//! (iv)  a stranger's step (kind 9): a step is the position's user's or its reserve's holder's (the founder's decision 5).
//!
//! Still asserting the defect (closed by step 4, the twin that holds a statement's outputs when stated):
//! (iii) a lie that asks nothing writes legs; a later leaving that is right by the rule takes them out;
//! (v)   a mark (13) whose note asks below nothing moves a leg's entry, and a right leaving takes the difference.
//!
//! Added by step 1: a stranger's call with false outputs and what it stakes after the floor (Z1); a statement off
//! the members' grid (Z2: the script's part was not built, so it is TAKEN: see the test); a lapse's burn (K1, K2,
//! Z8); each new refusal at its edge.

use kaspa_consensus_core::hashing::sighash::SigHashReusedValuesUnsync;
use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint, UtxoEntry};
use kaspa_consensus_core::Hash;
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::*;
use kpf_protocol::backed::{leg_entered, ALL, KIND_C_LEG_CLOSE, KIND_C_MARK, KIND_C_SPLIT, KIND_C_LIQUIDATE, KIND_C_WITHDRAW, KIND_C_TOK_OUT, KIND_C_TOK_SOLD};
use kpf_protocol::cross::{XLeg, XTerms};
use kpf_protocol::oracle_build::{OBuilt, OLive, OSigned};
use kpf_protocol::reserve::{reserve_sid, Left, MarkNote, Rest, Reserve, ReserveRow, KIND_CALL, NOTE_BACK, NOTE_MIN, RESERVE_CARRIER};
use kpf_protocol::state::LONG;
use kpf_protocol::thin::{Position, Out, Outs, Pointed, Statement, DISPUTE_MIN, KIND_RESERVE_WITHDRAW, ORACLE_FEE};
use kpf_protocol::thin_build::*;
use kpf_protocol::tx::{p2pk_spk, KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

const KAS1: i64 = 100_000_000;
/// A time of the members' grid (a multiple of 100 DAA), as every statement of the tool is after step 1.
const T0: i64 = 6_500;
const P10: i64 = 1_000_000_000;
const SEED: [u8; 32] = [0x5e; 32];
/// The least dispute period, as the fixtures of the default build have it after step 1.
const PERIOD: i64 = DISPUTE_MIN;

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
    for k in 0..b.tx.outputs.len() {
        if Some(k) == b.change || b.output_labels[k] == "filler" {
            continue;
        }
        let mut t = b.clone();
        t.tx.outputs[k].value -= 1;
        assert!(!accepted(&t, keys), "{what}: a sompi less at output {k} ({}) is accepted", b.output_labels[k]);
    }
    println!("{what}: {} bytes, fee {} sompi", sg.mass.size, sg.fee);
    sg
}
fn nth<T>(sg: &OSigned, i: usize, s: T, daa: u64) -> OLive<T> {
    let o = &sg.tx.outputs[i];
    OLive { s, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: i as u32 }, daa }
}
fn out_of(sg: &OSigned, spk: &kaspa_consensus_core::tx::ScriptPublicKey) -> (usize, u64) {
    let k = sg.tx.outputs.iter().position(|o| &o.script_public_key == spk).expect("the output");
    (k, sg.tx.outputs[k].value)
}
fn pays(sg: &OSigned, key: &[u8; 32], value: i64) -> bool {
    sg.tx.outputs.iter().any(|o| o.script_public_key == p2pk_spk(key) && o.value == value as u64)
}

/// The engine's log of one input, read for the most items the main and the alt stack held together before an
/// opcode (the engine holds 244). As `bilateral_step2.rs` measures the scripts of two.
#[derive(Default)]
struct Log {
    part: Vec<u8>,
    deepest: usize,
}

impl std::io::Write for Log {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.part.extend_from_slice(b);
        while let Some(i) = self.part.iter().position(|c| *c == b'\n') {
            let line: Vec<u8> = self.part.drain(..=i).collect();
            self.deepest = self.deepest.max(String::from_utf8_lossy(&line).matches("\"0x").count());
        }
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Input `i` of a signed transaction run in the engine with its log: whether it failed, and the deepest stack.
fn stack_of(sg: &OSigned, i: usize) -> (bool, usize) {
    use kaspa_txscript::{caches::Cache, covenants::CovenantsContext, EngineCtx, EngineFlags, TxScriptEngine};
    let entries: Vec<UtxoEntry> = sg.entries.clone();
    let populated = kaspa_consensus_core::tx::PopulatedTransaction::new(&sg.tx, entries.clone());
    let cov = CovenantsContext::from_tx(&populated).expect("the covenant context");
    let reused = SigHashReusedValuesUnsync::new();
    let cache = Cache::new(10_000);
    let mut log = Log::default();
    let failed = {
        let mut vm = TxScriptEngine::from_transaction_input_with_script_units_limit(&populated, &sg.tx.inputs[i], i, &entries[i], EngineCtx::new(&cache).with_reused(&reused).with_covenants_ctx(&cov), EngineFlags { sigop_script_units: 0u64.into() }, u64::MAX.into())
            .with_opcode_execution_log_buffer(&mut log);
        vm.execute().is_err()
    };
    (failed, log.deepest)
}

struct World {
    /// The reserve's holder (side B of the reserve-backed positions).
    c: Keypair,
    /// A user; in (ii) the stranger.
    w: Keypair,
    /// A third key: in (iv) the stranger.
    f: Keypair,
    /// The attacker of (i), (iii), (v).
    z: Keypair,
    keys: KeySet,
    markets: Vec<CMarket>,
    lib: [u8; 32],
    scripts: Vec<LibScript>,
    /// A registry's anchor: every position, reserve and note below is under its id.
    anchor: Anchor,
}

impl World {
    fn script(&self, name: &str) -> LibScript {
        self.scripts.iter().find(|s| s.s == name).cloned().unwrap_or_else(|| panic!("{name}"))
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
    /// A reserve of the registry: `held`, the owner `c`, a dispute period of `period`, a bond rate of 10 %, no leg,
    /// its id of the seed `seed`.
    fn reserve_of(&self, seed: [u8; 32], n: u8, held: i64, period: i64) -> OLive<Reserve> {
        let s = Reserve {
            t: self.terms(),
            rows: [ReserveRow::EMPTY; 4].into(),
            owner: xk(&self.c),
            held,
            cooldown: 0,
            dispute_period: period,
            bond_bps: 1_000,
            sid: [0; 32],
            basis: 0,
            called: 0,
            owed: 0,
            claims: Default::default(),
            root: Reserve::root_opened(),
            dgross: 0,
        }
        .seeded(&seed, &self.committee());
        OLive { s, value: (s.held + RESERVE_CARRIER) as u64, id: Some(self.rid()), op: op(n), daa: 6_100 }
    }
    /// The reserve of the tests: 100 KAS, the least dispute period.
    fn reserve(&self, seed: [u8; 32], n: u8) -> OLive<Reserve> {
        self.reserve_of(seed, n, 100 * KAS1, PERIOD)
    }
    /// A reserve-backed position of `user` under `shard` (made by hand, as the tests of `thin_draw` make theirs), of the
    /// reserve's periods.
    fn cov(&self, reserve: &OLive<Reserve>, user: &Keypair, legs: &[XLeg], coins: i64, n: u8) -> OLive<Position> {
        let s = Position { t: self.terms(), legs: legs.to_vec(), a_key: xk(user), b_key: xk(&self.c), a_margin: coins, b_margin: 0, cooldown: 0, dispute_period: reserve.s.dispute_period, bond_bps: 1_000, a_counter_margin: legs.len() as i64, b_counter_margin: 0, reserve: Some(reserve.s.sid) };
        OLive { s, value: coins as u64, id: reserve.id, op: op(n), daa: 6_100 }
    }
    /// A futures leg of market `i` as it stands in a reserve-backed position (entered at time 0).
    fn leg(&self, i: usize, units: i64, entry: i64) -> XLeg {
        let m = &self.markets[i];
        let l = XLeg { market: m.id(), committee: m.committee_id, scale: m.p.scale, price_max: m.p.price_max, size: units * m.p.scale, dir: LONG, entry };
        leg_entered(&l, 0)
    }
    /// `KpfStmtState.state` of `st` on the position, built (nothing checked) for its stater.
    fn state_built(&self, pos: &OLive<Position>, st: &Statement, said: &[u8], who: &Keypair) -> OBuilt {
        let f = [fund(xk(who), 34)];
        position_state(&self.lib, pos, &self.script("KpfStmtState"), st, said, self.payer(who, &f)).unwrap()
    }
    /// `KpfStmtState.state` of `st` on the position, signed by its stater, landed at `node daa`.
    fn stated(&self, what: &str, pos: &OLive<Position>, st: &Statement, said: &[u8], who: &Keypair, daa: u64) -> OLive<Statement> {
        let sg = signed(what, &self.state_built(pos, st, said, who), &self.keys);
        nth(&sg, 0, *st, daa)
    }
    /// `KpfStmtState.state` of `st` on the reserve, built (nothing checked) for its stater.
    fn reserve_state_built(&self, reserve: &OLive<Reserve>, st: &Statement, said: &[u8], who: &Keypair) -> OBuilt {
        let f = [fund(xk(who), 31)];
        let s = &reserve.s;
        state_raw(&self.lib, reserve, &s.fixed_hash(), &s.moving(), st, said, s.form(), &self.script("KpfStmtState"), self.payer(who, &f)).unwrap()
    }
    /// The owner's withdrawal of all the reserve holds above its requirement, at `t0`: its statement and its bytes (the
    /// model's: nothing checked, so that it is made at any period).
    fn draw_of(&self, reserve: &OLive<Reserve>, t0: i64) -> (Statement, Vec<u8>) {
        let s = reserve.s;
        let prices = [P10, 0, 0, 0];
        let (st, d) = s.draw(s.draw_max(prices), prices, t0, reserve.value as i64).expect("the owner's withdrawal");
        (st, s.traced(&d, false).expect("a trace").said())
    }
    /// `KpfStmtApply`: nobody disputed it.
    fn settled(&self, what: &str, live: &OLive<Statement>, who: &Keypair) -> OSigned {
        let f = [fund(xk(who), 35)];
        let b = stated_apply(&self.lib, live, &self.script("KpfStmtApply"), self.payer(who, &f)).unwrap();
        signed(what, &b, &self.keys)
    }
    /// `KpfResApplyLeft` / `KpfResApplyLeftMany`: the note applied to the reserve.
    fn left(&self, what: &str, reserve: &OLive<Reserve>, note: &OLive<Left>, who: &Keypair) -> (OSigned, Reserve, Option<Rest>) {
        let f = [fund(xk(who), 36)];
        let (b, next, rest) = apply_left(&self.lib, reserve, note, &self.script(left_script_on(&reserve.s, note.s.legs.len())), self.payer(who, &f)).unwrap();
        (signed(what, &b, &self.keys), next, rest)
    }
}

fn world() -> World {
    let (c, w, f, z) = (kp(2), kp(3), kp(9), kp(7));
    let mut keys = KeySet::new();
    for k in [&c, &w, &f, &z] {
        keys.add_keypair(*k);
    }
    let rid = Hash::from_bytes([0x52; 32]);
    let mut markets: Vec<CMarket> = (0..4u8).map(|i| CMarket::testnet(rid.as_bytes(), [0xc0 + i; 32])).collect();
    markets.sort_by_key(|m| kpf_protocol::ledger::Key::futures(m.id()).numbers());
    let funds = if cfg!(feature = "legacy") { vec![fund(xk(&f), 200), fund(xk(&f), 251)] } else { vec![fund(xk(&f), 200)] };
    let (g, lib) = lib_genesis(1, 10 * KAS1 as u64, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).unwrap();
    let gs = g.sign(&keys).expect("genesis");
    let scripts = lib_scripts(&gs.tx, 6_000);
    let rf = vec![fund(xk(&z), 0x77)];
    let (rg, _) = registry_genesis(&lib, 2, KAS1 as u64, Payer { funds: &rf, change_to: xk(&z), rate: MIN_FEE_RATE }).unwrap();
    let rs = rg.sign(&keys).expect("a registry's genesis");
    assert!(kpf_protocol::verify::verify(&rs.tx, &rs.entries).is_ok());
    let anchor = registry_anchors(&rs.tx, &lib, 6_000).remove(0);
    World { c, w, f, z, keys, markets, lib, scripts, anchor }
}

/// What a reserve-backed position's statement shows where nothing reads it unless it is disputed: two numbers, a chain, a
/// head, no row (80 bytes; `KpfStmtState` checks only the length).
fn blank_said() -> Vec<u8> {
    vec![0u8; 80]
}

/// A statement of `kind` by `claimer` on the position, with the outputs `outs` and the bytes `said`, at the position's
/// own bond, period and max delay (what `position_state` holds a statement to), at the time `t0`.
fn lie(pos: &OLive<Position>, kind: i64, said: &[u8], outs: Outs, stater_key: &Keypair, t0: i64) -> Statement {
    let a = &pos.s;
    let amount = kpf_protocol::state::int8(&said[..8]);
    Statement { position: a.hash(), dispute_period: a.dispute_period, max_delay: a.t.late_daa, kind, t0, arg: blake2b(said), outs, bond: a.c_bond_for(kind, amount), stater_key: xk(stater_key), held: pos.value as i64 }
}

// ---------------------------------------------------------------- (i)

/// TURNED ROUND (H1; X15 i). A position of the attacker's own, opened under the registry with a reserve id of a seed of
/// its own (it signs as user AND as clearing party: `KpfBackedOpen` asks no reserve to exist, and step 1 leaves it so: the
/// tool's `position open` refuses below 600 DAA; such a position names no reserve that can exist, so it takes no leg, and
/// its user ends it at will by `KpfBackedCloseEmpty`). A take (kind 7) stated on it writes a note naming ANOTHER reserve S2 of
/// the registry. With a dispute period of nothing, or of 599 DAA, `KpfStmtState` now REFUSES the statement. At 600 the
/// same lie is taken, and stands a period: a watch of the whole registry disputes it within t0 + max delay + 600.
#[test]
fn i_a_position_of_a_dispute_period_below_600_takes_no_statement() {
    let w = world();
    // S2: an honest reserve of the registry, 100 KAS; an honest user is long 10 units of market 0 in it.
    let honest = w.leg(0, 10, P10);
    let s2 = {
        let x = w.reserve([0x22; 32], 12);
        OLive { s: x.s.booked(&honest).unwrap(), ..x }
    };
    let own_seed = [0xa5; 32];
    // The attacker's position: 1 KAS, no leg, bond rate 0 (the bond is then a note's least, 0.2 KAS), the period said.
    let position_of = |period: i64| {
        let mut a = Position { t: w.terms(), legs: vec![], a_key: xk(&w.z), b_key: xk(&w.z), a_margin: KAS1, b_margin: 0, cooldown: 0, dispute_period: period, bond_bps: 0, a_counter_margin: 0, b_counter_margin: 0, reserve: None };
        a.reserve = Some(reserve_sid(&own_seed, &w.committee(), &a.terms(), &a.periods()));
        a
    };
    let f = [fund(xk(&w.z), 40)];
    let a0 = position_of(0);
    assert_ne!(a0.reserve, Some(s2.s.sid));
    // (Review IR8-3: `KpfBackedOpen` refuses a dispute period of nothing, by the builder and at the engine. One of a
    // block is opened, and the statements below are on positions shown as if they stood.)
    assert!(position_open(&w.lib, &w.anchor, &w.script("KpfBackedOpen"), &a0, own_seed, w.committee(), w.payer(&w.z, &f)).is_err(), "(i) the builder refuses a period of nothing");
    assert!(!accepted(&position_open_as(&w.lib, &w.anchor, &w.script("KpfBackedOpen"), &a0, own_seed, w.committee(), w.payer(&w.z, &f)).unwrap(), &w.keys), "(i) KpfBackedOpen refuses a period of nothing");
    let a1 = position_of(1);
    let ob = position_open(&w.lib, &w.anchor, &w.script("KpfBackedOpen"), &a1, own_seed, w.committee(), w.payer(&w.z, &f)).unwrap();
    let opened = signed("(i) the attacker's position opened: period 1, its own sid, it signs as both keys", &ob, &w.keys);
    let (k, _) = out_of(&opened, &hash_spk(&w.lib, &a1.hash()));
    let live0 = nth(&opened, k, a1.clone(), 6_200);
    assert_eq!(live0.id, s2.id, "the position is under the registry's id, as S2 is");

    // The lie: the position as it is, and a note to S2 of a leg of S2's market asking 150 KAS (S2 holds 100).
    let note = Left { sid: s2.s.sid, legs: vec![w.leg(0, 10, P10)], key: xk(&w.z), asked: 150 * KAS1 };
    let lie_on = |period: i64| {
        let a = position_of(period);
        let pos = OLive { s: a.clone(), ..live0.clone() };
        let outs = Outs::with_notes(&[(Out { key: false, to: a.hash(), value: KAS1 }, false), (Out { key: false, to: note.hash(), value: NOTE_MIN }, true)]).unwrap();
        let st = lie(&pos, KIND_C_WITHDRAW, &blank_said(), outs, &w.z, T0);
        assert_eq!((st.bond, st.dispute_period), (NOTE_MIN, period), "bond 0.2 KAS, the period said");
        (pos, st)
    };
    for period in [0, 1, PERIOD - 1] {
        let (pos, st) = lie_on(period);
        assert!(!accepted(&w.state_built(&pos, &st, &blank_said(), &w.z), &w.keys), "(i) REFUSED: a statement on a position of a dispute period of {period} DAA");
    }
    // At 600 the lie is taken when stated, and stands a period: a dispute lands up to its last time.
    let (pos, st) = lie_on(PERIOD);
    let live = w.stated("(i) the same lie on a position of 600 DAA: taken when stated", &pos, &st, &blank_said(), &w.z, (T0 + st.max_delay) as u64);
    assert_eq!(st.last_dispute(), T0 + st.max_delay + PERIOD);
    let fd = [fund(xk(&w.f), 41)];
    let (pb, _) = point_dispute(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.f), 0, w.payer(&w.f, &fd)).expect("a dispute in time");
    signed("(i) a watch disputes it: it landed before its last time to dispute", &pb, &w.keys);
    println!("(i) refused at 0, 1 and 599 DAA; at 600 the lie stands {} DAA after t0 (the max delay and the period) for a watch of the whole registry, bond 0.2 KAS", st.last_dispute() - T0);
}

// ---------------------------------------------------------------- (ii)

/// TURNED ROUND (X15 ii). A withdrawal (kind 5) stated by a stranger's key: `KpfStmtState` now holds a withdrawal's stater to the
/// reserve's first key, its owner. Both lies of the review (all it holds to the stranger; the reserve written with the
/// stranger as its owner) are REFUSED when stated; the owner's own statement of the same bytes is taken (what an
/// owner's withdrawal may write is step 4's: the twin).
#[test]
fn ii_a_strangers_draw_is_refused_when_stated() {
    let w = world();
    let s0 = w.reserve(SEED, 12);
    let reserve = OLive { s: s0.s.booked(&w.leg(0, 10, P10)).unwrap(), ..s0 };
    let s = reserve.s;
    // The owner's withdrawal, for its bytes and its bond.
    let (st, said) = w.draw_of(&reserve, T0);
    assert_eq!(st.bond, 10 * KAS1);
    // All it holds, to the stranger; or the reserve written as the stranger's.
    let all = Outs::of(&[Out { key: false, to: s.drawn(s.held, T0).hash(), value: reserve.value as i64 - s.held }, Out { key: true, to: xk(&w.w), value: s.held }]).unwrap();
    let mine = Reserve { owner: xk(&w.w), ..s };
    let took = Outs::of(&[Out { key: false, to: mine.hash(), value: reserve.value as i64 }]).unwrap();
    for (what, outs) in [("all it holds to the stranger", all), ("the reserve written as the stranger's", took)] {
        let by_stranger = Statement { stater_key: xk(&w.w), outs, ..st };
        assert!(!accepted(&w.reserve_state_built(&reserve, &by_stranger, &said, &w.w), &w.keys), "(ii) REFUSED: a stranger's withdrawal: {what}");
        let by_owner = Statement { stater_key: xk(&w.c), outs, ..st };
        assert!(accepted(&w.reserve_state_built(&reserve, &by_owner, &said, &w.c), &w.keys), "(ii) the owner's statement of the same bytes is taken: {what}");
    }
    println!("(ii) refused when stated: a stranger's withdrawal of all the reserve holds, and one that writes the reserve as the stranger's");
}

// ---------------------------------------------------------------- (iii)

/// DEFECT KEPT (H3; X15 iii; closed by step 4: the position folded from its legs shown, the twin). Laundering.
/// Statement 1 (the user's withdrawal, kind 7, asking nothing of the reserve) writes the position with a leg nobody entered:
/// long 10 units of market 0 entered at 1 KAS. Statement 2 is the leaving of that leg, right by the rule at the price
/// of 10: the model and `KpfBackedAnswerWithdrawClose` answer it right. The reserve pays. After step 1 statement 1 is the user's own (it is),
/// and stands 600 DAA: a watch of the whole registry that rebuilds it disputes its end (it is wrong: point 0).
#[test]
fn iii_a_lie_that_asks_nothing_writes_a_leg_and_a_right_leaving_takes_it_out() {
    let w = world();
    let s0 = w.reserve(SEED, 12);
    // Another user is long 10 units of market 0: the row has the gross the attacker's note needs.
    let reserve = OLive { s: s0.s.booked(&w.leg(0, 10, P10)).unwrap(), ..s0 };
    let pos = w.cov(&reserve, &w.z, &[], KAS1, 80);
    // Statement 1: the rule's bytes of a withdrawal of 0.8 KAS, and outputs of its own: the position with the leg.
    let fake = Position { legs: vec![w.leg(0, 10, P10 / 10)], a_counter_margin: 1, ..pos.s.clone() };
    let (st0, s0said, _) = pos.s.c_state(KIND_C_WITHDRAW, KAS1 - NOTE_MIN, 0, &[], T0, pos.value as i64, xk(&w.z)).unwrap();
    let st = Statement { outs: Outs::of(&[Out { key: false, to: fake.hash(), value: KAS1 }]).unwrap(), ..st0 };
    assert_eq!((st.bond, st.dispute_period), (NOTE_MIN, PERIOD));
    assert_eq!(pos.s.c_wrong_point(KIND_C_WITHDRAW, &s0said, &st.stater_key, &st.outs, pos.value as i64, T0, &[]), Some(0), "statement 1 is wrong: disputed in time, it loses 0.2 KAS");
    // (Stated at T0, landed 10 DAA after; settled once its period stood: 600 DAA later.)
    let live = w.stated("(iii) statement 1: a withdrawal that writes a leg", &pos, &st, &s0said.said(), &w.z, (T0 + 10) as u64);
    let sg = w.settled("(iii) statement 1 applied, its period stood", &live, &w.z);
    let faked = nth(&sg, 0, fake.clone(), (T0 + 10 + PERIOD + 10) as u64);
    // Statement 2: the leaving of every leg at 10, by the rule, at the next grid time after the position landed.
    let t2 = T0 + 700;
    let f = [fund(xk(&w.z), 42)];
    let (b, st2, s2said, o) = backed_state(&w.lib, &faked, &w.script("KpfStmtState"), KIND_C_LEG_CLOSE, 0, ALL, &[P10], t2, xk(&w.z), w.payer(&w.z, &f)).unwrap();
    assert_eq!(faked.s.c_wrong_point(KIND_C_LEG_CLOSE, &s2said, &st2.stater_key, &st2.outs, faked.value as i64, t2, &[P10]), None, "statement 2 is the rule's");
    let live2 = nth(&signed("(iii) statement 2: the leaving, right by the rule", &b, &w.keys), 0, st2, (t2 + 10) as u64);
    // (Disputed, its end is answered right: a watcher that disputes it loses its bond.)
    {
        let fw = [fund(xk(&w.w), 43)];
        let (pb, q) = point_dispute(&w.lib, &live2, &w.script("KpfStmtDisputePoint"), xk(&w.w), 0, w.payer(&w.w, &fw)).unwrap();
        let ps = signed("(iii) statement 2 disputed", &pb, &w.keys);
        let ql: OLive<Pointed> = nth(&ps, 0, q, (t2 + 20) as u64);
        let (eb, right) = backed_answer_withdraw_close(&w.lib, &ql, &faked.s, &s2said, &w.script("KpfBackedAnswerWithdrawClose"), xk(&w.w), w.payer(&w.w, &fw), None).unwrap();
        assert!(right, "statement 2's end is answered right");
        signed("(iii) statement 2's end answered right", &eb, &w.keys);
    }
    let sg2 = w.settled("(iii) statement 2 applied", &live2, &w.z);
    let note = o.note.clone().unwrap();
    assert_eq!(note.asked, 89 * KAS1, "a gain of 90 less 1 % of the 100 the leg is worth");
    let (k, _) = out_of(&sg2, &hash_spk(&w.lib, &note.hash()));
    let (ap, next, rest) = w.left("(iii) the reserve pays the laundered leg", &reserve, &nth(&sg2, k, note.clone(), (t2 + 10 + PERIOD + 20) as u64), &w.z);
    assert!(pays(&ap, &xk(&w.z), 89 * KAS1 + NOTE_BACK), "89 KAS of the reserve's, and the note's 5 of the attacker's own bond");
    assert_eq!((next.held, rest), (11 * KAS1, None));
    println!("(iii) STILL TAKEN after step 1 (step 4 closes it): 89 KAS for bonds of 0.2 and 5.2 KAS, all given back; statement 1 is wrong and stood {} DAA for a watch", st.lateness() + PERIOD);
}

// ---------------------------------------------------------------- (iv)

/// TURNED ROUND (X15 iv; the founder's decision 5). The cheapest lie: a step (kind 9) by a stranger on a user's
/// position of 2 KAS (a bond of 0.2 KAS). Its first entry pays the position's coins to the stranger; its second is a
/// note of the user's own leg to the position's reserve asking all the reserve holds. `KpfStmtState` now takes a step from
/// the position's user or its second key (the reserve's holder, as `KpfBackedOpenLeg` holds it) alone: the stranger's is
/// REFUSED when stated. The same lie by the owner is taken, and stands the position's period (its outputs are step 4's).
#[test]
fn iv_a_strangers_step_is_refused_when_stated() {
    let w = world();
    let s0 = w.reserve(SEED, 12);
    let leg = w.leg(0, 1, P10);
    let reserve = OLive { s: s0.s.booked(&leg).unwrap(), ..s0 };
    let pos = w.cov(&reserve, &w.w, &[leg], 2 * KAS1, 81);
    let note = Left { sid: reserve.s.sid, legs: vec![leg], key: xk(&w.f), asked: reserve.s.held };
    let outs = Outs::with_notes(&[(Out { key: true, to: xk(&w.f), value: 2 * KAS1 }, false), (Out { key: false, to: note.hash(), value: NOTE_MIN }, true)]).unwrap();
    let st = lie(&pos, KIND_C_LIQUIDATE, &blank_said(), outs, &w.f, T0);
    assert_eq!(st.bond, NOTE_MIN);
    assert!(!accepted(&w.state_built(&pos, &st, &blank_said(), &w.f), &w.keys), "(iv) REFUSED: a stranger's step");
    // The owner's step of the same outputs: taken when stated, and settled where nobody disputes it in 600 DAA.
    let by_owner = Statement { stater_key: xk(&w.c), ..st };
    let live = w.stated("(iv) the reserve's holder's step of the same outputs: taken", &pos, &by_owner, &blank_said(), &w.c, (T0 + 10) as u64);
    let sg = w.settled("(iv) the owner's step applied, nobody disputed it in its period", &live, &w.c);
    assert!(pays(&sg, &xk(&w.f), 2 * KAS1), "what an undisputed step pays is what it says (step 4)");
    println!("(iv) refused when stated: a stranger's step. The owner's or the user's own false step stands {} DAA (step 4 holds its outputs)", by_owner.lateness() + PERIOD);
}

// ---------------------------------------------------------------- (v): the paper's (b) shape, at the engine

/// DEFECT KEPT (H3; closed by step 4: the twin refuses a mark whose ask is not above nothing). A mark (kind 13)
/// whose outputs keep every line of the paper's table for a reserve-backed position's kinds: keys, reserve, terms, periods,
/// rate, time, count; the legs the legs shown with the marked one at the price said; the coins as before; no debt;
/// the note of the position's own reserve, kind 13 and user, with what it asks in clear: below nothing (-90 KAS), so
/// the paper's T is 0 and the bond is the rule's. The note asks below nothing and `KpfResApplyMark` applies none such,
/// so the reserve's books keep the old entry. A later leaving, right by the rule, is asked from the price said. After
/// step 1 the mark is the user's own (it is), and stands 600 DAA.
#[test]
fn v_a_mark_below_nothing_fits_the_papers_shape_and_a_right_leaving_launders_it() {
    let w = world();
    let s0 = w.reserve(SEED, 12);
    let leg = w.leg(0, 10, P10);
    let reserve = OLive { s: s0.s.booked(&leg).unwrap(), ..s0 };
    let pos = w.cov(&reserve, &w.z, &[leg], 5 * KAS1, 82);
    let low = P10 / 10;
    let marked = Position { legs: vec![XLeg { entry: low, ..leg }], ..pos.s.clone() };
    let mark = MarkNote { sid: reserve.s.sid, leg, entry: low, key: xk(&w.z), asked: -90 * KAS1 };
    // (b)'s lines, one by one.
    let (x, y) = (&pos.s, &marked);
    assert!(x.a_key == y.a_key && x.b_key == y.b_key && x.reserve == y.reserve && x.t == y.t && x.dispute_period == y.dispute_period && x.bond_bps == y.bond_bps && x.cooldown == y.cooldown);
    assert!(y.a_counter_margin == x.a_counter_margin && y.a_margin <= x.a_margin && y.b_margin >= 0 && y.legs.len() == x.legs.len());
    assert!(mark.sid == x.reserve.unwrap() && mark.key == x.a_key && mark.asked == (low - leg.entry) * 10);
    let t_paper = mark.asked.max(0);
    assert_eq!(t_paper, 0, "the paper's T: the note's ask above nothing, no debt lowered, no withdrawal");
    let outs = Outs::with_notes(&[(Out { key: false, to: marked.hash(), value: 5 * KAS1 }, false), (Out { key: false, to: mark.hash(), value: NOTE_MIN }, true)]).unwrap();
    let st = lie(&pos, KIND_C_MARK, &blank_said(), outs, &w.z, T0);
    assert_eq!(st.bond, KAS1 / 2 + NOTE_BACK, "the rule's bond and NOTE_BACK: the paper's T/10 adds nothing");
    let live = w.stated("(v) a mark below nothing stated", &pos, &st, &blank_said(), &w.z, (T0 + 10) as u64);
    let sg = w.settled("(v) the mark applied, its period stood", &live, &w.z);
    let after = nth(&sg, 0, marked.clone(), (T0 + 10 + PERIOD + 10) as u64);
    let (k, _) = out_of(&sg, &hash_spk(&w.lib, &mark.hash()));
    let f = [fund(xk(&w.z), 44)];
    assert!(apply_mark(&w.lib, &reserve, &nth(&sg, k, mark, after.daa), &w.script("KpfResApplyMark"), w.payer(&w.z, &f)).is_err(), "no script applies a mark that asks below nothing");
    // The leaving at the true price, 10 (the leg's true gain: nothing), at the next grid time.
    let t2 = T0 + 700;
    let (b, st2, s2said, o) = backed_state(&w.lib, &after, &w.script("KpfStmtState"), KIND_C_LEG_CLOSE, 0, ALL, &[P10], t2, xk(&w.z), w.payer(&w.z, &f)).unwrap();
    assert_eq!(after.s.c_wrong_point(KIND_C_LEG_CLOSE, &s2said, &st2.stater_key, &st2.outs, after.value as i64, t2, &[P10]), None, "the leaving is the rule's");
    let live2 = nth(&signed("(v) the leaving stated", &b, &w.keys), 0, st2, (t2 + 10) as u64);
    let sg2 = w.settled("(v) the leaving applied", &live2, &w.z);
    let note = o.note.clone().unwrap();
    let (k, _) = out_of(&sg2, &hash_spk(&w.lib, &note.hash()));
    let (ap, next, _) = w.left("(v) the reserve pays the marked leg's false gain", &reserve, &nth(&sg2, k, note.clone(), (t2 + 10 + PERIOD + 20) as u64), &w.z);
    assert_eq!(note.asked, 89 * KAS1);
    assert!(pays(&ap, &xk(&w.z), 89 * KAS1 + NOTE_BACK));
    assert_eq!(next.held, 11 * KAS1);
    // The user kept its 5 KAS: the position ends paying them (the leaving of every leg).
    assert_eq!(o.paid, 5 * KAS1);
    println!("(v) STILL TAKEN after step 1 (step 4 closes it): 89 KAS of a leg that gained nothing, for a mark whose T by the paper's sum is 0 (bond 0.5 + 5); the mark stood {} DAA for a watch", st.lateness() + PERIOD);
}

// ---------------------------------------------------------------- (vi): a stranger's call (Z1)

/// NARROWED, NOT CLOSED (Z1; H4's floor). A call (kind 11) stays anyone's: a stranger states one whose outputs pay
/// it all the reserve holds, and nobody disputes it within the reserve's period: applied as stated. What it stakes is now
/// no less than a hundredth of what the reserve holds, whatever the cap of a hundred keeper's fees (10 KAS on the
/// testnet's terms): the floor wins over the cap, so the stake grows with what a false call can take.
#[test]
fn vi_a_strangers_call_with_false_outputs_stakes_a_hundredth_of_the_reserve() {
    let w = world();
    let cap = 100 * w.terms().keeper_fee_min;
    assert_eq!(cap, 10 * KAS1);
    for (n, held) in [(60u8, 100 * KAS1), (61, 1_000 * KAS1), (62, 5_000 * KAS1), (63, 20_000 * KAS1)] {
        let reserve = w.reserve_of(SEED, n, held, PERIOD);
        let s = reserve.s;
        let want = (held / 10).min(cap).max(held / 100).max(NOTE_MIN);
        assert_eq!(s.call_bond(), want, "the model's bond of a call on a reserve of {held}");
        let (dst, said) = w.draw_of(&reserve, T0);
        let outs = Outs::of(&[Out { key: true, to: xk(&w.w), value: reserve.value as i64 }]).unwrap();
        let call = Statement { kind: KIND_CALL, bond: want, stater_key: xk(&w.w), outs, ..dst };
        let sg = signed(&format!("(vi) a stranger's false call on a reserve of {} KAS", held / KAS1), &w.reserve_state_built(&reserve, &call, &said, &w.w), &w.keys);
        // (At the cap's bond alone, where the floor is above it, the statement is not the script's: refused.)
        if want > cap {
            let low = Statement { bond: cap, ..call };
            assert!(!accepted(&w.reserve_state_built(&reserve, &low, &said, &w.w), &w.keys), "a call at the cap's bond on a reserve of {held} is refused: the floor wins");
        }
        // Nobody disputes it: applied as stated, the stranger has all of it and its bond back.
        let live = nth(&sg, 0, call, (T0 + 10) as u64);
        let ap = w.settled("(vi) the false call applied, nobody disputed it", &live, &w.w);
        assert!(pays(&ap, &xk(&w.w), reserve.value as i64) && pays(&ap, &xk(&w.w), want), "what it says, and its bond back");
        println!("(vi) a reserve of {} KAS: a stranger's false call stakes {} KAS ({:.2} % of what it takes), and stands {} DAA for the owner to dispute", held / KAS1, want as f64 / KAS1 as f64, 100.0 * want as f64 / reserve.value as f64, call.lateness() + PERIOD);
    }
}

// ---------------------------------------------------------------- (vii): the members' grid (Z2)

/// CLOSED (Z2), turned round after review T31 settled the stop (docs/DESIGN-STEP1-HARDENING.md, "T31's findings
/// corrected"): `KpfStmtState` holds a statement's time to the members' grid, a constant of 100 DAA in the script
/// (`require(t0 % GRID == 0)`). Where this asserted the defect (a statement off the grid TAKEN: a point of its price
/// answered by no citation where the members sign the grid alone), the owner's withdrawal is now taken at T0 and T0 + 100
/// and refused at T0 + 1, T0 + 37 and T0 + 99; the model refuses the same (`Reserve::draw`).
#[test]
fn vii_a_statement_off_the_grid_is_refused_by_the_script() {
    let w = world();
    let reserve = w.reserve(SEED, 12);
    let (st, said) = w.draw_of(&reserve, T0);
    for t0 in [T0, T0 + 1, T0 + 37, T0 + 99, T0 + 100] {
        let on = t0 % kpf_protocol::thin::GRID == 0;
        assert_eq!(accepted(&w.reserve_state_built(&reserve, &Statement { t0, ..st }, &said, &w.c), &w.keys), on, "the owner's withdrawal at {t0}");
        assert_eq!(reserve.s.draw(reserve.s.draw_max([P10, 0, 0, 0]), [P10, 0, 0, 0], t0, reserve.value as i64).is_ok(), on, "the model, at {t0}");
    }
    println!("(vii) CLOSED: withdraws stated at t0 = {} and {} are taken, at {}, {} and {} refused: the script holds a time to the grid", T0, T0 + 100, T0 + 1, T0 + 37, T0 + 99);
}

// ---------------------------------------------------------------- (viii): the lapse burns (K1, K2, Z8)

/// CLOSED (K1's pool half; Z8). A disputed price point nobody answers lapses at the stater's cost: the disputer has
/// its bond and half of the stater's (less what a note would have held, which goes back), and the other half is now
/// BURNED, at an output of the burn script before the disputer's. The copy gains only the operation's fee: no pool
/// pays the committee's members for a silence; a sompi less at the burn is refused, so no sender takes it as a fee;
/// the half paid to anyone else is refused.
#[test]
fn viii_a_lapsed_points_other_half_is_burned_and_no_pool_or_fee_takes_it() {
    let w = world();
    let burn = kpf_protocol::lock::burn_spk();
    let point = w.script("KpfStmtDisputePoint");
    // A withdrawal (kind 5): no note's coins in its bond. A leaving (kind 8): 5 KAS of them, back to the stater.
    let reserve = w.reserve(SEED, 12);
    let (dst, dsaid) = w.draw_of(&reserve, T0);
    let dsg = signed("(viii) the owner's withdrawal", &w.reserve_state_built(&reserve, &dst, &dsaid, &w.c), &w.keys);
    let leg = w.leg(0, 10, P10);
    let pos = w.cov(&w.reserve(SEED, 13), &w.w, &[leg], 5 * KAS1, 83);
    let f = [fund(xk(&w.w), 45)];
    let (lb, lst, _, _) = backed_state(&w.lib, &pos, &w.script("KpfStmtState"), KIND_C_LEG_CLOSE, 0, ALL, &[P10], T0, xk(&w.w), w.payer(&w.w, &f)).unwrap();
    let lsg = signed("(viii) the user's leaving", &lb, &w.keys);
    for (what, sg, st, at) in [("a withdrawal's price of row 1", &dsg, dst, 5i64), ("a leaving's price of leg 1", &lsg, lst, 2)] {
        let live = nth(sg, 0, st, (T0 + 10) as u64);
        let fd = [fund(xk(&w.f), 46)];
        let (pb, q) = point_dispute(&w.lib, &live, &point, xk(&w.f), at, w.payer(&w.f, &fd)).unwrap();
        let ps = signed(&format!("(viii) {what} disputed"), &pb, &w.keys);
        let ql = nth(&ps, 0, q, (T0 + 20) as u64);
        let b = point_lapse(&w.lib, &ql, &point, w.payer(&w.f, &fd)).unwrap();
        let ls = signed(&format!("(viii) {what} lapsed: nobody answered in its period"), &b, &w.keys);
        let back = kpf_protocol::reserve::note_back(st.kind, st.bond);
        let half = (st.bond - back) / 2;
        let burned = lapse_burned(&st);
        assert_eq!(burned, st.bond - back - half);
        let n = ls.tx.outputs.len();
        assert_eq!((ls.tx.outputs[n - 2].script_public_key.clone(), ls.tx.outputs[n - 2].value), (burn.clone(), burned as u64), "the burn at the output before the disputer's");
        assert!(pays(&ls, &xk(&w.f), st.bond + half), "the disputer: its bond and half of the stater's");
        if back > 0 {
            assert!(pays(&ls, &st.stater_key, back), "what the note would have held, back to the stater");
        }
        assert_eq!(ls.tx.outputs[1].value, point.value + ORACLE_FEE as u64, "the copy gains the operation's fee and nothing of the bond: no pool");
        // The half paid to the sender's key in place of the burn: refused.
        let mut t = b.clone();
        let k = t.tx.outputs.iter().position(|o| o.script_public_key == burn).expect("the burn");
        t.tx.outputs[k].script_public_key = p2pk_spk(&xk(&w.f));
        assert!(!accepted(&t, &w.keys), "{what}: the burned half to the sender is refused");
        // (A sompi less at the burn, left to the fee, is refused: `signed` tried it above.)
        println!("(viii) {what}: bond {} KAS; the disputer {} KAS, burned {} KAS, back to the stater {} KAS; the copy +{} sompi", st.bond as f64 / KAS1 as f64, (st.bond + half) as f64 / KAS1 as f64, burned as f64 / KAS1 as f64, back as f64 / KAS1 as f64, ORACLE_FEE);
    }
}

// ---------------------------------------------------------------- (ix): the least dispute period at its edge

/// CLOSED (H1; Z12): `KpfStmtState` takes no statement on an object of a dispute period of 599 DAA and takes one at
/// 600, of a position and of a reserve; `KpfResOpen` opens no reserve of 599 and opens one of 600.
#[test]
fn ix_the_least_dispute_period_at_its_edge() {
    let w = world();
    for period in [PERIOD - 1, PERIOD] {
        // A reserve-backed position: its user's withdrawal of nothing, the rule's.
        let reserve = w.reserve_of(SEED, 12, 100 * KAS1, period);
        let pos = w.cov(&reserve, &w.w, &[], 5 * KAS1, 84);
        let (st, said, _) = pos.s.c_state(KIND_C_WITHDRAW, KAS1, 0, &[], T0, pos.value as i64, xk(&w.w)).unwrap();
        assert_eq!(accepted(&w.state_built(&pos, &st, &said.said(), &w.w), &w.keys), period >= DISPUTE_MIN, "a position's take at a period of {period}");
        // The reserve: its owner's withdrawal.
        let (dst, dsaid) = w.draw_of(&reserve, T0);
        assert_eq!(accepted(&w.reserve_state_built(&reserve, &dst, &dsaid, &w.c), &w.keys), period >= DISPUTE_MIN, "a reserve's withdrawal at a period of {period}");
        // `KpfResOpen`.
        let f = [fund(xk(&w.c), 47)];
        let (ob, _) = reserve_open(&w.lib, &w.anchor, &w.script("KpfResOpen"), w.terms(), w.committee(), xk(&w.c), 100 * KAS1, 0, period, 1_000, w.payer(&w.c, &f)).unwrap();
        assert_eq!(accepted(&ob, &w.keys), period >= DISPUTE_MIN, "a reserve opened at a period of {period}");
    }
    // The builders and the tool say so before anything is signed.
    let reserve = w.reserve_of(SEED, 12, 100 * KAS1, PERIOD - 1);
    let f = [fund(xk(&w.c), 48)];
    assert!(reserve_withdraw(&w.lib, &reserve, &w.script("KpfStmtState"), KAS1, [P10, 0, 0, 0], T0, w.payer(&w.c, &f)).is_err());
    println!("(ix) 599 DAA refused and 600 taken: a statement on a position, a withdraw on a reserve, a reserve's opening");
}

// ---------------------------------------------------------------- (x): who states each kind

/// CLOSED (H1's "who states"; X15 ii, iv; the founder's decision 5). Each kind `KpfStmtState` takes, stated by the
/// position's user (its first key), by the reserve's holder (the position's second key; a reserve's first) and by a
/// stranger, on the same object with the same bytes: a withdrawal by the owner alone; a withdrawal, a leaving, a split, a mark,
/// tokens out by the user alone; a step and a sale by the user or the owner; a call by anyone. And the stack
/// `KpfStmtState` asked at its deepest of these runs, measured for the first time.
#[test]
fn x_who_states_each_kind() {
    let w = world();
    let s0 = w.reserve(SEED, 12);
    let leg = w.leg(0, 1, P10);
    let reserve = OLive { s: s0.s.booked(&leg).unwrap(), ..s0 };
    let pos = w.cov(&reserve, &w.w, &[leg], 5 * KAS1, 85);
    let (user, owner, stranger) = (&w.w, &w.c, &w.f);
    let mut deepest = 0usize;
    let mut lines = vec![];
    for (kind, name, by_owner) in [(KIND_C_WITHDRAW, "a withdrawal (7)", false), (KIND_C_LEG_CLOSE, "a leaving (8)", false), (KIND_C_LIQUIDATE, "a step (9)", true), (KIND_C_SPLIT, "a split (12)", false), (KIND_C_MARK, "a mark (13)", false), (KIND_C_TOK_OUT, "tokens out (14)", false), (KIND_C_TOK_SOLD, "a sale (15)", true)] {
        let outs = Outs::of(&[Out { key: false, to: pos.s.hash(), value: pos.value as i64 }]).unwrap();
        let mut got = vec![];
        for (who, k) in [("the user", user), ("the owner", owner), ("a stranger", stranger)] {
            let st = lie(&pos, kind, &blank_said(), outs, k, T0);
            let b = w.state_built(&pos, &st, &blank_said(), k);
            let ok = accepted(&b, &w.keys);
            let want = k == user || (k == owner && by_owner);
            assert_eq!(ok, want, "{name} by {who}");
            if ok {
                let sg = b.sign(&w.keys).unwrap();
                let (failed, d) = stack_of(&sg, 1);
                assert!(!failed);
                deepest = deepest.max(d);
            }
            got.push(format!("{who} {}", if ok { "taken" } else { "REFUSED" }));
        }
        lines.push(format!("{name}: {}", got.join(", ")));
    }
    // A reserve: a withdrawal and a call, by the owner and by a stranger.
    let (dst, dsaid) = w.draw_of(&reserve, T0);
    for (kind, name, anyone) in [(KIND_RESERVE_WITHDRAW, "a withdrawal (5)", false), (KIND_CALL, "a call (11)", true)] {
        let mut got = vec![];
        for (who, k) in [("the owner", owner), ("a stranger", stranger)] {
            let st = Statement { kind, stater_key: xk(k), bond: if kind == KIND_CALL { reserve.s.call_bond() } else { dst.bond }, ..dst };
            let b = w.reserve_state_built(&reserve, &st, &dsaid, k);
            let ok = accepted(&b, &w.keys);
            assert_eq!(ok, k == owner || anyone, "{name} by {who}");
            if ok {
                let sg = b.sign(&w.keys).unwrap();
                let (failed, d) = stack_of(&sg, 1);
                assert!(!failed);
                deepest = deepest.max(d);
            }
            got.push(format!("{who} {}", if ok { "taken" } else { "REFUSED" }));
        }
        lines.push(format!("{name}: {}", got.join(", ")));
    }
    // A covered statement with a trace of rows (the user's leaving at the rule's bytes).
    let f = [fund(xk(user), 49)];
    let (lb, _, _, _) = backed_state(&w.lib, &pos, &w.script("KpfStmtState"), KIND_C_LEG_CLOSE, 0, ALL, &[P10], T0, xk(user), w.payer(user, &f)).unwrap();
    let (failed, d) = stack_of(&lb.sign(&w.keys).unwrap(), 1);
    assert!(!failed);
    deepest = deepest.max(d);
    assert!(deepest < 244, "the engine holds 244 items");
    for l in &lines {
        println!("(x) {l}");
    }
    println!("(x) KpfStmtState's stack at its deepest of these runs: {deepest} of 244");
}
