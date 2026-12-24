//! The exposure rule at the engine (docs/RESEARCH-RESERVE-EXPOSURE.md, built after rebuild D in place of the entry
//! dispute): a side behind a reserve enters a position only through its own order of tag 32 that stood unspent 600 DAA
//! since it landed (`REST_DAA`), in the clear, where anyone could take it first; an order spent and written again (a part
//! filled, a new price) waits again; its expiry, where it has one, leaves it takeable 600 DAA more (`OPEN_DAA`); it asks
//! the other side the maintenance of counter margin and no more (review IR9-1); and the reserve's own output stood
//! unspent 20 DAA (`QUIET_DAA`, the jam). Its owner cancels it no sooner than 1,200 DAA after it landed (the firm
//! order, `KpfOrderCancel`; review IR9-1). `KpfResTakeLeg` and `KpfResTakeLeg` hold it by the lock time; `KpfOrderPlace` shows
//! a reserve's order's terms whole.
//!
//! Each test runs real transactions through the rusty-kaspa engine by the builders of `either_build`, as
//! `auditIR7_rebuildD.rs` runs them, and asserts the script's verdict, the model's, and what each key is paid. A take
//! before its time is the transaction the builder would build, with its lock time set one DAA early. A race of two
//! matches for one order is run on a small ledger of the registry's outputs (`Ledger`): both are taken by the scripts;
//! the first to land spends the order and the reserve, and the second is then refused by every node as a double spend.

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
        kpf_protocol::split::any(&self.scripts, name).unwrap_or_else(|| panic!("{name}"))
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
        let d = (0..sg.tx.inputs.len()).filter(|i| sg.input_labels.get(*i).is_some_and(|l| kpf_protocol::split::whole_label(l) == kpf_protocol::split::whole_label(name))).map(|i| stack::deepest_at(sg, i).1).max().unwrap_or(0);
        let mut m = self.most.borrow_mut();
        let e = m.entry(kpf_protocol::split::whole_label(name)).or_insert(0);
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
    let (g, lib) = eb::either_lib_genesis(1, 13 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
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
    // (Every other part of its source refuses what this one takes: docs/DESIGN-SPLIT.md, decision 267.)
    b.refused_by_other_parts(keys).unwrap_or_else(|e| panic!("{what}: {e}"));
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
    kpf_protocol::split::most_len(name)
}
/// `b` with its lock time `t`: the same transaction sent at another moment.
fn at_lock(b: &OBuilt, t: u64) -> OBuilt {
    let mut f = b.clone();
    f.tx.lock_time = t;
    f
}
/// The input of `b` that runs `name` (the first).
fn input_of(b: &OBuilt, name: &str) -> usize {
    b.input_labels.iter().position(|l| l == name || kpf_protocol::split::part(l).is_some_and(|p| p.source == name)).unwrap_or_else(|| panic!("no input runs {name}"))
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

/// `o`'s cancel by its owner `who` as the builder builds it (`checked`), or as the scripts are shown it whatever the
/// builder says (a test's forgery): behind `r`, its firm end in a copy of its book's match beside the first copy of its
/// book's take (review IR10-1); with no reserve, by `KpfOrderCancel`.
fn cancel_of(w: &W, o: &OLive<EitherOrder>, r: Option<&OLive<Reserve>>, who: &Keypair, f: &[KeyUtxo], checked: bool) -> kpf_protocol::error::Result<OBuilt> {
    let terms = shown(&o.s.tpl);
    let (m, t) = eb::MATCH_BEHIND;
    let take = w.takes(t).0;
    let end = w.script("KpfOrderEndFirmBehind");
    let firm = r.map(|r| eb::Firm { reserve: r, take: &take, end: &end, terms: &terms });
    let script = if r.is_some() { w.script(m) } else { w.script("KpfOrderCancel") };
    if checked {
        eb::cancel_behind(&w.lib, o, firm.as_ref(), &script, w.payer(who, f))
    } else {
        eb::cancel_behind_as(&w.lib, o, firm.as_ref(), &script, w.payer(who, f))
    }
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
        fee: 0,
        first: 0,
        seed: [0; 8],
    }
}
fn order(w: &W, owner: &Keypair, r: Option<&Opened>, way: i64, units: i64, limit: i64, margin: i64) -> EitherOrder {
    order_of(&w.tpl().bytes(), owner, r, way, units, limit, margin)
}

/// The placement of `o`, as the builder shows it (a reserve's order its terms whole).
fn placement(w: &W, o: &EitherOrder, n: u32) -> OBuilt {
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let f = coin(w.who_of(&o.owner), n);
    eb::place_behind(&w.lib, &anchor, &w.script("KpfOrderPlace"), o, &shown(&o.tpl), w.payer(w.who_of(&o.owner), &f)).expect("a placement")
}
/// `o` placed: it landed at `daa`.
fn place_at(w: &W, o: &EitherOrder, n: u32, daa: u64) -> OLive<EitherOrder> {
    let sg = ok("an order placed", &placement(w, o, n), &w.keys);
    w.stack_of("KpfOrderPlace", &sg);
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
    let mut m = either_match(&tpl, &long.s, long.value as i64, &short.s, short.value as i64, n, x).expect("the model's match").born([long.s.seed, short.s.seed], [long.daa as i64, short.daa as i64]);
    // (Both side times the later landing of the two orders, made even, as the match writes them: docs/DESIGN-EXIT-ONE.md, 2.2 (E).)
    m.position.x = m.position.x.stamped(kpf_protocol::bilateral::match_stamp(long.daa, short.daa));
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

// ---------------------------------------------------------------- the model

/// The model's numbers: the rest, the open time and the quiet are the library's (600, 600 and 20 DAA); a take may land
/// at the later of its order's landing and 600 and its reserve's and 20; the counter margin cap is the maintenance (500
/// basis points at the reference terms: review IR9-1); the expiry leaves the order takeable 600 DAA after its rest; a
/// cancel lands at the later of the order's landing and 1,200 and its reserve's and 40. An order of a side in the
/// position is held to none of it.
#[test]
fn x_model_numbers() {
    assert_eq!((REST_DAA, OPEN_DAA, QUIET_DAA), (600, 600, 20));
    assert_eq!(takeable_from(7_000, 6_000), 7_600, "the order's rest");
    assert_eq!(takeable_from(7_000, 7_595), 7_615, "the reserve's quiet");
    assert_eq!(counter_margin_cap(&terms()), 500);
    assert_eq!(counter_margin_cap(&XTerms { mmr_bps: 800, ..terms() }), 800, "the maintenance");
    assert_eq!(firm_until(7_000, 6_000), 8_200, "the order firm 1,200 DAA");
    assert_eq!(firm_until(7_000, 8_170), 8_210, "the reserve's quiet twice");
    let w = world();
    let r = open(&w, &w.b, 100 * KAS, 1);
    let o = order(&w, &w.b, Some(&r), 1, 10 * SC, P10, 0);
    assert!(o.exposed(&terms(), 7_000).is_ok());
    assert!(EitherOrder { counter_margin: 501, ..o }.exposed(&terms(), 7_000).is_err());
    assert!(EitherOrder { counter_margin: 500, ..o }.exposed(&terms(), 7_000).is_ok());
    assert!(EitherOrder { expiry: 8_199, ..o }.exposed(&terms(), 7_000).is_err());
    assert!(EitherOrder { expiry: 8_200, ..o }.exposed(&terms(), 7_000).is_ok());
    let mine = order(&w, &w.a, None, 2, 10 * SC, P10, 10 * KAS);
    assert!(EitherOrder { counter_margin: 5_000, expiry: 7_001, ..mine }.exposed(&terms(), 7_000).is_ok(), "a side in the position is not held to it");
}

// ---------------------------------------------------------------- 1. a take before the rest

/// A take before the rest is refused; at the rest's end it is taken. B's order behind R lands at 7,000; A's order in
/// the position landed long before. The builder sets the match's lock time to 7,600; the same match at 7,599 is refused
/// at the take (`KpfResTakeLeg`), at 7,600 taken. The order of the side in the position is read for no time.
#[test]
fn x_take_before_the_rest_refused() {
    let w = world();
    let r = open(&w, &w.b, 100 * KAS, 10);
    let ro = place_at(&w, &order(&w, &w.b, Some(&r), 2, 10 * SC, P10, 0), 11, 7_000);
    let fo = place_at(&w, &order(&w, &w.a, None, 1, 10 * SC, P10, 10 * KAS), 12, 6_000);
    let (b, _) = match_of(&w, &fo, &ro, None, Some(&r), 10 * SC, P10, 13).expect("a match");
    assert_eq!(b.tx.lock_time, 7_600, "the builder's lock time: the order's landing and 600");
    let take = input_of(&b, "KpfResTakeLeg");
    refused("the take one DAA before the rest's end", &at_lock(&b, 7_599), &w.keys, take);
    refused("the take at the order's landing", &at_lock(&b, 7_000), &w.keys, take);
    let sg = ok("the take at the rest's end", &b, &w.keys);
    println!("a take at the rest's end: {} bytes; the take's stack {}", sg.mass.size, w.stack_of("KpfResTakeLeg", &sg));
}

// ---------------------------------------------------------------- 2. ir2_3's drain goes to the first taker

/// `ir2_3`'s book (docs/ECONOMICS-AS-BUILT.md, 2c; R 100 KAS; A long 10 at 10 in the position; B short behind R). B, R's
/// owner, places an order behind R long 10 at 20 while the market is 10, and C, acting with B, has its crossing order
/// ready. Under the exposure rule nobody may take B's order for 600 DAA, and in that minute its terms are in the clear.
/// D, a stranger, places its own crossing order. C's match before the rest's end is refused. At the rest's end both
/// matches are taken by the scripts; D's lands first, and C's is then refused as a double spend. D closes at 10 and is
/// paid what C would have been (its floor 10 at once, then by the level: 71.6 KAS); C nothing; A, closing at 13, its 30.
/// The owner's coalition gets nothing back, so the drain stops paying the owner: whoever takes first is paid, not the
/// owner's friend. The coins still leave R: the honest limit of the rule. The owner's worst (P4: one unit at 1,900, its
/// floor 95 taking all R holds free) runs the same: D 96.52, C nothing, A 5.08, its floor and its share: what the rule
/// does not change is an owner that gives its free coins to whoever is first. Printed: the share of the races C must win
/// for the drain to pay the owner (`s* = W0 / G`, W0 the 70.8 KAS the owner keeps where it pays A its 30).
#[test]
fn x_ir2_3_drain_goes_to_the_first_taker() {
    let w = world();
    let (a1, d1, c1) = drain(&w, 100, 10 * SC, P20, 10 * KAS);
    println!("ir2_3 under the exposure rule (P1, 10 at 20): the first taker D paid {}, the owner's friend C {}, A {} of 30", kas(d1), kas(c1), kas(a1));
    assert_eq!((a1, d1, c1), (30 * KAS, 7_160_000_000, 0), "A 30, the rival D 71.6, the owner's friend C nothing");
    let (a4, d4, c4) = drain(&w, 300, SC, 1_900 * KAS, 95 * KAS);
    println!("the owner's worst (P4, 1 at 1,900): D paid {}, C {}, A {}", kas(d4), kas(c4), kas(a4));
    assert_eq!((a4, d4, c4), (508_000_000, 9_652_000_000, 0), "A 5.08, D 96.52, C nothing");
    let w0 = 7_080_000_000f64;
    println!("the share of the races C must win for the drain to pay the owner: P1 {:.3}, P4 {:.3}", w0 / d1 as f64, w0 / d4 as f64);
}

/// `ir2_3`'s book with B's order behind R of `n` units at `x` (long), C and the stranger D each with a crossing order
/// short with `margin`; D's match lands first. What A (closing at 13), D (closing at 10) and C were paid in all.
fn drain(w: &W, k: u32, n: i64, x: i64, margin: i64) -> (i64, i64, i64) {
    let r0 = open(w, &w.b, 100 * KAS, k);
    let (pa, r1) = facing(w, &r0, 2, &w.a, 10 * KAS, 10 * SC, P10, k + 1, 6_100);
    assert_eq!(r1.r.daa, 6_710, "R after A's entry landed at 6,710");
    // B's order behind R landed at 7,000; C's crossing order ready before it.
    let bo = place_at(w, &order(w, &w.b, Some(&r1), 1, n, x, 0), k + 10, 7_000);
    let co = place_at(w, &order(w, &w.c, None, 2, n, x, margin), k + 11, 6_990);
    // D reads B's order in the clear within the rest, judges it off the market, and places its own crossing order.
    let dl = place_at(w, &order(w, &w.d, None, 2, n, x, margin), k + 12, 7_300);
    // C's match at once, and one DAA before the rest's end: refused at the take.
    let (cb, _) = match_of(w, &bo, &co, Some(&r1), None, n, x, k + 13).expect("C's match");
    assert_eq!(cb.tx.lock_time, 7_600);
    let take = input_of(&cb, "KpfResTakeLeg");
    refused("C's match at once", &at_lock(&cb, 7_001), &w.keys, take);
    refused("C's match a DAA early", &at_lock(&cb, 7_599), &w.keys, take);
    // At the rest's end: both matches are taken by the scripts; D's lands first.
    let (db, dm) = match_of(w, &bo, &dl, Some(&r1), None, n, x, k + 14).expect("D's match");
    assert_eq!(db.tx.lock_time, 7_600);
    ok("C's match at the rest's end, alone", &cb, &w.keys);
    let mut ledger = Ledger::new(w);
    let dsg = ledger.land("D's match", &db, &w.keys).expect("D's match lands first");
    let lost = ledger.land("C's match", &cb, &w.keys).expect_err("C's match after D's");
    assert!(lost.contains("which a transaction that landed before it spent"), "{lost}");
    let e = wrote(w, &dsg, &dm, 7_610);
    assert_eq!(e.pos.s.x.b_key, xk(&w.d), "the position is D's");
    let r2 = e.ra.expect("R took D's leg");
    // D closes at 10; A at 13; every claim paid as due, a part below a note's least ended by its key.
    let mut run = Run { w, r: r2, claims: vec![], k: k + 50 };
    let ad = run.close(&e.pos, P10, T0);
    let aa = run.close(&pa, P13, T1);
    let got = run.finish();
    let a_total = aa.paid + got.get(&xk(&w.a)).copied().unwrap_or(0);
    let d_total = ad.paid + got.get(&xk(&w.d)).copied().unwrap_or(0);
    let c_total = got.get(&xk(&w.c)).copied().unwrap_or(0);
    (a_total, d_total, c_total)
}

/// The same book, where the side facing R takes the prize itself (the founder's word: the tool's own loop takes an
/// off-market order of a reserve it faces): A's second order, short 10 at 20, takes B's order at the rest's end. A is
/// paid 30 on its first position at 13 and 71.6 on its second at 10, 101.6 in all. A trade at the market is no more
/// (review IR20-1 and IR20-3): A's order short 10 at 10 crosses B's long at 20, which rests, and every match of the two
/// writes B's limit, 20; at 10 the model refuses it (the script too: auditIR20_one_book's ir20_3).
#[test]
fn x_ir2_3_taken_by_the_facing_side_or_traded_at_the_market() {
    let w = world();
    let n = 10 * SC;
    // A takes the prize.
    let r0 = open(&w, &w.b, 100 * KAS, 200);
    let (pa, r1) = facing(&w, &r0, 2, &w.a, 10 * KAS, n, P10, 201, 6_100);
    let bo = place_at(&w, &order(&w, &w.b, Some(&r1), 1, n, P20, 0), 210, 7_000);
    let ao = place_at(&w, &order(&w, &w.a, None, 2, n, P20, 10 * KAS), 211, 7_200);
    let e = enter(&w, &bo, &ao, Some(&r1), None, n, P20, 212);
    let mut run = Run { w: &w, r: e.ra.clone().unwrap(), claims: vec![], k: 250 };
    let a2 = run.close(&e.pos, P10, T0);
    let a1 = run.close(&pa, P13, T1);
    let got = run.finish();
    let a_total = a1.paid + a2.paid + got.get(&xk(&w.a)).copied().unwrap_or(0);
    println!("A takes the prize itself: A paid {} on its two positions", kas(a_total));
    assert_eq!(a_total, 30 * KAS + 7_160_000_000, "A 30 and 71.6");
    // No trade at the market: A's order at 10 meets B's at 20, B's limit written.
    let r0 = open(&w, &w.b, 100 * KAS, 300);
    let (_, r1) = facing(&w, &r0, 2, &w.a, 10 * KAS, n, P10, 301, 6_100);
    let bo = place_at(&w, &order(&w, &w.b, Some(&r1), 1, n, P20, 0), 310, 7_000);
    let ao = place_at(&w, &order(&w, &w.a, None, 2, n, P10, 10 * KAS), 311, 7_200);
    let why = match_of(&w, &bo, &ao, Some(&r1), None, n, P10, 312).err().expect("at the market: refused").to_string();
    assert!(why.contains("the resting order's limit"), "{why}");
    let e = enter(&w, &bo, &ao, Some(&r1), None, n, P20, 312);
    assert_eq!(e.pos.s.x.legs[0].entry, P20, "B's limit written, A's crossing order at 10 notwithstanding");
}

// ---------------------------------------------------------------- 3. the reverse hole

/// The reverse hole closes (section 3): C rests a sell, short 1 unit at 1,000 KAS, since long before; B's fresh buy behind
/// R at 1,000 matched with it at once is refused, for R pays only at its own limit after that limit stood a minute in
/// the clear. After the rest a stranger D's fresh sell at 1,000 takes it first; C's match is then a double spend. The
/// price R pays is B's own visible limit.
#[test]
fn x_reverse_hole_refused() {
    let w = world();
    let r = open(&w, &w.b, 100 * KAS, 400);
    let p1000 = 1_000 * KAS;
    let co = place_at(&w, &order(&w, &w.c, None, 2, SC, p1000, 50 * KAS), 401, 6_000);
    let bo = place_at(&w, &order(&w, &w.b, Some(&r), 1, SC, p1000, 0), 402, 7_000);
    let (cb, _) = match_of(&w, &bo, &co, Some(&r), None, SC, p1000, 403).expect("C's match");
    let take = input_of(&cb, "KpfResTakeLeg");
    refused("B's fresh buy matched with C's resting sell at once", &at_lock(&cb, 7_000), &w.keys, take);
    // D's fresh sell, placed in the rest, matches B's buy at 1,000 at the rest's end, and lands first.
    let dl = place_at(&w, &order(&w, &w.d, None, 2, SC, p1000, 50 * KAS), 404, 7_300);
    let (db, dm) = match_of(&w, &bo, &dl, Some(&r), None, SC, p1000, 405).expect("D's match");
    let mut ledger = Ledger::new(&w);
    let sg = ledger.land("D's match", &db, &w.keys).expect("D's match lands");
    assert!(ledger.land("C's match", &cb, &w.keys).is_err(), "C's match after D's: a double spend");
    let e = wrote(&w, &sg, &dm, 7_610);
    assert_eq!((e.pos.s.x.b_key, e.pos.s.x.legs[0].entry), (xk(&w.d), p1000), "the leg D took, at B's own limit");
}

// ---------------------------------------------------------------- 4. a new price or a part waits again

/// A re-priced order restarts the rest, and so does what rests of an order after a part: B's order behind R lands at
/// 7,000; B cancels it once it is firm no more, at 8,200 (1,199 DAA after its landing the cancel is refused), and places
/// another at 11 KAS, which lands at 8,400. The new order matched at 8,800 (the old one's rest less the new one's) is
/// refused; at 9,000 taken. Then B's order of 10 units, 4 taken at its rest's end by A: what rests of it
/// (6 units) landed with the match, at 8,610; C's match of the 6 at 9,209 is refused, at 9,210 taken.
#[test]
fn x_new_price_or_a_part_starts_the_rest_again() {
    let w = world();
    let n = 10 * SC;
    let r = open(&w, &w.b, 300 * KAS, 500);
    let old = place_at(&w, &order(&w, &w.b, Some(&r), 2, n, P10, 0), 501, 7_000);
    let fc = coin(&w.b, 502);
    let cb = cancel_of(&w, &old, Some(&r.r), &w.b, &fc, true).unwrap();
    assert_eq!(cb.tx.lock_time, 8_200, "firm 1,200 DAA");
    refused("B cancels its order 1,199 DAA after it landed", &at_lock(&cb, 8_199), &w.keys, 1);
    ok("B cancels its order", &cb, &w.keys);
    let new = place_at(&w, &order(&w, &w.b, Some(&r), 2, n, 1_100_000_000, 0), 503, 8_400);
    let ao = place_at(&w, &order(&w, &w.a, None, 1, n, 1_100_000_000, 15 * KAS), 504, 6_000);
    let (b, _) = match_of(&w, &ao, &new, None, Some(&r), n, 1_100_000_000, 505).expect("a match");
    assert_eq!(b.tx.lock_time, 9_000, "the new order's own rest");
    let take = input_of(&b, "KpfResTakeLeg");
    refused("the new price at the old order's rest", &at_lock(&b, 7_600), &w.keys, take);
    refused("the new price a DAA early", &at_lock(&b, 8_999), &w.keys, take);
    ok("the new price at its own rest's end", &b, &w.keys);
    // A part: 4 of 10 taken at the rest's end; the rest written at the match's landing waits again.
    let r2 = open(&w, &w.b, 300 * KAS, 520);
    // (A side behind's order keeps one least a match: two leasts for a part and its rest.)
    let bo = place_at(&w, &EitherOrder { margin: 2 * BEHIND_LEAST, ..order(&w, &w.b, Some(&r2), 2, n, P10, 0) }, 521, 8_000);
    let a4 = place_at(&w, &order(&w, &w.a, None, 1, 4 * SC, P10, 5 * KAS), 523, 8_000);
    let (b4, m4) = match_of(&w, &a4, &bo, None, Some(&r2), 4 * SC, P10, 524).expect("4 units");
    assert_eq!(b4.tx.lock_time, 8_600);
    let sg = ok("4 units at the rest's end", &b4, &w.keys);
    let e = wrote(&w, &sg, &m4, 8_610);
    let rest = e.rests.first().cloned().expect("what rests of B's order");
    let r3 = Opened { r: e.rb.unwrap(), seed: r2.seed };
    assert_eq!((rest.s.left, rest.daa), (6 * SC, 8_610));
    let c6 = place_at(&w, &order(&w, &w.c, None, 1, 6 * SC, P10, 7 * KAS), 525, 8_000);
    let (b6, _) = match_of(&w, &c6, &rest, None, Some(&r3), 6 * SC, P10, 526).expect("6 units");
    assert_eq!(b6.tx.lock_time, 9_210, "what rests waits again from its own landing");
    refused("the rest a DAA early", &at_lock(&b6, 9_209), &w.keys, input_of(&b6, "KpfResTakeLeg"));
    ok("the rest at its own rest's end", &b6, &w.keys);
}

// ---------------------------------------------------------------- 5. the jam

/// The jam is refused: B's order behind R lands at 7,000; B adds to R so that its addition lands at 7,595, just before
/// the rest ends, and only a take built on R's new output can land. A take must find R's output 20 DAA old: built on the
/// new output, at 7,600 it is refused, at 7,615 taken. Everyone waits the same 2 seconds and builds on the same output.
#[test]
fn x_jam_refused() {
    let w = world();
    let r = open(&w, &w.b, 100 * KAS, 600);
    let bo = place_at(&w, &order(&w, &w.b, Some(&r), 2, 10 * SC, P10, 0), 601, 7_000);
    let ao = place_at(&w, &order(&w, &w.a, None, 1, 10 * SC, P10, 10 * KAS), 602, 6_000);
    let fb = coin(&w.b, 603);
    let (db, next) = thb::reserve_deposit(&w.lib, &r.r, &w.script("KpfBackedDeposit"), KAS, w.payer(&w.b, &fb)).expect("an addition");
    let dsg = ok("B adds 1 KAS to R", &db, &w.keys);
    let jammed = Opened { r: find(&w, &dsg, &next.hash(), next, 7_595), seed: r.seed };
    let (b, _) = match_of(&w, &ao, &bo, None, Some(&jammed), 10 * SC, P10, 604).expect("a match on R's new output");
    assert_eq!(b.tx.lock_time, 7_615, "R's quiet: its landing and 20");
    let take = input_of(&b, "KpfResTakeLeg");
    refused("a take at the rest's end, R spent 5 DAA before", &at_lock(&b, 7_600), &w.keys, take);
    refused("a take a DAA before R's quiet", &at_lock(&b, 7_614), &w.keys, take);
    ok("a take once R stood 20 DAA", &b, &w.keys);
}

// ---------------------------------------------------------------- 6. what a reserve's order may ask, and its expiry

/// The counter margin a reserve's order asks is capped at the maintenance, 500 basis points here (review IR9-1): an
/// order behind R that asks 501 is refused by the builder and, shown to the scripts all the same, at the take; at 500 it
/// is taken. An expiry inside the rest and 600 DAA after is refused (the touch-rule lesson: an order hidden as it becomes
/// takeable); at the rest's end and 600 taken; no expiry taken.
#[test]
fn x_counter_margin_cap_and_expiry() {
    let w = world();
    let n = 10 * SC;
    let r = open(&w, &w.b, 300 * KAS, 700);
    // (A accepts a counter margin up to 1,100 basis points: the match's own cap is not what is tested.)
    let ao = place_at(&w, &EitherOrder { margin_cap: 1_100, ..order(&w, &w.a, None, 1, n, P10, 11 * KAS) }, 701, 6_000);
    for (k, cm, expiry, good) in [(0u32, 501i64, 0i64, false), (1, 500, 0, true), (2, 0, 8_199, false), (3, 0, 8_200, true), (4, 0, 0, true)] {
        let o = EitherOrder { counter_margin: cm, expiry, ..order(&w, &w.b, Some(&r), 2, n, P10, 0) };
        let bo = place_at(&w, &o, 710 + 3 * k, 7_000);
        let built = match_of(&w, &ao, &bo, None, Some(&r), n, P10, 711 + 3 * k);
        assert_eq!(built.is_ok(), good, "the builder: counter margin {cm}, expiry {expiry}");
        let b = match_shown(&w, &ao, &bo, None, Some(&r), n, P10, 712 + 3 * k);
        assert_eq!(b.tx.lock_time, 7_600);
        if good {
            ok(&format!("counter margin {cm}, expiry {expiry}"), &b, &w.keys);
        } else {
            refused(&format!("counter margin {cm}, expiry {expiry}"), &b, &w.keys, input_of(&b, "KpfResTakeLeg"));
        }
    }
}

// ---------------------------------------------------------------- 7. the terms in the clear

/// The order's terms are on chain in the clear: an order behind R placed with its terms' hash alone is refused at the
/// placement (`KpfOrderPlace`); with the terms whole (201 bytes) taken, an order with a fee too (one book a market: its
/// fee is in its state, its terms the 201 bytes). An order
/// of a side in the position may still show the hash alone.
#[test]
fn x_terms_in_the_clear() {
    let w = world();
    let r = open(&w, &w.b, 100 * KAS, 800);
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(801), daa: 6_000 };
    let o = order(&w, &w.b, Some(&r), 2, 10 * SC, P10, 0);
    let f = coin(&w.b, 801);
    let hashed = eb::place_behind_shown(&w.lib, &anchor, &w.script("KpfOrderPlace"), &o, &o.tpl, w.payer(&w.b, &f)).unwrap();
    refused("a reserve's order placed with its terms' hash alone", &hashed, &w.keys, 1);
    let whole = placement(&w, &o, 802);
    let sg = ok("a reserve's order placed with its terms whole", &whole, &w.keys);
    let hs = hashed.sign(&w.keys).unwrap();
    println!("a reserve's placement with its terms whole: {} bytes, with the hash alone {} bytes", sg.mass.size, hs.mass.size);
    assert!(eb::place_behind(&w.lib, &anchor, &w.script("KpfOrderPlace"), &o, &[0u8; 201], w.payer(&w.b, &f)).is_err(), "the builder refuses terms that are not the order's");
    let fo = EitherOrder { fee: fee_k_of(false, 5_000), ..order(&w, &w.b, Some(&r), 2, 10 * SC, P10, 0) };
    ok("an order behind R with a fee, its 201 bytes", &placement(&w, &fo, 803), &w.keys);
    let mine = order(&w, &w.a, None, 1, 10 * SC, P10, 10 * KAS);
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(804), daa: 6_000 };
    let fa = coin(&w.a, 804);
    ok("a side in the position's order with the hash alone", &eb::place_behind_shown(&w.lib, &anchor, &w.script("KpfOrderPlace"), &mine, &mine.tpl, w.payer(&w.a, &fa)).unwrap(), &w.keys);
}

// ---------------------------------------------------------------- 8. a fee order rests too

/// A holding fee's order behind R rests too (`KpfResTakeLeg`): B behind R pays a fee of 5,000 (R holds
/// thirty days of it); matched one DAA before its rest's end it is refused, at the end taken.
#[test]
fn x_fee_order_rests() {
    let w = world();
    let k = 5_000;
    let r = open(&w, &w.b, 300 * KAS, 900);
    let bo = place_at(&w, &EitherOrder { fee: fee_k_of(true, k), ..order(&w, &w.b, Some(&r), 1, 10 * SC, P10, 0) }, 901, 7_000);
    let ao = place_at(&w, &EitherOrder { fee: fee_k_of(false, k), ..order(&w, &w.a, None, 2, 10 * SC, P10, 10 * KAS) }, 902, 6_500);
    let (t1, _) = w.takes("KpfResTakeLeg");
    let ba = Behind { reserve: &r.r, seed: r.seed, row: 0, take: &t1 };
    let f = coin(&w.f, 903);
    let (b, _) = eb::match_behind(&w.lib, &w.tpl(), &bo, &ao, Some(&ba), None, &w.script("KpfOrderMatchBehind"), 10 * SC, P10, w.payer(&w.f, &f)).expect("a fee match");
    assert_eq!(b.tx.lock_time, 7_600);
    refused("a fee order a DAA early", &at_lock(&b, 7_599), &w.keys, input_of(&b, "KpfResTakeLeg"));
    let sg = ok("a fee order at its rest's end", &b, &w.keys);
    w.stack_of("KpfResTakeLeg", &sg);
}

// ---------------------------------------------------------------- 9. a named taker

/// No order kind or offer that names a taker fills a reserve's side. The 249 form's one entry of a side behind is the
/// match of two orders of tag 32, which names no one and is signed by nobody. An offer names its taker (`to`), and a
/// hand-over its newcomer: neither puts a side behind a reserve (rebuild D, 4.6), refused at each script where the
/// written position names the newcomer's reserve. The newcomer enters by a resting order instead.
#[test]
fn x_named_taker_refused_for_a_side_behind() {
    let w = world();
    let rc = open(&w, &w.c, 300 * KAS, 1_000);
    let bo = place_at(&w, &order(&w, &w.b, None, 2, 10 * SC, P10, 60 * KAS), 1_002, 6_000);
    let ra = open(&w, &w.a, 300 * KAS, 1_003);
    let ao2 = place_at(&w, &order(&w, &w.a, Some(&ra), 1, 10 * SC, P10, 0), 1_004, 6_000);
    let e = enter(&w, &ao2, &bo, Some(&ra), None, 10 * SC, P10, 1_005);
    let p = e.pos.clone();
    // B's side offered to C by name.
    let note = {
        let o = p.s.offered(SIDE_B, 59 * KAS, 0, xk(&w.c), 0).unwrap();
        let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(1_006), daa: 6_000 };
        let f = coin(&w.b, 1_006);
        let sg = ok("B's side offered to C", &tb::bilateral_offer_place(&w.lib, &anchor, &w.script("KpfOfferPlaceBilateral"), &o, o.least() as u64, w.payer(&w.b, &f)).unwrap(), &w.keys);
        find(&w, &sg, &o.hash(), o, 6_000)
    };
    assert!(p.s.offer_taken(&note.s, xk(&w.c), rc.r.s.sid, 0, 6_000, 6_200, p.value as i64, note.value as i64).is_err(), "the model refuses C behind its reserve");
    let f = coin(&w.c, 1_007);
    let (b, t) = eb::offer_take_behind(&w.lib, &p, &note, &w.script(p.s.offer_take_by(note.s.side)), xk(&w.c), None, 0, w.payer(&w.c, &f)).expect("a taking in the position");
    let behind = Either { sid_b: rc.r.s.sid, x: Bilateral { b_margin: 0, ..t.position.x.clone() }, ..t.position.clone() };
    let mut forged = b.clone();
    let k = forged.tx.outputs.iter().position(|x| x.script_public_key == hash_spk(&w.lib, &t.position.hash())).unwrap();
    forged.tx.outputs[k].script_public_key = hash_spk(&w.lib, &behind.hash());
    refused("the offer to C taken with C behind its reserve", &forged, &w.keys, 1);
    // The hand-over to C by name.
    let (b, h) = eb::hand_over_behind(&w.lib, &p, &w.script(p.s.hand_over_by(SIDE_B)), SIDE_B, xk(&w.c), None, 0, 0, 0, w.payer(&w.c, &f)).expect("a hand-over in the position");
    let behind = Either { sid_b: rc.r.s.sid, x: Bilateral { b_margin: 0, ..h.position.x.clone() }, ..h.position.clone() };
    let mut forged = b.clone();
    let k = forged.tx.outputs.iter().position(|x| x.script_public_key == hash_spk(&w.lib, &h.position.hash())).unwrap();
    forged.tx.outputs[k].script_public_key = hash_spk(&w.lib, &behind.hash());
    refused("the hand-over to C behind its reserve", &forged, &w.keys, 1);
}

// ---------------------------------------------------------------- 10. the honest paths

/// The honest paths. An order of R's owner at the market is taken after its rest by a stranger's fresh order: the side in
/// the position's order rests for no time (its landing, after the rest's end, is read by nothing). Two sides behind two
/// reserves: each take reads its own order, and the match lands at the later rest's end; at the earlier one the younger
/// side's take refuses it.
#[test]
fn x_honest_paths() {
    let w = world();
    let n = 10 * SC;
    let r = open(&w, &w.b, 300 * KAS, 1_100);
    let bo = place_at(&w, &order(&w, &w.b, Some(&r), 2, n, P10, 0), 1_101, 7_000);
    let fresh = place_at(&w, &order(&w, &w.d, None, 1, n, P10, 10 * KAS), 1_102, 7_700);
    let (b, m) = match_of(&w, &fresh, &bo, None, Some(&r), n, P10, 1_103).expect("a match");
    assert_eq!(b.tx.lock_time, 7_600, "the lock time is R's order's rest; the fresh order of the side in the position waits for nothing");
    let sg = ok("an honest order at the market taken by a stranger's fresh order", &b, &w.keys);
    let e = wrote(&w, &sg, &m, 7_710);
    assert_eq!(e.rb.unwrap().s.floors(), 5 * KAS, "R keeps the stranger's floor");
    // Two sides behind.
    let ra = open(&w, &w.a, 300 * KAS, 1_110);
    let rb = open(&w, &w.c, 300 * KAS, 1_111);
    let lo = place_at(&w, &order(&w, &w.a, Some(&ra), 1, n, P10, 0), 1_112, 7_000);
    let so = place_at(&w, &order(&w, &w.c, Some(&rb), 2, n, P10, 0), 1_113, 7_250);
    let (b, _) = match_of(&w, &lo, &so, Some(&ra), Some(&rb), n, P10, 1_114).expect("a match of two sides behind");
    assert_eq!(b.tx.lock_time, 7_850, "the later rest's end");
    let takes: Vec<usize> = b.input_labels.iter().enumerate().filter(|(_, l)| *l == "KpfResTakeLeg").map(|(i, _)| i).collect();
    assert_eq!(takes.len(), 2);
    let early = at_lock(&b, 7_600);
    let sg = early.sign(&w.keys).unwrap();
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    assert!(v.input_ok(takes[0]) && !v.input_ok(takes[1]), "at A's rest's end A's take passes and C's, younger, refuses");
    let sg = ok("two sides behind at the later rest's end", &b, &w.keys);
    println!("a match of two sides behind: {} bytes, transient mass {}", sg.mass.size, sg.mass.transient);
}

// ---------------------------------------------------------------- 11. sizes and stacks

/// The sizes of the three scripts the rule changed and the two whose artifacts hold the take's address, and the deepest
/// stacks measured here: each below 230 of 244. The library's genesis below a block's storage mass.
#[test]
fn x_sizes_and_stacks() {
    let w = world();
    let n = 10 * SC;
    let ra = open(&w, &w.a, 300 * KAS, 1_200);
    let rb = open(&w, &w.b, 300 * KAS, 1_201);
    let lo = place_at(&w, &EitherOrder { left: 2 * n, margin: 3 * BEHIND_LEAST, ..order(&w, &w.a, Some(&ra), 1, n, P10, 0) }, 1_202, 7_000);
    let so = place_at(&w, &EitherOrder { left: 2 * n, margin: 3 * BEHIND_LEAST, ..order(&w, &w.b, Some(&rb), 2, n, P10, 0) }, 1_203, 7_000);
    let e = enter(&w, &lo, &so, Some(&ra), Some(&rb), n, P10, 1_204);
    stack::deepest("a match of two sides behind, its two takes", &e.sg);
    println!("a match of two sides behind, both orders resting: {} bytes, transient mass {}", e.sg.mass.size, e.sg.mass.transient);
    assert!(e.sg.mass.transient < 100_000);
    let k = -5_000;
    let r = open(&w, &w.b, 300 * KAS, 1_210);
    let bo = place_at(&w, &EitherOrder { fee: fee_k_of(false, k), ..order(&w, &w.b, Some(&r), 2, n, P10, 0) }, 1_211, 7_000);
    let ao = place_at(&w, &EitherOrder { fee: fee_k_of(true, k), ..order(&w, &w.a, None, 1, n, P10, 10 * KAS) }, 1_212, 7_000);
    let (t1, _) = w.takes("KpfResTakeLeg");
    let bb = Behind { reserve: &r.r, seed: r.seed, row: 0, take: &t1 };
    let f = coin(&w.f, 1_213);
    let (b, _) = eb::match_behind(&w.lib, &w.tpl(), &ao, &bo, None, Some(&bb), &w.script("KpfOrderMatchBehind"), n, P10, w.payer(&w.f, &f)).expect("a fee match");
    let sg = ok("a fee match", &b, &w.keys);
    w.stack_of("KpfResTakeLeg", &sg);
    w.stack_of("KpfOrderMatchBehind", &sg);
    for name in ["KpfOrderPlace", "KpfResTakeLeg", "KpfOrderMatchBehind"] {
        println!("{name}: {} bytes", eb_len(name));
    }
    assert_eq!((eb_len("KpfOrderPlace"), eb_len("KpfResTakeLeg"), eb_len("KpfOrderMatchBehind")), (626, 2_408, 2_830), "the pinned sizes (one book a market: one take, one match; the corrections of review IR20; build BIRTH: the order's seed, and the match behind writes each side's birth)");
    assert_eq!(eb_len("KpfOrderCancel"), 620, "the cancel of an order of a side in the position: the firm end of one behind a reserve runs in a copy of its book's match (review IR10-1)");
    println!("the library's genesis: storage mass {} of a block's 500,000", w.genesis_storage);
    assert!(w.genesis_storage < 500_000);
    for (name, d) in w.most.borrow().iter() {
        assert!(*d < 230, "{name}'s stack {d} is at or above 230");
    }
}

