//! Options, steps O3a and O3b: the holder behind its reserve and the writer behind its reserve (docs/DESIGN-OPTIONS.md
//! 4.2, 4.3, 9; "As built, O3a", "As built, O3b"), at the engine, in a library of the live forms that holds the seven
//! (`KpfOrderMatchBehindOption`, `KpfBiStateOptionBehind`, `KpfBiAnswerCloseOptionBehind`,
//! `KpfBiAnswerWithdrawOptionBehind`; `KpfResTakeOption`, `KpfBiApplyWithdrawOptionBehind`,
//! `KpfResApplyLeftOptionBilateral`; 86 names), beside O1's row, price and companion scripts, which take the 249 bytes. Every transaction is the builders'; a forgery is the model's arithmetic with one
//! rule broken, stated, so that the answer's verdict is of that one thing.
//!
//! P249-O, the page's example on the 249 form: A holds a call of 10 units at K 10 and x 0.5 from B, A behind its reserve
//! (its order brings the premium of 5 KAS and a least of 1 KAS), B in the position at 15 after the premium; the base 15.
//!
//! - `behind_entry`: the match writes the position of 249 bytes holding 16 KAS, the reserve not spent; a holder's order
//!   short of the premium and a least refused; a series' order naming a reserve ended by its owner at any time where it
//!   is a holder's, anyone's at its expiry; a writer's not ended as a holder's (its end is firm, `writer_entry`).
//! - `behind_withdrawals`: B at 9 withdraws 9.75 (W 5.25 kept), RIGHT; 9.76 forged, WRONG; the holder behind takes
//!   nothing out: its withdrawal refused by the tool and, forged, by the statement.
//! - `behind_steps_and_the_whole`: at 11.1 B's least step RIGHT (a base unit less or more forged, WRONG), its payment to
//!   A's key applied; the whole there WRONG; at 11.45 none restores and the whole is RIGHT.
//! - `behind_the_day`: A's close before D, forged, WRONG at its row; at D A's close at 11 RIGHT, its price RIGHT by the
//!   day note; applied, the note to A's reserve holds 11 KAS and B is paid 5; the note applied brings 10.8 into the
//!   reserve.
//! - `behind_bond`: either side's statement stakes 3 KAS; a writer's addition after the match moves no bond.
//! - `behind_sizes_and_masses`: the library of 86, the seven's bytes, the deepest stack each asked and every
//!   transaction's size and masses, each within the node's standard compute mass of 100,000.
//!
//! - `h3_an_options_side_sold_facing_a_reserve`, `h3_an_option_closed_by_both` (docs/DESIGN-H3-H4.md, 2): in both cells the side
//!   in the position handed over, offered and taken, and the option closed by both, its note taken by its reserve.
//!
//! P249-W, the page's example with the writer behind (O3b): A holds the same call from B, B behind its reserve of 50 KAS;
//! A's order (direction 21, facing a reserve) brings 5.2 KAS, the premium of 5 into B's reserve; A at 0.2, the base 15.75.
//!
//! - `writer_entry`: the match and the take: the call a short row of 10 at K, F 5.25 (5 % of (K + x) n), the reserve 55;
//!   the built withdrawal keeps (limit - K) n, a put's K n; the gate at K + x with the premium (a sompi below it
//!   refused); a holder's order that does not face a reserve refused; the writer's order's firm end.
//! - `writer_mark`: A's mark at 12: 20 KAS out of B's reserve, its bond 4 KAS with the reserve shown; point 0 RIGHT, A's
//!   whole 0.2 taken WRONG; applied (the reserve 35, its basis and entries at 12, F 6.25); given back where the reserve
//!   cannot pay or the line is written exercised; anyone's give-back after its grid step.
//! - `writer_the_day`: a close before D WRONG at its row; at D A's close at 11 RIGHT (end, price, row), B's the same;
//!   applied, A paid 0.2 and the note of 10 written; the note applied pays A 10 out of B's reserve, which owes nothing.
//! - `writer_called`: B's reserve called, C closes B's side before D at 11, the called mark said: RIGHT at row and end;
//!   not called, refused; the note of 10 to the called reserve paid its floor of 5.25 at once, 4.75 a claim.

#![allow(dead_code)]

use std::cell::RefCell;
use std::collections::BTreeMap;

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral::{BilateralOrder, BilateralTerms};
use kpf_protocol::bilateral_build::{self as tb};
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::DayNote;
use kpf_protocol::cross::XTerms;
use kpf_protocol::either::{EitherNote, EitherOrder, BEHIND_LEAST};
use kpf_protocol::either_build as eb;
use kpf_protocol::option_behind as obh;
use kpf_protocol::option_build::{self as ob, OptionPriceSource};
use kpf_protocol::option_stmt::{self as os, close_end, close_outs, risk_head, withdraw_end, RiskHead, KIND_CLOSE, KIND_LIQUIDATE, KIND_WITHDRAW};
use kpf_protocol::options::{next_day_of, OptionBilateral, Series, CALL, DAY_DAA};
use kpf_protocol::oracle_build::{OBuilt, OLive, OSigned};
use kpf_protocol::reserve::Reserve;
use kpf_protocol::thin::{Pointed, PosWithdraw, Statement};
use kpf_protocol::thin_build::{hash_spk, Anchor, LibScript, Payer};
use kpf_protocol::tx::{KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

mod stack;

const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
const CID: [u8; 32] = [0x63; 32];
const OID: [u8; 32] = [0x62; 32];
const LANDED: u64 = 6_000;
const BUDGET: usize = 230;
/// The node's standard limit of a transaction's compute mass.
const MASS_MAX: u64 = 100_000;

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

struct W {
    a: Keypair,
    b: Keypair,
    c: Keypair,
    f: Keypair,
    keys: KeySet,
    lib: [u8; 32],
    scripts: Vec<LibScript>,
    market: CMarket,
    most: RefCell<BTreeMap<String, usize>>,
    sizes: RefCell<BTreeMap<String, (u64, u64, u64)>>,
    n: RefCell<u32>,
}

impl W {
    fn script(&self, name: &str) -> LibScript {
        kpf_protocol::split::any(&self.scripts, name).unwrap_or_else(|| panic!("{name} is not in the library"))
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
    fn xterms(&self) -> XTerms {
        XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 }
    }
    fn terms(&self) -> BilateralTerms {
        BilateralTerms { t: self.xterms(), market: self.market.id(), committee: self.market.committee_id, scale: SC, price_max: self.market.p.price_max, dispute_period: 600, bond_bps: 1_000 }
    }
    fn series(&self) -> Series {
        Series { terms: self.terms(), code: CALL, strike: 10 * KAS, day: next_day_of(&self.market.id(), 10_000, DAY_DAA) }
    }
    /// Signed and run: taken by every input, or the test fails. The deepest stack of each script input is kept, and the
    /// transaction's size and masses, each within the standard compute mass.
    fn ok(&self, what: &str, b: &OBuilt) -> OSigned {
        // (Every other part of its source refuses what this one takes: docs/DESIGN-SPLIT.md, decision 267.)
        b.refused_by_other_parts(&self.keys).unwrap_or_else(|e| panic!("{what}: {e}"));
        let sg = b.sign(&self.keys).unwrap_or_else(|e| panic!("{what}: the builder: {e}"));
        let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
        assert!(v.is_ok(), "{what}: refused at {:?}: {:?}", (0..sg.tx.inputs.len()).filter(|i| !v.input_ok(*i)).collect::<Vec<_>>(), v.errors());
        for (i, l) in sg.input_labels.iter().enumerate() {
            if l.starts_with("Kpf") && l != "KpfObject" {
                let (_, d) = stack::deepest_at(&sg, i);
                assert!(d <= BUDGET, "{l}: the stack held {d} items, beyond the budget of {BUDGET}");
                let mut m = self.most.borrow_mut();
                let e = m.entry(kpf_protocol::split::whole_label(l)).or_insert(0);
                *e = (*e).max(d);
            }
        }
        assert!(sg.mass.compute <= MASS_MAX, "{what}: a compute mass of {} beyond the standard {MASS_MAX}", sg.mass.compute);
        self.sizes.borrow_mut().insert(what.to_string(), (sg.mass.size, sg.mass.compute, sg.mass.storage));
        sg
    }
    fn takes(&self, b: &OBuilt) -> bool {
        b.sign(&self.keys).is_ok_and(|sg| kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok())
    }
    fn refused(&self, what: &str, b: &OBuilt) {
        let sg = b.sign(&self.keys).unwrap_or_else(|e| panic!("{what}: the builder: {e}"));
        assert!(!kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok(), "{what}: ACCEPTED");
    }
}

impl Drop for W {
    fn drop(&mut self) {
        println!("the deepest stack each script asked here, of 244: {:?}", self.most.borrow());
        println!("the transactions' size, compute mass and storage mass: {:?}", self.sizes.borrow());
    }
}

fn world() -> W {
    let (a, b, c, f) = (kp(1), kp(2), kp(3), kp(9));
    let mut keys = KeySet::new();
    for k in [&a, &b, &c, &f] {
        keys.add_keypair(*k);
    }
    let market = CMarket::testnet(Hash::from_bytes(CID).as_bytes(), [0xc0; 32]);
    let funds = vec![KeyUtxo { outpoint: op(1), amount: 2_000 * KAS as u64, daa: LANDED, key: xk(&f) }];
    let (g, lib) = eb::either_lib_genesis(1, 13 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = eb::either_lib_scripts(&gs.tx, LANDED);
    W { a, b, c, f, keys, lib, scripts, market, most: RefCell::new(BTreeMap::new()), sizes: RefCell::new(BTreeMap::new()), n: RefCell::new(100) }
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

/// A's reserve, opened under the registry's id with 50 KAS.
fn reserve_of_a(w: &W) -> OLive<Reserve> {
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(Hash::from_bytes(OID)), op: op(w.k()), daa: LANDED };
    let f = w.coin(LANDED);
    let (b, r) = eb::reserve_open_bilateral(&w.lib, &anchor, &w.script("KpfResOpenBilateral"), w.xterms(), w.market.committee_id, xk(&w.a), 50 * KAS, 1_000, w.payer(&f)).expect("an opening");
    let sg = w.ok("A's reserve opened", &b);
    find(w, &sg, &r.hash(), r, LANDED)
}

/// The holder's order of the series naming the reserve `sid`, and the writer's naming none.
fn holder_order(tpl: [u8; 32], owner: &Keypair, sid: [u8; 32], units: i64, limit: i64, margin: i64, expiry: i64) -> EitherOrder {
    EitherOrder { tpl, owner: xk(owner), sid, direction: 1, left: units, price: limit, margin, tip: 0, counter_margin: 0, margin_cap: 1_500, min_fill: 0, expiry, fee: 0, first: 0, seed: [1; 8] }
}
fn writer_order(tpl: [u8; 32], owner: &Keypair, units: i64, limit: i64, margin: i64) -> BilateralOrder {
    BilateralOrder { tpl, owner: xk(owner), direction: 2, left: units, price: limit, margin, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [2; 8] }
}
fn live<T>(w: &W, s: T, value: i64) -> OLive<T> {
    OLive { s, value: value as u64, id: Some(Hash::from_bytes(OID)), op: op(w.k()), daa: LANDED }
}

/// P249-O as the match writes it, run at the engine: A behind its reserve `sid`, B at 15, the base 15, 16 KAS held.
fn p249o(w: &W, sid: [u8; 32]) -> OLive<OptionBilateral> {
    let s = w.series();
    let (n, x) = (10 * SC, KAS / 2);
    let l = holder_order(s.hash(), &w.a, sid, n, x, 6 * KAS, 0);
    let r = writer_order(s.hash(), &w.b, n, x, 10 * KAS);
    let (lv, rv) = (live(w, l, 6 * KAS), live(w, r, 10 * KAS));
    let f = w.coin(LANDED);
    let (b, m) = ob::option_match_behind_tx(&w.lib, &s, &lv, &rv, &w.script("KpfOrderMatchBehindOption"), n, x, w.payer(&f)).expect("the match");
    let p = &m.position;
    assert_eq!((p.x.a_margin, p.x.b_margin, p.base, p.holds(), p.moving().len()), (0, 15 * KAS, 15 * KAS, 16 * KAS, 249));
    let sg = w.ok("P249-O matched", &b);
    find(w, &sg, &p.hash(), p.clone(), LANDED)
}

/// The statement `st` stated (landed at its time and 10), then point `point` disputed by `who`: the disputed object.
fn stated_and_disputed(w: &W, pos: &OLive<OptionBilateral>, st: &Statement, said: &[u8], who: &Keypair, point: i64, what: &str) -> OLive<Pointed> {
    let f = w.coin(st.t0 as u64);
    let b = ob::option_state(&w.lib, pos, &w.script("KpfBiStateOptionBehind"), st, said, w.payer(&f)).expect("the statement");
    let sg = w.ok(&format!("{what}: stated"), &b);
    let obj = nth(&sg, 0, *st, st.t0 as u64 + 10);
    let f = w.coin(st.t0 as u64);
    let (bd, q) = tb::bilateral_point(&w.lib, &obj, &w.script("KpfStmtDisputePoint"), xk(who), point, w.payer(&f)).expect("the dispute");
    let sgd = w.ok(&format!("{what}: disputed"), &bd);
    nth(&sgd, 0, q, st.t0 as u64 + 20)
}

/// `b`, an answer RIGHT, told and spent a DAA below `RIGHT_AGE` (decision 352 of docs/DESIGN-STAKE-CAP.md).
fn younger(b: &OBuilt) -> OBuilt {
    let mut c = b.clone();
    let age = kpf_protocol::thin::RIGHT_AGE - 1;
    assert_eq!(c.tx.inputs[0].sequence, age as u64 + 1, "the builder sends the least age");
    let kpf_protocol::oracle_build::OPlan::Contract { args, .. } = &mut c.plans[1] else { panic!("input 1 is a script") };
    args[1] = kpf_protocol::tx::Arg::V(silverscript_abi::ArtifactValue::Bytes(kpf_protocol::state::sm8(age).to_vec()));
    c.tx.inputs[0].sequence = age as u64;
    c
}

/// Point 0 answered with `right` by the end `name`, beside the companion: taken, and the other verdict refused.
fn end_answered(w: &W, q: &OLive<Pointed>, on: &OptionBilateral, tk: &PosWithdraw, name: &str, right: bool, what: &str) {
    let f = w.coin(q.s.st.t0 as u64);
    let (b, v) = ob::option_answer_end(&w.lib, q, on, tk, &w.script(name), &w.script("KpfBiRiskOption"), xk(&w.c), w.payer(&f), None, None).expect("the answer");
    assert_eq!(v, right, "{what}: the model's verdict");
    w.ok(&format!("{what}: point 0 {}", if right { "RIGHT" } else { "WRONG" }), &b);
    if right {
        w.refused(&format!("{what}: point 0 RIGHT before RIGHT_AGE"), &younger(&b));
    }
    let f = w.coin(q.s.st.t0 as u64);
    let (b, _) = ob::option_answer_end(&w.lib, q, on, tk, &w.script(name), &w.script("KpfBiRiskOption"), xk(&w.c), w.payer(&f), Some(!right), None).expect("the answer");
    w.refused(&format!("{what}: point 0 answered the other way"), &b);
}

/// A statement of `kind` on `side` with `tk` said, its outputs as its end computes them where its rules but the forged
/// one held: what a forger states.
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

/// The trace of `side`'s statement at the price `p` of `t0` (one leg).
fn tk_of(pos: &OptionBilateral, kind: i64, side: i64, amount: i64, p: i64, t0: i64, cut: (i64, i64)) -> PosWithdraw {
    let rows = pos.trace(&[p], t0, if kind == KIND_WITHDRAW || cut.1 != 0 { 0 } else { 1 }, cut, None);
    if cut.1 != 0 {
        PosWithdraw::of_cut(side, amount, rows, cut.0, pos.legs[0].scale, cut.1)
    } else if kind == KIND_WITHDRAW {
        PosWithdraw { side, amount, rows, skip: 0, leave: None }
    } else {
        PosWithdraw { side, amount, rows, skip: 1, leave: Some(os::leave_of(&pos.legs[0])) }
    }
}

const T0: i64 = 8_000;

/// The entry (4.2): the match writes the 249 form, the holder's order paying the premium and a least out of its own
/// coins, no reserve spent; a series' order naming a reserve is ended by its owner (a holder's at any time, a writer's
/// from its rest and open minute) and by anyone at its expiry.
#[test]
fn behind_entry() {
    let w = world();
    let r = reserve_of_a(&w);
    let sid = r.s.sid;
    let pos = p249o(&w, sid);
    assert_eq!(pos.value, 16 * KAS as u64, "the position holds B's 15 and A's least");
    assert_eq!(pos.s.sid_a, sid);

    // A holder's order whose margin holds the premium and not the least: refused by the model, and at the engine.
    let s = w.series();
    let (n, x) = (10 * SC, KAS / 2);
    let l = holder_order(s.hash(), &w.a, sid, n, x, 6 * KAS - 1, 0);
    let rr = writer_order(s.hash(), &w.b, n, x, 10 * KAS);
    assert!(obh::option_match_behind(&s, &l, 6 * KAS, &rr, 10 * KAS, n, x, [LANDED as i64; 2]).is_err(), "short of the premium and a least");
    let good = holder_order(s.hash(), &w.a, sid, n, x, 6 * KAS, 0);
    let m = obh::option_match_behind(&s, &good, 6 * KAS, &rr, 10 * KAS, n, x, [LANDED as i64; 2]).expect("the model's match");
    let f = w.coin(LANDED);
    let b = ob::option_match_behind_as(&w.lib, &s.bytes(), &live(&w, l, 6 * KAS), &live(&w, rr, 10 * KAS), &w.script("KpfOrderMatchBehindOption"), n, x, &m, w.payer(&f)).expect("the forged match");
    w.refused("a holder's order short of a least", &b);
    // A holder's order that names no reserve: O1's match, not this one.
    let none = holder_order(s.hash(), &w.a, [0; 32], n, x, 6 * KAS, 0);
    assert!(obh::option_match_behind(&s, &none, 6 * KAS, &rr, 10 * KAS, n, x, [LANDED as i64; 2]).is_err());

    // The holder's order ended by its owner before its expiry: no reserve is spent by its match, so no rule holds it.
    let held = holder_order(s.hash(), &w.a, sid, n, x, 6 * KAS, 9_000);
    let f = w.coin(LANDED);
    let (b, k) = ob::option_order_end_tx(&w.lib, &s.bytes(), &live(&w, held, 6 * KAS), &w.script("KpfOrderEndHeldOption"), true, w.payer(&f)).expect("the owner's end");
    assert_eq!(k, 0);
    w.ok("a holder's order naming a reserve ended by its owner", &b);
    // By anyone at its expiry.
    let f = w.coin(LANDED);
    let (b, _) = ob::option_order_end_tx(&w.lib, &s.bytes(), &live(&w, held, 6 * KAS), &w.script("KpfOrderEndHeldOption"), false, w.payer(&f)).expect("anyone's end");
    assert_eq!(b.tx.lock_time, 9_000);
    w.ok("a holder's order naming a reserve ended by anyone at its expiry", &b);
    let mut early = b.clone();
    early.tx.lock_time = 8_999;
    w.refused("anyone's end before the expiry", &early);
    // A writer's order naming a reserve is firm (step O3b, decision 103): not ended as a holder's is.
    let writer = EitherOrder { direction: 2, ..held };
    assert!(obh::order_end(&writer, 6 * KAS, LANDED as i64, true).is_err(), "a writer's order's end is firm");
    let f = w.coin(LANDED);
    let mut tx = ob::option_order_end_tx(&w.lib, &s.bytes(), &live(&w, held, 6 * KAS), &w.script("KpfOrderEndHeldOption"), true, w.payer(&f)).expect("the holder's end").0;
    tx = set_object(&w, &tx, 0, &writer.hash());
    w.refused("a writer's order ended as a holder's, no reserve shown", &tx);
}

/// The object at input `i` of `b` made of the state `h` (a test's forgery: the same transaction spending another
/// object).
fn set_object(w: &W, b: &OBuilt, i: usize, h: &[u8; 32]) -> OBuilt {
    let mut c = b.clone();
    let redeem = kpf_protocol::thin_artifacts::kit().object(&w.lib, h);
    c.entries[i] = kaspa_consensus_core::tx::UtxoEntry::new(c.entries[i].amount, kaspa_txscript::pay_to_script_hash_script(&redeem), c.entries[i].block_daa_score, false, c.entries[i].covenant_id);
    match &mut c.plans[i] {
        kpf_protocol::oracle_build::OPlan::Contract { redeem: r, .. } => *r = redeem,
        _ => panic!("input {i} is not an object"),
    }
    c
}

/// B at 9 (2.6, 4; review R2, N1) on the 249 form: R is a sompi, W 5.25, so B withdraws 9.75 and not 9.76. The holder
/// behind takes nothing out.
#[test]
fn behind_withdrawals() {
    let w = world();
    let pos = p249o(&w, [0x5a; 32]);
    let p9 = 9 * KAS;
    assert_eq!(pos.s.take_max(2, &[p9], T0), 975_000_000, "B keeps W 5.25 of its 15");
    assert_eq!(pos.s.take_max(1, &[p9], T0), 0, "the holder behind takes nothing out");
    let s = pos.s.take(2, 975_000_000, &[p9], T0, pos.value as i64, (0, 0), None).unwrap_or_else(|e| panic!("B's 9.75: {e}"));
    let after = s.after.clone().expect("the position after");
    assert_eq!((after.x.b_margin, after.legs[0].entry), (15 * KAS - 975_000_000, 10 * KAS), "the leg is not entered again");
    let bound = pos.s.bound_by(KIND_WITHDRAW, 2, T0, &xk(&w.b));
    let q = stated_and_disputed(&w, &pos, &s.st, &s.tk.said(), &w.a, 0, "B's 9.75 at 9");
    end_answered(&w, &q, &bound, &s.tk, "KpfBiAnswerWithdrawOptionBehind", true, "B's 9.75 at 9");
    assert!(pos.s.take(2, 975_000_001, &[p9], T0, pos.value as i64, (0, 0), None).is_err(), "a sompi more is refused by the tool");
    let tk = tk_of(&pos.s, KIND_WITHDRAW, 2, 976_000_000, p9, T0, (0, 0));
    let st = forged(&pos.s, KIND_WITHDRAW, &tk, T0, pos.value as i64, xk(&w.b));
    let q = stated_and_disputed(&w, &pos, &st, &tk.said(), &w.a, 0, "B's 9.76 at 9, forged");
    end_answered(&w, &q, &bound, &tk, "KpfBiAnswerWithdrawOptionBehind", false, "B's 9.76 at 9");

    // The holder behind: its withdrawal refused by the tool, and a statement of it refused by the script.
    assert!(pos.s.take(1, KAS, &[p9], T0, pos.value as i64, (0, 0), None).is_err());
    assert!(pos.s.take(1, 0, &[p9], T0, pos.value as i64, (0, 0), Some(1)).is_err(), "no line is written behind a reserve");
    let mut st = st;
    st.stater_key = xk(&w.a);
    let tk = PosWithdraw { side: 1, ..tk };
    st.arg = tk.arg();
    let f = w.coin(T0 as u64);
    let b = ob::option_state(&w.lib, &pos, &w.script("KpfBiStateOptionBehind"), &st, &tk.said(), w.payer(&f)).expect("the statement");
    w.refused("the holder behind's withdrawal", &b);
}

/// 3.3 on the 249 form: at 11.1 B's least step RIGHT, its payment (A's due on the cut and the fee) to A's key; the whole
/// there WRONG (a step restores); at 11.45 none restores and the whole is RIGHT.
#[test]
fn behind_steps_and_the_whole() {
    let w = world();
    let pos = p249o(&w, [0x5a; 32]);
    let p = 1_110_000_000;
    let s = pos.s.step(2, 1, &[p], T0, pos.value as i64).expect("B's step");
    let u = s.tk.cut();
    assert!(u > 3 * SC && u <= 4 * SC, "the least step cuts between three units and four (of base units: {u})");
    let after = s.after.clone().expect("the position after");
    assert_eq!((after.legs[0].size, after.legs[0].entry), (10 * SC - u, 10 * KAS), "the cut leaves the leg u fewer, entered as it was");
    let pay = s.st.outs.list().get(1).copied().expect("a payment to A");
    assert_eq!(pay.to, xk(&w.a));
    assert_eq!(after.x.b_margin, 15 * KAS - pay.value);
    let bound = pos.s.bound_by(KIND_LIQUIDATE, 2, T0, &xk(&w.a));
    let q = stated_and_disputed(&w, &pos, &s.st, &s.tk.said(), &w.b, 0, "B's step at 11.1");
    end_answered(&w, &q, &bound, &s.tk, "KpfBiAnswerWithdrawOptionBehind", true, "B's step at 11.1");
    for (u, what) in [(u - 1, "a base unit less"), (u + 1, "a base unit more")] {
        let mut tk = tk_of(&pos.s, KIND_LIQUIDATE, 2, 0, p, T0, (1, u));
        let nw = tk.rows[0].wa.max(tk.rows[0].wb);
        tk.amount = (kpf_protocol::options::quote(u, SC, p) as i64 * 50 / 10_000).max(os::FEE_MIN).min(nw * 50 / 10_000);
        let st = forged(&pos.s, KIND_LIQUIDATE, &tk, T0, pos.value as i64, xk(&w.a));
        let q = stated_and_disputed(&w, &pos, &st, &tk.said(), &w.b, 0, what);
        end_answered(&w, &q, &bound, &tk, "KpfBiAnswerWithdrawOptionBehind", false, &format!("a step of {what} at 11.1"));
    }
    // The step, undisputed, applied: A's key is paid.
    let f = w.coin(T0 as u64);
    let b = ob::option_state(&w.lib, &pos, &w.script("KpfBiStateOptionBehind"), &s.st, &s.tk.said(), w.payer(&f)).expect("the statement");
    let sg = w.ok("B's step at 11.1: stated", &b);
    // (A member reads the statement's own transaction of this form too: decision 357.)
    let shown = kpf_protocol::post::states_shown(&sg.tx).pop().expect("the statement's own transaction is read");
    assert!(shown.script == "KpfBiStateOptionBehind" && shown.holds(&kpf_protocol::post::legs_in(&sg.tx.payload).expect("its legs")));
    let obj = nth(&sg, 0, s.st, T0 as u64 + 10);
    let f = w.coin(T0 as u64 + 1_000);
    let b = tb::bilateral_apply(&w.lib, &obj, &w.script("KpfStmtApply"), w.payer(&f)).expect("the apply");
    let sg = w.ok("B's step at 11.1: applied", &b);
    assert!(sg.tx.outputs.iter().any(|o| o.script_public_key == kpf_protocol::tx::p2pk_spk(&xk(&w.a)) && o.value == pay.value as u64), "A's key is paid its due on the cut and the fee");
    assert!(sg.tx.outputs.iter().any(|o| o.script_public_key == hash_spk(&w.lib, &after.hash())), "the position goes on");

    // The whole at 11.1, forged: WRONG (a step restores, the companion finds it).
    let mut tk = tk_of(&pos.s, KIND_LIQUIDATE, 2, 0, p, T0, (0, 0));
    tk.amount = tk.rows[0].wa.max(tk.rows[0].wb) * 50 / 10_000;
    let hd = risk_head(&bound, KIND_LIQUIDATE, T0, &tk.said()).expect("a head");
    assert_eq!(hd.found, 1, "a cut restores B at 11.1");
    let st = forged(&pos.s, KIND_LIQUIDATE, &tk, T0, pos.value as i64, xk(&w.a));
    let q = stated_and_disputed(&w, &pos, &st, &tk.said(), &w.b, 0, "the whole at 11.1");
    end_answered(&w, &q, &bound, &tk, "KpfBiAnswerCloseOptionBehind", false, "the whole at 11.1");
    // At 11.45 no cut restores: the whole is the tool's and RIGHT, the note to A's reserve holding A's due and the fee.
    let p = 1_145_000_000;
    assert!(pos.s.step(2, 1, &[p], T0, pos.value as i64).is_err(), "no step restores B at 11.45");
    let s = pos.s.liquidate(2, &[p], T0, pos.value as i64).expect("the whole at 11.45");
    let note = s.st.outs.list()[0];
    assert!(!note.key && note.to == obh::holder_note(&pos.s.sid_a));
    let q = stated_and_disputed(&w, &pos, &s.st, &s.tk.said(), &w.b, 0, "the whole at 11.45");
    end_answered(&w, &q, &bound, &s.tk, "KpfBiAnswerCloseOptionBehind", true, "the whole at 11.45");
}

/// 2.7 and 2.8 on the 249 form: a close before D is WRONG at its row; at D A's close at 11 is RIGHT, its price RIGHT by
/// the day note; applied, the note to A's reserve holds A's least and its due, 11 KAS, and B is paid 5; the note
/// applied to the reserve brings it 10.8 KAS (its least to whoever applies it).
#[test]
fn behind_the_day() {
    let w = world();
    let r = reserve_of_a(&w);
    let pos = p249o(&w, r.s.sid);
    let d = pos.s.legs[0].day;
    let p11 = 11 * KAS;
    assert!(pos.s.close(1, &[p11], T0, pos.value as i64).is_err(), "the tool refuses a close before the day");
    let tk = tk_of(&pos.s, KIND_CLOSE, 1, 0, p11, T0, (0, 0));
    let st = forged(&pos.s, KIND_CLOSE, &tk, T0, pos.value as i64, xk(&w.a));
    let bound = pos.s.bound_by(KIND_CLOSE, 1, T0, &xk(&w.a));
    let q = stated_and_disputed(&w, &pos, &st, &tk.said(), &w.b, 1, "A's close before D");
    let f = w.coin(T0 as u64);
    let (b, v) = ob::option_answer_row(&w.lib, &q, &bound, &tk, &w.script("KpfBiAnswerRowOption"), xk(&w.c), w.payer(&f), None).expect("the row");
    assert!(!v, "a close before the day is wrong at the option's row");
    w.ok("A's close before D: row 1 WRONG", &b);

    // At D: the close, its end and its price by the day note.
    let s = pos.s.close(1, &[p11], d, pos.value as i64).expect("A's close at D");
    let outs: Vec<(bool, i64)> = s.st.outs.list().iter().map(|o| (o.key, o.value)).collect();
    assert_eq!(outs, vec![(false, 11 * KAS), (true, 5 * KAS)], "the note to A's reserve 11 (its least and 10), B 5");
    let bound = pos.s.bound_by(KIND_CLOSE, 1, d, &xk(&w.a));
    let q = stated_and_disputed(&w, &pos, &s.st, &s.tk.said(), &w.b, 0, "A's close at D");
    end_answered(&w, &q, &bound, &s.tk, "KpfBiAnswerCloseOptionBehind", true, "A's close at D");
    let note = OLive { s: DayNote { committee: CID, market: w.market.id(), day: d, price: p11, spread: 10, lo: p11, hi: p11 }, value: KAS as u64, id: Some(Hash::from_bytes(CID)), op: op(w.k()), daa: d as u64 };
    let q = stated_and_disputed(&w, &pos, &s.st, &s.tk.said(), &w.b, 2, "A's close at D, its price");
    let f = w.coin(d as u64);
    let (b, v) = ob::option_answer_price(&w.lib, &q, &bound, &s.tk, &w.script("KpfBiAnswerPriceOption"), OptionPriceSource::Day(&note), xk(&w.c), w.payer(&f), None).expect("the price");
    assert!(v);
    w.ok("A's close at D: its price RIGHT by the day note", &b);
    let q = stated_and_disputed(&w, &pos, &s.st, &s.tk.said(), &w.b, 1, "A's close at D, its row");
    let f = w.coin(d as u64);
    let (b, v) = ob::option_answer_row(&w.lib, &q, &bound, &s.tk, &w.script("KpfBiAnswerRowOption"), xk(&w.c), w.payer(&f), None).expect("the row");
    assert!(v);
    w.ok("A's close at D: row 1 RIGHT", &b);
    // B's close at D is the same end: RIGHT (the option has ended, R nothing).
    let sb = pos.s.close(2, &[p11], d, pos.value as i64).expect("B's close at D");
    assert_eq!(sb.st.outs, s.st.outs);

    // Undisputed, the close is applied: the note to A's reserve, B paid 5.
    let f = w.coin(d as u64);
    let b = ob::option_state(&w.lib, &pos, &w.script("KpfBiStateOptionBehind"), &s.st, &s.tk.said(), w.payer(&f)).expect("the statement");
    let sg = w.ok("A's close at D: stated", &b);
    let obj = nth(&sg, 0, s.st, d as u64 + 10);
    let f = w.coin(d as u64 + 1_000);
    let b = tb::bilateral_apply(&w.lib, &obj, &w.script("KpfStmtApply"), w.payer(&f)).expect("the apply");
    let sg = w.ok("A's close at D: applied", &b);
    assert!(sg.tx.outputs.iter().any(|o| o.script_public_key == kpf_protocol::tx::p2pk_spk(&xk(&w.b)) && o.value == 5 * KAS as u64), "B is paid 5");
    let n = ob::holder_note_of(&pos.s);
    assert_eq!(n.hash(), obh::holder_note(&pos.s.sid_a));
    let note: OLive<EitherNote> = find(&w, &sg, &n.hash(), n, d as u64 + 20);
    assert_eq!(note.value, 11 * KAS as u64);
    // The note applied to A's reserve: coins brought to it, less the least of whoever applies it.
    let f = w.coin(d as u64 + 30);
    let (b, a) = eb::apply_behind(&w.lib, &r, &note, &[], &w.script("KpfResApplyLeftBilateral"), w.payer(&f)).expect("the note applied");
    assert_eq!((a.paid, a.to_key), (0, 0));
    assert_eq!(a.reserve.held - r.s.held, 11 * KAS - BEHIND_LEAST / 5, "10.8 KAS come into A's reserve");
    w.ok("the note applied to A's reserve", &b);
}

/// S1 on the 249 form: either side's statement stakes 3 KAS on P249-O (twice the base of 15 at 10 %).
#[test]
fn behind_bond() {
    let w = world();
    let pos = p249o(&w, [0x5a; 32]);
    assert_eq!((pos.s.bond_of(1), pos.s.bond_of(2)), (300_000_000, 300_000_000));
    let s = pos.s.take(2, KAS, &[9 * KAS], T0, pos.value as i64, (0, 0), None).expect("B's 1 KAS");
    assert_eq!(s.st.bond, 300_000_000);
    // The position file of the 249 form reads back as it was written.
    let o = os::OptionObj::Position(pos.s.clone());
    assert_eq!(os::OptionObj::decode(&o.encode()).expect("read back"), o);
    let st = os::OptionObj::Statement { on: pos.s.bound_by(KIND_WITHDRAW, 2, T0, &xk(&w.b)), st: s.st, said: s.tk.said() };
    assert_eq!(os::OptionObj::decode(&st.encode()).expect("read back"), st);
}

/// The library of 86, the seven's bytes and the transactions' masses.
#[test]
fn behind_sizes_and_masses() {
    let names = tb::bilateral_lib_names();
    assert_eq!(names.len(), 132);
    assert!(kpf_protocol::option_artifacts::OPTION_BEHIND.iter().all(|n| names.contains(n)), "a library of the live forms holds them");
    assert!(kpf_protocol::option_artifacts::OPTION_WRITER.iter().all(|n| names.contains(n)), "a library of the live forms holds them");
    for n in kpf_protocol::option_artifacts::OPTION_BEHIND.iter().chain(kpf_protocol::option_artifacts::OPTION_WRITER.iter()).chain(["KpfBiRiskOption", "KpfBiAnswerRowOption", "KpfBiAnswerPriceOption"].iter()) {
        println!("{n}: {} bytes", kpf_protocol::option_artifacts::script(n).map(|c| c.len()).unwrap_or(0));
    }
    println!("a copy of the library holds {} KAS a script", tb::bilateral_lib_copy_least(1) as f64 / 1e8);
    let w = world();
    let pos = p249o(&w, [0x5a; 32]);
    let d = pos.s.legs[0].day;
    let s = pos.s.close(1, &[11 * KAS], d, pos.value as i64).expect("A's close at D");
    let bound = pos.s.bound_by(KIND_CLOSE, 1, d, &xk(&w.a));
    let q = stated_and_disputed(&w, &pos, &s.st, &s.tk.said(), &w.b, 0, "the close");
    end_answered(&w, &q, &bound, &s.tk, "KpfBiAnswerCloseOptionBehind", true, "the close");
}

// ---------------------------------------------------------------- the writer behind its reserve (O3b)

/// A reserve of `owner`, opened under the registry's id with `held`, and the seed its id is of.
fn reserve_of(w: &W, owner: &Keypair, held: i64) -> (OLive<Reserve>, [u8; 32]) {
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(Hash::from_bytes(OID)), op: op(w.k()), daa: LANDED };
    let f = w.coin(LANDED);
    let (b, r) = eb::reserve_open_bilateral(&w.lib, &anchor, &w.script("KpfResOpenBilateral"), w.xterms(), w.market.committee_id, xk(owner), held, 1_000, w.payer(&f)).expect("an opening");
    let sg = w.ok("a reserve opened", &b);
    (find(w, &sg, &r.hash(), r, LANDED), kpf_protocol::thin_build::reserve_seed(&anchor))
}

/// The holder's order of the series facing a writer behind (direction 21), naming no reserve, and the writer's naming
/// its reserve `sid`, firm a minute after its rest (its expiry).
fn facing_order(tpl: [u8; 32], owner: &Keypair, units: i64, limit: i64, margin: i64) -> EitherOrder {
    EitherOrder { tpl, owner: xk(owner), sid: [0; 32], direction: 21, left: units, price: limit, margin, tip: 0, counter_margin: 0, margin_cap: 1_500, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [1; 8] }
}
fn writer_behind_order(tpl: [u8; 32], owner: &Keypair, sid: [u8; 32], units: i64, limit: i64) -> EitherOrder {
    EitherOrder { tpl, owner: xk(owner), sid, direction: 2, left: units, price: limit, margin: BEHIND_LEAST, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: LANDED as i64 + 1_200, fee: 0, first: 0, seed: [2; 8] }
}

/// P249-W, the page's example with the writer behind: A holds a call of 10 units at K 10 and x 0.5 from B, behind its
/// reserve `r` (its id of `seed`); A's order brings 5.2 KAS, the premium of 5 into B's reserve; run at the engine. The
/// position and the reserve after the take.
fn p249w(w: &W, r: &OLive<Reserve>, seed: [u8; 32]) -> (OLive<OptionBilateral>, OLive<Reserve>, obh::OptionWritten) {
    let s = w.series();
    let (n, x) = (10 * SC, KAS / 2);
    let l = facing_order(s.hash(), &w.a, n, x, 52 * KAS / 10);
    let o = writer_behind_order(s.hash(), &w.b, r.s.sid, n, x);
    let f = w.coin(LANDED);
    let wr = ob::Writer { reserve: r, seed, row: 0, take: &w.script("KpfResTakeOption") };
    let (b, m) = ob::option_match_written_tx(&w.lib, &s, &live(w, l, 52 * KAS / 10), &live(w, o, BEHIND_LEAST), &w.script("KpfOrderMatchBehindOption"), &wr, n, x, w.payer(&f)).expect("the writer's match");
    let sg = w.ok("P249-W matched", &b);
    (find(w, &sg, &m.position.hash(), m.position.clone(), LANDED), find(w, &sg, &m.reserve.hash(), m.reserve, LANDED), m)
}

/// The statement `st` stated showing the writer's reserve `shown` where given (landed at its time and 10), then point
/// `point` disputed by `who`: the disputed object, the statement's object and the reserve as the statement wrote it
/// again.
#[allow(clippy::too_many_arguments)]
fn stated_shown(w: &W, pos: &OLive<OptionBilateral>, st: &Statement, said: &[u8], shown: Option<&OLive<Reserve>>, who: &Keypair, point: i64, what: &str) -> (OLive<Pointed>, OLive<Statement>, Option<OLive<Reserve>>) {
    let f = w.coin(st.t0 as u64);
    let b = ob::option_state_shown(&w.lib, pos, &w.script("KpfBiStateOptionBehind"), st, said, shown, w.payer(&f)).expect("the statement");
    let sg = w.ok(&format!("{what}: stated"), &b);
    let obj = nth(&sg, 0, *st, st.t0 as u64 + 10);
    let again = shown.map(|r| find(w, &sg, &r.s.hash(), r.s, st.t0 as u64 + 10));
    let f = w.coin(st.t0 as u64);
    let (bd, q) = tb::bilateral_point(&w.lib, &obj, &w.script("KpfStmtDisputePoint"), xk(who), point, w.payer(&f)).expect("the dispute");
    let sgd = w.ok(&format!("{what}: disputed"), &bd);
    (nth(&sgd, 0, q, st.t0 as u64 + 20), obj, again)
}

/// A statement of the cell b with the outputs and the bond given (a forger's: what the model would refuse).
fn stmt_b(pos: &OptionBilateral, kind: i64, tk: &PosWithdraw, t0: i64, held: i64, stater: [u8; 32], outs: kpf_protocol::thin::Outs, bond: i64) -> Statement {
    let own = pos.x.key_of(tk.side) == Some(stater);
    let bound = if own { pos.bound_by(kind, tk.side, t0, &stater) } else { pos.clone() };
    Statement { position: bound.hash(), dispute_period: pos.x.dispute_period, max_delay: pos.x.t.late_daa, kind, t0, arg: tk.arg(), outs, bond, stater_key: stater, held }
}

/// The entry (4.3): the match writes the 249 form with B behind its reserve, the reserve taking the call's row (short
/// 10 units at K, the premium into it, F at K + x); the built withdrawal keeps (limit - K) n of a call and K n of a
/// put; the gate at K + x and the premium counted; a holder's order that does not face a reserve refused; the writer's
/// order firm, ended by its owner after its rest and open minute and the quiet, by anyone at its expiry.
#[test]
fn writer_entry() {
    let w = world();
    let (r, seed) = reserve_of(&w, &w.b, 50 * KAS);
    let (pos, rb, m) = p249w(&w, &r, seed);
    let p = &pos.s;
    assert!(p.writer_behind() && !p.holder_behind() && p.moving().len() == 249);
    assert_eq!((p.x.a_margin, p.x.b_margin, p.base, p.holds(), pos.value), (KAS / 5, 0, 1_575_000_000, 12 * KAS / 10, 12 * KAS as u64 / 10), "A at 0.2, the base A's cap of N_s 105, the position holding 1.2");
    assert_eq!(m.premium, 5 * KAS);
    let row = rb.s.rows[0];
    assert_eq!((row.net, row.gross, row.entered), (-10 * SC, 10 * SC, 100 * KAS), "a written call a short row of 10 at K");
    assert_eq!((rb.s.held, rb.s.basis, rb.s.floors(), rb.value), (55 * KAS, -100 * KAS, 525_000_000, r.value + 5 * KAS as u64), "the premium in; F 5 % of (K + x) n");
    // The built withdrawal keeps what the call can owe at the most: the limit less K, of its units.
    let limit = w.market.p.price_max;
    assert_eq!(kpf_protocol::either::kept(&rb.s), Some(kpf_protocol::bilateral::worth(10 * SC, limit, SC) - 100 * KAS));
    // A put is a long row at K: it keeps K n.
    let put = Series { code: kpf_protocol::options::PUT, ..w.series() };
    let pt = obh::take_written(&r.s, &put.leg(10 * SC, KAS / 2), 0, 5 * KAS).expect("a written put taken");
    assert_eq!((pt.rows[0].net, kpf_protocol::either::kept(&pt), pt.floors()), (10 * SC, Some(100 * KAS), 500_000_000), "a written put keeps K n, F 5 % of K n");
    // The gate: the call's row at K + x at 5.5 % on the net and 3.13 % on the gross, 9.0615 KAS, the premium counted.
    let leg = w.series().leg(10 * SC, KAS / 2);
    assert_eq!(obh::written_floor_in(&w.xterms(), &leg, 10 * KAS), Some(525_000_000));
    let at = |h: i64| obh::take_written(&Reserve { held: h, ..r.s }, &leg, 0, 5 * KAS).is_ok();
    assert!(at(406_150_000) && !at(406_149_999), "the gate holds 9.0615 KAS with the premium's 5");
    let thin = OLive { s: Reserve { held: 406_150_000, ..r.s }, value: 406_150_000, id: Some(Hash::from_bytes(OID)), op: op(w.k()), daa: LANDED };
    let s = w.series();
    let (n, x) = (10 * SC, KAS / 2);
    let l = facing_order(s.hash(), &w.a, n, x, 52 * KAS / 10);
    let o = writer_behind_order(s.hash(), &w.b, r.s.sid, n, x);
    let take = w.script("KpfResTakeOption");
    let wr = ob::Writer { reserve: &thin, seed, row: 0, take: &take };
    let f = w.coin(LANDED);
    let (b, mt) = ob::option_match_written_tx(&w.lib, &s, &live(&w, l, 52 * KAS / 10), &live(&w, o, BEHIND_LEAST), &w.script("KpfOrderMatchBehindOption"), &wr, n, x, w.payer(&f)).expect("the match at the gate");
    w.ok("the writer's match at the gate", &b);
    let thinner = OLive { s: Reserve { held: 406_149_999, ..r.s }, value: 406_149_999, ..thin };
    let wr = ob::Writer { reserve: &thinner, seed, row: 0, take: &take };
    let forged = obh::OptionWritten { reserve: Reserve { held: mt.reserve.held - 1, ..mt.reserve }, ..mt.clone() };
    let f = w.coin(LANDED);
    let b = ob::option_match_written_as(&w.lib, &s.bytes(), &live(&w, l, 52 * KAS / 10), &live(&w, o, BEHIND_LEAST), &w.script("KpfOrderMatchBehindOption"), &wr, n, x, &forged, w.payer(&f)).expect("the forged match");
    w.refused("a writer's reserve a sompi below its gate", &b);
    // A holder's order that does not say it faces a side behind: refused by the model and the scripts.
    let plain = EitherOrder { direction: 1, ..l };
    assert!(obh::option_match_written(&s, &plain, 52 * KAS / 10, &o, BEHIND_LEAST, n, x, [LANDED as i64; 2], &r.s, 0).is_err());
    let wr = ob::Writer { reserve: &r, seed, row: 0, take: &take };
    let f = w.coin(LANDED);
    let forged = obh::OptionWritten { position: m.position.clone(), ..m.clone() };
    let b = ob::option_match_written_as(&w.lib, &s.bytes(), &live(&w, plain, 52 * KAS / 10), &live(&w, o, BEHIND_LEAST), &w.script("KpfOrderMatchBehindOption"), &wr, n, x, &forged, w.payer(&f)).expect("the forged match");
    w.refused("a holder's order that does not face a side behind", &b);

    // The writer's order is firm: ended by its owner from its rest and open minute (and twice the quiet after its
    // reserve and the copies), not a DAA before; by anyone at its expiry, a minute after its rest.
    let order = live(&w, o, BEHIND_LEAST + KAS);
    let f = w.coin(LANDED);
    let (b, k) = ob::option_order_end_firm_tx(&w.lib, &s.bytes(), &order, &w.script("KpfOrderMatchBehindOption"), &r, &take, &w.script("KpfOrderEndFirmOption"), true, w.payer(&f)).expect("the owner's firm end");
    assert_eq!((b.tx.lock_time, k), (LANDED + 1_200, 0));
    w.ok("a writer's order naming its reserve ended by its owner after its open minute", &b);
    let mut early = b.clone();
    early.tx.lock_time = LANDED + 1_199;
    w.refused("a writer's order ended by its owner within its open minute", &early);
    let f = w.coin(LANDED);
    let (b, _) = ob::option_order_end_firm_tx(&w.lib, &s.bytes(), &order, &w.script("KpfOrderMatchBehindOption"), &r, &take, &w.script("KpfOrderEndFirmOption"), false, w.payer(&f)).expect("anyone's firm end");
    assert_eq!(b.tx.lock_time, LANDED + 1_200);
    w.ok("a writer's order naming its reserve ended by anyone at its expiry", &b);
}

const P12: i64 = 12 * KAS;

/// The holder's mark (4.3, decisions 94, 100, 101): at 12 A's gain of 20 KAS moves out of B's reserve into A's margin,
/// the call entered again at 12; the bond counts the ask (20, the reserve shown: 4 KAS); point 0 RIGHT; a mark taking
/// above A's floor WRONG; applied, the reserve's held and basis 20 less, the row's entries at 12, F at 12.5; a mark
/// writing the exercised line, or one the reserve cannot pay, given back; `back` after a grid step.
#[test]
fn writer_mark() {
    let w = world();
    let (r, seed) = reserve_of(&w, &w.b, 50 * KAS);
    let (pos, rb, _) = p249w(&w, &r, seed);
    let held = pos.value as i64;
    assert_eq!(pos.s.take_max(1, &[P12], T0), KAS / 5 - 1, "A takes its 0.2 less a sompi, its banked gain kept whole");
    assert_eq!(pos.s.take_max(2, &[P12], T0), 0, "the writer behind takes nothing out of the position");
    assert!(obh::mark_by(&pos.s, 0, P12, T0, held, None).is_err(), "an ask of 20 above the position's 1.2 shows the reserve");
    let s = obh::mark_by(&pos.s, 0, P12, T0, held, Some(rb.s.held)).expect("A's mark at 12");
    assert_eq!(s.st.bond, 400_000_000, "twice the ask of 20 at 10 %");
    let after = s.after.clone().expect("the position after");
    assert_eq!((after.x.a_margin, after.legs[0].entry), (20 * KAS + KAS / 5, P12));
    let bound = pos.s.bound_by(KIND_WITHDRAW, 1, T0, &xk(&w.a));
    let (q, _, _) = stated_shown(&w, &pos, &s.st, &s.tk.said(), Some(&rb), &w.b, 0, "A's mark at 12");
    end_answered(&w, &q, &bound, &s.tk, "KpfBiAnswerWithdrawOptionBehind", true, "A's mark at 12");
    // A mark that takes A's whole 0.2, a sompi above its floor: WRONG at point 0.
    let rows = pos.s.trace(&[P12], T0, 0, (0, 0), None);
    let tk = PosWithdraw { side: 1, amount: KAS / 5, rows, skip: 0, leave: None };
    let hd = risk_head(&bound, KIND_WITHDRAW, T0, &tk.said()).expect("a head");
    let lax = RiskHead { lsn: 0, ..hd };
    let (outs, _) = withdraw_end(&bound, KIND_WITHDRAW, T0, &tk, &xk(&w.a), held, &lax, None).expect("the forged outputs");
    let st = stmt_b(&pos.s, KIND_WITHDRAW, &tk, T0, held, xk(&w.a), outs, 400_000_000);
    let (q, _, _) = stated_shown(&w, &pos, &st, &tk.said(), Some(&rb), &w.b, 0, "A's mark of 0.2");
    end_answered(&w, &q, &bound, &tk, "KpfBiAnswerWithdrawOptionBehind", false, "A's mark of 0.2");

    // Undisputed, the mark is applied with B's reserve.
    let (_, obj, again) = stated_shown(&w, &pos, &s.st, &s.tk.said(), Some(&rb), &w.b, 2, "A's mark at 12, applied");
    let rb2 = again.expect("the reserve again");
    let f = w.coin(T0 as u64 + 1_000);
    let (b, ma) = ob::option_mark_apply_tx(&w.lib, &obj, &bound, &s.tk, &rb2, &w.script("KpfBiApplyWithdrawOptionBehind"), w.payer(&f)).expect("the apply");
    assert!(ma.whole);
    assert_eq!((ma.value, ma.to, ma.moved), (held + 20 * KAS, after.hash(), -20 * KAS));
    let rs = &ma.reserve;
    assert_eq!((rs.held, rs.basis, rs.rows[0].entered, rs.floors()), (35 * KAS, -120 * KAS, 120 * KAS, 625_000_000), "the reserve 20 less, the call counted at 12, F 5 % of 12.5 x 10");
    let limit = w.market.p.price_max;
    assert_eq!(kpf_protocol::either::kept(rs), Some(kpf_protocol::bilateral::worth(10 * SC, limit, SC) - 120 * KAS), "the withdrawal keeps the limit less 12: what the call can still owe");
    let sg = w.ok("A's mark at 12: applied", &b);
    assert!(sg.tx.outputs.iter().any(|o| o.script_public_key == hash_spk(&w.lib, &after.hash()) && o.value == (held + 20 * KAS) as u64), "A's margin holds its gain");
    // The same mark, given back where the reserve holds less than the gain and F at 12.5.
    let poor = OLive { s: Reserve { held: 26 * KAS, ..rb2.s }, ..rb2.clone() };
    let f = w.coin(T0 as u64 + 1_000);
    let (b, ma) = ob::option_mark_apply_tx(&w.lib, &obj, &bound, &s.tk, &poor, &w.script("KpfBiApplyWithdrawOptionBehind"), w.payer(&f)).expect("the apply, given back");
    assert!(!ma.whole);
    w.ok("A's mark at 12 given back: the reserve holds 26, below the gain and F", &b);
    // A mark that writes the exercised line: answered RIGHT at its end (its floor holds), given back at its apply.
    let rows = pos.s.trace(&[P12], T0, 0, (0, 0), Some((1, 1)));
    let tk = PosWithdraw { side: 1, amount: 0, rows, skip: 0, leave: None };
    let hd = risk_head(&bound, KIND_WITHDRAW, T0, &tk.said()).expect("a head");
    let (outs, _) = withdraw_end(&bound, KIND_WITHDRAW, T0, &tk, &xk(&w.a), held, &hd, None).expect("the exercised line's outputs");
    let st = stmt_b(&pos.s, KIND_WITHDRAW, &tk, T0, held, xk(&w.a), outs, 400_000_000);
    let (_, obj1, again) = stated_shown(&w, &pos, &st, &tk.said(), Some(&rb), &w.b, 2, "A's mark writing the exercised line");
    let f = w.coin(T0 as u64 + 1_000);
    let (b, ma) = ob::option_mark_apply_tx(&w.lib, &obj1, &bound, &tk, &again.expect("the reserve"), &w.script("KpfBiApplyWithdrawOptionBehind"), w.payer(&f)).expect("the apply");
    assert!(!ma.whole, "the line stays worthless on this form");
    w.ok("A's mark writing the exercised line given back", &b);
    // Anyone gives a stood mark back one grid step after it could first be applied, not before.
    let f = w.coin(T0 as u64 + 1_000);
    let b = ob::option_mark_back_tx(&w.lib, &obj, &bound, &s.tk, &w.script("KpfBiGiveBackBehind"), xk(&w.c), w.payer(&f)).expect("the give-back");
    w.ok("A's mark given back by anyone after its grid step", &b);
    let mut early = b.clone();
    early.tx.lock_time -= 1;
    w.refused("a mark given back before its grid step", &early);
}

/// The day (4.3, 2.7): A's close before D WRONG at its row; at D A's close at 11 asks B's reserve 10 KAS (the reserve
/// shown: its bond counts the ask), RIGHT at its end, its price and its row; B's own close the same note, its bond not
/// counting its own reserve's ask; applied, A paid its 0.2 and the note (1 KAS) to B's reserve; the note applied pays A
/// 10 out of the reserve, the call's row empty, F nothing, the reserve 45.8.
#[test]
fn writer_the_day() {
    let w = world();
    let (r, seed) = reserve_of(&w, &w.b, 50 * KAS);
    let (pos, rb, _) = p249w(&w, &r, seed);
    let held = pos.value as i64;
    let d = pos.s.legs[0].day;
    let p11 = 11 * KAS;
    assert!(pos.s.close(1, &[p11], T0, held).is_err(), "the tool refuses a close before the day");
    let tk = tk_of(&pos.s, KIND_CLOSE, 1, 0, p11, T0, (0, 0));
    let bound = pos.s.bound_by(KIND_CLOSE, 1, T0, &xk(&w.a));
    let hd = risk_head(&bound, KIND_CLOSE, T0, &tk.said()).expect("a head");
    let e = close_end(&bound, KIND_CLOSE, &tk, &xk(&w.a), held, &hd).expect("the end's numbers");
    let st = stmt_b(&pos.s, KIND_CLOSE, &tk, T0, held, xk(&w.a), close_outs(&bound, 1, e, &xk(&w.a), None).expect("its entries"), 315_000_000);
    let (q, _, _) = stated_shown(&w, &pos, &st, &tk.said(), Some(&rb), &w.b, 1, "A's close before D");
    let f = w.coin(T0 as u64);
    let (b, v) = ob::option_answer_row(&w.lib, &q, &bound, &tk, &w.script("KpfBiAnswerRowOption"), xk(&w.c), w.payer(&f), None).expect("the row");
    assert!(!v, "a close before the day is wrong at the option's row, the reserve not called");
    w.ok("A's close before D: row 1 WRONG", &b);

    // At D.
    // (The ask of 10 is above the position's 1.2 and below the base: the bond is the base's, and the reserve need
    // not be shown; it is.)
    assert!(obh::close_by(&pos.s, 1, p11, d, held, xk(&w.a), None).is_ok());
    let s = obh::close_by(&pos.s, 1, p11, d, held, xk(&w.a), Some(&rb.s)).expect("A's close at D");
    assert_eq!(s.st.bond, 315_000_000, "twice the base of 15.75 at 10 %: the ask of 10 is below it");
    let note = obh::written_note(&pos.s, 10 * KAS);
    let outs: Vec<(bool, [u8; 32], i64)> = s.st.outs.list().iter().map(|o| (o.key, o.to, o.value)).collect();
    assert_eq!(outs, vec![(false, note.hash(), KAS), (true, xk(&w.a), KAS / 5)], "the note to B's reserve asks 10 and holds a least, A paid its 0.2");
    let bound = pos.s.bound_by(KIND_CLOSE, 1, d, &xk(&w.a));
    let (q, _, _) = stated_shown(&w, &pos, &s.st, &s.tk.said(), Some(&rb), &w.b, 0, "A's close at D");
    end_answered(&w, &q, &bound, &s.tk, "KpfBiAnswerCloseOptionBehind", true, "A's close at D");
    let dn = OLive { s: DayNote { committee: CID, market: w.market.id(), day: d, price: p11, spread: 10, lo: p11, hi: p11 }, value: KAS as u64, id: Some(Hash::from_bytes(CID)), op: op(w.k()), daa: d as u64 };
    let (q, _, _) = stated_shown(&w, &pos, &s.st, &s.tk.said(), Some(&rb), &w.b, 2, "A's close at D, its price");
    let f = w.coin(d as u64);
    let (b, v) = ob::option_answer_price(&w.lib, &q, &bound, &s.tk, &w.script("KpfBiAnswerPriceOption"), OptionPriceSource::Day(&dn), xk(&w.c), w.payer(&f), None).expect("the price");
    assert!(v);
    w.ok("A's close at D: its price RIGHT by the day note", &b);
    let (q, _, _) = stated_shown(&w, &pos, &s.st, &s.tk.said(), Some(&rb), &w.b, 1, "A's close at D, its row");
    let f = w.coin(d as u64);
    let (b, v) = ob::option_answer_row(&w.lib, &q, &bound, &s.tk, &w.script("KpfBiAnswerRowOption"), xk(&w.c), w.payer(&f), None).expect("the row");
    assert!(v);
    w.ok("A's close at D: row 1 RIGHT", &b);
    // B's own close at D: the same note and payment; its bond counts no ask of its own reserve.
    let sb = obh::close_by(&pos.s, 2, p11, d, held, xk(&w.b), None).expect("B's close at D");
    assert_eq!((sb.st.outs.clone(), sb.st.bond), (s.st.outs.clone(), 315_000_000));
    let bound_b = pos.s.bound_by(KIND_CLOSE, 2, d, &xk(&w.b));
    let (q, _, _) = stated_shown(&w, &pos, &sb.st, &sb.tk.said(), None, &w.a, 0, "B's close at D");
    end_answered(&w, &q, &bound_b, &sb.tk, "KpfBiAnswerCloseOptionBehind", true, "B's close at D");

    // Undisputed, A's close is applied: A paid 0.2, the note written.
    let (_, obj, again) = stated_shown(&w, &pos, &s.st, &s.tk.said(), Some(&rb), &w.b, 2, "A's close at D, applied");
    let f = w.coin(d as u64 + 1_000);
    let b = tb::bilateral_apply(&w.lib, &obj, &w.script("KpfStmtApply"), w.payer(&f)).expect("the apply");
    let sg = w.ok("A's close at D: applied", &b);
    assert!(sg.tx.outputs.iter().any(|o| o.script_public_key == kpf_protocol::tx::p2pk_spk(&xk(&w.a)) && o.value == (KAS / 5) as u64), "A is paid its 0.2");
    let nl: OLive<EitherNote> = find(&w, &sg, &note.hash(), note, d as u64 + 20);
    assert_eq!(nl.value, KAS as u64);
    // The note applied to B's reserve: A paid 10 at its key, the call's row empty, F nothing, the basis nothing.
    let rb2 = again.expect("the reserve again");
    let f = w.coin(d as u64 + 30);
    let (b, a) = ob::apply_written_tx(&w.lib, &rb2, &nl, &pos.s.legs[0], &w.script("KpfResApplyLeftOptionBilateral"), w.payer(&f)).expect("the note applied");
    assert_eq!((a.paid, a.to_key, a.claim.is_none()), (10 * KAS, 10 * KAS, true));
    let rs = &a.reserve;
    assert_eq!((rs.rows[0], rs.floors(), rs.basis, rs.held), (kpf_protocol::reserve::ReserveRow::EMPTY, 0, 0, 55 * KAS + KAS - kpf_protocol::reserve::NOTE_MIN - 10 * KAS), "45.8 KAS left, owing nothing");
    let sg = w.ok("the written call's note applied to B's reserve", &b);
    assert!(sg.tx.outputs.iter().any(|o| o.script_public_key == kpf_protocol::tx::p2pk_spk(&xk(&w.a)) && o.value == (10 * KAS) as u64), "A is paid its 10 out of B's reserve");
}

/// A call of the writer's reserve (4.3, 2.7, decision 98): with B's reserve called, anyone (C) closes B's side before
/// the day at 11, the reserve shown, the called mark said: RIGHT at its row and its end; the same with the reserve not
/// called refused by the statement; the note applied to the called reserve pays its floor at once and the rest is a
/// claim.
#[test]
fn writer_called() {
    let w = world();
    let (r, seed) = reserve_of(&w, &w.b, 50 * KAS);
    let (pos, rb, _) = p249w(&w, &r, seed);
    let held = pos.value as i64;
    let p11 = 11 * KAS;
    let called = OLive { s: Reserve { called: kpf_protocol::either::CALLED, ..rb.s }, op: op(w.k()), ..rb.clone() };
    assert!(obh::close_by(&pos.s, 2, p11, T0, held, xk(&w.c), Some(&rb.s)).is_err(), "a stranger closes only behind a called reserve");
    let s = obh::close_by(&pos.s, 2, p11, T0, held, xk(&w.c), Some(&called.s)).expect("C's close of B's side, called");
    assert_eq!(s.tk.skip, os::CALLED + 1, "the called mark said");
    let (q, _, _) = stated_shown(&w, &pos, &s.st, &s.tk.said(), Some(&called), &w.a, 1, "C's close of a called writer's side before D");
    let f = w.coin(T0 as u64);
    let (b, v) = ob::option_answer_row(&w.lib, &q, &pos.s, &s.tk, &w.script("KpfBiAnswerRowOption"), xk(&w.c), w.payer(&f), None).expect("the row");
    assert!(v, "the called mark opens a close before the day");
    w.ok("C's close of a called writer's side before D: row 1 RIGHT", &b);
    let (q, _, _) = stated_shown(&w, &pos, &s.st, &s.tk.said(), Some(&called), &w.a, 0, "C's close of a called writer's side, its end");
    end_answered(&w, &q, &pos.s, &s.tk, "KpfBiAnswerCloseOptionBehind", true, "C's close of a called writer's side");
    // Not called: the statement refuses C's close.
    let f = w.coin(T0 as u64);
    let b = ob::option_state_shown(&w.lib, &pos, &w.script("KpfBiStateOptionBehind"), &s.st, &s.tk.said(), Some(&rb), w.payer(&f)).expect("the statement");
    w.refused("a stranger's close of a writer's side whose reserve is not called", &b);
    // The note of 10 applied to the called reserve: its floor (5 % of 105, 5.25) at once, the rest of 4.75 a claim.
    let note = OLive { s: obh::written_note(&pos.s, 10 * KAS), value: KAS as u64, id: Some(Hash::from_bytes(OID)), op: op(w.k()), daa: LANDED };
    let f = w.coin(LANDED);
    let (b, a) = ob::apply_written_tx(&w.lib, &called, &note, &pos.s.legs[0], &w.script("KpfResApplyLeftOptionBilateral"), w.payer(&f)).expect("the note applied");
    assert_eq!(a.paid, 525_000_000);
    let (c, cv) = a.claim.expect("a claim");
    assert_eq!((c.asked, c.key, cv), (475_000_000, xk(&w.a), kpf_protocol::reserve::NOTE_MIN));
    w.ok("a written call's note applied to its called reserve: the floor at once, the rest a claim", &b);
}

/// Review A24A-3 on an option (decision 423): a close that names no leg and says a cut of it is not stated; and the row of
/// one, had it been stated, is answered WRONG whatever the cut. `size - u` of -(2^63 - 1) passes 64 bits: as
/// `KpfBiAnswerRowOption` was, neither verdict was taken at the day.
#[test]
fn a24a_3_a_close_says_no_cut_of_an_option() {
    let w = world();
    let r = reserve_of_a(&w);
    let pos = p249o(&w, r.s.sid);
    let d = pos.s.legs[0].day;
    let s = pos.s.close(1, &[11 * KAS], d, pos.value as i64).expect("A's close at the day");
    let bound = pos.s.bound_by(KIND_CLOSE, 1, d, &xk(&w.a));
    let state = |said: &[u8]| {
        let f = w.coin(d as u64);
        ob::option_state(&w.lib, &pos, &w.script("KpfBiStateOptionBehind"), &Statement { arg: kpf_protocol::committee::blake2b(said), ..s.st }, said, w.payer(&f)).expect("built")
    };
    w.ok("the close at the day", &state(&s.tk.said()));
    for u in [1, SC, 10 * SC, i64::MAX, -1, -SC, -i64::MAX] {
        let mut said = s.tk.said();
        for (at, v) in [(16, 0), (100, 1), (108, u)] {
            said[at..at + 8].copy_from_slice(&kpf_protocol::state::sm8(v));
        }
        w.refused(&format!("a close that says a cut of {u}"), &state(&said));
        let tk = PosWithdraw::read(&said).expect("read");
        let st = Statement { arg: tk.arg(), ..s.st };
        let q = OLive { s: Pointed { st, disputer: xk(&w.b), point: 1 }, value: (st.held + 2 * st.bond) as u64, id: pos.id, op: op(w.k()), daa: d as u64 + 20 };
        for right in [false, true] {
            let f = w.coin(d as u64);
            let (b, _) = ob::option_answer_row(&w.lib, &q, &bound, &tk, &w.script("KpfBiAnswerRowOption"), xk(&w.c), w.payer(&f), Some(right)).expect("built");
            // (A cut below the size opens the leg cut, which this row's chain is not: WRONG too.)
            if right {
                w.refused(&format!("the row of a cut of {u} RIGHT"), &b);
            } else {
                w.ok(&format!("the row of a cut of {u} WRONG"), &b);
            }
        }
    }
}

/// H1 (docs/GOAL-COVERAGE.md): coins added to the side in the position of an option position of 249 bytes, in both cells
/// (`KpfBiDepositBehind` takes the marked fixed part by its hash); to the side behind refused by the builder, and by the
/// script where it is forged.
#[test]
fn h1_coins_added_beside_a_reserve() {
    let w = world();
    let r = reserve_of_a(&w);
    let p1 = p249o(&w, r.s.sid);
    let (rb, seed) = reserve_of(&w, &w.b, 50 * KAS);
    let (p2, _, _) = p249w(&w, &rb, seed);
    for (pos, inside) in [(p1, 2i64), (p2, 1)] {
        let f = w.coin(LANDED + 200);
        let (b, next) = ob::option_deposit(&w.lib, &pos, &w.script("KpfBiDepositBehind"), inside, 2 * KAS, w.payer(&f)).expect("an addition");
        w.ok("coins added beside a reserve", &b);
        assert_eq!(next.x.a_margin + next.x.b_margin, pos.s.x.a_margin + pos.s.x.b_margin + 2 * KAS);
        assert!(ob::option_deposit(&w.lib, &pos, &w.script("KpfBiDepositBehind"), 3 - inside, 2 * KAS, w.payer(&f)).is_err(), "a side behind adds to its reserve");
    }
}

// ---------------------------------------------------------------- the side in the position sold, and a close by both (H3)

/// `b`'s input `i` with its argument `k` replaced.
fn set_arg(b: &OBuilt, i: usize, k: usize, v: Vec<u8>) -> OBuilt {
    let mut c = b.clone();
    match &mut c.plans[i] {
        kpf_protocol::oracle_build::OPlan::Contract { args, .. } => args[k] = kpf_protocol::tx::Arg::V(silverscript_abi::ArtifactValue::Bytes(v)),
        _ => panic!("input {i} is no script's"),
    }
    c
}

/// The two cells: the position, the side in it and its key, the reserve behind the other side as it stands.
fn cells(w: &W) -> Vec<(&'static str, OLive<OptionBilateral>, i64, [u8; 32], OLive<Reserve>)> {
    let r = reserve_of_a(w);
    let p1 = p249o(w, r.s.sid);
    let (rb, seed) = reserve_of(w, &w.b, 50 * KAS);
    let (p2, rb2, _) = p249w(w, &rb, seed);
    vec![("the writer, facing the holder's reserve", p1, 2, xk(&w.b), r), ("the holder, facing the writer's reserve", p2, 1, xk(&w.a), rb2)]
}

/// H3, 2.1 and 2.2 of docs/DESIGN-H3-H4.md: in both cells the side in the position of an option handed to C by both keys, and
/// offered and taken by C alone, the margin added since back to the leaver. The side behind, a key of the position, a
/// missing signature, an earlier time, a changed base or leg, a sompi less, another length: refused. The leaver's old note
/// is dead after a change. C then closes at the day and is paid; the leaver's key states nothing.
#[test]
fn h3_an_options_side_sold_facing_a_reserve() {
    use kpf_protocol::side;
    let w = world();
    for (what, pos, s, leaver, _) in cells(&w) {
        let d = pos.s.legs[0].day;
        let f = w.coin(LANDED + 200);
        let ho = w.script("KpfBiHandOver");
        let (b, next) = side::hand_over(&w.lib, &pos, &ho, s, xk(&w.c), 2 * KAS, w.payer(&f)).unwrap_or_else(|x| panic!("{what}: {x}"));
        w.ok(&format!("{what}: handed over"), &b);
        assert_eq!((next.x.key_of(s), next.x.key_of(3 - s), next.legs.clone(), next.base, next.sid_a, next.sid_b), (Some(xk(&w.c)), pos.s.x.key_of(3 - s), pos.s.legs.clone(), pos.s.base, pos.s.sid_a, pos.s.sid_b));
        // The side behind, by the tool and by the script's own rule.
        assert!(side::hand_over(&w.lib, &pos, &ho, 3 - s, xk(&w.c), 0, w.payer(&f)).is_err(), "{what}: the side behind");
        let forged = |b: &OBuilt, x: &OptionBilateral| -> OBuilt {
            let mut c = b.clone();
            c.tx.outputs[0].script_public_key = hash_spk(&w.lib, &x.hash());
            c
        };
        w.refused(&format!("{what}: the side behind named"), &set_int(&b, 1, 5, 3 - s));
        for k in [pos.s.x.a_key, pos.s.x.b_key] {
            let mut x = next.clone();
            *(if s == 1 { &mut x.x.a_key } else { &mut x.x.b_key }) = k;
            w.refused(&format!("{what}: to a key of the position"), &set_arg(&forged(&b, &x), 1, 6, k.to_vec()));
        }
        for (why, x) in [
            ("another base", OptionBilateral { base: next.base - 1, ..next.clone() }),
            ("its margin a sompi more", { let mut x = next.clone(); if s == 1 { x.x.a_margin += 1 } else { x.x.b_margin += 1 }; x }),
            ("another time", { let mut x = next.clone(); if s == 1 { x.x.a_cooldown += 2 } else { x.x.b_cooldown += 2 }; x }),
            ("in the position on both sides", OptionBilateral { sid_a: [0; 32], sid_b: [0; 32], ..next.clone() }),
        ] {
            w.refused(&format!("{what}: {why}"), &forged(&b, &x));
        }
        let mut less = b.clone();
        less.tx.outputs[0].value -= 1;
        w.refused(&format!("{what}: a sompi less"), &less);
        w.refused(&format!("{what}: a moving part of 183 bytes"), &set_arg(&b, 1, 4, pos.s.moving()[..183].to_vec()));
        // (Each of the two signatures by the other's key.)
        for k in [8usize, 9] {
            let mut c = b.clone();
            if let kpf_protocol::oracle_build::OPlan::Contract { args, .. } = &mut c.plans[1] {
                args[k] = kpf_protocol::tx::Arg::Sig(xk(&w.f));
            }
            w.refused(&format!("{what}: signature {k} of another key"), &c);
        }

        // Offered, a sompi added since, taken by C alone.
        let o = side::offered(&pos.s, s, 4 * KAS, 0, [0; 32], d - 36_000).expect("offered");
        let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(Hash::from_bytes(OID)), op: op(w.k()), daa: LANDED };
        let f = w.coin(LANDED);
        let sg = w.ok(&format!("{what}: offered"), &tb::bilateral_offer_place(&w.lib, &anchor, &w.script("KpfOfferPlaceBilateral"), &o, KAS as u64, w.payer(&f)).expect("placed"));
        let note = nth(&sg, 0, o, LANDED + 50);
        let f = w.coin(LANDED + 100);
        let (b, more) = ob::option_deposit(&w.lib, &pos, &w.script("KpfBiDepositBehind"), s, KAS / 2, w.payer(&f)).expect("an addition");
        let sg = w.ok(&format!("{what}: coins added after the offer"), &b);
        let fuller = nth(&sg, 0, more, LANDED + 120);
        let take = w.script("KpfOfferTakeBilateral");
        let f = vec![KeyUtxo { key: xk(&w.c), ..w.coin(LANDED + 200)[0].clone() }];
        let (b, next) = side::offer_take(&w.lib, &fuller, &note, &take, xk(&w.c), KAS, w.payer(&f)).unwrap_or_else(|x| panic!("{what}: {x}"));
        let sg = w.ok(&format!("{what}: taken"), &b);
        let paid: i64 = sg.tx.outputs.iter().filter(|o| o.script_public_key == kpf_protocol::tx::p2pk_spk(&leaver)).map(|o| o.value as i64).sum();
        assert_eq!(paid, 4 * KAS + KAS / 2 + KAS, "the price, the margin added since and the note's coins");
        let as_ = |why: &str, x: &OptionBilateral, value: u64, paid: i64| w.refused(&format!("{what}: {why}"), &side::offer_take_as(&w.lib, &fuller, &note, &take, xk(&w.c), KAS, x, value, paid, 3, w.payer(&f)).expect("built"));
        as_("the leaver a sompi less", &next, fuller.value + KAS as u64, paid - 1);
        as_("the position a sompi less", &next, fuller.value + KAS as u64 - 1, paid);
        as_("another base", &OptionBilateral { base: next.base + 1, ..next.clone() }, fuller.value + KAS as u64, paid);
        w.refused(&format!("{what}: the side behind offered"), &set_int(&b, 1, 5, 3 - s));
        // (A note of the position before another act of its side does not fit it: the side handed on and back.)
        assert!(!side::is_offer_of(&next, &o), "the note is dead after the taking");

        // C closes at the day by its own key and is paid; the leaver's key states nothing.
        let sold = nth(&sg, 0, next.clone(), LANDED + 300);
        let end = if s == 2 { sold.s.close(2, &[11 * KAS], d, sold.value as i64).expect("C's close at the day") } else { obh::close_by(&sold.s, 1, 11 * KAS, d, sold.value as i64, xk(&w.c), None).expect("C's close at the day") };
        assert_eq!(end.st.stater_key, xk(&w.c));
        let fd = w.coin(d as u64);
        let b = ob::option_state_shown(&w.lib, &sold, &w.script("KpfBiStateOptionBehind"), &end.st, &end.tk.said(), None, w.payer(&fd)).expect("built");
        let shown_needed = !w.takes(&b);
        if !shown_needed {
            let sg = w.ok(&format!("{what}: C's close at the day"), &b);
            let obj = nth(&sg, 0, end.st, d as u64 + 10);
            let fa = w.coin(d as u64 + 1_000);
            let sa = w.ok(&format!("{what}: C's close applied"), &tb::bilateral_apply(&w.lib, &obj, &w.script("KpfStmtApply"), w.payer(&fa)).expect("the apply"));
            assert!(sa.tx.outputs.iter().any(|o| o.script_public_key == kpf_protocol::tx::p2pk_spk(&xk(&w.c))), "C is paid its due");
        }
        let old = Statement { stater_key: leaver, ..end.st };
        w.refused(&format!("{what}: the leaver's key states nothing"), &ob::option_state_shown(&w.lib, &sold, &w.script("KpfBiStateOptionBehind"), &old, &end.tk.said(), None, w.payer(&fd)).expect("built"));
    }
}

/// `b`'s input `i` with its argument `k` the number `v`.
fn set_int(b: &OBuilt, i: usize, k: usize, v: i64) -> OBuilt {
    let mut c = b.clone();
    match &mut c.plans[i] {
        kpf_protocol::oracle_build::OPlan::Contract { args, .. } => args[k] = kpf_protocol::tx::Arg::V(silverscript_abi::ArtifactValue::Int(v)),
        _ => panic!("input {i} is no script's"),
    }
    c
}

/// H3, 2.3: an option closed by both in each cell, before its day. The note the script writes is the end's of its cell, and
/// its reserve takes it: the holder's reserve coins alone, the writer's its row, floor and basis back, called or not, asked
/// nothing. A note of another cell or asking a sompi, a note short of its least, a side that does not sign, another
/// preimage: refused.
#[test]
fn h3_an_option_closed_by_both() {
    use kpf_protocol::side;
    let w = world();
    let both = w.script("KpfBiCloseBothBehind");
    for (what, pos, s, inside, reserve) in cells(&w) {
        let held = pos.value as i64;
        let to = 3 * KAS / 20;
        let nv = held - to;
        let (to_a, to_b) = if s == 1 { (to, 0) } else { (0, to) };
        let f = w.coin(LANDED + 200);
        let (b, note) = side::close_both_behind(&w.lib, &pos, &both, nv, to_a, to_b, w.payer(&f)).unwrap_or_else(|x| panic!("{what}: {x}"));
        let sg = w.ok(&format!("{what}: closed by both"), &b);
        assert!(sg.tx.outputs.iter().any(|o| o.script_public_key == kpf_protocol::tx::p2pk_spk(&inside) && o.value as i64 == to));
        let nl = nth(&sg, 0, note, LANDED + 210);
        assert_eq!(nl.id, pos.id, "the note under the registry's id");
        // Its reserve takes it.
        let f = w.coin(LANDED + 220);
        if s == 2 {
            assert_eq!(note, ob::holder_note_of(&pos.s));
            let (b, a) = eb::apply_behind(&w.lib, &reserve, &nl, &[], &w.script("KpfResApplyLeftBilateral"), w.payer(&f)).expect("the holder's note");
            w.ok(&format!("{what}: its note applied"), &b);
            assert_eq!((a.paid, a.reserve.held - reserve.s.held, a.reserve.rows), (0, nv - 20_000_000, reserve.s.rows));
        } else {
            for called in [0, kpf_protocol::either::CALLED] {
                let r = OLive { s: Reserve { called, ..reserve.s }, op: op(w.k()), ..reserve.clone() };
                let (b, a) = ob::apply_written_tx(&w.lib, &r, &nl, &pos.s.legs[0], &w.script("KpfResApplyLeftOptionBilateral"), w.payer(&f)).expect("the writer's note");
                w.ok(&format!("{what}: its note applied, called {called}"), &b);
                assert_eq!((a.paid, a.claim.is_none(), a.reserve.rows[0], a.reserve.floors(), a.reserve.basis), (0, true, kpf_protocol::reserve::ReserveRow::EMPTY, 0, 0));
                assert_eq!(a.reserve.held - r.s.held, nv - 20_000_000);
            }
        }
        // The forgeries.
        let as_ = |why: &str, n: [u8; 32], nv: i64| w.refused(&format!("{what}: {why}"), &side::close_both_behind_as(&w.lib, &pos, &both, 3 - s, n, nv, to_a, to_b, w.payer(&f)).expect("built"));
        as_("a note asking a sompi", EitherNote { asked: 1, ..note }.hash(), nv);
        let generic = EitherNote { sid: note.sid, root: pos.s.legs_root(), side: 3 - s, payee: [0; 32], key: inside, asked: 0 };
        if s == 2 {
            as_("the note of a leg no reserve could apply", generic.hash(), nv);
        } else {
            assert_eq!(generic, note, "the written option's note is the end's");
            as_("the note of no legs, which would leave the row in the reserve", obh::holder_note(&pos.s.sid_b), nv);
        }
        as_("a note short of its least", note.hash(), 19_999_999);
        for k in [6usize, 7] {
            let mut c = b.clone();
            if let kpf_protocol::oracle_build::OPlan::Contract { args, .. } = &mut c.plans[1] {
                args[k] = kpf_protocol::tx::Arg::Sig(xk(&w.f));
            }
            w.refused(&format!("{what}: signature {k} of another key"), &c);
        }
        w.refused(&format!("{what}: the side in the position named as behind"), &set_int(&b, 1, 5, s));
        let pre = pos.s.fixed_shown();
        for cut in [pre[9..].to_vec(), pre[18..].to_vec(), [&pre[..], &[0u8; 9]].concat()] {
            w.refused(&format!("{what}: another preimage"), &set_arg(&b, 1, 3, cut));
        }
    }
}
