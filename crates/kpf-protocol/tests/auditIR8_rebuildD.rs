//! Review IR8 of rebuild D (commit 362f527): the engine's verdict on the attacks the review found, as corrected
//! (docs/DESIGN-RESERVE-SOUND.md, "As built, the corrections of review IR8"). A test of an attack passes where the
//! engine refuses it, beside the honest path it still takes. Each runs real transactions through the
//! rusty-kaspa engine by the builders of `either_build` (and of `thin_build` for the 171 family's scripts), as
//! `auditIR7_rebuildD.rs` runs them; its helpers are copied here so that this file stands alone.
#![allow(dead_code)]
#![cfg_attr(not(feature = "legacy"), allow(dead_code, unused_imports, unused_variables, unused_macros))]


use std::cell::RefCell;

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_build::{self as tb};
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::cross::{XLeg, XTerms, SIDE_A, SIDE_B};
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
/// 10 KAS a unit: the market's price at entry.
const P10: i64 = 1_000_000_000;
const P11: i64 = 1_100_000_000;
const P13: i64 = 1_300_000_000;
const P20: i64 = 2_000_000_000;
/// The grid time statements price at.
const T0: i64 = 6_500;
const T1: i64 = 7_000;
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
    b[31] = 0x7d;
    TransactionOutpoint { transaction_id: TransactionId::from_bytes(b), index: 0 }
}
fn fund_at(key: [u8; 32], n: u32, daa: u64) -> KeyUtxo {
    KeyUtxo { outpoint: op(10_000 + n), amount: 1_000 * KAS as u64, daa, key }
}
fn coin(who: &Keypair, n: u32) -> Vec<KeyUtxo> {
    vec![fund_at(xk(who), n, 6_000)]
}
fn late_coin(who: &Keypair, n: u32) -> Vec<KeyUtxo> {
    vec![fund_at(xk(who), n, 6_200)]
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
    /// Ten more participants, the sides facing a reserve at its gate.
    cp: Vec<Keypair>,
    keys: KeySet,
    lib: [u8; 32],
    scripts: Vec<LibScript>,
    oid: Hash,
    market: CMarket,
    /// A second market of the same committee and terms.
    market2: CMarket,
    /// The genesis of the library: its storage mass.
    genesis_storage: u64,
    /// The deepest stack each script asked here.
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
    fn tpl_of(&self, m: &CMarket, t: XTerms) -> BilateralTerms {
        BilateralTerms { t, market: m.id(), committee: m.committee_id, scale: SC, price_max: m.p.price_max, dispute_period: 600, bond_bps: 1_000 }
    }
    fn tpl(&self) -> BilateralTerms {
        self.tpl_of(&self.market, terms())
    }
    fn who_of(&self, key: &[u8; 32]) -> &Keypair {
        [&self.a, &self.b, &self.c, &self.f, &self.w].into_iter().chain(self.cp.iter()).find(|k| xk(k) == *key).expect("a key of the world")
    }
    /// The deepest stack of each input that runs `name` in `sg`, noted.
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
    world_of(&tb::bilateral_lib_names())
}

/// The world on a test's library that holds the 171 family's scripts beside the live ones (`fixtures::names_with_left`).
fn world_before() -> W {
    world_of(&kpf_protocol::fixtures::names_with_left())
}

fn world_of(names: &[&'static str]) -> W {
    let (a, b, c, f, w) = (kp(1), kp(2), kp(3), kp(9), kp(5));
    let cp: Vec<Keypair> = (21..31u8).map(kp).collect();
    let mut keys = KeySet::new();
    for k in [&a, &b, &c, &f, &w].into_iter().chain(cp.iter()) {
        keys.add_keypair(*k);
    }
    let cid = Hash::from_bytes(CID);
    let market = CMarket::testnet(cid.as_bytes(), [0xc0; 32]);
    let market2 = CMarket::testnet(cid.as_bytes(), [0xc7; 32]);
    let funds = vec![KeyUtxo { amount: 2_500 * KAS as u64, ..fund_at(xk(&f), 1, 6_000) }];
    let (g, lib) = tb::bilateral_lib_genesis_of(names, 1, 13 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = kpf_protocol::fixtures::scripts_with_left(&gs.tx, 6_000);
    W { a, b, c, f, w, cp, keys, lib, scripts, oid: Hash::from_bytes([0x52; 32]), market, market2, genesis_storage: gs.mass.storage, most: RefCell::new(Default::default()) }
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
// reserve, as last written.)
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
#[allow(clippy::too_many_arguments)]
fn end_built(lib: &[u8; 32], pos: &OLive<Either>, script: &LibScript, kind: i64, side: i64, a: &[i64], t0: i64, p: Payer) -> kpf_protocol::error::Result<(OBuilt, Statement, PosWithdraw, EitherEnd)> {
    match pos.s.end_shows(kind, side, a, t0, pos.value as i64).and_then(|ns| seen(&pos.s.sid_of(ns))) {
        Some(r) => eb::end_behind_shown(lib, pos, &r, script, kind, side, a, t0, p),
        None => eb::end_behind_at(lib, pos, script, kind, side, a, t0, p),
    }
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
fn paid_to(sg: &OSigned, key: &[u8; 32]) -> i64 {
    sg.tx.outputs.iter().filter(|o| o.script_public_key == p2pk_spk(key)).map(|o| o.value as i64).sum()
}
fn kas(s: i64) -> String {
    format!("{:.8}", s as f64 / KAS as f64)
}
/// `b` with the object output that writes `was` writing `now`: a forgery the script is shown.
fn rewritten(w: &W, b: &OBuilt, was: &[u8; 32], now: &[u8; 32]) -> OBuilt {
    let mut f = b.clone();
    let k = f.tx.outputs.iter().position(|x| x.script_public_key == hash_spk(&w.lib, was)).expect("the object's output");
    f.tx.outputs[k].script_public_key = hash_spk(&w.lib, now);
    f
}

// ---------------------------------------------------------------- the steps

#[derive(Clone)]
struct Opened {
    r: OLive<Reserve>,
    seed: [u8; 32],
}

fn open_t(w: &W, owner: &Keypair, held: i64, n: u32, t: XTerms) -> (Opened, OSigned) {
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let f = coin(owner, n);
    let (b, r) = eb::reserve_open_bilateral(&w.lib, &anchor, &w.script("KpfResOpenBilateral"), t, w.tpl().committee, xk(owner), held, 1_000, w.payer(owner, &f)).expect("an opening");
    let sg = ok("a reserve opened", &b, &w.keys);
    w.stack_of("KpfResOpenBilateral", &sg);
    (Opened { r: find(w, &sg, &r.hash(), r, 6_000), seed: thb::reserve_seed(&anchor) }, sg)
}
fn open(w: &W, owner: &Keypair, held: i64, n: u32) -> Opened {
    open_t(w, owner, held, n, terms()).0
}

/// An order of side `way` (1 long, 2 short) of the terms `tpl` that takes a side behind: behind `r` where given, else in
/// the position with `margin`.
fn order_of(tpl: &BilateralTerms, owner: &Keypair, r: Option<&Opened>, way: i64, units: i64, limit: i64, margin: i64) -> EitherOrder {
    EitherOrder {
        tpl: known(tpl.bytes()),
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
    order_of(&w.tpl(), owner, r, way, units, limit, margin)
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
    sg: OSigned,
}

/// A match of `tpl` with the take of each side behind (`row` its row), the reserves bringing `add_a` and `add_b`.
#[allow(clippy::too_many_arguments)]
fn enter_in(w: &W, tpl: &BilateralTerms, long: &OLive<EitherOrder>, short: &OLive<EitherOrder>, a: Option<&Opened>, b: Option<&Opened>, row: usize, n: i64, x: i64, add: (i64, i64), k: u32) -> kpf_protocol::error::Result<(OBuilt, eb::MatchedBehind)> {
    let (t1, t2) = w.takes("KpfResTakeLeg");
    let ba = a.map(|o| Behind { reserve: &o.r, seed: o.seed, row, take: &t1 });
    let bb = b.map(|o| Behind { reserve: &o.r, seed: o.seed, row, take: if a.is_some() { &t2 } else { &t1 } });
    let f = coin(&w.f, k);
    eb::match_behind_adding(&w.lib, tpl, long, short, ba.as_ref(), bb.as_ref(), &w.script("KpfOrderMatchBehind"), n, x, add.0, add.1, w.payer(&w.f, &f))
}
#[allow(clippy::too_many_arguments)]
fn entered(w: &W, tpl: &BilateralTerms, long: &OLive<EitherOrder>, short: &OLive<EitherOrder>, a: Option<&Opened>, b: Option<&Opened>, row: usize, n: i64, x: i64, add: (i64, i64), k: u32) -> Entered {
    let (bt, mb) = enter_in(w, tpl, long, short, a, b, row, n, x, add, k).expect("a match");
    let sg = ok("a match", &bt, &w.keys);
    w.stack_of("KpfResTakeLeg", &sg);
    w.stack_of("KpfOrderMatchBehind", &sg);
    let pos = find(w, &sg, &mb.m.position.hash(), mb.m.position.clone(), 6_000);
    let ra = mb.a.map(|r| find(w, &sg, &r.hash(), r, 6_000));
    let rb = mb.b.map(|r| find(w, &sg, &r.hash(), r, 6_000));
    Entered { pos, ra, rb, sg }
}
#[allow(clippy::too_many_arguments)]
fn enter(w: &W, long: &OLive<EitherOrder>, short: &OLive<EitherOrder>, a: Option<&Opened>, b: Option<&Opened>, n: i64, x: i64, k: u32) -> Entered {
    entered(w, &w.tpl(), long, short, a, b, 0, n, x, (0, 0), k)
}

/// R's owner B behind R on side `rway` (1 long, 2 short) of `n` units at `x`, against `who` in the position with
/// `margin`: the position and R after its take.
#[allow(clippy::too_many_arguments)]
fn facing(w: &W, r: &Opened, rway: i64, who: &Keypair, margin: i64, n: i64, x: i64, k: u32) -> (OLive<Either>, Opened) {
    let ro = place(w, &order(w, &w.b, Some(r), rway, n, x, 0), k);
    let fo = place(w, &order(w, who, None, 3 - rway, n, x, margin), k + 1);
    let (long, short, a, b) = if rway == 1 { (&ro, &fo, Some(r), None) } else { (&fo, &ro, None, Some(r)) };
    let e = enter(w, long, short, a, b, n, x, k + 2);
    let after = if rway == 1 { e.ra } else { e.rb }.expect("R took the leg");
    (e.pos, Opened { r: after, seed: r.seed })
}

/// The end `kind` on `side` at the prices `a` of `t0`, by that end's own key: the statement as it landed.
fn stated_at(w: &W, pos: &OLive<Either>, kind: i64, side: i64, a: &[i64], t0: i64, n: u32) -> (OLive<Statement>, EitherEnd) {
    let key = pos.s.x.key_of(stater_of(kind, side)).unwrap();
    let who = w.who_of(&key);
    let f = coin(who, n);
    let (b, st, _, e) = end_built(&w.lib, pos, &w.script(pos.s.named("KpfBiStateBehind")), kind, side, a, t0, w.payer(who, &f)).expect("a statement");
    let sg = ok("a statement", &b, &w.keys);
    (nth(&sg, 0, st, (t0 + 10) as u64), e)
}
/// A statement that stood, applied: its note.
fn applied(w: &W, live: &OLive<Statement>, e: &EitherEnd, n: u32) -> OLive<EitherNote> {
    let f = coin(&w.f, n);
    let sa = ok("a statement applied", &tb::bilateral_apply(&w.lib, live, &w.script("KpfStmtApply"), w.payer(&w.f, &f)).expect("applied"), &w.keys);
    find(w, &sa, &e.note.hash(), e.note, (live.s.t0 + 700) as u64)
}
/// The side facing R closes `pos` at `p` (`t0`) by its own statement, applied: the note to R.
fn closed(w: &W, pos: &OLive<Either>, p: i64, t0: i64, n: u32) -> OLive<EitherNote> {
    let side = if pos.s.behind(SIDE_A) { SIDE_B } else { SIDE_A };
    let (live, e) = stated_at(w, pos, KIND_POSITION_CLOSE, side, &vec![p; pos.s.x.legs.len()], t0, n);
    applied(w, &live, &e, n + 1)
}
/// A note applied to its reserve by the payer of its legs (sent by F): the transaction, the model's, the reserve after.
fn apply_e(w: &W, r: &OLive<Reserve>, note: &OLive<EitherNote>, legs: &[XLeg], fees: &[Option<HoldingFee>], n: u32) -> (OSigned, Applied, OLive<Reserve>) {
    let f = coin(&w.f, n);
    let name = eb::payer_of_fees(legs.len(), fees);
    let (b, a) = eb::apply_behind_fees(&w.lib, r, note, legs, fees, &w.script(name), w.payer(&w.f, &f)).expect("a note applied");
    let sg = ok("a note applied", &b, &w.keys);
    w.stack_of(name, &sg);
    let after = find(w, &sg, &a.reserve.hash(), a.reserve, 6_000);
    (sg, a, after)
}
/// A claim of a called reserve paid its part as due (sent by F).
fn share(w: &W, r: &OLive<Reserve>, claim: &OLive<EitherNote>, n: u32) -> (OSigned, SharePaid, OLive<Reserve>) {
    let f = coin(&w.f, n);
    let (b, sp) = eb::call_pay_behind(&w.lib, r, claim, &w.script("KpfResCallPayBilateral"), w.payer(&w.f, &f)).expect("a part");
    let sg = ok("a claim paid its part", &b, &w.keys);
    w.stack_of("KpfResCallPayBilateral", &sg);
    let after = find(w, &sg, &sp.reserve.hash(), sp.reserve, 7_000);
    (sg, sp, after)
}

/// A book at the engine: R, what each side was paid by key, the claims standing.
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
        self.apply(&note, pos)
    }
    /// A note of `pos` applied to R.
    fn apply(&mut self, note: &OLive<EitherNote>, pos: &OLive<Either>) -> Applied {
        let n = self.n();
        let (sg, a, after) = apply_e(self.w, &self.r, note, &pos.s.x.legs, &pos.s.x.fees, n);
        assert_eq!(paid_to(&sg, &note.s.key), a.paid, "the key is paid what the model says");
        if let Some((c, _)) = a.claim {
            self.claims.push(find(self.w, &sg, &c.hash(), c, 7_000));
        }
        self.r = after;
        a
    }
    /// Every standing claim paid as due, each again while it is paid something: what each key was paid.
    fn pay_all(&mut self) -> std::collections::HashMap<[u8; 32], i64> {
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
                let (sg, sp, after) = share(self.w, &self.r, &c, n);
                *got.entry(c.s.key).or_insert(0) += sp.paid;
                assert_eq!(paid_to(&sg, &c.s.key), sp.to_key);
                moved |= sp.paid > 0 || sp.again.is_none();
                if let Some(again) = sp.again {
                    keep.push(find(self.w, &sg, &again.hash(), again, 7_000));
                }
                self.r = after;
            }
            self.claims = keep;
            if !moved {
                break;
            }
        }
        got
    }
    /// `pay_all`, then each claim left (a part below a note's least, which waits while another claim not counted whole
    /// could raise its level) ended by its key, which takes its part: what a claimant's loop does at the end of a call.
    fn finish(&mut self) -> std::collections::HashMap<[u8; 32], i64> {
        let mut got = self.pay_all();
        for c in std::mem::take(&mut self.claims) {
            if c.s.payee != NONE {
                self.claims.push(c);
                continue;
            }
            let n = self.n();
            let who = self.w.who_of(&c.s.key);
            let f = coin(who, n);
            let (b, sp) = eb::call_end_claim_behind(&self.w.lib, &self.r, &c, &self.w.script("KpfResCallPayBilateral"), self.w.payer(who, &f)).expect("a claim ended by its key");
            let sg = ok("a claim ended by its key", &b, &self.w.keys);
            *got.entry(c.s.key).or_insert(0) += sp.paid;
            self.r = find(self.w, &sg, &sp.reserve.hash(), sp.reserve, 7_000);
        }
        got
    }
}

/// An object of `like`'s registry written by hand (as if it stood: the engine is shown its output).
fn by_hand<T>(s: T, value: i64, like: &OLive<Reserve>, n: u32) -> OLive<T> {
    OLive { s, value: value as u64, id: like.id, op: op(n), daa: 6_900 }
}
fn writes(w: &W, sg: &OSigned, h: &[u8; 32]) -> bool {
    let spk = hash_spk(&w.lib, h);
    sg.tx.outputs.iter().any(|o| o.script_public_key == spk)
}

// ---------------------------------------------------------------- IR8-1: an end note shown as a claim

/// The book of IR8-1: R (100 KAS, owner B) backs three sides, each short against a side in the position: A long 10 at
/// 10 (floor 5), C short 10 at 20 (R long at its owner's price, floor 10: `ir2_3`'s P1) and D long 1 at 10 (floor 0.5).
/// C closes at 10 (asks 100: its floor at once, a claim of 90 not counted whole, R called); A closes at 13 (asks 30:
/// its floor at once, a claim of 25 counted whole). D states a close at 100 (asks 90), which stands, and keeps its note.
struct Ir81 {
    run_r: OLive<Reserve>,
    a_claim: OLive<EitherNote>,
    c_claim: OLive<EitherNote>,
    d_note: OLive<EitherNote>,
    d_pos: OLive<Either>,
    a_at_once: i64,
}

fn ir8_1_book(w: &W, k: u32, d_price: i64) -> Ir81 {
    let r0 = open(w, &w.b, 100 * KAS, k);
    let (pa, r1) = facing(w, &r0, 2, &w.a, 10 * KAS, 10 * SC, P10, k + 1);
    let (pc, r2) = facing(w, &r1, 1, &w.c, 10 * KAS, 10 * SC, P20, k + 4);
    let (pd, r3) = facing(w, &r2, 2, &w.w, 10 * KAS, SC, P10, k + 7);
    assert_eq!(r3.r.s.floors(), 1_550_000_000, "F: 5 + 10 + 0.5");
    let mut run = Run { w, r: r3.r.clone(), claims: vec![], k: k + 20 };
    let ac = run.close(&pc, P10, T0);
    assert_eq!((ac.paid, run.r.s.called), (10 * KAS, CALLED), "C: its floor at once, R called");
    let aa = run.close(&pa, P13, T1);
    assert_eq!(aa.paid, 5 * KAS, "A: its floor at once");
    let (a_claim, c_claim) = (run.claims[1].clone(), run.claims[0].clone());
    assert_eq!((a_claim.s.asked, claim_parts(&a_claim.s.root).1), (25 * KAS, true), "A's claim of 25, counted whole");
    assert_eq!((c_claim.s.asked, claim_parts(&c_claim.s.root).1), (90 * KAS, false), "C's claim of 90, not counted whole");
    assert!(a_claim.s.is_claim() && c_claim.s.is_claim(), "a payer's claims read as claims");
    assert_eq!((run.r.s.owed, run.r.s.floors()), (115 * KAS, 50_000_000), "R owes 115 in claims and keeps D's floor");
    println!("IR8-1: R holds {} after C and A (the notes' coins with it), owes {}", kas(run.r.s.held), kas(run.r.s.owed));
    // D's close at `d_price`, a lie its other side (R's owner) lets stand: its note asks R its gain.
    let n = run.n();
    let d_note = closed(w, &pd, d_price, T1, n);
    assert_eq!((d_note.s.asked, d_note.s.side, d_note.s.key), (d_price - P10, SIDE_B, xk(&w.w)), "D's end note asks R its gain");
    Ir81 { run_r: run.r, a_claim, c_claim, d_note, d_pos: pd, a_at_once: aa.paid }
}

/// What `KpfResCallPayBilateral` before review IR8's correction wrote when it was shown an end note as a claim: the
/// note's leg chain read as a claim's root, its side's place (the side R backs) as what the claim was paid. Its bytes
/// 8..16, a hash's, are not nothing, so the script counted it whole: due what the note asks, at once, ahead of every
/// claim (`share_paid` of the same numbers with a claim's root marked whole, the note written again with its own root
/// where it is not whole).
fn end_note_as_claim(r: &Reserve, note: &OLive<EitherNote>) -> SharePaid {
    let (_, capped, n) = claim_parts(&note.s.root);
    assert!(capped || n < r.calls(), "the leg chain's bytes 8..16 (or 16..24) read as a claim counted whole");
    assert!(!note.s.is_claim(), "the note is an end note, not a claim (its root's bytes 9..16 and 24..32 are not nothing)");
    let mut sp = share_paid(r, &EitherNote { root: claim_root(0, true, 0), ..note.s }, note.value as i64).expect("the numbers");
    sp.again = sp.again.map(|x| EitherNote { root: note.s.root, ..x });
    sp
}

/// IR8-1 (high), TURNED. `KpfResCallPayBilateral` took `croot` as an argument and never checked that it is a claim's
/// root, so an end note of a leg (kind 33, its root the legs' chain, its side 1 or 2) was paid by the call's pay as a
/// claim counted whole: what it asks at once, first come, never through the payer. The correction: the claim's root is
/// a claim's (`claimRoot`: its bytes 9..16 and 24..32 nothing, as a payer writes it; a chain of legs, a hash, is so
/// once in 2^120), and the model's `is_claim` reads the same.
///
/// In the book of `ir8_1_book`, D (R's owner's colluder, a lie at 100 that stands) shows its end note to the call's
/// pay: refused by the model and at the engine (as built before, the engine paid D 86.1 KAS at once and A had 5 of
/// 30). The honest path at the engine: D's note goes through the payer (its floor of 0.5 at once, a claim of 89.5 not
/// counted whole); A's claim of 25, counted whole, is paid whole (A has 30), and C's and D's claims are paid the same
/// multiple of their floors (10 and 0.5); the call ends with the last claim.
#[test]
fn ir8_1_end_note_refused_as_a_claim() {
    let w = world();
    let b = ir8_1_book(&w, 2_000, 100 * KAS);
    let r = b.run_r.clone();
    let k = 2_100;

    // The attack: D's end note shown to the call's pay as a claim. The model refuses it; so does the engine.
    let err = share_paid(&r.s, &b.d_note.s, b.d_note.value as i64).expect_err("the model refuses an end note as a claim");
    assert!(err.to_string().contains("a claim is paid its part by its reserve of this form, called"), "{err}");
    let sp = end_note_as_claim(&r.s, &b.d_note);
    assert_eq!(sp.paid, r.s.held - r.s.floors(), "as built before: D paid at once all R holds beyond F");
    let f = coin(&w.f, k);
    let bt = eb::call_pay_behind_as(&w.lib, &r, &b.d_note, &w.script("KpfResCallPayBilateral"), &sp, w.payer(&w.f, &f)).expect("built");
    refused("IR8-1: an end note paid by the call's pay as a claim", &bt, &w.keys, 1);

    // The honest path, at the engine: D's note through the payer, then every claim paid as due.
    let mut run = Run { w: &w, r: r.clone(), claims: vec![b.c_claim.clone(), b.a_claim.clone()], k: k + 10 };
    let ad = run.apply(&b.d_note, &b.d_pos);
    assert_eq!((ad.paid, ad.claim.map(|c| c.0.asked)), (50_000_000, Some(8_950_000_000)), "the payer: D's floor 0.5 at once, a claim of 89.5");
    assert_eq!((run.r.s.gross_sum(), run.r.s.floors()), (0, 0), "D's unit and floor leave R");
    let got = run.finish();
    let (a_got, c_got, d_got) = (got[&xk(&w.a)], got[&xk(&w.c)], got[&xk(&w.w)]);
    println!("IR8-1 turned: A paid {} in all (its claim {}); C paid {} on a floor of 10, D {} on a floor of 0.5", kas(b.a_at_once + a_got), kas(a_got), kas(c_got), kas(d_got));
    assert_eq!(b.a_at_once + a_got, 30 * KAS, "A's claim counted whole is paid whole: A has 30");
    assert!((c_got - 20 * d_got).abs() <= 20 && d_got > 0, "C and D are paid the same multiple of their floors, to the sompi (the last ended takes the rounding)");
    assert_eq!((run.r.s.called, run.r.s.owed), (0, 0), "the call ends with its last claim");
}

/// IR8-1, the call ended early, TURNED: the same book, D's lie sized so that its part and C's end would fill what R
/// owes while A's claim stands (D states a close at 35 KAS and 2 sompi, asking 25 KAS and 2 sompi). As built before,
/// the call's pay paid D's note 25 KAS whole, C (the owner's colluder) ended its claim by its key, the call ended, and
/// A's claim of 25 was then spent by anyone with nothing paid. Now D's note is refused at the engine. The honest path:
/// D's note through the payer; C ends its claim by its key at once; the call stands, and A's claim is paid whole.
#[test]
fn ir8_1_call_not_ended_early_the_claim_paid() {
    let w = world();
    let b = ir8_1_book(&w, 2_200, 3_500_000_002);
    let r = b.run_r.clone();
    let k = 2_300;
    assert_eq!(b.d_note.s.asked, 25 * KAS + 2);
    let sp = end_note_as_claim(&r.s, &b.d_note);
    assert!(sp.again.is_none(), "as built before: whole, the note spent");
    let f = coin(&w.f, k);
    let bt = eb::call_pay_behind_as(&w.lib, &r, &b.d_note, &w.script("KpfResCallPayBilateral"), &sp, w.payer(&w.f, &f)).expect("built");
    refused("IR8-1: D's end note paid whole by the call's pay", &bt, &w.keys, 1);

    // The honest path: D's note through the payer; C ends its claim by its key; A's claim is paid whole.
    let mut run = Run { w: &w, r: r.clone(), claims: vec![b.a_claim.clone()], k: k + 10 };
    let ad = run.apply(&b.d_note, &b.d_pos);
    assert_eq!(ad.paid, 50_000_000, "D's floor at once");
    let fc = coin(&w.f, k + 1);
    let (bc, scc) = eb::call_end_claim_behind(&w.lib, &run.r, &b.c_claim, &w.script("KpfResCallPayBilateral"), w.payer(&w.f, &fc)).expect("C ends its claim");
    let sgc = ok("C ends its claim by its key", &bc, &w.keys);
    run.r = find(&w, &sgc, &scc.reserve.hash(), scc.reserve, 7_000);
    assert!(run.r.s.called != 0 && run.r.s.owed > 0, "the call stands: A's and D's claims are owed");
    let got = run.finish();
    println!("IR8-1 (early end) turned: C paid {} by its key; A paid {} in all (its claim {}); D {}", kas(scc.paid), kas(b.a_at_once + got[&xk(&w.a)]), kas(got[&xk(&w.a)]), kas(got[&xk(&w.w)]));
    assert_eq!(b.a_at_once + got[&xk(&w.a)], 30 * KAS, "A has 30: its claim counted whole is paid whole");
    assert_eq!((run.r.s.called, run.r.s.owed, run.claims.len()), (0, 0, 0), "the call ends with its last claim, none left");
}

// ---------------------------------------------------------------- IR8-2: the counter claim of a sweep by age

/// IR4-1's book: R1 (A's) is called with one claim, R2's (to R2's reserve, W's key), of 50 KAS, paid 10; R1 holds
/// nothing more and is owed 40 KAS (85..93). Returns R1, the claim, and R1's and R2's openings.
fn ir8_2_book(w: &W, k: u32) -> (OLive<Reserve>, OLive<EitherNote>, Opened, Opened) {
    let o1 = open(w, &w.a, 10 * KAS, k);
    let o2 = open(w, &w.w, 10 * KAS, k + 1);
    let r1 = Reserve { called: CALLED, owed: 50 * KAS, basis: 40 * KAS, held: 0, cooldown: 40 * KAS, claims: kpf_protocol::reserve::Claims { paid1: 10 * KAS, ..o1.r.s.claims }, ..o1.r.s }.with_level(5 * KAS, 0, 0);
    let rl = OLive { s: r1, value: KAS as u64, op: op(k + 3), ..o1.r.clone() };
    let c1 = claim_with(r1.sid, 10 * KAS, o2.r.s.sid, xk(&w.w), 50 * KAS, claim_root(5 * KAS, false, 0));
    let cl = by_hand(c1, NOTE_MIN, &o1.r, k + 4);
    (rl, cl, o1, o2)
}

/// IR8-2 (low), TURNED. The sweep at thirty days of a claim to a reserve while R1 is still owed asks the payee's own
/// claim to R1, at place 2, its rest at least what R1 is owed (review IR4-1). Its root `droot` was free, so an end note
/// of the payee R2 whose payee is R1 (both sides behind, R2 owing R1 on it, not yet applied) passed as that claim. Now
/// the counter's root is held to be a claim's, as the claim's is: such an end note is refused by the model and at the
/// engine; R2's real claim to R1 still lets the claim be swept at thirty days, written again as it was.
#[test]
fn ir8_2_an_end_note_refused_as_the_counter_claim() {
    let w = world();
    let (rl, cl, o1, o2) = ir8_2_book(&w, 2_400);
    let leg = w.tpl().leg(10 * SC, P10);
    // R2's end note of a leg whose other side is behind R1: its root the leg's chain, its side 2, its rest beyond what
    // R1 is owed.
    let end = EitherNote { sid: o2.r.s.sid, root: kpf_protocol::either::root_of(&leg), side: SIDE_B, payee: o1.r.s.sid, key: xk(&w.a), asked: 41 * KAS };
    assert!(!end.is_claim(), "an end note is no claim");
    let end_l = by_hand(end, BEHIND_LEAST, &o2.r, 2_405);
    assert!(share_paid_at(&rl.s, &cl.s, NOTE_MIN, STALE_DAA, Some(&end)).is_err(), "the model refuses the end note as the counter claim");
    // R2's real claim to R1: the sweep at thirty days, its parts as the model gives them.
    let d = claim_with(o2.r.s.sid, 0, o1.r.s.sid, xk(&w.a), 41 * KAS, claim_root(KAS, false, 0));
    assert!(d.is_claim());
    let dl = by_hand(d, NOTE_MIN, &o2.r, 2_406);
    let f = coin(&w.f, 2_407);
    let (b, sp) = eb::call_pay_behind_at(&w.lib, &rl, &cl, &w.script("KpfResCallPayBilateral"), STALE_DAA, Some(&dl), w.payer(&w.f, &f)).expect("the sweep by age");
    assert_eq!((sp.paid, sp.age, sp.counter, sp.reserve.called), (0, STALE_DAA, Some(d), 0), "swept at thirty days; R1's call ends");
    // The attack: the same sweep with R2's end note shown at place 2. Refused at the engine.
    let fa = coin(&w.f, 2_408);
    let ba = eb::call_pay_behind_shown(&w.lib, &rl, &cl, &w.script("KpfResCallPayBilateral"), &sp, Some(&end_l), w.payer(&w.f, &fa)).expect("built");
    refused("IR8-2: an end note shown as the payee's claim to the reserve", &ba, &w.keys, 1);
    // The honest sweep, at the engine.
    let sg = ok("IR8-2: the sweep by age, the payee's claim shown", &b, &w.keys);
    w.stack_of("KpfResCallPayBilateral", &sg);
    assert!(writes(&w, &sg, &d.hash()), "the payee's claim written again as it was");
    println!("IR8-2 turned: an end note of the payee shown as its claim refused; the payee's real claim shown, the claim of 50 swept at thirty days");
}

// ---------------------------------------------------------------- IR8-3: the 171 family and a reserve of this form

/// A position of 171 bytes of A and B (R's owner) naming `sid`, of the dispute period `dispute`, no leg, 20 KAS of A's.
fn position_171(w: &W, sid: [u8; 32], dispute: i64) -> kpf_protocol::thin::Position {
    kpf_protocol::thin::Position { t: terms(), legs: vec![], a_key: xk(&w.a), b_key: xk(&w.b), a_margin: 20 * KAS, b_margin: 0, cooldown: 0, dispute_period: dispute, bond_bps: 1_000, a_counter_margin: 0, b_counter_margin: 0, reserve: Some(sid) }
}

/// IR8-3 (medium), TURNED. The library of a bilateral registry holds the 171 family's scripts. `KpfBackedOpen` opened
/// a reserve-backed position whose reserve id is R's (a reserve of this form, its dispute period nothing): the id is the
/// hash of the seed, the committee, the terms and the periods, and nothing asked the dispute period to be above
/// nothing. `KpfBackedOpenLeg` (both keys signing: R's owner and a colluder) then wrote a leg into R's row with no floor
/// in F and the 171 time into 85..93. The correction: `KpfBackedOpen` refuses a dispute period of nothing, and
/// `KpfBackedOpenLeg` and `KpfBackedOpenLegOption` refuse a reserve whose dispute period is nothing (the mark of this
/// form). Both refused by the builders and at the engine: the opening built past its builder, and the leg's opening
/// with such a position shown by hand (as if one stood).
#[test]
fn ir8_3_a_171_position_and_leg_refused_on_a_reserve_of_this_form() {
    // (A library written before 8 December 2026: a new one holds no copy of the scripts of the 171 family or of the eight.)
    let w = world_before();
    let r = open(&w, &w.b, 100 * KAS, 3_000);
    assert_eq!((r.r.s.floors(), r.r.s.cooldown, r.r.s.dispute_period), (0, 0, 0));
    let committee = w.tpl().committee;
    let pos = position_171(&w, r.r.s.sid, 0);
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(3_001), daa: 6_000 };
    let f = coin(&w.f, 3_002);
    assert!(thb::position_open(&w.lib, &anchor, &w.script("KpfBackedOpen"), &pos, r.seed, committee, w.payer(&w.f, &f)).is_err(), "the builder refuses a 171 position of no dispute period");
    let bo = thb::position_open_as(&w.lib, &anchor, &w.script("KpfBackedOpen"), &pos, r.seed, committee, w.payer(&w.f, &f)).expect("built");
    refused("IR8-3: a reserve-backed position of 171 bytes naming a reserve of this form", &bo, &w.keys, 1);

    // The leg's opening, with such a position shown by hand.
    let live = OLive { s: pos.clone(), value: pos.pot() as u64, id: r.r.id, op: op(3_003), daa: 6_000 };
    let leg = w.tpl().leg(10 * SC, P10);
    let f2 = vec![fund_at(xk(&w.f), 3_004, 6_600)];
    assert!(thb::open_leg_state(&w.lib, &live, &r.r, &w.script("KpfBackedOpenLeg"), r.seed, leg, 0, &[], T0, w.payer(&w.f, &f2)).is_err(), "the builder refuses a 171 leg into a reserve of this form");
    let row = r.r.s.row_for(&kpf_protocol::reserve::RowHead::of(&leg)).expect("a row");
    let end = kpf_protocol::holding::end_at(T0, 0);
    let next = r.r.s.entered(&kpf_protocol::backed::leg_entered_until(&leg, T0, 0, end), row, T0).expect("the 171 entry, in the model");
    let (st, said, _, _) = live.s.c_enter_until(leg, 0, end, 0, row as i64, &[], T0, live.value as i64).expect("the statement");
    let bl = thb::open_leg_state_as(&w.lib, &live, &r.r, &w.script("KpfBackedOpenLeg"), r.seed, leg.committee, &st, &said, &next, w.payer(&w.f, &f2)).expect("built");
    refused("IR8-3: a leg of the 171 family written into a reserve of this form", &bl, &w.keys, 1);
    assert_eq!(take(&r.r.s, SIDE_B, &leg, 0).expect("the take").floors(), 5 * KAS, "rebuild D's own take of the same leg adds its floor");
    println!("IR8-3 turned: the 171 opening of a position naming a reserve of this form, and of a leg into it, refused");
}

/// IR8-3, the honest path: a reserve of the 171 family (`KpfResOpen`, a dispute period of 600) still backs a position
/// of 171 bytes of that dispute period (`KpfBackedOpen`), and takes its leg (`KpfBackedOpenLeg`).
// (Of the 171-byte family, moved to contracts/legacy/ on 7 December 2026.)
#[cfg(feature = "legacy")]
#[test]
fn ir8_3_a_171_reserve_still_opens_a_position_and_a_leg() {
    // (A library written before 8 December 2026: a new one holds no copy of the scripts of the 171 family or of the eight.)
    let w = world_before();
    let committee = w.tpl().committee;
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(3_100), daa: 6_000 };
    let f = coin(&w.b, 3_101);
    let (bo, res) = thb::reserve_open(&w.lib, &anchor, &w.script("KpfResOpen"), terms(), committee, xk(&w.b), 100 * KAS, 0, 600, 1_000, w.payer(&w.b, &f)).expect("built");
    let sgr = ok("a reserve of the 171 family", &bo, &w.keys);
    let r = find(&w, &sgr, &res.hash(), res, 6_000);
    let seed = thb::reserve_seed(&anchor);
    assert_eq!(r.s.dispute_period, 600);
    let pos = position_171(&w, r.s.sid, 600);
    let a2: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(3_102), daa: 6_000 };
    let f2 = coin(&w.f, 3_103);
    let bp = thb::position_open(&w.lib, &a2, &w.script("KpfBackedOpen"), &pos, seed, committee, w.payer(&w.f, &f2)).expect("built");
    let sgp = ok("a 171 position of a dispute period of 600 naming its reserve", &bp, &w.keys);
    let live = find(&w, &sgp, &pos.hash(), pos.clone(), 6_000);
    let leg = w.tpl().leg(10 * SC, P10);
    let f3 = vec![fund_at(xk(&w.f), 3_104, 6_600)];
    let (b, _, _, _, _, next) = thb::open_leg_state(&w.lib, &live, &r, &w.script("KpfBackedOpenLeg"), seed, leg, 0, &[], T0, w.payer(&w.f, &f3)).expect("built");
    let sg = ok("a 171 leg into its reserve", &b, &w.keys);
    w.stack_of("KpfBackedOpenLeg", &sg);
    let after = find(&w, &sg, &next.hash(), next, 6_600);
    assert_eq!(after.s.gross_sum(), 10 * SC, "the reserve's row keeps the leg's ten units");
    println!("IR8-3, the honest path: a 171 reserve of a dispute period of 600 opens a position and takes a leg");
}
