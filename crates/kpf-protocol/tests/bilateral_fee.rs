//! A holding fee on a bilateral position at the engine (docs/DESIGN-SWITCHES.md, Part B, the bilateral half; B.9's first
//! piece): `KpfOrderMatch`, `KpfBiAnswerRowHoldingFee` and `KpfBiAnswerPriceHoldingFee` run in the rusty-kaspa
//! engine by the builders of `bilateral_build`, against the model of `bilateral` (its tests: `bilateral_fee_model.rs`).
//! Each check of each twin is taken right and refused a sompi, a DAA or a byte off; a leg of 111 bytes is refused by each
//! twin and one of 129 by each built script that reads a leg; the built `KpfBiMerge` refuses every position under the
//! count's flag and `KpfBiNet` a fee leg; every other script of the family serves a fee position as it is (a statement, its
//! end, its application). The stack each twin asks at its deepest run and the transactions' sizes are printed.

use std::cell::RefCell;
use std::collections::BTreeMap;

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::{blake2b, sign_price, Attestation, CommitteeParams, EpochTable, Member, SignedPrice, EMPTY_TABLE};
use kpf_protocol::cross::{XLeg, XTerms, MARGIN_MAX, SIDE_A, SIDE_B};
use kpf_protocol::oracle_build::{OBuilt, OLive, OPlan, OSigned};
use kpf_protocol::state::{LONG, SHORT};
use kpf_protocol::thin::{leg_bytes, Row};
use kpf_protocol::thin_build::{self as thb, hash_spk, Cited, LibScript, Payer};
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_artifacts::BILATERAL;
use kpf_protocol::bilateral_build::{self as tb, code_of, bilateral_lib_check, bilateral_lib_copy_least, bilateral_lib_genesis, bilateral_lib_genesis_of, bilateral_lib_names, bilateral_lib_names_before, bilateral_lib_scripts};
use kpf_protocol::tx::{bv, iv, Arg, KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
/// 10 KAS a unit.
const P10: i64 = 1_000_000_000;
/// The time the committee's prices are of.
const T0: i64 = 6_500;
const LANDED: u64 = 6_510;
const DISPUTED: u64 = 6_520;
const LATE: i64 = 100;
/// A day of DAA.
const DAY: i64 = 864_000;

/// A leg's fee `k` on the terms `terms` (one book a market, docs/DESIGN-ONE-BOOK.md: the orders hash the 201 bytes of
/// the terms and each says its fee, the long `k` and the short `-k`, so that whoever rests `k` is written). What a
/// fee book was before, kept here as a test's shorthand of the leg's fee.
#[derive(Clone, Copy, Debug)]
struct LegFee {
    terms: BilateralTerms,
    k: i64,
}

impl LegFee {
    fn hash(&self) -> [u8; 32] {
        self.terms.hash()
    }
    fn bytes(&self) -> Vec<u8> {
        self.terms.bytes()
    }
    fn unit_at(&self, x: i64) -> kpf_protocol::error::Result<i64> {
        unit_fee(x, self.k)
    }
}

/// The model's match of two orders with the fee of `ft` (the long `k`, the short `-k`), both landed at `from`.
#[allow(clippy::too_many_arguments)]
/// Each side's birth a merge of `a` and `b` writes (`b` read turned where its keys stand the other way round, its
/// births with its sides): the birth of the position where that side's time is later, the first's on a tie
/// (docs/DESIGN-LAYOUT-W3.md, "As built, build BIRTH").
fn merged_births(a: &Bilateral, b: &Bilateral) -> [Birth; 2] {
    let o = if (b.a_key, b.b_key) == (a.a_key, a.b_key) { b.clone() } else { Bilateral { birth: [b.birth[1], b.birth[0]], a_cooldown: b.b_cooldown, b_cooldown: b.a_cooldown, ..b.clone() } };
    [if o.a_cooldown > a.a_cooldown { o.birth[0] } else { a.birth[0] }, if o.b_cooldown > a.b_cooldown { o.birth[1] } else { a.birth[1] }]
}

fn bilateral_match_fee(ft: &LegFee, l: &BilateralOrder, lv: i64, s: &BilateralOrder, sv: i64, n: i64, x: i64, from: i64) -> kpf_protocol::error::Result<BilateralMatched> {
    bilateral_match_at(&ft.terms, l, lv, s, sv, n, x, [from, from])
}

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x7f;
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
    f: Keypair,
    w: Keypair,
    members: [Keypair; 3],
    keys: KeySet,
    lib: [u8; 32],
    genesis: kaspa_consensus_core::tx::Transaction,
    scripts: Vec<LibScript>,
    oid: Hash,
    cid: Hash,
    m1: CMarket,
    table: OLive<EpochTable>,
    chain: RefCell<Vec<(Hash, Hash)>>,
}

fn world() -> W {
    let (a, b, c, f, w) = (kp(1), kp(2), kp(3), kp(9), kp(5));
    let members = [kp(101), kp(102), kp(103)];
    let mut keys = KeySet::new();
    for k in [&a, &b, &c, &f, &w] {
        keys.add_keypair(*k);
    }
    let cid = Hash::from_bytes([0x53; 32]);
    let m1 = CMarket::testnet(cid.as_bytes(), [0xc0; 32]);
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
    W { a, b, c, f, w, members, keys, lib, genesis: gs.tx, scripts, oid: Hash::from_bytes([0x52; 32]), cid, m1, table, chain: RefCell::new(vec![]) }
}

impl W {
    fn script(&self, name: &str) -> LibScript {
        self.scripts.iter().find(|s| s.s == name).cloned().unwrap_or_else(|| panic!("{name}"))
    }
    fn payer<'a>(&self, who: &Keypair, funds: &'a [KeyUtxo]) -> Payer<'a> {
        Payer { funds, change_to: xk(who), rate: MIN_FEE_RATE }
    }
    fn tpl(&self) -> BilateralTerms {
        BilateralTerms { t: terms(), market: self.m1.id(), committee: self.m1.committee_id, scale: SC, price_max: self.m1.p.price_max, dispute_period: 600, bond_bps: 1_000 }
    }
    fn ft(&self, k: i64) -> LegFee {
        LegFee { terms: self.tpl(), k }
    }
    fn who_of(&self, key: &[u8; 32]) -> &Keypair {
        [&self.a, &self.b, &self.c, &self.f, &self.w].into_iter().find(|k| xk(k) == *key).expect("a key of the world")
    }
    /// Two orders of the book of the terms `h` (A long, B short), `units` each at `x`, A bringing `lm` and B `sm`, landed at
    /// `ld` and `sd`.
    #[allow(clippy::too_many_arguments)]
    fn orders(&self, h: [u8; 32], units: i64, x: i64, lm: i64, sm: i64, ld: u64, sd: u64, n: u32) -> (OLive<BilateralOrder>, OLive<BilateralOrder>) {
        let lo = BilateralOrder { tpl: h, owner: xk(&self.a), direction: LONG, left: units * SC, price: x, margin: lm, tip: KAS / 10, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
        let so = BilateralOrder { owner: xk(&self.b), direction: SHORT, margin: sm, ..lo };
        (OLive { s: lo, value: lo.value() as u64, id: Some(self.oid), op: op(n), daa: ld }, OLive { s: so, value: so.value() as u64, id: Some(self.oid), op: op(n + 1), daa: sd })
    }
    /// Two orders of the fee `ft`: as `orders`, the long saying `k` and the short `-k`.
    #[allow(clippy::too_many_arguments)]
    fn fee_orders(&self, ft: &LegFee, units: i64, x: i64, lm: i64, sm: i64, ld: u64, sd: u64, n: u32) -> (OLive<BilateralOrder>, OLive<BilateralOrder>) {
        let (l, s) = self.orders(ft.hash(), units, x, lm, sm, ld, sd, n);
        (OLive { s: BilateralOrder { fee: fee_k_of(true, ft.k), ..l.s }, ..l }, OLive { s: BilateralOrder { fee: fee_k_of(false, ft.k), ..s.s }, ..s })
    }
    /// The position a match of the fee `k` writes: A long `units` at `x`, 20 KAS a side unless said, `from` the later landing.
    fn fee_pos(&self, k: i64, units: i64, x: i64, from: i64) -> Bilateral {
        let f = self.ft(k);
        let (l, s) = self.fee_orders(&f, units, x, 20 * KAS, 20 * KAS, 0, 0, 0);
        bilateral_match_fee(&f, &l.s, l.value as i64, &s.s, s.value as i64, units * SC, x, from).expect("the model's match").position
    }
    fn live(&self, x: &Bilateral, held: i64, daa: u64, n: u32) -> OLive<Bilateral> {
        OLive { s: x.clone(), value: held as u64, id: Some(self.oid), op: op(n), daa }
    }
    fn at(&self, x: &Bilateral, n: u32) -> OLive<Bilateral> {
        self.live(x, x.pot(), 6_000, n)
    }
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
    /// A disputed point of `st` as it stands under the registry's id (built by hand: the test holds the UTXO).
    fn pointed_raw(&self, st: &Statement, point: i64, n: u32) -> OLive<Pointed> {
        let q = Pointed { st: *st, disputer: xk(&self.w), point };
        OLive { value: (st.held + 2 * st.bond) as u64, s: q, id: Some(self.oid), op: op(n), daa: DISPUTED }
    }
    fn cited(&self, price: i64, n: u32) -> Cited {
        let market = self.m1.id();
        let signed: Vec<SignedPrice> = self.members.iter().map(|k| sign_price(k, &self.cid.as_bytes(), &market, T0, price)).collect();
        let att = Attestation::collect(&self.table.s, &self.cid.as_bytes(), &market, T0, &signed).expect("a quorum");
        let funds = vec![fund_at(xk(&self.f), 90 + n, 6_000)];
        let (b, note) = thb::price_write(&self.lib, &self.script("KpfPriceWrite"), (&self.table, &att), xk(&self.f), self.payer(&self.f, &funds)).expect("a note");
        let s = b.sign(&self.keys).expect("the note's transaction");
        let h = |k: u64| Hash::from_bytes(blake2b(&[&s.tx.id().as_bytes()[..], &k.to_le_bytes()].concat()));
        let lane: Vec<(Hash, u16, u32)> = (0..5).map(|k| (if k == 3 { s.tx.id() } else { h(k) }, 1u16, k as u32 + 1)).collect();
        let (_, activity_path) = kpf_protocol::cite::merkle(&kpf_protocol::cite::activity_leaves(&lane), 3);
        let wit = kpf_protocol::cite::Witness { block: h(100), merge_idx: 4, activity_path, lane_key: kpf_protocol::cite::native_lane_key(), parent_ref: h(101), context: kpf_protocol::cite::context(1_700_000_000_000, 6_600, 6_500), blue_score: 6_500, lanes_path: vec![(h(102), false), (h(103), true)], inactivity_shortcut: h(104), payload_and_ctx: h(105), parent_commitment: h(106) };
        self.chain.borrow_mut().push((wit.block, wit.commitment(&s.tx.id(), 1)));
        kpf_protocol::verify::set_chain_view(self.chain.borrow().clone());
        Cited::of(&s.tx, &self.lib, note, wit).expect("a citation")
    }
}

fn nth<T>(sg: &OSigned, i: usize, s: T, daa: u64) -> OLive<T> {
    let o = &sg.tx.outputs[i];
    OLive { s, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: i as u32 }, daa }
}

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
fn refused_at(what: &str, b: &OBuilt, keys: &KeySet, i: usize) {
    match run(b, keys) {
        Err(No::Engine(inputs, tx)) => {
            let other: Vec<&String> = tx.iter().filter(|e| !e.starts_with("mass exceeds block limits")).collect();
            assert!(other.is_empty() && inputs.contains(&i), "{what}: refused, but not by input {i}: {inputs:?} {tx:?}");
        }
        Err(No::Builder(m)) => panic!("{what}: the builder, not the engine, refused it: {m}"),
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
fn set_spk(w: &W, b: &OBuilt, i: usize, h: &[u8; 32]) -> OBuilt {
    let mut c = b.clone();
    c.tx.outputs[i].script_public_key = hash_spk(&w.lib, h);
    c
}
/// The push of `d` as a signature script has it.
fn push(d: &[u8]) -> Vec<u8> {
    match d.len() {
        0..=75 => [vec![d.len() as u8], d.to_vec()].concat(),
        76..=255 => [vec![0x4c, d.len() as u8], d.to_vec()].concat(),
        _ => [vec![0x4d], (d.len() as u16).to_le_bytes().to_vec(), d.to_vec()].concat(),
    }
}
/// `b` signed, the push of `from` in input `i`'s signature script made a push of `to` (what the ABI would not write: an
/// argument of another length than its type): whether the engine takes input `i`.
fn patched_ok(b: &OBuilt, keys: &KeySet, i: usize, from: &[u8], to: &[u8]) -> bool {
    let mut sg = b.sign(keys).expect("signed");
    let s = sg.tx.inputs[i].signature_script.clone();
    let pf = push(from);
    let at = s.windows(pf.len()).position(|x| x == &pf[..]).expect("the argument's push is in the signature script");
    sg.tx.inputs[i].signature_script = [&s[..at], &push(to)[..], &s[at + pf.len()..]].concat();
    kpf_protocol::verify::verify(&sg.tx, &sg.entries).input_ok(i)
}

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
/// The most items the stacks held before an opcode of input `i` (the engine holds 244), and whether it failed.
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
}

/// The most stack each twin asked, over the runs of this file's tests (printed by each).
fn note(most: &mut BTreeMap<&'static str, usize>, name: &'static str, sg: &OSigned, i: usize) -> usize {
    let (failed, d) = deepest(sg, i);
    assert!(!failed && d < 244, "{name}: {d}");
    let e = most.entry(name).or_insert(0);
    *e = (*e).max(d);
    d
}

/// The model's match `m` as a match writes it: both side times the later landing of the two orders, made even
/// (docs/DESIGN-EXIT-ONE.md, 2.2 (E)).
fn stamped(m: &BilateralMatched, l: &OLive<BilateralOrder>, s: &OLive<BilateralOrder>) -> BilateralMatched {
    // (And each side's birth of its order's seed and landing: docs/DESIGN-LAYOUT-W3.md, "As built, build BIRTH".)
    BilateralMatched { position: m.position.stamped(match_stamp(l.daa, s.daa)), ..m.clone() }.born([l.s.seed, s.s.seed], [l.daa as i64, s.daa as i64])
}

/// What a match of two orders with the fee of `ft` would write of `l` and `s` whatever the match refuses: the model's
/// match of the same orders said with no fee, with the leg's fee, `from` and the flag (`n` and `x` as given), the rests
/// with their own fees.
#[allow(clippy::too_many_arguments)]
fn forged(ft: &LegFee, l: &BilateralOrder, lv: i64, s: &BilateralOrder, sv: i64, n: i64, x: i64, fee: i64, from: i64) -> BilateralMatched {
    let mut m = bilateral_match(&ft.terms, &BilateralOrder { fee: 0, ..*l }, lv, &BilateralOrder { fee: 0, ..*s }, sv, n, x).expect("the no-fee model of the same orders");
    m.position.fees = vec![Some(HoldingFee { fee, from })];
    m.position.count += FEE_FLAG * MARK;
    for (r, o0) in [(&mut m.long, l), (&mut m.short, s)] {
        if let BilateralRest::Order(o, _) = r {
            o.fee = o0.fee;
        }
    }
    m
}

// ============================================================================ the library of 94

/// The library of both of 94 (B.9): the 75, the fourteen, the three twins, the merge's and the net's, and with them the
/// twenty-five of a reserve on either side (119), `bilateral_lib_check` over it; a genesis of one copy each at 11 KAS (the
/// tool's least) is a transaction a block takes, at 9 and 8 KAS it is not (its storage mass); libraries of 89, 92, 93, 94
/// and 113 written before are still read, and one with the net's twin and not the merge's is refused; the twins' sizes,
/// arguments and heads as the pins say; the fourteen's sizes as they were.
#[test]
fn fee_library_of_94() {
    let w = world();
    // (Since 8 December 2026 the library holds nothing of the 171 family: the ten shared scripts a live object reaches,
    // the nineteen and the thirty (59). One written before held the 75 of the default library before the nineteen (124):
    // `bilateral_lib_names_before`, of which the libraries written before are made here.)
    // (One book a market, docs/DESIGN-ONE-BOOK.md: the eighteen and the twenty-seven with the companion of a mark, 55;
    // 119 written before, the companion not among them.)
    assert_eq!(bilateral_lib_names().len(), 91, "the hold last (docs/DESIGN-STAKE-CAP.md, \"As built\"), the four of the silence before it (docs/DESIGN-SILENCE.md, \"As built\"); before them: the seven of options (O1), the four of O2, the four of O3a and the three of O3b last; the ten shared, the nineteen (the sort's out the last), the twenty-eight of a reserve on either side (27 before build LEGS), the five of token collateral (T1), the three of the 249 form (T2), the two of a withdrawal of a token position and the hand-over of one of the 249 form (T3)");
    assert_eq!(tb::bilateral_lib_names_before().len(), 119, "the 93 and the twenty-six of a reserve on either side");
    assert_eq!(&BILATERAL[14..18], ["KpfBiAnswerRowHoldingFee", "KpfBiAnswerPriceHoldingFee", "KpfBiMergeHoldingFee", "KpfBiNetHoldingFee"]);
    assert_eq!(bilateral_lib_check(&w.genesis).expect("the library of 55"), w.lib);
    assert_eq!(bilateral_lib_copy_least(1), 9 * KAS as u64, "(86 + 2 + 2 + 6) x 4 x 10^12 / 450,000 is 8.53 KAS: 9 KAS a copy (8.27 for the 83 before O3b; 7.47 and 8 KAS for the 74 before O2; 6.84 and 7 KAS for the 67 before O1; (6.76 for the 66 before the hand-over, 6.58 for the 64 before T3, 6.31 for the 61 before T2; 6 for the 56 before token collateral: 5.87)");
    let funds = vec![KeyUtxo { amount: 3_000 * KAS as u64, ..fund_at(xk(&w.f), 1_800, 6_000) }];
    let before = tb::bilateral_lib_names_before();
    // (Of the 67 since the hand-over of T3.3, 6 KAS a copy no longer fits a block: the tool's least copy, 7 KAS, did. Of
    // the 79 since the review line was joined, 7 KAS no longer fits: the tool's least copy, 8 KAS, does.)
    for (names, kas, fits) in [(&bilateral_lib_names(), 9u64, true), (&bilateral_lib_names(), 8, false), (&bilateral_lib_names(), 7, false), (&bilateral_lib_names(), 6, false), (&before, 13, true), (&before, 12, true), (&before, 11, true), (&before, 10, false), (&before, 9, false)] {
        // (Below these the builder itself refuses it: its storage mass is above a block's.)
        let r = bilateral_lib_genesis_of(names, 1, kas * KAS as u64, None, w.payer(&w.f, &funds)).map(|(g, _)| run(&g, &w.keys).map(|s| (s.mass.size, s.mass.storage)));
        let shown = r.as_ref().map(|x| x.as_ref().map_err(|e| format!("{e:?}").chars().take(80).collect::<String>())).map_err(|e| e.to_string().chars().take(160).collect::<String>());
        println!("a library of {} at {kas} KAS a copy: {shown:?}", names.len());
        assert_eq!(matches!(r, Ok(Ok((_, m))) if m <= 500_000), fits, "{} at {kas} KAS a copy", names.len());
    }
    // A library of 89, written before the twins, is still a library of the family (its objects stay under it).
    let names: Vec<&str> = bilateral_lib_names_before().into_iter().filter(|n| !n.ends_with("HoldingFee") && !kpf_protocol::either_artifacts::EITHER.contains(n)).collect();
    assert_eq!(names.len(), 89);
    let (g89, lib89) = bilateral_lib_genesis_of(&names, 1, 9 * KAS as u64, None, w.payer(&w.f, &funds)).expect("a library of 89");
    let s89 = ok("a library of 89", &g89, &w.keys);
    assert_eq!(bilateral_lib_check(&s89.tx).expect("a library of 89 is read"), lib89);
    // A library of 94, written before the nineteen of a reserve on either side, is still read.
    let either = |n: &&str| kpf_protocol::either_artifacts::EITHER.contains(n);
    // (A library of 119, written before the three of a hand-over and an offered side on either side, is read; two of
    // the three are still here.)
    // (A library written before the two of a mark on either side is read: docs/DESIGN-MARK-LIVE.md, "As built, step 1".)
    let mark = |n: &&str| kpf_protocol::either_artifacts::MARK_BEHIND.contains(n);
    let names: Vec<&str> = bilateral_lib_names_before().into_iter().filter(|n| !mark(n)).collect();
    assert_eq!(names.len(), 117);
    let (g122, lib122) = bilateral_lib_genesis_of(&names, 1, 11 * KAS as u64, None, w.payer(&w.f, &funds)).expect("a library of 117");
    assert_eq!(bilateral_lib_check(&ok("a library of 117", &g122, &w.keys).tx).expect("a library of 117 is read"), lib122);
    // (A library written before the pay of a called reserve on either side is read: the 121 of it still named here; the
    // take's hand-over it also held is retired.)
    let names: Vec<&str> = bilateral_lib_names_before().into_iter().filter(|n| !kpf_protocol::either_artifacts::CALL_BEHIND.contains(n) && !mark(n)).collect();
    assert_eq!(names.len(), 116);
    let (g121, lib121) = bilateral_lib_genesis_of(&names, 1, 11 * KAS as u64, None, w.payer(&w.f, &funds)).expect("a library of 116");
    assert_eq!(bilateral_lib_check(&ok("a library of 116", &g121, &w.keys).tx).expect("a library of 116 is read"), lib121);
    let names: Vec<&str> = bilateral_lib_names_before().into_iter().filter(|n| !kpf_protocol::either_artifacts::HAND_OVER_BEHIND.contains(n) && !kpf_protocol::either_artifacts::CALL_BEHIND.contains(n) && !mark(n)).collect();
    assert_eq!(names.len(), 114);
    let (g119, lib119) = bilateral_lib_genesis_of(&names, 1, 11 * KAS as u64, None, w.payer(&w.f, &funds)).expect("a library of 114");
    assert_eq!(bilateral_lib_check(&ok("a library of 114", &g119, &w.keys).tx).expect("a library of 114 is read"), lib119);
    // (A library of 113, written before the six twins of a holding fee on either side, is read.)
    let names: Vec<&str> = bilateral_lib_names_before().into_iter().filter(|n| !kpf_protocol::either_artifacts::FEE_TWINS_BEHIND.contains(n) && !kpf_protocol::either_artifacts::HAND_OVER_BEHIND.contains(n) && !kpf_protocol::either_artifacts::CALL_BEHIND.contains(n) && !mark(n)).collect();
    assert_eq!(names.len(), 110);
    let (g113, lib113) = bilateral_lib_genesis_of(&names, 1, 11 * KAS as u64, None, w.payer(&w.f, &funds)).expect("a library of 110");
    assert_eq!(bilateral_lib_check(&ok("a library of 110", &g113, &w.keys).tx).expect("a library of 110 is read"), lib113);
    let names: Vec<&str> = bilateral_lib_names_before().into_iter().filter(|n| !either(n)).collect();
    assert_eq!(names.len(), 93);
    let (g94, lib94) = bilateral_lib_genesis_of(&names, 1, 9 * KAS as u64, None, w.payer(&w.f, &funds)).expect("a library of 93 (of the 183 form)");
    assert_eq!(bilateral_lib_check(&ok("a library of 93 (of the 183 form)", &g94, &w.keys).tx).expect("a library of 91 is read"), lib94);
    // A library of 93, written before the net's twin, is still read; one with the net's and not the merge's is not.
    let names: Vec<&str> = bilateral_lib_names_before().into_iter().filter(|n| *n != "KpfBiNetHoldingFee" && !either(n)).collect();
    assert_eq!(names.len(), 92);
    let (g93, lib93) = bilateral_lib_genesis_of(&names, 1, 9 * KAS as u64, None, w.payer(&w.f, &funds)).expect("a library of 91");
    assert_eq!(bilateral_lib_check(&ok("a library of 92", &g93, &w.keys).tx).expect("a library of 93 is read"), lib93);
    let names: Vec<&str> = bilateral_lib_names_before().into_iter().filter(|n| *n != "KpfBiMergeHoldingFee" && !either(n)).collect();
    let (gx, _) = bilateral_lib_genesis_of(&names, 1, 9 * KAS as u64, None, w.payer(&w.f, &funds)).expect("a library of 92 without the merge's twin");
    assert!(bilateral_lib_check(&ok("a library without the merge's twin", &gx, &w.keys).tx).is_err());
    // A library of 92, written before the merge's twin, is still read.
    let names: Vec<&str> = bilateral_lib_names_before().into_iter().filter(|n| *n != "KpfBiMergeHoldingFee" && *n != "KpfBiNetHoldingFee" && !either(n)).collect();
    assert_eq!(names.len(), 91);
    let (g92, lib92) = bilateral_lib_genesis_of(&names, 1, 9 * KAS as u64, None, w.payer(&w.f, &funds)).expect("a library of 92");
    assert_eq!(bilateral_lib_check(&ok("a library of 91", &g92, &w.keys).tx).expect("a library of 92 is read"), lib92);
    // Two of the three twins and not the third: refused.
    let names: Vec<&str> = bilateral_lib_names_before().into_iter().filter(|n| *n != "KpfBiAnswerPriceHoldingFee" && !either(n)).collect();
    let (g91, _) = bilateral_lib_genesis_of(&names, 1, 9 * KAS as u64, None, w.payer(&w.f, &funds)).expect("a library of 93 without one");
    assert!(bilateral_lib_check(&ok("a library of 93 without one", &g91, &w.keys).tx).unwrap_err().to_string().contains("KpfBiAnswerPriceHoldingFee"));
    let sizes: Vec<usize> = BILATERAL.iter().map(|n| code_of(n).expect("pinned").len()).collect();
    assert_eq!(&sizes[..14], &[795, 2_485, 1_213, 452, 329, 2_743, 2_666, 2_979, 1_418, 561, 1_832, 2_376, 6_520, 925], "the fourteen as they are pinned (build BIRTH, docs/DESIGN-LAYOUT-W3.md: KpfOrderPlace 1,000 to 1,018, KpfOrderMatch 3,029 to 3,022, KpfOrderCancel 1,603 to 1,647, KpfBiMerge 2,445 to 2,559, KpfBiNet 3,843 to 3,418; KpfBiAnswerPrice 1,599 to 1,686: the one-sided price check, docs/DESIGN-IR-CORRECTIONS.md E5; the exit's rebuild, docs/DESIGN-EXIT-ONE.md: KpfOrderMatch 3,061 to 3,089, KpfBiState 1,932 to 2,822, KpfBiAnswerWithdraw 2,189 to 2,273, KpfBiAnswerClose 3,298 to 3,307, KpfBiAnswerPrice 1,686 to 1,703, KpfOfferPlaceBilateral 1,789 to 8,241; the corrections of review IR14: KpfBiState 2,822 to 2,804, KpfBiAnswerClose 3,307 to 3,505; parts on the 183 form, docs/DESIGN-PORTS-LIVE.md: KpfBiState 2,804 to 3,147, KpfBiAnswerWithdraw 2,273 to 2,820; the corrections of review IR16, docs/DESIGN-PORTS-LIVE.md: KpfBiAnswerWithdraw 2,820 to 2,894; one book a market, docs/DESIGN-ONE-BOOK.md: KpfOrderPlace 854 to 985, KpfOrderMatch 3,089 to 2,864, KpfOrderCancel 1,370 to 1,513; the corrections of review IR19, docs/DESIGN-PORTS-LIVE.md: KpfBiState 3,147 to 3,418, KpfBiAnswerWithdraw 2,894 to 3,094; the corrections of review IR20, docs/DESIGN-ONE-BOOK.md: KpfOrderPlace 987 to 1,000, KpfOrderMatch 2,887 to 3,029, KpfOrderCancel 1,513 to 1,603); the statement layout, build L, docs/DESIGN-LAYOUT-W3.md: KpfBiState 3,418 to 3,698, KpfBiAnswerWithdraw 3,094 to 2,861; build STEP: KpfBiState 3,698 to 3,858, KpfBiAnswerWithdraw 2,861 to 3,858, KpfBiAnswerClose 3,505 to 3,901; build BAND, docs/DESIGN-PRICE-BAND.md: KpfBiAnswerPrice 1,703 to 1,764; build STEP-LEGS: KpfBiAnswerClose 3,901 to 4,077, every leg shown; build OUT, docs/DESIGN-LEG-OUT.md: KpfBiState 3,858 to 4,049, KpfBiAnswerWithdraw 3,858 to 3,948, a leg out; the corrections of review IR23: KpfBiState 4,049 to 4,052, KpfBiAnswerWithdraw 3,948 to 3,964; the corrections of review IR24: KpfBiState 4,052 to 4,068, the scale said and the cut held; the corrections of review IR26: KpfBiState 4,068 to 4,081, what is said held to six rows)");
    println!("the four twins' bytes: {:?}", &sizes[14..18]);
    // (The nineteenth, the sort's out: docs/DESIGN-SORT-LIVE.md, "As built, S1".)
    assert_eq!(sizes[18], 2_309, "KpfBiOut as pinned");
    assert_eq!(&sizes[14..18], &[1_740, 1_419, 1_840, 3_938], "the four twins as pinned (build BIRTH: KpfBiMergeHoldingFee 2,599 to 2,658, KpfBiNetHoldingFee 6,902 to 6,285; one book a market, docs/DESIGN-ONE-BOOK.md: the match's twin merged into KpfOrderMatch, 3,248 and 3,089 to 2,864; KpfBiAnswerPriceHoldingFee 1,600 to 1,687 by the one-sided price check, E5; the exit's rebuild, docs/DESIGN-EXIT-ONE.md: KpfOrderMatchHoldingFee 3,220 to 3,248, KpfBiAnswerPriceHoldingFee 1,687 to 1,704; the paper's estimates: about 3,200, 2,600 to 2,900, about 1,600, about 2,650, about 4,350; the row's twin 2,894 before its entry's and limit's bounds); the statement layout, build L: KpfBiAnswerRowHoldingFee 2,978 to 3,337; build BAND, docs/DESIGN-PRICE-BAND.md: KpfBiAnswerPriceHoldingFee 1,704 to 1,765)");
    let merge = kpf_protocol::bilateral_artifacts::base("KpfBiMergeHoldingFee").expect("pinned");
    assert_eq!(merge.contracts.values().next().expect("one").entries["merge"].params.len(), 13, "KpfBiMergeHoldingFee.merge: 13 arguments");
    let net = kpf_protocol::bilateral_artifacts::base("KpfBiNetHoldingFee").expect("pinned");
    assert_eq!(net.contracts.values().next().expect("one").entries["net"].params.len(), 15, "KpfBiNetHoldingFee.net: 15 arguments");
    assert_eq!(&code_of("KpfBiNetHoldingFee").expect("pinned")[..10], &[0x6b, 0x08, 1, 0, 0, 0, 0, 0, 0, 0], "KpfBiNetHoldingFee begins as KpfLibCopy asks");
    for (n, entry, count) in [("KpfOrderMatch", "match", 10), ("KpfBiAnswerRowHoldingFee", "answer", 20), ("KpfBiAnswerPriceHoldingFee", "answer", 22)] {
        let c = kpf_protocol::bilateral_artifacts::base(n).expect("pinned");
        let c = c.contracts.values().next().expect("one contract");
        assert_eq!(c.entries[entry].params.len(), count, "{n}.{entry}");
        assert_eq!(c.entries.len(), 2, "{n}: two entries");
        assert_eq!(kpf_protocol::bilateral_artifacts::manifest().contracts[n].script_len, code_of(n).expect("pinned").len());
        assert_eq!(&code_of(n).expect("pinned")[..10], &[0x6b, 0x08, 1, 0, 0, 0, 0, 0, 0, 0], "{n} begins as KpfLibCopy asks");
        let typed: Vec<usize> = c.entries[entry].params.iter().filter_map(|p| match p.ty {
            silverscript_abi::TypeArtifact::FixedBytes { len } if len == 210 || len == 129 => Some(len),
            _ => None,
        }).collect();
        assert_eq!(typed, if n == "KpfOrderMatch" { vec![] } else { vec![129] }, "{n}: its leg typed (the match's terms are 201 bytes, the fee each order's)");
    }
}

// ============================================================================ the match's twin

/// `KpfOrderMatch` takes the model's match of two orders of a fee book, either sign, and refuses each of its new
/// rows a sompi, a DAA or a byte off: the clock the earlier landing, the fee a sompi off, the count without the flag, the
/// leg of 111 bytes, a book of a fee of nothing or above 500 bps (50 before the raise, docs/DESIGN-ONE-BOOK.md, 14), a fee that rounds to nothing, a unit past the eighth; a
/// template of 201 bytes shown to the twin and one of 210 to `KpfOrderMatch` refused by their types. Its stack and size
/// printed.
#[test]
fn fee_match_engine() {
    let w = world();
    let mut most = BTreeMap::new();
    for (k, (fee_k, ld, sd)) in [(100i64, 5_000u64, 6_000u64), (-250, 6_200, 6_100), (5_000, 6_000, 6_000), (-5_000, 1, 7), (1, 6_000, 6_300), (FEE_K_MAX, 6_000, 6_000), (-FEE_K_MAX, 6_100, 6_000)].into_iter().enumerate() {
        let ft = w.ft(fee_k);
        let (l, s) = w.fee_orders(&ft, 10, P10, 20 * KAS, 20 * KAS, ld, sd, 100 + 10 * k as u32);
        let (b, m) = tb::bilateral_match(&w.lib, &ft.terms, &l, &s, &w.script("KpfOrderMatch"), 4 * SC, P10, w.payer(&w.f, &coin(&w.f, 101 + 10 * k as u32))).expect("a match");
        let sg = ok(&format!("a match of the book {fee_k}"), &b, &w.keys);
        let d = note(&mut most, "KpfOrderMatch", &sg, 2);
        if k == 0 {
            println!("a match of a fee book: {} bytes, storage mass {}; stack {d} of 244", sg.mass.size, sg.mass.storage);
        }
        let x = &m.position;
        assert_eq!(x.fee_of(0), Some(HoldingFee { fee: ft.unit_at(P10).unwrap(), from: ld.max(sd) as i64 }));
        assert_eq!(sg.tx.outputs.iter().filter(|o| o.script_public_key == hash_spk(&w.lib, &x.hash())).count(), 1, "the position the model writes");
        // Each new row off by one.
        let f = x.fee_of(0).unwrap();
        for (what, y) in [
            ("the clock a DAA early", Bilateral { fees: vec![Some(HoldingFee { from: f.from - 1, ..f })], ..x.clone() }),
            ("the clock a DAA late", Bilateral { fees: vec![Some(HoldingFee { from: f.from + 1, ..f })], ..x.clone() }),
            ("the fee a sompi more", Bilateral { fees: vec![Some(HoldingFee { fee: f.fee + 1, ..f })], ..x.clone() }),
            ("the fee's sign turned", Bilateral { fees: vec![Some(HoldingFee { fee: -f.fee, ..f })], ..x.clone() }),
            ("no flag", Bilateral { count: 1, ..x.clone() }),
            ("the flag and the mark", Bilateral { count: 1 + 3 * MARK, ..x.clone() }),
            ("a leg of 111 bytes", Bilateral { fees: vec![], count: 1, ..x.clone() }),
        ] {
            let at = sg.tx.outputs.iter().position(|o| o.script_public_key == hash_spk(&w.lib, &x.hash())).expect("the position");
            refused_at(what, &set_spk(&w, &b, at, &y.hash()), &w.keys, 2);
        }
    }
    // A match of no fee: the same script, the leg of 111 bytes (one book a market).
    let t = w.tpl();
    let (l, s) = w.orders(t.hash(), 10, P10, 20 * KAS, 20 * KAS, 6_000, 6_000, 200);
    let (b, m0) = tb::bilateral_match(&w.lib, &t, &l, &s, &w.script("KpfOrderMatch"), 4 * SC, P10, w.payer(&w.f, &coin(&w.f, 201))).expect("a match of no fee");
    ok("a match of no fee", &b, &w.keys);
    assert!(!m0.position.has_fee() && !m0.position.flagged());
    // The fee k: 0 writes a leg of no fee (a fee leg forged there refused); past 50,000 refused by the model and the
    // script (the orders' ranges); 50,000 taken (above).
    for k in [0i64, FEE_K_MAX + 1, -FEE_K_MAX - 1] {
        let ft = LegFee { terms: t, k };
        let (l, s) = w.fee_orders(&ft, 10, P10, 20 * KAS, 20 * KAS, 6_000, 6_000, 210);
        assert_eq!(bilateral_match_fee(&ft, &l.s, l.value as i64, &s.s, s.value as i64, 4 * SC, P10, 6_000).is_ok_and(|m| !m.position.has_fee()), k == 0);
        let m = forged(&ft, &l.s, l.value as i64, &s.s, s.value as i64, 4 * SC, P10, if k >= 0 { P10 * k.max(1) / 1_000_000 } else { -(P10 * -k / 1_000_000) }, 6_000);
        let b = tb::bilateral_match_as(&w.lib, &ft.bytes(), &l, &s, &w.script("KpfOrderMatch"), 4 * SC, P10, &stamped(&m, &l, &s), w.payer(&w.f, &coin(&w.f, 211))).expect("built");
        refused_at(&format!("a fee of k {k}"), &b, &w.keys, 2);
    }
    // A fee that rounds to nothing: 199 sompi a unit at 50 bps; at 200 it is a sompi.
    for (x, taken) in [(199i64, false), (200, true)] {
        let ft = w.ft(5_000);
        let (l, s) = w.fee_orders(&ft, 10, x, 20 * KAS, 20 * KAS, 6_000, 6_000, 220);
        let model = bilateral_match_fee(&ft, &l.s, l.value as i64, &s.s, s.value as i64, 4 * SC, x, 6_000);
        assert_eq!(model.is_ok(), taken, "the model at {x}");
        let m = model.unwrap_or_else(|_| forged(&ft, &l.s, l.value as i64, &s.s, s.value as i64, 4 * SC, x, 0, 6_000));
        let b = tb::bilateral_match_as(&w.lib, &ft.bytes(), &l, &s, &w.script("KpfOrderMatch"), 4 * SC, x, &stamped(&m, &l, &s), w.payer(&w.f, &coin(&w.f, 221))).expect("built");
        if taken {
            ok("a sompi a unit a day", &b, &w.keys);
        } else {
            refused_at("a fee of nothing", &b, &w.keys, 2);
        }
    }
    // A fee leg on a market whose limit is above PRICE_CAP (8 x 10^15): refused by the model and by the script, whatever
    // its size (review IR20-5); the same orders' match of no fee at that limit is not.
    let pm = 8_000_000_000_000_000;
    {
        let ft = LegFee { terms: BilateralTerms { price_max: pm, ..w.tpl() }, k: 100 };
        let (l, s) = w.fee_orders(&ft, 1, P10, 1_000 * KAS, 1_000 * KAS, 6_000, 6_000, 228);
        assert!(bilateral_match_fee(&ft, &l.s, l.value as i64, &s.s, s.value as i64, SC, P10, 6_000).unwrap_err().to_string().contains("a million KAS"));
        let m = forged(&ft, &l.s, l.value as i64, &s.s, s.value as i64, SC, P10, ft.unit_at(P10).unwrap(), 6_000);
        let b = tb::bilateral_match_as(&w.lib, &ft.bytes(), &l, &s, &w.script("KpfOrderMatch"), SC, P10, &stamped(&m, &l, &s), w.payer(&w.f, &coin(&w.f, 229))).expect("built");
        refused_at("a fee leg above PRICE_CAP", &b, &w.keys, 2);
    }
    // The eighth: (MARGIN_MAX / limit - 1) / 8 whole units, and not a unit more, at the most limit a fee leg is written
    // at, PRICE_CAP (1,441 units; at a scale of 10^6, so that an order holds that many).
    let pm = kpf_protocol::state::PRICE_CAP;
    let eighth = (MARGIN_MAX / pm - 1) / 8;
    assert_eq!(eighth, 1_441);
    let sc = 1_000_000;
    for (units, taken) in [(eighth, true), (eighth + 1, false)] {
        let ft = LegFee { terms: BilateralTerms { price_max: pm, scale: sc, ..w.tpl() }, k: 100 };
        let n = units * sc + sc - 1;
        let (l, s) = w.fee_orders(&ft, 1, P10, 1_000 * KAS, 1_000 * KAS, 6_000, 6_000, 230);
        let (l, s) = (OLive { s: BilateralOrder { left: n, ..l.s }, ..l }, OLive { s: BilateralOrder { left: n, ..s.s }, ..s });
        let model = bilateral_match_fee(&ft, &l.s, l.value as i64, &s.s, s.value as i64, n, P10, 6_000);
        assert_eq!(model.is_ok(), taken, "the model at {units} units");
        let m = model.unwrap_or_else(|_| forged(&ft, &l.s, l.value as i64, &s.s, s.value as i64, n, P10, ft.unit_at(P10).unwrap(), 6_000));
        let b = tb::bilateral_match_as(&w.lib, &ft.bytes(), &l, &s, &w.script("KpfOrderMatch"), n, P10, &stamped(&m, &l, &s), w.payer(&w.f, &coin(&w.f, 231))).expect("built");
        if taken {
            ok("the eighth", &b, &w.keys);
        } else {
            refused_at("a unit past the eighth", &b, &w.keys, 2);
        }
    }
    // Random matches: the model's taken, the position the model's.
    let mut r = Rng(0xfee_3a7c);
    for i in 0..60u32 {
        let k = r.range(1, FEE_K_MAX) * if r.next() % 2 == 0 { 1 } else { -1 };
        let ft = w.ft(k);
        let units = r.range(1, 40);
        let x = r.range(P10 / 10, 5 * P10);
        let filled = r.range(1, units);
        let n = filled * SC;
        let notional = filled * x;
        let (lm, sm) = (r.range(notional / 10 + KAS, notional + 10 * KAS), r.range(notional / 10 + KAS, notional + 10 * KAS));
        let (ld, sd) = (r.range(0, 9_000) as u64, r.range(0, 9_000) as u64);
        let (l, s) = w.fee_orders(&ft, units, x, lm * units / filled, sm * units / filled, ld, sd, 300 + 2 * i);
        let Ok(m) = bilateral_match_at(&ft.terms, &l.s, l.value as i64, &s.s, s.value as i64, n, x, [ld as i64, sd as i64]) else { continue };
        let b = tb::bilateral_match_as(&w.lib, &ft.bytes(), &l, &s, &w.script("KpfOrderMatch"), n, x, &stamped(&m, &l, &s), w.payer(&w.f, &coin(&w.f, 400 + i))).expect("built");
        let sg = ok(&format!("a random match {i}"), &b, &w.keys);
        if i % 6 == 0 {
            note(&mut most, "KpfOrderMatch", &sg, 2);
        }
    }
    println!("the most stack of these runs, of 244: {most:?}; KpfOrderMatchHoldingFee {} bytes, KpfOrderMatch {}", code_of("KpfOrderMatch").unwrap().len(), code_of("KpfOrderMatch").unwrap().len());
}

// ============================================================================ the row's twin and the price's twin

/// A raw statement of `kind` on `x` (the position bound with the stater's time), as it is given.
#[allow(clippy::too_many_arguments)]
fn raw_stated(x: &Bilateral, kind: i64, tk: &PosWithdraw, outs: Outs, t0: i64, held: i64, stater_key: [u8; 32]) -> Statement {
    Statement { position: x.bound(kind, tk.side, t0).hash(), dispute_period: x.dispute_period, max_delay: x.t.late_daa, kind, t0, arg: tk.arg(), outs, bond: x.bond_of(stater_of(kind, tk.side)), stater_key, held }
}

/// A withdrawal of `amount` by `side` at the price `p` of `t0` whose rows are `rows`, its outputs those its end writes.
fn raw_take(x: &Bilateral, side: i64, amount: i64, rows: Vec<Row>, t0: i64) -> (Statement, PosWithdraw) {
    let tk = PosWithdraw { side, amount, rows, skip: 0, leave: None };
    let key = x.key_of(side).expect("a side");
    let held = x.pot();
    let outs = match take_outs_of(x, side, t0, &tk.said(), &key, held) {
        Some(o) => Outs::read(&o).expect("outs"),
        None => Outs::of(&[Out { key: false, to: [1; 32], value: held - amount }, Out { key: true, to: key, value: amount }]).expect("outs"),
    };
    (raw_stated(x, KIND_POSITION_WITHDRAW, &tk, outs, t0, held, key), tk)
}

/// The row's twin on the point `at` of a disputed `st` on `x` (as bound), the verdict given or the model's.
#[allow(clippy::too_many_arguments)]
fn row_twin(w: &W, q: &OLive<Pointed>, on: &Bilateral, tk: &PosWithdraw, at: i64, prev: &[u8; 32], v: Option<bool>, n: u32) -> kpf_protocol::error::Result<(OBuilt, bool)> {
    tb::bilateral_answer_row_fee(&w.lib, q, on, tk, at, prev, &w.script("KpfBiAnswerRowHoldingFee"), xk(&w.c), w.payer(&w.c, &coin(&w.c, n)), v)
}

/// The row of a fee leg at the engine: a withdrawal by each side of each sign of fee, stated by `KpfBiState` as it is
/// (its first output the position by the second chain, `from` moved), its row answered RIGHT by `KpfBiAnswerRowHoldingFee`
/// and its price by `KpfBiAnswerPriceHoldingFee` with the committee's note, the other verdicts refused; its end answered
/// by `KpfBiAnswerWithdraw` and applied by `KpfStmtApply`. The built scripts cannot answer it: `KpfStmtAnswerRow` and
/// `KpfBiAnswerPrice` refuse the leg of 129 bytes by their types and its first 111 bytes by the chain. The twins refuse a
/// leg of 111. A point beyond the trace stays with `KpfStmtAnswerRow`, which the twin refuses.
#[test]
fn fee_rows_and_prices_engine() {
    let w = world();
    let mut most = BTreeMap::new();
    let c = P10 * 104 / 100;
    let cited = w.cited(c, 1);
    for (k, (fee_k, side)) in [(5_000i64, SIDE_A), (5_000, SIDE_B), (-2_500, SIDE_A), (-2_500, SIDE_B)].into_iter().enumerate() {
        // (The side that withdraws is long, so that the price above the entry leaves it room: B is long in the turned position.)
        let x = if side == SIDE_A { w.fee_pos(fee_k, 20, P10, 0) } else { w.fee_pos(fee_k, 20, P10, 0).turned() };
        let pos = w.at(&x, 500 + 10 * k as u32);
        let n0 = 500 + 10 * k as u32;
        let (sb, st, tk) = tb::bilateral_withdraw(&w.lib, &pos, &w.script("KpfBiState"), side, KAS, &[c], T0, w.payer(w.who_of(&x.key_of(side).unwrap()), &coin(w.who_of(&x.key_of(side).unwrap()), n0 + 1))).expect("a withdrawal");
        ok("a fee withdrawal stated", &sb, &w.keys);
        let owed = x.fee_of(0).unwrap().paid_to(&x.legs[0], T0).0;
        assert!(owed > 0, "the fee to T0");
        let s = w.stated(&pos, &st, &tk.said());
        let on = x.bound(KIND_POSITION_WITHDRAW, side, T0);
        // The row, right.
        let q1 = w.pointed(&s, 1, n0 + 2);
        let (b, right) = row_twin(&w, &q1, &on, &tk, 1, &[0; 32], None, n0 + 3).expect("a row");
        assert!(right);
        let sg = ok("a fee row answered right", &b, &w.keys);
        let d = note(&mut most, "KpfBiAnswerRowHoldingFee", &sg, 1);
        if k == 0 {
            println!("a fee row answered: {} bytes, storage mass {}; stack {d} of 244", sg.mass.size, sg.mass.storage);
        }
        refused_at("a right fee row answered wrong", &row_twin(&w, &q1, &on, &tk, 1, &[0; 32], Some(false), n0 + 3).unwrap().0, &w.keys, 1);
        // The type and the chain: 111 bytes to the twin; 129 and its first 111 to KpfStmtAnswerRow.
        let fl = fee_leg_bytes(&x.legs[0], x.fee_of(0).as_ref());
        assert!(!patched_ok(&b, &w.keys, 1, &fl, &fl[..111]), "a leg of 111 shown to the row's twin");
        let (ab, _) = tb::bilateral_answer_row(&w.lib, &q1, &tk, 1, &[0; 32], &x.legs[0], &w.script("KpfStmtAnswerRow"), xk(&w.c), w.payer(&w.c, &coin(&w.c, n0 + 4)), Some(true)).expect("built");
        refused_at("KpfStmtAnswerRow shown the fee leg's 111 bytes, right", &ab, &w.keys, 1);
        let (ab, _) = tb::bilateral_answer_row(&w.lib, &q1, &tk, 1, &[0; 32], &x.legs[0], &w.script("KpfStmtAnswerRow"), xk(&w.c), w.payer(&w.c, &coin(&w.c, n0 + 4)), Some(false)).expect("built");
        refused_at("KpfStmtAnswerRow shown the fee leg's 111 bytes, wrong", &ab, &w.keys, 1);
        assert!(!patched_ok(&ab, &w.keys, 1, &leg_bytes(&x.legs[0]), &fl), "a leg of 129 shown to KpfStmtAnswerRow");
        // The price, right, by the twin with the committee's note; KpfBiAnswerPrice refuses the 129 by its type.
        let q2 = w.pointed(&s, 2, n0 + 5);
        let (pb, right) = tb::bilateral_answer_price(&w.lib, &q2, &on, &tk, &w.script("KpfBiAnswerPriceHoldingFee"), (&w.script("KpfPriceCite"), &cited), xk(&w.c), w.payer(&w.c, &coin(&w.c, n0 + 6)), None).expect("a price");
        assert!(right);
        let sg = ok("a fee row's price answered right", &pb, &w.keys);
        let d = note(&mut most, "KpfBiAnswerPriceHoldingFee", &sg, 1);
        if k == 0 {
            println!("a fee row's price answered: {} bytes, storage mass {}; stack {d} of 244", sg.mass.size, sg.mass.storage);
        }
        let (pw, _) = tb::bilateral_answer_price(&w.lib, &q2, &on, &tk, &w.script("KpfBiAnswerPriceHoldingFee"), (&w.script("KpfPriceCite"), &cited), xk(&w.c), w.payer(&w.c, &coin(&w.c, n0 + 6)), Some(false)).expect("a price");
        refused_at("a right price answered wrong", &pw, &w.keys, 1);
        assert!(!patched_ok(&pb, &w.keys, 1, &fl, &fl[..111]), "a leg of 111 shown to the price's twin");
        // The end, right; the withdrawal applied writes the position the model's `took_at` makes.
        let q0 = w.pointed(&s, 0, n0 + 7);
        let (eb, right) = tb::bilateral_answer_withdraw(&w.lib, &q0, &on, &tk, &w.script("KpfBiAnswerWithdraw"), xk(&w.c), w.payer(&w.c, &coin(&w.c, n0 + 8)), None).expect("an end");
        assert!(right);
        ok("a fee withdrawal's end", &eb, &w.keys);
        let ap = ok("a fee withdrawal applied", &tb::bilateral_apply(&w.lib, &s, &w.script("KpfStmtApply"), w.payer(&w.f, &coin(&w.f, n0 + 9))).expect("applied"), &w.keys);
        let after = on.took_at(side, KAS, &tk.rows, T0).expect("after");
        assert!(ap.tx.outputs.iter().any(|o| o.script_public_key == hash_spk(&w.lib, &after.hash())), "applied: the position by the second chain");
        assert_eq!(after.fee_of(0).unwrap().from, x.fee_of(0).unwrap().paid_to(&x.legs[0], T0).1.from);
        // A point beyond the trace: KpfStmtAnswerRow answers it right; the twin refuses it, either verdict.
        let q3 = w.pointed(&s, 3, n0 + 9);
        let (ob, right) = tb::bilateral_answer_row(&w.lib, &q3, &tk, 3, &[0; 32], &x.legs[0], &w.script("KpfStmtAnswerRow"), xk(&w.c), w.payer(&w.c, &coin(&w.c, n0 + 4)), None).expect("beyond the trace");
        assert!(right);
        ok("a point beyond the trace, by KpfStmtAnswerRow", &ob, &w.keys);
        assert!(row_twin(&w, &q3, &on, &tk, 3, &[0; 32], None, n0 + 3).is_err(), "the builder sends a point beyond the trace to KpfStmtAnswerRow");
        // (The twin shown the point 3, answered wrong as any other point may be: refused, for it is no row of the trace.)
        let (wb, _) = row_twin(&w, &q1, &on, &tk, 1, &[0; 32], Some(false), n0 + 3).unwrap();
        refused_at("the twin on a point beyond the trace", &with_arg(&wb, 1, 15, iv(3)), &w.keys, 1);
        refused_at("the twin on an even point", &with_arg(&wb, 1, 15, iv(2)), &w.keys, 1);
    }
    println!("the most stack of these runs, of 244: {most:?}; KpfBiAnswerRowHoldingFee {} bytes (KpfStmtAnswerRow {}), KpfBiAnswerPriceHoldingFee {} bytes (KpfBiAnswerPrice {})", code_of("KpfBiAnswerRowHoldingFee").unwrap().len(), code_of("KpfStmtAnswerRow").unwrap().len(), code_of("KpfBiAnswerPriceHoldingFee").unwrap().len(), code_of("KpfBiAnswerPrice").unwrap().len());
}

/// Random fee positions, sides, prices and times up to 1,500 days after the clock: the honest row answered RIGHT by the
/// twin and the other verdict refused; the row a sompi off in A's gain, fee-blind, or with the clock not moved in its
/// second chain answered WRONG and the other verdict refused, each as the model says. Statements and disputes are written
/// by hand (the twin reads only the disputed point's object), so that `t0` is not held to the committee's epoch.
#[test]
fn fee_rows_random_engine() {
    let w = world();
    let mut most = BTreeMap::new();
    let mut r = Rng(0x0ddf_ee01);
    let mut runs = 0;
    for i in 0..120u32 {
        let k = r.range(1, FEE_K_MAX) * if r.next() % 2 == 0 { 1 } else { -1 };
        let units = r.range(1, 20);
        let x0 = r.range(P10 / 5, 3 * P10 / 2);
        let from = r.range(0, 2_000_000);
        let x = if r.next() % 2 == 0 { w.fee_pos(k, units, x0, from) } else { w.fee_pos(k, units, x0, from).turned() };
        let t0 = (from + r.range(-5_000, 1_500 * DAY)).max(0) / 100 * 100;
        let p = r.range(x0 * 8 / 10, x0 * 12 / 10);
        let side = if r.next() % 2 == 0 { SIDE_A } else { SIDE_B };
        let honest = x.trace_at(&[p], t0);
        let owed = x.fee_of(0).unwrap().paid_to(&x.legs[0], t0).0;
        let row = honest[0];
        let moved_not = {
            let l = XLeg { entry: p, ..x.legs[0] };
            Row { h: blake2b(&[&[0u8; 32][..], &fee_leg_bytes(&l, x.fee_of(0).as_ref())].concat()), ..row }
        };
        let mut cases = vec![(row, true), (Row { gain: row.gain + 1, ..row }, false), (moved_not, owed == 0 && x.fee_of(0).unwrap().ticks(t0) == 0)];
        if owed > 0 {
            cases.push((Row { gain: row.gain + if x.fee_of(0).unwrap().a_pays(&x.legs[0]) { owed } else { -owed }, ..row }, false));
        }
        for (j, (rw, right)) in cases.into_iter().enumerate() {
            let (st, tk) = raw_take(&x, side, KAS, vec![rw], t0);
            let on = x.bound(KIND_POSITION_WITHDRAW, side, t0);
            assert_eq!(fee_row_judged(&[0; 32], &x.legs[0], &x.fee_of(0).unwrap(), &Row::ZERO, &rw, None, t0), Some(right), "case {i}.{j}: the model");
            let q = w.pointed_raw(&st, 1, 2_000 + 10 * i + j as u32);
            let (b, v) = row_twin(&w, &q, &on, &tk, 1, &[0; 32], None, 3_000 + 10 * i + j as u32).expect("a row");
            assert_eq!(v, right);
            let sg = ok(&format!("case {i}.{j}: the model's verdict {right}"), &b, &w.keys);
            if j == 0 && i % 10 == 0 {
                note(&mut most, "KpfBiAnswerRowHoldingFee", &sg, 1);
            }
            let (bo, _) = row_twin(&w, &q, &on, &tk, 1, &[0; 32], Some(!right), 3_000 + 10 * i + j as u32).unwrap();
            refused_at(&format!("case {i}.{j}: the other verdict"), &bo, &w.keys, 1);
            runs += 1;
        }
    }
    assert!(runs >= 360, "{runs}");
    println!("random fee rows: {runs} answered at the engine; the most stack {most:?}");
}

/// A fee leg out of its bounds (a lie nobody disputed wrote it): its row answered WRONG by the twin whatever its sums,
/// the other verdict refused; a seed chain is opened by no leg, the twin refusing it and `KpfStmtAnswerRow` answering it
/// wrong; the leg that leaves a close or a liquidation is held to what the statement says of it.
#[test]
fn fee_rows_out_of_bounds_engine() {
    let w = world();
    let x = w.fee_pos(100, 4, P10, 1_000);
    let (l, f) = (x.legs[0], x.fee_of(0).unwrap());
    let eighth = (MARGIN_MAX / l.price_max - 1) / 8;
    let t0 = 1_000 + 3 * DAY;
    let bad = [
        ("a fee of nothing", l, HoldingFee { fee: 0, ..f }),
        ("a fee above the limit over 200", l, HoldingFee { fee: l.price_max / 200 + 1, ..f }),
        ("a fee below minus the limit over 200", l, HoldingFee { fee: -(l.price_max / 200 + 1), ..f }),
        ("a size past the eighth", XLeg { size: (eighth + 1) * SC, ..l }, f),
        ("a clock below zero", l, HoldingFee { from: -1, ..f }),
        ("a clock at the threshold", l, HoldingFee { from: 500_000_000_000, ..f }),
        ("an option's direction", XLeg { dir: 3 + 8 * P10, ..l }, f),
    ];
    for (i, (what, bl, bf)) in bad.into_iter().enumerate() {
        let y = Bilateral { legs: vec![bl], fees: vec![Some(bf)], ..x.clone() };
        let rows = vec![fee_row_after(&Row::ZERO, &bl, Some(&bf), P10, false, t0)];
        let (st, tk) = raw_take(&y, SIDE_A, KAS, rows, t0);
        let on = y.bound(KIND_POSITION_WITHDRAW, SIDE_A, t0);
        let q = w.pointed_raw(&st, 1, 4_000 + i as u32);
        let (b, right) = row_twin(&w, &q, &on, &tk, 1, &[0; 32], None, 4_100 + i as u32).expect("a row");
        assert!(!right, "{what}: the model");
        ok(&format!("{what}: answered wrong"), &b, &w.keys);
        refused_at(&format!("{what}: answered right"), &row_twin(&w, &q, &on, &tk, 1, &[0; 32], Some(true), 4_100 + i as u32).unwrap().0, &w.keys, 1);
    }
    // A row of the seed chain.
    let rows = vec![Row { g: [0; 32], ..x.trace_at(&[P10], t0)[0] }];
    let (st, tk) = raw_take(&x, SIDE_A, KAS, rows, t0);
    let on = x.bound(KIND_POSITION_WITHDRAW, SIDE_A, t0);
    let q = w.pointed_raw(&st, 1, 4_200);
    let (b, right) = tb::bilateral_answer_row(&w.lib, &q, &tk, 1, &[0; 32], &x.legs[0], &w.script("KpfStmtAnswerRow"), xk(&w.c), w.payer(&w.c, &coin(&w.c, 4_201)), None).expect("the seed chain");
    assert!(!right);
    ok("a row of the seed chain, by KpfStmtAnswerRow", &b, &w.keys);
    for v in [true, false] {
        refused_at("the seed chain shown to the twin", &row_twin(&w, &q, &on, &tk, 1, &[0; 32], Some(v), 4_202).unwrap().0, &w.keys, 1);
    }
    // A close and a liquidation: the leg that leaves, its row right; with B's units a unit off, wrong.
    let notional = 4 * P10;
    let y = w.fee_pos(5_000, 4, P10, 0);
    let y = Bilateral { a_margin: notional / 10, b_margin: notional / 10, a_counter_margin: notional / 20, b_counter_margin: notional / 20, ..y };
    // (Build STEP, docs/DESIGN-LAYOUT-W3.md 2.1: after 12 days of fee a step restores A and the whole is refused; after
    // 19.5, A's 0.1 KAS is below the fee of the whole, and no step restores it.)
    let tl = 39 * DAY / 2;
    let (_, tk, _) = y.liq(SIDE_A, &[P10], tl, y.pot()).expect("a liquidation by the fee");
    let (_, tk2, _) = y.leave(SIDE_B, &[P10], 3 * DAY, y.pot()).expect("a close by the payee");
    for (what, kind, side, tk, t0) in [("a liquidation", KIND_POSITION_LIQUIDATE, SIDE_A, tk, tl), ("a close", KIND_POSITION_CLOSE, SIDE_B, tk2, 3 * DAY)] {
        let key = y.key_of(stater_of(kind, side)).unwrap();
        let e = y.bound(kind, side, t0).ended(kind, side, 1, &tk.rows, &key).expect("an end");
        let outs = y.bound(kind, side, t0).end_outs(&e, &key).expect("outs");
        let st = raw_stated(&y, kind, &tk, outs, t0, y.pot(), key);
        let on = y.bound(kind, side, t0);
        let q = w.pointed_raw(&st, 1, 4_300 + kind as u32);
        let (b, right) = row_twin(&w, &q, &on, &tk, 1, &[0; 32], None, 4_310 + kind as u32).expect("a row");
        assert!(right, "{what}");
        ok(&format!("{what}: the leg that leaves, right"), &b, &w.keys);
        let (u, _) = tk.leave.unwrap();
        let tk_off = PosWithdraw { leave: Some((u, tk.leave.unwrap().1 + 1)), ..tk.clone() };
        let st_off = raw_stated(&y, kind, &tk_off, outs, t0, y.pot(), key);
        let q = w.pointed_raw(&st_off, 1, 4_320 + kind as u32);
        let (b, right) = row_twin(&w, &q, &on, &tk_off, 1, &[0; 32], None, 4_330 + kind as u32).expect("a row");
        assert!(!right, "{what}: units off");
        ok(&format!("{what}: units off, wrong"), &b, &w.keys);
        // Its end, by KpfBiAnswerClose as it is.
        let q0 = w.pointed_raw(&st, 0, 4_340 + kind as u32);
        let (eb, right) = tb::bilateral_answer_withdraw(&w.lib, &q0, &on, &tk, &w.script("KpfBiAnswerClose"), xk(&w.c), w.payer(&w.c, &coin(&w.c, 4_350 + kind as u32)), None).expect("an end");
        assert!(right, "{what}: its end");
        ok(&format!("{what}: its end"), &eb, &w.keys);
    }
}

// ============================================================================ the flag at the built merge and net

/// SB-8 at the engine: the built `KpfBiMerge` refuses every position under the count's flag, whatever its legs show, alone
/// with an unflagged one (either place) and with another flagged, marked or not; the same positions with the flag left out
/// (a lie: the count no script writes of a fee leg) are merged, which is what the flag closes. `KpfBiNet` refuses a
/// position with a fee leg by its legs' length.
#[test]
fn fee_flag_at_the_built_merge_and_net() {
    let w = world();
    let fee = w.fee_pos(100, 4, P10, 1_000);
    let t = w.tpl();
    let (l, s) = w.orders(t.hash(), 10, P10, 20 * KAS, 20 * KAS, 0, 0, 0);
    let plain = bilateral_match(&t, &l.s, l.value as i64, &s.s, s.value as i64, 4 * SC, P10).unwrap().position;
    // A flagged position whose last leg has no fee: the fee leg is in the chain before it, which KpfBiMerge does not open.
    let two = |mark: i64, flag: bool| Bilateral { legs: vec![fee.legs[0], plain.legs[0]], fees: vec![fee.fees[0], None], count: 2 + MARK * (mark + if flag { FEE_FLAG } else { 0 }), a_margin: fee.a_margin + plain.a_margin, b_margin: fee.b_margin + plain.b_margin, birth: merged_births(&fee, &plain), ..fee.clone() };
    let mut n = 5_000u32;
    for mark in [0i64, 1] {
        let other = |flag: bool| Bilateral { count: 1 + MARK * (mark + if flag { FEE_FLAG } else { 0 }), ..plain.clone() };
        // (The second position is shown whole, 111 bytes a leg: a fee leg there is never shown. A flag with no fee leg is
        // a lie no script writes; it shows that the flag alone refuses, in either place.)
        for (what, x1, x2, taken) in [
            ("flagged, then unflagged", two(mark, true), other(false), false),
            ("unflagged, then flagged", other(false), other(true), false),
            ("flagged and flagged", two(mark, true), other(true), false),
            ("the flag left out (a lie)", two(mark, false), other(false), true),
        ] {
            n += 10;
            let (l1, l2) = (w.at(&x1, n), w.at(&x2, n + 1));
            let shown1 = Shown { x: &x1, held: x1.pot(), landed: 6_000 };
            let shown2 = Shown { x: &x2, held: x2.pot(), landed: 6_000 };
            assert_eq!(merge_refusal(&shown1, &shown2, 7_000, false).is_none(), taken, "{what}, mark {mark}: the model");
            // What KpfBiMerge would write: the legs side by side, the margins summed, the counts summed with the first's mark.
            let out = Bilateral { legs: [x1.legs.clone(), x2.legs.clone()].concat(), fees: (0..x1.legs.len()).map(|i| x1.fee_of(i)).chain((0..x2.legs.len()).map(|i| x2.fee_of(i))).collect(), a_margin: x1.a_margin + x2.a_margin, b_margin: x1.b_margin + x2.b_margin, cooldown: 6_200, a_counter_margin: x1.a_counter_margin + x2.a_counter_margin, b_counter_margin: x1.b_counter_margin + x2.b_counter_margin, birth: merged_births(&x1, &x2), count: x1.legs_n() + x2.legs_n() + MARK * (x1.count / MARK), ..x1.clone() };
            let b = tb::bilateral_merge_as(&w.lib, &l1, &l2, &w.script("KpfBiMerge"), &out, l1.value + l2.value, 3, false, w.payer(&w.f, &[fund_at(xk(&w.f), n + 2, 7_000)])).expect("built");
            if taken {
                ok(&format!("{what}, mark {mark}: KpfBiMerge takes it"), &b, &w.keys);
            } else {
                refused_at(&format!("{what}, mark {mark}: KpfBiMerge refuses the flag"), &b, &w.keys, 2);
            }
        }
    }
    // KpfBiNet: two legs, one with a fee, flagged; shown as 111 bytes each, the position's chain is not opened.
    let y = Bilateral { legs: vec![fee.legs[0], XLeg { dir: SHORT, ..fee.legs[0] }], fees: vec![fee.fees[0], None], count: 2 + FEE_FLAG * MARK, ..fee.clone() };
    y.check().expect("by hand");
    assert!(y.net(y.pot(), 0, 1, 0, 6_000, 7_000, false).is_err(), "the model of KpfBiNet");
    let ly = w.at(&y, 6_000);
    let goes = BilateralNet::Ends { pay_a: y.a_margin, pay_b: y.b_margin };
    let b = tb::bilateral_net_as(&w.lib, &ly, &w.script("KpfBiNet"), 0, 1, 0, &goes, 2, false, w.payer(&w.f, &[fund_at(xk(&w.f), 6_001, 7_000)])).expect("built");
    refused_at("KpfBiNet shown a fee position", &b, &w.keys, 1);
}

// ============================================================================ the merge's twin

/// A position of no fee between A and B (the long A's), of `units` at `x`.
fn plain_pos(w: &W, units: i64, x: i64) -> Bilateral {
    let t = w.tpl();
    let (l, s) = w.orders(t.hash(), units, x, 20 * KAS, 20 * KAS, 0, 0, 0);
    bilateral_match(&t, &l.s, l.value as i64, &s.s, s.value as i64, units * SC, x).expect("a match of no fee").position
}

/// `KpfBiMergeHoldingFee` (docs/DESIGN-SWITCHES.md, B.4 and B.10 row 5; "As built, Part B"): a fee position and one of no
/// fee in either place, two fee positions the second turned, and a fee position with a merged one, each merged by both
/// keys: the legs side by side, each keeping its fee and its clock (the turned one's direction flipped and its fee kept,
/// so that the same key pays), the margins summed, the count with the flag. Refused at the engine: two positions with
/// no flag (KpfBiMerge's alone), one signature or none, the mask a bit off, the marks unequal, the count written
/// without the flag. A withdrawal on the merged position is answered at each row by its own script: the fee legs' by
/// the row's twin, the leg of no fee's by `KpfStmtAnswerRow`. The stack and the size are printed.
#[test]
fn fee_merge_twin() {
    let w = world();
    let mut most = BTreeMap::new();
    let fee1 = w.fee_pos(100, 4, P10, 1_000);
    let fee2 = w.fee_pos(-250, 3, P10 * 11 / 10, 2_000).turned();
    let plain = plain_pos(&w, 2, P10);
    let script = w.script("KpfBiMergeHoldingFee");
    let mut n = 7_000u32;
    let mut merged = vec![];
    for (what, x1, x2) in [("a fee position, then one of no fee", fee1.clone(), plain.clone()), ("one of no fee, then a fee position", plain.clone(), fee1.clone()), ("two fee positions, the second turned", fee1.clone(), fee2.clone())] {
        n += 10;
        let (l1, l2) = (w.at(&x1, n), w.at(&x2, n + 1));
        let (b, out) = tb::bilateral_merge_fee(&w.lib, &l1, &l2, &script, w.payer(&w.f, &[fund_at(xk(&w.f), n + 2, 7_000)])).expect("a merge of a fee position");
        let sg = ok(what, &b, &w.keys);
        let d = note(&mut most, "KpfBiMergeHoldingFee", &sg, 2);
        println!("{what}: {} bytes, storage mass {}; stack {d} of 244", sg.mass.size, sg.mass.storage);
        out.check().expect("the merged position checks");
        assert!(out.flagged() && out.legs_n() == 2, "{what}: the flag");
        // Each leg keeps its fee and its clock; the same key pays where the second was turned.
        for (i, (x, k)) in [(&x1, 0usize), (&x2, 0usize)].into_iter().enumerate() {
            let f = x.fee_of(k);
            assert_eq!(out.fee_of(i).map(|g| (g.fee, g.from)), f.map(|g| (g.fee, g.from)), "{what}: leg {i}'s fee and clock");
            if let Some(f) = f {
                let payer = if f.a_pays(&x.legs[k]) { x.a_key } else { x.b_key };
                let now = if out.fee_of(i).unwrap().a_pays(&out.legs[i]) { out.a_key } else { out.b_key };
                assert_eq!(payer, now, "{what}: the same key pays leg {i}");
            }
        }
        // Refused: the mask a bit off; one signature; none; the count written without the flag.
        refused_at(&format!("{what}: the mask a bit off"), &with_arg(&b, 2, 8, iv(x2.fee_mask() ^ 1)), &w.keys, 2);
        refused_at(&format!("{what}: B does not sign"), &with_arg(&b, 2, 12, bv(&[0; 65])), &w.keys, 2);
        refused_at(&format!("{what}: A does not sign"), &with_arg(&b, 2, 11, bv(&[0; 65])), &w.keys, 2);
        let unflagged = Bilateral { count: out.count - FEE_FLAG * MARK, ..out.clone() };
        let fb = tb::bilateral_merge_fee_as(&w.lib, &l1, &l2, &script, &unflagged, l1.value + l2.value, 3, w.payer(&w.f, &[fund_at(xk(&w.f), n + 3, 7_000)])).expect("built");
        refused_at(&format!("{what}: the count written without the flag"), &fb, &w.keys, 2);
        merged.push(out);
    }
    // Two positions of no fee: KpfBiMerge's alone, the twin refuses them.
    let p2 = plain_pos(&w, 3, P10 * 11 / 10);
    let (l1, l2) = (w.at(&plain, 7_100), w.at(&p2, 7_101));
    assert!(merge_fee_refusal(&Shown { x: &plain, held: plain.pot(), landed: 6_000 }, &Shown { x: &p2, held: p2.pot(), landed: 6_000 }, 7_000).is_some());
    let out = Bilateral::merge(&Shown { x: &plain, held: plain.pot(), landed: 6_000 }, &Shown { x: &p2, held: p2.pot(), landed: 6_000 }, 7_000, true).expect("KpfBiMerge's merge");
    let out = Bilateral { count: out.count + FEE_FLAG * MARK, ..out };
    let b = tb::bilateral_merge_fee_as(&w.lib, &l1, &l2, &script, &out, l1.value + l2.value, 3, w.payer(&w.f, &[fund_at(xk(&w.f), 7_102, 7_000)])).expect("built");
    refused_at("two positions with no flag shown to the twin", &b, &w.keys, 2);
    // The marks unequal: a marked fee position and one of no mark.
    let marked = Bilateral { count: fee1.count + MARK, ..fee1.clone() };
    marked.check().expect("marked by hand");
    let (l1, l2) = (w.at(&marked, 7_110), w.at(&plain, 7_111));
    assert!(merge_fee_refusal(&Shown { x: &marked, held: marked.pot(), landed: 6_000 }, &Shown { x: &plain, held: plain.pot(), landed: 6_000 }, 7_000).is_some());
    let forged = Bilateral { legs: [marked.legs.clone(), plain.legs.clone()].concat(), fees: vec![marked.fees[0], None], count: 2 + MARK * 3, ..merged[0].clone() };
    let b = tb::bilateral_merge_fee_as(&w.lib, &l1, &l2, &script, &forged, l1.value + l2.value, 3, w.payer(&w.f, &[fund_at(xk(&w.f), 7_112, 7_000)])).expect("built");
    refused_at("marks unequal", &b, &w.keys, 2);
    // A fee position and a position the twin merged: three legs, the flag kept.
    let three_in = merged[2].clone();
    let (l1, l2) = (w.at(&three_in, 7_120), w.at(&plain, 7_121));
    let (b, three) = tb::bilateral_merge_fee(&w.lib, &l1, &l2, &script, w.payer(&w.f, &[fund_at(xk(&w.f), 7_122, 7_000)])).expect("a third leg");
    // (Each side's birth from the position where that side's time is later, the first's on a tie, and its time 2 more:
    // both sign. docs/DESIGN-LAYOUT-W3.md, "As built, build BIRTH"; a byte off refused.)
    let o = if (plain.a_key, plain.b_key) == (three_in.a_key, three_in.b_key) { plain.clone() } else { plain.turned() };
    let pick = |x: i64, y: i64, a: Birth, b: Birth| if y > x { b } else { a };
    assert_eq!(three.birth, [pick(three_in.a_cooldown, o.a_cooldown, three_in.birth[0], o.birth[0]), pick(three_in.b_cooldown, o.b_cooldown, three_in.birth[1], o.birth[1])], "KpfBiMergeHoldingFee: each side's birth from the later");
    assert_eq!((three.a_cooldown, three.b_cooldown), (later_time(three_in.a_cooldown, o.a_cooldown) + 2, later_time(three_in.b_cooldown, o.b_cooldown) + 2), "KpfBiMergeHoldingFee: both sign, each side's time 2 more");
    let mut bad = three.birth;
    bad[1][1] ^= 1;
    refused_at("KpfBiMergeHoldingFee: the birth a byte off", &set_spk(&w, &b, 0, &Bilateral { birth: bad, ..three.clone() }.hash()), &w.keys, 2);
    let sg = ok("a merged fee position and one of no fee", &b, &w.keys);
    note(&mut most, "KpfBiMergeHoldingFee", &sg, 2);
    three.check().expect("three legs");
    assert_eq!((three.legs_n(), three.flagged(), three.fee_mask()), (3, true, 0b011));
    // A withdrawal on it, each row answered by its own script: the fee legs' by the twin, the last by KpfStmtAnswerRow.
    let pos = w.at(&three, 7_200);
    let c = P10 * 104 / 100;
    let (sb, st, tk) = tb::bilateral_withdraw(&w.lib, &pos, &w.script("KpfBiState"), SIDE_A, KAS, &[c, c, c], T0, w.payer(&w.a, &coin(&w.a, 7_201))).expect("a withdrawal on three legs");
    ok("stated", &sb, &w.keys);
    let s = w.stated(&pos, &st, &tk.said());
    let on = three.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0);
    for at in [1i64, 3, 5] {
        let q = w.pointed(&s, at, 7_210 + at as u32);
        let i = ((at + 1) / 2) as usize;
        let prev = on.chain_before(i - 1);
        let (b, right) = if on.fee_of(i - 1).is_some() {
            row_twin(&w, &q, &on, &tk, at, &prev, None, 7_220 + at as u32).expect("a fee row")
        } else {
            tb::bilateral_answer_row(&w.lib, &q, &tk, at, &prev, &on.legs[i - 1], &w.script("KpfStmtAnswerRow"), xk(&w.c), w.payer(&w.c, &coin(&w.c, 7_230)), None).expect("a row of no fee")
        };
        assert!(right, "the row {i}");
        ok(&format!("the row {i} of three answered right"), &b, &w.keys);
    }
    println!("the most stack of these runs, of 244: {most:?}; KpfBiMergeHoldingFee {} bytes, KpfBiMerge {}", code_of("KpfBiMergeHoldingFee").unwrap().len(), code_of("KpfBiMerge").unwrap().len());
}
