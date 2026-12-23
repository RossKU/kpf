//! Review IR26 (docs/audit/REVIEW-IR26-dead-ends.md) on the 249 form: the model's verdict of an end made as its script
//! makes it, and a trace of more rows than legs. The world and the steps are `auditIR25_dead.rs`'s, copied; IR26's own
//! tests follow them.
//!
//! - `ir26_1_the_249_ends_mirror_their_scripts`: closes and whole liquidations that say no cut, behind a reserve, of one
//!   leg and of two, by either side's stater and of either side, each with a number at an edge of 64 bits written in turn
//!   in every place a stater writes (the last row's gain, notionals and what each side keeps whole, each row's price, the
//!   amount, the scale said, of one leg the units said), the last row on the position's root: the model judges each
//!   without a panic (`end_judged`, `end_right`, `wrong_point_at` at its own prices, `wrong_row`), and point 0 of each
//!   is answered at the engine as the model says: its verdict taken and the other refused where it has one, both
//!   refused where it has none.
//! - `ir26_1_the_249_marks_and_steps_mirror_their_script`: marks, parts and steps of one leg and of two, as the tool
//!   states them and with a number at an edge written in turn in every place a stater writes: judged without a panic,
//!   and point 0 answered at the engine by `KpfBiAnswerWithdrawBehind` as the model says.
//! - `ir26_1_the_one_legs_whole_refusal_reads_the_units_said`: the whole's refusal of one leg is of the units and the
//!   scale said, as `KpfBiAnswerCloseBehind` reads them, not of the leg's own: a liquidation whose units said are fewer
//!   than the leg's is answered as the script answers it.
//! - `ir26_4_a_trace_of_more_rows_than_legs_is_wrong_at_point_0`: the review's liquidation of two legs behind a reserve
//!   written again as three rows (a row of B's own at 2^62 first): taken by `KpfBiStateLegsBehind`; the count is checked
//!   before the legs' deepest step, so its end is WRONG at point 0 in the model and at the engine.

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
use kpf_protocol::reserve::{Head, Reserve, NOTE_MIN};
use kpf_protocol::state::SHORT;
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

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x26;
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
    W { a, b, c, d, f, keys, lib, scripts, oid: Hash::from_bytes([0x26; 32]), markets, most: RefCell::new(BTreeMap::new()), n: RefCell::new(100) }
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

/// The statement `st` held as a library written before held it (no state script asked here: the object is written as
/// its statement), disputed at `point` by C: the point.
fn disputed(w: &W, st: &Statement, value: u64, point: i64) -> OLive<Pointed> {
    let live = OLive { s: *st, value, id: Some(w.oid), op: op(w.k()), daa: LANDED };
    let fd = coin(&w.c, w.k());
    let (bp, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.c), point, w.payer(&w.c, &fd)).expect("a dispute");
    nth(&ok(w, "a point disputed", &bp), 0, q, DISPUTED)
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
/// nothing, held as a position (its object written as its state).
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

/// The numbers a stater may write at the edges of 64 bits.
const EDGES: [i64; 8] = [0, 1, -1, 1_000_000_000, i64::MAX / 2, i64::MAX, -i64::MAX, i64::MAX / 10_000 + 1];

/// A leg of B's own making (review IR25-1): its own market and committee, a scale of 10^9, a limit of 2^63 - 1, one unit,
/// its entry and price 2^62.
fn made_up(w: &W) -> XLeg {
    XLeg { market: w.markets[3].id(), committee: [0x7b; 32], scale: 1_000_000_000, price_max: i64::MAX, size: 1_000_000_000, dir: SHORT, entry: 1 << 62 }
}

/// The row after `before` made of `made_up`'s leg at its price: its chain `before`'s with a leg no position here has.
fn row_made_up(w: &W, before: &Row) -> Row {
    let l = made_up(w);
    kpf_protocol::thin::row_after(before, &l, l.entry, false)
}

/// Point 0 of `st` (on `on` behind a reserve, saying `tk`), held as a library written before would hold it, disputed and
/// answered at the engine by its close end: WRONG taken, RIGHT refused.
fn point_0_wrong_249(w: &W, on: &Either, st: &Statement, tk: &PosWithdraw, what: &str) {
    let q = disputed(w, st, (st.held + st.bond) as u64, 0);
    let script = on.named("KpfBiAnswerCloseBehind");
    let answer = |v: Option<bool>| {
        let fa = coin(&w.d, w.k());
        eb::answer_close_behind(&w.lib, &q, on, tk, &w.script(script), xk(&w.d), w.payer(&w.d, &fa), v).expect("an answer built")
    };
    let (b, _) = answer(Some(true));
    assert!(!refused(w, &b).is_empty(), "{what}: point 0 is not RIGHT");
    let (b, right) = answer(None);
    assert!(!right, "{what}: the model answers it WRONG");
    ok(w, &format!("{what}: point 0 answered WRONG by {script}"), &b);
}

// ================================================================================================================ IR26

/// What a call of the model gave: its value, or the panic it ended in.
fn caught<T>(f: impl FnOnce() -> T) -> Result<T, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).map_err(|p| p.downcast_ref::<&str>().map(|x| x.to_string()).or_else(|| p.downcast_ref::<String>().cloned()).unwrap_or_default())
}

/// IR26-1 on the 249 form (review IR26-7's sweep): B behind R, A long in the position, of one leg (10 of M0 at 10) and of
/// two (with 5 of M1 at 20), at 9.00 (and 18). Each close and whole liquidation that says no cut, by either side's stater
/// as the rule names it and of either side, the trace as the model writes it at those prices with one number at an edge
/// written in turn in each place a stater writes, its last row on the position's root: the model judges it without a
/// panic, and point 0 is answered at the engine as `end_judged` says (its verdict taken and the other refused; both
/// refused where it gives none). Before, the model's verdict of a close of one leg counted the whole's refusal of the
/// leg's own units and scale where the script reads those said, and its arithmetic ran in plain 64 bits after its twin.
#[test]
fn ir26_1_the_249_ends_mirror_their_scripts() {
    let w = world();
    let (mut stated, mut judged_none, mut right) = (0, 0, 0);
    for specs in [vec![Spec { market: 0, way: 1, n: 10 * SC, x: P10 }], vec![Spec { market: 0, way: 1, n: 10 * SC, x: P10 }, Spec { market: 1, way: 1, n: 5 * SC, x: 2 * P10 }]] {
        let pos = behind_pos(&w, &specs);
        let held = pos.value as i64;
        let x = pos.s.x.clone();
        let nl = specs.len();
        let named = (nl == 1) as i64;
        let a: Vec<i64> = specs.iter().map(|s| s.x * 9 / 10).collect();
        let base = x.trace_without_at(&a, named, T0);
        let l0 = x.legs[0];
        let script = pos.s.named("KpfBiAnswerCloseBehind");
        for kind in [KIND_POSITION_LIQUIDATE, KIND_POSITION_CLOSE] {
            for side in [SIDE_A, SIDE_B] {
                let stater = x.key_of(if kind == KIND_POSITION_LIQUIDATE { 3 - side } else { side }).expect("a key");
                let on = pos.s.bound_stated(kind, side, T0, &stater, false);
                // (The outputs and the fee the rule writes at these prices where it has an end, else one note.)
                let end = on.ended(kind, side, named, &base, &stater, held);
                let outs = end.map(|e| on.end_outs(&e)).unwrap_or_else(|| Outs::of(&[Out { key: false, to: [7; 32], value: NOTE_MIN }]).expect("an entry"));
                let fee = end.map(|e| e.fee).unwrap_or(0);
                // (The places: the last row's gain, notionals and what each side keeps whole; the amount; the scale said;
                // of one leg the units said; each row's price.)
                let rows_at = 7 + named as usize;
                let places = rows_at + nl;
                for v in EDGES {
                    for place in 0..places {
                        let leave = if named == 1 { Some((Head::of(&l0), kpf_protocol::reserve::units_of(&l0))) } else { None };
                        let mut tk = PosWithdraw { side, amount: fee, rows: base.clone(), skip: named, leave };
                        let last = nl - 1;
                        match place {
                            0 => tk.rows[last].gain = v,
                            1 => tk.rows[last].wa = v,
                            2 => tk.rows[last].wb = v,
                            3 => tk.rows[last].ea = v,
                            4 => tk.rows[last].eb = v,
                            5 => tk.amount = v,
                            6 => {
                                let (h, u) = tk.leave.unwrap_or((Head::EMPTY, 0));
                                tk.leave = Some((Head { scale: v, ..h }, u));
                            }
                            p if named == 1 && p == 7 => {
                                let (h, _) = tk.leave.expect("the leg said");
                                tk.leave = Some((h, v));
                            }
                            p => tk.rows[p - rows_at].a = v,
                        }
                        let what = format!("{nl} leg(s), kind {kind}, side {side}, {v} at {place}");
                        let st = Statement { position: on.hash(), dispute_period: x.dispute_period, max_delay: x.t.late_daa, kind, t0: T0, arg: tk.arg(), outs, bond: 10 * KAS, stater_key: stater, held };
                        let j = caught(|| on.end_judged(kind, &tk, &stater, &outs, held)).unwrap_or_else(|p| panic!("{what}: end_judged panicked: {p}"));
                        let r = caught(|| on.end_right(kind, &tk, &stater, &outs, held)).unwrap_or_else(|p| panic!("{what}: end_right panicked: {p}"));
                        assert_eq!(r, j == Some(true), "{what}: end_right is end_judged's verdict");
                        assert_eq!(caught(|| on.close_end_fails(kind, &tk, &stater, &outs, held)).unwrap_or_else(|p| panic!("{what}: close_end_fails panicked: {p}")), j.is_none(), "{what}: the twin fails where no verdict is");
                        let own: Vec<i64> = tk.rows.iter().map(|r| r.a).collect();
                        caught(|| on.wrong_point_at(kind, &tk, &stater, &outs, held, &own, T0)).unwrap_or_else(|p| panic!("{what}: wrong_point_at panicked: {p}"));
                        caught(|| on.wrong_row(kind, &tk, &stater, T0)).unwrap_or_else(|p| panic!("{what}: wrong_row panicked: {p}"));
                        // (Point 0 at the engine.)
                        let q = disputed(&w, &st, (held + st.bond) as u64, 0);
                        for verdict in [true, false] {
                            let fa = coin(&w.d, w.k());
                            let (b, _) = eb::answer_close_behind(&w.lib, &q, &on, &tk, &w.script(script), xk(&w.d), w.payer(&w.d, &fa), Some(verdict)).expect("an answer built");
                            assert_eq!(refused(&w, &b).is_empty(), j == Some(verdict), "{what}: point 0 answered {} at the engine as the model says ({j:?})", if verdict { "RIGHT" } else { "WRONG" });
                        }
                        stated += 1;
                        judged_none += j.is_none() as usize;
                        right += (j == Some(true)) as usize;
                    }
                }
            }
        }
    }
    println!("{stated} ends judged without a panic and answered at the engine as the model says: {right} RIGHT, {judged_none} answered by neither verdict");
}

/// IR26-1 on the 249 form's other end, `KpfBiAnswerWithdrawBehind`: B behind R, A long in the position, of one leg and of
/// two. A's mark taking out 1 KAS and A's part of 3 units at 11 (and 22), and B's step of A at 9.40 (of two, of leg 1 at
/// 8.80 and 20), each as the tool states it (its end RIGHT), then with one number at an edge written in turn in each
/// place a stater writes (the last row's gain, notionals and what each side keeps whole, the amount, the scale, the units,
/// the leg k and the leg named, each row's price): judged without a panic, and point 0 answered at the engine as
/// `end_judged` says. Before, the model held a part to its leg's size and its piece to the leg's own scale, which the end
/// does not (row 1's answer does), and ran its arithmetic in plain 64 bits after its twin.
#[test]
fn ir26_1_the_249_marks_and_steps_mirror_their_script() {
    let w = world();
    let (mut stated, mut judged_none, mut right) = (0, 0, 0);
    for specs in [vec![Spec { market: 0, way: 1, n: 10 * SC, x: P10 }], vec![Spec { market: 0, way: 1, n: 10 * SC, x: P10 }, Spec { market: 1, way: 1, n: 5 * SC, x: 2 * P10 }]] {
        let pos = behind_pos(&w, &specs);
        let held = pos.value as i64;
        let nl = specs.len();
        let up: Vec<i64> = specs.iter().map(|s| s.x * 11 / 10).collect();
        let bases = if nl == 1 {
            vec![
                ("a mark", pos.s.marked_by(SIDE_A, KAS, up[0], T0, held, None).expect("A's mark at 11")),
                ("a part", pos.s.parted_by(SIDE_A, 0, 3 * SC, up[0], T0, held, None).expect("A's part at 11")),
                ("a step", pos.s.stepped_by(SIDE_A, 940_000_000, T0, held, None).expect("B's step at 9.40")),
            ]
        } else {
            vec![
                ("a mark", pos.s.legs_parted_by(SIDE_A, KAS, 0, 0, &up, T0, held, None).expect("A's mark at 11 and 22")),
                ("a part", pos.s.legs_parted_by(SIDE_A, 0, 1, 3 * SC, &up, T0, held, None).expect("A's part of leg 1 at 11 and 22")),
                ("a step", pos.s.legs_stepped_by(SIDE_A, 1, &[880_000_000, 2 * P10], T0, held, None).expect("B's step of leg 1 at 8.80 and 20")),
            ]
        };
        for (name, (st, tk, _)) in bases {
            let on = pos.s.bound_by(st.kind, tk.side, T0, &st.stater_key);
            assert_eq!(on.hash(), st.position, "{name}: the position it binds");
            assert_eq!(on.end_judged(st.kind, &tk, &st.stater_key, &st.outs, held), Some(true), "{nl} leg(s), {name}: its end is RIGHT");
            for v in EDGES {
                for place in 0..10 + nl {
                    let mut t2 = tk.clone();
                    let last = nl - 1;
                    let (h, u) = t2.leave.unwrap_or((Head::EMPTY, 0));
                    match place {
                        0 => t2.rows[last].gain = v,
                        1 => t2.rows[last].wa = v,
                        2 => t2.rows[last].wb = v,
                        3 => t2.rows[last].ea = v,
                        4 => t2.rows[last].eb = v,
                        5 => t2.amount = v,
                        6 => t2.leave = Some((Head { scale: v, ..h }, u)),
                        7 => t2.leave = Some((h, v)),
                        8 => t2.leave = Some((Head { price_max: v, ..h }, u)),
                        9 => t2.skip = v,
                        p => t2.rows[p - 10].a = v,
                    }
                    let what = format!("{nl} leg(s), {name}, {v} at {place}");
                    let s2 = Statement { arg: t2.arg(), ..st };
                    let j = caught(|| on.end_judged(s2.kind, &t2, &s2.stater_key, &s2.outs, held)).unwrap_or_else(|p| panic!("{what}: end_judged panicked: {p}"));
                    let r = caught(|| on.end_right(s2.kind, &t2, &s2.stater_key, &s2.outs, held)).unwrap_or_else(|p| panic!("{what}: end_right panicked: {p}"));
                    assert_eq!(r, j == Some(true), "{what}: end_right is end_judged's verdict");
                    if is_step(s2.kind, &t2) || s2.kind == KIND_POSITION_WITHDRAW {
                        assert_eq!(caught(|| on.mark_end_fails(s2.kind, &t2, &s2.stater_key, held)).unwrap_or_else(|p| panic!("{what}: mark_end_fails panicked: {p}")), j.is_none(), "{what}: the twin fails where no verdict is");
                    }
                    let own: Vec<i64> = t2.rows.iter().map(|r| r.a).collect();
                    caught(|| on.wrong_point_at(s2.kind, &t2, &s2.stater_key, &s2.outs, held, &own, T0)).unwrap_or_else(|p| panic!("{what}: wrong_point_at panicked: {p}"));
                    caught(|| on.wrong_row(s2.kind, &t2, &s2.stater_key, T0)).unwrap_or_else(|p| panic!("{what}: wrong_row panicked: {p}"));
                    // (Point 0 at the engine, by the end the loop answers it with.)
                    let mark = s2.kind == KIND_POSITION_WITHDRAW || is_step(s2.kind, &t2);
                    let script = if mark { "KpfBiAnswerWithdrawBehind" } else { on.named("KpfBiAnswerCloseBehind") };
                    let q = disputed(&w, &s2, (held + s2.bond) as u64, 0);
                    for verdict in [true, false] {
                        let fa = coin(&w.d, w.k());
                        let built = if mark { eb::answer_withdraw_behind(&w.lib, &q, &on, &t2, &w.script(script), xk(&w.d), w.payer(&w.d, &fa), Some(verdict)) } else { eb::answer_close_behind(&w.lib, &q, &on, &t2, &w.script(script), xk(&w.d), w.payer(&w.d, &fa), Some(verdict)) };
                        let (b, _) = built.expect("an answer built");
                        assert_eq!(refused(&w, &b).is_empty(), j == Some(verdict), "{what}: point 0 answered {} by {script} at the engine as the model says ({j:?})", if verdict { "RIGHT" } else { "WRONG" });
                    }
                    stated += 1;
                    judged_none += j.is_none() as usize;
                    right += (j == Some(true)) as usize;
                }
            }
        }
    }
    println!("{stated} marks and steps judged without a panic and answered at the engine as the model says: {right} RIGHT, {judged_none} answered by neither verdict");
}

/// IR26-1, the one leg's whole refusal: `KpfBiAnswerCloseBehind` counts it of the units and the scale said (108..116,
/// 91..99), not of the leg's own. B behind R, A long 10 of M0 at 10 with 10 KAS. At 9.40 A is below its line (4 KAS
/// against 4.23) and the deepest step of its leg restores (4 KAS less its fee, 0.47, against nearly nothing on what
/// stays): its whole liquidation is refused, and the tool steps. The same whole, said of 2 base units, or of the leg's
/// units at a scale of 10^9, has a deepest step that restores nothing (a fee of 0.0368 KAS against the maintenance of 94
/// or 84.6 KAS that stay): the script answers it RIGHT. Its row 1 holds the units and the scale to the leg, so the
/// statement is wrong there. Before, the model counted the refusal of the leg's own units and scale and called that end
/// WRONG: the loop disputed point 0 with an answer the engine refuses, and the stater answered it RIGHT.
#[test]
fn ir26_1_the_one_legs_whole_refusal_reads_the_units_said() {
    let w = world();
    let pos = behind_pos(&w, &[Spec { market: 0, way: 1, n: 10 * SC, x: P10 }]);
    let held = pos.value as i64;
    let on = pos.s.bound_by(KIND_POSITION_LIQUIDATE, SIDE_A, T0, &xk(&w.b));
    let x = &on.x;
    let rows = x.trace_without_at(&[940_000_000], 1, T0);
    let row = rows[0];
    assert!(pos.s.whole_refused(SIDE_A, &rows), "at 9.40 the deepest step of the leg restores: the tool refuses the whole");
    // (The end the rule writes but for the refusal: A's loss and the fee to B's reserve's note, the rest to A.)
    let mine = x.a_margin + row.gain;
    let fee = rate_down(row.wa.max(row.wb), x.t.liq_fee_bps).min(mine.max(0));
    let mut c = (-row.gain).max(0).min(x.a_margin) + fee;
    let mut due = x.a_margin - c;
    if due < PAY_MIN {
        c += due;
        due = 0;
    }
    let note = EitherNote { sid: on.sid_of(SIDE_B), root: x.legs_root(), side: SIDE_B, payee: NONE, key: x.a_key, asked: 0 };
    let outs = on.end_outs(&EitherEnd { note, note_value: BEHIND_LEAST + c, due: (due >= PAY_MIN).then_some((x.a_key, due)), fee });
    let l = x.legs[0];
    let units = kpf_protocol::reserve::units_of(&l);
    for (u, sc, right) in [(units, l.scale, false), (2, l.scale, true), (units, 1_000_000_000, true)] {
        let tk = PosWithdraw { side: SIDE_A, amount: fee, rows: rows.clone(), skip: 1, leave: Some((Head { scale: sc, ..Head::of(&l) }, u)) };
        let st = Statement { position: on.hash(), dispute_period: x.dispute_period, max_delay: x.t.late_daa, kind: KIND_POSITION_LIQUIDATE, t0: T0, arg: tk.arg(), outs, bond: pos.s.bond_of_end(KIND_POSITION_LIQUIDATE, SIDE_A, SIDE_B, 0, &xk(&w.b)), stater_key: xk(&w.b), held };
        let what = format!("units {u} at a scale of {sc}");
        assert_eq!(pos.s.state_refusal(st.kind, T0, &tk, &st.outs, SIDE_B, 0, &st.stater_key, held, None), None, "{what}: the model of KpfBiStateBehind takes it");
        ok(&w, &format!("{what}: taken"), &state_249(&w, &pos, "KpfBiStateBehind", &st, &tk, SIDE_B, 0));
        assert_eq!(on.end_judged(st.kind, &tk, &st.stater_key, &st.outs, held), Some(right), "{what}: the end as the script reads the units and the scale said");
        let q = disputed(&w, &st, (held + st.bond) as u64, 0);
        for verdict in [true, false] {
            let fa = coin(&w.d, w.k());
            let (b, _) = eb::answer_close_behind(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerCloseBehind"), xk(&w.d), w.payer(&w.d, &fa), Some(verdict)).expect("built");
            assert_eq!(refused(&w, &b).is_empty(), verdict == right, "{what}: point 0 answered {verdict} at the engine");
        }
    }
}

/// IR26-4 (medium) on the model and at the engine: B behind R, A long 10 of M0 at 10 and 5 of M1 at 20. B's liquidation
/// of A at 9.00 and 18, its trace written again as three rows: a row made of a leg of B's own (price 2^62), then the
/// two rows of the trace. `KpfBiStateLegsBehind` takes it (a liquidation's note reads no row). Before, the end read the
/// legs' deepest step before its count (leg 1's at row 1's price, 9 x 2^62) and failed both verdicts, so its dispute
/// lapsed. Now `KpfBiAnswerCloseLegsBehind` checks the count before the legs: WRONG at point 0, in the model and at the
/// engine.
#[test]
fn ir26_4_a_trace_of_more_rows_than_legs_is_wrong_at_point_0() {
    let w = world();
    let pos = behind_pos(&w, &[Spec { market: 0, way: 1, n: 10 * SC, x: P10 }, Spec { market: 1, way: 1, n: 5 * SC, x: 2 * P10 }]);
    let f = coin(&w.b, w.k());
    let (b, st, tk, e) = eb::end_behind_at(&w.lib, &pos, &w.script("KpfBiStateLegsBehind"), KIND_POSITION_LIQUIDATE, SIDE_A, &[900_000_000, 1_800_000_000], T0, w.payer(&w.b, &f)).expect("B's liquidation of A");
    ok(&w, "B's liquidation of two legs", &b);
    let rows = vec![row_made_up(&w, &Row::ZERO), tk.rows[0], tk.rows[1]];
    let t2 = PosWithdraw { rows, ..tk.clone() };
    let s2 = Statement { arg: t2.arg(), ..st };
    ok(&w, "three rows: taken", &state_249(&w, &pos, "KpfBiStateLegsBehind", &s2, &t2, e.note.side, e.note.asked));
    let on = pos.s.bound_by(KIND_POSITION_LIQUIDATE, SIDE_A, T0, &st.stater_key);
    assert!(worth_checked(10 * SC - 1, 1 << 62, SC).is_none(), "leg 1's deepest step at row 1's price passes 64 bits");
    assert!(!on.close_end_fails(s2.kind, &t2, &s2.stater_key, &s2.outs, s2.held), "the count is checked before the legs: no deepest step is read");
    assert_eq!(on.end_judged(s2.kind, &t2, &s2.stater_key, &s2.outs, s2.held), Some(false), "its end is WRONG");
    let own: Vec<i64> = t2.rows.iter().map(|r| r.a).collect();
    assert_eq!(on.wrong_point_at(s2.kind, &t2, &s2.stater_key, &s2.outs, s2.held, &own, T0), Some(0), "judged at point 0, at its own prices");
    point_0_wrong_249(&w, &on, &s2, &t2, "three rows of two legs");
}
