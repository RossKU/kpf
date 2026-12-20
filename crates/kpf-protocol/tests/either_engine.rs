//! A reserve on either side, the first piece, at the engine (docs/DESIGN-RESERVE-EITHER-SIDE.md, section 9): the nine
//! scripts run in the rusty-kaspa engine by the builders of `either_build`, against the model of `either`. Each cell
//! (A behind, B behind, both behind) is entered by placements and a match with a take a side behind, ended by a
//! statement applied, its note applied (and the payee's note), the reserves' rows back to empty. The owner's leave
//! (RE-1) refused where it is missing; a side in the position winning (RE-2); the two forms apart (RE-3); the payee rule;
//! a called reserve; a price answered; the sizes, masses and stacks measured.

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
        self.scripts.iter().find(|s| s.s == name).cloned().unwrap_or_else(|| panic!("{name}"))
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

/// The world on a library of the live forms written before 8 December 2026 (the 124 of `bilateral_lib_names_before`,
/// with the 171 family's fifty-seven and the eight shared scripts no live object reaches).
fn world_before() -> W {
    world_of(&tb::bilateral_lib_names_before())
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
    let funds = vec![KeyUtxo { amount: 2_000 * KAS as u64, ..fund_at(xk(&f), 1, 6_000) }];
    let (g, lib) = tb::bilateral_lib_genesis_of(names, 1, 11 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = eb::either_lib_scripts(&gs.tx, 6_000);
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

// ---------------------------------------------------------------- the tests

/// One cycle at the engine: the reserves opened, the orders placed and matched, the end stated by `kind` on `side` at
/// `p` and applied, its note applied, the payee's note applied. Every coin of it counted: what went in (the orders' and
/// the reserves' outputs) is what the end paid to keys, what the reserves hold after, what a claim holds, and what each
/// note left its applier (0.2 KAS), the transactions' outputs read where the model says them.
#[allow(clippy::too_many_arguments)]
fn cycle(w: &W, k: u32, ba: bool, bb: bool, kind: i64, side: i64, p: i64, held: (i64, i64), margins: (i64, i64)) -> bool {
    let n = 10 * SC;
    let oa = ba.then(|| open(w, &w.a, held.0, k));
    let ob = bb.then(|| open(w, &w.b, held.1, k + 1));
    let long = place(w, &order(w, &w.a, oa.as_ref(), 1, n, P10, margins.0, true), k + 2);
    let short = place(w, &order(w, &w.b, ob.as_ref(), 2, n, P10, margins.1, true), k + 3);
    // (A match the model refuses, a gate among it, is not a cycle: the builder panics on it.)
    if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match_built(w, &long, &short, oa.as_ref(), ob.as_ref(), n, P10))).is_err() {
        return false;
    }
    let e = enter(w, &long, &short, oa.as_ref(), ob.as_ref(), n, P10);
    if ends_seen(&e.pos.s, kind, side, &[p], T0, e.pos.value as i64).is_err() {
        return false;
    }
    let coins_in = long.value + short.value + oa.as_ref().map(|o| o.r.value).unwrap_or(0) + ob.as_ref().map(|o| o.r.value).unwrap_or(0);
    // What the match left the orders' owners and the sender: their values less the position's.
    let left_over = long.value + short.value - e.pos.value;
    let (note, end_, _) = end(w, &e.pos, kind, side, p, k + 4);
    let to_keys = |sg: &OSigned| sg.tx.outputs.iter().filter(|o| [xk(&w.a), xk(&w.b)].iter().any(|x| o.script_public_key == kpf_protocol::tx::p2pk_spk(x))).map(|o| o.value).sum::<u64>();
    let due = end_.due.map(|d| d.1 as u64).unwrap_or(0);
    let leg = w.tpl().leg(n, P10);
    let r = if end_.note.side == SIDE_A { e.ra.as_ref().unwrap() } else { e.rb.as_ref().unwrap() };
    let (sg, a) = apply(w, r, &note, Some(&leg), k + 6);
    empty(&a.reserve);
    let r_after = sg.tx.outputs[0].value;
    assert_eq!(r_after, r.value + a.came as u64 - a.paid as u64, "the reserve's output is the model's");
    let mut out = due + a.to_key as u64 + r_after + a.to_applier as u64;
    if a.to_key > 0 {
        assert_eq!(to_keys(&sg), a.to_key as u64, "the key is paid what the model says");
    }
    if let Some((_, cv)) = a.claim {
        out += cv as u64;
    }
    match a.payee_note {
        Some((pn, pv)) => {
            let other = if end_.note.side == SIDE_A { e.rb.as_ref().unwrap() } else { e.ra.as_ref().unwrap() };
            let live = find(w, &sg, &pn.hash(), pn, 6_700);
            assert_eq!(live.value, pv as u64);
            let (s2, b2) = apply(w, other, &live, Some(&leg), k + 7);
            empty(&b2.reserve);
            assert_eq!(b2.reserve.held, other.s.held + a.paid + BEHIND_LEAST - NOTE_MIN, "the winner behind is paid into its reserve");
            out += s2.tx.outputs[0].value + b2.to_applier as u64;
        }
        None => {
            // The reserve of the other side, if any, is untouched by this end.
            if let Some(o) = if end_.note.side == SIDE_A { e.rb.as_ref() } else { e.ra.as_ref() } {
                out += o.value;
            }
        }
    }
    assert_eq!(coins_in, left_over + out, "every coin is accounted for");
    true
}

/// Each cell entered and ended by each side, at a gain to one side and the other.
#[test]
fn cells_entered_and_ended() {
    let w = world();
    let mut k = 100u32;
    for (ba, bb) in [(true, false), (false, true), (true, true)] {
        for (side, p) in [(SIDE_A, P10 * 108 / 100), (SIDE_B, P10 * 93 / 100)] {
            k += 20;
            assert!(cycle(&w, k, ba, bb, KIND_POSITION_CLOSE, side, p, (500 * KAS, 500 * KAS), (20 * KAS, 20 * KAS)), "cell ({ba}, {bb}) closed by {side}");
        }
    }
}

/// Random cycles at the engine: cells, stater, kind, price, what each reserve holds and each margin drawn at random;
/// each one that a rule lets through is run whole and every coin counted.
#[test]
fn random_cycles_at_the_engine() {
    let w = world();
    let mut g: u64 = 0x5eed_e1e7;
    let mut r = |lo: i64, hi: i64| {
        g ^= g << 13;
        g ^= g >> 7;
        g ^= g << 17;
        lo + (g % ((hi - lo + 1) as u64)) as i64
    };
    let (mut done, mut k) = (0, 1_000u32);
    while done < 8 && k < 3_000 {
        k += 20;
        let (ba, bb) = match r(0, 2) {
            0 => (true, false),
            1 => (false, true),
            _ => (true, true),
        };
        let kind = if r(0, 2) == 0 { KIND_POSITION_LIQUIDATE } else { KIND_POSITION_CLOSE };
        let p = P10 * r(85, 115) / 100;
        let held = (r(2, 300) * KAS, r(2, 300) * KAS);
        let margins = (r(5, 30) * KAS, r(5, 30) * KAS);
        if cycle(&w, k, ba, bb, kind, r(1, 2), p, held, margins) {
            done += 1;
        }
    }
    assert_eq!(done, 8);
}

/// RE-1: a reserve is spent only with its owner's leave.
#[test]
fn owner_leave() {
    let w = world();
    let n = 10 * SC;
    let oa = open(&w, &w.a, 500 * KAS, 200);
    let short = place(&w, &order(&w, &w.b, None, 2, n, P10, 20 * KAS, true), 202);
    // A stranger's order naming another's reserve: the take refuses it (input 4).
    let stranger = place(&w, &order(&w, &w.c, Some(&oa), 1, n, P10, 0, true), 203);
    let (b, _) = match_built(&w, &stranger, &short, Some(&oa), None, n, P10);
    refused_at("a stranger's order naming another's reserve", &b, &w.keys, 4);
    // The owner's own order: taken.
    let long = place(&w, &order(&w, &w.a, Some(&oa), 1, n, P10, 0, true), 204);
    let (b, _) = match_built(&w, &long, &short, Some(&oa), None, n, P10);
    ok("the owner's own order", &b, &w.keys);
    // A take whose order is not beside it (jo names the other order, or the match): refused at the take.
    refused_at("a take shown the other order", &with_arg(&b, 4, 11, iv(1)), &w.keys, 4);
    refused_at("a take shown no order", &with_arg(&b, 4, 11, iv(2)), &w.keys, 4);
    // A take of more units than the order, or at a price off its limit: refused at the take.
    refused_at("a take of more units than the order", &with_arg(&b, 4, 13, iv(n + 1)), &w.keys, 4);
    refused_at("a take at a price above the long order's limit", &with_arg(&b, 4, 14, iv(P10 + 1)), &w.keys, 4);
    // The match with no take for its side behind: the take's input named is the reserve.
    refused_at("a match whose take is not a take", &with_arg(&b, 2, 12, iv(3)), &w.keys, 2);
    // The cancel spends no other object of the id beside the order and the reserve it names, written again as it was:
    // so no take runs beside a cancel. (It runs in a copy of the match beside a copy of the take, as a take of the order
    // runs them: review IR10-1.)
    let f = coin(&w.a, 205);
    let (t1, _) = w.takes();
    let terms = w.tpl().bytes();
    let c = eb::cancel_behind(&w.lib, &long, Some(&eb::Firm { reserve: &oa.r, take: &t1, terms: &terms }), &w.script("KpfOrderMatchBehind"), w.payer(&w.a, &f)).expect("a cancel");
    let sc = ok("the owner cancels", &c, &w.keys);
    w.note_stack("KpfOrderMatchBehind", &sc, 1);
    refused_at("a cancel beside another object of the id", &push_in(&w, &c, &oa.r.s.hash(), oa.r.value, 206, 1, 0), &w.keys, 1);
    // Both behind: two takes of one reserve are refused by the match.
    let ob = open(&w, &w.b, 500 * KAS, 207);
    let sb = place(&w, &order(&w, &w.b, Some(&ob), 2, n, P10, 0, true), 208);
    let (b2, _) = match_built(&w, &long, &sb, Some(&oa), Some(&ob), n, P10);
    ok("both behind", &b2, &w.keys);
    refused_at("the two sides' takes the same input", &with_arg(&b2, 2, 13, iv(4)), &w.keys, 2);
}

/// RE-2: a side in the position winning 12 % is not liquidated (the end answered wrong) and closes by its own key for
/// nothing; its whole gain is asked of the other side's reserve and paid to its key.
#[test]
fn winner_in_the_position() {
    let w = world();
    let n = 10 * SC;
    let ob = open(&w, &w.b, 500 * KAS, 300);
    let wv = worth(n, P10, SC);
    let long = place(&w, &order(&w, &w.a, None, 1, n, P10, rate_up(wv, 500), true), 302);
    let short = place(&w, &order(&w, &w.b, Some(&ob), 2, n, P10, 0, true), 303);
    let e = enter(&w, &long, &short, None, Some(&ob), n, P10);
    let p = P10 * 112 / 100;
    assert!(ends_seen(&e.pos.s, KIND_POSITION_LIQUIDATE, SIDE_A, &[p], T0, e.pos.value as i64).is_err(), "the model refuses the liquidation");
    // B states it anyway, as its close's outputs with a fee: disputed at point 0, answered wrong.
    let (st, tk, en) = ends_seen(&e.pos.s, KIND_POSITION_CLOSE, SIDE_A, &[p], T0, e.pos.value as i64).unwrap();
    let fee = 10 * KAS;
    let tk3 = PosWithdraw { amount: fee, ..tk.clone() };
    let bound = e.pos.s.bound(KIND_POSITION_LIQUIDATE, SIDE_A, T0);
    let st3 = Statement { kind: KIND_POSITION_LIQUIDATE, stater_key: xk(&w.b), position: bound.hash(), arg: tk3.arg(), bond: e.pos.s.x.bond_of(SIDE_B), ..st };
    let f = coin(&w.b, 304);
    let b = eb::state_behind(&w.lib, &e.pos, &w.script("KpfBiStateBehind"), &st3, &tk3.said(), SIDE_B, en.note.asked, w.payer(&w.b, &f)).unwrap();
    let sg = ok("a liquidation stated (the script does not judge it)", &b, &w.keys);
    let live = nth(&sg, 0, st3, LANDED);
    let f = coin(&w.w, 305);
    let (bp, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.w), 0, w.payer(&w.w, &f)).unwrap();
    let sq = ok("disputed", &bp, &w.keys);
    let q = nth(&sq, 0, q, DISPUTED);
    assert!(!bound.end_right(KIND_POSITION_LIQUIDATE, &tk3, &xk(&w.b), &st3.outs, st3.held));
    let f = coin(&w.c, 306);
    let (ba, right) = eb::answer_close_behind(&w.lib, &q, &bound, &tk3, &w.script("KpfBiAnswerCloseBehind"), xk(&w.c), w.payer(&w.c, &f), None).unwrap();
    assert!(!right);
    let sa = ok("the liquidation of a winner answered wrong", &ba, &w.keys);
    w.note_stack("KpfBiAnswerCloseBehind", &sa, 1);
    let (bf, _) = eb::answer_close_behind(&w.lib, &q, &bound, &tk3, &w.script("KpfBiAnswerCloseBehind"), xk(&w.c), w.payer(&w.c, &f), Some(true)).unwrap();
    refused_at("the liquidation of a winner answered right", &bf, &w.keys, 1);
    // A's own close: for nothing, its gain asked of B's reserve and paid to its key.
    let (note, en, sa) = end(&w, &e.pos, KIND_POSITION_CLOSE, SIDE_A, p, 310);
    assert_eq!(en.fee, 0);
    let paid_a = sa.tx.outputs.iter().filter(|o| o.script_public_key == kpf_protocol::tx::p2pk_spk(&xk(&w.a))).map(|o| o.value).sum::<u64>();
    // (Its bond takes what its note asks of B's reserve: docs/DESIGN-IR-CORRECTIONS.md E2.)
    let bond_a = e.pos.s.bond_of_end(KIND_POSITION_CLOSE, SIDE_A, en.note.side, en.note.asked, &xk(&w.a));
    assert!(bond_a > e.pos.s.x.bond_of(SIDE_A));
    assert_eq!(paid_a, (rate_up(wv, 500) + bond_a) as u64, "its margin back at the end's application, and its bond");
    let (sg, a) = apply(&w, e.rb.as_ref().unwrap(), &note, Some(&w.tpl().leg(n, P10)), 312);
    assert_eq!(a.to_key, worth(n, p, SC) - wv, "its whole gain, from B's reserve");
    assert_eq!(sg.tx.outputs.last().unwrap().script_public_key, kpf_protocol::tx::p2pk_spk(&xk(&w.a)));
    empty(&a.reserve);
}

/// RE-3: the forms apart. A statement of this form shown a 183-byte moving part fails, and a bilateral statement shown a
/// 249-byte one. One book a market (docs/DESIGN-ONE-BOOK.md): every order is of tag 32; a match of this form refuses an
/// order shown with another's state, `KpfOrderMatch` an order that names a reserve; an order of a side in the position
/// that faces a side in the position alone (direction 1, as an order of tag 26 was) is placed, and two orders of sides in
/// the position, one facing either, meet at `KpfOrderMatch`.
#[test]
fn forms_apart() {
    let w = world();
    let n = 10 * SC;
    let ob = open(&w, &w.b, 500 * KAS, 400);
    let long = place(&w, &order(&w, &w.a, None, 1, n, P10, 20 * KAS, true), 402);
    let short = place(&w, &order(&w, &w.b, Some(&ob), 2, n, P10, 0, true), 403);
    let e = enter(&w, &long, &short, None, Some(&ob), n, P10);
    let f = coin(&w.a, 404);
    let (b, ..) = end_built1(&w.lib, &e.pos, &w.script("KpfBiStateBehind"), KIND_POSITION_CLOSE, SIDE_A, P10, T0, w.payer(&w.a, &f)).unwrap();
    let sg = ok("a statement", &b, &w.keys);
    let mv = e.pos.s.moving();
    assert!(swapped_fails(&sg, 1, &mv, &mv[..183]), "KpfBiStateBehind refuses 183 bytes");
    // The bilateral position of the same keys: KpfBiState refuses 249 bytes.
    let t = w.tpl();
    let l26 = BilateralOrder { tpl: t.hash(), owner: xk(&w.a), direction: 1, left: n, price: P10, margin: 20 * KAS, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
    let s26 = BilateralOrder { owner: xk(&w.b), direction: 2, ..l26 };
    let m = bilateral_match(&t, &l26, l26.value(), &s26, s26.value(), n, P10).unwrap();
    let pos183 = OLive { s: m.position.clone(), value: m.position.pot() as u64, id: Some(w.oid), op: op(405), daa: 6_000 };
    let f = coin(&w.a, 406);
    let (b, ..) = tb::bilateral_close(&w.lib, &pos183, &w.script("KpfBiState"), SIDE_A, &[P10], T0, w.payer(&w.a, &f)).unwrap();
    let sg = ok("a bilateral statement", &b, &w.keys);
    let mv183 = m.position.moving();
    let mut mv249 = mv183.clone();
    mv249.extend(&mv[183..]);
    assert!(swapped_fails(&sg, 1, &mv183, &mv249), "KpfBiState refuses 249 bytes");
    // The match of this form shown an order facing a side in the position alone (direction 1) at its place: refused.
    let (b, _) = match_built(&w, &long, &short, None, Some(&ob), n, P10);
    let forged = set_object(&w, &b, 0, &BilateralOrder { tpl: t.hash(), owner: xk(&w.a), direction: 1, left: n, price: P10, margin: 20 * KAS, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] }.hash());
    refused_at("an order of direction 1 at a match of this form", &forged, &w.keys, 2);
    // KpfOrderMatch shown an order that names a reserve at its place: refused.
    let l26 = OLive { s: l26, value: 20 * KAS as u64, id: Some(w.oid), op: op(407), daa: 6_000 };
    let s26 = OLive { s: s26, value: 20 * KAS as u64, id: Some(w.oid), op: op(408), daa: 6_000 };
    let f = coin(&w.f, 409);
    let (b, _) = tb::bilateral_match(&w.lib, &t, &l26, &s26, &w.script("KpfOrderMatch"), n, P10, w.payer(&w.f, &f)).unwrap();
    ok("a match of two orders of sides in the position, of direction 1 and 2", &b, &w.keys);
    refused_at("an order that names a reserve at KpfOrderMatch", &set_object(&w, &b, 1, &short.s.hash()), &w.keys, 2);
    // A side in the position whose order faces a side in the position alone (direction 1) is placed.
    let o = EitherOrder { direction: 1, ..long.s };
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(410), daa: 6_000 };
    let f = coin(&w.a, 410);
    let b = eb::place_behind(&w.lib, &anchor, &w.script("KpfOrderPlace"), &o, &shown(&o.tpl), w.payer(&w.a, &f)).unwrap();
    ok("a side in the position of direction 1 placed", &b, &w.keys);
    // The order of a side in the position that may face either (21) meets another side in the position at KpfOrderMatch.
    let l21 = OLive { s: long.s.in_position().expect("in the position"), ..l26 };
    let (b, m) = tb::bilateral_match(&w.lib, &t, &OLive { op: op(411), ..l21 }, &OLive { op: op(412), ..s26 }, &w.script("KpfOrderMatch"), n, P10, w.payer(&w.f, &coin(&w.f, 413))).unwrap();
    ok("an order facing either matched with a side in the position", &b, &w.keys);
    assert_eq!(m.position.legs.len(), 1);
}

/// The payee rule with both behind: in full, into the winner's reserve with its leg; where the loser's reserve cannot
/// pay it, its leg's floor paid into the winner's reserve at once and that reserve called, the winner's leg out at
/// once, and the rest of the gain a claim owed to the winner's reserve (counted there, holding back none of its owner's
/// withdrawal), paid later into it by a note of coins once the loser's reserve is brought back. Rebuild D: the floor (5
/// KAS) is paid at once and the claim is 25 KAS (before: nothing at once, a claim of the whole 30).
#[test]
fn payee_rule() {
    let w = world();
    let n = 10 * SC;
    let leg = w.tpl().leg(n, P10);
    for (hb, full) in [(500 * KAS, true), (12 * KAS, false)] {
        let k = if full { 500 } else { 540 };
        let oa = open(&w, &w.a, 500 * KAS, k);
        let ob = open(&w, &w.b, hb, k + 1);
        let long = place(&w, &order(&w, &w.a, Some(&oa), 1, n, P10, 0, true), k + 2);
        let short = place(&w, &order(&w, &w.b, Some(&ob), 2, n, P10, 0, true), k + 3);
        let e = enter(&w, &long, &short, Some(&oa), Some(&ob), n, P10);
        let p = P10 * 13 / 10;
        let (note, en, _) = end(&w, &e.pos, KIND_POSITION_CLOSE, SIDE_B, p, k + 4);
        assert_eq!((en.note.sid, en.note.payee), (ob.r.s.sid, oa.r.s.sid));
        let (sg, a) = apply(&w, e.rb.as_ref().unwrap(), &note, Some(&leg), k + 6);
        let (pn, _) = a.payee_note.unwrap();
        let live = find(&w, &sg, &pn.hash(), pn, 6_700);
        let (sw, b2) = apply(&w, e.ra.as_ref().unwrap(), &live, Some(&leg), k + 7);
        empty(&b2.reserve);
        empty(&a.reserve);
        let g = worth(n, p, SC) - worth(n, P10, SC);
        if full {
            assert_eq!(a.paid, g);
            assert!(a.claim.is_none());
            assert_eq!(owed_to(&b2.reserve), 0);
        } else {
            let (c, _) = a.claim.unwrap();
            assert_eq!((a.paid, a.reserve.called), (5 * KAS, CALLED), "the note it cannot pay calls it, its leg's floor paid first");
            assert_eq!(b2.reserve.held, e.ra.as_ref().unwrap().s.held + 5 * KAS + BEHIND_LEAST - NOTE_MIN, "the floor came into the winner's reserve");
            assert_eq!((c.payee, c.key, c.asked), (oa.r.s.sid, xk(&w.a), g - 5 * KAS), "the rest of the gain, a claim owed to the winner's reserve");
            assert_eq!((a.reserve.owed, a.reserve.basis), (c.asked, c.asked), "counted in what the loser owes and in its basis");
            assert_eq!(owed_to(&b2.reserve), c.asked, "and in what the winner's reserve is owed");
            // (Review IR1-1: what claims owe it no longer holds its owner's withdrawal, and nothing writes that count.)
            let ra2 = find(&w, &sw, &b2.reserve.hash(), b2.reserve, 6_700);
            let f = coin(&w.a, k + 10);
            let (bw, after) = eb::withdraw_behind(&w.lib, &ra2, &w.script("KpfResWithdrawBilateral"), KAS, w.payer(&w.a, &f)).expect("a withdrawal while it is owed");
            ok("its owner withdraws while it is owed a claim", &bw, &w.keys);
            assert_eq!((owed_to(&after), after.held), (c.asked, ra2.s.held - KAS), "what claims owe it is unchanged");
            let claim = find(&w, &sg, &c.hash(), c, 6_700);
            // Later B's reserve holds more (its owner added coins: a reserve written by hand), it is brought back by
            // anyone, and the claim is paid whole into A's reserve by a note of coins, which A's payer takes off what it
            // is owed.
            let rich = Reserve { held: a.reserve.held + 100 * KAS, ..a.reserve };
            let rl = OLive { s: rich, value: (rich.held + kpf_protocol::reserve::RESERVE_CARRIER) as u64, id: Some(w.oid), op: op(k + 8), daa: 6_000 };
            let f = coin(&w.f, k + 13);
            let (bb, back) = eb::back_behind(&w.lib, &rl, &w.script("KpfResWithdrawBilateral"), w.payer(&w.f, &f)).expect("brought back");
            let sb = ok("B's reserve brought back", &bb, &w.keys);
            w.note_stack("KpfResWithdrawBilateral", &sb, 1);
            let rl = find(&w, &sb, &back.hash(), back, 6_000);
            let (sg2, a2) = apply(&w, &rl, &claim, None, k + 9);
            assert_eq!((a2.to_key, a2.paid, a2.reserve.owed, a2.reserve.basis), (0, c.asked, 0, 0));
            let (coins, cv) = a2.payee_note.unwrap();
            assert_eq!((coins.sid, coins.key, coins.asked, cv), (oa.r.s.sid, NONE, c.asked, c.asked + NOTE_MIN));
            let coins = find(&w, &sg2, &coins.hash(), coins, 6_800);
            let (s3, a3) = apply(&w, &ra2, &coins, None, k + 11);
            assert_eq!((owed_to(&a3.reserve), a3.reserve.held), (0, ra2.s.held + c.asked), "what it was owed came in");
            let ra3 = find(&w, &s3, &a3.reserve.hash(), a3.reserve, 6_900);
            let f = coin(&w.a, k + 12);
            let (b, _) = eb::withdraw_behind(&w.lib, &ra3, &w.script("KpfResWithdrawBilateral"), ra3.s.held, w.payer(&w.a, &f)).unwrap();
            ok("the owner withdraws once it is owed nothing", &b, &w.keys);
        }
    }
}

/// A reserve of this form takes no statement: `KpfStmtState` refuses a call on it and a withdrawal stated on it (its
/// dispute period is nothing), so nobody writes it an output of any state (in a library written before 8 December 2026,
/// which holds `KpfStmtState`; a new one holds no copy of it). Its owner withdraws by
/// `KpfResWithdrawBilateral`: while it backs a leg it keeps what every unit is worth at the market's limit (here the
/// price cap, beyond all it holds: refused), and all once its legs left.
#[test]
fn reserve_takes_no_statement() {
    let w = world();
    let n = 10 * SC;
    // A withdrawal stated on it (kind 5): taken by `KpfStmtState` of the same reserve with a dispute period of 600 (and
    // the option rows' empty root, which a reserve of this form keeps nothing of since rebuild D), refused of this one,
    // by the period alone. Every kind meets that check, a stranger's call (kind 11) among them. (In a library written
    // before 8 December 2026: a new one holds no copy of `KpfStmtState`.)
    let old = world_before();
    assert!(w.scripts.iter().all(|s| s.s != "KpfStmtState") && old.scripts.iter().any(|s| s.s == "KpfStmtState"));
    let ob = open(&old, &old.a, 300 * KAS, 900);
    let f = coin(&old.a, 901);
    let twin = Reserve { dispute_period: 600, root: Reserve::root_opened(), ..ob.r.s };
    let shown = OLive { s: twin, ..ob.r.clone() };
    let (b, _, _) = thb::reserve_withdraw(&old.lib, &shown, &old.script("KpfStmtState"), 10 * KAS, [0, 0, 0, 0], T0, old.payer(&old.a, &f)).expect("a withdrawal stated of a reserve of 600 DAA");
    ok("a statement on the same reserve with a dispute period of 600", &b, &old.keys);
    refused_at("a statement on a reserve of this form, the period alone changed", &set_object(&old, &b, 0, &Reserve { dispute_period: 0, ..twin }.hash()), &old.keys, 1);
    refused_at("a statement on a reserve of this form", &set_object(&old, &b, 0, &ob.r.s.hash()), &old.keys, 1);
    let oa = open(&w, &w.a, 300 * KAS, 900);
    // The owner's withdrawal: made while it backs nothing.
    let f = coin(&w.a, 902);
    let (b, next) = eb::withdraw_behind(&w.lib, &oa.r, &w.script("KpfResWithdrawBilateral"), 100 * KAS, w.payer(&w.a, &f)).unwrap();
    let sg = ok("the owner's withdrawal", &b, &w.keys);
    w.note_stack("KpfResWithdrawBilateral", &sg, 1);
    assert_eq!(next.held, 200 * KAS);
    // While it backs a short leg it keeps ten units at the price cap less their entry: refused at the script.
    let ra = find(&w, &sg, &next.hash(), next, 6_000);
    let oa2 = Opened { r: ra, seed: oa.seed };
    let long = place(&w, &order(&w, &w.b, None, 1, n, P10, 20 * KAS, true), 903);
    let short = place(&w, &order(&w, &w.a, Some(&oa2), 2, n, P10, 0, true), 904);
    let e = enter(&w, &long, &short, None, Some(&oa2), n, P10);
    let busy = e.rb.clone().unwrap();
    assert!(withdrawn(&busy.s, KAS).is_err());
    let f = coin(&w.a, 905);
    let forged = eb::withdraw_behind_as(&w.lib, &busy, &w.script("KpfResWithdrawBilateral"), KAS, &Reserve { held: busy.s.held - KAS, ..busy.s }, w.payer(&w.a, &f)).unwrap();
    refused_at("a withdrawal of a reserve that backs a leg", &forged, &w.keys, 1);
    // Once its leg left: made, all it holds.
    let (note, _, _) = end(&w, &e.pos, KIND_POSITION_CLOSE, SIDE_A, P10, 906);
    let (sg, a) = apply(&w, &busy, &note, Some(&w.tpl().leg(n, P10)), 908);
    let empty_r = find(&w, &sg, &a.reserve.hash(), a.reserve, 6_000);
    let f = coin(&w.a, 909);
    let (b, _) = eb::withdraw_behind(&w.lib, &empty_r, &w.script("KpfResWithdrawBilateral"), empty_r.s.held, w.payer(&w.a, &f)).unwrap();
    ok("the owner takes all once nothing faces its reserve", &b, &w.keys);
}

/// A called reserve: the take refuses it; the payer applies a note that asks it, paying the leg's floor first and the
/// rest as a claim, and refuses to apply a claim of it (its share is `KpfResCallPayBilateral`'s). Rebuild D: the note is
/// stated at 11 (10.5 before), so that it asks more than its floor (10 KAS of 5): 5 paid at once, a claim of 5.
#[test]
fn called_reserve() {
    let w = world();
    let n = 10 * SC;
    let ob = open(&w, &w.b, 500 * KAS, 600);
    let called = Opened { r: OLive { s: Reserve { called: 6_400, ..ob.r.s }, op: op(601), ..ob.r.clone() }, seed: ob.seed };
    let long = place(&w, &order(&w, &w.a, None, 1, n, P10, 20 * KAS, true), 602);
    let short = place(&w, &order(&w, &w.b, Some(&ob), 2, n, P10, 0, true), 603);
    let (b, _) = {
        let (t1, _) = w.takes();
        let bb = Behind { reserve: &called.r, seed: called.seed, row: 0, take: &t1 };
        let f = coin(&w.f, 604);
        let mb = eb::match_behind(&w.lib, &w.tpl(), &long, &short, None, Some(&bb), &w.script("KpfOrderMatchBehind"), n, P10, w.payer(&w.f, &f));
        assert!(mb.is_err(), "the model refuses a called reserve");
        // Built as the uncalled reserve's, then shown the called one: refused at the take.
        let (b, m) = match_built(&w, &long, &short, None, Some(&ob), n, P10);
        (set_object(&w, &b, 3, &called.r.s.hash()), m)
    };
    refused_at("a take of a called reserve", &b, &w.keys, 4);
    let e = enter(&w, &long, &short, None, Some(&ob), n, P10);
    let (note, _, _) = end(&w, &e.pos, KIND_POSITION_CLOSE, SIDE_A, P10 * 11 / 10, 610);
    let rb = e.rb.unwrap();
    let cr = OLive { s: Reserve { called: 6_400, ..rb.s }, ..rb };
    let (sg, a) = apply(&w, &cr, &note, Some(&w.tpl().leg(n, P10)), 612);
    assert!(note.s.asked == 10 * KAS && a.to_key == 5 * KAS && a.reserve.called != 0, "the leg's floor is paid first");
    let (c, _) = a.claim.unwrap();
    assert_eq!((c.key, c.asked, a.reserve.owed), (xk(&w.a), 5 * KAS, 5 * KAS), "the rest a claim");
    empty(&a.reserve);
    // The uncalled payer shown the called reserve's claim: refused at the script.
    let rl = find(&w, &sg, &a.reserve.hash(), a.reserve, 6_700);
    let claim = find(&w, &sg, &c.hash(), c, 6_700);
    assert!(kpf_protocol::either::apply(&rl.s, &claim.s, &[], claim.value as i64).is_err(), "the model refuses it");
    let pay = c.asked.min(rl.s.held);
    let fake = Applied { reserve: Reserve { held: rl.s.held - pay, owed: rl.s.owed - pay, basis: rl.s.basis - pay, ..rl.s }, row: None, paid: pay, to_key: pay, payee_note: None, claim: None, to_applier: 0, came: 0 };
    let f = coin(&w.f, 613);
    let b = eb::apply_behind_as(&w.lib, &rl, &claim, &[], &fake, &w.script("KpfResApplyLeftBilateral"), w.payer(&w.f, &f)).unwrap();
    refused_at("a claim of a called reserve applied first come", &b, &w.keys, 1);
}

/// The one leg's price of an end, disputed at point 2 and answered by a citation (`KpfBiAnswerPriceBehind`), right and
/// wrong; a row's point (1) by `KpfStmtAnswerRow`, which takes the position's hash and serves this form as it is.
#[test]
fn price_answered() {
    let w = world();
    let n = 10 * SC;
    let ob = open(&w, &w.b, 500 * KAS, 700);
    let long = place(&w, &order(&w, &w.a, None, 1, n, P10, 20 * KAS, true), 702);
    let short = place(&w, &order(&w, &w.b, Some(&ob), 2, n, P10, 0, true), 703);
    let e = enter(&w, &long, &short, None, Some(&ob), n, P10);
    let p = P10 * 105 / 100;
    let f = coin(&w.a, 704);
    let (b, st, tk, _) = end_built1(&w.lib, &e.pos, &w.script("KpfBiStateBehind"), KIND_POSITION_CLOSE, SIDE_A, p, T0, w.payer(&w.a, &f)).unwrap();
    let sg = ok("a statement", &b, &w.keys);
    let live = nth(&sg, 0, st, LANDED);
    let bound = e.pos.s.bound(KIND_POSITION_CLOSE, SIDE_A, T0);
    for (point, price, right) in [(2, p, true), (2, p * 2, false)] {
        let f = coin(&w.w, 705);
        let (bp, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.w), point, w.payer(&w.w, &f)).unwrap();
        let q = nth(&ok("disputed", &bp, &w.keys), 0, q, DISPUTED);
        let cited = w.cited(price);
        let f = coin(&w.c, 706);
        let (ba, r) = eb::answer_price_behind(&w.lib, &q, &bound, &tk, &w.script("KpfBiAnswerPriceBehind"), (&w.script("KpfPriceCite"), &cited), xk(&w.c), w.payer(&w.c, &f), None).unwrap();
        assert_eq!(r, right);
        let sa = ok("a price answered", &ba, &w.keys);
        w.note_stack("KpfBiAnswerPriceBehind", &sa, 1);
    }
    // A row (point 1): the built answer serves the position of this form.
    let f = coin(&w.w, 707);
    let (bp, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.w), 1, w.payer(&w.w, &f)).unwrap();
    let q = nth(&ok("disputed", &bp, &w.keys), 0, q, DISPUTED);
    let f = coin(&w.c, 708);
    let (ba, r) = tb::bilateral_answer_row(&w.lib, &q, &tk, 1, &[0; 32], &e.pos.s.x.legs[0], &w.script("KpfStmtAnswerRow"), xk(&w.c), w.payer(&w.c, &f), None).unwrap();
    assert!(r, "the row is right");
    ok("a row answered", &ba, &w.keys);
}

/// The sizes, masses and stacks: a match of two sides behind with both orders resting fits a block (RE-8); each script's
/// size and the deepest stack it asked over these runs, printed.
#[test]
fn sizes_and_masses() {
    let w = world();
    let n = 10 * SC;
    let oa = open(&w, &w.a, 500 * KAS, 800);
    let ob = open(&w, &w.b, 500 * KAS, 801);
    // Both orders rest: each has 20 units, a match takes 10, and each keeps two leasts.
    let lo = EitherOrder { left: 2 * n, margin: 3 * BEHIND_LEAST, ..order(&w, &w.a, Some(&oa), 1, n, P10, 0, true) };
    let so = EitherOrder { left: 2 * n, margin: 3 * BEHIND_LEAST, ..order(&w, &w.b, Some(&ob), 2, n, P10, 0, true) };
    let long = place(&w, &lo, 802);
    let short = place(&w, &so, 803);
    let e = enter(&w, &long, &short, Some(&oa), Some(&ob), n, P10);
    let m = &e.sg.mass;
    println!("a match of two sides behind, both orders resting: {} bytes, compute mass {}, transient mass {}, storage mass {} (a block: 500,000)", m.size, m.compute, m.transient, m.storage);
    assert!(m.storage < 450_000, "RE-8: {}", m.storage);
    // One side behind, both resting.
    let lo = EitherOrder { left: 2 * n, margin: 60 * KAS, ..order(&w, &w.a, None, 1, n, P10, 0, true) };
    let long = place(&w, &lo, 804);
    let short = place(&w, &EitherOrder { owner: xk(&w.b), ..so }, 805);
    let e1 = enter(&w, &long, &short, None, Some(&ob), n, P10);
    let m1 = &e1.sg.mass;
    println!("a match of one side behind, both orders resting: {} bytes, compute mass {}, transient mass {}, storage mass {}", m1.size, m1.compute, m1.transient, m1.storage);
    let (note, _, sa) = end(&w, &e1.pos, KIND_POSITION_CLOSE, SIDE_A, P10 * 104 / 100, 806);
    println!("an end applied: {} bytes, storage mass {}", sa.mass.size, sa.mass.storage);
    let (sg, _) = apply(&w, e1.rb.as_ref().unwrap(), &note, Some(&w.tpl().leg(n, P10)), 808);
    println!("a note applied: {} bytes, compute mass {}, storage mass {}", sg.mass.size, sg.mass.compute, sg.mass.storage);
    for name in kpf_protocol::either_artifacts::EITHER {
        println!("{name}: {} bytes; stack at its deepest here {:?} of 244", code_of(name).unwrap().len(), w.most.borrow().get(name));
    }
    // (The exit's rebuild, docs/DESIGN-EXIT-ONE.md, "As built": KpfOrderMatchBehind 4,145 to 4,173 and KpfOrderMatchBehindFee
    // 4,284 to 4,312 (each side's time stamped, E); KpfBiStateBehind 2,486 to 3,491 and KpfBiStateLegsBehind 2,183 to 3,108
    // (the exit's note, a key's own time alone written, the mark's raise D); KpfBiAnswerCloseBehind 2,871 to 2,958 and
    // KpfBiAnswerCloseLegsBehind 2,961 to 3,047 (a close by any key, the outputs shown, the line for another key);
    // KpfBiAnswerWithdrawBehind 2,504 to 2,589 (the raise).)
    // (One book a market, docs/DESIGN-ONE-BOOK.md: the placement and the cancel are the 183 family's, KpfOrderPlace
    // and KpfOrderCancel; KpfResTakeLeg 3,612 and its fee twin 3,765 to 3,771; KpfOrderMatchBehind 4,173 and its fee
    // twin 4,312 to 4,371; the fee's bound raised to 500 bp, 4,394. Marks with both sides behind: KpfResSettleBilateral, and KpfBiStateBehind,
    // KpfBiAnswerWithdrawBehind and KpfBiApplyWithdrawBehind as that change and parts on the 249 form left them; the
    // corrections of review IR19: those three, 4,276, 3,281 and 6,163, and KpfResWithdrawBilateral 2,024. The
    // corrections of review IR20: KpfOrderMatchBehind 4,530, KpfResTakeLeg 3,771 (its order shown in 99 bytes). The
    // statement layout, build L (docs/DESIGN-LAYOUT-W3.md): KpfBiStateBehind 4,276 to 4,375, KpfBiStateLegsBehind 3,148 to
    // 3,402, KpfBiAnswerWithdrawBehind 3,281 to 3,227, KpfResSettleBilateral 2,672 to 2,747, KpfBiApplyWithdrawBehind 6,163
    // to 6,678. Build BIRTH, docs/DESIGN-LAYOUT-W3.md, "As built, build BIRTH": KpfOrderMatchBehind 4,594,
    // KpfBiMergeBehind 3,091, KpfBiMergeHoldingFeeBehind 3,174; KpfResTakeLeg reads the order's twelve numbers in the same
    // 3,771. Build STEP (docs/DESIGN-LAYOUT-W3.md, 2): KpfBiStateBehind 4,375 to 4,531, KpfBiAnswerCloseBehind 3,438 to
    // 3,819, KpfBiAnswerWithdrawBehind 3,227 to 4,322. Build LEGS, docs/DESIGN-LAYOUT-W3.md, "As built, build LEGS": KpfBiStateLegsBehind 3,402 to 4,421 (a mark of
    // several legs, a ticket's part), and the new KpfBiApplyWithdrawLegsBehind 13,694. Build BAND (docs/DESIGN-PRICE-BAND.md, "As built, build BAND"),
    // merged with LEGS: KpfBiAnswerPriceBehind 1,703 to 1,764, KpfBiAnswerPriceLegsBehind 1,716 to 1,777,
    // KpfBiAnswerPriceHoldingFeeBehind 1,740 to 1,801: the note's band judged.
    // Build STEP-LEGS, docs/DESIGN-LAYOUT-W3.md, "STEP-LEGS", merged with BAND: KpfBiStateLegsBehind 4,421 to 4,577 (the
    // step of several legs), KpfBiAnswerCloseLegsBehind 3,539 to 5,204 (the legs shown, the whole's refusal),
    // KpfBiMergeBehind 3,091 to 3,899 and KpfBiMergeHoldingFeeBehind 3,174 to 4,104 (each position shown whole; no two legs
    // of one market and one direction; with both sides behind, both sign). Build OUT, docs/DESIGN-LEG-OUT.md:
    // KpfBiStateLegsBehind 4,577 to 4,767, KpfBiAnswerWithdrawBehind 4,322 to 4,512, KpfBiApplyWithdrawLegsBehind 13,694
    // to 14,048 (a leg out); the corrections of review IR23: KpfBiStateLegsBehind 4,767 to 4,773 (the named leg one of the
    // n), KpfBiApplyWithdrawLegsBehind 14,048 to 14,088 (a row that keeps a unit keeps its head; an emptied row's entries
    // nothing); the corrections of review IR24: KpfBiStateBehind 4,531 to 4,546 and KpfBiStateLegsBehind 4,773 to 4,789 (the
    // scale said and the cut held); the corrections of review IR25: KpfBiAnswerCloseBehind 3,819 to 3,823,
    // KpfBiAnswerCloseLegsBehind 5,204 to 5,200 and KpfBiAnswerWithdrawBehind 4,512 to 4,535 (a trace not the position's read no further).)
    let sizes = [("KpfResOpenBilateral", 640), ("KpfResTakeLeg", 2_696), ("KpfOrderMatchBehind", 3_688), ("KpfBiStateBehind", 3_137), ("KpfBiAnswerCloseBehind", 2_456), ("KpfBiAnswerPriceBehind", 1_418), ("KpfResApplyLeftBilateral", 2_891), ("KpfResWithdrawBilateral", 1_642), ("KpfBiDepositBehind", 484), ("KpfBiCloseBothBehind", 612), ("KpfBiStateLegsBehind", 3_323), ("KpfBiAnswerCloseLegsBehind", 3_276), ("KpfBiAnswerPriceLegsBehind", 1_426), ("KpfBiCloseBothLegsBehind", 620), ("KpfResApplyLeftManyBilateral", 4_529), ("KpfBiMergeBehind", 3_052), ("KpfBiNetBehind", 1_992), ("KpfBiAnswerPriceHoldingFeeBehind", 1_444), ("KpfResApplyLeftFeeBilateral", 5_280), ("KpfBiMergeHoldingFeeBehind", 3_042), ("KpfBiNetHoldingFeeBehind", 2_962), ("KpfBiHandOverBehind", 1_849), ("KpfOfferTakeBehind", 2_123), ("KpfResCallPayBilateral", 1_950), ("KpfBiAnswerWithdrawBehind", 2_775), ("KpfResSettleBilateral", 1_875), ("KpfBiApplyWithdrawBehind", 4_485), ("KpfBiApplyWithdrawLegsBehind", 9_108)];
    assert_eq!(sizes.len(), kpf_protocol::either_artifacts::EITHER.len(), "every script of the family pinned");
    for (name, len) in sizes {
        assert_eq!(code_of(name).unwrap().len(), len, "{name}'s size as pinned");
    }
}

/// No built script changes: the default library's and the bilateral family's pinned manifests are the main line's
/// these ten were merged with (their digests), and none of their scripts is among the ten. (The default library's
/// manifest lost the 171 family's fifty-seven on 7 December 2026: they are pinned in contracts/legacy/artifacts/backed/,
/// whose manifest is pinned here too, each artifact as it was.)
#[test]
fn built_scripts_unchanged() {
    use sha2::{Digest, Sha256};
    let hex = |b: &[u8]| Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect::<String>();
    assert_eq!(hex(kpf_protocol::thin_artifacts::manifest_text().replace("\r\n", "\n").as_bytes()), DEFAULT_MANIFEST);
    assert_eq!(hex(kpf_protocol::bilateral_artifacts::manifest_text().replace("\r\n", "\n").as_bytes()), BILATERAL_MANIFEST);
    assert_eq!(hex(kpf_protocol::backed_artifacts::manifest_text().replace("\r\n", "\n").as_bytes()), BACKED_MANIFEST);
    for n in kpf_protocol::either_artifacts::EITHER {
        assert!(!kpf_protocol::thin_artifacts::SCRIPTS.contains(&n) && !kpf_protocol::bilateral_artifacts::BILATERAL.contains(&n));
    }
}

/// The genesis of one copy each of the scripts `names` at `kas` KAS a copy for one funder, and a registry of four
/// anchors of it: the code of the first `first` scripts and of all of them (sha256), the genesis's id, size and
/// storage mass, the registry's id, and the genesis's transaction.
fn lib_pins(names: &[&'static str], first: usize, kas: i64) -> ((String, String, String, u64, u64, String), kaspa_consensus_core::tx::Transaction) {
    use sha2::{Digest, Sha256};
    let hex = |b: &[u8]| Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect::<String>();
    let head: Vec<u8> = names[..first].iter().flat_map(|n| code_of(n).expect("a script of the library").to_vec()).collect();
    let all: Vec<u8> = names.iter().flat_map(|n| code_of(n).expect("a script of the library").to_vec()).collect();
    let (f, keys) = (kp(9), {
        let mut k = KeySet::new();
        k.add_keypair(kp(9));
        k
    });
    let funds = vec![KeyUtxo { amount: 2_000 * KAS as u64, ..fund_at(xk(&f), 1, 6_000) }];
    let (g, lib) = tb::bilateral_lib_genesis_of(names, 1, (kas * KAS) as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = ok("the library's genesis", &g, &keys);
    let rfunds = vec![fund_at(xk(&f), 2, 6_000)];
    let (r, _) = tb::bilateral_registry_genesis(&lib, 4, 5 * KAS as u64, Payer { funds: &rfunds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("a registry");
    let rs = ok("the registry's genesis", &r, &keys);
    ((hex(&head), hex(&all), gs.tx.id().to_string(), gs.mass.size, gs.mass.storage, rs.tx.id().to_string()), gs.tx.clone())
}

/// The library of the live forms (`library create --form bilateral`) without the 171 family (docs/DESIGN-RESERVE-SOUND.md,
/// "As built, the live library without the 171 family"): its genesis writes the ten shared scripts a live object reaches,
/// the nineteen of both margins in the position and the thirty-one of a reserve on either side (60: the companion of a
/// mark with both sides behind among them, docs/DESIGN-MARK-LIVE.md, "As built, step 3: both sides behind"), in that
/// order, and nothing of the 171 family's fifty-seven nor of the eight shared scripts no live object reaches. Pinned: the
/// two manifests of the 183 and 249 forms (unchanged by the drop), the 29 scripts before the 249 form's and all 60, the
/// genesis of one copy each at 11 KAS (its id, size and storage mass) and a registry of four anchors of it; the tool's
/// least copy (7 KAS, 13 before) and the genesis at it. A library of the 59 written before the companion is read.
#[test]
fn the_library_of_the_live_forms_without_the_171_family() {
    use sha2::{Digest, Sha256};
    let hex = |b: &[u8]| Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect::<String>();
    assert_eq!(hex(kpf_protocol::bilateral_artifacts::manifest_text().replace("\r\n", "\n").as_bytes()), BILATERAL_MANIFEST);
    assert_eq!(hex(kpf_protocol::either_artifacts::manifest_text().replace("\r\n", "\n").as_bytes()), EITHER_MANIFEST);
    let names = tb::bilateral_lib_names();
    assert_eq!(names.len(), 91, "the hold last (docs/DESIGN-STAKE-CAP.md, \"As built\"), the four of the silence before it (docs/DESIGN-SILENCE.md, \"As built\"); before them: 56, the sort's out (docs/DESIGN-SORT-LIVE.md, \"As built, S1\", of the review line joined), the five of token collateral (docs/DESIGN-TOKEN-LIVE.md, \"As built, T1\"), the three of the 249 form (\"As built, T2\"), the two of a withdrawal of a token position and the hand-over of one of the 249 form (\"As built, T3\"), the seven of options (docs/DESIGN-OPTIONS.md, \"As built, O1\"), the four of O2 (\"As built, O2\"), the four of O3a (\"As built, O3a\"), the three of O3b (\"As built, O3b\")");
    assert_eq!(names[28], "KpfBiOut", "the sort's out, the 29th (docs/DESIGN-SORT-LIVE.md, \"As built, S1\")");
    assert_eq!(&names[57..62], kpf_protocol::token_artifacts::TOKEN, "the five after the 57");
    assert_eq!(&names[62..65], kpf_protocol::token_artifacts::TOKEN_BEHIND, "the three after them");
    assert_eq!(&names[65..67], kpf_protocol::token_artifacts::TOKEN_WITHDRAW, "the two after them");
    assert_eq!(&names[67..68], kpf_protocol::token_artifacts::TOKEN_HAND, "the hand-over after them");
    assert_eq!(&names[68..75], kpf_protocol::option_artifacts::OPTION, "the seven of options after them");
    assert_eq!(&names[75..79], kpf_protocol::option_artifacts::OPTION_LEGS, "the four of O2 after the seven");
    assert_eq!(&names[79..83], kpf_protocol::option_artifacts::OPTION_BEHIND, "the four of O3a after the four of O2");
    assert_eq!(&names[83..86], kpf_protocol::option_artifacts::OPTION_WRITER, "the three of O3b before the four of the silence");
    assert_eq!(&names[..10], ["KpfPriceWrite", "KpfPriceCite", "KpfStmtApply", "KpfStmtVoid", "KpfStmtDisputePoint", "KpfStmtAnswerRow", "KpfBackedDeposit", "KpfLibCopy", "KpfFeeSweep", "KpfFeePay"]);
    let left = tb::lib_left_names();
    assert_eq!(left.len(), 65);
    for n in &left {
        assert!(!names.contains(n), "{n} is out of the library");
        assert!(kpf_protocol::backed_artifacts::is_backed(n) || tb::LEFT_SHARED.contains(n), "{n}: of the 171 family, or one of the eight");
    }
    let (said, g) = lib_pins(&names, 28, 11);
    println!("the library of the live forms: {said:?}");
    assert_eq!(said, (LIB_29.to_string(), LIB_60.to_string(), LIB_GENESIS.to_string(), LIB_GENESIS_SIZE, LIB_GENESIS_STORAGE, REGISTRY_GENESIS.to_string()));
    assert_eq!(g.outputs.len(), 101, "the change, 91 copies, a second of KpfPriceCite, the second copies of RACE_COPIES and three more of each of FOUR_COPIES");
    let made = tb::bilateral_lib_scripts(&g, 0);
    assert!(made.iter().all(|s| !left.contains(&s.s)) && !tb::lib_has_left(&made));
    assert!(tb::bilateral_lib_check(&g).is_ok());
    assert!(tb::lib_has_settle(&made) && tb::lib_has_either(&made) && tb::lib_has_legs(&made) && tb::lib_has_token(&made) && tb::lib_has_token_behind(&made) && tb::lib_has_token_withdraw(&made) && tb::lib_has_token_hand(&made));
    let option = |n: &&str| kpf_protocol::option_artifacts::OPTION.contains(n) || kpf_protocol::option_artifacts::OPTION_LEGS.contains(n) || kpf_protocol::option_artifacts::OPTION_BEHIND.contains(n) || kpf_protocol::option_artifacts::OPTION_WRITER.contains(n);
    let o3b = |n: &&str| kpf_protocol::option_artifacts::OPTION_WRITER.contains(n);
    let o3 = |n: &&str| kpf_protocol::option_artifacts::OPTION_BEHIND.contains(n) || o3b(n);
    let token = |n: &&str| kpf_protocol::token_artifacts::TOKEN.contains(n) || kpf_protocol::token_artifacts::TOKEN_BEHIND.contains(n) || kpf_protocol::token_artifacts::TOKEN_WITHDRAW.contains(n) || kpf_protocol::token_artifacts::TOKEN_HAND.contains(n) || option(n);
    assert!(tb::lib_has_option(&made) && tb::lib_has_option_legs(&made) && tb::lib_has_option_behind(&made) && tb::lib_has_option_writer(&made) && tb::lib_has_silence(&made));
    // A library of the 90 written before the hold is read; it freezes nothing. The hold without the four of the silence:
    // refused (docs/DESIGN-STAKE-CAP.md, "As built").
    assert!(tb::lib_has_hold(&made));
    let hold = |n: &&str| kpf_protocol::hold_artifacts::HOLD.contains(n);
    let b90: Vec<&str> = names.iter().copied().filter(|n| !hold(n)).collect();
    assert_eq!(b90.len(), 90);
    let (_, g90) = lib_pins(&b90, 28, 11);
    assert!(tb::bilateral_lib_check(&g90).is_ok(), "a library of 90 is read");
    assert!(!tb::lib_has_hold(&tb::bilateral_lib_scripts(&g90, 0)));
    let bh: Vec<&str> = names.iter().copied().filter(|n| !kpf_protocol::silence_artifacts::SILENCE.contains(n)).collect();
    let (_, gh) = lib_pins(&bh, 28, 11);
    assert!(tb::bilateral_lib_check(&gh).is_err(), "a library with the hold and not the four of the silence is refused");
    let names = b90;
    // A library of the 86 written before the committee's silence is read; it takes no statement of no price. Some of the
    // four and not all, or the four without the three of O3b: refused (docs/DESIGN-SILENCE.md, "As built").
    let silence = |n: &&str| kpf_protocol::silence_artifacts::SILENCE.contains(n);
    let b86: Vec<&str> = names.iter().copied().filter(|n| !silence(n)).collect();
    assert_eq!(b86.len(), 86);
    let (_, g86) = lib_pins(&b86, 28, 11);
    assert!(tb::bilateral_lib_check(&g86).is_ok(), "a library of 86 is read");
    assert!(!tb::lib_has_silence(&tb::bilateral_lib_scripts(&g86, 0)));
    let b89: Vec<&str> = names.iter().copied().filter(|n| *n != "KpfBiAnswerNoPrice").collect();
    let (_, g89) = lib_pins(&b89, 28, 11);
    assert!(tb::bilateral_lib_check(&g89).is_err(), "a library with three of the four of the silence is refused");
    let b87: Vec<&str> = names.iter().copied().filter(|n| !o3b(n)).collect();
    let (_, g87) = lib_pins(&b87, 28, 11);
    assert!(tb::bilateral_lib_check(&g87).is_err(), "a library with the four of the silence and not the three of O3b is refused");
    let names = b86;
    // A library of the 83 written before O3b is read; it holds no option position with the writer behind its reserve.
    // Some of the three and not all, or the three without the four of O3a: refused.
    let b83: Vec<&str> = names.iter().copied().filter(|n| !o3b(n)).collect();
    assert_eq!(b83.len(), 83);
    let (_, g83) = lib_pins(&b83, 28, 11);
    assert!(tb::bilateral_lib_check(&g83).is_ok(), "a library of 83 is read");
    let made83 = tb::bilateral_lib_scripts(&g83, 0);
    assert!(tb::lib_has_option_behind(&made83) && !tb::lib_has_option_writer(&made83));
    let b85: Vec<&str> = names.iter().copied().filter(|n| *n != "KpfResTakeOption").collect();
    let (_, g85) = lib_pins(&b85, 28, 11);
    assert!(tb::bilateral_lib_check(&g85).is_err(), "a library with two of the three of O3b is refused");
    let b82w: Vec<&str> = names.iter().copied().filter(|n| !kpf_protocol::option_artifacts::OPTION_BEHIND.contains(n)).collect();
    let (_, g82w) = lib_pins(&b82w, 28, 11);
    assert!(tb::bilateral_lib_check(&g82w).is_err(), "a library with the three of O3b and not the four of O3a is refused");
    // A library of the 79 written before O3a is read; it holds no option position with the holder behind its reserve.
    // Some of the four and not all, or the four without the four of O2: refused.
    let b79: Vec<&str> = names.iter().copied().filter(|n| !o3(n)).collect();
    assert_eq!(b79.len(), 79);
    let (_, g79) = lib_pins(&b79, 28, 11);
    assert!(tb::bilateral_lib_check(&g79).is_ok(), "a library of 79 is read");
    let made79 = tb::bilateral_lib_scripts(&g79, 0);
    assert!(tb::lib_has_option_legs(&made79) && !tb::lib_has_option_behind(&made79));
    let b82: Vec<&str> = names.iter().copied().filter(|n| *n != "KpfBiStateOptionBehind" && !o3b(n)).collect();
    let (_, g82) = lib_pins(&b82, 28, 11);
    assert!(tb::bilateral_lib_check(&g82).is_err(), "a library with three of the four of O3a is refused");
    let b79o: Vec<&str> = names.iter().copied().filter(|n| !kpf_protocol::option_artifacts::OPTION_LEGS.contains(n) && !o3b(n)).collect();
    let (_, g79o) = lib_pins(&b79o, 28, 11);
    assert!(tb::bilateral_lib_check(&g79o).is_err(), "a library with the four of O3a and not the four of O2 is refused");
    // A library of the 74 written before O2 is read; it merges no position of options. Some of the four and not all, or
    // the four without the seven: refused.
    let o2 = |n: &&str| kpf_protocol::option_artifacts::OPTION_LEGS.contains(n);
    // (The libraries of main before the review line was joined hold no sort's out: 78 is the 79 without it.)
    let b78: Vec<&str> = names.iter().copied().filter(|n| !kpf_protocol::bilateral_artifacts::OUT.contains(n) && !o3(n)).collect();
    assert_eq!(b78.len(), 78);
    let (_, g78) = lib_pins(&b78, 28, 11);
    assert!(tb::bilateral_lib_check(&g78).is_ok(), "a library of 78 is read");
    let made78 = tb::bilateral_lib_scripts(&g78, 0);
    assert!(tb::lib_has_option_legs(&made78) && !tb::lib_has_out(&made78));
    let b74: Vec<&str> = names.iter().copied().filter(|n| !o2(n) && !o3(n) && !kpf_protocol::bilateral_artifacts::OUT.contains(n)).collect();
    assert_eq!(b74.len(), 74);
    let (_, g74) = lib_pins(&b74, 28, 11);
    assert!(tb::bilateral_lib_check(&g74).is_ok(), "a library of 74 is read");
    let made74 = tb::bilateral_lib_scripts(&g74, 0);
    assert!(tb::lib_has_option(&made74) && !tb::lib_has_option_legs(&made74));
    let b77: Vec<&str> = names.iter().copied().filter(|n| *n != "KpfBiRiskOptionLegs").collect();
    let (_, g77) = lib_pins(&b77, 28, 11);
    assert!(tb::bilateral_lib_check(&g77).is_err(), "a library with three of the four is refused");
    let b71: Vec<&str> = names.iter().copied().filter(|n| !kpf_protocol::option_artifacts::OPTION.contains(n)).collect();
    let (_, g71) = lib_pins(&b71, 28, 11);
    assert!(tb::bilateral_lib_check(&g71).is_err(), "a library with the four and not the seven is refused");
    // A library of the 67 written before O1 is read; it holds no option position. Some of the seven and not all, or the
    // seven without the eleven of token collateral: refused.
    let b67: Vec<&str> = names.iter().copied().filter(|n| !option(n) && !kpf_protocol::bilateral_artifacts::OUT.contains(n)).collect();
    assert_eq!(b67.len(), 67);
    let (_, g67) = lib_pins(&b67, 28, 11);
    assert!(tb::bilateral_lib_check(&g67).is_ok(), "a library of 67 is read");
    let made67 = tb::bilateral_lib_scripts(&g67, 0);
    assert!(tb::lib_has_token_hand(&made67) && !tb::lib_has_option(&made67));
    let b73: Vec<&str> = names.iter().copied().filter(|n| *n != "KpfBiRiskOption").collect();
    let (_, g73) = lib_pins(&b73, 28, 11);
    assert!(tb::bilateral_lib_check(&g73).is_err(), "a library with six of the seven is refused");
    let b70: Vec<&str> = names.iter().copied().filter(|n| !kpf_protocol::token_artifacts::TOKEN_HAND.contains(n)).collect();
    let (_, g70) = lib_pins(&b70, 28, 11);
    assert!(tb::bilateral_lib_check(&g70).is_err(), "a library with the seven and not the eleven is refused");
    // A library of the 54 written before the companion (one book a market's, without the companion nor the apply of
    // several legs, which came after it) is read; it marks one side behind alone, of one leg.
    let legs = |n: &&str| kpf_protocol::either_artifacts::LEGS_BEHIND.contains(n);
    let out = |n: &&str| kpf_protocol::bilateral_artifacts::OUT.contains(n);
    let b54: Vec<&str> = names.iter().copied().filter(|n| !kpf_protocol::either_artifacts::SETTLE_BEHIND.contains(n) && !legs(n) && !out(n) && !token(n)).collect();
    assert_eq!(b54.len(), 54);
    let (_, g54) = lib_pins(&b54, 28, 11);
    assert!(tb::bilateral_lib_check(&g54).is_ok(), "a library of 54 is read");
    let made54 = tb::bilateral_lib_scripts(&g54, 0);
    assert!(!tb::lib_has_settle(&made54) && tb::lib_has_either(&made54) && !tb::lib_has_legs(&made54));
    // A library of the 55 written before build LEGS (docs/DESIGN-LAYOUT-W3.md, "As built, build LEGS") is read; it marks a
    // position of one leg alone.
    let b55: Vec<&str> = names.iter().copied().filter(|n| !legs(n) && !out(n) && !token(n)).collect();
    assert_eq!(b55.len(), 55);
    let (_, g55) = lib_pins(&b55, 28, 11);
    assert!(tb::bilateral_lib_check(&g55).is_ok(), "a library of 55 is read");
    let made55 = tb::bilateral_lib_scripts(&g55, 0);
    assert!(tb::lib_has_settle(&made55) && tb::lib_has_either(&made55) && !tb::lib_has_legs(&made55));
    // A library of the 56 written before the sort's out (docs/DESIGN-SORT-LIVE.md, "As built, S1") and token collateral
    // is read; it re-pairs no position and takes no token leg.
    let b56: Vec<&str> = names.iter().copied().filter(|n| !out(n) && !token(n)).collect();
    assert_eq!(b56.len(), 56);
    let (_, g56) = lib_pins(&b56, 28, 11);
    assert!(tb::bilateral_lib_check(&g56).is_ok(), "a library of 56 is read");
    let made56 = tb::bilateral_lib_scripts(&g56, 0);
    assert!(tb::lib_has_legs(&made56) && !tb::lib_has_out(&made56) && !tb::lib_has_token(&made56) && tb::lib_has_out(&made));
    // A library of the 57 written before token collateral (T1) on the review line, the sort's out its last name of the
    // nineteen, is read; no position in it takes a token leg.
    let b57: Vec<&str> = names.iter().copied().filter(|n| !token(n) && !option(n)).collect();
    assert_eq!(b57.len(), 57);
    let (_, g57) = lib_pins(&b57, 28, 11);
    assert!(tb::bilateral_lib_check(&g57).is_ok(), "a library of 57 is read");
    let made57 = tb::bilateral_lib_scripts(&g57, 0);
    assert!(tb::lib_has_out(&made57) && !tb::lib_has_token(&made57));
    // A library of the 61 written before T2, without the sort's out (step T1 as built before the two lines met), is
    // read; no position of the 249 form in it takes a token leg, and it re-pairs no position.
    let hand = |n: &&str| kpf_protocol::token_artifacts::TOKEN_HAND.contains(n) || option(n);
    let withdraw = |n: &&str| kpf_protocol::token_artifacts::TOKEN_WITHDRAW.contains(n) || hand(n);
    let behind = |n: &&str| kpf_protocol::token_artifacts::TOKEN_BEHIND.contains(n) || withdraw(n);
    let b61: Vec<&str> = names.iter().copied().filter(|n| !behind(n) && !out(n)).collect();
    assert_eq!(b61.len(), 61);
    let (_, g61) = lib_pins(&b61, 28, 11);
    assert!(tb::bilateral_lib_check(&g61).is_ok(), "a library of 61 is read");
    let made61 = tb::bilateral_lib_scripts(&g61, 0);
    assert!(tb::lib_has_token(&made61) && !tb::lib_has_out(&made61) && !tb::lib_has_token_behind(&made61) && !tb::lib_has_token_withdraw(&made61));
    // A library of the 64 written before T3 is read; no token position in it is withdrawn from.
    let b64: Vec<&str> = names.iter().copied().filter(|n| !withdraw(n) && !out(n)).collect();
    assert_eq!(b64.len(), 64);
    let (_, g64) = lib_pins(&b64, 28, 11);
    assert!(tb::bilateral_lib_check(&g64).is_ok(), "a library of 64 is read");
    let made64 = tb::bilateral_lib_scripts(&g64, 0);
    assert!(tb::lib_has_token_behind(&made64) && !tb::lib_has_token_withdraw(&made64));
    // One of the two and not the other, or the two without the three: refused.
    let b65: Vec<&str> = names.iter().copied().filter(|n| *n != "KpfBiAnswerWithdrawToken" && !option(n)).collect();
    let (_, g65) = lib_pins(&b65, 28, 11);
    assert!(tb::bilateral_lib_check(&g65).is_err(), "a library with one of the two is refused");
    let b63w: Vec<&str> = names.iter().copied().filter(|n| !kpf_protocol::token_artifacts::TOKEN_BEHIND.contains(n) && !hand(n)).collect();
    let (_, g63w) = lib_pins(&b63w, 28, 11);
    assert!(tb::bilateral_lib_check(&g63w).is_err(), "a library with the two and not the three is refused");
    // A library of the 66 written before the hand-over of the 249 form is read; the hand-over without the two refused.
    let b66: Vec<&str> = names.iter().copied().filter(|n| !hand(n) && !out(n)).collect();
    assert_eq!(b66.len(), 66);
    let (_, g66) = lib_pins(&b66, 28, 11);
    assert!(tb::bilateral_lib_check(&g66).is_ok(), "a library of 66 is read");
    let made66 = tb::bilateral_lib_scripts(&g66, 0);
    assert!(tb::lib_has_token_withdraw(&made66) && !tb::lib_has_token_hand(&made66));
    let b65h: Vec<&str> = names.iter().copied().filter(|n| !kpf_protocol::token_artifacts::TOKEN_WITHDRAW.contains(n) && !option(n)).collect();
    let (_, g65h) = lib_pins(&b65h, 28, 11);
    assert!(tb::bilateral_lib_check(&g65h).is_err(), "a library with the hand-over and not the two is refused");
    // Some of the five and not all: refused. Some of the three and not all, or the three without the five: refused.
    let b58: Vec<&str> = names.iter().copied().filter(|n| *n != "KpfBiPayVaultNote" && !option(n)).collect();
    let (_, g58) = lib_pins(&b58, 28, 11);
    assert!(tb::bilateral_lib_check(&g58).is_err(), "a library with four of the five is refused");
    let b63: Vec<&str> = names.iter().copied().filter(|n| *n != "KpfBiAnswerCloseTokenBehind" && !withdraw(n)).collect();
    let (_, g63) = lib_pins(&b63, 28, 11);
    assert!(tb::bilateral_lib_check(&g63).is_err(), "a library with two of the three is refused");
    let b59: Vec<&str> = names.iter().copied().filter(|n| !kpf_protocol::token_artifacts::TOKEN.contains(n) && !withdraw(n)).collect();
    let (_, g59) = lib_pins(&b59, 28, 11);
    assert!(tb::bilateral_lib_check(&g59).is_err(), "a library with the three and none of the five is refused");
    // The tool's least copy: (86 + 2 + 2 + 6) x 4 x 10^12 / 450,000 is 8.53 KAS, 9 KAS a copy (8.27 for the 83 before O3b,
    // 7.91 and 8 KAS for the 79 before O3a, 7.82 for the 78 before the
    // review line was joined, 7.47 for the 74 before O2; 6.84 and 7 KAS for the 67 before O1, 6.76 for the 66 before the
    // hand-over, 6.58 for the 64 before T3, 6.31 for the 61 before T2; on the review line 6.40 for its 62 and 5.96 and 6
    // KAS for its 57; 5.87 and 6 KAS for the 56 before token collateral; 5.78 for the 55 before build LEGS; 7 for the 60
    // of three books; 13 KAS for the 124).
    let least = tb::bilateral_lib_copy_least(1);
    assert_eq!(least, 9 * KAS as u64, "(86 + 2 + 2 + 6) x 4 x 10^12 / 450,000 is 8.53 KAS: 9 KAS a copy (8.27 for the 83 before O3b, 7.91 and 8 KAS for the 79 before O3a, 7.82 for the 78 before the review line was joined, 7.47 for the 74 before O2)");
    let ((_, _, _, size, storage, _), _) = lib_pins(&names, 28, 9);
    println!("at the least copy, 9 KAS: {size} bytes, storage mass {storage} of 500,000");
    assert_eq!((size, storage), LIB_GENESIS_AT_LEAST);
}

/// A library of the live forms written before 8 December 2026 (the 124 of `bilateral_lib_names_before`: the default
/// library's 75, the 171 family's fifty-seven among them, then the nineteen and the thirty) is the one it was, byte for
/// byte (its genesis's id, size and storage mass and its registry's, as pinned before the drop), and is still read: the
/// check takes it, and takes one of 122 written before the two of a mark; it refuses a library with some of the 65 and
/// not all.
#[test]
fn a_library_of_the_live_forms_written_before_is_the_one_it_was_and_is_read() {
    let before = tb::bilateral_lib_names_before();
    assert_eq!(before.len(), 119);
    let (said, g) = lib_pins(&before, 93, 11);
    println!("the library of the live forms written before: {said:?}");
    assert_eq!(said, (LIB_94.to_string(), LIB_124.to_string(), LIB_GENESIS_BEFORE.to_string(), LIB_GENESIS_BEFORE_SIZE, LIB_GENESIS_BEFORE_STORAGE, REGISTRY_GENESIS_BEFORE.to_string()));
    let made = tb::bilateral_lib_scripts(&g, 0);
    assert!(tb::lib_has_left(&made) && tb::lib_has_either(&made) && !tb::lib_has_settle(&made));
    assert_eq!(made.iter().map(|s| s.s).collect::<std::collections::BTreeSet<_>>().len(), 119);
    assert!(tb::bilateral_lib_check(&g).is_ok(), "a library of 119 is read");
    // One of 122, before the two of a mark.
    let mark = |n: &&str| kpf_protocol::either_artifacts::MARK_BEHIND.contains(n);
    let b122: Vec<&str> = before.iter().copied().filter(|n| !mark(n)).collect();
    assert_eq!(b122.len(), 117);
    let (_, g122) = lib_pins(&b122, 93, 11);
    assert!(tb::bilateral_lib_check(&g122).is_ok(), "a library of 117 is read");
    // Some of the 65 and not all: refused, at the first one missing.
    for drop in ["KpfStmtState", "KpfResOpen", "KpfBidHitOffered"] {
        let some: Vec<&str> = before.iter().copied().filter(|n| *n != drop).collect();
        let (_, gs) = lib_pins(&some, 93, 11);
        let e = tb::bilateral_lib_check(&gs).expect_err("some of the 65 and not all").to_string();
        assert!(e.contains(drop) && e.contains("8 December 2026"), "{e}");
    }
    let one: Vec<&str> = tb::bilateral_lib_names().into_iter().chain(["KpfResOpen"]).collect();
    let (_, gs) = lib_pins(&one, 28, 11);
    assert!(tb::bilateral_lib_check(&gs).is_err(), "the 54 and one of the 65");
}

// (Taken at 68559d9, before the 171 family moved, and the 249 manifest, the 122 and the two ids again with the
// corrections of review IR9 (they were 80ded36f, d03f12db, ce1ec76d and 15d017f8); the move changes none of them.
// With P_PRICE the first 94, the 122 and the two ids again (they were f85c4f86, c067902c, 71293c39 and 481e2747).
// Marks on the live forms, step 1 (docs/DESIGN-MARK-LIVE.md, "As built, step 1"): KpfBiStateBehind takes kind 2 and the
// two of a mark follow the 122, so the 249 manifest, the whole library (124), the genesis's id and mass and the
// registry's id move again; its first 94 do not. Merged with P_PRICE (docs/DESIGN-MARK-LIVE.md, "As built, merged with
// P_PRICE"): the 249 manifest is the mark's (dbd7d9d7 before it), the first 94 P_PRICE's, the genesis's mass the
// mark's, and the 124, the genesis's id and the registry's of the two together (the mark alone: dd97a574, 529640bd and
// 55189e4f; P_PRICE alone: f50d5215 of 122, b9b2c3f7 and 26e367d2).
// The live t0 fix (docs/DESIGN-RESERVE-SOUND.md, "As built, the live t0 fix"): `require(tx.daa >= t0)` in KpfBiState,
// KpfBiStateBehind, KpfBiStateLegsBehind and KpfStmtState moves the 183 manifest (261e59ce), the 249 manifest (1f82e856),
// the default manifest (11a84c86), the first 94 (91f939ef), all 124 (85fd0bef), the genesis's id (dc3cfbbb) and the
// registry's (f10313d5); the genesis's size and storage mass do not move: the outputs hold a script's hash.
// Merged with the corrections of review IR10 (they change KpfOrderCancelBehind, KpfOrderMatchBehind and
// KpfOrderMatchBehindFee, and the genesis writes a second copy of each match, RACE_COPIES): the 249 manifest (it was
// 1a22aab8), all 124 (6258dd5b), the genesis (bea8e588 at 11,837 bytes and 483,601; two outputs more) and the registry
// (bc5eac33) move; the first 94 do not (IR10 alone, of 122: 7693b2fd, d6e478a6, 8d427664 at 11,837 bytes and 483,601,
// and b34af074).
// Merged with the corrections of review IR13 (an epoch table's state 33 bytes longer, so `KpfPriceWrite`,
// `KpfPriceWriteExpiry` and `KpfFeePay` read 681 bytes of it and pin its new template): the default manifest (it was
// c0a8f498), the first 94 (b034e972), all 124 (c36641d4), the genesis's id (4f125ac3) and the registry's (b18c73d8)
// move; the two manifests of the live forms and the genesis's size and storage mass do not (IR13 alone, of 122:
// 9f94af40, 78a7f204, 9923d51a at 11,663 bytes and 476,328, and 92575279).
// The exit's rebuild (docs/DESIGN-EXIT-ONE.md, "As built": sixteen scripts, none new; the genesis writes no more copies,
// `EXIT_COPIES` are written by `library copy`): the 249 manifest (it was aa9adc72), the first 94 (2f8a2210), all 124
// (774e884f), the genesis's id (b0477730) and the registry's (03a760c7) move; the genesis's size and storage mass do not
// (12,011 bytes and 490,874 grams).
// The corrections of review IR14 (docs/DESIGN-EXIT-ONE.md, "As built, the corrections of review IR14": KpfBiState,
// KpfBiStateBehind, KpfBiStateLegsBehind and the three close answers): the 249 manifest (it was 1d925fb9), the first 94
// (00d03db6), all 124 (3c44ff19), the genesis's id (4219ca3c) and the registry's (15ef5c08) move; the genesis's size and
// storage mass do not. Marks, step 2, fee legs (docs/DESIGN-MARK-LIVE.md, "As built, step 2: fee legs": KpfBiStateBehind,
// KpfBiAnswerWithdrawBehind and KpfBiApplyWithdrawBehind): the 249 manifest (it was 910d967a), all 124 (bf492e5c), the
// genesis's id (7d801bcf) and the registry's (1b613621) move; the first 94, the genesis's size and storage mass do not.
// The corrections of review IR15 (docs/DESIGN-MARK-LIVE.md, "As built, the corrections of review IR15":
// KpfBiApplyWithdrawBehind): the 249 manifest (it was 7dcc212f), all 59 (0e58c3a6), the genesis's id (234b143e) and
// the registry's (d1696894), and of the 124 written before all 124 (5a39b195), the genesis's id (f316101a) and the
// registry's (189f5931) move; the first 29 and the first 94, the genesis's size and storage mass do not.
// One book a market (docs/DESIGN-ONE-BOOK.md: KpfOrderMatchBehind and KpfResTakeLeg merged with their fee twins, which
// leave with KpfOrderPlaceBehind and KpfOrderCancelBehind), merged with marks, step 3, both sides behind
// (docs/DESIGN-MARK-LIVE.md: KpfResSettleBilateral, KpfBiStateBehind, KpfBiAnswerWithdrawBehind, KpfBiApplyWithdrawBehind):
// the 249 manifest (it was e8e6fec5; 9bcdae96 of marks alone, ef87f683 of one book alone, dc1f0c98 of the two). Merged
// with parts on the 249 form (docs/DESIGN-PORTS-LIVE.md, "As built, parts on the 249 form (P2)": KpfBiStateBehind,
// KpfBiAnswerWithdrawBehind, KpfResSettleBilateral and KpfBiApplyWithdrawBehind; 8aa0108b of parts alone): 824d3b19.
// The fee's bound raised to 500 bp a day (docs/DESIGN-ONE-BOOK.md, 14: KpfOrderMatchBehind): it was 6a654763. The
// corrections of review IR19 (KpfBiStateBehind, KpfBiAnswerWithdrawBehind, KpfBiApplyWithdrawBehind and
// KpfResWithdrawBilateral; 8cc31cdb merged with the one book, 7c58355b of IR19 alone) and of review IR20
// (docs/DESIGN-ONE-BOOK.md, "As built, the corrections of review IR20": KpfOrderMatchBehind and KpfResTakeLeg; bed9728c
// of IR20 alone), merged. The statement layout, build L (docs/DESIGN-LAYOUT-W3.md, "As built, build L":
// KpfBiStateBehind, KpfBiStateLegsBehind, KpfBiAnswerWithdrawBehind, KpfBiApplyWithdrawBehind, KpfResSettleBilateral): it
// was b6626945. Build BIRTH (docs/DESIGN-LAYOUT-W3.md, "As built, build BIRTH": KpfOrderMatchBehind, KpfResTakeLeg,
// KpfBiMergeBehind and KpfBiMergeHoldingFeeBehind), merged with build L. Build STEP (docs/DESIGN-LAYOUT-W3.md, "As built, build STEP":
// KpfBiStateBehind, KpfBiAnswerWithdrawBehind, KpfBiAnswerCloseBehind), merged with them: it was b28bab1d (95abadad
// of STEP alone, edfd79ec before it). Build LEGS (docs/DESIGN-LAYOUT-W3.md, "As built, build LEGS": KpfBiStateLegsBehind,
// and KpfBiApplyWithdrawLegsBehind new), merged with STEP: it was c69ceab8 (e46b491c of LEGS alone). Build BAND
// (docs/DESIGN-PRICE-BAND.md, "As built, build BAND": KpfBiAnswerPriceBehind, KpfBiAnswerPriceLegsBehind and
// KpfBiAnswerPriceHoldingFeeBehind judge the note's band, and hold KpfPriceCite's address), merged with LEGS: it was
// e7759c1b (0cb74d4e of BAND alone).
// Build STEP-LEGS (KpfBiStateLegsBehind, KpfBiAnswerCloseLegsBehind, KpfBiMergeBehind, KpfBiMergeHoldingFeeBehind),
// merged with BAND: it was 0050c969 (663b7f50 of STEP-LEGS alone). The comment-only commit over the 25 scripts of the
// family (docs/DESIGN-LAYOUT-W3.md, the merge of BIRTH and L, decision 2) moved their sources' digests: it was 86d10bdf.
// Build OUT, a leg out (docs/DESIGN-LEG-OUT.md: KpfBiStateLegsBehind, KpfBiAnswerWithdrawBehind and
// KpfBiApplyWithdrawLegsBehind): it was eff5efab. The corrections of review IR23 (KpfBiStateLegsBehind,
// KpfBiApplyWithdrawLegsBehind): it was 5e0b26d9. The corrections of review IR24 (KpfBiStateBehind and
// KpfBiStateLegsBehind hold the scale said and the cut): it was e95579b7. The corrections of review IR25
// (KpfBiAnswerWithdrawBehind, KpfBiAnswerCloseBehind and KpfBiAnswerCloseLegsBehind read no number of a trace not the
// position's): it was f9658491. The corrections of review IR26 (KpfBiStateBehind and KpfBiStateLegsBehind hold what is
// said to six rows; KpfBiAnswerCloseLegsBehind holds the count before its legs): it was eb9cab1e.)
const EITHER_MANIFEST: &str = "749dc887b04a50eb1bc97223e4a452f349030db452521dc89a5c15108a0c4b99";
// (The library written before 8 December 2026, of 124: `a_library_of_the_live_forms_written_before_is_the_one_it_was_and_is_read`.
// Parts on the 183 form (docs/DESIGN-PORTS-LIVE.md, "As built, parts on the 183 form (P1)": KpfBiState and
// KpfBiAnswerWithdraw) move the first 94 (they were 08bb50a4), all 124 (5a39b195), the genesis's id (f316101a) and the
// registry's (189f5931); the genesis's size and storage mass do not. Merged with the corrections of review IR15, all
// 124, the genesis's id and the registry's move again. The corrections of review IR16 (KpfBiAnswerWithdraw) move the
// first 94 (they were 345d8b6e), all 124 (fc4e643e), the genesis's id (7f9088bc) and the registry's (40d6f3d3).
// One book a market (docs/DESIGN-ONE-BOOK.md): the list written before is made of this build's lists, so it is 119
// names (the five order scripts retired leave it; the companion of a mark is not of it) and its first 93; all of it
// moves: the first 94 (a73f26a5) to the first 93, all 124 (ca5b1cd5, after marks step 3) to all 119, the genesis
// (3751e40b, 12,011 bytes and 490,874 grams) and the registry (e5ef43cf). Merged with parts on the 249 form, all 119
// (189fe861), the genesis (fae77526) and the registry (b9dfb9af) move again; the first 93, size and storage mass do not.
// The fee's bound raised to 500 bp a day (KpfOrderPlace, KpfOrderMatch, KpfOrderMatchBehind) moves the first 93
// (edc6e9cb), all 119 (9ccf6e55), the genesis (69d404f7) and the registry (e900d5b5); size and storage mass do not.
// The corrections of review IR19 (KpfBiState, KpfBiAnswerWithdraw and four of the 249 form) and of review IR20
// (KpfOrderPlace, KpfOrderCancel, KpfOrderMatch, KpfOrderMatchBehind, KpfResTakeLeg), merged, move the first 93
// (a1d71d78; b76a43b6 of IR19, 8d3d0bfb of IR20), all 119 (51c8bf9d; 4b5b0082, 576a1a32), the genesis (c181b0ba;
// d572072b, cdf2207c) and the registry (5eefe808; 24704b5e, b0b6c086); size and storage mass do not. The statement
// layout, build L (KpfStmtAnswerRow, KpfBiAnswerRowHoldingFee, KpfBiState, KpfBiAnswerWithdraw and five of the 249 form)
// moves the first 93 (b86dc19e), all 119 (735fb354), the genesis (9505198e) and the registry (686dfe46); size and storage
// mass do not. Build BIRTH (the writers of the births and the scripts of the order's seed), merged with it, moves them
// again. Build STEP (KpfBiState, KpfBiAnswerWithdraw, KpfBiAnswerClose and three of the 249 form), merged with them,
// moves the first 93 (e394dc78; d1f67d95 of STEP alone), all 119 (e3f458e8; d8a5b283), the genesis (90f00621;
// 60b1bdd0) and the registry (ee8d1c01; b3057417); size and storage mass do not. Build LEGS (KpfBiStateLegsBehind;
// the new apply of several legs is not of this list, as the companion is not), merged with STEP, moves all 119
// (58aaec0a; 1176ccd9 of LEGS alone), the genesis (e944f664; ce37c033) and the registry (7a7eef8b; 408db67b); the
// first 93, size and storage mass do not. Build BAND (docs/DESIGN-PRICE-BAND.md: KpfPriceWrite,
// KpfPriceCite, the five answers of a price and the three readers recompiled with the citation's address), merged with
// LEGS, moves the first 93 (aa78c644; 78651a13 of BAND alone), all 119 (c55ca735; 1d13fa38), the genesis (867617df;
// 28523328) and the registry (818240e9; e88000c7); size and storage mass do not.
// Build STEP-LEGS (KpfBiAnswerClose among the first 93; KpfBiStateLegsBehind, KpfBiAnswerCloseLegsBehind and the two
// merges of the 249 form), merged with BAND, moves the first 93 (78651a13; 4d5bcd8d of STEP-LEGS alone), all 119
// (c5408b98; 6b78a89a), the genesis (3fe99125; 5a810075) and the registry (d63f66ea; 9e17c1e8); size and storage mass do
// not.
// Build OUT, a leg out (docs/DESIGN-LEG-OUT.md: KpfBiState and KpfBiAnswerWithdraw among the first 93;
// KpfBiStateLegsBehind and KpfBiAnswerWithdrawBehind of the 249 form; the apply of several legs is not of this list)
// moves the first 93 (0030c944), all 119 (c4c21f20), the genesis (3f0c4a66) and the registry (3c9d3383); size and storage
// mass do not.
// The corrections of review IR23 (KpfBiState and KpfBiAnswerWithdraw among the first 93; KpfBiStateLegsBehind) move the
// first 93 (bc15b266), all 119 (506fd544), the genesis (105db318) and the registry (3b433cca); size and storage mass do
// not.
// The corrections of review IR24 (KpfBiState among the first 93; KpfBiStateBehind and KpfBiStateLegsBehind) move the
// first 93 (b590f177), all 119 (94f1f29a), the genesis (5fdbc2d3) and the registry (d0bf2bfd); size and storage mass do
// not.
// The corrections of review IR25 (KpfBiAnswerWithdraw and KpfBiAnswerClose among the first 93; three ends of the 249 form)
// move the first 93 (7c9839c1), all 119 (60f37a3f), the genesis (0e849233) and the registry (94eb508c); size and storage
// mass do not.
// The corrections of review IR26 (KpfBiState among the first 93; KpfBiStateBehind, KpfBiStateLegsBehind and
// KpfBiAnswerCloseLegsBehind) move the first 93 (ba594caf), all 119 (d6257957), the genesis (e928da3f) and the registry
// (efecc8f3); size and storage mass do not.
// The library compiled for size (docs/SIZE-V23.md, decisions 140 and 145) moves every digest here and in the manifests'
// pins; a library written before it is no longer this one, byte for byte.
// The committee's silence (docs/DESIGN-SILENCE.md, decision 156: KpfStmtVoid takes kind 6 as kinds 2 to 4) moves the
// first 93 (b753f211), all 119 (d7e34725), the genesis (ff30df4c) and the registry (fc8d6084); size and storage mass do
// not.)
const LIB_94: &str = "e67d174da594e5cf26b2993d82763c618ee68b3101918c9c991b183cf28f7cf0";
const LIB_124: &str = "bdd7e8ca5ccc4c388b7bdac14049a69efe2e993eee8bb86b7febd400723c448c";
const LIB_GENESIS_BEFORE: &str = "51c292789ee797b62bcfbffe04c779df3ce8d51c4713b1200ab392865ea1ec1b";
const LIB_GENESIS_BEFORE_SIZE: u64 = 11_402;
const LIB_GENESIS_BEFORE_STORAGE: u64 = 465_419;
const REGISTRY_GENESIS_BEFORE: &str = "121171e4b716cfad87dc76f66c1b5a9b3239285e2f5d2ac59eb85d674cf78c98";
// (The library without the 171 family, of 59, 8 December 2026: docs/DESIGN-RESERVE-SOUND.md, "As built, the live
// library without the 171 family". Its first 29 are the ten shared and the nineteen, before the 249 form's thirty.
// Parts on the 183 form move the first 29 (they were cf3c5d8e), all 59 (0e58c3a6), the genesis's id (234b143e) and the
// registry's (d1696894); the genesis's size and storage mass, at 11 KAS and at the least copy of 7 KAS, do not.
// Merged with the corrections of review IR15, all 59, the genesis's id and the registry's move again. The corrections of
// review IR16 (KpfBiAnswerWithdraw) move the first 29 (they were 6cc2d2f4), all 59 (f64dab83), the genesis's id
// (0ae77c5f) and the registry's (69bd4b49); the genesis's size and storage mass, at 11 KAS and at 7 KAS, do not.
// One book a market (docs/DESIGN-ONE-BOOK.md), merged with marks step 3: 55 names, the first 28 (the ten shared and the
// eighteen) before the 249 form's twenty-seven, the companion of a mark among them. The first 29 (3bc45c9c) to the first
// 28, all 60 (fc326812) to all 55, the genesis (0aba21b9: 72 outputs, 6,443 bytes, 258,159 grams at 11 KAS; 405,695 at
// the least copy of 7 KAS) to 65 outputs at the least copy of 6 KAS, and the registry (1d1559c8). Merged with parts on
// the 249 form, all 55 (25ce1025), the genesis (0020e131) and the registry (c5de453d) move again; the first 28, size and
// storage mass do not. The fee's bound raised to 500 bp a day moves the first 28 (1134cca5), all 55 (ce2ab17e), the
// genesis (ed9f7462) and the registry (f0a7c3fd); size and storage mass, at 11 KAS and at 6 KAS, do not. The
// corrections of review IR19 (KpfBiState, KpfBiAnswerWithdraw and four of the 249 form) and of review IR20 (the five
// order scripts), merged, move the first 28 (69e6ba0b; 32a85284 of IR19, efdc5d42 of IR20), all 55 (4ef22869; 2d6bee11,
// 3c8a6bd6), the genesis (28e299f3; 99e42d5b, 593e36de) and the registry (f8e6ee79; bdcfac99, 122e67e6); size and
// storage mass, at 11 KAS and at 6 KAS, do not. The statement layout, build L (docs/DESIGN-LAYOUT-W3.md, "As built,
// build L") moves the first 28 (1439d972), all 55 (26618ea4), the genesis (f80daec7) and the registry (ee9f56ac); size
// and storage mass, at 11 KAS and at 6 KAS, do not. Build BIRTH (the writers of the births and the scripts of the seed),
// merged with it, moves them again. Build STEP, merged with them, moves the first 28 (97b625b7; c95ec9df of STEP
// alone), all 55 (1053e37b; cbb2f80f), the genesis (9f2200d6; 5c2c4e45) and the registry (43794f7a; 98b7bca1); size and
// storage mass do not. Build LEGS (docs/DESIGN-LAYOUT-W3.md, "As built, build LEGS": KpfBiStateLegsBehind, and the
// apply of several legs, KpfBiApplyWithdrawLegsBehind, a name more), merged with STEP, moves all 56 (d21e13c4 of 55;
// 301b1ca6 of LEGS alone), the genesis (a88a6d39: 65 outputs, 5,834 bytes, 232,706 grams at 11 KAS, 426,625 at the
// least copy of 6 KAS; 47ffae05 of LEGS alone) to 66 outputs, 5,921 bytes and 236,342 grams (433,291 at 6 KAS, which
// stays the least copy: 5.87 KAS), and the registry (b2160719; f65d65d0); the first 28 do not. Build BAND
// (docs/DESIGN-PRICE-BAND.md: KpfPriceWrite, KpfPriceCite and the five answers of a price), merged with LEGS, moves the
// first 28 (d9d52880; ff109272 of BAND alone), all 56 (dc8063d7; d218325a of 55), the genesis (a83c2fd5; ebe1df7a) and
// the registry (cf965f98; 190371f9); size and storage mass, at 11 KAS and at 6 KAS, do not.
// Build STEP-LEGS (KpfBiAnswerClose among the first 28; KpfBiStateLegsBehind, KpfBiAnswerCloseLegsBehind and the two
// merges of the 249 form), merged with BAND, moves the first 28 (ff109272; f8a5bb9f of STEP-LEGS alone), all 56
// (64adc083; ee5e8bbb), the genesis (2a1b7c8e; b698f948) and the registry (0451f8f7; 54ba36e5); no name more, so size and
// storage mass, at 11 KAS and at 6 KAS, do not. Step T1 of token collateral (docs/DESIGN-TOKEN-LIVE.md, "As built,
// T1": the five, five names more after the 249 form's) moves all 61 (9f829ed6 of 56), the genesis (cd6179cd) to 71
// outputs, 6,356 bytes and 254,523 grams at 11 KAS (399,981 at the least copy), and the registry (7864cd74); the least copy is 7 KAS (6.31); the
// first 28 do not. Step T2 (docs/DESIGN-TOKEN-LIVE.md, "As built, T2": the three of the 249 form, three names more after
// the five) moves all 64 (48ccb4b0 of 61), the genesis (3621c320) to 74 outputs, 6,617 bytes and 265,431 grams at 11
// KAS (417,123 at the least copy), and the registry (2a73f732); the least copy stays 7 KAS (6.58); the first 28 do not.
// Step T3.1 (docs/DESIGN-TOKEN-LIVE.md, "As built, T3": the two of a withdrawal of a token position, two names more after
// the three) moves all 66 (02f43d46 of 64), the genesis (f87a4eba) to 76 outputs, 6,791 bytes and 272,703 grams at 11
// KAS (428,551 at the least copy), and the registry (0abf67b5); the least copy stays 7 KAS (6.76); the first 28 do not.
// Step T3.3 (the hand-over of a token position of the 249 form, a name more after the two) moves all 67 (f9900a6a of 66),
// the genesis (f7fda7f3) to 77 outputs, 6,878 bytes and 276,339 grams at 11 KAS (434,265 at the least copy), and the
// registry (2f08669a); the least
// copy stays 7 KAS (6.84); the first 28 do not. The seven of options (O1) moved all 74's hash (3f405bb2), the genesis
// (eee091d9) to 84 outputs, 7,487 bytes and 301,792 grams at 11 KAS, and the registry (d7783e29); the least copy is 8 KAS
// (7.47); the first 28 do not. The four of O2 move all 78's hash (3d87408d), the genesis (6b9e766e) to 88 outputs, 7,835
// bytes and 316,336 grams at 11 KAS, and the registry (a207d683); the least copy stays 8 KAS (7.82); the first 28 do
// not. The review line joined (its sort's out, KpfBiOut, the 29th name, and the corrections of reviews IR21 to IR26 among
// the first 28 and the five of token collateral; the joining's own: the 249 form's end of a token position reading its
// last row only on the root, and three state scripts holding `said` to six rows) moves the first 28 (84f00a62), all 79 (7a4abfe1 of
// the 78), the genesis (223fbd19) to 89 outputs, 7,922 bytes and 319,972 grams at 11 KAS, and the registry (88598ef4); the least
// copy stays 8 KAS (7.91). Reviews IR24 to IR26 ported to the option forms (docs/DESIGN-OPTIONS.md, decisions 70 to 75:
// six option scripts and the companion's address in the ends) move all 79 (01287781; 7a4abfe1 before), the genesis
// (8ddff8e9; 223fbd19 before) and the registry (add82ef9; 88598ef4 before); the first 28, the genesis's 89 outputs, its
// bytes and grams and the least copy do not. The four of O3a (the holder behind its reserve; O1's row, price and
// companion scripts taking the 249 bytes) move all 83 (395c5d9f; 01287781 of the 79), the genesis (6c589f05) to 93
// outputs, 8,270 bytes and 334,517 grams at 11 KAS (408,851 at the least copy), and the registry (3aefc75c); the least
// copy is 9 KAS (8.27); the first 28 do not. The three of O3b (the writer behind its reserve; the four of O3a changed:
// the match's `write` and the take's address, the statement and its two ends taking the cell b) move all 86 (97c9dc5b;
// 395c5d9f of the 83), the genesis (a8dfe082) to 96 outputs, 8,531 bytes and 345,425 grams at 11 KAS, and the registry
// (96d3fe19); the least copy stays 9 KAS (8.53; 422,183 grams there); the first 28 do not. The four of the committee's
// silence (docs/DESIGN-SILENCE.md, "As built"; KpfStmtVoid among the first 28 changed) move the first 28 (05a32823), all
// 90 (dce78867 of the 86), the genesis (01a01716) to 100 outputs, 8,879 bytes and 359,969 grams at 11 KAS, and the
// registry (5c2eef6c); the least copy stays 9 KAS. The hold's void taking a leg of 111 bytes (docs/DESIGN-STAKE-CAP.md,
// decision 230: KpfStmtHold of the same length) moves all 91 (aa9654fb; 1dbf1271 before), the genesis (fa5d7019; e91294c3
// before) and the registry (792d25f3; 257ee2dd before); the first 28, the genesis's bytes and grams do not.)
const LIB_29: &str = "007b6d5c7c856c0624e4a699553f95a74cf9d202ce03a528f6fa6869249c9841";
const LIB_60: &str = "aa9654fb6cbd26e9259d906ce205b8b31b7cb01178e4439e1124b79f96ed2341";
const LIB_GENESIS: &str = "fa5d7019f1947b760be94aab9fdf2b815057a3ba89adeb6b2f1ac046c51bc443";
const LIB_GENESIS_SIZE: u64 = 8_966;
const LIB_GENESIS_STORAGE: u64 = 363_606;
const REGISTRY_GENESIS: &str = "792d25f30576d24982d3ee835e9ea25d0ec80450ab451b511b78f539f9ff9a5a";
/// The genesis at the tool's least copy, 9 KAS: its size and storage mass.
const LIB_GENESIS_AT_LEAST: (u64, u64) = (8_531, 422_183);

// (Review IR8-3: `KpfBackedOpen`, `KpfBackedOpenLeg` and `KpfBackedOpenLegOption` refuse a dispute period of nothing.
// The default library's manifest was 16e2d87a until the 171 family's fifty-seven left it on 7 December 2026; their own
// manifest is the second line here. With P_PRICE, KpfStmtDisputePoint moves the default manifest: it was 40f188d6. With
// the live t0 fix, KpfStmtState: it was 11a84c86. With the corrections of review IR13, the three library scripts that read
// an epoch table: it was c0a8f498 (IR13 alone: 378fff29). With the exit's rebuild (docs/DESIGN-EXIT-ONE.md, "As built"),
// KpfStmtVoid, which voids a late statement of a key of neither side on 183 bytes too: it was 26004ef0. With the
// statement layout, build L, KpfStmtAnswerRow, which applies a cut at row k (docs/DESIGN-LAYOUT-W3.md, 3.1): it was
// a240b3ef. With the band, build BAND (docs/DESIGN-PRICE-BAND.md): KpfPriceWrite and KpfPriceCite, KpfPriceNote's
// header, and KpfStmtAnswerPrice and KpfStmtAnswerWithdrawTwoLegs recompiled with the citation's new address: it was
// 6ce4a658; the 171 family's, KpfResAnswerPrice recompiled so: it was c13cce4d. The comment-only commit over
// KpfPriceWrite and KpfStmtVoid (docs/DESIGN-LAYOUT-W3.md, the merge of BIRTH and L, decision 2) moved their sources'
// digests: it was f1a155c3. With the committee's silence (docs/DESIGN-SILENCE.md, decision 156), KpfStmtVoid taking
// kind 6 as kinds 2 to 4: it was 06bd5cdd.)
const DEFAULT_MANIFEST: &str = "a70de4738da2b6f67f7957cefd0828d6dc78a291c9691383ea358e85b874dcad";
const BACKED_MANIFEST: &str = "2f9fdd1bd9c76b357b58916a34f3e46d23d099e4154dd7a4b1fa69882b56efab";
// (The 183 manifest moved with the exit's rebuild, docs/DESIGN-EXIT-ONE.md, "As built": KpfOrderMatch,
// KpfOrderMatchHoldingFee, KpfBiState, KpfBiAnswerWithdraw, KpfBiAnswerClose, KpfBiAnswerPrice,
// KpfBiAnswerPriceHoldingFee and KpfOfferPlaceBilateral. It was ab923f5b. With the corrections of review IR14,
// KpfBiState and KpfBiAnswerClose: it was 8d182135. With parts on the 183 form, KpfBiState and KpfBiAnswerWithdraw:
// it was 19ca2d98. With the corrections of review IR16, KpfBiAnswerWithdraw: it was 89f8928b. One book a market,
// docs/DESIGN-ONE-BOOK.md: KpfOrderPlace, KpfOrderMatch and KpfOrderCancel, and KpfOrderMatchHoldingFee retired: it was
// d159e22c. The fee's bound raised to 500 bp a day, KpfOrderPlace and KpfOrderMatch: it was 5f1d52f8. The corrections
// of review IR19 (KpfBiState and KpfBiAnswerWithdraw; ce4296bb merged with the one book, 322db3ea of IR19 alone) and of
// review IR20 (KpfOrderPlace, KpfOrderCancel and KpfOrderMatch; 2c48d6f2 of IR20 alone), merged: it was e787a2b8. The
// statement layout, build L (KpfBiState, KpfBiAnswerWithdraw, KpfBiAnswerRowHoldingFee), and build BIRTH
// (docs/DESIGN-LAYOUT-W3.md, "As built, build BIRTH": KpfOrderPlace, KpfOrderCancel, KpfOrderMatch, KpfBiMerge,
// KpfBiMergeHoldingFee, KpfBiNet and KpfBiNetHoldingFee), merged: it was 37d4a1a9. Build STEP (KpfBiState,
// KpfBiAnswerWithdraw, KpfBiAnswerClose), merged with them: it was d3d4cd85 (9e97b559 of STEP alone, c3caca5c before it).
// Build BAND (KpfBiAnswerPrice and KpfBiAnswerPriceHoldingFee judge the note's band): it was a8894726.
// Build STEP-LEGS (KpfBiAnswerClose, every leg shown), merged with BAND: it was 0129d235 (036eb3ac of STEP-LEGS alone).
// The sort's out, S1 (docs/DESIGN-SORT-LIVE.md, "As built, S1": KpfBiOut new): it was b5038c4d. The corrections of
// review IR21 (KpfBiOut): it was b491f3ab. The comment-only commit over ten of its scripts
// (docs/DESIGN-LAYOUT-W3.md, the merge of BIRTH and L, decision 2) moved their sources' digests, merged with the sort: it
// was e25ed848 (00357751 of the comments alone). KpfBiOut's comments, a comment-only commit by the same rules
// (contracts/COMMENTS.md): it was 7783940a. Build OUT, a leg out (docs/DESIGN-LEG-OUT.md: KpfBiState and
// KpfBiAnswerWithdraw): it was ad1ef3af. The corrections of review IR23 (KpfBiState, KpfBiAnswerWithdraw): it was
// a7efdfbd. The corrections of review IR24 (KpfBiState holds the scale said and the cut): it was 3948b8cd. The
// corrections of review IR25 (KpfBiAnswerWithdraw and KpfBiAnswerClose read no number of a trace not the position's):
// it was ec81744e. The corrections of review IR26 (KpfBiState holds what is said to six rows): it was b4d3f623.)
const BILATERAL_MANIFEST: &str = "70f3e9e2f2652112652c4fee67d9446628a8680b75c50774b79c6290be8dd922";

// ---------------------------------------------------------------- an addition, and a close by both

/// A side in the position adds margin (`KpfBiDepositBehind`, nobody signs): the position holds the addition, its time
/// written; a side behind is refused at the script (its reserve's id at its place), as is an addition below a note's
/// least. Its size and deepest stack.
#[test]
fn a_side_in_the_position_adds_margin() {
    let w = world();
    let n = 10 * SC;
    let oa = open(&w, &w.a, 300 * KAS, 900);
    let long = place(&w, &order(&w, &w.a, Some(&oa), 1, n, P10, BEHIND_LEAST, true), 902);
    let short = place(&w, &order(&w, &w.b, None, 2, n, P10, 20 * KAS, true), 903);
    let e = enter(&w, &long, &short, Some(&oa), None, n, P10);
    let s = w.script("KpfBiDepositBehind");
    let f = coin(&w.f, 904);
    let (b, next) = eb::deposit_behind(&w.lib, &e.pos, &s, SIDE_B, 5 * KAS, w.payer(&w.f, &f)).expect("an addition");
    let sg = ok("an addition by the side in the position", &b, &w.keys);
    w.note_stack("KpfBiDepositBehind", &sg, 1);
    assert_eq!(next.x.b_margin, e.pos.s.x.b_margin + 5 * KAS);
    let after = find(&w, &sg, &next.hash(), next.clone(), 6_100);
    assert_eq!(after.value, e.pos.value + 5 * KAS as u64, "the position holds the addition");
    assert!(e.pos.s.deposited(SIDE_A, 5 * KAS, 6_000, 6_000).is_err(), "the model refuses a side behind");
    assert!(e.pos.s.deposited(SIDE_B, KAS / 10, 6_000, 6_000).is_err(), "and an addition below a note's least");
    // The script refuses side A (behind), shown with the state it would write.
    let forged = Either { x: e.pos.s.x.added(SIDE_A, 5 * KAS, 6_000, i64::MAX).unwrap(), ..e.pos.s.clone() };
    let bad = eb::deposit_behind_as(&w.lib, &e.pos, &s, SIDE_A, 5 * KAS, &forged, w.payer(&w.f, &f)).expect("built");
    refused_at("an addition to a side behind", &bad, &w.keys, 1);
    println!("KpfBiDepositBehind: {} bytes", code_of("KpfBiDepositBehind").unwrap().len());
}

/// A close by both: the two sides sign, the note an end writes is the one object under the id (the leg leaves each
/// reserve behind a side when it is applied), the rest paid as the two agreed. In each cell, at a price where the side
/// behind pays nothing: 11 where A is behind, 9 where B is, 10 where both are; a note of another reserve, or holding less
/// than its least, refused at the script; a signature of one side alone refused. Rebuild D: a close by both asks a
/// reserve nothing (before, every cell closed at 11): at 11 B's reserve owes A 10 KAS, and where B is behind the close by
/// both at 11 is refused by the model and at the script (a gain a reserve owes goes by a statement).
#[test]
fn a_close_by_both_writes_the_note() {
    let w = world();
    let n = 10 * SC;
    let dues = |end_: &EitherEnd| match end_.due {
        Some((key, d)) if key == xk(&w.a) => (d, 0),
        Some((_, d)) => (0, d),
        None => (0, 0),
    };
    for (k, (ba, bb, at)) in [(true, false, P10 * 11 / 10), (false, true, P10 * 9 / 10), (true, true, P10)].into_iter().enumerate() {
        let k = 920 + 20 * k as u32;
        let oa = ba.then(|| open(&w, &w.a, 300 * KAS, k));
        let ob = bb.then(|| open(&w, &w.b, 300 * KAS, k + 1));
        let long = place(&w, &order(&w, &w.a, oa.as_ref(), 1, n, P10, 20 * KAS, true), k + 2);
        let short = place(&w, &order(&w, &w.b, ob.as_ref(), 2, n, P10, 20 * KAS, true), k + 3);
        let e = enter(&w, &long, &short, oa.as_ref(), ob.as_ref(), n, P10);
        let held = e.pos.value as i64;
        let s = w.script("KpfBiCloseBothBehind");
        if bb {
            // At 11 B's reserve owes A 10 KAS: refused.
            let e11 = e.pos.s.both_at(P10 * 11 / 10, T0, held).expect("an end at 11 KAS");
            assert_eq!((e11.note.sid, e11.note.asked), (ob.as_ref().unwrap().r.s.sid, 10 * KAS));
            let (a11, b11) = dues(&e11);
            let f = coin(&w.f, k + 7);
            assert!(eb::close_both_behind(&w.lib, &e.pos, &s, e11.note.side, e11.note.asked, e11.note_value, a11, b11, w.payer(&w.f, &f)).is_err(), "the model refuses a close by both asking B's reserve");
            let forged = eb::close_both_behind_as(&w.lib, &e.pos, &s, e11.note.side, e11.note.asked, e11.note_value, a11, b11, w.payer(&w.f, &f)).expect("built");
            refused_at("a close by both asking B's reserve 10 KAS", &forged, &w.keys, 1);
        }
        let end_ = e.pos.s.both_at(at, T0, held).expect("an end where the side behind pays nothing");
        assert_eq!(end_.note.asked, 0, "the note asks its reserve nothing");
        let (to_a, to_b) = dues(&end_);
        let f = coin(&w.f, k + 4);
        let (b, note) = eb::close_both_behind(&w.lib, &e.pos, &s, end_.note.side, end_.note.asked, end_.note_value, to_a, to_b, w.payer(&w.f, &f)).expect("a close by both");
        assert_eq!(note, end_.note, "the note an end at that price writes");
        let sg = ok("a close by both", &b, &w.keys);
        w.note_stack("KpfBiCloseBothBehind", &sg, 1);
        let live = find(&w, &sg, &note.hash(), note, 6_200);
        let leg = w.tpl().leg(n, P10);
        let r = if note.side == SIDE_A { e.ra.as_ref().unwrap() } else { e.rb.as_ref().unwrap() };
        let (sg2, a) = apply(&w, r, &live, Some(&leg), k + 5);
        empty(&a.reserve);
        if let Some((pn, _)) = a.payee_note {
            let other = if note.side == SIDE_A { e.rb.as_ref().unwrap() } else { e.ra.as_ref().unwrap() };
            let (_, b2) = apply(&w, other, &find(&w, &sg2, &pn.hash(), pn, 6_300), Some(&leg), k + 6);
            empty(&b2.reserve);
        }
        // Refused: the note of another reserve (the other side's id at its place), one holding less than its least.
        let wrong = EitherNote { sid: [0x77; 32], ..note };
        let mut bad = b.clone();
        bad.tx.outputs[0].script_public_key = kpf_protocol::thin_build::hash_spk(&w.lib, &wrong.hash());
        refused_at("a note of another reserve", &bad, &w.keys, 1);
        let mut bad = b.clone();
        bad.tx.outputs[0].value = (e.pos.s.both_least(note.side) - 1) as u64;
        refused_at("a note below its least", &bad, &w.keys, 1);
    }
    println!("KpfBiCloseBothBehind: {} bytes", code_of("KpfBiCloseBothBehind").unwrap().len());
}

// ---------------------------------------------------------------- a part withdrawn while legs are open

/// A part withdrawn by a reserve's owner while it backs a leg, at once by `KpfResWithdrawBilateral` (review T39): it
/// keeps what every unit it backs is worth at its market's limit, no gain of its own counted, for no side facing it can
/// gain more. On a market whose limit is 20 KAS a unit, A's reserve of 300 KAS backs A long 10 at 10: it keeps 200 KAS;
/// one sompi more than the rest is refused at the script, the rest taken, its leg still in its row; then B's close at
/// 1 KAS is paid in full from what it kept.
#[test]
fn a_part_withdrawn_while_legs_are_open() {
    let mut w = world();
    w.market.p.price_max = 2 * P10;
    let n = 10 * SC;
    let oa = open(&w, &w.a, 300 * KAS, 950);
    let long = place(&w, &order(&w, &w.a, Some(&oa), 1, n, P10, 0, true), 951);
    let short = place(&w, &order(&w, &w.b, None, 2, n, P10, 20 * KAS, true), 952);
    let e = enter(&w, &long, &short, Some(&oa), None, n, P10);
    let r = e.ra.clone().expect("A's reserve");
    let keep = kept(&r.s).expect("counted");
    assert_eq!(keep, 100 * KAS, "a long leg's entry: its other side gains at most that, at a price of nothing");
    let most = r.s.held - keep;
    assert!(withdrawn(&r.s, most + 1).is_err());
    let f = coin(&w.a, 953);
    let over = eb::withdraw_behind_as(&w.lib, &r, &w.script("KpfResWithdrawBilateral"), most + 1, &Reserve { held: keep - 1, ..r.s }, w.payer(&w.a, &f)).expect("built");
    refused_at("one sompi beyond what it keeps", &over, &w.keys, 1);
    let (b, next) = eb::withdraw_behind(&w.lib, &r, &w.script("KpfResWithdrawBilateral"), most, w.payer(&w.a, &f)).expect("built");
    let sg = ok("all above what it keeps, its leg open", &b, &w.keys);
    w.note_stack("KpfResWithdrawBilateral", &sg, 1);
    assert_eq!((next.held, next.rows[0].gross), (keep, n));
    let rn = find(&w, &sg, &next.hash(), next, 6_000);
    // B closes at 1 KAS: A's reserve pays B's whole gain, 90 KAS, from what it kept.
    let (note, en, _) = end(&w, &e.pos, KIND_POSITION_CLOSE, SIDE_B, P10 / 10, 954);
    assert_eq!(en.note.asked, 90 * KAS);
    let (_, a) = apply(&w, &rn, &note, Some(&w.tpl().leg(n, P10)), 956);
    assert_eq!((a.to_key, a.claim), (90 * KAS, None), "paid in full");
    println!("KpfResWithdrawBilateral: {} bytes, stack at its deepest {:?} of 244", code_of("KpfResWithdrawBilateral").unwrap().len(), w.most.borrow().get("KpfResWithdrawBilateral"));
}

// ---------------------------------------------------------------- several legs

/// Several legs in one position of this form (docs/DESIGN-RESERVE-EITHER-SIDE.md, "Several legs"). A behind its reserve
/// and B in the position enter three positions, every order marked: A long 10 at 10 in the first market, A long 5 at 11
/// in the second (its second row), and A short 8 at 12 in the first with A's key as side B. Merged by nobody's signature
/// into one of three legs (the third read turned), A's second least back to its key; two legs of one market and one
/// direction are not merged behind a reserve (docs/DESIGN-LAYOUT-W3.md, "STEP-LEGS", SL.4), so the second is of another
/// market. The legs 0 and 2 set off by 8 units: A gains 16 KAS between the entries, which B's margin pays into the note
/// of A's reserve, and the note's two pieces leave A's row by the payer of several legs. B's close of the two legs left
/// at 10 stated with a false amount asked is answered WRONG by the end's twin, its first row's price answered RIGHT by
/// the price's twin; B's true close applied, its note applied by the payer of several legs: A's rows empty, B paid. A
/// close by both of a merged position by its twin, at 11 (at 10, where it would ask A's reserve 5 KAS, refused: rebuild
/// D).
#[test]
fn several_legs_merged_netted_and_ended() {
    let w = world();
    let u = |k: i64| k * SC;
    let (p10, p11, p12) = (P10, P10 * 11 / 10, P10 * 12 / 10);
    let oa = open(&w, &w.a, 300 * KAS, 1_200);
    // (Each order of a seed of its own, as the tool draws them: docs/DESIGN-LAYOUT-W3.md, "As built, build BIRTH".)
    let seeded = |o: EitherOrder, k: u8| EitherOrder { seed: [k; 8], direction: o.direction + 10, ..o };
    let m2 = CMarket::testnet(w.cid.as_bytes(), [0xc1; 32]);
    let t2 = BilateralTerms { market: m2.id(), price_max: m2.p.price_max, ..w.tpl() };
    let in2 = |o: EitherOrder| EitherOrder { tpl: known(t2.bytes()), ..o };
    let l1 = place(&w, &seeded(order(&w, &w.a, Some(&oa), 1, u(10), p10, 0, true), 1), 1_201);
    let s1 = place(&w, &seeded(order(&w, &w.b, None, 2, u(10), p10, 30 * KAS, true), 2), 1_202);
    let e1 = enter(&w, &l1, &s1, Some(&oa), None, u(10), p10);
    let o2 = Opened { r: e1.ra.clone().unwrap(), seed: oa.seed };
    let l2 = place(&w, &seeded(in2(order(&w, &w.a, Some(&o2), 1, u(5), p11, 0, true)), 3), 1_203);
    let s2 = place(&w, &seeded(in2(order(&w, &w.b, None, 2, u(5), p11, 20 * KAS, true)), 4), 1_204);
    let e2 = enter_in(&w, &t2, &l2, &s2, Some(&o2), None, 1, u(5), p11);
    let o3 = Opened { r: e2.ra.clone().unwrap(), seed: oa.seed };
    let l3 = place(&w, &seeded(order(&w, &w.b, None, 1, u(8), p12, 30 * KAS, true), 5), 1_205);
    let s3 = place(&w, &seeded(order(&w, &w.a, Some(&o3), 2, u(8), p12, 0, true), 6), 1_206);
    let e3 = enter(&w, &l3, &s3, None, Some(&o3), u(8), p12);
    let r = e3.rb.clone().unwrap();
    assert_eq!((r.s.rows[0].net, r.s.rows[0].gross, r.s.rows[1].net, r.s.rows[1].gross), (u(2), u(18), u(5), u(5)), "each leg in A's row of its market");
    // The merge of the first two, by nobody: one position of two legs, A's second least back.
    let f = coin(&w.f, 1_210);
    let (b, m12) = eb::merge_behind(&w.lib, &e1.pos, &e2.pos, &w.script("KpfBiMergeBehind"), By::Nobody, w.payer(&w.f, &f)).expect("a merge");
    // (The births, docs/DESIGN-LAYOUT-W3.md, "As built, build BIRTH": each side's of its order's seed and landing; the
    // merge's each side's of the position where that side's time is later, the first's on a tie; a byte off refused.)
    assert_ne!(e1.pos.s.x.birth, e2.pos.s.x.birth, "two matches, two births");
    assert_eq!(m12.x.birth, merged_births(&e1.pos.s.x, &e2.pos.s.x), "KpfBiMergeBehind: each side's birth from the later");
    let mut bad = m12.clone();
    bad.x.birth[0][5] ^= 1;
    refused_at("KpfBiMergeBehind: the birth a byte off", &set_out(&w, &b, 0, &bad.hash()), &w.keys, 1);
    let sg = ok("two positions merged", &b, &w.keys);
    w.note_stack("KpfBiMergeBehind", &sg, 1);
    assert_eq!((m12.x.legs.len(), m12.x.b_margin, m12.x.a_margin), (2, 50 * KAS, 0));
    assert_eq!(sg.tx.outputs.last().map(|o| o.value), Some(BEHIND_LEAST as u64), "A's second least back");
    let p12m = find(&w, &sg, &m12.hash(), m12.clone(), 6_100);
    assert_eq!(p12m.value, e1.pos.value + e2.pos.value - BEHIND_LEAST as u64);
    assert_ne!(m12.fixed(), m12.x.fixed_hash(), "the fixed part of several legs is not a one-leg position's");
    // The third, its keys the other way round: read turned. A later coin (the merged position's cooldown).
    let f = vec![fund_at(xk(&w.f), 1_212, 6_400)];
    let (b, m3) = eb::merge_behind(&w.lib, &p12m, &e3.pos, &w.script("KpfBiMergeBehind"), By::Nobody, w.payer(&w.f, &f)).expect("a merge, turned");
    let sg = ok("the third merged, turned", &b, &w.keys);
    w.note_stack("KpfBiMergeBehind", &sg, 1);
    assert_eq!((m3.x.legs.len(), m3.x.legs[2].dir, m3.x.b_margin), (3, kpf_protocol::state::SHORT, 80 * KAS));
    let p3 = find(&w, &sg, &m3.hash(), m3.clone(), 6_500);
    assert_eq!(m3.x.birth, merged_births(&p12m.s.x, &e3.pos.s.x), "the second read turned: its births with its sides");
    // A forged merge: a position of another reserve's id refused.
    let mut bad = m12.clone();
    bad.x.b_margin += 1;
    let f = vec![fund_at(xk(&w.f), 1_213, 6_400)];
    let (b, _) = eb::merge_behind(&w.lib, &p12m, &e3.pos, &w.script("KpfBiMergeBehind"), By::Nobody, w.payer(&w.f, &f)).unwrap();
    refused_at("a merge writing another position", &set_object(&w, &b, 0, &bad.hash()), &w.keys, 1);
    // The net of legs 0 and 2: 8 units at 10 against 8 at 12, A gains 16 KAS, from B's margin.
    let f = vec![fund_at(xk(&w.f), 1_214, 6_800)];
    let (b, after, note, least) = eb::net_behind(&w.lib, &p3, &w.script("KpfBiNetBehind"), 0, 2, By::Nobody, w.payer(&w.f, &f)).expect("a net");
    let sg = ok("two legs set off", &b, &w.keys);
    w.note_stack("KpfBiNetBehind", &sg, 1);
    assert_eq!((note.asked, least, after.x.b_margin, after.x.legs.len()), (0, NOTE_MIN + 16 * KAS, 64 * KAS, 2));
    assert_eq!(after.x.birth, p3.s.x.birth, "KpfBiNetBehind carries the birth");
    assert!(m3.netted(p3.value as i64, 0, 1, 6_500, 6_800, By::Nobody).is_err(), "two legs of two markets are not set off");
    let pn = find(&w, &sg, &after.hash(), after.clone(), 6_900);
    let nn = find(&w, &sg, &note.hash(), note, 6_900);
    let pieces = p3.s.net_pieces(0, 2).unwrap();
    let (sg, a) = apply_legs(&w, &r, &nn, &pieces, 1_216);
    let ra = find(&w, &sg, &a.reserve.hash(), a.reserve, 6_000);
    assert_eq!((ra.s.rows[0].net, ra.s.rows[0].gross, ra.s.rows[1].gross, ra.s.held), (u(2), u(2), u(5), 316 * KAS), "the pieces left A's row, B's 16 KAS came in");
    // B's close at 10 asking 30 KAS where the rule asks 5: stated by the twin, its end answered WRONG by the twin.
    let (right, tk, e) = ends_seen(&pn.s, KIND_POSITION_CLOSE, SIDE_B, &[p10, p10], T0, pn.value as i64).expect("a close");
    assert_eq!(e.note.asked, 5 * KAS);
    let lie = EitherNote { asked: 30 * KAS, ..e.note };
    let mut entries = vec![Out { key: false, to: lie.hash(), value: e.note_value }];
    entries.extend(right.outs.list().into_iter().skip(1));
    // (The lie asks A's reserve, not the stater's: its bond takes the ask, docs/DESIGN-IR-CORRECTIONS.md E2.)
    let st = Statement { outs: Outs::of(&entries).unwrap(), bond: pn.s.bond_of_end(KIND_POSITION_CLOSE, SIDE_B, lie.side, lie.asked, &xk(&w.b)), ..right };
    let f = coin(&w.b, 1_218);
    let sg = ok("a false close stated", &eb::state_behind(&w.lib, &pn, &w.script("KpfBiStateLegsBehind"), &st, &tk.said(), lie.side, lie.asked, w.payer(&w.b, &f)).unwrap(), &w.keys);
    w.note_stack("KpfBiStateLegsBehind", &sg, 1);
    let live = nth(&sg, 0, st, LANDED);
    let bound = pn.s.bound(KIND_POSITION_CLOSE, SIDE_B, T0);
    let f = coin(&w.w, 1_219);
    let (bp, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.w), 0, w.payer(&w.w, &f)).unwrap();
    let q = nth(&ok("its end disputed", &bp, &w.keys), 0, q, DISPUTED);
    let f = coin(&w.c, 1_220);
    let (ba, verdict) = eb::answer_close_behind(&w.lib, &q, &bound, &tk, &w.script("KpfBiAnswerCloseLegsBehind"), xk(&w.c), w.payer(&w.c, &f), None).unwrap();
    assert!(!verdict, "the end is answered WRONG");
    let sa = ok("the end of several legs answered", &ba, &w.keys);
    w.note_stack("KpfBiAnswerCloseLegsBehind", &sa, 1);
    let (bw, _) = eb::answer_close_behind(&w.lib, &q, &bound, &tk, &w.script("KpfBiAnswerCloseLegsBehind"), xk(&w.c), w.payer(&w.c, &f), Some(true)).unwrap();
    refused_at("the lie answered RIGHT", &bw, &w.keys, 1);
    // Its first row's price (point 2, the first market's) answered RIGHT by the price's twin.
    let f = coin(&w.w, 1_221);
    let (bp, q4) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.w), 2, w.payer(&w.w, &f)).unwrap();
    let q4 = nth(&ok("a price disputed", &bp, &w.keys), 0, q4, DISPUTED);
    let cited = w.cited(p10);
    let f = coin(&w.c, 1_222);
    let (bpa, r4) = eb::answer_price_behind(&w.lib, &q4, &bound, &tk, &w.script("KpfBiAnswerPriceLegsBehind"), (&w.script("KpfPriceCite"), &cited), xk(&w.c), w.payer(&w.c, &f), None).unwrap();
    assert!(r4, "the price is the committee's");
    let sp = ok("a price of row 1 answered", &bpa, &w.keys);
    w.note_stack("KpfBiAnswerPriceLegsBehind", &sp, 1);
    // B's true close, applied; its note applied by the payer of several legs: B paid 5 KAS, A's rows empty.
    let (note, e, _) = end(&w, &pn, KIND_POSITION_CLOSE, SIDE_B, p10, 1_224);
    assert_eq!((note.s.asked, e.due.map(|d| d.1)), (5 * KAS, Some(64 * KAS)));
    let (_, a) = apply_legs(&w, &ra, &note, &pn.s.x.legs, 1_226);
    assert_eq!(a.to_key, 5 * KAS);
    empty(&a.reserve);
    // A close by both of the merged two-leg position, by its twin: at 10, where A's reserve owes B 5 KAS (B's close
    // above), refused (rebuild D: a gain a reserve owes goes by a statement); at 11, where B's margin pays A 2 KAS, made.
    let f = vec![fund_at(xk(&w.a), 1_228, 6_900)];
    let end10 = pn.s.both_at(p10, 0, pn.value as i64).unwrap();
    assert_eq!(end10.note.asked, 5 * KAS);
    let lb = |e: &EitherEnd| pn.value as i64 - e.note_value;
    assert!(eb::close_both_behind(&w.lib, &pn, &w.script("KpfBiCloseBothLegsBehind"), end10.note.side, end10.note.asked, end10.note_value, 0, lb(&end10), w.payer(&w.a, &f)).is_err(), "the model refuses it at 10");
    let forged = eb::close_both_behind_as(&w.lib, &pn, &w.script("KpfBiCloseBothLegsBehind"), end10.note.side, end10.note.asked, end10.note_value, 0, lb(&end10), w.payer(&w.a, &f)).unwrap();
    refused_at("a close by both of several legs asking A's reserve 5 KAS", &forged, &w.keys, 1);
    let end2 = pn.s.both_at(p11, 0, pn.value as i64).unwrap();
    assert_eq!((end2.note.asked, end2.note_value), (0, BEHIND_LEAST + 2 * KAS), "B's loss of 2 KAS into the note");
    let to_b = pn.value as i64 - end2.note_value;
    let (b, _) = eb::close_both_behind(&w.lib, &pn, &w.script("KpfBiCloseBothLegsBehind"), end2.note.side, end2.note.asked, end2.note_value, 0, to_b, w.payer(&w.a, &f)).unwrap();
    let sc = ok("a close by both of several legs", &b, &w.keys);
    w.note_stack("KpfBiCloseBothLegsBehind", &sc, 1);
    for name in ["KpfBiStateLegsBehind", "KpfBiAnswerCloseLegsBehind", "KpfBiAnswerPriceLegsBehind", "KpfBiCloseBothLegsBehind", "KpfBiMergeBehind", "KpfBiNetBehind", "KpfResApplyLeftManyBilateral"] {
        println!("{name}: {} bytes; stack at its deepest here {:?} of 244", code_of(name).unwrap().len(), w.most.borrow().get(name));
    }
}

// ---------------------------------------------------------------- the holding fee (docs/DESIGN-RESERVE-EITHER-SIDE.md, "The holding fee")

/// The two copies of the fee's take.
fn fee_takes(w: &W) -> (LibScript, LibScript) {
    let v: Vec<&LibScript> = w.scripts.iter().filter(|s| s.s == "KpfResTakeLeg").collect();
    assert_eq!(v.len(), 2, "the library holds two copies of KpfResTakeLeg");
    (v[0].clone(), v[1].clone())
}

/// An order whose side pays the leg's fee `k` (one book a market: the long `k`, the short `-k`, so that whoever rests
/// `k` is written), landed at `daa` (its clock's part).
#[allow(clippy::too_many_arguments)]
fn place_fee(w: &W, owner: &Keypair, r: Option<&Opened>, way: i64, units: i64, limit: i64, margin: i64, k: i64, n: u32, daa: u64) -> OLive<EitherOrder> {
    let o = EitherOrder { fee: fee_k_of(way == 1, k), ..order(w, owner, r, way, units, limit, margin, true) };
    OLive { daa, ..place(w, &o, n) }
}

fn match_fee_built(w: &W, k: i64, long: &OLive<EitherOrder>, short: &OLive<EitherOrder>, a: Option<&Opened>, b: Option<&Opened>, n: i64, x: i64) -> kpf_protocol::error::Result<(OBuilt, eb::MatchedBehind)> {
    let (t1, t2) = fee_takes(w);
    let ba = a.map(|o| Behind { reserve: &o.r, seed: o.seed, row: 0, take: &t1 });
    let bb = b.map(|o| Behind { reserve: &o.r, seed: o.seed, row: 0, take: if a.is_some() { &t2 } else { &t1 } });
    let f = coin(&w.f, 40);
    let _ = k;
    eb::match_behind(&w.lib, &w.tpl(), long, short, ba.as_ref(), bb.as_ref(), &w.script("KpfOrderMatchBehind"), n, x, w.payer(&w.f, &f))
}

fn enter_fee(w: &W, k: i64, long: &OLive<EitherOrder>, short: &OLive<EitherOrder>, a: Option<&Opened>, b: Option<&Opened>, n: i64, x: i64) -> Entered {
    let (bt, mb) = match_fee_built(w, k, long, short, a, b, n, x).expect("a fee match");
    let sg = ok("a fee match", &bt, &w.keys);
    w.note_stack("KpfOrderMatchBehind", &sg, 2);
    for i in [4usize, 6].into_iter().filter(|i| *i < sg.tx.inputs.len() && sg.input_labels[*i] == "KpfResTakeLeg") {
        w.note_stack("KpfResTakeLeg", &sg, i);
    }
    let pos = find(w, &sg, &mb.m.position.hash(), mb.m.position.clone(), 6_000);
    let ra = mb.a.map(|r| find(w, &sg, &r.hash(), r, 6_000));
    let rb = mb.b.map(|r| find(w, &sg, &r.hash(), r, 6_000));
    Entered { pos, ra, rb, sg }
}

fn apply_fee(w: &W, r: &OLive<Reserve>, note: &OLive<EitherNote>, legs: &[kpf_protocol::cross::XLeg], fees: &[Option<HoldingFee>], n: u32) -> (OSigned, Applied) {
    let f = coin(&w.f, n);
    let name = eb::payer_of_fees(legs.len(), fees);
    let (b, a) = eb::apply_behind_fees(&w.lib, r, note, legs, fees, &w.script(name), w.payer(&w.f, &f)).expect("a note applied");
    let sg = ok("a note of fee legs applied", &b, &w.keys);
    w.note_stack(name, &sg, 1);
    (sg, a)
}

/// Each cell entered with a fee (either payer) and ended by each side: the fee counted to the end's time in its rows
/// and paid in its note, the bound of the fee a reserve pays in its basis from the take to the leaving, every reserve
/// back to empty.
#[test]
fn fee_cells_entered_and_ended() {
    let w = world();
    let n = 10 * SC;
    let mut m = 4_000u32;
    for k in [5_000i64, -5_000] {
        for (ba, bb) in [(true, false), (false, true), (true, true)] {
            for (side, p) in [(SIDE_A, P10 * 104 / 100), (SIDE_B, P10 * 97 / 100)] {
                m += 20;
                let oa = ba.then(|| open(&w, &w.a, 300 * KAS, m));
                let ob = bb.then(|| open(&w, &w.b, 300 * KAS, m + 1));
                // (The orders landed six ticks before the end's time.)
                let long = place_fee(&w, &w.a, oa.as_ref(), 1, n, P10, 20 * KAS, k, m + 2, 500);
                let short = place_fee(&w, &w.b, ob.as_ref(), 2, n, P10, 20 * KAS, k, m + 3, 495);
                let e = enter_fee(&w, k, &long, &short, oa.as_ref(), ob.as_ref(), n, P10);
                let f = e.pos.s.x.fee_of(0).expect("a fee leg");
                assert_eq!(f.from, 500, "its clock is the later landing");
                let leg = w.tpl().leg(n, P10);
                for (s, r, o) in [(SIDE_A, e.ra.as_ref(), oa.as_ref()), (SIDE_B, e.rb.as_ref(), ob.as_ref())] {
                    let (Some(r), Some(o)) = (r, o) else { continue };
                    let pays = (s == SIDE_A) == (k > 0);
                    let bound = if pays { f.day(&leg) * FEE_HELD_DAYS } else { 0 };
                    let entered = if s == SIDE_A { worth(n, P10, SC) } else { -worth(n, P10, SC) };
                    assert_eq!(r.s.basis, o.r.s.basis + entered + bound, "the basis holds the entry and the bound of the fee the reserve pays");
                }
                let (note, en, _) = end(&w, &e.pos, KIND_POSITION_CLOSE, side, p, m + 4);
                // (The end's gain counts the fee to its time: six ticks of the day's fee.)
                let owed = f.paid_to(&leg, T0).0;
                assert!(owed > 0);
                let r = if en.note.side == SIDE_A { e.ra.as_ref().unwrap() } else { e.rb.as_ref().unwrap() };
                let (_, a) = apply_fee(&w, r, &note, &[leg], &e.pos.s.x.fees, m + 6);
                empty(&a.reserve);
                if let Some((pn, pv)) = a.payee_note {
                    let other = if en.note.side == SIDE_A { e.rb.as_ref().unwrap() } else { e.ra.as_ref().unwrap() };
                    let sg = ok("the note again", &eb::apply_behind_fees(&w.lib, r, &note, &[leg], &e.pos.s.x.fees, &w.script("KpfResApplyLeftFeeBilateral"), w.payer(&w.f, &coin(&w.f, m + 6))).unwrap().0, &w.keys);
                    let live = find(&w, &sg, &pn.hash(), pn, 6_700);
                    let _ = en.fee;
                    assert_eq!(live.value, pv as u64);
                    let (_, b2) = apply_fee(&w, other, &live, &[leg], &e.pos.s.x.fees, m + 7);
                    empty(&b2.reserve);
                }
            }
        }
    }
}

/// The fee a reserve pays is asked by its gate (its bound beside the row's requirement), and the one it is paid is not;
/// its owner's withdrawal keeps the bound, the most each leg's other side can gain, to the sompi.
#[test]
fn fee_gate_and_withdrawal() {
    let w = world();
    let n = 10 * SC;
    let leg = w.tpl().leg(n, P10);
    let need = rate_up(worth(n, P10, SC), 500 + 50) + rate_up(worth(n, P10, SC), kpf_protocol::reserve::gross_rate_up(&terms()));
    let day = HoldingFee { fee: unit_fee(P10, 5_000).unwrap(), from: 0 }.day(&leg);
    // A pays (long, a fee above nothing): its reserve holds the requirement and the bound less a sompi, then exactly.
    for (held, takes) in [(need + day * FEE_HELD_DAYS - 1, false), (need + day * FEE_HELD_DAYS, true)] {
        let oa = open(&w, &w.a, held, 4_600 + takes as u32 * 10);
        let long = place_fee(&w, &w.a, Some(&oa), 1, n, P10, 0, 5_000, 4_602 + takes as u32 * 10, 6_000);
        let short = place_fee(&w, &w.b, None, 2, n, P10, 20 * KAS, 5_000, 4_603 + takes as u32 * 10, 6_000);
        if takes {
            let e = enter_fee(&w, 5_000, &long, &short, Some(&oa), None, n, P10);
            // The withdrawal keeps the leg's entry (a long's other side gains at most that) and the fee's bound: more
            // than this reserve holds, so nothing is withdrawn.
            let keep = kept(&e.ra.as_ref().unwrap().s).unwrap();
            assert_eq!(keep, worth(n, P10, SC) + day * FEE_HELD_DAYS);
            assert!(withdrawn(&e.ra.as_ref().unwrap().s, 1).is_err());
            // A reserve of 300 KAS: what is above what it keeps is withdrawn, a sompi more refused at the script.
            let oc = open(&w, &w.a, 300 * KAS, 4_640);
            let l2 = place_fee(&w, &w.a, Some(&oc), 1, n, P10, 0, 5_000, 4_642, 6_000);
            let s2 = place_fee(&w, &w.b, None, 2, n, P10, 20 * KAS, 5_000, 4_643, 6_000);
            let r = enter_fee(&w, 5_000, &l2, &s2, Some(&oc), None, n, P10).ra.unwrap();
            let keep = kept(&r.s).unwrap();
            let f = coin(&w.a, 4_650);
            let all = r.s.held - keep;
            assert!(eb::withdraw_behind(&w.lib, &r, &w.script("KpfResWithdrawBilateral"), all + 1, w.payer(&w.a, &f)).is_err(), "the model refuses a sompi more");
            let next = Reserve { held: r.s.held - all - 1, ..r.s };
            refused_at("a sompi beyond what the reserve keeps", &eb::withdraw_behind_as(&w.lib, &r, &w.script("KpfResWithdrawBilateral"), all + 1, &next, w.payer(&w.a, &f)).unwrap(), &w.keys, 1);
            if all > 0 {
                let (b, _) = eb::withdraw_behind(&w.lib, &r, &w.script("KpfResWithdrawBilateral"), all, w.payer(&w.a, &f)).unwrap();
                let sg = ok("the withdrawal of what is above what it keeps", &b, &w.keys);
                w.note_stack("KpfResWithdrawBilateral", &sg, 1);
            }
        } else {
            assert!(match_fee_built(&w, 5_000, &long, &short, Some(&oa), None, n, P10).is_err(), "the model refuses the gate");
            // Written as the model would with the gate passed: the engine refuses it at the take.
            let (t1, _) = fee_takes(&w);
            let ba = Behind { reserve: &oa.r, seed: oa.seed, row: 0, take: &t1 };
            let m = either_match_at(&w.tpl(), &long.s, long.value as i64, &short.s, short.value as i64, n, P10, [long.daa as i64, short.daa as i64]).unwrap().born([long.s.seed, short.s.seed], [long.daa as i64, short.daa as i64]);
            let mut ra = oa.r.s;
            ra.rows[0] = kpf_protocol::reserve::ReserveRow::of(kpf_protocol::reserve::RowHead::of(&leg), n, n);
            ra.basis = worth(n, P10, SC) + day * FEE_HELD_DAYS;
            let f = coin(&w.f, 41);
            let b = eb::match_built(&w.lib, &w.tpl().bytes(), &long, &short, Some(&ba), None, &w.script("KpfOrderMatchBehind"), n, P10, &m, Some(&ra), None, Some((m.position.x.fee_of(0).unwrap().fee, 6_000)), w.payer(&w.f, &f)).unwrap();
            refused_at("the gate of a fee the reserve pays", &b, &w.keys, 4);
        }
    }
    // B is paid (short, a fee above nothing): its reserve's gate asks the requirement alone.
    let ob = open(&w, &w.b, need, 4_700);
    let long = place_fee(&w, &w.a, None, 1, n, P10, 20 * KAS, 5_000, 4_702, 6_000);
    let short = place_fee(&w, &w.b, Some(&ob), 2, n, P10, 0, 5_000, 4_703, 6_000);
    let e = enter_fee(&w, 5_000, &long, &short, None, Some(&ob), n, P10);
    let rb = e.rb.unwrap();
    assert_eq!(rb.s.basis, -worth(n, P10, SC), "a fee the reserve is paid is not counted");
    assert_eq!(kept(&rb.s).unwrap(), worth(n, w.tpl().price_max, SC) - worth(n, P10, SC), "a short keeps its units at the limit less its entry");
}

/// The forms apart, on one book (docs/DESIGN-ONE-BOOK.md): one match writes a fee leg where the resting order asks a fee
/// and none where it asks none; the no-fee payer cannot show a fee leg; the no-fee merge refuses a position under the
/// flag.
#[test]
fn fee_forms_apart() {
    let w = world();
    let n = 10 * SC;
    let oa = open(&w, &w.a, 300 * KAS, 4_800);
    let long = place_fee(&w, &w.a, Some(&oa), 1, n, P10, 0, 5_000, 4_802, 6_000);
    let short = place_fee(&w, &w.b, None, 2, n, P10, 20 * KAS, 5_000, 4_803, 6_000);
    assert!(either_match(&w.tpl(), &long.s, long.value as i64, &short.s, short.value as i64, n, P10).is_ok_and(|m| m.position.x.has_fee() && m.position.flagged()), "orders with a fee: the match writes the resting order's fee");
    let plain_long = place(&w, &order(&w, &w.a, Some(&oa), 1, n, P10, 0, true), 4_804);
    let plain_short = place(&w, &order(&w, &w.b, None, 2, n, P10, 20 * KAS, true), 4_805);
    assert!(match_fee_built(&w, 5_000, &plain_long, &plain_short, Some(&oa), None, n, P10).is_ok_and(|(_, m)| !m.m.position.x.has_fee() && !m.m.position.flagged()), "orders of no fee: the match writes no fee");
    let e = enter_fee(&w, 5_000, &long, &short, Some(&oa), None, n, P10);
    assert!(e.pos.s.flagged() && e.pos.s.check().is_ok());
    // The end's note of a fee leg: the no-fee payer cannot open its root.
    let (note, _, _) = end(&w, &e.pos, KIND_POSITION_CLOSE, SIDE_B, P10 * 97 / 100, 4_810);
    let leg = w.tpl().leg(n, P10);
    assert!(kpf_protocol::either::apply(&e.ra.as_ref().unwrap().s, &note.s, &[leg], note.value as i64).is_err(), "the model refuses a fee leg shown as 111 bytes");
    // Two fee positions: the no-fee merge refuses them by the count's flag, the fee's twin merges them, both signing.
    // (The second of the other direction, its keys turned: two legs of one market and one direction are not merged behind
    // a reserve, docs/DESIGN-LAYOUT-W3.md "STEP-LEGS", SL.4.)
    let opened2 = Opened { r: e.ra.clone().unwrap(), seed: oa.seed };
    let long2 = place_fee(&w, &w.b, None, 1, n, P10, 20 * KAS, 5_000, 4_812, 6_000);
    let short2 = place_fee(&w, &w.a, Some(&opened2), 2, n, P10, 0, 5_000, 4_813, 6_000);
    let e2 = enter_fee(&w, 5_000, &long2, &short2, None, Some(&opened2), n, P10);
    let p1 = OLive { daa: 6_000, ..e.pos.clone() };
    let f = coin(&w.f, 4_820);
    assert!(eb::merge_behind(&w.lib, &p1, &e2.pos, &w.script("KpfBiMergeBehind"), By::Both, w.payer(&w.f, &f)).is_err(), "the no-fee merge's model refuses the flag");
    let (b, one) = eb::merge_behind_fee(&w.lib, &p1, &e2.pos, &w.script("KpfBiMergeHoldingFeeBehind"), w.payer(&w.f, &f)).expect("the fee merge");
    assert_eq!(one.x.birth, merged_births(&p1.s.x, &e2.pos.s.x), "KpfBiMergeHoldingFeeBehind: each side's birth from the later");
    let mut bad = one.clone();
    bad.x.birth[1][7] ^= 1;
    refused_at("KpfBiMergeHoldingFeeBehind: the birth a byte off", &set_out(&w, &b, 0, &bad.hash()), &w.keys, 1);
    let sg = ok("two fee positions merged by both keys", &b, &w.keys);
    w.note_stack("KpfBiMergeHoldingFeeBehind", &sg, 1);
    assert_eq!(one.x.legs.len(), 2);
    assert!(one.flagged() && one.x.fees.iter().all(|f| f.is_some()));
}

/// A merged fee position netted: the fees of the units that cancel paid at the net (the same signed fee: nothing on
/// balance, no time read), the pieces' note applied by the fee's payer with their bounds, the rest of the position
/// ended and every reserve empty; a row of a fee leg and its price answered by the twins.
#[test]
fn fee_net_rows_and_prices() {
    let w = world();
    let n = 10 * SC;
    let oa = open(&w, &w.a, 400 * KAS, 4_900);
    let k = 5_000;
    let long = place_fee(&w, &w.a, Some(&oa), 1, n, P10, 0, k, 4_902, 500);
    let short = place_fee(&w, &w.b, None, 2, n, P10, 30 * KAS, k, 4_903, 500);
    let e1 = enter_fee(&w, k, &long, &short, Some(&oa), None, n, P10);
    let ra1 = e1.ra.clone().unwrap();
    // The second: A short (B long), A behind the same reserve.
    let opened = Opened { r: ra1.clone(), seed: oa.seed };
    let l2 = place_fee(&w, &w.b, None, 1, n / 2, P10, 30 * KAS, k, 4_905, 3_000);
    let s2 = place_fee(&w, &w.a, Some(&opened), 2, n / 2, P10, 0, k, 4_906, 3_000);
    let e2 = enter_fee(&w, k, &l2, &s2, None, Some(&opened), n / 2, P10);
    let r_after = e2.rb.clone().unwrap();
    let f = coin(&w.f, 4_910);
    let p1 = OLive { daa: 6_000, ..e1.pos.clone() };
    let (b, one) = eb::merge_behind_fee(&w.lib, &p1, &e2.pos, &w.script("KpfBiMergeHoldingFeeBehind"), w.payer(&w.f, &f)).expect("the fee merge, turned");
    let sm = ok("merged, the second turned", &b, &w.keys);
    let pos = find(&w, &sm, &one.hash(), one.clone(), 6_100);
    // Opposite legs of the same signed fee (the long pays): nothing on balance, so no time is read; the earlier clock's
    // units pay their fee to the later clock at the net.
    let f = vec![KeyUtxo { daa: 6_300, ..fund_at(xk(&w.f), 4_911, 6_300) }];
    let (b, after, note, least) = eb::net_behind_fee(&w.lib, &pos, &w.script("KpfBiNetHoldingFeeBehind"), 0, 1, 0, By::Nobody, w.payer(&w.f, &f)).expect("the fee net");
    let sn = ok("a fee net", &b, &w.keys);
    w.note_stack("KpfBiNetHoldingFeeBehind", &sn, 1);
    assert_eq!(after.x.legs.len(), 1);
    assert_eq!(after.x.birth, pos.s.x.birth, "KpfBiNetHoldingFeeBehind carries the birth");
    let nl = find(&w, &sn, &note.hash(), note, 6_300);
    assert_eq!(nl.value, least as u64);
    let pieces = pos.s.net_pieces(0, 1).unwrap();
    let (sp, a) = apply_fee(&w, &r_after, &nl, &pieces, &pos.s.net_piece_fees(0, 1), 4_912);
    let r_live = find(&w, &sp, &a.reserve.hash(), a.reserve, 6_400);
    // (The leg left: the long's other half, its bound still in the basis.)
    let left = after.x.legs[0];
    let fl = after.x.fee_of(0).unwrap();
    assert_eq!(a.reserve.rows[0].gross, left.size);
    assert!(a.reserve.basis >= worth(left.size, left.entry, SC) + fl.day(&left) * FEE_HELD_DAYS, "the basis holds the leg left and its bound");
    // A lie on the leg left: a close of B stated at the true price with A's gain raised; its row answered wrong by the
    // fee's row twin, a right row's answer refused; the price answered right by the fee's price twin.
    let pos2 = find(&w, &sn, &after.hash(), after.clone(), 6_300);
    let (st, tk, en) = ends_seen(&pos2.s, KIND_POSITION_CLOSE, SIDE_B, &[P10], T0, pos2.value as i64).unwrap();
    let mut rows = tk.rows.clone();
    rows[0].gain += 3 * KAS;
    let tk2 = PosWithdraw { rows, ..tk.clone() };
    let bound = pos2.s.bound(KIND_POSITION_CLOSE, SIDE_B, T0);
    let st2 = Statement { arg: tk2.arg(), ..st };
    let fb = coin(&w.b, 4_920);
    let bs = eb::state_behind(&w.lib, &pos2, &w.script("KpfBiStateBehind"), &st2, &tk2.said(), en.note.side, en.note.asked, w.payer(&w.b, &fb)).unwrap();
    let ss = ok("a close with a row lied", &bs, &w.keys);
    let live = nth(&ss, 0, st2, LANDED);
    let fw = coin(&w.w, 4_921);
    let (bp, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.w), 1, w.payer(&w.w, &fw)).unwrap();
    let sq = ok("its row disputed", &bp, &w.keys);
    let q = nth(&sq, 0, q, DISPUTED);
    let fc = coin(&w.c, 4_922);
    let (ba, right) = eb::answer_row_fee_behind(&w.lib, &q, &bound, &tk2, 1, &w.script("KpfBiAnswerRowHoldingFee"), xk(&w.c), w.payer(&w.c, &fc), None).unwrap();
    assert!(!right);
    ok("the row of a fee leg answered wrong", &ba, &w.keys);
    let (bf, _) = eb::answer_row_fee_behind(&w.lib, &q, &bound, &tk2, 1, &w.script("KpfBiAnswerRowHoldingFee"), xk(&w.c), w.payer(&w.c, &fc), Some(true)).unwrap();
    refused_at("the lied row answered right", &bf, &w.keys, 1);
    // The true close: its price disputed and answered right by the citation, through the fee's price twin.
    let (note2, _, _) = end(&w, &pos2, KIND_POSITION_CLOSE, SIDE_B, P10, 4_930);
    let live_st = {
        let fb = coin(&w.b, 4_932);
        let (b, st, tk, _) = end_built1(&w.lib, &pos2, &w.script("KpfBiStateBehind"), KIND_POSITION_CLOSE, SIDE_B, P10, T0, w.payer(&w.b, &fb)).unwrap();
        let s = ok("the close again", &b, &w.keys);
        (nth(&s, 0, st, LANDED), tk)
    };
    let fw = coin(&w.w, 4_933);
    let (bp, q) = tb::bilateral_point(&w.lib, &live_st.0, &w.script("KpfStmtDisputePoint"), xk(&w.w), 2, w.payer(&w.w, &fw)).unwrap();
    let sq = ok("its price disputed", &bp, &w.keys);
    let q = nth(&sq, 0, q, DISPUTED);
    let cited = w.cited(P10);
    let fc = coin(&w.c, 4_934);
    let name = eb::price_twin_of(&bound, 0);
    assert_eq!(name, "KpfBiAnswerPriceHoldingFeeBehind");
    let (bc, right) = eb::answer_price_behind(&w.lib, &q, &bound, &live_st.1, &w.script(name), (&w.script("KpfPriceCite"), &cited), xk(&w.c), w.payer(&w.c, &fc), None).unwrap();
    assert!(right);
    let sc = ok("the price of a fee leg answered right", &bc, &w.keys);
    w.note_stack("KpfBiAnswerPriceHoldingFeeBehind", &sc, 1);
    // The true close's note applied: A's reserve empty.
    let (_, a2) = apply_fee(&w, &r_live, &note2, &after.x.legs, &after.x.fees, 4_940);
    empty(&a2.reserve);
}

// ---------------------------------------------------------------- a hand-over and an offered side

/// A coin of `who` that landed at DAA 6,200: after every side's time a hand-over writes here.
fn late_coin(who: &Keypair, n: u32) -> Vec<KeyUtxo> {
    vec![fund_at(xk(who), n, 6_200)]
}

/// A hand-over of `side` of `pos` to `to`, a newcomer in the position with `margin`; `paid` into a leaver behind's
/// reserve. Run, its stacks noted.
#[allow(clippy::too_many_arguments)]
fn hand(w: &W, pos: &OLive<Either>, side: i64, to: &Keypair, leaver: Option<&OLive<Reserve>>, margin: i64, paid: i64, n: u32) -> (OSigned, Handed) {
    let f = late_coin(to, n);
    let (b, h) = eb::hand_over_behind(&w.lib, pos, &w.script("KpfBiHandOverBehind"), side, xk(to), leaver, margin, paid, 0, w.payer(to, &f)).expect("a hand-over");
    let sg = ok("a hand-over", &b, &w.keys);
    w.note_stack("KpfBiHandOverBehind", &sg, 1);
    (sg, h)
}

/// The note that offers `o`, placed by its leaver.
fn offer(w: &W, o: &BilateralOffer, n: u32) -> OLive<BilateralOffer> {
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let who = w.who_of(&o.key);
    let f = coin(who, n);
    let b = tb::bilateral_offer_place(&w.lib, &anchor, &w.script("KpfOfferPlaceBilateral"), o, o.least() as u64, w.payer(who, &f)).expect("a note placed");
    let sg = ok("an offer placed", &b, &w.keys);
    find(w, &sg, &o.hash(), *o, 6_000)
}

/// The side `note` offers taken by `to`, a newcomer in the position adding `delta`. Run, its stacks noted.
fn taken(w: &W, pos: &OLive<Either>, note: &OLive<BilateralOffer>, to: &Keypair, leaver: Option<&OLive<Reserve>>, delta: i64, n: u32) -> (OSigned, Handed) {
    let f = late_coin(to, n);
    let (b, h) = eb::offer_take_behind(&w.lib, pos, note, &w.script("KpfOfferTakeBehind"), xk(to), leaver, delta, w.payer(to, &f)).expect("a taking");
    let sg = ok("an offered side taken", &b, &w.keys);
    w.note_stack("KpfOfferTakeBehind", &sg, 1);
    (sg, h)
}

/// `b` with the output that writes `was` writing `now` in its place: a forgery the script is shown.
fn rewritten(w: &W, b: &OBuilt, was: &Either, now: &Either) -> OBuilt {
    let mut f = b.clone();
    let k = f.tx.outputs.iter().position(|x| x.script_public_key == hash_spk(&w.lib, &was.hash())).expect("the position's output");
    f.tx.outputs[k].script_public_key = hash_spk(&w.lib, &now.hash());
    f
}

/// Hand-overs to a newcomer in the position, one after another on one position whose sides are both behind: a side
/// behind to a newcomer in the position (who brings the counter margin asked or more; the leaver is paid into its
/// reserve by its note, RE-5; its reserve shown, holding what its owner's withdrawal keeps), then in the position to in
/// the position; then the end, every reserve empty. Refused: a newcomer behind a reserve, by the model, and at the script
/// a hand-over that writes the newcomer's reserve at the side (rebuild D, docs/DESIGN-RESERVE-SOUND.md 4.6: the leaver
/// closes and the newcomer enters by a match); a leaver behind whose reserve does not hold what its owner's withdrawal
/// keeps (B's short side, at the market's limit), by the model (branch par/script; at the script in `par_script.rs`).
#[test]
fn hand_overs_to_a_newcomer_in_the_position_and_one_behind_refused() {
    let w = world();
    let n = 10 * SC;
    let oa = open(&w, &w.a, 300 * KAS, 4_400);
    let ob = open(&w, &w.b, 300 * KAS, 4_401);
    let oc = open(&w, &w.c, 300 * KAS, 4_419);
    let long = place(&w, &order(&w, &w.a, Some(&oa), 1, n, P10, 0, true), 4_402);
    let short = place(&w, &order(&w, &w.b, Some(&ob), 2, n, P10, 0, true), 4_403);
    let e = enter(&w, &long, &short, Some(&oa), Some(&ob), n, P10);
    let (ra, rb) = (e.ra.clone().expect("A's reserve took the leg"), e.rb.clone().expect("B's reserve took the leg"));
    let leg = e.pos.s.x.legs[0];

    // A newcomer behind a reserve: refused by the model, and at the script, which writes nothing at the side's reserve.
    assert!(e.pos.s.handed(SIDE_A, xk(&w.c), oc.r.s.sid, 0, 0, 6_000, 6_200, e.pos.value as i64).is_err(), "the model refuses a newcomer behind a reserve");
    let f = late_coin(&w.c, 4_421);
    let (b, h) = eb::hand_over_behind(&w.lib, &e.pos, &w.script("KpfBiHandOverBehind"), SIDE_A, xk(&w.c), Some(&ra), 50 * KAS, 0, 0, w.payer(&w.c, &f)).expect("built");
    let behind = Either { sid_a: oc.r.s.sid, x: kpf_protocol::bilateral::Bilateral { a_margin: 0, ..h.position.x.clone() }, ..h.position.clone() };
    refused_at("a hand-over that writes the newcomer's reserve at the side", &rewritten(&w, &b, &h.position, &behind), &w.keys, 1);

    // A leaver behind whose reserve does not hold what its owner's withdrawal keeps: B's short side, worth at the
    // market's limit, is not handed over (the plain form serves: B closes, the newcomer enters).
    let f = late_coin(&w.c, 4_405);
    let err = eb::hand_over_behind(&w.lib, &e.pos, &w.script("KpfBiHandOverBehind"), SIDE_B, xk(&w.c), Some(&rb), 50 * KAS, 0, 0, w.payer(&w.c, &f)).expect_err("refused by the model");
    assert!(err.to_string().contains("what its owner's withdrawal keeps"), "{err}");

    // Behind to in the position: A's side to W, who brings 50 KAS; A paid 2 KAS into its reserve, which is shown (it
    // keeps 100 KAS of its 300). B, behind, signs.
    let (sg, h2) = hand(&w, &e.pos, SIDE_A, &w.w, Some(&ra), 50 * KAS, 2 * KAS, 4_406);
    println!("a hand-over from a side behind, its reserve shown, to a newcomer in the position: {} bytes, compute mass {}, storage mass {}", sg.mass.size, sg.mass.compute, sg.mass.storage);
    assert_eq!((h2.position.sid_a, h2.position.x.a_margin, h2.position.x.a_key), (NONE, 50 * KAS, xk(&w.w)));
    let (an, av) = h2.note.expect("the leaver behind's note");
    assert_eq!((an.sid, an.payee, an.asked, an.side, av), (ra.s.sid, NONE, 0, SIDE_A, BEHIND_LEAST + 2 * KAS));
    let ra_again = find(&w, &sg, &ra.s.hash(), ra.s, 6_000);
    let an = find(&w, &sg, &an.hash(), an, 6_000);
    let (_, ap) = apply(&w, &ra_again, &an, Some(&leg), 4_408);
    empty(&ap.reserve);
    assert_eq!(ap.reserve.held, ra.s.held + BEHIND_LEAST + 2 * KAS - kpf_protocol::reserve::NOTE_MIN, "the leaver's reserve takes in what it is paid (RE-5)");
    assert_eq!(ap.reserve.floors(), 0, "its floor leaves with its leg");
    let p2 = find(&w, &sg, &h2.position.hash(), h2.position.clone(), 6_000);

    // In the position to in the position: W's side A to A; the margin stays.
    let (sg, h4) = hand(&w, &p2, SIDE_A, &w.a, None, 0, 0, 4_414);
    assert_eq!((h4.position.x.a_key, h4.position.x.a_margin, h4.value), (xk(&w.a), 50 * KAS, p2.value as i64));
    let p4 = find(&w, &sg, &h4.position.hash(), h4.position.clone(), 6_000);

    // The end: A closes at 10; B's reserve lets the leg go.
    let (note, _, _) = end(&w, &p4, KIND_POSITION_CLOSE, SIDE_A, P10, 4_416);
    let (_, b5) = apply(&w, &rb, &note, Some(&leg), 4_418);
    empty(&b5.reserve);
}

/// Offered sides taken by a newcomer in the position, one after another on one position whose sides are both behind: a
/// side behind by a newcomer in the position (the leaver paid into its reserve by its note; its reserve shown, holding
/// what its owner's withdrawal keeps), then in the position by in the position; then the end, every reserve empty.
/// Refused: a newcomer behind a reserve, by the model, and at the script a taking that writes its reserve at the side
/// (rebuild D, 4.6); a side behind whose reserve does not hold what its owner's withdrawal keeps (B's short side).
#[test]
fn offered_sides_taken_in_the_position_and_behind_refused() {
    let w = world();
    let n = 10 * SC;
    let oa = open(&w, &w.a, 300 * KAS, 4_500);
    let ob = open(&w, &w.b, 300 * KAS, 4_501);
    let oc = open(&w, &w.c, 300 * KAS, 4_519);
    let long = place(&w, &order(&w, &w.a, Some(&oa), 1, n, P10, 0, true), 4_502);
    let short = place(&w, &order(&w, &w.b, Some(&ob), 2, n, P10, 0, true), 4_503);
    let e = enter(&w, &long, &short, Some(&oa), Some(&ob), n, P10);
    let (ra, rb) = (e.ra.clone().expect("A's reserve took the leg"), e.rb.clone().expect("B's reserve took the leg"));
    let leg = e.pos.s.x.legs[0];

    // A's side offered; a newcomer behind a reserve is refused by the model, and at the script.
    let note = offer(&w, &e.pos.s.offered(SIDE_A, 4 * KAS, 0, NONE, 0).expect("an offer"), 4_508);
    assert!(e.pos.s.offer_taken(&note.s, xk(&w.c), oc.r.s.sid, 0, 6_000, 6_200, e.pos.value as i64, note.value as i64).is_err(), "the model refuses a newcomer behind a reserve");
    let f = late_coin(&w.c, 4_505);
    let (b, h) = eb::offer_take_behind(&w.lib, &e.pos, &note, &w.script("KpfOfferTakeBehind"), xk(&w.c), Some(&ra), 50 * KAS, w.payer(&w.c, &f)).expect("built");
    let behind = Either { sid_a: oc.r.s.sid, x: kpf_protocol::bilateral::Bilateral { a_margin: 0, ..h.position.x.clone() }, ..h.position.clone() };
    refused_at("a taking that writes the newcomer's reserve at the side", &rewritten(&w, &b, &h.position, &behind), &w.keys, 1);

    // B's short side, behind a reserve that does not hold what its owner's withdrawal keeps, is not taken.
    let bnote = offer(&w, &e.pos.s.offered(SIDE_B, KAS, 0, NONE, 0).expect("an offer"), 4_520);
    let f = late_coin(&w.c, 4_521);
    assert!(eb::offer_take_behind(&w.lib, &e.pos, &bnote, &w.script("KpfOfferTakeBehind"), xk(&w.c), Some(&rb), 50 * KAS, w.payer(&w.c, &f)).is_err(), "B's side is not taken");

    // Behind, taken by a newcomer in the position: A's side to W, who adds 50 KAS; A paid into its reserve.
    let (sg, h2) = taken(&w, &e.pos, &note, &w.w, Some(&ra), 50 * KAS, 4_509);
    println!("a taking in the position from a side behind, its reserve shown: {} bytes, compute mass {}, storage mass {}", sg.mass.size, sg.mass.compute, sg.mass.storage);
    let (an, av) = h2.note.expect("A's note");
    assert_eq!(av, BEHIND_LEAST + 4 * KAS + note.value as i64);
    let ra_again = find(&w, &sg, &ra.s.hash(), ra.s, 6_000);
    let an = find(&w, &sg, &an.hash(), an, 6_000);
    let (_, ap) = apply(&w, &ra_again, &an, Some(&leg), 4_510);
    empty(&ap.reserve);
    let p2 = find(&w, &sg, &h2.position.hash(), h2.position.clone(), 6_000);

    // In the position, taken in the position: W's side A to A, adding 1 KAS.
    let note = offer(&w, &p2.s.offered(SIDE_A, 2 * KAS, 0, NONE, 0).expect("an offer"), 4_514);
    let (sg, h4) = taken(&w, &p2, &note, &w.a, None, KAS, 4_515);
    assert_eq!(h4.position.x.a_margin, 51 * KAS);
    let p4 = find(&w, &sg, &h4.position.hash(), h4.position.clone(), 6_000);
    let (note, _, _) = end(&w, &p4, KIND_POSITION_CLOSE, SIDE_A, P10, 4_516);
    let (_, b5) = apply(&w, &rb, &note, Some(&leg), 4_518);
    empty(&b5.reserve);
}

// ---------------------------------------------------------------- the call, written again

/// A position of a book against A's reserve, and the side the reserve backs in it.
struct Faced {
    pos: OLive<Either>,
    r_side: i64,
}

/// A stranger's close (F's key) of `side`, behind the called reserve `r`, at `p` every leg: stated (the reserve shown and
/// written again as it was), applied. The note, the end, the reserve again.
fn close_by_anyone(w: &W, pos: &OLive<Either>, r: &OLive<Reserve>, side: i64, p: i64, n: u32) -> (OLive<EitherNote>, EitherEnd, OLive<Reserve>) {
    let f = coin(&w.f, n);
    let name = pos.s.named("KpfBiStateBehind");
    let (b, st, _, e) = eb::close_by_anyone(&w.lib, pos, r, &w.script(name), side, &vec![p; pos.s.x.legs.len()], T0, xk(&w.f), w.payer(&w.f, &f)).expect("a stranger's close");
    let sg = ok("a stranger's close", &b, &w.keys);
    w.note_stack(name, &sg, 1);
    println!("anyone's close of {} leg(s), the called reserve shown: {} bytes, compute mass {}, storage mass {}", pos.s.x.legs.len(), sg.mass.size, sg.mass.compute, sg.mass.storage);
    let again = find(w, &sg, &r.s.hash(), r.s, r.daa);
    assert_eq!(again.value, r.value, "the called reserve written again as it was");
    let live = nth(&sg, 0, st, LANDED);
    let f = coin(&w.f, n + 1);
    let sa = ok("a stranger's close applied", &tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.f, &f)).expect("applied"), &w.keys);
    assert!(sa.tx.outputs.iter().any(|o| o.script_public_key == kpf_protocol::tx::p2pk_spk(&xk(&w.f)) && o.value >= st.bond as u64), "the stranger's bond back");
    (find(w, &sa, &e.note.hash(), e.note, 6_600), e, again)
}

/// A book against A's reserve R, holding `held`: a position a leg of `legs`, each R's direction, its units and its
/// counterparty (0: B in the position, 1: C in the position, 2: W behind a reserve of its own), entered at 10. Then the
/// price is `jump` per cent of it and the positions end one by one at it: by the counterparty's own close while R is not
/// called, by a stranger's close of R's side once it is. Each note is applied as it comes: paid whole while R holds it
/// free of its claims and its floors, the first it cannot pay calls it, and from then each pays its legs' floors at once
/// and the rest is a claim (rebuild D). Then every claim is paid its part as due, by floor (a part below a note's least of
/// a claim not counted whole waits while another such claim stands: a claim to a key is then ended by its key, and the
/// last is swept), and the call ends with the last. Checked: R is called by the first note it cannot pay and not before;
/// every sompi R held for its claims once its rows were empty goes to them, each part its exact share or a rounding
/// below it; a claim paid is paid no more while nothing comes in; a side in the position that won keeps its margin; what
/// R owes W's reserve is counted there and taken off as it is paid. `None` where a gate refuses an entry, R is never
/// called, or two claims to reserves wait for each other (neither is ended by a key); else the sompi R paid its claims
/// and what it held for them.
fn call_book(w: &W, k: u32, held: i64, legs: &[(i64, i64, u8)], jump: i64, forge: bool) -> Option<(i64, i64)> {
    let mut r = open(w, &w.a, held, k);
    let mut rw = open(w, &w.w, 800 * KAS, k + 1);
    let mut faced: Vec<Faced> = vec![];
    let mut n = k + 2;
    for (dir_r, units, who) in legs {
        let (other, behind) = match who {
            0 => (&w.b, false),
            1 => (&w.c, false),
            _ => (&w.w, true),
        };
        let m = rate_up(worth(*units, P10, SC), 2_000);
        let mine = order(w, &w.a, Some(&r), *dir_r, *units, P10, 0, true);
        let theirs = order(w, other, behind.then_some(&rw), 3 - dir_r, *units, P10, m, true);
        let (lo, so) = if *dir_r == 1 { (mine, theirs) } else { (theirs, mine) };
        let long = place(w, &lo, n);
        let short = place(w, &so, n + 1);
        n += 2;
        let (ao, bo) = if *dir_r == 1 { (Some(&r), behind.then_some(&rw)) } else { (behind.then_some(&rw), Some(&r)) };
        if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match_built(w, &long, &short, ao, bo, *units, P10))).is_err() {
            return None;
        }
        let e = enter(w, &long, &short, ao, bo, *units, P10);
        let r_side = if *dir_r == 1 { SIDE_A } else { SIDE_B };
        let (mut ra, mut rb) = (e.ra.clone(), e.rb.clone());
        let mine_after = if r_side == SIDE_A { ra.take() } else { rb.take() };
        r = Opened { r: mine_after.expect("R took the leg"), seed: r.seed };
        if behind {
            rw = Opened { r: ra.or(rb).expect("W's reserve took the leg"), seed: rw.seed };
        }
        faced.push(Faced { pos: e.pos, r_side });
    }
    let p = P10 * jump / 100;
    let (mut rl, mut rwl) = (r.r.clone(), rw.r.clone());
    let mut claims: Vec<OLive<EitherNote>> = vec![];
    for fc in &faced {
        let other = 3 - fc.r_side;
        let (note, e) = if rl.s.called == 0 {
            let (note, e, _) = end(w, &fc.pos, KIND_POSITION_CLOSE, other, p, n);
            (note, e)
        } else {
            let (note, e, again) = close_by_anyone(w, &fc.pos, &rl, fc.r_side, p, n);
            rl = again;
            (note, e)
        };
        if !fc.pos.s.behind(other) && e.note.asked > 0 {
            assert_eq!(e.due.map(|d| d.1), Some(fc.pos.s.margin_of(other)), "a side in the position that won keeps its whole margin");
        }
        let legs = fc.pos.s.x.legs.clone();
        let mine = e.note.sid == rl.s.sid;
        let (first, second) = if mine { (&mut rl, &mut rwl) } else { (&mut rwl, &mut rl) };
        let was = first.s;
        let (s2, a) = apply_legs(w, first, &note, &legs, n + 2);
        if mine && was.called == 0 {
            // (Rebuild C, E4 (4b), and review IR5-2: or the note's own move, of one leg or several, the rows R keeps on its
            // legs' side, every market, asking more at it than R then holds free. Rebuild D: free of its floors, the legs'
            // floors leaving them, and those floors paid at once.)
            let mut left = was;
            for l in &legs {
                left = leave(&left, e.note.side, l).unwrap().0;
            }
            let el = floors_out(&was.t, e.note.side, &legs, &[]).unwrap();
            let left = left.with_floors(if left.gross_sum() == 0 { 0 } else { (was.floors() - el).max(0) });
            let own_move = own_move_calls_legs(&Reserve { held: was.held + a.came, ..left }, e.note.side, &legs, e.note.asked);
            if e.note.asked > was.held + a.came - was.owed - left.floors() || own_move {
                assert_eq!((a.paid, a.reserve.called), (e.note.asked.min(el), CALLED), "the first note R cannot pay, or whose own move R cannot meet, calls it, its legs' floors paid");
            } else {
                assert_eq!((a.paid, a.reserve.called), (e.note.asked, 0), "a note R can pay is paid whole, R not called");
            }
        }
        *first = find(w, &s2, &a.reserve.hash(), a.reserve, 6_900);
        if let Some((c, _)) = a.claim {
            claims.push(find(w, &s2, &c.hash(), c, 6_900));
        }
        if let Some((pn, _)) = a.payee_note {
            let before = owed_to(&second.s);
            let pl = find(w, &s2, &pn.hash(), pn, 6_900);
            let (s3, a3) = apply_legs(w, second, &pl, &legs, n + 3);
            assert_eq!(owed_to(&a3.reserve), before + pn.asked, "what is still owed to a payee reserve is counted there as its legs leave");
            *second = find(w, &s3, &a3.reserve.hash(), a3.reserve, 6_900);
        }
        n += 4;
    }
    empty(&rl.s);
    empty(&rwl.s);
    if rl.s.called == 0 {
        assert!(claims.is_empty(), "a reserve not called owes no claim");
        return None;
    }
    assert!(withdrawn(&rl.s, KAS).is_err(), "a called reserve is withdrawn from by nobody");
    // Every claim known: what R held for them is shared, never first come; a part below a least swept.
    let (held0, owed) = (rl.s.held, rl.s.owed);
    assert_eq!(owed, claims.iter().map(|c| c.s.asked).sum::<i64>(), "R owes its claims, each counted once");
    let mut total = 0i64;
    let mut paid: Vec<i64> = vec![0; claims.len()];
    let mut forged = !forge;
    loop {
        let mut moved = false;
        for (i, c) in claims.iter_mut().enumerate() {
            if c.s.asked == 0 {
                continue;
            }
            // (Rebuild D: a part below a note's least of a claim not counted whole waits while another such claim stands;
            // a claim to a key is then ended by its key, with its part; one to a reserve waits.)
            let waits = share_paid(&rl.s, &c.s, c.value as i64).is_err();
            if waits && c.s.payee != NONE {
                continue;
            }
            let f = coin(&w.f, n);
            n += 2;
            let (b, sp) = if waits { eb::call_end_claim_behind(&w.lib, &rl, c, &w.script("KpfResCallPayBilateral"), w.payer(&w.f, &f)).expect("ended by its key") } else { eb::call_pay_behind(&w.lib, &rl, c, &w.script("KpfResCallPayBilateral"), w.payer(&w.f, &f)).expect("a part, or the sweep") };
            let sg = ok("a claim paid its part", &b, &w.keys);
            moved = true;
            w.note_stack("KpfResCallPayBilateral", &sg, 1);
            paid[i] += sp.paid;
            total += sp.paid;
            rl = find(w, &sg, &sp.reserve.hash(), sp.reserve, 7_000);
            match sp.coins {
                Some((cn, _)) => {
                    let before = owed_to(&rwl.s);
                    let coins = find(w, &sg, &cn.hash(), cn, 7_000);
                    let (s3, a3) = apply_legs(w, &rwl, &coins, &[], n + 1);
                    assert_eq!((owed_to(&a3.reserve), a3.reserve.held), (before - cn.asked, rwl.s.held + sp.paid), "a share owed to a reserve comes into it");
                    rwl = find(w, &s3, &a3.reserve.hash(), a3.reserve, 7_000);
                }
                None => {
                    let got = sg.tx.outputs.last().unwrap();
                    assert_eq!((got.script_public_key.clone(), got.value as i64 >= sp.to_key), (kpf_protocol::tx::p2pk_spk(&c.s.key), true), "a key is paid its share");
                }
            }
            match sp.again {
                Some(again) => {
                    let a2 = find(w, &sg, &again.hash(), again, 7_000);
                    if !forged && i == 0 {
                        forged = true;
                        let more = NOTE_MIN;
                        let fake = SharePaid { reserve: Reserve { held: rl.s.held - more, basis: rl.s.basis - more, claims: kpf_protocol::reserve::Claims { paid1: rl.s.claims.paid1 + more, ..rl.s.claims }, ..rl.s }, paid: more, to_key: more, coins: None, again: Some(EitherNote { side: again.side + more, ..again }), by_key: false, age: 0, counter: None };
                        let f = coin(&w.f, n + 1);
                        let b = eb::call_pay_behind_as(&w.lib, &rl, &a2, &w.script("KpfResCallPayBilateral"), &fake, w.payer(&w.f, &f)).unwrap();
                        refused_at("a claim paid twice", &b, &w.keys, 1);
                    }
                    *c = a2;
                }
                None => *c = OLive { s: EitherNote { asked: 0, ..c.s }, ..c.clone() },
            }
        }
        if !moved {
            break;
        }
    }
    if claims.iter().any(|c| c.s.asked != 0) {
        assert!(claims.iter().filter(|c| c.s.asked != 0).all(|c| c.s.payee != NONE) && claims.iter().filter(|c| c.s.asked != 0).count() >= 2, "only claims to reserves wait for each other");
        println!("call_book {k}: {} claims to reserves wait for each other; the book is not counted", claims.iter().filter(|c| c.s.asked != 0).count());
        return None;
    }
    assert!(claims.iter().all(|c| c.s.asked == 0), "every claim paid whole, or its part and then ended or swept");
    assert_eq!((rl.s.called, rl.s.owed, rl.s.claims.paid1, rl.s.claims.paid2), (0, 0, 0, 0), "the call ended with its last claim");
    let left = rl.s.held;
    assert_eq!(left + total, held0);
    if held0 < owed {
        assert!(left <= 2_001 * paid.len() as i64, "every sompi goes to the claims, but rounding: {left} left");
    }
    // What claims still owe W's reserve does not hold its owner's withdrawal (review IR1-1: no write-off, no block).
    let f = coin(&w.w, n + 2);
    let (b, next) = eb::withdraw_behind(&w.lib, &rwl, &w.script("KpfResWithdrawBilateral"), rwl.s.held, w.payer(&w.w, &f)).expect("W's withdrawal");
    ok("W's owner withdraws all once nothing faces it, owed or not", &b, &w.keys);
    assert_eq!(owed_to(&next), owed_to(&rwl.s), "the withdrawal leaves what claims owe the reserve as it was");
    Some((total, held0))
}

/// A reserve that cannot pay in full, over random books: called by the first note it cannot pay, its positions ended
/// one by one (by their sides, then by strangers), every claim paid one share of all it held (`call_book`). With the
/// cells: B and C in the position, W behind its reserve; R long and short.
#[test]
fn a_called_reserve_pays_by_share() {
    let w = world();
    let n = 10 * SC;
    // A book of three, all R short: the price rises; B's close calls R, the strangers close the rest. One forged second
    // payment refused.
    let (paid, had) = call_book(&w, 5_000, 30 * KAS, &[(2, n, 0), (2, n, 1), (2, n, 2)], 140, true).expect("the book is run");
    assert!(paid > 0 && paid <= had);
    let mut g: u64 = 0xca11_ed5e;
    let mut rnd = |lo: i64, hi: i64| {
        g ^= g << 13;
        g ^= g >> 7;
        g ^= g << 17;
        lo + (g % ((hi - lo + 1) as u64)) as i64
    };
    let (mut done, mut k) = (0, 5_200u32);
    while done < 4 && k < 9_000 {
        k += 200;
        let legs: Vec<(i64, i64, u8)> = (0..rnd(2, 4)).map(|_| (if rnd(0, 3) == 0 { 1 } else { 2 }, rnd(2, 20) * SC, rnd(0, 2) as u8)).collect();
        let gross: i64 = legs.iter().map(|l| worth(l.1, P10, SC)).sum();
        let held = gross * rnd(9, 16) / 100;
        if call_book(&w, k, held, &legs, rnd(110, 160), false).is_some() {
            done += 1;
        }
    }
    assert_eq!(done, 4);
}

/// A stranger's close of every form a called reserve's positions take: several legs (the mark of their fixed part), a
/// leg with a holding fee R pays, both sides behind. Each is the side's own close at its price (no fee), its note applied
/// by the payer of its legs, its legs' floors paid at once and the rest a claim of the called reserve (rebuild D: before,
/// nothing paid at once). Refused at the script: the same close showing the reserve
/// before it was called, or the other side's reserve. Disputed by the side it would hurt: said at twice the market's
/// price, its price is answered WRONG by the committee's citation and the position stands again; its end, at the
/// market's, is answered RIGHT whoever stated it.
#[test]
fn a_stranger_closes_a_called_reserves_positions() {
    let w = world();
    let n = 10 * SC;
    let mut r = open(&w, &w.a, 300 * KAS, 9_300);
    let mut rw = open(&w, &w.w, 300 * KAS, 9_301);
    let mut ps = vec![];
    // (B long 10 and short 4 against R: two legs of one market and one direction are not merged behind a reserve,
    // docs/DESIGN-LAYOUT-W3.md "STEP-LEGS", SL.4.)
    let long = place(&w, &order(&w, &w.b, None, 1, n, P10, 30 * KAS, true), 9_302);
    let short = place(&w, &order(&w, &w.a, Some(&r), 2, n, P10, 0, true), 9_303);
    let e = enter(&w, &long, &short, None, Some(&r), n, P10);
    r = Opened { r: e.rb.clone().unwrap(), seed: r.seed };
    ps.push(e.pos);
    let long = place(&w, &order(&w, &w.a, Some(&r), 1, n * 4 / 10, P10, 0, true), 9_304);
    let short = place(&w, &order(&w, &w.b, None, 2, n * 4 / 10, P10, 30 * KAS, true), 9_305);
    let e = enter(&w, &long, &short, Some(&r), None, n * 4 / 10, P10);
    r = Opened { r: e.ra.clone().unwrap(), seed: r.seed };
    ps.push(e.pos);
    let f = coin(&w.f, 9_310);
    let (b, m2) = eb::merge_behind(&w.lib, &ps[0], &ps[1], &w.script("KpfBiMergeBehind"), By::Nobody, w.payer(&w.f, &f)).expect("a merge");
    let sg = ok("two legs merged", &b, &w.keys);
    let mut forms: Vec<(OLive<Either>, i64)> = vec![(find(&w, &sg, &m2.hash(), m2, 6_000), SIDE_B)];
    // R long with a fee, the long paying; C short in the position.
    let long = place_fee(&w, &w.a, Some(&r), 1, n, P10, 0, 5_000, 9_312, 500);
    let short = place_fee(&w, &w.c, None, 2, n, P10, 30 * KAS, 5_000, 9_313, 495);
    let e = enter_fee(&w, 5_000, &long, &short, Some(&r), None, n, P10);
    r = Opened { r: e.ra.clone().unwrap(), seed: r.seed };
    forms.push((e.pos, SIDE_A));
    // Both behind: R short against W behind its reserve.
    let long = place(&w, &order(&w, &w.w, Some(&rw), 1, n, P10, 0, true), 9_314);
    let short = place(&w, &order(&w, &w.a, Some(&r), 2, n, P10, 0, true), 9_315);
    let e = enter(&w, &long, &short, Some(&rw), Some(&r), n, P10);
    r = Opened { r: e.rb.clone().unwrap(), seed: r.seed };
    rw = Opened { r: e.ra.clone().unwrap(), seed: rw.seed };
    forms.push((e.pos, SIDE_B));
    // R called (written by hand: the note that calls a reserve is `a_short_reserve_is_called_by_its_note`'s).
    let p = P10 * 120 / 100;
    let mut rl = OLive { s: Reserve { called: CALLED, ..r.r.s }, op: op(9_320), ..r.r.clone() };
    let mut rwl = rw.r.clone();
    let mut k = 9_330u32;
    for (pos, side) in &forms {
        let name = pos.s.named("KpfBiStateBehind");
        let a = vec![p; pos.s.x.legs.len()];
        let (st, tk, e) = pos.s.closed_by_anyone(*side, &a, T0, pos.value as i64, xk(&w.f), &rl.s).expect("a stranger's close");
        let g = pos.s.x.trace_without_at(&a, 0, T0).last().unwrap().gain;
        assert_eq!(e, pos.s.end_of_gain(g, 0).unwrap(), "the side's own close at that price, no fee");
        if pos.s.nb() == 2 {
            let f = coin(&w.f, k);
            let b = eb::state_behind_shown(&w.lib, pos, &w.script(name), &st, &tk.said(), e.note.side, e.note.asked, Some(&r.r), w.payer(&w.f, &f)).unwrap();
            refused_at("a stranger's close showing the reserve before it was called", &b, &w.keys, 1);
            let b = eb::state_behind_shown(&w.lib, pos, &w.script(name), &st, &tk.said(), e.note.side, e.note.asked, Some(&rwl), w.payer(&w.f, &f)).unwrap();
            refused_at("a stranger's close showing the other side's reserve", &b, &w.keys, 1);
            // Said at twice the market's price (a gain to W the claimants of R would pay): disputed at its price by R's
            // owner, answered WRONG by the committee's price, the position again.
            let (st2, tk2, e2) = pos.s.closed_by_anyone(*side, &[2 * p], T0, pos.value as i64, xk(&w.f), &rl.s).unwrap();
            assert_eq!(e2.note.asked, worth(n, 2 * p, SC) - worth(n, P10, SC), "W's gain at twice the price, asked of R");
            let b = eb::state_behind_shown(&w.lib, pos, &w.script(name), &st2, &tk2.said(), e2.note.side, e2.note.asked, Some(&rl), w.payer(&w.f, &f)).unwrap();
            let sg = ok("a stranger's close at a false price", &b, &w.keys);
            rl = find(&w, &sg, &rl.s.hash(), rl.s, rl.daa);
            let live = nth(&sg, 0, st2, LANDED);
            let fa = coin(&w.a, k + 1);
            let (bp, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.a), 2, w.payer(&w.a, &fa)).unwrap();
            let q = nth(&ok("disputed at its price by R's owner", &bp, &w.keys), 0, q, DISPUTED);
            let bound = pos.s.bound_by(KIND_POSITION_CLOSE, *side, T0, &xk(&w.f));
            let cited = w.cited(p);
            let fc = coin(&w.c, k + 2);
            let (ba, right) = eb::answer_price_behind(&w.lib, &q, &bound, &tk2, &w.script("KpfBiAnswerPriceBehind"), (&w.script("KpfPriceCite"), &cited), xk(&w.a), w.payer(&w.c, &fc), None).unwrap();
            assert!(!right, "a false price, wrong at its point");
            let sa = ok("answered WRONG", &ba, &w.keys);
            let again = |sa: &OSigned, x: &Either| [x.hash(), x.bound(KIND_POSITION_CLOSE, *side, T0).hash()].iter().any(|h| sa.tx.outputs.iter().any(|o| o.script_public_key == hash_spk(&w.lib, h)));
            assert!(again(&sa, &pos.s), "the position again");
            // At the market's price its end is answered RIGHT, though a stranger stated it.
            let f2 = coin(&w.f, k + 3);
            let b = eb::state_behind_shown(&w.lib, pos, &w.script(name), &st, &tk.said(), e.note.side, e.note.asked, Some(&rl), w.payer(&w.f, &f2)).unwrap();
            let sg = ok("a stranger's close at the market's price", &b, &w.keys);
            let live = nth(&sg, 0, st, LANDED);
            let fw = coin(&w.w, k + 4);
            let (bp, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.w), 0, w.payer(&w.w, &fw)).unwrap();
            let q = nth(&ok("its end disputed", &bp, &w.keys), 0, q, DISPUTED);
            let fc = coin(&w.c, k + 5);
            let (ba, right) = eb::answer_close_behind(&w.lib, &q, &bound, &tk, &w.script("KpfBiAnswerCloseBehind"), xk(&w.c), w.payer(&w.c, &fc), None).unwrap();
            assert!(right, "the end of a stranger's close is the side's own");
            let sa = ok("its end answered RIGHT", &ba, &w.keys);
            w.note_stack("KpfBiAnswerCloseBehind", &sa, 1);
        }
        let (note, e2, again) = close_by_anyone(&w, pos, &rl, *side, p, k + 6);
        assert_eq!(e2, e);
        rl = again;
        let (legs, fees) = (pos.s.x.legs.clone(), pos.s.x.fees.clone());
        assert_eq!(note.s.sid, rl.s.sid, "R lost or won each: the note is its own");
        let (s2, a) = apply_fee(&w, &rl, &note, &legs, &fees, k + 8);
        let el = floors_out(&rl.s.t, note.s.side, &legs, &fees).unwrap();
        assert_eq!(a.paid, note.s.asked.min(el), "under the call the legs' floors are paid first, the rest a claim");
        rl = find(&w, &s2, &a.reserve.hash(), a.reserve, 6_900);
        if let Some((pn, _)) = a.payee_note {
            let pl = find(&w, &s2, &pn.hash(), pn, 6_900);
            let (s3, a3) = apply_fee(&w, &rwl, &pl, &legs, &fees, k + 9);
            assert_eq!(owed_to(&a3.reserve), pn.asked);
            rwl = find(&w, &s3, &a3.reserve.hash(), a3.reserve, 6_900);
            empty(&rwl.s);
        }
        k += 20;
    }
    empty(&rl.s);
    assert!(rl.s.owed > 0 && rl.s.called != 0, "R owes its claims under the call");
}

/// A short reserve is called by its note, and nobody can dispute a fact: R (A's, 12 KAS) is short 10 at 10 against B in
/// the position. B closes at 13 by its own key; its end, the rule's, stands; its note asks 30 KAS of R's 12.8 and,
/// applied by anyone, calls R: its leg's floor (5 KAS) paid at once, the rest (25 KAS) a claim (rebuild D; before,
/// nothing paid and the whole ask a claim). A payer that would pay it first come is refused at the script, and so is one
/// that would call a reserve that can pay. R's owner adds coins; brought back by anyone (refused before), the claim is
/// paid whole and R owes nothing.
#[test]
fn a_short_reserve_is_called_by_its_note() {
    let w = world();
    let n = 10 * SC;
    let leg = w.tpl().leg(n, P10);
    let oa = open(&w, &w.a, 12 * KAS, 9_500);
    let long = place(&w, &order(&w, &w.b, None, 1, n, P10, 20 * KAS, true), 9_501);
    let short = place(&w, &order(&w, &w.a, Some(&oa), 2, n, P10, 0, true), 9_502);
    let e = enter(&w, &long, &short, None, Some(&oa), n, P10);
    let rb = e.rb.clone().unwrap();
    let (note, en, _) = end(&w, &e.pos, KIND_POSITION_CLOSE, SIDE_A, P10 * 13 / 10, 9_503);
    assert_eq!(en.note.asked, 30 * KAS);
    // First come, refused: the note paid as far as R holds.
    let model = kpf_protocol::either::apply(&rb.s, &note.s, std::slice::from_ref(&leg), note.value as i64).unwrap();
    let pay = rb.s.held + model.came;
    let first = Applied { reserve: Reserve { held: 0, called: 0, owed: 30 * KAS - pay, basis: model.reserve.basis + model.paid - pay, ..model.reserve }, paid: pay, to_key: pay, claim: Some((EitherNote { asked: 30 * KAS - pay, ..model.claim.unwrap().0 }, NOTE_MIN)), ..model.clone() };
    let f = coin(&w.f, 9_505);
    let b = eb::apply_behind_as(&w.lib, &rb, &note, &[leg], &first, &w.script("KpfResApplyLeftBilateral"), w.payer(&w.f, &f)).unwrap();
    refused_at("the note R cannot pay, paid first come", &b, &w.keys, 1);
    let (sg, a) = apply(&w, &rb, &note, Some(&leg), 9_506);
    assert_eq!((a.paid, a.reserve.called, a.reserve.owed), (5 * KAS, CALLED, 25 * KAS), "applied by anyone: R called, its leg's floor paid, the rest a claim");
    let rl = find(&w, &sg, &a.reserve.hash(), a.reserve, 6_700);
    let (c, _) = a.claim.unwrap();
    let claim = find(&w, &sg, &c.hash(), c, 6_700);
    // Not brought back while it holds less than its claims ask (the script refuses it).
    let f = coin(&w.f, 9_507);
    let b = eb::back_behind_as(&w.lib, &rl, &w.script("KpfResWithdrawBilateral"), &Reserve { called: 0, ..rl.s }, w.payer(&w.f, &f)).unwrap();
    refused_at("a reserve holding less than its claims ask, brought back", &b, &w.keys, 1);
    // Its owner adds 20 KAS; brought back by anyone; the claim paid whole by the payer; R owes nothing.
    let fa = coin(&w.a, 9_508);
    let (bd, added) = thb::reserve_deposit(&w.lib, &rl, &w.script("KpfBackedDeposit"), 20 * KAS, w.payer(&w.a, &fa)).expect("the owner's addition");
    let sd = ok("the owner adds 20 KAS", &bd, &w.keys);
    let rl = find(&w, &sd, &added.hash(), added, 6_800);
    assert_eq!(rl.s.called, CALLED, "an addition does not uncall it: the fact is read by `back`");
    let f = coin(&w.f, 9_509);
    let (bb, back) = eb::back_behind(&w.lib, &rl, &w.script("KpfResWithdrawBilateral"), w.payer(&w.f, &f)).expect("brought back");
    let sb = ok("R brought back by anyone", &bb, &w.keys);
    w.note_stack("KpfResWithdrawBilateral", &sb, 1);
    let rl = find(&w, &sb, &back.hash(), back, 6_900);
    let (sp, k2) = apply(&w, &rl, &claim, None, 9_510);
    assert_eq!((k2.paid, k2.reserve.owed, k2.reserve.called), (25 * KAS, 0, 0), "the claim paid whole");
    assert!(sp.tx.outputs.iter().any(|o| o.script_public_key == kpf_protocol::tx::p2pk_spk(&xk(&w.b)) && o.value as i64 >= 25 * KAS), "to B");
}

/// A healthy reserve is called by nobody, at any cost (the doors at the engine; the random adversary is the model's,
/// `either_model::a_healthy_reserve_is_never_called`): R (A's, 300 KAS) is short 10 at 10 against B in the position. A
/// stranger's close of R's side is refused while R is not called. B's close at 100 KAS a unit (a gain of 900 KAS that
/// would call R) is disputed at its price by R's owner and answered WRONG: the position again, never applied. A payer
/// that would call R on a note it can pay is refused at the script. B's close at the market's price asks nothing, and
/// R stays uncalled.
#[test]
fn a_healthy_reserve_is_never_called() {
    let w = world();
    let n = 10 * SC;
    let leg = w.tpl().leg(n, P10);
    let oa = open(&w, &w.a, 300 * KAS, 9_600);
    let long = place(&w, &order(&w, &w.b, None, 1, n, P10, 20 * KAS, true), 9_601);
    let short = place(&w, &order(&w, &w.a, Some(&oa), 2, n, P10, 0, true), 9_602);
    let e = enter(&w, &long, &short, None, Some(&oa), n, P10);
    let rb = e.rb.clone().unwrap();
    // A stranger's close while R is not called: the statement is the one a called R would take, R shown as it is.
    let called = Reserve { called: CALLED, ..rb.s };
    let (st, tk, en) = e.pos.s.closed_by_anyone(SIDE_B, &[P10 * 3], T0, e.pos.value as i64, xk(&w.c), &called).unwrap();
    assert!(e.pos.s.closed_by_anyone(SIDE_B, &[P10 * 3], T0, e.pos.value as i64, xk(&w.c), &rb.s).is_err(), "the model refuses it");
    let fc = coin(&w.c, 9_603);
    let b = eb::state_behind_shown(&w.lib, &e.pos, &w.script("KpfBiStateBehind"), &st, &tk.said(), en.note.side, en.note.asked, Some(&rb), w.payer(&w.c, &fc)).unwrap();
    refused_at("a stranger's close of a reserve not called", &b, &w.keys, 1);
    // B's lie at 100: disputed at its price by R's owner, answered WRONG, the position again.
    let fb = coin(&w.b, 9_604);
    let (b, st, tk, en) = end_built1(&w.lib, &e.pos, &w.script("KpfBiStateBehind"), KIND_POSITION_CLOSE, SIDE_A, 10 * P10, T0, w.payer(&w.b, &fb)).unwrap();
    assert_eq!(en.note.asked, 900 * KAS, "applied, it would call R");
    let live = nth(&ok("B's close at 100", &b, &w.keys), 0, st, LANDED);
    let fa = coin(&w.a, 9_605);
    let (bp, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.a), 2, w.payer(&w.a, &fa)).unwrap();
    let q = nth(&ok("R's owner disputes its price", &bp, &w.keys), 0, q, DISPUTED);
    let cited = w.cited(P10);
    let ff = coin(&w.f, 9_606);
    let (ba, right) = eb::answer_price_behind(&w.lib, &q, &e.pos.s.bound(KIND_POSITION_CLOSE, SIDE_A, T0), &tk, &w.script("KpfBiAnswerPriceBehind"), (&w.script("KpfPriceCite"), &cited), xk(&w.a), w.payer(&w.f, &ff), None).unwrap();
    assert!(!right);
    let sa = ok("B's lie answered WRONG", &ba, &w.keys);
    let bound = e.pos.s.bound(KIND_POSITION_CLOSE, SIDE_A, T0);
    assert!([e.pos.s.hash(), bound.hash()].iter().any(|h| sa.tx.outputs.iter().any(|o| o.script_public_key == hash_spk(&w.lib, h))), "the position again, never applied");
    // A payer that would call R on a note it can pay: refused. (B's close at 10.5 asks 5 KAS.)
    let (note, en, _) = end(&w, &e.pos, KIND_POSITION_CLOSE, SIDE_A, P10 * 105 / 100, 9_607);
    assert_eq!(en.note.asked, 5 * KAS);
    let model = kpf_protocol::either::apply(&rb.s, &note.s, std::slice::from_ref(&leg), note.value as i64).unwrap();
    assert_eq!((model.paid, model.reserve.called), (5 * KAS, 0));
    let forged = Applied { reserve: Reserve { held: model.reserve.held + 5 * KAS, owed: 5 * KAS, basis: model.reserve.basis + 5 * KAS, called: CALLED, ..model.reserve }, paid: 0, to_key: 0, claim: Some((EitherNote { sid: rb.s.sid, root: NONE, side: 0, payee: NONE, key: xk(&w.b), asked: 5 * KAS }, NOTE_MIN)), ..model.clone() };
    let f = coin(&w.f, 9_609);
    let b = eb::apply_behind_as(&w.lib, &rb, &note, &[leg], &forged, &w.script("KpfResApplyLeftBilateral"), w.payer(&w.f, &f)).unwrap();
    refused_at("a reserve that can pay, called by its payer", &b, &w.keys, 1);
    let (_, a) = apply(&w, &rb, &note, Some(&leg), 9_610);
    assert_eq!((a.paid, a.reserve.called), (5 * KAS, 0), "paid whole; R not called");
}

/// The same at the engine over random books: R (A's reserve) short against two to four counterparties in the
/// position, holding what their gains at a random price of the market ask and some more. In a random order each position
/// meets an adversary who sends what the scripts might take: anyone's close of R's side (refused while R is not called),
/// a payer that would call R (refused), then the counterparty's own close at that price, applied, and its note applied.
/// R pays every note whole and is never called. (Since rebuild C a note of one leg calls its reserve where the units its
/// row keeps on the leg's side would ask more at the note's own move than the reserve then holds free, E4 (4b): a
/// reserve is healthy where it holds what its whole row asks at that move. The positions of a book close at the market's
/// one price, as they do at one grid time.)
#[test]
fn a_healthy_reserve_is_never_called_at_random() {
    let w = world();
    let mut g: u64 = 0x4ea1_7b1e;
    let mut rnd = |lo: i64, hi: i64| {
        g ^= g << 13;
        g ^= g >> 7;
        g ^= g << 17;
        lo + (g % ((hi - lo + 1) as u64)) as i64
    };
    for book in 0..3u32 {
        let k = 9_700 + 100 * book;
        let n = rnd(2, 4) as usize;
        let units: Vec<i64> = (0..n).map(|_| rnd(2, 10) * SC).collect();
        let price = P10 * rnd(95, 150) / 100;
        let prices: Vec<i64> = vec![price; n];
        let asks: i64 = units.iter().zip(&prices).map(|(u, p)| (worth(*u, *p, SC) - worth(*u, P10, SC)).max(0)).sum();
        let gate: i64 = units.iter().map(|u| worth(*u, P10, SC)).sum::<i64>() / 10;
        let mut r = open(&w, &w.a, asks.max(gate) + rnd(0, 30) * KAS / 10, k);
        let mut ps = vec![];
        for (i, u) in units.iter().enumerate() {
            let who = if i % 2 == 0 { &w.b } else { &w.c };
            let long = place(&w, &order(&w, who, None, 1, *u, P10, rate_up(worth(*u, P10, SC), 2_000), true), k + 1 + 2 * i as u32);
            let short = place(&w, &order(&w, &w.a, Some(&r), 2, *u, P10, 0, true), k + 2 + 2 * i as u32);
            let e = enter(&w, &long, &short, None, Some(&r), *u, P10);
            r = Opened { r: e.rb.clone().unwrap(), seed: r.seed };
            ps.push(e.pos);
        }
        let mut rl = r.r.clone();
        let mut order_: Vec<usize> = (0..n).collect();
        for i in (1..n).rev() {
            order_.swap(i, rnd(0, i as i64) as usize);
        }
        for (step, &i) in order_.iter().enumerate() {
            let m = k + 20 + 10 * step as u32;
            let pos = &ps[i];
            // Anyone's close of R's side, shown R as it is: refused.
            let (st, tk, en) = pos.s.closed_by_anyone(SIDE_B, &[prices[i]], T0, pos.value as i64, xk(&w.f), &Reserve { called: CALLED, ..rl.s }).unwrap();
            let f = coin(&w.f, m);
            let b = eb::state_behind_shown(&w.lib, pos, &w.script("KpfBiStateBehind"), &st, &tk.said(), en.note.side, en.note.asked, Some(&rl), w.payer(&w.f, &f)).unwrap();
            refused_at("anyone's close of a reserve not called", &b, &w.keys, 1);
            // The counterparty's own close at its price; its note applied, a payer that would call R refused first.
            let (note, e2, _) = end(&w, pos, KIND_POSITION_CLOSE, SIDE_A, prices[i], m + 1);
            let leg = pos.s.x.legs[0];
            let model = kpf_protocol::either::apply(&rl.s, &note.s, std::slice::from_ref(&leg), note.value as i64).unwrap();
            assert_eq!((model.paid, model.reserve.called), (e2.note.asked, 0), "a healthy reserve pays whole");
            if e2.note.asked > 0 {
                let forged = Applied { reserve: Reserve { held: model.reserve.held + e2.note.asked, owed: rl.s.owed + e2.note.asked, basis: model.reserve.basis + e2.note.asked, called: CALLED, ..model.reserve }, paid: 0, to_key: 0, claim: Some((EitherNote { sid: rl.s.sid, root: NONE, side: 0, payee: NONE, key: note.s.key, asked: e2.note.asked }, NOTE_MIN)), ..model.clone() };
                let f = coin(&w.f, m + 3);
                let b = eb::apply_behind_as(&w.lib, &rl, &note, &[leg], &forged, &w.script("KpfResApplyLeftBilateral"), w.payer(&w.f, &f)).unwrap();
                refused_at("a payer that calls a reserve that can pay", &b, &w.keys, 1);
            }
            let (s2, a) = apply(&w, &rl, &note, Some(&leg), m + 4);
            assert_eq!((a.paid, a.reserve.called), (e2.note.asked, 0));
            rl = find(&w, &s2, &a.reserve.hash(), a.reserve, 6_900);
        }
        empty(&rl.s);
        assert_eq!((rl.s.called, rl.s.owed), (0, 0), "book {book}: never called, owing nothing");
    }
}

// ---------------------------------------------------------------- legs of several markets

/// The match of `long` and `short` of the terms `tpl`, each reserve behind taking the leg in its row `row`: run.
#[allow(clippy::too_many_arguments)]
fn enter_in(w: &W, tpl: &BilateralTerms, long: &OLive<EitherOrder>, short: &OLive<EitherOrder>, a: Option<&Opened>, b: Option<&Opened>, row: usize, n: i64, x: i64) -> Entered {
    let (t1, t2) = w.takes();
    let ba = a.map(|o| Behind { reserve: &o.r, seed: o.seed, row, take: &t1 });
    let bb = b.map(|o| Behind { reserve: &o.r, seed: o.seed, row, take: if a.is_some() { &t2 } else { &t1 } });
    let f = coin(&w.f, 41);
    let (bt, mb) = eb::match_behind(&w.lib, tpl, long, short, ba.as_ref(), bb.as_ref(), &w.script("KpfOrderMatchBehind"), n, x, w.payer(&w.f, &f)).expect("a match");
    let sg = ok("a match", &bt, &w.keys);
    w.note_stack("KpfOrderMatchBehind", &sg, 2);
    let pos = find(w, &sg, &mb.m.position.hash(), mb.m.position.clone(), 6_000);
    let ra = mb.a.map(|r| find(w, &sg, &r.hash(), r, 6_000));
    let rb = mb.b.map(|r| find(w, &sg, &r.hash(), r, 6_000));
    Entered { pos, ra, rb, sg }
}

/// Legs of several markets in one position of this form (docs/DESIGN-RESERVE-EITHER-SIDE.md, "Legs of several
/// markets"), two markets of one committee. A behind its reserve against B in the position, a position in each market
/// from orders that both carry the mark (an order without it makes a position without it): A's reserve keeps each
/// market in its own row. The two are merged across markets; a position without the mark is not merged with them.
/// B's close at a price a market is answered RIGHT and applied, and its note leaves both rows by the payer of several
/// legs. A second reserve, C's, behind two markets merged: B's close at a price a market asks more than it holds, and
/// its note, leaving both of C's rows, calls it, a claim.
#[test]
fn legs_of_several_markets() {
    let w = world();
    let n = 10 * SC;
    let m2 = CMarket::testnet(w.cid.as_bytes(), [0xc1; 32]);
    let t2 = BilateralTerms { market: m2.id(), price_max: m2.p.price_max, ..w.tpl() };
    let marked = |o: EitherOrder| EitherOrder { direction: o.direction + 10, ..o };
    let in2 = |o: EitherOrder| EitherOrder { tpl: known(t2.bytes()), ..o };
    let mut r = open(&w, &w.a, 300 * KAS, 9_400);
    // The first market: A long 10 at 10 behind its reserve, B short in the position with 60 KAS.
    let long = place(&w, &marked(order(&w, &w.a, Some(&r), 1, n, P10, 0, false)), 9_401);
    let short = place(&w, &marked(order(&w, &w.b, None, 2, n, P10, 60 * KAS, true)), 9_402);
    let e1 = enter(&w, &long, &short, Some(&r), None, n, P10);
    assert_eq!(e1.pos.s.x.count % 10_000, 1_001, "both orders marked: the position carries the mark");
    r = Opened { r: e1.ra.clone().unwrap(), seed: r.seed };
    // The second market: B long 5 at 20 in the position with 40 KAS, A short behind the same reserve, in its second row.
    let long = place(&w, &marked(in2(order(&w, &w.b, None, 1, n / 2, 2 * P10, 40 * KAS, true))), 9_403);
    let short = place(&w, &marked(in2(order(&w, &w.a, Some(&r), 2, n / 2, 2 * P10, 0, false))), 9_404);
    let e2 = enter_in(&w, &t2, &long, &short, None, Some(&r), 1, n / 2, 2 * P10);
    r = Opened { r: e2.rb.clone().unwrap(), seed: r.seed };
    assert_eq!((r.r.s.rows[0].gross, r.r.s.rows[1].gross), (n, n / 2), "each market in its own row of A's reserve");
    // An order without the mark makes a position without it, which no merge joins to another market.
    let plenty = i64::MAX / 4;
    let ul = in2(order(&w, &w.b, None, 1, n / 2, 2 * P10, 40 * KAS, true));
    let us = marked(in2(order(&w, &w.a, Some(&r), 2, n / 2, 2 * P10, 0, false)));
    let m3 = either_match(&t2, &ul, plenty, &us, plenty, n / 2, 2 * P10).expect("a match").position;
    assert_eq!(m3.x.count % 10_000, 1, "one order unmarked: the position unmarked");
    assert!(Either::merged(&e1.pos.s, e1.pos.value as i64, 6_000, &m3, m3.pot(), 6_000, 6_000, By::Nobody).is_err(), "an unmarked position is not merged with a marked one");
    // The merge across markets, by nobody: A long 10 at 10 in the first market and short 5 at 20 in the second.
    let f = coin(&w.f, 9_410);
    let (b, m) = eb::merge_behind(&w.lib, &e1.pos, &e2.pos, &w.script("KpfBiMergeBehind"), By::Nobody, w.payer(&w.f, &f)).expect("a merge across markets");
    let sg = ok("two markets merged", &b, &w.keys);
    w.note_stack("KpfBiMergeBehind", &sg, 1);
    assert_eq!(m.x.count % 10_000, 1_002, "two legs, the mark kept");
    let pos = find(&w, &sg, &m.hash(), m, 6_000);
    // B closes at 12 KAS in the first market and 18 in the second: A gains 20 and 10.
    let prices = [P10 * 12 / 10, P10 * 18 / 10];
    let fb = coin(&w.b, 9_411);
    let (b, st, tk, en) = end_built(&w.lib, &pos, &w.script(pos.s.named("KpfBiStateBehind")), KIND_POSITION_CLOSE, SIDE_B, &prices, T0, w.payer(&w.b, &fb)).expect("a close at a price a market");
    let sg = ok("a close of two markets", &b, &w.keys);
    w.note_stack(pos.s.named("KpfBiStateBehind"), &sg, 1);
    assert!(pos.s.bound(KIND_POSITION_CLOSE, SIDE_B, T0).end_right(KIND_POSITION_CLOSE, &tk, &st.stater_key, &st.outs, st.held), "the end the rule writes at a price a market");
    assert_eq!(en.note.asked, 0, "A wins: its note asks nothing");
    let live = nth(&sg, 0, st, LANDED);
    let f = coin(&w.f, 9_412);
    let sa = ok("the close applied", &tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.f, &f)).expect("applied"), &w.keys);
    let note = find(&w, &sa, &en.note.hash(), en.note, 6_600);
    let held = r.r.s.held;
    let (_, ap) = apply_legs(&w, &r.r, &note, &pos.s.x.legs, 9_413);
    empty(&ap.reserve);
    assert_eq!(ap.reserve.held, held + 30 * KAS + BEHIND_LEAST - NOTE_MIN, "B's loss in both markets, into A's reserve");
    // C's reserve behind two markets, merged, called at 12 KAS in the first market and 25 in the second.
    let mut c = open(&w, &w.c, 30 * KAS, 9_420);
    let long = place(&w, &marked(order(&w, &w.b, None, 1, n, P10, 30 * KAS, true)), 9_421);
    let short = place(&w, &marked(order(&w, &w.c, Some(&c), 2, n, P10, 0, false)), 9_422);
    let c1 = enter(&w, &long, &short, None, Some(&c), n, P10);
    c = Opened { r: c1.rb.clone().unwrap(), seed: c.seed };
    let long = place(&w, &marked(in2(order(&w, &w.b, None, 1, n / 2, 2 * P10, 30 * KAS, true))), 9_423);
    let short = place(&w, &marked(in2(order(&w, &w.c, Some(&c), 2, n / 2, 2 * P10, 0, false))), 9_424);
    let c2 = enter_in(&w, &t2, &long, &short, None, Some(&c), 1, n / 2, 2 * P10);
    c = Opened { r: c2.rb.clone().unwrap(), seed: c.seed };
    let f = coin(&w.f, 9_425);
    let (b, m) = eb::merge_behind(&w.lib, &c1.pos, &c2.pos, &w.script("KpfBiMergeBehind"), By::Nobody, w.payer(&w.f, &f)).expect("a merge across markets");
    let sg = ok("C's two markets merged", &b, &w.keys);
    let cpos = find(&w, &sg, &m.hash(), m, 6_000);
    // B closes at 12 KAS in the first market and 25 in the second, by its own key: its gain of 45 KAS is more than C's
    // reserve holds, so the note calls it, its legs' floors (5 KAS each) paid first (rebuild D; nothing before).
    let call_at = [P10 * 12 / 10, P10 * 25 / 10];
    let fb = coin(&w.b, 9_432);
    let (b, st, tk, e) = end_built(&w.lib, &cpos, &w.script(cpos.s.named("KpfBiStateBehind")), KIND_POSITION_CLOSE, SIDE_A, &call_at, T0, w.payer(&w.b, &fb)).expect("B's close at a price a market");
    let g = cpos.s.x.trace_without_at(&call_at, 0, T0).last().unwrap().gain;
    assert_eq!(e, cpos.s.end_of_gain(g, 0).unwrap(), "the end at each market's price");
    assert_eq!(e.note.asked, 45 * KAS, "B's gain: 20 KAS in the first market and 25 in the second");
    assert!(cpos.s.bound(KIND_POSITION_CLOSE, SIDE_A, T0).end_right(KIND_POSITION_CLOSE, &tk, &st.stater_key, &st.outs, st.held));
    let sg = ok("B's close of two markets", &b, &w.keys);
    let live = nth(&sg, 0, st, LANDED);
    let f = coin(&w.f, 9_433);
    let sa = ok("the close applied", &tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.f, &f)).expect("applied"), &w.keys);
    let note = find(&w, &sa, &e.note.hash(), e.note, 6_800);
    let (_, ap) = apply_legs(&w, &c.r, &note, &cpos.s.x.legs, 9_434);
    empty(&ap.reserve);
    assert!(ap.paid == 10 * KAS && ap.reserve.called == CALLED && ap.claim.is_some_and(|(cl, _)| cl.asked == 35 * KAS), "the note C's reserve cannot pay calls it: its legs' floors paid first, the rest a claim");
}
