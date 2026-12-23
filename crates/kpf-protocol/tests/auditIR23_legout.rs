//! Review IR23 (docs/audit/REVIEW-IR23-leg-out.md): the leg out, its findings fixed, at the engine and in the model. The
//! world and the steps are `legout_w3.rs`'s, copied; IR23's own helpers and tests follow them.
//!
//! - `ir23_1_a_leg_beyond_the_legs_183`: positions of three and four legs, a withdrawal that names leg 7 to 13 at
//!   said's 16..24 with the outputs `KpfBiState` computed of it before the fix (its leg k from 100..108, a piece of its
//!   stater's choosing, the count two or three less): refused by `KpfBiState`, refused by the model, and its end, forged,
//!   answered WRONG (the RIGHT refused).
//! - `ir23_1_a_leg_beyond_the_legs_249`: the same named legs on three and four legs behind a reserve, with the outputs
//!   `KpfBiStateLegsBehind` computed of them before the fix: refused by the script and by the model (IR23-4).
//! - `ir23_2_rows_left_with_a_few_units`: a reserve's row left with 1, 2, 3, 77 and 78 base units by a part of its one
//!   leg, then by a leg out of the position's other leg: the row's head kept, the model's apply taken each time, and the
//!   reserve owner's withdrawal taken after each.
//! - `ir23_3_a_part_at_a_rounding_price_then_the_leg_out`: a part at 20.00000001 leaves the row's entries a sompi above
//!   its leg's; the leg out of that leg leaves the empty row, entries nothing, and another market is taken in it.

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
use kpf_protocol::reserve::{Head, Reserve, ReserveRow, RowHead};
use kpf_protocol::state::{LONG, SHORT};
use kpf_protocol::thin_build::{hash_spk, Anchor, LibScript, Payer};
use kpf_protocol::tx::{p2pk_spk, KeySet, KeyUtxo, MIN_FEE_RATE};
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

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x4f;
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
fn i9(v: i64) -> Vec<u8> {
    [&[0x08u8][..], &v.to_le_bytes()[..]].concat()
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
    W { a, b, c, d, f, keys, lib, scripts, oid: Hash::from_bytes([0x4f; 32]), markets, most: RefCell::new(BTreeMap::new()), n: RefCell::new(100) }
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

fn grid_after(t: i64) -> i64 {
    (t + 99) / 100 * 100
}

// ================================================================================================================ 183

/// A position of 183 bytes from the model's match (A long at 10, its orders landed at 6,000), its legs replaced by `legs`
/// (units, direction, entry, market index), the margins `am` and `bm`, the count marked.
fn pos_legs(w: &W, legs: &[(i64, i64, i64, usize)], am: i64, bm: i64, n: u32) -> OLive<Bilateral> {
    let t = w.tpl(0);
    let long = BilateralOrder { tpl: t.hash(), owner: xk(&w.a), direction: 1, left: 10 * SC, price: P10, margin: am, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
    let short = BilateralOrder { owner: xk(&w.b), direction: 2, margin: bm, ..long };
    let m = bilateral_match(&t, &long, long.value(), &short, short.value(), 10 * SC, P10).expect("the model's match");
    let mut x = m.position.stamped(match_stamp(6_000, 6_000));
    let l0 = x.legs[0];
    x.legs = legs.iter().map(|&(u, d, e, mk)| XLeg { size: u, dir: d, entry: e, market: w.markets[mk].id(), ..l0 }).collect();
    x.count = legs.len() as i64 + MARK;
    x.check().expect("a position of these legs");
    OLive { s: x.clone(), value: x.pot() as u64, id: Some(w.oid), op: op(n), daa: 6_000 }
}

/// The statement `st` disputed at `point` by C, landed: the point.
fn disputed(w: &W, st: &Statement, value: u64, point: i64) -> OLive<Pointed> {
    let live = OLive { s: *st, value, id: Some(w.oid), op: op(w.k()), daa: LANDED };
    let fd = coin(&w.c, w.k());
    let (bp, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.c), point, w.payer(&w.c, &fd)).expect("a dispute");
    nth(&ok(w, "a point disputed", &bp), 0, q, DISPUTED)
}

/// Point 0 of `st` answered by D: the model's verdict taken by the engine, the other refused.
fn end_answered(w: &W, on: &Bilateral, st: &Statement, value: u64, tk: &PosWithdraw) -> bool {
    let q = disputed(w, st, value, 0);
    let fa = coin(&w.d, w.k());
    let (b, right) = tb::bilateral_answer_withdraw(&w.lib, &q, on, tk, &w.script("KpfBiAnswerWithdraw"), xk(&w.d), w.payer(&w.d, &fa), None).expect("an answer");
    ok(w, if right { "the end answered RIGHT" } else { "the end answered WRONG" }, &b);
    let fa = coin(&w.d, w.k());
    let (forced, _) = tb::bilateral_answer_withdraw(&w.lib, &q, on, tk, &w.script("KpfBiAnswerWithdraw"), xk(&w.d), w.payer(&w.d, &fa), Some(!right)).expect("built");
    assert!(!refused(w, &forced).is_empty(), "the other verdict is refused");
    right
}

/// The piece's place and size of a withdrawal that names leg `lo`, 7 or more, as the scripts read it before review
/// IR23-1's bound: `o = (lo + 5) / 6` (2 or more), leg k at `100..108 x (1 - o) + lo`, here 1, so 100..108 is
/// `(lo - 1) / (o - 1)`.
fn phantom_limit(lo: i64) -> i64 {
    let o = (lo + 5) / 6;
    assert!(o >= 2 && (lo - 1) % (o - 1) == 0, "leg {lo}: 100..108 makes leg k 1");
    (lo - 1) / (o - 1)
}

/// A withdrawal by A of `amount` on `x` at the prices `a` of `T0` that names leg `lo` (no row is that leg, so every leg
/// stays at its price), its head leg 1's with the limit `phantom_limit(lo)`, a scale of one unit and `u` units.
fn phantom_tk(x_leg0: &XLeg, rows: Vec<Row>, amount: i64, lo: i64, u: i64) -> PosWithdraw {
    let head = Head { scale: SC, price_max: phantom_limit(lo), ..Head::of(x_leg0) };
    PosWithdraw { side: SIDE_A, amount, rows, skip: lo, leave: Some((head, u)) }
}

/// The outputs `KpfBiState` held such a withdrawal to before review IR23-1's bound, computed apart from the model:
/// every leg at its row's price (the last row's second chain), A's gain in A's margin and the amount out of it; the
/// piece `w`, u at row 1's price by the scale said; both asks and B's margin scaled to `(N - w) / N` rounded up, the rest
/// `f` to B where it is a payment; the count `o` less.
fn phantom_outs_183(x: &Bilateral, tk: &PosWithdraw, t0: i64, stater: [u8; 32], held: i64) -> Outs {
    let lo = tk.skip;
    let o = (lo + 5) / 6;
    let (head, units) = tk.leave.expect("a head");
    let k = head.price_max * (1 - o) + lo;
    assert_eq!(k, 1, "leg k is row 1");
    let last = *tk.rows.last().expect("rows");
    let (mut am, mut bm) = (x.a_margin + last.gain, x.b_margin - last.gain);
    if tk.side == SIDE_A {
        am -= tk.amount;
    } else {
        bm -= tk.amount;
    }
    assert!(am >= 0 && bm >= 0, "no margin below nothing");
    let w = worth(units.abs(), tk.rows[k as usize - 1].a, head.scale);
    let n = last.wa;
    let kk = n / 2_147_483_648 + 1;
    let nk = n / kk;
    let mk = ((n - w + kk - 1) / kk).min(nk);
    let up = |c: i64| (c / nk) * mk + ((c % nk) * mk + nk - 1) / nk;
    let mo = if tk.side == SIDE_A { bm } else { am };
    let mut f = (mo - up(mo)).min(am + bm - NOTE_MIN);
    if f < PAY_MIN {
        f = 0;
    }
    let mut b = x.bound_by(KIND_POSITION_WITHDRAW, tk.side, t0, &stater);
    b.a_margin = if tk.side == SIDE_B { am - f } else { am };
    b.b_margin = if tk.side == SIDE_A { bm - f } else { bm };
    b.a_counter_margin = up(x.a_counter_margin);
    b.b_counter_margin = up(x.b_counter_margin);
    b.count -= o;
    let to = blake2b(&[p33(&blake2b(&[x.terms(), p33(&last.h)].concat())), b.moving()].concat());
    let mut list = vec![Out { key: false, to, value: held - tk.amount - f }];
    if tk.amount != 0 {
        list.push(Out { key: true, to: stater, value: tk.amount });
    }
    if f != 0 {
        list.push(Out { key: true, to: x.key_of(3 - tk.side).unwrap(), value: f });
    }
    Outs::of(&list).expect("entries")
}

/// IR23-1 (high): positions of three and four legs, A and B 30 KAS each, prices as entered; A states a withdrawal of 25
/// KAS that names leg 7 to 13, its leg k 1 by 100..108, a piece of 20.7 units at row 1's price, with the outputs the state
/// script computed of it before the fix. `KpfBiState` refuses it (the named leg is one of the count's), the model
/// refuses it (`change_refusal_with`, `take_outs_of`), and forged, its end is answered WRONG, the RIGHT refused.
#[test]
fn ir23_1_a_leg_beyond_the_legs_183() {
    let w = world();
    let script = w.script("KpfBiState");
    let three = vec![(10 * SC, LONG, P10, 0usize), (5 * SC, SHORT, 2 * P10, 1), (3 * SC, LONG, P10, 0)];
    let mut four = three.clone();
    four.push((2 * SC, SHORT, 3 * P10, 2));
    for legs in [three, four] {
        let pos = pos_legs(&w, &legs, 30 * KAS, 30 * KAS, w.k());
        let x = pos.s.clone();
        let held = pos.value as i64;
        let a: Vec<i64> = legs.iter().map(|l| l.2).collect();
        let on = x.bound_by(KIND_POSITION_WITHDRAW, SIDE_A, T0, &xk(&w.a));
        for lo in 7..=13 {
            let what = format!("{} legs, leg {lo}", legs.len());
            let tk = phantom_tk(&x.legs[0], x.trace_at(&a, T0), 25 * KAS, lo, 2_070_000_000);
            let outs = phantom_outs_183(&x, &tk, T0, xk(&w.a), held);
            let st = Statement { position: on.hash(), dispute_period: x.dispute_period, max_delay: x.t.late_daa, kind: KIND_POSITION_WITHDRAW, t0: T0, arg: tk.arg(), outs, bond: x.bond_of(SIDE_A), stater_key: xk(&w.a), held };
            let f = coin(&w.a, w.k());
            let b = tb::bilateral_state(&w.lib, &pos, &script, &st, &tk.said(), w.payer(&w.a, &f)).expect("built");
            assert_eq!(refused(&w, &b), vec![1], "{what}: KpfBiState refuses a leg beyond the count's");
            let why = change_refusal_with(&x, KIND_POSITION_WITHDRAW, T0, &tk.said(), &st.outs.bytes(), &xk(&w.a), held, None);
            assert!(why.is_some_and(|y| y.contains("one of the position's legs")), "{what}: the model refuses it: {why:?}");
            assert!(take_outs_of(&x, SIDE_A, T0, &tk.said(), &xk(&w.a), held).is_none(), "{what}: the model writes no outputs of it");
            assert!(!on.take_end_right(&tk, &xk(&w.a), &st.outs, held), "{what}: the model's end WRONG");
            assert!(!end_answered(&w, &on, &st, (held + st.bond) as u64, &tk), "{what}: its end, forged, answered WRONG at the engine");
        }
        // (A true leg out of the last leg on the same position stands: the bound is the count's.)
        let n = legs.len() as i64;
        let fa = coin(&w.a, w.k());
        let (b, st, tk) = tb::bilateral_leg_out(&w.lib, &pos, &script, SIDE_A, 0, n, &a, T0, w.payer(&w.a, &fa)).expect("the last leg's leg out");
        let sg = ok(&w, "the last leg's leg out", &b);
        assert_eq!(tk.leg_out(), n);
        assert!(end_answered(&w, &on, &st, sg.tx.outputs[0].value, &tk), "the last leg's leg out: RIGHT");
    }
}

// ================================================================================================================ 249

/// `held - owed >= F` (rebuild D, 4.1).
fn floors_kept(r: &Reserve) {
    assert!(r.held - r.owed >= r.floors(), "the reserve holds what it owes and its floors: held {} owed {} F {}", r.held, r.owed, r.floors());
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

#[allow(clippy::too_many_arguments)]
fn order(tpl: [u8; 32], owner: &Keypair, r: Option<&Opened>, way: i64, units: i64, limit: i64, margin: i64, fee: i64) -> EitherOrder {
    EitherOrder { tpl, owner: xk(owner), sid: r.map(|o| o.r.s.sid).unwrap_or(NONE), direction: way + TAKES_BEHIND + 10, left: units, price: limit, margin: if r.is_some() { margin.max(BEHIND_LEAST) } else { margin }, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee, first: 0, seed: [0; 8] }
}

fn place(w: &W, o: &EitherOrder, daa: u64) -> OLive<EitherOrder> {
    let n = w.k();
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let who = w.who_of(&o.owner);
    let f = coin(who, n);
    let b = eb::place_behind(&w.lib, &anchor, &w.script("KpfOrderPlace"), o, &shown(&o.tpl), w.payer(who, &f)).expect("a placement");
    let sg = ok(w, "an order placed", &b);
    find(w, &sg, &o.hash(), *o, daa)
}

/// A leg of a position built here: its market, the direction of the side in the position (1 long), its units in base
/// units and its price; `row` the reserve's row it is taken in (its market's index where none).
#[derive(Clone, Copy)]
struct Spec {
    market: usize,
    way: i64,
    n: i64,
    x: i64,
    row: Option<usize>,
}

fn spec(market: usize, way: i64, units: i64, x: i64) -> Spec {
    Spec { market, way, n: units * SC, x, row: None }
}

/// `who` in the position on side `way` of market `s.market` with `margin`, against `owner` behind R: the position and R
/// after its take, in row `s.row` (the market's index where none).
fn facing(w: &W, r: &Opened, owner: &Keypair, who: &Keypair, margin: i64, s: Spec) -> (OLive<Either>, Opened) {
    let tpl = known(w.tpl(s.market).bytes());
    let mine = place(w, &order(tpl, who, None, s.way, s.n, s.x, margin, 0), 6_000);
    let theirs = place(w, &order(tpl, owner, Some(r), 3 - s.way, s.n, s.x, 0, 0), 6_000);
    let (long, short) = if s.way == 1 { (&mine, &theirs) } else { (&theirs, &mine) };
    let t1 = w.take();
    let behind = Behind { reserve: &r.r, seed: r.seed, row: s.row.unwrap_or(s.market), take: &t1 };
    let (ba, bb) = if s.way == 1 { (None, Some(&behind)) } else { (Some(&behind), None) };
    let f = coin(&w.f, w.k());
    let (bt, mb) = eb::match_behind(&w.lib, &w.tpl(s.market), long, short, ba, bb, &w.script("KpfOrderMatchBehind"), s.n, s.x, w.payer(&w.f, &f)).expect("a match");
    let sg = ok(w, "a match", &bt);
    let pos = find(w, &sg, &mb.m.position.hash(), mb.m.position.clone(), 6_000);
    let (ra, rb) = (mb.a.map(|x| find(w, &sg, &x.hash(), x, 6_000)), mb.b.map(|x| find(w, &sg, &x.hash(), x, 6_000)));
    let theirs_r = if s.way == 1 { rb } else { ra };
    (pos, Opened { r: theirs_r.expect("R took the leg"), seed: r.seed })
}

/// `who` in the position a leg against `owner` behind R, a position of `specs` merged by nobody: the position and R.
fn legs_pos(w: &W, owner: &Keypair, held: i64, who: &Keypair, margin: i64, specs: &[Spec]) -> (OLive<Either>, Opened) {
    let mut r = open(w, owner, held);
    let mut pos: Option<OLive<Either>> = None;
    for (i, s) in specs.iter().enumerate() {
        let (p, r2) = facing(w, &r, owner, who, margin, *s);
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
    (pos.expect("a leg"), r)
}

/// A mark stated on several legs behind a reserve, landed 10 DAA after its time.
struct Stated {
    st: OLive<Statement>,
    tk: PosWithdraw,
    m: Marked,
    on: Either,
    r: OLive<Reserve>,
}

/// `side`'s own mark of `pos` (R behind) at `a` of `t0`, taking nothing out: the leg out of leg `k` where `u` is
/// nothing, else the part of leg `k` by `u` units.
#[allow(clippy::too_many_arguments)]
fn mark_by(w: &W, pos: &OLive<Either>, r: &OLive<Reserve>, side: i64, k: i64, u: i64, a: &[i64], t0: i64) -> Stated {
    let shows = pos.s.legs_mark_shows(side, a, t0, pos.value as i64).is_some();
    let script = w.script("KpfBiStateLegsBehind");
    let who = w.who_of(&pos.s.x.key_of(side).unwrap());
    let f = coin(who, w.k());
    let (b, st, tk, m) = if u == 0 {
        eb::leg_out_behind(&w.lib, pos, &script, side, 0, k, a, t0, shows.then_some(r), w.payer(who, &f)).unwrap_or_else(|e| panic!("a leg out behind a reserve: {e}"))
    } else {
        eb::part_legs_behind(&w.lib, pos, &script, side, 0, k, u, a, t0, shows.then_some(r), w.payer(who, &f)).unwrap_or_else(|e| panic!("a part behind a reserve: {e}"))
    };
    let sg = ok(w, if u == 0 { "a leg out behind a reserve stated" } else { "a part behind a reserve stated" }, &b);
    let on = pos.s.bound_by(KIND_POSITION_WITHDRAW, side, t0, &xk(who));
    let r = if shows { find(w, &sg, &r.s.hash(), r.s, t0 as u64) } else { r.clone() };
    Stated { st: nth(&sg, 0, st, t0 as u64 + 10), tk, m, on, r }
}

/// What an apply left.
struct After {
    sg: OSigned,
    ma: MarkApplied,
    pos: OLive<Either>,
    r: OLive<Reserve>,
}

/// The mark applied with the reserve behind: the model's apply taken at the engine, whole.
fn applied_behind(w: &W, s: &Stated, what: &str) -> After {
    let f = coin(&w.c, w.k());
    let first = mark_first(&s.st.s, s.st.daa as i64) as u64 + 10;
    let (b, ma) = eb::apply_mark_legs_behind(&w.lib, &s.st, &s.on, &s.tk, &s.r, &w.script("KpfBiApplyWithdrawLegsBehind"), w.payer(&w.c, &f)).unwrap_or_else(|e| panic!("{what}: the model's apply: {e}"));
    let sg = ok(w, what, &b);
    assert!(ma.whole, "{what}: applied whole");
    assert_eq!(sg.tx.outputs[2].script_public_key, hash_spk(&w.lib, &ma.reserve.hash()), "the reserve's output is the model's");
    assert_eq!(sg.tx.outputs[0].script_public_key, hash_spk(&w.lib, &ma.position.hash()), "the position written is the model's");
    let pos = nth(&sg, 0, ma.position.clone(), first);
    let r = nth(&sg, 2, ma.reserve, first);
    After { sg, ma, pos, r }
}

/// R's owner withdraws `amount`: taken at the engine (`KpfResWithdrawBilateral` reads each row's scale and limit).
fn owner_withdraws(w: &W, r: &OLive<Reserve>, owner: &Keypair, amount: i64, what: &str) -> OLive<Reserve> {
    let f = coin(owner, w.k());
    let (b, next) = eb::withdraw_behind(&w.lib, r, &w.script("KpfResWithdrawBilateral"), amount, w.payer(owner, &f)).unwrap_or_else(|e| panic!("{what}: the model's withdrawal: {e}"));
    let sg = ok(w, what, &b);
    let last = sg.tx.outputs.last().expect("outputs");
    assert_eq!((last.value as i64, &last.script_public_key), (amount, &p2pk_spk(&xk(owner))), "{what}: the owner paid at the last output");
    nth(&sg, 0, next, r.daa)
}

/// The outputs `KpfBiStateLegsBehind` held a mark to that names leg `lo` (7 or more) before review IR23-4's bound, side A
/// in the position stating it, taking nothing out, at the prices as entered: its leg k 1 by 100..108, the piece u at row
/// 1's price (the margins and asks of a part of leg 1 by u, as the model computes them), every leg staying at its price
/// (the last row's second chain), the count `o` less, the mark of several legs where `n - o` is two or more.
fn phantom_behind(pos: &OLive<Either>, lo: i64, u: i64, t0: i64) -> (Statement, PosWithdraw, i64, i64) {
    let x = &pos.s;
    let held = pos.value as i64;
    let n = x.x.legs.len() as i64;
    let a: Vec<i64> = x.x.legs.iter().map(|l| l.entry).collect();
    let key = x.x.key_of(SIDE_A).unwrap();
    let o = (lo + 5) / 6;
    let rows = x.x.trace_at(&a, t0);
    let tk = phantom_tk(&x.x.legs[0], rows.clone(), 0, lo, u);
    let b = x.bound_by(KIND_POSITION_WITHDRAW, SIDE_A, t0, &key);
    let part = PosWithdraw::of_cut(SIDE_A, 0, x.x.trace_cut_at(&a, t0, 1, u), 1, SC, u);
    let mut m = b.legs_mark_next_tk(&part, held, t0).expect("the margins of a part of leg 1 by u");
    m.next.x.count = b.x.count - o;
    let na = n - o;
    let tag = if (na + 4) / 6 > 0 { i9(LEGS_TAG) } else { vec![] };
    let fixed = blake2b(&[x.x.terms(), p33(&rows[n as usize - 1].h), tag].concat());
    let to = blake2b(&[p33(&fixed), m.next.moving()].concat());
    let outs = Outs::mark_paying(to, m.value, None);
    let asked = m.gain.max(0);
    let bond = x.bond_of_end_shown(KIND_POSITION_WITHDRAW, SIDE_A, m.behind, asked, &key, None);
    let st = Statement { position: b.hash(), dispute_period: x.x.dispute_period, max_delay: x.x.t.late_daa, kind: KIND_POSITION_WITHDRAW, t0, arg: tk.arg(), outs, bond, stater_key: key, held };
    (st, tk, m.behind, asked)
}

/// IR23-1 on the 249 form, and IR23-4 (low): three and four legs behind R, A in the position; A's mark that names leg 7
/// to 13 (leg k 1 by 100..108, a piece of one unit), with the outputs `KpfBiStateLegsBehind` computed of it before the
/// fix: refused by the script (the named leg is one of the n legs) and by the model.
#[test]
fn ir23_1_a_leg_beyond_the_legs_249() {
    let w = world();
    let script = w.script("KpfBiStateLegsBehind");
    for n in [3usize, 4] {
        let specs: Vec<Spec> = (0..n).map(|i| spec(i, if i % 2 == 0 { 1 } else { 2 }, 3 + i as i64, P10 * (1 + i as i64))).collect();
        let (pos, r) = legs_pos(&w, &w.b, 600 * KAS, &w.a, 60 * KAS, &specs);
        for lo in 7..=13 {
            let what = format!("{n} legs behind a reserve, leg {lo}");
            let (st, tk, ns, asked) = phantom_behind(&pos, lo, SC, T0);
            let f = coin(&w.a, w.k());
            let b = eb::state_behind_shown(&w.lib, &pos, &script, &st, &tk.said(), ns, asked, None, w.payer(&w.a, &f)).expect("built");
            assert!(refused(&w, &b).contains(&1), "{what}: KpfBiStateLegsBehind refuses a leg beyond the n legs");
            let why = pos.s.state_refusal_with(KIND_POSITION_WITHDRAW, T0, &tk, &st.outs, ns, asked, &st.stater_key, st.held, None, None);
            assert!(why.is_some(), "{what}: the model refuses it");
        }
        // (A true leg out of the last leg stands.)
        let a: Vec<i64> = specs.iter().map(|s| s.x).collect();
        let s = mark_by(&w, &pos, &r.r, SIDE_A, n as i64, 0, &a, T0);
        assert_eq!(s.tk.leg_out(), n as i64);
    }
}

/// IR23-2 (high): R (B behind, 300 KAS) backs A's two legs, 5 units of M1 long (R short there, in its row 1) and 10 of
/// M0 short (R long, row 0). A parts M1 to `g` base units (1, 2, 3, 77, 78): the apply keeps R's M1 row's head (the
/// model's apply taken), and R's owner withdraws 10 KAS (`KpfResWithdrawBilateral` reads the scale of every row R is short
/// in). Then A takes M0's leg out: the apply rewrites M1's row, its head kept again, M0's row the empty row, and the owner
/// withdraws 10 KAS more.
#[test]
fn ir23_2_rows_left_with_a_few_units() {
    let w = world();
    for g in [1i64, 2, 3, 77, 78] {
        let specs = [spec(1, 1, 5, 2 * P10), spec(0, 2, 10, P10)];
        let (pos, r) = legs_pos(&w, &w.b, 300 * KAS, &w.a, 30 * KAS, &specs);
        assert_eq!(pos.s.x.key_of(SIDE_A), Some(xk(&w.a)), "A in the position, long M1");
        let m1 = pos.s.x.legs[0];
        let a = [2 * P10, P10];
        let row1 = |r: &Reserve, what: &str| {
            let row = r.rows[1];
            assert_eq!(row.head(), RowHead::of(&m1), "{what}: M1's row keeps its head");
            assert_eq!((row.net, row.gross), (-g, g), "{what}: R short g base units in M1");
        };
        // The part of M1 that leaves it g base units.
        let s = mark_by(&w, &pos, &r.r, SIDE_A, 1, 5 * SC - g, &a, T0);
        let af = applied_behind(&w, &s, &format!("the part leaving {g} base units applied"));
        row1(&af.r.s, &format!("{g} base units after the part"));
        assert_eq!(af.pos.s.x.legs[0].size, g);
        floors_kept(&af.r.s);
        let r1 = owner_withdraws(&w, &af.r, &w.b, 10 * KAS, &format!("{g} base units after the part: R's owner withdraws"));
        // The leg out of M0 after it, at a time of A's after the part's.
        let t1 = grid_after(af.pos.s.x.time_of(SIDE_A).unwrap_or(0).max(T0 + 800));
        let s = mark_by(&w, &af.pos, &r1, SIDE_A, 2, 0, &a, t1);
        let af2 = applied_behind(&w, &s, &format!("M0's leg out beside {g} base units of M1 applied"));
        row1(&af2.r.s, &format!("{g} base units after M0's leg out"));
        assert_eq!(af2.r.s.rows[0], ReserveRow::EMPTY, "M0's row, its one leg out, is the empty row");
        assert_eq!(af2.pos.s.x.legs, vec![af.pos.s.x.legs[0]], "M1's leg goes on alone");
        floors_kept(&af2.r.s);
        owner_withdraws(&w, &af2.r, &w.b, 10 * KAS, &format!("{g} base units after M0's leg out: R's owner withdraws"));
    }
}

/// IR23-3 (medium): R backs A's 10 units of M0 and 5.99999998 of M1, alone in R's M1 row. A parts M1 by 1.99999999 units
/// at 20.00000001: R's M1 row is left entered at 79.99999984, a sompi above the leg's 79.99999983. A then takes M1 out at
/// 20: R's M1 row is the empty row, its entries nothing, and a leg of M2 is taken in it.
#[test]
fn ir23_3_a_part_at_a_rounding_price_then_the_leg_out() {
    let w = world();
    let specs = [spec(0, 1, 10, P10), Spec { market: 1, way: 1, n: 599_999_998, x: 2 * P10, row: None }];
    let (pos, r) = legs_pos(&w, &w.b, 300 * KAS, &w.a, 30 * KAS, &specs);
    let s = mark_by(&w, &pos, &r.r, SIDE_A, 2, 199_999_999, &[P10, 2_000_000_001], T0);
    let af = applied_behind(&w, &s, "the part at 20.00000001 applied");
    let m1 = af.r.s.rows[1];
    assert_eq!((m1.net, m1.gross, m1.entered), (-399_999_999, 399_999_999, 7_999_999_984), "R's M1 row after the part");
    let leg = af.pos.s.x.legs[1];
    assert_eq!(worth(leg.size, leg.entry, leg.scale), 7_999_999_983, "the leg's notional, a sompi below the row's entries");
    let t1 = grid_after(af.pos.s.x.time_of(SIDE_A).unwrap_or(0).max(T0 + 800));
    let s = mark_by(&w, &af.pos, &af.r, SIDE_A, 2, 0, &[P10, 2 * P10], t1);
    let af2 = applied_behind(&w, &s, "M1's leg out at 20 applied");
    assert_eq!(af2.r.s.rows[1], ReserveRow::EMPTY, "R's M1 row is the empty row, entries nothing");
    floors_kept(&af2.r.s);
    // A leg of M2 taken in that row.
    let opened = Opened { r: af2.r.clone(), seed: r.seed };
    let (p2, r2) = facing(&w, &opened, &w.b, &w.c, 30 * KAS, Spec { market: 2, way: 1, n: 4 * SC, x: 3 * P10, row: Some(1) });
    assert_eq!(r2.r.s.rows[1].head(), RowHead::of(&p2.s.x.legs[0]), "M2 taken in the row M1 left");
    assert_eq!(r2.r.s.rows[1].gross, 4 * SC);
}
