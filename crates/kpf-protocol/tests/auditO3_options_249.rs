//! Options, step O3a: the holder behind its reserve (docs/DESIGN-OPTIONS.md 4.2, 9; "As built, O3a"), at the engine, in a
//! library of the live forms that holds the four (`KpfOrderMatchBehindOption`, `KpfBiStateOptionBehind`,
//! `KpfBiAnswerCloseOptionBehind`, `KpfBiAnswerWithdrawOptionBehind`; 83 names), beside O1's row, price and companion
//! scripts, which take the 249 bytes. Every transaction is the builders'; a forgery is the model's arithmetic with one
//! rule broken, stated, so that the answer's verdict is of that one thing.
//!
//! P249-O, the page's example on the 249 form: A holds a call of 10 units at K 10 and x 0.5 from B, A behind its reserve
//! (its order brings the premium of 5 KAS and a least of 1 KAS), B in the position at 15 after the premium; the base 15.
//!
//! - `behind_entry`: the match writes the position of 249 bytes holding 16 KAS, the reserve not spent; a holder's order
//!   short of the premium and a least refused; a series' order naming a reserve ended by its owner at any time where it
//!   is a holder's, a writer's only from its rest and open minute (an earlier end forged, refused), anyone's at its expiry.
//! - `behind_withdrawals`: B at 9 withdraws 9.75 (W 5.25 kept), RIGHT; 9.76 forged, WRONG; the holder behind takes
//!   nothing out: its withdrawal refused by the tool and, forged, by the statement.
//! - `behind_steps_and_the_whole`: at 11.1 B's least step RIGHT (a base unit less or more forged, WRONG), its payment to
//!   A's key applied; the whole there WRONG; at 11.45 none restores and the whole is RIGHT.
//! - `behind_the_day`: A's close before D, forged, WRONG at its row; at D A's close at 11 RIGHT, its price RIGHT by the
//!   day note; applied, the note to A's reserve holds 11 KAS and B is paid 5; the note applied brings 10.8 into the
//!   reserve.
//! - `behind_bond`: either side's statement stakes 3 KAS; a writer's addition after the match moves no bond.
//! - `behind_sizes_and_masses`: the library of 83, the four's bytes, the deepest stack each asked and every
//!   transaction's size and masses, each within the node's standard compute mass of 100,000.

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
        let sg = b.sign(&self.keys).unwrap_or_else(|e| panic!("{what}: the builder: {e}"));
        let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
        assert!(v.is_ok(), "{what}: refused at {:?}: {:?}", (0..sg.tx.inputs.len()).filter(|i| !v.input_ok(*i)).collect::<Vec<_>>(), v.errors());
        for (i, l) in sg.input_labels.iter().enumerate() {
            if l.starts_with("Kpf") && l != "KpfObject" {
                let (_, d) = stack::deepest_at(&sg, i);
                assert!(d <= BUDGET, "{l}: the stack held {d} items, beyond the budget of {BUDGET}");
                let mut m = self.most.borrow_mut();
                let e = m.entry(l.clone()).or_insert(0);
                *e = (*e).max(d);
            }
        }
        assert!(sg.mass.compute <= MASS_MAX, "{what}: a compute mass of {} beyond the standard {MASS_MAX}", sg.mass.compute);
        self.sizes.borrow_mut().insert(what.to_string(), (sg.mass.size, sg.mass.compute, sg.mass.storage));
        sg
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
    let (g, lib) = eb::either_lib_genesis(1, 11 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = eb::either_lib_scripts(&gs.tx, LANDED);
    assert!(tb::lib_has_option(&scripts) && tb::lib_has_option_legs(&scripts) && tb::lib_has_option_behind(&scripts), "the library holds the eleven of options and the four of O3a");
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

/// Point 0 answered with `right` by the end `name`, beside the companion: taken, and the other verdict refused.
fn end_answered(w: &W, q: &OLive<Pointed>, on: &OptionBilateral, tk: &PosWithdraw, name: &str, right: bool, what: &str) {
    let f = w.coin(q.s.st.t0 as u64);
    let (b, v) = ob::option_answer_end(&w.lib, q, on, tk, &w.script(name), &w.script("KpfBiRiskOption"), xk(&w.c), w.payer(&f), None, None).expect("the answer");
    assert_eq!(v, right, "{what}: the model's verdict");
    w.ok(&format!("{what}: point 0 {}", if right { "RIGHT" } else { "WRONG" }), &b);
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
    let (b, k) = ob::option_order_end_tx(&w.lib, &s.bytes(), &live(&w, held, 6 * KAS), &w.script("KpfOrderMatchBehindOption"), true, w.payer(&f)).expect("the owner's end");
    assert_eq!(k, 0);
    w.ok("a holder's order naming a reserve ended by its owner", &b);
    // By anyone at its expiry.
    let f = w.coin(LANDED);
    let (b, _) = ob::option_order_end_tx(&w.lib, &s.bytes(), &live(&w, held, 6 * KAS), &w.script("KpfOrderMatchBehindOption"), false, w.payer(&f)).expect("anyone's end");
    assert_eq!(b.tx.lock_time, 9_000);
    w.ok("a holder's order naming a reserve ended by anyone at its expiry", &b);
    let mut early = b.clone();
    early.tx.lock_time = 8_999;
    w.refused("anyone's end before the expiry", &early);
    // A writer's order naming a reserve: its owner ends it only from its landing, its rest and its open minute.
    let writer = EitherOrder { direction: 2, ..held };
    let f = w.coin(LANDED);
    let (b, _) = ob::option_order_end_tx(&w.lib, &s.bytes(), &live(&w, writer, 6 * KAS), &w.script("KpfOrderMatchBehindOption"), true, w.payer(&f)).expect("the writer's end");
    assert_eq!(b.tx.lock_time, LANDED + 1_200);
    w.ok("a writer's order naming a reserve ended by its owner after its open minute", &b);
    let mut early = b.clone();
    early.tx.lock_time = LANDED + 1_199;
    w.refused("a writer's order ended by its owner within its open minute", &early);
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

/// The library of 83, the four's bytes and the transactions' masses.
#[test]
fn behind_sizes_and_masses() {
    let names = tb::bilateral_lib_names();
    assert_eq!(names.len(), 83, "the library of the live forms holds 83 scripts (79 before O3a)");
    assert_eq!(&names[79..], &kpf_protocol::option_artifacts::OPTION_BEHIND, "the four of O3a last");
    for n in kpf_protocol::option_artifacts::OPTION_BEHIND.iter().chain(["KpfBiRiskOption", "KpfBiAnswerRowOption", "KpfBiAnswerPriceOption"].iter()) {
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
