//! Audit A24C (docs/audit/REVIEW-A24C-reserves.md): the reserves and the positions of 249 bytes, at the engine. The
//! helpers are those of `either_engine.rs` and, in `tok`, of `auditTK1_token.rs`. A test named `a24c_N_...` keeps the
//! attack of finding N and shows it closed ("The fixes, as built"); `walk_...` is the random walk over several reserves and positions.
#![allow(dead_code, unused_imports)]

mod stack;

use std::cell::RefCell;
use std::collections::BTreeMap;

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint, UtxoEntry};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_build::{self as tb, code_of};
use kpf_protocol::cite;
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::{blake2b, sign_price, Attestation, CommitteeParams, EpochTable, Member, SignedPrice, EMPTY_TABLE};
use kpf_protocol::cross::{XTerms, SIDE_A, SIDE_B};
use kpf_protocol::either::*;
use kpf_protocol::either_build::{self as eb, Behind};
use kpf_protocol::oracle_build::{OBuilt, OLive, OPlan, OSigned};
use kpf_protocol::reserve::Reserve;
use kpf_protocol::thin_build::{self as thb, hash_spk, Anchor, Cited, LibScript, Payer};
use kpf_protocol::tx::{iv, Arg, KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
/// 10 KAS a unit.
const P10: i64 = 1_000_000_000;
/// The time the statements price at (the price notes' time).
const T0: i64 = 6_500;
/// Where a statement lands, and a dispute of it.
const LANDED: u64 = 6_510;
const DISPUTED: u64 = 6_520;

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x7e;
    TransactionOutpoint { transaction_id: TransactionId::from_bytes(b), index: 0 }
}
fn fund_at(key: [u8; 32], n: u32, daa: u64) -> KeyUtxo {
    KeyUtxo { outpoint: op(10_000 + n), amount: 1_000 * KAS as u64, daa, key }
}
fn coin(who: &Keypair, n: u32) -> Vec<KeyUtxo> {
    vec![fund_at(xk(who), n, 6_000)]
}
fn terms() -> XTerms {
    XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 }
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
    scripts: Vec<LibScript>,
    oid: Hash,
    cid: Hash,
    market: CMarket,
    table: OLive<EpochTable>,
    chain: RefCell<Vec<(Hash, Hash)>>,
    /// The deepest stack each script asked, over the runs of a test.
    most: RefCell<BTreeMap<&'static str, usize>>,
}

impl W {
    fn script(&self, name: &str) -> LibScript {
        kpf_protocol::split::any(&self.scripts, name).unwrap_or_else(|| panic!("{name}"))
    }
    /// The two copies of the take.
    fn takes(&self) -> (LibScript, LibScript) {
        let v: Vec<&LibScript> = self.scripts.iter().filter(|s| s.s == "KpfResTakeLeg").collect();
        assert_eq!(v.len(), 2, "the library holds two copies of KpfResTakeLeg");
        (v[0].clone(), v[1].clone())
    }
    fn payer<'a>(&self, who: &Keypair, funds: &'a [KeyUtxo]) -> Payer<'a> {
        Payer { funds, change_to: xk(who), rate: MIN_FEE_RATE }
    }
    fn tpl(&self) -> BilateralTerms {
        BilateralTerms { t: terms(), market: self.market.id(), committee: self.market.committee_id, scale: SC, price_max: self.market.p.price_max, dispute_period: 600, bond_bps: 1_000 }
    }
    fn who_of(&self, key: &[u8; 32]) -> &Keypair {
        [&self.a, &self.b, &self.c, &self.f, &self.w].into_iter().find(|k| xk(k) == *key).expect("a key of the world")
    }
    fn note_stack(&self, name: &'static str, sg: &OSigned, i: usize) {
        let (failed, d) = deepest(sg, i);
        assert!(!failed && d < 244, "{name}: {d}");
        let mut m = self.most.borrow_mut();
        let e = m.entry(name).or_insert(0);
        *e = (*e).max(d);
    }
    /// The committee's price of the market for `T0`, written as a note and accepted by a chain block: its citation.
    fn cited(&self, price: i64) -> Cited {
        let market = self.market.id();
        let signed: Vec<SignedPrice> = self.members.iter().map(|k| sign_price(k, &self.cid.as_bytes(), &market, T0, price)).collect();
        let att = Attestation::collect(&self.table.s, &self.cid.as_bytes(), &market, T0, &signed).expect("a quorum");
        let funds = vec![fund_at(xk(&self.f), 90, 6_000)];
        let (b, note) = thb::price_write(&self.lib, &self.script("KpfPriceWrite"), (&self.table, &att), xk(&self.f), self.payer(&self.f, &funds)).expect("a note");
        let s = b.sign(&self.keys).expect("the note's transaction");
        let h = |k: u64| Hash::from_bytes(blake2b(&[&s.tx.id().as_bytes()[..], &k.to_le_bytes()].concat()));
        let lane: Vec<(Hash, u16, u32)> = (0..5).map(|k| (if k == 3 { s.tx.id() } else { h(k) }, 1u16, k as u32 + 1)).collect();
        let (_, activity_path) = cite::merkle(&cite::activity_leaves(&lane), 3);
        let wit = cite::Witness { block: h(100), merge_idx: 4, activity_path, lane_key: cite::native_lane_key(), parent_ref: h(101), context: cite::context(1_700_000_000_000, 6_600, 6_500), blue_score: 6_500, lanes_path: vec![(h(102), false), (h(103), true)], inactivity_shortcut: h(104), payload_and_ctx: h(105), parent_commitment: h(106) };
        self.chain.borrow_mut().push((wit.block, wit.commitment(&s.tx.id(), 1)));
        kpf_protocol::verify::set_chain_view(self.chain.borrow().clone());
        Cited::of(&s.tx, &self.lib, note, wit).expect("a citation")
    }
}

impl Drop for W {
    fn drop(&mut self) {
        println!("the deepest stack each script asked here, of 244: {:?}", self.most.borrow());
    }
}

fn world() -> W {
    world_of(&tb::bilateral_lib_names())
}

/// The world on a test's library that holds the 171 family's scripts beside the live ones (`fixtures::names_with_left`).
fn world_before() -> W {
    world_of(&kpf_protocol::fixtures::names_with_left())
}

fn world_of(names: &[&'static str]) -> W {
    let (a, b, c, f, w) = (kp(1), kp(2), kp(3), kp(9), kp(5));
    let members = [kp(101), kp(102), kp(103)];
    let mut keys = KeySet::new();
    for k in [&a, &b, &c, &f, &w] {
        keys.add_keypair(*k);
    }
    let cid = Hash::from_bytes([0x53; 32]);
    let market = CMarket::testnet(cid.as_bytes(), [0xc0; 32]);
    let rp = CommitteeParams::testnet();
    let mut table = EMPTY_TABLE;
    for (i, wt) in [30i64, 22, 15].iter().enumerate() {
        table[i] = Member { key: xk(&members[i]), weight: wt * KAS };
    }
    let table = OLive { s: EpochTable { members: table, total: 67 * KAS, from: 6_000, until: 9_000, quorum_bps: rp.quorum_bps, spread_bps: rp.spread_bps, pay: [0; 32] }, value: KAS as u64, id: Some(cid), op: op(20), daa: 6_000 };
    let funds = vec![KeyUtxo { amount: 2_500 * KAS as u64, ..fund_at(xk(&f), 1, 6_000) }];
    let (g, lib) = tb::bilateral_lib_genesis_of(names, 1, 13 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = kpf_protocol::fixtures::scripts_with_left(&gs.tx, 6_000);
    W { a, b, c, f, w, members, keys, lib, scripts, oid: Hash::from_bytes([0x52; 32]), cid, market, table, chain: RefCell::new(vec![]), most: RefCell::new(BTreeMap::new()) }
}

fn nth<T>(sg: &OSigned, i: usize, s: T, daa: u64) -> OLive<T> {
    let o = &sg.tx.outputs[i];
    OLive { s, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: i as u32 }, daa }
}
/// The output of `sg` that is the object of the state `h`.
fn find<T: 'static>(w: &W, sg: &OSigned, h: &[u8; 32], s: T, daa: u64) -> OLive<T> {
    let spk = hash_spk(&w.lib, h);
    let i = sg.tx.outputs.iter().position(|o| o.script_public_key == spk).expect("the object is written");
    let o = nth(sg, i, s, daa);
    saw(&o);
    o
}

// (Review IR5-3: a side's own close whose note asks the other side's reserve more than the position holds shows that
// reserve. The helpers show it as they last wrote it: the engine reads the state shown, and its bond counts what that
// state holds.)
thread_local! {
    static SEEN: RefCell<std::collections::HashMap<[u8; 32], OLive<Reserve>>> = RefCell::new(std::collections::HashMap::new());
}
/// A reserve a helper wrote, kept as the last of its id.
fn saw<T: 'static>(o: &OLive<T>) {
    if let Some(r) = (o as &dyn std::any::Any).downcast_ref::<OLive<Reserve>>() {
        SEEN.with(|m| m.borrow_mut().insert(r.s.sid, r.clone()));
    }
}
/// The reserve of id `sid` as a helper last wrote it.
fn seen(sid: &[u8; 32]) -> Option<OLive<Reserve>> {
    SEEN.with(|m| m.borrow().get(sid).cloned())
}
/// `Either::ends_by`, showing the note's reserve as last written where the end must (review IR5-3).
fn ends_seen(pos: &Either, kind: i64, side: i64, a: &[i64], t0: i64, held: i64) -> kpf_protocol::error::Result<(Statement, PosWithdraw, EitherEnd)> {
    match pos.end_shows(kind, side, a, t0, held).and_then(|ns| seen(&pos.sid_of(ns))) {
        Some(r) => pos.ends_by_shown(kind, side, a, t0, held, &r.s),
        None => pos.ends_by(kind, side, a, t0, held),
    }
}
/// `either_build::end_behind_at`, showing the note's reserve as last written where the end must (review IR5-3).
#[allow(clippy::too_many_arguments)]
fn end_built(lib: &[u8; 32], pos: &OLive<Either>, script: &LibScript, kind: i64, side: i64, a: &[i64], t0: i64, p: Payer) -> kpf_protocol::error::Result<(OBuilt, Statement, PosWithdraw, EitherEnd)> {
    match pos.s.end_shows(kind, side, a, t0, pos.value as i64).and_then(|ns| seen(&pos.s.sid_of(ns))) {
        Some(r) => eb::end_behind_shown(lib, pos, &r, script, kind, side, a, t0, p),
        None => eb::end_behind_at(lib, pos, script, kind, side, a, t0, p),
    }
}
/// `either_build::end_behind` (every leg at `a`), as `end_built`.
#[allow(clippy::too_many_arguments)]
fn end_built1(lib: &[u8; 32], pos: &OLive<Either>, script: &LibScript, kind: i64, side: i64, a: i64, t0: i64, p: Payer) -> kpf_protocol::error::Result<(OBuilt, Statement, PosWithdraw, EitherEnd)> {
    end_built(lib, pos, script, kind, side, &vec![a; pos.s.x.legs.len()], t0, p)
}

#[derive(Debug)]
enum No {
    Builder(String),
    Engine(Vec<usize>, #[allow(dead_code)] Vec<String>),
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
/// The engine refuses it, at input `i` among others.
fn refused_at(what: &str, b: &OBuilt, keys: &KeySet, i: usize) {
    match run(b, keys) {
        Err(No::Engine(inputs, _)) => assert!(inputs.contains(&i), "{what}: refused at {inputs:?}, not at {i}"),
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
/// Input `i`, an object, made the object of the state `h` (a test's forgery).
fn set_object(w: &W, b: &OBuilt, i: usize, h: &[u8; 32]) -> OBuilt {
    let mut c = b.clone();
    let redeem = kpf_protocol::thin_artifacts::kit().object(&w.lib, h);
    c.entries[i] = UtxoEntry::new(c.entries[i].amount, kaspa_txscript::pay_to_script_hash_script(&redeem), c.entries[i].block_daa_score, false, c.entries[i].covenant_id);
    match &mut c.plans[i] {
        OPlan::Contract { redeem: r, .. } => *r = redeem,
        _ => panic!("input {i} is not an object"),
    }
    c
}
/// An input more: an object of the state `h` under `id`, named by input `l` at place `k`.
/// `b` with its output `i` paying to the object of the state `h` (a forgery of what it writes).
/// Each side's birth a merge of `a` and `b` writes (`b` read turned where its keys stand the other way round, its
/// births with its sides): the birth of the position where that side's time is later, the first's on a tie
/// (docs/DESIGN-LAYOUT-W3.md, "As built, build BIRTH").
fn merged_births(a: &Bilateral, b: &Bilateral) -> [Birth; 2] {
    let o = if (b.a_key, b.b_key) == (a.a_key, a.b_key) { b.clone() } else { Bilateral { birth: [b.birth[1], b.birth[0]], a_cooldown: b.b_cooldown, b_cooldown: b.a_cooldown, ..b.clone() } };
    [if o.a_cooldown > a.a_cooldown { o.birth[0] } else { a.birth[0] }, if o.b_cooldown > a.b_cooldown { o.birth[1] } else { a.birth[1] }]
}

fn set_out(w: &W, b: &OBuilt, i: usize, h: &[u8; 32]) -> OBuilt {
    let mut c = b.clone();
    c.tx.outputs[i].script_public_key = hash_spk(&w.lib, h);
    c
}

fn push_in(w: &W, b: &OBuilt, h: &[u8; 32], value: u64, n: u32, l: i64, k: i64) -> OBuilt {
    let mut c = b.clone();
    let redeem = kpf_protocol::thin_artifacts::kit().object(&w.lib, h);
    let spk = kaspa_txscript::pay_to_script_hash_script(&redeem);
    c.tx.inputs.push(kaspa_consensus_core::tx::TransactionInput::new_with_compute_budget(op(n), vec![], 0, 0));
    c.entries.push(UtxoEntry::new(value, spk, 6_000, false, Some(w.oid)));
    c.plans.push(OPlan::Contract { which: kpf_protocol::oracle_build::OWhich::T("KpfObject"), redeem, entry: "go", args: vec![iv(l), iv(k)] });
    c.input_labels.push("an object more".into());
    c
}
fn push(b: &[u8]) -> Vec<u8> {
    kpf_protocol::tx::push_data(b)
}
/// Input `i` of a signed transaction with the push of `from` in its signature script made a push of `to`: whether it fails.
fn swapped_fails(sg: &OSigned, i: usize, from: &[u8], to: &[u8]) -> bool {
    let mut sg = sg.clone();
    let s = sg.tx.inputs[i].signature_script.clone();
    let pf = push(from);
    let at = s.windows(pf.len()).position(|x| x == &pf[..]).expect("the argument's push is in the signature script");
    sg.tx.inputs[i].signature_script = [&s[..at], &push(to)[..], &s[at + pf.len()..]].concat();
    !kpf_protocol::verify::verify(&sg.tx, &sg.entries).input_ok(i)
}

#[derive(Default)]
struct Log {
    part: Vec<u8>,
    deepest: usize,
    n: usize,
    at: (usize, String),
}
impl std::io::Write for Log {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.part.extend_from_slice(b);
        while let Some(i) = self.part.iter().position(|c| *c == b'\n') {
            let line: Vec<u8> = self.part.drain(..=i).collect();
            let l = String::from_utf8_lossy(&line).to_string();
            let c = l.matches("\"0x").count();
            self.n += 1;
            if c > self.deepest {
                let mut lens: std::collections::BTreeMap<usize, usize> = std::collections::BTreeMap::new();
                for part in l.split("\"0x").skip(1) {
                    let hexlen = part.find('\"').unwrap_or(0);
                    *lens.entry(hexlen / 2).or_insert(0) += 1;
                }
                self.at = (self.n, format!("{} {:?}", l.chars().take(40).collect::<String>(), lens));
            }
            self.deepest = self.deepest.max(c);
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
    if std::env::var("EITHER_DEEPEST").is_ok() {
        println!("deepest at opcode {} of input {i}: {}", log.at.0, log.at.1);
    }
    (failed, log.deepest)
}

// ---------------------------------------------------------------- the steps

struct Opened {
    r: OLive<Reserve>,
    seed: [u8; 32],
}

fn open(w: &W, owner: &Keypair, held: i64, n: u32) -> Opened {
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let f = coin(owner, n);
    let (b, r) = eb::reserve_open_bilateral(&w.lib, &anchor, &w.script("KpfResOpenBilateral"), terms(), w.tpl().committee, xk(owner), held, 1_000, w.payer(owner, &f)).expect("an opening");
    let sg = ok("a reserve opened", &b, &w.keys);
    w.note_stack("KpfResOpenBilateral", &sg, 1);
    Opened { r: find(w, &sg, &r.hash(), r, 6_000), seed: thb::reserve_seed(&anchor) }
}

#[allow(clippy::too_many_arguments)]
fn order(w: &W, owner: &Keypair, r: Option<&Opened>, way: i64, units: i64, limit: i64, margin: i64, takes: bool) -> EitherOrder {
    EitherOrder {
        tpl: known(w.tpl().bytes()),
        owner: xk(owner),
        sid: r.map(|o| o.r.s.sid).unwrap_or(NONE),
        direction: way + if takes { TAKES_BEHIND } else { 0 },
        left: units,
        price: limit,
        margin: if r.is_some() { margin.max(BEHIND_LEAST) } else { margin },
        tip: 0,
        counter_margin: 0,
        margin_cap: 0,
        min_fill: 0,
        expiry: 0,
        fee: 0,
        first: 0,
        seed: [0; 8],
    }
}


// (The exposure rule, docs/RESEARCH-RESERVE-EXPOSURE.md: an order behind a reserve shows its terms whole at its
// placement. The terms of each order this file makes, kept by their hash.)
thread_local! {
    static TERMS: std::cell::RefCell<std::collections::HashMap<[u8; 32], Vec<u8>>> = std::cell::RefCell::new(Default::default());
}
/// The hash of the terms `b`, kept so that a placement shows them.
fn known(b: Vec<u8>) -> [u8; 32] {
    let h = kpf_protocol::committee::blake2b(&b);
    TERMS.with(|m| m.borrow_mut().insert(h, b));
    h
}
/// The terms of the hash `h`, whole where this file made them.
fn shown(h: &[u8; 32]) -> Vec<u8> {
    TERMS.with(|m| m.borrow().get(h).cloned()).unwrap_or_else(|| h.to_vec())
}

fn place(w: &W, o: &EitherOrder, n: u32) -> OLive<EitherOrder> {
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let who = w.who_of(&o.owner);
    let f = coin(who, n);
    let b = eb::place_behind(&w.lib, &anchor, &w.script("KpfOrderPlace"), o, &shown(&o.tpl), w.payer(who, &f)).expect("a placement");
    let sg = ok(&format!("an order placed ({} {} {} {})", n, o.direction, o.left, o.margin), &b, &w.keys);
    w.note_stack("KpfOrderPlace", &sg, 1);
    find(w, &sg, &o.hash(), *o, 6_000)
}

/// The match of `long` and `short` with the reserves behind `a` and `b`, built (not run).
#[allow(clippy::too_many_arguments)]
fn match_built(w: &W, long: &OLive<EitherOrder>, short: &OLive<EitherOrder>, a: Option<&Opened>, b: Option<&Opened>, n: i64, x: i64) -> (OBuilt, eb::MatchedBehind) {
    let (t1, t2) = w.takes();
    let ba = a.map(|o| Behind { reserve: &o.r, seed: o.seed, row: 0, take: &t1 });
    let bb = b.map(|o| Behind { reserve: &o.r, seed: o.seed, row: 0, take: if a.is_some() { &t2 } else { &t1 } });
    let f = coin(&w.f, 40);
    eb::match_behind(&w.lib, &w.tpl(), long, short, ba.as_ref(), bb.as_ref(), &w.script("KpfOrderMatchBehind"), n, x, w.payer(&w.f, &f)).expect("a match")
}

struct Entered {
    pos: OLive<Either>,
    ra: Option<OLive<Reserve>>,
    rb: Option<OLive<Reserve>>,
    sg: OSigned,
}

#[allow(clippy::too_many_arguments)]
fn enter(w: &W, long: &OLive<EitherOrder>, short: &OLive<EitherOrder>, a: Option<&Opened>, b: Option<&Opened>, n: i64, x: i64) -> Entered {
    let (bt, mb) = match_built(w, long, short, a, b, n, x);
    let sg = ok("a match", &bt, &w.keys);
    w.note_stack("KpfOrderMatchBehind", &sg, 2);
    if a.is_some() {
        w.note_stack("KpfResTakeLeg", &sg, 4);
    }
    if b.is_some() {
        w.note_stack("KpfResTakeLeg", &sg, if a.is_some() { 6 } else { 4 });
    }
    let pos = find(w, &sg, &mb.m.position.hash(), mb.m.position.clone(), 6_000);
    let ra = mb.a.map(|r| find(w, &sg, &r.hash(), r, 6_000));
    let rb = mb.b.map(|r| find(w, &sg, &r.hash(), r, 6_000));
    Entered { pos, ra, rb, sg }
}

/// The end `kind` on `side` at the price `p`: stated, applied. Returns the note written and the statement's end.
fn end(w: &W, pos: &OLive<Either>, kind: i64, side: i64, p: i64, n: u32) -> (OLive<EitherNote>, EitherEnd, OSigned) {
    let st_key = pos.s.x.key_of(stater_of(kind, side)).unwrap();
    let who = w.who_of(&st_key);
    let f = coin(who, n);
    let (b, st, _, e) = end_built1(&w.lib, pos, &w.script(pos.s.named("KpfBiStateBehind")), kind, side, p, T0, w.payer(who, &f)).expect("a statement");
    let sg = ok("a statement", &b, &w.keys);
    w.note_stack(pos.s.named("KpfBiStateBehind"), &sg, 1);
    let live = nth(&sg, 0, st, LANDED);
    let f = coin(&w.f, n + 1);
    let sa = ok("a statement applied", &tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.f, &f)).expect("applied"), &w.keys);
    let note = find(w, &sa, &e.note.hash(), e.note, 6_600);
    assert_eq!(note.value, e.note_value as u64, "the note holds what the end says");
    (note, e, sa)
}

fn apply(w: &W, r: &OLive<Reserve>, note: &OLive<EitherNote>, leg: Option<&kpf_protocol::cross::XLeg>, n: u32) -> (OSigned, Applied) {
    let f = coin(&w.f, n);
    let legs: Vec<kpf_protocol::cross::XLeg> = leg.into_iter().copied().collect();
    let (b, a) = eb::apply_behind(&w.lib, r, note, &legs, &w.script(eb::payer_of(legs.len())), w.payer(&w.f, &f)).expect("a note applied");
    let sg = ok("a note applied", &b, &w.keys);
    w.note_stack(eb::payer_of(legs.len()), &sg, 1);
    (sg, a)
}

/// A note of its legs applied by the payer of their number.
fn apply_legs(w: &W, r: &OLive<Reserve>, note: &OLive<EitherNote>, legs: &[kpf_protocol::cross::XLeg], n: u32) -> (OSigned, Applied) {
    let f = coin(&w.f, n);
    let (b, a) = eb::apply_behind(&w.lib, r, note, legs, &w.script(eb::payer_of(legs.len())), w.payer(&w.f, &f)).expect("a note applied");
    let sg = ok("a note of its legs applied", &b, &w.keys);
    w.note_stack(eb::payer_of(legs.len()), &sg, 1);
    (sg, a)
}

/// Every row empty; the basis what the reserve still owes its claims (nothing where it owes none).
fn empty(r: &Reserve) {
    assert!(r.rows.iter().all(|x| x.net == 0 && x.gross == 0), "every row of the reserve is empty");
    assert_eq!((r.basis, r.gross_sum()), (r.owed - r.claims.paid1 - r.claims.paid2, 0));
}


// ---------------------------------------------------------------- the audit's own

fn at<T>(mut o: OLive<T>, daa: u64) -> OLive<T> {
    o.daa = daa;
    o
}
fn paid(sg: &OSigned, key: &[u8; 32]) -> i64 {
    sg.tx.outputs.iter().filter(|o| o.script_public_key == kpf_protocol::tx::p2pk_spk(key)).map(|o| o.value as i64).sum()
}

/// A reserve opened with the moving part `forge` makes of the honest one, its id the hash of what that part says: what
/// the engine says of the opening, and the reserve as it would stand.
fn open_forged(w: &W, owner: &Keypair, held: i64, n: u32, forge: impl Fn(&Reserve) -> Vec<u8>) -> (Result<OSigned, No>, Reserve, Vec<u8>) {
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let f = coin(owner, n);
    let (b, r) = eb::reserve_open_bilateral(&w.lib, &anchor, &w.script("KpfResOpenBilateral"), terms(), w.tpl().committee, xk(owner), held, 1_000, w.payer(owner, &f)).expect("an opening");
    let mut mv = forge(&r);
    let sid = blake2b(&[&thb::reserve_seed(&anchor)[..], &w.tpl().committee, &r.terms(), &mv[93..120]].concat());
    mv[139..171].copy_from_slice(&sid);
    let h = blake2b(&[[&[0x20u8][..], &r.fixed_hash()[..]].concat(), mv.clone()].concat());
    let mut b = with_arg(&b, 1, 4, Arg::V(silverscript_abi::ArtifactValue::Bytes(mv.clone())));
    b.tx.outputs[0].script_public_key = hash_spk(&w.lib, &h);
    (run(&b, &w.keys), r, mv)
}

/// A24C-2 (decision A24C-F2): `KpfResOpenBilateral` holds the whole moving part to an empty reserve's. A count far below
/// nothing of what the reserve is owed, which wrote its claims off, is refused, and so is every other byte its owner
/// does not choose: each push byte, the second key, what it owes, the dispute period, the basis and the call.
#[test]
fn a24c_2_a_reserve_is_opened_empty_byte_for_byte() {
    let w = world();
    let (sg, r, mv) = open_forged(&w, &w.a, 20 * KAS, 100, |r| r.moving());
    assert_eq!(mv, r.moving(), "the honest opening's id is the one computed here");
    assert!(sg.is_ok(), "the honest opening stands");
    assert!(reserve_opened_of(&r.terms(), &mv).is_some());
    let at_one = |what: &str, got: Result<OSigned, No>| match got {
        Err(No::Engine(i, _)) => assert!(i.contains(&1), "{what}: refused at {i:?}"),
        Err(No::Builder(m)) => panic!("{what}: {m}"),
        Ok(_) => panic!("{what}: ACCEPTED"),
    };
    // The review's opening: a million KAS below nothing owed to it. And above nothing.
    for owed_to in [-1_000_000 * KAS, -1, 1, 1_000_000 * KAS] {
        at_one("a count of what it is owed", open_forged(&w, &w.a, 14 * KAS, 100, |r| Reserve { cooldown: owed_to, ..*r }.moving()).0);
    }
    // Every byte but the four fields its owner chooses (its key, what it holds, its max delay, its bond rate) and the id.
    let chosen = |i: usize| (1..33).contains(&i) || (67..75).contains(&i) || (94..102).contains(&i) || (112..120).contains(&i) || (139..171).contains(&i);
    let mut tried = 0;
    for at in (0..171).filter(|i| !chosen(*i)) {
        let got = open_forged(&w, &w.a, 20 * KAS, 100, |r| {
            let mut m = r.moving();
            m[at] ^= 0x01;
            m
        });
        at_one(&format!("byte {at}"), got.0);
        tried += 1;
    }
    assert_eq!(tried, 171 - 32 - 8 - 8 - 8 - 32);
}

/// The first step of `back` on the called reserve `r`: when its output landed written in the call's place, by anyone,
/// whatever it holds. Another time than that is refused.
fn dated(w: &W, r: &OLive<Reserve>, k: u32) -> OLive<Reserve> {
    let s = w.script("KpfResWithdrawBilateral");
    let next = call_dated(&r.s, r.daa as i64).expect("a call with no time yet");
    let f = coin(&w.f, k);
    let b = eb::back_behind_as(&w.lib, r, &s, &next, w.payer(&w.f, &f)).expect("built");
    let wrong = r.daa as i64 - 1;
    let early = eb::back_behind_as(&w.lib, r, &s, &Reserve { called: wrong, ..next }, w.payer(&w.f, &f)).expect("built");
    refused_at("the call's time a DAA earlier", &with_arg(&early, 1, 7, iv(wrong)), &w.keys, 1);
    let sg = ok("the call's time written", &b, &w.keys);
    find(w, &sg, &next.hash(), next, r.daa + 10)
}

/// Two claims of a called reserve, `parts` of which take a part of the level, then every claim counted whole by anyone
/// (`back`), then both paid whole, the first claim first or last. Returns what each key was paid and the reserve left.
fn claims_in_order(parts: [bool; 2], first_first: bool) -> ([i64; 2], Reserve) {
    let w = world();
    let rb = open(&w, &w.b, 900 * KAS, 100);
    // C and W long 1 each at 100 against R short, long ago.
    let (p0, p1) = (10 * P10, 22 * P10);
    let mut old = vec![];
    let mut now = Opened { r: rb.r.clone(), seed: rb.seed };
    for (i, who) in [&w.c, &w.w].into_iter().enumerate() {
        let k = 101 + 10 * i as u32;
        let long = place(&w, &order(&w, who, None, 1, SC, p0, 20 * KAS, true), k);
        let short = place(&w, &order(&w, &w.b, Some(&now), 2, SC, p0, 0, true), k + 1);
        let e = enter(&w, &long, &short, None, Some(&now), SC, p0);
        now = Opened { r: e.rb.clone().unwrap(), seed: rb.seed };
        old.push(e.pos);
    }
    // The market is at 220 now. A long 20 at 220 against R short, and no gain in it.
    let long = place(&w, &order(&w, &w.a, None, 1, 20 * SC, p1, 500 * KAS, true), 121);
    let short = place(&w, &order(&w, &w.b, Some(&now), 2, 20 * SC, p1, 0, true), 122);
    let e2 = enter(&w, &long, &short, None, Some(&now), 20 * SC, p1);
    let mut r = e2.rb.clone().unwrap();
    // C and W close at 220: 120 KAS asked each, 5 of them the floor. R is called by the first.
    let mut got = [0i64; 2];
    let mut claims = vec![];
    for i in 0..2 {
        let (note, _, _) = end(&w, &old[i], KIND_POSITION_CLOSE, SIDE_A, p1, 130 + 4 * i as u32);
        let (sg, a) = apply(&w, &r, &note, Some(&w.tpl().leg(SC, p0)), 132 + 4 * i as u32);
        got[i] += a.to_key;
        r = find(&w, &sg, &a.reserve.hash(), a.reserve, 7_000);
        let (cn, _) = a.claim.expect("a claim");
        claims.push(find(&w, &sg, &cn.hash(), cn, 7_000));
    }
    assert_eq!(r.s.called, 1);
    let pay = |r: &OLive<Reserve>, c: &OLive<EitherNote>, n: u32| {
        let f = coin(&w.f, n);
        let (b, sp) = eb::call_pay_behind(&w.lib, r, c, &w.script("KpfResCallPayBilateral"), w.payer(&w.f, &f)).expect("a part");
        let sg = ok("a part", &b, &w.keys);
        let c2 = sp.again.map(|a| find(&w, &sg, &a.hash(), a, 7_100));
        // (What a key has of its claim: the part, and no more of the claim's own coins than the claim's least.)
        (find(&w, &sg, &sp.reserve.hash(), sp.reserve, 7_100), c2, sp.paid)
    };
    for i in 0..2 {
        if parts[i] {
            let (r2, c2, p) = pay(&r, &claims[i], 140 + i as u32);
            got[i] += p;
            r = r2;
            claims[i] = c2.expect("the claim stays");
            // The attack of the review: the part keeps R called. The rest is not due while A's leg is open.
            let f = coin(&w.f, 145);
            assert!(eb::call_pay_behind(&w.lib, &r, &claims[i], &w.script("KpfResCallPayBilateral"), w.payer(&w.f, &f)).is_err(), "the level holds the rest");
            let next = Reserve { called: 0, ..r.s }.with_level(0, r.s.owed, r.s.calls() + 1);
            let f = coin(&w.b, 146);
            refused_at("a reserve not called after a part", &eb::back_behind_as(&w.lib, &r, &w.script("KpfResWithdrawBilateral"), &next, w.payer(&w.b, &f)).expect("built"), &w.keys, 1);
        }
    }
    // Anyone counts every claim whole.
    let begun = parts[0] || parts[1];
    r = dated(&w, &r, 149);
    let f = coin(&w.f, 150);
    let (b, next) = eb::back_behind(&w.lib, &r, &w.script("KpfResWithdrawBilateral"), w.payer(&w.f, &f)).expect("brought back");
    assert_eq!((next.called, next.cr(), next.eu()), (if begun { r.s.called } else { 0 }, r.s.owed, 0));
    let sg = ok("every claim counted whole", &b, &w.keys);
    r = find(&w, &sg, &next.hash(), next, 7_200);
    if begun {
        // Not again: every claim counts whole already.
        assert!(brought_back(&r.s).is_err());
        let again = r.s.with_level(0, r.s.owed, r.s.calls() + 1);
        let f = coin(&w.f, 151);
        refused_at("the same again", &eb::back_behind_as(&w.lib, &r, &w.script("KpfResWithdrawBilateral"), &again, w.payer(&w.f, &f)).expect("built"), &w.keys, 1);
    }
    for i in if first_first { [0, 1] } else { [1, 0] } {
        if begun {
            let (r2, c2, p) = pay(&r, &claims[i], 160 + i as u32);
            assert!(c2.is_none(), "the claim is paid whole");
            got[i] += p;
            r = r2;
        } else {
            let (sg, a) = apply(&w, &r, &claims[i], None, 160 + i as u32);
            got[i] += a.to_key;
            r = find(&w, &sg, &a.reserve.hash(), a.reserve, 7_300);
        }
    }
    assert_eq!((r.s.called, r.s.owed, r.s.eu(), r.s.cr()), (0, 0, 0, 0), "the call ended with the last claim, A's leg open");
    // The owner is free again: it withdraws what its legs do not keep.
    let most = r.s.held - kept(&r.s).expect("what it keeps").max(r.s.floors());
    assert!(withdrawn(&r.s, most.max(1)).is_ok() == (most > 0));
    (got, r.s)
}

/// A24C-3 (decision A24C-F4): one part paid no longer keeps a solvent reserve called. Anyone counts every claim of it
/// whole at once, and each is paid whole, C's part or W's or both or none taken first, in either order: the same coins to
/// each and the same reserve left.
#[test]
fn a24c_3_a_solvent_reserve_pays_its_claims_whole_in_any_order() {
    let mut all = vec![];
    for parts in [[true, false], [false, true], [true, true], [false, false]] {
        for first_first in [true, false] {
            let (got, r) = claims_in_order(parts, first_first);
            assert_eq!(got, [120 * KAS, 120 * KAS], "parts {parts:?}, the first first {first_first}");
            all.push((r.held, r.floors(), r.basis, r.rows_bytes()));
        }
    }
    assert!(all.iter().all(|x| *x == all[0]), "one reserve left, whatever the order");
}

/// A24C-3, the other side of the test: a reserve that holds less than its floors and what its claims are still owed is
/// not brought back, by a sompi, whatever was paid.
#[test]
fn a24c_3_a_reserve_short_by_a_sompi_is_not_brought_back() {
    let w = world();
    let rb = open(&w, &w.b, 900 * KAS, 100);
    let book = |held: i64, paid1: i64, paid2: i64| {
        let mut s = rb.r.s;
        s.held = held;
        s.owed = 100 * KAS;
        s.called = 1;
        s.claims.paid1 = paid1;
        s.claims.paid2 = paid2;
        let s = s.with_level(5 * KAS, 0, 3);
        OLive { s, value: (held + KAS) as u64, ..rb.r.clone() }
    };
    for (paid1, paid2) in [(0, 0), (30 * KAS, 0), (0, 20 * KAS), (30 * KAS, 20 * KAS)] {
        let need = 100 * KAS - paid1 - paid2 + rb.r.s.floors();
        let full = book(need, paid1, paid2);
        let f = coin(&w.f, 101);
        let (b, next) = eb::back_behind(&w.lib, &OLive { s: Reserve { called: 5_000, ..full.s }, ..full.clone() }, &w.script("KpfResWithdrawBilateral"), w.payer(&w.f, &f)).expect("holds it to the sompi");
        ok("brought back", &b, &w.keys);
        assert_eq!((next.called, next.cr()), ((paid1 + paid2 > 0) as i64 * 5_000, 100 * KAS - paid2));
        let short = book(need - 1, paid1, paid2);
        assert!(brought_back(&Reserve { called: 5_000, ..short.s }).is_err());
        let next = Reserve { held: need - 1, ..next };
        let f = coin(&w.f, 102);
        refused_at("a sompi short", &eb::back_behind_as(&w.lib, &OLive { s: Reserve { called: 5_000, ..short.s }, ..short.clone() }, &w.script("KpfResWithdrawBilateral"), &next, w.payer(&w.f, &f)).expect("built"), &w.keys, 1);
    }
}

/// A24C-3, what `back` does not promise. It counts the floors of the open legs and no gain of theirs, as it did before a
/// part was paid: a leg whose close lands after it has its floor whole and, beyond it, what is left once the claims
/// before it are whole. C (its claim 115) and A (long 20 at 220, the price at 270, due 1,000) face an R of 900 KAS. Where
/// A's note is applied before anyone brings R back, both have the same multiple of their floors; where a dispute held A's
/// close (an answer RIGHT waits 1,200 DAA, a lapse 1,800) and C's claim was counted whole meanwhile, C has it whole. The
/// same coins leave R either way, A's floor is untouched, and nothing A does or fails to do closes `back` to anyone.
#[test]
fn a24c_3_what_a_later_close_is_left_by_back() {
    let run_with = |a_first: bool| {
        let w = world();
        let rb = open(&w, &w.b, 900 * KAS, 100);
        let (p0, p1, p2) = (10 * P10, 22 * P10, 27 * P10);
        let long = place(&w, &order(&w, &w.c, None, 1, SC, p0, 20 * KAS, true), 101);
        let short = place(&w, &order(&w, &w.b, Some(&rb), 2, SC, p0, 0, true), 102);
        let e1 = enter(&w, &long, &short, None, Some(&rb), SC, p0);
        let rb = Opened { r: e1.rb.clone().unwrap(), seed: rb.seed };
        let long = place(&w, &order(&w, &w.a, None, 1, 20 * SC, p1, 500 * KAS, true), 103);
        let short = place(&w, &order(&w, &w.b, Some(&rb), 2, 20 * SC, p1, 0, true), 104);
        let e2 = enter(&w, &long, &short, None, Some(&rb), 20 * SC, p1);
        let mut r = e2.rb.clone().unwrap();
        let held = r.s.held;
        let (nc, _, _) = end(&w, &e1.pos, KIND_POSITION_CLOSE, SIDE_A, p1, 105);
        let (na, _, _) = end(&w, &e2.pos, KIND_POSITION_CLOSE, SIDE_A, p2, 107);
        let (sg, a) = apply(&w, &r, &nc, Some(&w.tpl().leg(SC, p0)), 109);
        let (mut c, mut got_a) = (a.to_key, 0);
        r = find(&w, &sg, &a.reserve.hash(), a.reserve, 7_000);
        let (cn, _) = a.claim.unwrap();
        let mut claims = vec![(find(&w, &sg, &cn.hash(), cn, 7_000), true)];
        let mut n = 110;
        for step in if a_first { [0, 1] } else { [1, 0] } {
            n += 2;
            if step == 0 {
                let (sg, a) = apply(&w, &r, &na, Some(&w.tpl().leg(20 * SC, p1)), n);
                got_a += a.to_key;
                assert!(a.to_key >= 220 * KAS, "A's floor at once");
                r = find(&w, &sg, &a.reserve.hash(), a.reserve, 7_000);
                let (cn, _) = a.claim.unwrap();
                claims.push((find(&w, &sg, &cn.hash(), cn, 7_000), false));
            } else if back_next(&r.s, r.daa as i64).is_ok() {
                r = dated(&w, &r, 128);
                let next = brought_back(&r.s).expect("the call's wait over");
                let f = coin(&w.f, n);
                let (b, _) = eb::back_behind(&w.lib, &r, &w.script("KpfResWithdrawBilateral"), w.payer(&w.f, &f)).expect("brought back");
                let sg = ok("brought back", &b, &w.keys);
                r = find(&w, &sg, &next.hash(), next, 7_100);
                // (Not called: the payer pays C's claim whole before A's note lands.)
                let (sg, a) = apply(&w, &r, &claims[0].0, None, n + 1);
                c += a.to_key;
                claims.clear();
                r = find(&w, &sg, &a.reserve.hash(), a.reserve, 7_100);
            }
        }
        // The rest by the shares.
        for k in 0..12u32 {
            let Some(i) = (0..claims.len()).find(|i| share_paid(&r.s, &claims[*i].0.s, claims[*i].0.value as i64).is_ok()) else { break };
            let f = coin(&w.f, 130 + k);
            let (b, sp) = eb::call_pay_behind(&w.lib, &r, &claims[i].0, &w.script("KpfResCallPayBilateral"), w.payer(&w.f, &f)).expect("a share");
            let sg = ok("a share", &b, &w.keys);
            if claims[i].1 { c += sp.paid } else { got_a += sp.paid }
            r = find(&w, &sg, &sp.reserve.hash(), sp.reserve, 7_200);
            match sp.again {
                Some(g) => claims[i].0 = find(&w, &sg, &g.hash(), g, 7_200),
                None => { claims.remove(i); }
            }
        }
        (c, got_a, held, r.s.held)
    };
    let (c1, a1, held, left1) = run_with(true);
    let (c2, a2, _, left2) = run_with(false);
    println!("A's note first: C {} A {}; back first: C {} A {}; R held {}", c1 as f64 / 1e8, a1 as f64 / 1e8, c2 as f64 / 1e8, a2 as f64 / 1e8, held as f64 / 1e8);
    assert_eq!((c2, left2 < KAS, left1 < KAS), (120 * KAS, true, true));
    assert!(c1 < c2 && a1 > a2 && a2 >= 220 * KAS);
    assert!(((c1 + a1) - (c2 + a2)).abs() < KAS, "the same coins leave R");
}

/// B's ticket on `pos` of leg 1, below `lo` keeping `keep` units, its fee `fee`, holding `value`.
fn ticket(w: &W, pos: &OLive<Either>, side: i64, lo: i64, keep: i64, fee: i64, value: i64, n: u32) -> OLive<kpf_protocol::exit::ExitNote> {
    use kpf_protocol::exit;
    let hu = exit::ticket_h_249(&pos.s, side, 1, keep, 0).expect("the ticket's h");
    let key = pos.s.x.key_of(side).unwrap();
    let note = exit::ExitNote { hu, key, side, lo, hi: 0, after: 0, expiry: 0, fee, k: 1, keep_lo: keep, keep_hi: 0 };
    note.check(value).expect("a ticket the script places");
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let who = w.who_of(&key);
    let f = vec![KeyUtxo { amount: 2_500 * KAS as u64, ..fund_at(key, n, 6_000) }];
    let b = tb::bilateral_offer_place_as(&w.lib, &anchor, &w.script("KpfOfferPlaceBilateral"), &note.offer(), value as u64, w.payer(who, &f)).expect("a placement");
    let sg = ok("a ticket placed", &b, &w.keys);
    find(w, &sg, &note.hash(), note, 6_000)
}

/// Output `i` of `b` holding `d` more, the funder's change `d` less.
fn moved(b: &OBuilt, i: usize, d: i64) -> OBuilt {
    let mut c = b.clone();
    let ch = c.change.expect("a change");
    c.tx.outputs[i].value = (c.tx.outputs[i].value as i64 + d) as u64;
    c.tx.outputs[ch].value = (c.tx.outputs[ch].value as i64 - d) as u64;
    c
}

/// A24C-4 (decision A24C-F1): the audit's attack. The owner's ticket on a small position of its friend carries a fee of
/// all that the reserve holds free, and its part stands. The fee is now the ticket's own coins: the statement holds it,
/// the ticket is written again that much less, and R keeps every coin. A, due a gain of 100 KAS, is paid it whole.
#[test]
fn a24c_4_a_tickets_fee_is_the_tickets_own_coins() {
    let w = world();
    let p15 = P10 * 15 / 10;
    let rb = open(&w, &w.b, 300 * KAS, 100);
    // A long 20 at 10 against R short. The market goes to 15.
    let long = place(&w, &order(&w, &w.a, None, 1, 20 * SC, P10, 30 * KAS, true), 101);
    let short = place(&w, &order(&w, &w.b, Some(&rb), 2, 20 * SC, P10, 0, true), 102);
    let e1 = enter(&w, &long, &short, None, Some(&rb), 20 * SC, P10);
    let rb = Opened { r: e1.rb.clone().unwrap(), seed: rb.seed };
    // The owner's friend C long 2 at 15, the market, against R short.
    let long = place(&w, &order(&w, &w.c, None, 1, 2 * SC, p15, 10 * KAS, true), 103);
    let short = place(&w, &order(&w, &w.b, Some(&rb), 2, 2 * SC, p15, 0, true), 104);
    let e2 = enter(&w, &long, &short, None, Some(&rb), 2 * SC, p15);
    let r = e2.rb.clone().unwrap();
    assert!(withdrawn(&r.s, KAS).is_err(), "the owner's withdrawal takes nothing");
    let f = coin(&w.b, 105);
    let next = Reserve { held: r.s.held - KAS, ..r.s };
    refused_at("a withdrawal", &eb::withdraw_behind_as(&w.lib, &r, &w.script("KpfResWithdrawBilateral"), KAS, &next, w.payer(&w.b, &f)).expect("built"), &w.keys, 1);
    // B's ticket on C's position: a level the price is below already, half the leg kept, its fee all that R holds free.
    let fee = r.s.held - r.s.floors();
    let nt = ticket(&w, &e2.pos, SIDE_B, 100 * P10, SC, fee, fee + KAS, 106);
    let pos0 = e2.pos.value as i64;
    let state = |pos: &OLive<Either>, n: u32| {
        let f = coin(&w.w, n);
        eb::ticket_part_behind(&w.lib, pos, &nt, &w.script("KpfBiStateBehind"), SIDE_B, p15, T0, xk(&w.w), None, w.payer(&w.w, &f)).expect("a ticket's part")
    };
    let (b, st, tk, m) = state(&e2.pos, 107);
    assert_eq!((m.amount, st.held), (fee, pos0 + fee), "the statement holds the fee beside the position's coins");
    // The engine holds both: a sompi less in the statement, or a sompi less in the ticket, is refused.
    let at = |h: &[u8; 32]| b.tx.outputs.iter().position(|o| o.script_public_key == hash_spk(&w.lib, h)).unwrap();
    assert_eq!(b.tx.outputs[at(&nt.s.hash())].value as i64, nt.value as i64 - fee);
    refused_at("the fee not in the statement", &moved(&b, 0, -1), &w.keys, 1);
    refused_at("the ticket a sompi short", &moved(&b, at(&nt.s.hash()), -1), &w.keys, 1);
    let sg = ok("a ticket's part stated", &b, &w.keys);
    let on = e2.pos.s.bound_by(KIND_POSITION_WITHDRAW, SIDE_B, T0, &xk(&w.w));
    let live = nth(&sg, 0, st, LANDED);
    // The end disputed and answered: RIGHT.
    let fd = coin(&w.a, 108);
    let (bp, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.a), 0, w.payer(&w.a, &fd)).expect("a dispute");
    let sd = ok("a dispute", &bp, &w.keys);
    let q = nth(&sd, 0, q, DISPUTED);
    let fa = coin(&w.f, 109);
    let (ba, right) = eb::answer_withdraw_behind(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerWithdrawBehind"), xk(&w.f), w.payer(&w.f, &fa), None).expect("an answer");
    assert!(right);
    ok("the end answered", &ba, &w.keys);
    // Applied: the statement pays the fee, and R none of it. The reserve written as it was before the fix is refused.
    let f = coin(&w.f, 110);
    let script = w.script("KpfBiApplyWithdrawBehind");
    let (b, ma) = eb::apply_mark_behind(&w.lib, &live, &on, &tk, &r, &script, w.payer(&w.f, &f)).expect("an apply");
    assert!(ma.whole);
    let old = MarkApplied { reserve: Reserve { held: ma.reserve.held - fee, ..ma.reserve }, moved: ma.moved - fee, ..ma.clone() };
    let f = coin(&w.f, 110);
    refused_at("the fee out of R", &eb::apply_mark_behind_as(&w.lib, &live, &on, &tk, &r, &script, &old, w.payer(&w.f, &f)).expect("built"), &w.keys, 1);
    let sg = ok("the part applied", &b, &w.keys);
    assert_eq!(paid(&sg, &xk(&w.w)), fee + st.bond, "the stater has the fee, the owner's own coins");
    let after = nth(&sg, 0, ma.position.clone(), 7_000);
    assert_eq!(after.value as i64, ma.position.pot(), "the position holds its margins and its least");
    assert_eq!(ma.reserve.held, r.s.held, "R paid nothing: the price is the entry's");
    let r = find(&w, &sg, &ma.reserve.hash(), ma.reserve, 7_000);
    // A closes at 15 and is paid its gain whole.
    let (note, _, _) = end(&w, &e1.pos, KIND_POSITION_CLOSE, SIDE_A, p15, 111);
    assert_eq!(note.s.asked, 100 * KAS);
    let (_, a) = apply(&w, &r, &note, Some(&w.tpl().leg(20 * SC, P10)), 113);
    assert_eq!(a.to_key, 100 * KAS);
}

/// A24C-F1, the hole beside the review's: a close through a ticket of a side behind paid its fee out of what the other
/// side lost, down to a note's least, so that an owner took its reserve's winnings to a key of its own while others were
/// owed by it. The note now brings the reserve all of it, both where one side is behind and where both are.
#[test]
fn a24c_4_a_tickets_close_brings_the_reserve_all_it_won() {
    let w = world();
    let n = 10 * SC;
    let p9 = P10 * 9 / 10;
    for both in [false, true] {
        let ra = both.then(|| open(&w, &w.a, 100 * KAS, 99));
        let rb = open(&w, &w.b, 100 * KAS, 100);
        let long = place(&w, &order(&w, &w.a, ra.as_ref(), 1, n, P10, if both { 0 } else { 30 * KAS }, true), 101);
        let short = place(&w, &order(&w, &w.b, Some(&rb), 2, n, P10, 0, true), 102);
        let e = enter(&w, &long, &short, ra.as_ref(), Some(&rb), n, P10);
        // The price falls to 9: B's reserve won 10 KAS of A. The fee is all of it and what the note could spare.
        let fee = 10 * KAS + 80_000_000;
        let nt = ticket(&w, &e.pos, SIDE_B, P10, 0, fee, fee + KAS, 103);
        let f = coin(&w.w, 104);
        let (b, st, tk, en) = eb::exit_behind(&w.lib, &e.pos, &nt, &w.script("KpfBiStateBehind"), SIDE_B, &[p9], T0, xk(&w.w), None, w.payer(&w.w, &f)).expect("a ticket's close");
        let sg = ok("a ticket's close", &b, &w.keys);
        let on = e.pos.s.bound_by(KIND_POSITION_CLOSE, SIDE_B, T0, &xk(&w.w));
        let plain = on.ended(KIND_POSITION_CLOSE, SIDE_B, 1, &tk.rows, &xk(&w.w), e.pos.value as i64).expect("a close's end");
        assert_eq!((en.note, en.note_value, en.due), (plain.note, plain.note_value, plain.due), "the end is any close's");
        if !both {
            assert_eq!(en.note_value, 11 * KAS, "R's note holds A's loss and the least");
        }
        // The audit's outputs: the note the fee less. The state takes what it sums; the end is answered WRONG.
        let mut list = st.outs.list().to_vec();
        list[0].value -= fee.min(list[0].value - 20_000_000);
        let lie = Outs::of(&list).unwrap();
        assert!(on.end_right(KIND_POSITION_CLOSE, &tk, &xk(&w.w), &st.outs, st.held));
        assert!(!on.end_right(KIND_POSITION_CLOSE, &tk, &xk(&w.w), &lie, st.held));
        for (outs, want) in [(st.outs, true), (lie, false)] {
            let s2 = Statement { outs, ..st };
            let mut b2 = with_arg(&b, 1, 8, Arg::V(silverscript_abi::ArtifactValue::Bytes(outs.bytes())));
            b2.tx.outputs[0].script_public_key = hash_spk(&w.lib, &s2.hash());
            let sg = ok("stated", &b2, &w.keys);
            let live = nth(&sg, 0, s2, LANDED);
            let fd = coin(&w.a, 105);
            let (bp, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.a), 0, w.payer(&w.a, &fd)).expect("a dispute");
            let sd = ok("a dispute", &bp, &w.keys);
            let q = nth(&sd, 0, q, DISPUTED);
            let fa = coin(&w.f, 106);
            let (ba, right) = eb::answer_close_behind(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerCloseBehind"), xk(&w.f), w.payer(&w.f, &fa), None).expect("an answer");
            assert_eq!(right, want);
            ok("the end answered", &ba, &w.keys);
            let fa = coin(&w.f, 106);
            let (bx, _) = eb::answer_close_behind(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerCloseBehind"), xk(&w.f), w.payer(&w.f, &fa), Some(!want)).expect("an answer");
            refused_at("the other verdict", &bx, &w.keys, 1);
        }
        let live = nth(&sg, 0, st, LANDED);
        let f = coin(&w.f, 107);
        let sa = ok("the close applied", &tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.f, &f)).expect("applied"), &w.keys);
        assert_eq!(paid(&sa, &xk(&w.w)), fee + st.bond);
        find(&w, &sa, &en.note.hash(), en.note, 6_600);
    }
}

/// A24C-F1, a failed execution: its fee stays in the position, never the sender's, and the ticket's next execution takes
/// it there and nothing more of the ticket. Given back here by the apply, of a reserve that would not pay.
#[test]
fn a24c_4_a_failed_execution_costs_a_ticket_its_fee_once() {
    let w = world();
    let n = 10 * SC;
    let fee = 20_000_000;
    // (R holds what the take asks and less than A would gain at 13.)
    let rb = open(&w, &w.b, 20 * KAS, 100);
    let long = place(&w, &order(&w, &w.a, None, 1, n, P10, 30 * KAS, true), 101);
    let short = place(&w, &order(&w, &w.b, Some(&rb), 2, n, P10, 0, true), 102);
    let e = enter(&w, &long, &short, None, Some(&rb), n, P10);
    let r = e.rb.clone().unwrap();
    let nt = ticket(&w, &e.pos, SIDE_B, 100 * P10, 5 * SC, fee, KAS, 103);
    let p13 = P10 * 13 / 10;
    let part = |pos: &OLive<Either>, nt: &OLive<kpf_protocol::exit::ExitNote>, x: i64, t0: i64, k: u32| {
        let f = coin(&w.w, k);
        let (b, st, tk, _) = eb::ticket_part_behind(&w.lib, pos, nt, &w.script("KpfBiStateBehind"), SIDE_B, x, t0, xk(&w.w), None, w.payer(&w.w, &f)).expect("a ticket's part");
        let sg = ok("a ticket's part stated", &b, &w.keys);
        let on = pos.s.bound_by(KIND_POSITION_WITHDRAW, SIDE_B, t0, &xk(&w.w));
        let nt2 = find(&w, &sg, &nt.s.hash(), nt.s, t0 as u64 + 10);
        (nth(&sg, 0, st, t0 as u64 + 10), on, tk, nt2)
    };
    // The first takes the fee of the ticket, and is given back: R would not hold its floors after A's gain of 30.
    let (live, on, tk, nt2) = part(&e.pos, &nt, p13, T0, 104);
    assert_eq!(nt2.value as i64, nt.value as i64 - fee);
    let f = coin(&w.f, 105);
    let (b, ma) = eb::apply_mark_behind(&w.lib, &live, &on, &tk, &r, &w.script("KpfBiApplyWithdrawBehind"), w.payer(&w.f, &f)).expect("an apply");
    assert!(!ma.whole, "given back");
    refused_at("the fee to whoever sends it", &moved(&b, 0, -1), &w.keys, 1);
    let sg = ok("given back", &b, &w.keys);
    assert_eq!(paid(&sg, &xk(&w.w)), live.s.bond, "the stater has its bond and no fee");
    let back = nth(&sg, 0, ma.position.clone(), 7_200);
    assert_eq!((ma.position.clone(), back.value as i64), (e.pos.s.clone(), e.pos.value as i64 + fee), "the position, holding the fee");
    let r = find(&w, &sg, &ma.reserve.hash(), ma.reserve, 7_200);
    // The next takes it there: the ticket is written again whole. A sompi less in the statement is refused.
    let (q, on, tk, nt3) = part(&back, &nt2, P10, 7_300, 106);
    assert_eq!((nt3.value, q.s.held), (nt2.value, back.value as i64), "nothing more of the ticket");
    // Applied, the fee is the stater's, and the position holds what it must.
    let f = coin(&w.f, 107);
    let (b, ma) = eb::apply_mark_behind(&w.lib, &q, &on, &tk, &r, &w.script("KpfBiApplyWithdrawBehind"), w.payer(&w.f, &f)).expect("an apply");
    assert!(ma.whole, "{:?}", ma.why);
    let sg = ok("applied", &b, &w.keys);
    assert_eq!(paid(&sg, &xk(&w.w)), fee + q.s.bond);
    assert_eq!(sg.tx.outputs[0].value as i64, ma.position.pot());
}

// ---------------------------------------------------------------- the walk

/// The markets of the walk: two of one committee, a limit of 40 KAS a unit, so that a withdrawal of an owner that is
/// short is reached.
fn tpl_m(w: &W, m: usize) -> BilateralTerms {
    let mut t = w.tpl();
    t.price_max = 4 * P10;
    if m == 1 {
        t.market = blake2b(&[&t.market[..], b"another"].concat());
    }
    t
}
fn worth(n: i64, x: i64) -> i64 {
    ((n as i128 * x as i128) / SC as i128) as i64
}

struct ANote {
    n: OLive<EitherNote>,
    legs: Vec<kpf_protocol::cross::XLeg>,
    fees: Vec<Option<HoldingFee>>,
}

struct Walk {
    w: W,
    now: u64,
    k: u32,
    seed: u64,
    px: [i64; 2],
    rs: Vec<Opened>,
    pos: Vec<OLive<Either>>,
    notes: Vec<ANote>,
    claims: Vec<OLive<EitherNote>>,
    did: BTreeMap<&'static str, usize>,
    fee: bool,
    /// The option and token positions of review A24F's walk (`a24f`); none in the walks here.
    ex: a24f::Extra,
}

impl Walk {
    fn new(seed: u64, held: [i64; 3], fee: bool) -> Walk {
        let w = world();
        let rs: Vec<Opened> = [(&w.a, held[0], 100), (&w.b, held[1], 101), (&w.c, held[2], 102)].into_iter().map(|(o, h, n)| open(&w, o, h, n)).collect();
        Walk { w, now: 1_000_000, k: 1_000, seed, px: [P10, P10 / 2], rs, pos: vec![], notes: vec![], claims: vec![], did: BTreeMap::new(), fee, ex: Default::default() }
    }
    fn rnd(&mut self, m: i64) -> i64 {
        self.seed = self.seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((self.seed >> 33) as i64).rem_euclid(m.max(1))
    }
    fn did(&mut self, s: &'static str) {
        *self.did.entry(s).or_insert(0) += 1;
    }
    fn coin(&mut self, who: &Keypair) -> Vec<KeyUtxo> {
        self.k += 1;
        vec![fund_at(xk(who), self.k, self.now)]
    }
    fn ri(&self, sid: &[u8; 32]) -> Option<usize> {
        self.rs.iter().position(|o| o.r.s.sid == *sid)
    }
    fn set_r(&mut self, sg: &OSigned, r: Reserve) {
        let i = self.ri(&r.sid).expect("a reserve of the walk");
        let o = find(&self.w, sg, &r.hash(), r, self.now);
        self.rs[i].r = o;
    }
    fn took(&self, what: &str, b: &OBuilt) -> OSigned {
        run(b, &self.w.keys).unwrap_or_else(|e| panic!("{what}: the model builds what the engine refuses: {e:?}"))
    }
    fn prices(&self, e: &Either) -> Vec<i64> {
        e.x.legs.iter().map(|l| if l.market == self.w.tpl().market { self.px[0] } else { self.px[1] }).collect()
    }
    fn t0(&self) -> i64 {
        (self.now as i64 - 20) / 100 * 100
    }

    // ---- the acts

    fn enter(&mut self) {
        let m = self.rnd(2) as usize;
        let i = self.rnd(3) as usize;
        let j = (i + 1 + self.rnd(2) as usize) % 3;
        let (ba, bb) = [(true, false), (false, true), (true, true)][self.rnd(3) as usize];
        let n = (1 + self.rnd(12)) * SC + self.rnd(2) * self.rnd(SC);
        let x = self.px[m] * (97 + self.rnd(7)) / 100;
        let fee = if self.fee && self.rnd(2) == 0 { (1 + self.rnd(300)) * (1 - 2 * self.rnd(2)) * 10 } else { 0 };
        let mg = worth(n, x) * (8 + self.rnd(30)) / 100;
        self.enter_as([i, j], [ba, bb], m, n, x, fee, mg);
    }

    /// The match of the owner `i`, long, and `j`, behind their reserves where `ba` and `bb` say, in the market `m`.
    #[allow(clippy::too_many_arguments)]
    fn enter_as(&mut self, [i, j]: [usize; 2], [ba, bb]: [bool; 2], m: usize, n: i64, x: i64, fee: i64, mg: i64) {
        let t = tpl_m(&self.w, m);
        let tpl = known(t.bytes());
        let owners = [self.w.a, self.w.b, self.w.c];
        self.now += 2_000;
        let mk = |s: &mut Walk, who: &Keypair, r: Option<usize>, way: i64, f: i64| {
            let sid = r.map(|r| s.rs[r].r.s.sid).unwrap_or(NONE);
            let o = EitherOrder { tpl, owner: xk(who), sid, direction: way + 30, left: n, price: x, margin: if r.is_some() { BEHIND_LEAST } else { mg }, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: f, first: 0, seed: [0; 8] };
            s.k += 1;
            let k = s.k;
            at(place(&s.w, &o, k), s.now - 1_500)
        };
        let long = mk(self, &owners[i], ba.then_some(i), 1, fee);
        let short = mk(self, &owners[j], bb.then_some(j), 2, -fee);
        let (t1, t2) = self.w.takes();
        let row = |r: &Reserve| r.rows.iter().position(|z| z.key.market == t.market && z.key.day == 0).or_else(|| r.rows.iter().position(|z| z.no_market()));
        let f = self.coin(&owners[0].clone());
        let (b, mb) = {
            let a = ba.then(|| &self.rs[i]);
            let c = bb.then(|| &self.rs[j]);
            let Some(ha) = a.map_or(Some(0), |o| row(&o.r.s)) else { return };
            let Some(hc) = c.map_or(Some(0), |o| row(&o.r.s)) else { return };
            let a = a.map(|o| Behind { reserve: &o.r, seed: o.seed, row: ha, take: &t1 });
            let c = c.map(|o| Behind { reserve: &o.r, seed: o.seed, row: hc, take: if ba { &t2 } else { &t1 } });
            match eb::match_behind(&self.w.lib, &t, &long, &short, a.as_ref(), c.as_ref(), &self.w.script("KpfOrderMatchBehind"), n, x, self.w.payer(&owners[0], &f)) {
                Ok(v) => v,
                Err(_) => {
                    self.did("a take refused by the gate");
                    return;
                }
            }
        };
        let sg = self.took("a match", &b);
        let p = find(&self.w, &sg, &mb.m.position.hash(), mb.m.position.clone(), self.now);
        self.pos.push(p);
        for r in [mb.a, mb.b].into_iter().flatten() {
            self.set_r(&sg, r);
        }
        self.did(if fee != 0 { "a match with a fee" } else { "a match" });
    }

    /// A close, or a liquidation, stated and applied; its note waits.
    fn end(&mut self, i: usize, kind: i64) {
        self.end_by(i, kind, false)
    }

    /// `end`, of one leg by a stranger through the side's ticket where `ticket`.
    fn end_by(&mut self, i: usize, kind: i64, ticket_by: bool) {
        let p = self.pos[i].clone();
        let side = 1 + self.rnd(2);
        if kind == KIND_POSITION_LIQUIDATE && p.s.behind(side) {
            return;
        }
        let a = self.prices(&p.s);
        let (t0, held) = (self.t0(), p.value as i64);
        let who = *self.w.who_of(&p.s.x.key_of(stater_of(kind, side)).unwrap());
        let f = self.coin(&who);
        let script = self.w.script(p.s.named("KpfBiStateBehind"));
        let shown = p.s.end_shows(kind, side, &a, t0, held).and_then(|ns| self.ri(&p.s.sid_of(ns)));
        let ticket_by = ticket_by && kind == KIND_POSITION_CLOSE && p.s.x.legs.len() == 1;
        let (tf, who) = if ticket_by { (10_000_000 + self.rnd(3 * KAS), self.w.w) } else { (0, who) };
        let f = if ticket_by { self.coin(&who) } else { f };
        let r = if ticket_by {
            self.k += 1;
            let nt = ticket(&self.w, &p, side, 2 * a[0], 0, tf, tf + KAS, self.k);
            let r = eb::exit_behind(&self.w.lib, &p, &nt, &script, side, &a, t0, xk(&who), shown.map(|ri| &self.rs[ri].r), self.w.payer(&who, &f));
            if let Ok((b, st, _, _)) = &r {
                self.ticket_kept(b, &p, st, &nt, side, tf);
            }
            r
        } else { match shown {
            Some(ri) => eb::end_behind_shown(&self.w.lib, &p, &self.rs[ri].r, &script, kind, side, &a, t0, self.w.payer(&who, &f)),
            None => eb::end_behind_at(&self.w.lib, &p, &script, kind, side, &a, t0, self.w.payer(&who, &f)),
        } };
        let Ok((b, st, _, e)) = r else {
            self.did(if kind == KIND_POSITION_CLOSE { "a close not stated" } else { "a liquidation not due" });
            return;
        };
        let sg = self.took("an end stated", &b);
        if let Some(ri) = shown {
            let r = self.rs[ri].r.s;
            self.set_r(&sg, r);
        }
        let live = nth(&sg, 0, st, self.now);
        self.now += 1_000;
        // What the end moves, counted here by itself where no leg has a fee: A's gain at the prices.
        if p.s.x.fees.iter().all(|f| f.is_none()) && kind == KIND_POSITION_CLOSE {
            let ga: i64 = p.s.x.legs.iter().zip(&a).map(|(l, x)| (worth(l.size, *x) - worth(l.size, l.entry)) * if l.dir == 1 { 1 } else { -1 }).sum();
            let (due, asked) = (e.due.map(|d| d.1).unwrap_or(0), e.note.asked);
            if p.s.nb() == 2 {
                assert_eq!((asked, e.note.side), (ga.abs(), if ga < 0 { SIDE_A } else { SIDE_B }), "both behind: the loser's reserve is asked the gain");
            } else {
                let q = if p.s.behind(SIDE_A) { SIDE_B } else { SIDE_A };
                let g = if q == SIDE_A { ga } else { -ga };
                let was = p.s.x.margin_of(q);
                assert_eq!(asked, g.max(0), "one behind: its reserve is asked the gain of the side in the position");
                let own = (was + g.min(0)).max(0);
                // (A ticket's fee is out of the side's due where it is in the position, and of no one else's.)
                let rest = (own - e.fee).max(0) - if side == q { tf } else { 0 };
                assert_eq!(due, if rest < 10_000_000 { 0 } else { rest }, "the side in the position is due {own} less the fee of a side below its line, {}", e.fee);
            }
        }
        let f = self.coin(&who);
        let b = tb::bilateral_apply(&self.w.lib, &live, &self.w.script("KpfStmtApply"), self.w.payer(&who, &f)).expect("applied");
        let sa = self.took("an end applied", &b);
        let n = find(&self.w, &sa, &e.note.hash(), e.note, self.now);
        assert_eq!(n.value, e.note_value as u64);
        self.notes.push(ANote { n, legs: p.s.x.legs.clone(), fees: p.s.x.fees.clone() });
        self.pos.swap_remove(i);
        self.did(if ticket_by { "a close by a ticket" } else if kind == KIND_POSITION_CLOSE { "a close" } else { "a liquidation" });
    }

    /// What an execution moves of the ticket `nt`: nothing for a side in the position; for a side behind its fee, less
    /// what the position held beyond its margins and leasts. The statement holds the position's coins, that and its bond.
    fn ticket_kept(&self, b: &OBuilt, p: &OLive<Either>, st: &Statement, nt: &OLive<kpf_protocol::exit::ExitNote>, side: i64, fee: i64) {
        let spk = hash_spk(&self.w.lib, &nt.s.hash());
        let left = b.tx.outputs.iter().find(|o| o.script_public_key == spk).expect("the ticket again").value as i64;
        // (A cut with both sides behind brings its whole fee: decision 380.)
        let over = if st.kind != KIND_POSITION_CLOSE && p.s.nb() == 2 { 0 } else { p.value as i64 - p.s.pot() };
        let took = if p.s.behind(side) { (fee - over).max(0) } else { 0 };
        assert_eq!(nt.value as i64 - left, took, "what the ticket gives");
        assert_eq!((st.held, b.tx.outputs[0].value as i64), (p.value as i64 + took, p.value as i64 + took + st.bond));
    }

    fn mark(&mut self, i: usize, part: bool) {
        self.mark_by(i, part, false)
    }

    /// `mark`; a part by a stranger through the side's ticket where `ticket`.
    fn mark_by(&mut self, i: usize, part: bool, ticket_by: bool) {
        let p = self.pos[i].clone();
        if !p.s.markable() {
            return;
        }
        let side = 1 + self.rnd(2);
        let l = p.s.x.legs[0];
        let u = if part { l.size / 100 + 1 + self.rnd(l.size * 98 / 100) } else { 0 };
        let a = self.prices(&p.s)[0];
        let (t0, held) = (self.t0(), p.value as i64);
        let who = *self.w.who_of(&p.s.x.key_of(side).unwrap());
        let f = self.coin(&who);
        let shown = p.s.mark_shows(side, a, t0, held).and_then(|s| self.ri(&p.s.sid_of(s)));
        let ticket_by = ticket_by && part;
        let (who, f) = if ticket_by { (self.w.w, self.coin(&self.w.w.clone())) } else { (who, f) };
        let s = self.w.script("KpfBiStateBehind");
        let stated = if ticket_by {
            self.k += 1;
            let tf = 10_000_000 + self.rnd(3 * KAS);
            let nt = ticket(&self.w, &p, side, 2 * a, l.size - u, tf, tf + KAS, self.k);
            let r = eb::ticket_part_behind(&self.w.lib, &p, &nt, &s, side, a, t0, xk(&who), shown.map(|r| &self.rs[r].r), self.w.payer(&who, &f));
            if let Ok((b, st, _, _)) = &r {
                self.ticket_kept(b, &p, st, &nt, side, tf);
            }
            r
        } else {
            eb::part_behind(&self.w.lib, &p, &s, side, 0, u, a, t0, shown.map(|r| &self.rs[r].r), self.w.payer(&who, &f))
        };
        let Ok((b, st, tk, m)) = stated else {
            self.did(if part { "a part not stated" } else { "a mark not stated" });
            return;
        };
        let sg = self.took("a mark stated", &b);
        if let Some(ri) = shown {
            let r = self.rs[ri].r.s;
            self.set_r(&sg, r);
        }
        let live = nth(&sg, 0, st, self.now);
        self.now += 1_000;
        let on = p.s.bound_by(KIND_POSITION_WITHDRAW, side, t0, &xk(&who));
        let f = self.coin(&who);
        let s = self.w.script("KpfBiApplyWithdrawBehind");
        let (sg, ma) = if on.mark_both() {
            let (ra, rb) = (self.ri(&p.s.sid_a).unwrap(), self.ri(&p.s.sid_b).unwrap());
            match eb::apply_mark_both(&self.w.lib, &live, &on, &tk, &self.rs[ra].r, &self.rs[rb].r, &s, &self.w.script("KpfResSettleBilateral"), self.w.payer(&who, &f)) {
                Ok((b, mb)) => {
                    let sg = self.took("a mark of both applied", &b);
                    self.set_r(&sg, mb.settled);
                    (sg, mb.ma)
                }
                Err(_) => {
                    // The receiving reserve does not take it: given back by anyone one grid step on.
                    self.now += 1_000;
                    let b = eb::give_back_mark(&self.w.lib, &live, &on, &tk, &self.w.script(eb::GIVE_BACK), xk(&who), self.w.payer(&who, &f)).expect("given back");
                    let sg = self.took("a mark given back", &b);
                    let back = mark_given_back_by(&on, &st.stater_key, t0);
                    self.pos[i] = find(&self.w, &sg, &back.hash(), back, self.now);
                    self.did("a mark given back by anyone");
                    return;
                }
            }
        } else {
            let (_, q) = on.mark_sides().unwrap();
            let r = self.ri(&p.s.sid_of(q)).unwrap();
            let (b, ma) = eb::apply_mark_behind(&self.w.lib, &live, &on, &tk, &self.rs[r].r, &s, self.w.payer(&who, &f)).expect("a mark applied");
            (self.took("a mark applied", &b), ma)
        };
        // (The reserve moves by the gain of the leg at the price and by nothing else: no fee of a ticket among it.)
        let was = self.rs[self.ri(&ma.reserve.sid).unwrap()].r.s;
        assert_eq!((ma.reserve.held - was.held).abs(), if ma.whole { m.gain.abs() } else { 0 });
        self.set_r(&sg, ma.reserve);
        self.pos[i] = find(&self.w, &sg, &ma.position.hash(), ma.position.clone(), self.now);
        self.did(match (part, ma.whole) {
            (true, true) if ticket_by => "a part by a ticket",
            (_, false) if ticket_by => "a part by a ticket given back",
            (true, true) => "a part",
            (false, true) => "a mark",
            _ => "a mark given back at its apply",
        });
    }

    fn merge(&mut self) {
        for i in 0..self.pos.len() {
            for j in 0..self.pos.len() {
                if i == j {
                    continue;
                }
                let (p, q) = (&self.pos[i], &self.pos[j]);
                let fl = |e: &Either| e.x.count % 10_000 / 1_000 >= 2;
                let any = fl(&p.s) || fl(&q.s);
                let f = vec![fund_at(xk(&self.w.a), self.k + 1, self.now)];
                let r = if any { eb::merge_behind_fee(&self.w.lib, p, q, &self.w.script("KpfBiMergeHoldingFeeBehind"), self.w.payer(&self.w.a, &f)) } else { eb::merge_behind(&self.w.lib, p, q, &self.w.script("KpfBiMergeBehind"), By::Both, self.w.payer(&self.w.a, &f)) };
                let Ok((b, one)) = r else { continue };
                self.k += 1;
                let sg = self.took("a merge", &b);
                let o = find(&self.w, &sg, &one.hash(), one, self.now);
                let (hi, lo) = (i.max(j), i.min(j));
                self.pos.swap_remove(hi);
                self.pos.swap_remove(lo);
                self.pos.push(o);
                self.did(if any { "a merge with a fee" } else { "a merge" });
                return;
            }
        }
    }

    fn net(&mut self) {
        for i in 0..self.pos.len() {
            let p = self.pos[i].clone();
            let n = p.s.x.legs.len();
            for ia in 0..n {
                for ib in ia + 1..n {
                    let (la, lb) = (p.s.x.legs[ia], p.s.x.legs[ib]);
                    if la.market != lb.market || la.dir == lb.dir {
                        continue;
                    }
                    let f = vec![fund_at(xk(&self.w.a), self.k + 1, self.now)];
                    let fees = |z: usize| p.s.x.fees.get(z).copied().flatten();
                    let any = p.s.x.count % 10_000 / 1_000 >= 2;
                    let r = if any {
                        [self.now as i64, 0].into_iter().find_map(|t| eb::net_behind_fee(&self.w.lib, &p, &self.w.script("KpfBiNetHoldingFeeBehind"), ia, ib, t, By::Both, self.w.payer(&self.w.a, &f)).ok())
                    } else {
                        eb::net_behind(&self.w.lib, &p, &self.w.script("KpfBiNetBehind"), ia, ib, By::Both, self.w.payer(&self.w.a, &f)).ok()
                    };
                    let Some((b, after, note, _)) = r else { continue };
                    self.k += 1;
                    let sg = self.took("a net", &b);
                    let u = la.size.min(lb.size);
                    let legs = vec![kpf_protocol::cross::XLeg { size: u, ..la }, kpf_protocol::cross::XLeg { size: u, ..lb }];
                    let nf = if any { vec![fees(ia), fees(ib)] } else { vec![] };
                    self.pos[i] = find(&self.w, &sg, &after.hash(), after, self.now);
                    let n = find(&self.w, &sg, &note.hash(), note, self.now);
                    self.notes.push(ANote { n, legs, fees: nf });
                    self.did(if any { "a net with a fee" } else { "a net" });
                    return;
                }
            }
        }
    }

    /// A side handed over to a stranger in the position.
    fn hand(&mut self, i: usize) {
        let p = self.pos[i].clone();
        let side = 1 + self.rnd(2);
        let to = xk(&self.w.w);
        let leaver = p.s.behind(side).then(|| self.ri(&p.s.sid_of(side)).unwrap());
        let margin = if leaver.is_some() { p.s.ask_of(side) + KAS } else { 0 };
        let paid = if leaver.is_some() { self.rnd(3) * KAS } else { 0 };
        let f = self.coin(&self.w.w.clone());
        let Ok((b, h)) = eb::hand_over_behind(&self.w.lib, &p, &self.w.script(p.s.hand_over_by(side)), side, to, leaver.map(|r| &self.rs[r].r), margin, paid, 0, self.w.payer(&self.w.w, &f)) else {
            self.did("a hand-over refused");
            return;
        };
        let sg = self.took("a hand-over", &b);
        if let Some(r) = leaver {
            let r = self.rs[r].r.s;
            self.set_r(&sg, r);
        }
        self.pos[i] = find(&self.w, &sg, &h.position.hash(), h.position.clone(), self.now);
        if let Some((n, _)) = h.note {
            let n = find(&self.w, &sg, &n.hash(), n, self.now);
            self.notes.push(ANote { n, legs: p.s.x.legs.clone(), fees: p.s.x.fees.clone() });
            self.did("a side behind handed over");
        } else {
            self.did("a side in the position handed over");
        }
    }

    fn both(&mut self, i: usize) {
        let p = self.pos[i].clone();
        let ns = if p.s.behind(SIDE_A) { SIDE_A } else { SIDE_B };
        let f = self.coin(&self.w.a.clone());
        let nv = NOTE_MIN + if p.s.nb() == 2 { BEHIND_LEAST } else { 0 };
        let left = p.value as i64 - nv;
        let ta = if p.s.behind(SIDE_A) { left / 2 } else { p.s.x.margin_of(SIDE_A).min(left) };
        let Ok((b, n)) = eb::close_both_behind(&self.w.lib, &p, &self.w.script("KpfBiCloseBothBehind"), ns, 0, nv, ta, left - ta, self.w.payer(&self.w.a, &f)) else {
            self.did("a close by both refused");
            return;
        };
        let sg = self.took("a close by both", &b);
        let n = find(&self.w, &sg, &n.hash(), n, self.now);
        self.notes.push(ANote { n, legs: p.s.x.legs.clone(), fees: p.s.x.fees.clone() });
        self.pos.swap_remove(i);
        self.did("a close by both");
    }

    fn apply_note(&mut self, i: usize) {
        let ri = self.ri(&self.notes[i].n.s.sid).unwrap();
        let f = self.coin(&self.w.f.clone());
        let n = &self.notes[i];
        let built = eb::apply_behind_fees(&self.w.lib, &self.rs[ri].r, &n.n, &n.legs, &n.fees, &self.w.script(eb::payer_of_fees(n.legs.len(), &n.fees)), self.w.payer(&self.w.f, &f));
        let (b, a) = built.unwrap_or_else(|e| panic!("a note that no reserve takes: {e}"));
        let topped = n.n.s.key != NONE && a.to_key > 0 && paid(&run(&b, &self.w.keys).expect("a note applied"), &n.n.s.key) > a.to_key;
        let was = self.rs[ri].r.s;
        let sg = self.took("a note applied", &b);
        let n = self.notes.swap_remove(i);
        self.set_r(&sg, a.reserve);
        assert!(a.paid <= n.n.s.asked, "no more than it asks");
        // (Review A24H-1: what no liar asked is counted whole, paid or a claim.)
        if !n.legs.is_empty() && n.n.s.key != NONE && !a24h::is_lie(&n.n.s) {
            assert_eq!(a.paid + a.claim.as_ref().map(|c| c.0.asked).unwrap_or(0), n.n.s.asked, "an honest ask is never cut");
            if was.called != 0 {
                self.did("an honest ask of a called reserve");
            }
        }
        if a.reserve.called != 0 && was.called == 0 {
            self.did("a reserve called");
        }
        if let Some((pn, _)) = a.payee_note {
            let o = find(&self.w, &sg, &pn.hash(), pn, self.now);
            self.notes.push(ANote { n: o, legs: n.legs, fees: n.fees });
        }
        if let Some((cn, _)) = a.claim {
            let o = find(&self.w, &sg, &cn.hash(), cn, self.now);
            self.claims.push(o);
        }
        self.did("a note applied");
        if topped {
            self.did("a small payment filled up by its sender");
        }
    }

    fn claim(&mut self, i: usize, by_key: bool) {
        let c = self.claims[i].clone();
        let ri = self.ri(&c.s.sid).unwrap();
        let r = self.rs[ri].r.clone();
        if r.s.called == 0 {
            // Paid whole by the payer.
            self.claims.swap_remove(i);
            self.notes.push(ANote { n: c, legs: vec![], fees: vec![] });
            let last = self.notes.len() - 1;
            self.apply_note(last);
            self.did("a claim paid outside a call");
            return;
        }
        let who = *self.w.who_of(&c.s.key);
        let f = self.coin(&who);
        let s = self.w.script("KpfResCallPayBilateral");
        let x = if by_key { eb::call_end_claim_behind(&self.w.lib, &r, &c, &s, self.w.payer(&who, &f)) } else { eb::call_pay_behind(&self.w.lib, &r, &c, &s, self.w.payer(&who, &f)) };
        let Ok((b, sp)) = x else {
            self.did("a share that waits");
            return;
        };
        let sg = self.took("a share", &b);
        self.claims.swap_remove(i);
        self.set_r(&sg, sp.reserve);
        if let Some((cn, _)) = sp.coins {
            let o = find(&self.w, &sg, &cn.hash(), cn, self.now);
            self.notes.push(ANote { n: o, legs: vec![], fees: vec![] });
        }
        if let Some(g) = sp.again {
            let o = find(&self.w, &sg, &g.hash(), g, self.now);
            self.claims.push(o);
        }
        if sp.reserve.called == 0 {
            self.did("a call ended");
        }
        self.did(if by_key { "a claim ended by its key" } else { "a share paid" });
    }

    fn back(&mut self, ri: usize) {
        // (Before the call's wait is over nothing is sent: the lock time is the engine's to hold, on a node.)
        let from = back_from(&self.rs[ri].r.s);
        if (self.now as i64) < from {
            return self.did("a call's wait not over");
        }
        let dates = self.rs[ri].r.s.called == CALLED;
        let f = self.coin(&self.w.f.clone());
        if let Ok((b, r)) = eb::back_behind(&self.w.lib, &self.rs[ri].r, &self.w.script("KpfResWithdrawBilateral"), self.w.payer(&self.w.f, &f)) {
            let sg = self.took("brought back", &b);
            assert_eq!(sg.tx.lock_time as i64, from, "taken from the end of the wait");
            self.set_r(&sg, r);
            self.did(if dates { "a call's time written" } else { "a reserve brought back" });
        }
    }

    fn add(&mut self, ri: usize, delta: i64) {
        let who = *self.w.who_of(&self.rs[ri].r.s.owner);
        let f = self.coin(&who);
        let (b, r) = thb::reserve_deposit(&self.w.lib, &self.rs[ri].r, &self.w.script("KpfBackedDeposit"), delta, self.w.payer(&who, &f)).expect("an addition");
        let sg = self.took("an addition", &b);
        self.set_r(&sg, r);
        self.did("an addition to a reserve");
    }

    /// All its owner may take; a sompi more is refused at the script.
    fn withdraw(&mut self, ri: usize) {
        let r = self.rs[ri].r.clone();
        let who = *self.w.who_of(&r.s.owner);
        let f = self.coin(&who);
        let s = self.w.script("KpfResWithdrawBilateral");
        let keep = kept(&r.s).unwrap_or(i64::MAX).max(r.s.floors());
        let most = r.s.held.saturating_sub(keep);
        if most > 0 && r.s.owed == 0 && r.s.called == 0 {
            if most < r.s.held {
                let next = Reserve { held: r.s.held - most - 1, ..r.s };
                refused_at("a sompi more", &eb::withdraw_behind_as(&self.w.lib, &r, &s, most + 1, &next, self.w.payer(&who, &f)).unwrap(), &self.w.keys, 1);
            }
            let (b, next) = eb::withdraw_behind(&self.w.lib, &r, &s, most, self.w.payer(&who, &f)).expect("a withdrawal");
            let sg = self.took("a withdrawal", &b);
            self.set_r(&sg, next);
            // Whatever the prices within the limit do, it holds what its legs can owe.
            for z in 0..=8 {
                let p = [4 * P10 * z / 8, 4 * P10 * (8 - z) / 8];
                let lost: i64 = self.legs_behind(&next.sid).iter().map(|(u, l, _)| {
                    let x = if l.market == self.w.tpl().market { p[0] } else { p[1] };
                    let g = worth(l.size, x) - worth(l.size, l.entry);
                    if *u > 0 { (-g).max(0) } else { g.max(0) }
                }).sum::<i64>() + self.ex.lost(&next.sid, &self.w, p);
                assert!(next.held + 400 >= lost, "after its owner's withdrawal it holds {} and can owe {lost}", next.held);
            }
            self.did("a withdrawal of the most");
        } else {
            assert!(withdrawn(&r.s, 1).is_err());
        }
    }

    // ---- what holds after every act

    /// The legs the reserve `sid` backs, in the positions and in the notes not yet applied: its units, the leg, its fee.
    fn legs_behind(&self, sid: &[u8; 32]) -> Vec<(i64, kpf_protocol::cross::XLeg, i64)> {
        let mut v = vec![];
        let mut put = |side: i64, legs: &[kpf_protocol::cross::XLeg], fees: &[Option<HoldingFee>]| {
            for (i, l) in legs.iter().enumerate() {
                let long = (side == SIDE_A) == (l.dir == 1);
                let bound = fees.get(i).copied().flatten().filter(|f| long == (f.fee > 0)).map(|f| worth(l.size, f.fee.abs()) * 30).unwrap_or(0);
                v.push((if long { l.size } else { -l.size }, *l, bound));
            }
        };
        for p in &self.pos {
            for s in [SIDE_A, SIDE_B] {
                if p.s.sid_of(s) == *sid {
                    put(s, &p.s.x.legs, &p.s.x.fees);
                }
            }
        }
        for t in &self.ex.toks {
            for s in [SIDE_A, SIDE_B] {
                if t.pos.s.sids[(s - 1) as usize] == *sid {
                    put(s, &t.pos.s.x.legs, &t.pos.s.x.fees);
                }
            }
        }
        for n in &self.notes {
            if n.legs.is_empty() {
                continue;
            }
            if n.n.s.sid == *sid {
                put(n.n.s.side, &n.legs, &n.fees);
            }
            if n.n.s.payee == *sid && *sid != NONE {
                put(3 - n.n.s.side, &n.legs, &n.fees);
            }
        }
        v
    }

    fn check(&self, what: &str) {
        for o in &self.rs {
            let r = &o.r.s;
            assert_eq!(o.r.value as i64, r.held + kpf_protocol::reserve::RESERVE_CARRIER, "{what}: its output is what it holds and 1 KAS");
            let legs = self.legs_behind(&r.sid);
            let (mut gross, mut basis, mut floors) = (0, 0, 0);
            for m in 0..2 {
                let t = tpl_m(&self.w, m);
                let of: Vec<_> = legs.iter().filter(|(_, l, _)| l.market == t.market).collect();
                let (net, g, ent): (i64, i64, i64) = of.iter().fold((0, 0, 0), |s, (u, l, _)| (s.0 + u, s.1 + l.size, s.2 + worth(l.size, l.entry)));
                gross += g;
                match r.rows.iter().find(|z| z.key.market == t.market && z.key.day == 0) {
                    Some(z) => {
                        assert_eq!((z.net, z.gross), (net, g), "{what}: the row is the legs behind it");
                        assert!((z.entered - ent).abs() <= 400, "{what}: the row's entries {} are the legs' {ent}", z.entered);
                    }
                    None => assert_eq!((net, g), (0, 0), "{what}: legs with no row"),
                }
            }
            for (u, l, b) in &legs {
                let e = worth(l.size, l.entry);
                basis += if *u > 0 { e } else { -e } + b;
                floors += e / 10_000 * 500 + e % 10_000 * 500 / 10_000 + b;
            }
            let (g, b, f) = self.ex.check(r, what);
            gross += g;
            basis += b;
            floors += f;
            assert_eq!(r.gross_sum(), gross, "{what}: the ledger's gross");
            if gross > 0 {
                assert!(r.floors() >= floors && r.floors() - floors <= 400, "{what}: the floors {} cover the legs' {floors}", r.floors());
            } else {
                assert_eq!(r.floors(), 0);
            }
            assert!(r.held >= r.floors(), "{what}: it holds its floors");
            // Its claims, live, and those not yet applied to it.
            let owed: i64 = self.claims.iter().filter(|c| c.s.sid == r.sid).map(|c| c.s.asked - c.s.side).sum();
            assert_eq!(r.owed - r.claims.paid1 - r.claims.paid2, owed, "{what}: what it owes is its claims' rests");
            let b2 = r.basis - owed;
            // (A short leg split by a net is counted by its pieces here, rounded down each: the basis reads a sompi low
            // a split until a piece leaves, when the payer rounds it up.)
            assert!((b2 - basis).abs() <= 400, "{what}: the basis {b2} covers the legs' {basis}");
            if r.called == 0 {
                assert!(r.held - r.owed >= r.floors(), "{what}: uncalled, it holds what it owes and its floors");
            } else {
                assert!(owed > 0, "{what}: called, it owes something");
            }
            // The level's two counts.
            let (mut eu, mut cr) = (0, 0);
            for c in self.claims.iter().filter(|c| c.s.sid == r.sid) {
                let (e, whole, n) = claim_parts(&c.s.root);
                if whole || n < r.calls() { cr += c.s.asked } else { eu += e }
            }
            if r.called != 0 {
                assert_eq!(r.eu(), eu, "{what}: the floors of the claims not counted whole");
                assert!(r.cr() >= cr, "{what}: the asks counted whole {} {cr}", r.cr());
            }
            // What claims owe it: claims to it, less the coins on the way, less the notes with legs not yet applied.
            let to: i64 = self.claims.iter().filter(|c| c.s.payee == r.sid).map(|c| c.s.asked - c.s.side).sum();
            let coins: i64 = self.notes.iter().filter(|n| n.legs.is_empty() && n.n.s.sid == r.sid && n.n.s.key == NONE).map(|n| n.n.s.asked).sum();
            let legs_in: i64 = self.notes.iter().filter(|n| !n.legs.is_empty() && n.n.s.sid == r.sid && n.n.s.key == NONE).map(|n| n.n.s.asked).sum();
            assert_eq!(owed_to(r), to + coins - legs_in, "{what}: what it is owed");
        }
        for p in &self.pos {
            assert!(p.value as i64 >= p.s.pot(), "{what}: a position holds its margins and leasts");
        }
    }

    fn step(&mut self) {
        self.now += 5_000 + self.rnd(3) as u64 * 400_000 * self.fee as u64;
        for m in 0..2 {
            let d = 90 + self.rnd(22);
            self.px[m] = (self.px[m] * d / 100).clamp(P10 / 5, 3 * P10);
        }
        let np = self.pos.len() as i64;
        let i = self.rnd(np) as usize;
        let what = match self.rnd(100) {
            _ if np == 0 => { self.enter(); "enter" }
            0..=30 if np < 12 => { self.enter(); "enter" }
            0..=38 => { let t = self.rnd(3) == 0; self.end_by(i, KIND_POSITION_CLOSE, t); "close" }
            39..=41 => { self.end(i, KIND_POSITION_LIQUIDATE); "liquidate" }
            42..=48 => { self.mark(i, false); "mark" }
            49..=53 => { let t = self.rnd(2) == 0; self.mark_by(i, true, t); "part" }
            54..=62 => { self.merge(); "merge" }
            63..=71 => { self.net(); "net" }
            72..=74 => { self.hand(i); "hand over" }
            75..=76 => { self.both(i); "close by both" }
            77..=88 => { if !self.notes.is_empty() { let k = self.rnd(self.notes.len() as i64) as usize; self.apply_note(k) } "note" }
            89..=93 => { if !self.claims.is_empty() { let k = self.rnd(self.claims.len() as i64) as usize; let c = &self.claims[k].s; let by = c.payee == NONE && self.rnd(6) == 0; self.claim(k, by) } "claim" }
            94..=95 => { let k = self.rnd(3) as usize; self.back(k); "back" }
            96..=97 => { let k = self.rnd(3) as usize; let d = (1 + self.rnd(40)) * KAS; self.add(k, d); "add" }
            _ => { let k = self.rnd(3) as usize; self.withdraw(k); "withdraw" }
        };
        self.check(what);
    }

    /// Everything closed, applied and paid: every reserve empty, owing and owed nothing.
    fn drain(&mut self) {
        for _ in 0..400 {
            if self.pos.is_empty() && self.notes.is_empty() && self.claims.is_empty() {
                break;
            }
            self.now += 5_000;
            if !self.notes.is_empty() {
                self.apply_note(0);
            } else if !self.pos.is_empty() {
                let n = self.pos.len();
                self.end(0, KIND_POSITION_CLOSE);
                if self.pos.len() == n {
                    // A close the model does not state: the other side's, or by both.
                    for _ in 0..6 {
                        if self.pos.len() == n { self.end(0, KIND_POSITION_CLOSE); }
                    }
                    if self.pos.len() == n { self.both(0); }
                    assert!(self.pos.len() < n, "a position that nothing ends");
                }
            } else {
                let before = self.claims.len();
                for k in (0..before).rev() {
                    if k < self.claims.len() { self.claim(k, false); self.check("drain, a claim"); }
                    while !self.notes.is_empty() { self.apply_note(0); self.check("drain, coins"); }
                }
                for k in 0..3 {
                    if self.rs[k].r.s.called != 0 { let d = 50 * KAS; self.add(k, d); self.back(k); self.now += CALL_WAIT_DAA as u64; self.back(k); }
                }
            }
            self.check("drain");
        }
        assert!(self.pos.is_empty() && self.notes.is_empty() && self.claims.is_empty(), "nothing is stuck: {} {} {}", self.pos.len(), self.notes.len(), self.claims.len());
        for k in 0..3 {
            let r = &self.rs[k].r.s;
            assert_eq!((r.gross_sum(), r.floors(), r.owed, r.called, owed_to(r)), (0, 0, 0, 0, 0));
            assert!(r.basis.abs() <= 400, "what rounding left of the basis: {}", r.basis);
            let held = r.held;
            if held == 0 {
                continue;
            }
            let who = *self.w.who_of(&r.owner);
            let f = self.coin(&who);
            let (b, _) = eb::withdraw_behind(&self.w.lib, &self.rs[k].r, &self.w.script("KpfResWithdrawBilateral"), held, self.w.payer(&who, &f)).expect("its owner takes all");
            self.took("all of it", &b);
        }
    }
}

fn walked(seed: u64, held: [i64; 3], fee: bool, acts: usize) {
    let mut k = Walk::new(seed, held, fee);
    for _ in 0..acts {
        k.step();
    }
    let mid = k.did.clone();
    k.drain();
    println!("seed {seed:x}, reserves {:?} KAS, fees {fee}: {acts} acts {mid:?}; drained {:?}", held.map(|h| h / KAS), k.did);
}

fn walks(of: &[u64], fee: bool) {
    let acts = std::env::var("A24C_ACTS").ok().and_then(|v| v.parse().ok()).unwrap_or(150);
    for (i, s) in of.iter().enumerate() {
        let held = [[60 * KAS, 40 * KAS, 25 * KAS], [400 * KAS, 300 * KAS, 200 * KAS]][i % 2];
        walked(*s, held, fee, acts);
    }
}

/// Matches in every cell and two markets, marks, parts, merges, nets, hand-overs, closes by one side and by both,
/// liquidations, parts and closes through a side's ticket by a stranger, notes applied in any order, calls, shares,
/// claims ended, calls ended and brought back, additions and withdrawals of the most, at the engine; after each act every reserve's rows, entries, basis, floors, claims and
/// counts are what the positions, notes and claims behind it say, and its output is what it holds. Then all is closed
/// and paid, and each owner takes all its reserve holds.
#[test]
fn walk_with_no_fee() {
    walks(&[0xA24C_0001, 0xA24C_0002, 0xA24C_0003, 0xA24C_0004], false);
}
#[test]
fn walk_with_fees() {
    walks(&[0xA24C_1001, 0xA24C_1002, 0xA24C_1003, 0xA24C_1004], true);
}

/// Tokens.
mod tok {
use std::cell::RefCell;
use std::collections::BTreeMap;

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::backed::TokenOf;
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_build::{self as tb};
use kpf_protocol::cite;
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::{blake2b, sign_price, Attestation, CommitteeParams, EpochTable, Member, SignedPrice, EMPTY_TABLE};
use kpf_protocol::cross::{XLeg, SIDE_A, SIDE_B};
use kpf_protocol::either_build as eb;
use kpf_protocol::kob::TokenState;
use kpf_protocol::oracle_build::{OBuilt, OLive, OSigned};
use kpf_protocol::state::LONG;
use kpf_protocol::thin::{Out, Outs, Pointed, PosWithdraw, Statement, KIND_POSITION_CLOSE, KIND_POSITION_LIQUIDATE, KIND_POSITION_WITHDRAW};
use kpf_protocol::thin_build::{self as thb, hash_spk, Cited, LibScript, Payer};
use kpf_protocol::token::*;
use kpf_protocol::token_build::{self as tkb};
use kpf_protocol::tx::{p2pk_spk, KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

use super::stack;

const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
/// 10 KAS a unit.
const P10: i64 = 1_000_000_000;
const T0: i64 = 6_500;
const LANDED: u64 = 6_510;
const BUDGET: usize = 230;
const TOKEN_ID: [u8; 32] = [0x7c; 32];
/// The token: a unit of the scale is one token; its cap 0.5 KAS; a haircut of 30 %.
const TSC: i64 = 1;
const CAP: i64 = 50_000_000;
const H: i64 = 3_000;

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x7e;
    TransactionOutpoint { transaction_id: TransactionId::from_bytes(b), index: 0 }
}
fn fund_at(key: [u8; 32], n: u32, daa: u64) -> KeyUtxo {
    KeyUtxo { outpoint: op(10_000 + n), amount: 1_000 * KAS as u64, daa, key }
}
fn terms() -> kpf_protocol::cross::XTerms {
    kpf_protocol::cross::XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 }
}
fn ext() -> Hash {
    Hash::from_bytes([0; 32])
}
fn token() -> TokenOf {
    TokenOf::reference(TOKEN_ID, [0; 32])
}

struct W {
    a: Keypair,
    b: Keypair,
    c: Keypair,
    f: Keypair,
    members: [Keypair; 3],
    keys: KeySet,
    lib: [u8; 32],
    scripts: Vec<LibScript>,
    oid: Hash,
    cid: Hash,
    market: CMarket,
    table: OLive<EpochTable>,
    chain: RefCell<Vec<(Hash, Hash)>>,
    most: RefCell<BTreeMap<String, usize>>,
    n: RefCell<u32>,
}

impl W {
    fn script(&self, name: &str) -> LibScript {
        kpf_protocol::split::any(&self.scripts, name).unwrap_or_else(|| panic!("{name}"))
    }
    fn payer<'a>(&self, who: &Keypair, funds: &'a [KeyUtxo]) -> Payer<'a> {
        Payer { funds, change_to: xk(who), rate: MIN_FEE_RATE }
    }
    fn k(&self) -> u32 {
        let mut n = self.n.borrow_mut();
        *n += 7;
        *n
    }
    fn coin(&self, who: &Keypair) -> Vec<KeyUtxo> {
        vec![fund_at(xk(who), self.k(), 6_000)]
    }
    fn tpl(&self) -> BilateralTerms {
        BilateralTerms { t: terms(), market: self.market.id(), committee: self.market.committee_id, scale: SC, price_max: self.market.p.price_max, dispute_period: 600, bond_bps: 1_000 }
    }
    /// Signed and run: taken by every input, or the test fails. The deepest stack of each script input is kept.
    fn ok(&self, what: &str, b: &OBuilt) -> OSigned {
        // (Every other part of its source refuses what this one takes: docs/DESIGN-SPLIT.md, decision 267.)
        b.refused_by_other_parts(&self.keys).unwrap_or_else(|e| panic!("{what}: {e}"));
        let sg = b.sign(&self.keys).unwrap_or_else(|e| panic!("{what}: the builder: {e}"));
        let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
        assert!(v.is_ok(), "{what}: refused at {:?}: {:?}", (0..sg.tx.inputs.len()).filter(|i| !v.input_ok(*i)).collect::<Vec<_>>(), v.errors());
        for (i, l) in sg.input_labels.iter().enumerate() {
            if l.starts_with("Kpf") && l != "KpfObject" {
                let (_, d) = stack::deepest_at(&sg, i);
                assert!(d <= BUDGET, "{l}: the stack held {d} items, beyond the budget of {BUDGET}");
                let mut m = self.most.borrow_mut();
                let e = m.entry(kpf_protocol::split::whole_label(l)).or_insert(0);
                *e = (*e).max(d);
            }
        }
        sg
    }
    /// Whether every input takes `b`, signed.
    fn takes(&self, b: &OBuilt) -> bool {
        match b.sign(&self.keys) {
            Ok(sg) => kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok(),
            Err(_) => false,
        }
    }
    /// The committee's price `price` of `market` for `T0`, written as a note and accepted by a chain block.
    fn cited_of(&self, market: [u8; 32], price: i64) -> Cited {
        let signed: Vec<SignedPrice> = self.members.iter().map(|k| sign_price(k, &self.cid.as_bytes(), &market, T0, price)).collect();
        let att = Attestation::collect(&self.table.s, &self.cid.as_bytes(), &market, T0, &signed).expect("a quorum");
        let funds = vec![fund_at(xk(&self.f), 90 + self.k(), 6_000)];
        let (b, note) = thb::price_write(&self.lib, &self.script("KpfPriceWrite"), (&self.table, &att), xk(&self.f), self.payer(&self.f, &funds)).expect("a note");
        let s = b.sign(&self.keys).expect("the note's transaction");
        let h = |k: u64| Hash::from_bytes(blake2b(&[&s.tx.id().as_bytes()[..], &k.to_le_bytes()].concat()));
        let lane: Vec<(Hash, u16, u32)> = (0..5).map(|k| (if k == 3 { s.tx.id() } else { h(k) }, 1u16, k as u32 + 1)).collect();
        let (_, activity_path) = cite::merkle(&cite::activity_leaves(&lane), 3);
        let wit = cite::Witness { block: h(100), merge_idx: 4, activity_path, lane_key: cite::native_lane_key(), parent_ref: h(101), context: cite::context(1_700_000_000_000, 6_600, 6_500), blue_score: 6_500, lanes_path: vec![(h(102), false), (h(103), true)], inactivity_shortcut: h(104), payload_and_ctx: h(105), parent_commitment: h(106) };
        self.chain.borrow_mut().push((wit.block, wit.commitment(&s.tx.id(), 1)));
        kpf_protocol::verify::set_chain_view(self.chain.borrow().clone());
        Cited::of(&s.tx, &self.lib, note, wit).expect("a citation")
    }
}

impl Drop for W {
    fn drop(&mut self) {
        println!("the deepest stack each script asked here, of 244: {:?}", self.most.borrow());
    }
}

fn world() -> W {
    let (a, b, c, f) = (kp(1), kp(2), kp(3), kp(9));
    let members = [kp(101), kp(102), kp(103)];
    let mut keys = KeySet::new();
    for k in [&a, &b, &c, &f] {
        keys.add_keypair(*k);
    }
    let cid = Hash::from_bytes([0x53; 32]);
    let market = CMarket::testnet(cid.as_bytes(), [0xc0; 32]);
    let rp = CommitteeParams::testnet();
    let mut table = EMPTY_TABLE;
    for (i, wt) in [30i64, 22, 15].iter().enumerate() {
        table[i] = Member { key: xk(&members[i]), weight: wt * KAS };
    }
    let table = OLive { s: EpochTable { members: table, total: 67 * KAS, from: 6_000, until: 9_000, quorum_bps: rp.quorum_bps, spread_bps: rp.spread_bps, pay: [0; 32] }, value: KAS as u64, id: Some(cid), op: op(20), daa: 6_000 };
    let funds = vec![KeyUtxo { amount: 2_000 * KAS as u64, ..fund_at(xk(&f), 1, 6_000) }];
    let (g, lib) = eb::either_lib_genesis(1, 13 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = eb::either_lib_scripts(&gs.tx, 6_000);
    W { a, b, c, f, members, keys, lib, scripts, oid: Hash::from_bytes([0x5e; 32]), cid, market, table, chain: RefCell::new(vec![]), most: RefCell::new(BTreeMap::new()), n: RefCell::new(100) }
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
fn paid_to(sg: &OSigned, key: &[u8; 32]) -> i64 {
    sg.tx.outputs.iter().filter(|o| o.script_public_key == p2pk_spk(key)).map(|o| o.value as i64).sum()
}

/// A position of 183 bytes from the model's match: A long 10 at 10 against B, the margins `am` and `bm`.
fn pos183(w: &W, am: i64, bm: i64) -> OLive<Bilateral> {
    let t = w.tpl();
    let long = BilateralOrder { tpl: t.hash(), owner: xk(&w.a), direction: 1, left: 10 * SC, price: P10, margin: 10 * KAS, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
    let short = BilateralOrder { owner: xk(&w.b), direction: 2, ..long };
    let m = bilateral_match(&t, &long, long.value(), &short, short.value(), 10 * SC, P10).expect("the model's match");
    let mut x = m.position.stamped(match_stamp(6_000, 6_000));
    (x.a_margin, x.b_margin) = (am, bm);
    x.check().expect("a position");
    OLive { s: x.clone(), value: x.pot() as u64, id: Some(w.oid), op: op(w.k()), daa: 6_000 }
}

fn tokens_of(key: [u8; 32], amount: i64, n: u32) -> OLive<TokenState> {
    OLive { s: TokenState::p2pk(amount, key, ext()), value: KAS as u64, id: Some(Hash::from_bytes(TOKEN_ID)), op: op(n), daa: 6_000 }
}

/// What a deposit wrote, live.
struct Dep {
    pos: OLive<TokenPosition>,
    vault: OLive<VaultLive>,
    custody: OLive<TokenState>,
    sg: OSigned,
}

/// P183-T: `amount` of A's tokens (A holds 150) enter P183 (margins `am`, `bm`) as A's margin, cap 0.5, haircut 30 %.
fn deposit(w: &W, am: i64, bm: i64, amount: i64) -> Dep {
    let pos = pos183(w, am, bm);
    let mine = tokens_of(xk(&w.a), 150, w.k());
    let fw = w.coin(&w.f);
    let (b, d) = tkb::token_deposit(&w.lib, &pos, &w.script("KpfBiDepositToken"), &mine, SIDE_A, amount, TSC, CAP, H, None, w.payer(&w.f, &fw)).expect("a deposit");
    let sg = w.ok("a deposit of tokens", &b);
    Dep { pos: nth(&sg, 0, d.position, 6_100), vault: nth(&sg, 2, d.vault, 6_100), custody: nth(&sg, 3, d.custody, 6_100), sg }
}

/// The end `st` (saying `tk`, its vault note of `u` units) stated by its stater through `KpfBiStateToken`.
fn state(w: &W, pos: &OLive<TokenPosition>, st: &Statement, tk: &PosWithdraw, u: i64) -> OBuilt {
    let who = [&w.a, &w.b, &w.c].into_iter().find(|k| xk(k) == st.stater_key).expect("a key of the world");
    let f = w.coin(who);
    tkb::token_state(&w.lib, pos, &w.script("KpfBiStateToken"), st, &tk.said(), u, w.payer(who, &f)).expect("built")
}

/// The point `point` of `st` (landed in `sg`) disputed by C.
fn disputed(w: &W, sg: &OSigned, st: &Statement, point: i64) -> OLive<Pointed> {
    let live = nth(sg, 0, *st, LANDED);
    let fd = w.coin(&w.c);
    let (bp, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.c), point, w.payer(&w.c, &fd)).expect("a dispute");
    nth(&w.ok("a point disputed", &bp), 0, q, LANDED + 10)
}

/// Point 0 of `st` disputed and answered by `KpfBiAnswerCloseToken`: the verdict; the answer taken, the other refused.
fn end_answered(w: &W, pos: &OLive<TokenPosition>, sg: &OSigned, st: &Statement, tk: &PosWithdraw) -> bool {
    let q = disputed(w, sg, st, 0);
    let on = pos.s.bound_by(st.kind, tk.side, st.t0, &st.stater_key);
    let answer = |force: Option<bool>| {
        let fc = w.coin(&w.f);
        tkb::token_answer_close(&w.lib, &q, &on, tk, &w.script("KpfBiAnswerCloseToken"), xk(&w.f), w.payer(&w.f, &fc), force).expect("an answer")
    };
    let (ba, right) = answer(None);
    w.ok(if right { "the end answered RIGHT" } else { "the end answered WRONG" }, &ba);
    let (forced, _) = answer(Some(!right));
    assert!(!w.takes(&forced), "the other verdict is refused");
    right
}

/// The statement in `sg` applied by anyone, undisputed.
fn applied(w: &W, sg: &OSigned, st: &Statement) -> OSigned {
    let live = nth(sg, 0, *st, LANDED);
    let f = w.coin(&w.f);
    w.ok("applied", &tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.f, &f)).expect("an apply"))
}

/// The vault note an apply `sa` wrote of `on` paying `u`, paid by C: the tokens' states written, and the transaction.
fn vault_paid(w: &W, d: &Dep, sa: &OSigned, on: &TokenPosition, u: i64) -> (Vec<TokenState>, OSigned) {
    let note = on.vault_note(u);
    let live = find(w, sa, &note.hash(), note, 7_200);
    assert_eq!(live.id, d.pos.id, "the vault note is under the registry's id");
    assert_eq!(live.value as i64, VAULT_VALUE, "it holds VL");
    let f = w.coin(&w.c);
    let (b, states) = tkb::token_pay_vault(&w.lib, &d.vault, &live, &d.custody, &w.script("KpfBiPayVaultNote"), w.payer(&w.c, &f)).expect("a payment");
    let sg = w.ok("the vault note paid", &b);
    let vid = d.vault.id.unwrap();
    assert!(sg.tx.outputs.iter().all(|o| o.covenant.is_none_or(|c| c.covenant_id != vid)), "nothing goes on under the vault's id");
    (states, sg)
}


/// A24C-1 (decision A24C-F3): two vault notes of one key and one amount, under two registries, in one transaction whose
/// one output of tokens would pay both, the other vault's tokens the sender's: refused by both copies of
/// `KpfBiPayVaultNote`, which stand alone with a coin of the payer. Nor does any other input stand beside a vault note
/// (an order for the token that delivers to the same key among them), more or in the coin's place.
#[test]
fn a24c_1_a_vault_note_is_paid_alone() {
    let w = world();
    // A's two positions with 100 of its tokens each, under two registries, closed at the entry: all 100 back to A.
    let mut v = vec![];
    for rid in [w.oid, Hash::from_bytes([0x5f; 32])] {
        let mut pos = pos183(&w, 10 * KAS, 10 * KAS);
        pos.id = Some(rid);
        let mine = tokens_of(xk(&w.a), 150, w.k());
        let fw = w.coin(&w.f);
        let (b, d) = tkb::token_deposit(&w.lib, &pos, &w.script("KpfBiDepositToken"), &mine, SIDE_A, 100, TSC, CAP, H, None, w.payer(&w.f, &fw)).expect("a deposit");
        let sg = w.ok("a deposit of tokens", &b);
        let d = Dep { pos: nth(&sg, 0, d.position, 6_100), vault: nth(&sg, 2, d.vault, 6_100), custody: nth(&sg, 3, d.custody, 6_100), sg };
        let (st, tk, e) = d.pos.s.close(SIDE_A, &[P10], CAP, T0, d.pos.value as i64).unwrap();
        assert_eq!(e.u, 0, "nothing is owed: every token goes back to A");
        let sg = w.ok("a close", &state(&w, &d.pos, &st, &tk, e.u));
        let sa = applied(&w, &sg, &st);
        let on = d.pos.s.bound_by(st.kind, SIDE_A, T0, &st.stater_key);
        let note = on.vault_note(0);
        let live = find(&w, &sa, &note.hash(), note, 7_200);
        v.push((d, live));
    }
    let f = w.coin(&w.c);
    let s = w.script("KpfBiPayVaultNote");
    // (A second copy of the script, as `KpfLibCopy` writes one for anyone.)
    let s2 = LibScript { op: op(77_777), ..s.clone() };
    let (b1, _) = tkb::token_pay_vault(&w.lib, &v[0].0.vault, &v[0].1, &v[0].0.custody, &s, w.payer(&w.c, &f)).expect("built");
    let (b2, _) = tkb::token_pay_vault(&w.lib, &v[1].0.vault, &v[1].1, &v[1].0.custody, &s2, w.payer(&w.c, &f)).expect("built");
    // One transaction of the two: the second's four inputs after the first's, its places moved by four, both paying "output 0".
    use kpf_protocol::oracle_build::OPlan;
    use kpf_protocol::tx::{iv, Arg};
    use silverscript_abi::ArtifactValue;
    let bytes = |x: Vec<u8>| Arg::V(ArtifactValue::Bytes(x));
    let tid = v[0].0.custody.id.unwrap();
    let mut b = b1.clone();
    let coin_in = (b.tx.inputs.pop().unwrap(), b.entries.pop().unwrap(), b.plans.pop().unwrap(), b.input_labels.pop().unwrap());
    assert_eq!(b.tx.inputs.len(), 4);
    for i in 0..4 {
        b.tx.inputs.push(b2.tx.inputs[i].clone());
        b.entries.push(b2.entries[i].clone());
        b.input_labels.push(b2.input_labels[i].clone());
        let mut p = b2.plans[i].clone();
        if let OPlan::Contract { args, entry, .. } = &mut p {
            match i {
                0 => args[0] = iv(5),
                2 => args[0] = iv(5),
                1 => {
                    args[0] = bytes([4i64, 6, 6].iter().flat_map(|x| x.to_le_bytes()).collect());
                    args[13] = iv(7);
                }
                // The second tokens' input follows the first, which writes every output of the token.
                _ => {
                    *entry = "transfer_delegator";
                    *args = vec![bytes(vec![])];
                }
            }
        }
        b.plans.push(p);
    }
    let to_c = TokenState::p2pk(100, xk(&w.c), ext());
    if let OPlan::Contract { args, .. } = &mut b.plans[3] {
        args[0] = Arg::V(ArtifactValue::Array(vec![TokenState::p2pk(100, xk(&w.a), ext()).value(), to_c.value()]));
    }
    b.tx.inputs.push(coin_in.0);
    b.entries.push(coin_in.1);
    b.plans.push(coin_in.2);
    b.input_labels.push(coin_in.3);
    // Outputs: 0 A's 100 tokens, 1 the first copy, 2 C's 100 tokens, 3 and 4 C's coins, 5 the second copy.
    let plain = |v: u64| kaspa_consensus_core::tx::TransactionOutput { value: v, script_public_key: p2pk_spk(&xk(&w.c)), covenant: None };
    let mut outs = vec![b1.tx.outputs[0].clone(), b1.tx.outputs[1].clone()];
    let mut o = b1.tx.outputs[0].clone();
    o.script_public_key = to_c.spk();
    outs.push(o);
    outs.push(plain(1_000 * KAS as u64));
    outs.push(plain(KAS as u64));
    let mut keep = b2.tx.outputs[1].clone();
    if let Some(c) = &mut keep.covenant {
        c.authorizing_input = 5;
    }
    outs.push(keep);
    b.tx.outputs = outs;
    b.output_labels = vec!["a".into(), "copy".into(), "c".into(), "coins".into(), "change".into(), "copy".into()];
    b.change = Some(4);
    b.created.clear();
    let sg = b.sign(&w.keys).expect("signed");
    let r = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    println!("the inputs taken: {:?}", (0..sg.tx.inputs.len()).map(|i| r.input_ok(i)).collect::<Vec<_>>());
    let held = |k: &[u8; 32]| sg.tx.outputs.iter().filter(|o| o.covenant.is_some_and(|c| c.covenant_id == tid) && o.script_public_key == TokenState::p2pk(100, *k, ext()).spk()).count();
    assert_eq!((held(&xk(&w.a)), held(&xk(&w.c))), (1, 1), "A, due 200 tokens, would have 100, and C the other 100");
    let failed: Vec<usize> = (0..sg.tx.inputs.len()).filter(|i| !r.input_ok(*i)).collect();
    assert_eq!(failed, vec![1, 5], "both copies refuse it, and nothing else does");
    // Alone, each is paid.
    w.ok("the first note alone", &b1);
    w.ok("the second note alone", &b2);
    // A sixth input, and an input of another script in the coin's place (its key shown or not): what an order for the
    // token would be. A coin of any key is taken.
    let failed = |b: &OBuilt| {
        let sg = b.sign(&w.keys).expect("signed");
        let r = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
        (0..4).filter(|i| !r.input_ok(*i)).collect::<Vec<usize>>()
    };
    assert_eq!(failed(&b1), Vec::<usize>::new());
    let mut more = b1.clone();
    let mut c = more.tx.inputs[4].clone();
    c.previous_outpoint = op(88_888);
    more.tx.inputs.push(c);
    more.entries.push(more.entries[4].clone());
    more.plans.push(more.plans[4].clone());
    more.input_labels.push("another".into());
    assert_eq!(failed(&more), vec![1], "a sixth input");
    let mut other = b1.clone();
    other.entries[4].script_public_key = kaspa_txscript::pay_to_script_hash_script(&[0x51]);
    assert_eq!(failed(&other), vec![1], "another script in the coin's place");
}
}

/// Review A24F, on this file's world and walk.
mod a24f;
#[path = "a24h/liars.rs"]
mod a24h;
#[path = "a24i/walk.rs"]
mod a24i;
#[path = "a24j/called.rs"]
mod a24j;
