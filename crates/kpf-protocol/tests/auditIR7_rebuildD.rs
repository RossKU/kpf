//! Rebuild D at the engine (docs/DESIGN-RESERVE-SOUND.md, section 11.2): the part of the sound reserve with no price.
//! Each leg's floor kept in the reserve's ledger (18..27), the invariant that a reserve holds at least its floors, the
//! floor paid at once at the leg's end even while called, a close by both asking at most the floor, the newcomer-behind
//! cells refused, the call paying each claim the same multiple of its floor and never more than it asks, nets senior, a
//! hedge bringing coins for its own floor, coins added at a take counted, the opening writing zeros at 36..69.
//!
//! Each test runs real transactions through the rusty-kaspa engine by the builders of `either_build`, as
//! `auditIR2_econ.rs` runs them, asserts the script's verdict, the outputs' values and the model's equal result, and
//! prints the deepest stack it measured (`cargo test ... -- --nocapture`). A forgery is the transaction the model would
//! refuse, built as written and refused by the script.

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
use kpf_protocol::reserve::{Reserve, NOTE_MIN};
use kpf_protocol::state::int8;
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
    let (g, lib) = eb::either_lib_genesis(1, 13 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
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
    // (Every other part of its source refuses what this one takes: docs/DESIGN-SPLIT.md, decision 267.)
    b.refused_by_other_parts(keys).unwrap_or_else(|e| panic!("{what}: {e}"));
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

// ---------------------------------------------------------------- 1. KpfResOpenBilateral

/// The opening writes the ledger's 36..69 as a push of 32 zero bytes (rebuild D, 4.5): the opened state is
/// `reserve_opened_of`'s, read back by the folder's object and by `posobj`; the opening that writes the option rows'
/// constant root, as before rebuild D, is refused at the script.
#[test]
fn d_open_writes_zero_books() {
    let w = world();
    let (o, sg) = open_t(&w, &w.b, 100 * KAS, 100, terms());
    let r = o.r.s;
    assert_eq!(r.books_head()[36..69], [&[0x20u8][..], &[0u8; 32]].concat()[..], "36..69: a push of 32 zero bytes");
    assert_eq!((r.floors(), r.eu(), r.cr(), r.calls()), (0, 0, 0, 0));
    assert_eq!(reserve_opened_of(&r.terms(), &r.moving()), Some(r), "the opened state is reserve_opened_of's");
    let enc = kpf_protocol::posobj::PosObj::Reserve(r).encode();
    assert_eq!(kpf_protocol::posobj::PosObj::decode(&enc).ok(), Some(kpf_protocol::posobj::PosObj::Reserve(r)), "posobj reads it back");
    let obj = EitherObj::Reserve { r, seed: o.seed };
    assert_eq!(EitherObj::decode(&obj.encode()[1..]).ok(), Some(obj), "the folder's object reads it back");
    // The opening as it was before rebuild D, the option rows' constant root at 36..69: refused at the script.
    let old = Reserve { root: Reserve::root_opened(), ..r };
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(101), daa: 6_000 };
    let f = coin(&w.b, 101);
    let (b, r2) = eb::reserve_open_bilateral(&w.lib, &anchor, &w.script("KpfResOpenBilateral"), terms(), w.tpl().committee, xk(&w.b), 100 * KAS, 1_000, w.payer(&w.b, &f)).expect("an opening");
    let old2 = Reserve { root: old.root, ..r2 };
    refused("an opening that writes the option rows' root", &rewritten(&w, &b, &r2.hash(), &old2.hash()), &w.keys, 1);
    println!("KpfResOpenBilateral: {} bytes; an opening {} bytes, stack {}", eb_len("KpfResOpenBilateral"), sg.mass.size, stack::deepest_at(&sg, 1).1);
}

fn eb_len(name: &str) -> usize {
    kpf_protocol::bilateral_build::code_of(name).map(|c| c.len()).unwrap_or(0)
}

// ---------------------------------------------------------------- 2. KpfResTakeLeg

/// A take adds the leg's floor to `F` (4.1): R of 100 KAS takes 10 at 10, and its ledger's 19..27 reads 500,000,000
/// (5 % of 100 KAS). A take that writes the ledger as before (no floor) is refused at the script.
#[test]
fn d_take_adds_its_floor() {
    let w = world();
    let r = open(&w, &w.b, 100 * KAS, 200);
    let ro = place(&w, &order(&w, &w.b, Some(&r), 2, 10 * SC, P10, 0), 201);
    let fo = place(&w, &order(&w, &w.a, None, 1, 10 * SC, P10, 10 * KAS), 202);
    let (b, mb) = enter_in(&w, &w.tpl(), &fo, &ro, None, Some(&r), 0, 10 * SC, P10, (0, 0), 203).expect("a match");
    let after = mb.b.expect("R's take");
    assert_eq!((after.floors(), int8(&after.books_head()[19..27])), (500_000_000, 500_000_000), "F: 5 KAS, at the ledger's 19");
    assert_eq!(after, take(&r.r.s, SIDE_B, &w.tpl().leg(10 * SC, P10), 0).unwrap(), "the model's take");
    let forged = after.with_floors(0);
    refused("a take that writes no floor", &rewritten(&w, &b, &after.hash(), &forged.hash()), &w.keys, 4);
    let sg = ok("R takes 10 at 10", &b, &w.keys);
    println!("KpfResTakeLeg: {} bytes, stack {}", eb_len("KpfResTakeLeg"), w.stack_of("KpfResTakeLeg", &sg));
}

/// What R holds less what it owes covers its floors with the new leg's, whatever its rows' gate says (4.1). R of 100 KAS
/// keeps 95 of floors (9.5 units short and 9.5 long at 100, set off): a leg of floor 6 (1.2 units at 100, within the
/// gate) is refused, by the model and at the script; one of floor 5 (1 unit at 100) is taken. (An order holds 20 units
/// at the most, so these books are priced at 100 KAS a unit.)
#[test]
fn d_take_beyond_free_coins_refused() {
    let w = world();
    let p100 = 100 * KAS;
    let r = open(&w, &w.b, 100 * KAS, 300);
    let (_, r) = facing(&w, &r, 2, &w.a, 60 * KAS, 95 * SC / 10, p100, 301);
    let (_, r) = facing(&w, &r, 1, &w.c, 60 * KAS, 95 * SC / 10, p100, 305);
    assert_eq!(r.r.s.floors(), 95 * KAS);
    let leg12 = w.tpl().leg(12 * SC / 10, p100);
    assert!(take(&Reserve { held: 1_000 * KAS, ..r.r.s }, SIDE_B, &leg12, 0).is_ok(), "the leg of floor 6 is within the rows' gate");
    let err = take(&r.r.s, SIDE_B, &leg12, 0).expect_err("refused by the floors");
    assert!(err.to_string().contains("the floors"), "{err}");
    // At the script: the take as written with the floor counted but R short of it.
    let ro = place(&w, &order(&w, &w.b, Some(&r), 2, 12 * SC / 10, p100, 0), 309);
    let fo = place(&w, &order(&w, &w.w, None, 1, 12 * SC / 10, p100, 10 * KAS), 310);
    let m = either_match(&w.tpl(), &fo.s, fo.value as i64, &ro.s, ro.value as i64, 12 * SC / 10, p100).unwrap().born([fo.s.seed, ro.s.seed], [fo.daa as i64, ro.daa as i64]);
    let mut forged = r.r.s;
    let row = forged.rows[0];
    forged.rows[0] = kpf_protocol::reserve::ReserveRow { net: row.net - 12 * SC / 10, gross: row.gross + 12 * SC / 10, entered: row.entered + 120 * KAS, ..row };
    forged.basis -= 120 * KAS;
    let forged = forged.with_floors(101 * KAS);
    let (t1, _) = w.takes("KpfResTakeLeg");
    let bb = Behind { reserve: &r.r, seed: r.seed, row: 0, take: &t1 };
    let f = coin(&w.f, 311);
    let b = eb::match_behind_as(&w.lib, &w.tpl().bytes(), &fo, &ro, None, Some(&bb), &w.script("KpfOrderMatchBehind"), 12 * SC / 10, p100, &m, None, Some(&forged), w.payer(&w.f, &f)).expect("built");
    refused("a leg whose floor R holds no coins for", &b, &w.keys, 4);
    // A leg of floor 5 is taken: F 100 of 100.
    let (_, r2) = facing(&w, &r, 2, &w.w, 10 * KAS, SC, p100, 312);
    assert_eq!((r2.r.s.floors(), r2.r.s.held), (100 * KAS, 100 * KAS));
}

/// A hedge brings coins for its own floor (4.1, IR7-9): R of 95 KAS, short 10 at 100 and long 9 at 100, keeps 95 of
/// floors. A hedge of 1 long at 100 (floor 5) with nothing added is refused by the model and at the script, though the
/// rows' gate passes it; with 5 KAS added in the same transaction it is taken, and R's state holds the coins.
#[test]
fn d_hedge_brings_its_floor() {
    let w = world();
    let p100 = 100 * KAS;
    let r = open(&w, &w.b, 95 * KAS, 400);
    let (_, r) = facing(&w, &r, 2, &w.a, 60 * KAS, 10 * SC, p100, 401);
    let (_, r) = facing(&w, &r, 1, &w.c, 60 * KAS, 9 * SC, p100, 405);
    assert_eq!((r.r.s.floors(), r.r.s.held), (95 * KAS, 95 * KAS), "F equals what R holds");
    let leg = w.tpl().leg(SC, p100);
    assert!(take(&r.r.s, SIDE_A, &leg, 0).is_err(), "the model refuses the hedge with nothing added");
    assert!(take(&Reserve { held: 1_000 * KAS, ..r.r.s }, SIDE_A, &leg, 0).is_ok(), "the rows' gate passes it");
    let ro = place(&w, &order(&w, &w.b, Some(&r), 1, SC, p100, 0), 409);
    let fo = place(&w, &order(&w, &w.w, None, 2, SC, p100, 10 * KAS), 410);
    let (b, mb) = enter_in(&w, &w.tpl(), &ro, &fo, Some(&r), None, 0, SC, p100, (5 * KAS, 0), 411).expect("the hedge with 5 KAS");
    let after = mb.a.expect("R's take");
    assert_eq!((after.held, after.floors()), (100 * KAS, 100 * KAS), "R holds the coins added, and the floors");
    // The same transaction with R written as if nothing were added, its output holding what it held: refused.
    let mut none = b.clone();
    let k = none.tx.outputs.iter().position(|x| x.script_public_key == hash_spk(&w.lib, &after.hash())).unwrap();
    none.tx.outputs[k].value -= 5 * KAS as u64;
    none.tx.outputs[k].script_public_key = hash_spk(&w.lib, &Reserve { held: 95 * KAS, ..after }.hash());
    refused("the hedge with nothing added", &none, &w.keys, 4);
    let sg = ok("the hedge with its floor added", &b, &w.keys);
    let out = sg.tx.outputs.iter().find(|x| x.script_public_key == hash_spk(&w.lib, &after.hash())).unwrap();
    assert_eq!(out.value as i64, r.r.value as i64 + 5 * KAS, "the output holds the 5 KAS");
    println!("a hedge bringing its floor: {} bytes; KpfResTakeLeg stack {}", sg.mass.size, w.stack_of("KpfResTakeLeg", &sg));
}

/// The floor is the terms' maintenance where it is above 5 % (4.1): on terms of 800 bp a leg of 100 KAS keeps 8 KAS; on
/// terms of 100 bp, 5 KAS.
#[test]
fn d_floor_is_the_maintenance_where_higher() {
    let w = world();
    for (mmr, want, k) in [(800i64, 8 * KAS, 500u32), (100, 5 * KAS, 520)] {
        let t = XTerms { mmr_bps: mmr, ..terms() };
        let tpl = w.tpl_of(&w.market, t);
        let (r, _) = open_t(&w, &w.b, 100 * KAS, k, t);
        let ro = place(&w, &order_of(&tpl, &w.b, Some(&r), 2, 10 * SC, P10, 0), k + 1);
        let fo = place(&w, &order_of(&tpl, &w.a, None, 1, 10 * SC, P10, 10 * KAS), k + 2);
        let e = entered(&w, &tpl, &fo, &ro, None, Some(&r), 0, 10 * SC, P10, (0, 0), k + 3);
        let rb = e.rb.expect("R's take");
        assert_eq!(rb.s.floors(), want, "terms of {mmr} bp");
        assert_eq!(floor_in(&t, SIDE_B, &tpl.leg(10 * SC, P10), None), Some(want));
    }
}

// ---------------------------------------------------------------- 3. KpfResTakeLegFee

/// A fee leg's floor holds thirty days of the fee R pays on it (4.1): at the cap (50 bp a day, k 5,000) on 100 KAS,
/// R behind A (long, who pays a fee above nothing): 5 KAS and 15 KAS of fee, 20 KAS. R behind B, paid the fee: 5 KAS.
#[test]
fn d_fee_leg_floor_holds_thirty_days() {
    let w = world();
    for (rway, want, k) in [(1i64, 20 * KAS, 600u32), (2, 5 * KAS, 620)] {
        let ft_k: i64 = 5_000;
        let r = open(&w, &w.b, 100 * KAS, k);
        let ro = OLive { daa: 6_000, ..place(&w, &EitherOrder { fee: fee_k_of(rway == 1, ft_k), ..order(&w, &w.b, Some(&r), rway, 10 * SC, P10, 0) }, k + 1) };
        let fo = OLive { daa: 6_000, ..place(&w, &EitherOrder { fee: fee_k_of(3 - rway == 1, ft_k), ..order(&w, &w.a, None, 3 - rway, 10 * SC, P10, 30 * KAS) }, k + 2) };
        let (long, short) = if rway == 1 { (&ro, &fo) } else { (&fo, &ro) };
        let (t1, _) = w.takes("KpfResTakeLeg");
        let bh = Behind { reserve: &r.r, seed: r.seed, row: 0, take: &t1 };
        let (ba, bb) = if rway == 1 { (Some(&bh), None) } else { (None, Some(&bh)) };
        let f = coin(&w.f, k + 3);
        let (b, mb) = eb::match_behind(&w.lib, &w.tpl(), long, short, ba, bb, &w.script("KpfOrderMatchBehind"), 10 * SC, P10, w.payer(&w.f, &f)).expect("a fee match");
        let after = if rway == 1 { mb.a } else { mb.b }.expect("R's take");
        assert_eq!(after.floors(), want, "R {} the fee: its floor", if rway == 1 { "pays" } else { "is paid" });
        let sg = ok("a fee leg taken", &b, &w.keys);
        println!("KpfResTakeLegFee: {} bytes, stack {}", eb_len("KpfResTakeLeg"), w.stack_of("KpfResTakeLeg", &sg));
        refused("a fee take that writes no floor", &rewritten(&w, &b, &after.hash(), &after.with_floors(0).hash()), &w.keys, 4);
    }
}

/// R behind B is paid the fee: the leg's floor is the plain one (5 KAS), and a take written with the fee's thirty
/// days in it is refused. (The pair of `d_fee_leg_floor_holds_thirty_days`, as the paper names it.)
#[test]
fn d_fee_leg_received_has_the_plain_floor() {
    let w = world();
    let ft_k: i64 = 5_000;
    let r = open(&w, &w.b, 100 * KAS, 640);
    let ro = OLive { daa: 6_000, ..place(&w, &EitherOrder { fee: fee_k_of(false, ft_k), ..order(&w, &w.b, Some(&r), 2, 10 * SC, P10, 0) }, 641) };
    let fo = OLive { daa: 6_000, ..place(&w, &EitherOrder { fee: fee_k_of(true, ft_k), ..order(&w, &w.a, None, 1, 10 * SC, P10, 30 * KAS) }, 642) };
    let (t1, _) = w.takes("KpfResTakeLeg");
    let bb = Behind { reserve: &r.r, seed: r.seed, row: 0, take: &t1 };
    let f = coin(&w.f, 643);
    let (b, mb) = eb::match_behind(&w.lib, &w.tpl(), &fo, &ro, None, Some(&bb), &w.script("KpfOrderMatchBehind"), 10 * SC, P10, w.payer(&w.f, &f)).expect("a fee match");
    let after = mb.b.expect("R's take");
    assert_eq!(after.floors(), 5 * KAS);
    refused("a received fee counted in the floor", &rewritten(&w, &b, &after.hash(), &after.with_floors(20 * KAS).hash()), &w.keys, 4);
    ok("the plain floor", &b, &w.keys);
}

// ---------------------------------------------------------------- 4. KpfResApplyLeftBilateral

/// `facing` in the terms `tpl`, R's leg in row `row`.
#[allow(clippy::too_many_arguments)]
fn facing_in(w: &W, tpl: &BilateralTerms, row: usize, r: &Opened, rway: i64, who: &Keypair, margin: i64, n: i64, x: i64, k: u32) -> (OLive<Either>, Opened) {
    let ro = place(w, &order_of(tpl, &w.b, Some(r), rway, n, x, 0), k);
    let fo = place(w, &order_of(tpl, who, None, 3 - rway, n, x, margin), k + 1);
    let (long, short, a, b) = if rway == 1 { (&ro, &fo, Some(r), None) } else { (&fo, &ro, None, Some(r)) };
    let e = entered(w, tpl, long, short, a, b, row, n, x, (0, 0), k + 2);
    let after = if rway == 1 { e.ra } else { e.rb }.expect("R took the leg");
    (e.pos, Opened { r: after, seed: r.seed })
}

/// A leg's floor is paid at once, called or not (4.2). R (100 KAS) backs three sides at 10, each long 10 at 10. A1's
/// lie (a close at 100 asking 900, which stands) is paid its floor and calls R. Then A2's note asking 3, below its floor
/// of 5, is paid 3 whole; A3's asking 8 is paid 5 at once and the rest, 3, is a claim whose root holds its floor (5 KAS).
#[test]
fn d_floor_paid_at_once_called_or_not() {
    let w = world();
    let r0 = open(&w, &w.b, 100 * KAS, 700);
    let (p1, r1) = facing(&w, &r0, 2, &w.a, 10 * KAS, 10 * SC, P10, 701);
    let (p2, r2) = facing(&w, &r1, 2, &w.c, 10 * KAS, 10 * SC, P10, 704);
    let (p3, r3) = facing(&w, &r2, 2, &w.w, 10 * KAS, 10 * SC, P10, 707);
    assert_eq!(r3.r.s.floors(), 15 * KAS);
    let mut run = Run { w: &w, r: r3.r.clone(), claims: vec![], k: 720 };
    let a1 = run.close(&p1, 100 * KAS, T0);
    assert_eq!((a1.paid, run.r.s.called), (5 * KAS, CALLED), "the lie: its floor at once, R called");
    let a2 = run.close(&p2, 1_030_000_000, T0);
    assert_eq!((a2.paid, a2.claim.is_none(), run.r.s.called), (3 * KAS, true, CALLED), "asking 3 on a floor of 5: paid 3 whole while R is called");
    let a3 = run.close(&p3, 1_080_000_000, T0);
    let (c3, _) = a3.claim.expect("a claim of 3");
    assert_eq!((a3.paid, c3.asked), (5 * KAS, 3 * KAS), "asking 8: 5 at once, 3 a claim");
    let (e, capped, n) = claim_parts(&c3.root);
    assert_eq!((e, n), (5 * KAS, 0), "the claim's root holds its floor and the call count");
    assert!(capped, "its ask (3) is within the level's part of its floor: counted whole at its writing");
    assert_eq!(run.r.s.floors(), 0, "every leg left: no floor");
}

/// The path of `ir2_3`'s book with C's leg of `n` units at `x` (C short in the position with `cm`), closed at 10 at T0;
/// A then closes at 13 at T1; every claim paid as due. What A and C were paid in all, and R's state at the end.
fn ir2_3_path(w: &W, k: u32, n: i64, x: i64, cm: i64) -> (i64, i64, Reserve) {
    let r0 = open(w, &w.b, 100 * KAS, k);
    let (pa, r1) = facing(w, &r0, 2, &w.a, 10 * KAS, 10 * SC, P10, k + 1);
    let (pc, r2) = facing(w, &r1, 1, &w.c, cm, n, x, k + 4);
    let mut run = Run { w, r: r2.r.clone(), claims: vec![], k: k + 10 };
    let ac = run.close(&pc, P10, T0);
    let aa = run.close(&pa, P13, T1);
    let got = run.finish();
    let r = run.r.s;
    (aa.paid + got.get(&xk(&w.a)).copied().unwrap_or(0), ac.paid + got.get(&xk(&w.c)).copied().unwrap_or(0), r)
}

/// `ir2_3`'s P1 (7.1): C long 10 at 20 behind R's order (C's floor 10), closed at 10: its rest (90) is more than R's free
/// coins (85.8), so R is called; A's claim is counted whole at the level. A 30, C 71.6.
#[test]
fn d_ir2_3_p1() {
    let w = world();
    let (a, c, r) = ir2_3_path(&w, 800, 10 * SC, P20, 10 * KAS);
    println!("P1: A paid {}, C paid {}", kas(a), kas(c));
    assert_eq!((a, c), (30 * KAS, 7_160_000_000), "P1: A 30, C 71.6");
    assert_eq!((r.called, r.held), (0, 0), "every claim paid: the call ends, R empty");
}

/// P1 sized to fit (7.1): 10 at 19, C's 90 paid at once from free coins; A 11.6, C 90.
#[test]
fn d_ir2_3_p1_at_19() {
    let w = world();
    let (a, c, _) = ir2_3_path(&w, 830, 10 * SC, 1_900_000_000, 10 * KAS);
    println!("P1 at 19: A paid {}, C paid {}", kas(a), kas(c));
    assert_eq!((a, c), (1_160_000_000, 90 * KAS), "P1 at 19: A 11.6, C 90");
}

/// P4 (7.1): 1 unit at 1,900 (floor 95), C closed at 10: the worst case of an honest side in `ir2_3`'s book under rebuild
/// D. A 5.08 (its floor and its share), C 96.52.
#[test]
fn d_ir2_3_p4() {
    let w = world();
    let (a, c, _) = ir2_3_path(&w, 860, SC, 1_900 * KAS, 95 * KAS);
    println!("P4: A paid {}, C paid {}", kas(a), kas(c));
    assert_eq!((a, c), (508_000_000, 9_652_000_000), "P4: A 5.08, C 96.52");
}

/// Ten sides at the gate (86.3 KAS), each long 10 at 10 against R: R and the ten positions.
fn ten_sides(w: &W, k: u32) -> (Opened, Vec<OLive<Either>>) {
    let mut r = open(w, &w.b, 8_630_000_000, k);
    let mut ps = vec![];
    for (i, who) in w.cp.iter().enumerate() {
        let (p, r2) = facing(w, &r, 2, who, 10 * KAS, 10 * SC, P10, k + 1 + 3 * i as u32);
        ps.push(p);
        r = r2;
    }
    assert_eq!((r.r.s.floors(), r.r.s.held), (50 * KAS, 8_630_000_000));
    (r, ps)
}

/// The move rule counts each row beyond its floors (4.2): ten sides at the gate, a 10 % move. The first note's row keeps
/// 90 units that ask 45 beyond their floors where R holds 32.1 free after it: R is called by it, the note paid its floor.
/// After the shares each side has 9.43.
#[test]
fn d_move_rule_beyond_floors_calls_r() {
    let w = world();
    let (r, ps) = ten_sides(&w, 900);
    let r = r.r;
    let leg = ps[0].s.x.legs[0];
    let after = Reserve { held: r.s.held + 80_000_000, ..leave(&r.s, SIDE_B, &leg).unwrap().0 }.with_floors(45 * KAS);
    assert!(own_move_calls(&after, SIDE_B, &leg, 10 * KAS), "the first note's own move calls R");
    assert!(!own_move_calls(&Reserve { held: after.held + 13 * KAS, ..after }, SIDE_B, &leg, 10 * KAS), "with 13 KAS more it would not");
    let mut run = Run { w: &w, r, claims: vec![], k: 940 };
    let first = run.close(&ps[0], P11, T0);
    assert_eq!((first.paid, run.r.s.called), (5 * KAS, CALLED));
    let mut paid: Vec<i64> = vec![first.paid];
    for p in &ps[1..] {
        paid.push(run.close(p, P11, T0).paid);
    }
    let got = run.finish();
    let all: Vec<i64> = w.cp.iter().zip(&paid).map(|(k, p)| p + got.get(&xk(k)).copied().unwrap_or(0)).collect();
    println!("ten sides at 10 %: each paid {:?}", all.iter().map(|x| kas(*x)).collect::<Vec<_>>());
    assert_eq!(all, vec![943_000_000; 10], "9.43 each");
}

/// `F` is written nothing where the ledger's sum of gross units becomes nothing (4.1): two legs of 3 units at
/// 3.33333333 keep 0.5 KAS of floor each, rounded up; the first leaves rounded down, `F` a sompi high; the second leaves
/// the rows empty, and `F` is nothing, not a sompi.
#[test]
fn d_f_resets_when_rows_empty() {
    let w = world();
    let x = 333_333_333;
    let r0 = open(&w, &w.b, 100 * KAS, 1_000);
    let (p1, r1) = facing(&w, &r0, 2, &w.a, 10 * KAS, 3 * SC, x, 1_001);
    let (p2, r2) = facing(&w, &r1, 2, &w.c, 10 * KAS, 3 * SC, x, 1_004);
    assert_eq!(r2.r.s.floors(), 100_000_000);
    let mut run = Run { w: &w, r: r2.r.clone(), claims: vec![], k: 1_010 };
    run.close(&p1, x, T0);
    assert_eq!(run.r.s.floors(), 50_000_001, "the first leaves its floor rounded down: F a sompi high");
    run.close(&p2, x, T0);
    assert_eq!((run.r.s.floors(), run.r.s.gross_sum()), (0, 0), "the rows empty: F nothing");
}

/// A claim applied while R is not called (after `back`) is paid whole, at most what R holds beyond its floors, and what
/// it is paid leaves `Cr` (4.2, 4.4). R backs A1 and A2 (floors 10); A1's lie of 60 pays its floor and calls R; R is
/// brought back (it holds 95.8 against 55 owed and 5 of floors); A1's claim is then paid 55 whole by the payer, `Cr` and
/// what R owes fall to nothing, and A2's floor stays.
#[test]
fn d_claim_path_keeps_f() {
    let w = world();
    let r0 = open(&w, &w.b, 100 * KAS, 1_100);
    let (p1, r1) = facing(&w, &r0, 2, &w.a, 10 * KAS, 10 * SC, P10, 1_101);
    let (_p2, r2) = facing(&w, &r1, 2, &w.c, 10 * KAS, 10 * SC, P10, 1_104);
    let mut run = Run { w: &w, r: r2.r.clone(), claims: vec![], k: 1_110 };
    let a1 = run.close(&p1, 1_600_000_000, T0);
    assert_eq!((a1.paid, run.r.s.called, run.r.s.owed, run.r.s.floors()), (5 * KAS, CALLED, 55 * KAS, 5 * KAS));
    let f = coin(&w.f, 1_120);
    let (b, back) = eb::back_behind(&w.lib, &OLive { s: Reserve { called: 5_000, ..run.r.s }, ..run.r.clone() }, &w.script("KpfResWithdrawBilateral"), w.payer(&w.f, &f)).expect("brought back");
    let sg = ok("R brought back", &b, &w.keys);
    w.stack_of("KpfResWithdrawBilateral", &sg);
    assert_eq!((back.called, back.cr(), back.eu(), back.calls()), (0, 55 * KAS, 0, 1), "back: every claim counted whole");
    let rb = find(&w, &sg, &back.hash(), back, 6_000);
    let claim = run.claims.pop().expect("A1's claim");
    let f = coin(&w.f, 1_121);
    let (b, ap) = eb::apply_behind(&w.lib, &rb, &claim, &[], &w.script("KpfResApplyLeftBilateral"), w.payer(&w.f, &f)).expect("the claim applied");
    // A forgery: the claim paid without taking it off Cr.
    let forged = ap.reserve.with_level(0, 55 * KAS, 1);
    refused("a claim paid that leaves Cr as it was", &rewritten(&w, &b, &ap.reserve.hash(), &forged.hash()), &w.keys, 1);
    let sg = ok("the claim paid by the payer", &b, &w.keys);
    w.stack_of("KpfResApplyLeftBilateral", &sg);
    assert_eq!((ap.paid, paid_to(&sg, &xk(&w.a))), (55 * KAS, 55 * KAS), "paid whole");
    assert_eq!((ap.reserve.owed, ap.reserve.cr(), ap.reserve.floors()), (0, 0, 5 * KAS), "Cr and what R owes fall by it; A2's floor stays");
    assert!(ap.reserve.held >= ap.reserve.floors(), "never from the floors");
}

// ---------------------------------------------------------------- 5. KpfResApplyLeftManyBilateral

/// A net is senior (4.3, IR7-3): A holds two positions against R, long 20 at 10 and short 10 at 13 at the market. A
/// stranger merges and nets them, signing nothing: the note of the two pieces asks R the 30 KAS the entries locked, and
/// is paid at once (the pieces' floors 5 and 6.5 leave `F`); A's last leg keeps its floor.
#[test]
fn d_strangers_net_is_senior() {
    let w = world();
    let r0 = open(&w, &w.b, 100 * KAS, 1_200);
    let (p1, r1) = facing(&w, &r0, 2, &w.a, 20 * KAS, 20 * SC, P10, 1_201);
    let (p2, r2) = facing(&w, &r1, 1, &w.a, 10 * KAS, 10 * SC, P13, 1_204);
    assert_eq!(r2.r.s.floors(), 1_650_000_000, "10 + 6.5");
    let f = vec![fund_at(xk(&w.w), 1_210, 6_400)];
    let (b, m) = eb::merge_behind(&w.lib, &p1, &p2, &w.script("KpfBiMergeBehind"), By::Nobody, w.payer(&w.w, &f)).expect("merged by a stranger");
    let sg = ok("merged by nobody's signature", &b, &w.keys);
    let pm = find(&w, &sg, &m.hash(), m.clone(), 6_500);
    let f = vec![fund_at(xk(&w.w), 1_211, 6_900)];
    let (b, after, note, _) = eb::net_behind(&w.lib, &pm, &w.script("KpfBiNetBehind"), 0, 1, By::Nobody, w.payer(&w.w, &f)).expect("netted by a stranger");
    let sg = ok("netted by nobody's signature", &b, &w.keys);
    assert_eq!((note.asked, note.key, after.x.legs.len()), (30 * KAS, xk(&w.a), 1), "the net's note asks R the 30 KAS locked, to A");
    let nn = find(&w, &sg, &note.hash(), note, 7_000);
    let pieces = pm.s.net_pieces(0, 1).unwrap();
    assert_eq!(floors_out(&terms(), SIDE_B, &pieces, &[]), Some(1_150_000_000), "the pieces' floors: 5 and 6.5");
    let (sp, ap, rr) = apply_e(&w, &r2.r, &nn, &pieces, &[], 1_212);
    assert_eq!((ap.paid, paid_to(&sp, &xk(&w.a)), ap.claim.is_none(), rr.s.called), (30 * KAS, 30 * KAS, true, 0), "A paid 30 at once: the net is senior");
    assert_eq!(rr.s.floors(), 5 * KAS, "A's last leg keeps its floor");
}

// ---------------------------------------------------------------- 6. KpfResApplyLeftFeeBilateral

/// A fee leg's floor pays its gain with the fee at once (4.1): R (35 KAS) behind B's long of 10 at 10 with a fee at the
/// cap that the long pays (floor 20), and long 10 at 10 against C (floor 5). C's lie (a close at 1, asking 90) calls R.
/// A, short against the fee leg, closes a day after its clock at 8.1: its gain (19 KAS) and the day's fee it is paid
/// (0.5 KAS) are paid at once, whole, from the leg's floor, while R is called.
#[test]
fn d_fee_note_pays_its_floor_with_the_fee() {
    let w = world();
    let ft_k: i64 = 5_000;
    let r0 = open(&w, &w.b, 35 * KAS, 1_300);
    let ro = place(&w, &EitherOrder { fee: fee_k_of(true, ft_k), ..order(&w, &w.b, Some(&r0), 1, 10 * SC, P10, 0) }, 1_301);
    let fo = place(&w, &EitherOrder { fee: fee_k_of(false, ft_k), ..order(&w, &w.a, None, 2, 10 * SC, P10, 30 * KAS) }, 1_302);
    let (t1, _) = w.takes("KpfResTakeLeg");
    let ba = Behind { reserve: &r0.r, seed: r0.seed, row: 0, take: &t1 };
    let f = coin(&w.f, 1_303);
    let (b, mb) = eb::match_behind(&w.lib, &w.tpl(), &ro, &fo, Some(&ba), None, &w.script("KpfOrderMatchBehind"), 10 * SC, P10, w.payer(&w.f, &f)).expect("a fee match");
    let sg = ok("the fee leg", &b, &w.keys);
    w.stack_of("KpfResTakeLeg", &sg);
    let pf = find(&w, &sg, &mb.m.position.hash(), mb.m.position.clone(), 6_000);
    let ra = mb.a.expect("R took the fee leg");
    let r1 = Opened { r: find(&w, &sg, &ra.hash(), ra, 6_000), seed: r0.seed };
    assert_eq!(r1.r.s.floors(), 20 * KAS);
    let (pc, r2) = facing(&w, &r1, 1, &w.c, 10 * KAS, 10 * SC, P10, 1_305);
    assert_eq!(r2.r.s.floors(), 25 * KAS);
    let mut run = Run { w: &w, r: r2.r.clone(), claims: vec![], k: 1_310 };
    let lie = run.close(&pc, 100_000_000, T0);
    assert_eq!((lie.paid, run.r.s.called), (5 * KAS, CALLED), "C's lie: its floor, R called");
    let day = 6_000 + 864_000;
    let note = closed(&w, &pf, 810_000_000, day, 1_320);
    assert_eq!(note.s.asked, 1_950_000_000, "A's gain 19 KAS and a day's fee 0.5 KAS");
    let af = run.apply(&note, &pf);
    assert_eq!((af.paid, af.claim.is_none(), run.r.s.called), (1_950_000_000, true, CALLED), "paid whole at once from the fee leg's floor, R called");
}

// ---------------------------------------------------------------- 7. KpfResCallPayBilateral

/// The call shares by floor (4.4's table): ten sides at the gate; one lies (asks 900, the lie stands) beside k honest
/// claims owed 10 each; the rest close at no move. k = 1: the liar 84.3, the honest side 10; k = 5: 44.3 and 10 each; k =
/// 9: 9.43 each, as with no liar. A lie of any size takes no more than an honest claim of the same floor.
#[test]
fn d_call_shares_by_floor() {
    let w = world();
    for (j, (k, liar, honest)) in [(1usize, 8_430_000_000i64, 10 * KAS), (5, 4_430_000_000, 10 * KAS), (9, 943_000_000, 943_000_000)].into_iter().enumerate() {
        let base = 2_000 + 200 * j as u32;
        let (r, ps) = ten_sides(&w, base);
        let mut run = Run { w: &w, r: r.r, claims: vec![], k: base + 100 };
        let mut paid = vec![run.close(&ps[0], 100 * KAS, T0).paid];
        for (i, p) in ps[1..].iter().enumerate() {
            paid.push(run.close(p, if i < k { P11 } else { P10 }, T0).paid);
        }
        let got = run.finish();
        let all: Vec<i64> = w.cp.iter().zip(&paid).map(|(kk, p)| p + got.get(&xk(kk)).copied().unwrap_or(0)).collect();
        println!("{k} honest claims beside a liar asking 900: the liar {}, each honest {}", kas(all[0]), kas(all[1]));
        assert_eq!(all[0], liar, "{k}: the liar");
        assert!(all[1..=k].iter().all(|x| *x == honest), "{k}: each honest side, {all:?}");
    }
}

/// Idle floors do not pin the share (IR7-6): R (100 KAS) backs A and L at the market (floors 5 each) and a colluder pair
/// in a second market (9 units each at 100, floors 45 each). L's lie (900) stands and calls R; A closes at 13. While the
/// pair is open A is due 0.08 beyond its floor, a part below a note's least that waits while a row has a unit; once the
/// pair closes at no move, A has 30, L 73.2.
#[test]
fn d_idle_floors_do_not_pin_the_share() {
    let w = world();
    let tpl2 = w.tpl_of(&w.market2, terms());
    let r0 = open(&w, &w.b, 100 * KAS, 2_700);
    let (pa, r1) = facing(&w, &r0, 2, &w.a, 10 * KAS, 10 * SC, P10, 2_701);
    let (pl, r2) = facing(&w, &r1, 2, &w.c, 10 * KAS, 10 * SC, P10, 2_704);
    let (px, r3) = facing_in(&w, &tpl2, 1, &r2, 2, &w.w, 60 * KAS, 9 * SC, 100 * KAS, 2_707);
    let (py, r4) = facing_in(&w, &tpl2, 1, &r3, 1, &w.cp[0], 60 * KAS, 9 * SC, 100 * KAS, 2_710);
    assert_eq!(r4.r.s.floors(), 100 * KAS);
    let mut run = Run { w: &w, r: r4.r.clone(), claims: vec![], k: 2_720 };
    let l = run.close(&pl, 100 * KAS, T0);
    let a = run.close(&pa, P13, T1);
    let got = run.pay_all();
    let a_due = a.paid + got.get(&xk(&w.a)).copied().unwrap_or(0);
    let ac = run.claims.iter().find(|c| c.s.key == xk(&w.a)).unwrap().s;
    assert_eq!((a_due, run.r.s.level_of(claim_parts(&ac.root).0)), (5 * KAS, 8_000_000), "A: its floor, and 0.08 due while the pair is open, which waits (below a note's least)");
    run.close(&px, 100 * KAS, T0);
    run.close(&py, 100 * KAS, T0);
    let got2 = run.finish();
    let a_all = a_due + got2.get(&xk(&w.a)).copied().unwrap_or(0);
    let l_all = l.paid + got.get(&xk(&w.c)).copied().unwrap_or(0) + got2.get(&xk(&w.c)).copied().unwrap_or(0);
    println!("idle floors: A {} (0.08 due while the pair was open), L {}", kas(a_all), kas(l_all));
    assert_eq!((a_all, l_all), (30 * KAS, 7_320_000_000), "A 30, L 73.2");
}

/// `ir2_4` at 15 % is unchanged (7.2): ten sides at the gate, each owed 15; each is paid 9.43, its floor at once and 4.43
/// by the level.
#[test]
fn d_ir2_4_unchanged() {
    let w = world();
    let (r, ps) = ten_sides(&w, 3_000);
    let mut run = Run { w: &w, r: r.r, claims: vec![], k: 3_100 };
    let paid: Vec<i64> = ps.iter().map(|p| run.close(p, 1_150_000_000, T0).paid).collect();
    assert_eq!(paid, vec![5 * KAS; 10], "each its floor at once");
    let got = run.finish();
    let all: Vec<i64> = w.cp.iter().zip(&paid).map(|(k, p)| p + got.get(&xk(k)).copied().unwrap_or(0)).collect();
    assert_eq!(all, vec![943_000_000; 10], "9.43 each");
}

/// A part paid as due is never taken back (4.4): ten sides at the gate, a 10 % move; after each note the claims standing
/// are paid their parts in a shuffled order. No side is ever paid beyond its final 9.43, and each ends with it.
#[test]
fn d_part_paid_as_due_never_taken_back() {
    let w = world();
    let (r, ps) = ten_sides(&w, 3_400);
    let mut run = Run { w: &w, r: r.r, claims: vec![], k: 3_500 };
    let mut total: std::collections::HashMap<[u8; 32], i64> = std::collections::HashMap::new();
    let mut g: u64 = 0x1234_5678_9abc_def1;
    for p in &ps {
        let a = run.close(p, P11, T0);
        *total.entry(p.s.x.a_key).or_insert(0) += a.paid;
        g ^= g << 13;
        g ^= g >> 7;
        g ^= g << 17;
        let n = run.claims.len();
        if n > 1 {
            run.claims.rotate_left((g % n as u64) as usize);
        }
        for (k, v) in run.pay_all() {
            *total.entry(k).or_insert(0) += v;
        }
        assert!(total.values().all(|v| *v <= 943_000_000), "no side beyond its final part: {total:?}");
    }
    let got = run.finish();
    for (k, v) in got {
        *total.entry(k).or_insert(0) += v;
    }
    assert!(w.cp.iter().all(|k| total.get(&xk(k)) == Some(&943_000_000)), "each 9.43 at the end: {total:?}");
}

/// The level's one product split (4.4, IR7-10): a called reserve (written by hand) holding 10^6 KAS for two claims, one of
/// floor 10^17 sompi and one of floor 1 sompi. Each is paid its part at the engine as the model computes it, no product
/// past 64 bits; the part of the dust floor rounds to nothing and waits while the other is not counted whole.
#[test]
fn d_level_products_split() {
    let w = world();
    let o = open(&w, &w.b, 100 * KAS, 3_700);
    let held = 1_000_000 * KAS;
    let eu = 100_000_000_000_000_000i64 + 1;
    let r = Reserve { held, owed: 2 * held, basis: 2 * held, called: CALLED, ..o.r.s }.with_level(eu, 0, 0);
    let id = o.r.id;
    let big = claim_with(r.sid, 0, NONE, xk(&w.a), held, claim_root(eu - 1, false, 0));
    let rl = OLive { s: r, value: (held + KAS) as u64, id, op: op(3_710), daa: 6_000 };
    let cl = OLive { s: big, value: NOTE_MIN as u64, id, op: op(3_711), daa: 6_000 };
    let want = share_paid(&r, &big, NOTE_MIN).expect("the model's part").paid;
    let (_, sp, _) = share(&w, &rl, &cl, 3_712);
    let exact = held as i128 * (eu - 1) as i128 / eu as i128;
    println!("a claim of floor 10^17 sompi beside 10^17 + 1 of floors, 10^6 KAS held: paid {} sompi (the exact share {exact})", sp.paid);
    assert_eq!(sp.paid, want, "the engine pays the model's part");
    assert!(exact - sp.paid as i128 <= 2 * held as i128 * 1_000_000_000 / eu as i128 + 1, "less by no more than the split's units");
    let dust = claim_with(r.sid, 0, NONE, xk(&w.c), held, claim_root(1, false, 0));
    assert_eq!(level_share(held, 1, eu), 0, "the dust floor's part rounds to nothing");
    assert!(share_paid(&Reserve { rows: o.r.s.rows, ..r }, &dust, NOTE_MIN).is_err(), "and waits while the other claim is not counted whole (its key may end it)");
}

/// A claim ended by its key (4.4): its floor leaves `Eu`, what it was paid joins `Cr`, and the floors it held a part of
/// go to the others. R (100 KAS) backs A1 and A2 at the market (floors 5) and an idle leg in a second market (9 units
/// short at 100, floor 45). A1's lie (900) and A2's close at 20 (asking 100) are claims; both are paid as due; A1's key ends its claim. The
/// idle leg then closes at no move: A2 is paid more than it would have been with A1's claim standing (the model).
#[test]
fn d_write_off_raises_the_level() {
    let w = world();
    let r0 = open(&w, &w.b, 100 * KAS, 3_800);
    let (p1, r1) = facing(&w, &r0, 2, &w.a, 10 * KAS, 10 * SC, P10, 3_801);
    let (p2, r2) = facing(&w, &r1, 2, &w.c, 10 * KAS, 10 * SC, P10, 3_804);
    let tpl2 = w.tpl_of(&w.market2, terms());
    let (pi, r3) = facing_in(&w, &tpl2, 1, &r2, 2, &w.w, 60 * KAS, 9 * SC, 100 * KAS, 3_807);
    let mut run = Run { w: &w, r: r3.r.clone(), claims: vec![], k: 3_820 };
    run.close(&p1, 100 * KAS, T0);
    run.close(&p2, P20, T0);
    let got = run.pay_all();
    println!("as due while the idle leg is open: A1 {}, A2 {}", kas(*got.get(&xk(&w.a)).unwrap()), kas(*got.get(&xk(&w.c)).unwrap()));
    // The counterfactual: the idle leg closes with A1's claim standing.
    let idle = pi.s.x.legs[0];
    let nidle = EitherNote { sid: run.r.s.sid, root: root_of(&idle), side: SIDE_B, payee: NONE, key: xk(&w.w), asked: 0 };
    let cf = apply(&run.r.s, &nidle, &[idle], BEHIND_LEAST).unwrap().reserve;
    let a2 = run.claims.iter().find(|c| c.s.key == xk(&w.c)).unwrap().s;
    let cf_part = share_paid(&cf, &a2, NOTE_MIN).unwrap().paid;
    // A1's key ends its claim.
    let a1 = run.claims.iter().position(|c| c.s.key == xk(&w.a)).unwrap();
    let c1 = run.claims.remove(a1);
    let f = coin(&w.a, 3_850);
    let (b, sp) = eb::call_end_claim_behind(&w.lib, &run.r, &c1, &w.script("KpfResCallPayBilateral"), w.payer(&w.a, &f)).expect("ended by its key");
    let sg = ok("A1's claim ended by its key", &b, &w.keys);
    let before = run.r.s;
    assert_eq!((sp.reserve.eu(), sp.reserve.cr()), (before.eu() - 5 * KAS, before.cr() + c1.s.side + sp.paid), "its floor leaves Eu; what it was paid joins Cr");
    run.r = find(&w, &sg, &sp.reserve.hash(), sp.reserve, 7_000);
    run.close(&pi, 100 * KAS, T0);
    let got2 = run.pay_all();
    let a2_more = got2.get(&xk(&w.c)).copied().unwrap_or(0);
    println!("after A1's write-off A2 is paid {} more; with A1's claim standing it would have been {}", kas(a2_more), kas(cf_part));
    assert!(a2_more > cf_part, "the next part is larger");
}

// ---------------------------------------------------------------- 8. KpfResWithdrawBilateral

/// The withdrawal keeps the floors (4.1): R written by hand with floors of 60 KAS and no row (so its keep is nothing):
/// a withdrawal leaving 50 is refused by the model and at the script, one leaving 60 is taken.
#[test]
fn d_withdrawal_keeps_f() {
    let w = world();
    let o = open(&w, &w.b, 100 * KAS, 3_900);
    let r = o.r.s.with_floors(60 * KAS);
    let rl = OLive { s: r, ..o.r.clone() };
    assert!(withdrawn(&r, 50 * KAS).is_err(), "the model keeps the floors");
    let f = coin(&w.b, 3_901);
    let b = eb::withdraw_behind_as(&w.lib, &rl, &w.script("KpfResWithdrawBilateral"), 50 * KAS, &Reserve { held: 50 * KAS, ..r }, w.payer(&w.b, &f)).expect("built");
    refused("a withdrawal below the floors", &b, &w.keys, 1);
    let (b, next) = eb::withdraw_behind(&w.lib, &rl, &w.script("KpfResWithdrawBilateral"), 40 * KAS, w.payer(&w.b, &f)).expect("a withdrawal to the floors");
    let sg = ok("a withdrawal leaving the floors", &b, &w.keys);
    assert_eq!(next.held, 60 * KAS);
    println!("KpfResWithdrawBilateral: {} bytes, stack {}", eb_len("KpfResWithdrawBilateral"), w.stack_of("KpfResWithdrawBilateral", &sg));
}

/// `back` counts the floors (4.4): a called reserve (A1's lie of 60 called it; A2's floor 5 open) owing 55 is brought
/// back only holding 60: refused at 59.99999999 (R written by hand), taken at 60; after it `Cr` is what it owes, `Eu`
/// nothing and its call count one more.
#[test]
fn d_back_counts_f() {
    let w = world();
    let r0 = open(&w, &w.b, 100 * KAS, 4_000);
    let (p1, r1) = facing(&w, &r0, 2, &w.a, 10 * KAS, 10 * SC, P10, 4_001);
    let (_p2, r2) = facing(&w, &r1, 2, &w.c, 10 * KAS, 10 * SC, P10, 4_004);
    let mut run = Run { w: &w, r: r2.r.clone(), claims: vec![], k: 4_010 };
    run.close(&p1, 1_600_000_000, T0);
    let c = run.r.s;
    assert_eq!((c.called, c.owed, c.floors()), (CALLED, 55 * KAS, 5 * KAS));
    let short = Reserve { held: 60 * KAS - 1, ..c };
    let rl = OLive { s: short, ..run.r.clone() };
    assert!(brought_back(&Reserve { called: 5_000, ..short }).is_err());
    let f = coin(&w.f, 4_020);
    let b = eb::back_behind_as(&w.lib, &OLive { s: Reserve { called: 5_000, ..rl.s }, ..rl.clone() }, &w.script("KpfResWithdrawBilateral"), &Reserve { called: 0, ..short }.with_level(0, 55 * KAS, 1), w.payer(&w.f, &f)).expect("built");
    refused("back a sompi short of what it owes and its floors", &b, &w.keys, 1);
    let at = Reserve { held: 60 * KAS, ..c };
    let rl = OLive { s: at, ..run.r.clone() };
    let (b, back) = eb::back_behind(&w.lib, &OLive { s: Reserve { called: 5_000, ..rl.s }, ..rl.clone() }, &w.script("KpfResWithdrawBilateral"), w.payer(&w.f, &f)).expect("back at owed and floors");
    ok("back at what it owes and its floors", &b, &w.keys);
    assert_eq!((back.called, back.cr(), back.eu(), back.calls()), (0, 55 * KAS, 0, 1));
}

/// A claim of an earlier call counts whole under a later one (4.4): R backs A1, A2 and A3 (floors 15). A1's lie of 60
/// calls R; R is brought back (`Cr` 55, the call count 1). A2's lie of 100 calls it again before A1's claim is paid. A1's
/// claim, of call count 0, is paid whole (55); A2's and A3's (A3 closes at 13) share what is left by floor.
#[test]
fn d_old_claim_counts_whole_under_a_new_call() {
    let w = world();
    let r0 = open(&w, &w.b, 100 * KAS, 4_100);
    let (p1, r1) = facing(&w, &r0, 2, &w.a, 10 * KAS, 10 * SC, P10, 4_101);
    let (p2, r2) = facing(&w, &r1, 2, &w.c, 10 * KAS, 10 * SC, P10, 4_104);
    let (p3, r3) = facing(&w, &r2, 2, &w.w, 10 * KAS, 10 * SC, P10, 4_107);
    let mut run = Run { w: &w, r: r3.r.clone(), claims: vec![], k: 4_110 };
    run.close(&p1, 1_600_000_000, T0);
    let f = coin(&w.f, 4_120);
    let (b, back) = eb::back_behind(&w.lib, &OLive { s: Reserve { called: 5_000, ..run.r.s }, ..run.r.clone() }, &w.script("KpfResWithdrawBilateral"), w.payer(&w.f, &f)).expect("brought back");
    let sg = ok("R brought back", &b, &w.keys);
    run.r = find(&w, &sg, &back.hash(), back, 6_000);
    let a2 = run.close(&p2, 2 * P10, T0);
    assert_eq!((a2.paid, run.r.s.called, run.r.s.calls()), (5 * KAS, CALLED, 1), "A2's lie calls R again");
    let (_, _, n2) = claim_parts(&a2.claim.unwrap().0.root);
    assert_eq!(n2, 1, "A2's claim is of the call count 1");
    let a3 = run.close(&p3, P13, T1);
    let got = run.finish();
    let (a2_part, a3_all) = (got.get(&xk(&w.c)).copied().unwrap_or(0), a3.paid + got.get(&xk(&w.w)).copied().unwrap_or(0));
    println!("an old claim under a new call: A1 {} whole; A2 {} by floor, A3 {} in all", kas(got.get(&xk(&w.a)).copied().unwrap_or(0)), kas(a2_part), kas(a3_all));
    assert_eq!(got.get(&xk(&w.a)).copied(), Some(55 * KAS), "A1's old claim paid whole");
    assert_eq!((a2_part, a3_all - 5 * KAS), (1_620_000_000, 1_620_000_000), "A2 and A3 share what is left by floor: 16.2 each");
}

// ---------------------------------------------------------------- 9. KpfBiCloseBothBehind, KpfBiCloseBothLegsBehind

/// A close by both asks a reserve nothing (rebuild D as amended by docs/RESEARCH-RESERVE-EXPOSURE.md, F1; IR6-2): in
/// `ir2_3`'s book C enters at the market against R (R long 20 at 10, C's floor 10). B and C sign a close asking 10,000
/// KAS, then one asking the floor (10 KAS, the rounds of the research's section 4), then one asking a sompi: each
/// refused by the model and at the script. At no move, asking nothing, it is taken: C's margin goes back as the two
/// agree and R pays nothing. A, closing at 13 by its statement, is paid 30.
#[test]
fn d_close_by_both_asks_no_reserve() {
    let w = world();
    let r0 = open(&w, &w.b, 100 * KAS, 4_200);
    let (pa, r1) = facing(&w, &r0, 2, &w.a, 10 * KAS, 10 * SC, P10, 4_201);
    let (pc, r2) = facing(&w, &r1, 1, &w.c, 20 * KAS, 20 * SC, P10, 4_204);
    assert_eq!(r2.r.s.floors(), 15 * KAS);
    let value = pc.value as i64;
    let to_c = pc.s.x.b_margin;
    let f = coin(&w.f, 4_210);
    for asked in [10_000 * KAS, 10 * KAS, 1] {
        assert!(pc.s.closed_both(SIDE_A, asked).is_err(), "the model refuses a close by both asking {asked}");
        let b = eb::close_both_behind_as(&w.lib, &pc, &w.script("KpfBiCloseBothBehind"), SIDE_A, asked, NOTE_MIN, value - NOTE_MIN - to_c, to_c, w.payer(&w.f, &f)).expect("built");
        refused("a close by both asking a reserve", &b, &w.keys, 1);
    }
    let (b, note) = eb::close_both_behind(&w.lib, &pc, &w.script("KpfBiCloseBothBehind"), SIDE_A, 0, NOTE_MIN, value - NOTE_MIN - to_c, to_c, w.payer(&w.f, &f)).expect("a close by both asking nothing");
    let sg = ok("a close by both asking nothing", &b, &w.keys);
    assert_eq!(paid_to(&sg, &xk(&w.c)), to_c, "C's margin back, as the two agreed");
    println!("KpfBiCloseBothBehind: {} bytes, stack {}", eb_len("KpfBiCloseBothBehind"), w.stack_of("KpfBiCloseBothBehind", &sg));
    let nl = find(&w, &sg, &note.hash(), note, 6_100);
    let mut run = Run { w: &w, r: r2.r.clone(), claims: vec![], k: 4_220 };
    let ac = run.apply(&nl, &pc);
    assert_eq!((ac.paid, run.r.s.floors()), (0, 5 * KAS), "R pays nothing; C's floor leaves");
    let aa = run.close(&pa, P13, T1);
    assert_eq!(aa.paid, 30 * KAS, "A paid 30 by its statement");
}

/// A close by both of six legs asks the reserve nothing too: A behind its reserve long six legs against B behind its own,
/// made one position as a merge by both wrote it before build STEP-LEGS (`Either::merged_any`: `KpfBiMergeBehind` now
/// refuses two legs of one market and one direction behind a reserve, docs/DESIGN-LAYOUT-W3.md "STEP-LEGS", SL.4, but
/// testnet may hold such a position, and its close by both is what this test holds); A and B sign a close asking a sompi
/// of A's reserve: refused at `KpfBiCloseBothLegsBehind`; asking nothing: taken, and each reserve lets its legs and their
/// floors go.
#[test]
fn d_close_by_both_of_six_legs_asks_no_reserve() {
    let w = world();
    let mut ra = open(&w, &w.a, 300 * KAS, 4_300);
    let mut rb = open(&w, &w.b, 300 * KAS, 4_301);
    let mut ps = vec![];
    for i in 0..6u32 {
        let n = (i as i64 + 1) * SC;
        let lo = place(&w, &order(&w, &w.a, Some(&ra), 1, n, P10, 0), 4_310 + 3 * i);
        let so = place(&w, &order(&w, &w.b, Some(&rb), 2, n, P10, 0), 4_311 + 3 * i);
        let e = enter(&w, &lo, &so, Some(&ra), Some(&rb), n, P10, 4_312 + 3 * i);
        ra = Opened { r: e.ra.unwrap(), seed: ra.seed };
        rb = Opened { r: e.rb.unwrap(), seed: rb.seed };
        ps.push(e.pos);
    }
    let mut m = ps[0].clone();
    for (i, p) in ps[1..].iter().enumerate() {
        let landed = 6_400 + 400 * i as i64;
        let (one, back) = Either::merged_any(&m.s, m.value as i64, m.daa as i64, &p.s, p.value as i64, p.daa as i64, landed, By::Both).expect("the merge's arithmetic");
        let paid: i64 = back.iter().map(|(_, v)| *v).sum();
        m = OLive { value: m.value + p.value - paid as u64, op: op(4_340 + i as u32), daa: landed as u64 + 100, s: one, ..m.clone() };
    }
    assert_eq!(m.s.x.legs.len(), 6);
    assert_eq!((ra.r.s.floors(), rb.r.s.floors()), (1_050_000_000, 1_050_000_000), "21 units at 10: 10.5 KAS of floors in each");
    let value = m.value as i64;
    let least = m.s.both_least(SIDE_A);
    let f = coin(&w.f, 4_360);
    let b = eb::close_both_behind_as(&w.lib, &m, &w.script("KpfBiCloseBothLegsBehind"), SIDE_A, 1, least, value - least, 0, w.payer(&w.f, &f)).expect("built");
    refused("six legs closed by both asking a sompi of a reserve", &b, &w.keys, 1);
    let (b, note) = eb::close_both_behind(&w.lib, &m, &w.script("KpfBiCloseBothLegsBehind"), SIDE_A, 0, least, value - least, 0, w.payer(&w.f, &f)).expect("asking nothing");
    let sg = ok("six legs closed by both asking nothing", &b, &w.keys);
    println!("six legs closed by both: KpfBiCloseBothLegsBehind {} bytes, stack {}, {} bytes", eb_len("KpfBiCloseBothLegsBehind"), w.stack_of("KpfBiCloseBothLegsBehind", &sg), sg.mass.size);
    let nl = find(&w, &sg, &note.hash(), note, 7_000);
    let (sa, aa, _) = apply_e(&w, &ra.r, &nl, &m.s.x.legs, &[], 4_362);
    assert_eq!((aa.paid, aa.reserve.floors(), aa.reserve.gross_sum()), (0, 0, 0), "A's reserve pays nothing and lets its legs go");
    let (pn, _) = aa.payee_note.expect("the note into B's reserve");
    let pn = find(&w, &sa, &pn.hash(), pn, 7_000);
    let (_, ab, _) = apply_e(&w, &rb.r, &pn, &m.s.x.legs, &[], 4_364);
    assert_eq!((ab.reserve.floors(), ab.reserve.gross_sum()), (0, 0), "and B's");
}

// ---------------------------------------------------------------- 10. KpfBiHandOverBehind, KpfOfferTakeBehind

/// A newcomer behind a reserve takes no side by hand-over or offer (4.6, IR6-3): refused by the model, and at each
/// script a transaction that writes its reserve at the side. The plain form serves: the leaver closes, and the newcomer
/// enters by a match.
#[test]
fn d_ir6_3_newcomer_behind_refused() {
    let w = world();
    let ra = open(&w, &w.a, 300 * KAS, 4_400);
    let rc = open(&w, &w.c, 300 * KAS, 4_401);
    let lo = place(&w, &order(&w, &w.a, Some(&ra), 1, 10 * SC, P10, 0), 4_402);
    let so = place(&w, &order(&w, &w.b, None, 2, 10 * SC, P10, 60 * KAS), 4_403);
    let e = enter(&w, &lo, &so, Some(&ra), None, 10 * SC, P10, 4_404);
    let p = e.pos.clone();
    assert!(p.s.handed(SIDE_B, xk(&w.c), rc.r.s.sid, 0, 0, 6_000, 6_200, p.value as i64).is_err(), "the model refuses the hand-over");
    let note = {
        let o = p.s.offered(SIDE_B, 59 * KAS, 0, NONE, 0).unwrap();
        let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(4_405), daa: 6_000 };
        let f = coin(&w.b, 4_405);
        let sg = ok("B's side offered", &tb::bilateral_offer_place(&w.lib, &anchor, &w.script("KpfOfferPlaceBilateral"), &o, o.least() as u64, w.payer(&w.b, &f)).unwrap(), &w.keys);
        find(&w, &sg, &o.hash(), o, 6_000)
    };
    assert!(p.s.offer_taken(&note.s, xk(&w.c), rc.r.s.sid, 0, 6_000, 6_200, p.value as i64, note.value as i64).is_err(), "the model refuses the taking");
    // At the scripts: each run for C in the position, its output written with C's reserve at B's side.
    let f = late_coin(&w.c, 4_406);
    let (b, h) = eb::hand_over_behind(&w.lib, &p, &w.script("KpfBiHandOverBehind"), SIDE_B, xk(&w.c), None, 0, 0, 0, w.payer(&w.c, &f)).expect("a hand-over in the position");
    let behind = Either { sid_b: rc.r.s.sid, x: Bilateral { b_margin: 0, ..h.position.x.clone() }, ..h.position.clone() };
    refused("a hand-over that writes the newcomer's reserve", &rewritten(&w, &b, &h.position.hash(), &behind.hash()), &w.keys, 1);
    let (b, t) = eb::offer_take_behind(&w.lib, &p, &note, &w.script("KpfOfferTakeBehind"), xk(&w.c), None, 0, w.payer(&w.c, &f)).expect("a taking in the position");
    let behind = Either { sid_b: rc.r.s.sid, x: Bilateral { b_margin: 0, ..t.position.x.clone() }, ..t.position.clone() };
    refused("a taking that writes the newcomer's reserve", &rewritten(&w, &b, &t.position.hash(), &behind.hash()), &w.keys, 1);
    // The plain form: B closes at 10, its note applied; C enters by a match behind its reserve against A's new order.
    let note_b = closed(&w, &p, P10, T0, 4_410);
    let (_, ap, ra2) = apply_e(&w, e.ra.as_ref().unwrap(), &note_b, &p.s.x.legs, &[], 4_412);
    assert!(ap.claim.is_none());
    let ra2 = Opened { r: ra2, seed: ra.seed };
    let lo = place(&w, &order(&w, &w.a, Some(&ra2), 1, 10 * SC, P10, 0), 4_414);
    let so = place(&w, &order(&w, &w.c, Some(&rc), 2, 10 * SC, P10, 0), 4_415);
    let e2 = enter(&w, &lo, &so, Some(&ra2), Some(&rc), 10 * SC, P10, 4_416);
    assert_eq!((e2.pos.s.sid_b, e2.rb.unwrap().s.floors()), (rc.r.s.sid, 5 * KAS), "C entered behind its reserve, its floor kept");
}

// ---------------------------------------------------------------- the ten sides' worst case

/// The worst case of an honest side in the book of ten (7.2), at the engine: R at its gate (86.3 KAS) backs ten sides,
/// each long 10 at 10. Its owner first gives its free coins (36.3 KAS) through an off-market leg whose floor takes them:
/// B behind R long 1 unit at 726, C short in the position, closed at 10. Its floor (36.3) is paid at once and its rest
/// is a claim beside the honest ones. The market goes to 11: each honest side is owed 10 and is paid 5.50984936, its
/// floor and a share by floor (the level 8.8 over 86.3 of floors); C 40.0015.
#[test]
fn d_ten_sides_worst_case() {
    let w = world();
    let (r, ps) = ten_sides(&w, 5_000);
    let (pc, r2) = facing(&w, &r, 1, &w.c, 40 * KAS, SC, 726 * KAS, 5_100);
    assert_eq!((r2.r.s.floors(), r2.r.s.held), (8_630_000_000, 8_630_000_000), "the gift's floor takes the free coins");
    let mut run = Run { w: &w, r: r2.r.clone(), claims: vec![], k: 5_200 };
    let gift = run.close(&pc, P10, T0);
    let mut paid = vec![];
    for p in &ps {
        paid.push(run.close(p, P11, T0).paid);
    }
    let got = run.finish();
    let all: Vec<i64> = w.cp.iter().zip(&paid).map(|(k, p)| p + got.get(&xk(k)).copied().unwrap_or(0)).collect();
    let c = gift.paid + got.get(&xk(&w.c)).copied().unwrap_or(0);
    println!("ten sides after a gift by a floor: each honest side {}, the gift {}", kas(all[0]), kas(c));
    assert!(all.iter().all(|x| (550_984_936..=550_984_937).contains(x)), "5.51 each (a sompi of rounding by the order of the parts): {all:?}");
}

// ---------------------------------------------------------------- 11. all of them

/// The sizes and the deepest stacks of rebuild D's scripts (11.2, 11): the heaviest paths run here; every stack below
/// 230 of 244; the match of two sides behind below 100,000 of transient mass; the library's genesis below 500,000 of
/// storage mass.
#[test]
fn d_sizes_and_stacks() {
    let w = world();
    // A match of two sides behind, both orders resting.
    let ra = open(&w, &w.a, 300 * KAS, 4_500);
    let rb = open(&w, &w.b, 300 * KAS, 4_501);
    let lo = place(&w, &EitherOrder { left: 20 * SC, margin: 3 * BEHIND_LEAST, ..order(&w, &w.a, Some(&ra), 1, 10 * SC, P10, 0) }, 4_502);
    let so = place(&w, &EitherOrder { left: 20 * SC, margin: 3 * BEHIND_LEAST, ..order(&w, &w.b, Some(&rb), 2, 10 * SC, P10, 0) }, 4_503);
    let e = enter(&w, &lo, &so, Some(&ra), Some(&rb), 10 * SC, P10, 4_504);
    let m = &e.sg.mass;
    println!("a match of two sides behind, both orders resting: {} bytes, transient mass {}, storage mass {}", m.size, m.transient, m.storage);
    assert!(m.transient < 100_000, "the match's transient mass: {}", m.transient);
    stack::deepest("a match of two sides behind, its two takes", &e.sg);
    // The payer of one leg calling, its claim written; then the claims paid while a row is open.
    let (r, ps) = ten_sides(&w, 4_600);
    let mut run = Run { w: &w, r: r.r, claims: vec![], k: 4_700 };
    let a = run.close(&ps[0], P11, T0);
    println!("a note of one leg that calls its reserve and writes a claim: paid {}", kas(a.paid));
    run.close(&ps[1], P11, T0);
    run.pay_all();
    println!("the library's genesis: storage mass {} of a block's 500,000", w.genesis_storage);
    assert!(w.genesis_storage < 500_000);
    for name in ["KpfResOpenBilateral", "KpfResTakeLeg", "KpfResApplyLeftBilateral", "KpfResApplyLeftManyBilateral", "KpfResApplyLeftFeeBilateral", "KpfResCallPayBilateral", "KpfResWithdrawBilateral", "KpfBiCloseBothBehind", "KpfBiCloseBothLegsBehind", "KpfBiHandOverBehind", "KpfOfferTakeBehind", "KpfOrderMatchBehind"] {
        println!("{name}: {} bytes", eb_len(name));
    }
    for (name, d) in w.most.borrow().iter() {
        assert!(*d < 230, "{name}'s stack {d} is at or above 230");
    }
}
