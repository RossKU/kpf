//! Review IR13-11, the price band (docs/DESIGN-PRICE-BAND.md, option B; "As built, build BAND"). A price note carries
//! the least and the most price its attest includes; an answer of a stated price judges RIGHT against the band's narrow
//! ends and WRONG against its wide ends, so a price is right where it is right against every price the note includes
//! and wrong where it is wrong against every one. Every transaction is built by the library's builders, signed and run
//! in the rusty-kaspa engine (`verify::verify`); a refusal is a built transaction a test changed, or a verdict forced on
//! the builder. "Today" is the rule the scripts had before the band, read by the model (`thin::price_right_stated` at the
//! note's `p`): what a note's writer passed.
//!
//! The world: the testnet's three members (30, 22 and 15 KAS, a quorum of 45: every quorum includes the member of 30),
//! a spread of 10 basis points (12 in test 2), a tolerance g of 50; `T` = 10 KAS a unit.

use std::cell::RefCell;

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_build::{self as tb, bilateral_lib_genesis, bilateral_lib_scripts};
use kpf_protocol::cite;
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::{blake2b, equivocation, sign_price, Attestation, Committee, CommitteeParams, EpochTable, Member, SignedPrice, EMPTY_TABLE, NO_HOLDS};
use kpf_protocol::committee_build::{self as cb, COMMITTEE_CARRIER};
use kpf_protocol::cross::{XTerms, SIDE_A};
use kpf_protocol::either::*;
use kpf_protocol::either_build::{self as eb, Behind};
use kpf_protocol::oracle_build::{OBuilt, OLive, OPlan, OSigned};
use kpf_protocol::reserve::Reserve;
use kpf_protocol::state::{sm8, LONG, SHORT};
use kpf_protocol::thin::{price_right_stated, price_verdict, stater_favours_up, windows_verdict, Note, P_PRICE};
use kpf_protocol::thin_build::{self as thb, hash_spk, Anchor, Cited, LibScript, Payer};
use kpf_protocol::tx::{bv, iv, Arg, KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
/// 10 KAS a unit: the members' price where they sign one.
const T: i64 = 1_000_000_000;
const T0: i64 = 6_500;
const LANDED: u64 = 6_510;
const DISPUTED: u64 = 6_520;
const PERIOD: i64 = 600;
const LATE: i64 = 100;
const G: i64 = 50;
const S: i64 = 10;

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
fn coin(who: &Keypair, n: u32) -> Vec<KeyUtxo> {
    vec![fund_at(xk(who), n, 6_000)]
}
fn terms() -> XTerms {
    XTerms { term: 6_048_000, mmr_bps: 500, g_bps: G, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: LATE, quiet_daa: 20 }
}

struct W {
    a: Keypair,
    b: Keypair,
    c: Keypair,
    f: Keypair,
    w: Keypair,
    /// Members 0 to 2 are the testnet's three (30, 22 and 15 KAS); 3 to 17 the fifteen of test 6.
    members: Vec<Keypair>,
    keys: KeySet,
    lib: [u8; 32],
    scripts: Vec<LibScript>,
    oid: Hash,
    cid: Hash,
    market: CMarket,
    /// A second market of the same committee (test 10).
    market2: CMarket,
    table: OLive<EpochTable>,
    chain: RefCell<Vec<(Hash, Hash)>>,
    most: RefCell<std::collections::BTreeMap<&'static str, usize>>,
}

impl W {
    fn script(&self, name: &str) -> LibScript {
        kpf_protocol::split::any(&self.scripts, name).unwrap_or_else(|| panic!("{name}"))
    }
    fn takes(&self) -> (LibScript, LibScript) {
        let v: Vec<&LibScript> = self.scripts.iter().filter(|s| s.s == "KpfResTakeLeg").collect();
        (v[0].clone(), v[1].clone())
    }
    fn payer<'a>(&self, who: &Keypair, funds: &'a [KeyUtxo]) -> Payer<'a> {
        Payer { funds, change_to: xk(who), rate: MIN_FEE_RATE }
    }
    fn tpl(&self) -> BilateralTerms {
        BilateralTerms { t: terms(), market: self.market.id(), committee: self.market.committee_id, scale: SC, price_max: self.market.p.price_max, dispute_period: PERIOD, bond_bps: 1_000 }
    }
    fn who_of(&self, key: &[u8; 32]) -> &Keypair {
        [&self.a, &self.b, &self.c, &self.f, &self.w].into_iter().find(|k| xk(k) == *key).expect("a key of the world")
    }
    fn note_stack(&self, name: &'static str, sg: &OSigned, i: usize) {
        let (failed, d) = deepest(sg, i, &self.chain.borrow());
        assert!(!failed && d < 244, "{name}: {d}");
        let mut m = self.most.borrow_mut();
        let e = m.entry(name).or_insert(0);
        *e = (*e).max(d);
    }
    /// A of 183 bytes: A long 10 units at 10 KAS against B, 20 KAS of margin a side, as a match writes it.
    fn base(&self) -> OLive<Bilateral> {
        let t = self.tpl();
        let l = BilateralOrder { tpl: t.hash(), owner: xk(&self.a), direction: LONG, left: 10 * SC, price: T, margin: 20 * KAS, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
        let s = BilateralOrder { owner: xk(&self.b), direction: SHORT, ..l };
        let x = bilateral_match(&t, &l, 20 * KAS, &s, 20 * KAS, 10 * SC, T).expect("the model's match").position;
        OLive { value: x.pot() as u64, s: x, id: Some(self.oid), op: op(301), daa: 6_000 }
    }
    fn stated(&self, position: &OLive<Bilateral>, st: &Statement, said: &[u8], n: u32) -> OLive<Statement> {
        let who = self.who_of(&st.stater_key);
        let b = tb::bilateral_state(&self.lib, position, &self.script("KpfBiState"), st, said, self.payer(who, &coin(who, n))).expect("a statement");
        let s = ok("a statement", &b, &self.keys);
        nth(&s, 0, *st, LANDED)
    }
    fn pointed(&self, st: &OLive<Statement>, point: i64, n: u32) -> OLive<Pointed> {
        let (b, q) = tb::bilateral_point(&self.lib, st, &self.script("KpfStmtDisputePoint"), xk(&self.w), point, self.payer(&self.w, &coin(&self.w, n))).expect("a dispute");
        let s = ok("a dispute", &b, &self.keys);
        nth(&s, 0, q, DISPUTED)
    }
    /// The members `who` (their places in `table`) signing the prices given for `T0` of `market`: an attestation of `p`,
    /// whether or not the epoch table takes it.
    fn att(&self, table: &OLive<EpochTable>, market: &CMarket, who: &[(usize, i64)], p: i64) -> Attestation {
        let signed: Vec<(usize, SignedPrice)> = who.iter().map(|(i, x)| (*i, self.signed(*i, market, *x))).collect();
        Attestation::of(&table.s, &market.id(), T0, p, &signed)
    }
    fn signed(&self, i: usize, market: &CMarket, x: i64) -> SignedPrice {
        sign_price(&self.members[i], &self.cid.as_bytes(), &market.id(), T0, x)
    }
    /// The note of `att` written beside `table` with the band `band` (the attestation's own where `None`), and run.
    fn write(&self, table: &OLive<EpochTable>, att: &Attestation, band: Option<(i64, i64)>, n: u32) -> Result<(OSigned, Note), No> {
        let funds = vec![fund_at(xk(&self.f), n, 6_000)];
        let built = match band {
            None => thb::price_write(&self.lib, &self.script("KpfPriceWrite"), (table, att), xk(&self.f), self.payer(&self.f, &funds)),
            Some(b) => thb::price_write_band(&self.lib, &self.script("KpfPriceWrite"), (table, att), xk(&self.f), b, self.payer(&self.f, &funds)),
        };
        let (b, note) = built.map_err(|e| No::Builder(e.to_string()))?;
        let sg = run(&b, &self.keys)?;
        self.note_stack("KpfPriceWrite", &sg, 1);
        Ok((sg, note))
    }
    /// The citation of the note `note` written by `sg`, accepted by a chain block of the chain view.
    fn cite(&self, sg: &OSigned, note: Note) -> Cited {
        let s = sg;
        let h = |k: u64| Hash::from_bytes(blake2b(&[&s.tx.id().as_bytes()[..], &k.to_le_bytes()].concat()));
        let lane: Vec<(Hash, u16, u32)> = (0..5).map(|k| (if k == 3 { s.tx.id() } else { h(k) }, 1u16, k as u32 + 1)).collect();
        let (_, activity_path) = cite::merkle(&cite::activity_leaves(&lane), 3);
        let wit = cite::Witness { block: h(100), merge_idx: 4, activity_path, lane_key: cite::native_lane_key(), parent_ref: h(101), context: cite::context(1_700_000_000_000, 6_600, 6_500), blue_score: 6_500, lanes_path: vec![(h(102), false), (h(103), true)], inactivity_shortcut: h(104), payload_and_ctx: h(105), parent_commitment: h(106) };
        self.chain.borrow_mut().push((wit.block, wit.commitment(&s.tx.id(), 1)));
        kpf_protocol::verify::set_chain_view(self.chain.borrow().clone());
        Cited::of(&s.tx, &self.lib, note, wit).expect("a citation")
    }
    /// A note of `att` (its own band), written and cited.
    fn noted(&self, table: &OLive<EpochTable>, att: &Attestation, n: u32) -> Cited {
        let (sg, note) = self.write(table, att, None, n).unwrap_or_else(|e| panic!("the note of p {}: {e:?}", att.p));
        self.cite(&sg, note)
    }
}

fn world() -> W {
    let (a, b, c, f, w) = (kp(1), kp(2), kp(3), kp(9), kp(5));
    let members: Vec<Keypair> = (0..18u8).map(|i| kp(101 + i)).collect();
    let mut keys = KeySet::new();
    for k in [&a, &b, &c, &f, &w] {
        keys.add_keypair(*k);
    }
    for k in &members {
        keys.add_keypair(*k);
    }
    let cid = Hash::from_bytes([0x53; 32]);
    let market = CMarket::testnet(cid.as_bytes(), [0xc0; 32]);
    let market2 = CMarket::testnet(cid.as_bytes(), [0xc1; 32]);
    assert_ne!(market.id(), market2.id());
    let rp = CommitteeParams::testnet();
    assert_eq!((rp.spread_bps, rp.quorum_bps, market.p.g_bps), (S, 6_700, G), "the testnet's terms");
    let mut table = EMPTY_TABLE;
    for (i, wt) in [30i64, 22, 15].iter().enumerate() {
        table[i] = Member { key: xk(&members[i]), weight: wt * KAS };
    }
    let table = OLive { s: EpochTable { members: table, total: 67 * KAS, from: 6_000, until: 9_000, quorum_bps: rp.quorum_bps, spread_bps: rp.spread_bps, pay: [0; 32] }, value: KAS as u64, id: Some(cid), op: op(20), daa: 6_000 };
    let funds = vec![KeyUtxo { amount: 2_000 * KAS as u64, ..fund_at(xk(&f), 1, 6_000) }];
    let (g, lib) = bilateral_lib_genesis(1, 13 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = bilateral_lib_scripts(&gs.tx, 6_000);
    W { a, b, c, f, w, members, keys, lib, scripts, oid: Hash::from_bytes([0x52; 32]), cid, market, market2, table, chain: RefCell::new(vec![]), most: RefCell::new(Default::default()) }
}

fn nth<T>(sg: &OSigned, i: usize, s: T, daa: u64) -> OLive<T> {
    let o = &sg.tx.outputs[i];
    OLive { s, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: i as u32 }, daa }
}
fn find<T>(w: &W, sg: &OSigned, h: &[u8; 32], s: T, daa: u64) -> OLive<T> {
    let spk = hash_spk(&w.lib, h);
    let i = sg.tx.outputs.iter().position(|o| o.script_public_key == spk).expect("the object is written");
    nth(sg, i, s, daa)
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
            assert!(tx.is_empty(), "{what}: refused for a reason that is no script's: {tx:?}");
            assert!(inputs.contains(&i), "{what}: refused, but not by input {i}: {inputs:?}");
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

/// The deepest the engine's stack goes running input `i` of `sg` (as `either_engine.rs` reads it), and whether it failed.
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
/// The chain blocks a citation's input may read the commitment of, as `verify::set_chain_view` gives them.
struct View<'a>(&'a [(Hash, Hash)]);
impl kaspa_txscript::SeqCommitAccessor for View<'_> {
    fn is_chain_ancestor_from_pov(&self, block_hash: Hash) -> Option<bool> {
        Some(self.0.iter().any(|(b, _)| *b == block_hash))
    }
    fn seq_commitment_within_depth(&self, block_hash: Hash) -> Option<Hash> {
        self.0.iter().find(|(b, _)| *b == block_hash).map(|(_, c)| *c)
    }
}
fn deepest(sg: &OSigned, i: usize, chain: &[(Hash, Hash)]) -> (bool, usize) {
    use kaspa_consensus_core::hashing::sighash::SigHashReusedValuesUnsync;
    use kaspa_txscript::{caches::Cache, covenants::CovenantsContext, EngineCtx, EngineFlags, TxScriptEngine};
    let view = View(chain);
    let populated = kaspa_consensus_core::tx::PopulatedTransaction::new(&sg.tx, sg.entries.clone());
    let cov = CovenantsContext::from_tx(&populated).expect("the covenant context");
    let reused = SigHashReusedValuesUnsync::new();
    let cache = Cache::new(10_000);
    let mut log = Log::default();
    let failed = {
        let mut vm = TxScriptEngine::from_transaction_input_with_script_units_limit(&populated, &sg.tx.inputs[i], i, &sg.entries[i], EngineCtx::new(&cache).with_reused(&reused).with_covenants_ctx(&cov).with_seq_commit_accessor_opt(Some(&view)), EngineFlags { sigop_script_units: 0u64.into() }, u64::MAX.into())
            .with_opcode_execution_log_buffer(&mut log);
        vm.execute().is_err()
    };
    (failed, log.deepest)
}

// ---------------------------------------------------------------- the two forms, a price disputed

/// A price point disputed, on one of the two live forms: the object, the position as the statement binds it, the trace,
/// and its form (`true`: the 249 form).
struct Disputed {
    q: OLive<Pointed>,
    on183: Option<Bilateral>,
    on249: Option<Either>,
    tk: PosWithdraw,
}

impl Disputed {
    /// The answer of its price with the citation `c`, the verdict forced (`Some`) or the builder's (`None`); run. The
    /// answer's script is input 1 and the citation input 2.
    fn answer(&self, w: &W, c: &Cited, verdict: Option<bool>, n: u32) -> Result<(OBuilt, bool), String> {
        let f = coin(&w.c, n);
        let cite = (&w.script("KpfPriceCite"), c);
        match (&self.on183, &self.on249) {
            (Some(on), _) => {
                let name = if on.fee_of((self.q.s.point / 2 - 1) as usize).is_some() { "KpfBiAnswerPriceHoldingFee" } else { "KpfBiAnswerPrice" };
                tb::bilateral_answer_price(&w.lib, &self.q, on, &self.tk, &w.script(name), cite, xk(&w.c), w.payer(&w.c, &f), verdict).map_err(|e| e.to_string())
            }
            (_, Some(on)) => eb::answer_price_behind(&w.lib, &self.q, on, &self.tk, &w.script(eb::price_twin_of(on, (self.q.s.point / 2 - 1) as usize)), cite, xk(&w.c), w.payer(&w.c, &f), verdict).map_err(|e| e.to_string()),
            _ => unreachable!(),
        }
    }
    /// Whether the answer of `verdict` with `c` is taken at the engine (and, where taken, its stack noted).
    fn taken(&self, w: &W, c: &Cited, verdict: bool, n: u32) -> bool {
        let (b, _) = self.answer(w, c, Some(verdict), n).expect("built");
        self.ran(w, &b)
    }
    /// `taken`, the answer built with the citation `own` and its citing input then shown `other` (a citation the builder
    /// refuses: of another market).
    fn taken_citing(&self, w: &W, own: &Cited, other: &Cited, verdict: bool, n: u32) -> bool {
        let (mut b, _) = self.answer(w, own, Some(verdict), n).expect("built");
        let alone = thb::cite_probe(&w.lib, &w.script("KpfPriceCite"), other, true, w.payer(&w.f, &coin(&w.f, n))).expect("a citation alone");
        let OPlan::Contract { args, .. } = &alone.plans[0] else { panic!("the citation's plan") };
        match &mut b.plans[2] {
            OPlan::Contract { args: a, entry, .. } if *entry == "cite" => *a = args.clone(),
            _ => panic!("input 2 is not the citation"),
        }
        self.ran(w, &b)
    }
    fn ran(&self, w: &W, b: &OBuilt) -> bool {
        match run(b, &w.keys) {
            Ok(sg) => {
                let name = match (&self.on183, &self.on249) {
                    (Some(_), _) => "KpfBiAnswerPrice",
                    (_, Some(on)) => eb::price_twin_of(on, 0),
                    _ => unreachable!(),
                };
                w.note_stack(name, &sg, 1);
                w.note_stack("KpfPriceCite", &sg, 2);
                true
            }
            Err(No::Engine(inputs, tx)) => {
                assert!(tx.is_empty() && inputs == vec![1], "an answer refused, but not by the answer's script alone: {inputs:?} {tx:?}");
                false
            }
            Err(e) => panic!("{e:?}"),
        }
    }
    fn leg(&self) -> kpf_protocol::cross::XLeg {
        let i = (self.q.s.point / 2 - 1) as usize;
        match (&self.on183, &self.on249) {
            (Some(on), _) => on.legs[i],
            (_, Some(on)) => on.x.legs[i],
            _ => unreachable!(),
        }
    }
    fn up(&self) -> Option<bool> {
        let l = self.leg();
        match (&self.on183, &self.on249) {
            (Some(on), _) => stater_favours_up(&self.q.s.st.stater_key, &on.a_key, &on.b_key, &l),
            (_, Some(on)) => stater_favours_up(&self.q.s.st.stater_key, &on.x.a_key, &on.x.b_key, &l),
            _ => unreachable!(),
        }
    }
    fn a(&self) -> i64 {
        self.tk.rows[(self.q.s.point / 2 - 1) as usize].a
    }
}

/// On the 183 form: A (long) closes at `a`, W disputes its price (point 2).
fn close_183(w: &W, a: i64, n: u32) -> Disputed {
    let pos = w.base();
    let (st, tk, _) = pos.s.leave(SIDE_A, &[a], T0, pos.value as i64).expect("A's close");
    let s = w.stated(&pos, &st, &tk.said(), n);
    let q = w.pointed(&s, 2, n + 1);
    Disputed { q, on183: Some(pos.s.bound(KIND_POSITION_CLOSE, SIDE_A, T0)), on249: None, tk }
}

/// On the 249 form: B (long, the position's side A, in the position) closes at `a` against A behind its reserve; W
/// disputes its price (point 2): the trial's case of the paper's 4.6 (`KpfBiAnswerPriceBehind`).
fn close_249(w: &W, a: i64, n: u32) -> Disputed {
    let pos = a_behind(w, n);
    let script = w.script(pos.s.named("KpfBiStateBehind"));
    let (b, st, tk, _) = eb::end_behind_at(&w.lib, &pos, &script, KIND_POSITION_CLOSE, SIDE_A, &[a], T0, w.payer(&w.b, &coin(&w.b, n + 10))).expect("B's close");
    let live = nth(&ok("B's close", &b, &w.keys), 0, st, LANDED);
    let q = w.pointed(&live, 2, n + 11);
    Disputed { q, on183: None, on249: Some(pos.s.bound(KIND_POSITION_CLOSE, SIDE_A, T0)), tk }
}

fn open(w: &W, owner: &Keypair, held: i64, n: u32) -> (OLive<Reserve>, [u8; 32]) {
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let (b, r) = eb::reserve_open_bilateral(&w.lib, &anchor, &w.script("KpfResOpenBilateral"), terms(), w.tpl().committee, xk(owner), held, 1_000, w.payer(owner, &coin(owner, n))).expect("an opening");
    let sg = ok("a reserve opened", &b, &w.keys);
    (find(w, &sg, &r.hash(), r, 6_000), thb::reserve_seed(&anchor))
}

thread_local! {
    static TERMS: RefCell<std::collections::HashMap<[u8; 32], Vec<u8>>> = RefCell::new(Default::default());
}
fn known(b: Vec<u8>) -> [u8; 32] {
    let h = blake2b(&b);
    TERMS.with(|m| m.borrow_mut().insert(h, b));
    h
}
fn shown(h: &[u8; 32]) -> Vec<u8> {
    TERMS.with(|m| m.borrow().get(h).cloned()).unwrap_or_else(|| h.to_vec())
}
fn order(w: &W, owner: &Keypair, r: Option<&OLive<Reserve>>, way: i64, units: i64, limit: i64, margin: i64) -> EitherOrder {
    EitherOrder { tpl: known(w.tpl().bytes()), owner: xk(owner), sid: r.map(|o| o.s.sid).unwrap_or(NONE), direction: way + TAKES_BEHIND, left: units, price: limit, margin: if r.is_some() { margin.max(BEHIND_LEAST) } else { margin }, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] }
}
fn place(w: &W, o: &EitherOrder, n: u32) -> OLive<EitherOrder> {
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let who = w.who_of(&o.owner);
    let b = eb::place_behind(&w.lib, &anchor, &w.script("KpfOrderPlace"), o, &shown(&o.tpl), w.payer(who, &coin(who, n))).expect("a placement");
    let sg = ok("an order placed", &b, &w.keys);
    find(w, &sg, &o.hash(), *o, 6_000)
}
/// A behind its reserve of 300 KAS, short 10 at 10 (the position's side B), against B long in the position with 20 KAS
/// (its side A).
fn a_behind(w: &W, k: u32) -> OLive<Either> {
    let n = 10 * SC;
    let (ra, seed) = open(w, &w.a, 300 * KAS, k);
    let long = place(w, &order(w, &w.b, None, 1, n, T, 20 * KAS), k + 1);
    let short = place(w, &order(w, &w.a, Some(&ra), 2, n, T, 0), k + 2);
    let (t1, _) = w.takes();
    let bb = Behind { reserve: &ra, seed, row: 0, take: &t1 };
    let (bt, mb) = eb::match_behind(&w.lib, &w.tpl(), &long, &short, None, Some(&bb), &w.script("KpfOrderMatchBehind"), n, T, w.payer(&w.f, &coin(&w.f, k + 3))).expect("a match");
    let sg = ok("a match", &bt, &w.keys);
    find(w, &sg, &mb.m.position.hash(), mb.m.position.clone(), 6_000)
}

/// The members apart: 30 KAS at +7.77 bp, 22 at the middle post, 15 at -7.77 (the paper's 4.6).
const APART: [i64; 3] = [1_000_777_000, T, 999_223_000];

// ---------------------------------------------------------------- 0. the rule at the engine (the paper's 4.6)

/// The paper's table of 4.6 at the engine, on both live forms (`KpfBiAnswerPrice`, and `KpfBiAnswerPriceBehind` as the
/// trial ran it): a stater whose favour is a higher price closes at the price given, a stranger disputes it, and every
/// note the epoch table takes answers it both ways. "Today" is the rule before the band at the note's `p`. With the band
/// no note proves a price both ways: the liar's own note at the edge proves its +20.02 bp WRONG, the griefer's note
/// proves the honest +5 bp RIGHT, and with the members apart the stater at +10.00 bp is proved RIGHT by its window and
/// neither way by the widest note or the griefer's.
#[test]
fn ir1311_0_the_rule_at_the_engine() {
    let w = world();
    let one = |p: i64| w.att(&w.table, &w.market, &[(0, T), (1, T), (2, T)], p);
    let apart = |who: &[usize], p: i64| w.att(&w.table, &w.market, &who.iter().map(|i| (*i, APART[*i])).collect::<Vec<_>>(), p);
    // (note, its p, the price stated, today's RIGHT, today's WRONG, RIGHT with the band, WRONG with the band)
    let liar = 1_001_001_001;
    let griefer = 999_001_000;
    let rows: Vec<(&str, Attestation, i64, (bool, bool), (bool, bool))> = vec![
        ("members at 10; the liar's note at the edge", one(liar), 1_002_002_002, (true, false), (false, true)),
        ("members at 10; the honest note", one(T), 1_002_002_002, (false, true), (false, true)),
        ("members at 10; the honest note, +10.00 bp", one(T), 1_001_000_000, (true, false), (true, false)),
        ("members at 10; the honest note, +10.00 bp and a sompi", one(T), 1_001_000_001, (false, true), (false, true)),
        ("members at 10; the griefer's note at the other edge, +5.00 bp", one(griefer), 1_000_500_000, (false, true), (true, false)),
        ("apart; the window {30, 22} at the liar's p, +10.00 bp", apart(&[0, 1], liar), 1_001_000_000, (true, false), (true, false)),
        ("apart; the window {30, 22}, +20.02 bp", apart(&[0, 1], liar), 1_002_002_002, (true, false), (false, true)),
        ("apart; the widest {all} at p = T, +10.00 bp", apart(&[0, 1, 2], T), 1_001_000_000, (true, false), (false, false)),
        ("apart; the griefer's {30, 15} at its lowest p, +10.00 bp", apart(&[0, 2], 999_777_223), 1_001_000_000, (false, true), (false, false)),
        ("apart; the widest, +17.79 bp", apart(&[0, 1, 2], T), 1_001_779_000, (false, true), (false, true)),
    ];
    let mut n = 1_000u32;
    for (form, close) in [("the 183 form", close_183 as fn(&W, i64, u32) -> Disputed), ("the 249 form", close_249)] {
        for (what, att, a, today, band) in &rows {
            assert!(att.check(&w.table.s, &w.cid.as_bytes(), T0).is_ok(), "{what}: a note the epoch table takes");
            let c = w.noted(&w.table, att, n);
            let d = close(&w, *a, n + 20);
            n += 40;
            let (l, up) = (d.leg(), d.up());
            assert_eq!(up, Some(true), "{form}: a higher price favours the stater");
            let old = price_right_stated(&l, *a, att.p, G, S, up);
            assert_eq!((old, !old), *today, "{form}, {what}: today's rule at the note's p");
            let (lo, hi) = att.band().unwrap();
            let v = price_verdict(&l, *a, lo, hi, G, S, up);
            assert_eq!((v == Some(true), v == Some(false)), *band, "{form}, {what}: the model's verdict");
            let right = d.taken(&w, &c, true, n + 30);
            let wrong = d.taken(&w, &c, false, n + 31);
            assert_eq!((right, wrong), *band, "{form}, {what}: RIGHT and WRONG at the engine");
            // (The builder's own verdict is the band's, and a note that proves neither builds no answer.)
            match d.answer(&w, &c, None, n + 32) {
                Ok((_, r)) => assert_eq!(Some(r), v, "{form}, {what}: the builder's verdict"),
                Err(e) => assert!(v.is_none() && e.contains("proves neither verdict"), "{form}, {what}: {e}"),
            }
        }
    }
}

// ---------------------------------------------------------------- 1 to 4: the liar and the griefer

/// A liar writes its own note at the edge. Three members post 10 KAS; A (long) closes at 10.02002002 (+20.02 bp); W
/// disputes; A writes a note at `p = 1,001,001,001` (each post within the spread of it, the table takes it) and answers
/// RIGHT. Today that note passed it; with the band its band is `[10, 10]`: RIGHT refused, and WRONG with the same note
/// taken, A's bond lost (half to whoever answered).
#[test]
fn ir1311_1_a_liar_writes_its_own_note_at_the_edge() {
    let w = world();
    let p = 1_001_001_001;
    let att = w.att(&w.table, &w.market, &[(0, T), (1, T), (2, T)], p);
    assert!(att.check(&w.table.s, &w.cid.as_bytes(), T0).is_ok(), "the liar's note is one the epoch table takes");
    assert_eq!(att.band(), Some((T, T)));
    let c = w.noted(&w.table, &att, 1_100);
    let d = close_183(&w, 1_002_002_002, 1_110);
    assert!(price_right_stated(&d.leg(), d.a(), p, G, S, Some(true)), "today: RIGHT by the liar's note");
    assert!(!d.taken(&w, &c, true, 1_120), "RIGHT by the liar's own note");
    let (b, r) = d.answer(&w, &c, None, 1_121).expect("WRONG");
    assert!(!r);
    let sg = ok("WRONG by the liar's own note", &b, &w.keys);
    let m = sg.tx.outputs.len() - 1;
    assert_eq!(sg.tx.outputs[0].script_public_key, hash_spk(&w.lib, &d.q.s.st.position), "the position again");
    assert_eq!((sg.tx.outputs[m].value as i64, sg.tx.outputs[m - 1].value as i64), (d.q.s.st.bond / 2, d.q.s.st.bond), "half A's bond to whoever answered, W's bond back");
}

/// The same at a committee of spread 12 and g 50 (the most a citation carries: 12 x 4 = 48 <= 50): the liar's note at
/// `p = 1,001,201,441` and +24.03 bp, today RIGHT, refused; at +12.00 bp (the spread above the members' price) RIGHT,
/// and a sompi more refused (WRONG taken).
#[test]
fn ir1311_2_a_liar_at_the_most_spread() {
    let w = world();
    let t12 = OLive { s: EpochTable { spread_bps: 12, ..w.table.s }, op: op(21), ..w.table.clone() };
    let p = 1_001_201_441;
    let att = w.att(&t12, &w.market, &[(0, T), (1, T), (2, T)], p);
    assert!(att.check(&t12.s, &w.cid.as_bytes(), T0).is_ok() && att.clone().claiming(p + 1).check(&t12.s, &w.cid.as_bytes(), T0).is_err(), "the edge of spread 12");
    let c = w.noted(&t12, &att, 1_200);
    assert_eq!(c.note.spread_bps, 12);
    let liar = p * 10_012 / 10_000;
    assert_eq!(liar, 1_002_402_882, "+24.03 bp");
    let d = close_183(&w, liar, 1_210);
    assert!(price_right_stated(&d.leg(), liar, p, G, 12, Some(true)), "today: RIGHT");
    assert!(!d.taken(&w, &c, true, 1_220) && d.taken(&w, &c, false, 1_221), "the liar's +24.03 bp: RIGHT refused, WRONG taken");
    let at12 = T * 10_012 / 10_000;
    let d = close_183(&w, at12, 1_230);
    assert!(d.taken(&w, &c, true, 1_240) && !d.taken(&w, &c, false, 1_241), "+12.00 bp: RIGHT");
    let d = close_183(&w, at12 + 1, 1_250);
    assert!(!d.taken(&w, &c, true, 1_260) && d.taken(&w, &c, false, 1_261), "+12.00 bp and a sompi: WRONG");
}

/// A griefer writes its own note at the other edge. A's honest close at 10.005 KAS (+5 bp, within the spread); W
/// disputes it and writes a note at `p = 999,001,000`, whose `hi` was 1,000,000,001: today WRONG, A's bond lost. With the
/// band its WRONG is refused, and A's RIGHT is taken with that note and with the honest one.
#[test]
fn ir1311_3_a_griefer_writes_its_own_note_at_the_other_edge() {
    let w = world();
    let p = 999_001_000;
    let att = w.att(&w.table, &w.market, &[(0, T), (1, T), (2, T)], p);
    assert!(att.check(&w.table.s, &w.cid.as_bytes(), T0).is_ok() && att.clone().claiming(p - 1).check(&w.table.s, &w.cid.as_bytes(), T0).is_err(), "the other edge");
    let griefer = w.noted(&w.table, &att, 1_300);
    let honest = w.noted(&w.table, &w.att(&w.table, &w.market, &[(0, T), (1, T), (2, T)], T), 1_301);
    let d = close_183(&w, 1_000_500_000, 1_310);
    assert!(!price_right_stated(&d.leg(), d.a(), p, G, S, Some(true)), "today: WRONG by the griefer's note");
    assert!(!d.taken(&w, &griefer, false, 1_320), "the griefer's WRONG");
    assert!(d.taken(&w, &griefer, true, 1_321) && d.taken(&w, &honest, true, 1_322), "A's RIGHT, with either note");
}

/// A stater that is neither side's key (C) closes A's side at the posts + 5 bp and - 5 bp: it is held to the spread on
/// both sides (`up` of neither). A griefer's note at each edge made each WRONG today; with the band each is RIGHT by
/// both notes, and WRONG is refused by both. (The statement is shown to the answer as stated; the dispute object is
/// written by hand, as a statement through a side's exit note would leave it.)
#[test]
fn ir1311_4_a_strangers_close_held_on_both_sides() {
    let w = world();
    let low = w.noted(&w.table, &w.att(&w.table, &w.market, &[(0, T), (1, T), (2, T)], 999_001_000), 1_400);
    let high = w.noted(&w.table, &w.att(&w.table, &w.market, &[(0, T), (1, T), (2, T)], 1_001_001_001), 1_401);
    let pos = w.base();
    let mut n = 1_410u32;
    for a in [1_000_500_000, 999_500_000] {
        let (st, tk, _) = pos.s.leave(SIDE_A, &[a], T0, pos.value as i64).expect("a close");
        let st = Statement { stater_key: xk(&w.c), ..st };
        let q = OLive { s: Pointed { st, disputer: xk(&w.w), point: 2 }, value: pos.value + 2 * st.bond as u64, id: Some(w.oid), op: op(n), daa: DISPUTED };
        let d = Disputed { q, on183: Some(pos.s.bound(KIND_POSITION_CLOSE, SIDE_A, T0)), on249: None, tk };
        assert_eq!(d.up(), None, "a stater of neither side");
        let today = [(999_001_000, &low), (1_001_001_001, &high)].iter().filter(|(p, _)| !price_right_stated(&d.leg(), a, *p, G, S, None)).count();
        assert_eq!(today, 1, "{a}: today one griefer's note made it WRONG");
        for c in [&low, &high] {
            assert!(d.taken(&w, c, true, n + 1) && !d.taken(&w, c, false, n + 2), "{a}: RIGHT by the note at {}, WRONG refused", c.note.price);
        }
        n += 10;
    }
}

// ---------------------------------------------------------------- 5 to 7: members apart

/// Two notes of one time never disagree. The members apart (9.9922, 10.0000 and 10.0078 KAS), every assignment of the
/// three prices to the three weights; every note the table takes (every quorum, `p` at both edges of what it allows);
/// every stated price from `T (1 - g) - 2` to `T (1 + 2s) + 2` across each bound, in each favour: no price is RIGHT by
/// one note and WRONG by another (the model, every case). At the engine, one assignment, the favour up (both forms'
/// answers read the band alike): the script's verdict is the model's, price by price, note by note, both verdicts.
#[test]
fn ir1311_5_two_notes_of_one_time_never_disagree() {
    let w = world();
    let l = close_183(&w, T, 1_500).leg();
    let perms = [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]];
    let sets: [&[usize]; 4] = [&[0, 1], &[0, 2], &[1, 2], &[0, 1, 2]];
    let mut notes_seen = 0;
    let mut engine: Vec<(Attestation, (i64, i64))> = vec![];
    for (k, perm) in perms.iter().enumerate() {
        let prices: Vec<i64> = perm.iter().map(|j| APART[*j]).collect();
        // Every note the table takes: each quorum at the least and the most p it allows.
        let mut bands: Vec<(i64, i64)> = vec![];
        for set in sets {
            let who: Vec<(usize, i64)> = set.iter().map(|i| (*i, prices[*i])).collect();
            let (lo, hi) = (who.iter().map(|x| x.1).min().unwrap(), who.iter().map(|x| x.1).max().unwrap());
            for p in [((hi as i128 * 10_000 + 10_000 + S as i128 - 1) / (10_000 + S as i128)) as i64, (lo as i128 * 10_000 / (10_000 - S as i128)) as i64] {
                let att = w.att(&w.table, &w.market, &who, p);
                if att.check(&w.table.s, &w.cid.as_bytes(), T0).is_ok() {
                    notes_seen += 1;
                    bands.push(att.band().unwrap());
                    if k == 0 {
                        engine.push((att, (lo, hi)));
                    }
                }
            }
        }
        assert!(bands.len() >= 4, "{perm:?}: the quorums the table takes");
        let mut grid: Vec<i64> = vec![];
        for (lo, hi) in &bands {
            for x in [*lo, *hi] {
                for b in [x * (10_000 - G) / 10_000, (x * (10_000 + G) + 9_999) / 10_000, x * (10_000 + S) / 10_000, (x * (10_000 - S) + 9_999) / 10_000] {
                    grid.extend([b - 1, b, b + 1]);
                }
            }
        }
        grid.extend([T * (10_000 - G) / 10_000 - 2, T * (10_000 + 2 * S) / 10_000 + 2]);
        for up in [Some(true), Some(false), None] {
            for a in &grid {
                let v: Vec<Option<bool>> = bands.iter().map(|(lo, hi)| price_verdict(&l, *a, *lo, *hi, G, S, up)).collect();
                assert!(!(v.contains(&Some(true)) && v.contains(&Some(false))), "{perm:?}, {up:?}, {a}: RIGHT by one note and WRONG by another");
            }
        }
    }
    assert!(notes_seen >= 24, "{notes_seen}");
    // At the engine: assignment 0 (30 KAS at +7.77, 22 at 0, 15 at -7.77), its notes, each stated price at a bound.
    let mut n = 1_520u32;
    let mut checked = 0;
    for (att, (lo, hi)) in engine.iter().filter(|(a, _)| a.p != 0) {
        let c = w.noted(&w.table, att, n);
        n += 1;
        for a in [*lo * (10_000 + S) / 10_000, *lo * (10_000 + S) / 10_000 + 1, *hi * (10_000 + S) / 10_000, *hi * (10_000 + S) / 10_000 + 1] {
            let d = close_183(&w, a, n);
            n += 5;
            let v = price_verdict(&d.leg(), a, *lo, *hi, G, S, Some(true));
            assert_eq!((d.taken(&w, &c, true, n), d.taken(&w, &c, false, n + 1)), (v == Some(true), v == Some(false)), "the note of {:?} at p {}, the price {a}", (lo, hi), att.p);
            n += 2;
            checked += 1;
        }
    }
    assert!(checked >= 16, "{checked}");
}

/// A quorum window passes no more than the spread above its least. Fifteen members of 10 KAS each, evenly over 15.54 bp
/// (111,000 sompi apart about the middle post T): the liar includes the eleven highest (a quorum: 110 of 150 KAS, the
/// quorum 100.5), whose least is T - 333,000. Today, with `p` at the window's upper edge, RIGHT up to +16.68 bp; with
/// the band RIGHT up to the spread above that least, +6.67 bp, and a sompi more refused.
#[test]
fn ir1311_6_a_quorum_window_passes_no_more_than_the_spread_above_its_least() {
    let w = world();
    let mut m = EMPTY_TABLE;
    for i in 0..15 {
        m[i] = Member { key: xk(&w.members[3 + i]), weight: 10 * KAS };
    }
    let t15 = OLive { s: EpochTable { members: m, total: 150 * KAS, ..w.table.s }, op: op(22), ..w.table.clone() };
    assert_eq!(t15.s.quorum(), 10_050_000_000);
    let posts: Vec<i64> = (0..15).map(|k| T + (k - 7) * 111_000).collect();
    let signed: Vec<(usize, SignedPrice)> = (4..15).map(|k| (k, sign_price(&w.members[3 + k], &w.cid.as_bytes(), &w.market.id(), T0, posts[k]))).collect();
    let edge = posts[4] as i128 * 10_000 / (10_000 - S as i128);
    let att = Attestation::of(&t15.s, &w.market.id(), T0, edge as i64, &signed);
    assert!(att.check(&t15.s, &w.cid.as_bytes(), T0).is_ok(), "the eleven highest at the upper edge");
    assert_eq!(att.band(), Some((T - 333_000, T + 777_000)));
    let today = edge as i64 * (10_000 + S) / 10_000;
    assert_eq!(today, 1_001_668_334, "today: +16.68 bp");
    let c = w.noted(&t15, &att, 1_600);
    let most = (T - 333_000) * (10_000 + S) / 10_000;
    assert_eq!(most, 1_000_666_667, "with the band: +6.67 bp");
    let d = close_183(&w, today, 1_610);
    assert!(price_right_stated(&d.leg(), today, att.p, G, S, Some(true)) && !d.taken(&w, &c, true, 1_620), "today's +16.68 bp refused");
    let d = close_183(&w, most, 1_630);
    assert!(d.taken(&w, &c, true, 1_640), "+6.67 bp RIGHT");
    let d = close_183(&w, most + 1, 1_650);
    assert!(!d.taken(&w, &c, true, 1_660), "a sompi more refused");
}

/// A price between the ends lapses. The members apart (30 KAS at +7.77 bp, 22 at 0, 15 at -7.77): A closes at +14 bp,
/// above every window's narrow end (+10.00 bp at the most, the window {30, 22}) and within every wide end (+17.78 bp at
/// the least): the three notes the table takes ({30, 22}, {30, 15}, all) prove it neither way; both answers are refused
/// by each, the builder refuses to build one, and the members' windows prove nothing either. The lapse at `P_PRICE`:
/// refused a DAA before, taken at it, both bonds back, the position as the statement bound it (A's time written).
#[test]
fn ir1311_7_a_price_between_the_ends_lapses() {
    let w = world();
    let a = 1_001_400_000;
    let d = close_183(&w, a, 1_700);
    let notes = [(vec![0usize, 1], 1_001_001_001), (vec![0, 2], T), (vec![0, 1, 2], T)];
    let mut n = 1_710u32;
    for (who, p) in &notes {
        let att = w.att(&w.table, &w.market, &who.iter().map(|i| (*i, APART[*i])).collect::<Vec<_>>(), *p);
        let c = w.noted(&w.table, &att, n);
        let (lo, hi) = att.band().unwrap();
        assert_eq!(price_verdict(&d.leg(), a, lo, hi, G, S, Some(true)), None, "{who:?}");
        assert!(!d.taken(&w, &c, true, n + 1) && !d.taken(&w, &c, false, n + 2), "{who:?}: neither answer taken");
        assert!(d.answer(&w, &c, None, n + 3).is_err_and(|e| e.contains("proves neither verdict")), "{who:?}: the builder builds none");
        n += 10;
    }
    let signed: Vec<SignedPrice> = (0..3).map(|i| w.signed(i, &w.market, APART[i])).collect();
    let windows = Attestation::windows(&w.table.s, &w.cid.as_bytes(), &w.market.id(), T0, &signed);
    assert_eq!(windows.iter().map(|x| x.band().unwrap()).collect::<Vec<_>>(), vec![(APART[2], APART[0]), (T, APART[0])], "the windows: all (the band of {{30, 15}} too) and {{30, 22}}; {{22, 15}} is no quorum");
    assert_eq!(windows_verdict(&windows, &d.leg(), a, G, S, Some(true)), None, "no window proves it");
    // The lapse.
    let b = thb::point_lapse(&w.lib, &d.q, &w.script("KpfStmtDisputePoint"), w.payer(&w.f, &coin(&w.f, 1_790))).expect("a lapse");
    refused_at("the lapse a DAA before P_PRICE", &with_arg(&b, 1, 1, bv(&sm8(P_PRICE - 1))), &w.keys, 1);
    let sg = ok("the lapse at P_PRICE", &b, &w.keys);
    let m = sg.tx.outputs.len() - 1;
    let st = d.q.s.st;
    assert_eq!(sg.tx.outputs[0].script_public_key, hash_spk(&w.lib, &st.position), "the position as the statement bound it");
    assert_eq!(d.on183.as_ref().unwrap().a_cooldown, w.base().s.bound(KIND_POSITION_CLOSE, SIDE_A, T0).a_cooldown, "A's time written");
    assert_eq!((sg.tx.outputs[m].value as i64, sg.tx.outputs[m - 1].value as i64), (st.bond, st.bond), "both bonds back");
}

// ---------------------------------------------------------------- 8 to 10: the note, its writer, its markets

/// A band not the attest's. `KpfPriceWrite` holds every included price within the band the writer gives, and its least
/// not below zero: a band whose least is a sompi above the least included price, or whose most is a sompi below the most,
/// or whose least is below zero, is refused at the script (input 1); a band wider than the included prices is taken (the
/// shorter loop, "As built"), and it proves less: a price the exact note proves RIGHT it proves neither way, one the
/// exact note proves WRONG neither way too. A citation naming a band not the note's is refused at `KpfPriceCite`.
#[test]
fn ir1311_8_a_band_not_the_attests_is_refused() {
    let w = world();
    let att = w.att(&w.table, &w.market, &[(0, APART[0]), (1, APART[1]), (2, APART[2])], T);
    let (lo, hi) = att.band().unwrap();
    assert_eq!((lo, hi), (APART[2], APART[0]));
    let funds = vec![fund_at(xk(&w.f), 1_800, 6_000)];
    let built = |band: (i64, i64)| thb::price_write_band(&w.lib, &w.script("KpfPriceWrite"), (&w.table, &att), xk(&w.f), band, w.payer(&w.f, &funds)).unwrap().0;
    refused_at("the least a sompi above the least included", &built((lo + 1, hi)), &w.keys, 1);
    refused_at("the most a sompi below the most included", &built((lo, hi - 1)), &w.keys, 1);
    refused_at("a least below zero", &built((-1, hi)), &w.keys, 1);
    // (The band shown to the script is the one the note's hash is of: an argument changed alone is refused too.)
    refused_at("the script told another least than the note's", &with_arg(&built((lo, hi)), 1, 6, iv(lo + 1)), &w.keys, 1);
    let (sg, exact) = w.write(&w.table, &att, None, 1_801).expect("the exact band");
    let (sw, wide) = w.write(&w.table, &att, Some((lo - 1_000_000, hi + 1_000_000)), 1_802).expect("a wider band is taken");
    let (ce, cw) = (w.cite(&sg, exact), w.cite(&sw, wide));
    let d = close_183(&w, lo * (10_000 + S) / 10_000, 1_810);
    assert_eq!((exact.verdict(&d.leg(), d.a(), G, Some(true)), wide.verdict(&d.leg(), d.a(), G, Some(true))), (Some(true), None));
    assert!(d.taken(&w, &ce, true, 1_820) && !d.taken(&w, &cw, true, 1_821) && !d.taken(&w, &cw, false, 1_822), "the wide band proves less");
    let d = close_183(&w, hi * (10_000 + S) / 10_000 + 1, 1_830);
    assert_eq!((exact.verdict(&d.leg(), d.a(), G, Some(true)), wide.verdict(&d.leg(), d.a(), G, Some(true))), (Some(false), None));
    assert!(d.taken(&w, &ce, false, 1_840) && !d.taken(&w, &cw, false, 1_841), "and proves no WRONG the exact band does");
    // A citation naming another band.
    let f = coin(&w.f, 1_850);
    for other in [Note { lo: exact.lo + 1, ..exact }, Note { hi: exact.hi - 1, ..exact }, Note { lo: exact.lo - 1, ..exact }] {
        let lie = Cited { note: other, ..ce.clone() };
        let b = thb::cite_probe(&w.lib, &w.script("KpfPriceCite"), &lie, true, w.payer(&w.f, &f)).expect("built");
        refused_at("a citation of another band", &b, &w.keys, 0);
    }
}

/// A conflict needs the shared members to sign twice. Member 0 (30 KAS) signs a second price 20 bp above its first; the
/// liar's note includes that price and member 1's honest one (52 KAS, a quorum): today RIGHT at +20.02 bp; with the
/// band it holds member 1's price, so RIGHT is refused. Then members 0 and 1 (52 of 67 KAS) both sign twice: the liar's
/// note of their second prices proves +20.02 bp RIGHT and the honest note of all three proves it WRONG (a quorum that
/// signs twice attests what it signs), and both members are forfeited by anyone from the two notes' attests
/// (`KpfCommittee.forfeit`, the signatures name the committee, not a note).
#[test]
fn ir1311_9_a_conflict_needs_shared_members_to_sign_twice() {
    let w = world();
    let up20 = T * 10_020 / 10_000;
    let a = 1_002_002_002;
    let liar = w.att(&w.table, &w.market, &[(0, up20), (1, T)], 1_001_001_001);
    assert!(liar.check(&w.table.s, &w.cid.as_bytes(), T0).is_ok());
    let c = w.noted(&w.table, &liar, 1_900);
    let d = close_183(&w, a, 1_910);
    assert!(price_right_stated(&d.leg(), a, liar.p, G, S, Some(true)), "today: RIGHT");
    assert!(!d.taken(&w, &c, true, 1_920), "with the band: RIGHT refused (member 1's price in the band)");
    // Members 0 and 1 both sign twice.
    let both = w.att(&w.table, &w.market, &[(0, up20), (1, up20)], up20);
    let honest = w.att(&w.table, &w.market, &[(0, T), (1, T), (2, T)], T);
    let (sl, nl) = w.write(&w.table, &both, None, 1_930).expect("the liar's note");
    let (sh, nh) = w.write(&w.table, &honest, None, 1_931).expect("the honest note");
    let (cl, ch) = (w.cite(&sl, nl), w.cite(&sh, nh));
    assert!(d.taken(&w, &cl, true, 1_940) && d.taken(&w, &ch, false, 1_941), "the two notes disagree: their shared members signed twice");
    // Each is forfeited by anyone from the two notes' attests: the signed prices read in the epoch table's input of each
    // note's transaction (`post::attest_records`) are proof against the two members, and against them alone.
    let read = |sg: &OSigned| kpf_protocol::post::attest_records(&sg.tx.inputs[2].signature_script, &w.table.s).expect("an attest");
    let records = [read(&sl), read(&sh)].concat();
    assert_eq!(records.len(), 5);
    let pairs = kpf_protocol::post::twice(&w.cid.as_bytes(), &records);
    assert_eq!(pairs.iter().map(|(x, _)| x.sp.key).collect::<Vec<_>>(), vec![xk(&w.members[0]), xk(&w.members[1])], "members 0 and 1, and not member 2");
    let mut members = EMPTY_TABLE;
    for (i, wt) in [30i64, 22, 15].iter().enumerate() {
        members[i] = Member { key: xk(&w.members[i]), weight: wt * KAS };
    }
    let committee = OLive { s: Committee { p: CommitteeParams::testnet(), from: 6_000, members, holds: NO_HOLDS, last: [0; 32] }, value: (67 * KAS) as u64 + COMMITTEE_CARRIER, id: Some(w.cid), op: op(23), daa: 6_000 };
    for (i, (x, y)) in pairs.iter().enumerate() {
        let (x, y) = (x.sp, y.sp);
        assert!(equivocation(&x, &y, &w.cid.as_bytes(), &w.market.id()), "member {i}: two prices of one time");
        let (bf, after) = cb::forfeit_member(&committee, i, &w.market.id(), &x, &y, &[fund_at(xk(&w.f), 1_950 + i as u32, 6_000)], &xk(&w.f), MIN_FEE_RATE).expect("the forfeit");
        ok(&format!("member {i} forfeited from the two notes' attests"), &bf, &w.keys);
        assert_eq!(after.members[i].weight, 0);
    }
    let z = SignedPrice { key: xk(&w.members[2]), t0: T0, price: honest.prices[2], sig: honest.sigs[2] };
    assert!(!equivocation(&z, &z, &w.cid.as_bytes(), &w.market.id()), "member 2 signed once: no proof");
}

/// Each market against its own note (the paper's 6). A position of two legs on two markets of one committee (a marked
/// position, as a merge across markets writes it; written here by hand), A long in both, closes at the members'
/// price of each; each row's price (points 2 and 4) is answered with its market's note, RIGHT, and the other market's
/// note is refused at the answer's script, though its band would prove the price RIGHT; each band judged alone: a price
/// of row 2 beyond the spread is WRONG by its market's note whatever the other market's.
#[test]
fn ir1311_10_each_market_against_its_own_note() {
    let w = world();
    let base = w.base();
    // (The ten units as two legs of five, one a market, under the mark that lets a position merge across markets (its
    // count, MARK + 2), as a marked merge writes it; the margins as the match wrote them.)
    let mut x = base.s.clone();
    x.legs[0].size /= 2;
    let mut l2 = x.legs[0];
    l2.market = w.market2.id();
    x.legs.push(l2);
    x.count = MARK + 2;
    assert!(x.check().is_ok() && x.marked());
    let pos = OLive { value: x.pot() as u64, s: x, ..base };
    let one = |m: &CMarket, p: i64| w.att(&w.table, m, &[(0, p), (1, p), (2, p)], p);
    let c1 = w.noted(&w.table, &one(&w.market, T), 2_000);
    let c2 = w.noted(&w.table, &one(&w.market2, T), 2_001);
    let mut n = 2_010u32;
    for (a1, a2, want2) in [(T, T, true), (T, T * 10_011 / 10_000, false)] {
        let (st, tk, _) = pos.s.leave(SIDE_A, &[a1, a2], T0, pos.value as i64).expect("A's close of two legs");
        let s = w.stated(&pos, &st, &tk.said(), n);
        let on = pos.s.bound(KIND_POSITION_CLOSE, SIDE_A, T0);
        for (point, own, other) in [(2, &c1, &c2), (4, &c2, &c1)] {
            let q = w.pointed(&s, point, n + point as u32);
            let d = Disputed { q, on183: Some(on.clone()), on249: None, tk: tk.clone() };
            assert_eq!(d.leg().market, if point == 2 { w.market.id() } else { w.market2.id() });
            let want = if point == 2 { true } else { want2 };
            assert!(d.taken(&w, own, want, n + 10) && !d.taken(&w, own, !want, n + 11), "point {point}: its market's note, {}", if want { "RIGHT" } else { "WRONG" });
            assert!(d.answer(&w, other, Some(true), n + 12).is_err(), "point {point}: the builder refuses the other market's note");
            assert!(!d.taken_citing(&w, own, other, true, n + 12) && !d.taken_citing(&w, own, other, false, n + 13), "point {point}: the other market's note refused at the script");
            n += 20;
        }
        n += 50;
    }
}

// ---------------------------------------------------------------- 11. sizes and stacks

/// The seven scripts' sizes, and the deepest stack each asked over the paths of this file (the paper's 4.6; "As built,
/// build BAND"). The answers of the 249 form are measured where its paths run them (test 0 runs `KpfBiAnswerPriceBehind`).
#[test]
fn ir1311_11_sizes_and_stacks() {
    let w = world();
    let code = |n: &str| kpf_protocol::split::most_len(n);
    // (The library compiled for size, docs/SIZE-V23.md: 1,402, 3,422, 1,764, 1,765, 1,764, 1,801 and 1,777 before.)
    let sizes = [("KpfPriceWrite", 930), ("KpfPriceCite", 2_074), ("KpfBiAnswerPrice", 1_388), ("KpfBiAnswerPriceHoldingFee", 1_389), ("KpfBiAnswerPriceBehind", 1_388), ("KpfBiAnswerPriceHoldingFeeBehind", 1_414), ("KpfBiAnswerPriceLegsBehind", 1_396)];
    for (n, want) in sizes {
        assert_eq!(code(n), want, "{n}: its size");
    }
    // The stacks, over a note, a 183 answer and a 249 answer of each verdict; and the transactions' bytes and fees at the
    // relay floor: the note's of the three members (5,875 bytes and 0.01175 KAS before the band), an answer's (8,093 of
    // 183 bytes and 8,159 of 249 before; 6,561, 8,204 and 8,269 before the library was compiled for size,
    // docs/SIZE-V23.md).
    let (sg, note) = w.write(&w.table, &w.att(&w.table, &w.market, &[(0, APART[0]), (1, APART[1]), (2, APART[2])], T), None, 2_100).expect("the note");
    println!("the note's transaction: {} bytes, a fee of {} sompi", sg.mass.size, sg.fee);
    assert_eq!(sg.mass.size, 6_089, "the note's transaction");
    let c = w.cite(&sg, note);
    for (k, close) in [close_183 as fn(&W, i64, u32) -> Disputed, close_249].into_iter().enumerate() {
        let d = close(&w, T, 2_110 + 50 * k as u32);
        let (b, r) = d.answer(&w, &c, None, 2_120 + 50 * k as u32).expect("RIGHT");
        let sa = ok("an answer", &b, &w.keys);
        println!("an answer of the {} form: {} bytes, a fee of {} sompi", if k == 0 { 183 } else { 249 }, sa.mass.size, sa.fee);
        assert!(r);
        assert_eq!((k, sa.mass.size), [(0, 6_381), (1, 6_446)][k], "the answer's transaction");
        assert!(d.taken(&w, &c, true, 2_130 + 50 * k as u32));
        let d = close(&w, T * 10_020 / 10_000, 2_140 + 50 * k as u32);
        assert!(d.taken(&w, &c, false, 2_150 + 50 * k as u32));
    }
    let most = w.most.borrow().clone();
    println!("the deepest stacks: {most:?}");
    // (The paper's trial: the writer 48 with the loop that finds the band, the citation 51, the answers 114; the shorter
    // loop of the build asks the writer no deeper; 48, 51, 114 and 114 before the library was compiled for size,
    // docs/SIZE-V23.md.)
    for (n, want) in [("KpfPriceWrite", 18), ("KpfPriceCite", 35), ("KpfBiAnswerPrice", 29), ("KpfBiAnswerPriceBehind", 29)] {
        let d = *most.get(n).unwrap_or_else(|| panic!("{n} ran"));
        assert_eq!(d, want, "{n}: its deepest stack");
        assert!(d < 230, "{n}: within the budget");
    }
}

// ---------------------------------------------------------------- the citation's copy

/// SP-5 (docs/DESIGN-SPLIT.md, decision 281). An answer of a price spends one of the library's two copies of
/// `KpfPriceCite`. Anybody spent one alone, a citation of any note of the chain, for 0.0091 KAS, and an answer built on
/// it was a double spend: both copies spent each block of a point's wait, a price no note answers in time lapses. It runs
/// now only beside an input of the library that names it at its second or third place: alone, or naming itself, refused.
#[test]
fn sp5_a_citation_runs_beside_its_answer() {
    let w = world();
    let (sg, note) = w.write(&w.table, &w.att(&w.table, &w.market, &[(0, T), (1, T), (2, T)], T), None, 2_300).expect("the note");
    let c = w.cite(&sg, note);
    let copy = w.script("KpfPriceCite");
    let d = close_183(&w, T, 2_310);
    let (b, _) = d.answer(&w, &c, None, 2_320).expect("the answer");
    let whole = ok("the answer, its citation beside it", &b, &w.keys);
    assert_eq!(whole.tx.inputs[2].previous_outpoint, copy.op, "it spends a copy anybody could");
    let f = coin(&w.f, 2_330);
    let probe = |beside: bool| thb::cite_probe(&w.lib, &copy, &c, beside, w.payer(&w.f, &f)).expect("built");
    ok("beside an input that names it", &probe(true), &w.keys);
    refused_at("the attack: alone", &probe(false), &w.keys, 0);
    // Beside an input that names another place, names it at its first place alone, or is not the library's; and told
    // another input or place.
    let named = |at: [i64; 3]| {
        let mut b = probe(true);
        let OPlan::Raw { sig } = &mut b.plans[1] else { panic!("the stand-in") };
        sig[1..25].copy_from_slice(&at.iter().flat_map(|x| sm8(*x)).collect::<Vec<u8>>());
        b
    };
    ok("named at the third place", &with_arg(&named([5, 5, 0]), 0, 27, iv(2)), &w.keys);
    refused_at("names another input", &named([1, 1, 1]), &w.keys, 0);
    refused_at("named at the first place alone", &named([0, 1, 1]), &w.keys, 0);
    refused_at("the first place told", &with_arg(&probe(true), 0, 27, iv(0)), &w.keys, 0);
    refused_at("a place past the three told", &with_arg(&probe(true), 0, 27, iv(3)), &w.keys, 0);
    refused_at("itself told", &with_arg(&probe(true), 0, 26, iv(0)), &w.keys, 0);
    refused_at("the payer's coin told", &with_arg(&probe(true), 0, 26, iv(2)), &w.keys, 0);
    println!("the answer {} bytes, compute mass {}; the note's writing {:.5} KAS", whole.mass.size, whole.mass.compute, (sg.fee + 200_000) as f64 / 1e8);
}
