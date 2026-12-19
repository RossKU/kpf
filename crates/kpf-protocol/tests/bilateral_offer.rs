//! The offered side of a bilateral position, at the engine (docs/DESIGN-STEP3-OFFERED.md 2 and 7; its last section,
//! review T33, holds over the sections above it): a note placed through an anchor (`KpfOfferPlaceBilateral.place`),
//! cancelled by its leaver or refunded by anyone (`cancel`, `refund`), and the side taken by a newcomer that signs alone
//! (`KpfOfferTakeBilateral.take`). Every refusal at its edge, a sompi or a DAA either side, by the model of `bilateral`
//! and by the script in the rusty-kaspa engine; the note's life beside additions, statements, merges, nets and
//! hand-overs; the parity kept; one to six legs; the rows of the paper's section 8 that concern an offer; the library
//! of 89; the sizes and the stack. A refusal is a transaction a builder made and then a test changed.

use kaspa_consensus_core::tx::{CovenantBinding, TransactionId, TransactionInput, TransactionOutpoint, TransactionOutput, UtxoEntry};
use kaspa_consensus_core::Hash;
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::cross::{XTerms, MARGIN_MAX, SIDE_A, SIDE_B};
use kpf_protocol::oracle_build::{OBuilt, OLive, OPlan, OSigned};
use kpf_protocol::state::{sm8, LONG, SHORT};
use kpf_protocol::thin_build::{hash_spk, Anchor, LibScript, Payer};
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_artifacts::BILATERAL;
use kpf_protocol::bilateral_build::{self as tb, code_of, bilateral_lib_check, bilateral_lib_copy, bilateral_lib_copy_least, bilateral_lib_genesis, bilateral_lib_names, bilateral_lib_scripts};
use kpf_protocol::tx::{bv, iv, p2pk_spk, Arg, KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
/// 10 KAS a unit.
const P10: i64 = 1_000_000_000;
/// The time the statements are of.
const T0: i64 = 6_500;
/// Where a statement lands, and a dispute of it.
const LANDED: u64 = 6_510;
const DISPUTED: u64 = 6_520;
/// The max delay of the terms.
const LATE: i64 = 100;
/// The arguments of `take`, by place.
const T_SIDE: usize = 5;
const T_BASE: usize = 6;
const T_PRICE: usize = 7;
const T_GIFT: usize = 8;
const T_TO: usize = 9;
const T_EXPIRY: usize = 10;
const T_DELTA: usize = 11;
const T_N: usize = 12;
const T_F: usize = 13;
const T_SIG: usize = 14;

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x7b;
    TransactionOutpoint { transaction_id: TransactionId::from_bytes(b), index: 0 }
}
fn fund_at(key: [u8; 32], n: u32, daa: u64) -> KeyUtxo {
    KeyUtxo { outpoint: op(10_000 + n), amount: 1_000 * KAS as u64, daa, key }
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
    genesis: kaspa_consensus_core::tx::Transaction,
    scripts: Vec<LibScript>,
    /// The covenant id the objects are under (a registry's).
    oid: Hash,
    m1: CMarket,
    m2: CMarket,
}

impl W {
    fn script(&self, name: &str) -> LibScript {
        self.scripts.iter().find(|s| s.s == name).cloned().unwrap_or_else(|| panic!("{name}"))
    }
    fn payer<'a>(&self, who: &Keypair, funds: &'a [KeyUtxo]) -> Payer<'a> {
        Payer { funds, change_to: xk(who), rate: MIN_FEE_RATE }
    }
    fn tpl(&self, m: &CMarket) -> BilateralTerms {
        BilateralTerms { t: terms(), market: m.id(), committee: m.committee_id, scale: SC, price_max: m.p.price_max, dispute_period: 600, bond_bps: 1_000 }
    }
    /// The position a match writes of `long` long `units` at `x` against `short`, the long bringing `lm` and the short
    /// `sm`, asks and margin caps the maintenance; both orders marked or neither.
    #[allow(clippy::too_many_arguments)]
    fn matched(&self, m: &CMarket, long: &Keypair, short: &Keypair, units: i64, x: i64, lm: i64, sm: i64, marked: bool) -> Bilateral {
        let t = self.tpl(m);
        let l = BilateralOrder { tpl: t.hash(), owner: xk(long), direction: BilateralOrder::way_of(LONG, marked), left: units * SC, price: x, margin: lm, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
        let s = BilateralOrder { owner: xk(short), direction: BilateralOrder::way_of(SHORT, marked), margin: sm, ..l };
        bilateral_match(&t, &l, lm.max(NOTE_MIN), &s, sm.max(NOTE_MIN), units * SC, x).expect("the model's match").position
    }
    /// A long against B in market 1: `units` at `x`, 20 KAS a side.
    fn ab(&self, units: i64, x: i64) -> Bilateral {
        self.matched(&self.m1, &self.a, &self.b, units, x, 20 * KAS, 20 * KAS, false)
    }
    fn live(&self, x: &Bilateral, held: i64, daa: u64, n: u32) -> OLive<Bilateral> {
        OLive { s: x.clone(), value: held as u64, id: Some(self.oid), op: op(n), daa }
    }
    /// `x` live, holding its pot, landed at 6,000.
    fn at(&self, x: &Bilateral, n: u32) -> OLive<Bilateral> {
        self.live(x, x.pot(), 6_000, n)
    }
    fn who_of(&self, key: &[u8; 32]) -> &Keypair {
        [&self.a, &self.b, &self.c, &self.n, &self.f, &self.w].into_iter().find(|k| xk(k) == *key).expect("a key of the world")
    }
    /// The note `o` holding `value` under the registry's id, landed at 6,000.
    fn note(&self, o: &BilateralOffer, value: i64, n: u32) -> OLive<BilateralOffer> {
        OLive { s: *o, value: value as u64, id: Some(self.oid), op: op(n), daa: 6_000 }
    }
    fn anchor(&self, n: u32) -> Anchor {
        OLive { s: (), value: KAS as u64, id: Some(self.oid), op: op(n), daa: 6_000 }
    }
    /// The note `o` placed holding `value` through an anchor, its leaver funding with a coin of more than any margin.
    fn place(&self, o: &BilateralOffer, value: i64, n: u32) -> kpf_protocol::error::Result<OBuilt> {
        let who = self.who_of(&o.key);
        tb::bilateral_offer_place(&self.lib, &self.anchor(n), &self.script("KpfOfferPlaceBilateral"), o, value as u64, self.payer(who, &[fund_big(xk(who), n, 6_000)]))
    }
    /// The side `note` offers of `pos` taken by `by`, adding `delta`, funded by a coin of `node daa`.
    fn take(&self, pos: &OLive<Bilateral>, note: &OLive<BilateralOffer>, by: &Keypair, delta: i64, n: u32, daa: u64) -> kpf_protocol::error::Result<(OBuilt, Bilateral)> {
        tb::bilateral_offer_take(&self.lib, pos, note, &self.script("KpfOfferTakeBilateral"), xk(by), delta, self.payer(by, &[fund_big(xk(by), n, daa)]))
    }
    /// The taking as it is given (a test's forgeries): the position written `next` holding `value`, the leaver paid
    /// `paid`, the input `f` shown (input 3, the coin, landed at `daa`).
    #[allow(clippy::too_many_arguments)]
    fn take_as(&self, pos: &OLive<Bilateral>, note: &OLive<BilateralOffer>, by: &Keypair, delta: i64, next: &Bilateral, value: u64, paid: i64, n: u32, daa: u64) -> OBuilt {
        tb::bilateral_offer_take_as(&self.lib, pos, note, &self.script("KpfOfferTakeBilateral"), xk(by), delta, next, value, paid, 3, self.payer(by, &[fund_big(xk(by), n, daa)])).expect("built")
    }
    /// The statement `st` made on `position`, its stater funding: built, run, and live at `LANDED`.
    fn stated(&self, position: &OLive<Bilateral>, st: &Statement, said: &[u8]) -> OLive<Statement> {
        let who = self.who_of(&st.stater_key);
        let b = tb::bilateral_state(&self.lib, position, &self.script("KpfBiState"), st, said, self.payer(who, &coin(who, 30))).expect("a statement");
        let s = ok("a statement", &b, &self.keys);
        nth(&s, 0, *st, LANDED)
    }
    fn merge(&self, x1: &OLive<Bilateral>, x2: &OLive<Bilateral>, by: impl Into<By>, n: u32, daa: u64) -> kpf_protocol::error::Result<(OBuilt, Bilateral)> {
        tb::bilateral_merge(&self.lib, x1, x2, &self.script("KpfBiMerge"), by, self.payer(&self.f, &[fund_at(xk(&self.f), n, daa)]))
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
    let m2 = CMarket::testnet(cid.as_bytes(), [0xc7; 32]);
    let funds = vec![fund_at(xk(&f), 1, 6_000)];
    // (A library of the twenty-eight of a reserve on either side too: 1,375 KAS at 11 KAS a copy.)
    let funds: Vec<kpf_protocol::tx::KeyUtxo> = funds.iter().map(|u| kpf_protocol::tx::KeyUtxo { amount: 2_000 * 100_000_000, ..u.clone() }).collect();
    let (g, lib) = bilateral_lib_genesis(1, 11 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = bilateral_lib_scripts(&gs.tx, 6_000);
    W { a, b, c, n, f, w, keys, lib, genesis: gs.tx, scripts, oid: Hash::from_bytes([0x52; 32]), m1, m2 }
}

fn nth<T>(sg: &OSigned, i: usize, s: T, daa: u64) -> OLive<T> {
    let o = &sg.tx.outputs[i];
    OLive { s, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: i as u32 }, daa }
}

/// Why a transaction is refused: the builder, or the engine (the inputs that fail, the transaction-level errors).
#[derive(Debug)]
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
    run(b, keys).unwrap_or_else(|e| panic!("{what}: {e:?}"))
}
fn accepted(b: &OBuilt, keys: &KeySet) -> bool {
    run(b, keys).is_ok()
}
/// The engine refuses it: an input's script fails, and no transaction-level rule but the mass of failing inputs.
fn refused(what: &str, b: &OBuilt, keys: &KeySet) -> Vec<usize> {
    match run(b, keys) {
        Err(No::Engine(inputs, tx)) => {
            let other: Vec<&String> = tx.iter().filter(|e| !e.starts_with("mass exceeds block limits")).collect();
            assert!(other.is_empty() && !inputs.is_empty(), "{what}: refused for a reason that is no script's: {inputs:?} {tx:?}");
            inputs
        }
        Err(No::Builder(m)) => panic!("{what}: the builder, not the engine, refused it: {m}"),
        Ok(_) => panic!("{what}: ACCEPTED"),
    }
}
/// The engine refuses it at input `i` (the script of the operation).
fn refused_at(what: &str, b: &OBuilt, keys: &KeySet, i: usize) {
    let f = refused(what, b, keys);
    assert!(f.contains(&i), "{what}: refused, but not by input {i}: {f:?}");
}
fn with_arg(b: &OBuilt, input: usize, i: usize, a: Arg) -> OBuilt {
    let mut c = b.clone();
    match &mut c.plans[input] {
        OPlan::Contract { args, .. } => args[i] = a,
        _ => panic!("input {input} is not a script"),
    }
    c
}
fn set_value(b: &OBuilt, i: usize, v: u64) -> OBuilt {
    let mut c = b.clone();
    c.tx.outputs[i].value = v;
    c
}
fn set_spk(w: &W, b: &OBuilt, i: usize, h: &[u8; 32]) -> OBuilt {
    let mut c = b.clone();
    c.tx.outputs[i].script_public_key = hash_spk(&w.lib, h);
    c
}
/// Input `at` landed at `node daa` (its UTXO entry).
fn with_daa(b: &OBuilt, at: usize, daa: u64) -> OBuilt {
    let mut c = b.clone();
    c.entries[at] = UtxoEntry::new(c.entries[at].amount, c.entries[at].script_public_key.clone(), daa, false, c.entries[at].covenant_id);
    c
}
/// Input `at` holding `amount` (its UTXO entry).
fn with_amount(b: &OBuilt, at: usize, amount: u64) -> OBuilt {
    let mut c = b.clone();
    c.entries[at] = UtxoEntry::new(amount, c.entries[at].script_public_key.clone(), c.entries[at].block_daa_score, false, c.entries[at].covenant_id);
    c
}
/// Input `at`'s object shown as the state `h` (its UTXO entry and the redeem script of its slot).
fn swap_in(w: &W, b: &OBuilt, at: usize, h: &[u8; 32]) -> OBuilt {
    let mut b = b.clone();
    b.entries[at] = UtxoEntry::new(b.entries[at].amount, hash_spk(&w.lib, h), b.entries[at].block_daa_score, false, b.entries[at].covenant_id);
    if let OPlan::Contract { redeem, .. } = &mut b.plans[at] {
        *redeem = kpf_protocol::thin_artifacts::kit().object(&w.lib, h);
    }
    b
}
/// A plain coin of `who` under the registry's id as one input more (an object of the id that no script names), with a
/// filler output before the last, so that the last output stays past the inputs' count.
fn with_third_object(w: &W, b: &OBuilt, who: &Keypair) -> OBuilt {
    let mut c = b.clone();
    let u = fund_at(xk(who), 9_999, 6_000);
    c.tx.inputs.push(TransactionInput::new_with_compute_budget(u.outpoint, vec![], 0, 0));
    c.entries.push(UtxoEntry::new(u.amount, p2pk_spk(&xk(who)), u.daa, false, Some(w.oid)));
    c.plans.push(OPlan::Key { key: xk(who) });
    c.input_labels.push("a coin under the registry's id".into());
    let last = c.tx.outputs.len() - 1;
    c.tx.outputs.insert(last, TransactionOutput { value: KAS as u64, script_public_key: p2pk_spk(&xk(who)), covenant: None });
    c.output_labels.insert(last, "filler".into());
    c
}

/// What the engine's log says: the most items the stacks held before an opcode (the engine holds 244), and whether
/// the input failed.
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
    use kaspa_consensus_core::hashing::sighash::SigHashReusedValuesUnsync;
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

/// A small generator (xorshift), so that a failing case is found again.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + (self.next() % ((hi - lo + 1) as u64)) as i64
    }
    fn one_in(&mut self, n: u64) -> bool {
        self.next() % n == 0
    }
}

/// The position the model's merges make of `parts`, in their order (each landed at 6,000, the coin after every time).
fn merged(parts: &[Bilateral]) -> Bilateral {
    let mut x = parts[0].clone();
    for p in &parts[1..] {
        x = Bilateral::merge(&Shown { x: &x, held: x.pot(), landed: 6_000 }, &Shown { x: p, held: p.pot(), landed: 6_000 }, 1_000_000, false).expect("the model merges it");
    }
    x
}

/// A's side of `x` offered for `price`, `gift` of the note's coins the taker's, to anyone, until 9,000.
fn offer_a(x: &Bilateral, price: i64, gift: i64) -> BilateralOffer {
    x.offered(SIDE_A, price, gift, [0; 32], 9_000).expect("offered")
}

/// The model's verdict and the engine's on one taking, built as the model writes it but for what is given.
fn shown_of(x: &OLive<Bilateral>) -> Shown<'_> {
    Shown { x: &x.s, held: x.value as i64, landed: x.daa as i64 }
}

// ============================================================================ the note placed, cancelled, refunded

/// `place`: the note at the first output under the id holding its gift and a note's least together (review T33's Q13),
/// a sompi below refused; the anchor again; every range at its edge; the leaver's signature.
#[test]
fn offer_place() {
    let w = world();
    let x = w.ab(10, P10);
    let o = x.offered(SIDE_A, 3 * KAS, KAS, [0; 32], 9_000).expect("offered");
    assert_eq!((o.base, o.key, o.side), (x.a_margin, x.a_key, SIDE_A));
    assert!(o.of_position(&x) && !o.of_position(&Bilateral { a_key: xk(&w.c), ..x.clone() }));
    let b = w.place(&o, o.least(), 100).expect("placed");
    let sg = ok("a note at its least", &b, &w.keys);
    assert_eq!((sg.tx.outputs[0].script_public_key.clone(), sg.tx.outputs[0].value as i64), (hash_spk(&w.lib, &o.hash()), KAS + NOTE_MIN), "the note at the first output under the id: its gift and a note's least");
    assert_eq!(sg.tx.outputs[2].script_public_key, tb::anchor_bilateral_spk(&w.lib), "the anchor again after it");
    println!("a note placed: {} bytes, storage mass {}", sg.mass.size, sg.mass.storage);
    // A sompi below the sum; the greater of the two (`KpfOrderPlace`'s rule) would have taken it.
    let why = "a note holds its gift and a note's least, the two together, at the least";
    assert_eq!(offer_place_refusal(&o, o.least() - 1), Some(why));
    assert!(o.least() - 1 >= o.gift.max(NOTE_MIN), "the greater of the gift and a note's least is below the sum");
    assert!(w.place(&o, o.least() - 1, 101).is_err(), "the builder refuses it");
    refused_at("a note a sompi below its gift and a note's least", &set_value(&b, 0, (o.least() - 1) as u64), &w.keys, 1);
    // The note and the anchor in each other's place.
    let mut sw = b.clone();
    sw.tx.outputs.swap(0, 2);
    refused_at("the anchor at the first output under the id", &sw, &w.keys, 1);
    refused_at("the anchor written again holding less", &set_value(&b, 2, KAS as u64 - 1), &w.keys, 1);
    refused_at("signed by another key than the note's", &with_arg(&b, 1, 11, Arg::Sig(xk(&w.c))), &w.keys, 1);
    // Every range at its edge, built as it is given.
    let place_as = |o2: &BilateralOffer, n: u32| {
        let who = w.who_of(&o2.key);
        tb::bilateral_offer_place_as(&w.lib, &w.anchor(n), &w.script("KpfOfferPlaceBilateral"), o2, o2.least().max(NOTE_MIN) as u64, w.payer(who, &[fund_big(xk(who), n, 6_000)])).expect("built")
    };
    let cases: Vec<(&str, BilateralOffer, Option<&str>)> = vec![
        ("side 0", BilateralOffer { side: 0, ..o }, Some("a side is 1 (A) or 2 (B)")),
        ("side 3", BilateralOffer { side: 3, ..o }, Some("a side is 1 (A) or 2 (B)")),
        ("side 2", BilateralOffer { side: 2, ..o }, None),
        ("a base below nothing", BilateralOffer { base: -1, ..o }, Some("a price, a gift and the margin read are 0 to MARGIN_MAX")),
        ("a base of MARGIN_MAX", BilateralOffer { base: MARGIN_MAX, ..o }, None),
        ("a base above MARGIN_MAX", BilateralOffer { base: MARGIN_MAX + 1, ..o }, Some("a price, a gift and the margin read are 0 to MARGIN_MAX")),
        ("a price below nothing", BilateralOffer { price: -1, ..o }, Some("a price, a gift and the margin read are 0 to MARGIN_MAX")),
        ("a price of nothing", BilateralOffer { price: 0, ..o }, None),
        ("a price of MARGIN_MAX", BilateralOffer { price: MARGIN_MAX, ..o }, None),
        ("a price above MARGIN_MAX", BilateralOffer { price: MARGIN_MAX + 1, ..o }, Some("a price, a gift and the margin read are 0 to MARGIN_MAX")),
        ("a gift below nothing", BilateralOffer { gift: -1, ..o }, Some("a price, a gift and the margin read are 0 to MARGIN_MAX")),
        ("a gift of MARGIN_MAX", BilateralOffer { gift: MARGIN_MAX, ..o }, None),
        ("a gift above MARGIN_MAX", BilateralOffer { gift: MARGIN_MAX + 1, ..o }, Some("a price, a gift and the margin read are 0 to MARGIN_MAX")),
        ("an expiry below nothing", BilateralOffer { expiry: -1, ..o }, Some("an expiry is a time below the lock-time threshold, or 0")),
        ("no expiry", BilateralOffer { expiry: 0, ..o }, None),
        ("an expiry a DAA below the threshold", BilateralOffer { expiry: 499_999_999_999, ..o }, None),
        ("an expiry at the threshold", BilateralOffer { expiry: 500_000_000_000, ..o }, Some("an expiry is a time below the lock-time threshold, or 0")),
    ];
    for (k, (what, o2, why)) in cases.iter().enumerate() {
        assert_eq!(offer_place_refusal(o2, o2.least().max(NOTE_MIN)), *why, "{what}: the model");
        let b2 = place_as(o2, 110 + k as u32);
        if why.is_some() {
            refused_at(what, &b2, &w.keys, 1);
        } else {
            ok(what, &b2, &w.keys);
        }
    }
    // A note to one taker, and of no position (its hash not read): placed all the same, taken by nobody.
    ok("a note to one key", &place_as(&BilateralOffer { to: xk(&w.c), ..o }, 140), &w.keys);
    ok("a note of no position", &place_as(&BilateralOffer { h: [7; 32], ..o }, 141), &w.keys);
    // The anchor's place shown another object: a position, an order, a note.
    let ord = BilateralOrder { tpl: w.tpl(&w.m1).hash(), owner: xk(&w.a), direction: LONG, left: SC, price: P10, margin: 20 * KAS, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
    for (what, h) in [("a position", x.hash()), ("an order", ord.hash()), ("a note", o.hash())] {
        refused_at(&format!("place: the anchor's place shown {what}"), &swap_in(&w, &b, 0, &h), &w.keys, 1);
    }
}

/// `cancel`: the leaver's key alone, all the note holds to it at the note's index, nothing under the id.
#[test]
fn offer_cancel() {
    let w = world();
    let x = w.ab(10, P10);
    let o = offer_a(&x, 3 * KAS, KAS);
    let n = w.note(&o, 5 * KAS, 200);
    let b = tb::bilateral_offer_cancel(&w.lib, &n, &w.script("KpfOfferPlaceBilateral"), w.payer(&w.a, &coin(&w.a, 201))).expect("cancelled");
    let sg = ok("a note cancelled", &b, &w.keys);
    assert_eq!((sg.tx.outputs[0].script_public_key.clone(), sg.tx.outputs[0].value as i64), (p2pk_spk(&o.key), 5 * KAS), "all it holds, to the leaver, at the note's index");
    println!("a note cancelled: {} bytes, storage mass {}", sg.mass.size, sg.mass.storage);
    refused_at("the leaver a sompi short", &set_value(&b, 0, 5 * KAS as u64 - 1), &w.keys, 1);
    refused_at("paid to another key", &{
        let mut c = b.clone();
        c.tx.outputs[0].script_public_key = p2pk_spk(&xk(&w.c));
        c
    }, &w.keys, 1);
    refused_at("signed by another key", &with_arg(&b, 1, 11, Arg::Sig(xk(&w.c))), &w.keys, 1);
    refused_at("the price shown a sompi off", &with_arg(&b, 1, 7, iv(o.price + 1)), &w.keys, 1);
    let mut again = b.clone();
    again.tx.outputs[0].script_public_key = hash_spk(&w.lib, &o.hash());
    again.tx.outputs[0].covenant = Some(CovenantBinding { authorizing_input: 0, covenant_id: w.oid });
    refused_at("the note written again under the id", &again, &w.keys, 1);
    // The note's place shown a position, an order or an anchor.
    for (what, h) in [("a position", x.hash()), ("an anchor", anchor_bilateral_hash())] {
        refused_at(&format!("cancel: the note's place shown {what}"), &swap_in(&w, &b, 0, &h), &w.keys, 1);
    }
}

/// `refund`: from its expiry, a DAA early refused; of no expiry after ninety days, a DAA short refused; the leaver paid
/// all but `PAY_MIN`, which is the sender's.
#[test]
fn offer_refund() {
    let w = world();
    let x = w.ab(10, P10);
    let o = offer_a(&x, 3 * KAS, KAS);
    let n = w.note(&o, 5 * KAS, 300);
    let late = vec![fund_at(xk(&w.c), 301, 9_000)];
    let (b, to_key, k) = tb::bilateral_offer_refund(&w.lib, &n, &w.script("KpfOfferPlaceBilateral"), w.payer(&w.c, &late)).expect("refunded");
    assert_eq!((to_key, k), (5 * KAS - PAY_MIN, PAY_MIN), "all but PAY_MIN to the leaver; PAY_MIN the sender's");
    let sg = ok("a note refunded at its expiry", &b, &w.keys);
    assert_eq!(sg.tx.outputs[0].value as i64, to_key);
    println!("a note refunded: {} bytes, storage mass {}", sg.mass.size, sg.mass.storage);
    let why = "the note is refunded from its expiry, or after 90 days unchanged where it has none";
    assert_eq!(offer_refund_refusal(&o, 5 * KAS, 8_999, 0), Some(why));
    assert_eq!(offer_refund_refusal(&o, 5 * KAS, 9_000, 0), None);
    refused_at("an input a DAA before the expiry", &with_daa(&b, 2, 8_999), &w.keys, 1);
    assert!(tb::bilateral_offer_refund(&w.lib, &n, &w.script("KpfOfferPlaceBilateral"), w.payer(&w.c, &[fund_at(xk(&w.c), 302, 8_999)])).is_err(), "the builder finds no input at or after the expiry");
    refused_at("the leaver a sompi short", &set_value(&b, 0, (to_key - 1) as u64), &w.keys, 1);
    // A note of no expiry: ninety days less one refused, ninety taken.
    let o0 = BilateralOffer { expiry: 0, ..o };
    let n0 = w.note(&o0, 5 * KAS, 303);
    let (b0, _, _) = tb::bilateral_offer_refund(&w.lib, &n0, &w.script("KpfOfferPlaceBilateral"), w.payer(&w.c, &coin(&w.c, 304))).expect("refunded");
    ok("a note of no expiry after ninety days", &b0, &w.keys);
    assert_eq!(offer_refund_refusal(&o0, 5 * KAS, 0, IDLE_DAA - 1), Some(why));
    refused_at("ninety days less one", &with_arg(&b0, 1, 1, bv(&sm8(IDLE_DAA - 1))), &w.keys, 1);
    let mut young = b0.clone();
    young.tx.inputs[0].sequence = (IDLE_DAA - 1) as u64;
    assert!(run(&young, &w.keys).is_err(), "the note's input is held to the age the script is told");
    // A note below a note's least is refunded by nobody (no placement writes one).
    assert_eq!(offer_refund_refusal(&o, NOTE_MIN - 1, 9_000, 0), Some("a note is refunded holding a note's least at the least"));
    refused_at("a note below a note's least", &with_amount(&set_value(&b, 0, (NOTE_MIN - 1 - PAY_MIN) as u64), 0, (NOTE_MIN - 1) as u64), &w.keys, 1);
}

// ============================================================================ the side taken

/// `take`: the key, the side's cooldown and its margin by `delta` alone change; the leaver is paid the price, the
/// margin added since the offer and the note's coins less the gift, to the sompi, and not `delta`.
#[test]
fn offer_take() {
    let w = world();
    let x = w.ab(10, P10);
    let o = offer_a(&x, 3 * KAS, KAS);
    // Two KAS added to A's side after the offer (its auto top-up): the note stands.
    let added = x.added(SIDE_A, 2 * KAS, 6_000, 6_000).expect("added");
    assert!(o.of_position(&added), "an addition leaves the note standing");
    let pos = w.live(&added, added.pot(), 6_100, 400);
    let note = w.note(&o, 5 * KAS, 401);
    let (b, next) = w.take(&pos, &note, &w.n, KAS, 402, 6_300).expect("taken");
    let sg = ok("a side taken", &b, &w.keys);
    println!("a side of one leg taken: {} bytes, storage mass {}", sg.mass.size, sg.mass.storage);
    assert_eq!(Bilateral { a_key: added.a_key, a_margin: added.a_margin, a_cooldown: added.a_cooldown, ..next.clone() }, added, "nothing else changes");
    assert_eq!((next.a_key, next.a_margin, next.a_cooldown), (xk(&w.n), 23 * KAS, 6_100 + LATE), "the newcomer's key, the margin and delta, the cooldown a hand-over writes");
    let paid = 3 * KAS + 2 * KAS + (5 * KAS - KAS);
    assert_eq!(offer_paid_least(&added, &o, 5 * KAS), Some(paid), "the price, the 2 KAS added since the offer, the note's 5 KAS less the gift");
    let last = sg.tx.outputs.len() - 1;
    assert_eq!((sg.tx.outputs[last].script_public_key.clone(), sg.tx.outputs[last].value as i64), (p2pk_spk(&x.a_key), paid), "the leaver paid at the place of input 0 from the end, delta not paid");
    assert_eq!(sg.tx.outputs[0].value as i64, added.pot() + KAS, "the position holds what it held and delta");
    refused_at("the leaver a sompi short", &set_value(&b, last, (paid - 1) as u64), &w.keys, 1);
    refused_at("the position a sompi short of what it held and delta", &set_value(&b, 0, (added.pot() + KAS - 1) as u64), &w.keys, 1);
    // The model's refusal of a payment a sompi short, and of a written position not the model's.
    assert_eq!(offer_take_refusal(&shown_of(&pos), &o, 5 * KAS, xk(&w.n), KAS, 6_300, paid - 1).as_deref(), Some("the leaver is paid less than the price, the margin added since the offer and the note's coins less the gift"));
    for (what, bad) in [
        ("the stayer's margin moved", Bilateral { b_margin: next.b_margin - 1, ..next.clone() }),
        ("the side's margin without delta", Bilateral { a_margin: next.a_margin - KAS, ..next.clone() }),
        ("the cooldown not written", Bilateral { a_cooldown: added.a_cooldown, ..next.clone() }),
        ("the leaver's key kept", Bilateral { a_key: x.a_key, ..next.clone() }),
        ("the position cooldown moved", Bilateral { cooldown: next.cooldown + 1, ..next.clone() }),
    ] {
        refused_at(&format!("the position written: {what}"), &set_spk(&w, &b, 0, &bad.hash()), &w.keys, 1);
    }
    // Paid elsewhere: to the stayer, or at an output before the inputs' count.
    let mut elsewhere = b.clone();
    elsewhere.tx.outputs[last].script_public_key = p2pk_spk(&x.b_key);
    refused_at("the payment to another key", &elsewhere, &w.keys, 1);
    let mut early = b.clone();
    early.tx.outputs.pop();
    early.tx.outputs.insert(2, TransactionOutput { value: paid as u64, script_public_key: p2pk_spk(&x.a_key), covenant: None });
    refused_at("the payment at an output before the inputs' count", &early, &w.keys, 1);
}

/// Every rule of 2.3 broken alone, by the model and the script; a third object under the id; unsigned.
#[test]
fn offer_take_refused() {
    let w = world();
    // (B stated once: its cooldown odd, so that A's side's hash and B's differ.)
    let x = Bilateral { b_cooldown: 6_001, ..w.ab(10, P10) };
    let pos = w.at(&x, 500);
    let o = offer_a(&x, 3 * KAS, KAS);
    let note = w.note(&o, 5 * KAS, 501);
    let (b, next) = w.take(&pos, &note, &w.n, 0, 502, 6_200).expect("taken");
    ok("the taking", &b, &w.keys);
    let paid = offer_paid_least(&x, &o, 5 * KAS).expect("paid");
    let model = |o2: &BilateralOffer, x2: &OLive<Bilateral>, n: [u8; 32], delta: i64, f: i64, held: i64| offer_take_refusal(&Shown { x: &x2.s, held, landed: x2.daa as i64 }, o2, 5 * KAS, n, delta, f, offer_paid_least(&x2.s, o2, 5 * KAS).unwrap_or(i64::MAX));
    assert_eq!(model(&o, &pos, xk(&w.n), 0, 6_200, x.pot()), None);
    // Rule 5: the side.
    let o3 = BilateralOffer { side: 3, ..o };
    assert_eq!(model(&o3, &pos, xk(&w.n), 0, 6_200, x.pot()).as_deref(), Some("a side is 1 (A) or 2 (B)"));
    refused_at("a side of 3", &swap_in(&w, &with_arg(&b, 1, T_SIDE, iv(3)), 2, &o3.hash()), &w.keys, 1);
    // Rule 4: the note of another position, or of this one at the other side, or of another key.
    let not_of = "the note is not of this position: its hash leaves out the two margins, the position cooldown and the other side's cooldown, and nothing else";
    for (what, o2) in [
        ("another position's hash", BilateralOffer { h: w.ab(11, P10).offer_hash(SIDE_A).expect("h"), ..o }),
        ("B's side's hash with A's key", BilateralOffer { h: x.offer_hash(SIDE_B).expect("h"), ..o }),
        ("B's key at A's side", BilateralOffer { key: x.b_key, ..o }),
        ("the side B with A's hash and key", BilateralOffer { side: SIDE_B, ..o }),
    ] {
        assert_eq!(model(&o2, &pos, xk(&w.n), 0, 6_200, x.pot()).as_deref(), Some(not_of), "{what}");
        let n2 = w.note(&o2, 5 * KAS, 503);
        let bb = w.take_as(&pos, &n2, &w.n, 0, &next, x.pot() as u64, paid, 504, 6_200);
        refused_at(&format!("a note of {what}"), &bb, &w.keys, 1);
    }
    // Under another id: the note of another registry.
    let mut other = b.clone();
    other.entries[2] = UtxoEntry::new(other.entries[2].amount, other.entries[2].script_public_key.clone(), 6_000, false, Some(Hash::from_bytes([0x61; 32])));
    refused_at("a note under another id", &other, &w.keys, 1);
    // Rule 6: a note to another key; to the taker taken.
    let to_c = BilateralOffer { to: xk(&w.c), ..o };
    assert_eq!(model(&to_c, &pos, xk(&w.n), 0, 6_200, x.pot()).as_deref(), Some("the note names another taker"));
    refused_at("a note to C taken by N", &w.take_as(&pos, &w.note(&to_c, 5 * KAS, 505), &w.n, 0, &next, x.pot() as u64, paid, 506, 6_200), &w.keys, 1);
    let to_n = BilateralOffer { to: xk(&w.n), ..o };
    ok("a note to N taken by N", &w.take(&pos, &w.note(&to_n, 5 * KAS, 507), &w.n, 0, 508, 6_200).expect("taken").0, &w.keys);
    // Rule 7: the newcomer is neither key.
    let one_owner = "a side is handed to neither key of the position";
    for (what, k) in [("the stayer", &w.b), ("the leaver", &w.a)] {
        assert_eq!(model(&o, &pos, xk(k), 0, 6_200, x.pot()).as_deref(), Some(one_owner), "{what}");
        let y = Bilateral { a_key: xk(k), a_cooldown: next.a_cooldown, ..x.clone() };
        let bb = tb::bilateral_offer_take_as(&w.lib, &pos, &note, &w.script("KpfOfferTakeBilateral"), xk(k), 0, &y, x.pot() as u64, paid, 3, w.payer(k, &[fund_at(xk(k), 509, 6_200)])).expect("built");
        refused_at(&format!("taken by {what}'s key"), &bb, &w.keys, 1);
    }
    // Rule 8: the side's margin below the base, a sompi; at the base taken.
    let high = BilateralOffer { base: x.a_margin + 1, ..o };
    assert_eq!(model(&high, &pos, xk(&w.n), 0, 6_200, x.pot()).as_deref(), Some("the side's margin is below what the note read"));
    refused_at("the base a sompi above the side's margin", &w.take_as(&pos, &w.note(&high, 5 * KAS, 510), &w.n, 0, &next, x.pot() as u64, paid, 511, 6_200), &w.keys, 1);
    // No floor on the stayer's margin (review T33's Q7): a stayer that withdrew is taken.
    let lower = Bilateral { b_margin: x.b_margin - 5 * KAS, ..x.clone() };
    assert!(o.of_position(&lower), "the stayer's margin is out of h");
    let lp = w.at(&lower, 512);
    ok("the stayer's margin lower", &w.take(&lp, &note, &w.n, 0, 513, 6_200).expect("taken").0, &w.keys);
    // Rule 9: delta below nothing, and the side's margin with it past MARGIN_MAX; at MARGIN_MAX taken.
    let over = "the margin the taker adds is below nothing or takes the side's margin past MARGIN_MAX";
    assert_eq!(model(&o, &pos, xk(&w.n), -1, 6_200, x.pot()).as_deref(), Some(over));
    let neg = Bilateral { a_margin: x.a_margin - 1, ..next.clone() };
    refused_at("delta below nothing", &w.take_as(&pos, &note, &w.n, -1, &neg, x.pot() as u64 - 1, paid, 514, 6_200), &w.keys, 1);
    let top = MARGIN_MAX - x.a_margin;
    assert_eq!(model(&o, &pos, xk(&w.n), top + 1, 6_200, x.pot()).as_deref(), Some(over));
    assert_eq!(model(&o, &pos, xk(&w.n), top, 6_200, x.pot()), None);
    let (bt, nt) = w.take(&pos, &note, &w.n, top, 515, 6_200).expect("taken to MARGIN_MAX");
    ok("the side's margin taken to MARGIN_MAX", &bt, &w.keys);
    assert_eq!(nt.a_margin, MARGIN_MAX);
    let past = Bilateral { a_margin: MARGIN_MAX + 1, ..nt.clone() };
    refused_at("the side's margin a sompi past MARGIN_MAX", &w.take_as(&pos, &note, &w.n, top + 1, &past, (x.pot() + top + 1) as u64, paid, 516, 6_200), &w.keys, 1);
    // Rule 10: the position holds a sompi less than its pot.
    assert_eq!(model(&o, &pos, xk(&w.n), 0, 6_200, x.pot() - 1).as_deref(), Some("the position holds less than its two margins: it is handed to nobody"));
    refused_at("the position a sompi short of its pot", &with_amount(&set_value(&b, 0, (x.pot() - 1) as u64), 0, (x.pot() - 1) as u64), &w.keys, 1);
    // Rule 11: the side's cooldown, a DAA early.
    let cooled = Bilateral { a_cooldown: 7_000, ..x.clone() };
    let o7 = offer_a(&cooled, 3 * KAS, KAS);
    let p7 = w.at(&cooled, 517);
    let n7 = w.note(&o7, 5 * KAS, 518);
    assert_eq!(model(&o7, &p7, xk(&w.n), 0, 6_999, x.pot()).as_deref(), Some("the side is taken no earlier than its cooldown, DAA 7000: show an input that landed at or after it"));
    let (b7, _) = w.take(&p7, &n7, &w.n, 0, 519, 7_000).expect("taken at its cooldown");
    ok("taken at the side's cooldown", &b7, &w.keys);
    refused_at("an input a DAA before the side's cooldown", &with_daa(&b7, 3, 6_999), &w.keys, 1);
    // The position cooldown does not hold a taking (no addition holds it off).
    let busy = Bilateral { cooldown: 9_999, ..x.clone() };
    ok("a position cooldown ahead", &w.take(&w.at(&busy, 520), &w.note(&offer_a(&busy, 3 * KAS, KAS), 5 * KAS, 521), &w.n, 0, 522, 6_200).expect("taken").0, &w.keys);
    // Rule 12: the newcomer's signature; rule 13: a third object under the id.
    refused_at("signed by another key than the newcomer's", &with_arg(&b, 1, T_SIG, Arg::Sig(xk(&w.c))), &w.keys, 1);
    refused_at("a third object under the id", &with_third_object(&w, &b, &w.n), &w.keys, 1);
    // The fields shown a sompi off: each is in the note's hash.
    for (what, k, v) in [("the base", T_BASE, o.base - 1), ("the price", T_PRICE, o.price - 1), ("the gift", T_GIFT, o.gift + 1), ("the expiry", T_EXPIRY, o.expiry + 1)] {
        refused_at(&format!("{what} shown a sompi off"), &with_arg(&b, 1, k, iv(v)), &w.keys, 1);
    }
    refused_at("`to` shown as the newcomer's key", &with_arg(&b, 1, T_TO, bv(&xk(&w.n))), &w.keys, 1);
    refused_at("the newcomer shown another key", &with_arg(&b, 1, T_N, bv(&xk(&w.c))), &w.keys, 1);
    refused_at("f past the inputs", &with_arg(&b, 1, T_F, iv(9)), &w.keys, 1);
    refused_at("delta shown and not written", &with_arg(&b, 1, T_DELTA, iv(KAS)), &w.keys, 1);
}

/// Review T33's Q8 (row 6 of the attacks): the stayer may liquidate the newcomer at a grid time up to a max delay before
/// the taking. Without `delta` a side near its maintenance is liquidated (its end answered right); with `delta` the
/// same liquidation's end is answered wrong. The tool's check (`short_of_maintenance`) says the same.
#[test]
fn offer_take_delta() {
    let w = world();
    let x = w.ab(10, P10);
    let p = [P10 * 83 / 100];
    assert_eq!(x.short_of_maintenance(SIDE_A, 0, &p), Some(true), "A long at 8.3: below its maintenance and the tolerance");
    assert_eq!(x.short_of_maintenance(SIDE_A, 2 * KAS, &p), Some(false), "with 2 KAS more it is not");
    let pos = w.at(&x, 600);
    let o = offer_a(&x, 0, 0);
    let note = w.note(&o, 5 * KAS, 601);
    for (delta, right) in [(0, true), (2 * KAS, false)] {
        let (b, next) = w.take(&pos, &note, &w.n, delta, 602, 6_200).expect("taken");
        ok("taken", &b, &w.keys);
        // B states a liquidation of A at a grid time before the taking (its time has come: 0).
        let t0 = 6_100;
        // (Build STEP, docs/DESIGN-LAYOUT-W3.md 2: at 8.3 a step of the leg restores A, and the whole is refused. The
        // step of the least cut without delta, stated on the position the taking wrote: right where A is below its line,
        // wrong where the newcomer's delta lifts it.)
        let x0 = x.passed(SIDE_A, xk(&w.n), 6_000, 6_200, x.pot()).expect("passed");
        let u0 = x0.least_step(SIDE_A, 1, &x0.trace(&p)).expect("a step without delta");
        let (st, tk) = next.step_stated(SIDE_A, 1, u0, &p, t0, next.pot()).expect("stated as KpfBiState takes it");
        let on = next.bound(KIND_POSITION_LIQUIDATE, SIDE_A, t0);
        assert_eq!(on.end_right(KIND_POSITION_LIQUIDATE, &tk, &st.stater_key, &st.outs, st.held), right, "delta {delta}: the model's verdict of the liquidation's end");
        let q = OLive { value: (st.held + 2 * st.bond) as u64, s: Pointed { st, disputer: xk(&w.w), point: 0 }, id: Some(w.oid), op: op(603), daa: DISPUTED };
        for verdict in [right, !right] {
            let (eb, _) = tb::bilateral_answer_withdraw(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerWithdraw"), xk(&w.c), w.payer(&w.c, &coin(&w.c, 604)), Some(verdict)).expect("an answer");
            assert_eq!(accepted(&eb, &w.keys), verdict == right, "delta {delta}: the end twin takes the verdict {right} alone");
        }
    }
}

// ============================================================================ the note beside what happens to the position

/// T29-8 narrowed: additions to either side at each earliest time, then the taking; the leaver is paid what was added
/// to its own side (row 4 of the attacks: the note survives, and the taking of the position as it now stands is taken).
#[test]
fn offer_survives_additions() {
    let w = world();
    let x = w.ab(10, P10);
    let o = offer_a(&x, 3 * KAS, KAS);
    let note = w.note(&o, 5 * KAS, 700);
    let mut pos = w.at(&x, 701);
    for (k, side) in [SIDE_A, SIDE_B, SIDE_A, SIDE_B].into_iter().enumerate() {
        let f = pos.s.cooldown.max(6_000) as u64;
        let (ab, y) = tb::bilateral_deposit(&w.lib, &pos, &w.script("KpfBiDeposit"), side, NOTE_MIN, w.payer(&w.f, &[fund_at(xk(&w.f), 702 + k as u32, f)])).expect("added");
        let sg = ok("an addition", &ab, &w.keys);
        assert!(o.of_position(&y), "the note stands after addition {k}");
        pos = nth(&sg, 0, y, f + 10);
        let (tb_, _) = w.take(&pos, &note, &w.n, 0, 710 + k as u32, f + 10).expect("taken");
        ok(&format!("taken after addition {k}, its position cooldown not waited for"), &tb_, &w.keys);
    }
    let (_, next) = w.take(&pos, &note, &w.n, 0, 720, 9_000).expect("taken");
    assert_eq!(offer_paid_least(&pos.s, &o, 5 * KAS), Some(3 * KAS + 2 * NOTE_MIN + 4 * KAS), "the leaver paid the 0.4 KAS added to its side");
    assert_eq!(next.b_margin, x.b_margin + 2 * NOTE_MIN, "the stayer's additions stay its own");
}

/// The stayer's statement that ends wrong, lapses or is voided leaves the note (its cooldown is out of `h`); its
/// withdrawal applied at prices equal to every entry leaves the root, its margin lower (review T33's Q7), and the
/// leaver's time as it was: the statement layout retired EXIT-ONE's (D) (docs/DESIGN-LAYOUT-W3.md, 4.1), so the note
/// stands and is taken, as before (D), and T34-2 (a note set aside by a re-strike, taken when the entries are struck
/// back) is as review T34 left it, the leaver's loop cancelling its notes of no position; row 3 of the attacks. While a statement stands the position is its object and nothing
/// takes it (row 2).
#[test]
fn offer_survives_stayer_statement() {
    let w = world();
    let x = w.ab(10, P10);
    let o = offer_a(&x, 3 * KAS, KAS);
    let note = w.note(&o, 5 * KAS, 800);
    let pos = w.at(&x, 801);
    // B withdraws 1 KAS at the entry's price.
    let (st, tk) = x.take(SIDE_B, KAS, &[P10], T0, x.pot()).expect("a withdrawal at the entry");
    let s = w.stated(&pos, &st, &tk.said());
    // Row 2: while it stands, the statement is the position's object.
    let (b, _) = w.take(&pos, &note, &w.n, 0, 802, 6_200).expect("built");
    refused_at("a statement at the position's place", &swap_in(&w, &b, 0, &st.hash()), &w.keys, 1);
    // Answered wrong, lapsed or voided: the position as bound, B's cooldown written (odd).
    let bound = x.bound(KIND_POSITION_WITHDRAW, SIDE_B, T0);
    assert!(bound.b_cooldown % 2 == 1 && o.of_position(&bound), "the stayer's cooldown is out of h");
    let (bb, after) = w.take(&w.at(&bound, 803), &note, &w.n, 0, 804, 6_200).expect("taken");
    ok("taken after the stayer's statement ended wrong, lapsed or void", &bb, &w.keys);
    assert_eq!(after.b_cooldown, bound.b_cooldown, "the stayer's cooldown carried");
    // Applied at the entry: the root as it was, B's margin lower.
    let sg = ok("applied", &tb::bilateral_apply(&w.lib, &s, &w.script("KpfStmtApply"), w.payer(&w.f, &coin(&w.f, 805))).expect("applied"), &w.keys);
    let applied = bound.took(SIDE_B, KAS, &tk.rows).expect("the withdrawal applied");
    assert_eq!((applied.legs_root(), applied.b_margin), (x.legs_root(), x.b_margin - KAS));
    assert_eq!(applied.a_cooldown, x.a_cooldown, "the leaver's time as it was ((D) retired)");
    assert!(o.of_position(&applied), "a withdrawal at every entry's price keeps the root and the leaver's time: the note stands");
    let lp = nth(&sg, 0, applied.clone(), 7_000);
    let (bt, _) = w.take(&lp, &note, &w.n, 0, 806, 7_000).expect("the note taken after the stayer's applied withdrawal");
    ok("the note taken after the stayer's applied withdrawal at every entry's price", &bt, &w.keys);
}

/// What ends a note (2.5): the leaver's own statement; a withdrawal applied at a price off the entry; the stayer's
/// addition, withdrawal and application (row 1 of the attacks: its cost); a merge (row 5); a net; a hand-over of
/// either side; a taking.
#[test]
fn offer_dies() {
    let w = world();
    let x = w.ab(10, P10);
    let o = offer_a(&x, 3 * KAS, KAS);
    let note = w.note(&o, 5 * KAS, 900);
    let dead = |what: &str, y: &Bilateral, n: u32| {
        assert!(!o.of_position(y), "{what}: the model");
        let next = y.passed(SIDE_A, xk(&w.n), 6_000, 9_000, y.pot()).unwrap_or_else(|_| y.clone());
        let paid = offer_paid_least(y, &o, 5 * KAS).unwrap_or(9 * KAS);
        refused_at(&format!("a note after {what}"), &w.take_as(&w.at(y, n), &note, &w.n, 0, &next, y.pot() as u64, paid, n + 1, 9_000), &w.keys, 1);
    };
    // The leaver's own statement: its cooldown is in h.
    dead("the leaver's statement", &x.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0), 901);
    // The stayer's withdrawal applied at a price off the entry: the root struck again.
    let (_, tk) = x.take(SIDE_B, KAS, &[P10 * 99 / 100], T0, x.pot()).expect("a withdrawal");
    let off = x.bound(KIND_POSITION_WITHDRAW, SIDE_B, T0).took(SIDE_B, KAS, &tk.rows).expect("applied");
    dead("the stayer's withdrawal off the entry", &off, 903);
    // Row 1: the stayer adds 0.2 KAS, withdraws 0.1 at its next grid time and applies it; what it costs.
    let pos = w.at(&x, 905);
    let (ab, y) = tb::bilateral_deposit(&w.lib, &pos, &w.script("KpfBiDeposit"), SIDE_B, NOTE_MIN, w.payer(&w.b, &coin(&w.b, 906))).expect("added");
    let s1 = ok("the stayer's addition", &ab, &w.keys);
    let ly = nth(&s1, 0, y.clone(), 6_000);
    let (sb, st, tk) = tb::bilateral_withdraw(&w.lib, &ly, &w.script("KpfBiState"), SIDE_B, PAY_MIN, &[P10 * 99 / 100], T0, w.payer(&w.b, &coin(&w.b, 907))).expect("a withdrawal");
    let s2 = ok("the stayer's withdrawal", &sb, &w.keys);
    let s = nth(&s2, 0, st, LANDED);
    let s3 = ok("applied", &tb::bilateral_apply(&w.lib, &s, &w.script("KpfStmtApply"), w.payer(&w.b, &coin(&w.b, 908))).expect("applied"), &w.keys);
    let fees = (s1.fee + s2.fee + s3.fee) as i64 + 3 * 200_000;
    println!("row 1: the stayer ends the note for {:.4} KAS of fees and copies' fees, the 0.2 KAS its own (added) less 0.1 withdrawn", fees as f64 / KAS as f64);
    assert!(fees < 2 * KAS / 100 + KAS / 100, "about 0.02 KAS");
    let after = y.bound(KIND_POSITION_WITHDRAW, SIDE_B, T0).took(SIDE_B, PAY_MIN, &tk.rows).expect("applied");
    dead("the stayer's re-strike", &after, 909);
    // A merge of the position with another of the two keys.
    let z = w.ab(4, P10);
    let (gb, one) = w.merge(&w.at(&x, 911), &w.at(&z, 912), false, 913, 6_300).expect("merged");
    ok("the merge", &gb, &w.keys);
    dead("a merge", &one, 914);
    // A net of the merged position's two legs.
    let lone = w.live(&one, one.pot(), 6_000, 916);
    let (_, net) = tb::bilateral_net(&w.lib, &lone, &w.script("KpfBiNet"), 0, 1, one.net_entry(0, 1).expect("an entry"), false, w.payer(&w.f, &[fund_at(xk(&w.f), 917, 7_000)])).expect("netted");
    if let BilateralNet::Goes(netted) = net {
        dead("a net", &netted, 918);
    }
    // A hand-over of either side, and a taking.
    dead("a hand-over of the leaver's side", &x.passed(SIDE_A, xk(&w.c), 6_000, 6_000, x.pot()).expect("passed"), 920);
    dead("a hand-over of the stayer's side", &x.passed(SIDE_B, xk(&w.c), 6_000, 6_000, x.pot()).expect("passed"), 922);
    let (_, taken) = w.take(&w.at(&x, 924), &note, &w.n, 0, 925, 6_200).expect("taken");
    assert!(!o.of_position(&taken), "a taking ends the note: the side's key changed");
}

/// Odd stays odd (rule 11): a side whose holder stated is taken odd, and the newcomer's key alone never merges it
/// (T32-8, inherited). Row 9 of the attacks: a leaver that offers to a key of its own clears neither its parity nor
/// its cooldown.
#[test]
fn offer_parity_kept() {
    let w = world();
    let base = w.ab(10, P10);
    for (t, landed, want) in [(7_001i64, 6_000u64, 7_001i64), (6_001, 6_000, 6_101), (6_000, 6_000, 6_100), (0, 6_051, 6_152)] {
        let x = Bilateral { a_cooldown: t, ..base.clone() };
        let o = offer_a(&x, 0, 0);
        let pos = w.live(&x, x.pot(), landed, 1_000);
        let (b, next) = w.take(&pos, &w.note(&o, 5 * KAS, 1_001), &w.n, 0, 1_002, t.max(6_000) as u64).expect("taken");
        ok("a taking", &b, &w.keys);
        assert_eq!((next.a_cooldown, next.a_cooldown % 2), (want, t % 2), "A's time {t}, landed {landed}: the parity kept");
        let bad = Bilateral { a_cooldown: want + 1, ..next.clone() };
        refused_at("the parity not kept", &set_spk(&w, &b, 0, &bad.hash()), &w.keys, 1);
    }
    // The newcomer's key alone never merges an odd side.
    let x = Bilateral { a_cooldown: 7_001, ..base.clone() };
    let (_, next) = w.take(&w.at(&x, 1_010), &w.note(&offer_a(&x, 0, 0), 5 * KAS, 1_011), &w.n, 0, 1_012, 7_001).expect("taken");
    let y = w.matched(&w.m1, &w.n, &w.b, 4, P10, 20 * KAS, 20 * KAS, false);
    let s1 = Shown { x: &next, held: next.pot(), landed: 7_100 };
    let s2 = Shown { x: &y, held: y.pot(), landed: 6_000 };
    assert_eq!(merge_refusal(&s1, &s2, 9_000, By::A), Some("the signer's own time is odd: a position a side stated on is merged or netted by the other side's key alone, or by both"), "the newcomer's key alone");
    assert_eq!(merge_refusal(&s1, &s2, 9_000, By::B), None, "the stayer's key alone merges it");
}

/// A side taken twice in a row, then a max delay between (row 12 of the attacks: hand-overs every half max delay are
/// bounded so), and a note taken after its expiry (row 10: soft; the bound is the expiry of one hour the tool writes
/// and the refund from it).
#[test]
fn offer_twice_then_late() {
    let w = world();
    let x = w.ab(10, P10);
    let pos = w.live(&x, x.pot(), 6_000, 1_100);
    let o = offer_a(&x, KAS, 0);
    let (b, first) = w.take(&pos, &w.note(&o, 5 * KAS, 1_101), &w.n, 0, 1_102, 6_000).expect("taken");
    let sg = ok("the first taking", &b, &w.keys);
    assert_eq!(first.a_cooldown, 6_000 + LATE);
    // N offers it on at once: the second waits for the cooldown the first wrote.
    let o2 = first.offered(SIDE_A, KAS, 0, [0; 32], 9_000).expect("offered on");
    let lp = nth(&sg, 0, first.clone(), 6_010);
    let n2 = w.note(&o2, 5 * KAS, 1_103);
    assert!(w.take(&lp, &n2, &w.c, 0, 1_104, 6_099).is_err(), "the builder finds no input at or after the side's cooldown");
    let (b2, second) = w.take(&lp, &n2, &w.c, 0, 1_105, 6_100).expect("taken again");
    ok("the second taking at the cooldown", &b2, &w.keys);
    refused_at("the second taking a DAA early", &with_daa(&b2, 3, 6_099), &w.keys, 1);
    assert_eq!(second.a_cooldown, 6_010 + LATE, "then a max delay after the position landed");
    // Taken after its expiry (soft): the script does not read it.
    let stale = BilateralOffer { expiry: 6_001, ..o };
    let (b3, _) = w.take(&pos, &w.note(&stale, 5 * KAS, 1_106), &w.n, 0, 1_107, 9_000).expect("taken after the expiry");
    ok("a note taken after its expiry", &b3, &w.keys);
    assert_eq!(OFFER_EXPIRY_DEFAULT, 36_000, "the tool's expiry: one hour");
}

// ============================================================================ legs, one hash for two, the stayer

/// One to six legs, marked and not: offered and taken; the legs are not read.
#[test]
fn offer_legs() {
    let w = world();
    let mut r = Rng(0x0ff_e4);
    for marked in [false, true] {
        for n in 1..=6usize {
            let parts: Vec<Bilateral> = (0..n).map(|k| {
                let m = if marked && k % 2 == 1 { &w.m2 } else { &w.m1 };
                if k % 2 == 0 { w.matched(m, &w.a, &w.b, r.range(2, 9), P10, 20 * KAS, 20 * KAS, marked) } else { w.matched(m, &w.b, &w.a, r.range(1, 5), P10 * 11 / 10, 20 * KAS, 20 * KAS, marked) }
            }).collect();
            let x = merged(&parts);
            assert_eq!((x.legs_n() as usize, x.marked()), (n, marked));
            for side in [SIDE_A, SIDE_B] {
                let o = x.offered(side, KAS, 0, [0; 32], 9_000).expect("offered");
                let (b, next) = w.take(&w.at(&x, 1_200), &w.note(&o, 5 * KAS, 1_201), &w.n, 0, 1_202, 6_200).expect("taken");
                let sg = ok(&format!("{n} legs, side {side}, marked {marked}"), &b, &w.keys);
                assert_eq!((next.legs.clone(), next.count), (x.legs.clone(), x.count), "the legs and the count carried");
                if side == SIDE_A && !marked {
                    println!("{n} legs: a side taken {} bytes, storage mass {}", sg.mass.size, sg.mass.storage);
                }
            }
        }
    }
}

/// R10: two positions of one hash (two fills of the same orders at one price) share a note: either is taken, and each
/// taking pays the leaver whole of the position it takes.
#[test]
fn offer_same_h() {
    let w = world();
    let x = w.ab(10, P10);
    let y = x.added(SIDE_A, KAS, 6_000, 6_000).expect("added");
    let o = offer_a(&x, 2 * KAS, 0);
    assert!(o.of_position(&x) && o.of_position(&y), "one note of both");
    let note = w.note(&o, 5 * KAS, 1_300);
    for (what, p, n) in [("the first", &x, 1_301u32), ("the second", &y, 1_303)] {
        let (b, _) = w.take(&w.at(p, n), &note, &w.n, 0, n + 1, 6_200).expect("taken");
        let sg = ok(&format!("{what} position taken by the one note"), &b, &w.keys);
        let last = sg.tx.outputs.len() - 1;
        assert_eq!(sg.tx.outputs[last].value as i64, 2 * KAS + (p.a_margin - x.a_margin) + 5 * KAS, "{what}: the leaver whole");
    }
}

/// The stayer is as it was (2,000 prices): its due at each price, its counter margin and its price promised; the pot
/// grows by `delta` alone, which is the newcomer's.
#[test]
fn offer_stayer_unchanged() {
    let w = world();
    let mut r = Rng(0x57a_7e);
    let x = w.ab(10, P10);
    let o = offer_a(&x, KAS, 0);
    for delta in [0, KAS, 7 * KAS] {
        let (next, _) = x.taken(&o, xk(&w.n), delta, 6_000, 6_200, x.pot(), 5 * KAS).expect("taken");
        assert_eq!((next.b_key, next.b_margin, next.b_counter_margin, next.a_counter_margin, next.birth, next.b_cooldown), (x.b_key, x.b_margin, x.b_counter_margin, x.a_counter_margin, x.birth, x.b_cooldown));
        for _ in 0..2_000 / 3 + 1 {
            let p = [r.range(1, 3 * P10)];
            let (before, after) = (due_at(&x, SIDE_B, &p), due_at(&next, SIDE_B, &p));
            assert!(after >= before && after <= before + delta, "the stayer's due at {}: {before} before, {after} after", p[0]);
            assert_eq!(unpaid(&next, SIDE_B, &p), unpaid(&x, SIDE_B, &p).saturating_sub(delta).max(0), "what the stayer is left unpaid falls by delta at the most");
        }
    }
}

/// 1,000 notes and positions at random: the engine takes what the model takes; each taken, a byte off is refused.
#[test]
fn offer_random() {
    let w = world();
    let mut r = Rng(0x0ff_3a);
    let (mut taken, mut refused_n) = (0, 0);
    for k in 0..1_000u32 {
        let n = r.range(1, 3) as usize;
        let parts: Vec<Bilateral> = (0..n).map(|_| {
            let (u, p) = (r.range(1, 12), r.range(P10 / 2, 3 * P10 / 2));
            if r.one_in(2) { w.matched(&w.m1, &w.a, &w.b, u, p, 20 * KAS + r.range(0, 10 * KAS), 20 * KAS + r.range(0, 10 * KAS), false) } else { w.matched(&w.m1, &w.b, &w.a, u, p, 20 * KAS + r.range(0, 10 * KAS), 20 * KAS + r.range(0, 10 * KAS), false) }
        }).collect();
        let mut x = merged(&parts);
        x.a_cooldown = [0, 6_100, 6_101, 6_400][r.range(0, 3) as usize];
        x.b_cooldown = [0, 6_201, 6_300][r.range(0, 2) as usize];
        let side = if r.one_in(2) { SIDE_A } else { SIDE_B };
        let to = [[0u8; 32], [0u8; 32], xk(&w.n), xk(&w.c)][r.range(0, 3) as usize];
        let mut o = x.offered(side, r.range(0, 5 * KAS), r.range(0, 4 * KAS), to, 9_000).expect("offered");
        // Breaks the model and the script share: the base above the margin, a note of another side.
        if r.one_in(8) {
            o.base += r.range(1, 3);
        }
        if r.one_in(10) {
            o.h = x.offer_hash(3 - side).expect("h");
        }
        let added = r.range(0, 2) * NOTE_MIN;
        let y = if added > 0 { x.added(side, added, 6_000, x.cooldown.max(6_000)).expect("added") } else { x.clone() };
        let held = y.pot() + if r.one_in(10) { -1 } else { r.range(0, 3) };
        let pos = w.live(&y, held, r.range(5_900, 6_100) as u64, 2_000 + k);
        let note = w.note(&o, o.least() + r.range(0, 5 * KAS), 4_000 + k);
        let by = [&w.n, &w.n, &w.c, &w.b][r.range(0, 3) as usize];
        let delta = if r.one_in(5) { r.range(1, 5 * KAS) } else { 0 };
        let coin_daa = r.range(6_000, 6_500) as u64;
        let least = offer_paid_least(&y, &o, note.value as i64).unwrap_or(i64::MAX);
        let verdict = offer_take_refusal(&Shown { x: &y, held, landed: pos.daa as i64 }, &o, note.value as i64, xk(by), delta, coin_daa as i64, least);
        // Built as the model would write it, whatever its verdict.
        let next = y.passed(side, xk(by), pos.daa as i64, coin_daa as i64, held).map(|mut z| {
            if side == SIDE_A { z.a_margin += delta } else { z.b_margin += delta }
            z
        }).unwrap_or_else(|_| y.clone());
        let b = w.take_as(&pos, &note, by, delta, &next, (held + delta) as u64, least.min(MARGIN_MAX), 6_000 + k, coin_daa);
        let engine = accepted(&b, &w.keys);
        assert_eq!(engine, verdict.is_none(), "case {k}: the model says {verdict:?}, the engine {engine}");
        if engine {
            taken += 1;
            let last = b.tx.outputs.len() - 1;
            let mut off = next.moving();
            let i = r.range(0, off.len() as i64 - 1) as usize;
            off[i] ^= 1 << r.range(0, 7);
            let bad = blake2b_of(&next, &off);
            assert!(!accepted(&set_spk(&w, &b, 0, &bad), &w.keys), "case {k}: a bit of the position written off, at byte {i}");
            assert!(!accepted(&set_value(&b, last, (least - 1) as u64), &w.keys), "case {k}: the leaver a sompi short");
        } else {
            refused_n += 1;
        }
    }
    println!("offer_random: {taken} taken, {refused_n} refused, by the model and the engine alike");
    assert!(taken > 150 && refused_n > 150);
}

/// The state of a position of `x`'s fixed part with the moving part `m` (any bytes).
fn blake2b_of(x: &Bilateral, m: &[u8]) -> [u8; 32] {
    kpf_protocol::committee::blake2b(&[&[0x20u8][..], &x.fixed_hash(), m].concat())
}

// ============================================================================ the attacks of section 8 not shown above

/// Row 7: a false close by the stayer right after the taking is answered wrong like any (the newcomer's watch
/// disputes it within the period: the watch is the loop's, step 3 part B). The close pays the stayer the newcomer's
/// margin; its end is answered wrong, the stayer's bond lost.
#[test]
fn offer_row7_false_close_after() {
    let w = world();
    let x = w.ab(10, P10);
    let (_, next) = w.take(&w.at(&x, 1_400), &w.note(&offer_a(&x, 0, 0), 5 * KAS, 1_401), &w.n, 0, 1_402, 6_200).expect("taken");
    let p = [P10];
    let (st, tk, e) = next.leave(SIDE_B, &p, T0, next.pot()).expect("a close by the stayer");
    assert!(e.pay_a > 0, "a right close pays the newcomer");
    let on = next.bound(KIND_POSITION_CLOSE, SIDE_B, T0);
    let lie = Outs::of(&[Out { key: true, to: next.b_key, value: next.pot() }]).expect("outs");
    let false_st = Statement { outs: lie, ..st };
    assert!(!on.end_right(KIND_POSITION_CLOSE, &tk, &false_st.stater_key, &false_st.outs, false_st.held), "the model: wrong");
    let q = OLive { value: (false_st.held + 2 * false_st.bond) as u64, s: Pointed { st: false_st, disputer: xk(&w.n), point: 0 }, id: Some(w.oid), op: op(1_403), daa: DISPUTED };
    let (eb, right) = tb::bilateral_answer_withdraw(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerClose"), xk(&w.n), w.payer(&w.n, &coin(&w.n, 1_404)), None).expect("answered");
    assert!(!right);
    ok("the false close answered wrong: the position as bound again, the stater's bond lost", &eb, &w.keys);
    println!("row 7: the stayer's bond at stake {} KAS against the newcomer's margin {} KAS (p* {:.3})", false_st.bond as f64 / KAS as f64, next.a_margin as f64 / KAS as f64, next.a_margin as f64 / (next.a_margin + false_st.bond) as f64);
}

/// Row 8: a broken position (its count not its chain's, T32-7) is taken by the script, which reads no leg; the tool
/// refuses it (it is no position a file decodes but for a close by both: `offer take` and `offer place` refuse it).
#[test]
fn offer_row8_broken() {
    let w = world();
    let x = w.ab(10, P10);
    let broken = Bilateral { count: 2, ..x.clone() };
    assert!(broken.check().is_err(), "the model's check refuses it");
    let enc = [vec![27u8], x.terms(), vec![1], kpf_protocol::thin::leg_bytes(&x.legs[0]), broken.moving()].concat();
    assert!(BilateralObj::decode(&enc).is_err() && BilateralObj::decode_to_close(&enc).is_ok(), "only a close by both loads it");
    let o = BilateralOffer { h: broken.offer_hash(SIDE_A).expect("h"), key: x.a_key, side: SIDE_A, base: x.a_margin, price: 0, gift: 0, to: [0; 32], expiry: 9_000 };
    let next = broken.passed(SIDE_A, xk(&w.n), 6_000, 6_200, broken.pot()).expect("passed");
    let b = w.take_as(&w.at(&broken, 1_500), &w.note(&o, 5 * KAS, 1_501), &w.n, 0, &next, broken.pot() as u64, 5 * KAS, 1_502, 6_200);
    ok("the script takes a broken position: the tool's refusal is the only one", &b, &w.keys);
}

// ============================================================================ the forms apart, the library, the sizes

/// The note at a position's, an order's or an anchor's place in the bilateral scripts that open them (each refuses at
/// its own input: no state begins with `i9(31)` but a note's); the two new scripts shown every other object at their
/// objects' places.
#[test]
fn offer_forms_apart() {
    let w = world();
    let x = w.ab(10, P10);
    let o = offer_a(&x, KAS, 0);
    let nh = o.hash();
    let pos = w.at(&x, 1_600);
    let (db, _) = tb::bilateral_deposit(&w.lib, &pos, &w.script("KpfBiDeposit"), SIDE_A, KAS, w.payer(&w.f, &coin(&w.f, 1_601))).expect("added");
    refused_at("KpfBiDeposit shown a note", &swap_in(&w, &db, 0, &nh), &w.keys, 1);
    let (hb, _) = tb::bilateral_hand_over(&w.lib, &pos, &w.script("KpfBiHandOver"), SIDE_A, xk(&w.n), 0, w.payer(&w.n, &coin(&w.n, 1_602))).expect("handed over");
    refused_at("KpfBiHandOver shown a note", &swap_in(&w, &hb, 0, &nh), &w.keys, 1);
    let (sb, _, _) = tb::bilateral_withdraw(&w.lib, &pos, &w.script("KpfBiState"), SIDE_A, KAS, &[P10], T0, w.payer(&w.a, &coin(&w.a, 1_603))).expect("stated");
    refused_at("KpfBiState shown a note", &swap_in(&w, &sb, 0, &nh), &w.keys, 1);
    let cb = tb::bilateral_close_both(&w.lib, &pos, &w.script("KpfBiCloseBoth"), x.a_margin, x.b_margin, w.payer(&w.f, &coin(&w.f, 1_604))).expect("closed");
    refused_at("KpfBiCloseBoth shown a note", &swap_in(&w, &cb, 0, &nh), &w.keys, 1);
    let z = w.ab(4, P10);
    let (gb, _) = w.merge(&pos, &w.at(&z, 1_605), false, 1_606, 6_300).expect("merged");
    refused_at("KpfBiMerge's first shown a note", &swap_in(&w, &gb, 0, &nh), &w.keys, 2);
    refused_at("KpfBiMerge's second shown a note", &swap_in(&w, &gb, 1, &nh), &w.keys, 2);
    let ord = BilateralOrder { tpl: w.tpl(&w.m1).hash(), owner: xk(&w.a), direction: LONG, left: SC, price: P10, margin: 20 * KAS, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
    let ol = OLive { s: ord, value: 20 * KAS as u64, id: Some(w.oid), op: op(1_607), daa: 6_000 };
    let ob = tb::bilateral_cancel(&w.lib, &ol, &w.script("KpfOrderCancel"), w.payer(&w.a, &coin(&w.a, 1_608))).expect("cancelled");
    refused_at("KpfOrderCancel shown a note", &swap_in(&w, &ob, 0, &nh), &w.keys, 1);
    let pb = tb::bilateral_place(&w.lib, &w.anchor(1_609), &w.script("KpfOrderPlace"), &ord, w.payer(&w.a, &coin(&w.a, 1_610))).expect("placed");
    refused_at("KpfOrderPlace's anchor shown a note", &swap_in(&w, &pb, 0, &nh), &w.keys, 1);
    // The two new, shown every other object.
    let (tk, _) = w.take(&pos, &w.note(&o, 5 * KAS, 1_611), &w.n, 0, 1_612, 6_200).expect("taken");
    let (st, _) = x.take(SIDE_A, KAS, &[P10], T0, x.pot()).expect("a withdrawal");
    let pt = Pointed { st, disputer: xk(&w.w), point: 0 };
    for (what, h) in [("an order", ord.hash()), ("an anchor", anchor_bilateral_hash()), ("a statement", st.hash()), ("a disputed point", pt.hash()), ("a note", nh)] {
        refused_at(&format!("KpfOfferTakeBilateral's position shown {what}"), &swap_in(&w, &tk, 0, &h), &w.keys, 1);
    }
    for (what, h) in [("a position", x.hash()), ("an order", ord.hash()), ("an anchor", anchor_bilateral_hash()), ("a statement", st.hash())] {
        refused_at(&format!("KpfOfferTakeBilateral's note shown {what}"), &swap_in(&w, &tk, 2, &h), &w.keys, 1);
    }
    let cn = tb::bilateral_offer_cancel(&w.lib, &w.note(&o, 5 * KAS, 1_613), &w.script("KpfOfferPlaceBilateral"), w.payer(&w.a, &coin(&w.a, 1_614))).expect("cancelled");
    for (what, h) in [("a position", x.hash()), ("an order", ord.hash()), ("an anchor", anchor_bilateral_hash()), ("a statement", st.hash())] {
        refused_at(&format!("KpfOfferPlaceBilateral.cancel shown {what}"), &swap_in(&w, &cn, 0, &h), &w.keys, 1);
    }
    for (name, entry) in [("KpfOfferTakeBilateral", "take")] {
        let c = kpf_protocol::bilateral_artifacts::base(name).expect("pinned");
        let c = c.contracts.values().next().expect("one contract");
        let typed: Vec<&str> = c.entries[entry].params.iter().filter(|p| matches!(p.ty, silverscript_abi::TypeArtifact::FixedBytes { len: 183 })).map(|p| p.name.as_str()).collect();
        assert_eq!(typed, vec!["moving"], "{name}: its moving part typed 183");
    }
}

/// The library of the step: since 8 December 2026 the ten shared scripts, the nineteen and the thirty of a reserve on either
/// side, 59, pass `bilateral_lib_check`; a genesis of one copy each at 6 KAS is within a block and at 5 KAS is not; the tool's
/// least is 7 KAS a copy; `KpfLibCopy` copies the two new scripts; each entry's count of arguments and
/// each size pinned.
#[test]
fn offer_library() {
    let w = world();
    // (59 since 8 December 2026, nothing of the 171 family; 124 before; 60 with the companion of a mark; 55 since one book a market.)
    // (56 since build LEGS: docs/DESIGN-LAYOUT-W3.md, "As built, build LEGS"; 61 with token collateral, T1; 64 with T2;
    // 66 and 67 with T3, at which 6 KAS a copy no longer fits a block.)
    assert_eq!(bilateral_lib_names().len(), 91, "the hold last (docs/DESIGN-STAKE-CAP.md, \"As built\"), the four of the silence before it (docs/DESIGN-SILENCE.md, \"As built\"); before them: 78 with the seven of options (O1) and the four of O2, 79 with the sort's out (S1) of the review line joined, 83 with the four of O3a, 86 with the three of O3b");
    assert_eq!(&BILATERAL[12..14], ["KpfOfferPlaceBilateral", "KpfOfferTakeBilateral"]);
    assert_eq!(bilateral_lib_check(&w.genesis).expect("the library of 113"), w.lib);
    assert_eq!(bilateral_lib_copy_least(1), 9 * KAS as u64, "(86 + 2 + 2 + 6) x 4 x 10^12 / 450,000 is 8.53 KAS: 9 KAS a copy (8.27 for the 83 before O3b, 7.91 and 8 KAS for the 79 before O3a, 7.82 for the 78 before the review line was joined, 7.47 for the 74 before O2; 6.84 and 7 KAS for the 67 before O1; (6.58 for the 64 before T3, 6.31 for the 61 before T2; 6 for the 56 before token collateral)");
    let funds = vec![KeyUtxo { amount: 3_000 * KAS as u64, ..fund_at(xk(&w.f), 1_700, 6_000) }];
    // (Of the 79 since the review line was joined, 7 KAS a copy no longer fits a block; 8 KAS does.)
    for (value, within) in [(11, true), (9, true), (8, false), (7, false), (6, false)] {
        let r = bilateral_lib_genesis(1, value * KAS as u64, None, w.payer(&w.f, &funds));
        let at = r.map(|(g, _)| run(&g, &w.keys).map(|s| (s.mass.size, s.mass.storage)));
        match &at {
            Ok(Ok((size, storage))) => println!("a library of 59 at {value} KAS a copy: {size} bytes, storage mass {storage} of 500,000"),
            other => println!("a library of 59 at {value} KAS a copy: not a transaction a block takes ({})", format!("{other:?}").chars().take(100).collect::<String>()),
        }
        assert_eq!(matches!(at, Ok(Ok((_, s))) if s <= 500_000), within, "{value} KAS a copy");
    }
    let sizes: Vec<usize> = BILATERAL[12..14].iter().map(|n| code_of(n).expect("pinned").len()).collect();
    assert_eq!(sizes, [6_520, 925], "the compiled sizes (the paper's estimates: 1,700 to 1,900 and 1,300; the offer's script 1,789 to 8,241 by the exit's replace and placeMany, docs/DESIGN-EXIT-ONE.md 2.9)");
    let args = [("KpfOfferPlaceBilateral", "place", 12), ("KpfOfferPlaceBilateral", "cancel", 12), ("KpfOfferPlaceBilateral", "refund", 12), ("KpfOfferPlaceBilateral", "release", 2), ("KpfOfferPlaceBilateral", "replace", 7), ("KpfOfferPlaceBilateral", "placeMany", 6), ("KpfOfferTakeBilateral", "take", 15), ("KpfOfferTakeBilateral", "release", 2)];
    for (n, entry, count) in args {
        let c = kpf_protocol::bilateral_artifacts::base(n).expect("pinned");
        let c = c.contracts.values().next().expect("one contract");
        assert_eq!(c.entries[entry].params.len(), count, "{n}.{entry}");
    }
    for (n, entries) in [("KpfOfferPlaceBilateral", 6), ("KpfOfferTakeBilateral", 2)] {
        let c = kpf_protocol::bilateral_artifacts::base(n).expect("pinned");
        assert_eq!(c.contracts.values().next().expect("one contract").entries.len(), entries, "{n}");
        assert_eq!(kpf_protocol::bilateral_artifacts::manifest().contracts[n].script_len, code_of(n).expect("pinned").len());
        assert_eq!(&code_of(n).expect("pinned")[..10], &[0x6b, 0x08, 1, 0, 0, 0, 0, 0, 0, 0], "{n} begins as KpfLibCopy asks");
    }
    let mut copy = w.script("KpfLibCopy");
    for (i, n) in BILATERAL[12..].iter().enumerate() {
        let b = bilateral_lib_copy(&w.lib, &copy, &w.script(n), 2, w.payer(&w.f, &coin(&w.f, 1_710 + i as u32))).expect("copies");
        let sg = ok(&format!("copies of {n}"), &b, &w.keys);
        let made = bilateral_lib_scripts(&sg.tx, 6_200);
        assert_eq!(made.iter().filter(|s| s.s == *n).count(), 3, "{n}: the copy and two more");
        copy = made.into_iter().find(|s| s.s == "KpfLibCopy").expect("the copy of KpfLibCopy");
    }
}

/// The transactions of the offered side: their bytes and storage mass, at notes of 0.2 and 5 KAS and anchors of 1
/// and 5 KAS; the most items of the stack each entry asked (the engine holds 244), for the paper's "As built".
#[test]
fn offer_sizes_and_stack() {
    let w = world();
    let mut most: std::collections::BTreeMap<&str, usize> = Default::default();
    let mut note = |name: &'static str, sg: &OSigned, i: usize| {
        let (failed, d) = deepest(sg, i);
        assert!(!failed && d < 244, "{name}");
        let e = most.entry(name).or_insert(0);
        *e = (*e).max(d);
    };
    let x = w.ab(10, P10);
    for (value, anchor) in [(NOTE_MIN, KAS), (5 * KAS, KAS), (5 * KAS, 5 * KAS)] {
        let o = offer_a(&x, KAS, 0);
        let who = w.who_of(&o.key);
        let a = OLive { value: anchor as u64, ..w.anchor(1_800) };
        let b = tb::bilateral_offer_place(&w.lib, &a, &w.script("KpfOfferPlaceBilateral"), &o, value as u64, w.payer(who, &coin(who, 1_801))).expect("placed");
        let sg = ok("placed", &b, &w.keys);
        note("place", &sg, 1);
        println!("a placement, a note of {} KAS and an anchor of {} KAS: {} bytes, storage mass {}", value as f64 / KAS as f64, anchor / KAS, sg.mass.size, sg.mass.storage);
    }
    let o = offer_a(&x, KAS, 0);
    let n = w.note(&o, 5 * KAS, 1_802);
    let sg = ok("cancelled", &tb::bilateral_offer_cancel(&w.lib, &n, &w.script("KpfOfferPlaceBilateral"), w.payer(&w.a, &coin(&w.a, 1_803))).expect("cancelled"), &w.keys);
    note("cancel", &sg, 1);
    println!("a cancel: {} bytes, storage mass {}", sg.mass.size, sg.mass.storage);
    let (rb, _, _) = tb::bilateral_offer_refund(&w.lib, &n, &w.script("KpfOfferPlaceBilateral"), w.payer(&w.c, &[fund_at(xk(&w.c), 1_804, 9_000)])).expect("refunded");
    let sg = ok("refunded", &rb, &w.keys);
    note("refund", &sg, 1);
    println!("a refund: {} bytes, storage mass {}", sg.mass.size, sg.mass.storage);
    let mut r = Rng(0x51_2e);
    for legs in [1usize, 3, 6] {
        let parts: Vec<Bilateral> = (0..legs).map(|k| if k % 2 == 0 { w.matched(&w.m1, &w.a, &w.b, r.range(2, 9), P10, 20 * KAS, 20 * KAS, false) } else { w.matched(&w.m1, &w.b, &w.a, 1, P10 * 11 / 10, 20 * KAS, 20 * KAS, false) }).collect();
        let y = merged(&parts);
        let o = offer_a(&y, KAS, 0);
        let (b, _) = w.take(&w.at(&y, 1_810), &w.note(&o, 5 * KAS, 1_811), &w.n, KAS, 1_812, 6_200).expect("taken");
        let sg = ok("taken", &b, &w.keys);
        note("take", &sg, 1);
        println!("{legs} legs: a taking {} bytes, storage mass {}", sg.mass.size, sg.mass.storage);
    }
    for (name, d) in &most {
        println!("{name}: the stack held {d} items at the most (of 244)");
    }
}

/// The note as a file keeps it: kind 31, its fields, read back; a file of another length or of a field out of range is
/// no note.
#[test]
fn offer_file() {
    let w = world();
    let x = w.ab(10, P10);
    let o = x.offered(SIDE_B, 3 * KAS, KAS, xk(&w.c), 9_000).expect("offered");
    let obj = BilateralObj::Offer(o);
    let enc = obj.encode();
    assert_eq!((enc[0], enc.len(), obj.kind(), obj.hash()), (31, 1 + 96 + 45, "offered side", o.hash()));
    assert_eq!(BilateralObj::decode(&enc).expect("read back"), obj);
    assert!(BilateralObj::decode(&enc[..enc.len() - 1]).is_err());
    let bad = BilateralObj::Offer(BilateralOffer { side: 3, ..o }).encode();
    assert!(BilateralObj::decode(&bad).is_err(), "a side out of range");
    assert_eq!(o.effective_entry(&x), Some(P10 - (3 * KAS - KAS - x.b_margin) * SC / (10 * SC)), "B is short: e - (price - gift - base) / units");
    assert_eq!(o.side_long(&x), Some(false));
    let a = offer_a(&x, 25 * KAS, KAS);
    assert_eq!(a.effective_entry(&x), Some(P10 + (25 * KAS - KAS - x.a_margin) / 10), "A is long: e + (price - gift - base) / units");
    let notes = vec![w.note(&o, 5 * KAS, 1_900), w.note(&a, 5 * KAS, 1_901), w.note(&BilateralOffer { h: [9; 32], ..a }, 5 * KAS, 1_902)];
    let lives = vec![w.at(&x, 1_903)];
    assert_eq!(tb::offers_of(&notes, &lives, &x.a_key), vec![(1, Some(0)), (2, None)], "A's notes: one of the position, one of none");
}
