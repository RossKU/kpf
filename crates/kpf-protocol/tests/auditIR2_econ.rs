//! Review IR2 at the engine: the main claims of docs/ECONOMICS-AS-BUILT.md ("0. The answer first" and Part 3), written
//! by reading and arithmetic alone, run here as real transactions through the rusty-kaspa engine by the builders of
//! `either_build`, `bilateral_build` and `thin_build`, as `either_engine.rs` runs them. The harness is
//! `auditT42_either.rs`'s (the committee's note and its citation) with `auditIR1_call.rs`'s steps.
//!
//! A test `ir2_<n>_...` measures claim n. It PASSES WHEN THE CLAIM HOLDS as the economics page says it, and prints the
//! numbers it measured (`cargo test ... -- --nocapture`); where the engine says otherwise, the test asserts what the engine
//! does and says so. Nothing here is a fault of a script by itself: these are the economics of the rules as built.
//!
//! Rebuild B (docs/DESIGN-IR-CORRECTIONS.md, "As built") turned claims 2 and 5: `ir2_2_..._refused_at_the_least` (E2: the
//! bond takes what the note asks of a reserve not the stater's, at twice the bond rate) and `ir2_5_..._refused` (E5: a
//! one-sided price check); `e2_an_honest_winner_posts_the_larger_bond_and_has_it_back` is E2's honest path. Rebuild C
//! ("As built, rebuild C") turned claim 4: `ir2_4_first_come_refused_one_share_from_the_first_note` (E4 (4b): a reserve is
//! called by a note's own move on its row). Rebuild D (docs/DESIGN-RESERVE-SOUND.md, "As built, rebuild D") turned
//! claim 3: `ir2_3_...` shows the honest side paid at least its floor whatever the owner does (A 30 where the owner's
//! colluder took 10 at 20, 5.08 at the owner's worst, against 1.6 as built), and kept claim 4 at 9.43 KAS a side, its floor
//! paid at once and the rest by floor weight. Claim 1 still holds, with E2's bonds.
//!
//! The positions are the page's references: P249-1 (side A in the position with 10 KAS, long 10 at 10; side B behind its
//! reserve R of 100 KAS; counter margins 5 KAS; either side's base bond 1 KAS) and P183 (both in the position, 10 KAS a side;
//! bond 2 KAS).

use std::cell::RefCell;

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_build::{self as tb};
use kpf_protocol::cite;
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::{blake2b, sign_price, Attestation, CommitteeParams, EpochTable, Member, SignedPrice, EMPTY_TABLE};
use kpf_protocol::cross::{XLeg, XTerms, SIDE_A, SIDE_B};
use kpf_protocol::either::*;
use kpf_protocol::either_build::{self as eb, Behind};
use kpf_protocol::oracle_build::{OBuilt, OLive, OSigned};
use kpf_protocol::reserve::Reserve;
use kpf_protocol::thin::{favours_up, price_right_at, price_right_sided, ORACLE_FEE};
use kpf_protocol::thin_build::{self as thb, hash_spk, Anchor, Cited, LibScript, Payer};
use kpf_protocol::tx::{p2pk_spk, KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

mod stack;

const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
/// 10 KAS a unit: the committee's price of `T0` in every test.
const P10: i64 = 1_000_000_000;
/// 11.5 KAS a unit (15 % above 10).
const P11_5: i64 = 1_150_000_000;
/// 13 KAS a unit.
const P13: i64 = 1_300_000_000;
/// 20 KAS a unit.
const P20: i64 = 2_000_000_000;
const T0: i64 = 6_500;
/// A later grid time, at which the market has moved.
const T1: i64 = 7_000;
const CID: [u8; 32] = [0x53; 32];
const NOTE_LEAST: i64 = 20_000_000;

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x4b;
    TransactionOutpoint { transaction_id: TransactionId::from_bytes(b), index: 0 }
}
fn fund_at(key: [u8; 32], n: u32, daa: u64) -> KeyUtxo {
    KeyUtxo { outpoint: op(10_000 + n), amount: 1_000 * KAS as u64, daa, key }
}
fn coin(who: &Keypair, n: u32) -> Vec<KeyUtxo> {
    vec![fund_at(xk(who), n, 6_000)]
}
fn coin_of(who: &Keypair, n: u32, amount: i64) -> Vec<KeyUtxo> {
    vec![KeyUtxo { amount: amount as u64, ..fund_at(xk(who), n, 6_000) }]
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
    /// Ten more participants, the counterparties of claim 4.
    cp: Vec<Keypair>,
    keys: KeySet,
    lib: [u8; 32],
    scripts: Vec<LibScript>,
    oid: Hash,
    market: CMarket,
    members: [Keypair; 3],
    table: OLive<EpochTable>,
    chain: RefCell<Vec<(Hash, Hash)>>,
}

impl W {
    fn script(&self, name: &str) -> LibScript {
        self.scripts.iter().find(|s| s.s == name).cloned().unwrap_or_else(|| panic!("{name}"))
    }
    fn takes(&self) -> (LibScript, LibScript) {
        let v: Vec<&LibScript> = self.scripts.iter().filter(|s| s.s == "KpfResTakeLeg").collect();
        (v[0].clone(), v[1].clone())
    }
    fn payer<'a>(&self, who: &Keypair, funds: &'a [KeyUtxo]) -> Payer<'a> {
        Payer { funds, change_to: xk(who), rate: MIN_FEE_RATE }
    }
    fn tpl(&self) -> BilateralTerms {
        BilateralTerms { t: terms(), market: self.market.id(), committee: self.market.committee_id, scale: SC, price_max: self.market.p.price_max, dispute_period: 600, bond_bps: 1_000 }
    }
    fn who_of(&self, key: &[u8; 32]) -> &Keypair {
        [&self.a, &self.b, &self.c, &self.f, &self.w].into_iter().chain(self.cp.iter()).find(|k| xk(k) == *key).expect("a key of the world")
    }
    /// The committee's price of the market for `T0`, written as a note and accepted by a chain block: its citation
    /// (`auditT42_either.rs`'s).
    fn cited(&self, price: i64) -> Cited {
        let market = self.market.id();
        let cid = Hash::from_bytes(CID);
        let signed: Vec<SignedPrice> = self.members.iter().map(|k| sign_price(k, &cid.as_bytes(), &market, T0, price)).collect();
        let att = Attestation::collect(&self.table.s, &cid.as_bytes(), &market, T0, &signed).expect("a quorum");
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

fn world() -> W {
    let (a, b, c, f, w) = (kp(1), kp(2), kp(3), kp(9), kp(5));
    let cp: Vec<Keypair> = (21..31u8).map(kp).collect();
    let members = [kp(101), kp(102), kp(103)];
    let mut keys = KeySet::new();
    for k in [&a, &b, &c, &f, &w].into_iter().chain(cp.iter()) {
        keys.add_keypair(*k);
    }
    let cid = Hash::from_bytes(CID);
    let market = CMarket::testnet(cid.as_bytes(), [0xc0; 32]);
    let rp = CommitteeParams::testnet();
    let mut table = EMPTY_TABLE;
    for (i, wt) in [30i64, 22, 15].iter().enumerate() {
        table[i] = Member { key: xk(&members[i]), weight: wt * KAS };
    }
    let table = OLive { s: EpochTable { members: table, total: 67 * KAS, from: 6_000, until: 9_000, quorum_bps: rp.quorum_bps, spread_bps: rp.spread_bps, pay: [0; 32] }, value: KAS as u64, id: Some(cid), op: op(20), daa: 6_000 };
    let funds = vec![KeyUtxo { amount: 2_000 * KAS as u64, ..fund_at(xk(&f), 1, 6_000) }];
    let (g, lib) = eb::either_lib_genesis(1, 11 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = eb::either_lib_scripts(&gs.tx, 6_000);
    W { a, b, c, f, w, cp, keys, lib, scripts, oid: Hash::from_bytes([0x52; 32]), market, members, table, chain: RefCell::new(vec![]) }
}

fn nth<T>(sg: &OSigned, i: usize, s: T, daa: u64) -> OLive<T> {
    let o = &sg.tx.outputs[i];
    OLive { s, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: i as u32 }, daa }
}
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
fn writes(w: &W, sg: &OSigned, h: &[u8; 32]) -> bool {
    let spk = hash_spk(&w.lib, h);
    sg.tx.outputs.iter().any(|o| o.script_public_key == spk)
}
fn ok(what: &str, b: &OBuilt, keys: &KeySet) -> OSigned {
    let sg = b.sign(keys).unwrap_or_else(|e| panic!("{what}: the builder: {e}"));
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    assert!(v.is_ok(), "{what}: refused at {:?}", (0..sg.tx.inputs.len()).filter(|i| !v.input_ok(*i)).collect::<Vec<_>>());
    sg
}
/// The engine refuses it, at input `i` among others.
fn refused(what: &str, b: &OBuilt, keys: &KeySet, i: usize) {
    let sg = b.sign(keys).unwrap_or_else(|e| panic!("{what}: the builder: {e}"));
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    assert!(!v.input_ok(i), "{what}: ACCEPTED");
}
/// What the transaction pays to `key`.
fn paid_to(sg: &OSigned, key: &[u8; 32]) -> i64 {
    sg.tx.outputs.iter().filter(|o| o.script_public_key == p2pk_spk(key)).map(|o| o.value as i64).sum()
}
/// What `who` put into the transaction from its own coins, less what came back to its key there.
fn spent(sg: &OSigned, who: &Keypair) -> i64 {
    let spk = p2pk_spk(&xk(who));
    let put: i64 = sg.entries.iter().filter(|e| e.script_public_key == spk).map(|e| e.amount as i64).sum();
    put - paid_to(sg, &xk(who))
}
/// The transaction's fee to the network: what its inputs hold less what its outputs hold.
fn fee_of(sg: &OSigned) -> i64 {
    sg.entries.iter().map(|e| e.amount as i64).sum::<i64>() - sg.tx.outputs.iter().map(|o| o.value as i64).sum::<i64>()
}
fn kas(s: i64) -> String {
    format!("{:.8}", s as f64 / KAS as f64)
}

// ---------------------------------------------------------------- the steps

#[derive(Clone)]
struct Opened {
    r: OLive<Reserve>,
    seed: [u8; 32],
}

fn open_with(w: &W, owner: &Keypair, held: i64, n: u32, fund: i64) -> Opened {
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let f = coin_of(owner, n, fund);
    let (b, r) = eb::reserve_open_bilateral(&w.lib, &anchor, &w.script("KpfResOpenBilateral"), terms(), w.tpl().committee, xk(owner), held, 1_000, w.payer(owner, &f)).expect("an opening");
    let sg = ok("a reserve opened", &b, &w.keys);
    Opened { r: find(w, &sg, &r.hash(), r, 6_000), seed: thb::reserve_seed(&anchor) }
}
fn open(w: &W, owner: &Keypair, held: i64, n: u32) -> Opened {
    open_with(w, owner, held, n, 1_000 * KAS)
}

/// An order of side `way` (1 long, 2 short) that takes a side behind: behind `r` where given, else in the position with
/// `margin`. Min fill nothing (the tool's default), no counter margin asked beyond the maintenance.
fn order(w: &W, owner: &Keypair, r: Option<&Opened>, way: i64, units: i64, limit: i64, margin: i64) -> EitherOrder {
    EitherOrder {
        tpl: known(w.tpl().bytes()),
        owner: xk(owner),
        sid: r.map(|o| o.r.s.sid).unwrap_or(NONE),
        direction: way + TAKES_BEHIND,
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
    let sg = ok("an order placed", &b, &w.keys);
    find(w, &sg, &o.hash(), *o, 6_000)
}

struct Entered {
    pos: OLive<Either>,
    ra: Option<OLive<Reserve>>,
    rb: Option<OLive<Reserve>>,
}

#[allow(clippy::too_many_arguments)]
fn enter(w: &W, long: &OLive<EitherOrder>, short: &OLive<EitherOrder>, a: Option<&Opened>, b: Option<&Opened>, n: i64, x: i64, k: u32) -> Entered {
    let (t1, t2) = w.takes();
    let ba = a.map(|o| Behind { reserve: &o.r, seed: o.seed, row: 0, take: &t1 });
    let bb = b.map(|o| Behind { reserve: &o.r, seed: o.seed, row: 0, take: if a.is_some() { &t2 } else { &t1 } });
    let f = coin(&w.f, k);
    let (bt, mb) = eb::match_behind(&w.lib, &w.tpl(), long, short, ba.as_ref(), bb.as_ref(), &w.script("KpfOrderMatchBehind"), n, x, w.payer(&w.f, &f)).expect("a match");
    let sg = ok("a match", &bt, &w.keys);
    let pos = find(w, &sg, &mb.m.position.hash(), mb.m.position.clone(), 6_000);
    let ra = mb.a.map(|r| find(w, &sg, &r.hash(), r, 6_000));
    let rb = mb.b.map(|r| find(w, &sg, &r.hash(), r, 6_000));
    Entered { pos, ra, rb }
}

/// P249-1: R (B's reserve, 100 KAS) backs B short 10 at 10; A is long in the position with 10 KAS. The position and
/// R after the match.
fn p249_1(w: &W, k: u32) -> (OLive<Either>, Opened) {
    let n = 10 * SC;
    let ob = open(w, &w.b, 100 * KAS, k);
    let long = place(w, &order(w, &w.a, None, 1, n, P10, 10 * KAS), k + 1);
    let short = place(w, &order(w, &w.b, Some(&ob), 2, n, P10, 0), k + 2);
    let e = enter(w, &long, &short, None, Some(&ob), n, P10, k + 3);
    (e.pos, Opened { r: e.rb.expect("R took the leg"), seed: ob.seed })
}

/// The end `kind` on `side` at the prices `a` of `t0`, by that end's own key: the transaction, the statement as it landed
/// (ten DAA after its time), its trace, its end.
#[allow(clippy::too_many_arguments)]
fn stated_at(w: &W, pos: &OLive<Either>, kind: i64, side: i64, a: &[i64], t0: i64, n: u32) -> (OSigned, OLive<Statement>, PosWithdraw, EitherEnd) {
    let key = pos.s.x.key_of(stater_of(kind, side)).unwrap();
    let who = w.who_of(&key);
    let f = coin(who, n);
    let (b, st, tk, e) = end_built(&w.lib, pos, &w.script(pos.s.named("KpfBiStateBehind")), kind, side, a, t0, w.payer(who, &f)).expect("a statement");
    let sg = ok("a statement", &b, &w.keys);
    stack::deepest(pos.s.named("KpfBiStateBehind"), &sg);
    let live = nth(&sg, 0, st, (t0 + 10) as u64);
    (sg, live, tk, e)
}

/// A statement that stood, applied (`KpfStmtApply`, sent by F): the transaction and its note.
fn applied(w: &W, live: &OLive<Statement>, e: &EitherEnd, n: u32) -> (OSigned, OLive<EitherNote>) {
    let f = coin(&w.f, n);
    let sa = ok("a statement applied", &tb::bilateral_apply(&w.lib, live, &w.script("KpfStmtApply"), w.payer(&w.f, &f)).expect("applied"), &w.keys);
    let note = find(w, &sa, &e.note.hash(), e.note, (live.s.t0 + 700) as u64);
    (sa, note)
}

/// `who` disputes the point `point` of the statement: the transaction and the point as it landed.
fn disputed(w: &W, live: &OLive<Statement>, who: &Keypair, point: i64, n: u32) -> (OSigned, OLive<Pointed>) {
    let f = coin(who, n);
    let (b, q) = tb::bilateral_point(&w.lib, live, &w.script("KpfStmtDisputePoint"), xk(who), point, w.payer(who, &f)).expect("a dispute");
    let sg = ok("a dispute", &b, &w.keys);
    let q = nth(&sg, 0, q, live.daa + 10);
    (sg, q)
}

/// A disputed point nobody answered, lapsed after the dispute period (`KpfStmtDisputePoint.lapse`, sent by F).
fn lapsed(w: &W, q: &OLive<Pointed>, n: u32) -> OSigned {
    let f = coin(&w.f, n);
    ok("unanswered, the point lapses", &thb::point_lapse(&w.lib, q, &w.script("KpfStmtDisputePoint"), w.payer(&w.f, &f)).expect("a lapse"), &w.keys)
}

/// F answers a disputed price of a position of 249 bytes with the committee's note of `price` at `T0`, in time.
fn price_answered(w: &W, q: &OLive<Pointed>, on: &Either, tk: &PosWithdraw, price: i64, n: u32) -> (OSigned, bool) {
    let cited = w.cited(price);
    let f = coin(&w.f, n);
    let (b, right) = eb::answer_price_behind(&w.lib, q, on, tk, &w.script("KpfBiAnswerPriceBehind"), (&w.script("KpfPriceCite"), &cited), xk(&w.f), w.payer(&w.f, &f), None).expect("a price answered");
    // (The other verdict, forced, is refused by the answer's script: the verdict is the script's, not the builder's.)
    let f2 = coin(&w.f, n + 50_000);
    let (forced, _) = eb::answer_price_behind(&w.lib, q, on, tk, &w.script("KpfBiAnswerPriceBehind"), (&w.script("KpfPriceCite"), &cited), xk(&w.f), w.payer(&w.f, &f2), Some(!right)).expect("the other verdict, forced");
    refused("the other verdict of a price", &forced, &w.keys, 1);
    (ok("a price answered with the committee's note", &b, &w.keys), right)
}

/// A note applied to its reserve by the payer of its legs' number (sent by F): the transaction, what the model says,
/// the reserve after.
fn apply_e(w: &W, r: &OLive<Reserve>, note: &OLive<EitherNote>, legs: &[XLeg], n: u32) -> (OSigned, Applied, OLive<Reserve>) {
    let f = coin(&w.f, n);
    let (b, a) = eb::apply_behind(&w.lib, r, note, legs, &w.script(eb::payer_of(legs.len())), w.payer(&w.f, &f)).expect("a note applied");
    let sg = ok("a note applied", &b, &w.keys);
    let after = find(w, &sg, &a.reserve.hash(), a.reserve, 6_000);
    (sg, a, after)
}

/// A claim of a called reserve paid its share (sent by F): the transaction, what is written, the reserve after.
fn share(w: &W, r: &OLive<Reserve>, claim: &OLive<EitherNote>, n: u32) -> (OSigned, SharePaid, OLive<Reserve>) {
    let f = coin(&w.f, n);
    let (b, sp) = eb::call_pay_behind(&w.lib, r, claim, &w.script("KpfResCallPayBilateral"), w.payer(&w.f, &f)).expect("a share");
    let sg = ok("a claim paid its share", &b, &w.keys);
    let after = find(w, &sg, &sp.reserve.hash(), sp.reserve, 7_000);
    (sg, sp, after)
}

// ---------------------------------------------------------------- claim 1: a caught price lie costs fees alone

/// Claim 1 (page, 0.1 and Part 3.1), CONFIRMED. A close whose end and row agree with a false price fails only at its
/// price point. Disputed there and answered by nobody, a point of kind 4 lapses with both bonds back
/// (`KpfStmtDisputePoint.sil`, `lapse`, the branch of kinds below 5: the stater's bond at the output before the last, the
/// disputer's at the last), so the stater's whole cost is its statement's fees. Answered in time with the committee's
/// note, the same lie loses the stater's bond (`KpfBiAnswerPriceBehind`, verdict 0; `KpfBiAnswerPrice` for 183 bytes).
///
/// F249 (P249-1): A states a close at 13 where the committee's price is 10; its note asks R 30 KAS; its bond is 6 KAS
/// (1 KAS before rebuild B: E2 sizes it by what the note asks of R).
/// Three histories from that one statement: nobody disputes (R pays 30 KAS); R's owner disputes the price and nobody
/// answers (lapse); R's owner disputes and F answers with the committee's note (WRONG). F183 (P183): the same lie, bond
/// 2 KAS, the lapse and the answer.
#[test]
fn ir2_1_a_caught_price_lie_lapses_for_fees_and_only_a_citation_takes_its_bond() {
    let w = world();
    let (pos, r) = p249_1(&w, 8_000);
    let (ss, live, tk, en) = stated_at(&w, &pos, KIND_POSITION_CLOSE, SIDE_A, &[P13], T0, 8_010);
    let bond = live.s.bond;
    // (With E2 of rebuild B the bond takes what the note asks of R, not the stater's reserve: twice 30 KAS at 1,000 bp.)
    assert_eq!((bond, en.note.asked), (6 * KAS, 30 * KAS), "P249-1: the lie's note asks R 30 KAS; its bond 6 KAS");
    let a_spent = spent(&ss, &w.a);
    assert_eq!(a_spent, bond + ORACLE_FEE + fee_of(&ss), "what A put in: the bond, the copy's 0.002 KAS and the network fee");
    let on = pos.s.bound(KIND_POSITION_CLOSE, SIDE_A, T0);
    assert!(on.end_right(KIND_POSITION_CLOSE, &tk, &live.s.stater_key, &live.s.outs, live.s.held), "its end agrees with its price");
    assert_eq!(on.wrong_point(KIND_POSITION_CLOSE, &tk, &live.s.stater_key, &live.s.outs, live.s.held, &[P10]), Some(2), "at the committee's prices the first wrong point is the price (2), not the end (0) or the row (1)");

    // History 1: nobody disputes. It stands, is applied, and R pays A 30 KAS (the lie's gain).
    let (_, note) = applied(&w, &live, &en, 8_011);
    let (sp, ap, _) = apply_e(&w, &r.r, &note, &pos.s.x.legs, 8_012);
    assert_eq!((ap.paid, paid_to(&sp, &xk(&w.a))), (30 * KAS, 30 * KAS), "undisputed, the lie takes 30 KAS of R");

    // History 2: R's owner disputes the price (point 2); nobody answers; the point lapses.
    let (sd, q) = disputed(&w, &live, &w.b, 2, 8_013);
    let b_spent = spent(&sd, &w.b);
    let sl = lapsed(&w, &q, 8_014);
    assert_eq!(paid_to(&sl, &xk(&w.a)), bond, "the stater has its whole bond back");
    assert_eq!(paid_to(&sl, &xk(&w.b)), bond, "the disputer has its whole bond back");
    assert!(writes(&w, &sl, &on.hash()), "the position again, as the statement bound it");
    assert_eq!(on.x.time_of(SIDE_A), Some(T0 + 2 * (100 + 2 * 600) + 1), "A states again from t0 + 2,601 DAA");
    let a_net_lapse = a_spent - paid_to(&sl, &xk(&w.a));
    let b_net_lapse = b_spent - paid_to(&sl, &xk(&w.b));
    assert_eq!(a_net_lapse, ORACLE_FEE + fee_of(&ss), "a caught, unanswered price lie costs its stater the statement's fees alone");

    // History 3: R's owner disputes; F answers in time with the committee's price, 10: WRONG.
    let (_, q3) = disputed(&w, &live, &w.b, 2, 8_015);
    let (sa, right) = price_answered(&w, &q3, &on, &tk, P10, 8_016);
    assert!(!right, "13 is not within the tolerance of 10");
    assert_eq!(paid_to(&sa, &xk(&w.a)), 0, "the stater is paid nothing back");
    assert_eq!(paid_to(&sa, &xk(&w.b)), bond, "the disputer has its bond back");
    assert!(writes(&w, &sa, &on.hash()), "the position again");
    let a_net_cited = a_spent - paid_to(&sa, &xk(&w.a));
    assert_eq!(a_net_cited, bond + ORACLE_FEE + fee_of(&ss), "answered, the lie costs its bond and the fees");

    // F183 (P183): both in the position, 10 KAS a side; A states a close at 13; bond 2 KAS.
    let n = 10 * SC;
    let t = w.tpl();
    let l26 = BilateralOrder { tpl: t.hash(), owner: xk(&w.a), direction: 1, left: n, price: P10, margin: 10 * KAS, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
    let s26 = BilateralOrder { owner: xk(&w.b), direction: 2, ..l26 };
    let m = bilateral_match(&t, &l26, l26.value(), &s26, s26.value(), n, P10).expect("the model's match");
    let x = m.position.clone();
    let p183 = OLive { s: x.clone(), value: x.pot() as u64, id: Some(w.oid), op: op(8_100), daa: 6_000 };
    let f = coin(&w.a, 8_101);
    let (b, st, tk183, e183) = tb::bilateral_close(&w.lib, &p183, &w.script("KpfBiState"), SIDE_A, &[P13], T0, w.payer(&w.a, &f)).expect("a close");
    let ss183 = ok("A's close at 13 (183 bytes)", &b, &w.keys);
    let live183 = nth(&ss183, 0, st, (T0 + 10) as u64);
    let bond183 = st.bond;
    assert_eq!(bond183, 2 * KAS, "P183: the bond 2 KAS");
    let (_, _, e_true) = x.leave(SIDE_A, &[P10], T0, x.pot()).expect("the true close");
    let gain183 = e183.pay_a - e_true.pay_a;
    assert_eq!(gain183, 10 * KAS, "the lie takes B's whole margin, 10 KAS, and no more");
    let a_spent183 = spent(&ss183, &w.a);
    let on183 = x.bound(KIND_POSITION_CLOSE, SIDE_A, T0);
    let fb = coin(&w.b, 8_102);
    let (bp, q183) = tb::bilateral_point(&w.lib, &live183, &w.script("KpfStmtDisputePoint"), xk(&w.b), 2, w.payer(&w.b, &fb)).unwrap();
    let q183 = nth(&ok("B disputes the price (183 bytes)", &bp, &w.keys), 0, q183, (T0 + 20) as u64);
    let fl = coin(&w.f, 8_103);
    let sl183 = ok("the point lapses (183 bytes)", &tb::bilateral_lapse(&w.lib, &q183, &w.script("KpfStmtDisputePoint"), w.payer(&w.f, &fl)).unwrap(), &w.keys);
    assert_eq!((paid_to(&sl183, &xk(&w.a)), paid_to(&sl183, &xk(&w.b))), (bond183, bond183), "both bonds back");
    assert!(writes(&w, &sl183, &on183.hash()));
    let a_net_lapse183 = a_spent183 - paid_to(&sl183, &xk(&w.a));
    assert_eq!(a_net_lapse183, ORACLE_FEE + fee_of(&ss183));
    let cited = w.cited(P10);
    let fc = coin(&w.f, 8_104);
    let (ba, right) = tb::bilateral_answer_price(&w.lib, &q183, &on183, &tk183, &w.script("KpfBiAnswerPrice"), (&w.script("KpfPriceCite"), &cited), xk(&w.f), w.payer(&w.f, &fc), None).expect("a price");
    assert!(!right);
    let sa183 = ok("the price answered WRONG (183 bytes)", &ba, &w.keys);
    assert_eq!((paid_to(&sa183, &xk(&w.a)), paid_to(&sa183, &xk(&w.b))), (0, bond183), "the stater's bond lost; the disputer's back");
    let a_net_cited183 = a_spent183 - paid_to(&sa183, &xk(&w.a));

    // The break-even of the page, p* = G / (G + q S + f), at the measured f (the stater's net cost of a lapsed try).
    let pstar = |g: i64, s: i64, f: i64| g as f64 / (g + s + f) as f64;
    println!("IR2-1 F249 (P249-1): bond {}; A put in {} at the statement (network fee {}); lapse: A back {}, net {}; B (disputer) net {}; cited: A back 0, net {}", kas(bond), kas(a_spent), kas(fee_of(&ss)), kas(paid_to(&sl, &xk(&w.a))), kas(a_net_lapse), kas(b_net_lapse), kas(a_net_cited));
    println!("IR2-1 F183 (P183): bond {}; A put in {} (network fee {}); lapse net {}; cited net {}; the lie's gain {}", kas(bond183), kas(a_spent183), kas(fee_of(&ss183)), kas(a_net_lapse183), kas(a_net_cited183), kas(gain183));
    println!(
        "IR2-1 break-even at the measured f: F183 G=10: q=0 {:.5}, q=1 {:.4}; F249 G=30 (this lie): q=0 {:.5}, q=1 {:.4}; G=100 (the whole reserve): q=0 {:.6}, q=1 {:.4}",
        pstar(10 * KAS, 0, a_net_lapse183),
        pstar(10 * KAS, bond183, a_net_lapse183),
        pstar(30 * KAS, 0, a_net_lapse),
        pstar(30 * KAS, bond, a_net_lapse),
        pstar(100 * KAS, 0, a_net_lapse),
        pstar(100 * KAS, bond, a_net_lapse)
    );
    assert!(a_net_lapse < KAS / 20 && a_net_lapse183 < KAS / 20, "a lapsed try costs under 0.05 KAS");
}

// ---------------------------------------------------------------- claim 2: the bond follows what the note asks

/// Claim 2 (page, 0.2, row 8 and Part 3.2), TURNED by rebuild B (docs/DESIGN-IR-CORRECTIONS.md, E2). R (B's reserve,
/// 1,200 KAS) rests an order short 10 at 10 behind it, min fill nothing. A takes 0.001 unit of it, long in the position
/// with 0.2 KAS. A states a close at the testnet's price limit (10^14 sompi a unit): the note asks R 999.99 KAS. The
/// review's statement staked the least bond, 0.2 KAS: now refused at `KpfBiStateBehind`. The bond takes what the note
/// asks of a reserve that is not the stater's own, at twice the bond rate: 199.998 KAS (a fifth of the ask at 1,000 bp).
/// The lie still stands if nobody disputes it (E2 does its work with the committee's answer, E1); answered in time, A
/// loses 199.998 KAS, half to the answerer.
#[test]
fn ir2_2_a_dust_leg_stakes_a_fifth_of_its_ask_refused_at_the_least() {
    let w = world();
    let r = open_with(&w, &w.b, 1_200 * KAS, 8_200, 2_000 * KAS);
    let short = place(&w, &order(&w, &w.b, Some(&r), 2, 10 * SC, P10, 10 * KAS), 8_201);
    let n = SC / 1_000;
    let long = place(&w, &order(&w, &w.a, None, 1, n, P10, NOTE_LEAST), 8_202);
    let e = enter(&w, &long, &short, None, Some(&r), n, P10, 8_203);
    let rb = e.rb.clone().unwrap();
    assert_eq!((e.pos.s.x.a_margin, e.pos.s.x.b_counter_margin), (NOTE_LEAST, 50_000), "A brought 0.2 KAS; B asked 0.0005 KAS of it");
    let limit = w.market.p.price_max;
    assert_eq!(limit, 100_000_000_000_000);
    // The review's attack transaction: the close at the limit with the position's least bond, 0.2 KAS. Refused.
    let (st, tk, en) = ends_seen(&e.pos.s, KIND_POSITION_CLOSE, SIDE_A, &[limit], T0, e.pos.value as i64).unwrap();
    assert_eq!(en.note.asked, 99_999_000_000, "the note asks R 999.99 KAS");
    assert_eq!(e.pos.s.x.bond_of(SIDE_A), NOTE_LEAST, "the position's base bond: the least, 0.2 KAS");
    let old = Statement { bond: NOTE_LEAST, ..st };
    let f = coin(&w.a, 8_209);
    refused("a close asking R 999.99 KAS with a bond of 0.2 KAS", &eb::state_behind(&w.lib, &e.pos, &w.script("KpfBiStateBehind"), &old, &tk.said(), en.note.side, en.note.asked, w.payer(&w.a, &f)).unwrap(), &w.keys, 1);
    // The bond as built: twice the ask at the bond rate.
    let (_, live, tk, en) = stated_at(&w, &e.pos, KIND_POSITION_CLOSE, SIDE_A, &[limit], T0, 8_204);
    assert_eq!(live.s.bond, 19_999_800_000, "the bond: a fifth of 999.99 KAS, 199.998 KAS");
    // At the committee's price the note asks nothing, and the bond is the base.
    let (st10, _, e10) = ends_seen(&e.pos.s, KIND_POSITION_CLOSE, SIDE_A, &[P10], T0, e.pos.value as i64).unwrap();
    assert_eq!((st10.bond, e10.note.asked), (NOTE_LEAST, 0), "at the committee's price the note asks nothing; the bond is the least");
    // Undisputed: applied; R pays A 999.99 KAS, and A has its bond back at the application.
    let (sa0, note) = applied(&w, &live, &en, 8_205);
    assert!(paid_to(&sa0, &xk(&w.a)) >= live.s.bond, "the stater's bond comes back when the statement is applied");
    let (sp, ap, after) = apply_e(&w, &rb, &note, &e.pos.s.x.legs, 8_206);
    assert_eq!((ap.paid, paid_to(&sp, &xk(&w.a))), (99_999_000_000, 99_999_000_000), "undisputed, R pays the lie whole");
    assert_eq!(after.s.called, 0);
    // Disputed at its price and answered in time (another history): A loses 199.998 KAS, half to F, half to the pool.
    let (_, q) = disputed(&w, &live, &w.b, 2, 8_207);
    assert_eq!(q.s.st.bond, live.s.bond, "the disputer posts the same bond");
    let on = e.pos.s.bound(KIND_POSITION_CLOSE, SIDE_A, T0);
    let (sa, right) = price_answered(&w, &q, &on, &tk, P10, 8_208);
    assert!(!right);
    assert_eq!((paid_to(&sa, &xk(&w.a)), paid_to(&sa, &xk(&w.b))), (0, live.s.bond), "A's 199.998 KAS lost; B's bond back");
    assert!(paid_to(&sa, &xk(&w.f)) >= live.s.bond / 2, "half of A's bond to the answerer");
    // One whole unit at the limit asks 999,990 KAS: its bond would be 199,998 KAS.
    let one = Either { x: Bilateral { legs: vec![XLeg { size: SC, ..e.pos.s.x.legs[0] }], a_margin: KAS, b_counter_margin: 50_000_000, ..e.pos.s.x.clone() }, ..e.pos.s.clone() };
    // (E2's bond of the nominal ask; showing R, as such a close now must (review IR5-3), it counts no more than R holds.)
    let n1 = one.end_note(KIND_POSITION_CLOSE, SIDE_A, &[limit], T0, one.pot()).unwrap();
    let b1 = one.bond_of_end(KIND_POSITION_CLOSE, SIDE_A, n1.side, n1.asked, &xk(&w.a));
    assert_eq!((n1.asked, b1), (99_999_000_000_000, 19_999_800_000_000));
    assert_eq!(one.end_shows(KIND_POSITION_CLOSE, SIDE_A, &[limit], T0, one.pot()), Some(SIDE_B), "such a close shows R");
    let pstar = |g: i64, s: i64| g as f64 / (g + s) as f64;
    println!("IR2-2 turned: 0.001 unit asks {} KAS; the bond {} KAS (was {}); break-even at q = 1 {:.3} (was {:.4}); one unit at the limit: bond {} KAS", kas(en.note.asked), kas(live.s.bond), kas(NOTE_LEAST), pstar(en.note.asked, live.s.bond), pstar(en.note.asked, NOTE_LEAST), kas(b1));
}


/// E2's honest path (rebuild B): an honest winner's close stakes the larger bond and has it back. P249-1; the market
/// moves to 13 and A (in the position) closes at the committee's 13: its note asks R 30 KAS, so its bond is twice 30 KAS
/// at the bond rate, 6 KAS (the base is 1 KAS). R's owner disputes the price: the committee's note answers RIGHT, the
/// disputer's 6 KAS bond is lost (a quarter to A). The statement stands, is applied, A has its 6 KAS back and R pays 30
/// KAS. The loser's own close (B, behind R, at 13: its note is of its own reserve) stakes the base, 1 KAS.
#[test]
fn e2_an_honest_winner_posts_the_larger_bond_and_has_it_back() {
    let w = world();
    let (pos, r) = p249_1(&w, 8_700);
    let (ss, live, tk, en) = stated_at(&w, &pos, KIND_POSITION_CLOSE, SIDE_A, &[P13], T0, 8_701);
    assert_eq!((en.note.asked, live.s.bond, pos.s.x.bond_of(SIDE_A)), (30 * KAS, 6 * KAS, KAS), "a fifth of what it asks of R; the base 1 KAS");
    assert_eq!(live.s.bond, pos.s.bond_of_end(KIND_POSITION_CLOSE, SIDE_A, en.note.side, en.note.asked, &xk(&w.a)));
    assert!(spent(&ss, &w.a) >= 6 * KAS, "A posts 6 KAS");
    let (_, q) = disputed(&w, &live, &w.b, 2, 8_702);
    assert_eq!(q.s.st.bond, 6 * KAS, "the disputer posts the same");
    let on = pos.s.bound(KIND_POSITION_CLOSE, SIDE_A, T0);
    let (sa, right) = price_answered(&w, &q, &on, &tk, P13, 8_703);
    assert!(right, "13 is the committee's price: RIGHT");
    assert_eq!((paid_to(&sa, &xk(&w.a)), paid_to(&sa, &xk(&w.b))), (0, 0), "the disputer's bond kept in the statement, A paid its quarter at the apply (decision 206 of docs/DESIGN-STAKE-CAP.md)");
    let again = find(&w, &sa, &live.s.again().hash(), live.s.again(), live.daa);
    let (sap, note) = applied(&w, &again, &en, 8_704);
    assert!(paid_to(&sap, &xk(&w.a)) >= 6 * KAS, "applied: A has its 6 KAS back");
    let (sp, ap, _) = apply_e(&w, &r.r, &note, &pos.s.x.legs, 8_705);
    assert_eq!((ap.paid, paid_to(&sp, &xk(&w.a))), (30 * KAS, 30 * KAS), "R pays A its gain");
    // The loser's own close: its note is of its own reserve, so the bond is the base.
    let (_, live_b, _, en_b) = stated_at(&w, &pos, KIND_POSITION_CLOSE, SIDE_B, &[P13], T0, 8_706);
    assert_eq!((en_b.note.side, en_b.note.asked, live_b.s.bond), (SIDE_B, 30 * KAS, KAS), "B's close at 13: its own reserve's note asks R 30 KAS; the stater's own, so the base bond, 1 KAS");
    println!("E2 honest: A's close at 13 asks R {} KAS, bond {} KAS (base {}); B's close bond {} KAS", kas(en.note.asked), kas(live.s.bond), kas(pos.s.x.bond_of(SIDE_A)), kas(live_b.s.bond));
}

// ---------------------------------------------------------------- claim 3: the owner moves the free coins out

/// Claim 3 (page, 0.3, N9 and Part 3.3), confirmed as built and TURNED by rebuild D (docs/DESIGN-RESERVE-SOUND.md):
/// the honest side gets at least its floor whatever the owner does. P249-1: A (honest) long 10 at 10 in the position, B
/// short behind its reserve R (100 KAS); A's floor in R is 5 KAS. B may withdraw nothing (the keep counts R's short
/// units at the market's limit). B places an order behind R, long 10 at 20 where the market is 10; C (a colluder) takes
/// it, short in the position with 10 KAS. The take's gate counts R's row at the leg's price and the leg sets R's row
/// off, but the take now also asks R to hold the floors with C's (10 KAS): 15 of its 100. C closes at once at the
/// committee's price, 10: a true close (a dispute of its price is answered RIGHT). Its note asks R 100 KAS: C's floor
/// (10) is paid at once, and the rest (90) is more than R holds free (85.8), so R is called and the rest is a claim.
/// The market then goes to 13: A's note asks 30, its floor (5) is paid at once and the rest (25) is a claim counted
/// whole by the level. As built A was paid 1.6 KAS of its 30 (C 100); now A 30, C 71.6. The owner's worst (P4 of
/// the design page: B's order long 1 unit at 1,900, C short with 95 KAS, the floor 95 taking all R holds free) leaves
/// A 5.08: its floor and its share by floor (0.08, a part below a note's least that A's key takes), C 96.52. Without
/// the colluder A is paid 30 KAS. Under the exposure rule (docs/RESEARCH-RESERVE-EXPOSURE.md, "As built, the exposure
/// rule") C's match is taken only 600 DAA after B's order landed, in the clear (its lock time), and only where no other
/// taker's match lands first: this test runs the history where C is first. `exposure.rs` runs the one where a rival is
/// (`x_ir2_3_drain_goes_to_the_first_taker`: the rival 71.6, C nothing, A 30) and where A's own loop takes it.
#[test]
fn ir2_3_an_owner_and_a_colluder_move_a_reserves_free_coins_out_with_no_lie() {
    let w = world();
    let n = 10 * SC;
    let (pos, r) = p249_1(&w, 8_300);
    assert_eq!(r.r.s.floors(), 5 * KAS, "A's floor in R");
    // The keep: B withdraws not 1 KAS of R while it is short (each short unit at the market's limit).
    assert!(withdrawn(&r.r.s, KAS).is_err(), "the model refuses the owner's withdrawal");
    let next = Reserve { held: r.r.s.held - KAS, ..r.r.s };
    let fb = coin(&w.b, 8_304);
    refused("B's withdrawal of 1 KAS of R", &eb::withdraw_behind_as(&w.lib, &r.r, &w.script("KpfResWithdrawBilateral"), KAS, &next, w.payer(&w.b, &fb)).unwrap(), &w.keys, 1);
    // (The control: the same withdrawal from a reserve of B's that backs no leg is taken.)
    let o2 = open(&w, &w.b, 100 * KAS, 8_301);
    let fb2 = coin(&w.b, 8_302);
    ok("B withdraws 1 KAS of a reserve with no leg", &eb::withdraw_behind(&w.lib, &o2.r, &w.script("KpfResWithdrawBilateral"), KAS, w.payer(&w.b, &fb2)).unwrap().0, &w.keys);
    // B's order behind R, long 10 at 20; C takes it, short in the position with 10 KAS (the counter margin asked of it).
    let long = place(&w, &order(&w, &w.b, Some(&r), 1, n, P20, 0), 8_305);
    let short = place(&w, &order(&w, &w.c, None, 2, n, P20, 10 * KAS), 8_306);
    let leg20 = XLeg { entry: P20, ..pos.s.x.legs[0] };
    assert!(take(&Reserve { held: 15 * KAS, ..r.r.s }, SIDE_A, &leg20, 0).is_ok(), "the model: the take passes where R holds the floors, A's 5 and C's 10");
    assert!(take(&Reserve { held: 15 * KAS - 1, ..r.r.s }, SIDE_A, &leg20, 0).is_err(), "and not a sompi below them, whatever its rows' gate says");
    let e2 = enter(&w, &long, &short, Some(&r), None, n, P20, 8_307);
    let r2 = e2.ra.clone().unwrap();
    assert_eq!((r2.s.rows[0].net, r2.s.rows[0].gross, r2.s.floors()), (0, 2 * n, 15 * KAS), "R's row set off: 10 short at 10, 10 long at 20; its floors 15");
    // C closes at once at 10, the committee's price: true.
    let (_, live, tk, en) = stated_at(&w, &e2.pos, KIND_POSITION_CLOSE, SIDE_B, &[P10], T0, 8_308);
    assert_eq!(en.note.asked, 100 * KAS, "C's note asks R 100 KAS");
    let c_bond = live.s.bond;
    // A dispute of its price (by A, who faces R) is answered RIGHT with the committee's note: the disputer loses.
    let (_, q) = disputed(&w, &live, &w.a, 2, 8_309);
    let (sa, right) = price_answered(&w, &q, &e2.pos.s.bound(KIND_POSITION_CLOSE, SIDE_B, T0), &tk, P10, 8_310);
    assert!(right, "the close's price is the committee's");
    assert_eq!(paid_to(&sa, &xk(&w.a)), 0, "A's dispute bond lost");
    // Undisputed (the history where nobody wastes a bond): applied; R pays C its floor, 10 KAS, and is called.
    let (_, note) = applied(&w, &live, &en, 8_311);
    let (sp, ap, r3) = apply_e(&w, &r2, &note, &e2.pos.s.x.legs, 8_312);
    let (cc, _) = ap.claim.expect("C's rest, a claim");
    assert_eq!((ap.paid, paid_to(&sp, &xk(&w.c)), r3.s.called, cc.asked), (10 * KAS, 10 * KAS, CALLED, 90 * KAS), "C's floor at once; its rest (90) beyond R's free coins (85.8): R called");
    let c_claim = find(&w, &sp, &cc.hash(), cc, 7_700);
    // The market at 13 (grid time 7,000): A closes; its note asks 30 KAS; its floor at once, the rest a claim.
    let (_, live_a, _, en_a) = stated_at(&w, &pos, KIND_POSITION_CLOSE, SIDE_A, &[P13], T1, 8_313);
    let (_, note_a) = applied(&w, &live_a, &en_a, 8_314);
    let (s4, a4, r4) = apply_e(&w, &r3, &note_a, &pos.s.x.legs, 8_315);
    assert_eq!((a4.paid, r4.s.called, r4.s.owed), (5 * KAS, CALLED, 115 * KAS), "A's floor paid at once; R owes 90 + 25");
    assert!(r4.s.rows.iter().all(|x| x.gross == 0), "R's rows empty");
    let (claim, _) = a4.claim.unwrap();
    assert!(claim_parts(&claim.root).1, "A's claim counted whole by the level at its writing");
    let claim = find(&w, &s4, &claim.hash(), claim, 7_700);
    let (ssh, sp5, r5) = share(&w, &r4, &claim, 8_316);
    assert_eq!((sp5.paid, paid_to(&ssh, &xk(&w.a))), (25 * KAS, 25 * KAS + NOTE_LEAST), "A is paid the rest of its 30 (and its claim's own least)");
    let (s6, sp6, r6) = share(&w, &r5, &c_claim, 8_317);
    assert_eq!((sp6.paid, r6.s.held), (6_160_000_000, 0), "C's claim takes what is left by the level, 61.6");
    // (C's claim, the last not counted whole, is swept with nothing more: the call ends.)
    let again = sp6.again.expect("C's claim stands");
    let again = find(&w, &s6, &again.hash(), again, 7_700);
    let (_, sp7, r7) = share(&w, &r6, &again, 8_319);
    assert_eq!((sp7.paid, r7.s.called, r7.s.owed), (0, 0, 0), "swept, the call ended");
    let (a_total, c_total) = (a4.paid + sp5.paid, ap.paid + sp6.paid);
    assert_eq!((a_total, c_total), (30 * KAS, 7_160_000_000), "A 30, C 71.6 (as built A 1.6, C 100)");
    // Control: the same note on R with no colluder: paid whole.
    let (_, a0, _) = apply_e(&w, &r.r, &note_a, &pos.s.x.legs, 8_318);
    assert_eq!(a0.paid, 30 * KAS, "without the colluder, A is paid 30 KAS");

    // The owner's worst: one unit at 1,900 behind R (floor 95, R's whole free coins), C short with 95 KAS, closed at 10.
    let (pos, r) = p249_1(&w, 8_330);
    let long = place(&w, &order(&w, &w.b, Some(&r), 1, SC, 1_900 * KAS, 0), 8_335);
    let short = place(&w, &order(&w, &w.c, None, 2, SC, 1_900 * KAS, 100 * KAS), 8_336);
    let e2 = enter(&w, &long, &short, Some(&r), None, SC, 1_900 * KAS, 8_337);
    let r2 = e2.ra.clone().unwrap();
    assert_eq!((r2.s.floors(), r2.s.held), (100 * KAS, 100 * KAS), "the gift's floor takes every free coin");
    let (_, live, _, en) = stated_at(&w, &e2.pos, KIND_POSITION_CLOSE, SIDE_B, &[P10], T0, 8_338);
    let (_, note) = applied(&w, &live, &en, 8_339);
    let (sp, ap, r3) = apply_e(&w, &r2, &note, &e2.pos.s.x.legs, 8_340);
    let (cc, _) = ap.claim.expect("C's rest");
    let c_claim = find(&w, &sp, &cc.hash(), cc, 7_700);
    let (_, live_a, _, en_a) = stated_at(&w, &pos, KIND_POSITION_CLOSE, SIDE_A, &[P13], T1, 8_341);
    let (_, note_a) = applied(&w, &live_a, &en_a, 8_342);
    let (s4, a4, r4) = apply_e(&w, &r3, &note_a, &pos.s.x.legs, 8_343);
    let (ca, _) = a4.claim.expect("A's rest");
    let a_claim = find(&w, &s4, &ca.hash(), ca, 7_700);
    let (_, spc, r5) = share(&w, &r4, &c_claim, 8_344);
    // (A's part, 0.08, is below a note's least: it waits while C's claim is not counted whole, and A's key takes it.)
    let fa = coin(&w.a, 8_345);
    let (b, spa) = eb::call_end_claim_behind(&w.lib, &r5, &a_claim, &w.script("KpfResCallPayBilateral"), w.payer(&w.a, &fa)).expect("A ends its claim");
    ok("A's claim ended by its key, its part taken", &b, &w.keys);
    let (a_worst, c_worst) = (a4.paid + spa.paid, ap.paid + spc.paid);
    assert_eq!((ap.paid, a4.paid, a_worst, c_worst), (95 * KAS, 5 * KAS, 508_000_000, 9_652_000_000), "the worst: A 5.08 (its floor and 0.08), C 96.52");
    println!("IR2-3 turned (rebuild D): R held {} free; C's true close of 10 at 20 took its floor {} and a claim; A at 13 paid {} of {} (as built 1.6), C {}; the owner's worst (1 unit at 1,900): A {}, C {}; without the colluder A {}; C's bond {}", kas(r.r.s.held - 5 * KAS), kas(10 * KAS), kas(a_total), kas(30 * KAS), kas(c_total), kas(a_worst), kas(c_worst), kas(a0.paid), kas(c_bond));
}

// ---------------------------------------------------------------- claim 4: first come until a note finds it short

/// Claim 4 (page, 0.3, N2, 2d and Part 3.4), confirmed with the page's own example and TURNED by rebuild C
/// (docs/DESIGN-IR-CORRECTIONS.md E4 (4b), decision 5 (iii)). R (B's reserve) holds 86.3 KAS, its gate for ten legs of
/// 100 KAS one-sided (5.5 % of the net and 3.13 % of the gross); ten participants each long 10 at 10 in the position
/// with 10 KAS, B short behind R in each. The market goes to 11.5 (15 % the wrong way for R); all ten close, and their
/// notes are applied in the order they land. Each note brings 0.8 KAS into R and asks 15 KAS. As built the first six
/// were paid 15 KAS whole; the seventh found 1.9 KAS free and called R; the last four were claims, each paid 1.075 KAS
/// (7.17 %). Rebuild C: R is called by the first note's own move on its row, and every claim was paid one share of all R
/// held (86.3 + 8 = 94.3 KAS over 150 KAS), 9.43 KAS (62.87 %), alike. Rebuild D (docs/DESIGN-RESERVE-SOUND.md, 4.2 and
/// 4.4): the first note's own move still calls R (the 90 units its row keeps short ask 135 KAS at it, 90 beyond their
/// floors of 45, where R holds 27.1 KAS free of its floors after it); each note is paid its leg's floor, 5 KAS, at once,
/// and its rest, 10 KAS, is a claim; every claim is paid the same multiple of its floor, 44.3 KAS over 50 of floors:
/// 4.43 KAS each. Each side has 9.43 KAS, as before.
#[test]
fn ir2_4_first_come_refused_one_share_from_the_first_note() {
    let w = world();
    let n = 10 * SC;
    let gate = 8_630_000_000;
    let mut r = open(&w, &w.b, gate, 8_400);
    let mut ps = vec![];
    for (i, k) in w.cp.iter().enumerate() {
        let i = i as u32;
        let long = place(&w, &order(&w, k, None, 1, n, P10, 10 * KAS), 8_401 + 3 * i);
        let short = place(&w, &order(&w, &w.b, Some(&r), 2, n, P10, 0), 8_402 + 3 * i);
        let e = enter(&w, &long, &short, None, Some(&r), n, P10, 8_403 + 3 * i);
        r = Opened { r: e.rb.clone().unwrap(), seed: r.seed };
        ps.push(e.pos);
    }
    assert_eq!((r.r.s.rows[0].net, r.r.s.rows[0].gross, r.r.s.held), (-100 * SC, 100 * SC, gate));
    assert!(take(&r.r.s, SIDE_B, &ps[0].s.x.legs[0], 0).is_err(), "an eleventh leg: R is at its gate");
    // At 11.5 every counterparty closes; the notes are applied in the order they land.
    let mut rl = r.r.clone();
    let mut paid = vec![];
    let mut claims = vec![];
    for (i, p) in ps.iter().enumerate() {
        let i = i as u32;
        let (_, live, _, en) = stated_at(&w, p, KIND_POSITION_CLOSE, SIDE_A, &[P11_5], T0, 8_440 + 4 * i);
        assert_eq!(en.note.asked, 15 * KAS);
        let (_, note) = applied(&w, &live, &en, 8_441 + 4 * i);
        let (sg, a, after) = apply_e(&w, &rl, &note, &p.s.x.legs, 8_442 + 4 * i);
        assert_eq!(paid_to(&sg, &p.s.x.a_key), a.paid);
        if i == 0 {
            assert!(own_move_calls(&Reserve { held: rl.s.held + 80_000_000, ..leave(&rl.s, SIDE_B, &p.s.x.legs[0]).unwrap().0 }.with_floors(45 * KAS), SIDE_B, &p.s.x.legs[0], 15 * KAS), "the first note's own move calls R");
            stack::deepest("KpfResApplyLeftBilateral (the first note's own move calls R)", &sg);
        }
        paid.push(a.paid);
        if let Some((c, _)) = a.claim {
            claims.push(find(&w, &sg, &c.hash(), c, 7_300));
        }
        rl = after;
    }
    assert_eq!(paid, vec![5 * KAS; 10], "each note its floor at once (rebuild D): R called by the first note, every rest a claim");
    assert_eq!((rl.s.called, rl.s.owed, rl.s.held, rl.s.eu()), (CALLED, 100 * KAS, gate + 10 * 80_000_000 - 50 * KAS, 50 * KAS), "R called, owing 100 KAS, holding 44.3 KAS, the claims' floors 50");
    let mut shares = vec![];
    for (i, c) in claims.iter().enumerate() {
        let (sg, sp, after) = share(&w, &rl, c, 8_490 + i as u32);
        assert_eq!(paid_to(&sg, &c.s.key), sp.paid);
        shares.push(sp.paid);
        rl = after;
    }
    assert_eq!(shares, vec![443_000_000; 10], "each claim: 4.43 KAS, the level (44.3 over 50) times its floor");
    // The level from the start: KpfResCallPayBilateral's rule over all R held for these claims beyond the floors paid
    // (86.3 KAS, ten times the 0.8 KAS each position brings, less ten floors of 5) and their floors (50 KAS). The model's
    // arithmetic, not a path that is built.
    let whole = Reserve { called: CALLED, owed: 100 * KAS, held: gate + 10 * 80_000_000 - 50 * KAS, claims: kpf_protocol::reserve::Claims { paid1: 0, paid2: 0, ..rl.s.claims }, cooldown: 0, ..rl.s }.with_level(50 * KAS, 0, 0);
    let one = share_paid(&whole, &claim_with(whole.sid, 0, NONE, ps[0].s.x.a_key, 10 * KAS, claim_root(5 * KAS, false, 0)), NOTE_LEAST).unwrap().paid;
    assert_eq!(one, 443_000_000, "the level's part: 4.43 KAS each");
    assert_eq!(shares[0], one, "the part paid is the level's from the start");
    let all: i64 = shares.iter().sum::<i64>() + paid.iter().sum::<i64>();
    println!("IR2-4 turned: ten counterparties, 15 KAS asked each: R called by the first note; each paid its floor {} at once and {} by the level, {} each ({:.2} %), {} in all (as built: six whole and four at 7.17 %)", kas(paid[0]), kas(shares[0]), kas(paid[0] + shares[0]), 100.0 * (paid[0] + shares[0]) as f64 / (15 * KAS) as f64, kas(all));
}

// ---------------------------------------------------------------- claim 5: the closer's edge, one-sided

/// A statement of `kind` on `side` of `pos` at the price `a`, disputed at its price by `by` and answered with the
/// committee's note of `c` (the other verdict, forced, refused): whether it was answered RIGHT, and what the answer
/// paid the stater.
#[allow(clippy::too_many_arguments)]
fn answered_at(w: &W, pos: &OLive<Either>, kind: i64, side: i64, a: i64, c: i64, by: &Keypair, n: u32) -> (bool, i64, OLive<Statement>, PosWithdraw) {
    let (_, live, tk, _) = stated_at(w, pos, kind, side, &[a], T0, n);
    let (_, q) = disputed(w, &live, by, 2, n + 1);
    let on = pos.s.bound(kind, side, T0);
    let (sa, right) = price_answered(w, &q, &on, &tk, c, n + 2);
    let (_, d) = stack::deepest_at(&sa, 1);
    println!("KpfBiAnswerPriceBehind (a price answered): the stack held {d} items at the most (of 244) at its copy");
    // (The model judges at the most spread a citation may carry, g / 4: what it calls wrong, the script calls wrong.)
    if on.wrong_point(kind, &tk, &live.s.stater_key, &live.s.outs, live.s.held, &[c]).is_some() {
        assert!(!right, "the model's WRONG is the script's");
    }
    (right, paid_to(&sa, &live.s.stater_key), live, tk)
}

/// Claim 5 (page, 0.4, row 3 and Part 3.5), TURNED by rebuild B (docs/DESIGN-IR-CORRECTIONS.md, E5): a one-sided price
/// check. A stated price is right within g (50 bp) of the committee's against the side the stater states for, and within
/// the citation's spread (10 bp on testnet-10) in its favour. P249-1 at the committee's price 10. The review's attack:
/// A closed first at the top of the band, 10.05 (its note asks R 0.5 KAS), and the committee's note answered a dispute
/// RIGHT. Now it is answered WRONG and A's bond is lost; A's edge is the spread at most (10.01: 0.1 KAS). Against A's own
/// side the tolerance stays g (9.95 is right). B, behind R and short, has the mirror rule; a liquidation is judged for
/// its stater, the other side. The form of both margins (`KpfBiAnswerPrice`) is held the same.
#[test]
fn ir2_5_a_price_in_the_closers_favour_beyond_the_spread_refused() {
    let w = world();
    let (pos, _) = p249_1(&w, 8_500);
    let leg = pos.s.x.legs[0];
    let (g, spread) = (50, CommitteeParams::testnet().spread_bps);
    assert_eq!(spread, 10);
    let up = |s: i64| (P10 * (10_000 + s) + 9_999) / 10_000;
    let down = |s: i64| P10 * (10_000 - s) / 10_000;
    assert_eq!((up(g), down(g), up(spread), down(spread)), (1_005_000_000, 995_000_000, 1_001_000_000, 999_000_000));
    // The rule: A long states up to the spread above and g below; B short the mirror; a liquidation for its stater.
    assert!(favours_up(KIND_POSITION_CLOSE, SIDE_A, &leg) && !favours_up(KIND_POSITION_CLOSE, SIDE_B, &leg));
    assert!(!favours_up(KIND_POSITION_LIQUIDATE, SIDE_A, &leg) && favours_up(KIND_POSITION_LIQUIDATE, SIDE_B, &leg));
    assert!(!price_right_sided(&leg, up(g), P10, g, spread, true) && price_right_sided(&leg, up(spread), P10, g, spread, true) && !price_right_sided(&leg, up(spread) + 1, P10, g, spread, true));
    assert!(price_right_sided(&leg, down(g), P10, g, spread, true) && !price_right_sided(&leg, down(g) - 1, P10, g, spread, true));
    assert!(price_right_at(&leg, up(g), P10, g), "the two-sided rule of the thin form, unchanged, takes it");

    // The review's attack transaction: A closes first at 10.05; R's owner disputes; the committee's 10 answers WRONG.
    let (right, to_a, live, _) = answered_at(&w, &pos, KIND_POSITION_CLOSE, SIDE_A, up(g), P10, &w.b, 8_510);
    assert!(!right, "10.05 is beyond the spread in A's favour: WRONG");
    assert_eq!(to_a, 0, "A's bond lost");
    let (_, _, e_hi) = ends_seen(&pos.s, KIND_POSITION_CLOSE, SIDE_A, &[up(g)], T0, pos.value as i64).unwrap();
    assert_eq!((e_hi.note.asked, live.s.bond), (KAS / 2, KAS), "it asked R 0.5 KAS for a bond of 1 KAS");
    // A at the top of the spread: RIGHT (its edge 0.1 KAS); one sompi more: WRONG.
    let (right, _, _, _) = answered_at(&w, &pos, KIND_POSITION_CLOSE, SIDE_A, up(spread), P10, &w.b, 8_520);
    assert!(right, "10.01: within the spread in A's favour");
    let (_, _, e_s) = ends_seen(&pos.s, KIND_POSITION_CLOSE, SIDE_A, &[up(spread)], T0, pos.value as i64).unwrap();
    assert_eq!(e_s.note.asked, KAS / 10, "the first closer's edge: 0.1 KAS on 100 KAS");
    let (right, _, _, _) = answered_at(&w, &pos, KIND_POSITION_CLOSE, SIDE_A, up(spread) + 1, P10, &w.b, 8_530);
    assert!(!right, "one sompi beyond the spread: WRONG");
    // Against A's own side the tolerance stays g: 9.95 RIGHT, a sompi less WRONG.
    let (right, _, _, _) = answered_at(&w, &pos, KIND_POSITION_CLOSE, SIDE_A, down(g), P10, &w.b, 8_540);
    assert!(right, "9.95: within g against A");
    let (right, _, _, _) = answered_at(&w, &pos, KIND_POSITION_CLOSE, SIDE_A, down(g) - 1, P10, &w.b, 8_550);
    assert!(!right);
    // B, behind R and short, closing first: the foot of the old band is WRONG now, the spread RIGHT, g above RIGHT.
    let (right, _, _, _) = answered_at(&w, &pos, KIND_POSITION_CLOSE, SIDE_B, down(g), P10, &w.a, 8_560);
    assert!(!right, "9.95 is beyond the spread in B's favour: WRONG");
    let (right, _, _, _) = answered_at(&w, &pos, KIND_POSITION_CLOSE, SIDE_B, down(spread), P10, &w.a, 8_570);
    assert!(right, "9.99: within the spread in B's favour");
    let (right, _, _, _) = answered_at(&w, &pos, KIND_POSITION_CLOSE, SIDE_B, up(g), P10, &w.a, 8_580);
    assert!(right, "10.05: within g against B");
    // A liquidation of A (in the position) by B: judged for B, its stater. At the committee's 9, B's 9 RIGHT; 0.5 %
    // lower (in B's favour) WRONG.
    let c9 = 900_000_000;
    let (right, _, _, _) = answered_at(&w, &pos, KIND_POSITION_LIQUIDATE, SIDE_A, c9, c9, &w.a, 8_590);
    assert!(right, "B's liquidation of A at the committee's price");
    let (right, _, _, _) = answered_at(&w, &pos, KIND_POSITION_LIQUIDATE, SIDE_A, c9 * 9_950 / 10_000, c9, &w.a, 8_600);
    assert!(!right, "B's liquidation 0.5 % in its favour: WRONG");

    // The form of both margins (P183, KpfBiAnswerPrice): A's close at 10.05 WRONG, at 10.01 RIGHT.
    let n = 10 * SC;
    let t = w.tpl();
    let l26 = BilateralOrder { tpl: t.hash(), owner: xk(&w.a), direction: 1, left: n, price: P10, margin: 10 * KAS, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
    let s26 = BilateralOrder { owner: xk(&w.b), direction: 2, ..l26 };
    let x = bilateral_match(&t, &l26, l26.value(), &s26, s26.value(), n, P10).expect("the model's match").position;
    let p183 = OLive { s: x.clone(), value: x.pot() as u64, id: Some(w.oid), op: op(8_610), daa: 6_000 };
    for (k, (a, want)) in [(up(g), false), (up(spread), true)].into_iter().enumerate() {
        let k = 8_620 + 10 * k as u32;
        let f = coin(&w.a, k);
        let (b, st, tk183, _) = tb::bilateral_close(&w.lib, &p183, &w.script("KpfBiState"), SIDE_A, &[a], T0, w.payer(&w.a, &f)).expect("a close");
        let live183 = nth(&ok("A's close (183 bytes)", &b, &w.keys), 0, st, (T0 + 10) as u64);
        let fb = coin(&w.b, k + 1);
        let (bp, q183) = tb::bilateral_point(&w.lib, &live183, &w.script("KpfStmtDisputePoint"), xk(&w.b), 2, w.payer(&w.b, &fb)).unwrap();
        let q183 = nth(&ok("B disputes the price (183 bytes)", &bp, &w.keys), 0, q183, (T0 + 20) as u64);
        let on183 = x.bound(KIND_POSITION_CLOSE, SIDE_A, T0);
        let cited = w.cited(P10);
        let fc = coin(&w.f, k + 2);
        let (ba, right) = tb::bilateral_answer_price(&w.lib, &q183, &on183, &tk183, &w.script("KpfBiAnswerPrice"), (&w.script("KpfPriceCite"), &cited), xk(&w.f), w.payer(&w.f, &fc), None).expect("a price");
        assert_eq!(right, want, "the form of both margins: {} KAS", kas(a));
        let (_, d) = stack::deepest_at(&ok("the price answered (183 bytes)", &ba, &w.keys), 1);
        println!("KpfBiAnswerPrice (a price answered): the stack held {d} items at the most (of 244) at its copy");
        let fc = coin(&w.f, k + 3);
        let (forced, _) = tb::bilateral_answer_price(&w.lib, &q183, &on183, &tk183, &w.script("KpfBiAnswerPrice"), (&w.script("KpfPriceCite"), &cited), xk(&w.f), w.payer(&w.f, &fc), Some(!right)).expect("forced");
        refused("the other verdict (183 bytes)", &forced, &w.keys, 1);
        assert_eq!(on183.wrong_point(KIND_POSITION_CLOSE, &tk183, &st.stater_key, &st.outs, st.held, &[P10]).is_none(), want, "the model of both margins agrees");
    }
    println!("IR2-5 turned: at the committee's 10 a close in the closer's favour is right up to {} (A) or down to {} (B), against it down to {} or up to {}: the first closer's edge on 100 KAS from 0.5 KAS to {} KAS", kas(up(spread)), kas(down(spread)), kas(down(g)), kas(up(g)), kas(e_s.note.asked));
}
