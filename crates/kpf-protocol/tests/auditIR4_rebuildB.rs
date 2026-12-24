//! Review IR4 of rebuild B (docs/audit/REVIEW-IR4-rebuild-B.md) at the engine, and rebuild C's E4
//! (docs/DESIGN-IR-CORRECTIONS.md, E4 and "As built, rebuild C"). The scripts run in the rusty-kaspa engine by the
//! builders of `either_build`, `bilateral_build` and `thin_build`, as `either_engine.rs` runs them; the harness is
//! `auditIR2_econ.rs`'s (the committee's note and its citation).
//!
//! Each finding left for rebuild C is shown closed: a test named `ir4_<n>_..._refused` builds the review's attack (the
//! transaction as built before rebuild C, by hand where a builder no longer makes it) and the engine refuses it; a test
//! named for an honest path shows what still goes through.
//!
//! - IR4-1: the thirty-day sweep of a claim to a reserve ends it only where that payee alone owes the paying reserve
//!   (its own claim to the reserve shown, its rest at least what the reserve is owed): a third reserve's debt keeps the
//!   claim, and its later share is paid.
//! - IR4-2: a stated price of the 249 form is judged for whoever states it: a side's key for its side, any other key
//!   within the committee's spread on both sides.
//! - IR4-4: on the stater's own side the bound is rounded inward: no sompi beyond the spread.
//! - IR4-5: a statement that shows the reserve its note asks stakes no more of the ask than that reserve holds.
//! - E4 (4a): a reserve's take reads every row; (4b): a note of one leg calls its reserve where the units its row keeps on
//!   the leg's side would ask more than the reserve then holds free, so that every claim takes one share.
#![allow(dead_code)]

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
use kpf_protocol::reserve::{Reserve, NOTE_MIN};
use kpf_protocol::thin::{price_right_sided, price_right_stated, stater_favours_up};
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
    b[31] = 0x4c;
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
    let (g, lib) = eb::either_lib_genesis(1, 13 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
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
/// `either_build::end_behind` (every leg at `a`), as `end_built`.
#[allow(clippy::too_many_arguments)]
fn end_built1(lib: &[u8; 32], pos: &OLive<Either>, script: &LibScript, kind: i64, side: i64, a: i64, t0: i64, p: Payer) -> kpf_protocol::error::Result<(OBuilt, Statement, PosWithdraw, EitherEnd)> {
    end_built(lib, pos, script, kind, side, &vec![a; pos.s.x.legs.len()], t0, p)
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


// ---------------------------------------------------------------- more steps

/// 10.9 KAS a unit (9 % above 10).
const P10_9: i64 = 1_090_000_000;

/// The book of a second market of the same committee: a reserve takes legs of any market of its committee.
fn tpl2(w: &W) -> BilateralTerms {
    BilateralTerms { market: CMarket::testnet(CID, [0xc1; 32]).id(), ..w.tpl() }
}

/// `order` of the book `tpl`.
fn order_in(tpl: &BilateralTerms, o: EitherOrder) -> EitherOrder {
    EitherOrder { tpl: known(tpl.bytes()), ..o }
}

/// A match of the book `tpl`, each side behind taken into the row given of its reserve (`enter` takes row 0).
#[allow(clippy::too_many_arguments)]
fn enter_at(w: &W, tpl: &BilateralTerms, long: &OLive<EitherOrder>, short: &OLive<EitherOrder>, a: Option<(&Opened, usize)>, b: Option<(&Opened, usize)>, n: i64, x: i64, k: u32) -> (OSigned, Entered) {
    let (t1, t2) = w.takes();
    let ba = a.map(|(o, row)| Behind { reserve: &o.r, seed: o.seed, row, take: &t1 });
    let bb = b.map(|(o, row)| Behind { reserve: &o.r, seed: o.seed, row, take: if a.is_some() { &t2 } else { &t1 } });
    let f = coin(&w.f, k);
    let (bt, mb) = eb::match_behind(&w.lib, tpl, long, short, ba.as_ref(), bb.as_ref(), &w.script("KpfOrderMatchBehind"), n, x, w.payer(&w.f, &f)).expect("a match");
    let sg = ok("a match", &bt, &w.keys);
    let pos = find(w, &sg, &mb.m.position.hash(), mb.m.position.clone(), 6_000);
    let ra = mb.a.map(|r| find(w, &sg, &r.hash(), r, 6_000));
    let rb = mb.b.map(|r| find(w, &sg, &r.hash(), r, 6_000));
    (sg, Entered { pos, ra, rb })
}

/// The engine refuses it: the inputs that fail.
fn refused_inputs(what: &str, b: &OBuilt, keys: &KeySet) -> Vec<usize> {
    let sg = b.sign(keys).unwrap_or_else(|e| panic!("{what}: the builder: {e}"));
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    let bad: Vec<usize> = (0..sg.tx.inputs.len()).filter(|i| !v.input_ok(*i)).collect();
    assert!(!bad.is_empty(), "{what}: ACCEPTED");
    bad
}

/// An object written by hand under the registry's id (a state the review's book needs), as `ir1_5`'s are.
fn by_hand<T>(s: T, value: i64, like: &OLive<Reserve>, n: u32) -> OLive<T> {
    OLive { s, value: value as u64, id: like.id, op: op(n), daa: 6_900 }
}

// ---------------------------------------------------------------- E4 (4a): the gate over every row

/// E4 (4a), T42-4's door at the engine. R (B's) holds 10 KAS and takes a short leg of 10 units at 10 in the first
/// market (its row's upper requirement 8.63 KAS). A leg of 10 units in a second market passes its own row's gate (8.63
/// of 10) but not the gate over every row (17.26): refused by the model and at the engine (`KpfResTakeLeg`, the take
/// built by hand with the reserve the old gate wrote). A leg of one unit there (0.863) fits beside the first row (9.493):
/// taken, and its row's last number holds what it was entered at. Rebuild D: R holds 10 KAS (9.5 before), so that the
/// floors of both legs (5 KAS each) fit and the take is refused by the gate alone.
#[test]
fn e4_the_gate_reads_every_row() {
    let w = world();
    let n = 10 * SC;
    let t2 = tpl2(&w);
    let r0 = open(&w, &w.b, 10 * KAS, 9_000);
    let long = place(&w, &order(&w, &w.a, None, 1, n, P10, 10 * KAS), 9_001);
    let short = place(&w, &order(&w, &w.b, Some(&r0), 2, n, P10, 0), 9_002);
    let e1 = enter(&w, &long, &short, None, Some(&r0), n, P10, 9_003);
    let r1 = Opened { r: e1.rb.clone().unwrap(), seed: r0.seed };
    assert_eq!((r1.r.s.rows[0].net, r1.r.s.rows[0].gross, r1.r.s.rows[0].entered), (-n, n, 100 * KAS), "the row's last number: what its legs were entered at");
    assert_eq!(rows_need(&r1.r.s), Some(863_000_000), "the first row at its entries: 8.63 KAS");
    // Ten units in the second market: refused.
    let leg2 = t2.leg(n, P10);
    assert!(take(&Reserve { rows: [kpf_protocol::reserve::ReserveRow::EMPTY; 4].into(), ..r1.r.s }, SIDE_B, &leg2, 1).is_ok(), "its own row's gate alone passes (the gate as built)");
    let why = take(&r1.r.s, SIDE_B, &leg2, 1).expect_err("the gate over every row");
    assert!(why.to_string().contains("every row"), "{why}");
    let long2 = place(&w, &order_in(&t2, order(&w, &w.c, None, 1, n, P10, 10 * KAS)), 9_004);
    let short2 = place(&w, &order_in(&t2, order(&w, &w.b, Some(&r1), 2, n, P10, 0)), 9_005);
    let fake = take(&Reserve { held: 1_000 * KAS, ..r1.r.s }, SIDE_B, &leg2, 1).unwrap();
    let fake = Reserve { held: r1.r.s.held, ..fake };
    assert_eq!((fake.floors(), fake.held), (10 * KAS, 10 * KAS), "the floors of both legs fit what R holds: the gate alone refuses the take");
    let m = either_match(&t2, &long2.s, long2.value as i64, &short2.s, short2.value as i64, n, P10).unwrap().born([long2.s.seed, short2.s.seed], [long2.daa as i64, short2.daa as i64]);
    let (t1, _) = w.takes();
    let bb = Behind { reserve: &r1.r, seed: r1.seed, row: 1, take: &t1 };
    let f = coin(&w.f, 9_006);
    let b = eb::match_behind_as(&w.lib, &t2.bytes(), &long2, &short2, None, Some(&bb), &w.script("KpfOrderMatchBehind"), n, P10, &m, None, Some(&fake), w.payer(&w.f, &f)).unwrap();
    let take_at = b.tx.inputs.iter().position(|i| i.previous_outpoint == t1.op).expect("the take's copy");
    let bad = refused_inputs("T42-4: a second market's leg beyond the gate over every row", &b, &w.keys);
    assert!(bad.contains(&take_at), "refused at the take: {bad:?}");
    // One unit there fits: 8.63 + 0.863 of 10.
    let u = SC;
    let long3 = place(&w, &order_in(&t2, order(&w, &w.c, None, 1, u, P10, 10 * KAS)), 9_007);
    let short3 = place(&w, &order_in(&t2, order(&w, &w.b, Some(&r1), 2, u, P10, 0)), 9_008);
    let (sg, e3) = enter_at(&w, &t2, &long3, &short3, None, Some((&r1, 1)), u, P10, 9_009);
    let d = stack::deepest("KpfResTakeLeg (the gate over two rows)", &sg);
    let r3 = e3.rb.unwrap();
    assert_eq!((r3.s.rows[1].net, r3.s.rows[1].entered), (-u, 10 * KAS));
    assert_eq!(rows_need(&r3.s), Some(863_000_000 + 86_300_000), "both rows at their entries: 9.493 KAS of 10");
    assert_eq!(r3.s.floors(), 550_000_000, "the floors of both legs: 5.5 KAS");
    println!("E4 (4a): R holds 10 KAS; the first market's row needs 8.63; ten units of a second market refused (17.26), one unit taken (9.493); KpfResTakeLeg's stack {d} of 244");
}

/// E4 (4a), the honest path: a reserve set off within one market still takes legs. R (B's) holds 15 KAS, short 10 at 10
/// against A and long 10 at 10 against C in the first market (its row net nothing, gross 20 units, entered at 200 KAS).
/// The long leg asked its row no more than before (the gate's other door). A leg of 10 units in a second market then
/// needs its own row (8.63 KAS) and the set-off row at its entries (its net's part nothing, the gross at 3.13 %: 6.26
/// KAS): 14.89 of 15, taken. Counted as if one-sided (the rejected alternative) the set-off row alone would ask 8.63 more.
#[test]
fn e4_a_reserve_set_off_within_one_market_still_takes_legs() {
    let w = world();
    let n = 10 * SC;
    let t2 = tpl2(&w);
    let r0 = open(&w, &w.b, 15 * KAS, 9_050);
    let long = place(&w, &order(&w, &w.a, None, 1, n, P10, 10 * KAS), 9_051);
    let short = place(&w, &order(&w, &w.b, Some(&r0), 2, n, P10, 0), 9_052);
    let e1 = enter(&w, &long, &short, None, Some(&r0), n, P10, 9_053);
    let r1 = Opened { r: e1.rb.clone().unwrap(), seed: r0.seed };
    let long2 = place(&w, &order(&w, &w.b, Some(&r1), 1, n, P10, 0), 9_054);
    let short2 = place(&w, &order(&w, &w.c, None, 2, n, P10, 10 * KAS), 9_055);
    let e2 = enter(&w, &long2, &short2, Some(&r1), None, n, P10, 9_056);
    let r2 = Opened { r: e2.ra.clone().unwrap(), seed: r0.seed };
    assert_eq!((r2.r.s.rows[0].net, r2.r.s.rows[0].gross, r2.r.s.rows[0].entered), (0, 2 * n, 200 * KAS), "set off within one market");
    assert_eq!(net_part(200 * KAS, 0, 2 * n), Some(0));
    assert_eq!(rows_need(&r2.r.s), Some(626_000_000), "the set-off row at its entries: 6.26 KAS");
    let long3 = place(&w, &order_in(&t2, order(&w, &w.w, None, 1, n, P10, 10 * KAS)), 9_057);
    let short3 = place(&w, &order_in(&t2, order(&w, &w.b, Some(&r2), 2, n, P10, 0)), 9_058);
    let (sg, e3) = enter_at(&w, &t2, &long3, &short3, None, Some((&r2, 1)), n, P10, 9_059);
    stack::deepest("KpfResTakeLeg (a set-off row beside the leg's)", &sg);
    let r3 = e3.rb.unwrap();
    assert_eq!(rows_need(&r3.s), Some(626_000_000 + 863_000_000), "14.89 KAS of 15");
    let one_sided = rows_need(&Reserve { rows: [kpf_protocol::reserve::ReserveRow { net: -2 * n, ..r2.r.s.rows[0] }, r2.r.s.rows[1], r2.r.s.rows[2], r2.r.s.rows[3]].into(), ..r2.r.s }).unwrap();
    assert_eq!(one_sided, 1_726_000_000, "the same row counted one-sided: 17.26 KAS, beyond 15 before any leg");
    println!("E4 (4a): a reserve set off within one market (net nothing, 20 units) takes a second market's leg: 6.26 + 8.63 = 14.89 KAS of 15 (one-sided it would ask 17.26 for the row alone)");
}

// ---------------------------------------------------------------- E4 (4b): the call by the note's own move

/// E4 (4b), decision 5 (iii), the honest path where a share is whole. R (B's) at its gate for four legs of 100 KAS
/// (34.52 KAS), short against four participants long in the position. At 10.9 (9 % the wrong way for R) the first note
/// asks 9 KAS; R holds 35.32 with its 0.8 KAS, 11.32 free after it beyond its floors (15 KAS), and the 30 units its row
/// keeps on the short side would ask 27 KAS at the note's own move, 12 beyond their floors: R is called at the first
/// note. Rebuild D: each note pays its leg's floor (5 KAS) at once and its rest (4 KAS) is a claim, so R holds 17.72 KAS
/// for 16 KAS of claims (as before rebuild D: nothing paid at once, 37.72 for 36): every claim is paid whole, one share
/// alike (as built, all four were paid whole too, first come). R could be brought back (no share paid, it holds what its
/// claims ask and its floors).
#[test]
fn e4_one_share_from_the_first_short_note() {
    let w = world();
    let n = 10 * SC;
    let gate = 4 * 863_000_000;
    let mut r = open(&w, &w.b, gate, 9_100);
    let mut ps = vec![];
    for (i, k) in w.cp.iter().take(4).enumerate() {
        let i = i as u32;
        let long = place(&w, &order(&w, k, None, 1, n, P10, 10 * KAS), 9_101 + 3 * i);
        let short = place(&w, &order(&w, &w.b, Some(&r), 2, n, P10, 0), 9_102 + 3 * i);
        let e = enter(&w, &long, &short, None, Some(&r), n, P10, 9_103 + 3 * i);
        r = Opened { r: e.rb.clone().unwrap(), seed: r.seed };
        ps.push(e.pos);
    }
    assert_eq!((r.r.s.rows[0].net, r.r.s.rows[0].gross, r.r.s.rows[0].entered), (-4 * n, 4 * n, 400 * KAS));
    let mut rl = r.r.clone();
    let mut claims = vec![];
    for (i, pos) in ps.iter().enumerate() {
        let i = i as u32;
        let (_, live, _, en) = stated_at(&w, pos, KIND_POSITION_CLOSE, SIDE_A, &[P10_9], T0, 9_140 + 4 * i);
        assert_eq!(en.note.asked, 9 * KAS);
        let (_, note) = applied(&w, &live, &en, 9_141 + 4 * i);
        let (sg, a, after) = apply_e(&w, &rl, &note, &pos.s.x.legs, 9_142 + 4 * i);
        if i == 0 {
            stack::deepest("KpfResApplyLeftBilateral (the note's own move calls its reserve)", &sg);
        }
        assert_eq!((a.paid, after.s.called), (5 * KAS, CALLED), "note {}: its floor paid at once, R called", i + 1);
        let (c, _) = a.claim.expect("the claim");
        assert_eq!(c.asked, 4 * KAS, "note {}: the rest a claim", i + 1);
        claims.push(find(&w, &sg, &c.hash(), c, 7_300));
        rl = after;
    }
    assert_eq!((rl.s.owed, rl.s.held, rl.s.floors()), (16 * KAS, gate + 4 * 80_000_000 - 20 * KAS, 0), "R owes 16 KAS and holds 17.72; its rows empty, no floor");
    assert!(brought_back(&Reserve { called: 5_000, ..rl.s }).is_ok(), "R holds what its claims ask and no share was paid: anyone may bring it back");
    let mut shares = vec![];
    for (i, c) in claims.iter().enumerate() {
        let (_, sp, after) = share(&w, &rl, c, 9_190 + i as u32);
        shares.push(sp.paid);
        rl = after;
    }
    assert_eq!(shares, vec![4 * KAS; 4], "every claim paid whole, one share alike");
    assert_eq!(rl.s.called, 0, "the last claim ends the call");
    println!("E4 (4b): at 9 % R is called by the first note (its own move asks 27 KAS of the row, 12 beyond its floors, 11.32 free); each note pays 5 KAS at once and its claim of 4 KAS is paid whole by share");
}

/// E4 (4b), the honest path of a set-off book: the row a winner's leg leaves keeps no unit on its side, so its note is
/// paid as built. R (B's) long 10 and short 10 at 10 against C (short, in the position) and A (long, in the position),
/// holding 13.2 KAS. At 10.9 A's note asks 9 KAS first: R holds 14 with its 0.8 KAS, the 9 and the floor of the leg
/// that stays (5 KAS), and the row it leaves keeps 10 units long, none short: paid whole, not called. C's note then
/// brings its loss in; the row empties. Rebuild D: R opens with 13.2 KAS (its first leg's gate, 8.63, before): its take
/// of the hedge holds the floors of both legs (10 KAS), and a note is paid whole only beyond the floors that stay.
#[test]
fn e4_a_set_off_reserve_pays_the_winner_first_below_its_move() {
    let w = world();
    let n = 10 * SC;
    let r0 = open(&w, &w.b, 1_320_000_000, 9_200);
    let long = place(&w, &order(&w, &w.a, None, 1, n, P10, 10 * KAS), 9_201);
    let short = place(&w, &order(&w, &w.b, Some(&r0), 2, n, P10, 0), 9_202);
    let e1 = enter(&w, &long, &short, None, Some(&r0), n, P10, 9_203);
    let r1 = Opened { r: e1.rb.clone().unwrap(), seed: r0.seed };
    let long2 = place(&w, &order(&w, &w.b, Some(&r1), 1, n, P10, 0), 9_204);
    let short2 = place(&w, &order(&w, &w.c, None, 2, n, P10, 10 * KAS), 9_205);
    let e2 = enter(&w, &long2, &short2, Some(&r1), None, n, P10, 9_206);
    let r2 = e2.ra.clone().unwrap();
    assert_eq!((r2.s.rows[0].net, r2.s.rows[0].gross, r2.s.floors()), (0, 2 * n, 10 * KAS));
    let (_, live, _, en) = stated_at(&w, &e1.pos, KIND_POSITION_CLOSE, SIDE_A, &[P10_9], T0, 9_210);
    assert_eq!(en.note.asked, 9 * KAS);
    let (_, note) = applied(&w, &live, &en, 9_211);
    let (sg, a, r3) = apply_e(&w, &r2, &note, &e1.pos.s.x.legs, 9_212);
    assert_eq!((a.paid, r3.s.called, r3.s.held, r3.s.floors()), (9 * KAS, 0, 5 * KAS, 5 * KAS), "the winner's note first is paid whole: R is not called, and keeps the floor of the leg that stays");
    assert_eq!(paid_to(&sg, &xk(&w.a)), 9 * KAS);
    assert!(!own_move_calls(&Reserve { held: r2.s.held + 80_000_000, ..leave(&r2.s, SIDE_B, &e1.pos.s.x.legs[0]).unwrap().0.with_floors(5 * KAS) }, SIDE_B, &e1.pos.s.x.legs[0], 9 * KAS), "the row keeps no unit on the leg's side");
    let (_, live2, _, en2) = stated_at(&w, &e2.pos, KIND_POSITION_CLOSE, SIDE_B, &[P10_9], T0, 9_213);
    let (_, note2) = applied(&w, &live2, &en2, 9_214);
    let (_, a2, r4) = apply_e(&w, &r3, &note2, &e2.pos.s.x.legs, 9_215);
    assert_eq!((a2.paid, r4.s.called, r4.s.rows[0], r4.s.floors()), (0, 0, kpf_protocol::reserve::ReserveRow::EMPTY, 0), "C's loss comes in; the row empties, entries, floors and all");
    println!("E4 (4b): a set-off book pays the winner's note first at 9 % (R holds {} after it; {} after C's loss came in)", kas(r3.s.held), kas(r4.s.held));
}

// ---------------------------------------------------------------- IR4-1: the sweep by age

/// The review's book: R1 (A's) is called with one claim, R2's (to R2's reserve, W's key), of 50 KAS, paid its share of
/// 10 KAS; R1 holds nothing more and is owed 40 KAS by a third reserve R3 (C's). Returns R1, the claim, and the three
/// reserves as opened. Rebuild D: the claim's root holds its floor (5 KAS, not counted whole, the first call) and R1's
/// level that floor (`Eu`), so that its part is the level's share of it, all R1 holds and has paid (with the root
/// nothing, as before, its floor is nothing and so is its part).
fn ir4_1_book(w: &W, k: u32) -> (OLive<Reserve>, OLive<EitherNote>, Opened, Opened, Opened) {
    let o1 = open(w, &w.a, 10 * KAS, k);
    let o2 = open(w, &w.w, 10 * KAS, k + 1);
    let o3 = open(w, &w.c, 10 * KAS, k + 2);
    let r1 = Reserve { called: CALLED, owed: 50 * KAS, basis: 40 * KAS, held: 0, cooldown: 40 * KAS, claims: kpf_protocol::reserve::Claims { paid1: 10 * KAS, ..o1.r.s.claims }, ..o1.r.s }.with_level(5 * KAS, 0, 0);
    let rl = OLive { s: r1, value: KAS as u64, op: op(k + 3), ..o1.r.clone() };
    let c1 = claim_with(r1.sid, 10 * KAS, o2.r.s.sid, xk(&w.w), 50 * KAS, claim_root(5 * KAS, false, 0));
    let cl = by_hand(c1, NOTE_MIN, &o1.r, k + 4);
    (rl, cl, o1, o2, o3)
}

/// IR4-1 (medium), TURNED by rebuild C. The review's attack: thirty days on, anyone (R2's own loop among them) sweeps
/// R2's claim on R1, whose part is nothing, while R1 is still owed 40 KAS by a third reserve R3: as built 40 KAS of it
/// were written off, R3's later share (20 KAS) came into R1 not called, and R1's owner withdrew it; R2 had 10 KAS in all.
/// Now the sweep by age asks the payee's own claim to R1 at place 2, its rest at least what R1 is owed: refused with
/// none, with a claim of R2's whose rest (10 KAS) is below R1's count, and with R3's claim to R1 (not the payee's). The
/// claim waits: R3's share of 20 KAS comes in, R2's claim is paid 20 KAS of it, and once R3's claim to R1 ends (R1 owed
/// nothing) the claim is swept as built and R1's call ends. R2 is paid 30 KAS in all, the order without the sweep's.
#[test]
fn ir4_1_a_third_reserves_debt_keeps_the_claim_refused() {
    let w = world();
    let (rl, cl, o1, o2, o3) = ir4_1_book(&w, 9_300);
    let r1 = rl.s;
    let c1 = cl.s;
    let weak = claim_of(o2.r.s.sid, 0, r1.sid, xk(&w.a), 10 * KAS);
    let weak_l = by_hand(weak, NOTE_MIN, &o2.r, 9_305);
    let third = claim_of(o3.r.s.sid, 0, r1.sid, xk(&w.a), 60 * KAS);
    let third_l = by_hand(third, NOTE_MIN, &o3.r, 9_306);
    // The model: refused at thirty days with none, the weak claim, R3's claim.
    for (what, d) in [("no claim of the payee shown", None), ("the payee's claim of 10 KAS, below R1's 40", Some(&weak)), ("R3's claim to R1, not the payee's", Some(&third))] {
        assert!(share_paid_at(&r1, &c1, NOTE_MIN, STALE_DAA, d).is_err(), "the model refuses the sweep by age: {what}");
    }
    // The review's attack transaction, as the script before rebuild C took it: the part nothing, 40 KAS written off.
    let mut forged = share_paid(&Reserve { cooldown: 0, ..r1 }, &c1, NOTE_MIN).unwrap();
    forged.reserve.cooldown = r1.cooldown;
    forged.age = STALE_DAA;
    assert_eq!((forged.paid, forged.coins.unwrap().0.asked, forged.reserve.called), (0, 40 * KAS, 0), "as built: nothing paid, 40 KAS written off, R1's call ended");
    for (i, (what, d)) in [("no claim shown", None), ("the payee's claim below R1's count", Some(&weak_l)), ("R3's claim to R1", Some(&third_l))].into_iter().enumerate() {
        let f = coin(&w.f, 9_310 + i as u32);
        let b = eb::call_pay_behind_shown(&w.lib, &rl, &cl, &w.script("KpfResCallPayBilateral"), &forged, d, w.payer(&w.f, &f)).unwrap();
        refused(&format!("IR4-1: the sweep by age, {what}"), &b, &w.keys, 1);
    }
    // R3's share of 20 KAS comes in (a note of coins, no key): R1 holds 20 KAS, is owed 20 more.
    let n3 = EitherNote { sid: r1.sid, root: NONE, side: 0, payee: NONE, key: NONE, asked: 20 * KAS };
    let (_, _, r1b) = apply_e(&w, &rl, &by_hand(n3, 20 * KAS + NOTE_MIN, &o1.r, 9_320), &[], 9_321);
    assert_eq!((r1b.s.held, owed_to(&r1b.s), r1b.s.called), (20 * KAS, 20 * KAS, CALLED));
    // R2's claim is paid its share of it: what R1 holds and has paid, 30 x 5 / 5, less the 10 KAS paid, 20 KAS, into R2.
    let (sg, sp, r1c) = share(&w, &r1b, &cl, 9_322);
    assert_eq!((sp.paid, sp.again.map(|a| a.side)), (20 * KAS, Some(30 * KAS)), "20 KAS more of R3's share reaches R2");
    let again = find(&w, &sg, &sp.again.unwrap().hash(), sp.again.unwrap(), 7_000);
    // R3's claim to R1 ends (its rest written off at R3): a note of coins asking 20 KAS and bringing nothing.
    let n3b = EitherNote { asked: 20 * KAS, ..n3 };
    let (_, _, r1d) = apply_e(&w, &r1c, &by_hand(n3b, NOTE_MIN, &o1.r, 9_323), &[], 9_324);
    assert_eq!(owed_to(&r1d.s), 0, "R1 owed nothing");
    // Now the claim's part is nothing and nothing is owed: swept as built, the call ends.
    let (_, sp2, r1e) = share(&w, &r1d, &again, 9_325);
    assert_eq!((sp2.paid, sp2.age, r1e.s.called), (0, 0, 0), "swept with no age; R1's call ends");
    println!("IR4-1 turned: the sweep by age refused while R3 owes R1; R2 paid 10 + {} = {} KAS in all (as built: 10, the rest written off)", kas(sp.paid), kas(10 * KAS + sp.paid));
}

/// IR4-1, the honest paths. (a) Nothing owed to the reserve: a claim to a reserve whose part is below a note's least is
/// swept at once, with no age and no claim shown (as built). (b) Thirty days on, where the payee alone owes the reserve
/// (its claim to R1 of 40 KAS, all R1 is owed): swept, the payee's claim at place 2, written again as it was, the three
/// objects held to thirty days.
#[test]
fn ir4_1_swept_where_nothing_is_owed_or_by_the_payee_alone() {
    let w = world();
    let (rl, cl, _, o2, _) = ir4_1_book(&w, 9_400);
    // (a) Nothing owed.
    let r0 = OLive { s: Reserve { cooldown: 0, ..rl.s }, ..rl.clone() };
    let (sg, sp, after) = share(&w, &r0, &cl, 9_401);
    stack::deepest("KpfResCallPayBilateral (a sweep, nothing owed)", &sg);
    assert_eq!((sp.paid, sp.age, sp.counter, after.s.called), (0, 0, None, 0), "swept at once; the call ends");
    // (b) The payee alone owes R1.
    let d = claim_of(o2.r.s.sid, 0, rl.s.sid, xk(&w.a), 40 * KAS);
    let dl = by_hand(d, NOTE_MIN, &o2.r, 9_402);
    let f = coin(&w.f, 9_403);
    let (b, sp) = eb::call_pay_behind_at(&w.lib, &rl, &cl, &w.script("KpfResCallPayBilateral"), STALE_DAA, Some(&dl), w.payer(&w.f, &f)).expect("the sweep by age");
    assert_eq!((sp.age, sp.counter, sp.reserve.called), (STALE_DAA, Some(d), 0));
    let sg = ok("the sweep by age, the payee's claim shown", &b, &w.keys);
    stack::deepest("KpfResCallPayBilateral (a sweep by age, the payee's claim shown)", &sg);
    assert_eq!(b.tx.inputs.iter().filter(|i| i.sequence == STALE_DAA as u64).count(), 3, "the three objects held to thirty days");
    assert!(writes(&w, &sg, &d.hash()), "the payee's claim written again as it was");
    let f = coin(&w.f, 9_404);
    let b = eb::call_pay_behind_shown(&w.lib, &rl, &cl, &w.script("KpfResCallPayBilateral"), &SharePaid { age: STALE_DAA - 1, ..sp.clone() }, Some(&dl), w.payer(&w.f, &f)).unwrap();
    refused("the same, a DAA short of thirty days", &b, &w.keys, 1);
}

// ---------------------------------------------------------------- IR4-2: anyone's close judged for its stater

/// A on its called reserve RA, long 10 at 10; B short in the position with 10 KAS. The position and RA as called (its
/// call mark written by hand: a note it could not pay).
fn a_behind_called(w: &W, k: u32) -> (OLive<Either>, OLive<Reserve>) {
    let n = 10 * SC;
    let ra = open(w, &w.a, 100 * KAS, k);
    let long = place(w, &order(w, &w.a, Some(&ra), 1, n, P10, 0), k + 1);
    let short = place(w, &order(w, &w.b, None, 2, n, P10, 10 * KAS), k + 2);
    let e = enter(w, &long, &short, Some(&ra), None, n, P10, k + 3);
    let r = e.ra.unwrap();
    (e.pos, OLive { s: Reserve { called: CALLED, ..r.s }, ..r })
}

/// Anyone's close of side A at `a`, stated by `stater` with RA shown, disputed at its price by B and answered with the
/// committee's note of 10 (the other verdict refused): whether it was answered RIGHT; the model agrees.
fn anyones_close_at(w: &W, pos: &OLive<Either>, ra: &OLive<Reserve>, stater: &Keypair, a: i64, n: u32) -> bool {
    let f = coin(stater, n);
    let (b, st, tk, _) = eb::close_by_anyone(&w.lib, pos, ra, &w.script("KpfBiStateBehind"), SIDE_A, &[a], T0, xk(stater), w.payer(stater, &f)).expect("anyone's close");
    let live = nth(&ok("anyone's close", &b, &w.keys), 0, st, (T0 + 10) as u64);
    let disputer = if xk(stater) == xk(&w.b) { &w.w } else { &w.b };
    let (_, q) = disputed(w, &live, disputer, 2, n + 1);
    // (A close of a side behind a called reserve by a key that is not that side's writes no time: the position as it was,
    // docs/DESIGN-EXIT-ONE.md 2.3.)
    let on = pos.s.clone();
    let (_, right) = price_answered(w, &q, &on, &tk, P10, n + 2);
    if on.wrong_point(KIND_POSITION_CLOSE, &tk, &live.s.stater_key, &live.s.outs, live.s.held, &[P10]).is_some() {
        assert!(!right, "the model's WRONG is the script's");
    }
    right
}

/// IR4-2 (medium), TURNED by rebuild C. The committee's price 10, spread 10 bp, g 50 bp. As built, anyone's close of A
/// (on its called reserve) was judged for A, the side named, whoever stated it: B's key, or any key of B's, stated it at
/// 9.95 (g against A, so in B's favour) and it was answered RIGHT, where B's own close at 9.95 is WRONG. Now a price is
/// judged for its stater: B's key stating A's close is held to the spread in B's favour (9.95 WRONG, 9.99 RIGHT) and to g
/// against it (10.05 RIGHT); a key that is neither side's is held to the spread on both sides (9.95 and 10.05 WRONG,
/// 9.99 and 10.01 RIGHT). A's own close is judged as before (9.95 RIGHT, 10.01 RIGHT, 10.05 WRONG).
#[test]
fn ir4_2_anyones_close_is_judged_for_its_stater_refused() {
    let w = world();
    let (pos, ra) = a_behind_called(&w, 9_500);
    let leg = pos.s.x.legs[0];
    assert_eq!(stater_favours_up(&xk(&w.b), &pos.s.x.a_key, &pos.s.x.b_key, &leg), Some(false), "B, short: a lower price favours it");
    assert_eq!(stater_favours_up(&xk(&w.f), &pos.s.x.a_key, &pos.s.x.b_key, &leg), None, "F, neither side's key");
    let (lo_g, lo_s, hi_s, hi_g) = (995_000_000, 999_000_000, 1_001_000_000, 1_005_000_000);
    // B's key: the review's attack at 9.95, answered RIGHT as built, now WRONG.
    assert!(!anyones_close_at(&w, &pos, &ra, &w.b, lo_g, 9_510), "B's key stating A's close at 9.95: in B's favour beyond the spread, WRONG");
    assert!(anyones_close_at(&w, &pos, &ra, &w.b, lo_s, 9_520), "at 9.99: RIGHT");
    assert!(anyones_close_at(&w, &pos, &ra, &w.b, hi_g, 9_530), "at 10.05: against B within g, RIGHT");
    // A key of no side: the spread on both sides.
    for (i, (a, want)) in [(lo_g, false), (lo_s, true), (P10, true), (hi_s, true), (hi_g, false)].into_iter().enumerate() {
        assert_eq!(anyones_close_at(&w, &pos, &ra, &w.f, a, 11_000 + 10 * i as u32), want, "F's close at {}", kas(a));
    }
    // A's own close, as before: within g against A, within the spread for it.
    for (k, (a, want)) in [(lo_g, true), (hi_s, true), (hi_g, false)].into_iter().enumerate() {
        let k = 9_560 + 10 * k as u32;
        let (_, live, tk, _) = stated_at(&w, &pos, KIND_POSITION_CLOSE, SIDE_A, &[a], T0, k);
        let (_, q) = disputed(&w, &live, &w.b, 2, k + 1);
        let (_, right) = price_answered(&w, &q, &pos.s.bound(KIND_POSITION_CLOSE, SIDE_A, T0), &tk, P10, k + 2);
        assert_eq!(right, want, "A's own close at {}", kas(a));
    }
    println!("IR4-2 turned: anyone's close is judged for its stater; B's key at 9.95 WRONG (RIGHT as built), a stranger within 9.99 to 10.01");
}

/// IR4-2, the honest path: anyone's close stated at the committee's own price (the citation's) is answered RIGHT,
/// whoever states it; the tool states it there where it holds the committee's price note of that time.
#[test]
fn ir4_2_an_honest_close_stated_at_the_citation_is_right() {
    let w = world();
    let (pos, ra) = a_behind_called(&w, 9_600);
    assert!(anyones_close_at(&w, &pos, &ra, &w.f, P10, 9_610), "a stranger at the committee's price");
    assert!(anyones_close_at(&w, &pos, &ra, &w.b, P10, 9_620), "the other side's key at the committee's price");
    let leg = pos.s.x.legs[0];
    assert!(price_right_stated(&leg, P10, P10, 50, 10, None) && price_right_stated(&leg, P10, P10, 50, 0, None), "right at the citation, whatever its spread");
}

// ---------------------------------------------------------------- IR4-4: no sompi through on the stater's side

/// A statement of `kind` on `side` of `pos` at the price `a` (by that side's own key, or the liquidator's), disputed at
/// its price and answered with the committee's note of `c`: whether it was answered RIGHT.
fn own_close_at(w: &W, pos: &OLive<Either>, side: i64, a: i64, c: i64, n: u32) -> bool {
    let (_, live, tk, _) = stated_at(w, pos, KIND_POSITION_CLOSE, side, &[a], T0, n);
    let by = if side == SIDE_A { &w.b } else { &w.a };
    let (_, q) = disputed(w, &live, by, 2, n + 1);
    let (_, right) = price_answered(w, &q, &pos.s.bound(KIND_POSITION_CLOSE, side, T0), &tk, c, n + 2);
    right
}

/// IR4-4 (low), TURNED by rebuild C. The committee's price 1,001 sompi, spread 10 bp, g 50 bp: the exact bound on the
/// stater's side is 1,002.001 above (a long) and 999.999 below (a short). As built `hi` was rounded up (1,003) and `lo`
/// down (999): a sompi through, twice the spread at this price. Now both are rounded inward. P249-1: A (long) closes at
/// 1,003 WRONG, 1,002 RIGHT; B (short, behind R) at 999 WRONG, 1,000 RIGHT; `price_right_sided` agrees each time; the form
/// of both margins (`KpfBiAnswerPrice`) the same for A.
#[test]
fn ir4_4_a_sompi_beyond_the_spread_is_wrong() {
    let w = world();
    let (pos, _) = p249_1(&w, 9_700);
    let leg = pos.s.x.legs[0];
    let c = 1_001;
    for (side, a, want, k) in [(SIDE_A, 1_003, false, 9_710), (SIDE_A, 1_002, true, 9_720), (SIDE_B, 999, false, 9_730), (SIDE_B, 1_000, true, 9_740)] {
        assert_eq!(price_right_sided(&leg, a, c, 50, 10, side == SIDE_A), want, "the model, side {side} at {a}");
        assert_eq!(own_close_at(&w, &pos, side, a, c, k), want, "the script, side {side} at {a} sompi");
    }
    // The form of both margins (P183), entered at 1,000 sompi so that a close at the committee's 1,001 is no liquidation.
    let n = 10 * SC;
    let t = w.tpl();
    let l26 = BilateralOrder { tpl: t.hash(), owner: xk(&w.a), direction: 1, left: n, price: 1_000, margin: 10 * KAS, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
    let s26 = BilateralOrder { owner: xk(&w.b), direction: 2, ..l26 };
    let x = bilateral_match(&t, &l26, l26.value(), &s26, s26.value(), n, 1_000).expect("the model's match").position;
    let p183 = OLive { s: x.clone(), value: x.pot() as u64, id: Some(w.oid), op: op(9_750), daa: 6_000 };
    for (i, (a, want)) in [(1_003, false), (1_002, true)].into_iter().enumerate() {
        let k = 9_760 + 10 * i as u32;
        let f = coin(&w.a, k);
        let (b, st, tk183, _) = tb::bilateral_close(&w.lib, &p183, &w.script("KpfBiState"), SIDE_A, &[a], T0, w.payer(&w.a, &f)).expect("a close");
        let live183 = nth(&ok("A's close (183 bytes)", &b, &w.keys), 0, st, (T0 + 10) as u64);
        let fb = coin(&w.b, k + 1);
        let (bp, q183) = tb::bilateral_point(&w.lib, &live183, &w.script("KpfStmtDisputePoint"), xk(&w.b), 2, w.payer(&w.b, &fb)).unwrap();
        let q183 = nth(&ok("B disputes the price (183 bytes)", &bp, &w.keys), 0, q183, (T0 + 20) as u64);
        let cited = w.cited(c);
        let fc = coin(&w.f, k + 2);
        let (ba, right) = tb::bilateral_answer_price(&w.lib, &q183, &x.bound(KIND_POSITION_CLOSE, SIDE_A, T0), &tk183, &w.script("KpfBiAnswerPrice"), (&w.script("KpfPriceCite"), &cited), xk(&w.f), w.payer(&w.f, &fc), None).unwrap();
        assert_eq!(right, want, "both margins at {a} sompi");
        ok("the price answered (183 bytes)", &ba, &w.keys);
        let fc = coin(&w.f, k + 3);
        let (forced, _) = tb::bilateral_answer_price(&w.lib, &q183, &x.bound(KIND_POSITION_CLOSE, SIDE_A, T0), &tk183, &w.script("KpfBiAnswerPrice"), (&w.script("KpfPriceCite"), &cited), xk(&w.f), w.payer(&w.f, &fc), Some(!right)).unwrap();
        refused("the other verdict (183 bytes)", &forced, &w.keys, 1);
    }
    println!("IR4-4 turned: at 1,001 sompi a long's close is right up to 1,002 (1,003 as built), a short's down to 1,000 (999 as built)");
}

// ---------------------------------------------------------------- IR4-5: the bond follows what the reserve holds

/// IR4-5 (low), TURNED by rebuild C (the review's choice (b)). R (B's) holds 10 KAS and backs B short 10 at 10; A long
/// in the position with 10 KAS. At 20 A's true close asks R 100 KAS: its bond is 20 KAS at 1,000 bp (200 at 10,000) for a
/// claim whose share is at most what R holds. A's close showing R (`ends_by_shown`) counts the ask no further than R
/// holds: 2 KAS (20 at 10,000 bp). The same bond with no reserve shown, or with a reserve that is not the note's, is
/// refused. The close stands and its note calls R; the claim's one share is all R holds. Rebuild D: the note pays its
/// leg's floor (5 KAS) at once and its rest (95 KAS) is the claim (as before, nothing at once and a claim of 100); the
/// share is then all R holds, 5.8 KAS (10.8 before).
#[test]
fn ir4_5_the_bond_follows_what_the_reserve_holds_refused() {
    let w = world();
    let n = 10 * SC;
    let ob = open(&w, &w.b, 10 * KAS, 9_800);
    let long = place(&w, &order(&w, &w.a, None, 1, n, P10, 10 * KAS), 9_801);
    let short = place(&w, &order(&w, &w.b, Some(&ob), 2, n, P10, 0), 9_802);
    let e = enter(&w, &long, &short, None, Some(&ob), n, P10, 9_803);
    let (pos, r) = (e.pos, e.rb.unwrap());
    let held = pos.value as i64;
    // (Review IR5-3: the close unshown is now refused, its note asking R more than the position holds; the bond it
    // would have staked as built is the model's of the nominal ask.)
    assert!(pos.s.ends_by(KIND_POSITION_CLOSE, SIDE_A, &[P20], T0, held).is_err(), "unshown: refused (review IR5-3)");
    let n0 = pos.s.end_note(KIND_POSITION_CLOSE, SIDE_A, &[P20], T0, held).unwrap();
    let st0_bond = pos.s.bond_of_end(KIND_POSITION_CLOSE, SIDE_A, n0.side, n0.asked, &xk(&w.a));
    assert_eq!((n0.asked, st0_bond), (100 * KAS, 20 * KAS), "as built: the bond twice the rate of the nominal ask");
    let thin = Either { x: Bilateral { bond_bps: 10_000, ..pos.s.x.clone() }, ..pos.s.clone() };
    assert_eq!(thin.bond_of_end(KIND_POSITION_CLOSE, SIDE_A, n0.side, n0.asked, &xk(&w.a)), 200 * KAS, "200 KAS at 10,000 bp");
    assert_eq!(thin.bond_of_end_shown(KIND_POSITION_CLOSE, SIDE_A, n0.side, n0.asked, &xk(&w.a), Some(r.s.held)), 20 * KAS, "20 KAS with R shown");
    // A's close showing R: 2 KAS.
    let (st, tk, en) = pos.s.ends_by_shown(KIND_POSITION_CLOSE, SIDE_A, &[P20], T0, held, &r.s).unwrap();
    assert_eq!((en.note.asked, st.bond), (100 * KAS, 2 * KAS), "twice the rate of what R holds");
    let script = w.script("KpfBiStateBehind");
    let f = coin(&w.a, 9_804);
    let (b, st1, _, _) = eb::end_behind_shown(&w.lib, &pos, &r, &script, KIND_POSITION_CLOSE, SIDE_A, &[P20], T0, w.payer(&w.a, &f)).unwrap();
    assert_eq!(st1, st);
    let sg = ok("A's close showing R", &b, &w.keys);
    stack::deepest("KpfBiStateBehind (a side's own close showing its note's reserve)", &sg);
    assert!(writes(&w, &sg, &r.s.hash()), "R written again as it was");
    // The capped bond with nothing shown, or with another reserve shown: refused.
    let f = coin(&w.a, 9_805);
    refused("IR4-5: the capped bond with no reserve shown", &eb::state_behind(&w.lib, &pos, &script, &st, &tk.said(), en.note.side, en.note.asked, w.payer(&w.a, &f)).unwrap(), &w.keys, 1);
    let other = open(&w, &w.c, 10 * KAS, 9_806);
    let f = coin(&w.a, 9_807);
    refused("IR4-5: the capped bond showing a reserve not the note's", &eb::state_behind_shown(&w.lib, &pos, &script, &st, &tk.said(), en.note.side, en.note.asked, Some(&other.r), w.payer(&w.a, &f)).unwrap(), &w.keys, 1);
    assert!(pos.s.ends_by_shown(KIND_POSITION_CLOSE, SIDE_A, &[P20], T0, held, &other.r.s).is_err(), "the model refuses another reserve");
    // The close stands; its note calls R; the claim's share is all R holds.
    let live = nth(&sg, 0, st, (T0 + 10) as u64);
    let (_, note) = applied(&w, &live, &en, 9_808);
    let r_now = find(&w, &sg, &r.s.hash(), r.s, r.daa);
    let (sa, a, rc) = apply_e(&w, &r_now, &note, &pos.s.x.legs, 9_809);
    assert_eq!((a.paid, rc.s.called), (5 * KAS, CALLED), "the note pays its floor at once and calls R");
    let (c, _) = a.claim.unwrap();
    assert_eq!((c.asked, rc.s.held), (95 * KAS, 580_000_000), "the rest a claim; R holds 5.8 KAS");
    let cl = find(&w, &sa, &c.hash(), c, 7_300);
    let (_, sp, _) = share(&w, &rc, &cl, 9_810);
    assert_eq!(sp.paid, rc.s.held, "the claim's one share: all R holds, {} KAS", kas(rc.s.held));
    println!("IR4-5 turned: a true close asking 100 KAS of a reserve of 10 stakes 2 KAS showing it (20 as built); its claim is paid {} KAS", kas(sp.paid));
}
