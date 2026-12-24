//! Options, step O1, the statement on an option position, its answers and its companion (`KpfBiStateOption`,
//! `KpfBiAnswerRowOption`, `KpfBiAnswerPriceOption`, `KpfBiRiskOption`, `KpfBiAnswerCloseOption`,
//! `KpfBiAnswerWithdrawOption`; docs/DESIGN-OPTIONS.md 2.6, 2.7, 3.1 to 3.3, 9), at the engine, in a library of the
//! live forms that holds them (74 names). Every transaction is the builders'; a forgery is the model's arithmetic with
//! one rule broken, stated, so that the answer's verdict is of that one thing.
//!
//! P183-O, the page's example: A holds a call of 10 units at K 10 and x 0.5 from B; A at 0.2 KAS, B at 15, the base 15.
//!
//! - `withdrawals_and_the_floor`: B at a price of 9 withdraws 9.75 (W 5.25 kept where R is a sompi), RIGHT; 9.76
//!   forged, WRONG; A's withdrawal of nothing writing its line exercised, RIGHT, its row RIGHT; B writing A's line, the
//!   row WRONG.
//! - `steps_and_the_whole`: at 11.1 the least step of B cuts four units, RIGHT (three and five forged, WRONG); the whole
//!   liquidation there WRONG (a step restores); at 11.45 no step restores and the whole is RIGHT.
//! - `the_day`: A's close before D, forged, WRONG at its row; at D A's close at 11 is RIGHT, its price RIGHT by the day
//!   note (a price beyond its band WRONG), and its application pays A 10.2 and B 5.
//! - `the_bond_and_the_built`: either side's bond 3 KAS; the built statement of 183 bytes refuses an option position.
//! - `a_members_reading_of_an_option_statement`: a member reads a disputed price's market from an option statement's own
//!   transaction and the legs it carries (the loop's duties, 8.1 and 8.2).
//! - `the_companion_is_the_model`: R, W and the lines of random one-leg positions, as `options::Position` counts them.
//! - `h1_an_option_side_handed_over`, `h1_an_option_side_offered_and_taken`, `h1_an_option_position_closed_by_both` and
//!   `h1_coins_added` (docs/GOAL-COVERAGE.md, H1): the futures family's scripts take the marked fixed part by its hash; the
//!   newcomer's own statement stands after; every forgery that would give the buyer another option, or the leaver less
//!   than its price, refused.
//! - `sizes_and_masses`: each script's bytes against the page's, the deepest stack each asked, the transactions' sizes.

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
use kpf_protocol::either_build as eb;
use kpf_protocol::option_build::{self as ob, OptionPriceSource};
use kpf_protocol::option_stmt::{self as os, close_end, close_outs, risk_head, withdraw_end, RiskHead, KIND_CLOSE, KIND_LIQUIDATE, KIND_WITHDRAW};
use kpf_protocol::options::{next_day_of, option_match, OptionBilateral, Series, CALL, DAY_DAA};
use kpf_protocol::oracle_build::{OBuilt, OLive, OSigned};
use kpf_protocol::thin::{Pointed, PosWithdraw, Statement};
use kpf_protocol::thin_build::{LibScript, Payer};
use kpf_protocol::tx::{KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

mod stack;

const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
const CID: [u8; 32] = [0x63; 32];
const OID: [u8; 32] = [0x62; 32];
const LANDED: u64 = 6_000;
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
    sizes: RefCell<BTreeMap<String, usize>>,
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
    fn terms(&self) -> BilateralTerms {
        let t = XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 };
        BilateralTerms { t, market: self.market.id(), committee: self.market.committee_id, scale: SC, price_max: self.market.p.price_max, dispute_period: 600, bond_bps: 1_000 }
    }
    fn series(&self) -> Series {
        Series { terms: self.terms(), code: CALL, strike: 10 * KAS, day: next_day_of(&self.market.id(), 10_000, DAY_DAA) }
    }
    /// Signed and run: taken by every input, or the test fails. The deepest stack of each script input is kept.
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
        self.sizes.borrow_mut().insert(what.to_string(), sg.mass.size as usize);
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
        println!("the transactions' sizes: {:?}", self.sizes.borrow());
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

fn order(tpl: [u8; 32], owner: &Keypair, way: i64, units: i64, limit: i64, margin: i64, cap: i64, n: u8) -> BilateralOrder {
    BilateralOrder { tpl, owner: xk(owner), direction: way, left: units, price: limit, margin, tip: 0, counter_margin: 0, margin_cap: cap, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [n; 8] }
}

/// P183-O as the match writes it: A holds 10 calls at K 10, x 0.5; A at 0.2 KAS and B at 15; the base 15.
fn p183o(w: &W) -> OLive<OptionBilateral> {
    let s = w.series();
    let (n, x) = (10 * SC, KAS / 2);
    let l = order(s.hash(), &w.a, 1, n, x, 520_000_000, 1_500, 1);
    let r = order(s.hash(), &w.b, 2, n, x, 10 * KAS, 0, 2);
    let m = option_match(&s, &l, l.value(), &r, r.value(), n, x, [LANDED as i64; 2]).expect("the match");
    assert_eq!((m.position.x.a_margin, m.position.x.b_margin, m.position.base), (20_000_000, 15 * KAS, 15 * KAS));
    OLive { s: m.position.clone(), value: m.position.pot() as u64, id: Some(Hash::from_bytes(OID)), op: op(w.k()), daa: LANDED }
}

fn nth<T>(sg: &OSigned, i: usize, s: T, daa: u64) -> OLive<T> {
    let o = &sg.tx.outputs[i];
    OLive { s, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: i as u32 }, daa }
}

/// The statement `st` stated (landed at its time and 10), then point `point` disputed by `who`: the disputed object.
fn stated_and_disputed(w: &W, pos: &OLive<OptionBilateral>, st: &Statement, said: &[u8], who: &Keypair, point: i64, what: &str) -> OLive<Pointed> {
    let f = w.coin(st.t0 as u64);
    let b = ob::option_state(&w.lib, pos, &w.script("KpfBiStateOption"), st, said, w.payer(&f)).expect("the statement");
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
/// one held (a head of nothing asked, the companion's fineness kept): what a forger states.
fn forged(pos: &OptionBilateral, kind: i64, tk: &PosWithdraw, t0: i64, held: i64, stater: [u8; 32], line: Option<(i64, i64)>) -> Statement {
    let bound = pos.bound_by(kind, tk.side, t0, &stater);
    let real = risk_head(&bound, kind, t0, &tk.said()).expect("a head");
    let lax = RiskHead { lsq: if kind == KIND_LIQUIDATE { i64::MAX } else { 0 }, lsn: 0, loq: 0, lon: 0, ws: 0, csu: 0, csv: i64::MAX, cou: 0, found: 0, fine: 1 };
    let outs = if kind == KIND_WITHDRAW || os::is_step(kind, tk) {
        let csv = if os::is_step(kind, tk) { i64::MAX } else { 0 };
        let lax = RiskHead { csu: real.csu.min(0), csv, cou: real.cou, ..lax };
        withdraw_end(&bound, kind, t0, tk, &stater, held, &lax, line).expect("the forged outputs").0
    } else {
        let e = close_end(&bound, kind, tk, &stater, held, &lax).expect("the forged end");
        close_outs(&bound, tk.side, e, &stater, None).expect("its entries")
    };
    let who = if kind == KIND_LIQUIDATE { 3 - tk.side } else { tk.side };
    Statement { position: bound.hash(), dispute_period: pos.x.dispute_period, max_delay: pos.x.t.late_daa, kind, t0, arg: tk.arg(), outs, bond: pos.bond_of(who), stater_key: stater, held }
}

/// The trace of `side`'s statement at the price `p` of `t0` (one leg).
fn tk_of(pos: &OptionBilateral, kind: i64, side: i64, amount: i64, p: i64, t0: i64, cut: (i64, i64), line: Option<(i64, i64)>) -> PosWithdraw {
    let rows = pos.trace(&[p], t0, if kind == KIND_WITHDRAW || cut.1 != 0 { 0 } else { 1 }, cut, line);
    if cut.1 != 0 {
        PosWithdraw::of_cut(side, amount, rows, cut.0, pos.legs[0].scale, cut.1)
    } else if kind == KIND_WITHDRAW {
        PosWithdraw { side, amount, rows, skip: 0, leave: None }
    } else {
        PosWithdraw { side, amount, rows, skip: 1, leave: Some(os::leave_of(&pos.legs[0])) }
    }
}

const T0: i64 = 8_000;

/// B at 9 (2.6, 4; review R2, N1): R is a sompi, W 5.25, so B withdraws 9.75 and not 9.76. A, the holder, writes its line
/// by a withdrawal of nothing; B may not write it.
#[test]
fn withdrawals_and_the_floor() {
    let w = world();
    let pos = p183o(&w);
    let p9 = 9 * KAS;
    assert_eq!(pos.s.take_max(2, &[p9], T0), 975_000_000, "B keeps W 5.25 of its 15");
    let s = pos.s.take(2, 975_000_000, &[p9], T0, pos.value as i64, (0, 0), None).unwrap_or_else(|e| panic!("B's 9.75: {e}"));
    let bound = pos.s.bound_by(KIND_WITHDRAW, 2, T0, &xk(&w.b));
    let q = stated_and_disputed(&w, &pos, &s.st, &s.tk.said(), &w.a, 0, "B's 9.75 at 9");
    end_answered(&w, &q, &bound, &s.tk, "KpfBiAnswerWithdrawOption", true, "B's 9.75 at 9");
    assert!(pos.s.take(2, 975_000_001, &[p9], T0, pos.value as i64, (0, 0), None).is_err(), "a sompi more is refused by the tool");
    let tk = tk_of(&pos.s, KIND_WITHDRAW, 2, 976_000_000, p9, T0, (0, 0), None);
    let st = forged(&pos.s, KIND_WITHDRAW, &tk, T0, pos.value as i64, xk(&w.b), None);
    let q = stated_and_disputed(&w, &pos, &st, &tk.said(), &w.a, 0, "B's 9.76 at 9, forged");
    end_answered(&w, &q, &bound, &tk, "KpfBiAnswerWithdrawOption", false, "B's 9.76 at 9");

    // A's withdrawal of nothing writing its line exercised (2.6, 3; S8): its row and its end RIGHT.
    let s = pos.s.take(1, 0, &[p9], T0, pos.value as i64, (0, 0), Some(1)).expect("A's line");
    assert_eq!(s.after.as_ref().map(|a| a.legs[0].line), Some(1));
    let bound = pos.s.bound_by(KIND_WITHDRAW, 1, T0, &xk(&w.a));
    let q = stated_and_disputed(&w, &pos, &s.st, &s.tk.said(), &w.b, 1, "A's line");
    let f = w.coin(T0 as u64);
    let (b, v) = ob::option_answer_row(&w.lib, &q, &bound, &s.tk, &w.script("KpfBiAnswerRowOption"), xk(&w.c), w.payer(&f), None).expect("the row");
    assert!(v);
    w.ok("A's line: row 1 RIGHT", &b);
    let q = stated_and_disputed(&w, &pos, &s.st, &s.tk.said(), &w.b, 0, "A's line, its end");
    end_answered(&w, &q, &bound, &s.tk, "KpfBiAnswerWithdrawOption", true, "A's line");

    // B writing A's line in its own withdrawal: the row is WRONG.
    let tk = tk_of(&pos.s, KIND_WITHDRAW, 2, 100_000_000, p9, T0, (0, 0), Some((1, 1)));
    let st = forged(&pos.s, KIND_WITHDRAW, &tk, T0, pos.value as i64, xk(&w.b), Some((1, 1)));
    let bound = pos.s.bound_by(KIND_WITHDRAW, 2, T0, &xk(&w.b));
    let q = stated_and_disputed(&w, &pos, &st, &tk.said(), &w.a, 1, "B writes A's line");
    let f = w.coin(T0 as u64);
    let (b, v) = ob::option_answer_row(&w.lib, &q, &bound, &tk, &w.script("KpfBiAnswerRowOption"), xk(&w.c), w.payer(&f), None).expect("the row");
    assert!(!v, "the line is the holder's to write");
    w.ok("B writes A's line: row 1 WRONG", &b);
}

/// 3.3: at 11.1 B's least step cuts four units (three do not restore, five are not the least); the whole there is
/// WRONG, a step restoring; at 11.45 none restores and the whole is RIGHT.
#[test]
fn steps_and_the_whole() {
    let w = world();
    let pos = p183o(&w);
    let p = 1_110_000_000;
    let s = pos.s.step(2, 1, &[p], T0, pos.value as i64).expect("B's step");
    let u = s.tk.cut();
    assert!(u > 3 * SC && u <= 4 * SC, "the least step cuts between three units and four (of base units: {u})");
    let bound = pos.s.bound_by(KIND_LIQUIDATE, 2, T0, &xk(&w.a));
    let q = stated_and_disputed(&w, &pos, &s.st, &s.tk.said(), &w.b, 0, "B's step of four at 11.1");
    end_answered(&w, &q, &bound, &s.tk, "KpfBiAnswerWithdrawOption", true, "B's step of four at 11.1");
    for (u, what) in [(u - 1, "a base unit less"), (u + 1, "a base unit more"), (3 * SC, "three units")] {
        let mut tk = tk_of(&pos.s, KIND_LIQUIDATE, 2, 0, p, T0, (1, u), None);
        let liq = 50;
        let nw = tk.rows[0].wa.max(tk.rows[0].wb);
        tk.amount = (kpf_protocol::options::quote(u, SC, p) as i64 * liq / 10_000).max(os::FEE_MIN).min(nw * liq / 10_000);
        let st = forged(&pos.s, KIND_LIQUIDATE, &tk, T0, pos.value as i64, xk(&w.a), None);
        let q = stated_and_disputed(&w, &pos, &st, &tk.said(), &w.b, 0, what);
        end_answered(&w, &q, &bound, &tk, "KpfBiAnswerWithdrawOption", false, &format!("a step of {what} at 11.1"));
    }
    // The whole at 11.1, forged: WRONG (a step restores, the companion finds it).
    let mut tk = tk_of(&pos.s, KIND_LIQUIDATE, 2, 0, p, T0, (0, 0), None);
    tk.amount = tk.rows[0].wa.max(tk.rows[0].wb) * 50 / 10_000;
    let hd = risk_head(&bound, KIND_LIQUIDATE, T0, &tk.said()).expect("a head");
    assert_eq!(hd.found, 1, "a cut restores B at 11.1");
    let st = forged(&pos.s, KIND_LIQUIDATE, &tk, T0, pos.value as i64, xk(&w.a), None);
    let q = stated_and_disputed(&w, &pos, &st, &tk.said(), &w.b, 0, "the whole at 11.1");
    end_answered(&w, &q, &bound, &tk, "KpfBiAnswerCloseOption", false, "the whole at 11.1");
    // At 11.45 no cut restores: the whole is the tool's and RIGHT.
    let p = 1_145_000_000;
    assert!(pos.s.step(2, 1, &[p], T0, pos.value as i64).is_err(), "no step restores B at 11.45");
    let s = pos.s.liquidate(2, &[p], T0, pos.value as i64).expect("the whole at 11.45");
    let q = stated_and_disputed(&w, &pos, &s.st, &s.tk.said(), &w.b, 0, "the whole at 11.45");
    end_answered(&w, &q, &bound, &s.tk, "KpfBiAnswerCloseOption", true, "the whole at 11.45");
}

/// 2.7 and 2.8: a close before D is an exercise before the day, WRONG at its row; at D the close is RIGHT at the day
/// note's price, a price beyond the note's band WRONG; applied, A has 10.2 and B 5 at 11.
#[test]
fn the_day() {
    let w = world();
    let pos = p183o(&w);
    let d = pos.s.legs[0].day;
    let p11 = 11 * KAS;
    assert!(pos.s.close(1, &[p11], T0, pos.value as i64).is_err(), "the tool refuses a close before the day");
    let tk = tk_of(&pos.s, KIND_CLOSE, 1, 0, p11, T0, (0, 0), None);
    let st = forged(&pos.s, KIND_CLOSE, &tk, T0, pos.value as i64, xk(&w.a), None);
    let bound = pos.s.bound_by(KIND_CLOSE, 1, T0, &xk(&w.a));
    let q = stated_and_disputed(&w, &pos, &st, &tk.said(), &w.b, 1, "A's close before D");
    let f = w.coin(T0 as u64);
    let (b, v) = ob::option_answer_row(&w.lib, &q, &bound, &tk, &w.script("KpfBiAnswerRowOption"), xk(&w.c), w.payer(&f), None).expect("the row");
    assert!(!v, "a close before the day is wrong at the option's row");
    w.ok("A's close before D: row 1 WRONG", &b);

    // At D: the close, its end and its price by the day note.
    let s = pos.s.close(1, &[p11], d, pos.value as i64).expect("A's close at D");
    assert_eq!(s.st.outs.list().iter().map(|o| o.value).collect::<Vec<_>>(), vec![1_020_000_000, 500_000_000], "A 10.2, B 5");
    let bound = pos.s.bound_by(KIND_CLOSE, 1, d, &xk(&w.a));
    let q = stated_and_disputed(&w, &pos, &s.st, &s.tk.said(), &w.b, 0, "A's close at D");
    end_answered(&w, &q, &bound, &s.tk, "KpfBiAnswerCloseOption", true, "A's close at D");
    let note = OLive { s: DayNote { committee: CID, market: w.market.id(), day: d, price: p11, spread: 10, lo: p11, hi: p11 }, value: KAS as u64, id: Some(Hash::from_bytes(CID)), op: op(w.k()), daa: d as u64 };
    let q = stated_and_disputed(&w, &pos, &s.st, &s.tk.said(), &w.b, 2, "A's close at D, its price");
    let f = w.coin(d as u64);
    let (b, v) = ob::option_answer_price(&w.lib, &q, &bound, &s.tk, &w.script("KpfBiAnswerPriceOption"), OptionPriceSource::Day(&note), xk(&w.c), w.payer(&f), None).expect("the price");
    assert!(v);
    w.ok("A's close at D: its price RIGHT by the day note", &b);
    let f = w.coin(d as u64);
    let (b, _) = ob::option_answer_price(&w.lib, &q, &bound, &s.tk, &w.script("KpfBiAnswerPriceOption"), OptionPriceSource::Day(&note), xk(&w.c), w.payer(&f), Some(false)).expect("the price");
    w.refused("A's close at D: its price answered WRONG", &b);
    // A price of 12 stated at D, beyond the note's band: WRONG.
    let tk = tk_of(&pos.s, KIND_CLOSE, 1, 0, 12 * KAS, d, (0, 0), None);
    let st = forged(&pos.s, KIND_CLOSE, &tk, d, pos.value as i64, xk(&w.a), None);
    let q = stated_and_disputed(&w, &pos, &st, &tk.said(), &w.b, 2, "A's close at D at 12");
    let f = w.coin(d as u64);
    let (b, v) = ob::option_answer_price(&w.lib, &q, &bound, &tk, &w.script("KpfBiAnswerPriceOption"), OptionPriceSource::Day(&note), xk(&w.c), w.payer(&f), None).expect("the price");
    assert!(!v);
    w.ok("A's close at D at 12: its price WRONG by the day note", &b);

    // Undisputed, the close is applied: A 10.2 and B 5.
    let f = w.coin(d as u64);
    let b = ob::option_state(&w.lib, &pos, &w.script("KpfBiStateOption"), &s.st, &s.tk.said(), w.payer(&f)).expect("the statement");
    let sg = w.ok("A's close at D: stated", &b);
    let obj = nth(&sg, 0, s.st, d as u64 + 10);
    let obj = OLive { daa: d as u64 + 10, ..obj };
    let f = w.coin(d as u64 + 1_000);
    let b = tb::bilateral_apply(&w.lib, &OLive { daa: d as u64 + 10, ..obj }, &w.script("KpfStmtApply"), w.payer(&f)).expect("the apply");
    let sg = w.ok("A's close at D: applied", &b);
    let paid: Vec<u64> = sg.tx.outputs.iter().filter(|o| o.script_public_key == kpf_protocol::tx::p2pk_spk(&xk(&w.a)) || o.script_public_key == kpf_protocol::tx::p2pk_spk(&xk(&w.b))).map(|o| o.value).collect();
    assert!(paid.contains(&1_020_000_000) && paid.contains(&500_000_000), "A 10.2 and B 5: {paid:?}");
}

/// S1: either side's statement stakes 3 KAS on P183-O (twice the base of 15 at 10 %). The built `KpfBiState` opens no
/// option position: its fixed part, marked, hashes from no form it is shown.
#[test]
fn the_bond_and_the_built() {
    let w = world();
    let pos = p183o(&w);
    assert_eq!((pos.s.bond_of(1), pos.s.bond_of(2)), (300_000_000, 300_000_000));
    let s = pos.s.take(2, KAS, &[9 * KAS], T0, pos.value as i64, (0, 0), None).expect("B's 1 KAS");
    assert_eq!(s.st.bond, 300_000_000);
    // The built statement, shown the option position's moving part and form: refused.
    let shell = kpf_protocol::bilateral::Bilateral { legs: vec![os::as_xleg(&pos.s.legs[0])], ..pos.s.x.clone() };
    let live = OLive { s: shell, value: pos.value, id: pos.id, op: pos.op, daa: pos.daa };
    let f = w.coin(T0 as u64);
    let b = tb::bilateral_state(&w.lib, &live, &w.script("KpfBiState"), &s.st, &s.tk.said(), w.payer(&f)).expect("the built statement");
    w.refused("the built KpfBiState on an option position", &b);
}

/// The loop's duties (docs/DESIGN-OPTIONS.md 8.1 and 8.2, 3): a member reads the market of a disputed price of an option
/// statement from the statement's own transaction (`post::state_shown`, `KpfBiStateOption` shown the base and the form
/// it builds the marked fixed part from), and holds the legs its payload carries to it (`Shown::holds`, the option's
/// mark): the leg's committee and market. Legs of another base, or another leg, are not held.
#[test]
fn a_members_reading_of_an_option_statement() {
    let w = world();
    let pos = p183o(&w);
    let s = pos.s.take(2, KAS, &[9 * KAS], T0, pos.value as i64, (0, 0), None).expect("B's 1 KAS");
    let f = w.coin(T0 as u64);
    let b = ob::option_stated(&w.lib, &pos, &w.script("KpfBiStateOption"), &s, w.payer(&f)).expect("the statement");
    let sg = w.ok("B's 1 KAS at 9: stated", &b);
    let shown = kpf_protocol::post::state_shown(&sg.tx).expect("the option statement's own transaction is read");
    assert_eq!((shown.script, shown.base, shown.fixed, shown.root), ("KpfBiStateOption", Some(pos.s.base), pos.s.fixed_hash(), pos.s.legs_root()));
    let legs = kpf_protocol::post::legs_in(&sg.tx.payload).expect("the statement carries its legs");
    assert!(shown.holds(&legs), "the legs are the option position's");
    assert_eq!(legs.market_of(0), Some((pos.s.legs[0].committee, pos.s.legs[0].market)));
    let other = OptionBilateral { base: pos.s.base + 1, ..pos.s.clone() };
    assert!(!shown.holds(&kpf_protocol::post::Legs { fixed: other.fixed_hash(), legs: legs.legs.clone() }), "another base's fixed part is not held");
    let mut leg = pos.s.legs[0];
    leg.size += 1;
    let moved = OptionBilateral { legs: vec![leg], ..pos.s.clone() };
    assert!(!shown.holds(&kpf_protocol::post::Legs { fixed: moved.fixed_hash(), legs: vec![leg.bytes()] }), "another leg is not held");
}

/// The companion's numbers are the model's (`options::Position`, 2.6) on random positions of one option leg, at the
/// line's and the liquidation's rates, a sompi a leg against each side; W and the lines with them.
#[test]
fn the_companion_is_the_model() {
    let w = world();
    let pos = p183o(&w);
    let mut seed = 7u64;
    let mut next = |m: i64| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((seed >> 33) as i64) % m
    };
    let mut checked = 0;
    for _ in 0..400 {
        let mut x = pos.s.clone();
        let code = [3, 4, 5, 6][next(4) as usize];
        let k = KAS * (5 + next(10));
        let l = &mut x.legs[0];
        l.dir = code + 8 * k;
        l.entry = k;
        l.size = SC * (1 + next(20));
        l.line = next(2);
        x.x.a_margin = next(30) * KAS;
        x.x.b_margin = next(30) * KAS + 20_000_000;
        let p = KAS * (3 + next(20)) + next(KAS);
        let t0 = T0 + 100 * next(10);
        let m = x.position();
        for side in [1, 2] {
            let rows = x.trace(&[p], t0, 0, (0, 0), None);
            let tk = PosWithdraw { side, amount: 0, rows, skip: 0, leave: None };
            let hd = risk_head(&x, KIND_WITHDRAW, t0, &tk.said()).expect("a head");
            assert_eq!(hd.lsn, m.line(side, &[p], t0, m.t.line_rate()).expect("R"), "line of {side} at the line's rate");
            assert_eq!(hd.lsq, m.line(side, &[p], t0, m.t.liq_rate()).expect("R"), "line of {side} at the liquidation's rate");
            assert_eq!(hd.lon, m.line(3 - side, &[p], t0, m.t.line_rate()).expect("R"));
            assert_eq!(hd.ws, m.written(side, t0));
            checked += 1;
        }
    }
    assert_eq!(checked, 800);
}

/// Each script's bytes against the page's estimates (3.1), and the library's copy.
#[test]
fn sizes_and_the_library() {
    let names = tb::bilateral_lib_names();
    assert_eq!(names.len(), 132);
    assert!(kpf_protocol::option_artifacts::OPTION.iter().all(|n| names.contains(n)), "a library of the live forms holds them");
    let least = tb::bilateral_lib_copy_least(1);
    println!("a copy of the library holds {} KAS a script", least as f64 / 1e8);
    for n in kpf_protocol::option_artifacts::OPTION {
        println!("{n}: {} bytes", kpf_protocol::option_artifacts::script(n).map(|c| c.len()).unwrap_or(0));
    }
    let w = world();
    let _ = w;
}

<<<<<<< HEAD
/// Review A24A-3 on an option (decision 423): a close that names no leg and says a cut of it is not stated; and the row of
/// one, had it been stated, is answered WRONG whatever the cut. `size - u` of -(2^63 - 1) passes 64 bits: as
/// `KpfBiAnswerRowOption` was, neither verdict was taken at the day.
#[test]
fn a24a_3_a_close_says_no_cut_of_an_option() {
    let w = world();
    let pos = p183o(&w);
    let d = pos.s.legs[0].day;
    let s = pos.s.close(1, &[11 * KAS], d, pos.value as i64).expect("A's close at the day");
    let bound = pos.s.bound_by(KIND_CLOSE, 1, d, &xk(&w.a));
    let state = |said: &[u8]| {
        let f = w.coin(d as u64);
        ob::option_state(&w.lib, &pos, &w.script("KpfBiStateOption"), &Statement { arg: kpf_protocol::committee::blake2b(said), ..s.st }, said, w.payer(&f)).expect("built")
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
=======
/// H1: either side of the option position handed to C by `KpfBiHandOver`, the legs, the base and the margins as they were;
/// the writer's side in C's hands withdraws by C's key; the leaver's own signature missing, or the holder's line changed
/// on the way, refused.
#[test]
fn h1_an_option_side_handed_over() {
    use kpf_protocol::side;
    let w = world();
    for s in [1i64, 2] {
        let pos = p183o(&w);
        let f = w.coin(LANDED + 200);
        let (b, next) = side::hand_over(&w.lib, &pos, &w.script("KpfBiHandOver"), s, xk(&w.c), 3 * KAS, w.payer(&f)).expect("a hand-over");
        let sg = w.ok("an option's side handed over", &b);
        assert_eq!((next.key_of(s), next.key_of(3 - s)), (Some(xk(&w.c)), pos.s.key_of(3 - s)));
        assert_eq!((&next.legs, next.base, next.x.a_margin, next.x.b_margin), (&pos.s.legs, pos.s.base, pos.s.x.a_margin, pos.s.x.b_margin), "what the option is stays");
        let leaver = pos.s.key_of(s).unwrap();
        assert!(sg.tx.outputs.iter().any(|o| o.script_public_key == kpf_protocol::tx::p2pk_spk(&leaver) && o.value == 3 * KAS as u64), "the leaver is paid beside it");
        // (Another state than the position with C at the side's place: the holder's line set to exercised on the way.)
        let mut lied = next.clone();
        lied.legs[0].line = 1;
        let mut bad = b.clone();
        bad.tx.outputs[0].script_public_key = kpf_protocol::thin_build::hash_spk(&w.lib, &lied.hash());
        w.refused("the option changed under a hand-over", &bad);
        // (Without the leaver: C's signature in its place.)
        let mut keys = KeySet::new();
        for k in [&w.c, &w.f] {
            keys.add_keypair(*k);
        }
        assert!(b.sign(&keys).is_err(), "the leaver's key signs a hand-over");
        if s == 2 {
            let pos = nth(&sg, 0, next, LANDED + 210);
            let t0 = LANDED as i64 + 400;
            let st = pos.s.take(2, 5 * KAS, &[9 * KAS], t0, pos.value as i64, (0, 0), None).expect("C, the writer now, withdraws");
            assert_eq!(st.st.stater_key, xk(&w.c));
            let q = stated_and_disputed(&w, &pos, &st.st, &st.tk.said(), &w.a, 0, "C's withdrawal");
            end_answered(&w, &q, &pos.s.bound_by(KIND_WITHDRAW, 2, t0, &xk(&w.c)), &st.tk, "KpfBiAnswerWithdrawOption", true, "C's withdrawal");
        }
    }
}

/// H1: a side of the option position offered through the registry's anchor and taken by C alone; the leaver paid its price,
/// the margin added since and the note's coins less the gift. Refused: the leaver paid a sompi less; another option written
/// in the position's place (its strike, its day, its line, its base); the taking of a note of another option.
#[test]
fn h1_an_option_side_offered_and_taken() {
    use kpf_protocol::side;
    let w = world();
    for s in [1i64, 2] {
        let pos = p183o(&w);
        let leaver = if s == 1 { &w.a } else { &w.b };
        let o = side::offered(&pos.s, s, 7 * KAS, KAS / 2, [0; 32], 90_000).expect("offered");
        assert!(side::is_offer_of(&pos.s, &o));
        let anchor: kpf_protocol::thin_build::Anchor = OLive { s: (), value: KAS as u64, id: Some(Hash::from_bytes(OID)), op: op(w.k()), daa: LANDED };
        let f = vec![KeyUtxo { key: xk(leaver), ..w.coin(LANDED)[0].clone() }];
        let b = tb::bilateral_offer_place(&w.lib, &anchor, &w.script("KpfOfferPlaceBilateral"), &o, 2 * KAS as u64, Payer { funds: &f, change_to: xk(leaver), rate: MIN_FEE_RATE }).expect("placed");
        let note = nth(&w.ok("an option's side offered", &b), 0, o, LANDED + 50);
        // (A KAS and a half added to the side after the offer: the leaver has it back.)
        let f = w.coin(LANDED + 10);
        let (bd, added) = ob::option_deposit(&w.lib, &pos, &w.script("KpfBiDeposit"), s, 150_000_000, w.payer(&f)).expect("an addition");
        let pos = nth(&w.ok("coins added", &bd), 0, added, LANDED + 60);
        assert!(side::is_offer_of(&pos.s, &o), "the note outlives an addition");
        let f = vec![KeyUtxo { key: xk(&w.c), ..w.coin(LANDED + 400)[0].clone() }];
        let p = Payer { funds: &f, change_to: xk(&w.c), rate: MIN_FEE_RATE };
        let (b, next) = side::offer_take(&w.lib, &pos, &note, &w.script("KpfOfferTakeBilateral"), xk(&w.c), 2 * KAS, p).expect("a taking");
        let sg = w.ok("an option's side taken", &b);
        assert_eq!((next.key_of(s), &next.legs, next.base), (Some(xk(&w.c)), &pos.s.legs, pos.s.base));
        let paid = sg.tx.outputs.iter().find(|x| x.script_public_key == kpf_protocol::tx::p2pk_spk(&xk(leaver))).expect("the leaver's").value as i64;
        assert_eq!(paid, 7 * KAS + 150_000_000 + 2 * KAS - KAS / 2);
        let value = pos.value + 2 * KAS as u64;
        let as_ = |what: &str, y: &OptionBilateral, value: u64, paid: i64| {
            let b = side::offer_take_as(&w.lib, &pos, &note, &w.script("KpfOfferTakeBilateral"), xk(&w.c), 2 * KAS, y, value, paid, 2 + 1, p).expect("built");
            w.refused(what, &b);
        };
        as_("the leaver paid a sompi less", &next, value, paid - 1);
        as_("the position holding less", &next, value - 1, paid);
        let mut y = next.clone();
        y.legs[0].line = 1;
        as_("the holder's line changed", &y, value, paid);
        let mut y = next.clone();
        y.legs[0].day += DAY_DAA;
        as_("another day", &y, value, paid);
        as_("another base", &OptionBilateral { base: next.base - 1, ..next.clone() }, value, paid);
        // (A note of the same key and side on another option: not this position's, by the model and by the script.)
        let mut other = pos.s.clone();
        other.legs[0].dir += 8 * KAS;
        let lie = side::offered(&other, s, KAS, 0, [0; 32], 90_000).expect("an offer of another strike");
        assert!(!side::is_offer_of(&pos.s, &lie));
        let live = OLive { s: lie, value: KAS as u64, id: Some(Hash::from_bytes(OID)), op: op(w.k()), daa: LANDED };
        assert!(side::offer_take(&w.lib, &pos, &live, &w.script("KpfOfferTakeBilateral"), xk(&w.c), 0, p).is_err());
        let b = side::offer_take_as(&w.lib, &pos, &live, &w.script("KpfOfferTakeBilateral"), xk(&w.c), 0, &OptionBilateral { x: kpf_protocol::bilateral::Bilateral { a_margin: next.x.a_margin - if s == 1 { 2 * KAS } else { 0 }, b_margin: next.x.b_margin - if s == 2 { 2 * KAS } else { 0 }, ..next.x.clone() }, ..next.clone() }, pos.value, 2 * KAS, 3, p).expect("built");
        w.refused("a note of another option", &b);
    }
}

/// H1: an option position ended before its day by both keys (`KpfBiCloseBoth`), paid as they say; by one key's signature in
/// both places refused.
#[test]
fn h1_an_option_position_closed_by_both() {
    use kpf_protocol::side;
    let w = world();
    let pos = p183o(&w);
    let f = w.coin(LANDED);
    let (to_a, to_b) = (4 * KAS, pos.value as i64 - 4 * KAS);
    let b = side::close_both(&w.lib, &pos, &w.script("KpfBiCloseBoth"), to_a, to_b, w.payer(&f)).expect("a close by both");
    let sg = w.ok("an option closed by both", &b);
    for (k, v) in [(&w.a, to_a), (&w.b, to_b)] {
        assert!(sg.tx.outputs.iter().any(|o| o.script_public_key == kpf_protocol::tx::p2pk_spk(&xk(k)) && o.value as i64 == v));
    }
    assert!(side::close_both(&w.lib, &pos, &w.script("KpfBiCloseBoth"), to_a, to_b - 1, w.payer(&f)).is_err(), "the two parts are all it holds");
    // (B's signature in A's place: a position told with B at both sides is another state, and its hash is not the one held.)
    let twice = OLive { s: OptionBilateral { x: kpf_protocol::bilateral::Bilateral { a_key: xk(&w.b), ..pos.s.x.clone() }, ..pos.s.clone() }, ..pos.clone() };
    let bad = side::close_both(&w.lib, &twice, &w.script("KpfBiCloseBoth"), 1, pos.value as i64 - 1, w.payer(&f));
    if let Ok(mut b) = bad {
        b.entries[0].script_public_key = kpf_protocol::thin_build::hash_spk(&w.lib, &pos.s.hash());
        w.refused("both signatures one key's", &b);
    }
}
>>>>>>> main
