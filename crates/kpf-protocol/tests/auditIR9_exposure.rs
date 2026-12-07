//! Review IR9 of the exposure rule (commit 6346ded; docs/RESEARCH-RESERVE-EXPOSURE.md, "As built, the exposure rule"),
//! at the engine. Each test shows a path the review found; it passes when the path works as the review says.
//!
//! - `ir9_1_the_owner_cancels_*`: the owner of a reserve cancels its order when a rival shows its crossing order within
//!   the rest. The cancel needs no lock time, so it lands before any take is valid; the rival's match is then a double
//!   spend. The owner loses nothing, tries again when nobody is ready, and its friend takes the gift. A cancel is also
//!   about an eighth of a match's priority mass, so a replacement by fee per gram costs the owner little (printed).
//! - `ir9_1_a_counter_margin_*`: the orders already on the book cannot take the owner's order where it asks one basis
//!   point of counter margin above the maintenance (an order accepts the maintenance unless it says more). Only an order
//!   placed after the owner's can take it, and that is the order the owner sees and cancels against.
//! - `ir9_3_*`: an order whose take passes only where the match brings coins into the reserve. The reserve's free coins
//!   stand one sompi short of the new leg's floor: the match the tool builds (`match_behind`, no coins added) is refused
//!   by the builder and, shown to the scripts, at the take; the owner's friend adds a few sompi
//!   (`match_behind_adding`, which no command of the tool builds) and takes the gift (`ir2_3` P4: A 5.08 of 30).
//!
//! The scaffolding is `exposure.rs`'s, copied (each test file of this crate is its own crate).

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


// ---------------------------------------------------------------- IR9-1: the owner's cancel is a veto at every moment

/// `ir2_3`'s book (R 100 KAS; A long 10 at 10 in the position; B, R's owner, short behind R). B places an order behind R
/// long 10 at 20 at 7,000 while the market is 10. D, a rival, places its crossing order short 10 at 20 at 7,300, within
/// the rest, as the tool's loop does, where B sees it. B cancels at 7,599: a cancel has no lock time, and it lands; D's
/// match, valid from 7,600, is then a double spend. B places the same order again at 8,000, when no rival shows a
/// crossing order; C, acting with B, placed its own at 7,990; at 8,600 C's match lands. C is paid 71.6 KAS at 10, A 30
/// at 13, D nothing: the try that D was ready for cost B the fees of a placement and a cancel, not the gift. With P4 (one
/// unit at 1,900): C 96.52, A 5.08. Printed: the priority masses of B's cancel and D's match.
#[test]
fn ir9_1_the_owner_cancels_when_a_rival_shows_its_crossing_order() {
    let w = world();
    for (k, n, x, margin, want_a, want_c) in [(100u32, 10 * SC, P20, 10 * KAS, 30 * KAS, 7_160_000_000i64), (300, SC, 1_900 * KAS, 95 * KAS, 508_000_000, 9_652_000_000)] {
        let r0 = open(&w, &w.b, 100 * KAS, k);
        let (pa, r1) = facing(&w, &r0, 2, &w.a, 10 * KAS, 10 * SC, P10, k + 1, 6_100);
        // B's order, and D's crossing order shown within the rest.
        let bo = place_at(&w, &order(&w, &w.b, Some(&r1), 1, n, x, 0), k + 10, 7_000);
        let dl = place_at(&w, &order(&w, &w.d, None, 2, n, x, margin), k + 11, 7_300);
        let (db, _) = match_of(&w, &bo, &dl, Some(&r1), None, n, x, k + 12).expect("D's match");
        assert_eq!(db.tx.lock_time, 7_600);
        ok("D's match at the rest's end, alone", &db, &w.keys);
        // B's cancel waits for nothing: it lands at 7,599, before any take is valid.
        let fc = coin(&w.b, k + 13);
        let cb = eb::cancel_behind(&w.lib, &bo, &w.script("KpfOrderCancelBehind"), w.payer(&w.b, &fc)).expect("B's cancel");
        assert_eq!(cb.tx.lock_time, 0, "a cancel has no lock time");
        let mut ledger = Ledger::new(&w);
        let csg = ledger.land("B's cancel at 7,599", &cb, &w.keys).expect("B's cancel lands before the rest's end");
        let lost = ledger.land("D's match at 7,600", &db, &w.keys).expect_err("D's match after B's cancel");
        assert!(lost.contains("which a transaction that landed before it spent"), "{lost}");
        let dsg = db.sign(&w.keys).unwrap();
        println!(
            "priority mass: B's cancel {} ({} bytes), D's match {} ({} bytes): {:.1} times; at one fee per gram the cancel costs {:.1} % of the match",
            csg.mass.priority_mass,
            csg.mass.size,
            dsg.mass.priority_mass,
            dsg.mass.size,
            dsg.mass.priority_mass as f64 / csg.mass.priority_mass as f64,
            100.0 * csg.mass.priority_mass as f64 / dsg.mass.priority_mass as f64
        );
        assert!(dsg.mass.priority_mass > 3 * csg.mass.priority_mass, "a cancel is far lighter than a match");
        // B tries again when no rival shows a crossing order. C's was placed before B's order.
        let co = place_at(&w, &order(&w, &w.c, None, 2, n, x, margin), k + 14, 7_990);
        let bo2 = place_at(&w, &order(&w, &w.b, Some(&r1), 1, n, x, 0), k + 15, 8_000);
        let (cm, mm) = match_of(&w, &bo2, &co, Some(&r1), None, n, x, k + 16).expect("C's match");
        assert_eq!(cm.tx.lock_time, 8_600);
        let mut ledger = Ledger::new(&w);
        let msg = ledger.land("C's match", &cm, &w.keys).expect("C's match lands: no rival raced it");
        let e = wrote(&w, &msg, &mm, 8_610);
        assert_eq!(e.pos.s.x.b_key, xk(&w.c), "the position is C's");
        let mut run = Run { w: &w, r: e.ra.clone().unwrap(), claims: vec![], k: k + 50 };
        let ac = run.close(&e.pos, P10, T0);
        let aa = run.close(&pa, P13, T1);
        let got = run.finish();
        let a_total = aa.paid + got.get(&xk(&w.a)).copied().unwrap_or(0);
        let c_total = ac.paid + got.get(&xk(&w.c)).copied().unwrap_or(0);
        let d_total = got.get(&xk(&w.d)).copied().unwrap_or(0);
        println!("the owner cancelled when D showed its hand and tried again: C paid {}, A {} of 30, D {}", kas(c_total), kas(a_total), kas(d_total));
        assert_eq!((a_total, c_total, d_total), (want_a, want_c, 0), "the gift went to the owner's friend");
    }
}

// ---------------------------------------------------------------- IR9-3: an order only a match that adds coins takes

/// `ir2_3`'s book. R holds 100 KAS, owes nothing and keeps A's floor of 5: 95 free. B's order behind R is long one unit
/// at 1,900 KAS and 20 sompi, whose floor is 95 KAS and one sompi: one sompi more than R holds free. The match the tool
/// builds (`match_behind`, as the loop and `order match` do) is refused by the builder at the floors; shown to the
/// scripts with no coins added, the take refuses it. C's match, built by `match_behind_adding` (a builder no command of
/// the tool calls), brings the shortfall into R (one sompi) and lands at the rest's end. C closes at 10, A at 13: C is
/// paid about 96.5 KAS, A about 5.1 of 30, as P4 of rebuild D. A stranger with the tool could only trade the order at the
/// market (the floor of a leg at 10 is far smaller), which the owner sees within the rest (IR9-1).
#[test]
fn ir9_3_an_order_only_a_match_that_adds_coins_takes() {
    let w = world();
    let k = 500u32;
    let r0 = open(&w, &w.b, 100 * KAS, k);
    let (pa, r1) = facing(&w, &r0, 2, &w.a, 10 * KAS, 10 * SC, P10, k + 1, 6_100);
    let free = r1.r.s.held - r1.r.s.owed - r1.r.s.floors();
    assert_eq!(free, 95 * KAS, "R's free coins");
    // (A floor is the leg's worth at 5 %, rounded up: at x = 20 (free + 1) it is free + 1.)
    let (n, x) = (SC, 20 * (free + 1));
    let bo = place_at(&w, &order(&w, &w.b, Some(&r1), 1, n, x, 0), k + 10, 7_000);
    let co = place_at(&w, &order(&w, &w.c, None, 2, n, x, x / 10), k + 11, 6_990);
    let dl = place_at(&w, &order(&w, &w.d, None, 2, n, x, x / 10), k + 12, 7_300);
    // The match the tool builds: refused at the floors.
    let err = match_of(&w, &bo, &dl, Some(&r1), None, n, x, k + 13).err().expect("the builder refuses the plain match");
    assert!(err.to_string().contains("the floors"), "{err}");
    // The least the match must bring into R.
    let tpl = w.tpl();
    let leg = tpl.leg(n, x);
    let added = (1..=10_000i64).find(|a| take_adding(&r1.r.s, SIDE_A, &leg, None, 0, *a).is_ok()).expect("a few sompi");
    println!("R holds {} free; the new leg's floor asks {} more: the match must bring {added} sompi into R", kas(free), kas(added));
    assert_eq!(added, 1);
    // Shown to the scripts with no coins added (R written as the take writes it, its holding unchanged): refused.
    let mut plain = take_adding(&r1.r.s, SIDE_A, &leg, None, 0, added).unwrap();
    plain.held -= added;
    let m = either_match(&tpl, &bo.s, bo.value as i64, &dl.s, dl.value as i64, n, x).unwrap();
    let (t1, _) = w.takes("KpfResTakeLeg");
    let ba = Behind { reserve: &r1.r, seed: r1.seed, row: 0, take: &t1 };
    let f = coin(&w.f, k + 14);
    let forged = eb::match_behind_as(&w.lib, &tpl.bytes(), &bo, &dl, Some(&ba), None, &w.script("KpfOrderMatchBehind"), n, x, &m, Some(&plain), None, w.payer(&w.f, &f)).unwrap();
    assert_eq!(forged.tx.lock_time, 7_600);
    refused("D's match with nothing added, shown to the scripts", &forged, &w.keys, input_of(&forged, "KpfResTakeLeg"));
    // C's match brings the sompi and lands at the rest's end.
    let f = coin(&w.f, k + 15);
    let (cb, mb) = eb::match_behind_adding(&w.lib, &tpl, &bo, &co, Some(&ba), None, &w.script("KpfOrderMatchBehind"), n, x, added, 0, w.payer(&w.f, &f)).expect("C's match, adding");
    assert_eq!(cb.tx.lock_time, 7_600);
    let mut ledger = Ledger::new(&w);
    let sg = ledger.land("C's match, adding one sompi", &cb, &w.keys).expect("C's match lands");
    let e = wrote(&w, &sg, &mb, 7_610);
    assert_eq!(e.pos.s.x.b_key, xk(&w.c));
    let mut run = Run { w: &w, r: e.ra.clone().unwrap(), claims: vec![], k: k + 50 };
    let ac = run.close(&e.pos, P10, T0);
    let aa = run.close(&pa, P13, T1);
    let got = run.finish();
    let a_total = aa.paid + got.get(&xk(&w.a)).copied().unwrap_or(0);
    let c_total = ac.paid + got.get(&xk(&w.c)).copied().unwrap_or(0);
    println!("an order only a match that adds coins takes: C paid {}, A {} of 30", kas(c_total), kas(a_total));
    assert!(c_total > 95 * KAS && a_total < 6 * KAS, "C {} A {}", kas(c_total), kas(a_total));
}

// ---------------------------------------------------------------- IR9-1: the standing book cannot take it

/// The race is not open to the orders already on the book. An order of a side in the position accepts, unless it says
/// otherwise, a counter margin of the maintenance at the most (its margin cap 0: 500 basis points here). B's order behind
/// R asks 501, one basis point more (within the cap of 1,000). D's standing sell, placed at 6,000, long before B's order,
/// with margin enough, cannot take it: the builder refuses the match and, shown to the scripts, `KpfOrderMatchBehind`
/// refuses it at the margin cap. Only an order placed after B's, with a margin cap of 501 or more, takes it: D's fresh
/// order at 7,300 does, alone, at the rest's end. That fresh order is the one B sees within the rest and cancels against
/// (`ir9_1_the_owner_cancels_when_a_rival_shows_its_crossing_order`).
#[test]
fn ir9_1_a_counter_margin_above_the_maintenance_shuts_out_the_standing_book() {
    let w = world();
    let k = 700u32;
    let n = 10 * SC;
    let r0 = open(&w, &w.b, 100 * KAS, k);
    let (_, r1) = facing(&w, &r0, 2, &w.a, 10 * KAS, n, P10, k + 1, 6_100);
    let standing = place_at(&w, &order(&w, &w.d, None, 2, n, P20, 30 * KAS), k + 10, 6_000);
    // With the maintenance asked, the standing sell takes B's order.
    let plain = place_at(&w, &order(&w, &w.b, Some(&r1), 1, n, P20, 0), k + 11, 7_000);
    let (b, _) = match_of(&w, &plain, &standing, Some(&r1), None, n, P20, k + 12).expect("the standing sell takes an order asking the maintenance");
    ok("the standing sell, B asking the maintenance", &b, &w.keys);
    // One basis point more: the standing book is shut out.
    let bo = place_at(&w, &EitherOrder { counter_margin: 501, ..order(&w, &w.b, Some(&r1), 1, n, P20, 0) }, k + 13, 7_000);
    let err = match_of(&w, &bo, &standing, Some(&r1), None, n, P20, k + 14).err().expect("the builder refuses");
    println!("the standing sell and B's order asking 501 bp: {err}");
    // (The match as the scripts see it: the model's position and take, of a copy of the standing sell that accepted 501;
    // the scripts are shown the standing sell as it is.)
    let tpl = w.tpl();
    let accepting = EitherOrder { margin_cap: 501, ..standing.s };
    let m = either_match(&tpl, &bo.s, bo.value as i64, &accepting, standing.value as i64, n, P20).expect("the model's match of the copy");
    let ra = take(&r1.r.s, SIDE_A, &tpl.leg(n, P20), 0).expect("R's take");
    let (t1, _) = w.takes("KpfResTakeLeg");
    let ba = Behind { reserve: &r1.r, seed: r1.seed, row: 0, take: &t1 };
    let f = coin(&w.f, k + 15);
    let forged = eb::match_behind_as(&w.lib, &tpl.bytes(), &bo, &standing, Some(&ba), None, &w.script("KpfOrderMatchBehind"), n, P20, &m, Some(&ra), None, w.payer(&w.f, &f)).expect("built");
    refused("the standing sell, B asking 501 bp, shown to the scripts", &forged, &w.keys, input_of(&forged, "KpfOrderMatchBehind"));
    // A fresh order that accepts 501 takes it.
    let fresh = place_at(&w, &EitherOrder { margin_cap: 501, ..order(&w, &w.d, None, 2, n, P20, 30 * KAS) }, k + 16, 7_300);
    let (b, _) = match_of(&w, &bo, &fresh, Some(&r1), None, n, P20, k + 17).expect("a fresh order accepting 501 bp");
    ok("D's fresh order accepting 501 bp", &b, &w.keys);
}
