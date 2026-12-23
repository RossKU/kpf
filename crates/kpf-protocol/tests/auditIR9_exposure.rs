//! Review IR9 of the exposure rule (docs/RESEARCH-RESERVE-EXPOSURE.md, "As built, the exposure rule"), at the engine,
//! as corrected ("As built, the corrections of review IR9"). Each test shows a path the review found refused, or the
//! honest path beside it.
//!
//! - `ir9_1_the_owner_cannot_cancel_*`: an order behind a reserve is firm. Its owner's cancel lands no sooner than
//!   1,200 DAA after the order landed, its reserve shown beside it; a stranger's crossing order shown within the rest
//!   is no signal to cancel against: the stranger's match lands at the rest's end and takes the gift.
//! - `ir9_1_a_jam_*`: the owner's additions to its reserve stop every take while they go on, but its cancel waits 40
//!   DAA after the reserve's last landing, and every take may land 20 DAA after it.
//! - `ir9_1_the_standing_book_*`: a reserve's order asks the maintenance of counter margin and no more, so the orders
//!   standing on the book take it.
//! - `ir9_3_*`: an order whose take passes only where the match brings coins into the reserve: the least it needs
//!   (`take_shortfall`) is what the tool brings (`order match --add-max`, the loop), and a stranger takes it.
//! - `ir9_honest_*`: the honest cancels: once firm, with its reserve written again as it was; of a side in the position,
//!   at once.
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
    let m = either_match(&tpl, &long.s, long.value as i64, &short.s, short.value as i64, n, x).expect("the model's match").born([long.s.seed, short.s.seed], [long.daa as i64, short.daa as i64]);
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


// ---------------------------------------------------------------- IR9-1: the order is firm while anyone may take it

/// `ir2_3`'s book (R 100 KAS; A long 10 at 10 in the position; B, R's owner, short behind R). B places an order behind R
/// long 10 at 20 at 7,000 while the market is 10. D, a stranger, places its crossing order short 10 at 20 at 7,300,
/// within the rest, where B sees it. B's cancel is firm until 8,200, 1,200 DAA after its order landed: at 7,599 and at
/// 8,199 the scripts refuse it, and a cancel that does not show the reserve the order names is refused at any time. D's
/// match lands at the rest's end, 7,600, and B's cancel after it is a double spend. D is paid 71.6 KAS at 10, A 30 at
/// 13, C nothing. With P4 (one unit at 1,900): D 96.52, A 5.08: the coins still leave R (the honest limit), but to the
/// stranger who was ready, not to the owner's friend. Printed: the priority masses of B's cancel and D's match.
#[test]
fn ir9_1_the_owner_cannot_cancel_while_its_order_is_open() {
    let w = world();
    for (k, n, x, margin, want_a, want_d) in [(100u32, 10 * SC, P20, 10 * KAS, 30 * KAS, 7_160_000_000i64), (300, SC, 1_900 * KAS, 95 * KAS, 508_000_000, 9_652_000_000)] {
        let r0 = open(&w, &w.b, 100 * KAS, k);
        let (pa, r1) = facing(&w, &r0, 2, &w.a, 10 * KAS, 10 * SC, P10, k + 1, 6_100);
        let bo = place_at(&w, &order(&w, &w.b, Some(&r1), 1, n, x, 0), k + 10, 7_000);
        let dl = place_at(&w, &order(&w, &w.d, None, 2, n, x, margin), k + 11, 7_300);
        let (db, dm) = match_of(&w, &bo, &dl, Some(&r1), None, n, x, k + 12).expect("D's match");
        assert_eq!(db.tx.lock_time, 7_600);
        // B's cancel: firm until 8,200, its reserve shown beside it.
        let fc = coin(&w.b, k + 13);
        let cb = cancel_of(&w, &bo, Some(&r1.r), &w.b, &fc, true).expect("B's cancel");
        assert_eq!(cb.tx.lock_time, 8_200, "firm until 1,200 DAA after the order landed");
        assert_eq!(firm_until(7_000, r1.r.daa as i64), 8_200);
        refused("B's cancel at 7,599, before any take", &at_lock(&cb, 7_599), &w.keys, 1);
        refused("B's cancel at 8,199", &at_lock(&cb, 8_199), &w.keys, 1);
        let bare = cancel_of(&w, &bo, None, &w.b, &fc, false).expect("built");
        refused("B's cancel showing no reserve, at 8,200", &at_lock(&bare, 8_200), &w.keys, 1);
        assert!(cancel_of(&w, &bo, None, &w.b, &fc, true).is_err(), "the builder asks the reserve");
        ok("B's cancel at 8,200, alone", &cb, &w.keys);
        // D's match lands at the rest's end; B's cancel after it is a double spend.
        let mut ledger = Ledger::new(&w);
        let dsg = ledger.land("D's match at 7,600", &db, &w.keys).expect("D's match lands: nothing can take the order off before it");
        let lost = ledger.land("B's cancel at 8,200", &cb, &w.keys).expect_err("B's cancel after D's match");
        assert!(lost.contains("which a transaction that landed before it spent"), "{lost}");
        let csg = cb.sign(&w.keys).unwrap();
        println!(
            "priority mass: B's cancel {} ({} bytes, its reserve shown), D's match {} ({} bytes): the cancel lands no sooner than 8,200, the match from 7,600",
            csg.mass.priority_mass, csg.mass.size, dsg.mass.priority_mass, dsg.mass.size
        );
        let e = wrote(&w, &dsg, &dm, 7_610);
        assert_eq!(e.pos.s.x.b_key, xk(&w.d), "the position is the stranger's");
        let mut run = Run { w: &w, r: e.ra.clone().unwrap(), claims: vec![], k: k + 50 };
        let ad = run.close(&e.pos, P10, T0);
        let aa = run.close(&pa, P13, T1);
        let got = run.finish();
        let a_total = aa.paid + got.get(&xk(&w.a)).copied().unwrap_or(0);
        let d_total = ad.paid + got.get(&xk(&w.d)).copied().unwrap_or(0);
        let c_total = got.get(&xk(&w.c)).copied().unwrap_or(0);
        println!("the owner could not take its order off once D showed its hand: D paid {}, A {} of 30, C {}", kas(d_total), kas(a_total), kas(c_total));
        assert_eq!((a_total, d_total, c_total), (want_a, want_d, 0), "the gift went to the stranger who was ready, not to the owner's friend");
    }
}

/// The owner's jam does not end in a cancel. B spends R by an addition (`KpfBackedDeposit`) every 20 DAA from before the
/// rest's end, so no take lands while it goes on; its last addition lands at 8,190. A take of B's order built on R's new
/// output is valid from 8,210 (its quiet); B's cancel from 8,230, 40 DAA after R's landing. In a ledger D's match lands at
/// 8,210 and B's cancel at 8,230 is a double spend: a jam stops every take while it lasts, and once it stops every take
/// lands 20 DAA before the owner may cancel. (A jam that never stops is an addition of a note's least to R every two
/// seconds, the owner's coins, for as long as the order stands.)
#[test]
fn ir9_1_a_jam_of_the_reserve_does_not_end_in_a_cancel() {
    let w = world();
    let k = 900u32;
    let n = 10 * SC;
    let r0 = open(&w, &w.b, 100 * KAS, k);
    let (_, r1) = facing(&w, &r0, 2, &w.a, 10 * KAS, n, P10, k + 1, 6_100);
    let bo = place_at(&w, &order(&w, &w.b, Some(&r1), 1, n, P20, 0), k + 10, 7_000);
    let dl = place_at(&w, &order(&w, &w.d, None, 2, n, P20, 10 * KAS), k + 11, 7_300);
    // B's last addition of its jam lands at 8,190.
    let fa = coin(&w.b, k + 12);
    let (ab, after) = thb::reserve_deposit(&w.lib, &r1.r, &w.script("KpfBackedDeposit"), KAS, w.payer(&w.b, &fa)).expect("an addition");
    let asg = ok("B's addition to R", &ab, &w.keys);
    let rj = Opened { r: find(&w, &asg, &after.hash(), after, 8_190), seed: r1.seed };
    let (db, _) = match_of(&w, &bo, &dl, Some(&rj), None, n, P20, k + 13).expect("D's match on R's new output");
    assert_eq!(db.tx.lock_time, 8_210, "R's quiet");
    refused("D's match at 8,209", &at_lock(&db, 8_209), &w.keys, input_of(&db, "KpfResTakeLeg"));
    let fc = coin(&w.b, k + 14);
    let cb = cancel_of(&w, &bo, Some(&rj.r), &w.b, &fc, true).expect("B's cancel");
    assert_eq!(cb.tx.lock_time, 8_230, "R's quiet twice after its last landing");
    refused("B's cancel at 8,229", &at_lock(&cb, 8_229), &w.keys, 1);
    // (B's cancel showing R as it stood before its addition is no cancel: that output is spent.)
    let mut ledger = Ledger::new(&w);
    ledger.land("D's match at 8,210", &db, &w.keys).expect("D's match lands");
    let lost = ledger.land("B's cancel at 8,230", &cb, &w.keys).expect_err("B's cancel after D's match");
    assert!(lost.contains("which a transaction that landed before it spent"), "{lost}");
    println!("the jam's last addition at 8,190: D's match valid from 8,210, B's cancel from 8,230: D's match lands first");
}

// ---------------------------------------------------------------- IR9-3: a stranger brings the shortfall

/// `ir2_3`'s book. R holds 100 KAS, owes nothing and keeps A's floor of 5: 95 free. B's order behind R is long one unit
/// at 1,900 KAS and 20 sompi, whose floor is 95 KAS and one sompi: one sompi more than R holds free. The plain match is
/// refused by the builder at the floors and, shown to the scripts, at the take. The least the take needs brought in
/// (`take_shortfall`) is one sompi; the tool brings it where the gain covers it (`order match --add-max`, the loop). D, a
/// stranger, builds the match bringing it (`match_behind_adding`), and it lands at the rest's end; C's match, adding the
/// same, is then a double spend. D closes at 10 and is paid about 96.5 KAS, A about 5.1 of 30: the owner's lever of a
/// reserve a sompi short now favours whoever is ready with the tool, not the owner's friend.
#[test]
fn ir9_3_a_stranger_brings_the_shortfall_and_takes_it() {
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
    let err = match_of(&w, &bo, &dl, Some(&r1), None, n, x, k + 13).err().expect("the builder refuses the plain match");
    assert!(err.to_string().contains("the floors"), "{err}");
    let tpl = w.tpl();
    let leg = tpl.leg(n, x);
    let added = take_shortfall(&r1.r.s, SIDE_A, &leg, None, 0).expect("a shortfall the match can bring");
    println!("R holds {} free; the new leg's floor asks {} more: the match brings {added} sompi into R", kas(free), kas(added));
    assert_eq!(added, 1);
    assert_eq!(take_shortfall(&r1.r.s, SIDE_A, &tpl.leg(n, P20), None, 0), Some(0), "nothing where the take passes as it is");
    // Shown to the scripts with nothing added: refused at the take.
    let mut plain = take_adding(&r1.r.s, SIDE_A, &leg, None, 0, added).unwrap();
    plain.held -= added;
    let m = either_match(&tpl, &bo.s, bo.value as i64, &dl.s, dl.value as i64, n, x).unwrap().born([bo.s.seed, dl.s.seed], [bo.daa as i64, dl.daa as i64]);
    let (t1, _) = w.takes("KpfResTakeLeg");
    let ba = Behind { reserve: &r1.r, seed: r1.seed, row: 0, take: &t1 };
    let f = coin(&w.f, k + 14);
    let forged = eb::match_behind_as(&w.lib, &tpl.bytes(), &bo, &dl, Some(&ba), None, &w.script("KpfOrderMatchBehind"), n, x, &m, Some(&plain), None, w.payer(&w.f, &f)).unwrap();
    refused("the match with nothing added, shown to the scripts", &forged, &w.keys, input_of(&forged, "KpfResTakeLeg"));
    // D's match brings the sompi and lands at the rest's end; C's, the same, after it.
    let f = coin(&w.d, k + 15);
    let (dbt, dmb) = eb::match_behind_adding(&w.lib, &tpl, &bo, &dl, Some(&ba), None, &w.script("KpfOrderMatchBehind"), n, x, added, 0, w.payer(&w.d, &f)).expect("D's match, adding");
    let f = coin(&w.c, k + 16);
    let (cbt, _) = eb::match_behind_adding(&w.lib, &tpl, &bo, &co, Some(&ba), None, &w.script("KpfOrderMatchBehind"), n, x, added, 0, w.payer(&w.c, &f)).expect("C's match, adding");
    assert_eq!((dbt.tx.lock_time, cbt.tx.lock_time), (7_600, 7_600));
    let mut ledger = Ledger::new(&w);
    let sg = ledger.land("D's match, adding one sompi", &dbt, &w.keys).expect("D's match lands");
    assert!(ledger.land("C's match", &cbt, &w.keys).is_err(), "C's match after D's: a double spend");
    let e = wrote(&w, &sg, &dmb, 7_610);
    assert_eq!(e.pos.s.x.b_key, xk(&w.d));
    let mut run = Run { w: &w, r: e.ra.clone().unwrap(), claims: vec![], k: k + 50 };
    let ad = run.close(&e.pos, P10, T0);
    let aa = run.close(&pa, P13, T1);
    let got = run.finish();
    let a_total = aa.paid + got.get(&xk(&w.a)).copied().unwrap_or(0);
    let d_total = ad.paid + got.get(&xk(&w.d)).copied().unwrap_or(0);
    let c_total = got.get(&xk(&w.c)).copied().unwrap_or(0);
    println!("an order a sompi short, taken by a stranger who brings the sompi: D paid {}, A {} of 30, C {}", kas(d_total), kas(a_total), kas(c_total));
    assert!(d_total > 95 * KAS && a_total < 6 * KAS && c_total == 0, "D {} A {} C {}", kas(d_total), kas(a_total), kas(c_total));
}

// ---------------------------------------------------------------- IR9-1: the standing book takes any reserve's order

/// A reserve's order asks the other side the maintenance and no more, which every order accepts unless it says
/// otherwise. B's order behind R asking 501 basis points, one above the maintenance, is refused by the builder and,
/// shown to the scripts with a crossing order that accepts it, at the take. B's order asking the maintenance is taken by
/// D's sell that stood on the book since 6,000, long before B's order, and by a plain new order of D's as well.
#[test]
fn ir9_1_the_standing_book_takes_any_reserves_order() {
    let w = world();
    let k = 700u32;
    let n = 10 * SC;
    let r0 = open(&w, &w.b, 100 * KAS, k);
    let (_, r1) = facing(&w, &r0, 2, &w.a, 10 * KAS, n, P10, k + 1, 6_100);
    assert_eq!(counter_margin_cap(&terms()), 500, "the maintenance");
    let standing = place_at(&w, &order(&w, &w.d, None, 2, n, P20, 30 * KAS), k + 10, 6_000);
    // One basis point above the maintenance: refused.
    let bo = place_at(&w, &EitherOrder { counter_margin: 501, ..order(&w, &w.b, Some(&r1), 1, n, P20, 0) }, k + 13, 7_000);
    let accepting = place_at(&w, &EitherOrder { margin_cap: 501, ..order(&w, &w.d, None, 2, n, P20, 30 * KAS) }, k + 14, 7_300);
    let err = match_of(&w, &bo, &accepting, Some(&r1), None, n, P20, k + 15).err().expect("the builder refuses");
    assert!(err.to_string().contains("at most 500 basis points"), "{err}");
    let forged = match_shown(&w, &bo, &accepting, Some(&r1), None, n, P20, k + 16);
    refused("B's order asking 501 bp, shown to the scripts", &forged, &w.keys, input_of(&forged, "KpfResTakeLeg"));
    // The maintenance: the standing sell takes it, and so does a plain new order.
    for (cm, kk) in [(0i64, 20u32), (500, 30)] {
        let plain = place_at(&w, &EitherOrder { counter_margin: cm, ..order(&w, &w.b, Some(&r1), 1, n, P20, 0) }, k + kk, 7_000);
        let (b, _) = match_of(&w, &plain, &standing, Some(&r1), None, n, P20, k + kk + 1).expect("the standing sell");
        ok("the standing sell, B asking the maintenance", &b, &w.keys);
        let fresh = place_at(&w, &order(&w, &w.d, None, 2, n, P20, 30 * KAS), k + kk + 2, 7_300);
        let (b, _) = match_of(&w, &plain, &fresh, Some(&r1), None, n, P20, k + kk + 3).expect("a plain new order");
        ok("a plain new order of D's", &b, &w.keys);
    }
}

// ---------------------------------------------------------------- the honest paths

/// The firm order's honest paths. B's order behind R lands at 7,000 with R quiet: its cancel lands at 8,200, all it held
/// back to B, and R written again as it was (its state and its coins). Where R's output landed at 8,170, the cancel
/// waits for 8,210. A cancel showing another reserve of B's is refused by the builder and, forged, by the scripts. An
/// order of a side in the position is cancelled at once, with no reserve shown and no lock time.
#[test]
fn ir9_honest_the_firm_order_is_cancelled_once_firm() {
    let w = world();
    let k = 1_100u32;
    let n = 10 * SC;
    let r = open(&w, &w.b, 100 * KAS, k);
    let r2 = open(&w, &w.b, 100 * KAS, k + 1);
    let bo = place_at(&w, &order(&w, &w.b, Some(&r), 2, n, P10, 0), k + 2, 7_000);
    let fc = coin(&w.b, k + 3);
    let cb = cancel_of(&w, &bo, Some(&r.r), &w.b, &fc, true).expect("B's cancel");
    assert_eq!(cb.tx.lock_time, 8_200);
    let sg = ok("B's cancel at 8,200", &cb, &w.keys);
    assert_eq!(paid_to(&sg, &xk(&w.b)) >= bo.value as i64, true, "all the order held, back to B");
    let again = sg.tx.outputs.iter().find(|o| o.script_public_key == hash_spk(&w.lib, &r.r.s.hash())).expect("R written again");
    assert_eq!(again.value, r.r.value, "R holds what it held");
    w.stack_of("KpfOrderMatchBehind", &sg);
    println!("B's cancel, its reserve shown: {} bytes, {} priority mass", sg.mass.size, sg.mass.priority_mass);
    // R spent 30 DAA before: the cancel waits for 40 DAA after R's landing.
    let rl = Opened { r: OLive { daa: 8_170, ..r.r.clone() }, seed: r.seed };
    let cl = cancel_of(&w, &bo, Some(&rl.r), &w.b, &fc, true).expect("B's cancel");
    assert_eq!(cl.tx.lock_time, 8_210);
    refused("B's cancel 39 DAA after R landed", &at_lock(&cl, 8_209), &w.keys, 1);
    ok("B's cancel 40 DAA after R landed", &cl, &w.keys);
    // Another reserve of B's shown: refused.
    assert!(cancel_of(&w, &bo, Some(&r2.r), &w.b, &fc, true).is_err(), "the builder refuses another reserve");
    let other = cancel_of(&w, &bo, Some(&r2.r), &w.b, &fc, false).expect("built");
    refused("B's cancel showing another reserve of B's", &other, &w.keys, 1);
    // A side in the position: at once.
    let ao = place_at(&w, &order(&w, &w.a, None, 1, n, P10, 10 * KAS), k + 4, 7_000);
    let fa = coin(&w.a, k + 5);
    let ca = cancel_of(&w, &ao, None, &w.a, &fa, true).expect("A's cancel");
    assert_eq!(ca.tx.lock_time, 0, "an order of a side in the position is firm for no time");
    ok("A's cancel at once", &ca, &w.keys);
    assert!(cancel_of(&w, &ao, Some(&r.r), &w.a, &fa, true).is_err(), "no reserve is shown for it");
    let shown = cancel_of(&w, &ao, Some(&r.r), &w.a, &fa, false).expect("built");
    refused("A's cancel showing a reserve", &at_lock(&shown, 8_200), &w.keys, 1);
}
