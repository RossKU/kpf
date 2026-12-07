//! Review IR10 of the corrections of review IR9 (commit `8026c3f`; docs/RESEARCH-RESERVE-EXPOSURE.md, "As built, the
//! corrections of review IR9") and of the 171-byte family's move to legacy (`7d7015b`, `d383b23`, `944c2ef`), at the
//! engine. Each test passes on the code as it is: where it shows a defect it asserts the present (wrong) behaviour and
//! says so in its comment (docs/audit/REVIEW-IR10-ir9-and-legacy.md).
//!
//! - `ir10_1_*` (DEFECT, high): the jam that `QUIET` closes for the reserve's output stays open through the library's
//!   copies. Every match spends the registry's one copy of `KpfOrderMatchBehind` (and a copy of `KpfResTakeLeg`); a
//!   copy spent a block before the rest's end (by `KpfLibCopy`, which anyone may send) leaves every take prepared on it
//!   a double spend, and the owner's friend's match, built on the copy written again, lands at the rest's end.
//! - `ir10_2_*` (DEFECT, medium): an order behind a reserve is no longer refunded at its expiry (only once ninety days
//!   idle), and no script refuses a match after it: an order whose expiry passed is matched fifty minutes on, and a fee
//!   book's order two days on, its leg born with two days of the fee due (the clock of review T40-3/T41-8 held back).
//!   The facing loop passes such an order over (`auditIR10_cli`).
//! - `ir10_3_*` (DEFECT, low): a part filled starts the firm time again: an order of three positions' leasts is held
//!   firm from 7,000 to 9,420 by two parts of one base unit each.
//! - `ir10_4_*` (checked): the counter margin at exactly the maintenance leaves the taker liquidatable only beyond the
//!   tolerance, not at once; the shortfall of a fee book's take (`take_shortfall`, `match_behind_fee_adding`) with
//!   remainders in every rounding is what the scripts take.
//!
//! The scaffolding is `auditIR9_exposure.rs`'s, copied (each test file of this crate is its own crate).

#![allow(dead_code)]


use std::cell::RefCell;
use std::collections::HashSet;

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_build::{self as tb};
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::cross::{XTerms, SIDE_A, SIDE_B};
use kpf_protocol::either::*;
use kpf_protocol::either_build::{self as eb, Behind};
use kpf_protocol::oracle_build::{OBuilt, OLive, OSigned};
use kpf_protocol::reserve::Reserve;
use kpf_protocol::thin_build::{self as thb, hash_spk, Anchor, LibScript, Payer};
use kpf_protocol::tx::{p2pk_spk, KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

mod stack;

const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
/// 10 KAS a unit: the market's price.
const P10: i64 = 1_000_000_000;
const P13: i64 = 1_300_000_000;
const P20: i64 = 2_000_000_000;
/// The grid times statements price at: after every entry of these books.
const T0: i64 = 9_000;
const T1: i64 = 9_500;
const CID: [u8; 32] = [0x53; 32];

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
    /// A stranger: a rival taker.
    d: Keypair,
    f: Keypair,
    keys: KeySet,
    lib: [u8; 32],
    scripts: Vec<LibScript>,
    oid: Hash,
    market: CMarket,
    genesis_storage: u64,
    most: RefCell<std::collections::BTreeMap<String, usize>>,
}

impl W {
    fn script(&self, name: &str) -> LibScript {
        self.scripts.iter().find(|s| s.s == name).cloned().unwrap_or_else(|| panic!("{name}"))
    }
    fn takes(&self, name: &str) -> (LibScript, LibScript) {
        let v: Vec<&LibScript> = self.scripts.iter().filter(|s| s.s == name).collect();
        (v[0].clone(), v[1].clone())
    }
    fn payer<'a>(&self, who: &Keypair, funds: &'a [KeyUtxo]) -> Payer<'a> {
        Payer { funds, change_to: xk(who), rate: MIN_FEE_RATE }
    }
    fn tpl(&self) -> BilateralTerms {
        BilateralTerms { t: terms(), market: self.market.id(), committee: self.market.committee_id, scale: SC, price_max: self.market.p.price_max, dispute_period: 600, bond_bps: 1_000 }
    }
    fn who_of(&self, key: &[u8; 32]) -> &Keypair {
        [&self.a, &self.b, &self.c, &self.d, &self.f].into_iter().find(|k| xk(k) == *key).expect("a key of the world")
    }
    fn stack_of(&self, name: &str, sg: &OSigned) -> usize {
        let d = (0..sg.tx.inputs.len()).filter(|i| sg.input_labels.get(*i).is_some_and(|l| l == name)).map(|i| stack::deepest_at(sg, i).1).max().unwrap_or(0);
        let mut m = self.most.borrow_mut();
        let e = m.entry(name.to_string()).or_insert(0);
        *e = (*e).max(d);
        d
    }
}

impl Drop for W {
    fn drop(&mut self) {
        println!("the deepest stack each script asked here, of 244: {:?}", self.most.borrow());
    }
}

fn world() -> W {
    let (a, b, c, d, f) = (kp(1), kp(2), kp(3), kp(4), kp(9));
    let mut keys = KeySet::new();
    for k in [&a, &b, &c, &d, &f] {
        keys.add_keypair(*k);
    }
    let market = CMarket::testnet(Hash::from_bytes(CID).as_bytes(), [0xc0; 32]);
    let funds = vec![KeyUtxo { amount: 2_000 * KAS as u64, ..fund_at(xk(&f), 1, 6_000) }];
    let (g, lib) = eb::either_lib_genesis(1, 11 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = eb::either_lib_scripts(&gs.tx, 6_000);
    W { a, b, c, d, f, keys, lib, scripts, oid: Hash::from_bytes([0x52; 32]), market, genesis_storage: gs.mass.storage, most: RefCell::new(Default::default()) }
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
thread_local! {
    static SEEN: RefCell<std::collections::HashMap<[u8; 32], OLive<Reserve>>> = RefCell::new(std::collections::HashMap::new());
}
fn saw<T: 'static>(o: &OLive<T>) {
    if let Some(r) = (o as &dyn std::any::Any).downcast_ref::<OLive<Reserve>>() {
        SEEN.with(|m| m.borrow_mut().insert(r.s.sid, r.clone()));
    }
}
fn seen(sid: &[u8; 32]) -> Option<OLive<Reserve>> {
    SEEN.with(|m| m.borrow().get(sid).cloned())
}
fn ok(what: &str, b: &OBuilt, keys: &KeySet) -> OSigned {
    let sg = b.sign(keys).unwrap_or_else(|e| panic!("{what}: the builder: {e}"));
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    assert!(v.is_ok(), "{what}: refused at {:?} {:?}", (0..sg.tx.inputs.len()).filter(|i| !v.input_ok(*i)).collect::<Vec<_>>(), v.tx_errors);
    sg
}
/// The engine refuses it, at input `i` among others.
fn refused(what: &str, b: &OBuilt, keys: &KeySet, i: usize) {
    let sg = b.sign(keys).unwrap_or_else(|e| panic!("{what}: the builder: {e}"));
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    assert!(!v.input_ok(i), "{what}: ACCEPTED");
}
fn paid_to(sg: &OSigned, key: &[u8; 32]) -> i64 {
    sg.tx.outputs.iter().filter(|o| o.script_public_key == p2pk_spk(key)).map(|o| o.value as i64).sum()
}
fn kas(s: i64) -> String {
    format!("{:.8}", s as f64 / KAS as f64)
}
fn eb_len(name: &str) -> usize {
    kpf_protocol::bilateral_build::code_of(name).map(|c| c.len()).unwrap_or(0)
}
/// `b` with its lock time `t`: the same transaction sent at another moment.
fn at_lock(b: &OBuilt, t: u64) -> OBuilt {
    let mut f = b.clone();
    f.tx.lock_time = t;
    f
}
/// The input of `b` that runs `name` (the first).
fn input_of(b: &OBuilt, name: &str) -> usize {
    b.input_labels.iter().position(|l| l == name).unwrap_or_else(|| panic!("no input runs {name}"))
}

/// The registry's outputs that landed: a transaction lands where the engine takes it and none of the objects it spends
/// (orders, reserves, positions: outputs under the registry's id) was spent by one that landed before it. The second of
/// two matches of one order is a double spend, which no node takes.
struct Ledger {
    oid: Hash,
    spent: HashSet<TransactionOutpoint>,
}

impl Ledger {
    fn new(w: &W) -> Ledger {
        Ledger { oid: w.oid, spent: HashSet::new() }
    }
    fn land(&mut self, what: &str, b: &OBuilt, keys: &KeySet) -> Result<OSigned, String> {
        let sg = b.sign(keys).map_err(|e| format!("{what}: the builder: {e}"))?;
        let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
        if !v.is_ok() {
            return Err(format!("{what}: refused by the scripts at {:?}", (0..sg.tx.inputs.len()).filter(|i| !v.input_ok(*i)).collect::<Vec<_>>()));
        }
        let objects: Vec<TransactionOutpoint> = sg.tx.inputs.iter().zip(&sg.entries).filter(|(_, e)| e.covenant_id == Some(self.oid)).map(|(i, _)| i.previous_outpoint).collect();
        if let Some(o) = objects.iter().find(|o| self.spent.contains(o)) {
            return Err(format!("{what}: it spends {}:{}, which a transaction that landed before it spent", o.transaction_id, o.index));
        }
        self.spent.extend(objects);
        Ok(sg)
    }
}

// ---------------------------------------------------------------- the steps

// (An order behind a reserve shows its terms whole at its placement. The terms of each order this file makes, by hash.)
thread_local! {
    static TERMS: RefCell<std::collections::HashMap<[u8; 32], Vec<u8>>> = RefCell::new(Default::default());
}
fn known(b: Vec<u8>) -> [u8; 32] {
    let h = kpf_protocol::committee::blake2b(&b);
    TERMS.with(|m| m.borrow_mut().insert(h, b));
    h
}
fn shown(h: &[u8; 32]) -> Vec<u8> {
    TERMS.with(|m| m.borrow().get(h).cloned()).unwrap_or_else(|| h.to_vec())
}

#[derive(Clone)]
struct Opened {
    r: OLive<Reserve>,
    seed: [u8; 32],
}

fn open(w: &W, owner: &Keypair, held: i64, n: u32) -> Opened {
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let f = coin(owner, n);
    let (b, r) = eb::reserve_open_bilateral(&w.lib, &anchor, &w.script("KpfResOpenBilateral"), terms(), w.tpl().committee, xk(owner), held, 1_000, w.payer(owner, &f)).expect("an opening");
    let sg = ok("a reserve opened", &b, &w.keys);
    Opened { r: find(w, &sg, &r.hash(), r, 6_000), seed: thb::reserve_seed(&anchor) }
}

/// An order of side `way` (1 long, 2 short) of `tpl` that takes a side behind: behind `r` where given, else in the
/// position with `margin`.
fn order_of(tpl: &[u8], owner: &Keypair, r: Option<&Opened>, way: i64, units: i64, limit: i64, margin: i64) -> EitherOrder {
    EitherOrder {
        tpl: known(tpl.to_vec()),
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
    }
}
fn order(w: &W, owner: &Keypair, r: Option<&Opened>, way: i64, units: i64, limit: i64, margin: i64) -> EitherOrder {
    order_of(&w.tpl().bytes(), owner, r, way, units, limit, margin)
}

/// The placement of `o`, as the builder shows it (a reserve's order its terms whole).
fn placement(w: &W, o: &EitherOrder, n: u32) -> OBuilt {
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let f = coin(w.who_of(&o.owner), n);
    eb::place_behind(&w.lib, &anchor, &w.script("KpfOrderPlaceBehind"), o, &shown(&o.tpl), w.payer(w.who_of(&o.owner), &f)).expect("a placement")
}
/// `o` placed: it landed at `daa`.
fn place_at(w: &W, o: &EitherOrder, n: u32, daa: u64) -> OLive<EitherOrder> {
    let sg = ok("an order placed", &placement(w, o, n), &w.keys);
    w.stack_of("KpfOrderPlaceBehind", &sg);
    find(w, &sg, &o.hash(), *o, daa)
}

/// The match of `long` and `short` of `tpl` with the take of each side behind, as the builder builds it: its lock time
/// the first DAA every take may land at.
#[allow(clippy::too_many_arguments)]
fn match_of(w: &W, long: &OLive<EitherOrder>, short: &OLive<EitherOrder>, a: Option<&Opened>, b: Option<&Opened>, n: i64, x: i64, k: u32) -> kpf_protocol::error::Result<(OBuilt, eb::MatchedBehind)> {
    let (t1, t2) = w.takes("KpfResTakeLeg");
    let ba = a.map(|o| Behind { reserve: &o.r, seed: o.seed, row: 0, take: &t1 });
    let bb = b.map(|o| Behind { reserve: &o.r, seed: o.seed, row: 0, take: if a.is_some() { &t2 } else { &t1 } });
    let f = coin(&w.f, k);
    eb::match_behind(&w.lib, &w.tpl(), long, short, ba.as_ref(), bb.as_ref(), &w.script("KpfOrderMatchBehind"), n, x, w.payer(&w.f, &f))
}

/// The match as the scripts are shown it whatever the model says of the exposure rule (a test's forgery of an order the
/// builder refuses): the model's match and takes, the lock time `takeable_from`.
#[allow(clippy::too_many_arguments)]
fn match_shown(w: &W, long: &OLive<EitherOrder>, short: &OLive<EitherOrder>, a: Option<&Opened>, b: Option<&Opened>, n: i64, x: i64, k: u32) -> OBuilt {
    let tpl = w.tpl();
    let (t1, t2) = w.takes("KpfResTakeLeg");
    let ba = a.map(|o| Behind { reserve: &o.r, seed: o.seed, row: 0, take: &t1 });
    let bb = b.map(|o| Behind { reserve: &o.r, seed: o.seed, row: 0, take: if a.is_some() { &t2 } else { &t1 } });
    let m = either_match(&tpl, &long.s, long.value as i64, &short.s, short.value as i64, n, x).expect("the model's match");
    let leg = tpl.leg(n, x);
    let ra = a.map(|o| take(&o.r.s, SIDE_A, &leg, 0).expect("A's take"));
    let rb = b.map(|o| take(&o.r.s, SIDE_B, &leg, 0).expect("B's take"));
    let f = coin(&w.f, k);
    eb::match_behind_as(&w.lib, &tpl.bytes(), long, short, ba.as_ref(), bb.as_ref(), &w.script("KpfOrderMatchBehind"), n, x, &m, ra.as_ref(), rb.as_ref(), w.payer(&w.f, &f)).expect("built")
}

struct Entered {
    pos: OLive<Either>,
    ra: Option<OLive<Reserve>>,
    rb: Option<OLive<Reserve>>,
    rests: Vec<OLive<EitherOrder>>,
    sg: OSigned,
}

/// What a match that landed at `daa` wrote: the position, each reserve after its take, what rests of each order.
fn wrote(w: &W, sg: &OSigned, mb: &eb::MatchedBehind, daa: u64) -> Entered {
    w.stack_of("KpfResTakeLeg", sg);
    w.stack_of("KpfOrderMatchBehind", sg);
    let pos = find(w, sg, &mb.m.position.hash(), mb.m.position.clone(), daa);
    let ra = mb.a.map(|r| find(w, sg, &r.hash(), r, daa));
    let rb = mb.b.map(|r| find(w, sg, &r.hash(), r, daa));
    let rests = [mb.m.long_rest, mb.m.short_rest].iter().filter_map(|r| if let EitherRest::Order(o, _) = r { Some(find(w, sg, &o.hash(), *o, daa)) } else { None }).collect();
    Entered { pos, ra, rb, rests, sg: sg.clone() }
}

/// The match built and taken at its lock time; what it wrote, landed ten DAA after.
#[allow(clippy::too_many_arguments)]
fn enter(w: &W, long: &OLive<EitherOrder>, short: &OLive<EitherOrder>, a: Option<&Opened>, b: Option<&Opened>, n: i64, x: i64, k: u32) -> Entered {
    let (bt, mb) = match_of(w, long, short, a, b, n, x, k).expect("a match");
    let sg = ok("a match", &bt, &w.keys);
    wrote(w, &sg, &mb, bt.tx.lock_time + 10)
}

/// R's owner B behind R on side `rway` (1 long, 2 short) of `n` units at `x`, against `who` in the position with
/// `margin`; both orders landed at `daa`. The position and R after its take.
#[allow(clippy::too_many_arguments)]
fn facing(w: &W, r: &Opened, rway: i64, who: &Keypair, margin: i64, n: i64, x: i64, k: u32, daa: u64) -> (OLive<Either>, Opened) {
    let ro = place_at(w, &order(w, &w.b, Some(r), rway, n, x, 0), k, daa);
    let fo = place_at(w, &order(w, who, None, 3 - rway, n, x, margin), k + 1, daa);
    let (long, short, a, b) = if rway == 1 { (&ro, &fo, Some(r), None) } else { (&fo, &ro, None, Some(r)) };
    let e = enter(w, long, short, a, b, n, x, k + 2);
    let after = if rway == 1 { e.ra } else { e.rb }.expect("R took the leg");
    (e.pos, Opened { r: after, seed: r.seed })
}

fn end_built(lib: &[u8; 32], pos: &OLive<Either>, script: &LibScript, kind: i64, side: i64, a: &[i64], t0: i64, p: Payer) -> kpf_protocol::error::Result<(OBuilt, Statement, PosWithdraw, EitherEnd)> {
    match pos.s.end_shows(kind, side, a, t0, pos.value as i64).and_then(|ns| seen(&pos.s.sid_of(ns))) {
        Some(r) => eb::end_behind_shown(lib, pos, &r, script, kind, side, a, t0, p),
        None => eb::end_behind_at(lib, pos, script, kind, side, a, t0, p),
    }
}
/// The side facing R closes `pos` at `p` (`t0`) by its own statement, applied: the note to R.
fn closed(w: &W, pos: &OLive<Either>, p: i64, t0: i64, n: u32) -> OLive<EitherNote> {
    let side = if pos.s.behind(SIDE_A) { SIDE_B } else { SIDE_A };
    let key = pos.s.x.key_of(side).unwrap();
    let who = w.who_of(&key);
    let f = coin(who, n);
    let (b, st, _, e) = end_built(&w.lib, pos, &w.script(pos.s.named("KpfBiStateBehind")), KIND_POSITION_CLOSE, side, &[p], t0, w.payer(who, &f)).expect("a statement");
    let sg = ok("a statement", &b, &w.keys);
    let live = nth(&sg, 0, st, (t0 + 10) as u64);
    let f = coin(&w.f, n + 1);
    let sa = ok("a statement applied", &tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.f, &f)).expect("applied"), &w.keys);
    find(w, &sa, &e.note.hash(), e.note, (t0 + 700) as u64)
}

/// A book at the engine: R, the claims standing.
struct Run<'a> {
    w: &'a W,
    r: OLive<Reserve>,
    claims: Vec<OLive<EitherNote>>,
    k: u32,
}

impl<'a> Run<'a> {
    fn n(&mut self) -> u32 {
        self.k += 3;
        self.k
    }
    /// The side facing R in `pos` closes at `p`; its note applied: what R paid it at once.
    fn close(&mut self, pos: &OLive<Either>, p: i64, t0: i64) -> Applied {
        let n = self.n();
        let note = closed(self.w, pos, p, t0, n);
        let n = self.n();
        let f = coin(&self.w.f, n);
        let name = eb::payer_of_fees(pos.s.x.legs.len(), &pos.s.x.fees);
        let (b, a) = eb::apply_behind_fees(&self.w.lib, &self.r, &note, &pos.s.x.legs, &pos.s.x.fees, &self.w.script(name), self.w.payer(&self.w.f, &f)).expect("a note applied");
        let sg = ok("a note applied", &b, &self.w.keys);
        assert_eq!(paid_to(&sg, &note.s.key), a.paid, "the key is paid what the model says");
        if let Some((c, _)) = a.claim {
            self.claims.push(find(self.w, &sg, &c.hash(), c, 9_900));
        }
        self.r = find(self.w, &sg, &a.reserve.hash(), a.reserve, 9_900);
        a
    }
    /// Every standing claim paid as due, then each left ended by its key: what each key was paid.
    fn finish(&mut self) -> std::collections::HashMap<[u8; 32], i64> {
        let mut got = std::collections::HashMap::new();
        loop {
            let mut moved = false;
            let mut keep = vec![];
            for c in std::mem::take(&mut self.claims) {
                if share_paid(&self.r.s, &c.s, c.value as i64).is_err() {
                    keep.push(c);
                    continue;
                }
                let n = self.n();
                let f = coin(&self.w.f, n);
                let (b, sp) = eb::call_pay_behind(&self.w.lib, &self.r, &c, &self.w.script("KpfResCallPayBilateral"), self.w.payer(&self.w.f, &f)).expect("a part");
                let sg = ok("a claim paid its part", &b, &self.w.keys);
                *got.entry(c.s.key).or_insert(0) += sp.paid;
                moved |= sp.paid > 0 || sp.again.is_none();
                if let Some(again) = sp.again {
                    keep.push(find(self.w, &sg, &again.hash(), again, 9_900));
                }
                self.r = find(self.w, &sg, &sp.reserve.hash(), sp.reserve, 9_900);
            }
            self.claims = keep;
            if !moved {
                break;
            }
        }
        for c in std::mem::take(&mut self.claims) {
            let n = self.n();
            let who = self.w.who_of(&c.s.key);
            let f = coin(who, n);
            let (b, sp) = eb::call_end_claim_behind(&self.w.lib, &self.r, &c, &self.w.script("KpfResCallPayBilateral"), self.w.payer(who, &f)).expect("a claim ended by its key");
            let sg = ok("a claim ended by its key", &b, &self.w.keys);
            *got.entry(c.s.key).or_insert(0) += sp.paid;
            self.r = find(self.w, &sg, &sp.reserve.hash(), sp.reserve, 9_900);
        }
        got
    }
}



// ---------------------------------------------------------------- IR10-1: the jam through the library's copy

/// Every outpoint a transaction spends, the library's copies among them: a transaction lands where none of its inputs
/// was spent by one that landed before it. (`Ledger` above counts the registry's objects alone.)
struct Spent {
    spent: HashSet<TransactionOutpoint>,
}

impl Spent {
    fn new() -> Spent {
        Spent { spent: HashSet::new() }
    }
    fn land(&mut self, what: &str, b: &OBuilt, keys: &KeySet) -> Result<OSigned, String> {
        let sg = b.sign(keys).map_err(|e| format!("{what}: the builder: {e}"))?;
        let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
        if !v.is_ok() {
            return Err(format!("{what}: refused by the scripts at {:?}", (0..sg.tx.inputs.len()).filter(|i| !v.input_ok(*i)).collect::<Vec<_>>()));
        }
        let ins: Vec<TransactionOutpoint> = sg.tx.inputs.iter().map(|i| i.previous_outpoint).collect();
        if let Some(o) = ins.iter().find(|o| self.spent.contains(o)) {
            return Err(format!("{what}: it spends {}:{}, which a transaction that landed before it spent", o.transaction_id, o.index));
        }
        self.spent.extend(ins);
        Ok(sg)
    }
}

/// DEFECT (IR10-1, high), asserted as it is. `ir2_3`'s book (R 100 KAS; A long 10 at 10 in the position; B, R's owner,
/// short behind R). B's order behind R, long 10 at 20 (P1) or one unit at 1,900 (P4), lands at 7,000 while the market is
/// 10. D, a stranger, is ready: its crossing order lands at 7,300 and its match is built for 7,600, the rest's end. C, the
/// owner's friend, has a crossing order standing since 6,500. At 7,599 C sends `KpfLibCopy.copy` of the registry's one
/// copy of `KpfOrderMatchBehind` (anyone may: it asks no key and no object), and builds its match on that copy as the
/// copy writes it again. R is not touched, so its quiet asks nothing: both matches are valid from 7,600. In the ledger
/// D's match is then a double spend (its copy was spent at 7,599) and C's lands: C is paid 71.6 KAS (P4: 96.52), A 30
/// (5.08), D nothing. The rule's condition 2 (docs/RESEARCH-RESERVE-EXPOSURE.md, 0 and 5.3: "otherwise B spends R just
/// before the rest ends and sends C's match built on R's new output: every other taker's match names the old output and
/// fails") holds for R's output only; the copies every take spends are as good a lever. Printed: what the jam cost.
#[test]
fn ir10_1_a_copy_spent_before_the_rest_ends_jams_every_prepared_take() {
    let w = world();
    for (k, n, x, margin, want_a, want_c) in [(100u32, 10 * SC, P20, 10 * KAS, 30 * KAS, 7_160_000_000i64), (300, SC, 1_900 * KAS, 95 * KAS, 508_000_000, 9_652_000_000)] {
        let r0 = open(&w, &w.b, 100 * KAS, k);
        let (pa, r1) = facing(&w, &r0, 2, &w.a, 10 * KAS, 10 * SC, P10, k + 1, 6_100);
        let bo = place_at(&w, &order(&w, &w.b, Some(&r1), 1, n, x, 0), k + 10, 7_000);
        // D is ready: its crossing order in the rest, its match built for the rest's end on the copies it knows.
        let dl = place_at(&w, &order(&w, &w.d, None, 2, n, x, margin), k + 11, 7_300);
        let (db, _) = match_of(&w, &bo, &dl, Some(&r1), None, n, x, k + 12).expect("D's match");
        assert_eq!(db.tx.lock_time, 7_600);
        // C's crossing order, standing since 6,500.
        let cl = place_at(&w, &order(&w, &w.c, None, 2, n, x, margin), k + 13, 6_500);
        // At 7,599: the match's copy spent and written again, by anyone's KpfLibCopy.
        let ms = w.script("KpfOrderMatchBehind");
        let f = coin(&w.c, k + 14);
        let jam = tb::bilateral_lib_copy(&w.lib, &w.script("KpfLibCopy"), &ms, 1, w.payer(&w.c, &f)).expect("a copy of the match's script");
        let jsg = ok("the copy at 7,599", &jam, &w.keys);
        let again = eb::either_lib_scripts(&jsg.tx, 7_599).into_iter().find(|s| s.s == "KpfOrderMatchBehind" && s.op.index == 1).expect("the copy written again");
        assert_ne!(again.op, ms.op, "the copy is a new output");
        let (t1, _) = w.takes("KpfResTakeLeg");
        let ba = Behind { reserve: &r1.r, seed: r1.seed, row: 0, take: &t1 };
        let f = coin(&w.f, k + 15);
        let (cb, cm) = eb::match_behind(&w.lib, &w.tpl(), &bo, &cl, Some(&ba), None, &again, n, x, w.payer(&w.f, &f)).expect("C's match on the copy written again");
        assert_eq!(cb.tx.lock_time, 7_600, "R untouched: its quiet asks nothing more of C's match than of D's");
        let mut ledger = Spent::new();
        ledger.land("the copy at 7,599", &jam, &w.keys).expect("the copy lands");
        let lost = ledger.land("D's match at 7,600", &db, &w.keys).expect_err("D's match after the copy");
        assert!(lost.contains("which a transaction that landed before it spent"), "{lost}");
        let csg = ledger.land("C's match at 7,600", &cb, &w.keys).expect("C's match lands at the rest's end");
        let cost = jsg.tx.outputs.iter().skip(2).filter(|o| o.covenant.is_some()).map(|o| o.value as i64).sum::<i64>();
        println!("the jam: one KpfLibCopy at 7,599, {} KAS put into a copy more ({} bytes, {} priority mass); D's match, prepared for 7,600, is a double spend", kas(cost), jsg.mass.size, jsg.mass.priority_mass);
        let e = wrote(&w, &csg, &cm, 7_610);
        assert_eq!(e.pos.s.x.b_key, xk(&w.c), "the position is the owner's friend's");
        let mut run = Run { w: &w, r: e.ra.clone().unwrap(), claims: vec![], k: k + 50 };
        let ac = run.close(&e.pos, P10, T0);
        let aa = run.close(&pa, P13, T1);
        let got = run.finish();
        let a_total = aa.paid + got.get(&xk(&w.a)).copied().unwrap_or(0);
        let c_total = ac.paid + got.get(&xk(&w.c)).copied().unwrap_or(0);
        let d_total = got.get(&xk(&w.d)).copied().unwrap_or(0);
        println!("the copy spent a block before the rest's end: C paid {}, A {} of 30, D {}", kas(c_total), kas(a_total), kas(d_total));
        assert_eq!((a_total, c_total, d_total), (want_a, want_c, 0), "DEFECT: the gift went to the owner's friend, the ready stranger's match a double spend");
    }
}

// ---------------------------------------------------------------- IR10-2: an expired order behind a reserve ends nothing

/// DEFECT (IR10-2, medium), asserted as it is. `KpfOrderCancelBehind.refund` refunds an order that names a reserve only
/// once it is ninety days idle, whatever its expiry (`KpfOrderCancelBehind.sil`, refund: `expiry > 0 && sid == 0`), and
/// no script refuses a match after an expiry. So an expiry of an order behind a reserve ends nothing before its owner's
/// cancel. B's order behind R, short 10 at 10 (the market), its expiry 8,200 (1,200 DAA after it lands, the least the take
/// allows): at 40,000, 31,800 DAA (53 minutes) after its expiry, with the market at 13, C's fresh order takes it at 10, a
/// gain of 30 KAS out of R. The loop of the side facing R passes such an order over from its expiry
/// (`bwatch_either.rs`, take: `now >= lock + OPEN_DAA && o.expiry > 0 && now >= o.expiry`; `auditIR10_cli`).
///
/// A fee book's order is the same: B behind R2 long in the book of 5,000 (B pays), its expiry a day after it lands (the
/// tool's default for a fee order, "so that nobody matches it late"), D's order of the book standing since 6,500. Matched
/// at 1,735,000, two days after B's order landed and a day after its expiry, the leg's clock is 7,000, the later order's
/// landing: the leg is born with two days of the fee due from R2's side (review T40-3 / T41-8: the thirty days R2 holds
/// are an amount fixed at the take). The tool refuses such a match (`order match`: a day at the most); the scripts do not.
#[test]
fn ir10_2_an_expired_order_behind_a_reserve_is_matched_long_after() {
    let w = world();
    let k = 1_300u32;
    let n = 10 * SC;
    let r0 = open(&w, &w.b, 100 * KAS, k);
    let (_, r1) = facing(&w, &r0, 2, &w.a, 10 * KAS, n, P10, k + 1, 6_100);
    let bo = place_at(&w, &EitherOrder { expiry: 8_200, ..order(&w, &w.b, Some(&r1), 2, n, P10, 0) }, k + 10, 7_000);
    let cl = place_at(&w, &order(&w, &w.c, None, 1, n, P10, 10 * KAS), k + 11, 39_900);
    let (cb, cm) = match_of(&w, &cl, &bo, None, Some(&r1), n, P10, k + 12).expect("C's match of an order past its expiry");
    let late = at_lock(&cb, 40_000);
    let sg = ok("C's match at 40,000, 31,800 DAA after B's order's expiry", &late, &w.keys);
    let e = wrote(&w, &sg, &cm, 40_010);
    assert_eq!(e.pos.s.x.a_key, xk(&w.c));
    let gain = kpf_protocol::bilateral::worth(n, P13 - P10, SC);
    println!("B's order behind R, expired at 8,200, taken at 40,000 at its limit of 10: with the market at 13, C's gain out of R is {} KAS", kas(gain));
    assert_eq!(gain, 30 * KAS);

    // A fee book's order, its expiry a day on: matched two days after it landed, its leg's clock held back.
    let ft = FeeTerms { terms: w.tpl(), k: 5_000 };
    let r2 = open(&w, &w.b, 300 * KAS, k + 20);
    let fo = place_at(&w, &EitherOrder { expiry: 7_000 + 864_000, ..order_of(&ft.bytes(), &w.b, Some(&r2), 1, n, P10, 0) }, k + 21, 7_000);
    let dl = place_at(&w, &order_of(&ft.bytes(), &w.d, None, 2, n, P10, 10 * KAS), k + 22, 6_500);
    let (t1, _) = w.takes("KpfResTakeLegFee");
    let ba = Behind { reserve: &r2.r, seed: r2.seed, row: 0, take: &t1 };
    let f = coin(&w.f, k + 23);
    let (fb, fm) = eb::match_behind_fee(&w.lib, &ft, &fo, &dl, Some(&ba), None, &w.script("KpfOrderMatchBehindFee"), n, P10, w.payer(&w.f, &f)).expect("a fee match past the order's expiry");
    ok("the fee match at 1,735,000, a day after B's order's expiry", &at_lock(&fb, 1_735_000), &w.keys);
    let fee = fm.m.position.x.fee_of(0).expect("the leg's fee");
    let day = fee.day(&ft.terms.leg(n, P10));
    println!("the leg's clock: DAA {} (B's order's landing), the match at 1,735,000: {} ticks of the fee due at its birth, {} KAS a day: {} KAS due at once of the {} KAS (thirty days) R2 holds", fee.from, fee.ticks(1_735_000), kas(day), kas(2 * day), kas(30 * day));
    assert_eq!(fee.from, 7_000, "DEFECT: the leg's fee is counted from two days before the leg");
    assert_eq!(fee.ticks(1_735_000), 2_000);
}

// ---------------------------------------------------------------- IR10-3: a part starts the firm time again

/// DEFECT (IR10-3, low), asserted as it is. A part filled writes what rests of the order as a new output, and the firm
/// cancel counts from that output's landing (`firm_until`). B's order behind R, long 10 at 10 with three positions'
/// leasts (`order place --positions 3`), any part: D takes one base unit at 7,600, and what rests (landed at 7,610) is
/// firm until 8,810, not 8,200; D takes one base unit again at 8,210, and the rest is firm until 9,420. Two parts of one
/// base unit hold the owner's quote, told firm for two minutes, for four (a third part must take all that is left: the
/// rest keeps a least). The owner's way out is a match of its own at the next rest's end, which races every taker.
#[test]
fn ir10_3_each_part_starts_the_firm_time_again() {
    let w = world();
    let k = 1_500u32;
    let n = 10 * SC;
    let r0 = open(&w, &w.b, 100 * KAS, k);
    let (_, r1) = facing(&w, &r0, 2, &w.a, 10 * KAS, n, P10, k + 1, 6_100);
    let bo = place_at(&w, &order(&w, &w.b, Some(&r1), 1, n, P10, 3 * BEHIND_LEAST), k + 10, 7_000);
    assert_eq!(firm_until(7_000, r1.r.daa as i64), 8_200, "firm two minutes, as told");
    let d1 = place_at(&w, &order(&w, &w.d, None, 2, 1, P10, KAS), k + 11, 7_300);
    let e1 = enter(&w, &bo, &d1, Some(&r1), None, 1, P10, k + 12);
    assert_eq!(e1.sg.tx.lock_time, 7_600);
    let rest = e1.rests.iter().find(|o| o.s.owner == xk(&w.b)).cloned().expect("what rests of B's order");
    let ra = e1.ra.clone().expect("R after the part");
    let fc = coin(&w.b, k + 13);
    let cb = eb::cancel_behind(&w.lib, &rest, Some(&ra), &w.script("KpfOrderCancelBehind"), w.payer(&w.b, &fc)).expect("B's cancel");
    assert_eq!(cb.tx.lock_time, 8_810, "DEFECT: firm again for 1,200 DAA from the part");
    refused("B's cancel at 8,200, the order's firm time", &at_lock(&cb, 8_200), &w.keys, 1);
    refused("B's cancel at 8,809", &at_lock(&cb, 8_809), &w.keys, 1);
    ok("B's cancel at 8,810", &cb, &w.keys);
    // A second part at the rest's end, 8,210.
    let d2 = place_at(&w, &order(&w, &w.d, None, 2, 1, P10, KAS), k + 14, 8_000);
    let r2 = Opened { r: ra, seed: r1.seed };
    let e2 = enter(&w, &rest, &d2, Some(&r2), None, 1, P10, k + 15);
    assert_eq!(e2.sg.tx.lock_time, 8_210);
    let rest2 = e2.rests.iter().find(|o| o.s.owner == xk(&w.b)).cloned().expect("what rests again");
    let ra2 = e2.ra.clone().unwrap();
    let cb2 = eb::cancel_behind(&w.lib, &rest2, Some(&ra2), &w.script("KpfOrderCancelBehind"), w.payer(&w.b, &fc)).expect("B's cancel");
    assert_eq!(cb2.tx.lock_time, 9_420, "DEFECT: firm until 9,420, 2,420 DAA after the order landed");
    // A third part is refused: what rests keeps a least, so it is taken whole.
    let d3 = place_at(&w, &order(&w, &w.d, None, 2, 1, P10, KAS), k + 16, 9_000);
    let r3 = Opened { r: ra2, seed: r1.seed };
    assert!(match_of(&w, &rest2, &d3, Some(&r3), None, 1, P10, k + 17).is_err(), "a third part");
    println!("B's quote, firm two minutes as told, held firm 2,420 DAA by two parts of one base unit each");
}

// ---------------------------------------------------------------- IR10-4: what was checked and holds

/// Checked (IR10-4). A reserve's order asks the maintenance of counter margin and no more, so a taker may enter with its
/// margin at exactly the maintenance at the leg's price: A long 10 at 10 against R with 5 KAS. It is not liquidatable at
/// once: R's owner's liquidation is refused at 10 and at 9.96 (within the tolerance of 50 basis points) and stated at
/// 9.90. And the shortfall of a fee book's take where R pays the fee, with remainders in the leg's worth, its floor and
/// its fee (n 7.00000013 at 10.00000003, the book at 5,000): `take_shortfall` asks what the scripts take, the match
/// bringing it passes, and one sompi less is refused by the builder.
#[test]
fn ir10_4_the_maintenance_and_the_fee_shortfall_hold() {
    let w = world();
    let k = 1_700u32;
    let n = 10 * SC;
    let r0 = open(&w, &w.b, 100 * KAS, k);
    let (pa, _) = facing(&w, &r0, 2, &w.a, 5 * KAS, n, P10, k + 1, 6_100);
    assert_eq!(pa.s.x.a_margin, 5 * KAS, "A's margin is the maintenance at 10");
    for p in [P10, 996_000_000] {
        assert!(pa.s.ends_by(KIND_POSITION_LIQUIDATE, SIDE_A, &[p], T0, pa.value as i64).is_err(), "A liquidated at {}", kas(p));
    }
    pa.s.ends_by(KIND_POSITION_LIQUIDATE, SIDE_A, &[990_000_000], T0, pa.value as i64).expect("A liquidated at 9.90");
    println!("a taker at the maintenance: not liquidated at 10 or 9.96, liquidated at 9.90");

    // The fee book's shortfall, R paying the fee (B long behind it).
    let ft = FeeTerms { terms: w.tpl(), k: 5_000 };
    let r0 = open(&w, &w.b, 18 * KAS, k + 10);
    let (_, r1) = facing(&w, &r0, 2, &w.a, 10 * KAS, n, P10, k + 11, 6_100);
    let (fn_, fx) = (7 * SC + 13, P10 + 3);
    let fo = place_at(&w, &order_of(&ft.bytes(), &w.b, Some(&r1), 1, fn_, fx, 0), k + 20, 7_000);
    let dl = place_at(&w, &order_of(&ft.bytes(), &w.d, None, 2, fn_, fx, 10 * KAS), k + 21, 6_500);
    let m = either_match_fee(&ft, &fo.s, fo.value as i64, &dl.s, dl.value as i64, fn_, fx, 7_000).expect("the model's match");
    let fee = m.position.x.fee_of(0);
    let leg = ft.terms.leg(fn_, fx);
    let added = take_shortfall(&r1.r.s, SIDE_A, &leg, fee.as_ref(), 0).expect("a shortfall the match can bring");
    println!("R holds {} free; the fee leg's floor and thirty days ask {} more", kas(r1.r.s.held - r1.r.s.owed - r1.r.s.floors()), kas(added));
    assert!(added > 0, "the floors bind");
    let (t1, _) = w.takes("KpfResTakeLegFee");
    let ba = Behind { reserve: &r1.r, seed: r1.seed, row: 0, take: &t1 };
    let f = coin(&w.f, k + 22);
    assert!(eb::match_behind_fee_adding(&w.lib, &ft, &fo, &dl, Some(&ba), None, &w.script("KpfOrderMatchBehindFee"), fn_, fx, added - 1, 0, w.payer(&w.f, &f)).is_err(), "a sompi less");
    let (b, _) = eb::match_behind_fee_adding(&w.lib, &ft, &fo, &dl, Some(&ba), None, &w.script("KpfOrderMatchBehindFee"), fn_, fx, added, 0, w.payer(&w.f, &f)).expect("the match bringing the shortfall");
    let sg = ok("the fee match bringing the shortfall", &b, &w.keys);
    w.stack_of("KpfResTakeLegFee", &sg);
}
