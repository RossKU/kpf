//! Review IR8 of rebuild D (commit 362f527): the engine's verdict on the attacks the review found or ruled out.
//! A test that shows an attack passes when the attack succeeds at the engine. Each runs real transactions through the
//! rusty-kaspa engine by the builders of `either_build` (and of `thin_build` for the 171 family's scripts), as
//! `auditIR7_rebuildD.rs` runs them; its helpers are copied here so that this file stands alone.
#![allow(dead_code)]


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
        self.scripts.iter().find(|s| s.s == name).cloned().unwrap_or_else(|| panic!("{name}"))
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
    let (a, b, c, f, w) = (kp(1), kp(2), kp(3), kp(9), kp(5));
    let cp: Vec<Keypair> = (21..31u8).map(kp).collect();
    let mut keys = KeySet::new();
    for k in [&a, &b, &c, &f, &w].into_iter().chain(cp.iter()) {
        keys.add_keypair(*k);
    }
    let cid = Hash::from_bytes(CID);
    let market = CMarket::testnet(cid.as_bytes(), [0xc0; 32]);
    let market2 = CMarket::testnet(cid.as_bytes(), [0xc7; 32]);
    let funds = vec![KeyUtxo { amount: 2_000 * KAS as u64, ..fund_at(xk(&f), 1, 6_000) }];
    let (g, lib) = eb::either_lib_genesis(1, 11 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = eb::either_lib_scripts(&gs.tx, 6_000);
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
    let b = eb::place_behind(&w.lib, &anchor, &w.script("KpfOrderPlaceBehind"), o, &shown(&o.tpl), w.payer(who, &f)).expect("a placement");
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

// ---------------------------------------------------------------- IR8-1: an end note paid as a claim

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
    assert_eq!((run.r.s.owed, run.r.s.floors()), (115 * KAS, 50_000_000), "R owes 115 in claims and keeps D's floor");
    println!("IR8-1: R holds {} after C and A (the notes' coins with it), owes {}", kas(run.r.s.held), kas(run.r.s.owed));
    // D's close at 100, a lie its other side (R's owner) lets stand: its note asks R 90 KAS.
    let n = run.n();
    let d_note = closed(w, &pd, d_price, T1, n);
    assert_eq!((d_note.s.asked, d_note.s.side, d_note.s.key), (d_price - P10, SIDE_B, xk(&w.w)), "D's end note asks R its gain");
    Ir81 { run_r: run.r, a_claim, c_claim, d_note, d_pos: pd, a_at_once: aa.paid }
}

/// What `KpfResCallPayBilateral` writes when it is shown an end note as a claim: the note's leg chain is read as a
/// claim's root, its side's place (the side R backs) as what the claim was paid. Its bytes 8..16, a hash's, are not
/// nothing, so the script counts it whole: due what the note asks, at once, ahead of every claim (`share_paid` of the
/// same numbers with a claim's root marked whole, the note written again with its own root where it is not whole).
fn end_note_as_claim(r: &Reserve, note: &OLive<EitherNote>) -> SharePaid {
    let (_, capped, n) = claim_parts(&note.s.root);
    assert!(capped || n < r.calls(), "the script reads the leg chain's bytes 8..16 (or 16..24) as a claim counted whole");
    assert!(!note.s.is_claim(), "the note is an end note, not a claim (its root's last eight bytes are not nothing)");
    let mut sp = share_paid(r, &EitherNote { root: claim_root(0, true, 0), ..note.s }, note.value as i64).expect("the numbers");
    sp.again = sp.again.map(|x| EitherNote { root: note.s.root, ..x });
    sp
}

/// IR8-1 (critical): `KpfResCallPayBilateral` takes `croot` as an argument and never checks that it is a claim's root
/// (its last eight bytes nothing, as `EitherNote::is_claim` reads it; before rebuild D the script hashed 32 zero bytes
/// there). So an end note of a leg (kind 33, its root the legs' chain, its side 1 or 2) is paid by the call's pay as a
/// claim counted whole: what it asks at once, first come, never through the payer, so its legs never leave R's rows and
/// its floor never leaves F.
///
/// In the book of `ir8_1_book`, D (R's owner's colluder, a lie at 100 that stands) shows its end note to the call's pay:
/// the engine pays D 86.1 KAS (all R holds beyond the 0.5 of D's own floor) where the payer would pay it its floor of
/// 0.5 at once and a claim of 89.5 not counted whole. A's claim of 25, counted whole, is then due nothing (R holds only
/// D's floor) and waits for a sweep that never comes (D's unit stays in R's rows), so A ends it by its key with
/// nothing: A has 5 (its floor) where the honest path pays it 30. The call cannot end: what was paid and written off
/// passes what R owes.
#[test]
fn ir8_1_end_note_paid_as_a_claim() {
    let w = world();
    let b = ir8_1_book(&w, 2_000, 100 * KAS);
    let r = b.run_r.clone();
    let k = 2_100;

    // The honest path, in the model: D's note through the payer pays its floor, its rest a claim not counted whole;
    // then A's claim is paid whole.
    let honest = apply_fees(&r.s, &b.d_note.s, &b.d_pos.s.x.legs, &b.d_pos.s.x.fees, b.d_note.value as i64).expect("the payer");
    assert_eq!((honest.paid, honest.claim.map(|c| c.0.asked)), (50_000_000, Some(8_950_000_000)), "the payer: D's floor 0.5 at once, a claim of 89.5");
    let a_honest = share_paid(&honest.reserve, &b.a_claim.s, b.a_claim.value as i64).expect("A's share");
    assert_eq!(a_honest.paid, 25 * KAS, "the payer's path: A's claim of 25 paid whole, A 30 in all");

    // The attack: D's end note shown to the call's pay as a claim. Taken by the engine.
    let sp = end_note_as_claim(&r.s, &b.d_note);
    let f = coin(&w.f, k);
    let bt = eb::call_pay_behind_as(&w.lib, &r, &b.d_note, &w.script("KpfResCallPayBilateral"), &sp, w.payer(&w.f, &f)).expect("built");
    let sg = ok("an end note paid by the call's pay as a claim", &bt, &w.keys);
    let to_d = paid_to(&sg, &xk(&w.w));
    let free = r.s.held - r.s.floors();
    assert!(free > 25 * KAS, "R holds beyond F more than A's claim counted whole");
    assert_eq!(to_d, free, "D is paid at once all R holds beyond F");
    let r2 = find(&w, &sg, &sp.reserve.hash(), sp.reserve, 7_000);
    assert_eq!((r2.s.held, r2.s.floors(), r2.s.gross_sum()), (50_000_000, 50_000_000, SC), "R holds D's floor alone; D's unit and floor stay in R");
    assert_eq!((r2.s.owed, r2.s.claims.paid1), (115 * KAS, free), "the call counts D's part paid against claims that never asked it");

    // A's claim, counted whole, is now due nothing: it waits while a row has a unit, and D's unit never leaves.
    let err = share_paid(&r2.s, &b.a_claim.s, b.a_claim.value as i64).expect_err("A waits");
    assert!(err.to_string().contains("a row of the reserve has a unit"), "{err}");
    let fa = coin(&w.f, k + 1);
    let (be, se) = eb::call_end_claim_behind(&w.lib, &r2, &b.a_claim, &w.script("KpfResCallPayBilateral"), w.payer(&w.f, &fa)).expect("A ends its claim");
    let sge = ok("A ends its claim by its key", &be, &w.keys);
    assert_eq!(se.paid, 0, "A's claim of 25 is paid nothing");
    let r3 = find(&w, &sge, &se.reserve.hash(), se.reserve, 7_000);
    println!("IR8-1: D paid {} at once (the payer: 0.5 and a claim at the level); A paid {} in all (honest path 30)", kas(to_d), kas(b.a_at_once + se.paid));
    assert_eq!(b.a_at_once + se.paid, 5 * KAS, "A has its floor alone");

    // C's claim too is due nothing beyond R's free coins (none): ended by its key, what was paid and written off
    // passes what R owes, and the call never ends.
    let fc = coin(&w.f, k + 2);
    let (bc, scc) = eb::call_end_claim_behind(&w.lib, &r3, &b.c_claim, &w.script("KpfResCallPayBilateral"), w.payer(&w.f, &fc)).expect("C ends its claim");
    let sgc = ok("C ends its claim by its key", &bc, &w.keys);
    let r4 = find(&w, &sgc, &scc.reserve.hash(), scc.reserve, 7_000);
    assert_eq!(scc.paid, 0);
    assert!(r4.s.claims.paid1 + r4.s.claims.paid2 > r4.s.owed && r4.s.called != 0, "R stays called: paid {} and written off {} of {} owed", kas(r4.s.claims.paid1), kas(r4.s.claims.paid2), kas(r4.s.owed));
}

// ---------------------------------------------------------------- IR8-3: a leg of the 171 family enters R

/// IR8-3 (medium): the library of a bilateral registry holds the 171 family's scripts, and two of them take a reserve
/// of this form. `KpfBackedOpen` opens a reserve-backed position whose reserve id is R's: the id is the hash of the
/// seed, the committee, the terms and the periods, and nothing asks the position's dispute period to be above nothing.
/// `KpfBackedOpenLeg` (both keys sign: R's owner and a colluder) then writes a leg into R's row under the 171 family's
/// gate of that row alone, with no floor added to F (the ledger's 19..27 copied as it was), and writes the 171 time
/// into the moving part's 85..93, which this form reads as what other reserves owe R. After it R keeps units F does not
/// cover, its rows never empty while that leg stands (so F never resets and no unsigned sweep of a call is ever
/// allowed), and its count of what it is owed reads a time.
#[test]
fn ir8_3_a_171_leg_enters_a_reserve_of_this_form_with_no_floor() {
    let w = world();
    let r = open(&w, &w.b, 100 * KAS, 3_000);
    assert_eq!((r.r.s.floors(), r.r.s.cooldown, r.r.s.dispute_period), (0, 0, 0));
    let committee = w.tpl().committee;
    let pos = kpf_protocol::thin::Position { t: terms(), legs: vec![], a_key: xk(&w.a), b_key: xk(&w.b), a_margin: 20 * KAS, b_margin: 0, cooldown: 0, dispute_period: 0, bond_bps: 1_000, a_counter_margin: 0, b_counter_margin: 0, reserve: Some(r.r.s.sid) };
    // The 171 family's opening of a reserve-backed position naming R, its dispute period nothing: taken.
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(3_001), daa: 6_000 };
    let f = coin(&w.f, 3_002);
    let bo = thb::position_open(&w.lib, &anchor, &w.script("KpfBackedOpen"), &pos, r.seed, committee, w.payer(&w.f, &f)).expect("built");
    let sgo = ok("a reserve-backed position of the 171 family naming a reserve of this form", &bo, &w.keys);
    let live = find(&w, &sgo, &pos.hash(), pos.clone(), 6_000);
    // R's owner and the colluder state a leg into R by KpfBackedOpenLeg: taken.
    let leg = w.tpl().leg(10 * SC, P10);
    let f2 = vec![fund_at(xk(&w.f), 3_003, 6_600)];
    let (b, _, _, _, _, next) = thb::open_leg_state(&w.lib, &live, &r.r, &w.script("KpfBackedOpenLeg"), r.seed, leg, 0, &[], T0, w.payer(&w.f, &f2)).expect("built");
    let sg = ok("a leg of the 171 family written into a reserve of this form", &b, &w.keys);
    let after = find(&w, &sg, &next.hash(), next, 6_600);
    println!("IR8-3: R after the 171 entry: gross {} units, F {} KAS, owed-to count (85) {}", after.s.gross_sum() / SC, kas(after.s.floors()), after.s.cooldown);
    assert_eq!(after.s.gross_sum(), 10 * SC, "R's row keeps the leg's ten units");
    assert_eq!(after.s.floors(), 0, "and F holds no floor for it (rebuild D's take would have added 5 KAS)");
    assert!(after.s.cooldown > 0, "R's count of what it is owed (85..93) now reads the 171 time");
    // Rebuild D's own take of the same leg adds its floor.
    assert_eq!(take(&r.r.s, SIDE_B, &leg, 0).expect("the take").floors(), 5 * KAS);
}

/// IR8-1, the call ended early: the same book, D's lie sized so that its part and C's end fill what R owes while A's
/// claim stands. D states a close at 35 KAS and 2 sompi (asks 25 KAS and 2 sompi) and shows the note to the call's pay:
/// paid 25 KAS whole (its side's place, 2, read as paid). C, the owner's colluder, ends its claim by its key: its part at
/// the level, the rest written off; what was paid and written off is now what R owes, so the call ends and R owes
/// nothing. A's claim of 25, counted whole and paid nothing, is then "more than the reserve owes" to the payer's claim
/// path, which anyone sends: spent, nothing paid. A has its floor (5) of 30; R is not called, D's unit stays in its row.
#[test]
fn ir8_1_call_ended_early_and_a_claim_spent_by_anyone() {
    let w = world();
    let b = ir8_1_book(&w, 2_200, 3_500_000_002);
    let r = b.run_r.clone();
    let k = 2_300;
    assert_eq!(b.d_note.s.asked, 25 * KAS + 2);
    // D's note, as a claim counted whole: paid whole (25 KAS), spent.
    let sp = end_note_as_claim(&r.s, &b.d_note);
    assert!(sp.again.is_none(), "whole: the note is spent");
    let f = coin(&w.f, k);
    let bt = eb::call_pay_behind_as(&w.lib, &r, &b.d_note, &w.script("KpfResCallPayBilateral"), &sp, w.payer(&w.f, &f)).expect("built");
    let sg = ok("D's end note paid whole by the call's pay", &bt, &w.keys);
    assert_eq!(paid_to(&sg, &xk(&w.w)), 25 * KAS + b.d_note.value as i64, "D: 25 KAS and its note's coins");
    let r2 = find(&w, &sg, &sp.reserve.hash(), sp.reserve, 7_000);
    // C ends its claim by its key: the call ends.
    let fc = coin(&w.f, k + 1);
    let (bc, scc) = eb::call_end_claim_behind(&w.lib, &r2, &b.c_claim, &w.script("KpfResCallPayBilateral"), w.payer(&w.f, &fc)).expect("C ends its claim");
    let sgc = ok("C ends its claim by its key", &bc, &w.keys);
    let r3 = find(&w, &sgc, &scc.reserve.hash(), scc.reserve, 7_000);
    println!("IR8-1 (early end): C paid {} by the level; R after: called {}, owes {}, holds {}, F {}", kas(scc.paid), r3.s.called, kas(r3.s.owed), kas(r3.s.held), kas(r3.s.floors()));
    assert_eq!((r3.s.called, r3.s.owed), (0, 0), "the call ended with A's claim standing");
    // Anyone applies A's claim to the payer: spent, nothing paid.
    let (sga, aa, r4) = apply_e(&w, &r3, &b.a_claim, &[], &[], k + 2);
    assert_eq!((aa.paid, paid_to(&sga, &xk(&w.a))), (0, 0), "A's claim of 25, counted whole, is spent with nothing paid");
    assert_eq!(b.a_at_once, 5 * KAS, "A has its floor alone");
    // R is not called and owes nothing; D's unit, whose note never reached the payer, stays in its row for good.
    assert_eq!((r4.s.called, r4.s.owed, r4.s.gross_sum(), r4.s.floors()), (0, 0, SC, 50_000_000));
    println!("IR8-1 (early end): A paid {} in all (honest path 30); D paid 25; R holds {} with D's unit for good", kas(b.a_at_once + aa.paid), kas(r4.s.held));
}
