//! Helpers of review A24H: a world of the 249 form at the engine, those of `auditA24C_reserves.rs` (`either_engine.rs`).

pub use std::cell::RefCell;
pub use std::collections::BTreeMap;

pub use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint, UtxoEntry};
pub use kaspa_consensus_core::Hash;
pub use kpf_protocol::bilateral::*;
pub use kpf_protocol::bilateral_build::{self as tb, code_of};
pub use kpf_protocol::cite;
pub use kpf_protocol::cmarket::CMarket;
pub use kpf_protocol::committee::{blake2b, sign_price, Attestation, CommitteeParams, EpochTable, Member, SignedPrice, EMPTY_TABLE};
pub use kpf_protocol::cross::{XTerms, SIDE_A, SIDE_B};
pub use kpf_protocol::either::*;
pub use kpf_protocol::either_build::{self as eb, Behind};
pub use kpf_protocol::oracle_build::{OBuilt, OLive, OPlan, OSigned};
pub use kpf_protocol::reserve::Reserve;
pub use kpf_protocol::thin_build::{self as thb, hash_spk, Anchor, Cited, LibScript, Payer};
pub use kpf_protocol::tx::{iv, Arg, KeySet, KeyUtxo, MIN_FEE_RATE};
pub use secp256k1::{Keypair, Secp256k1, SecretKey};

pub const KAS: i64 = 100_000_000;
pub const SC: i64 = 100_000_000;
/// 10 KAS a unit.
pub const P10: i64 = 1_000_000_000;
/// The time the statements price at (the price notes' time).
pub const T0: i64 = 6_500;
/// Where a statement lands, and a dispute of it.
pub const LANDED: u64 = 6_510;
pub const DISPUTED: u64 = 6_520;

pub fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
pub fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
pub fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x7e;
    TransactionOutpoint { transaction_id: TransactionId::from_bytes(b), index: 0 }
}
pub fn fund_at(key: [u8; 32], n: u32, daa: u64) -> KeyUtxo {
    KeyUtxo { outpoint: op(10_000 + n), amount: 1_000 * KAS as u64, daa, key }
}
pub fn coin(who: &Keypair, n: u32) -> Vec<KeyUtxo> {
    vec![fund_at(xk(who), n, 6_000)]
}
pub fn terms() -> XTerms {
    XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 }
}

pub struct W {
    pub a: Keypair,
    pub b: Keypair,
    pub c: Keypair,
    pub f: Keypair,
    pub w: Keypair,
    pub members: [Keypair; 3],
    pub keys: KeySet,
    pub lib: [u8; 32],
    pub scripts: Vec<LibScript>,
    pub oid: Hash,
    pub cid: Hash,
    pub market: CMarket,
    pub table: OLive<EpochTable>,
    pub chain: RefCell<Vec<(Hash, Hash)>>,
    /// The deepest stack each script asked, over the runs of a test.
    pub most: RefCell<BTreeMap<&'static str, usize>>,
}

impl W {
    pub fn script(&self, name: &str) -> LibScript {
        kpf_protocol::split::any(&self.scripts, name).unwrap_or_else(|| panic!("{name}"))
    }
    /// The two copies of the take.
    pub fn takes(&self) -> (LibScript, LibScript) {
        let v: Vec<&LibScript> = self.scripts.iter().filter(|s| s.s == "KpfResTakeLeg").collect();
        assert_eq!(v.len(), 2, "the library holds two copies of KpfResTakeLeg");
        (v[0].clone(), v[1].clone())
    }
    pub fn payer<'a>(&self, who: &Keypair, funds: &'a [KeyUtxo]) -> Payer<'a> {
        Payer { funds, change_to: xk(who), rate: MIN_FEE_RATE }
    }
    pub fn tpl(&self) -> BilateralTerms {
        BilateralTerms { t: terms(), market: self.market.id(), committee: self.market.committee_id, scale: SC, price_max: self.market.p.price_max, dispute_period: 600, bond_bps: 1_000 }
    }
    pub fn who_of(&self, key: &[u8; 32]) -> &Keypair {
        [&self.a, &self.b, &self.c, &self.f, &self.w].into_iter().find(|k| xk(k) == *key).expect("a key of the world")
    }
    pub fn note_stack(&self, name: &'static str, sg: &OSigned, i: usize) {
        let (failed, d) = deepest(sg, i);
        assert!(!failed && d < 244, "{name}: {d}");
        let mut m = self.most.borrow_mut();
        let e = m.entry(name).or_insert(0);
        *e = (*e).max(d);
    }
    /// The committee's price of the market for `T0`, written as a note and accepted by a chain block: its citation.
    pub fn cited(&self, price: i64) -> Cited {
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

pub fn world() -> W {
    world_of(&tb::bilateral_lib_names())
}

/// The world on a test's library that holds the 171 family's scripts beside the live ones (`fixtures::names_with_left`).
pub fn world_before() -> W {
    world_of(&kpf_protocol::fixtures::names_with_left())
}

pub fn world_of(names: &[&'static str]) -> W {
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

pub fn nth<T>(sg: &OSigned, i: usize, s: T, daa: u64) -> OLive<T> {
    let o = &sg.tx.outputs[i];
    OLive { s, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: i as u32 }, daa }
}
/// The output of `sg` that is the object of the state `h`.
pub fn find<T: 'static>(w: &W, sg: &OSigned, h: &[u8; 32], s: T, daa: u64) -> OLive<T> {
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
pub fn saw<T: 'static>(o: &OLive<T>) {
    if let Some(r) = (o as &dyn std::any::Any).downcast_ref::<OLive<Reserve>>() {
        SEEN.with(|m| m.borrow_mut().insert(r.s.sid, r.clone()));
    }
}
/// The reserve of id `sid` as a helper last wrote it.
pub fn seen(sid: &[u8; 32]) -> Option<OLive<Reserve>> {
    SEEN.with(|m| m.borrow().get(sid).cloned())
}
/// `Either::ends_by`, showing the note's reserve as last written where the end must (review IR5-3).
pub fn ends_seen(pos: &Either, kind: i64, side: i64, a: &[i64], t0: i64, held: i64) -> kpf_protocol::error::Result<(Statement, PosWithdraw, EitherEnd)> {
    match pos.end_shows(kind, side, a, t0, held).and_then(|ns| seen(&pos.sid_of(ns))) {
        Some(r) => pos.ends_by_shown(kind, side, a, t0, held, &r.s),
        None => pos.ends_by(kind, side, a, t0, held),
    }
}
/// `either_build::end_behind_at`, showing the note's reserve as last written where the end must (review IR5-3).
#[allow(clippy::too_many_arguments)]
pub fn end_built(lib: &[u8; 32], pos: &OLive<Either>, script: &LibScript, kind: i64, side: i64, a: &[i64], t0: i64, p: Payer) -> kpf_protocol::error::Result<(OBuilt, Statement, PosWithdraw, EitherEnd)> {
    match pos.s.end_shows(kind, side, a, t0, pos.value as i64).and_then(|ns| seen(&pos.s.sid_of(ns))) {
        Some(r) => eb::end_behind_shown(lib, pos, &r, script, kind, side, a, t0, p),
        None => eb::end_behind_at(lib, pos, script, kind, side, a, t0, p),
    }
}
/// `either_build::end_behind` (every leg at `a`), as `end_built`.
#[allow(clippy::too_many_arguments)]
pub fn end_built1(lib: &[u8; 32], pos: &OLive<Either>, script: &LibScript, kind: i64, side: i64, a: i64, t0: i64, p: Payer) -> kpf_protocol::error::Result<(OBuilt, Statement, PosWithdraw, EitherEnd)> {
    end_built(lib, pos, script, kind, side, &vec![a; pos.s.x.legs.len()], t0, p)
}

#[derive(Debug)]
pub enum No {
    Builder(String),
    Engine(Vec<usize>, #[allow(dead_code)] Vec<String>),
}
pub fn run(b: &OBuilt, keys: &KeySet) -> Result<OSigned, No> {
    let sg = b.sign(keys).map_err(|e| No::Builder(e.to_string()))?;
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    if v.is_ok() {
        Ok(sg)
    } else {
        Err(No::Engine((0..sg.tx.inputs.len()).filter(|i| !v.input_ok(*i)).collect(), v.tx_errors.clone()))
    }
}
pub fn ok(what: &str, b: &OBuilt, keys: &KeySet) -> OSigned {
    // (Every other part of its source refuses what this one takes: docs/DESIGN-SPLIT.md, decision 267.)
    b.refused_by_other_parts(keys).unwrap_or_else(|e| panic!("{what}: {e}"));
    run(b, keys).unwrap_or_else(|e| panic!("{what}: {e:?}"))
}
/// The engine refuses it, at input `i` among others.
pub fn refused_at(what: &str, b: &OBuilt, keys: &KeySet, i: usize) {
    match run(b, keys) {
        Err(No::Engine(inputs, _)) => assert!(inputs.contains(&i), "{what}: refused at {inputs:?}, not at {i}"),
        Err(No::Builder(m)) => panic!("{what}: the builder, not the engine, refused it: {m}"),
        Ok(_) => panic!("{what}: ACCEPTED"),
    }
}
pub fn with_arg(b: &OBuilt, input: usize, i: usize, a: Arg) -> OBuilt {
    let mut c = b.clone();
    match &mut c.plans[input] {
        OPlan::Contract { args, .. } => args[i] = a,
        _ => panic!("input {input} is not a script"),
    }
    c
}
/// Input `i`, an object, made the object of the state `h` (a test's forgery).
pub fn set_object(w: &W, b: &OBuilt, i: usize, h: &[u8; 32]) -> OBuilt {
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
pub fn merged_births(a: &Bilateral, b: &Bilateral) -> [Birth; 2] {
    let o = if (b.a_key, b.b_key) == (a.a_key, a.b_key) { b.clone() } else { Bilateral { birth: [b.birth[1], b.birth[0]], a_cooldown: b.b_cooldown, b_cooldown: b.a_cooldown, ..b.clone() } };
    [if o.a_cooldown > a.a_cooldown { o.birth[0] } else { a.birth[0] }, if o.b_cooldown > a.b_cooldown { o.birth[1] } else { a.birth[1] }]
}

pub fn set_out(w: &W, b: &OBuilt, i: usize, h: &[u8; 32]) -> OBuilt {
    let mut c = b.clone();
    c.tx.outputs[i].script_public_key = hash_spk(&w.lib, h);
    c
}

pub fn push_in(w: &W, b: &OBuilt, h: &[u8; 32], value: u64, n: u32, l: i64, k: i64) -> OBuilt {
    let mut c = b.clone();
    let redeem = kpf_protocol::thin_artifacts::kit().object(&w.lib, h);
    let spk = kaspa_txscript::pay_to_script_hash_script(&redeem);
    c.tx.inputs.push(kaspa_consensus_core::tx::TransactionInput::new_with_compute_budget(op(n), vec![], 0, 0));
    c.entries.push(UtxoEntry::new(value, spk, 6_000, false, Some(w.oid)));
    c.plans.push(OPlan::Contract { which: kpf_protocol::oracle_build::OWhich::T("KpfObject"), redeem, entry: "go", args: vec![iv(l), iv(k)] });
    c.input_labels.push("an object more".into());
    c
}
pub fn push(b: &[u8]) -> Vec<u8> {
    kpf_protocol::tx::push_data(b)
}
/// Input `i` of a signed transaction with the push of `from` in its signature script made a push of `to`: whether it fails.
pub fn swapped_fails(sg: &OSigned, i: usize, from: &[u8], to: &[u8]) -> bool {
    let mut sg = sg.clone();
    let s = sg.tx.inputs[i].signature_script.clone();
    let pf = push(from);
    let at = s.windows(pf.len()).position(|x| x == &pf[..]).expect("the argument's push is in the signature script");
    sg.tx.inputs[i].signature_script = [&s[..at], &push(to)[..], &s[at + pf.len()..]].concat();
    !kpf_protocol::verify::verify(&sg.tx, &sg.entries).input_ok(i)
}

#[derive(Default)]
pub struct Log {
    pub part: Vec<u8>,
    pub deepest: usize,
    pub n: usize,
    pub at: (usize, String),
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
pub fn deepest(sg: &OSigned, i: usize) -> (bool, usize) {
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

pub struct Opened {
    pub r: OLive<Reserve>,
    pub seed: [u8; 32],
}

pub fn open(w: &W, owner: &Keypair, held: i64, n: u32) -> Opened {
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let f = coin(owner, n);
    let (b, r) = eb::reserve_open_bilateral(&w.lib, &anchor, &w.script("KpfResOpenBilateral"), terms(), w.tpl().committee, xk(owner), held, 1_000, w.payer(owner, &f)).expect("an opening");
    let sg = ok("a reserve opened", &b, &w.keys);
    w.note_stack("KpfResOpenBilateral", &sg, 1);
    Opened { r: find(w, &sg, &r.hash(), r, 6_000), seed: thb::reserve_seed(&anchor) }
}

#[allow(clippy::too_many_arguments)]
pub fn order(w: &W, owner: &Keypair, r: Option<&Opened>, way: i64, units: i64, limit: i64, margin: i64, takes: bool) -> EitherOrder {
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
pub fn known(b: Vec<u8>) -> [u8; 32] {
    let h = kpf_protocol::committee::blake2b(&b);
    TERMS.with(|m| m.borrow_mut().insert(h, b));
    h
}
/// The terms of the hash `h`, whole where this file made them.
pub fn shown(h: &[u8; 32]) -> Vec<u8> {
    TERMS.with(|m| m.borrow().get(h).cloned()).unwrap_or_else(|| h.to_vec())
}

pub fn place(w: &W, o: &EitherOrder, n: u32) -> OLive<EitherOrder> {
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
pub fn match_built(w: &W, long: &OLive<EitherOrder>, short: &OLive<EitherOrder>, a: Option<&Opened>, b: Option<&Opened>, n: i64, x: i64) -> (OBuilt, eb::MatchedBehind) {
    let (t1, t2) = w.takes();
    let ba = a.map(|o| Behind { reserve: &o.r, seed: o.seed, row: 0, take: &t1 });
    let bb = b.map(|o| Behind { reserve: &o.r, seed: o.seed, row: 0, take: if a.is_some() { &t2 } else { &t1 } });
    let f = coin(&w.f, 40);
    eb::match_behind(&w.lib, &w.tpl(), long, short, ba.as_ref(), bb.as_ref(), &w.script("KpfOrderMatchBehind"), n, x, w.payer(&w.f, &f)).expect("a match")
}

pub struct Entered {
    pub pos: OLive<Either>,
    pub ra: Option<OLive<Reserve>>,
    pub rb: Option<OLive<Reserve>>,
    pub sg: OSigned,
}

#[allow(clippy::too_many_arguments)]
pub fn enter(w: &W, long: &OLive<EitherOrder>, short: &OLive<EitherOrder>, a: Option<&Opened>, b: Option<&Opened>, n: i64, x: i64) -> Entered {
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
pub fn end(w: &W, pos: &OLive<Either>, kind: i64, side: i64, p: i64, n: u32) -> (OLive<EitherNote>, EitherEnd, OSigned) {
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

pub fn apply(w: &W, r: &OLive<Reserve>, note: &OLive<EitherNote>, leg: Option<&kpf_protocol::cross::XLeg>, n: u32) -> (OSigned, Applied) {
    let f = coin(&w.f, n);
    let legs: Vec<kpf_protocol::cross::XLeg> = leg.into_iter().copied().collect();
    let (b, a) = eb::apply_behind(&w.lib, r, note, &legs, &w.script(eb::payer_of(legs.len())), w.payer(&w.f, &f)).expect("a note applied");
    let sg = ok("a note applied", &b, &w.keys);
    w.note_stack(eb::payer_of(legs.len()), &sg, 1);
    (sg, a)
}

/// A note of its legs applied by the payer of their number.
pub fn apply_legs(w: &W, r: &OLive<Reserve>, note: &OLive<EitherNote>, legs: &[kpf_protocol::cross::XLeg], n: u32) -> (OSigned, Applied) {
    let f = coin(&w.f, n);
    let (b, a) = eb::apply_behind(&w.lib, r, note, legs, &w.script(eb::payer_of(legs.len())), w.payer(&w.f, &f)).expect("a note applied");
    let sg = ok("a note of its legs applied", &b, &w.keys);
    w.note_stack(eb::payer_of(legs.len()), &sg, 1);
    (sg, a)
}

/// Every row empty; the basis what the reserve still owes its claims (nothing where it owes none).
pub fn empty(r: &Reserve) {
    assert!(r.rows.iter().all(|x| x.net == 0 && x.gross == 0), "every row of the reserve is empty");
    assert_eq!((r.basis, r.gross_sum()), (r.owed - r.claims.paid1 - r.claims.paid2, 0));
}


// ---------------------------------------------------------------- the audit's own

pub fn at<T>(mut o: OLive<T>, daa: u64) -> OLive<T> {
    o.daa = daa;
    o
}
pub fn paid(sg: &OSigned, key: &[u8; 32]) -> i64 {
    sg.tx.outputs.iter().filter(|o| o.script_public_key == kpf_protocol::tx::p2pk_spk(key)).map(|o| o.value as i64).sum()
}
pub fn ticket(w: &W, pos: &OLive<Either>, side: i64, lo: i64, keep: i64, fee: i64, value: i64, n: u32) -> OLive<kpf_protocol::exit::ExitNote> {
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
pub fn enter_in(w: &W, tpl: &BilateralTerms, long: &OLive<EitherOrder>, short: &OLive<EitherOrder>, a: Option<&Opened>, b: Option<&Opened>, row: usize, n: i64, x: i64) -> Entered {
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
