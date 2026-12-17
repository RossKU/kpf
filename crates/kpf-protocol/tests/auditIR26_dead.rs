//! Review IR26 (docs/audit/REVIEW-IR26-dead-ends.md): a close's end past 64 bits applied unjudged, the token loop's
//! judging panicking, a token row named by its place, a 249 row opened by its place, and an end's answer past the
//! standard masses. The world is `auditIR25_dead.rs`'s, with the token deposit of `auditTK1_token.rs`; IR26's own helpers
//! and tests follow it.
//!
//! - `ir26_1_a_gain_past_the_pot_183`: the review's close of B and liquidation of A whose last row says a gain of
//!   -(2^63 - 1), taken by `KpfBiState`: the model counts them as `KpfBiAnswerClose` does (no panic), their end RIGHT on its
//!   last row and row 2 named; at the engine point 0 RIGHT taken and WRONG refused, row 2 WRONG taken.
//! - `ir26_1_the_sweep_of_ends_with_no_cut_183`: every value of `EDGES` at every field of a close and of a whole
//!   liquidation that says no cut, on the root's chain, both sides, of two legs and of one: the model's verdicts made
//!   without a panic, and each held to the engine (the verdict the model gives taken and the other refused; neither
//!   taken where the model has none).
//! - `ir26_2_a_token_end_past_64_bits`: P183-T, B's close whose token row's gain is -(2^63 - 1) (the model panicked) and
//!   2^63 - 1 (its end answered by neither verdict): judged without a panic; the first held to the engine at point 0, the
//!   second dead at point 0 and its token row answered WRONG; `KpfBiAnswerCloseToken` reads no number of a last row whose
//!   chain is not the root (WRONG at point 0).
//! - `ir26_2_the_sweep_of_token_ends`: the same sweep on P183-T (the token row's numbers, its price, the futures row's
//!   price, the amount), a close and a liquidation of either side, each held to the engine.
//! - `ir26_3_a_token_row_of_another_chain`: the review's close of B with row 1 made of a leg of B's own and the token row
//!   on the root: taken, its end RIGHT; the model names the token row, which the position's own chain opens, and it is
//!   answered WRONG at the engine; row 1 is opened by no chain of the position.
//! - `ir26_4_a_trace_of_more_rows_than_legs_249`: the review's liquidation of two legs behind a reserve, its trace three
//!   rows (one of B's own first): `KpfBiAnswerCloseLegsBehind` holds the count before its legs, so its end is WRONG at
//!   point 0 in the model and at the engine; row 2, opened by its own chain, answered WRONG.
//! - `ir26_5_said_capped_and_the_answers_masses`: the state scripts refuse a `said` of more than six rows and take six;
//!   the review's padded liquidation's end answer passes the standard masses where its row's does not; at the cap every
//!   end's answer is within them (the 183 form of six legs, the 249 form of several legs, the token form).

#![allow(dead_code)]

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::backed::TokenOf;
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_build::{self as tb};
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::blake2b;
use kpf_protocol::cross::{XLeg, XTerms, SIDE_A, SIDE_B};
use kpf_protocol::either::*;
use kpf_protocol::either_build::{self as eb, Behind};
use kpf_protocol::kob::TokenState;
use kpf_protocol::oracle_build::{OBuilt, OLive, OSigned};
use kpf_protocol::reserve::Reserve;
use kpf_protocol::state::{LONG, SHORT};
use kpf_protocol::thin::SAID_MAX;
use kpf_protocol::thin_build::{hash_spk, Anchor, LibScript, Payer};
use kpf_protocol::token::{TokenPosition, VAULT_VALUE};
use kpf_protocol::token_build::{self as tkb};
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
/// The token of P183-T: a unit of the scale one token, its cap 0.5 KAS, a haircut of 30 %.
const TOKEN_ID: [u8; 32] = [0x7c; 32];
const TSC: i64 = 1;
const CAP: i64 = 50_000_000;
const H: i64 = 3_000;
/// The numbers a stater may write at the edges of 64 bits (`auditIR25_dead`'s).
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
        self.scripts.iter().find(|s| s.s == name).cloned().unwrap_or_else(|| panic!("{name}"))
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
    let markets: Vec<CMarket> = (0..6u8).map(|i| CMarket::testnet(cid.as_bytes(), [0xc0 + i; 32])).collect();
    let funds = vec![KeyUtxo { amount: 2_000 * KAS as u64, ..fund_at(xk(&f), 1, 6_000) }];
    let (g, lib) = eb::either_lib_genesis(1, 11 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = eb::either_lib_scripts(&gs.tx, 6_000);
    assert!(tb::lib_has_token(&scripts), "the library holds the five of token collateral");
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
            let e = m.entry(l.clone()).or_insert(0);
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

/// A model call that must not panic (review IR26-1: a number a stater wrote never panics the model).
fn calm<T>(what: &str, f: impl FnOnce() -> T) -> T {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or_else(|_| panic!("{what}: the model panicked"))
}

// ================================================================================================================ 183

/// A position of 183 bytes from the model's match (A long at 10, its orders landed at 6,000), its legs replaced by `legs`
/// (units, direction, entry, market index), the margins `am` and `bm`, the count marked where there are several.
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

/// The statement `st` held as a library written before held it (no state script asked: the object is written as its
/// statement), disputed at `point` by C: the point.
fn disputed(w: &W, st: &Statement, value: u64, point: i64) -> OLive<Pointed> {
    let live = OLive { s: *st, value, id: Some(w.oid), op: op(w.k()), daa: LANDED };
    let fd = coin(&w.c, w.k());
    let (bp, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.c), point, w.payer(&w.c, &fd)).expect("a dispute");
    nth(&ok(w, "a point disputed", &bp), 0, q, DISPUTED)
}

/// The statement of `kind` saying `tk` on `x` by `stater` at `T0`, its outputs `outs`.
fn statement(x: &Bilateral, kind: i64, tk: &PosWithdraw, stater: [u8; 32], outs: Outs, held: i64) -> Statement {
    let b = x.bound_by(kind, tk.side, T0, &stater);
    Statement { position: b.hash(), dispute_period: x.dispute_period, max_delay: x.t.late_daa, kind, t0: T0, arg: tk.arg(), outs, bond: x.bond_of(stater_of(kind, tk.side)), stater_key: stater, held }
}

/// Point 0 of `st` (on `on`) answered by `KpfBiAnswerClose` on the dispute `q`, the verdict `v` forced: whether taken.
fn end_taken(w: &W, q: &OLive<Pointed>, on: &Bilateral, tk: &PosWithdraw, v: bool) -> bool {
    let fa = coin(&w.d, w.k());
    let (b, _) = tb::bilateral_answer_withdraw(&w.lib, q, on, tk, &w.script("KpfBiAnswerClose"), xk(&w.d), w.payer(&w.d, &fa), Some(v)).expect("an answer built");
    refused(w, &b).is_empty()
}

/// IR26-1 (high). P: A long 10 of M0 at 10, short 5 of M1 at 20, A 30 KAS and B 30 KAS. B's close of B at the entry
/// prices whose row 2 says a gain of -(2^63 - 1), its one entry the pot to B; and B's liquidation of A of the same trace.
/// Each is taken by `KpfBiState` (it reads no row of a close or of a liquidation that is no step). Before, the model
/// computed what the pot cannot pay A (`raw - pot`) whatever A's margin and gain were, and panicked: the loop's judging
/// failed every round and its keep job applied the statement. Now it counts as the script does: the end is RIGHT on its
/// last row (B is paid the pot), and row 2, not the rule's, is named. At the engine point 0 RIGHT is taken and WRONG
/// refused, and row 2 WRONG is taken on the dispute of point 0.
#[test]
fn ir26_1_a_gain_past_the_pot_183() {
    let w = world();
    let pos = pos_legs(&w, &[(10 * SC, LONG, P10, 0), (5 * SC, SHORT, 2 * P10, 1)], 30 * KAS, 30 * KAS);
    let (x, held) = (pos.s.clone(), pos.value as i64);
    let a = [P10, 2 * P10];
    let (cl, ctk, _) = x.leave(SIDE_B, &a, T0, held).expect("B's close");
    let mut rows = ctk.rows.clone();
    rows[1].gain = -i64::MAX;
    let outs = Outs::of(&[Out { key: true, to: xk(&w.b), value: x.pot() }]).expect("the pot to B");
    for (kind, side, what) in [(KIND_POSITION_CLOSE, SIDE_B, "B's close of B"), (KIND_POSITION_LIQUIDATE, SIDE_A, "B's liquidation of A")] {
        let tk = PosWithdraw { side, amount: 0, rows: rows.clone(), skip: 0, leave: None };
        let st = if kind == KIND_POSITION_CLOSE { Statement { arg: tk.arg(), outs, ..cl } } else { statement(&x, kind, &tk, xk(&w.b), outs, held) };
        let f = coin(&w.b, w.k());
        ok(&w, &format!("{what}, row 2's gain -(2^63 - 1): taken"), &tb::bilateral_state(&w.lib, &pos, &w.script("KpfBiState"), &st, &tk.said(), w.payer(&w.b, &f)).expect("built"));
        let on = x.bound_by(kind, side, T0, &xk(&w.b));
        assert!(!on.close_end_fails(kind, &tk, &st.outs, held), "{what}: the script does not fail");
        assert_eq!(calm(what, || on.end_judged(kind, &tk, &xk(&w.b), &st.outs, held)), Some(true), "{what}: RIGHT on its last row, as the script counts it");
        assert_eq!(calm(what, || on.wrong_point_at(kind, &tk, &xk(&w.b), &st.outs, held, &a, T0)), Some(3), "{what}: row 2 named");
        let q = disputed(&w, &st, (held + st.bond) as u64, 0);
        assert!(end_taken(&w, &q, &on, &tk, true) && !end_taken(&w, &q, &on, &tk, false), "{what}: point 0 RIGHT taken, WRONG refused");
        let fa = coin(&w.d, w.k());
        let (b, right) = tb::bilateral_answer_row(&w.lib, &q, &tk, 3, &x.chain_before(1), &x.legs[1], &w.script("KpfStmtAnswerRow"), xk(&w.d), w.payer(&w.d, &fa), None).expect("built");
        assert!(!right);
        ok(&w, &format!("{what}: row 2 answered WRONG on the dispute of point 0"), &b);
    }
}

/// IR26-7: every value of `EDGES` at every field of a close and of a whole liquidation that says no cut (the last row's
/// gain, notionals and what each side keeps whole, row 1's price, the amount), on the root's chain, of side A and of B, on
/// P (two legs) and on a position of one leg: the model's verdicts (`end_judged`, `end_right`, `wrong_point_at` at the
/// statement's own prices, `wrong_row`) made without a panic, the outputs the model's end of the rows where it has one;
/// and point 0 of each answered at the engine: the model's verdict taken and the other refused, neither where it has none.
#[test]
fn ir26_1_the_sweep_of_ends_with_no_cut_183() {
    let w = world();
    let p = pos_legs(&w, &[(10 * SC, LONG, P10, 0), (5 * SC, SHORT, 2 * P10, 1)], 6 * KAS, 30 * KAS).s;
    let one = pos_legs(&w, &[(10 * SC, LONG, P10, 0)], 10 * KAS, 10 * KAS).s;
    let (mut n, mut dead, mut right) = (0, 0, 0);
    for x in [&p, &one] {
        let a: Vec<i64> = x.legs.iter().map(|l| l.entry * 95 / 100).collect();
        let rows = x.trace_at(&a, T0);
        let held = x.pot();
        for kind in [KIND_POSITION_LIQUIDATE, KIND_POSITION_CLOSE] {
            for side in [SIDE_A, SIDE_B] {
                let stater = x.key_of(stater_of(kind, side)).expect("a key");
                let on = x.bound_by(kind, side, T0, &stater);
                for v in EDGES {
                    for place in 0..7 {
                        let mut r = rows.clone();
                        let m = r.len();
                        match place {
                            0 => r[m - 1].gain = v,
                            1 => r[m - 1].wa = v,
                            2 => r[m - 1].wb = v,
                            3 => r[m - 1].ea = v,
                            4 => r[m - 1].eb = v,
                            5 => r[0].a = v,
                            _ => {}
                        }
                        let what = format!("{} legs, kind {kind}, side {side}, {v} at {place}", x.legs.len());
                        let skip = x.end_named();
                        let e = calm(&what, || on.ended(kind, side, skip, &r, &stater));
                        let pot = Outs::of(&[Out { key: true, to: stater, value: x.pot() }]).expect("the pot");
                        let outs = e.and_then(|e| on.end_outs(&e, &stater)).unwrap_or(pot);
                        let amount = if place == 6 { v } else { e.map(|e| e.fee).unwrap_or(0) };
                        let tk = PosWithdraw { side, amount, rows: r, skip, leave: None };
                        let verdict = calm(&what, || on.end_judged(kind, &tk, &stater, &outs, held));
                        let own: Vec<i64> = tk.rows.iter().map(|r| r.a).collect();
                        calm(&what, || (on.end_right(kind, &tk, &stater, &outs, held), on.wrong_point_at(kind, &tk, &stater, &outs, held, &own, T0), on.wrong_row(kind, &tk, &stater, T0)));
                        let st = statement(x, kind, &tk, stater, outs, held);
                        let q = disputed(&w, &st, (held + st.bond) as u64, 0);
                        let (yes, no) = (end_taken(&w, &q, &on, &tk, true), end_taken(&w, &q, &on, &tk, false));
                        match verdict {
                            Some(r) => {
                                assert_eq!((yes, no), (r, !r), "{what}: the model's verdict {r} taken at the engine, the other refused");
                                right += r as usize;
                            }
                            None => {
                                assert!(!yes && !no, "{what}: no verdict in the model, neither taken at the engine");
                                dead += 1;
                            }
                        }
                        n += 1;
                    }
                }
            }
        }
    }
    println!("{n} ends judged and held to the engine: {right} RIGHT, {dead} answered by neither verdict, the rest WRONG");
}

// ================================================================================================================ token

/// P183-T: A long 10 of M0 at 10 against B, margins `am` and `bm`, and `amount` of A's 150 tokens added at a cap of 0.5
/// KAS a token with a haircut of 30 % (`auditTK1_token`'s `deposit`).
fn deposit(w: &W, am: i64, bm: i64, amount: i64) -> OLive<TokenPosition> {
    let pos = pos_legs(w, &[(10 * SC, LONG, P10, 0)], am, bm);
    let mine = OLive { s: TokenState::p2pk(150, xk(&w.a), Hash::from_bytes([0; 32])), value: KAS as u64, id: Some(Hash::from_bytes(TOKEN_ID)), op: op(w.k()), daa: 6_000 };
    let _ = TokenOf::reference(TOKEN_ID, [0; 32]);
    let fw = coin(&w.f, w.k());
    let (b, d) = tkb::token_deposit(&w.lib, &pos, &w.script("KpfBiDepositToken"), &mine, SIDE_A, amount, TSC, CAP, H, None, w.payer(&w.f, &fw)).expect("a deposit");
    let sg = ok(w, "a deposit of tokens", &b);
    nth(&sg, 0, d.position, 6_100)
}

/// The token statement `st` (saying `tk`, its vault note of `u` units) held as a library written before held it,
/// disputed at `point` by C.
fn token_disputed(w: &W, st: &Statement, point: i64) -> OLive<Pointed> {
    disputed(w, st, (st.held + st.bond) as u64, point)
}

/// Point 0 of a token statement answered by `KpfBiAnswerCloseToken` on `q`, the verdict `v` forced: whether taken.
fn token_end_taken(w: &W, q: &OLive<Pointed>, on: &TokenPosition, tk: &PosWithdraw, v: bool) -> bool {
    let fc = coin(&w.f, w.k());
    let (b, _) = tkb::token_answer_close(&w.lib, q, on, tk, &w.script("KpfBiAnswerCloseToken"), xk(&w.f), w.payer(&w.f, &fc), Some(v)).expect("an answer");
    refused(w, &b).is_empty()
}

/// IR26-2 (high). P183-T; B's close of B at 10 and 0.5 KAS. With the token row's gain written -(2^63 - 1),
/// `KpfBiStateToken` takes it, and the model panicked on it (`TokenPosition::core`, what the pot cannot pay A): now it is
/// judged without a panic, its end WRONG (its outputs are not of that gain), point 0 answered so at the engine. With the
/// gain 2^63 - 1, A's margin and the gain pass 64 bits: the script fails whatever verdict, the model has no verdict
/// (`end_judged` none) and names the token row (its sums are not the row before's), which `KpfBiAnswerPriceToken` answers
/// WRONG. And `KpfBiAnswerCloseToken` reads no number of a last row whose chain is not the root: such an end is WRONG.
#[test]
fn ir26_2_a_token_end_past_64_bits() {
    let w = world();
    let pos = deposit(&w, 10 * KAS, 10 * KAS, 100);
    let held = pos.value as i64;
    let (st, tk, e) = pos.s.close(SIDE_B, &[P10], CAP, T0, held).expect("B's close at 10 and 0.5");
    let on = pos.s.bound_by(st.kind, SIDE_B, T0, &st.stater_key);
    let state = |st: &Statement, tk: &PosWithdraw, u: i64| {
        let f = coin(&w.b, w.k());
        tkb::token_state(&w.lib, &pos, &w.script("KpfBiStateToken"), st, &tk.said(), u, w.payer(&w.b, &f)).expect("built")
    };
    for (g, live) in [(-i64::MAX, true), (i64::MAX, false)] {
        let mut rows = tk.rows.clone();
        rows[1].gain = g;
        let t2 = PosWithdraw { rows, ..tk.clone() };
        let s2 = Statement { arg: t2.arg(), ..st };
        ok(&w, &format!("the token row's gain {g}: taken"), &state(&s2, &t2, e.u));
        let verdict = calm("the token end", || on.end_judged(s2.kind, &t2, &s2.stater_key, &s2.outs, held));
        let q = token_disputed(&w, &s2, 0);
        let (yes, no) = (token_end_taken(&w, &q, &on, &t2, true), token_end_taken(&w, &q, &on, &t2, false));
        if live {
            assert_eq!(verdict, Some(false), "judged WRONG, no panic");
            assert!(!yes && no, "point 0 WRONG taken, RIGHT refused");
        } else {
            assert_eq!(verdict, None, "A's margin and the gain pass 64 bits: no verdict");
            assert!(!yes && !no, "point 0 refused both ways");
            assert_eq!(calm("the token row", || on.wrong_row(&t2)), Some(3), "the token row named");
            let q3 = token_disputed(&w, &s2, 3);
            let fc = coin(&w.f, w.k());
            let (b, right) = tkb::token_answer_point(&w.lib, &q3, &on, &t2, &w.script("KpfBiAnswerPriceToken"), None, xk(&w.f), w.payer(&w.f, &fc), None).expect("built");
            assert!(!right);
            ok(&w, "the token row answered WRONG", &b);
        }
    }
    // A last row of another chain, its gain past 64 bits: read as zeros, WRONG at point 0.
    let mut rows = tk.rows.clone();
    (rows[1].g, rows[1].gain) = ([0x6d; 32], i64::MAX);
    let t3 = PosWithdraw { rows, ..tk.clone() };
    let s3 = Statement { arg: t3.arg(), ..st };
    assert_eq!(calm("a made-up last row", || on.end_judged(s3.kind, &t3, &s3.stater_key, &s3.outs, held)), Some(false));
    let q = token_disputed(&w, &s3, 0);
    assert!(!token_end_taken(&w, &q, &on, &t3, true) && token_end_taken(&w, &q, &on, &t3, false), "a last row not the root's: WRONG at point 0");
}

/// IR26-2's sweep: every value of `EDGES` at every field of an end of P183-T a stater writes (the token row's gain,
/// notionals and what each side keeps whole, its price, the futures row's price, the amount), on the root's chain, a
/// close and a liquidation of either side: the model's verdicts (`end_judged`, `end_right`, `answer_u`, `wrong_row`) made
/// without a panic, the outputs the model's end of the rows where it has one; and point 0 of each answered at the
/// engine by `KpfBiAnswerCloseToken`, shown the script's own units: the model's verdict taken and the other refused,
/// neither where it has none.
#[test]
fn ir26_2_the_sweep_of_token_ends() {
    let w = world();
    let pos = deposit(&w, 10 * KAS, 10 * KAS, 100);
    let held = pos.value as i64;
    let rows = pos.s.trace_at(&[P10 * 95 / 100], CAP, T0);
    let (mut n, mut dead, mut right) = (0, 0, 0);
    for (kind, side) in [(KIND_POSITION_CLOSE, SIDE_A), (KIND_POSITION_CLOSE, SIDE_B), (KIND_POSITION_LIQUIDATE, SIDE_A), (KIND_POSITION_LIQUIDATE, SIDE_B)] {
        let stater = pos.s.x.key_of(stater_of(kind, side)).expect("a key");
        let on = pos.s.bound_by(kind, side, T0, &stater);
        for v in EDGES {
            for place in 0..8 {
                let mut r = rows.clone();
                match place {
                    0 => r[1].gain = v,
                    1 => r[1].wa = v,
                    2 => r[1].wb = v,
                    3 => r[1].ea = v,
                    4 => r[1].eb = v,
                    5 => r[1].a = v,
                    6 => r[0].a = v,
                    _ => {}
                }
                let what = format!("kind {kind}, side {side}, {v} at {place}");
                let e = calm(&what, || on.ended(kind, side, 0, &r, &stater));
                let fallback = Outs::with_notes(&[(Out { key: true, to: stater, value: pos.s.pot() }, false), (Out { key: false, to: on.vault_note(0).hash(), value: VAULT_VALUE }, true)]).expect("outputs");
                let outs = e.and_then(|e| on.end_outs(&e, &stater)).unwrap_or(fallback);
                let amount = if place == 7 { v } else { e.map(|e| e.fee).unwrap_or(0) };
                let tk = PosWithdraw { side, amount, rows: r, skip: 0, leave: None };
                let verdict = calm(&what, || on.end_judged(kind, &tk, &stater, &outs, held));
                calm(&what, || (on.end_right(kind, &tk, &stater, &outs, held), on.answer_u(kind, &tk, &stater), on.wrong_row(&tk), on.chain_wrong(&tk.rows)));
                let st = Statement { position: on.hash(), dispute_period: pos.s.x.dispute_period, max_delay: pos.s.x.t.late_daa, kind, t0: T0, arg: tk.arg(), outs, bond: pos.s.bond_of(stater_of(kind, side)), stater_key: stater, held };
                let q = token_disputed(&w, &st, 0);
                let (yes, no) = (token_end_taken(&w, &q, &on, &tk, true), token_end_taken(&w, &q, &on, &tk, false));
                match verdict {
                    Some(r) => {
                        assert_eq!((yes, no), (r, !r), "{what}: the model's verdict {r} taken at the engine, the other refused");
                        right += r as usize;
                    }
                    None => {
                        assert!(!yes && !no, "{what}: no verdict in the model, neither taken at the engine");
                        dead += 1;
                    }
                }
                n += 1;
            }
        }
    }
    println!("{n} token ends judged and held to the engine: {right} RIGHT, {dead} answered by neither verdict, the rest WRONG");
}

/// IR26-3 (high). P183-T. B's close of B: row 1 made of a leg L of B's own (its own market and committee, A long 10 at an
/// entry of 10, the row at 1 KAS: A's gain -90 KAS), the token row after it at 0.5 KAS carrying the root's chain; the
/// outputs as `TokenPosition::ended` computes them of these rows (the coin pot and every unit to B). `KpfBiStateToken`
/// takes it and its end is RIGHT on its last row. Before, the loop named row 1 by its place, could not answer it, and B
/// answered it RIGHT with L. Now the chain check names the token row (the row after the last row of another chain), which
/// the position's own chain opens: `KpfBiAnswerPriceToken` answers it WRONG; row 1 is opened by no chain of the position.
#[test]
fn ir26_3_a_token_row_of_another_chain() {
    let w = world();
    let pos = deposit(&w, 10 * KAS, 10 * KAS, 100);
    let held = pos.value as i64;
    let x = &pos.s.x;
    let l = XLeg { market: w.markets[5].id(), committee: [0x7b; 32], ..x.legs[0] };
    let row1 = kpf_protocol::thin::row_after(&Row::ZERO, &l, KAS, false);
    let on = pos.s.bound_by(KIND_POSITION_CLOSE, SIDE_B, T0, &xk(&w.b));
    let token = Row { g: pos.s.legs_root(), ..pos.s.token_row(&row1, CAP) };
    let rows = vec![row1, token];
    let e = on.ended(KIND_POSITION_CLOSE, SIDE_B, 0, &rows, &xk(&w.b)).expect("an end of these rows");
    let outs = on.end_outs(&e, &xk(&w.b)).expect("outputs");
    let tk = PosWithdraw { side: SIDE_B, amount: e.fee, rows, skip: 0, leave: None };
    let st = pos.s.statement(KIND_POSITION_CLOSE, &tk, &outs, T0, held, xk(&w.b), e.u, false).expect("the tool's statement");
    let f = coin(&w.b, w.k());
    ok(&w, "B's close with row 1 of its own leg: taken", &tkb::token_state(&w.lib, &pos, &w.script("KpfBiStateToken"), &st, &tk.said(), e.u, w.payer(&w.b, &f)).expect("built"));
    assert_eq!(e.u, 100, "every unit to B");
    assert_eq!(on.end_judged(st.kind, &tk, &st.stater_key, &st.outs, held), Some(true), "its end RIGHT on its last row");
    assert_eq!(on.chain_wrong(&tk.rows), Some(3), "the chain check names the token row");
    assert_eq!(on.wrong_row(&tk), Some(3));
    assert_eq!(on.row_by_chain(&tk, 1), None, "row 1 is opened by no chain of the position");
    assert_eq!(on.row_by_chain(&tk, 2), Some(false), "the token row, opened by the position's own chain, WRONG");
    let q = token_disputed(&w, &st, 3);
    let fc = coin(&w.f, w.k());
    let (b, right) = tkb::token_answer_point(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerPriceToken"), None, xk(&w.f), w.payer(&w.f, &fc), None).expect("built");
    assert!(!right);
    ok(&w, "the token row answered WRONG", &b);
    let q1 = token_disputed(&w, &st, 1);
    let fc = coin(&w.f, w.k());
    let r1 = tb::bilateral_answer_row(&w.lib, &q1, &tk, 1, &x.chain_before(0), &x.legs[0], &w.script("KpfStmtAnswerRow"), xk(&w.f), w.payer(&w.f, &fc), None);
    assert!(r1.is_err(), "row 1 is not opened by the position's leg 1");
    let _ = VAULT_VALUE;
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

/// `who` in the position on side `way` of market `s.market` with `margin`, against `owner` behind R.
fn facing(w: &W, r: &Opened, owner: &Keypair, who: &Keypair, margin: i64, s: Spec) -> (OLive<Either>, Opened) {
    let tpl = known(w.tpl(s.market).bytes());
    let mine = place(w, &order(tpl, who, None, s.way, s.n, s.x, margin));
    let theirs = place(w, &order(tpl, owner, Some(r), 3 - s.way, s.n, s.x, 0));
    let (long, short) = if s.way == 1 { (&mine, &theirs) } else { (&theirs, &mine) };
    let t1 = w.script("KpfResTakeLeg");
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

/// A long in the position a leg against B behind R, the legs `specs` merged by nobody.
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
    pos.expect("a leg")
}

/// IR26-4 (medium) at the engine. B behind R, A long in the position, 10 of M0 at 10 and 5 of M1 at 20. B's liquidation
/// of A at 9.00 and 18, its trace written again as three rows: a row made of a leg of B's own (price 2^62), then the two
/// rows of the trace. `KpfBiStateLegsBehind` takes it (a liquidation's note reads no row). Before, the end read the legs'
/// deepest step before its count, leg 1's at row 1's price (9 x 2^62): answered by neither verdict, and the loop disputed
/// point 0, which lapsed. Now the count is held first: WRONG at point 0, in the model and at the engine. And row 2, which
/// the chain check names, is opened by the seed and leg 1 (its own chain), not by its place, and answered WRONG.
#[test]
fn ir26_4_a_trace_of_more_rows_than_legs_249() {
    let w = world();
    let pos = behind_pos(&w, &[Spec { market: 0, way: 1, n: 10 * SC, x: P10 }, Spec { market: 1, way: 1, n: 5 * SC, x: 2 * P10 }]);
    let f = coin(&w.b, w.k());
    let (_, st, tk, e) = eb::end_behind_at(&w.lib, &pos, &w.script("KpfBiStateLegsBehind"), KIND_POSITION_LIQUIDATE, SIDE_A, &[P10 * 9 / 10, 2 * P10 * 9 / 10], T0, w.payer(&w.b, &f)).expect("B's liquidation of A");
    let own = XLeg { market: w.markets[5].id(), committee: [0x7b; 32], scale: 1_000_000_000, price_max: i64::MAX, size: 1_000_000_000, dir: SHORT, entry: 1 << 62 };
    let made = kpf_protocol::thin::row_after(&Row::ZERO, &own, own.entry, false);
    let t3 = PosWithdraw { rows: vec![made, tk.rows[0], tk.rows[1]], ..tk.clone() };
    let s3 = Statement { arg: t3.arg(), ..st };
    let who = w.who_of(&s3.stater_key);
    let fb = coin(who, w.k());
    ok(&w, "the liquidation of three rows: taken", &eb::state_behind(&w.lib, &pos, &w.script("KpfBiStateLegsBehind"), &s3, &t3.said(), e.note.side, e.note.asked, w.payer(who, &fb)).expect("built"));
    let on = pos.s.bound_by(KIND_POSITION_LIQUIDATE, SIDE_A, T0, &s3.stater_key);
    assert_eq!(calm("the end", || on.end_judged(KIND_POSITION_LIQUIDATE, &t3, &s3.stater_key, &s3.outs, s3.held)), Some(false), "the count held before the legs: WRONG");
    assert_eq!(on.wrong_row(KIND_POSITION_LIQUIDATE, &t3, &s3.stater_key, T0), Some(3), "the chain check names row 2");
    let q = disputed(&w, &s3, (s3.held + s3.bond) as u64, 0);
    let answer = |v: Option<bool>| {
        let fa = coin(&w.d, w.k());
        eb::answer_close_behind(&w.lib, &q, &on, &t3, &w.script("KpfBiAnswerCloseLegsBehind"), xk(&w.d), w.payer(&w.d, &fa), v).expect("an answer built")
    };
    let (b, _) = answer(Some(true));
    assert!(!refused(&w, &b).is_empty(), "point 0 is not RIGHT");
    let (b, right) = answer(None);
    assert!(!right);
    ok(&w, "point 0 answered WRONG", &b);
    let fa = coin(&w.d, w.k());
    let (b, right) = kpf_protocol::thin_build::answer_row_at(&w.lib, &q, &t3, 3, &[0; 32], &pos.s.x.legs[0], &w.script("KpfStmtAnswerRow"), xk(&w.d), w.payer(&w.d, &fa), None).expect("row 2 opened by its own chain");
    assert!(!right);
    ok(&w, "row 2 answered WRONG on the dispute of point 0", &b);
}

// ================================================================================================================ IR26-5

/// The masses of the answer `b`, signed.
fn masses(w: &W, b: &OBuilt) -> kpf_protocol::tx::MassReport {
    b.sign(&w.keys).expect("signed").mass
}

/// `rows` with `k` rows of the seed's chain (each its own price, the sums nothing) put before them.
fn padded(rows: &[Row], k: usize) -> Vec<Row> {
    let seed = Row { a: P10, ..Row::ZERO };
    std::iter::repeat_n(seed, k).chain(rows.iter().copied()).collect()
}

/// IR26-5 (medium). The state scripts hold `said` to `SAID_MAX` (six rows): a liquidation of P whose trace has seven rows
/// is refused by `KpfBiState` and by the model, one of six taken; the same of `KpfBiStateToken`. The review's padded
/// liquidation, held as a library written before held it (`K` rows of the seed before its two: the review's window of
/// 169 to 183, where the end's answer passes the standard masses and a row's does not): its point 0 answer passes them
/// (the node would not relay it), the first wrong row's (the last row of the seed) is within them. At the cap, every end's answer
/// is within them, with room: a liquidation of six legs on the 183 form, of two legs padded to six rows behind a reserve,
/// and of P183-T padded to six rows.
#[test]
fn ir26_5_said_capped_and_the_answers_masses() {
    let w = world();
    let pos = pos_legs(&w, &[(10 * SC, LONG, P10, 0), (5 * SC, SHORT, 2 * P10, 1)], 30 * KAS, 30 * KAS);
    let (x, held) = (pos.s.clone(), pos.value as i64);
    let (lq, ltk, _) = x.liq(SIDE_A, &[P10 * 7 / 10, 2 * P10], T0, held).expect("B's liquidation of A");
    let state = |tk: &PosWithdraw| {
        let st = Statement { arg: tk.arg(), ..lq };
        let f = coin(&w.b, w.k());
        (st, tb::bilateral_state(&w.lib, &pos, &w.script("KpfBiState"), &st, &tk.said(), w.payer(&w.b, &f)).expect("built"))
    };
    for (k, taken) in [(4, true), (5, false)] {
        let tk = PosWithdraw { rows: padded(&ltk.rows, k), ..ltk.clone() };
        let (st, b) = state(&tk);
        let why = change_refusal(&x, st.kind, T0, &tk.said(), &st.outs.bytes(), &xk(&w.b), held);
        if taken {
            assert_eq!(tk.said().len(), SAID_MAX);
            ok(&w, "a said of six rows: taken", &b);
            assert_eq!(why, None);
        } else {
            assert_eq!(refused(&w, &b), vec![1], "a said of seven rows refused");
            assert!(why.is_some_and(|y| y.contains("six at the most")), "{why:?}");
        }
    }
    // The review's padded liquidation, as a library written before held it: 184 rows of the seed (176 before the
    // library was compiled for size, docs/SIZE-V23.md, decision 145: an end's answer of 176 now fits the masses).
    let on = x.bound_by(KIND_POSITION_LIQUIDATE, SIDE_A, T0, &xk(&w.b));
    const K: usize = 184;
    let tk = PosWithdraw { rows: padded(&ltk.rows, K), ..ltk.clone() };
    let st = Statement { arg: tk.arg(), ..lq };
    let q = disputed(&w, &st, (held + st.bond) as u64, 0);
    let fa = coin(&w.d, w.k());
    let (b, right) = tb::bilateral_answer_withdraw(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerClose"), xk(&w.d), w.payer(&w.d, &fa), None).expect("built");
    let m = masses(&w, &b);
    println!("the padded liquidation's point 0 answer: {} bytes, transient {}, compute {}, storage {}", m.size, m.transient, m.compute, m.storage);
    assert!(!right && !m.within_standard(), "its end's answer WRONG passes the standard masses");
    let r = 2 * K as i64 - 1;
    assert_eq!(on.wrong_row(KIND_POSITION_LIQUIDATE, &tk, &xk(&w.b), T0), Some(r), "its first wrong row: the last row of the seed");
    let fa = coin(&w.d, w.k());
    let (b, right) = tb::bilateral_answer_row(&w.lib, &q, &tk, r, &[0; 32], &x.legs[0], &w.script("KpfStmtAnswerRow"), xk(&w.d), w.payer(&w.d, &fa), None).expect("built");
    let m = masses(&w, &b);
    println!("its row {K}'s answer: {} bytes, transient {}", m.size, m.transient);
    assert!(!right && m.within_standard(), "the row's answer WRONG within them");
    ok(&w, "the row answered WRONG on the dispute of point 0", &b);
    // At the cap. The 183 form, six legs, its liquidation's answer shown the six legs.
    let six = pos_legs(&w, &(0..6).map(|i| (10 * SC, if i % 2 == 0 { LONG } else { SHORT }, P10, i)).collect::<Vec<_>>(), 30 * KAS, 30 * KAS);
    let (x6, h6) = (six.s.clone(), six.value as i64);
    let rows6 = x6.trace_at(&[P10; 6], T0);
    let tk6 = PosWithdraw { side: SIDE_A, amount: 0, rows: rows6, skip: 0, leave: None };
    assert_eq!(tk6.said().len(), SAID_MAX);
    let st6 = statement(&x6, KIND_POSITION_LIQUIDATE, &tk6, xk(&w.b), Outs::of(&[Out { key: true, to: xk(&w.b), value: x6.pot() }]).expect("an entry"), h6);
    let q6 = disputed(&w, &st6, (h6 + st6.bond) as u64, 0);
    let on6 = x6.bound_by(KIND_POSITION_LIQUIDATE, SIDE_A, T0, &xk(&w.b));
    let fa = coin(&w.d, w.k());
    let (b, _) = tb::bilateral_answer_withdraw(&w.lib, &q6, &on6, &tk6, &w.script("KpfBiAnswerClose"), xk(&w.d), w.payer(&w.d, &fa), None).expect("built");
    let m = masses(&w, &b);
    println!("at the cap, 183, six legs: KpfBiAnswerClose's answer {} bytes, compute {}, transient {}, storage {}", m.size, m.compute, m.transient, m.storage);
    assert!(m.within_standard() && m.transient < 50_000);
    // The 249 form of two legs, its trace padded to six rows.
    let e2 = behind_pos(&w, &[Spec { market: 0, way: 1, n: 10 * SC, x: P10 }, Spec { market: 1, way: 1, n: 5 * SC, x: 2 * P10 }]);
    let f = coin(&w.b, w.k());
    let (_, st, tk, _) = eb::end_behind_at(&w.lib, &e2, &w.script("KpfBiStateLegsBehind"), KIND_POSITION_LIQUIDATE, SIDE_A, &[P10 * 9 / 10, 2 * P10 * 9 / 10], T0, w.payer(&w.b, &f)).expect("B's liquidation of A");
    let t2 = PosWithdraw { rows: padded(&tk.rows, 4), ..tk.clone() };
    let s2 = Statement { arg: t2.arg(), ..st };
    let q2 = disputed(&w, &s2, (s2.held + s2.bond) as u64, 0);
    let on2 = e2.s.bound_by(KIND_POSITION_LIQUIDATE, SIDE_A, T0, &st.stater_key);
    let fa = coin(&w.d, w.k());
    let (b, _) = eb::answer_close_behind(&w.lib, &q2, &on2, &t2, &w.script("KpfBiAnswerCloseLegsBehind"), xk(&w.d), w.payer(&w.d, &fa), None).expect("built");
    let m = masses(&w, &b);
    println!("at the cap, 249, two legs and six rows: KpfBiAnswerCloseLegsBehind's answer {} bytes, compute {}, transient {}, storage {}", m.size, m.compute, m.transient, m.storage);
    assert!(m.within_standard() && m.transient < 50_000);
    // KpfBiStateLegsBehind holds the cap: six rows taken, seven refused, and the model the same.
    let (_, st2, tk2, e2n) = {
        let f = coin(&w.b, w.k());
        eb::end_behind_at(&w.lib, &e2, &w.script("KpfBiStateLegsBehind"), KIND_POSITION_LIQUIDATE, SIDE_A, &[P10 * 9 / 10, 2 * P10 * 9 / 10], T0, w.payer(&w.b, &f)).expect("B's liquidation of A")
    };
    for (k, taken) in [(4, true), (5, false)] {
        let t = PosWithdraw { rows: padded(&tk2.rows, k), ..tk2.clone() };
        let s = Statement { arg: t.arg(), ..st2 };
        let who = w.who_of(&s.stater_key);
        let fb = coin(who, w.k());
        let b = eb::state_behind(&w.lib, &e2, &w.script("KpfBiStateLegsBehind"), &s, &t.said(), e2n.note.side, e2n.note.asked, w.payer(who, &fb)).expect("built");
        let why = e2.s.state_refusal(s.kind, T0, &t, &s.outs, e2n.note.side, e2n.note.asked, &s.stater_key, s.held, None);
        if taken {
            ok(&w, "249: a said of six rows taken", &b);
            assert_eq!(why, None);
        } else {
            assert_eq!(refused(&w, &b), vec![1], "249: a said of seven rows refused");
            assert!(why.is_some_and(|y| y.contains("six at the most")), "{why:?}");
        }
    }
    // The token form, P183-T padded to six rows.
    let tp = deposit(&w, 10 * KAS, 10 * KAS, 100);
    let (ts, ttk, _) = tp.s.close(SIDE_B, &[P10], CAP, T0, tp.value as i64).expect("B's close");
    let t3 = PosWithdraw { rows: padded(&ttk.rows, 4), ..ttk.clone() };
    assert_eq!(t3.said().len(), SAID_MAX);
    let s3 = Statement { arg: t3.arg(), ..ts };
    let q3 = token_disputed(&w, &s3, 0);
    let on3 = tp.s.bound_by(s3.kind, SIDE_B, T0, &s3.stater_key);
    let fc = coin(&w.f, w.k());
    let (b, _) = tkb::token_answer_close(&w.lib, &q3, &on3, &t3, &w.script("KpfBiAnswerCloseToken"), xk(&w.f), w.payer(&w.f, &fc), None).expect("an answer");
    let m = masses(&w, &b);
    println!("at the cap, the token form: KpfBiAnswerCloseToken's answer {} bytes, compute {}, transient {}, storage {}", m.size, m.compute, m.transient, m.storage);
    assert!(m.within_standard() && m.transient < 50_000);
    // KpfBiStateToken holds the cap too.
    let t7 = PosWithdraw { rows: padded(&ttk.rows, 5), ..ttk.clone() };
    let s7 = Statement { arg: t7.arg(), ..ts };
    let f = coin(&w.b, w.k());
    let b = tkb::token_state(&w.lib, &tp, &w.script("KpfBiStateToken"), &s7, &t7.said(), 0, w.payer(&w.b, &f)).expect("built");
    assert_eq!(refused(&w, &b), vec![1], "KpfBiStateToken refuses seven rows");
    assert!(tp.s.state_refusal(s7.kind, T0, &t7.said(), &s7.outs, &s7.stater_key, s7.held, 0, false).is_some_and(|y| y.contains("six at the most")));
}
