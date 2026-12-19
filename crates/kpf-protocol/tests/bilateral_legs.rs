//! Several legs between the same two users, one margin a side (docs/DESIGN-STEP2-LEGS.md; its last section, "The
//! review of this paper, and what it changes", L1 to L10, holds over the sections above it), at the engine: two
//! positions of the same two keys merged (`KpfBiMerge`), two legs of one market set off or merged (`KpfBiNet`), the
//! orders' marks (`KpfOrderPlace` ways 11 and 12, `KpfOrderMatch`'s `g`), a stater's time written odd (`KpfBiState`) and a
//! hand-over's keeping its parity (`KpfBiHandOver`), and the ends of n legs (`KpfBiAnswerWithdraw` the count of rows and the withdrawal
//! that leaves the other side to be liquidated; `KpfBiAnswerClose` an end of the whole and the fee of the largest leg). Every
//! script is run in the rusty-kaspa engine by the builders of `bilateral_build`, against the model of `two`; a refusal is a
//! transaction a builder made and then a test changed.

use std::cell::RefCell;

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint, TransactionOutput, UtxoEntry};
use kaspa_consensus_core::Hash;
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::{blake2b, sign_price, Attestation, CommitteeParams, EpochTable, Member, SignedPrice, EMPTY_TABLE};
use kpf_protocol::cross::{XLeg, XTerms, MARGIN_MAX, SIDE_A, SIDE_B};
use kpf_protocol::oracle_build::{OBuilt, OLive, OPlan, OSigned};
use kpf_protocol::state::{sm8, LONG, SHORT};
use kpf_protocol::thin::leg_bytes;
use kpf_protocol::thin_build::{self as thb, hash_spk, Anchor, Cited, LibScript, Payer};
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_artifacts::BILATERAL;
use kpf_protocol::bilateral_build::{self as tb, code_of, bilateral_lib_check, bilateral_lib_copy, bilateral_lib_genesis, bilateral_lib_names, bilateral_lib_scripts};
use kpf_protocol::tx::{bv, iv, Arg, KeySet, KeyUtxo, MIN_FEE_RATE};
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

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x79;
    TransactionOutpoint { transaction_id: TransactionId::from_bytes(b), index: 0 }
}
fn fund_at(key: [u8; 32], n: u32, daa: u64) -> KeyUtxo {
    KeyUtxo { outpoint: op(10_000 + n), amount: 1_000 * KAS as u64, daa, key }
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
    members: [Keypair; 3],
    keys: KeySet,
    lib: [u8; 32],
    genesis: kaspa_consensus_core::tx::Transaction,
    scripts: Vec<LibScript>,
    /// The covenant id the objects are under (a registry's).
    oid: Hash,
    cid: Hash,
    /// Two markets of one committee.
    m1: CMarket,
    m2: CMarket,
    table: OLive<EpochTable>,
    chain: RefCell<Vec<(Hash, Hash)>>,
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
    /// The position a match writes of `long` long `units` (whole units) at `x` against `short`, the long bringing `lm`
    /// and the short `sm`, asks and keeps the maintenance; both orders marked or neither.
    #[allow(clippy::too_many_arguments)]
    fn matched(&self, m: &CMarket, long: &Keypair, short: &Keypair, units: i64, x: i64, lm: i64, sm: i64, marked: bool) -> Bilateral {
        let t = self.tpl(m);
        let l = BilateralOrder { tpl: t.hash(), owner: xk(long), direction: BilateralOrder::way_of(LONG, marked), left: units * SC, price: x, margin: lm, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
        let s = BilateralOrder { owner: xk(short), direction: BilateralOrder::way_of(SHORT, marked), margin: sm, ..l };
        bilateral_match(&t, &l, lm.max(NOTE_MIN), &s, sm.max(NOTE_MIN), units * SC, x).expect("the model's match").position
    }
    /// A long against B in market 1: `units` at `x`, 20 KAS a side.
    fn ab(&self, units: i64, x: i64, marked: bool) -> Bilateral {
        self.matched(&self.m1, &self.a, &self.b, units, x, 20 * KAS, 20 * KAS, marked)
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
    /// A merge of `x1` and `x2` built by the model's builder, funded by F with a coin of `node daa`.
    fn merge(&self, x1: &OLive<Bilateral>, x2: &OLive<Bilateral>, both: impl Into<By>, n: u32, daa: u64) -> kpf_protocol::error::Result<(OBuilt, Bilateral)> {
        tb::bilateral_merge(&self.lib, x1, x2, &self.script("KpfBiMerge"), both, self.payer(&self.f, &[fund_at(xk(&self.f), n, daa)]))
    }
    fn net(&self, x: &OLive<Bilateral>, ia: usize, ib: usize, ep: i64, both: impl Into<By>, n: u32, daa: u64) -> kpf_protocol::error::Result<(OBuilt, BilateralNet)> {
        tb::bilateral_net(&self.lib, x, &self.script("KpfBiNet"), ia, ib, ep, both, self.payer(&self.f, &[fund_at(xk(&self.f), n, daa)]))
    }
    /// The statement `st` made on `account`, its stater funding: built, run, and live at `LANDED`.
    fn stated(&self, position: &OLive<Bilateral>, st: &Statement, said: &[u8]) -> OLive<Statement> {
        let who = self.who_of(&st.stater_key);
        let f = coin(who, 30);
        let b = tb::bilateral_state(&self.lib, position, &self.script("KpfBiState"), st, said, self.payer(who, &f)).expect("a statement");
        let s = ok("a statement", &b, &self.keys);
        nth(&s, 0, *st, LANDED)
    }
    fn pointed(&self, st: &OLive<Statement>, point: i64, n: u32) -> OLive<Pointed> {
        let f = coin(&self.w, n);
        let (b, q) = tb::bilateral_point(&self.lib, st, &self.script("KpfStmtDisputePoint"), xk(&self.w), point, self.payer(&self.w, &f)).expect("a dispute");
        let s = ok("a dispute", &b, &self.keys);
        nth(&s, 0, q, DISPUTED)
    }
    /// The committee's price of the market `m` for `T0`, written as a note into the library `lib` (with the scripts
    /// `scripts`) and accepted by a chain block: its citation.
    fn cited_in(&self, m: &CMarket, price: i64, lib: &[u8; 32], scripts: &[LibScript], n: u32) -> (Cited, OSigned) {
        let market = m.id();
        let signed: Vec<SignedPrice> = self.members.iter().map(|k| sign_price(k, &self.cid.as_bytes(), &market, T0, price)).collect();
        let att = Attestation::collect(&self.table.s, &self.cid.as_bytes(), &market, T0, &signed).expect("a quorum");
        let funds = vec![fund_at(xk(&self.f), 90 + n, 6_000)];
        let note_script = scripts.iter().find(|s| s.s == "KpfPriceWrite").cloned().expect("a KpfPriceWrite");
        let (b, note) = thb::price_write(lib, &note_script, (&self.table, &att), xk(&self.f), self.payer(&self.f, &funds)).expect("a note");
        let s = b.sign(&self.keys).expect("the note's transaction");
        let h = |k: u64| Hash::from_bytes(blake2b(&[&s.tx.id().as_bytes()[..], &k.to_le_bytes()].concat()));
        let lane: Vec<(Hash, u16, u32)> = (0..5).map(|k| (if k == 3 { s.tx.id() } else { h(k) }, 1u16, k as u32 + 1)).collect();
        let (_, activity_path) = kpf_protocol::cite::merkle(&kpf_protocol::cite::activity_leaves(&lane), 3);
        let wit = kpf_protocol::cite::Witness { block: h(100), merge_idx: 4, activity_path, lane_key: kpf_protocol::cite::native_lane_key(), parent_ref: h(101), context: kpf_protocol::cite::context(1_700_000_000_000, 6_600, 6_500), blue_score: 6_500, lanes_path: vec![(h(102), false), (h(103), true)], inactivity_shortcut: h(104), payload_and_ctx: h(105), parent_commitment: h(106) };
        self.chain.borrow_mut().push((wit.block, wit.commitment(&s.tx.id(), 1)));
        kpf_protocol::verify::set_chain_view(self.chain.borrow().clone());
        (Cited::of(&s.tx, lib, note, wit).expect("a citation"), s)
    }
}

fn world() -> W {
    let (a, b, c, n, f, w) = (kp(1), kp(2), kp(3), kp(4), kp(9), kp(5));
    let members = [kp(101), kp(102), kp(103)];
    let mut keys = KeySet::new();
    for k in [&a, &b, &c, &n, &f, &w] {
        keys.add_keypair(*k);
    }
    let cid = Hash::from_bytes([0x53; 32]);
    let m1 = CMarket::testnet(cid.as_bytes(), [0xc0; 32]);
    let m2 = CMarket::testnet(cid.as_bytes(), [0xc7; 32]);
    let rp = CommitteeParams::testnet();
    let mut table = EMPTY_TABLE;
    for (i, wt) in [30i64, 22, 15].iter().enumerate() {
        table[i] = Member { key: xk(&members[i]), weight: wt * KAS };
    }
    let table = OLive { s: EpochTable { members: table, total: 67 * KAS, from: 6_000, until: 9_000, quorum_bps: rp.quorum_bps, spread_bps: rp.spread_bps, pay: [0; 32] }, value: KAS as u64, id: Some(cid), op: op(20), daa: 6_000 };
    let funds = vec![fund_at(xk(&f), 1, 6_000)];
    // (A library of the twenty-eight of a reserve on either side too: 1,375 KAS at 11 KAS a copy.)
    let funds: Vec<kpf_protocol::tx::KeyUtxo> = funds.iter().map(|u| kpf_protocol::tx::KeyUtxo { amount: 2_000 * 100_000_000, ..u.clone() }).collect();
    let (g, lib) = bilateral_lib_genesis(1, 11 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = bilateral_lib_scripts(&gs.tx, 6_000);
    W { a, b, c, n, f, w, members, keys, lib, genesis: gs.tx, scripts, oid: Hash::from_bytes([0x52; 32]), cid, m1, m2, table, chain: RefCell::new(vec![]) }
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
/// Input `at`'s object shown as the state `h` (its UTXO entry and the redeem script of its slot).
fn swap_in(w: &W, b: &OBuilt, at: usize, h: &[u8; 32]) -> OBuilt {
    let mut b = b.clone();
    b.entries[at] = UtxoEntry::new(b.entries[at].amount, hash_spk(&w.lib, h), b.entries[at].block_daa_score, false, b.entries[at].covenant_id);
    if let OPlan::Contract { redeem, .. } = &mut b.plans[at] {
        *redeem = kpf_protocol::thin_artifacts::kit().object(&w.lib, h);
    }
    b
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

/// The two positions of a merge shown to the model.
fn shown(x: &OLive<Bilateral>) -> Shown<'_> {
    Shown { x: &x.s, held: x.value as i64, landed: x.daa as i64 }
}

// ============================================================================ the merge

/// 3.2's table to the sompi: two positions of one market of A and B, the second the same way round and turned
/// (B long against A), and both of them the other way round: the one position at the first's slot, its legs the
/// first's then the second's (turned), the margins and counter margins summed, each side's birth the first's (both times
/// nothing: a tie), the count summed, the time
/// at will two max delays after the later landing (the review's L3), the coin shown landed then (T32-3). Its size and
/// its stack are printed.
#[test]
fn merge_two() {
    let w = world();
    let x1 = w.ab(10, P10, false);
    let same = w.matched(&w.m1, &w.a, &w.b, 4, P10 * 11 / 10, 7 * KAS, 9 * KAS, false);
    let turned = w.matched(&w.m1, &w.b, &w.a, 3, P10 * 9 / 10, 6 * KAS, 5 * KAS, false);
    let mut most = 0;
    for (k, (a1, a2)) in [(&x1, &same), (&x1, &turned), (&turned, &x1), (&same, &turned)].into_iter().enumerate() {
        let (l1, l2) = (w.live(a1, a1.pot() + KAS, 6_000, 100 + 2 * k as u32), w.live(a2, a2.pot(), 6_050, 101 + 2 * k as u32));
        let (b, one) = w.merge(&l1, &l2, false, 110 + k as u32, 6_250).expect("a merge");
        let sg = ok("a merge", &b, &w.keys);
        // (Review T32-9: positions that carry no position cooldown join with the first coin shown, held to nothing.)
        assert!(accepted(&with_daa(&b, 3, 6_051), &w.keys), "two positions no merge touched join at once");
        let (failed, d) = deepest(&sg, 2);
        assert!(!failed && d < 244);
        most = most.max(d);
        if k == 0 {
            println!("a merge of two positions of one leg: {} bytes, storage mass {}; stack {d} of 244", sg.mass.size, sg.mass.storage);
        }
        assert_eq!(sg.tx.outputs[0].script_public_key, hash_spk(&w.lib, &one.hash()));
        assert_eq!(sg.tx.outputs[0].value, l1.value + l2.value, "what both held");
        let o = if (a2.a_key, a2.b_key) == (a1.a_key, a1.b_key) { a2.clone() } else { a2.turned() };
        assert_eq!((one.a_key, one.b_key), (a1.a_key, a1.b_key));
        assert_eq!(one.legs, [a1.legs.clone(), o.legs.clone()].concat());
        assert_eq!((one.a_margin, one.b_margin), (a1.a_margin + o.a_margin, a1.b_margin + o.b_margin), "the margins summed");
        assert_eq!((one.a_counter_margin, one.b_counter_margin), (a1.a_counter_margin + o.a_counter_margin, a1.b_counter_margin + o.b_counter_margin), "the counter margins summed");
        assert_eq!((one.birth, one.count), (a1.birth, 2), "each side's birth the first's, both times nothing (a tie); two legs, no mark");
        assert_eq!(one.birth, merged_births(a1, a2), "the births a merge writes");
        assert_eq!((one.cooldown, one.a_cooldown, one.b_cooldown), (6_050 + 2 * LATE, 0, 0), "two max delays after the later landing");
        if (a2.a_key, a2.b_key) != (a1.a_key, a1.b_key) {
            assert_eq!(o.legs[0].dir, 3 - a2.legs[0].dir, "a turned leg's way turned");
        }
        // Each side's due at any price is the two's summed, before the pot's caps.
        for p in [P10 * 8 / 10, P10, P10 * 12 / 10] {
            let gain = |x: &Bilateral| x.legs.iter().map(|l| kpf_protocol::thin::leg_gain_at(l, p)).sum::<i64>();
            assert_eq!(one.a_margin + gain(&one), a1.a_margin + gain(a1) + o.a_margin + gain(&o));
        }
    }
    println!("KpfBiMerge: the most stack of these runs {most} of 244");
}

/// The nobody path's empty signature pushes, one side's alone and the both path: the same positions merged by both
/// keys' signatures (any times), and by nobody's where every side's time is nothing or even; a time of 1 (odd) in each
/// of the four places refused by nobody and by its stater's key alone, taken by the other side's alone (review T32-2)
/// and by both; a signature of another key refused.
#[test]
fn merge_times_parity() {
    let w = world();
    let x1 = w.ab(10, P10, false);
    let x2 = w.ab(5, P10, false);
    for (k, place) in [0usize, 1, 2, 3].into_iter().enumerate() {
        for t in [0i64, 2, 1, 3, 6_001] {
            let mut a1 = x1.clone();
            let mut a2 = x2.clone();
            match place {
                0 => a1.a_cooldown = t,
                1 => a1.b_cooldown = t,
                2 => a2.a_cooldown = t,
                _ => a2.b_cooldown = t,
            }
            let (l1, l2) = (w.at(&a1, 200 + 10 * k as u32), w.at(&a2, 201 + 10 * k as u32));
            let even = t % 2 == 0;
            let model = Bilateral::merge(&shown(&l1), &shown(&l2), 6_200, false);
            assert_eq!(model.is_ok(), even, "the model, a time of {t} at place {place}");
            // The stater's side: A at places 0 and 2 (the second is not turned), B at 1 and 3.
            let (stater, other) = if place % 2 == 0 { (By::A, By::B) } else { (By::B, By::A) };
            for (by, taken) in [(stater, even), (other, true)] {
                assert_eq!(Bilateral::merge(&shown(&l1), &shown(&l2), 6_200, by).is_ok(), taken, "the model, {by:?} alone, a time of {t} at place {place}");
                let out = signed_by(&Bilateral::merge(&shown(&l1), &shown(&l2), 6_200, true).expect("as both would write it"), by);
                let b = merge_as(&w, &l1, &l2, &out, l1.value + l2.value, 3, by, 204 + 10 * k as u32, 6_200);
                assert_eq!(accepted(&b, &w.keys), taken, "{by:?} alone, a time of {t} at place {place}");
            }
            let (bb, both) = w.merge(&l1, &l2, true, 202 + 10 * k as u32, 6_200).expect("by both");
            ok("by both, any time", &bb, &w.keys);
            if t % 2 == 1 {
                assert_eq!(if place % 2 == 0 { both.a_cooldown } else { both.b_cooldown } % 2, 1, "a stater's time stays odd");
                // The same transaction with the two signatures dropped: refused.
                let none = with_arg(&with_arg(&bb, 2, 10, bv(&[0; 65])), 2, 11, bv(&[0; 65]));
                refused_at("by nobody, an odd time", &none, &w.keys, 2);
            } else {
                let (nb, _) = w.merge(&l1, &l2, false, 203 + 10 * k as u32, 6_200).expect("by nobody");
                ok("by nobody, a time of nothing or even", &nb, &w.keys);
            }
        }
    }
    // Signed by another key than A's or B's.
    let (l1, l2) = (w.at(&Bilateral { a_cooldown: 1, ..x1.clone() }, 290), w.at(&x2, 291));
    let (bb, _) = w.merge(&l1, &l2, true, 292, 6_200).expect("by both");
    refused_at("A's place signed by C", &with_arg(&bb, 2, 10, Arg::Sig(xk(&w.c))), &w.keys, 2);
    refused_at("B's place signed by A", &with_arg(&bb, 2, 11, Arg::Sig(xk(&w.a))), &w.keys, 2);
}

/// Review T32-2 at its edges: a merge and a net signed by ONE side's key, where its own time is nothing or even and
/// the other side's odd (it stated: its own doing). Taken where the signer's time is even in both positions (and in the
/// position netted); refused where the signer's own time is odd in either (the stater alone), and where the signature in
/// the signer's place is of the other side's key or a third party's. (A signature of another kind than the whole reads
/// as nobody's: `t32_merge_signatures`. The hold of two max delays holds it too: `merge_hold`.)
#[test]
fn legs_one_side() {
    let w = world();
    let x1 = w.ab(10, P10, false);
    // The second turned: B long against A, so its A place is B's key and its B place A's.
    let x2 = w.matched(&w.m1, &w.b, &w.a, 4, P10 * 11 / 10, 20 * KAS, 20 * KAS, false);
    // B stated on the first, on the second (as its A place), or on both; then A too, on the second (its B place).
    let cases = [(6_001i64, 0i64, 0i64, true), (0, 6_101, 0, true), (6_001, 6_101, 0, true), (6_001, 0, 6_003, false), (0, 0, 6_003, false)];
    for (k, (b1, b2, a2, a_alone)) in cases.into_iter().enumerate() {
        let y1 = Bilateral { b_cooldown: b1, ..x1.clone() };
        let y2 = Bilateral { a_cooldown: b2, b_cooldown: a2, ..x2.clone() };
        let (l1, l2) = (w.at(&y1, 3_000 + 20 * k as u32), w.at(&y2, 3_001 + 20 * k as u32));
        let b_odd = b1 % 2 == 1 || b2 % 2 == 1;
        let out = Bilateral::merge(&shown(&l1), &shown(&l2), 6_300, true).expect("by both, any times");
        for (j, (by, taken)) in [(By::Nobody, !b_odd && a2 % 2 == 0), (By::A, a_alone), (By::B, !b_odd), (By::Both, true)].into_iter().enumerate() {
            assert_eq!(Bilateral::merge(&shown(&l1), &shown(&l2), 6_300, by).is_ok(), taken, "case {k}: the model, {by:?}");
            let b = merge_as(&w, &l1, &l2, &signed_by(&out, by), l1.value + l2.value, 3, by, 3_002 + 20 * k as u32 + j as u32, 6_300);
            assert_eq!(accepted(&b, &w.keys), taken, "case {k}: the engine, {by:?}");
            if by == By::A && taken {
                refused_at("A's place signed by B's key", &with_arg(&b, 2, 10, Arg::Sig(xk(&w.b))), &w.keys, 2);
                refused_at("A's place signed by a third party's", &with_arg(&b, 2, 10, Arg::Sig(xk(&w.c))), &w.keys, 2);
                refused_at("B's key in its own place, A's empty: B stated", &with_arg(&with_arg(&b, 2, 10, bv(&[0; 65])), 2, 11, Arg::Sig(xk(&w.b))), &w.keys, 2);
            }
        }
    }
    // The net: a position of two legs of one market, set off; B stated on it.
    let l = |size: i64, dir: i64, entry: i64| XLeg { size, dir, entry, ..w.tpl(&w.m1).leg(1, 1) };
    for (k, (bt, at)) in [(6_001i64, 0i64), (6_001, 6_003), (0, 6_003)].into_iter().enumerate() {
        let x = Bilateral { b_cooldown: bt, a_cooldown: at, ..by_hand(&w, vec![l(3 * SC, LONG, P10), l(SC, SHORT, P10 * 11 / 10)], 20 * KAS, 20 * KAS, KAS) };
        let lx = w.at(&x, 3_200 + 20 * k as u32);
        let o = x.net(lx.value as i64, 0, 1, 0, 6_000, 6_200, true).expect("by both, any times");
        for (j, (by, taken)) in [(By::Nobody, bt % 2 == 0 && at % 2 == 0), (By::A, at % 2 == 0), (By::B, bt % 2 == 0), (By::Both, true)].into_iter().enumerate() {
            assert_eq!(x.net(lx.value as i64, 0, 1, 0, 6_000, 6_200, by).is_ok(), taken, "net case {k}: the model, {by:?}");
            let b = net_as(&w, &lx, 0, 1, 0, &o, 2, by, 3_201 + 20 * k as u32 + j as u32, 6_200);
            assert_eq!(accepted(&b, &w.keys), taken, "net case {k}: the engine, {by:?}");
            if (by == By::A || by == By::B) && taken {
                let place = if by == By::A { 10 } else { 11 };
                let other = if by == By::A { xk(&w.b) } else { xk(&w.a) };
                refused_at("the signer's place signed by the other side's key", &with_arg(&b, 1, place, Arg::Sig(other)), &w.keys, 1);
                refused_at("the signer's place signed by a third party's", &with_arg(&b, 1, place, Arg::Sig(xk(&w.c))), &w.keys, 1);
            }
        }
    }
}

/// Net: a set-off of two legs of one market and a merge, at the engine, against the model.
#[test]
fn net_two() {
    let w = world();
    let x1 = w.ab(10, P10, false);
    let back = w.matched(&w.m1, &w.b, &w.a, 4, P10 * 11 / 10, 8 * KAS, 8 * KAS, false);
    let (l1, l2) = (w.at(&x1, 300), w.at(&back, 301));
    let (gb, one) = w.merge(&l1, &l2, false, 302, 6_200).expect("a merge");
    let gs = ok("gathered", &gb, &w.keys);
    let g = nth(&gs, 0, one.clone(), 6_400);
    let (nb, net) = w.net(&g, 0, 1, 0, false, 303, 6_600).expect("a set-off");
    let ns = ok("a set-off", &nb, &w.keys);
    let (failed, d) = deepest(&ns, 1);
    assert!(!failed && d < 244);
    println!("a set-off of two legs: {} bytes, storage mass {}; stack {d} of 244; {net:?}", ns.mass.size, ns.mass.storage);
    let BilateralNet::Goes(after) = net else { panic!("goes on") };
    assert_eq!(after.legs.len(), 1);
    assert_eq!(after.legs[0].size, 6 * SC, "the larger less the smaller's size");
    assert_eq!(after.legs[0].entry, P10, "at its own entry");
    assert_eq!(after.a_margin - one.a_margin, 4 * KAS, "A sold 4 at 11 bought at 10");
    assert_eq!(after.birth, one.birth, "the merge's birth carried by the net");
    // A merge: two of the same way.
    let y1 = w.ab(3, P10, false);
    let y2 = w.ab(4, P10 * 105 / 100, false);
    let (gb, one) = w.merge(&w.at(&y1, 310), &w.at(&y2, 311), false, 312, 6_200).expect("a merge");
    let gs = ok("gathered", &gb, &w.keys);
    let g = nth(&gs, 0, one.clone(), 6_400);
    let ep = one.net_entry(0, 1).expect("an entry");
    let (nb, net) = w.net(&g, 0, 1, ep, false, 313, 6_600).expect("a merge");
    let ns = ok("a merge", &nb, &w.keys);
    println!("a merge of two legs: {} bytes, storage mass {}; {net:?}", ns.mass.size, ns.mass.storage);
    for d in [-1, 1] {
        let (bad, _) = (with_arg(&nb, 1, 8, iv(ep + d)), 0);
        refused_at("a merge's entry a unit off", &bad, &w.keys, 1);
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

/// A merge built as it is given: `out` the position written (holding `value`), `f` the input shown.
#[allow(clippy::too_many_arguments)]
fn merge_as(w: &W, x1: &OLive<Bilateral>, x2: &OLive<Bilateral>, out: &Bilateral, value: u64, f: i64, both: impl Into<By>, n: u32, daa: u64) -> OBuilt {
    tb::bilateral_merge_as(&w.lib, x1, x2, &w.script("KpfBiMerge"), out, value, f, both, w.payer(&w.f, &[fund_at(xk(&w.f), n, daa)])).expect("built")
}

/// Each of 3.2's rows broken alone, refused by the model and by the script, a sompi or a DAA from where it is taken.
#[test]
fn merge_refused() {
    let w = world();
    let x1 = w.ab(10, P10, false);
    let x2 = w.ab(5, P10 * 11 / 10, false);
    let (l1, l2) = (w.at(&x1, 400), w.at(&x2, 401));
    let (good, out) = w.merge(&l1, &l2, false, 402, 6_300).expect("a merge");
    ok("the merge", &good, &w.keys);
    let model = |a: &OLive<Bilateral>, b: &OLive<Bilateral>, f: i64| Bilateral::merge(&shown(a), &shown(b), f, false);
    let value = l1.value + l2.value;
    // A third key: the second position between A and C.
    let ac = w.matched(&w.m1, &w.a, &w.c, 5, P10, 20 * KAS, 20 * KAS, false);
    let lac = w.at(&ac, 403);
    assert!(model(&l1, &lac, 6_300).is_err());
    refused_at("a third key", &merge_as(&w, &l1, &lac, &out, value, 3, false, 404, 6_300), &w.keys, 2);
    // The position cooldown: each position's, and the coin a DAA before it; the time written a DAA off.
    for (k, which) in [0u32, 1].into_iter().enumerate() {
        let (a1, a2) = if which == 0 { (Bilateral { cooldown: 6_300, ..x1.clone() }, x2.clone()) } else { (x1.clone(), Bilateral { cooldown: 6_300, ..x2.clone() }) };
        let (m1, m2) = (w.at(&a1, 410 + 4 * k as u32), w.at(&a2, 411 + 4 * k as u32));
        let (b, o) = w.merge(&m1, &m2, false, 412 + 4 * k as u32, 6_300).expect("at the position cooldown");
        ok("at the position cooldown", &b, &w.keys);
        assert!(model(&m1, &m2, 6_299).is_err());
        refused_at("a coin a DAA before the position cooldown", &with_daa(&b, 3, 6_299), &w.keys, 2);
        for d in [-1, 1] {
            let bad = Bilateral { cooldown: o.cooldown + d, ..o.clone() };
            refused_at("the position cooldown written a DAA off", &set_spk(&w, &b, 0, &bad.hash()), &w.keys, 2);
        }
    }
    // Each side's time (even: a hand-over's), and the coin a DAA before it.
    for place in 0..4 {
        let (mut a1, mut a2) = (x1.clone(), x2.clone());
        *[&mut a1.a_cooldown, &mut a1.b_cooldown, &mut a2.a_cooldown, &mut a2.b_cooldown].into_iter().nth(place).expect("a place") = 6_300;
        let (m1, m2) = (w.at(&a1, 420 + 3 * place as u32), w.at(&a2, 421 + 3 * place as u32));
        let (b, o) = w.merge(&m1, &m2, false, 422 + 3 * place as u32, 6_300).expect("at the side's time");
        ok("at a side's time", &b, &w.keys);
        assert_eq!([o.a_cooldown, o.b_cooldown].contains(&6_300), true, "the later time written");
        refused_at("a coin a DAA before a side's time", &with_daa(&b, 3, 6_299), &w.keys, 2);
    }
    // The first position shown by a leg or a chain not its own.
    refused_at("another last leg", &with_arg(&good, 2, 4, bv(&leg_bytes(&x2.legs[0]))), &w.keys, 2);
    refused_at("another chain before it", &with_arg(&good, 2, 5, bv(&[7; 32])), &w.keys, 2);
    refused_at("the second's legs not its own", &with_arg(&good, 2, 7, bv(&leg_bytes(&x1.legs[0]))), &w.keys, 2);
    // A count not the legs' (written by hand: no script writes it).
    let c2 = Bilateral { count: 2, ..x2.clone() };
    let lc2 = w.at(&c2, 430);
    refused_at("a count not the legs'", &merge_as(&w, &l1, &lc2, &Bilateral { count: 3, ..out.clone() }, value, 3, false, 431, 6_300), &w.keys, 2);
    // A mark of 2, and marks unequal (the review's L9), each in one market.
    let m2 = Bilateral { count: 1 + 2 * MARK, ..x2.clone() };
    let m1 = Bilateral { count: 1 + 2 * MARK, ..x1.clone() };
    refused_at("a mark of 2", &merge_as(&w, &w.at(&m1, 432), &w.at(&m2, 433), &Bilateral { count: 2 + 2 * MARK, ..out.clone() }, value, 3, false, 434, 6_300), &w.keys, 2);
    let xm = w.ab(5, P10 * 11 / 10, true);
    let lxm = w.at(&xm, 435);
    assert!(model(&l1, &lxm, 6_300).is_err(), "marks unequal");
    for cnt in [2, 2 + MARK] {
        refused_at("marks unequal", &merge_as(&w, &l1, &lxm, &Bilateral { count: cnt, ..out.clone() }, value, 3, false, 436, 6_300), &w.keys, 2);
    }
    // A byte of 93..120: the dispute period and the bond rate.
    for bad in [Bilateral { dispute_period: 601, ..x2.clone() }, Bilateral { bond_bps: 999, ..x2.clone() }] {
        let lb = w.at(&bad, 440);
        assert!(model(&l1, &lb, 6_300).is_err());
        refused_at("a period or a rate that differs", &merge_as(&w, &l1, &lb, &out, value, 3, false, 441, 6_300), &w.keys, 2);
    }
    // An input a sompi short of its pot; the output a sompi short.
    for (k, short) in [(0u32, w.live(&x1, x1.pot() - 1, 6_000, 442)), (1, w.live(&x2, x2.pot() - 1, 6_000, 443))] {
        let (a, b) = if k == 0 { (&short, &l2) } else { (&l1, &short) };
        assert!(model(a, b, 6_300).is_err());
        refused_at("an input a sompi short of its pot", &merge_as(&w, a, b, &out, a.value + b.value, 3, false, 444, 6_300), &w.keys, 2);
    }
    refused_at("the output a sompi short", &set_value(&good, 0, value - 1), &w.keys, 2);
    // An output more under the id; one input twice.
    let mut more = good.clone();
    let extra = more.tx.outputs[0].clone();
    more.tx.outputs.push(TransactionOutput { value: NOTE_MIN as u64, ..extra });
    more.tx.outputs[1].value -= NOTE_MIN as u64;
    refused("an output more under the id", &more, &w.keys);
    let mut twice = good.clone();
    if let OPlan::Contract { args, .. } = &mut twice.plans[2] {
        args[0] = bv(&[0i64, 0, 0].iter().flat_map(|v| sm8(*v)).collect::<Vec<u8>>());
    }
    refused_at("one input twice", &twice, &w.keys, 2);
    // A statement in the second place.
    let (st, _) = x2.take(SIDE_A, KAS, &[P10 * 11 / 10], T0, x2.pot()).expect("a withdrawal");
    refused_at("a statement for the second position", &swap_in(&w, &good, 1, &st.hash()), &w.keys, 2);
    refused_at("a statement for the first position", &swap_in(&w, &good, 0, &st.hash()), &w.keys, 2);
    // A margin sum a sompi past MARGIN_MAX, and at it.
    for over in [0, 1] {
        let big = Bilateral { a_margin: MARGIN_MAX - 20 * KAS + over, ..x1.clone() };
        let lb = w.live(&big, big.pot(), 6_000, 450 + over as u32);
        let r = model(&lb, &l2, 6_300);
        assert_eq!(r.is_ok(), over == 0, "the summed margin at MARGIN_MAX {over}");
        let o = r.unwrap_or_else(|_| Bilateral { a_margin: MARGIN_MAX + 1, ..out.clone() });
        let b = merge_as(&w, &lb, &l2, &o, lb.value + l2.value, 3, false, 452, 6_300);
        assert_eq!(accepted(&b, &w.keys), over == 0, "the summed margin a sompi past MARGIN_MAX: {over}");
    }
}

/// Six legs together taken, seven refused; two markets merged only where both positions carry the mark, and an
/// unmarked position of one market and a marked one of another refused (each pair short of both marks).
#[test]
fn merge_legs_and_markets() {
    let w = world();
    let five = merged(&[w.ab(1, P10, false), w.ab(2, P10, false), w.ab(3, P10, false), w.ab(4, P10, false), w.ab(5, P10, false)]);
    assert_eq!(five.legs_n(), 5);
    let one = w.ab(6, P10, false);
    let (b, six) = w.merge(&w.at(&five, 500), &w.at(&one, 501), false, 502, 7_000).expect("six legs");
    let sg = ok("six legs", &b, &w.keys);
    let (failed, d) = deepest(&sg, 2);
    println!("a merge of five legs and one: {} bytes, storage mass {}; stack {d}", sg.mass.size, sg.mass.storage);
    assert!(!failed && d < 244 && six.legs_n() == 6);
    let seven = Bilateral { legs: [six.legs.clone(), one.legs.clone()].concat(), count: 7, ..six.clone() };
    let (l6, l1) = (w.at(&six, 503), w.at(&one, 504));
    assert!(Bilateral::merge(&shown(&l6), &shown(&l1), 7_000, false).is_err(), "seven legs");
    refused_at("seven legs", &merge_as(&w, &l6, &l1, &seven, l6.value + l1.value, 3, false, 505, 7_000), &w.keys, 2);
    // Two markets.
    for (k, (m1, m2)) in [(false, false), (true, false), (false, true), (true, true)].into_iter().enumerate() {
        let a = w.matched(&w.m1, &w.a, &w.b, 2, P10, 20 * KAS, 20 * KAS, m1);
        let b2 = w.matched(&w.m2, &w.a, &w.b, 3, P10 * 2, 30 * KAS, 30 * KAS, m2);
        let (la, lb) = (w.at(&a, 510 + 3 * k as u32), w.at(&b2, 511 + 3 * k as u32));
        let taken = Bilateral::merge(&shown(&la), &shown(&lb), 6_300, false);
        assert_eq!(taken.is_ok(), m1 && m2, "two markets, marks {m1} {m2}");
        if m1 && m2 {
            let (b, o) = w.merge(&la, &lb, false, 512 + 3 * k as u32, 6_300).expect("both marked");
            ok("two markets, both marked", &b, &w.keys);
            assert_eq!(o.count, 2 + MARK, "the mark kept");
        } else {
            let o = Bilateral { legs: vec![a.legs[0], b2.legs[0]], count: 2 + if m1 { MARK } else { 0 }, a_margin: a.a_margin + b2.a_margin, b_margin: a.b_margin + b2.b_margin, a_counter_margin: a.a_counter_margin + b2.a_counter_margin, b_counter_margin: a.b_counter_margin + b2.b_counter_margin, birth: merged_births(&a, &b2), cooldown: 6_000 + 2 * LATE, ..a.clone() };
            refused_at("two markets short of both marks", &merge_as(&w, &la, &lb, &o, la.value + lb.value, 3, false, 512 + 3 * k as u32, 6_300), &w.keys, 2);
        }
    }
}

/// A net built as it is given: `net` what it writes, `f` the input shown.
#[allow(clippy::too_many_arguments)]
fn net_as(w: &W, x: &OLive<Bilateral>, ia: usize, ib: usize, ep: i64, net: &BilateralNet, f: i64, both: impl Into<By>, n: u32, daa: u64) -> OBuilt {
    tb::bilateral_net_as(&w.lib, x, &w.script("KpfBiNet"), ia, ib, ep, net, f, both, w.payer(&w.f, &[fund_at(xk(&w.f), n, daa)])).expect("built")
}

/// The births of a position written by hand (`by_hand`): A's and B's, 8 bytes each, no match's.
const HAND_BIRTH: [Birth; 2] = [*b"a birth ", *b"by hand."];

/// Births a byte off: byte `k` of the 16 (A's 8, then B's) turned.
fn birth_off(b: [Birth; 2], k: usize) -> [Birth; 2] {
    let mut b = b;
    b[k / 8][k % 8] ^= 1;
    b
}

/// What a merge signed `by` writes, of what both would write: each side's time 2 less where that side does not sign
/// (the merge raises a signer's time by 2: docs/DESIGN-LAYOUT-W3.md, "As built, build BIRTH").
fn signed_by(both: &Bilateral, by: By) -> Bilateral {
    Bilateral { a_cooldown: both.a_cooldown - if by.a_signs() { 0 } else { 2 }, b_cooldown: both.b_cooldown - if by.b_signs() { 0 } else { 2 }, ..both.clone() }
}

/// Each side's birth a merge of `a` and `b` writes (`b` read turned where its keys stand the other way round, its
/// births swapped with its sides): the birth of the position where that side's time is later, the first's on a tie
/// (docs/DESIGN-LAYOUT-W3.md, "As built, build BIRTH").
fn merged_births(a: &Bilateral, b: &Bilateral) -> [Birth; 2] {
    let o = if (b.a_key, b.b_key) == (a.a_key, a.b_key) { b.clone() } else { Bilateral { birth: [b.birth[1], b.birth[0]], a_cooldown: b.b_cooldown, b_cooldown: b.a_cooldown, ..b.clone() } };
    [if o.a_cooldown > a.a_cooldown { o.birth[0] } else { a.birth[0] }, if o.b_cooldown > a.b_cooldown { o.birth[1] } else { a.birth[1] }]
}

/// A position of the legs `legs` between A and B written by hand (what a merge writes: a birth of its own, the count
/// of its legs), A and B with `am` and `bm`, the counter margins `c` each.
fn by_hand(w: &W, legs: Vec<XLeg>, am: i64, bm: i64, c: i64) -> Bilateral {
    let x = w.ab(1, P10, false);
    Bilateral { count: legs.len() as i64, legs, a_margin: am, b_margin: bm, a_counter_margin: c, b_counter_margin: c, birth: HAND_BIRTH, ..x }
}

/// 3.3's refusals at their edges: legs of two heads, a way that is no futures leg's, `ia = ib`, `ib` past the count,
/// `ep` a unit off either way, the merged size a unit past its bound, a margin a sompi below nothing (and at nothing),
/// the coin a DAA before the position cooldown, an odd time by nobody (taken by both), an output more.
#[test]
fn net_refused() {
    let w = world();
    let l = |m: &CMarket, size: i64, dir: i64, entry: i64| XLeg { size, dir, entry, ..w.tpl(m).leg(1, 1) };
    // Two heads.
    let two = by_hand(&w, vec![l(&w.m1, SC, LONG, P10), l(&w.m2, SC, SHORT, P10)], 20 * KAS, 20 * KAS, KAS);
    let lt = w.at(&two, 600);
    assert!(two.net(lt.value as i64, 0, 1, 0, 6_000, 6_200, false).is_err());
    let o = BilateralNet::Goes(Bilateral { legs: vec![], count: 0, ..two.clone() });
    refused_at("legs of two markets", &net_as(&w, &lt, 0, 1, 0, &o, 0, false, 601, 6_200), &w.keys, 1);
    // A way that is no futures leg's (a call: 3).
    let call = by_hand(&w, vec![l(&w.m1, SC, LONG, P10), l(&w.m1, SC, 3, P10)], 20 * KAS, 20 * KAS, KAS);
    let lc = w.at(&call, 602);
    assert!(call.net(lc.value as i64, 0, 1, 0, 6_000, 6_200, false).is_err());
    refused_at("a way of 3", &net_as(&w, &lc, 0, 1, 0, &o, 0, false, 603, 6_200), &w.keys, 1);
    // A set-off of 1 unit long at 10 and 1 short at 12: A is owed 2 KAS by B.
    let s = by_hand(&w, vec![l(&w.m1, SC, LONG, P10), l(&w.m1, 3 * SC, SHORT, P10 * 12 / 10), l(&w.m2, SC, LONG, P10)], 20 * KAS, 20 * KAS, KAS);
    let ls = w.at(&s, 604);
    let (good, net) = w.net(&ls, 0, 1, 0, false, 605, 6_200).expect("a set-off");
    ok("a set-off", &good, &w.keys);
    let BilateralNet::Goes(after) = &net else { panic!("goes on") };
    assert_eq!((after.a_margin, after.b_margin, after.legs.len(), after.count), (22 * KAS, 18 * KAS, 2, 2));
    assert_eq!(after.birth, s.birth, "the birth carried (docs/DESIGN-LAYOUT-W3.md, 5)");
    assert_eq!(after.legs[0], XLeg { size: 2 * SC, ..s.legs[1] }, "the larger less the smaller, at its own place and entry");
    for (ia, ib) in [(0usize, 0usize), (1, 0), (0, 3), (2, 3)] {
        assert!(s.net(ls.value as i64, ia, ib, 0, 6_000, 6_200, false).is_err());
        refused_at("legs named out of order or past the count", &net_as(&w, &ls, ia, ib, 0, &net, 2, false, 606, 6_200), &w.keys, 1);
    }
    refused_at("a set-off stating an entry", &with_arg(&good, 1, 8, iv(1)), &w.keys, 1);
    // A margin a sompi below nothing: B holds 2 KAS less a sompi.
    for (bm, taken) in [(2 * KAS, true), (2 * KAS - 1, false)] {
        let y = Bilateral { b_margin: bm, ..s.clone() };
        let ly = w.at(&y, 607);
        let r = y.net(ly.value as i64, 0, 1, 0, 6_000, 6_200, false);
        assert_eq!(r.is_ok(), taken, "B's margin {bm}");
        let o = r.unwrap_or_else(|_| BilateralNet::Goes(Bilateral { a_margin: y.a_margin + 2 * KAS, b_margin: 0, ..after.clone() }));
        assert_eq!(accepted(&net_as(&w, &ly, 0, 1, 0, &o, 2, false, 608, 6_200), &w.keys), taken, "a margin below nothing: {bm}");
    }
    // The coin a DAA before the position cooldown.
    let y = Bilateral { cooldown: 6_300, ..s.clone() };
    let ly = w.at(&y, 609);
    let (b, _) = w.net(&ly, 0, 1, 0, false, 610, 6_300).expect("at the position cooldown");
    ok("at the position cooldown", &b, &w.keys);
    refused_at("a coin a DAA before the position cooldown", &with_daa(&b, 2, 6_299), &w.keys, 1);
    // An odd time: refused by nobody, taken by both.
    let odd = Bilateral { b_cooldown: 6_001, ..s.clone() };
    let lo = w.at(&odd, 611);
    assert!(odd.net(lo.value as i64, 0, 1, 0, 6_000, 6_200, false).is_err());
    let (bb, _) = w.net(&lo, 0, 1, 0, true, 612, 6_000).expect("by both");
    ok("an odd time, by both", &bb, &w.keys);
    refused_at("an odd time, by nobody", &with_arg(&with_arg(&bb, 1, 10, bv(&[0; 65])), 1, 11, bv(&[0; 65])), &w.keys, 1);
    // An output more under the id.
    let mut more = good.clone();
    let extra = more.tx.outputs[0].clone();
    more.tx.outputs.push(TransactionOutput { value: NOTE_MIN as u64, ..extra });
    more.tx.outputs[2].value -= NOTE_MIN as u64;
    refused("an output more under the id", &more, &w.keys);
    // A merge: `ep` a unit off either way (the position written with it), and the merged size a unit past its bound.
    let m = by_hand(&w, vec![l(&w.m1, 3 * SC, LONG, P10), l(&w.m1, 4 * SC, LONG, P10 * 105 / 100)], 20 * KAS, 20 * KAS, KAS);
    let lm = w.at(&m, 613);
    let ep = m.net_entry(0, 1).expect("an entry");
    let (good, net) = w.net(&lm, 0, 1, ep, false, 614, 6_200).expect("a merge");
    ok("a merge", &good, &w.keys);
    let BilateralNet::Goes(merged) = &net else { panic!("goes on") };
    for d in [-1, 1] {
        assert!(m.net(lm.value as i64, 0, 1, ep + d, 6_000, 6_200, false).is_err());
        let mut x = merged.clone();
        x.legs[0].entry = ep + d;
        refused_at("a merge's entry a unit off", &net_as(&w, &lm, 0, 1, ep + d, &BilateralNet::Goes(x), 2, false, 615, 6_200), &w.keys, 1);
    }
    let pm = w.m1.p.price_max;
    let bound = (MARGIN_MAX / pm - 1) * SC + SC - 1;
    for (extra, taken) in [(0, true), (1, false)] {
        let big = by_hand(&w, vec![l(&w.m1, bound - SC, LONG, 1), l(&w.m1, SC + extra, LONG, 1)], 20 * KAS, 20 * KAS, KAS);
        let lb = w.at(&big, 616);
        let ep = big.net_entry(0, 1);
        let r = ep.and_then(|ep| big.net(lb.value as i64, 0, 1, ep, 6_000, 6_200, false).ok());
        assert_eq!(r.is_some(), taken, "the merged size at its bound {extra}");
        if !taken {
            let o = BilateralNet::Goes(Bilateral { legs: vec![XLeg { size: bound + 1, ..big.legs[0] }], count: 1, ..big.clone() });
            refused_at("the merged size a unit past its bound", &net_as(&w, &lb, 0, 1, 1, &o, 2, false, 617, 6_200), &w.keys, 1);
        }
    }
}

/// The only two legs cancel whole: the position ends, A paid at the last output and B at the one before, nothing under
/// the id; a due below 0.1 KAS added to the other side's (U4); an output a sompi short, or the two places swapped,
/// refused.
#[test]
fn net_ends() {
    let w = world();
    let l = |size: i64, dir: i64, entry: i64| XLeg { size, dir, entry, ..w.tpl(&w.m1).leg(1, 1) };
    for (bm, pay_a, pay_b) in [(20 * KAS, 22 * KAS, 18 * KAS), (2 * KAS + PAY_MIN - 1, 22 * KAS + PAY_MIN - 1, 0)] {
        let x = by_hand(&w, vec![l(SC, LONG, P10), l(SC, SHORT, P10 * 12 / 10)], 20 * KAS, bm, KAS);
        let lx = w.live(&x, x.pot() + 3 * KAS, 6_000, 700);
        let (b, net) = w.net(&lx, 0, 1, 0, false, 701, 6_200).expect("an end");
        assert_eq!(net, BilateralNet::Ends { pay_a, pay_b });
        let sg = ok("the position ends", &b, &w.keys);
        let (failed, d) = deepest(&sg, 1);
        assert!(!failed && d < 244);
        println!("a net that ends the position: {} bytes, storage mass {}; stack {d}", sg.mass.size, sg.mass.storage);
        assert!(sg.tx.outputs.iter().all(|o| o.covenant.map(|c| c.covenant_id) != Some(w.oid)), "nothing under the id");
        let m = sg.tx.outputs.len() - 1;
        assert_eq!((sg.tx.outputs[m].value as i64, sg.tx.outputs[m].script_public_key.clone()), (pay_a, kpf_protocol::tx::p2pk_spk(&x.a_key)));
        if pay_b > 0 {
            assert_eq!((sg.tx.outputs[m - 1].value as i64, sg.tx.outputs[m - 1].script_public_key.clone()), (pay_b, kpf_protocol::tx::p2pk_spk(&x.b_key)));
            refused_at("B a sompi short", &set_value(&b, m - 1, pay_b as u64 - 1), &w.keys, 1);
            let mut sw = b.clone();
            sw.tx.outputs.swap(m, m - 1);
            refused_at("the two places swapped", &sw, &w.keys, 1);
        }
        refused_at("A a sompi short", &set_value(&b, m, pay_a as u64 - 1), &w.keys, 1);
    }
}

/// R7 to the sompi, rounded toward the side that asked, and the review's L2 measured: long 10 at 10 KAS, 9 sold back
/// at 10, merged and set off: the counter margins fall from 9.5 to 0.5 KAS, and a false close of the loser stakes the least
/// bond where it staked 1.9 KAS. A W of nothing leaves a counter margin; the share never passes BPS.
#[test]
fn net_counter_margins() {
    let w = world();
    assert_eq!(scaled(7, 0, 0), 7);
    assert_eq!(scaled(10_000, 50, 100), 5_000);
    assert_eq!(scaled(10_001, 1, 3), 6_668, "c - floor(c s / BPS), s = 3,333: rounded toward the asker");
    let mut r = Rng(0x2b_1e95);
    for _ in 0..20_000 {
        let wv = r.range(1, MARGIN_MAX * 6);
        let cancel = r.range(0, wv);
        let c = r.range(0, MARGIN_MAX);
        let s = scaled(c, cancel, wv);
        assert!((0..=c).contains(&s));
        let exact = c as i128 - c as i128 * cancel as i128 / wv as i128;
        assert!(s as i128 >= exact - c as i128 / 5_000 - 2, "within the share's rounding of the exact {exact}: {s}");
    }
    let x1 = w.matched(&w.m1, &w.a, &w.b, 10, P10, 19 * KAS, 19 * KAS, false);
    let x2 = w.matched(&w.m1, &w.b, &w.a, 9, P10, 19 * KAS, 19 * KAS, false);
    let (gb, one) = w.merge(&w.at(&x1, 710), &w.at(&x2, 711), false, 712, 6_300).expect("gathered");
    ok("gathered", &gb, &w.keys);
    assert_eq!((one.a_counter_margin, one.b_counter_margin), (95 * KAS / 10, 95 * KAS / 10), "the counter margins summed: 9.5 KAS");
    let bond_before = one.bond_of(SIDE_A);
    let g = w.live(&one, one.pot(), 6_300, 713);
    let (nb, net) = w.net(&g, 0, 1, 0, false, 714, 6_500).expect("a set-off");
    ok("set off", &nb, &w.keys);
    let BilateralNet::Goes(after) = net else { panic!("goes on") };
    assert_eq!((after.a_counter_margin, after.b_counter_margin), (one.a_counter_margin - (one.a_counter_margin / BPS_) * 9_473 - ((one.a_counter_margin % BPS_) * 9_473) / BPS_, one.b_counter_margin - (one.b_counter_margin / BPS_) * 9_473 - ((one.b_counter_margin % BPS_) * 9_473) / BPS_), "the share 180 / 190 of the worth: 9,473 basis points");
    assert_eq!(after.a_counter_margin, 50_065_000, "9.5 KAS scaled to 0.50 KAS");
    println!("L2: the counter margins {} KAS before the set-off, {} after; A's false close stakes {} KAS before and {} after", kas(one.a_counter_margin), kas(after.a_counter_margin), kas(bond_before), kas(after.bond_of(SIDE_A)));
    assert_eq!(bond_before, 76 * KAS / 10, "twice the lesser margin, 38 KAS, at the rate");
    // The loser is the one with less: write A's margin down to its floor and compare (a false close by A).
    let thin_a = Bilateral { a_margin: after.a_counter_margin, ..after.clone() };
    let thin_before = Bilateral { a_margin: one.a_counter_margin, ..one.clone() };
    assert_eq!((thin_before.bond_of(SIDE_A), thin_a.bond_of(SIDE_A)), (19 * KAS / 10, NOTE_MIN), "a loser at its counter margin stakes 1.9 KAS before and the least bond, 0.2 KAS, after");
}

/// A net carries the position's birth (docs/DESIGN-LAYOUT-W3.md, 5; the prices promised of the review's L5 are retired):
/// one that leaves one leg, either way round, and one that leaves several, at the engine; the birth a byte off at either
/// end refused by `KpfBiNet`.
#[test]
fn net_carries_the_birth() {
    let w = world();
    let l = |m: &CMarket, size: i64, dir: i64, entry: i64| XLeg { size, dir, entry, ..w.tpl(m).leg(1, 1) };
    for (k, dir) in [LONG, SHORT].into_iter().enumerate() {
        let x = by_hand(&w, vec![l(&w.m1, 5 * SC, dir, P10), l(&w.m1, 2 * SC, 3 - dir, P10)], 20 * KAS, 20 * KAS, 3 * KAS);
        let lx = w.at(&x, 720 + 2 * k as u32);
        let (b, net) = w.net(&lx, 0, 1, 0, false, 721 + 2 * k as u32, 6_200).expect("a set-off");
        ok("one leg left", &b, &w.keys);
        let BilateralNet::Goes(after) = net else { panic!("goes on") };
        assert_eq!((after.legs.len(), after.birth), (1, HAND_BIRTH), "A {}: one leg left, the birth carried", if dir == LONG { "long" } else { "short" });
        assert_eq!(&after.moving()[138..156], &birth_bytes(&HAND_BIRTH)[..]);
        for at in [0usize, 15] {
            let bad = Bilateral { birth: birth_off(after.birth, at), ..after.clone() };
            refused_at("the birth a byte off", &set_spk(&w, &b, 0, &bad.hash()), &w.keys, 1);
        }
    }
    // Three legs, one pair cancelled whole: one leg of another market left, the birth carried.
    let x = by_hand(&w, vec![l(&w.m1, 2 * SC, LONG, P10), l(&w.m1, 2 * SC, SHORT, P10), l(&w.m2, SC, LONG, P10)], 20 * KAS, 20 * KAS, KAS);
    let x = Bilateral { count: 3 + MARK, ..x };
    let lx = w.at(&x, 730);
    let (b, net) = w.net(&lx, 0, 1, 0, false, 731, 6_200).expect("a set-off");
    ok("a pair cancelled whole, one leg of another market left", &b, &w.keys);
    let BilateralNet::Goes(after) = net else { panic!("goes on") };
    assert_eq!((after.legs.len(), after.count, after.birth), (1, 1 + MARK, HAND_BIRTH), "the mark kept, the birth carried");
    let x4 = by_hand(&w, vec![l(&w.m1, 2 * SC, LONG, P10), l(&w.m1, SC, SHORT, P10), l(&w.m2, SC, LONG, P10)], 20 * KAS, 20 * KAS, KAS);
    let x4 = Bilateral { count: 3 + MARK, ..x4 };
    let l4 = w.at(&x4, 732);
    let (b, net) = w.net(&l4, 0, 1, 0, false, 733, 6_200).expect("a set-off");
    ok("two legs left", &b, &w.keys);
    let BilateralNet::Goes(after) = net else { panic!("goes on") };
    assert_eq!((after.legs.len(), after.birth), (2, HAND_BIRTH), "several: the birth carried");
    let bad = Bilateral { birth: birth_off(after.birth, 7), ..after.clone() };
    refused_at("the birth a byte off, two legs left", &set_spk(&w, &b, 0, &bad.hash()), &w.keys, 1);
}

/// The review's L3 and T32-3: a merge and a net by nobody, or by one side's key alone, show an input that landed two
/// max delays after each position they take did WHERE THAT ACCOUNT CARRIES A TIME AT WILL (review T32-9: one that no
/// merge, net or addition touched joins at once, so that a hedge is one position with what it hedges before a step of
/// either lands), and move the position cooldown two max delays on (an addition one); by both they are held to the time at
/// will alone. So a stranger respends a position once in two max delays after its first respend: a stater has two
/// max delays from each respend's landing. Each a DAA before refused. And what it does to the tool's own loop.
#[test]
fn merge_hold() {
    let w = world();
    let (x1, x2, x3) = (w.ab(10, P10, false), w.ab(4, P10, false), w.matched(&w.m1, &w.b, &w.a, 2, P10 * 11 / 10, 10 * KAS, 10 * KAS, false));
    let (l1, l2) = (w.live(&x1, x1.pot(), 6_000, 740), w.live(&x2, x2.pot(), 6_100, 741));
    assert!(Bilateral::merge(&shown(&l1), &shown(&l2), 6_101, false).is_ok(), "two positions no merge touched join at once (T32-9)");
    let (gb, one) = w.merge(&l1, &l2, false, 742, 6_300).expect("a merge");
    let gs = ok("gathered", &gb, &w.keys);
    assert!(accepted(&with_daa(&gb, 3, 6_101), &w.keys), "with the first coin after the later landing");
    assert_eq!(one.cooldown, 6_100 + 2 * LATE, "two max delays after the later landing");
    // The merged position lands at 6,350. Its position cooldown (6,300) is past, yet the next merge or net by nobody, or
    // by one side alone, waits until 6,550, two max delays after it landed (before T32-3 it went at 6,350).
    let g = nth(&gs, 0, one.clone(), 6_350);
    let l3 = w.live(&x3, x3.pot(), 6_000, 743);
    let (b, two) = w.merge(&g, &l3, false, 744, 6_550).expect("the next merge");
    ok("the next merge, two max delays after", &b, &w.keys);
    assert_eq!(two.cooldown, 6_350 + 2 * LATE);
    for at in [6_350u64, 6_450, 6_549] {
        refused_at(&format!("the next merge by nobody at {at}"), &with_daa(&b, 3, at), &w.keys, 2);
    }
    let (nb, net) = w.net(&g, 0, 1, w_entry(&one), false, 745, 6_550).expect("a net");
    ok("a net two max delays after", &nb, &w.keys);
    if let BilateralNet::Goes(n) = net {
        assert_eq!(n.cooldown, 6_350 + 2 * LATE, "a net: two max delays on as well");
    }
    refused_at("a net a max delay after", &with_daa(&nb, 2, 6_450), &w.keys, 1);
    refused_at("a net a DAA before", &with_daa(&nb, 2, 6_549), &w.keys, 1);
    // By one side's key alone, held the same.
    let (ab, _) = w.merge(&g, &l3, By::A, 746, 6_550).expect("by A alone");
    ok("by A alone, two max delays after", &ab, &w.keys);
    refused_at("by A alone a DAA before", &with_daa(&ab, 3, 6_549), &w.keys, 2);
    let (an, _) = w.net(&g, 0, 1, w_entry(&one), By::B, 747, 6_550).expect("by B alone");
    ok("netted by B alone, two max delays after", &an, &w.keys);
    refused_at("netted by B alone a DAA before", &with_daa(&an, 2, 6_549), &w.keys, 1);
    // By both, at the position cooldown alone: the two keys agree.
    let (bb, _) = w.merge(&g, &l3, true, 748, 6_350).expect("by both");
    ok("by both, at the position cooldown, as the position lands", &bb, &w.keys);
    let (bn, _) = w.net(&g, 0, 1, w_entry(&one), true, 749, 6_350).expect("netted by both");
    ok("netted by both, as the position lands", &bn, &w.keys);
    // A statement is not held to either: A states at once on the merged position (it lands between two respends).
    let (st, tk) = one.take(SIDE_A, KAS, &[P10, P10], T0, g.value as i64).expect("a withdrawal on the merged position");
    let b = tb::bilateral_state(&w.lib, &g, &w.script("KpfBiState"), &st, &tk.said(), w.payer(&w.a, &coin(&w.a, 750))).expect("built");
    ok("a statement lands between two respends", &b, &w.keys);
    println!("T32-3: a stranger respends a position once in two max delays: after a respend lands, a statement or a hand-over has {} DAA ({} s at 10 blocks a second) before the next", 2 * LATE, 2 * LATE / 10);
    println!("the tool's loop: two fills landed at 6,000 and 6,100 are merged from 6,300; the position landed at 6,350 is netted from 6,550: one leg {} DAA after the later fill at the least (before T32-3, {}), each step shown a coin of the funder's that landed then", 6_550 - 6_100, 6_350 - 6_100);
}

fn w_entry(x: &Bilateral) -> i64 {
    x.net_entry(0, 1).expect("an entry")
}

const BPS_: i64 = 10_000;

// ============================================================================ statements on n legs

/// A statement as it is given (the position bound with the stater's time, odd).
#[allow(clippy::too_many_arguments)]
fn raw_stated(x: &Bilateral, kind: i64, tk: &PosWithdraw, outs: Outs, t0: i64, held: i64, stater_key: [u8; 32]) -> Statement {
    Statement { position: x.bound(kind, tk.side, t0).hash(), dispute_period: x.dispute_period, max_delay: x.t.late_daa, kind, t0, arg: tk.arg(), outs, bond: x.bond_of(stater_of(kind, tk.side)), stater_key, held }
}

/// The take of `amount` by `side` at the prices `p` naming the leg `skip`, its outputs those its end would write.
fn raw_take(x: &Bilateral, side: i64, amount: i64, p: &[i64], skip: i64, t0: i64, held: i64) -> (Statement, PosWithdraw) {
    let l = &x.legs[(skip.max(1) - 1) as usize];
    let leave = (skip > 0).then(|| (kpf_protocol::reserve::Head::of(l), kpf_protocol::reserve::units_of(l)));
    let tk = PosWithdraw { side, amount, rows: x.trace_without(p, skip), skip, leave };
    let key = x.key_of(side).expect("a side");
    let outs = match take_outs_of(x, side, t0, &tk.said(), &key, held) {
        Some(o) => Outs::read(&o).expect("outs"),
        None => Outs::of(&[Out { key: false, to: [1; 32], value: held - amount }, Out { key: true, to: key, value: amount }]).expect("outs"),
    };
    (raw_stated(x, KIND_POSITION_WITHDRAW, &tk, outs, t0, held, key), tk)
}

/// An end (kind 3 or 4) on `side` at the prices `p` naming the leg `skip`, with the fee and the entries `pays`.
#[allow(clippy::too_many_arguments)]
fn raw_end(x: &Bilateral, kind: i64, side: i64, p: &[i64], skip: i64, fee: i64, pays: &[([u8; 32], i64)], t0: i64, held: i64) -> (Statement, PosWithdraw) {
    let l = &x.legs[(skip.max(1) - 1) as usize];
    let leave = (skip > 0).then(|| (kpf_protocol::reserve::Head::of(l), kpf_protocol::reserve::units_of(l)));
    let tk = PosWithdraw { side, amount: fee, rows: x.trace_without(p, skip), skip, leave };
    let outs = Outs::of(&pays.iter().map(|(k, v)| Out { key: true, to: *k, value: *v }).collect::<Vec<_>>()).expect("the end's outputs");
    let stater_key = x.key_of(stater_of(kind, side)).expect("a side");
    (raw_stated(x, kind, &tk, outs, t0, held, stater_key), tk)
}

/// The entries an end of the model writes (A's due, B's, the fee) for `raw_end`.
fn pays_of(x: &Bilateral, e: &BilateralEnd, stater_key: [u8; 32]) -> Vec<([u8; 32], i64)> {
    [(x.a_key, e.pay_a), (x.b_key, e.pay_b), (stater_key, if e.fee >= PAY_MIN { e.fee } else { 0 })].into_iter().filter(|(_, v)| *v >= PAY_MIN).collect()
}

/// A disputed point of `st` as it stands under the registry's id (built by hand: the test holds the UTXO).
fn pointed_raw(w: &W, st: &Statement, point: i64, n: u32) -> OLive<Pointed> {
    let q = Pointed { st: *st, disputer: xk(&w.w), point };
    OLive { value: (st.held + 2 * st.bond) as u64, s: q, id: Some(w.oid), op: op(n), daa: DISPUTED }
}

/// The end twin run on a disputed point 0 of `st` (built by hand), with the verdict `verdict`: the signed answer if
/// the engine takes it.
fn end_run(w: &W, x: &Bilateral, st: &Statement, tk: &PosWithdraw, verdict: bool, n: u32) -> Option<OSigned> {
    let q = pointed_raw(w, st, 0, n);
    let on = x.bound(st.kind, tk.side, st.t0);
    let name = if st.kind == KIND_POSITION_WITHDRAW || is_step(st.kind, tk) { "KpfBiAnswerWithdraw" } else { "KpfBiAnswerClose" };
    let (b, _) = tb::bilateral_answer_withdraw(&w.lib, &q, &on, tk, &w.script(name), xk(&w.c), w.payer(&w.c, &coin(&w.c, 33)), Some(verdict)).expect("an answer");
    run(&b, &w.keys).ok()
}

/// The end twin takes the verdict `right` of `st` and refuses the other; the model says the same.
fn end_is(w: &W, what: &str, x: &Bilateral, st: &Statement, tk: &PosWithdraw, right: bool) {
    let on = x.bound(st.kind, tk.side, st.t0);
    assert_eq!(on.end_right(st.kind, tk, &st.stater_key, &st.outs, st.held), right, "{what}: the model");
    assert!(end_run(w, x, st, tk, right, 500).is_some(), "{what}: the end twin refuses the verdict {right}");
    assert!(end_run(w, x, st, tk, !right, 501).is_none(), "{what}: the end twin takes the verdict {}", !right);
}

/// `KpfBiState` run on `st`, built as it is given: accepted?
fn states(w: &W, position: &OLive<Bilateral>, st: &Statement, said: &[u8]) -> bool {
    let who = w.who_of(&st.stater_key);
    let b = tb::bilateral_state(&w.lib, position, &w.script("KpfBiState"), st, said, w.payer(who, &coin(who, 34))).expect("built");
    accepted(&b, &w.keys)
}

/// Three legs of two markets, marked: A long 10 at 10 and short 4 at 11 in market 1, long 3 at 20 in market 2.
fn three(w: &W) -> Bilateral {
    let a = w.matched(&w.m1, &w.a, &w.b, 10, P10, 20 * KAS, 20 * KAS, true);
    let b = w.matched(&w.m1, &w.b, &w.a, 4, P10 * 11 / 10, 8 * KAS, 8 * KAS, true);
    let c = w.matched(&w.m2, &w.a, &w.b, 3, 2 * P10, 12 * KAS, 12 * KAS, true);
    merged(&[a, b, c])
}

/// Review T29-12: the bond's floor is the counter margin asked of the stater. B asked 20 KAS of A, A asked 5 of B, the lesser
/// margin 8 KAS: A states for twice the rate of 20, B for twice the rate of 8 (more than 5), a sompi off refused.
#[test]
fn legs_bond_stater() {
    let w = world();
    let x = Bilateral { a_margin: 25 * KAS, b_margin: 8 * KAS, a_counter_margin: 5 * KAS, b_counter_margin: 20 * KAS, ..w.ab(10, P10, false) };
    let pos = w.at(&x, 800);
    assert_eq!((x.bond_of(SIDE_A), x.bond_of(SIDE_B)), (4 * KAS, 16 * KAS / 10));
    for (side, kind, bond) in [(SIDE_A, KIND_POSITION_CLOSE, 4 * KAS), (SIDE_B, KIND_POSITION_CLOSE, 16 * KAS / 10), (SIDE_A, KIND_POSITION_LIQUIDATE, 16 * KAS / 10), (SIDE_B, KIND_POSITION_LIQUIDATE, 4 * KAS)] {
        let (st, tk) = raw_end(&x, kind, side, &[P10], 1, 0, &[(x.a_key, x.pot())], T0, x.pot());
        assert_eq!(st.bond, bond, "side {side}, kind {kind}: the stater's counter margin");
        assert!(states(&w, &pos, &st, &tk.said()), "side {side}, kind {kind}");
        for d in [-1, 1] {
            assert!(!states(&w, &pos, &Statement { bond: st.bond + d, ..st }, &tk.said()), "side {side}, kind {kind}: a sompi off");
        }
    }
}

/// A take names a leg only to take it out (docs/DESIGN-STEP2-LEGS.md 3.4; build OUT, docs/DESIGN-LEG-OUT.md): naming leg
/// 1 or 2 of two is that leg's leg out, its outputs `take_outs_of`'s, taken by the model and by `KpfBiState` (it was refused
/// before build OUT); the whole (0) taken.
#[test]
fn legs_take_names_no_leg() {
    let w = world();
    let x = merged(&[w.ab(10, P10, false), w.ab(5, P10, false)]);
    let pos = w.at(&x, 810);
    let p = [P10 * 11 / 10, P10 * 11 / 10];
    for skip in [0, 1, 2] {
        let (st, tk) = raw_take(&x, SIDE_A, KAS, &p, skip, T0, x.pot());
        let said = tk.said();
        assert_eq!(tk.leg_out(), skip, "the leg {skip} named");
        assert!(change_refusal(&x, KIND_POSITION_WITHDRAW, T0, &said, &st.outs.bytes(), &st.stater_key, st.held).is_none(), "the leg {skip}");
        assert!(states(&w, &pos, &st, &said), "the leg {skip}: KpfBiState");
    }
}

/// A take over three legs of two markets is of the whole: at the floor of the whole taken and right at its end; a sompi
/// past it refused by the tool and answered wrong.
#[test]
fn legs_take() {
    let w = world();
    let x = three(&w);
    let pos = w.at(&x, 820);
    let p = [P10 * 105 / 100, P10 * 105 / 100, 2 * P10 * 102 / 100];
    for side in [SIDE_A, SIDE_B] {
        let max = x.take_max(side, &p);
        assert!(max > PAY_MIN, "side {side} takes something: {max}");
        let (st, tk) = x.take(side, max, &p, T0, x.pot()).expect("at the floor of the whole");
        assert!(states(&w, &pos, &st, &tk.said()));
        end_is(&w, "a withdrawal at the floor of the whole", &x, &st, &tk, true);
        assert!(x.take(side, max + 1, &p, T0, x.pot()).is_err());
        let (st, tk) = raw_take(&x, side, max + 1, &p, 0, T0, x.pot());
        end_is(&w, "a withdrawal a sompi past the floor", &x, &st, &tk, false);
        println!("side {side}: takes up to {} KAS of three legs", kas(max));
    }
}

/// STEP2 16, carried here (3.4): a withdrawal that leaves the other side below its maintenance less the tolerance, with what
/// it keeps whole, is answered wrong; at that threshold it is right. Both sides, on one leg and on three.
#[test]
fn legs_take_leaves_liquidated() {
    let w = world();
    for (k, x0) in [w.ab(10, P10, false), three(&w)].into_iter().enumerate() {
        for side in [SIDE_A, SIDE_B] {
            let other = 3 - side;
            // A price at which the taker gains: up where it is A (long), down where it is B.
            let up = if side == SIDE_A { 103 } else { 97 };
            let p: Vec<i64> = x0.legs.iter().map(|l| l.entry * up / 100).collect();
            let rows = x0.trace(&p);
            let last = *rows.last().expect("a row");
            let (wo, eo) = last.asked(other);
            let lo = rate_up(wo, x0.t.mmr_bps - x0.t.g_bps) + eo;
            // The other side's margin moved so that its due at these prices is the threshold, then a sompi below.
            for (d, right) in [(0, true), (-1, false)] {
                let due_now = if other == SIDE_A { x0.a_margin + last.gain } else { x0.b_margin - last.gain };
                let shift = lo - due_now + d;
                let mut x = x0.clone();
                if other == SIDE_A {
                    x.a_margin += shift;
                } else {
                    x.b_margin += shift;
                }
                assert!(x.a_margin >= 0 && x.b_margin >= 0);
                let (st, tk) = raw_take(&x, side, PAY_MIN, &p, 0, T0, x.pot());
                assert_eq!(x.bound(KIND_POSITION_WITHDRAW, side, T0).leaves_liquidated(side, &last), !right);
                end_is(&w, &format!("{k}: side {side} leaves the other at its threshold {d}"), &x, &st, &tk, right);
                assert_eq!(x.take(side, PAY_MIN, &p, T0, x.pot()).is_ok(), right, "the tool");
            }
        }
    }
}

/// An end of the whole: on three legs a close alone by A and a step on A by B name the leg 0 and are right; naming the
/// leg 1 there is wrong; naming 0 on a position of one leg is wrong. Each applied by `KpfStmtApply`.
#[test]
fn legs_end_whole() {
    let w = world();
    let x = three(&w);
    let pos = w.at(&x, 830);
    // A close alone by A where A stands well.
    let p = [P10, P10, 2 * P10];
    let (st, tk, e) = x.leave(SIDE_A, &p, T0, x.pot()).expect("a close alone of the whole");
    assert_eq!((tk.skip, tk.leave), (0, None));
    assert!(states(&w, &pos, &st, &tk.said()));
    end_is(&w, "a close alone of three legs", &x, &st, &tk, true);
    let s = w.stated(&pos, &st, &tk.said());
    let sg = ok("applied", &tb::bilateral_apply(&w.lib, &s, &w.script("KpfStmtApply"), w.payer(&w.f, &coin(&w.f, 831))).expect("applied"), &w.keys);
    println!("a close alone of three legs: {e:?}; applied: {} bytes", sg.mass.size);
    let (st1, tk1) = raw_end(&x, KIND_POSITION_CLOSE, SIDE_A, &p, 1, 0, &pays_of(&x, &e, x.a_key), T0, x.pot());
    end_is(&w, "a close of three legs naming the leg 1", &x, &st1, &tk1, false);
    // A step on A by B where A is thin.
    let low = [P10 * 65 / 100, P10 * 65 / 100, 2 * P10 * 65 / 100];
    let (st, tk, e) = x.liq(SIDE_A, &low, T0, x.pot()).expect("a step of the whole");
    assert_eq!(st.stater_key, x.b_key);
    end_is(&w, "a step of three legs", &x, &st, &tk, true);
    let (st1, tk1) = raw_end(&x, KIND_POSITION_LIQUIDATE, SIDE_A, &low, 1, e.fee, &pays_of(&x, &e, x.b_key), T0, x.pot());
    end_is(&w, "a step of three legs naming the leg 1", &x, &st1, &tk1, false);
    // Naming 0 on one leg.
    let y = w.ab(10, P10, false);
    let (st, tk, e) = y.leave(SIDE_A, &[P10], T0, y.pot()).expect("a close of one leg");
    assert_eq!(tk.skip, 1);
    end_is(&w, "a close of one leg naming it", &y, &st, &tk, true);
    let (st0, tk0) = raw_end(&y, KIND_POSITION_CLOSE, SIDE_A, &[P10], 0, 0, &pays_of(&y, &e, y.a_key), T0, y.pot());
    end_is(&w, "a close of one leg naming 0", &y, &st0, &tk0, false);
}

/// 3.5 (b), turned by build STEP from a fee into a refusal (docs/DESIGN-LAYOUT-W3.md 2.1): a whole liquidation is
/// answered WRONG where a step of n - 1 of the largest leg's n units would leave the side at its floor on what stays after
/// that step's fee; a sompi below that edge it is RIGHT, its fee the liquidation rate of the summed worth (R6's fee of the
/// largest leg is retired). At the edge, a sompi either side, the end twin takes the model's verdict and refuses the other.
#[test]
fn legs_step_fee() {
    let w = world();
    let x0 = three(&w);
    let low = [P10 * 9 / 10, P10 * 9 / 10, 2 * P10 * 9 / 10];
    let rows = x0.trace(&low);
    let last = *rows.last().expect("a row");
    let (wl, kl) = Bilateral::largest_leg_at(&rows);
    let l = x0.legs[kl - 1];
    let wd = worth(l.size - 1, rows[kl - 1].a, l.scale);
    let wk = last.wa.max(last.wb);
    let (ws, _) = last.asked(SIDE_A);
    let edge = rate_up(ws - wd, x0.t.mmr_bps + x0.t.g_bps) + step_fee(wd, wk, x0.t.liq_fee_bps, STEP_FEE_MIN);
    println!("three legs at 90 %: their worth {} KAS, the largest leg {} KAS (leg {kl}); the deepest step of it {} KAS; the edge {} KAS", kas(wk), kas(wl), kas(wd), kas(edge));
    for (d, refused) in [(0, true), (-1, false)] {
        let x = Bilateral { a_margin: edge + d - last.gain, ..x0.clone() };
        assert!(x.a_margin >= 0 && x.below_line(SIDE_A, &last), "below its line on the whole");
        assert_eq!(x.whole_refused(SIDE_A, &rows), refused, "the refusal at {d}");
        assert_eq!(x.liq(SIDE_A, &low, T0, x.pot()).is_err(), refused, "the model at {d}");
        // The whole as the rule before build STEP wrote it: the fee of the summed worth.
        let pot = x.pot();
        let mut am = (x.a_margin + last.gain).clamp(0, pot);
        let mut bm = pot - am;
        let fee = rate_down(wk, x.t.liq_fee_bps).min(am);
        am -= fee;
        if am < PAY_MIN {
            bm += am;
            am = 0;
        }
        let e = BilateralEnd { pay_a: am, pay_b: bm, fee, to_applier: 0 };
        let (st, tk) = raw_end(&x, KIND_POSITION_LIQUIDATE, SIDE_A, &low, 0, fee, &pays_of(&x, &e, x.b_key), T0, x.pot());
        end_is(&w, &format!("the whole at {d}"), &x, &st, &tk, !refused);
    }
}

/// The count against the rows: a position whose count says one leg more or less than its legs (written by hand, as
/// a lie could) with a right trace of its legs is answered wrong at its end, by either twin; the mark aside.
#[test]
fn legs_count_rows() {
    let w = world();
    let x = three(&w);
    let p = [P10 * 101 / 100, P10 * 101 / 100, 2 * P10];
    for (count, right) in [(3 + MARK, true), (3, true), (2 + MARK, false), (4 + MARK, false), (3 + 2 * MARK, true)] {
        let y = Bilateral { count, ..x.clone() };
        let (st, tk) = raw_take(&y, SIDE_A, KAS, &p, 0, T0, y.pot());
        assert_eq!(y.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0).end_right(KIND_POSITION_WITHDRAW, &tk, &st.stater_key, &st.outs, st.held), right, "a withdrawal, count {count}");
        end_is(&w, &format!("a withdrawal, count {count}"), &y, &st, &tk, right);
        let e = y.bound(KIND_POSITION_CLOSE, SIDE_A, T0).ended(KIND_POSITION_CLOSE, SIDE_A, 0, &y.trace(&p), &y.a_key);
        assert_eq!(e.is_some(), right, "a close, count {count}");
        let pays = e.map(|e| pays_of(&y, &e, y.a_key)).unwrap_or(vec![(y.a_key, y.pot())]);
        let (st, tk) = raw_end(&y, KIND_POSITION_CLOSE, SIDE_A, &p, 0, 0, &pays, T0, y.pot());
        end_is(&w, &format!("a close, count {count}"), &y, &st, &tk, right);
    }
}

// ============================================================================ random positions of several legs

/// A random position of `n` legs, as matches and the model's merges write it: legs of market 1 (and of market 2 where
/// `marked`), each A long or short, 1 to 20 units at 5 to 15 KAS, each side bringing its counter margin and up to 30 KAS more.
fn random_pos(w: &W, r: &mut Rng, n: usize, marked: bool) -> Bilateral {
    let parts: Vec<Bilateral> = (0..n)
        .map(|_| {
            let m = if marked && r.one_in(2) { &w.m2 } else { &w.m1 };
            let units = r.range(1, 20);
            let x = r.range(P10 / 2, 3 * P10 / 2);
            let wth = worth(units * SC, x, SC);
            let c = counter_margin(wth, 0, 500);
            let (lm, sm) = (c + r.range(NOTE_MIN, 30 * KAS), c + r.range(NOTE_MIN, 30 * KAS));
            if r.one_in(2) {
                w.matched(m, &w.a, &w.b, units, x, lm, sm, marked)
            } else {
                w.matched(m, &w.b, &w.a, units, x, lm, sm, marked)
            }
        })
        .collect();
    merged(&parts)
}

/// Prices for the legs of `x`: each leg's entry moved by up to a fifth either way.
fn random_prices(r: &mut Rng, x: &Bilateral) -> Vec<i64> {
    x.legs.iter().map(|l| (l.entry + r.range(-l.entry / 5, l.entry / 5)).clamp(1, l.price_max)).collect()
}

/// What `KpfBiMerge` writes of `x1` and `x2` whatever its checks say (the output a merge the script took would
/// have): for refusals, so that a refused merge is refused for its rows and not for its output.
fn would_merge(x1: &OLive<Bilateral>, x2: &OLive<Bilateral>) -> Bilateral {
    let (a, b) = (&x1.s, &x2.s);
    let o = if (b.a_key, b.b_key) == (a.a_key, a.b_key) { b.clone() } else { b.turned() };
    let late2 = 2 * a.t.late_daa;
    Bilateral {
        legs: [a.legs.clone(), o.legs.clone()].concat(),
        a_margin: a.a_margin + o.a_margin,
        b_margin: a.b_margin + o.b_margin,
        cooldown: a.cooldown.max(b.cooldown).max(x1.daa as i64 + late2).max(x2.daa as i64 + late2),
        a_counter_margin: a.a_counter_margin + o.a_counter_margin,
        b_counter_margin: a.b_counter_margin + o.b_counter_margin,
        birth: merged_births(a, b),
        count: a.legs_n() + o.legs_n() + MARK * (a.count / MARK),
        a_cooldown: later_time(a.a_cooldown, o.a_cooldown),
        b_cooldown: later_time(a.b_cooldown, o.b_cooldown),
        ..a.clone()
    }
}

/// 1,000 random pairs (one to five legs a side, both orientations, marks, two markets, odd and even times, a coin
/// before a time, an input short of its pot): the engine takes what the model takes, the output the script would
/// write given either way; each taken one with its output changed by a sompi or a DAA is refused.
#[test]
fn merge_random() {
    let w = world();
    let mut r = Rng(0x2b_6a77);
    let (mut taken, mut refused_n) = (0, 0);
    for i in 0..1_000u32 {
        let marked = r.one_in(2);
        let (n1, n2) = (r.range(1, 5) as usize, r.range(1, 3) as usize);
        let mut x1 = random_pos(&w, &mut r, n1, marked);
        let m2 = if r.one_in(8) { !marked } else { marked };
        let mut x2 = random_pos(&w, &mut r, n2, m2);
        for t in [&mut x1.a_cooldown, &mut x1.b_cooldown, &mut x2.a_cooldown, &mut x2.b_cooldown] {
            if r.one_in(10) {
                *t = r.pick(&[1, 2, 6_000, 6_001, 6_300]);
            }
        }
        let both = r.one_in(4);
        let h1 = x1.pot() + r.pick(&[0, 0, 0, -1, KAS]);
        let (l1, l2) = (w.live(&x1, h1, 6_000, 1_000 + 2 * i), w.live(&x2, x2.pot(), r.pick(&[6_000, 6_050]), 1_001 + 2 * i));
        let coin = r.pick(&[6_000u64, 6_299, 6_300, 7_000]);
        let model = Bilateral::merge(&shown(&l1), &shown(&l2), coin as i64, both);
        let out = model.clone().unwrap_or_else(|_| would_merge(&l1, &l2));
        let b = merge_as(&w, &l1, &l2, &out, l1.value + l2.value, 3, both, 3_000 + i, coin);
        let got = accepted(&b, &w.keys);
        assert_eq!(got, model.is_ok(), "case {i}: the engine {got}, the model {:?}", model.as_ref().err());
        if got {
            taken += 1;
            if i % 4 == 0 {
                for bad in [Bilateral { a_margin: out.a_margin + 1, ..out.clone() }, Bilateral { cooldown: out.cooldown - 1, ..out.clone() }, Bilateral { b_counter_margin: out.b_counter_margin - 1, ..out.clone() }, Bilateral { count: out.count + MARK, ..out.clone() }, Bilateral { birth: birth_off(out.birth, 3), ..out.clone() }] {
                    refused_at(&format!("case {i}: the output changed"), &set_spk(&w, &b, 0, &bad.hash()), &w.keys, 2);
                }
            }
        } else {
            refused_n += 1;
        }
    }
    println!("gather_random: {taken} taken, {refused_n} refused, the engine as the model in each");
    assert!(taken >= 250 && refused_n >= 250, "{taken} {refused_n}");
}

/// 4,000 random set-offs and merges at the model, 400 of each at the engine: `ep` and r, or u and m, to the sompi; each
/// side's worth before and after within a sompi at 40 prices, the sign of the difference asserted (a merge's r goes to
/// whom it disfavours); the counter margins of a set-off no more than before, and as R7 scales them.
#[test]
fn net_random() {
    let w = world();
    let mut r = Rng(0x2b_4e71);
    let l = |m: &CMarket, size: i64, dir: i64, entry: i64| XLeg { size, dir, entry, ..w.tpl(m).leg(1, 1) };
    let (mut merges, mut setoffs, mut engine) = (0, 0, 0);
    for i in 0..8_000u32 {
        let same = i % 2 == 0;
        let (sa, sb) = (r.range(1, 40 * SC), r.range(1, 40 * SC));
        let (ea, eb) = (r.range(P10 / 2, 2 * P10), r.range(P10 / 2, 2 * P10));
        let da = r.pick(&[LONG, SHORT]);
        let db = if same { da } else { 3 - da };
        let mut legs = vec![l(&w.m1, sa, da, ea), l(&w.m1, sb, db, eb)];
        if r.one_in(3) {
            legs.push(l(&w.m2, r.range(1, 10 * SC), r.pick(&[LONG, SHORT]), P10));
        }
        let n = legs.len();
        let c = r.range(0, 50 * KAS);
        let x = Bilateral { count: n as i64 + MARK, ..by_hand(&w, legs, 2_000 * KAS, 2_000 * KAS, c) };
        let ep = x.net_entry(0, 1).unwrap_or(0);
        let Ok(net) = x.net(x.pot(), 0, 1, ep, 6_000, 6_200, false) else {
            assert!(same, "case {i}: a set-off refused");
            continue;
        };
        let after = match &net {
            BilateralNet::Goes(a) => a.clone(),
            BilateralNet::Ends { pay_a, pay_b } => Bilateral { legs: vec![], a_margin: *pay_a, b_margin: *pay_b, ..x.clone() },
        };
        // Each side's worth, its margin and its gain at the price, before and after.
        let raw = |y: &Bilateral, p: i64| y.a_margin + y.legs.iter().map(|lg| kpf_protocol::thin::leg_gain_at(lg, if lg.market == w.m1.id() { p } else { P10 })).sum::<i64>();
        let pot_moved = x.a_margin - after.a_margin;
        for _ in 0..40 {
            let p = r.range(1, 3 * P10);
            let d = raw(&after, p) - raw(&x, p);
            assert!((-1..=1).contains(&d), "case {i}: A's worth moved {d} at {p}");
        }
        if same {
            let (ep2, rr) = merge_entry(sa, ea, sb, eb, SC, w.m1.p.price_max).expect("an entry");
            assert_eq!(ep, ep2);
            assert_eq!(pot_moved, if da == LONG { rr } else { -rr }, "case {i}: r from the side that holds the leg long");
            assert!(rr >= 0);
            assert_eq!((after.a_counter_margin, after.b_counter_margin), (x.a_counter_margin, x.b_counter_margin), "a merge moves no counter margin");
            merges += 1;
        } else {
            let u = sa.min(sb);
            let (el, es) = if da == LONG { (ea, eb) } else { (eb, ea) };
            assert_eq!(-pot_moved, worth(u, es, SC) - worth(u, el, SC), "case {i}: m");
            if let BilateralNet::Goes(a) = &net {
                let wv: i64 = x.legs.iter().map(|lg| worth(lg.size, lg.entry, lg.scale)).sum();
                let cancel = worth(u, es, SC) + worth(u, el, SC);
                assert_eq!((a.a_counter_margin, a.b_counter_margin), (scaled(x.a_counter_margin, cancel, wv), scaled(x.b_counter_margin, cancel, wv)));
                assert!(a.a_counter_margin <= x.a_counter_margin);
            }
            setoffs += 1;
        }
        if i % 20 == 0 {
            let lx = w.at(&x, 5_000 + i);
            let (b, _) = w.net(&lx, 0, 1, ep, false, 6_000 + i, 6_200).expect("built");
            ok(&format!("case {i} at the engine"), &b, &w.keys);
            if let BilateralNet::Goes(a) = &net {
                refused_at(&format!("case {i}: A's margin a sompi more"), &set_spk(&w, &b, 0, &Bilateral { a_margin: a.a_margin + 1, ..a.clone() }.hash()), &w.keys, 1);
            }
            engine += 1;
        }
    }
    println!("net_random: {merges} merges, {setoffs} set-offs; {engine} at the engine");
    assert!(merges >= 3_000 && setoffs >= 3_000 && engine >= 300);
}

/// 3.2: what a side is left unpaid never grows by a merge, over 200,000 random pairs of positions and prices on the
/// positions the builder writes (2,000 of the merges run at the engine); a side receives less together only where it
/// is itself bust in one of the two.
#[test]
fn merge_never_unpaid() {
    let w = world();
    let mut r = Rng(0x2b_0bad);
    let (mut less, mut engine) = (0, 0);
    let mut pool: Vec<Bilateral> = (0..200).map(|k| random_pos(&w, &mut r, 1 + k % 3, k % 2 == 0)).collect();
    for i in 0..200_000u32 {
        let (k1, k2) = (r.range(0, 199) as usize, r.range(0, 199) as usize);
        if k1 == k2 || pool[k1].marked() != pool[k2].marked() || pool[k1].legs_n() + pool[k2].legs_n() > 6 {
            continue;
        }
        let (x1, x2) = (&pool[k1], &pool[k2]);
        let (l1, l2) = (OLive { s: x1.clone(), value: x1.pot() as u64, id: None, op: op(1), daa: 6_000 }, OLive { s: x2.clone(), value: x2.pot() as u64, id: None, op: op(2), daa: 6_000 });
        let Ok(one) = Bilateral::merge(&shown(&l1), &shown(&l2), 1_000_000, false) else { continue };
        let o = if (x2.a_key, x2.b_key) == (x1.a_key, x1.b_key) { x2.clone() } else { x2.turned() };
        let p1 = random_prices(&mut r, x1);
        let p2 = random_prices(&mut r, x2);
        let p = [p1.clone(), p2.clone()].concat();
        for side in [SIDE_A, SIDE_B] {
            let apart = unpaid(x1, side, &p1) + unpaid(&o, side, &p2);
            let together = unpaid(&one, side, &p);
            assert!(together <= apart, "case {i} side {side}: unpaid {together} together, {apart} apart");
            let (d1, d2, d) = (due_at(x1, side, &p1), due_at(&o, side, &p2), due_at(&one, side, &p));
            if d < d1 + d2 {
                less += 1;
                let raw = |y: &Bilateral, q: &[i64]| {
                    let g: i64 = y.legs.iter().zip(q).map(|(l, x)| kpf_protocol::thin::leg_gain_at(l, *x)).sum();
                    if side == SIDE_A { y.a_margin + g } else { y.b_margin - g }
                };
                assert!(raw(x1, &p1) < 0 || raw(&o, &p2) < 0, "case {i} side {side}: receives less together, bust in neither");
            }
        }
        if i % 40 == 0 && engine < 2_000 {
            let (b, _) = w.merge(&w.at(x1, 100_000 + 2 * i), &w.at(x2, 100_001 + 2 * i), false, 200_000 + i, 6_300).expect("built");
            ok(&format!("case {i} at the engine"), &b, &w.keys);
            engine += 1;
        }
        if i % 1_000 == 0 {
            if one.legs_n() <= 3 {
                pool[k1] = one.clone();
            }
        }
    }
    println!("gather_never_unpaid: {less} side-cases received less together, each bust in one position; {engine} merges at the engine");
    assert!(engine >= 1_500, "{engine} at the engine");
}

/// The review's L7, restricted as it says: of a side at or above its floor in both positions, what it may take after a
/// merge is no less than the two before (its floor no more than the two floors); the floor after no less than the
/// summed counter margins asked of it; the bond after is the sums' with the stater's summed counter margin. Its counter-case shown.
#[test]
fn merge_floor_bond() {
    let w = world();
    let mut r = Rng(0x2b_f100);
    let mut checked = 0;
    for i in 0..20_000u32 {
        let marked = r.one_in(2);
        let (n1, n2) = (r.range(1, 3) as usize, r.range(1, 3) as usize);
        let x1 = random_pos(&w, &mut r, n1, marked);
        let x2 = random_pos(&w, &mut r, n2, marked);
        let (l1, l2) = (w.at(&x1, 1), w.at(&x2, 2));
        let Ok(one) = Bilateral::merge(&shown(&l1), &shown(&l2), 1_000_000, false) else { continue };
        let o = if (x2.a_key, x2.b_key) == (x1.a_key, x1.b_key) { x2.clone() } else { x2.turned() };
        let (p1, p2) = (random_prices(&mut r, &x1), random_prices(&mut r, &x2));
        let p = [p1.clone(), p2.clone()].concat();
        for side in [SIDE_A, SIDE_B] {
            let (r1, r2, rr) = (x1.trace(&p1), o.trace(&p2), one.trace(&p));
            let (f1, f2, f) = (x1.floor(side, r1.last().unwrap()), o.floor(side, r2.last().unwrap()), one.floor(side, rr.last().unwrap()));
            assert!(f >= x1.counter_margin_of(side) + o.counter_margin_of(side), "case {i}: the floor below the summed counter margins");
            let (d1, d2) = (due_at(&x1, side, &p1), due_at(&o, side, &p2));
            if d1 >= f1 && d2 >= f2 {
                assert!(f <= f1 + f2, "case {i} side {side}: the floor {f} after, {f1} and {f2} before");
                assert!(one.take_max(side, &p) >= x1.take_max(side, &p1) + o.take_max(side, &p2), "case {i}");
                checked += 1;
            }
            assert_eq!(one.bond_of(side), two_bond(one.a_margin, one.b_margin, x1.counter_margin_of(side) + o.counter_margin_of(side), one.bond_bps));
        }
    }
    // The counter-case of L7: oracle fees 5 and 100 with floors of 10 each.
    let (d1, f1, d2, f2) = (5, 10, 100, 10);
    assert_eq!(((d1 - f1).max(0) + (d2 - f2), (d1 + d2) - (f1 + f2)), (90, 85), "below its floor in one: it takes less together");
    println!("gather_floor_bond: {checked} side-cases at or above their floors in both");
    assert!(checked >= 10_000);
}

/// The chain of the first `i` legs of `x` (what opens row `i + 1`).
fn prev_of(x: &Bilateral, i: usize) -> [u8; 32] {
    chain_of([0; 32], &x.legs[..i])
}

/// Six legs of one market: a right take, every one of its 2n + 1 points disputed and answered RIGHT at the engine (the
/// end by `KpfBiAnswerWithdraw`, each row by `KpfStmtAnswerRow`, each price by `KpfBiAnswerPrice` with the committee's note), the
/// other verdict refused; then the same take at a price beyond the tolerance of the note: its price points answered
/// WRONG.
#[test]
fn legs_points() {
    let w = world();
    let mut r = Rng(0x2b_9017);
    let parts: Vec<Bilateral> = (0..6).map(|k| if k % 2 == 0 { w.matched(&w.m1, &w.a, &w.b, r.range(1, 5), P10, 20 * KAS, 20 * KAS, false) } else { w.matched(&w.m1, &w.b, &w.a, r.range(1, 5), P10 * 11 / 10, 20 * KAS, 20 * KAS, false) }).collect();
    let x = merged(&parts);
    assert_eq!(x.legs_n(), 6);
    let pos = w.at(&x, 900);
    let c = P10 * 105 / 100;
    let p = vec![c; 6];
    let (st, tk) = x.take(SIDE_A, KAS, &p, T0, x.pot()).expect("a withdrawal on six legs");
    let s = w.stated(&pos, &st, &tk.said());
    let on = x.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0);
    let (cited, _) = w.cited_in(&w.m1, c, &w.lib, &w.scripts, 1);
    for at in 0..=12i64 {
        let q = w.pointed(&s, at, 910 + at as u32);
        let run = |v: Option<bool>| -> (OBuilt, bool) {
            if at == 0 {
                tb::bilateral_answer_withdraw(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerWithdraw"), xk(&w.c), w.payer(&w.c, &coin(&w.c, 930)), v).expect("an end")
            } else if at % 2 == 1 {
                let i = ((at + 1) / 2) as usize;
                tb::bilateral_answer_row(&w.lib, &q, &tk, at, &prev_of(&x, i - 1), &x.legs[i - 1], &w.script("KpfStmtAnswerRow"), xk(&w.c), w.payer(&w.c, &coin(&w.c, 931)), v).expect("a row")
            } else {
                tb::bilateral_answer_price(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerPrice"), (&w.script("KpfPriceCite"), &cited), xk(&w.c), w.payer(&w.c, &coin(&w.c, 932)), v).expect("a price")
            }
        };
        let (b, right) = run(None);
        assert!(right, "the point {at} of a right take");
        let sg = ok(&format!("the point {at} answered right"), &b, &w.keys);
        if at <= 2 {
            println!("a withdrawal on six legs, its point {at} answered: {} bytes, storage mass {}", sg.mass.size, sg.mass.storage);
        }
        refused_at(&format!("the point {at} answered wrong"), &run(Some(false)).0, &w.keys, 1);
    }
    // The same at a price 2 % above the committee's: every price point wrong.
    let far = vec![c * 102 / 100; 6];
    let (st, tk) = raw_take(&x, SIDE_A, KAS, &far, 0, T0, x.pot());
    let s = w.stated(&pos, &st, &tk.said());
    for at in [2i64, 8, 12] {
        let q = w.pointed(&s, at, 950 + at as u32);
        let (b, right) = tb::bilateral_answer_price(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerPrice"), (&w.script("KpfPriceCite"), &cited), xk(&w.c), w.payer(&w.c, &coin(&w.c, 960)), None).expect("a price");
        assert!(!right);
        ok(&format!("the price {at} answered wrong"), &b, &w.keys);
    }
}

/// 1,000 random positions of one to six legs (one market, or two with the mark), each kind: the model's statement is
/// taken by `KpfBiState` and its end answered right by its twin at the engine (the other verdict refused); with one
/// number off (an entry's value, the amount, or the last row's gain) the model finds a wrong point, which its script
/// answers wrong at the engine.
#[test]
fn legs_random() {
    let w = world();
    let mut r = Rng(0x2b_2a4d);
    let (mut made, mut ends, mut rows, mut by_n) = (0, 0, 0, [0usize; 7]);
    for i in 0..1_000u32 {
        let n = r.range(1, 6) as usize;
        let marked = r.one_in(2);
        let x = random_pos(&w, &mut r, n, marked);
        let p = random_prices(&mut r, &x);
        let held = x.pot() + r.pick(&[0, 0, 5 * KAS]);
        let kind = [KIND_POSITION_WITHDRAW, KIND_POSITION_LIQUIDATE, KIND_POSITION_CLOSE][(i % 3) as usize];
        let side = r.pick(&[SIDE_A, SIDE_B]);
        let made_one = match kind {
            KIND_POSITION_WITHDRAW => {
                let max = x.take_max(side, &p);
                let amount = if max > PAY_MIN { r.range(PAY_MIN, max) } else { max };
                x.take(side, amount, &p, T0, held).ok()
            }
            KIND_POSITION_LIQUIDATE => x.liq(side, &p, T0, held).ok().map(|(s, t, _)| (s, t)),
            _ => x.leave(side, &p, T0, held).ok().map(|(s, t, _)| (s, t)),
        };
        let Some((st, tk)) = made_one else { continue };
        made += 1;
        by_n[n] += 1;
        let pos = w.live(&x, held, 6_000, 20_000 + i);
        assert!(states(&w, &pos, &st, &tk.said()), "case {i}: KpfBiState refuses the model's statement");
        let on = x.bound(kind, side, T0);
        assert_eq!(on.wrong_point(kind, &tk, &st.stater_key, &st.outs, held, &p), None, "case {i}");
        if i % 2 == 0 {
            end_is(&w, &format!("case {i}"), &x, &st, &tk, true);
        }
        // One number off.
        let (st2, tk2) = match r.range(0, 2) {
            0 => {
                let mut v: Vec<Out> = st.outs.list().to_vec();
                let k = r.range(0, v.len() as i64 - 1) as usize;
                v[k].value += 1;
                (Statement { outs: Outs::of(&v).expect("outs"), ..st }, tk.clone())
            }
            1 => {
                let tk2 = PosWithdraw { amount: tk.amount + 1, ..tk.clone() };
                (Statement { arg: tk2.arg(), ..st }, tk2)
            }
            _ => {
                let mut tk2 = tk.clone();
                let k = r.range(0, tk2.rows.len() as i64 - 1) as usize;
                tk2.rows[k].gain += 1;
                (Statement { arg: tk2.arg(), ..st }, tk2)
            }
        };
        let pt = on.wrong_point(kind, &tk2, &st2.stater_key, &st2.outs, held, &p).expect("one number off is wrong somewhere");
        if pt == 0 {
            if i % 2 == 1 {
                end_is(&w, &format!("case {i}, one off"), &x, &st2, &tk2, false);
            }
            ends += 1;
        } else {
            assert_eq!(pt % 2, 1, "case {i}: a row");
            let k = ((pt + 1) / 2) as usize;
            let q = pointed_raw(&w, &st2, pt, 40_000 + i);
            let row = |v: Option<bool>| tb::bilateral_answer_row(&w.lib, &q, &tk2, pt, &prev_of(&x, k - 1), &x.legs[k - 1], &w.script("KpfStmtAnswerRow"), xk(&w.c), w.payer(&w.c, &coin(&w.c, 54)), v).expect("a row");
            assert!(!row(None).1);
            assert!(accepted(&row(None).0, &w.keys), "case {i}: the row answered wrong");
            assert!(!accepted(&row(Some(true)).0, &w.keys), "case {i}: the row answered right");
            rows += 1;
        }
    }
    println!("legs_random: {made} statements made and right ({:?} of 1 to 6 legs); one number off: {ends} found wrong at the end, {rows} at a row", &by_n[1..]);
    assert!(made >= 500 && ends >= 200 && rows >= 50 && by_n[1..].iter().all(|k| *k >= 40), "{made} {ends} {rows} {by_n:?}");
}

/// A position of three legs added to (`KpfBiDeposit`), handed on (`KpfBiHandOver`) and closed by both (`KpfBiCloseBoth`): nothing
/// else of it changes; the hand-over of a side never stated on writes an even time (anyone merges it after), of a
/// side that stated an odd one (the parity kept: the review's L1).
#[test]
fn legs_pass_add_both() {
    let w = world();
    let x = three(&w);
    let pos = w.at(&x, 1_100);
    let (ab, added) = tb::bilateral_deposit(&w.lib, &pos, &w.script("KpfBiDeposit"), SIDE_B, KAS, w.payer(&w.f, &[fund_at(xk(&w.f), 1_101, 6_200)])).expect("added");
    ok("added to three legs", &ab, &w.keys);
    assert_eq!(Bilateral { b_margin: x.b_margin, cooldown: x.cooldown, ..added.clone() }, x);
    let (pb, passed) = tb::bilateral_hand_over(&w.lib, &pos, &w.script("KpfBiHandOver"), SIDE_A, xk(&w.n), 0, w.payer(&w.n, &coin(&w.n, 1_102))).expect("handed on");
    ok("three legs handed on", &pb, &w.keys);
    assert_eq!((passed.a_key, passed.a_cooldown % 2, passed.legs.clone(), passed.count), (xk(&w.n), 0, x.legs.clone(), x.count));
    let held = pos.value as i64;
    let bb = tb::bilateral_close_both(&w.lib, &pos, &w.script("KpfBiCloseBoth"), held / 2, held - held / 2, w.payer(&w.f, &coin(&w.f, 1_103))).expect("closed");
    ok("three legs closed by both", &bb, &w.keys);
    // The parity a hand-over keeps: of A's time odd (a stater's), odd.
    for (t, landed, want) in [(7_001i64, 6_000u64, 7_001i64), (6_001, 6_000, 6_101), (6_000, 6_000, 6_100), (0, 6_051, 6_152)] {
        let y = Bilateral { a_cooldown: t, ..x.clone() };
        let ly = w.live(&y, y.pot(), landed, 1_104);
        let (b, next) = tb::bilateral_hand_over(&w.lib, &ly, &w.script("KpfBiHandOver"), SIDE_A, xk(&w.n), 0, w.payer(&w.n, &[fund_at(xk(&w.n), 1_105, t.max(6_000) as u64)])).expect("handed on");
        ok("a hand-over", &b, &w.keys);
        assert_eq!(next.a_cooldown, want, "A's time {t}, landed {landed}");
        assert_eq!(next.a_cooldown % 2, t % 2, "the parity kept");
        let bad = Bilateral { a_cooldown: want + 1, ..next.clone() };
        refused_at("the parity not kept", &set_spk(&w, &b, 0, &bad.hash()), &w.keys, 1);
    }
}

/// The readers of a side's time once a stater writes it odd: `KpfBiState` (the next statement, of the grid and no
/// earlier than the time: the rule's time is on the grid at a period of 600 and a max delay of 100, so the next waits
/// a grid more, 99 DAA after the odd time; the bound is a DAA later than the rule's, never earlier), `KpfBiHandOver` (the
/// side handed on from its time: a DAA later), `KpfBiMerge` and `KpfBiNet` (an odd time merged and netted by both,
/// or by the other side's key alone: review T32-2; never by the stater's alone). Each at its edge at the engine.
#[test]
fn legs_parity_readers() {
    let w = world();
    let x = w.ab(10, P10, false);
    let pos = w.at(&x, 1_200);
    let p = [P10 * 11 / 10];
    let (st, tk) = x.take(SIDE_A, KAS, &p, T0, x.pot()).expect("a withdrawal");
    let s = w.stated(&pos, &st, &tk.said());
    let sg = ok("applied", &tb::bilateral_apply(&w.lib, &s, &w.script("KpfStmtApply"), w.payer(&w.f, &coin(&w.f, 1_201))).expect("applied"), &w.keys);
    let after = x.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0).took(SIDE_A, KAS, &tk.rows).expect("taken");
    let rule = T0 + 2 * (LATE + 2 * 600);
    assert_eq!(after.a_cooldown, rule + 1, "the rule's time and one DAA: odd");
    assert_eq!(rule % 100, 0, "the rule's time is on the grid here: the next statement waits a grid more");
    let next = nth(&sg, 0, after.clone(), 7_000);
    let held = next.value as i64;
    for (t0, taken) in [(rule, false), (rule + 100, true)] {
        let (st2, tk2) = raw_take(&after, SIDE_A, KAS, &p, 0, t0, held);
        assert_eq!(states(&w, &next, &st2, &tk2.said()), taken, "A's next take of {t0}");
        assert_eq!(after.take(SIDE_A, KAS, &p, t0, held).is_ok(), taken);
    }
    // A hand-over of A from its time: a DAA later than the rule's.
    for (coin_at, taken) in [(rule as u64, false), (rule as u64 + 1, true)] {
        let b = tb::bilateral_hand_over(&w.lib, &next, &w.script("KpfBiHandOver"), SIDE_A, xk(&w.n), 0, w.payer(&w.n, &[fund_at(xk(&w.n), 1_202, rule as u64 + 1)])).expect("built").0;
        assert_eq!(accepted(&with_daa(&b, 2, coin_at), &w.keys), taken, "a hand-over with a coin of {coin_at}");
    }
    // Merged and netted by both alone.
    let y = w.ab(4, P10, false);
    let ly = w.at(&y, 1_203);
    assert!(Bilateral::merge(&shown(&next), &shown(&ly), rule + 1, false).is_err(), "by nobody: A stated");
    let (b, one) = w.merge(&next, &ly, true, 1_204, rule as u64 + 1).expect("by both");
    ok("merged by both", &b, &w.keys);
    assert_eq!(one.a_cooldown, rule + 1 + 2, "the stater's time kept odd, and 2 more: A signs (docs/DESIGN-LAYOUT-W3.md, \"As built, build BIRTH\")");
    let lone = w.live(&one, one.pot(), 7_100, 1_205);
    assert!(one.net(lone.value as i64, 0, 1, one.net_entry(0, 1).unwrap(), 7_100, 7_500, false).is_err(), "by nobody");
    let (b, _) = w.net(&lone, 0, 1, one.net_entry(0, 1).unwrap(), true, 1_206, 7_500).expect("by both");
    ok("netted by both", &b, &w.keys);
    // By B's key alone (A stated): taken; by A's alone: refused, by the model and the script.
    let (b, _) = w.merge(&next, &ly, By::B, 1_207, rule as u64 + 1).expect("by B alone");
    ok("merged by B alone", &b, &w.keys);
    assert!(Bilateral::merge(&shown(&next), &shown(&ly), rule + 1, By::A).is_err(), "by A alone: A stated");
    refused_at("merged by A alone", &merge_as(&w, &next, &ly, &one, next.value + ly.value, 3, By::A, 1_208, rule as u64 + 1), &w.keys, 2);
    let (b, _) = w.net(&lone, 0, 1, one.net_entry(0, 1).unwrap(), By::B, 1_209, 7_500).expect("by B alone");
    ok("netted by B alone", &b, &w.keys);
    let o = one.net(lone.value as i64, 0, 1, one.net_entry(0, 1).unwrap(), 7_100, 7_500, true).expect("as both would write it");
    assert!(one.net(lone.value as i64, 0, 1, one.net_entry(0, 1).unwrap(), 7_100, 7_500, By::A).is_err(), "by A alone");
    refused_at("netted by A alone", &net_as(&w, &lone, 0, 1, one.net_entry(0, 1).unwrap(), &o, 2, By::A, 1_210, 7_500), &w.keys, 1);
}

/// The review's L1 as a story: A buys 10 from B, takes a gain at 11 (a statement, applied: A's time odd), and later sells 6
/// to B: the two positions are never merged by nobody's signature nor by A's alone, are merged by B's alone (review
/// T32-2), and are merged and then netted by both, to one leg of 4 at A's entry, the merge's birth carried.
#[test]
fn legs_story_take_then_sell() {
    let w = world();
    let x1 = w.ab(10, P10, false);
    let pos = w.at(&x1, 1_300);
    let p = [P10 * 11 / 10];
    let (st, tk) = x1.take(SIDE_A, 5 * KAS, &p, T0, x1.pot()).expect("A takes a gain");
    let s = w.stated(&pos, &st, &tk.said());
    let sg = ok("applied", &tb::bilateral_apply(&w.lib, &s, &w.script("KpfStmtApply"), w.payer(&w.f, &coin(&w.f, 1_301))).expect("applied"), &w.keys);
    let after = x1.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0).took(SIDE_A, 5 * KAS, &tk.rows).expect("taken");
    let l1 = nth(&sg, 0, after.clone(), 7_000);
    let sell = w.matched(&w.m1, &w.b, &w.a, 6, P10 * 11 / 10, 20 * KAS, 20 * KAS, false);
    let l2 = w.live(&sell, sell.pot(), 7_000, 1_302);
    let late = (after.a_cooldown + 1) as u64;
    assert!(Bilateral::merge(&shown(&l1), &shown(&l2), late as i64, false).is_err());
    let none = merge_as(&w, &l1, &l2, &would_merge(&l1, &l2), l1.value + l2.value, 3, false, 1_303, late);
    refused_at("merged by nobody: A stated once", &none, &w.keys, 2);
    assert!(Bilateral::merge(&shown(&l1), &shown(&l2), late as i64, By::A).is_err(), "by A alone: A stated");
    let (bb, _) = w.merge(&l1, &l2, By::B, 1_306, late).expect("by B alone");
    ok("merged by B alone", &bb, &w.keys);
    let (b, one) = w.merge(&l1, &l2, true, 1_304, late).expect("by both");
    let gs = ok("merged by both", &b, &w.keys);
    let lone = nth(&gs, 0, one.clone(), late + 10);
    let (nb, net) = w.net(&lone, 0, 1, 0, true, 1_305, late + 300).expect("netted by both");
    ok("netted by both", &nb, &w.keys);
    let BilateralNet::Goes(fin) = net else { panic!("goes on") };
    assert_eq!((fin.legs.len(), fin.legs[0].size, fin.legs[0].entry, fin.legs[0].dir), (1, 4 * SC, P10 * 11 / 10, LONG), "one leg of 4 at the entry the withdrawal struck");
    assert_eq!(fin.birth, merged_births(&after, &sell), "one leg: the merge's births (A's from the position A stated on, its time the later), carried by the net");
    assert_eq!(fin.birth[0], after.birth[0], "A's birth from the position A stated on");
    println!("L1: after a withdrawal, A's two positions merged and netted by both signatures: A {} KAS, B {} KAS, one leg of 4", kas(fin.a_margin), kas(fin.b_margin));
}

/// Section 4: an undisputed false withdrawal on a position writes its stater's time, so nobody's signature merges it after
/// (R2 closed by the script); a position merged first and then lied of nobody disputing takes all the two held
/// under the key together (the limit, asserted as such).
#[test]
fn merge_lie() {
    let w = world();
    let x1 = w.ab(10, P10, false);
    let x2 = w.ab(5, P10, false);
    let (l1, l2) = (w.at(&x1, 1_400), w.at(&x2, 1_401));
    // A false withdrawal on X1 by B, of all of A's margin at a false price; nobody disputes; applied.
    let p = [P10 * 8 / 10];
    let max = x1.take_max(SIDE_B, &p);
    let (st, tk) = raw_take(&x1, SIDE_B, max, &p, 0, T0, x1.pot());
    let s = w.stated(&l1, &st, &tk.said());
    let sg = ok("the lie applied", &tb::bilateral_apply(&w.lib, &s, &w.script("KpfStmtApply"), w.payer(&w.f, &coin(&w.f, 1_402))).expect("applied"), &w.keys);
    let after = x1.bound(KIND_POSITION_WITHDRAW, SIDE_B, T0).took(SIDE_B, max, &tk.rows).expect("taken");
    let la = nth(&sg, 0, after.clone(), 7_000);
    assert_eq!(after.b_cooldown % 2, 1);
    let t = (after.b_cooldown + 1) as u64;
    refused_at("the lied position merged by nobody", &merge_as(&w, &la, &l2, &would_merge(&la, &l2), la.value + l2.value, 3, false, 1_403, t), &w.keys, 2);
    // Merged first, then the lie: it takes both former margins of A.
    let (b, one) = w.merge(&l1, &l2, false, 1_404, 6_300).expect("gathered");
    let gs = ok("gathered", &b, &w.keys);
    let g = nth(&gs, 0, one.clone(), 6_400);
    // (At 7.334 KAS A's 15 units have lost 39.99 KAS of its 40: a withdrawal that writes a margin below nothing is refused
    // when stated, so this is the most a lie takes of A.)
    let pp = [P10 * 7_334 / 10_000, P10 * 7_334 / 10_000];
    let max = one.take_max(SIDE_B, &pp);
    let (st, tk) = raw_take(&one, SIDE_B, max, &pp, 0, T0, one.pot());
    let s = w.stated(&g, &st, &tk.said());
    let sg = ok("the lie on the merged position applied", &tb::bilateral_apply(&w.lib, &s, &w.script("KpfStmtApply"), w.payer(&w.f, &coin(&w.f, 1_405))).expect("applied"), &w.keys);
    let after2 = one.bound(KIND_POSITION_WITHDRAW, SIDE_B, T0).took(SIDE_B, max, &tk.rows).expect("taken");
    let to_b: u64 = sg.tx.outputs.iter().filter(|o| o.script_public_key == kpf_protocol::tx::p2pk_spk(&x1.b_key)).map(|o| o.value).sum();
    assert_eq!(to_b as i64, max + st.bond, "the amount and the bond to B");
    assert!(after2.a_margin < KAS / 10, "the limit: A's margins of both former positions taken ({} KAS left of {} KAS)", kas(after2.a_margin), kas(x1.a_margin + x2.a_margin));
    println!("section 4's limit: an undisputed lie on the merged position took {} KAS out; A's margins were {} and {} KAS, {} KAS left", kas(max), kas(x1.a_margin), kas(x2.a_margin), kas(after2.a_margin));
}

/// The review's L1: a hand-over's time is told from a stater's. A side handed on (an even time) is merged by
/// nobody's signature with a position of the same two keys; the hand-over of a side that stated (odd) is not.
#[test]
fn merge_after_pass() {
    let w = world();
    let x1 = w.ab(10, P10, false);
    let l1 = w.at(&x1, 1_500);
    let (b, passed) = tb::bilateral_hand_over(&w.lib, &l1, &w.script("KpfBiHandOver"), SIDE_B, xk(&w.n), 0, w.payer(&w.n, &coin(&w.n, 1_501))).expect("B to N");
    let sg = ok("B to N", &b, &w.keys);
    assert_eq!(passed.b_cooldown, 6_100, "a hand-over's time: even");
    let lp = nth(&sg, 0, passed.clone(), 6_100);
    let y = w.matched(&w.m1, &w.a, &w.n, 4, P10, 20 * KAS, 20 * KAS, false);
    let ly = w.at(&y, 1_502);
    let (gb, one) = w.merge(&lp, &ly, false, 1_503, 6_300).expect("by nobody");
    ok("a handed-on position merged by nobody", &gb, &w.keys);
    assert_eq!((one.a_key, one.b_key, one.b_cooldown), (x1.a_key, xk(&w.n), 6_100));
}

// ============================================================================ the mark at the order and the match

fn order(t: &BilateralTerms, owner: [u8; 32], way: i64, units: i64, limit: i64, margin: i64) -> BilateralOrder {
    BilateralOrder { tpl: t.hash(), owner, direction: way, left: units * t.scale, price: limit, margin, tip: KAS / 10, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] }
}

/// 3.1 with the review's L8: an order's ways 1, 2, 11 and 12 placed; 0, 3, 4, 5, 10 and 13 refused by `KpfOrderPlace` (its
/// output written with that way); orders of ways 11 and 12 taken off by their owners and ended after their ends by
/// `KpfOrderCancel`, which hashes the way it is shown.
#[test]
fn legs_order_way() {
    let w = world();
    let t = w.tpl(&w.m1);
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(1_600), daa: 6_000 };
    for (k, way) in [LONG, SHORT, WAY_LONG_MARKED, WAY_SHORT_MARKED].into_iter().enumerate() {
        let o = order(&t, xk(&w.a), way, 10, P10, 20 * KAS);
        let b = tb::bilateral_place(&w.lib, &anchor, &w.script("KpfOrderPlace"), &o, w.payer(&w.a, &coin(&w.a, 1_601 + k as u32))).expect("placed");
        let sg = ok(&format!("an order of way {way}"), &b, &w.keys);
        if k == 2 {
            let (failed, d) = deepest(&sg, 1);
            println!("a marked placement: {} bytes, storage mass {}; stack {d} ({failed})", sg.mass.size, sg.mass.storage);
        }
        if way > 10 {
            let lo = OLive { s: o, value: o.value() as u64, id: Some(w.oid), op: op(1_610 + k as u32), daa: 6_000 };
            ok("a marked order taken off", &tb::bilateral_cancel(&w.lib, &lo, &w.script("KpfOrderCancel"), w.payer(&w.a, &coin(&w.a, 1_620 + k as u32))).expect("off"), &w.keys);
            let ended = BilateralOrder { expiry: 6_500, ..o };
            let le = OLive { s: ended, value: ended.value() as u64, id: Some(w.oid), op: op(1_630 + k as u32), daa: 6_000 };
            let (eb, _, _) = tb::bilateral_refund(&w.lib, &le, &w.script("KpfOrderCancel"), w.payer(&w.c, &[fund_at(xk(&w.c), 1_640 + k as u32, 6_500)])).expect("ended");
            ok("a marked order ended", &eb, &w.keys);
        }
        if way == WAY_LONG_MARKED {
            for bad in [0i64, 3, 4, 5, 10, 13] {
                let ob = BilateralOrder { direction: bad, ..o };
                // (`KpfOrderPlace.place`: the direction at 6, after the order's reserve, one book a market.)
                let c = with_arg(&set_spk(&w, &b, 0, &ob.hash()), 1, 6, iv(bad));
                refused_at(&format!("an order of way {bad}"), &c, &w.keys, 1);
                assert!(ob.check().is_err());
            }
        }
    }
}

/// `KpfOrderMatch` with the marks: the four pairs of an order's mark; the position marked only where both are (its count
/// 1 or 1,001), each rest keeping its own way to the byte; an order shown with its mark turned (one book a market: the
/// marks are read from the orders' numbers, no `g`) refused; a dispute period of 599 refused and 600 taken; 10
/// arguments.
#[test]
fn legs_match_mark() {
    let w = world();
    let t = w.tpl(&w.m1);
    for (k, (lm, sm)) in [(false, false), (true, false), (false, true), (true, true)].into_iter().enumerate() {
        let lo = order(&t, xk(&w.a), BilateralOrder::way_of(LONG, lm), 10, P10, 20 * KAS);
        let so = order(&t, xk(&w.b), BilateralOrder::way_of(SHORT, sm), 10, P10, 20 * KAS);
        let l = OLive { s: lo, value: lo.value() as u64, id: Some(w.oid), op: op(1_700 + 2 * k as u32), daa: 6_000 };
        let s = OLive { s: so, value: so.value() as u64, id: Some(w.oid), op: op(1_701 + 2 * k as u32), daa: 6_000 };
        let (b, m) = tb::bilateral_match(&w.lib, &t, &l, &s, &w.script("KpfOrderMatch"), 4 * SC, P10, w.payer(&w.f, &coin(&w.f, 1_710 + k as u32))).expect("matched");
        let sg = ok("a match", &b, &w.keys);
        let (failed, d) = deepest(&sg, 2);
        assert!(!failed && d < 244);
        if k == 3 {
            println!("a match of two marked orders: {} bytes, storage mass {}; stack {d} of 244", sg.mass.size, sg.mass.storage);
        }
        assert_eq!(m.position.count, if lm && sm { 1 + MARK } else { 1 }, "marked only where both are");
        let (BilateralRest::Order(lr, _), BilateralRest::Order(sr, _)) = (m.long, m.short) else { panic!("rests") };
        assert_eq!((lr.direction, sr.direction), (lo.direction, so.direction), "each rest keeps its way");
        let turned = |o: &BilateralOrder| BilateralOrder { direction: if o.marked() { o.direction - 10 } else { o.direction + 10 }, ..*o }.numbers();
        refused_at(&format!("the long's mark turned, the marks {lm} {sm}"), &with_arg(&b, 2, 5, bv(&turned(&lo))), &w.keys, 2);
        refused_at(&format!("the short's mark turned, the marks {lm} {sm}"), &with_arg(&b, 2, 7, bv(&turned(&so))), &w.keys, 2);
    }
    // The dispute period.
    for (period, taken) in [(599, false), (600, true)] {
        let t2 = BilateralTerms { dispute_period: period, ..t };
        let lo = order(&t2, xk(&w.a), LONG, 10, P10, 20 * KAS);
        let so = order(&t2, xk(&w.b), SHORT, 10, P10, 20 * KAS);
        let l = OLive { s: lo, value: lo.value() as u64, id: Some(w.oid), op: op(1_720), daa: 6_000 };
        let s = OLive { s: so, value: so.value() as u64, id: Some(w.oid), op: op(1_721), daa: 6_000 };
        // (At the orders' landings: what rests of each carries it, review IR20-1.)
        let model = bilateral_match_at(&t2, &lo, l.value as i64, &so, s.value as i64, 4 * SC, P10, [6_000, 6_000]);
        assert_eq!(model.is_ok(), taken, "the model, a period of {period}");
        let m = model.unwrap_or_else(|_| {
            let t6 = BilateralTerms { dispute_period: 600, ..t2 };
            let lo6 = BilateralOrder { tpl: t6.hash(), ..lo };
            let so6 = BilateralOrder { tpl: t6.hash(), ..so };
            let mut m = bilateral_match_at(&t6, &lo6, l.value as i64, &so6, s.value as i64, 4 * SC, P10, [6_000, 6_000]).expect("at 600");
            m.position.dispute_period = period;
            if let BilateralRest::Order(o, _) = &mut m.long {
                o.tpl = t2.hash();
            }
            if let BilateralRest::Order(o, _) = &mut m.short {
                o.tpl = t2.hash();
            }
            m
        });
        // (Both side times the later landing of the two orders, made even, as the match writes them: docs/DESIGN-EXIT-ONE.md, 2.2 (E);
        // each side's birth of its order's seed and landing: docs/DESIGN-LAYOUT-W3.md, "As built, build BIRTH".)
        let m = BilateralMatched { position: m.position.stamped(match_stamp(l.daa, s.daa)), ..m }.born([l.s.seed, s.s.seed], [l.daa as i64, s.daa as i64]);
        let b = tb::bilateral_match_as(&w.lib, &t2.bytes(), &l, &s, &w.script("KpfOrderMatch"), 4 * SC, P10, &m, w.payer(&w.f, &coin(&w.f, 1_722))).expect("built");
        assert_eq!(accepted(&b, &w.keys), taken, "a period of {period}");
    }
    let base = kpf_protocol::bilateral_artifacts::base("KpfOrderMatch").expect("pinned");
    assert_eq!(base.contracts.values().next().expect("one").entries["match"].params.len(), 10, "10 arguments (25 before one book a market)");
}

// ============================================================================ the library of 89, and one attestation in two libraries

/// The library of the step (the review's L4): the default build's 75 and the fourteen, with the three twins of a holding fee
/// 92 (89 before them: docs/DESIGN-SWITCHES.md, B.9; 87 before the offered side's two), and with the merge's and the net's twins
/// and the thirty of a reserve on either side 124 (the two of a mark among them; 59 since 8 December 2026, nothing of the 171
/// family), pass `bilateral_lib_check`; a genesis of one copy each at 11 KAS is a transaction a block takes and at 5 KAS is
/// not (its storage mass; at 10 KAS before); `KpfLibCopy` copies the two scripts of several legs;
/// every entry's count of arguments and every size pinned.
#[test]
fn two3_library() {
    let w = world();
    // (56 since build LEGS: docs/DESIGN-LAYOUT-W3.md, "As built, build LEGS"; 57 with the sort's out, S1, on the review line; 61 with token collateral, T1; 64 with T2.)
    assert_eq!(bilateral_lib_names().len(), 91, "the hold last (docs/DESIGN-STAKE-CAP.md, \"As built\"), the four of the silence before it (docs/DESIGN-SILENCE.md, \"As built\"); before them: 67, the seven of options (O1), the four of O2, the four of O3a, the three of O3b and the sort's out (S1, of the review line joined)");
    assert_eq!(&BILATERAL[10..12], ["KpfBiMerge", "KpfBiNet"]);
    assert_eq!(bilateral_lib_check(&w.genesis).expect("the library of 94"), w.lib);
    let funds = vec![KeyUtxo { amount: 3_000 * KAS as u64, ..fund_at(xk(&w.f), 1_800, 6_000) }];
    let (g8, _) = bilateral_lib_genesis(1, 11 * KAS as u64, None, w.payer(&w.f, &funds)).expect("a library at 11 KAS a copy");
    let s8 = ok("a library at 11 KAS a copy", &g8, &w.keys);
    println!("a library of 59 at 11 KAS a copy: {} bytes, storage mass {} of 500,000", s8.mass.size, s8.mass.storage);
    assert!(s8.mass.storage <= 500_000);
    let r7 = bilateral_lib_genesis(1, 5 * KAS as u64, None, w.payer(&w.f, &funds));
    let at7 = r7.map(|(g, _)| run(&g, &w.keys).map(|s| s.mass.storage));
    println!("at 5 KAS a copy: {:?}", at7.as_ref().map(|r| r.as_ref().map_err(|e| format!("{e:?}").chars().take(120).collect::<String>())).map_err(|e| e.to_string().chars().take(120).collect::<String>()));
    assert!(!matches!(at7, Ok(Ok(m)) if m <= 500_000), "at 5 KAS a copy the genesis of 59 is more storage mass than a block takes");
    let sizes: Vec<usize> = BILATERAL.iter().map(|n| code_of(n).expect("pinned").len()).collect();
    assert_eq!(&sizes[..14], &[795, 2_485, 1_213, 452, 329, 2_743, 2_666, 2_979, 1_418, 561, 1_832, 2_376, 6_520, 925], "the compiled sizes of the fourteen (build BIRTH, docs/DESIGN-LAYOUT-W3.md: KpfOrderPlace 1,018, KpfOrderMatch 3,022, KpfOrderCancel 1,647, KpfBiMerge 2,559, KpfBiNet 3,418; KpfBiAnswerPrice 1,686 with the one-sided price check, E5; the exit's rebuild, docs/DESIGN-EXIT-ONE.md: KpfOrderMatch 3,089, KpfBiAnswerPrice 1,703, KpfOfferPlaceBilateral 8,241; with the corrections of review IR14 KpfBiAnswerClose 3,505; with parts on the 183 form, docs/DESIGN-PORTS-LIVE.md, KpfBiState 3,147 and KpfBiAnswerWithdraw 2,820; with the corrections of review IR16 KpfBiAnswerWithdraw 2,894; one book a market, docs/DESIGN-ONE-BOOK.md: KpfOrderPlace 985, KpfOrderMatch 2,864, KpfOrderCancel 1,513; with the corrections of review IR19 KpfBiState 3,418 and KpfBiAnswerWithdraw 3,094; the corrections of review IR20: KpfOrderPlace 1,000, KpfOrderMatch 3,029, KpfOrderCancel 1,603); the statement layout, build L, docs/DESIGN-LAYOUT-W3.md: KpfBiState 3,418 to 3,698, KpfBiAnswerWithdraw 3,094 to 2,861; build STEP: KpfBiState 3,698 to 3,858, KpfBiAnswerWithdraw 2,861 to 3,858, KpfBiAnswerClose 3,505 to 3,901; build BAND, docs/DESIGN-PRICE-BAND.md: KpfBiAnswerPrice 1,703 to 1,764; build STEP-LEGS: KpfBiAnswerClose 3,901 to 4,077, every leg shown; build OUT, docs/DESIGN-LEG-OUT.md: KpfBiState 3,858 to 4,049, KpfBiAnswerWithdraw 3,858 to 3,948, a leg out; the corrections of review IR23: KpfBiState 4,049 to 4,052, KpfBiAnswerWithdraw 3,948 to 3,964; the corrections of review IR24: KpfBiState 4,052 to 4,068, the scale said and the cut held; the corrections of review IR26: KpfBiState 4,068 to 4,081, what is said held to six rows)");
    // (KpfBiState.state takes the exit note's `xn` and KpfBiAnswerClose.answer the outputs shown, `ob`: the exit's rebuild.)
    let args = [("KpfOrderPlace", "place", 18), ("KpfOrderMatch", "match", 10), ("KpfBiState", "state", 13), ("KpfBiAnswerWithdraw", "answer", 20), ("KpfBiAnswerClose", "answer", 23), ("KpfBiHandOver", "handOver", 10), ("KpfBiMerge", "merge", 12), ("KpfBiNet", "net", 12)];
    for (n, entry, count) in args {
        let c = kpf_protocol::bilateral_artifacts::base(n).expect("pinned");
        let c = c.contracts.values().next().expect("one contract");
        assert_eq!(c.entries[entry].params.len(), count, "{n}.{entry}");
        assert_eq!(c.entries.len(), 2, "{n}: two entries");
        assert_eq!(kpf_protocol::bilateral_artifacts::manifest().contracts[n].script_len, code_of(n).expect("pinned").len());
        assert_eq!(&code_of(n).expect("pinned")[..10], &[0x6b, 0x08, 1, 0, 0, 0, 0, 0, 0, 0], "{n} begins as KpfLibCopy asks");
    }
    let mut copy = w.script("KpfLibCopy");
    for (i, n) in ["KpfBiMerge", "KpfBiNet"].iter().enumerate() {
        let b = bilateral_lib_copy(&w.lib, &copy, &w.script(n), 2, w.payer(&w.f, &coin(&w.f, 1_810 + i as u32))).expect("copies");
        let sg = ok(&format!("copies of {n}"), &b, &w.keys);
        let made = bilateral_lib_scripts(&sg.tx, 6_200);
        assert_eq!(made.iter().filter(|s| s.s == *n).count(), 3, "{n}: the copy and two more");
        copy = made.into_iter().find(|s| s.s == "KpfLibCopy").expect("the copy of KpfLibCopy");
    }
}

/// The review's L4, at the engine: the members sign (committee, market, time, price) with no library, so the same
/// signatures (one attestation) write a note into a second library by a second transaction, and that note, cited,
/// answers a price point of a statement on a position under the second library.
#[test]
fn one_attestation_two_libraries() {
    let w = world();
    let funds = vec![fund_at(xk(&w.f), 1_900, 6_000)];
    // (A library of the twenty-eight of a reserve on either side too: 1,375 KAS at 11 KAS a copy.)
    let funds: Vec<kpf_protocol::tx::KeyUtxo> = funds.iter().map(|u| kpf_protocol::tx::KeyUtxo { amount: 2_000 * 100_000_000, ..u.clone() }).collect();
    let (g2, lib2) = bilateral_lib_genesis(1, 11 * KAS as u64, None, w.payer(&w.f, &funds)).expect("a second library");
    let gs2 = ok("the second library", &g2, &w.keys);
    assert_ne!(lib2, w.lib);
    let scripts2 = bilateral_lib_scripts(&gs2.tx, 6_000);
    let s2 = |name: &str| scripts2.iter().find(|s| s.s == name).cloned().expect("a script");
    let c = P10 * 11 / 10;
    let market = w.m1.id();
    let signed: Vec<SignedPrice> = w.members.iter().map(|k| sign_price(k, &w.cid.as_bytes(), &market, T0, c)).collect();
    let att = Attestation::collect(&w.table.s, &w.cid.as_bytes(), &market, T0, &signed).expect("a quorum");
    let mut notes = vec![];
    for (k, (lib, scripts)) in [(w.lib, w.scripts.clone()), (lib2, scripts2.clone())].into_iter().enumerate() {
        let note_script = scripts.iter().find(|s| s.s == "KpfPriceWrite").cloned().expect("KpfPriceWrite");
        let (b, note) = thb::price_write(&lib, &note_script, (&w.table, &att), xk(&w.f), w.payer(&w.f, &[fund_at(xk(&w.f), 1_901 + k as u32, 6_000)])).expect("a note");
        let sg = ok(&format!("the note in library {k}"), &b, &w.keys);
        println!("the note written into library {k} by one attestation: {} bytes", sg.mass.size);
        notes.push((sg, note));
    }
    // The second library's note cited in a price answer on a position under it.
    let (sg, note) = notes.pop().expect("the second note");
    let h = |k: u64| Hash::from_bytes(blake2b(&[&sg.tx.id().as_bytes()[..], &k.to_le_bytes()].concat()));
    let lane: Vec<(Hash, u16, u32)> = (0..5).map(|k| (if k == 3 { sg.tx.id() } else { h(k) }, 1u16, k as u32 + 1)).collect();
    let (_, activity_path) = kpf_protocol::cite::merkle(&kpf_protocol::cite::activity_leaves(&lane), 3);
    let wit = kpf_protocol::cite::Witness { block: h(100), merge_idx: 4, activity_path, lane_key: kpf_protocol::cite::native_lane_key(), parent_ref: h(101), context: kpf_protocol::cite::context(1_700_000_000_000, 6_600, 6_500), blue_score: 6_500, lanes_path: vec![(h(102), false), (h(103), true)], inactivity_shortcut: h(104), payload_and_ctx: h(105), parent_commitment: h(106) };
    w.chain.borrow_mut().push((wit.block, wit.commitment(&sg.tx.id(), 1)));
    kpf_protocol::verify::set_chain_view(w.chain.borrow().clone());
    let cited = Cited::of(&sg.tx, &lib2, note, wit).expect("a citation in the second library");
    let x = w.ab(10, P10, false);
    let pos = OLive { s: x.clone(), value: x.pot() as u64, id: Some(w.oid), op: op(1_910), daa: 6_000 };
    let (st, tk) = x.take(SIDE_A, KAS, &[c], T0, x.pot()).expect("a withdrawal");
    let sb = tb::bilateral_state(&lib2, &pos, &s2("KpfBiState"), &st, &tk.said(), w.payer(&w.a, &coin(&w.a, 1_911))).expect("stated");
    let ss = ok("stated in the second library", &sb, &w.keys);
    let s = nth(&ss, 0, st, LANDED);
    let (pb, q) = tb::bilateral_point(&lib2, &s, &s2("KpfStmtDisputePoint"), xk(&w.w), 2, w.payer(&w.w, &coin(&w.w, 1_912))).expect("disputed");
    let ps = ok("disputed in the second library", &pb, &w.keys);
    let q = nth(&ps, 0, q, DISPUTED);
    let on = x.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0);
    let (ab, right) = tb::bilateral_answer_price(&lib2, &q, &on, &tk, &s2("KpfBiAnswerPrice"), (&s2("KpfPriceCite"), &cited), xk(&w.c), w.payer(&w.c, &coin(&w.c, 1_913)), None).expect("a price answered");
    assert!(right);
    ok("the price answered right by the second library's note of the same attestation", &ab, &w.keys);
}

// ============================================================================ the forms apart, the stack and the sizes

/// T28-1 for the two new scripts: each, shown an order, an anchor, a statement or a disputed point at a position's
/// place (its state, as its slot carries it), refuses at its own input; the moving parts are 183 bytes by type (the
/// rest of the 89 in `two_forms_apart` of `two_step1`, whose loop is over the library of 89; the offered side's two, and
/// a note at the other scripts' places, in `offer_forms_apart` of `bilateral_offer`).
#[test]
fn two3_forms_apart() {
    let w = world();
    let x1 = w.ab(10, P10, false);
    let x2 = w.ab(5, P10, false);
    let (gb, one) = w.merge(&w.at(&x1, 2_000), &w.at(&x2, 2_001), false, 2_002, 6_300).expect("a merge");
    ok("the merge", &gb, &w.keys);
    let lz = w.live(&one, one.pot(), 6_000, 2_004);
    let (nb, _) = w.net(&lz, 0, 1, one.net_entry(0, 1).unwrap(), false, 2_005, 6_300).expect("a net");
    ok("the net", &nb, &w.keys);
    let o = order(&w.tpl(&w.m1), xk(&w.a), LONG, 10, P10, 20 * KAS);
    let (st, _) = x1.take(SIDE_A, KAS, &[P10 * 11 / 10], T0, x1.pot()).expect("a withdrawal");
    let pt = Pointed { st, disputer: xk(&w.w), point: 0 };
    for (what, h) in [("an order", o.hash()), ("a bilateral anchor", anchor_bilateral_hash()), ("a statement", st.hash()), ("a disputed point", pt.hash())] {
        refused_at(&format!("KpfBiMerge's first position shown {what}"), &swap_in(&w, &gb, 0, &h), &w.keys, 2);
        refused_at(&format!("KpfBiMerge's second position shown {what}"), &swap_in(&w, &gb, 1, &h), &w.keys, 2);
        refused_at(&format!("KpfBiNet's position shown {what}"), &swap_in(&w, &nb, 0, &h), &w.keys, 1);
    }
    for (name, entry) in [("KpfBiMerge", "merge"), ("KpfBiNet", "net")] {
        let c = kpf_protocol::bilateral_artifacts::base(name).expect("pinned");
        let c = c.contracts.values().next().expect("one contract");
        let typed: Vec<&str> = c.entries[entry].params.iter().filter(|p| matches!(p.ty, silverscript_abi::TypeArtifact::FixedBytes { len: 183 })).map(|p| p.name.as_str()).collect();
        assert_eq!(typed, if name == "KpfBiMerge" { vec!["moving1", "moving2"] } else { vec!["moving"] }, "{name}: its moving parts typed 183");
    }
}

/// The transactions of this step at one, three and six legs: their bytes and storage mass, and the most items of the
/// stack each script asked (the engine holds 244), for the paper's "As built".
#[test]
fn legs_sizes_and_stack() {
    let w = world();
    let mut r = Rng(0x2b_5125);
    let mut most: std::collections::BTreeMap<&str, usize> = Default::default();
    let mut note = |name: &'static str, sg: &OSigned, i: usize| {
        let (failed, d) = deepest(sg, i);
        assert!(!failed && d < 244, "{name}");
        let e = most.entry(name).or_insert(0);
        *e = (*e).max(d);
    };
    for n in [1usize, 3, 6] {
        let parts: Vec<Bilateral> = (0..n).map(|k| if k % 2 == 0 { w.matched(&w.m1, &w.a, &w.b, r.range(2, 9), P10, 20 * KAS, 20 * KAS, false) } else { w.matched(&w.m1, &w.b, &w.a, 1, P10 * 11 / 10, 20 * KAS, 20 * KAS, false) }).collect();
        let x = merged(&parts);
        let pos = w.at(&x, 2_100 + n as u32);
        let p = vec![P10 * 102 / 100; n];
        let (tb_, st, tk) = tb::bilateral_withdraw(&w.lib, &pos, &w.script("KpfBiState"), SIDE_A, KAS, &p, T0, w.payer(&w.a, &coin(&w.a, 2_110))).expect("a withdrawal");
        let sg = ok("a withdrawal stated", &tb_, &w.keys);
        note("KpfBiState", &sg, 1);
        println!("{n} legs: a withdrawal stated {} bytes (storage mass {})", sg.mass.size, sg.mass.storage);
        let s = w.stated(&pos, &st, &tk.said());
        let a = ok("applied", &tb::bilateral_apply(&w.lib, &s, &w.script("KpfStmtApply"), w.payer(&w.f, &coin(&w.f, 2_111))).expect("applied"), &w.keys);
        println!("{n} legs: a withdrawal applied {} bytes (storage mass {})", a.mass.size, a.mass.storage);
        let q = w.pointed(&s, 0, 2_112);
        let on = x.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0);
        let (eb, _) = tb::bilateral_answer_withdraw(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerWithdraw"), xk(&w.c), w.payer(&w.c, &coin(&w.c, 2_113)), None).expect("an end");
        let sg = ok("a withdrawal's end", &eb, &w.keys);
        note("KpfBiAnswerWithdraw", &sg, 1);
        println!("{n} legs: a withdrawal's end answered {} bytes (storage mass {})", sg.mass.size, sg.mass.storage);
        let (lb, st, tk, _) = tb::bilateral_close(&w.lib, &pos, &w.script("KpfBiState"), SIDE_A, &p, T0, w.payer(&w.a, &coin(&w.a, 2_114))).expect("a close");
        let sg = ok("a close stated", &lb, &w.keys);
        note("KpfBiState", &sg, 1);
        let close_size = sg.mass.size;
        let s = w.stated(&pos, &st, &tk.said());
        let q = w.pointed(&s, 0, 2_115);
        let on = x.bound(KIND_POSITION_CLOSE, SIDE_A, T0);
        let (eb, _) = tb::bilateral_answer_withdraw(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerClose"), xk(&w.c), w.payer(&w.c, &coin(&w.c, 2_116)), None).expect("an end");
        let sg = ok("a close's end", &eb, &w.keys);
        note("KpfBiAnswerClose", &sg, 1);
        println!("{n} legs: a close stated {close_size} bytes; its end answered {} bytes (storage mass {})", sg.mass.size, sg.mass.storage);
        let low = vec![P10 * 75 / 100; n];
        if let Ok((sb, st, tk, _)) = tb::bilateral_liquidate(&w.lib, &pos, &w.script("KpfBiState"), SIDE_A, &low, T0, w.payer(&w.b, &coin(&w.b, 2_117))) {
            let sg = ok("a step stated", &sb, &w.keys);
            note("KpfBiState", &sg, 1);
            let s = w.stated(&pos, &st, &tk.said());
            let q = w.pointed(&s, 0, 2_118);
            let on = x.bound(KIND_POSITION_LIQUIDATE, SIDE_A, T0);
            let (eb, _) = tb::bilateral_answer_withdraw(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerClose"), xk(&w.c), w.payer(&w.c, &coin(&w.c, 2_119)), None).expect("an end");
            let sg2 = ok("a step's end", &eb, &w.keys);
            note("KpfBiAnswerClose", &sg2, 1);
            println!("{n} legs: a step stated {} bytes; its end answered {} bytes", sg.mass.size, sg2.mass.size);
        }
        let (pb, _) = tb::bilateral_hand_over(&w.lib, &pos, &w.script("KpfBiHandOver"), SIDE_A, xk(&w.n), 0, w.payer(&w.n, &coin(&w.n, 2_120))).expect("a hand-over");
        let sg = ok("a hand-over", &pb, &w.keys);
        note("KpfBiHandOver", &sg, 1);
        if n >= 2 {
            let (nb, _) = w.net(&pos, 0, 1, x.net_entry(0, 1).unwrap(), false, 2_121, 7_000).expect("a net");
            let sg = ok("a net", &nb, &w.keys);
            note("KpfBiNet", &sg, 1);
            println!("{n} legs: a net {} bytes (storage mass {})", sg.mass.size, sg.mass.storage);
        }
        if n < 6 {
            let y = w.ab(2, P10, false);
            let (gb, _) = w.merge(&pos, &w.at(&y, 2_122), false, 2_123, 7_000).expect("a merge");
            let sg = ok("a merge", &gb, &w.keys);
            note("KpfBiMerge", &sg, 2);
            println!("{n} legs and one: a merge {} bytes (storage mass {})", sg.mass.size, sg.mass.storage);
            let (gb, _) = w.merge(&w.at(&y, 2_124), &pos, false, 2_125, 7_000).expect("a merge");
            let sg = ok("a merge", &gb, &w.keys);
            note("KpfBiMerge", &sg, 2);
            println!("one and {n} legs: a merge {} bytes (storage mass {})", sg.mass.size, sg.mass.storage);
        }
    }
    println!("the most stack a run asked, of 244: {most:?}");
}


/// The builder's hazard of review T32-4 (`net_promise_overflow`, the prices promised of a net that leaves one leg past 64
/// bits at the scale's top) is gone with the prices promised (docs/DESIGN-LAYOUT-W3.md, 5): the same nets, at the
/// bound and a sompi past it, are taken by the model and the engine and carry the birth; a birth a byte off is refused.
#[test]
fn net_at_the_scales_top_carries_the_birth() {
    let w = world();
    let big = 1_000_000_000i64;
    let edge = i64::MAX / big;
    let leg = |size: i64, dir: i64| XLeg { scale: big, price_max: 1_000_000, size, dir, entry: 100_000, ..w.tpl(&w.m1).leg(1, 1) };
    for (k, (size, counter_margin)) in [(5 * big, 99 * KAS), (10 * big, 99 * KAS), (10 * big, 10 * KAS), (10 * big, edge), (10 * big, edge + 1)].into_iter().enumerate() {
        let x = by_hand(&w, vec![leg(size / 2, LONG), leg(size / 2, LONG)], 20 * KAS, 20 * KAS, counter_margin);
        let ep = x.net_entry(0, 1).expect("an entry");
        let r = x.net(x.pot(), 0, 1, ep, 6_000, 6_200, false);
        let Ok(BilateralNet::Goes(y)) = &r else { panic!("size {size}, counter margin {counter_margin}: taken, one leg left: {r:?}") };
        assert_eq!(y.birth, HAND_BIRTH, "size {size}, counter margin {counter_margin}: the birth carried");
        let lx = w.at(&x, 2_300 + k as u32);
        assert!(accepted(&net_as(&w, &lx, 0, 1, ep, &BilateralNet::Goes(y.clone()), 2, false, 2_310 + k as u32, 6_200), &w.keys), "the engine: size {size}, counter margin {counter_margin}");
        let other = Bilateral { birth: birth_off(y.birth, 15), ..y.clone() };
        refused_at("the birth a byte off", &net_as(&w, &lx, 0, 1, ep, &BilateralNet::Goes(other), 2, false, 2_320 + k as u32, 6_200), &w.keys, 1);
    }
}
