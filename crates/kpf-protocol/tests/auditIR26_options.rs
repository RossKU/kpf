//! Reviews IR24 to IR26, joined to the option forms (docs/DESIGN-OPTIONS.md, "As built, reviews IR24 to IR26 on the
//! option forms", decisions 70 to 75): the option ends and their companions read no number of a trace not the
//! position's, the model counts as the scripts count (the engine's arithmetic, never a panic), and a step's scale is held
//! at the statement. At the engine, in the library of the live forms (79 names); every transaction is the builders'.
//!
//! - `ir26_options_the_sweep_of_ends` (decisions 70 and 71): the tool's statements on a position of one leg (P183-O: B's
//!   withdrawal at 9, A's line written, B's step at 11.1, the whole at 11.45, A's close at the day) and of two (the
//!   covered call: P's withdrawal at 10, P's step at 8.5, P's close at the day), each with every value at the edges of 64
//!   bits at each number of its trace and its amount: the model's verdict of point 0 (`end_judged`) is the engine's,
//!   both ways, and none where the end or its companion fails whatever verdict it is given; never a panic.
//! - `ir25_1_an_option_trace_not_the_positions` (decision 71): a trace whose last row is made of a leg of the stater's
//!   own (price 2^62, a gain of 2^63 - 2): WRONG at point 0, taken; RIGHT refused. Before, the end and the companion
//!   failed on its numbers, and the only row was one its stater alone opens.
//! - `ir26_4_an_option_trace_of_another_count` (decisions 72 and 75): a trace of a row more than the position's legs, of
//!   one leg and of two: WRONG at point 0 beside the companion of the position's legs, taken; its row named by the chain
//!   check, opened by its own chain and answered WRONG, taken. Before, every companion failed on it (point 0 answered by
//!   neither verdict) and a row was opened by its place.
//! - `ir24_1_an_option_step_said_past_the_scale` (decision 74): `KpfBiStateOption` takes a step whose scale said is
//!   `SCALE_MAX` and refuses it at `SCALE_MAX` + 1 and a cut below nothing (the outputs the same: taken before).

#![allow(dead_code)]

use std::cell::RefCell;
use std::collections::BTreeMap;

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral::{Bilateral, BilateralOrder, BilateralTerms, By};
use kpf_protocol::bilateral_build::{self as tb};
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::cross::{XLeg, XTerms};
use kpf_protocol::either_build as eb;
use kpf_protocol::option_build::{self as ob, Merged};
use kpf_protocol::option_stmt::{self as os, close_end, close_outs, risk_head, withdraw_end, RiskHead, KIND_LIQUIDATE, KIND_WITHDRAW};
use kpf_protocol::options::{next_day_of, option_match, Leg, OptionBilateral, Series, CALL, DAY_DAA};
use kpf_protocol::oracle_build::{OBuilt, OLive, OSigned};
use kpf_protocol::thin::{Out, Outs, Pointed, PosWithdraw, Row, Statement};
use kpf_protocol::thin_build::{LibScript, Payer};
use kpf_protocol::tx::{KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
const CID: [u8; 32] = [0x63; 32];
const OID: [u8; 32] = [0x62; 32];
const LANDED: u64 = 6_000;
const T0: i64 = 8_000;
const EDGES: [i64; 8] = [0, 1, -1, 1_000_000_000, i64::MAX / 2, i64::MAX, -i64::MAX, i64::MAX / 10_000 + 1];

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x3f;
    TransactionOutpoint { transaction_id: TransactionId::from_bytes(b), index: 0 }
}

struct W {
    p: Keypair,
    q: Keypair,
    c: Keypair,
    f: Keypair,
    keys: KeySet,
    lib: [u8; 32],
    scripts: Vec<LibScript>,
    market: CMarket,
    sizes: RefCell<BTreeMap<String, (u64, u64, u64)>>,
    n: RefCell<u32>,
}

impl W {
    fn script(&self, name: &str) -> LibScript {
        self.scripts.iter().find(|s| s.s == name).cloned().unwrap_or_else(|| panic!("{name} is not in the library"))
    }
    fn k(&self) -> u32 {
        let mut n = self.n.borrow_mut();
        *n += 7;
        *n
    }
    fn coin(&self, daa: u64) -> Vec<KeyUtxo> {
        vec![KeyUtxo { outpoint: op(10_000 + self.k()), amount: 1_000 * KAS as u64, daa, key: xk(&self.f) }]
    }
    fn payer<'a>(&self, funds: &'a [KeyUtxo]) -> Payer<'a> {
        Payer { funds, change_to: xk(&self.f), rate: MIN_FEE_RATE }
    }
    fn terms(&self) -> BilateralTerms {
        let t = XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 };
        BilateralTerms { t, market: self.market.id(), committee: self.market.committee_id, scale: SC, price_max: self.market.p.price_max, dispute_period: 600, bond_bps: 1_000 }
    }
    fn day(&self) -> i64 {
        next_day_of(&self.market.id(), 10_000, DAY_DAA)
    }
    fn takes(&self, b: &OBuilt) -> bool {
        let sg = b.sign(&self.keys).expect("signed");
        kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok()
    }
    fn ok(&self, what: &str, b: &OBuilt) -> OSigned {
        let sg = b.sign(&self.keys).unwrap_or_else(|e| panic!("{what}: the builder: {e}"));
        let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
        assert!(v.is_ok(), "{what}: refused at {:?}: {:?}", (0..sg.tx.inputs.len()).filter(|i| !v.input_ok(*i)).collect::<Vec<_>>(), v.errors());
        self.sizes.borrow_mut().insert(what.to_string(), (sg.mass.size, sg.mass.compute, sg.mass.storage));
        sg
    }
    fn refused(&self, what: &str, b: &OBuilt) {
        assert!(!self.takes(b), "{what}: ACCEPTED");
    }
}

impl Drop for W {
    fn drop(&mut self) {
        println!("the transactions' (size, compute mass, storage mass): {:?}", self.sizes.borrow());
    }
}

fn world() -> W {
    let (p, q, c, f) = (kp(1), kp(2), kp(3), kp(9));
    let mut keys = KeySet::new();
    for k in [&p, &q, &c, &f] {
        keys.add_keypair(*k);
    }
    let market = CMarket::testnet(Hash::from_bytes(CID).as_bytes(), [0xc0; 32]);
    let funds = vec![KeyUtxo { outpoint: op(1), amount: 2_000 * KAS as u64, daa: LANDED, key: xk(&f) }];
    let (g, lib) = eb::either_lib_genesis(1, 11 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = eb::either_lib_scripts(&gs.tx, LANDED);
    assert!(tb::lib_has_option(&scripts) && tb::lib_has_option_legs(&scripts), "the library holds the seven of options and the four of O2");
    W { p, q, c, f, keys, lib, scripts, market, sizes: RefCell::new(BTreeMap::new()), n: RefCell::new(100) }
}

fn order(tpl: [u8; 32], owner: &Keypair, way: i64, units: i64, limit: i64, margin: i64, cap: i64, n: u8) -> BilateralOrder {
    BilateralOrder { tpl, owner: xk(owner), direction: way, left: units, price: limit, margin, tip: 0, counter_margin: 0, margin_cap: cap, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [n; 8] }
}

/// P183-O as the match writes it: P (side A) holds 10 calls at K 10, x 0.5, from Q; P at 0.2 KAS and Q at 15.
fn p183o(w: &W) -> OLive<OptionBilateral> {
    let s = Series { terms: w.terms(), code: CALL, strike: 10 * KAS, day: w.day() };
    let (n, x) = (10 * SC, KAS / 2);
    let l = order(s.hash(), &w.p, 1, n, x, 520_000_000, 1_500, 1);
    let r = order(s.hash(), &w.q, 2, n, x, 10 * KAS, 0, 2);
    let m = option_match(&s, &l, l.value(), &r, r.value(), n, x, [LANDED as i64; 2]).expect("the match");
    OLive { s: m.position.clone(), value: m.position.pot() as u64, id: Some(Hash::from_bytes(OID)), op: op(w.k()), daa: LANDED }
}

fn nth<T>(sg: &OSigned, i: usize, s: T, daa: u64) -> OLive<T> {
    let o = &sg.tx.outputs[i];
    OLive { s, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: i as u32 }, daa }
}

/// The covered call (3.4): P long 10 futures at 10 against Q with `pm` and 10 KAS; Q holding 10 calls at 11 (x 0.5)
/// written by P, Q bringing 5.2 and P 10; merged by nobody, the futures position first: two legs.
fn covered_call(w: &W, pm: i64) -> OLive<OptionBilateral> {
    let t = w.terms();
    let leg = XLeg { market: t.market, committee: t.committee, scale: SC, price_max: t.price_max, size: 10 * SC, dir: 1, entry: 10 * KAS };
    let x = Bilateral { t: t.t, legs: vec![leg], a_key: xk(&w.p), b_key: xk(&w.q), a_margin: pm, b_margin: 10 * KAS, cooldown: 0, dispute_period: 600, bond_bps: 1_000, a_counter_margin: 0, b_counter_margin: 0, birth: [[1; 8], [2; 8]], count: 1, a_cooldown: 0, b_cooldown: 0, fees: vec![] };
    let fo = OptionBilateral::of_futures(&x).expect("a futures position");
    let f = OLive { s: fo, value: x.pot() as u64, id: Some(Hash::from_bytes(OID)), op: op(w.k()), daa: LANDED };
    let s = Series { terms: t, code: CALL, strike: 11 * KAS, day: w.day() };
    let (n, xp) = (10 * SC, KAS / 2);
    let l = order(s.hash(), &w.q, 1, n, xp, 520_000_000, 1_500, 1);
    let r = order(s.hash(), &w.p, 2, n, xp, 10 * KAS, 1_500, 2);
    let m = option_match(&s, &l, l.value(), &r, r.value(), n, xp, [LANDED as i64; 2]).expect("the match");
    let o = OLive { s: m.position.clone(), value: m.position.pot() as u64, id: Some(Hash::from_bytes(OID)), op: op(w.k()), daa: LANDED };
    let coin = w.coin(ob::option_merge_coin_time(&f, &o, By::Nobody).max(LANDED as i64 + 1_000) as u64);
    let (b, out) = ob::option_merge_tx(&w.lib, &Merged { live: &f, marked: false }, &Merged { live: &o, marked: true }, &w.script("KpfBiMergeOption"), By::Nobody, w.payer(&coin)).expect("the merge");
    let sg = w.ok("the covered call merged", &b);
    let daa = (f.daa.max(o.daa) + 1_100).max(out.x.cooldown as u64);
    nth(&sg, 0, out, daa)
}

/// A statement of `kind` with `tk` said, its outputs as its end computes them where its rules but the forged one held:
/// what a forger states (`auditO1_statements`).
fn forged(pos: &OptionBilateral, kind: i64, tk: &PosWithdraw, t0: i64, held: i64, stater: [u8; 32]) -> Statement {
    let bound = pos.bound_by(kind, tk.side, t0, &stater);
    let real = risk_head(&bound, kind, t0, &tk.said()).expect("a head");
    let lax = RiskHead { lsq: if kind == KIND_LIQUIDATE { i64::MAX } else { 0 }, lsn: 0, loq: 0, lon: 0, ws: 0, csu: 0, csv: i64::MAX, cou: 0, found: 0, fine: 1 };
    let outs = if kind == KIND_WITHDRAW || os::is_step(kind, tk) {
        let csv = if os::is_step(kind, tk) { i64::MAX } else { 0 };
        let lax = RiskHead { csu: real.csu.min(0), csv, cou: real.cou, ..lax };
        withdraw_end(&bound, kind, t0, tk, &stater, held, &lax, None).expect("the forged outputs").0
    } else {
        let e = close_end(&bound, kind, tk, &stater, held, &lax).expect("the forged end");
        close_outs(&bound, tk.side, e, &stater, None).expect("its entries")
    };
    let who = if kind == KIND_LIQUIDATE { 3 - tk.side } else { tk.side };
    Statement { position: bound.hash(), dispute_period: pos.x.dispute_period, max_delay: pos.x.t.late_daa, kind, t0, arg: tk.arg(), outs, bond: pos.bond_of(who), stater_key: stater, held }
}

/// The statement `st` on `pos` as its object (not stated: its end is what is held here, whatever `KpfBiStateOption`
/// takes), landed at its time and 10, disputed at `point` by C: the disputed object.
fn disputed(w: &W, pos: &OLive<OptionBilateral>, st: &Statement, point: i64) -> OLive<Pointed> {
    let live = OLive { s: *st, value: pos.value + st.bond as u64, id: pos.id, op: op(w.k()), daa: st.t0 as u64 + 10 };
    let f = w.coin(st.t0 as u64);
    let (bd, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.c), point, w.payer(&f)).expect("the dispute");
    let sgd = w.ok("a point disputed", &bd);
    nth(&sgd, 0, q, st.t0 as u64 + 20)
}

/// Point 0 of `q` answered `v` beside the companion of the position's legs (its head the model's, or nothing where the
/// model has none): whether the engine takes it.
fn end_taken(w: &W, q: &OLive<Pointed>, on: &OptionBilateral, tk: &PosWithdraw, v: bool) -> bool {
    let (end, risk) = ob::end_names(q.s.st.kind, tk, on);
    let hd = risk_head(on, q.s.st.kind, q.s.st.t0, &tk.said()).unwrap_or_default();
    let f = w.coin(q.s.st.t0 as u64);
    let (b, _) = ob::option_answer_end(&w.lib, q, on, tk, &w.script(end), &w.script(risk), xk(&w.c), w.payer(&f), Some(v), Some(hd)).expect("the answer built");
    w.takes(&b)
}

/// The model's verdict of point 0 held to the engine: taken for it, refused the other way; neither where it has none.
fn held_to_engine(w: &W, pos: &OLive<OptionBilateral>, on: &OptionBilateral, st: &Statement, tk: &PosWithdraw, what: &str) -> Option<bool> {
    let verdict = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| os::end_judged(on, st.kind, st.t0, tk, &st.stater_key, &st.outs, st.held))).unwrap_or_else(|_| panic!("{what}: the model panicked"));
    let q = disputed(w, pos, st, 0);
    let (yes, no) = (end_taken(w, &q, on, tk, true), end_taken(w, &q, on, tk, false));
    match verdict {
        Some(r) => assert_eq!((yes, no), (r, !r), "{what}: the model's verdict {r} taken at the engine, the other refused"),
        None => assert!(!yes && !no, "{what}: no verdict in the model, neither taken at the engine"),
    }
    verdict
}

/// Decision 70 (reviews IR24-1 and IR26-1, joined to the options): the tool's statements on a position of one leg and of
/// two, each with every value of `EDGES` at each number of its trace (the last row's gain, notionals, what each side keeps
/// whole and price, the first row's price) and its amount: the model's verdict of point 0 is the engine's, none where
/// the end or the companion fails whatever verdict it is given, and the model never panics.
#[test]
fn ir26_options_the_sweep_of_ends() {
    let w = world();
    let one = p183o(&w);
    let held = one.value as i64;
    let d = w.day();
    let x = &one.s;
    let mut bases: Vec<(OLive<OptionBilateral>, os::Stated, &str)> = vec![
        (one.clone(), x.take(2, 975_000_000, &[9 * KAS], T0, held, (0, 0), None).expect("Q's 9.75 at 9"), "Q's withdrawal at 9"),
        (one.clone(), x.take(1, 0, &[9 * KAS], T0, held, (0, 0), Some(1)).expect("P's line"), "P's line written"),
        (one.clone(), x.step(2, 1, &[1_110_000_000], T0, held).expect("Q's step"), "Q's step at 11.1"),
        (one.clone(), x.liquidate(2, &[1_145_000_000], T0, held).expect("the whole"), "the whole at 11.45"),
        (one.clone(), x.close(1, &[11 * KAS], d, held).expect("P's close at the day"), "P's close at the day"),
    ];
    let two = covered_call(&w, 10 * KAS);
    let y = &two.s;
    let p10 = 10 * KAS;
    bases.push((two.clone(), y.take(1, y.take_max(1, &[p10, p10], T0), &[p10, p10], T0, two.value as i64, (0, 0), None).expect("P's withdrawal at 10"), "P's withdrawal at 10, two legs"));
    bases.push((two.clone(), y.close(1, &[12 * KAS, 12 * KAS], d, two.value as i64).expect("P's close at the day"), "P's close at the day, two legs"));
    let low = covered_call(&w, KAS);
    bases.push((low.clone(), low.s.liq_or_step(1, &[850_000_000, 850_000_000], T0, low.value as i64).expect("the tool").expect("a step"), "P's step at 8.5, two legs"));
    let (mut n, mut right, mut dead) = (0, 0, 0);
    for (pos, s, what) in &bases {
        let on = pos.s.bound_by(s.st.kind, s.tk.side, s.st.t0, &s.st.stater_key);
        assert_eq!(held_to_engine(&w, pos, &on, &s.st, &s.tk, what), Some(true), "{what}: the tool's statement RIGHT");
        for v in EDGES {
            for place in 0..8 {
                let mut tk = s.tk.clone();
                let last = tk.rows.len() - 1;
                match place {
                    0 => tk.rows[last].gain = v,
                    1 => tk.rows[last].wa = v,
                    2 => tk.rows[last].wb = v,
                    3 => tk.rows[last].ea = v,
                    4 => tk.rows[last].eb = v,
                    5 => tk.rows[last].a = v,
                    6 => tk.rows[0].a = v,
                    _ => tk.amount = v,
                }
                let st = Statement { arg: tk.arg(), ..s.st };
                match held_to_engine(&w, pos, &on, &st, &tk, &format!("{what}: {v} at {place}")) {
                    Some(r) => right += r as usize,
                    None => dead += 1,
                }
                n += 1;
            }
        }
    }
    println!("{n} option ends judged and held to the engine: {right} RIGHT, {dead} answered by neither verdict, the rest WRONG");
    assert!(dead > 0 && right > 0, "the sweep reaches both a dead end and a right one");
}

/// A row made of a leg of the stater's own making (its market, committee, scale of 10^9, limit 2^63 - 1, one unit at
/// 2^62), after `before`, left out where `skip`.
fn made_up_row(before: &Row, skip: bool, gain: i64) -> Row {
    let l = Leg::futures([0x77; 32], [0x7b; 32], 1_000_000_000, 1_000_000_000, false, 1 << 62).with_limit(i64::MAX);
    Row { gain, ..os::row_after(before, &l, 1 << 62, T0, skip, 0, 0) }
}

/// Decision 71 (review IR25-1, joined to the options): on P183-O, P's whole liquidation of Q whose one row is made of a
/// leg of P's own at 2^62, its one entry the pot to P; and P's withdrawal of nothing whose last row is so made with a
/// gain of 2^63 - 2. Before, the companion (and the withdrawal's end) failed on the row's numbers: point 0 was answered
/// by neither verdict, and its only row was one its stater alone opens. Now neither reads a number of it: WRONG at point
/// 0, taken, RIGHT refused; the model names no row.
#[test]
fn ir25_1_an_option_trace_not_the_positions() {
    let w = world();
    let one = p183o(&w);
    let held = one.value as i64;
    let x = &one.s;
    let pot = Outs::of(&[Out { key: true, to: xk(&w.p), value: held }]).expect("the pot to P");
    let tk = PosWithdraw { side: 2, amount: 0, rows: vec![made_up_row(&Row::ZERO, true, 0)], skip: 1, leave: Some(os::leave_of(&x.legs[0])) };
    let on = x.bound_by(KIND_LIQUIDATE, 2, T0, &xk(&w.p));
    let st = Statement { position: on.hash(), dispute_period: x.x.dispute_period, max_delay: x.x.t.late_daa, kind: KIND_LIQUIDATE, t0: T0, arg: tk.arg(), outs: pot, bond: x.bond_of(1), stater_key: xk(&w.p), held };
    assert_eq!(held_to_engine(&w, &one, &on, &st, &tk, "the whole of a made-up row"), Some(false), "WRONG at point 0");
    assert_eq!(os::wrong_row(&on, KIND_LIQUIDATE, T0, &tk, &xk(&w.p)), None, "no row of it is one the position's chains open");
    assert_eq!(os::row_by_chain(&on, KIND_LIQUIDATE, T0, &tk, &xk(&w.p), 1), None, "its row opened by no chain of the position");

    let tk = PosWithdraw { side: 1, amount: 0, rows: vec![made_up_row(&Row::ZERO, false, i64::MAX - 1)], skip: 0, leave: None };
    let on = x.bound_by(KIND_WITHDRAW, 1, T0, &xk(&w.p));
    let st = Statement { position: on.hash(), dispute_period: x.x.dispute_period, max_delay: x.x.t.late_daa, kind: KIND_WITHDRAW, t0: T0, arg: tk.arg(), outs: Outs::of(&[Out { key: false, to: on.hash(), value: held }]).expect("an entry"), bond: x.bond_of(1), stater_key: xk(&w.p), held };
    assert_eq!(held_to_engine(&w, &one, &on, &st, &tk, "a withdrawal of a made-up row of 2^63 - 2"), Some(false), "WRONG at point 0");
}

/// Decisions 72 and 75 (review IR26-4, joined to the options): a trace of a row more than the position's legs (a row made
/// of a leg of the stater's own at 2^62 before the tool's own rows). Of one leg, P's close at the day; of two, Q's whole
/// liquidation of P at 7. Before, the companion of one leg took one row or none and that of several legs a row a leg:
/// both failed on it, and point 0 was answered by neither verdict; a row was opened by its place. Now point 0 is WRONG
/// beside the companion of the position's legs, taken (RIGHT refused); the chain check names the tool's first row, which
/// its own chain opens and answers WRONG (the row before it is not that chain's), taken.
#[test]
fn ir26_4_an_option_trace_of_another_count() {
    let w = world();
    let d = w.day();
    let one = p183o(&w);
    let two = covered_call(&w, KAS);
    let s1 = one.s.close(1, &[11 * KAS], d, one.value as i64).expect("P's close at the day");
    let s2 = two.s.liq_or_step(1, &[7 * KAS, 7 * KAS], T0, two.value as i64).expect("the tool").expect("the whole at 7");
    for (pos, s, what) in [(&one, &s1, "one leg"), (&two, &s2, "two legs")] {
        let mut rows = vec![made_up_row(&Row::ZERO, false, 0)];
        rows.extend(s.tk.rows.iter().copied());
        let tk = PosWithdraw { rows, ..s.tk.clone() };
        let st = Statement { arg: tk.arg(), ..s.st };
        let on = pos.s.bound_by(st.kind, tk.side, st.t0, &st.stater_key);
        assert_eq!(ob::end_names(st.kind, &tk, &on).1, if pos.s.legs.len() == 1 { "KpfBiRiskOption" } else { "KpfBiRiskOptionLegs" }, "{what}: the companion of the position's legs");
        assert_eq!(held_to_engine(&w, pos, &on, &st, &tk, what), Some(false), "{what}: WRONG at point 0");
        assert_eq!(os::chain_wrong(&on, &tk.rows), Some(3), "{what}: the chain check names the tool's first row, its row 2");
        assert_eq!(os::wrong_row(&on, st.kind, st.t0, &tk, &st.stater_key), Some(3), "{what}: and the dead-end rule the same");
        let q = disputed(&w, pos, &st, 3);
        let name = ob::row_answer_name(&on, &tk, 3).expect("opened by its own chain");
        let f = w.coin(st.t0 as u64);
        let (b, v) = ob::option_answer_row(&w.lib, &q, &on, &tk, &w.script(name), xk(&w.c), w.payer(&f), None).expect("its answer built");
        assert!(!v, "{what}: row 2 WRONG");
        w.ok(&format!("{what}: row 2 answered WRONG by {name}"), &b);
    }
}

/// Decision 74 (review IR24-1's STEP fix, joined to the options): Q's step stated by P on P183-O at 9 KAS, cutting one
/// base unit of the call with the scale said `SCALE_MAX` (its piece nothing: the outputs those of a cut worth nothing),
/// is taken by `KpfBiStateOption`; the same statement with the scale said `SCALE_MAX` + 1 (its piece nothing too, the
/// outputs the same) and one that cuts -1 base unit are refused. Before, all three were taken: the end's piece at u - 1
/// read a scale and a cut no row holds.
#[test]
fn ir24_1_an_option_step_said_past_the_scale() {
    let w = world();
    let one = p183o(&w);
    let held = one.value as i64;
    let x = &one.s;
    let smax = kpf_protocol::state::SCALE_MAX;
    let fee = os::FEE_MIN;
    let step = |sc: i64, u: i64| PosWithdraw::of_cut(2, fee, x.trace(&[9 * KAS], T0, 0, (1, u), None), 1, sc, u);
    let tk = step(smax, 1);
    let st = forged(x, KIND_LIQUIDATE, &tk, T0, held, xk(&w.p));
    let f = w.coin(T0 as u64);
    let b = ob::option_state(&w.lib, &one, &w.script("KpfBiStateOption"), &st, &tk.said(), w.payer(&f)).expect("built");
    w.ok("a step of one base unit at the scale SCALE_MAX", &b);
    let tk2 = step(smax + 1, 1);
    let st2 = Statement { arg: tk2.arg(), ..st };
    let f = w.coin(T0 as u64);
    let b = ob::option_state(&w.lib, &one, &w.script("KpfBiStateOption"), &st2, &tk2.said(), w.payer(&f)).expect("built");
    w.refused("a step at the scale SCALE_MAX + 1", &b);
    let tk3 = step(smax, -1);
    let st3 = forged(x, KIND_LIQUIDATE, &tk3, T0, held, xk(&w.p));
    let f = w.coin(T0 as u64);
    let b = ob::option_state(&w.lib, &one, &w.script("KpfBiStateOption"), &st3, &tk3.said(), w.payer(&f)).expect("built");
    w.refused("a step cutting -1 base unit", &b);
}
