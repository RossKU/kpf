//! Review IR25 (docs/audit/REVIEW-IR25-scale-fixes.md): a dead end named at a row the stater made, a spent statement's
//! position after computed past 64 bits, and the 249 whole refusal reading units no row holds. The world and the steps
//! are `auditIR24_scale.rs`'s, copied; IR25's own helpers and tests follow them.
//!
//! - `ir25_1_a_trace_not_the_positions_183`: the review's liquidation of A by B whose last row is made of a leg of B's own
//!   (price 2^62): taken by `KpfBiState`; the model calls its end WRONG at point 0 and names no row; point 0 answered
//!   WRONG at the engine, RIGHT refused, and the made-up row not opened by the position's chain. The same of a close
//!   whose last row's gain is 2^63 - 2 (on the position's own chain: named and answered at that row; on a made-up one:
//!   point 0) and of a withdrawal whose made-up last row keeps 2^63 - 1 whole.
//! - `ir25_1_a_trace_not_the_positions_249`: the same behind a reserve, one leg (`KpfBiAnswerCloseBehind`), two legs
//!   (`KpfBiAnswerCloseLegsBehind`), and a step whose amount stands beside a made-up row's gain
//!   (`KpfBiAnswerWithdrawBehind`).
//! - `ir25_3_the_whole_refusal_reads_no_unit_of_a_trace_found_wrong`: the review's liquidation of one leg behind a
//!   reserve naming leg 2, its units 10^18 at a scale of 1: taken; its end WRONG at point 0 in the model and at the
//!   engine (answered by neither verdict before).
//! - `ir25_2_the_position_after_of_any_number`: the review's two statements (a close whose last row's gain is
//!   2^63 - 2; a leg out of one unit at a scale of 10^9 and a price of 2^62), taken by `KpfBiState`; their position after
//!   computed without a panic (none: past 64 bits, as no script computes it); and every statement of review IR24's
//!   sweep, judged at its own prices as the loop judges it and its position after computed, on both forms, no panic.
//! - `ir25_4_the_scale_check_alone_refuses`: a step of each state script whose scale said is `SCALE_MAX` or
//!   `SCALE_MAX` + 1, all else alike (its piece nothing at both, its outputs the same): the first taken, the second
//!   refused by the scale check alone.

#![allow(dead_code)]

use std::cell::RefCell;
use std::collections::BTreeMap;

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_build::{self as tb};
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::blake2b;
use kpf_protocol::cross::{XLeg, XTerms, SIDE_A, SIDE_B};
use kpf_protocol::either::*;
use kpf_protocol::either_build::{self as eb, Behind};
use kpf_protocol::oracle_build::{OBuilt, OLive, OSigned};
use kpf_protocol::reserve::{Head, Reserve};
use kpf_protocol::state::{LONG, SCALE_MAX, SHORT};
use kpf_protocol::thin_build::{hash_spk, Anchor, LibScript, Payer};
use kpf_protocol::tx::{KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

mod stack;


const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
/// 10 KAS a unit.
const P10: i64 = 1_000_000_000;
const T0: i64 = 6_500;
const LANDED: u64 = 6_510;
const DISPUTED: u64 = 6_520;
/// The project's budget of the engine's 244 stack items.
const BUDGET: usize = 230;
/// The review's scale and cut.
const E18: i64 = 1_000_000_000_000_000_000;

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x25;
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
fn p33(h: &[u8; 32]) -> Vec<u8> {
    [&[0x20u8][..], &h[..]].concat()
}

struct W {
    a: Keypair,
    b: Keypair,
    c: Keypair,
    d: Keypair,
    f: Keypair,
    keys: KeySet,
    lib: [u8; 32],
    scripts: Vec<LibScript>,
    oid: Hash,
    markets: Vec<CMarket>,
    most: RefCell<BTreeMap<String, usize>>,
    n: RefCell<u32>,
}

impl W {
    fn script(&self, name: &str) -> LibScript {
        kpf_protocol::split::any(&self.scripts, name).unwrap_or_else(|| panic!("{name}"))
    }
    fn take(&self) -> LibScript {
        self.script("KpfResTakeLeg")
    }
    fn payer<'a>(&self, who: &Keypair, funds: &'a [KeyUtxo]) -> Payer<'a> {
        Payer { funds, change_to: xk(who), rate: MIN_FEE_RATE }
    }
    /// The terms of market `i`'s one book.
    fn tpl(&self, i: usize) -> BilateralTerms {
        let m = &self.markets[i];
        BilateralTerms { t: terms(), market: m.id(), committee: m.committee_id, scale: SC, price_max: m.p.price_max, dispute_period: 600, bond_bps: 1_000 }
    }
    fn who_of(&self, key: &[u8; 32]) -> &Keypair {
        [&self.a, &self.b, &self.c, &self.d, &self.f].into_iter().find(|k| xk(k) == *key).expect("a key of the world")
    }
    fn k(&self) -> u32 {
        let mut n = self.n.borrow_mut();
        *n += 7;
        *n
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
    let cid = Hash::from_bytes([0x53; 32]);
    let markets: Vec<CMarket> = (0..4u8).map(|i| CMarket::testnet(cid.as_bytes(), [0xc0 + i; 32])).collect();
    let funds = vec![KeyUtxo { amount: 2_000 * KAS as u64, ..fund_at(xk(&f), 1, 6_000) }];
    let (g, lib) = eb::either_lib_genesis(1, 13 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = eb::either_lib_scripts(&gs.tx, 6_000);
    W { a, b, c, d, f, keys, lib, scripts, oid: Hash::from_bytes([0x25; 32]), markets, most: RefCell::new(BTreeMap::new()), n: RefCell::new(100) }
}

fn nth<T>(sg: &OSigned, i: usize, s: T, daa: u64) -> OLive<T> {
    let o = &sg.tx.outputs[i];
    OLive { s, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: i as u32 }, daa }
}
fn find<T>(w: &W, sg: &OSigned, h: &[u8; 32], s: T, daa: u64) -> OLive<T> {
    let spk = hash_spk(&w.lib, h);
    let i = sg.tx.outputs.iter().position(|o| o.script_public_key == spk).expect("the object is written");
    nth(sg, i, s, daa)
}

/// Built, signed and run: taken by every input, or the test fails. The deepest stack of each script input is kept, and
/// held to the project's budget.
fn ok(w: &W, what: &str, b: &OBuilt) -> OSigned {
    let sg = b.sign(&w.keys).unwrap_or_else(|e| panic!("{what}: the builder: {e}"));
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    assert!(v.is_ok(), "{what}: refused at {:?}: {:?}", (0..sg.tx.inputs.len()).filter(|i| !v.input_ok(*i)).collect::<Vec<_>>(), v.errors());
    for (i, l) in b.input_labels.iter().enumerate() {
        if l.starts_with("Kpf") && l != "KpfObject" {
            let (_, d) = stack::deepest_at(&sg, i);
            assert!(d <= BUDGET, "{what}: {l} held {d} stack items, beyond the project's budget of {BUDGET}");
            let mut m = w.most.borrow_mut();
            let e = m.entry(kpf_protocol::split::whole_label(l)).or_insert(0);
            *e = (*e).max(d);
        }
    }
    sg
}

/// The inputs that refuse `b`, signed.
fn refused(w: &W, b: &OBuilt) -> Vec<usize> {
    let sg = b.sign(&w.keys).unwrap_or_else(|e| panic!("the builder: {e}"));
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    (0..sg.tx.inputs.len()).filter(|i| !v.input_ok(*i)).collect()
}

// ================================================================================================================ 183

/// A position of 183 bytes from the model's match (A long at 10, its orders landed at 6,000), its legs replaced by `legs`
/// (units, direction, entry, market index), the margins `am` and `bm`, the count marked where the markets differ.
fn pos_legs(w: &W, legs: &[(i64, i64, i64, usize)], am: i64, bm: i64) -> OLive<Bilateral> {
    let t = w.tpl(0);
    let long = BilateralOrder { tpl: t.hash(), owner: xk(&w.a), direction: 1, left: 10 * SC, price: P10, margin: am, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
    let short = BilateralOrder { owner: xk(&w.b), direction: 2, margin: bm, ..long };
    let m = bilateral_match(&t, &long, long.value(), &short, short.value(), 10 * SC, P10).expect("the model's match");
    let mut x = m.position.stamped(match_stamp(6_000, 6_000));
    let l0 = x.legs[0];
    x.legs = legs.iter().map(|&(u, d, e, mk)| XLeg { size: u, dir: d, entry: e, market: w.markets[mk].id(), ..l0 }).collect();
    x.count = legs.len() as i64 + if legs.len() > 1 { MARK } else { 0 };
    (x.a_margin, x.b_margin) = (am, bm);
    x.check().expect("a position of these legs");
    OLive { s: x.clone(), value: x.pot() as u64, id: Some(w.oid), op: op(w.k()), daa: 6_000 }
}

/// The statement `st` held as a library written before review IR24 took it (no state script asked here: the object is
/// written as its statement), disputed at `point` by C: the point.
fn disputed(w: &W, st: &Statement, value: u64, point: i64) -> OLive<Pointed> {
    let live = OLive { s: *st, value, id: Some(w.oid), op: op(w.k()), daa: LANDED };
    let fd = coin(&w.c, w.k());
    let (bp, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.c), point, w.payer(&w.c, &fd)).expect("a dispute");
    nth(&ok(w, "a point disputed", &bp), 0, q, DISPUTED)
}

/// The outputs `KpfBiState` holds a withdrawal (kind 2: a part, or a leg out where 16..24 names a leg) or a step (kind 3
/// that names no leg and cuts) to, computed apart from the model with the state script's own arithmetic on what is
/// said, whatever its scale and cut: the position bound with the stater's time (of a step its time t0, the max delay, a
/// dispute period and one, made odd), every leg at its row's price (the last row's second chain), A's gain moved, the
/// amount out of the side's margin; the asks and the other side's margin scaled by the piece `w` (u at row k's price by
/// the scale said) of the notional N; the rest `f` paid to the other side's key with a step's fee.
fn outs_183(x: &Bilateral, tk: &PosWithdraw, kind: i64, t0: i64, stater: [u8; 32], held: i64) -> Outs {
    let step = kind == KIND_POSITION_LIQUIDATE;
    let side = tk.side;
    let last = *tk.rows.last().expect("rows");
    let (mut am, mut bm) = (x.a_margin + last.gain, x.b_margin - last.gain);
    if side == SIDE_A {
        am -= tk.amount;
    } else {
        bm -= tk.amount;
    }
    assert!(am >= 0 && bm >= 0, "no margin below nothing");
    let (head, units) = tk.leave.expect("a piece");
    let lo = if kind == KIND_POSITION_WITHDRAW { tk.skip } else { 0 };
    let u = if lo > 0 { units.abs() } else { units };
    let kc = if lo > 0 { lo } else { head.price_max };
    let w = worth_checked(u, tk.rows[kc as usize - 1].a, head.scale).expect("the piece within 64 bits");
    let n = last.wa;
    let mo = if side == SIDE_A { bm } else { am };
    let mut f = mo - cut_scaled(mo, n, w);
    if f > am + bm - NOTE_MIN {
        f = am + bm - NOTE_MIN;
    }
    let sa = if step { tk.amount } else { 0 };
    if f + sa < PAY_MIN {
        f = -sa;
    }
    let mut b = x.bound_by(kind, side, t0, &stater);
    b.a_margin = am - if side == SIDE_B { f } else { 0 };
    b.b_margin = bm - if side == SIDE_A { f } else { 0 };
    (b.a_counter_margin, b.b_counter_margin) = (cut_scaled(x.a_counter_margin, n, w), cut_scaled(x.b_counter_margin, n, w));
    if lo > 0 {
        b.count -= 1;
    }
    if step {
        let t = step_time(t0, x.t.late_daa, x.dispute_period);
        if side == SIDE_A {
            b.b_cooldown = t;
        } else {
            b.a_cooldown = t;
        }
    }
    let to = blake2b(&[p33(&blake2b(&[x.terms(), p33(&last.h)].concat())), b.moving()].concat());
    let fp = f + sa;
    let mut list = vec![Out { key: false, to, value: held - tk.amount - f }];
    if tk.amount != 0 && !step {
        list.push(Out { key: true, to: stater, value: tk.amount });
    }
    if fp > 0 {
        list.push(Out { key: true, to: x.key_of(3 - side).expect("a key"), value: fp });
    }
    Outs::of(&list).expect("entries")
}

/// The statement of `kind` saying `tk` on `x` by `stater` at `T0`, its outputs `outs`.
fn statement(x: &Bilateral, kind: i64, tk: &PosWithdraw, stater: [u8; 32], outs: Outs, held: i64) -> Statement {
    let b = x.bound_by(kind, tk.side, T0, &stater);
    Statement { position: b.hash(), dispute_period: x.dispute_period, max_delay: x.t.late_daa, kind, t0: T0, arg: tk.arg(), outs, bond: x.bond_of(stater_of(kind, tk.side)), stater_key: stater, held }
}

/// `tk` with its piece's scale said `sc` and its cut (or a leg out's units) `u`.
fn said_as(tk: &PosWithdraw, sc: i64, u: i64) -> PosWithdraw {
    let (head, _) = tk.leave.expect("a piece");
    PosWithdraw { leave: Some((Head { scale: sc, ..head }, u)), ..tk.clone() }
}


/// Point 0 of the statement `st` landed in `sg` (output 0), disputed by C.
fn disputed_landed(w: &W, sg: &OSigned, st: &Statement) -> OLive<Pointed> {
    let live = nth(sg, 0, *st, LANDED);
    let fd = coin(&w.c, w.k());
    let (bp, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.c), 0, w.payer(&w.c, &fd)).expect("a dispute");
    nth(&ok(w, "point 0 disputed", &bp), 0, q, DISPUTED)
}

// ================================================================================================================ 249

thread_local! {
    static TERMS: RefCell<std::collections::HashMap<[u8; 32], Vec<u8>>> = RefCell::new(Default::default());
}
fn known(b: Vec<u8>) -> [u8; 32] {
    let h = blake2b(&b);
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

fn open(w: &W, owner: &Keypair, held: i64) -> Opened {
    let n = w.k();
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let f = coin(owner, n);
    let (b, r) = eb::reserve_open_bilateral(&w.lib, &anchor, &w.script("KpfResOpenBilateral"), terms(), w.tpl(0).committee, xk(owner), held, 1_000, w.payer(owner, &f)).expect("an opening");
    let sg = ok(w, "a reserve opened", &b);
    Opened { r: find(w, &sg, &r.hash(), r, 6_000), seed: kpf_protocol::thin_build::reserve_seed(&anchor) }
}

#[allow(clippy::too_many_arguments)]
fn order(tpl: [u8; 32], owner: &Keypair, r: Option<&Opened>, way: i64, units: i64, limit: i64, margin: i64) -> EitherOrder {
    EitherOrder { tpl, owner: xk(owner), sid: r.map(|o| o.r.s.sid).unwrap_or(NONE), direction: way + TAKES_BEHIND + 10, left: units, price: limit, margin: if r.is_some() { margin.max(BEHIND_LEAST) } else { margin }, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] }
}

fn place(w: &W, o: &EitherOrder) -> OLive<EitherOrder> {
    let n = w.k();
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let who = w.who_of(&o.owner);
    let f = coin(who, n);
    let b = eb::place_behind(&w.lib, &anchor, &w.script("KpfOrderPlace"), o, &shown(&o.tpl), w.payer(who, &f)).expect("a placement");
    let sg = ok(w, "an order placed", &b);
    find(w, &sg, &o.hash(), *o, 6_000)
}

/// A leg: its market, the direction of the side in the position (1 long), its units in base units and its price.
#[derive(Clone, Copy)]
struct Spec {
    market: usize,
    way: i64,
    n: i64,
    x: i64,
}

/// `who` in the position on side `way` of market `s.market` with `margin`, against `owner` behind R (its market's row):
/// the position and R after its take.
fn facing(w: &W, r: &Opened, owner: &Keypair, who: &Keypair, margin: i64, s: Spec) -> (OLive<Either>, Opened) {
    let tpl = known(w.tpl(s.market).bytes());
    let mine = place(w, &order(tpl, who, None, s.way, s.n, s.x, margin));
    let theirs = place(w, &order(tpl, owner, Some(r), 3 - s.way, s.n, s.x, 0));
    let (long, short) = if s.way == 1 { (&mine, &theirs) } else { (&theirs, &mine) };
    let t1 = w.take();
    let behind = Behind { reserve: &r.r, seed: r.seed, row: s.market, take: &t1 };
    let (ba, bb) = if s.way == 1 { (None, Some(&behind)) } else { (Some(&behind), None) };
    let f = coin(&w.f, w.k());
    let (bt, mb) = eb::match_behind(&w.lib, &w.tpl(s.market), long, short, ba, bb, &w.script("KpfOrderMatchBehind"), s.n, s.x, w.payer(&w.f, &f)).expect("a match");
    let sg = ok(w, "a match", &bt);
    let pos = find(w, &sg, &mb.m.position.hash(), mb.m.position.clone(), 6_000);
    let (ra, rb) = (mb.a.map(|x| find(w, &sg, &x.hash(), x, 6_000)), mb.b.map(|x| find(w, &sg, &x.hash(), x, 6_000)));
    let theirs_r = if s.way == 1 { rb } else { ra };
    (pos, Opened { r: theirs_r.expect("R took the leg"), seed: r.seed })
}

/// A long in the position a leg against B behind R, the legs `specs` merged by nobody: the position, its asks set to
/// nothing (so that a piece moves no output of a mark or a step: the asks scaled stay nothing, and the margin scaled is
/// of no side behind), held as a position (its object written as its state).
fn behind_pos(w: &W, specs: &[Spec]) -> OLive<Either> {
    let mut r = open(w, &w.b, 900 * KAS);
    let mut pos: Option<OLive<Either>> = None;
    for (i, s) in specs.iter().enumerate() {
        let (p, r2) = facing(w, &r, &w.b, &w.a, 10 * KAS, *s);
        r = r2;
        let landed = 6_000 + 300 * i as u64;
        pos = Some(match pos {
            None => p,
            Some(q) => {
                let f = vec![fund_at(xk(&w.f), w.k(), landed)];
                let (b, m) = eb::merge_behind(&w.lib, &q, &p, &w.script("KpfBiMergeBehind"), By::Nobody, w.payer(&w.f, &f)).expect("a merge across markets");
                let sg = ok(w, "legs merged", &b);
                find(w, &sg, &m.hash(), m, landed)
            }
        });
    }
    let pos = pos.expect("a leg");
    let mut e = pos.s.clone();
    (e.x.a_counter_margin, e.x.b_counter_margin) = (0, 0);
    OLive { s: e, op: op(w.k()), ..pos }
}

/// The statement `st` saying `tk` on `pos` through `script`, the side behind `ns` asked `asked`: built.
fn state_249(w: &W, pos: &OLive<Either>, script: &str, st: &Statement, tk: &PosWithdraw, ns: i64, asked: i64) -> OBuilt {
    let who = w.who_of(&st.stater_key);
    let f = coin(who, w.k());
    eb::state_behind(&w.lib, pos, &w.script(script), st, &tk.said(), ns, asked, w.payer(who, &f)).expect("built")
}

// ================================================================================================================ the model

/// The numbers a stater may write at the edges of 64 bits.
const EDGES: [i64; 8] = [0, 1, -1, 1_000_000_000, i64::MAX / 2, i64::MAX, -i64::MAX, i64::MAX / 10_000 + 1];

/// A trace `rows` and a piece (scale `SC`, cut `3 SC` of leg 1) with the number `v` written at `place`: the last row's
/// gain (0), A's and B's notionals (1, 2), what A and B keep whole (3, 4), row 1's price (5), the scale said (6), the
/// cut (7), a leg out of the last leg of `v` units (8), the amount (9), the scale and the cut both (10), the last row's
/// notionals and row 1's price all (11).
fn written(rows: &[Row], l0: &XLeg, kind: i64, amount: i64, v: i64, place: usize) -> PosWithdraw {
    let mut r = rows.to_vec();
    let n = r.len();
    let (mut sc, mut u, mut skip, mut amount) = (SC, 3 * SC, 0, amount);
    match place {
        0 => r[n - 1].gain = v,
        1 => r[n - 1].wa = v,
        2 => r[n - 1].wb = v,
        3 => r[n - 1].ea = v,
        4 => r[n - 1].eb = v,
        5 => r[0].a = v,
        6 => sc = v,
        7 => u = v,
        8 => (skip, u) = (n as i64, v),
        9 => amount = v,
        10 => (sc, u) = (v, v),
        _ => {
            (r[n - 1].wa, r[n - 1].wb, r[0].a) = (v, v, v);
        }
    }
    let skip = if kind == KIND_POSITION_WITHDRAW || place == 8 { skip } else { 0 };
    PosWithdraw { side: SIDE_A, amount, rows: r, skip, leave: Some((Head { scale: sc, price_max: 1, ..Head::of(l0) }, u)) }
}

// ================================================================================================================ IR25

/// A leg of B's own making (review IR25-1): its own market and committee, a scale of 10^9, a limit of 2^63 - 1, one unit,
/// its entry and price 2^62.
fn made_up(w: &W) -> XLeg {
    XLeg { market: w.markets[3].id(), committee: [0x7b; 32], scale: 1_000_000_000, price_max: i64::MAX, size: 1_000_000_000, dir: SHORT, entry: 1 << 62 }
}

/// The row after `before` made of `made_up`'s leg at its price: its chain `before`'s with a leg no position here has, which
/// its stater alone opens (`KpfStmtAnswerRow` holds only that the chain shown is the row before's).
fn row_made_up(w: &W, before: &Row) -> Row {
    let l = made_up(w);
    kpf_protocol::thin::row_after(before, &l, l.entry, false)
}

/// Point 0 of `st` (on `on`, saying `tk`), held as a library written before would hold it, disputed and answered at the
/// engine by the end `script`: WRONG taken, RIGHT refused.
fn point_0_wrong_183(w: &W, on: &Bilateral, st: &Statement, tk: &PosWithdraw, script: &str, what: &str) -> OLive<Pointed> {
    let q = disputed(w, st, (st.held + st.bond) as u64, 0);
    let fa = coin(&w.d, w.k());
    let (b, _) = tb::bilateral_answer_withdraw(&w.lib, &q, on, tk, &w.script(script), xk(&w.d), w.payer(&w.d, &fa), Some(true)).expect("an answer built");
    assert!(!refused(w, &b).is_empty(), "{what}: point 0 is not RIGHT");
    let fa = coin(&w.d, w.k());
    let (b, right) = tb::bilateral_answer_withdraw(&w.lib, &q, on, tk, &w.script(script), xk(&w.d), w.payer(&w.d, &fa), None).expect("an answer built");
    assert!(!right, "{what}: the model answers it WRONG");
    ok(w, &format!("{what}: point 0 answered WRONG"), &b);
    q
}

/// IR25-1 (high) on the 183 form. P: A long 10 of M0 at 10 and short 5 of M1 at 20, A 30 KAS and B 30 KAS. B's
/// liquidation of A (kind 3, no leg named, no cut), row 1 the trace's at M0's entry and row 2 made of a leg of B's own
/// (price 2^62), its one entry the pot to B: taken by `KpfBiState`, which reads no row of a liquidation that is no step.
/// Before, the end failed on the deepest step of leg 2 at row 2's price (4 x 2^62), the model named row 2, and only B
/// could open it (the loop lost its bond). Now the end reads no number of a trace whose last row does not carry the
/// root: WRONG at point 0, at the engine and in the model, which names no row of it; row 2 is not opened by the
/// position's chain. The same of B's close of B whose last row's gain is 2^63 - 2: on the position's own chain the end
/// fails and row 2 is named and answered WRONG on the dispute of point 0; on a made-up chain point 0 is WRONG. And of A's
/// withdrawal whose last row's chain is made up and keeps 2^63 - 1 whole for A (the floor's sum past 64 bits before):
/// taken, its end WRONG at point 0.
#[test]
fn ir25_1_a_trace_not_the_positions_183() {
    let w = world();
    let pos = pos_legs(&w, &[(10 * SC, LONG, P10, 0), (5 * SC, SHORT, 2 * P10, 1)], 30 * KAS, 30 * KAS);
    let (x, held) = (pos.s.clone(), pos.value as i64);
    let a = [P10, 2 * P10];
    let honest = x.trace_at(&a, T0);
    let state = |st: &Statement, tk: &PosWithdraw, who: &Keypair| {
        let f = coin(who, w.k());
        tb::bilateral_state(&w.lib, &pos, &w.script("KpfBiState"), st, &tk.said(), w.payer(who, &f)).expect("built")
    };

    // The review's liquidation.
    let tk = PosWithdraw { side: SIDE_A, amount: 0, rows: vec![honest[0], row_made_up(&w, &honest[0])], skip: 0, leave: None };
    let outs = Outs::of(&[Out { key: true, to: xk(&w.b), value: x.pot() }]).expect("the pot to B");
    let st = statement(&x, KIND_POSITION_LIQUIDATE, &tk, xk(&w.b), outs, held);
    ok(&w, "B's liquidation with a made-up row 2: taken", &state(&st, &tk, &w.b));
    let on = x.bound_by(KIND_POSITION_LIQUIDATE, SIDE_A, T0, &xk(&w.b));
    assert!(worth_checked(5 * SC - 1, 1 << 62, SC).is_none(), "leg 2's deepest step at row 2's price passes 64 bits");
    assert!(!on.close_end_fails(KIND_POSITION_LIQUIDATE, &tk, &st.outs, held), "the end reads no number of the trace");
    // (The same numbers in a last row that carries the root fail the end, as they did whatever its chain before.)
    let mut rooted = tk.clone();
    rooted.rows[1].g = x.legs_root();
    assert!(on.close_end_fails(KIND_POSITION_LIQUIDATE, &rooted, &st.outs, held), "row 2's price read in the deepest step of leg 2");
    assert_eq!(on.end_judged(KIND_POSITION_LIQUIDATE, &tk, &xk(&w.b), &st.outs, held), Some(false), "its end is WRONG");
    assert_eq!(on.wrong_row(KIND_POSITION_LIQUIDATE, &tk, &xk(&w.b), T0), None, "no row the position's chains open");
    let own: Vec<i64> = tk.rows.iter().map(|r| r.a).collect();
    assert_eq!(on.wrong_point_at(KIND_POSITION_LIQUIDATE, &tk, &xk(&w.b), &st.outs, held, &own, T0), Some(0), "judged at point 0, at its own prices as the loop judges it");
    let q = point_0_wrong_183(&w, &on, &st, &tk, "KpfBiAnswerClose", "the liquidation");
    let fa = coin(&w.d, w.k());
    let (b, _) = tb::bilateral_answer_row(&w.lib, &q, &tk, 3, &x.chain_before(1), &x.legs[1], &w.script("KpfStmtAnswerRow"), xk(&w.d), w.payer(&w.d, &fa), Some(false)).expect("built");
    assert!(!refused(&w, &b).is_empty(), "row 2 is not opened by the position's leg 2");

    // B's close of B, its last row's gain 2^63 - 2.
    let (cl, ctk, _) = x.leave(SIDE_B, &a, T0, held).expect("B's close");
    let mut rows = ctk.rows.clone();
    rows[1].gain = i64::MAX - 1;
    let tk = PosWithdraw { rows, ..ctk.clone() };
    let st = Statement { arg: tk.arg(), outs: Outs::of(&[Out { key: true, to: xk(&w.b), value: x.pot() }]).expect("the pot to B"), ..cl };
    ok(&w, "B's close with a gain of 2^63 - 2: taken", &state(&st, &tk, &w.b));
    let on = x.bound_by(KIND_POSITION_CLOSE, SIDE_B, T0, &xk(&w.b));
    assert_eq!(on.end_judged(KIND_POSITION_CLOSE, &tk, &xk(&w.b), &st.outs, held), None, "on the position's own chain its end fails");
    assert_eq!(on.wrong_point_at(KIND_POSITION_CLOSE, &tk, &xk(&w.b), &st.outs, held, &a, T0), Some(3), "named at row 2, which the position's chain opens");
    let q = disputed(&w, &st, (held + st.bond) as u64, 0);
    for v in [false, true] {
        let fa = coin(&w.d, w.k());
        let (b, _) = tb::bilateral_answer_withdraw(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerClose"), xk(&w.d), w.payer(&w.d, &fa), Some(v)).expect("built");
        assert!(!refused(&w, &b).is_empty(), "point 0 answered by neither verdict (asked {v})");
    }
    let fa = coin(&w.d, w.k());
    let (b, right) = tb::bilateral_answer_row(&w.lib, &q, &tk, 3, &x.chain_before(1), &x.legs[1], &w.script("KpfStmtAnswerRow"), xk(&w.d), w.payer(&w.d, &fa), None).expect("built");
    assert!(!right);
    ok(&w, "row 2 answered WRONG on the dispute of point 0", &b);
    // The same on a made-up chain.
    let mut rows = ctk.rows.clone();
    rows[1] = Row { gain: i64::MAX - 1, ..row_made_up(&w, &rows[0]) };
    let tk = PosWithdraw { rows, ..ctk.clone() };
    let st = Statement { arg: tk.arg(), ..st };
    ok(&w, "B's close with a made-up row 2 and a gain of 2^63 - 2: taken", &state(&st, &tk, &w.b));
    assert_eq!(on.end_judged(KIND_POSITION_CLOSE, &tk, &xk(&w.b), &st.outs, held), Some(false));
    assert_eq!(on.wrong_point_at(KIND_POSITION_CLOSE, &tk, &xk(&w.b), &st.outs, held, &a, T0), Some(0));
    point_0_wrong_183(&w, &on, &st, &tk, "KpfBiAnswerClose", "the close of a made-up chain");

    // A's withdrawal whose last row's chain is made up and keeps 2^63 - 1 whole for A.
    let (ws, wtk) = x.take(SIDE_A, KAS, &a, T0, held).expect("A's withdrawal");
    let mut rows = wtk.rows.clone();
    (rows[1].g, rows[1].ea) = (row_made_up(&w, &rows[0]).g, i64::MAX);
    let tk = PosWithdraw { rows, ..wtk };
    let st = Statement { arg: tk.arg(), ..ws };
    ok(&w, "A's withdrawal with a made-up last row: taken", &state(&st, &tk, &w.a));
    let on = x.bound_by(KIND_POSITION_WITHDRAW, SIDE_A, T0, &xk(&w.a));
    assert!(!on.withdraw_end_fails(KIND_POSITION_WITHDRAW, &tk, held), "the end reads no number of the trace");
    let mut rooted = tk.clone();
    rooted.rows[1].g = x.legs_root();
    assert!(on.withdraw_end_fails(KIND_POSITION_WITHDRAW, &rooted, held), "what A keeps whole read in its floor's sum");
    assert_eq!(on.end_judged(KIND_POSITION_WITHDRAW, &tk, &xk(&w.a), &st.outs, held), Some(false));
    assert_eq!(on.wrong_row(KIND_POSITION_WITHDRAW, &tk, &xk(&w.a), T0), None);
    point_0_wrong_183(&w, &on, &st, &tk, "KpfBiAnswerWithdraw", "the withdrawal");
}

/// Point 0 of `st` (on `on` behind a reserve, saying `tk`), held as a library written before would hold it, disputed and
/// answered at the engine by the end `script` (`KpfBiAnswerWithdrawBehind` of a mark or a step, else the close of one leg
/// or of several): WRONG taken, RIGHT refused.
fn point_0_wrong_249(w: &W, on: &Either, st: &Statement, tk: &PosWithdraw, what: &str) {
    let q = disputed(w, st, (st.held + st.bond) as u64, 0);
    let mark = st.kind == KIND_POSITION_WITHDRAW || is_step(st.kind, tk);
    let script = if mark { "KpfBiAnswerWithdrawBehind" } else { on.named("KpfBiAnswerCloseBehind") };
    let answer = |v: Option<bool>| {
        let fa = coin(&w.d, w.k());
        let built = if mark { eb::answer_withdraw_behind(&w.lib, &q, on, tk, &w.script(script), xk(&w.d), w.payer(&w.d, &fa), v) } else { eb::answer_close_behind(&w.lib, &q, on, tk, &w.script(script), xk(&w.d), w.payer(&w.d, &fa), v) };
        built.expect("an answer built")
    };
    let (b, _) = answer(Some(true));
    assert!(!refused(w, &b).is_empty(), "{what}: point 0 is not RIGHT");
    let (b, right) = answer(None);
    assert!(!right, "{what}: the model answers it WRONG");
    ok(w, &format!("{what}: point 0 answered WRONG by {script}"), &b);
}

/// IR25-1 behind a reserve: B behind R, A long in the position, the asks nothing. B's whole liquidation of A of one leg
/// (10 of M0 at 10, at 9.00) and of two (with 5 of M1 at 20, at 9.00 and 18), each with its last row made of a leg of B's
/// own, once at its own price and once with a gain of 2^63 - 2: taken by `KpfBiStateBehind` and
/// `KpfBiStateLegsBehind` (a liquidation's note reads no row); WRONG at point 0 in the model, which names no row, and at
/// the engine. And B's step of A's one leg whose made-up row says a gain of -(2^63 - 2) and the amount the same: taken,
/// the position after A's margin as it was; the end reads the amount only of a trace found right so far, or the margin
/// less the amount passes 64 bits: WRONG at point 0.
#[test]
fn ir25_1_a_trace_not_the_positions_249() {
    let w = world();
    for specs in [vec![Spec { market: 0, way: 1, n: 10 * SC, x: P10 }], vec![Spec { market: 0, way: 1, n: 10 * SC, x: P10 }, Spec { market: 1, way: 1, n: 5 * SC, x: 2 * P10 }]] {
        let pos = behind_pos(&w, &specs);
        let n = specs.len();
        let (script, what) = if n == 1 { ("KpfBiStateBehind", "one leg") } else { ("KpfBiStateLegsBehind", "two legs") };
        let a: Vec<i64> = specs.iter().map(|s| s.x * 9 / 10).collect();
        let f = coin(&w.b, w.k());
        let (b, st, tk, e) = eb::end_behind_at(&w.lib, &pos, &w.script(script), KIND_POSITION_LIQUIDATE, SIDE_A, &a, T0, w.payer(&w.b, &f)).expect("B's liquidation of A");
        ok(&w, &format!("{what}: B's liquidation"), &b);
        let on = pos.s.bound_by(KIND_POSITION_LIQUIDATE, SIDE_A, T0, &st.stater_key);
        for gain in [None, Some(i64::MAX - 1)] {
            let mut rows = tk.rows.clone();
            let before = if n == 1 { Row::ZERO } else { rows[n - 2] };
            rows[n - 1] = row_made_up(&w, &before);
            if let Some(g) = gain {
                rows[n - 1].gain = g;
            }
            let t2 = PosWithdraw { rows, ..tk.clone() };
            let s2 = Statement { arg: t2.arg(), ..st };
            let label = format!("{what}: a made-up last row, its gain {:?}", gain);
            ok(&w, &format!("{label}: taken"), &state_249(&w, &pos, script, &s2, &t2, e.note.side, e.note.asked));
            assert!(!on.close_end_fails(KIND_POSITION_LIQUIDATE, &t2, &st.stater_key, &s2.outs, s2.held), "{label}: the end reads no number of it");
            if gain.is_some() {
                let mut rooted = t2.clone();
                rooted.rows[n - 1].g = pos.s.x.legs_root();
                assert!(on.close_end_fails(KIND_POSITION_LIQUIDATE, &rooted, &st.stater_key, &s2.outs, s2.held), "{label}: the gain read in the side's measure where the row carries the root");
            }
            assert_eq!(on.end_judged(KIND_POSITION_LIQUIDATE, &t2, &st.stater_key, &s2.outs, s2.held), Some(false), "{label}");
            assert_eq!(on.wrong_row(KIND_POSITION_LIQUIDATE, &t2, &st.stater_key, T0), None, "{label}");
            let own: Vec<i64> = t2.rows.iter().map(|r| r.a).collect();
            assert_eq!(on.wrong_point_at(KIND_POSITION_LIQUIDATE, &t2, &st.stater_key, &s2.outs, s2.held, &own, T0), Some(0), "{label}");
            point_0_wrong_249(&w, &on, &s2, &t2, &label);
        }
    }

    // A step whose amount stands beside a made-up row's gain.
    let pos = behind_pos(&w, &[Spec { market: 0, way: 1, n: 10 * SC, x: P10 }]);
    let held = pos.value as i64;
    let (st, tk, m) = pos.s.stepped_by(SIDE_A, 940_000_000, T0, held, None).expect("B's step of A at 9.40");
    let big = -(i64::MAX - 1);
    let rows = vec![Row { g: row_made_up(&w, &Row::ZERO).g, gain: big, ..tk.rows[0] }];
    let m2 = pos.s.step_next_at(SIDE_A, big, tk.cut(), &rows, held, T0).expect("the position after, A's margin as it was");
    assert_eq!(m2.next.x.a_margin, pos.s.x.a_margin, "the gain and the amount cancel");
    let t2 = PosWithdraw { amount: big, rows, ..tk.clone() };
    let s2 = Statement { arg: t2.arg(), outs: pos.s.mark_outs(&m2, &t2.rows[0].h), ..st };
    ok(&w, "a step whose amount stands beside a made-up row's gain: taken", &state_249(&w, &pos, "KpfBiStateBehind", &s2, &t2, m.behind, 0));
    let on = pos.s.bound_by(KIND_POSITION_LIQUIDATE, SIDE_A, T0, &st.stater_key);
    assert!(!on.mark_end_fails(KIND_POSITION_LIQUIDATE, &t2, &st.stater_key, held), "the end reads neither the row nor the amount");
    assert!(engine::sub(pos.s.x.a_margin, big).is_none(), "A's margin less the amount passes 64 bits: the row read as zeros asks the amount so too");
    assert_eq!(on.end_judged(KIND_POSITION_LIQUIDATE, &t2, &st.stater_key, &s2.outs, held), Some(false));
    point_0_wrong_249(&w, &on, &s2, &t2, "the step of a made-up row");
}

/// IR25-3 (medium): B behind R, A long 10 of M0 at 10 with 10 KAS. B's whole liquidation of A at 9.00 is taken as it is;
/// the same statement naming leg 2 (of one), its units said 10^18 at a scale of 1, its row written with the leg staying,
/// is taken by `KpfBiStateBehind` (which holds the units and the scale only in a mark or a step). Before, the whole
/// refusal multiplied them by the row's price whatever the trace was, so that its end was answered by neither verdict
/// and no row held them (its dispute lapsed, the position held). Now it reads them only of a trace found right so far:
/// WRONG at point 0 in the model and at the engine.
#[test]
fn ir25_3_the_whole_refusal_reads_no_unit_of_a_trace_found_wrong() {
    let w = world();
    let pos = behind_pos(&w, &[Spec { market: 0, way: 1, n: 10 * SC, x: P10 }]);
    let f = coin(&w.b, w.k());
    let (b, st, tk, e) = eb::end_behind(&w.lib, &pos, &w.script("KpfBiStateBehind"), KIND_POSITION_LIQUIDATE, SIDE_A, 900_000_000, T0, w.payer(&w.b, &f)).expect("B's liquidation of A at 9.00");
    ok(&w, "B's whole liquidation", &b);
    let (head, _) = tk.leave.expect("the leg said");
    let t2 = PosWithdraw { skip: 2, leave: Some((Head { scale: 1, ..head }, E18)), rows: vec![kpf_protocol::thin::row_after(&Row::ZERO, &pos.s.x.legs[0], 900_000_000, false)], ..tk.clone() };
    let s2 = Statement { arg: t2.arg(), ..st };
    ok(&w, "naming leg 2, 10^18 units at a scale of 1: taken", &state_249(&w, &pos, "KpfBiStateBehind", &s2, &t2, e.note.side, e.note.asked));
    let on = pos.s.bound_by(KIND_POSITION_LIQUIDATE, SIDE_A, T0, &st.stater_key);
    assert!(worth_checked(E18 - 1, 900_000_000, 1).is_none(), "the units said at the row's price pass 64 bits");
    assert!(!on.close_end_fails(KIND_POSITION_LIQUIDATE, &t2, &st.stater_key, &s2.outs, s2.held), "the whole refusal reads them not");
    assert_eq!(on.end_judged(KIND_POSITION_LIQUIDATE, &t2, &st.stater_key, &s2.outs, s2.held), Some(false));
    assert_eq!(on.wrong_point_at(KIND_POSITION_LIQUIDATE, &t2, &st.stater_key, &s2.outs, s2.held, &[900_000_000], T0), Some(0));
    point_0_wrong_249(&w, &on, &s2, &t2, "the liquidation naming leg 2");
}

/// IR25-2 (high): the review's two statements on the 183 form, each taken by `KpfBiState`. B's close of B whose last
/// row's gain is 2^63 - 2, one entry the pot to B; A's leg out of leg 2 of three (the third 3 of M0 at 10), row 2's price
/// 2^62, its units said one at a scale of 10^9, the amount nothing, the outputs as the state script computes them (a piece
/// of about 46 KAS). Before, the position after each (`after_of_kind`, what the loop's walk, the Indexer and `statement
/// apply` read of a spent statement) panicked. Now none is computed (past 64 bits; no script computes it: a close has
/// none, and `KpfBiState` computed the leg out's of the units and the scale said), without a panic. Then every statement
/// of review IR24's sweep on both forms, judged at its own prices as the loop judges it (review IR25-4), its position
/// after computed as the walk computes it: no panic.
#[test]
fn ir25_2_the_position_after_of_any_number() {
    let w = world();
    let state = |pos: &OLive<Bilateral>, st: &Statement, tk: &PosWithdraw, who: &Keypair| {
        let f = coin(who, w.k());
        tb::bilateral_state(&w.lib, pos, &w.script("KpfBiState"), st, &tk.said(), w.payer(who, &f)).expect("built")
    };
    // The close.
    let pos = pos_legs(&w, &[(10 * SC, LONG, P10, 0), (5 * SC, SHORT, 2 * P10, 1)], 30 * KAS, 30 * KAS);
    let (x, held) = (pos.s.clone(), pos.value as i64);
    let a = [P10, 2 * P10];
    let (cl, ctk, _) = x.leave(SIDE_B, &a, T0, held).expect("B's close");
    let mut rows = ctk.rows.clone();
    rows[1].gain = i64::MAX - 1;
    let tk = PosWithdraw { rows, ..ctk };
    let st = Statement { arg: tk.arg(), outs: Outs::of(&[Out { key: true, to: xk(&w.b), value: x.pot() }]).expect("the pot to B"), ..cl };
    ok(&w, "B's close with a gain of 2^63 - 2: taken", &state(&pos, &st, &tk, &w.b));
    let on = x.bound_by(KIND_POSITION_CLOSE, SIDE_B, T0, &xk(&w.b));
    assert!(on.after_of_kind(KIND_POSITION_CLOSE, &tk, T0).is_none(), "A's margin and the gain pass 64 bits: no position after, no panic");
    let _ = on.voided(&st, LANDED);
    // The leg out.
    let pos = pos_legs(&w, &[(10 * SC, LONG, P10, 0), (5 * SC, SHORT, 2 * P10, 1), (3 * SC, LONG, P10, 0)], 30 * KAS, 30 * KAS);
    let (x, held) = (pos.s.clone(), pos.value as i64);
    let mut rows = x.trace_at(&[P10, 2 * P10, P10], T0);
    rows[1].a = 1 << 62;
    let tk = PosWithdraw { side: SIDE_A, amount: 0, rows, skip: 2, leave: Some((Head { scale: 1_000_000_000, ..Head::of(&x.legs[1]) }, 1)) };
    assert_eq!(tk.piece_worth_checked(), Some(4_611_686_018), "the piece said, about 46 KAS");
    let st = statement(&x, KIND_POSITION_WITHDRAW, &tk, xk(&w.a), outs_183(&x, &tk, KIND_POSITION_WITHDRAW, T0, xk(&w.a), held), held);
    ok(&w, "A's leg out of one unit at a scale of 10^9 and a price of 2^62: taken", &state(&pos, &st, &tk, &w.a));
    let on = x.bound_by(KIND_POSITION_WITHDRAW, SIDE_A, T0, &xk(&w.a));
    assert!(on.after_of_kind(KIND_POSITION_WITHDRAW, &tk, T0).is_none(), "leg 2 whole at 2^62 passes 64 bits: no position after, no panic");
    assert_eq!(on.out_pays(SIDE_A, 0, 2, &tk.rows), 0, "nothing said paid, no panic");

    // The sweep: review IR24's statements, judged at their own prices, their position after computed.
    let p = pos_legs(&w, &[(10 * SC, LONG, P10, 0), (5 * SC, SHORT, 2 * P10, 1)], 6 * KAS, 30 * KAS).s;
    let one = pos_legs(&w, &[(10 * SC, LONG, P10, 0)], 10 * KAS, 10 * KAS).s;
    let outs = Outs::of(&[Out { key: false, to: [7; 32], value: NOTE_MIN }]).expect("an entry");
    let mut n = 0;
    for x in [&p, &one] {
        let a: Vec<i64> = x.legs.iter().map(|l| l.entry * 95 / 100).collect();
        let rows = x.trace_at(&a, T0);
        let held = x.pot();
        for kind in [KIND_POSITION_WITHDRAW, KIND_POSITION_LIQUIDATE, KIND_POSITION_CLOSE] {
            for v in EDGES {
                for place in 0..12 {
                    let tk = written(&rows, &x.legs[0], kind, if kind == KIND_POSITION_WITHDRAW { KAS } else { STEP_FEE_MIN }, v, place);
                    let stater = x.key_of(stater_of(kind, SIDE_A)).expect("a key");
                    let on = x.bound_by(kind, SIDE_A, T0, &stater);
                    let own: Vec<i64> = (0..on.legs.len()).map(|i| tk.rows.get(i).map(|r| r.a).unwrap_or(0)).collect();
                    let pt = on.wrong_point_at(kind, &tk, &stater, &outs, held, &own, T0);
                    assert!(pt.is_none_or(|p| p == 0 || p % 2 == 1 || p % 2 == 0), "a point");
                    if let Some(r) = on.wrong_row(kind, &tk, &stater, T0) {
                        let g = tk.rows[(r as usize + 1) / 2 - 1].g;
                        assert!(g == [0; 32] || (0..=on.legs.len()).any(|k| on.chain_before(k) == g), "kind {kind}, {v} at {place}: row {r} named, opened by the position's chain or the seed");
                    }
                    let _ = on.after_of_kind(kind, &tk, T0);
                    let st = Statement { position: on.hash(), dispute_period: x.dispute_period, max_delay: x.t.late_daa, kind, t0: T0, arg: tk.arg(), outs, bond: x.bond_of(2), stater_key: stater, held };
                    let _ = on.voided(&st, LANDED);
                    n += 1;
                }
            }
        }
    }
    let sid = [0x5b; 32];
    for x in [&one, &p] {
        let e = Either { x: Bilateral { b_margin: 0, ..(*x).clone() }, sid_a: NONE, sid_b: sid };
        let a: Vec<i64> = x.legs.iter().map(|l| l.entry * 95 / 100).collect();
        let rows = x.trace_at(&a, T0);
        let held = e.pot();
        for kind in [KIND_POSITION_WITHDRAW, KIND_POSITION_LIQUIDATE, KIND_POSITION_CLOSE] {
            for v in EDGES {
                for place in 0..12 {
                    let tk = written(&rows, &x.legs[0], kind, if kind == KIND_POSITION_WITHDRAW { 0 } else { STEP_FEE_MIN_BEHIND }, v, place);
                    let stater = e.x.key_of(stater_of(kind, SIDE_A)).expect("a key");
                    let on = e.bound_by(kind, SIDE_A, T0, &stater);
                    let own: Vec<i64> = tk.rows.iter().map(|r| r.a).collect();
                    let _ = on.wrong_point_at(kind, &tk, &stater, &outs, held, &own, T0);
                    if let Some(r) = on.wrong_row(kind, &tk, &stater, T0) {
                        let g = tk.rows[(r as usize + 1) / 2 - 1].g;
                        assert!(g == [0; 32] || (0..=on.x.legs.len()).any(|k| on.x.chain_before(k) == g), "behind, kind {kind}, {v} at {place}: row {r} named, opened by the position's chain or the seed");
                    }
                    if on.x.legs.len() >= 2 {
                        let _ = (on.legs_step_next(&tk, held, T0), on.legs_mark_next_tk(&tk, held, T0));
                    } else {
                        let _ = (on.step_next_at(tk.side, tk.amount, tk.cut(), &tk.rows, held, T0), on.mark_next_cut(tk.side, tk.amount, tk.cut(), &tk.rows, held));
                    }
                    let _ = mark_given_back_by(&on, &stater, T0);
                    n += 1;
                }
            }
        }
    }
    println!("{n} statements judged at their own prices and their position after computed, without a panic");
}

/// IR25-4: the scale check of review IR24 pinned by a case it alone refuses. A step of each state script whose cut is one
/// unit (its piece nothing at a scale of 10^9 and of 10^9 + 1 at the row's price, so that the outputs are the same), its
/// scale said `SCALE_MAX`, then `SCALE_MAX` + 1, all else alike: the first taken, the second refused (input 1), and the
/// model's refusal names the scale. (A scale of nothing, which review IR24's test refuses, failed before too.)
#[test]
fn ir25_4_the_scale_check_alone_refuses() {
    let w = world();
    // 183.
    let pos = pos_legs(&w, &[(10 * SC, LONG, P10, 0)], 10 * KAS, 10 * KAS);
    let (x, held) = (pos.s.clone(), pos.value as i64);
    let (_, tk) = x.step(SIDE_A, 1, &[942_000_000], T0, held).expect("B's step at 9.42");
    let (ta, tb2) = (said_as(&tk, SCALE_MAX, 1), said_as(&tk, SCALE_MAX + 1, 1));
    assert_eq!((ta.piece_worth_checked(), tb2.piece_worth_checked()), (Some(0), Some(0)), "the piece nothing at both");
    let (oa, ob) = (outs_183(&x, &ta, KIND_POSITION_LIQUIDATE, T0, xk(&w.b), held), outs_183(&x, &tb2, KIND_POSITION_LIQUIDATE, T0, xk(&w.b), held));
    assert_eq!(oa, ob, "the outputs alike");
    for (t, taken) in [(&ta, true), (&tb2, false)] {
        let st = statement(&x, KIND_POSITION_LIQUIDATE, t, xk(&w.b), oa, held);
        let f = coin(&w.b, w.k());
        let b = tb::bilateral_state(&w.lib, &pos, &w.script("KpfBiState"), &st, &t.said(), w.payer(&w.b, &f)).expect("built");
        let why = change_refusal(&x, KIND_POSITION_LIQUIDATE, T0, &t.said(), &st.outs.bytes(), &xk(&w.b), held);
        if taken {
            ok(&w, "183: the scale said SCALE_MAX, taken", &b);
            assert_eq!(why, None);
        } else {
            assert_eq!(refused(&w, &b), vec![1], "183: the scale said SCALE_MAX + 1, refused");
            assert!(why.is_some_and(|y| y.contains("1 to 1,000,000,000")), "183: the model names the scale: {why:?}");
        }
    }
    // 249, one leg and two.
    for specs in [vec![Spec { market: 0, way: 1, n: 10 * SC, x: P10 }], vec![Spec { market: 0, way: 1, n: 10 * SC, x: P10 }, Spec { market: 1, way: 1, n: 5 * SC, x: 2 * P10 }]] {
        let pos = behind_pos(&w, &specs);
        let held = pos.value as i64;
        let (script, (st, tk, m)) = if specs.len() == 1 {
            ("KpfBiStateBehind", pos.s.stepped_by(SIDE_A, 940_000_000, T0, held, None).expect("B's step at 9.40"))
        } else {
            ("KpfBiStateLegsBehind", pos.s.legs_stepped_by(SIDE_A, 1, &[880_000_000, 2 * P10], T0, held, None).expect("B's step of leg 1 at 8.80 and 20"))
        };
        for (sc, taken) in [(SCALE_MAX, true), (SCALE_MAX + 1, false)] {
            let t2 = said_as(&tk, sc, 1);
            assert_eq!(t2.piece_worth_checked(), Some(0), "the piece nothing");
            let s2 = Statement { arg: t2.arg(), ..st };
            let why = pos.s.state_refusal(st.kind, st.t0, &t2, &s2.outs, m.behind, m.gain.max(0), &st.stater_key, st.held, None);
            let b = state_249(&w, &pos, script, &s2, &t2, m.behind, m.gain.max(0));
            if taken {
                ok(&w, &format!("{script}: the scale said SCALE_MAX, taken"), &b);
                assert_eq!(why, None, "{script}: the model takes it");
            } else {
                assert_eq!(refused(&w, &b), vec![1], "{script}: the scale said SCALE_MAX + 1, refused");
                assert!(why.is_some_and(|y| y.contains("1 to 1,000,000,000")), "{script}: the model names the scale: {why:?}");
            }
        }
    }
}
