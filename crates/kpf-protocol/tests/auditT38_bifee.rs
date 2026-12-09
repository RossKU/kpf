//! Review T38a at the engine: the holding fee on a position with both margins in it (docs/DESIGN-SWITCHES.md, Part B and
//! "As built, Part B"), tried to break. Each test says in its name what it shows. A test that shows a fault asserts the
//! fault as found and says "to turn when corrected" in its documentation.

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_build::{self as tb, bilateral_lib_genesis, bilateral_lib_scripts};
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::blake2b;
use kpf_protocol::cross::{XLeg, XTerms, MARGIN_MAX, SIDE_A, SIDE_B};
use kpf_protocol::oracle_build::{OBuilt, OLive, OSigned};
use kpf_protocol::state::{LONG, SHORT};
use kpf_protocol::thin_build::{hash_spk, Anchor, LibScript, Payer};
use kpf_protocol::tx::{KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
/// 10 KAS a unit.
const P10: i64 = 1_000_000_000;
const LATE: i64 = 100;
const DAY: i64 = 864_000;
const TICK: i64 = 864;

/// A leg's fee `k` on the terms `terms` (one book a market, docs/DESIGN-ONE-BOOK.md: the orders hash the 201 bytes of
/// the terms and each says its fee, the long `k` and the short `-k`, so that whoever rests `k` is written).
#[derive(Clone, Copy, Debug)]
struct LegFee {
    terms: BilateralTerms,
    k: i64,
}

impl LegFee {
    fn hash(&self) -> [u8; 32] {
        self.terms.hash()
    }
}

/// The model's match of two orders with the fee of `ft`, both landed at `from`.
#[allow(clippy::too_many_arguments)]
fn bilateral_match_fee(ft: &LegFee, l: &BilateralOrder, lv: i64, s: &BilateralOrder, sv: i64, n: i64, x: i64, from: i64) -> kpf_protocol::error::Result<BilateralMatched> {
    bilateral_match_at(&ft.terms, l, lv, s, sv, n, x, [from, from])
}

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x6e;
    TransactionOutpoint { transaction_id: TransactionId::from_bytes(b), index: 0 }
}
fn fund_at(key: [u8; 32], n: u32, daa: u64) -> KeyUtxo {
    KeyUtxo { outpoint: op(20_000 + n), amount: 1_000 * KAS as u64, daa, key }
}
fn terms() -> XTerms {
    XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: LATE, quiet_daa: 20 }
}

struct W {
    a: Keypair,
    b: Keypair,
    c: Keypair,
    f: Keypair,
    w: Keypair,
    keys: KeySet,
    lib: [u8; 32],
    scripts: Vec<LibScript>,
    oid: Hash,
    m1: CMarket,
}

fn world() -> W {
    let (a, b, c, f, w) = (kp(1), kp(2), kp(3), kp(9), kp(5));
    let mut keys = KeySet::new();
    for k in [&a, &b, &c, &f, &w] {
        keys.add_keypair(*k);
    }
    let m1 = CMarket::testnet([0x53; 32], [0xc0; 32]);
    let funds = vec![fund_at(xk(&f), 1, 6_000)];
    // (A library of the twenty-eight of a reserve on either side too: 1,375 KAS at 11 KAS a copy.)
    let funds: Vec<kpf_protocol::tx::KeyUtxo> = funds.iter().map(|u| kpf_protocol::tx::KeyUtxo { amount: 2_000 * 100_000_000, ..u.clone() }).collect();
    let (g, lib) = bilateral_lib_genesis(1, 11 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = bilateral_lib_scripts(&gs.tx, 6_000);
    W { a, b, c, f, w, keys, lib, scripts, oid: Hash::from_bytes([0x52; 32]), m1 }
}

impl W {
    fn script(&self, name: &str) -> LibScript {
        self.scripts.iter().find(|s| s.s == name).cloned().unwrap_or_else(|| panic!("{name}"))
    }
    fn payer<'a>(&self, who: &Keypair, funds: &'a [KeyUtxo]) -> Payer<'a> {
        Payer { funds, change_to: xk(who), rate: MIN_FEE_RATE }
    }
    fn tpl(&self) -> BilateralTerms {
        BilateralTerms { t: terms(), market: self.m1.id(), committee: self.m1.committee_id, scale: SC, price_max: self.m1.p.price_max, dispute_period: 600, bond_bps: 1_000 }
    }
    fn ft(&self, k: i64) -> LegFee {
        LegFee { terms: self.tpl(), k }
    }
    /// Two orders of the book `h` (A long, B short), `units` each at `x`, landed at `ld` and `sd`.
    #[allow(clippy::too_many_arguments)]
    fn orders(&self, h: [u8; 32], units: i64, x: i64, lm: i64, sm: i64, ld: u64, sd: u64, n: u32) -> (OLive<BilateralOrder>, OLive<BilateralOrder>) {
        let lo = BilateralOrder { tpl: h, owner: xk(&self.a), direction: LONG, left: units * SC, price: x, margin: lm, tip: KAS / 10, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
        let so = BilateralOrder { owner: xk(&self.b), direction: SHORT, margin: sm, ..lo };
        (OLive { s: lo, value: lo.value() as u64, id: Some(self.oid), op: op(n), daa: ld }, OLive { s: so, value: so.value() as u64, id: Some(self.oid), op: op(n + 1), daa: sd })
    }
    /// The position a match of the fee `k` writes: A long `units` at `x`, 20 KAS a side, counted from `from`.
    fn fee_pos(&self, k: i64, units: i64, x: i64, from: i64) -> Bilateral {
        let f = self.ft(k);
        let (l, s) = self.orders(f.hash(), units, x, 20 * KAS, 20 * KAS, 0, 0, 0);
        let (l, s) = (OLive { s: BilateralOrder { fee: fee_k_of(true, k), ..l.s }, ..l }, OLive { s: BilateralOrder { fee: fee_k_of(false, k), ..s.s }, ..s });
        bilateral_match_fee(&f, &l.s, l.value as i64, &s.s, s.value as i64, units * SC, x, from).expect("the model's match").position
    }
    fn live(&self, x: &Bilateral, held: i64, daa: u64, n: u32) -> OLive<Bilateral> {
        OLive { s: x.clone(), value: held as u64, id: Some(self.oid), op: op(n), daa }
    }
    /// A disputed point of `st` (built by hand: the twins read only the disputed object).
    fn pointed_raw(&self, st: &Statement, point: i64, n: u32) -> OLive<Pointed> {
        let q = Pointed { st: *st, disputer: xk(&self.w), point };
        OLive { value: (st.held + 2 * st.bond) as u64, s: q, id: Some(self.oid), op: op(n), daa: (st.t0 + 20) as u64 }
    }
    fn row_twin(&self, q: &OLive<Pointed>, on: &Bilateral, tk: &PosWithdraw, v: Option<bool>, n: u32) -> (OBuilt, bool) {
        tb::bilateral_answer_row_fee(&self.lib, q, on, tk, 1, &[0; 32], &self.script("KpfBiAnswerRowHoldingFee"), xk(&self.c), self.payer(&self.c, &[fund_at(xk(&self.c), n, 6_000)]), v).expect("a row")
    }
    fn end(&self, q: &OLive<Pointed>, on: &Bilateral, tk: &PosWithdraw, script: &str, v: Option<bool>, n: u32) -> (OBuilt, bool) {
        tb::bilateral_answer_withdraw(&self.lib, q, on, tk, &self.script(script), xk(&self.c), self.payer(&self.c, &[fund_at(xk(&self.c), n, 6_000)]), v).expect("an end")
    }
}

fn nth<T>(sg: &OSigned, i: usize, s: T, daa: u64) -> OLive<T> {
    let o = &sg.tx.outputs[i];
    OLive { s, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: i as u32 }, daa }
}

#[derive(Debug)]
enum No {
    Builder(String),
    Engine(Vec<usize>, Vec<String>),
}

fn run(b: &OBuilt, keys: &KeySet) -> Result<OSigned, No> {
    let sg = b.sign(keys).map_err(|e| No::Builder(e.to_string()))?;
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    if v.is_ok() {
        Ok(sg)
    } else {
        Err(No::Engine((0..sg.tx.inputs.len()).filter(|i| !v.input_ok(*i)).collect(), v.tx_errors.clone()))
    }
}
fn ok(what: &str, b: &OBuilt, keys: &KeySet) -> OSigned {
    run(b, keys).unwrap_or_else(|e| panic!("{what}: {e:?}"))
}
fn refused_at(what: &str, b: &OBuilt, keys: &KeySet, i: usize) {
    match run(b, keys) {
        Err(No::Engine(inputs, tx)) => {
            let other: Vec<&String> = tx.iter().filter(|e| !e.starts_with("mass exceeds block limits")).collect();
            assert!(other.is_empty() && inputs.contains(&i), "{what}: refused, but not by input {i}: {inputs:?} {tx:?}");
        }
        Err(No::Builder(m)) => panic!("{what}: the builder, not the engine, refused it: {m}"),
        Ok(_) => panic!("{what}: ACCEPTED"),
    }
}
/// The push of `d` as a signature script has it.
fn push(d: &[u8]) -> Vec<u8> {
    match d.len() {
        0..=75 => [vec![d.len() as u8], d.to_vec()].concat(),
        76..=255 => [vec![0x4c, d.len() as u8], d.to_vec()].concat(),
        _ => [vec![0x4d], (d.len() as u16).to_le_bytes().to_vec(), d.to_vec()].concat(),
    }
}
/// `b` signed, the push of `from` in input `i`'s signature script made a push of `to`: whether the engine takes input `i`.
fn patched_ok(b: &OBuilt, keys: &KeySet, i: usize, from: &[u8], to: &[u8]) -> bool {
    let mut sg = b.sign(keys).expect("signed");
    let s = sg.tx.inputs[i].signature_script.clone();
    let pf = push(from);
    let at = s.windows(pf.len()).position(|x| x == &pf[..]).expect("the argument's push is in the signature script");
    sg.tx.inputs[i].signature_script = [&s[..at], &push(to)[..], &s[at + pf.len()..]].concat();
    kpf_protocol::verify::verify(&sg.tx, &sg.entries).input_ok(i)
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + (self.next() % ((hi - lo + 1) as u64)) as i64
    }
}

/// A raw statement of `kind` on `x` (the position bound with the stater's time), as it is given.
fn raw_stated(x: &Bilateral, kind: i64, tk: &PosWithdraw, outs: Outs, t0: i64, held: i64, stater_key: [u8; 32]) -> Statement {
    Statement { position: x.bound(kind, tk.side, t0).hash(), dispute_period: x.dispute_period, max_delay: x.t.late_daa, kind, t0, arg: tk.arg(), outs, bond: x.bond_of(stater_of(kind, tk.side)), stater_key, held }
}

/// What the payer of leg 1 holds in its margin.
fn payer_margin(x: &Bilateral) -> i64 {
    if x.fee_of(0).expect("a fee leg").a_pays(&x.legs[0]) {
        x.a_margin
    } else {
        x.b_margin
    }
}

// ============================================================================ 1. N withdrawals against one

/// T38a, money (brief point 1): the clock moved by whole ticks cannot be farmed. Over random fee legs of both signs,
/// either side withdrawing, and 1 to 12 withdrawals at a constant price, what the payer pays over N withdrawals is what
/// one withdrawal at the last time pays, plus less than one sompi a withdrawal (each part of a tick rounded up for the
/// payee), never less; the clock ends where one withdrawal leaves it. Measured: the most a payee gained by splitting.
#[test]
fn t38a_n_withdrawals_against_one_payee_gains_under_a_sompi_each_payer_never_less_model() {
    let w = world();
    let mut r = Rng(0x7_38a_0001);
    let (mut most_gain, mut cases, mut any_gain) = (0i64, 0, 0);
    for _ in 0..600 {
        let k = r.range(1, FEE_K_MAX) * if r.next() % 2 == 0 { 1 } else { -1 };
        let x0 = r.range(P10 / 10, 5 * P10);
        let from = r.range(0, 3_000_000);
        let base = w.fee_pos(k, 1, x0, from);
        let units = r.range(1, 400);
        let l = XLeg { size: units * SC + r.range(0, SC - 1), ..base.legs[0] };
        let x = Bilateral { legs: vec![l], a_margin: MARGIN_MAX / 4, b_margin: MARGIN_MAX / 4, ..base.clone() };
        let side = if r.next() % 2 == 0 { SIDE_A } else { SIDE_B };
        let n = r.range(1, 12) as usize;
        let mut times: Vec<i64> = (0..n).map(|_| from + r.range(-5_000, 900 * DAY)).collect();
        times.sort();
        let mut y = x.clone();
        for t in &times {
            y = y.took_at(side, 0, &y.trace_at(&[l.entry], *t), *t).expect("taken");
        }
        let last = *times.last().unwrap();
        let z = x.took_at(side, 0, &x.trace_at(&[l.entry], last), last).expect("taken once");
        let (split, once) = (payer_margin(&x) - payer_margin(&y), payer_margin(&x) - payer_margin(&z));
        assert!(split >= once, "the payer paid less by splitting: {split} < {once}");
        assert!(split - once <= n as i64, "the payee gained {} sompi by {n} withdrawals", split - once);
        assert_eq!(y.fee_of(0).unwrap().from, z.fee_of(0).unwrap().from, "the clock ends where one withdrawal leaves it");
        let f = x.fee_of(0).unwrap();
        assert_eq!(z.fee_of(0).unwrap().from, f.from + TICK * f.ticks(last));
        most_gain = most_gain.max(split - once);
        any_gain += (split > once) as i32;
        cases += 1;
    }
    println!("T38a-measure: {cases} sequences; the most a payee gained by splitting: {most_gain} sompi; sequences with any gain: {any_gain}");
}

/// T38a, money (brief point 1), at the engine: three withdrawals by the payee of 0.1 KAS each, stated by `KpfBiState`,
/// each row answered RIGHT by `KpfBiAnswerRowHoldingFee` and applied by `KpfStmtApply` on the position the one before
/// wrote; a leg whose day's fee is 182,712 sompi, so that each part of a tick is rounded up. The payer pays at most three
/// sompi more than one withdrawal at the last time would take, and the clock ends at the same whole tick.
#[test]
fn t38a_three_withdrawals_applied_in_a_row_pay_the_fee_once_engine() {
    let w = world();
    let x0 = 1_234_567_891;
    let x = w.fee_pos(37, 4, x0, 6_000);
    let f0 = x.fee_of(0).unwrap();
    let day = f0.day(&x.legs[0]);
    assert!(f0.a_pays(&x.legs[0]) && day % 1_000 != 0, "A pays; a day's fee {day} has a part of a tick");
    let mut pos = w.live(&x, x.pot(), 6_000, 100);
    let times = [1_000_000i64, 2_345_600, 4_400_000];
    for (k, t) in times.iter().enumerate() {
        let n = 110 + 20 * k as u32;
        let (sb, st, tk) = tb::bilateral_withdraw(&w.lib, &pos, &w.script("KpfBiState"), SIDE_B, PAY_MIN, &[x0], *t, w.payer(&w.b, &[fund_at(xk(&w.b), n, 6_000)])).expect("a withdrawal by the payee");
        let s = ok(&format!("withdrawal {k} stated"), &sb, &w.keys);
        let obj = nth(&s, 0, st, (*t + 10) as u64);
        let on = pos.s.bound(KIND_POSITION_WITHDRAW, SIDE_B, *t);
        let q = w.pointed_raw(&st, 1, n + 1);
        let (b, right) = w.row_twin(&q, &on, &tk, None, n + 2);
        assert!(right, "withdrawal {k}: the model's row is right");
        ok(&format!("withdrawal {k}: its row answered right by the twin"), &b, &w.keys);
        refused_at(&format!("withdrawal {k}: its row answered wrong"), &w.row_twin(&q, &on, &tk, Some(false), n + 3).0, &w.keys, 1);
        let ap = ok(&format!("withdrawal {k} applied"), &tb::bilateral_apply(&w.lib, &obj, &w.script("KpfStmtApply"), w.payer(&w.f, &[fund_at(xk(&w.f), n + 4, 6_000)])).expect("applied"), &w.keys);
        let after = on.took_at(SIDE_B, PAY_MIN, &tk.rows, *t).expect("after");
        let at = ap.tx.outputs.iter().position(|o| o.script_public_key == hash_spk(&w.lib, &after.hash())).expect("the position the model writes");
        pos = nth(&ap, at, after, (*t + 700) as u64);
    }
    let last = times[2];
    let once = x.took_at(SIDE_B, PAY_MIN, &x.trace_at(&[x0], last), last).expect("once");
    let (split, one) = (x.a_margin - pos.s.a_margin, x.a_margin - once.a_margin);
    println!("T38a-measure: three withdrawals moved {split} sompi of fee from the payer, one at the last time {one}");
    assert!(split >= one && split - one <= 3, "{split} against {one}");
    assert_eq!(pos.s.fee_of(0).unwrap().from, once.fee_of(0).unwrap().from);
    assert_eq!(pos.s.fee_of(0).unwrap().from, 6_000 + TICK * ((last - 6_000) / TICK), "whole ticks");
}

/// T38a, brief point 6 (the watch's judgment, one of each built): the loop judges a statement by `wrong_point_at` at the
/// statement's time (`bwatch::judged`, the round). A right withdrawal by the payer A after ten days at 50 bps is judged
/// right (not disputed); the same withdrawal with its row fee-blind (the row as at the clock: A's gain the more by the
/// 10 KAS owed and the clock not moved; its end and outputs made to fit it) is judged wrong at its row, and
/// `KpfBiAnswerRowHoldingFee` answers that row WRONG (the other verdict refused). Judged at the clock instead of the
/// statement's time, the lie would pass: the time is what the loop must pass, and does.
#[test]
fn t38a_the_loops_judgment_disputes_a_fee_blind_lie_and_not_a_right_fee_statement_engine() {
    let w = world();
    let x = w.fee_pos(5_000, 20, P10, 6_000);
    let x = Bilateral { a_margin: 40 * KAS, ..x };
    let t0 = 6_000 + 10 * DAY;
    let (st, tk) = x.take(SIDE_A, KAS, &[P10], t0, x.pot()).expect("a right withdrawal by the payer");
    let on = x.bound(KIND_POSITION_WITHDRAW, SIDE_A, t0);
    assert_eq!(on.wrong_point_at(KIND_POSITION_WITHDRAW, &tk, &x.a_key, &st.outs, st.held, &[P10], t0), None, "right: not disputed");
    let owed = x.fee_of(0).unwrap().paid_to(&x.legs[0], t0).0;
    assert_eq!(owed, 10 * KAS);
    let lie = vec![fee_row_after(&Row::ZERO, &x.legs[0], x.fee_of(0).as_ref(), P10, false, 6_000)];
    assert_eq!(lie[0].gain, tk.rows[0].gain + owed, "the lie: A's gain without the fee");
    // (Its end fits: the position after as the lie's row writes it, B's time as it was: EXIT-ONE's (D), which raised it,
    // retired by the statement layout, docs/DESIGN-LAYOUT-W3.md 4.1.)
    let after = on.took_at(SIDE_A, KAS, &lie, 6_000).expect("the lie's position");
    let outs = Outs::of(&[Out { key: false, to: after.hash(), value: x.pot() - KAS }, Out { key: true, to: x.a_key, value: KAS }]).expect("outs");
    let tk_lie = PosWithdraw { rows: lie, ..tk.clone() };
    assert_eq!(on.wrong_point_at(KIND_POSITION_WITHDRAW, &tk_lie, &x.a_key, &outs, x.pot(), &[P10], t0), Some(1), "the lie: its row disputed");
    assert_eq!(on.wrong_point_at(KIND_POSITION_WITHDRAW, &tk_lie, &x.a_key, &outs, x.pot(), &[P10], 6_000), None, "judged at the clock (no fee counted), the lie passes");
    let st_lie = raw_stated(&x, KIND_POSITION_WITHDRAW, &tk_lie, outs, t0, x.pot(), x.a_key);
    let q = w.pointed_raw(&st_lie, 1, 800);
    let (b, right) = w.row_twin(&q, &on, &tk_lie, None, 801);
    assert!(!right);
    ok("the fee-blind row answered wrong", &b, &w.keys);
    refused_at("the fee-blind row answered right", &w.row_twin(&q, &on, &tk_lie, Some(true), 802).0, &w.keys, 1);
}

// ============================================================================ 2. the payer made liquidatable by the fee

/// T38a, money (brief point 1; B.7 row 6 recomputed at the engine): 200 KAS of notional (20 units at 10 KAS), A long and
/// paying, its margin 12 KAS, the line at 4.5 % (9 KAS). At 1 bp a day (0.02 KAS) the 150,000th tick leaves A at the
/// line exactly: a liquidation then is answered WRONG by `KpfBiAnswerClose`; at the next tick (150.001 days) B states it
/// alone and it is RIGHT: since build STEP a step (docs/DESIGN-LAYOUT-W3.md, 2), the least cut of the leg that restores A,
/// its fee the liquidation rate of the cut (0.0196 KAS at the least), answered by `KpfBiAnswerWithdraw`; the whole is
/// refused there. At 50 bps a day (1 KAS) the same at 3,000 and 3,001 ticks. The row is the twin's, answered right both
/// times.
#[test]
fn t38a_liquidation_by_the_fee_at_the_tick_b7_row6_engine() {
    let w = world();
    for (k, ticks) in [(100i64, 150_000i64), (5_000, 3_000)] {
        let base = w.fee_pos(k, 20, P10, 1_000);
        let y = Bilateral { a_margin: 12 * KAS, b_margin: 20 * KAS, ..base.clone() };
        y.check().expect("by hand");
        let f = y.fee_of(0).unwrap();
        assert_eq!(f.day(&y.legs[0]) * 150, if k == 100 { 3 * KAS } else { 150 * KAS }, "a day's fee");
        let at_line = 1_000 + TICK * ticks;
        assert_eq!(at_line % 100, 0);
        let past = at_line + 900;
        let n = 200 + (k / 100) as u32;
        // At the line: the model refuses; the end built by hand (the dues as a liquidation would write them) is WRONG.
        assert!(y.liq(SIDE_A, &[P10], at_line, y.pot()).is_err(), "k {k}: not below at the line");
        let rows = y.trace_without_at(&[P10], 1, at_line);
        assert_eq!(rows[0].gain, -3 * KAS, "k {k}: the fee to the line");
        let l = y.legs[0];
        let leave = Some((kpf_protocol::reserve::Head::of(&l), kpf_protocol::reserve::units_of(&l)));
        let tk = PosWithdraw { side: SIDE_A, amount: KAS, rows, skip: 1, leave };
        let outs = Outs::of(&[Out { key: true, to: y.a_key, value: 8 * KAS }, Out { key: true, to: y.b_key, value: 23 * KAS }, Out { key: true, to: y.b_key, value: KAS }]).expect("outs");
        // (A sompi less of A's margin makes it liquidatable: a step restores it there, and the whole is refused,
        // docs/DESIGN-LAYOUT-W3.md 2.1.)
        let y1 = Bilateral { a_margin: 12 * KAS - 1, ..y.clone() };
        assert!(y1.liq(SIDE_A, &[P10], at_line, y1.pot()).is_err() && y1.whole_refused(SIDE_A, &y1.trace_at(&[P10], at_line)), "a sompi below the line: the whole refused, a step restores");
        let st = raw_stated(&y, KIND_POSITION_LIQUIDATE, &tk, outs, at_line, y.pot(), y.b_key);
        let on = y.bound(KIND_POSITION_LIQUIDATE, SIDE_A, at_line);
        let q0 = w.pointed_raw(&st, 0, n);
        assert!(!w.end(&q0, &on, &tk, "KpfBiAnswerClose", None, n + 1).1);
        ok(&format!("k {k}: a liquidation at the line answered wrong"), &w.end(&q0, &on, &tk, "KpfBiAnswerClose", Some(false), n + 1).0, &w.keys);
        refused_at(&format!("k {k}: a liquidation at the line answered right"), &w.end(&q0, &on, &tk, "KpfBiAnswerClose", Some(true), n + 1).0, &w.keys, 1);
        let q1 = w.pointed_raw(&st, 1, n + 2);
        assert!(w.row_twin(&q1, &on, &tk, None, n + 3).1, "k {k}: the row at the line is right");
        // A tick past: right, by B's key alone: a step, its fee the liquidation rate of the cut to B.
        let (st, tk, e) = y.liq_or_step(SIDE_A, &[P10], past, y.pot()).expect("a tick past the line").expect("below its line");
        assert!(e.is_none() && is_step(st.kind, &tk), "k {k}: a step");
        let rows = y.trace_at(&[P10], past);
        assert_eq!((tk.amount, st.stater_key), (step_fee(tk.cut_worth(), rows[0].wa, 50, STEP_FEE_MIN), y.b_key), "k {k}: the step's fee, the stater");
        let on = y.bound(KIND_POSITION_LIQUIDATE, SIDE_A, past);
        let q0 = w.pointed_raw(&st, 0, n + 4);
        ok(&format!("k {k}: a tick past the line, answered right"), &w.end(&q0, &on, &tk, "KpfBiAnswerWithdraw", None, n + 5).0, &w.keys);
        refused_at(&format!("k {k}: a tick past the line, answered wrong"), &w.end(&q0, &on, &tk, "KpfBiAnswerWithdraw", Some(false), n + 5).0, &w.keys, 1);
        let q1 = w.pointed_raw(&st, 1, n + 6);
        let (b, right) = w.row_twin(&q1, &on, &tk, None, n + 7);
        assert!(right);
        ok(&format!("k {k}: its row"), &b, &w.keys);
        // The payer cannot state it on the payee: B is not below.
        assert!(y.liq(SIDE_B, &[P10], past, y.pot()).is_err(), "k {k}: A liquidates nobody by the fee it pays");
        println!("T38a-measure: k {k}: at {ticks} ticks ({} days) A stands at the line; stepped by B at the next tick, {} units cut, fee {} sompi", ticks / 1_000, tk.cut(), tk.amount);
    }
}

// ============================================================================ 3. the built scripts carry a fee position

/// T38a, brief point 2 ("carried untouched"), at the engine: on a position with a fee leg, `KpfBiDeposit` (an addition),
/// `KpfBiHandOver` (a side to a newcomer), `KpfStmtVoid` (a late statement, the other side's quarter credited into its
/// margin by bytes of the shown position), `KpfOfferPlaceBilateral` and `KpfOfferTakeBilateral` (an offered side taken)
/// each write the position the model writes, its fee leg (fee, clock) and its count's flag untouched; `KpfBiCloseBoth`
/// ends it as both sign. So no act of the payer's moves the clock or drops the fee: what is owed later is the same.
#[test]
fn t38a_built_scripts_carry_a_fee_leg_untouched_engine() {
    let w = world();
    let x = w.fee_pos(-2_500, 4, P10, 6_000);
    let owed_later = |y: &Bilateral| y.fee_of(0).unwrap().paid_to(&y.legs[0], 6_000 + 40 * DAY).0;
    let same = |what: &str, y: &Bilateral| {
        assert_eq!((y.legs.clone(), y.fees.clone(), y.count, y.legs_root()), (x.legs.clone(), x.fees.clone(), x.count, x.legs_root()), "{what}: the fee leg and the flag");
        assert_eq!(owed_later(y), owed_later(&x), "{what}: what is owed later");
    };
    // An addition.
    let pos = w.live(&x, x.pot(), 6_000, 300);
    let (b, next) = tb::bilateral_deposit(&w.lib, &pos, &w.script("KpfBiDeposit"), SIDE_A, KAS, w.payer(&w.f, &[fund_at(xk(&w.f), 301, 6_000)])).expect("an addition");
    let sg = ok("an addition to a fee position", &b, &w.keys);
    assert!(sg.tx.outputs.iter().any(|o| o.script_public_key == hash_spk(&w.lib, &next.hash())));
    same("an addition", &next);
    // A hand-over of A's side to C.
    let (b, next) = tb::bilateral_hand_over(&w.lib, &pos, &w.script("KpfBiHandOver"), SIDE_A, xk(&w.c), 0, w.payer(&w.c, &[fund_at(xk(&w.c), 302, 6_000)])).expect("a hand-over");
    let sg = ok("a hand-over of a fee position", &b, &w.keys);
    assert!(sg.tx.outputs.iter().any(|o| o.script_public_key == hash_spk(&w.lib, &next.hash())));
    same("a hand-over", &next);
    // A late statement voided: B's withdrawal landed 500 DAA after its time (its max delay 100).
    let t0 = 7_000;
    let (sb, st, _) = tb::bilateral_withdraw(&w.lib, &pos, &w.script("KpfBiState"), SIDE_B, PAY_MIN, &[P10], t0, w.payer(&w.b, &[fund_at(xk(&w.b), 303, 6_000)])).expect("stated");
    let s = ok("stated", &sb, &w.keys);
    let obj = nth(&s, 0, st, (t0 + 500) as u64);
    let on = x.bound(KIND_POSITION_WITHDRAW, SIDE_B, t0);
    let vb = tb::bilateral_void(&w.lib, &obj, &on, &w.script("KpfStmtVoid"), xk(&w.w), w.payer(&w.w, &[fund_at(xk(&w.w), 304, 6_000)])).expect("voided");
    let sg = ok("a late statement on a fee position voided", &vb, &w.keys);
    let back = on.voided(&st, (t0 + 500) as u64);
    assert!(back.a_margin > x.a_margin, "A credited");
    assert!(sg.tx.outputs.iter().any(|o| o.script_public_key == hash_spk(&w.lib, &back.hash())), "the position the model writes again");
    same("a late void", &back);
    // An offered side placed and taken by C.
    let o = x.offered(SIDE_A, 3 * KAS, KAS, [0; 32], 9_000_000).expect("offered");
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(305), daa: 6_000 };
    let pb = tb::bilateral_offer_place(&w.lib, &anchor, &w.script("KpfOfferPlaceBilateral"), &o, o.least() as u64, w.payer(&w.a, &[fund_at(xk(&w.a), 306, 6_000)])).expect("placed");
    ok("an offer of a fee position's side", &pb, &w.keys);
    let note = OLive { s: o, value: o.least() as u64, id: Some(w.oid), op: op(307), daa: 6_000 };
    let (tb_, next) = tb::bilateral_offer_take(&w.lib, &pos, &note, &w.script("KpfOfferTakeBilateral"), xk(&w.c), 0, w.payer(&w.c, &[fund_at(xk(&w.c), 308, 6_300)])).expect("taken");
    let sg = ok("a fee position's side taken", &tb_, &w.keys);
    assert!(sg.tx.outputs.iter().any(|o| o.script_public_key == hash_spk(&w.lib, &next.hash())));
    assert_eq!(next.a_key, xk(&w.c));
    same("a taking", &next);
    // Closed by both: what both sign.
    let cb = tb::bilateral_close_both(&w.lib, &pos, &w.script("KpfBiCloseBoth"), x.a_margin, x.b_margin, w.payer(&w.f, &[fund_at(xk(&w.f), 309, 6_000)])).expect("closed by both");
    ok("a fee position closed by both", &cb, &w.keys);
}

// ============================================================================ 4. an order of no fee and one of a fee

/// T38a, brief point 2, turned by one book a market (docs/DESIGN-ONE-BOOK.md): an order of no fee and one of a fee of the
/// same terms meet on one book, the resting order's fee written. The long of no fee rests and the short, willing to pay 1
/// bp, crosses: a position of no fee. The short rests paying 1 bp and the long of no fee crosses (it pays nothing and may
/// be paid): the short pays 1 bp. A sender's position of no fee where the resting order pays one is refused.
#[test]
fn t38a_an_order_of_no_fee_and_one_of_a_fee_meet_on_one_book_engine() {
    let w = world();
    let t = w.tpl();
    let (l, s) = w.orders(t.hash(), 10, P10, 20 * KAS, 20 * KAS, 6_000, 6_100, 400);
    let s = OLive { s: BilateralOrder { fee: 100, ..s.s }, ..s };
    let (b, m) = tb::bilateral_match(&w.lib, &t, &l, &s, &w.script("KpfOrderMatch"), 4 * SC, P10, w.payer(&w.f, &[fund_at(xk(&w.f), 404, 6_000)])).expect("built");
    ok("the long of no fee resting, the short willing to pay crossing", &b, &w.keys);
    assert!(!m.position.has_fee() && !m.position.flagged(), "the resting long asked no fee");
    let (l, s) = (OLive { daa: 6_100, ..l }, OLive { daa: 6_000, ..s });
    let (b, m) = tb::bilateral_match(&w.lib, &t, &l, &s, &w.script("KpfOrderMatch"), 4 * SC, P10, w.payer(&w.f, &[fund_at(xk(&w.f), 405, 6_000)])).expect("built");
    ok("the short paying 1 bp resting, the long of no fee crossing", &b, &w.keys);
    assert_eq!(m.position.fee_of(0).map(|f| f.fee), Some(unit_fee(P10, -100).unwrap()), "the short pays the 1 bp it said");
    let mut none = bilateral_match(&t, &BilateralOrder { fee: 0, ..l.s }, l.value as i64, &BilateralOrder { fee: 0, ..s.s }, s.value as i64, 4 * SC, P10).expect("the model of no fee");
    none.position = none.position.stamped(match_stamp(l.daa, s.daa));
    let mut none = none.born([l.s.seed, s.s.seed], [l.daa as i64, s.daa as i64]);
    if let BilateralRest::Order(o, _) = &mut none.short {
        o.fee = 100;
    }
    let b = tb::bilateral_match_as(&w.lib, &t.bytes(), &l, &s, &w.script("KpfOrderMatch"), 4 * SC, P10, &none, w.payer(&w.f, &[fund_at(xk(&w.f), 406, 6_000)])).expect("built");
    refused_at("a position of no fee where the resting short pays 1 bp", &b, &w.keys, 2);
}

// ============================================================================ 5. the row's twin at its bounds

/// T38a-3, brief point 3, at the engine. Corrected: the row's twin holds a fee leg's entry above zero and within its
/// limit, and the limit at most `MARGIN_MAX` (the model's `fee_leg_ok` the same). Found: a fee leg of 4 units whose
/// entry is 2^62 (a leg no script writes, but a statement nobody disputed can write a second chain of) overflowed
/// `quoteAt` at the entry, and the twin took neither verdict on its row; a leg of no whole unit at a limit of
/// `i64::MAX` and a fee of that over 200 passed every bound and its 10^6 ticks overflowed. Now each row is wrong: the
/// twin takes the wrong verdict and refuses the right one. The controls: the same rows of a leg whose entry is the
/// limit, and of a limit of `MARGIN_MAX`, get exactly one verdict.
#[test]
fn t38a_3_row_twin_leg_entry_or_limit_out_of_bounds_takes_no_verdict_engine() {
    let w = world();
    let y = w.fee_pos(100, 4, P10, 1_000);
    let (l, f) = (y.legs[0], y.fee_of(0).unwrap());
    let verdicts = |bad: XLeg, bf: HoldingFee, t0: i64, n: u32| -> (bool, bool) {
        let g = blake2b(&[&[0u8; 32][..], &fee_leg_bytes(&bad, Some(&bf))].concat());
        let rows = vec![Row { a: P10, g, ..Row::ZERO }];
        let tk = PosWithdraw { side: SIDE_A, amount: KAS, rows, skip: 0, leave: None };
        let outs = Outs::of(&[Out { key: false, to: [1; 32], value: y.pot() - KAS }, Out { key: true, to: y.a_key, value: KAS }]).expect("outs");
        let st = raw_stated(&y, KIND_POSITION_WITHDRAW, &tk, outs, t0, y.pot(), y.a_key);
        let on = y.bound(KIND_POSITION_WITHDRAW, SIDE_A, t0);
        let q = w.pointed_raw(&st, 1, n);
        // (Built with the leg the position holds, which does not open this row; its 129 bytes then shown as `bad`'s.)
        let (from, to) = (fee_leg_bytes(&l, Some(&f)), fee_leg_bytes(&bad, Some(&bf)));
        let right = patched_ok(&w.row_twin(&q, &on, &tk, Some(true), n + 1).0, &w.keys, 1, &from, &to);
        let wrong = patched_ok(&w.row_twin(&q, &on, &tk, Some(false), n + 2).0, &w.keys, 1, &from, &to);
        (right, wrong)
    };
    let t0 = 1_000 + 3 * DAY;
    let control = verdicts(XLeg { entry: l.price_max, ..l }, f, t0, 500);
    assert!(control.0 != control.1, "the control: exactly one verdict ({control:?})");
    let found = verdicts(XLeg { entry: 1 << 62, ..l }, f, t0, 510);
    println!("T38a-3: a fee leg with its entry at 2^62: right taken {}, wrong taken {}", found.0, found.1);
    assert_eq!(found, (false, true), "corrected: the row wrong, the right verdict refused");
    assert!(!fee_leg_ok(&XLeg { entry: 1 << 62, ..l }, &f), "the model's bounds refuse an entry above the limit");
    // The limit's top: 10^6 ticks of a fee of the limit over 200, no whole unit.
    let far = TICK * FEE_TICKS_MAX;
    let edge = |pm: i64| (XLeg { price_max: pm, size: SC - 1, ..l }, HoldingFee { fee: pm / 200, from: 0 });
    let (el, ef) = edge(MARGIN_MAX);
    let control = verdicts(el, ef, far, 520);
    assert!(control.0 != control.1, "the control at MARGIN_MAX: exactly one verdict ({control:?})");
    let (bl, bf) = edge(i64::MAX);
    assert!(!fee_leg_ok(&bl, &bf), "the model's bounds refuse a limit above MARGIN_MAX");
    let found = verdicts(bl, bf, far, 530);
    println!("T38a-3: a fee leg at a limit of i64::MAX: right taken {}, wrong taken {}", found.0, found.1);
    assert_eq!(found, (false, true), "corrected: the row wrong, the right verdict refused");
}

/// T38a, departure 3 checked at the engine (no fault): a fee leg at the far edge of the bounds, a limit of `MARGIN_MAX`,
/// a scale of 10^9 and 10^9 - 1 of size (no whole unit), the fee the limit over 200, from its entry at the limit to a
/// price of one sompi over 10^6 ticks with A paying: A's gain is about -6.92 x 10^18, within 64 bits. The twin answers
/// the row RIGHT, and `KpfBiAnswerWithdraw` gives the end its verdict (B's withdrawal is wrong: A is under water) with
/// no overflow: the other verdict is refused, not failed by both.
#[test]
fn t38a_departure3_far_edge_of_a_fee_legs_bounds_no_overflow_engine() {
    let w = world();
    let base = w.fee_pos(100, 4, P10, 1_000);
    let l = XLeg { price_max: MARGIN_MAX, scale: 1_000_000_000, size: 999_999_999, entry: MARGIN_MAX, dir: LONG, ..base.legs[0] };
    let f = HoldingFee { fee: MARGIN_MAX / 200, from: 0 };
    assert!(fee_leg_ok(&l, &f));
    let y = Bilateral { legs: vec![l], fees: vec![Some(f)], ..base.clone() };
    let t0 = TICK * FEE_TICKS_MAX;
    let rows = y.trace_at(&[1], t0);
    println!("T38a-measure: the far edge: A's gain {} (of {} at most in 64 bits)", rows[0].gain, i64::MAX);
    assert!(rows[0].gain < -6_900_000_000_000_000_000);
    let tk = PosWithdraw { side: SIDE_B, amount: KAS, rows, skip: 0, leave: None };
    let outs = Outs::of(&[Out { key: false, to: [1; 32], value: y.pot() - KAS }, Out { key: true, to: y.b_key, value: KAS }]).expect("outs");
    let st = raw_stated(&y, KIND_POSITION_WITHDRAW, &tk, outs, t0, y.pot(), y.b_key);
    let on = y.bound(KIND_POSITION_WITHDRAW, SIDE_B, t0);
    let q = w.pointed_raw(&st, 1, 600);
    let (b, right) = w.row_twin(&q, &on, &tk, None, 601);
    assert!(right);
    ok("the far edge's row, right", &b, &w.keys);
    refused_at("the far edge's row, wrong", &w.row_twin(&q, &on, &tk, Some(false), 602).0, &w.keys, 1);
    let q0 = w.pointed_raw(&st, 0, 603);
    let (b, right) = w.end(&q0, &on, &tk, "KpfBiAnswerWithdraw", None, 604);
    assert!(!right, "B's withdrawal with A under water");
    ok("the far edge's end, its verdict", &b, &w.keys);
    refused_at("the far edge's end, the other verdict", &w.end(&q0, &on, &tk, "KpfBiAnswerWithdraw", Some(true), 605).0, &w.keys, 1);
}

// ============================================================================ 6. the merge's twin

/// T38a, brief point 5: `KpfBiMergeHoldingFee` writes each leg's fee, clock, size and payer as they were, and nothing
/// else: the merged position with a leg's clock a tick later (the payer's gain), its fee a sompi less, the turned leg's
/// direction left unturned (the other key would pay), its fee's sign turned, or a leg a unit smaller is refused, both
/// keys signing all the same.
#[test]
fn t38a_merge_twin_moves_no_fee_legs_clock_payer_or_size_engine() {
    let w = world();
    let fee1 = w.fee_pos(100, 4, P10, 1_000);
    let fee2 = w.fee_pos(-250, 3, P10 * 11 / 10, 2_000).turned();
    let script = w.script("KpfBiMergeHoldingFee");
    let (l1, l2) = (w.live(&fee1, fee1.pot(), 6_000, 700), w.live(&fee2, fee2.pot(), 6_000, 701));
    let (b, out) = tb::bilateral_merge_fee(&w.lib, &l1, &l2, &script, w.payer(&w.f, &[fund_at(xk(&w.f), 702, 7_000)])).expect("merged");
    ok("two fee positions merged by both keys", &b, &w.keys);
    let set = |i: usize, g: &dyn Fn(&mut XLeg, &mut HoldingFee)| {
        let mut y = out.clone();
        let (mut l, mut f) = (y.legs[i], y.fee_of(i).unwrap());
        g(&mut l, &mut f);
        y.legs[i] = l;
        y.fees[i] = Some(f);
        y
    };
    let forged = [
        ("leg 1's clock a tick later", set(0, &|_, f| f.from += TICK)),
        ("leg 2's clock a tick later", set(1, &|_, f| f.from += TICK)),
        ("leg 1's fee a sompi less", set(0, &|_, f| f.fee -= 1)),
        ("leg 2 left unturned: the other key pays", set(1, &|l, _| l.dir = 3 - l.dir)),
        ("leg 2's fee's sign turned", set(1, &|_, f| f.fee = -f.fee)),
        ("leg 1 a unit smaller", set(0, &|l, _| l.size -= SC)),
    ];
    for (i, (what, y)) in forged.iter().enumerate() {
        let b = tb::bilateral_merge_fee_as(&w.lib, &l1, &l2, &script, y, l1.value + l2.value, 3, w.payer(&w.f, &[fund_at(xk(&w.f), 710 + i as u32, 7_000)])).expect("built");
        refused_at(what, &b, &w.keys, 2);
    }
}
