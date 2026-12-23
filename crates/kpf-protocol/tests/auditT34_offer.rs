//! Review T34, at the engine: step 3 part A as built at dee617d (docs/DESIGN-STEP3-OFFERED.md, its body, review T33 and
//! "As built, part A"), read from the two `.sil` files and attacked with seeds of this review. Every transaction is run in
//! the rusty-kaspa engine by the builders of `bilateral_build` (or a forgery of one), beside the model of `bilateral`.
//!
//! A test that shows a defect passes while asserting what the code does today; its name and comment say the finding
//! (T34-1 ..) and what the right behaviour would be.

use kaspa_consensus_core::hashing::sighash::{calc_schnorr_signature_hash, SigHashReusedValuesUnsync};
use kaspa_consensus_core::hashing::sighash_type::{SigHashType, SIG_HASH_ALL, SIG_HASH_ANY_ONE_CAN_PAY, SIG_HASH_NONE, SIG_HASH_SINGLE};
use kaspa_consensus_core::tx::{CovenantBinding, MutableTransaction, TransactionId, TransactionOutpoint, TransactionOutput, UtxoEntry};
use kaspa_consensus_core::Hash;
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::cross::{XLeg, XTerms, MARGIN_MAX, SIDE_A, SIDE_B};
use kpf_protocol::oracle_build::{OBuilt, OLive, OPlan, OSigned, OWhich};
use kpf_protocol::state::{sm8, LONG, SHORT};
use kpf_protocol::thin_build::{hash_spk, Anchor, LibScript, Payer};
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_build::{self as tb, bilateral_lib_genesis, bilateral_lib_scripts, code_of};
use kpf_protocol::tx::{bv, iv, p2pk_spk, Arg, KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Message, Secp256k1, SecretKey};

const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
const P10: i64 = 1_000_000_000;
const T0: i64 = 6_500;
const LANDED: u64 = 6_510;
const DISPUTED: u64 = 6_520;
const LATE: i64 = 100;
/// What every operation leaves in its copy.
const ORACLE_FEE: i64 = 200_000;
/// The arguments of `take`, by place.
const T_WHO: usize = 0;
const T_SLOTLEN: usize = 2;
const T_SIDE: usize = 5;
const T_DELTA: usize = 11;
const T_F: usize = 13;

// ============================================================================ the world (as bilateral_offer.rs builds it)

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x34;
    TransactionOutpoint { transaction_id: TransactionId::from_bytes(b), index: 0 }
}
fn fund_at(key: [u8; 32], n: u32, daa: u64) -> KeyUtxo {
    KeyUtxo { outpoint: op(70_000_000 + n), amount: 1_000 * KAS as u64, daa, key }
}
/// A coin of more than the most margin (the edges at `MARGIN_MAX`).
fn fund_big(key: [u8; 32], n: u32, daa: u64) -> KeyUtxo {
    KeyUtxo { amount: 3 * MARGIN_MAX as u64, ..fund_at(key, n, daa) }
}
fn coin(who: &Keypair, n: u32) -> Vec<KeyUtxo> {
    vec![fund_at(xk(who), n, 6_000)]
}
fn terms() -> XTerms {
    XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: LATE, quiet_daa: 20 }
}

struct W {
    a: Keypair,
    b: Keypair,
    c: Keypair,
    n: Keypair,
    f: Keypair,
    w: Keypair,
    keys: KeySet,
    lib: [u8; 32],
    scripts: Vec<LibScript>,
    oid: Hash,
    m1: CMarket,
}

impl W {
    fn script(&self, name: &str) -> LibScript {
        kpf_protocol::split::any(&self.scripts, name).unwrap_or_else(|| panic!("{name}"))
    }
    fn payer<'a>(&self, who: &Keypair, funds: &'a [KeyUtxo]) -> Payer<'a> {
        Payer { funds, change_to: xk(who), rate: MIN_FEE_RATE }
    }
    fn tpl(&self, m: &CMarket) -> BilateralTerms {
        BilateralTerms { t: terms(), market: m.id(), committee: m.committee_id, scale: SC, price_max: m.p.price_max, dispute_period: 600, bond_bps: 1_000 }
    }
    #[allow(clippy::too_many_arguments)]
    fn matched(&self, m: &CMarket, long: &Keypair, short: &Keypair, units: i64, x: i64, lm: i64, sm: i64) -> Bilateral {
        let t = self.tpl(m);
        let l = BilateralOrder { tpl: t.hash(), owner: xk(long), direction: LONG, left: units * SC, price: x, margin: lm, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
        let s = BilateralOrder { owner: xk(short), direction: SHORT, margin: sm, ..l };
        bilateral_match(&t, &l, lm.max(NOTE_MIN), &s, sm.max(NOTE_MIN), units * SC, x).expect("the model's match").position
    }
    /// A long against B in market 1: `units` at `x`, 20 KAS a side.
    fn ab(&self, units: i64, x: i64) -> Bilateral {
        self.matched(&self.m1, &self.a, &self.b, units, x, 20 * KAS, 20 * KAS)
    }
    fn live(&self, x: &Bilateral, held: i64, daa: u64, n: u32) -> OLive<Bilateral> {
        OLive { s: x.clone(), value: held as u64, id: Some(self.oid), op: op(n), daa }
    }
    fn at(&self, x: &Bilateral, n: u32) -> OLive<Bilateral> {
        self.live(x, x.pot(), 6_000, n)
    }
    fn who_of(&self, key: &[u8; 32]) -> &Keypair {
        [&self.a, &self.b, &self.c, &self.n, &self.f, &self.w].into_iter().find(|k| xk(k) == *key).expect("a key of the world")
    }
    fn note(&self, o: &BilateralOffer, value: i64, n: u32) -> OLive<BilateralOffer> {
        OLive { s: *o, value: value as u64, id: Some(self.oid), op: op(n), daa: 6_000 }
    }
    fn anchor(&self, n: u32) -> Anchor {
        OLive { s: (), value: KAS as u64, id: Some(self.oid), op: op(n), daa: 6_000 }
    }
    fn place(&self, o: &BilateralOffer, value: i64, n: u32) -> OBuilt {
        let who = self.who_of(&o.key);
        tb::bilateral_offer_place(&self.lib, &self.anchor(n), &self.script("KpfOfferPlaceBilateral"), o, value as u64, self.payer(who, &[fund_at(xk(who), n, 6_000)])).expect("placed")
    }
    fn take(&self, pos: &OLive<Bilateral>, note: &OLive<BilateralOffer>, by: &Keypair, delta: i64, n: u32, daa: u64) -> kpf_protocol::error::Result<(OBuilt, Bilateral)> {
        tb::bilateral_offer_take(&self.lib, pos, note, &self.script("KpfOfferTakeBilateral"), xk(by), delta, self.payer(by, &[fund_big(xk(by), n, daa)]))
    }
    /// The taking as it is given: the position written `next` holding `value`, the leaver paid `paid`, input 3 shown.
    #[allow(clippy::too_many_arguments)]
    fn take_as(&self, pos: &OLive<Bilateral>, note: &OLive<BilateralOffer>, by: &Keypair, delta: i64, next: &Bilateral, value: u64, paid: i64, n: u32, daa: u64) -> OBuilt {
        tb::bilateral_offer_take_as(&self.lib, pos, note, &self.script("KpfOfferTakeBilateral"), xk(by), delta, next, value, paid, 3, self.payer(by, &[fund_big(xk(by), n, daa)])).expect("built")
    }
    fn stated(&self, position: &OLive<Bilateral>, st: &Statement, said: &[u8], n: u32) -> OLive<Statement> {
        let who = self.who_of(&st.stater_key);
        let b = tb::bilateral_state(&self.lib, position, &self.script("KpfBiState"), st, said, self.payer(who, &coin(who, n))).expect("a statement");
        let s = ok("a statement", &b, &self.keys);
        nth(&s, 0, *st, LANDED)
    }
}

fn world() -> W {
    let (a, b, c, n, f, w) = (kp(1), kp(2), kp(3), kp(4), kp(9), kp(5));
    let mut keys = KeySet::new();
    for k in [&a, &b, &c, &n, &f, &w] {
        keys.add_keypair(*k);
    }
    let cid = Hash::from_bytes([0x53; 32]);
    let m1 = CMarket::testnet(cid.as_bytes(), [0xc0; 32]);
    let funds = vec![fund_at(xk(&f), 1, 6_000)];
    // (A library of the twenty-eight of a reserve on either side too: 1,375 KAS at 11 KAS a copy.)
    let funds: Vec<kpf_protocol::tx::KeyUtxo> = funds.iter().map(|u| kpf_protocol::tx::KeyUtxo { amount: 2_000 * 100_000_000, ..u.clone() }).collect();
    let (g, lib) = bilateral_lib_genesis(1, 13 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = bilateral_lib_scripts(&gs.tx, 6_000);
    W { a, b, c, n, f, w, keys, lib, scripts, oid: Hash::from_bytes([0x52; 32]), m1 }
}

fn nth<T>(sg: &OSigned, i: usize, s: T, daa: u64) -> OLive<T> {
    let o = &sg.tx.outputs[i];
    OLive { s, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: i as u32 }, daa }
}

#[derive(Debug)]
#[allow(dead_code)]
enum No {
    Builder(String),
    Engine(Vec<usize>, Vec<String>),
}
fn run(b: &OBuilt, keys: &KeySet) -> Result<OSigned, No> {
    let sg = b.sign(keys).map_err(|e| No::Builder(e.to_string()))?;
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    if v.is_ok() {
        Ok(sg)
    } else {
        Err(No::Engine((0..sg.tx.inputs.len()).filter(|i| !v.input_ok(*i)).collect(), v.tx_errors.clone()))
    }
}
fn ok(what: &str, b: &OBuilt, keys: &KeySet) -> OSigned {
    // (Every other part of its source refuses what this one takes: docs/DESIGN-SPLIT.md, decision 267.)
    b.refused_by_other_parts(keys).unwrap_or_else(|e| panic!("{what}: {e}"));
    run(b, keys).unwrap_or_else(|e| panic!("{what}: {e:?}"))
}
fn accepted(b: &OBuilt, keys: &KeySet) -> bool {
    run(b, keys).is_ok()
}
/// Refused by the engine at input `i` (a script), and for no transaction-level rule but mass.
fn refused_at(what: &str, b: &OBuilt, keys: &KeySet, i: usize) {
    match run(b, keys) {
        Err(No::Engine(inputs, tx)) => {
            let other: Vec<&String> = tx.iter().filter(|e| !e.starts_with("mass exceeds block limits")).collect();
            assert!(other.is_empty() && inputs.contains(&i), "{what}: refused, but not by input {i}: {inputs:?} {tx:?}");
        }
        Err(No::Builder(m)) => panic!("{what}: the builder refused it: {m}"),
        Ok(_) => panic!("{what}: ACCEPTED"),
    }
}
fn with_arg(b: &OBuilt, input: usize, i: usize, a: Arg) -> OBuilt {
    let mut c = b.clone();
    match &mut c.plans[input] {
        OPlan::Contract { args, .. } => args[i] = a,
        _ => panic!("input {input} is not a script"),
    }
    c
}
/// Every signature of `from` in input `input`'s arguments made one of `to`.
fn resig(b: &OBuilt, input: usize, from: &Keypair, to: &Keypair) -> OBuilt {
    let mut c = b.clone();
    match &mut c.plans[input] {
        OPlan::Contract { args, .. } => {
            let mut n = 0;
            for a in args.iter_mut() {
                if matches!(a, Arg::Sig(k) if *k == xk(from)) {
                    *a = Arg::Sig(xk(to));
                    n += 1;
                }
            }
            assert!(n > 0, "a signature of that key");
        }
        _ => panic!("input {input} is not a script"),
    }
    c
}
fn set_spk(w: &W, b: &OBuilt, i: usize, h: &[u8; 32]) -> OBuilt {
    let mut c = b.clone();
    c.tx.outputs[i].script_public_key = hash_spk(&w.lib, h);
    c
}
fn set_value(b: &OBuilt, i: usize, v: u64) -> OBuilt {
    let mut c = b.clone();
    c.tx.outputs[i].value = v;
    c
}
fn with_daa(b: &OBuilt, at: usize, daa: u64) -> OBuilt {
    let mut c = b.clone();
    c.entries[at] = UtxoEntry::new(c.entries[at].amount, c.entries[at].script_public_key.clone(), daa, false, c.entries[at].covenant_id);
    c
}
fn state_of(fixed: &[u8; 32], moving: &[u8]) -> [u8; 32] {
    kpf_protocol::committee::blake2b(&[&[0x20u8][..], fixed, moving].concat())
}
fn who_bytes(w: [i64; 3]) -> Vec<u8> {
    w.iter().flat_map(|v| sm8(*v)).collect()
}

/// xorshift64*, seeded per test (seeds of this review: 0x7_34..).
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }
    fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + (self.next() % ((hi - lo + 1) as u64)) as i64
    }
    fn pick<T: Copy>(&mut self, v: &[T]) -> T {
        v[(self.next() % v.len() as u64) as usize]
    }
    fn one_in(&mut self, n: u64) -> bool {
        self.next() % n == 0
    }
}

fn kas(v: i64) -> f64 {
    v as f64 / KAS as f64
}
fn merged(parts: &[Bilateral]) -> Bilateral {
    let mut x = parts[0].clone();
    for p in &parts[1..] {
        x = Bilateral::merge(&Shown { x: &x, held: x.pot(), landed: 6_000 }, &Shown { x: p, held: p.pot(), landed: 6_000 }, 1_000_000, false).expect("the model merges it");
    }
    x
}
fn offer_a(x: &Bilateral, price: i64, gift: i64) -> BilateralOffer {
    x.offered(SIDE_A, price, gift, [0; 32], 9_000).expect("offered")
}
/// The position as a taking by `n` adding `delta` writes it (the model's `passed` and the margin).
fn written(y: &Bilateral, side: i64, n: [u8; 32], delta: i64, landed: i64, f: i64, held: i64) -> Bilateral {
    y.passed(side, n, landed, f, held)
        .map(|mut z| {
            if side == SIDE_A {
                z.a_margin = z.a_margin.wrapping_add(delta)
            } else {
                z.b_margin = z.b_margin.wrapping_add(delta)
            }
            z
        })
        .unwrap_or_else(|_| y.clone())
}

/// A push of `b` as the engine reads one (a length byte below 76).
fn push(b: &[u8]) -> Vec<u8> {
    assert!(b.len() < 76);
    [vec![b.len() as u8], b.to_vec()].concat()
}
/// The transaction `b` signed, then the push `old` in input `i`'s signature script made the push `new` (no signature
/// covers a signature script): whether the engine takes input `i`.
fn spliced_ok(b: &OBuilt, keys: &KeySet, i: usize, old: &[u8], new: &[u8]) -> bool {
    let sg = b.sign(keys).expect("signed");
    let mut tx = sg.tx.clone();
    let ss = &mut tx.inputs[i].signature_script;
    let pat = push(old);
    assert_eq!(ss.windows(pat.len()).filter(|x| *x == pat.as_slice()).count(), 1, "one such push");
    let at = ss.windows(pat.len()).position(|x| x == pat.as_slice()).expect("the push");
    ss.splice(at..at + pat.len(), push(new));
    kpf_protocol::verify::verify(&tx, &sg.entries).input_ok(i)
}

/// Input `i`'s signature by `k` (of the whole) made one of the kind `ty`.
fn resign(tx: &kaspa_consensus_core::tx::Transaction, entries: &[UtxoEntry], i: usize, k: &Keypair, ty: SigHashType) -> kaspa_consensus_core::tx::Transaction {
    let secp = Secp256k1::new();
    let all = kpf_protocol::tx::sighash(tx, entries, i);
    let mut old = secp.sign_schnorr_no_aux_rand(&Message::from_digest(all), k).as_ref().to_vec();
    old.push(0x01);
    let pat = [vec![0x41], old].concat();
    let ss = &tx.inputs[i].signature_script;
    let at = ss.windows(pat.len()).position(|x| x == pat.as_slice()).expect("the signature in the script");
    let mt = MutableTransaction::with_entries(tx.clone(), entries.to_vec());
    let reused = SigHashReusedValuesUnsync::new();
    let h = calc_schnorr_signature_hash(&mt.as_verifiable(), i, ty, &reused).as_bytes();
    let sig = secp.sign_schnorr_no_aux_rand(&Message::from_digest(h), k);
    let mut new = sig.as_ref().to_vec();
    new.push(ty.to_u8());
    let mut tx2 = tx.clone();
    tx2.inputs[i].signature_script.splice(at + 1..at + 66, new);
    tx2
}

/// The most items the stacks held before an opcode (the engine holds 244), and whether the input failed.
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
fn deepest(sg: &OSigned, i: usize) -> (bool, usize) {
    use kaspa_txscript::{caches::Cache, covenants::CovenantsContext, EngineCtx, EngineFlags, TxScriptEngine};
    let populated = kaspa_consensus_core::tx::PopulatedTransaction::new(&sg.tx, sg.entries.clone());
    let cov = CovenantsContext::from_tx(&populated).expect("the covenant context");
    let reused = SigHashReusedValuesUnsync::new();
    let cache = Cache::new(10_000);
    let mut log = Log::default();
    let failed = {
        let mut vm = TxScriptEngine::from_transaction_input_with_script_units_limit(&populated, &sg.tx.inputs[i], i, &sg.entries[i], EngineCtx::new(&cache).with_reused(&reused).with_covenants_ctx(&cov), EngineFlags { sigop_script_units: 0u64.into() }, u64::MAX.into())
            .with_opcode_execution_log_buffer(&mut log);
        vm.execute().is_err()
    };
    (failed, log.deepest)
}

// ---------------------------------------------------------------- statements (as auditT32_legs.rs builds them)

fn leg(w: &W, m: &CMarket, size: i64, dir: i64, entry: i64) -> XLeg {
    XLeg { size, dir, entry, ..w.tpl(m).leg(1, 1) }
}
fn raw_stated(x: &Bilateral, kind: i64, tk: &PosWithdraw, outs: Outs, t0: i64, held: i64, stater_key: [u8; 32]) -> Statement {
    Statement { position: x.bound(kind, tk.side, t0).hash(), dispute_period: x.dispute_period, max_delay: x.t.late_daa, kind, t0, arg: tk.arg(), outs, bond: x.bond_of(stater_of(kind, tk.side)), stater_key, held }
}
fn raw_take(x: &Bilateral, side: i64, amount: i64, p: &[i64], t0: i64, held: i64) -> (Statement, PosWithdraw) {
    let tk = PosWithdraw { side, amount, rows: x.trace(p), skip: 0, leave: None };
    let key = x.key_of(side).expect("a side");
    let outs = match take_outs_of(x, side, t0, &tk.said(), &key, held) {
        Some(o) => Outs::read(&o).expect("outs"),
        None => Outs::of(&[Out { key: false, to: [1; 32], value: held - amount }, Out { key: true, to: key, value: amount }]).expect("outs"),
    };
    (raw_stated(x, KIND_POSITION_WITHDRAW, &tk, outs, t0, held, key), tk)
}
#[allow(clippy::too_many_arguments)]
fn raw_end(x: &Bilateral, kind: i64, side: i64, p: &[i64], pays: &[([u8; 32], i64)], t0: i64, held: i64) -> (Statement, PosWithdraw) {
    let tk = PosWithdraw { side, amount: 0, rows: x.trace_without(p, 0), skip: 0, leave: None };
    let outs = Outs::of(&pays.iter().map(|(k, v)| Out { key: true, to: *k, value: *v }).collect::<Vec<_>>()).expect("the end's outputs");
    let stater_key = x.key_of(stater_of(kind, side)).expect("a side");
    (raw_stated(x, kind, &tk, outs, t0, held, stater_key), tk)
}
/// Whether the end twin of the statement `st` on `x` takes the verdict `verdict` (the statement disputed at its point 0).
fn end_run(w: &W, x: &Bilateral, st: &Statement, tk: &PosWithdraw, verdict: bool, n: u32) -> bool {
    let q = OLive { value: (st.held + 2 * st.bond) as u64, s: Pointed { st: *st, disputer: xk(&w.w), point: 0 }, id: Some(w.oid), op: op(n), daa: DISPUTED };
    let on = x.bound(st.kind, tk.side, st.t0);
    let name = if st.kind == KIND_POSITION_WITHDRAW || is_step(st.kind, tk) { "KpfBiAnswerWithdraw" } else { "KpfBiAnswerClose" };
    let (b, _) = tb::bilateral_answer_withdraw(&w.lib, &q, &on, tk, &w.script(name), xk(&w.c), w.payer(&w.c, &coin(&w.c, n + 1)), Some(verdict)).expect("an answer");
    accepted(&b, &w.keys)
}

// ============================================================================ 1. the note: what it covers

/// The position of the note tests, changed three ways the note's hash leaves out: A's addition of 2 KAS, B's of 7, B's
/// close voided or lapsed (its time written). (B's applied withdrawal is no longer among them: it raises A's time, which
/// the note binds, so it ends the note: docs/DESIGN-EXIT-ONE.md, 2.2 (D).)
fn changed(x: &Bilateral) -> Bilateral {
    let y1 = x.added(SIDE_A, 2 * KAS, 6_000, 6_000).expect("A's side added to");
    let y2 = y1.added(SIDE_B, 7 * KAS, 6_000, y1.cooldown.max(6_000)).expect("B's side added to");
    y2.bound(KIND_POSITION_CLOSE, SIDE_B, T0 + 3_000)
}

/// Item 1. What a party changes in the position between the placing and the taking without ending the note: additions
/// to both sides, the stayer's withdrawal at the entry (its margin lower), the stayer's statement voided or lapsed (its
/// time written): the note stands through each; the taker signs the position as it then stands and the leaver is paid
/// the price, its own side's margin above the base and the note's coins less the gift, to the sompi. A note on each
/// side: once one is taken the other is of no position.
#[test]
fn t34_note_through_changes() {
    let w = world();
    let x = w.ab(10, P10);
    let o = offer_a(&x, 3 * KAS, KAS);
    let note = w.note(&o, 5 * KAS, 100);
    let y1 = x.added(SIDE_A, 2 * KAS, 6_000, 6_000).expect("A's side added to");
    let y2 = y1.added(SIDE_B, 7 * KAS, 6_000, y1.cooldown.max(6_000)).expect("B's side added to");
    let (_, tk) = y2.take(SIDE_B, 3 * KAS, &[P10], T0, y2.pot()).expect("B withdraws at the entry");
    let y3 = y2.bound(KIND_POSITION_WITHDRAW, SIDE_B, T0).took(SIDE_B, 3 * KAS, &tk.rows).expect("applied");
    let y4 = changed(&x);
    for (what, y) in [("A's addition", &y1), ("B's addition", &y2), ("B's close voided or lapsed", &y4)] {
        assert!(o.of_position(y), "the note stands after {what}");
    }
    // B's withdrawal at the entry, applied, leaves A's time and the root: the note stands (the statement layout retired
    // EXIT-ONE's (D), which ended it, docs/DESIGN-LAYOUT-W3.md 4.1).
    assert!(o.of_position(&y3), "the note stands after B's applied withdrawal at the entry");
    let (b, next) = w.take(&w.at(&y4, 101), &note, &w.n, 0, 102, 6_200).expect("taken");
    let sg = ok("taken after every change", &b, &w.keys);
    let last = sg.tx.outputs.len() - 1;
    assert_eq!((sg.tx.outputs[last].script_public_key.clone(), sg.tx.outputs[last].value as i64), (p2pk_spk(&x.a_key), 3 * KAS + 2 * KAS + 4 * KAS), "the price, A's 2 KAS added, the note's 5 less the gift");
    assert_eq!((next.a_margin, next.b_margin, next.b_cooldown), (22 * KAS, 27 * KAS, y4.b_cooldown), "the taker holds the side as it stood when it signed");
    // A note on each side: once one is taken, the other is of no position (the side's key changed).
    let ob = x.offered(SIDE_B, KAS, 0, [0; 32], 9_000).expect("B's side offered");
    let (_, after) = w.take(&w.at(&x, 109), &note, &w.n, 0, 110, 6_200).expect("A's side taken");
    assert!(!ob.of_position(&after));
    let paid = offer_paid_least(&after, &ob, 5 * KAS).expect("paid");
    let n2 = written(&after, SIDE_B, xk(&w.c), 0, 6_000, 6_300, after.pot());
    refused_at("B's note after A's side was taken", &w.take_as(&w.live(&after, after.pot(), 6_200, 111), &w.note(&ob, 5 * KAS, 112), &w.c, 0, &n2, after.pot() as u64, paid, 113, 6_300), &w.keys, 1);
}

/// T34-2 (low), a defect of the documents and the tool's words: a re-strike by the stayer's withdrawals does not END a
/// note, it sets it aside, and a second withdrawal back at the entry gives the same root, and the old note is taken
/// again at its old price. The exit's rebuild closed it by EXIT-ONE's (D) (the stayer's applied withdrawal raised the
/// leaver's time); the statement layout retired (D) so that the counterparty's parts and marks leave a ticket standing
/// (docs/DESIGN-LAYOUT-W3.md, 4.1), and T34-2 is as review T34 left it: no harm in coins, the leaver's loop cancels its
/// notes of no position, and `offer place` and `--reoffer` cancel the note they replace. After the first re-strike the
/// note is of no position; after the second, at the first root again, it is, and it is taken. The stayer's key handed to
/// C and back gives the note back too (2.2 (a)).
#[test]
fn t34_2_defect_a_restruck_note_is_taken_again() {
    let w = world();
    let x = w.ab(10, P10);
    let o = offer_a(&x, 3 * KAS, KAS);
    let note = w.note(&o, 5 * KAS, 100);
    let y4 = changed(&x);
    let p1 = P10 * 99 / 100;
    let t1 = (y4.b_cooldown / 100 + 1) * 100;
    let (_, tk1) = y4.take(SIDE_B, PAY_MIN, &[p1], t1, y4.pot()).expect("B withdraws off the entry");
    let y5 = y4.bound(KIND_POSITION_WITHDRAW, SIDE_B, t1).took(SIDE_B, PAY_MIN, &tk1.rows).expect("applied");
    assert!(!o.of_position(&y5), "the root struck again: the note is not of it");
    let paid5 = offer_paid_least(&y5, &o, 5 * KAS).unwrap_or(0);
    refused_at("the note after the re-strike", &w.take_as(&w.at(&y5, 103), &note, &w.n, 0, &written(&y5, SIDE_A, xk(&w.n), 0, 6_000, 6_200, y5.pot()), y5.pot() as u64, paid5, 104, 6_200), &w.keys, 1);
    let t2 = (y5.b_cooldown / 100 + 1) * 100;
    let (_, tk2) = y5.take(SIDE_B, PAY_MIN, &[P10], t2, y5.pot()).expect("B withdraws at the first entry again");
    let y6 = y5.bound(KIND_POSITION_WITHDRAW, SIDE_B, t2).took(SIDE_B, PAY_MIN, &tk2.rows).expect("applied");
    assert_eq!((y6.legs_root(), y6.a_margin), (x.legs_root(), 22 * KAS), "the first root again; A's margin as before");
    assert!(y6.a_cooldown == y4.a_cooldown && y5.a_cooldown == y4.a_cooldown, "the leaver's time as it was");
    assert!(o.of_position(&y6), "T34-2: the note of the first root is of the position again");
    ok("T34-2: the old note taken after two re-strikes", &w.take(&w.at(&y6, 105), &note, &w.n, 0, 106, 6_300).expect("taken").0, &w.keys);
    // The stayer's key handed to C and back: the note of B's key is of it again.
    let z1 = x.passed(SIDE_B, xk(&w.c), 6_000, 6_000, x.pot()).expect("to C");
    let z2 = z1.passed(SIDE_B, xk(&w.b), 6_200, 6_200, z1.pot()).expect("back to B");
    assert!(!o.of_position(&z1) && o.of_position(&z2), "dead while C holds it, of the position again when B does");
    ok("T34-2: the note taken after the stayer's key went to C and back", &w.take(&w.at(&z2, 107), &note, &w.n, 0, 108, 6_300).expect("taken").0, &w.keys);
}

// ============================================================================ 2. the money in the taking

/// Item 2. 2,000 takings at random (one to three legs; additions to either side after the offer; the stayer's margin
/// lowered; times odd and even; held at, above and a sompi below the pot; notes at and above their least; prices up to
/// MARGIN_MAX; gifts; `delta` of nothing, some, the top and a sompi past it, and below nothing; the taker the newcomer, a
/// stranger the note does not name, the leaver or the stayer; the coin a DAA before, at and after the side's time;
/// forged notes: a base above the margin, the other side's hash, the other side's key, side 3). The engine takes what
/// the model takes. Of each taken: the value kept to the sompi (inputs = outputs + fee); the leaver paid exactly the
/// least at the last output; the position holding what it held and `delta`; what the taker spent is the price, the
/// side's margin above the base, `delta`, the copy's fee and the fee, less the gift. And of a third of them, each
/// forgery refused: `delta` written to the other side, the position a sompi short, the leaver a sompi short, the
/// leaver's payment one output earlier.
#[test]
fn t34_money_random() {
    let w = world();
    let mut r = Rng(0x7_3402);
    let (mut taken, mut refused_n, mut forged) = (0, 0, 0);
    let mut why: std::collections::BTreeMap<String, usize> = Default::default();
    for k in 0..2_000u32 {
        let nlegs = r.range(1, 3) as usize;
        let parts: Vec<Bilateral> = (0..nlegs)
            .map(|_| {
                let (u, p) = (r.range(1, 12), r.range(P10 / 2, 3 * P10 / 2));
                let (lm, sm) = (20 * KAS + r.range(0, 10 * KAS), 20 * KAS + r.range(0, 10 * KAS));
                if r.one_in(2) {
                    w.matched(&w.m1, &w.a, &w.b, u, p, lm, sm)
                } else {
                    w.matched(&w.m1, &w.b, &w.a, u, p, lm, sm)
                }
            })
            .collect();
        let mut x = merged(&parts);
        x.a_cooldown = r.pick(&[0, 6_100, 6_101, 6_400, 6_401]);
        x.b_cooldown = r.pick(&[0, 6_201, 6_300]);
        if r.one_in(4) {
            x.b_margin -= r.range(0, 5 * KAS);
            x.a_margin -= r.range(0, 5 * KAS);
        }
        let side = if r.one_in(2) { SIDE_A } else { SIDE_B };
        let to = r.pick(&[[0u8; 32], [0u8; 32], [0u8; 32], xk(&w.n), xk(&w.c)]);
        let price = match r.range(0, 9) {
            0 => 0,
            1 => MARGIN_MAX,
            2 => MARGIN_MAX - r.range(0, 5 * KAS),
            _ => r.range(0, 50 * KAS),
        };
        let gift = match r.range(0, 5) {
            0 => 0,
            1 => MARGIN_MAX - r.range(0, KAS),
            _ => r.range(0, 4 * KAS),
        };
        let mut o = x.offered(side, price, gift, to, r.range(0, 9_000)).expect("offered");
        let pert = r.range(0, 39);
        if pert < 5 {
            o.base += r.range(1, 3);
        } else if pert < 9 {
            o.h = x.offer_hash(3 - side).expect("h");
        } else if pert < 12 {
            o.key = x.key_of(3 - side).expect("key");
        } else if pert == 12 {
            o.side = 3;
        }
        // After the offer: additions to the side, to the other side.
        let mut y = x.clone();
        for s in [side, 3 - side] {
            if r.one_in(2) {
                y = y.added(s, r.range(1, 3) * NOTE_MIN, 6_000, y.cooldown.max(6_000)).expect("added");
            }
        }
        let some = r.range(0, 3 * KAS);
        let held = y.pot() + if r.one_in(12) { -1 } else { r.pick(&[0, 0, 1, some]) };
        let landed = r.range(5_900, 6_400);
        let pos = w.live(&y, held, landed as u64, 1_000 + k);
        let more = r.range(0, 5 * KAS);
        let nv = if r.one_in(15) { o.least() - 1 } else { o.least() + r.pick(&[0, 1, more]) };
        let note = OLive { value: nv as u64, ..w.note(&o, 0, 3_000 + k) };
        let by = r.pick(&[&w.n, &w.n, &w.n, &w.n, &w.n, &w.c, &w.a, &w.b]);
        let m = if side == SIDE_A { y.a_margin } else { y.b_margin };
        let top = MARGIN_MAX - m;
        let delta = match r.range(0, 11) {
            0 => -1,
            1 => top,
            2 => top + 1,
            3 | 4 => r.range(1, 5 * KAS),
            _ => 0,
        };
        let t = y.time_of(side).unwrap_or(0);
        let later = t + r.range(0, 300);
        let coin_daa = r.pick(&[(t - 1).max(0), t, later, 6_000]) as u64;
        let least = offer_paid_least(&y, &o, nv).unwrap_or(i64::MAX);
        let verdict = offer_take_refusal(&Shown { x: &y, held, landed }, &o, nv, xk(by), delta, coin_daa as i64, least);
        let next = written(&y, side, xk(by), delta, landed, coin_daa as i64, held);
        let paid = if least == i64::MAX { 0 } else { least };
        let b = w.take_as(&pos, &note, by, delta, &next, (held as i128 + delta as i128).max(0) as u64, paid, 5_000 + k, coin_daa);
        let got = run(&b, &w.keys);
        assert_eq!(got.is_ok(), verdict.is_none(), "case {k}: the model says {verdict:?}, the engine {:?}", got.as_ref().err());
        match (got, verdict) {
            (Ok(sg), _) => {
                taken += 1;
                let sum_in: i128 = sg.entries.iter().map(|e| e.amount as i128).sum();
                let sum_out: i128 = sg.tx.outputs.iter().map(|o| o.value as i128).sum();
                assert_eq!(sum_in - sum_out, sg.fee as i128, "case {k}: the value kept");
                let last = sg.tx.outputs.len() - 1;
                assert_eq!((sg.tx.outputs[last].script_public_key.clone(), sg.tx.outputs[last].value as i64), (p2pk_spk(&o.key), least), "case {k}: the leaver paid the least, exactly");
                assert_eq!(sg.tx.outputs[0].value as i64, held + delta, "case {k}: the position holds what it held and delta");
                let spent = sg.entries[3].amount as i128 - sg.tx.outputs.iter().filter(|o| o.script_public_key == p2pk_spk(&xk(by))).map(|o| o.value as i128).sum::<i128>();
                assert_eq!(spent, o.price as i128 + (m - o.base) as i128 - o.gift as i128 + delta as i128 + ORACLE_FEE as i128 + sg.fee as i128, "case {k}: what the taker spent");
                if k % 3 == 0 {
                    forged += 1;
                    if delta > 0 {
                        let mut other = next.clone();
                        if side == SIDE_A {
                            other.a_margin -= delta;
                            other.b_margin += delta;
                        } else {
                            other.b_margin -= delta;
                            other.a_margin += delta;
                        }
                        refused_at(&format!("case {k}: delta written to the stayer"), &set_spk(&w, &b, 0, &other.hash()), &w.keys, 1);
                    }
                    refused_at(&format!("case {k}: the position a sompi short"), &set_value(&b, 0, (held + delta - 1) as u64), &w.keys, 1);
                    refused_at(&format!("case {k}: the leaver a sompi short"), &set_value(&b, last, (least - 1) as u64), &w.keys, 1);
                    let mut early = b.clone();
                    let l = early.tx.outputs.len();
                    early.tx.outputs.swap(l - 1, l - 2);
                    refused_at(&format!("case {k}: the leaver's payment one output earlier"), &early, &w.keys, 1);
                }
            }
            (Err(_), Some(v)) => {
                refused_n += 1;
                *why.entry(v.chars().take(48).collect()).or_default() += 1;
            }
            (Err(_), None) => unreachable!(),
        }
    }
    println!("t34_money_random: {taken} taken, {refused_n} refused, by the model and the engine alike; {forged} taken forged four ways, each refused");
    for (w, n) in &why {
        println!("  refused {n}: {w}");
    }
    assert!(taken > 400 && refused_n > 400);
}

/// Item 2, `delta` at its edges: below nothing, nothing, the top, a sompi past it, MARGIN_MAX, the largest number; a
/// position that holds 3 KAS above its pot: `delta` does not take them (the position written holding what it held and
/// `delta`, a sompi less refused); `delta` is not paid to the leaver and not credited to the stayer.
#[test]
fn t34_delta_edges() {
    let w = world();
    let x = w.ab(10, P10);
    let o = offer_a(&x, KAS, 0);
    let held = x.pot() + 3 * KAS;
    let pos = w.live(&x, held, 6_000, 200);
    let note = w.note(&o, 5 * KAS, 201);
    let top = MARGIN_MAX - x.a_margin;
    let least = offer_paid_least(&x, &o, 5 * KAS).expect("least");
    for (delta, takes) in [(-1, false), (0, true), (1, true), (top, true), (top + 1, false), (MARGIN_MAX, false), (i64::MAX, false)] {
        assert_eq!(offer_take_refusal(&Shown { x: &x, held, landed: 6_000 }, &o, 5 * KAS, xk(&w.n), delta, 6_200, least).is_none(), takes, "the model at delta {delta}");
        let next = written(&x, SIDE_A, xk(&w.n), delta, 6_000, 6_200, held);
        let value = (held as i128 + delta as i128).clamp(0, 3 * MARGIN_MAX as i128) as u64;
        let b = w.take_as(&pos, &note, &w.n, delta, &next, value, least, 202, 6_200);
        assert_eq!(accepted(&b, &w.keys), takes, "the engine at delta {delta}");
        if takes {
            refused_at(&format!("delta {delta}: the 3 KAS above the pot taken"), &set_value(&b, 0, value - 3 * KAS as u64), &w.keys, 1);
            refused_at(&format!("delta {delta}: a sompi short"), &set_value(&b, 0, value - 1), &w.keys, 1);
        }
    }
    // delta credited to the stayer, the newcomer's margin as it was.
    let next = written(&x, SIDE_A, xk(&w.n), 0, 6_000, 6_200, held);
    let to_b = Bilateral { b_margin: next.b_margin + KAS, ..next.clone() };
    refused_at("delta credited to the stayer", &w.take_as(&pos, &note, &w.n, KAS, &to_b, held as u64 + KAS as u64, least, 203, 6_200), &w.keys, 1);
    // delta shown but neither added nor held.
    let b = w.take_as(&pos, &note, &w.n, 0, &next, held as u64, least, 204, 6_200);
    ok("no delta", &b, &w.keys);
    refused_at("delta shown, the position written without it", &with_arg(&b, 1, T_DELTA, iv(KAS)), &w.keys, 1);
}

// ============================================================================ 3. placed, cancelled, refunded, released

/// Item 3. A placement through an anchor of another library (its object refuses the copy's naming), or beside a second
/// anchor of the id; a cancel and a refund beside a second object of the id; a refund that shows the note's own input
/// as the one landed after its expiry; the sender's share. And `release`: a copy of `KpfOfferPlaceBilateral` named by a
/// taking at the note's place lets go, and a copy written in its stead under the library's id to the taker's key: the
/// taking refuses it (the note's place is held to a slot of the object's length), so nothing captures a copy.
#[test]
fn t34_place_cancel_refund_release() {
    let w = world();
    let x = w.ab(10, P10);
    let o = offer_a(&x, 3 * KAS, KAS);
    let b = w.place(&o, 5 * KAS, 300);
    ok("placed", &b, &w.keys);
    // The anchor of another library: the note written with that library's slot, the anchor again likewise.
    let other = [0x77u8; 32];
    let ah = anchor_bilateral_hash();
    let mut ol = b.clone();
    ol.entries[0] = UtxoEntry::new(ol.entries[0].amount, hash_spk(&other, &ah), 6_000, false, ol.entries[0].covenant_id);
    if let OPlan::Contract { redeem, .. } = &mut ol.plans[0] {
        *redeem = kpf_protocol::thin_artifacts::kit().object(&other, &ah);
    }
    ol.tx.outputs[0].script_public_key = hash_spk(&other, &o.hash());
    ol.tx.outputs[2].script_public_key = hash_spk(&other, &ah);
    refused_at("placed through an anchor of another library", &ol, &w.keys, 0);
    // A second object under the id beside the anchor, the note or the note refunded.
    let third = |b: &OBuilt, n: u32| {
        let mut c = b.clone();
        let u = fund_at(xk(&w.f), n, 6_000);
        c.tx.inputs.push(kaspa_consensus_core::tx::TransactionInput::new_with_compute_budget(u.outpoint, vec![], 0, 0));
        c.entries.push(UtxoEntry::new(u.amount, p2pk_spk(&xk(&w.f)), u.daa, false, Some(w.oid)));
        c.plans.push(OPlan::Key { key: xk(&w.f) });
        c.input_labels.push("a coin under the registry's id".into());
        c
    };
    refused_at("placed beside a second object of the id", &third(&b, 301), &w.keys, 1);
    let nl = w.note(&o, 5 * KAS, 302);
    let cb = tb::bilateral_offer_cancel(&w.lib, &nl, &w.script("KpfOfferPlaceBilateral"), w.payer(&w.a, &coin(&w.a, 303))).expect("cancelled");
    ok("cancelled", &cb, &w.keys);
    refused_at("cancelled beside a second object of the id", &third(&cb, 304), &w.keys, 1);
    let (rb, to_key, keep) = tb::bilateral_offer_refund(&w.lib, &nl, &w.script("KpfOfferPlaceBilateral"), w.payer(&w.c, &[fund_at(xk(&w.c), 305, 9_000)])).expect("refunded");
    let sg = ok("refunded", &rb, &w.keys);
    assert_eq!((to_key, keep, sg.tx.outputs[0].value as i64), (5 * KAS - PAY_MIN, PAY_MIN, 5 * KAS - PAY_MIN));
    refused_at("refunded beside a second object of the id", &third(&rb, 306), &w.keys, 1);
    // The note's own input as the one that landed at or after the expiry (a note placed after its own expiry).
    let late_note = OLive { daa: 9_000, ..nl.clone() };
    let (lb, _, _) = tb::bilateral_offer_refund(&w.lib, &late_note, &w.script("KpfOfferPlaceBilateral"), w.payer(&w.c, &coin(&w.c, 307))).expect("refunded by its own input");
    ok("refunded, the note's own input shown", &lb, &w.keys);
    refused_at("the note's own input a DAA before its expiry", &with_daa(&lb, 0, 8_999), &w.keys, 1);
    // `release`: a taking whose note's place is a copy of KpfOfferPlaceBilateral, which lets go; its value written
    // under the library's id to the taker's key.
    let pos = w.at(&x, 310);
    let (tb_, _) = w.take(&pos, &w.note(&o, 5 * KAS, 311), &w.n, 0, 312, 6_200).expect("taken");
    ok("taken", &tb_, &w.keys);
    let copy = w.script("KpfOfferPlaceBilateral");
    let code = code_of("KpfOfferPlaceOne").expect("pinned").to_vec();
    let mut cap = tb_.clone();
    cap.tx.inputs[2].previous_outpoint = copy.op;
    cap.entries[2] = UtxoEntry::new(copy.value, kaspa_txscript::pay_to_script_hash_script(&code), copy.daa, false, copy.id);
    cap.plans[2] = OPlan::Contract { which: OWhich::T("KpfOfferPlaceOne"), redeem: code, entry: "release", args: vec![iv(1), iv(1)] };
    let last = cap.tx.outputs.len() - 1;
    cap.tx.outputs.insert(last, TransactionOutput { value: copy.value, script_public_key: p2pk_spk(&xk(&w.n)), covenant: Some(CovenantBinding { authorizing_input: 2, covenant_id: Hash::from_bytes(w.lib) }) });
    cap.output_labels.insert(last, "the copy's value, under the library's id, to the taker".into());
    let l2 = cap.tx.outputs.len() - 1;
    cap.tx.outputs[l2].value = (3 * KAS + copy.value as i64 - KAS) as u64;
    let got = run(&cap, &w.keys);
    match got {
        Err(No::Engine(inputs, _)) => {
            assert!(inputs.contains(&1) && !inputs.contains(&2), "the taking refuses it; the copy's release alone passes: {inputs:?}");
        }
        other => panic!("a copy captured through a taking: {other:?}"),
    }
}

// ============================================================================ 4. the rest, after a taking

/// Item 4. After a taking at the engine, the newcomer holds what the leaver held and the leaver nothing: the newcomer's
/// addition, its withdrawal stated from its time, its hand-over to C, its close by both with the stayer, its merge by
/// both with another position of the stayer's are taken; the same signed by the leaver's key is refused. The stayer's
/// close pays the newcomer. T32-9 read with 2.4: the taken position, nothing ever added to it, is merged by nobody's
/// signature at once with the newcomer's other position with the stayer (its one unheld respend), as the paper says.
#[test]
fn t34_after_the_taking() {
    let w = world();
    let x = w.ab(10, P10);
    let o = offer_a(&x, KAS, 0);
    let (b, next) = w.take(&w.at(&x, 400), &w.note(&o, 5 * KAS, 401), &w.n, KAS, 402, 6_200).expect("taken");
    let sg = ok("taken", &b, &w.keys);
    let tk = nth(&sg, 0, next.clone(), 6_300);
    assert_eq!((next.a_key, next.a_margin, next.a_cooldown), (xk(&w.n), 21 * KAS, 6_100));
    // An addition.
    ok("the newcomer adds", &tb::bilateral_deposit(&w.lib, &tk, &w.script("KpfBiDeposit"), SIDE_A, KAS, w.payer(&w.n, &coin(&w.n, 403))).expect("added").0, &w.keys);
    // A withdrawal from its time (6,100, of the grid), by the newcomer; by the leaver refused.
    let (sb, st, _) = tb::bilateral_withdraw(&w.lib, &tk, &w.script("KpfBiState"), SIDE_A, PAY_MIN, &[P10], 6_100, w.payer(&w.n, &coin(&w.n, 404))).expect("stated");
    ok("the newcomer's withdrawal", &sb, &w.keys);
    assert_eq!(st.stater_key, xk(&w.n));
    refused_at("the leaver's withdrawal", &resig(&with_arg(&sb, 1, 9, bv(&xk(&w.a))), 1, &w.n, &w.a), &w.keys, 1);
    // The stayer's close: it pays the newcomer, never the leaver.
    let (cb, cst, _, _) = tb::bilateral_close(&w.lib, &tk, &w.script("KpfBiState"), SIDE_B, &[P10], 6_500, w.payer(&w.b, &coin(&w.b, 405))).expect("closed");
    ok("the stayer's close", &cb, &w.keys);
    assert!(cst.outs.list().iter().any(|e| e.to == xk(&w.n)) && !cst.outs.list().iter().any(|e| e.to == xk(&w.a)), "the close pays the newcomer and not the leaver");
    // A hand-over by the newcomer; by the leaver refused.
    let (hb, _) = tb::bilateral_hand_over(&w.lib, &tk, &w.script("KpfBiHandOver"), SIDE_A, xk(&w.c), 0, w.payer(&w.c, &coin(&w.c, 406))).expect("handed");
    ok("the newcomer hands over", &hb, &w.keys);
    refused_at("the leaver hands over", &resig(&hb, 1, &w.n, &w.a), &w.keys, 1);
    // A close by both: the newcomer and the stayer; the leaver and the stayer refused.
    let cbb = tb::bilateral_close_both(&w.lib, &tk, &w.script("KpfBiCloseBoth"), next.a_margin, next.b_margin, w.payer(&w.f, &coin(&w.f, 407))).expect("closed by both");
    ok("closed by the newcomer and the stayer", &cbb, &w.keys);
    refused_at("closed by the leaver and the stayer", &resig(&cbb, 1, &w.n, &w.a), &w.keys, 1);
    // Merged by both with another position of the newcomer's and the stayer's; by nobody at once (T32-9 read with 2.4).
    let y = w.matched(&w.m1, &w.n, &w.b, 4, P10, 20 * KAS, 20 * KAS);
    let ly = w.at(&y, 408);
    let (gb, one) = tb::bilateral_merge(&w.lib, &tk, &ly, &w.script("KpfBiMerge"), true, w.payer(&w.f, &[fund_at(xk(&w.f), 409, 9_000)])).expect("merged by both");
    ok("merged by both", &gb, &w.keys);
    assert_eq!((one.a_key, one.a_margin), (xk(&w.n), next.a_margin + 20 * KAS));
    // With a position of the leaver's and the stayer's: not the same two keys.
    let z = w.ab(4, P10);
    assert!(merge_refusal(&Shown { x: &next, held: next.pot(), landed: 6_300 }, &Shown { x: &z, held: z.pot(), landed: 6_000 }, 9_000, By::Both).is_some(), "the leaver's other position does not merge with it");
}

/// T32-9 read with 2.4, and T34-5 (low), a defect of the builder. The taking carries the position cooldown (here none:
/// nothing was ever added) and writes none, so the model and `KpfBiMerge` merge the taken position by nobody's signature
/// at once with the newcomer's other position with the stayer, as 2.4 says. The builder (`merge_coin_time`, which
/// `bilateral_merge`, `merges_of` and so the tool use; `net_coin_time` likewise) waits two max delays after each
/// position landed all the same, so T32-9's "at once" (a hedge made one position before a liquidation of either lands)
/// is not reached through the tool. The right behaviour: hold only a position that carries a position cooldown, as the
/// model does (one condition in each of the two functions). Closed in part B (docs/DESIGN-STEP3-OFFERED.md, "As built,
/// part B"): `merge_coin_time` holds only such a position; `net_coin_time` needs no change (a net shows two legs, which
/// only a merge writes, and a merge writes a position cooldown).
#[test]
fn t34_5_closed_the_builder_merges_what_the_script_takes() {
    let w = world();
    let x = w.ab(10, P10);
    let (b, next) = w.take(&w.at(&x, 420), &w.note(&offer_a(&x, KAS, 0), 5 * KAS, 421), &w.n, 0, 422, 6_200).expect("taken");
    let sg = ok("taken", &b, &w.keys);
    let tk = nth(&sg, 0, next.clone(), 6_300);
    let ly = w.at(&w.matched(&w.m1, &w.n, &w.b, 4, P10, 20 * KAS, 20 * KAS), 423);
    assert_eq!((next.cooldown, x.cooldown), (0, 0), "the taking carries the position cooldown, here none");
    let out = Bilateral::merge(&Shown { x: &tk.s, held: tk.value as i64, landed: tk.daa as i64 }, &Shown { x: &ly.s, held: ly.value as i64, landed: ly.daa as i64 }, 6_301, false).expect("the model merges it by nobody at once");
    let gn = tb::bilateral_merge_as(&w.lib, &tk, &ly, &w.script("KpfBiMerge"), &out, tk.value + ly.value, 3, false, w.payer(&w.f, &[fund_at(xk(&w.f), 424, 6_301)])).expect("built");
    ok("a taken position that carries no position cooldown is merged by nobody at once", &gn, &w.keys);
    // (Closed in part B: the builder holds only a position that carries a position cooldown, as the script does.)
    let (built, _) = tb::bilateral_merge(&w.lib, &tk, &ly, &w.script("KpfBiMerge"), false, w.payer(&w.f, &[fund_at(xk(&w.f), 425, 6_301)])).expect("T34-5 closed: the builder takes the coin of 6,301");
    ok("the builder's merge by nobody at once", &built, &w.keys);
    assert_eq!(tb::merge_coin_time(&tk, &ly, By::Nobody), tb::merge_time(&tk.s, &ly.s), "T34-5 closed: no two max delays where neither position carries a position cooldown");
    assert!(tb::merge_coin_time(&tk, &ly, By::Nobody) <= 6_301);
    // A position that carries one is held as before: two max delays after it landed.
    let held = OLive { s: Bilateral { cooldown: 6_300, ..tk.s.clone() }, ..tk.clone() };
    assert_eq!(tb::merge_coin_time(&held, &ly, By::Nobody), (held.daa as i64 + 2 * held.s.t.late_daa).max(tb::merge_time(&held.s, &ly.s)));
}

// ============================================================================ 5. a broken position offered

/// Item 5: T34-3 (low), a defect the builder flagged, at the engine. B lies of its legs in a withdrawal nobody disputes (T29-9,
/// T32-7's lie): the position's count says two legs and its chain has three. Every statement on it is then answered
/// wrong whoever states, so neither side leaves it alone; only a close by both ends it. B, the liar, offers its side:
/// the script takes it (it reads no leg), B is paid its margin and the price and is out; the newcomer holds a side
/// whose every statement is answered wrong and whose only exit is the close by both, the leaver's victim A deciding the
/// split. A offers its own side too, and it is taken. The right behaviour: the taking refuses a position whose count is
/// not its chain's, which asks the legs shown (about 90 + 111 bytes a leg in the taking and about 100 bytes of script);
/// as built only the tool refuses it.
#[test]
fn t34_3_defect_a_broken_position_is_taken() {
    let w = world();
    let x1 = w.ab(10, P10);
    let x2 = w.ab(5, P10 * 11 / 10);
    let two = Bilateral::merge(&Shown { x: &x1, held: x1.pot(), landed: 6_000 }, &Shown { x: &x2, held: x2.pot(), landed: 6_000 }, 6_300, false).expect("merged");
    let two = Bilateral { cooldown: 0, ..two };
    let pos = w.at(&two, 500);
    let p = [P10 * 9 / 10, P10 * 9 / 10];
    let (_, mut tk) = raw_take(&two, SIDE_B, KAS, &p, T0, two.pot());
    let forged: Vec<XLeg> = vec![XLeg { entry: p[0], ..two.legs[0] }, XLeg { entry: p[1], ..two.legs[1] }, leg(&w, &w.m1, SC, LONG, P10)];
    let n = tk.rows.len();
    tk.rows[n - 1].h = chain_of([0; 32], &forged);
    let key = two.b_key;
    let outs = Outs::read(&take_outs_of(&two, SIDE_B, T0, &tk.said(), &key, two.pot()).expect("outs")).expect("outs");
    let st = raw_stated(&two, KIND_POSITION_WITHDRAW, &tk, outs, T0, two.pot(), key);
    let s = w.stated(&pos, &st, &tk.said(), 501);
    let sg = ok("the lie applied", &tb::bilateral_apply(&w.lib, &s, &w.script("KpfStmtApply"), w.payer(&w.f, &coin(&w.f, 502))).expect("applied"), &w.keys);
    let after = Bilateral { legs: forged.clone(), ..two.bound(KIND_POSITION_WITHDRAW, SIDE_B, T0).took(SIDE_B, KAS, &tk.rows).expect("taken") };
    assert_eq!(sg.tx.outputs[0].script_public_key, hash_spk(&w.lib, &after.hash()));
    assert!(after.check().is_err() && (after.count, after.legs.len()) == (2, 3), "broken: count 2, three legs in its chain");
    let la = nth(&sg, 0, after.clone(), 7_000);
    // B, the liar, offers its side for 10 KAS; N takes it (the side's time is B's odd one).
    let ob = BilateralOffer { h: after.offer_hash(SIDE_B).expect("h"), key: after.b_key, side: SIDE_B, base: after.b_margin, price: 10 * KAS, gift: 0, to: [0; 32], expiry: 0 };
    let t = after.b_cooldown as u64;
    let (bt, nb) = w.take(&la, &w.note(&ob, 5 * KAS, 503), &w.n, 0, 504, t).expect("the model takes it too");
    let sgt = ok("T34-3: the liar's side of a broken position taken", &bt, &w.keys);
    let last = sgt.tx.outputs.len() - 1;
    println!("T34-3: the liar B is paid {} KAS and is out; the newcomer holds a margin of {} KAS in a position only a close by both ends, against A's {} KAS", kas(sgt.tx.outputs[last].value as i64), kas(nb.b_margin), kas(nb.a_margin));
    // Every statement on it, the newcomer's or A's, is answered wrong at its end.
    let t1 = ((nb.a_cooldown.max(nb.b_cooldown)) / 100 + 1) * 100;
    let pa = [P10, P10, P10];
    for (kind, side) in [(KIND_POSITION_CLOSE, SIDE_B), (KIND_POSITION_CLOSE, SIDE_A), (KIND_POSITION_LIQUIDATE, SIDE_A)] {
        for rows_n in [2usize, 3] {
            let y = Bilateral { legs: forged[..rows_n].to_vec(), ..nb.clone() };
            let (st, tk) = raw_end(&y, kind, side, &pa[..rows_n], &[(nb.a_key, nb.a_margin.max(PAY_MIN)), (nb.b_key, nb.b_margin.max(PAY_MIN))], t1, nb.pot());
            let st = Statement { position: nb.bound(kind, side, t1).hash(), ..st };
            for verdict in [true, false] {
                assert_eq!(end_run(&w, &nb, &st, &tk, verdict, 505), !verdict, "kind {kind} side {side}, {rows_n} rows: answered {}", !verdict);
            }
        }
    }
    let lnb = nth(&sgt, 0, nb.clone(), t + 100);
    ok("only a close by A and the newcomer ends it", &tb::bilateral_close_both(&w.lib, &lnb, &w.script("KpfBiCloseBoth"), nb.pot() / 2, lnb.value as i64 - nb.pot() / 2, w.payer(&w.f, &coin(&w.f, 506))).expect("closed"), &w.keys);
    // A, the victim, offers its own side of the broken position: taken as well.
    let oa = BilateralOffer { h: after.offer_hash(SIDE_A).expect("h"), key: after.a_key, side: SIDE_A, base: after.a_margin, price: 0, gift: 0, to: [0; 32], expiry: 0 };
    ok("T34-3: the victim's side of a broken position taken", &w.take(&la, &w.note(&oa, 5 * KAS, 507), &w.c, 0, 508, t).expect("taken").0, &w.keys);
    let shown: usize = (1..=6).map(|n| 90 + 111 * n).max().unwrap_or(0);
    println!("T34-3: a check at the taking shows the terms and the legs: {} to {shown} bytes more a taking", 90 + 111);
}

// ============================================================================ 6. types, places, signatures, the stack

/// Item 6. The side at the taking: 0, 3, below nothing, the largest number (each with a note of that side), refused.
/// The places: the note at the position's place and back, a third place not the second, the copy or the coin named as
/// the note, the same input twice, a place of eight bytes that names input 0 not as the object reads it: refused. The
/// slot's length one short, one long: refused. Keys of 31 and 33 bytes as the newcomer (the encoder refuses them, so
/// spliced into the signature script after signing), and as the hand-over's newcomer in KpfBiHandOver: refused, where
/// the same splice of the same 32 bytes is taken. Signatures of the five other kinds in `take`, `place` and `cancel`:
/// refused. The most items of the stack each entry asked: far below 244 (every argument is of a fixed length).
#[test]
fn t34_types_places_signatures() {
    let w = world();
    let x = w.ab(10, P10);
    let o = offer_a(&x, KAS, 0);
    let pos = w.at(&x, 600);
    let note = w.note(&o, 5 * KAS, 601);
    let (b, next) = w.take(&pos, &note, &w.n, 0, 602, 6_200).expect("taken");
    let sg = ok("taken", &b, &w.keys);
    let least = offer_paid_least(&x, &o, 5 * KAS).expect("least");
    for s in [0i64, 3, -1, i64::MAX] {
        let os = BilateralOffer { side: s, ..o };
        let bs = with_arg(&w.take_as(&pos, &w.note(&os, 5 * KAS, 603), &w.n, 0, &next, x.pot() as u64, least, 604, 6_200), 1, T_SIDE, iv(s));
        refused_at(&format!("a side of {s}"), &bs, &w.keys, 1);
    }
    for (what, who) in [("the note at the position's place", who_bytes([2, 0, 0])), ("a third place not the second", who_bytes([0, 2, 0])), ("the copy as the note", who_bytes([0, 1, 1])), ("the coin as the note", who_bytes([0, 3, 3])), ("one input twice", who_bytes([0, 0, 0]))] {
        let r = run(&with_arg(&b, 1, T_WHO, bv(&who)), &w.keys);
        assert!(matches!(r, Err(No::Engine(..))), "{what}: {r:?}");
    }
    let mut neg0 = who_bytes([0, 2, 2]);
    neg0[7] = 0x80;
    let r = run(&with_arg(&b, 1, T_WHO, bv(&neg0)), &w.keys);
    assert!(matches!(r, Err(No::Engine(..))), "a place that reads 0 but is not the object's 0: {r:?}");
    // The places pushed not minimally (OP_PUSHDATA1 before the 24 bytes): the objects read the copy's first byte.
    let mut tx = sg.tx.clone();
    assert_eq!(tx.inputs[1].signature_script[0], 0x18);
    tx.inputs[1].signature_script.insert(0, 0x4c);
    let v = kpf_protocol::verify::verify(&tx, &sg.entries);
    assert!(!v.input_ok(0) && !v.input_ok(2), "the places pushed by OP_PUSHDATA1: the position and the note refuse the copy");
    let len = kpf_protocol::thin_artifacts::kit().object_len() as i64;
    for l in [len - 1, len + 1, 34] {
        refused_at(&format!("a slot's length of {l}"), &with_arg(&b, 1, T_SLOTLEN, iv(l)), &w.keys, 1);
    }
    refused_at("f below nothing", &with_arg(&b, 1, T_F, iv(-1)), &w.keys, 1);
    // Keys of 31 and 33 bytes: the same splice of the same bytes is taken, so a refusal is the length's.
    assert!(spliced_ok(&b, &w.keys, 1, &xk(&w.n), &xk(&w.n)), "the splice itself");
    let mv = next.moving();
    for nk in [[xk(&w.n).to_vec(), vec![0]].concat(), [xk(&w.n).to_vec(), vec![0x51]].concat(), xk(&w.n)[..31].to_vec()] {
        let mvx = [&mv[..1], &nk[..], &mv[33..]].concat();
        let h = state_of(&next.fixed_hash(), &mvx);
        assert!(!spliced_ok(&set_spk(&w, &b, 0, &h), &w.keys, 1, &xk(&w.n), &nk), "a newcomer's key of {} bytes, the position written with it", nk.len());
        assert!(!spliced_ok(&b, &w.keys, 1, &xk(&w.n), &nk), "a newcomer's key of {} bytes, the position as built", nk.len());
    }
    let (hb, hn) = tb::bilateral_hand_over(&w.lib, &pos, &w.script("KpfBiHandOver"), SIDE_A, xk(&w.n), 0, w.payer(&w.n, &coin(&w.n, 605))).expect("handed");
    assert!(spliced_ok(&hb, &w.keys, 1, &xk(&w.n), &xk(&w.n)));
    let mv = hn.moving();
    let nk = [xk(&w.n).to_vec(), vec![0]].concat();
    let h = state_of(&hn.fixed_hash(), &[&mv[..1], &nk[..], &mv[33..]].concat());
    assert!(!spliced_ok(&set_spk(&w, &hb, 0, &h), &w.keys, 1, &xk(&w.n), &nk), "KpfBiHandOver: a newcomer's key of 33 bytes");
    // Signatures of other kinds.
    let kinds = [SIG_HASH_NONE, SIG_HASH_SINGLE, SIG_HASH_ALL | SIG_HASH_ANY_ONE_CAN_PAY, SIG_HASH_NONE | SIG_HASH_ANY_ONE_CAN_PAY, SIG_HASH_SINGLE | SIG_HASH_ANY_ONE_CAN_PAY];
    let pl = ok("placed", &w.place(&o, 5 * KAS, 606), &w.keys);
    let cn = ok("cancelled", &tb::bilateral_offer_cancel(&w.lib, &note, &w.script("KpfOfferPlaceBilateral"), w.payer(&w.a, &coin(&w.a, 607))).expect("cancelled"), &w.keys);
    for (what, sgx, k) in [("take", &sg, &w.n), ("place", &pl, &w.a), ("cancel", &cn, &w.a)] {
        assert!(kpf_protocol::verify::verify(&resign(&sgx.tx, &sgx.entries, 1, k, SIG_HASH_ALL), &sgx.entries).is_ok(), "{what}: of the whole");
        for ty in kinds {
            assert!(!kpf_protocol::verify::verify(&resign(&sgx.tx, &sgx.entries, 1, k, ty), &sgx.entries).input_ok(1), "{what}: a signature of the kind {}", ty.to_u8());
        }
    }
    // The stack.
    let (rb, _, _) = tb::bilateral_offer_refund(&w.lib, &note, &w.script("KpfOfferPlaceBilateral"), w.payer(&w.c, &[fund_at(xk(&w.c), 608, 9_000)])).expect("refunded");
    let rf = ok("refunded", &rb, &w.keys);
    for (what, s) in [("take", &sg), ("place", &pl), ("cancel", &cn), ("refund", &rf)] {
        let (failed, d) = deepest(s, 1);
        assert!(!failed && d < 120, "{what}: {d}");
        println!("{what}: the stack held {d} items at the most (of 244)");
    }
}
