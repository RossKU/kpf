//! Options, step O2: the merge of positions of options with each other and with futures positions (`KpfBiMergeOption`),
//! the companion of several legs (`KpfBiRiskOptionLegs`) and the two ends that read it (`KpfBiAnswerCloseOptionLegs`,
//! `KpfBiAnswerWithdrawOptionLegs`; docs/DESIGN-OPTIONS.md 2.6, 3.4, 9's row of O2), at the engine, in a library of the
//! live forms that holds them (78 names). Every transaction is the builders'; a forgery is the model's arithmetic with one
//! rule broken.
//!
//! - `merge_covered_call`: P long 10 futures at 10 against Q, and P writing Q 10 calls at 11 (x 0.5): merged, P's line by
//!   R is the move of the futures alone up to the strike (2.6's table), P withdraws to its floor W at 10 (a sompi more
//!   WRONG), is stepped at 8.5 (its whole WRONG there), liquidated whole at 7, and closed at the day.
//! - `merge_protective_put`: P long 10 futures at 10 holding Q's 10 puts at 9.5: P's line at 9 is 9.50 on the worthless
//!   line and nothing on the exercised one; P writes its line exercised by a withdrawal of no amount, RIGHT.
//! - `merge_asks`: the counter margins summed by a merge of one key or none, each the greater of the two by a merge both
//!   sign, the bases summed; each forged the other way refused; refusals of the merge.
//! - `merge_never_below_line`: 4,000 random pairs: where each side stands in both, it stands in the one.
//! - `merge_companion_is_the_model`: the companion's numbers of random positions of two to four legs (two markets) are
//!   `options::Position`'s, its search never missing a cut the model finds; a sample answered at the engine.
//! - `the_search_shown_is_the_search_tried`: of random liquidations of one to five legs, the companion that checks a
//!   proof and the one that tries every cut take the same `found`, each refuses the other one, and a proof of a cut that
//!   does not restore, or of weights that show nothing, is refused (docs/DESIGN-SPLIT.md, 5).
//! - `merge_sizes_and_masses`: the scripts' bytes, the deepest stacks, an end of four legs within a standard
//!   transaction's mass.

#![allow(dead_code)]

use std::cell::RefCell;
use std::collections::BTreeMap;

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral::{Bilateral, BilateralOrder, BilateralTerms, By};
use kpf_protocol::bilateral_build::{self as tb};
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::DayNote;
use kpf_protocol::cross::{XLeg, XTerms};
use kpf_protocol::either_build as eb;
use kpf_protocol::option_build::{self as ob, Merged, OptionPriceSource};
use kpf_protocol::option_legs::{option_merge, risk_head_legs, MergeIn};
use kpf_protocol::option_stmt::{self as os, close_end, close_outs, risk_head, withdraw_end, RiskHead, KIND_CLOSE, KIND_LIQUIDATE, KIND_WITHDRAW};
use kpf_protocol::options::{next_day_of, option_match, Leg, OptionBilateral, Series, CALL, DAY_DAA, PUT};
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
const T0: i64 = 8_000;
/// The node's standard limit of a transaction's mass.
const STANDARD_MASS: u64 = 100_000;

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x5f;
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
    other: CMarket,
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
    fn terms_of(&self, m: &CMarket) -> BilateralTerms {
        let t = XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 };
        BilateralTerms { t, market: m.id(), committee: m.committee_id, scale: SC, price_max: m.p.price_max, dispute_period: 600, bond_bps: 1_000 }
    }
    fn terms(&self) -> BilateralTerms {
        self.terms_of(&self.market)
    }
    fn day(&self) -> i64 {
        next_day_of(&self.market.id(), 10_000, DAY_DAA)
    }
    /// Signed and run: taken by every input, or the test fails. The deepest stack of each script input is kept, and
    /// each transaction's size, compute mass and storage mass.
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
    let other = CMarket::testnet(Hash::from_bytes(CID).as_bytes(), [0xc1; 32]);
    let funds = vec![KeyUtxo { outpoint: op(1), amount: 2_000 * KAS as u64, daa: LANDED, key: xk(&f) }];
    let (g, lib) = eb::either_lib_genesis(1, 13 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = eb::either_lib_scripts(&gs.tx, LANDED);
    W { p, q, c, f, keys, lib, scripts, market, other, most: RefCell::new(BTreeMap::new()), sizes: RefCell::new(BTreeMap::new()), n: RefCell::new(100) }
}

fn order(tpl: [u8; 32], owner: &Keypair, way: i64, units: i64, limit: i64, margin: i64, cap: i64, ask: i64, n: u8) -> BilateralOrder {
    BilateralOrder { tpl, owner: xk(owner), direction: way, left: units, price: limit, margin, tip: 0, counter_margin: ask, margin_cap: cap, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [n; 8] }
}

/// A position of options as a match of `holder`'s order and `writer`'s writes it: `n` units of the series at `x`, the
/// holder bringing `hm` and the writer `wm`, each order asking `ask` basis points of N_s of the other.
#[allow(clippy::too_many_arguments)]
fn optioned(w: &W, code: i64, k: i64, x: i64, n: i64, holder: &Keypair, hm: i64, writer: &Keypair, wm: i64, ask: i64) -> OLive<OptionBilateral> {
    let s = Series { terms: w.terms(), code, strike: k, day: w.day() };
    let l = order(s.hash(), holder, 1, n, x, hm, 1_500, ask, 1);
    let r = order(s.hash(), writer, 2, n, x, wm, 1_500, ask, 2);
    let m = option_match(&s, &l, l.value(), &r, r.value(), n, x, [LANDED as i64; 2]).expect("the match");
    OLive { s: m.position.clone(), value: m.position.pot() as u64, id: Some(Hash::from_bytes(OID)), op: op(w.k()), daa: LANDED }
}

/// A futures position of both margins as a match writes it: `long` long `n` units at `e` against `short`, each with its
/// margin and its ask of the other (A's at 121, B's at 130), one market, no mark.
#[allow(clippy::too_many_arguments)]
fn futures(w: &W, m: &CMarket, long: &Keypair, lm: i64, short: &Keypair, sm: i64, n: i64, e: i64, asks: (i64, i64)) -> (OLive<OptionBilateral>, Bilateral) {
    let t = w.terms_of(m);
    let leg = XLeg { market: t.market, committee: t.committee, scale: SC, price_max: t.price_max, size: n, dir: 1, entry: e };
    let x = Bilateral { t: t.t, legs: vec![leg], a_key: xk(long), b_key: xk(short), a_margin: lm, b_margin: sm, cooldown: 0, dispute_period: 600, bond_bps: 1_000, a_counter_margin: asks.0, b_counter_margin: asks.1, birth: [[1; 8], [2; 8]], count: 1, a_cooldown: 0, b_cooldown: 0, fees: vec![] };
    let o = OptionBilateral::of_futures(&x).expect("a futures position");
    assert_eq!(o.plain_hash(), x.hash(), "the merge reads a futures position by its own hash");
    (OLive { s: o, value: x.pot() as u64, id: Some(Hash::from_bytes(OID)), op: op(w.k()), daa: LANDED }, x)
}

fn nth<T>(sg: &OSigned, i: usize, s: T, daa: u64) -> OLive<T> {
    let o = &sg.tx.outputs[i];
    OLive { s, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: i as u32 }, daa }
}

/// The merge of `f` (unmarked: a futures position) and `o` by `by`, run: the one position.
fn mi(p: &OptionBilateral, marked: bool) -> MergeIn<'_> {
    MergeIn { pos: p, marked, held: p.pot(), landed: LANDED as i64 }
}

fn merged(w: &W, f: &OLive<OptionBilateral>, fm: bool, o: &OLive<OptionBilateral>, om: bool, by: By, what: &str) -> OLive<OptionBilateral> {
    let coin = w.coin(ob::option_merge_coin_time(f, o, by).max(LANDED as i64 + 1_000) as u64);
    let (b, out) = ob::option_merge_tx(&w.lib, &Merged { live: f, marked: fm }, &Merged { live: o, marked: om }, &w.script("KpfBiMergeOption"), by, w.payer(&coin)).unwrap_or_else(|e| panic!("{what}: {e}"));
    let sg = w.ok(what, &b);
    let daa = (f.daa.max(o.daa) + 1_100).max(out.x.cooldown as u64);
    nth(&sg, 0, out, daa)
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

/// Point 0 answered with `right` by its end beside its companion (those of several legs): taken, and the other verdict
/// refused.
fn end_answered(w: &W, q: &OLive<Pointed>, on: &OptionBilateral, tk: &PosWithdraw, right: bool, what: &str) {
    let (end, risk) = ob::end_names(q.s.st.kind, tk, on);
    assert!(end.ends_with("Legs") && risk == "KpfBiRiskOptionLegs", "{what}: a position of several legs is answered by the ends of several legs");
    let f = w.coin(q.s.st.t0 as u64);
    // (The funder answers: its pay of a right point is its change, decision 217 of docs/DESIGN-STAKE-CAP.md.)
    let (b, v) = ob::option_answer_end(&w.lib, q, on, tk, &w.script(end), &w.script(risk), xk(&w.f), w.payer(&f), None, None).expect("the answer");
    assert_eq!(v, right, "{what}: the model's verdict");
    w.ok(&format!("{what}: point 0 {}", if right { "RIGHT" } else { "WRONG" }), &b);
    let f = w.coin(q.s.st.t0 as u64);
    let (b, _) = ob::option_answer_end(&w.lib, q, on, tk, &w.script(end), &w.script(risk), xk(&w.c), w.payer(&f), Some(!right), None).expect("the answer");
    w.refused(&format!("{what}: point 0 answered the other way"), &b);
}

/// A statement of `kind` on `side` with `tk` said, its outputs as its end computes them where its rules but the forged
/// one held: what a forger states.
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

/// The covered call (2.6's table, 3.4): P long 10 futures at 10 against Q with `pm` and 10 KAS; Q holding 10 calls at 11
/// (x 0.5) written by P, Q bringing 5.2 and P 10. Merged by nobody, the futures position first: P is side A, long and
/// writing the call.
fn covered_call(w: &W, pm: i64) -> OLive<OptionBilateral> {
    let (f, _) = futures(w, &w.market, &w.p, pm, &w.q, 10 * KAS, 10 * SC, 10 * KAS, (0, 0));
    let o = optioned(w, CALL, 11 * KAS, KAS / 2, 10 * SC, &w.q, 520_000_000, &w.p, 10 * KAS, 0);
    merged(w, &f, false, &o, true, By::Nobody, "the covered call merged")
}

#[test]
fn merge_covered_call() {
    let w = world();
    let pos = covered_call(&w, 10 * KAS);
    let x = &pos.s;
    assert_eq!((x.x.a_key, x.x.b_key, x.x.a_margin, x.x.b_margin, x.base, x.legs.len()), (xk(&w.p), xk(&w.q), 25 * KAS, 1_020_000_000, 15 * KAS, 2));
    assert_eq!((x.legs[0].dir, x.legs[1].code()), (1, 4), "P long the futures and writing the call (side A wrote it)");
    // 2.6's table, at a rate of 5 %: P's R 5.00 at 10 and 0.75 at 11.5 (the gross 10 and 11.5), a sompi a leg.
    let m = x.position();
    for (p, r) in [(10 * KAS, 5 * KAS), (1_150_000_000, 75_000_000)] {
        let got = m.risk(1, &[p, p], T0, 500).expect("R").total();
        assert!((got - r).abs() <= 2, "R at {p}: {got} against the page's {r}");
    }
    // The companion is the model at the liquidation's and the line's rates; W 5.75 (N_s 115).
    let p10 = 10 * KAS;
    let rows = x.trace(&[p10, p10], T0, 0, (0, 0), None);
    let tk = PosWithdraw { side: 1, amount: 0, rows, skip: 0, leave: None };
    let hd = risk_head_legs(x, KIND_WITHDRAW, T0, &tk.said()).expect("the head of two legs");
    assert_eq!((hd.lsq, hd.lsn, hd.ws), (m.line(1, &[p10, p10], T0, 450).unwrap(), m.line(1, &[p10, p10], T0, 550).unwrap(), 575_000_000));
    // P withdraws at 10 all above its floor: W 5.75 kept of 25 (the asks summed would keep 10.75, 3.4).
    let take = x.take_max(1, &[p10, p10], T0);
    assert_eq!(take, 25 * KAS - 575_000_000, "P keeps W, 5.75 KAS");
    let s = x.take(1, take, &[p10, p10], T0, pos.value as i64, (0, 0), None).expect("P's withdrawal");
    let bound = x.bound_by(KIND_WITHDRAW, 1, T0, &xk(&w.p));
    let q = stated_and_disputed(&w, &pos, &s.st, &s.tk.said(), &w.q, 0, "P's 19.25 at 10");
    end_answered(&w, &q, &bound, &s.tk, true, "P's 19.25 at 10");
    let tk = PosWithdraw { side: 1, amount: take + 1, rows: x.trace(&[p10, p10], T0, 0, (0, 0), None), skip: 0, leave: None };
    let st = forged(x, KIND_WITHDRAW, &tk, T0, pos.value as i64, xk(&w.p), None);
    let q = stated_and_disputed(&w, &pos, &st, &tk.said(), &w.q, 0, "P's 19.25 and a sompi");
    end_answered(&w, &q, &bound, &tk, false, "P's 19.25 and a sompi");

    // P with 1 KAS beside its premium (A's margin 16): at 8.5 below its line, a step of the futures restores it; the
    // whole there is WRONG; at 7 no step restores and the whole is RIGHT.
    let pos = covered_call(&w, KAS);
    let x = &pos.s;
    let p = 850_000_000;
    assert!(x.position().liquidated(1, &[p, p], T0).unwrap(), "P is below its line at 8.5");
    let s = x.liq_or_step(1, &[p, p], T0, pos.value as i64).expect("the tool").expect("a statement");
    assert!(os::is_step(KIND_LIQUIDATE, &s.tk) && s.tk.cut_k() == 1, "a step of the futures leg");
    let bound = x.bound_by(KIND_LIQUIDATE, 1, T0, &xk(&w.q));
    let q = stated_and_disputed(&w, &pos, &s.st, &s.tk.said(), &w.p, 0, "P's step at 8.5");
    end_answered(&w, &q, &bound, &s.tk, true, "P's step at 8.5");
    let mut tk = PosWithdraw { side: 1, amount: 0, rows: x.trace(&[p, p], T0, 0, (0, 0), None), skip: 0, leave: None };
    tk.amount = tk.rows[1].wa.max(tk.rows[1].wb) * 50 / 10_000;
    let hd = risk_head(&bound, KIND_LIQUIDATE, T0, &tk.said()).expect("a head");
    assert_eq!(hd.found, 1, "a cut restores P at 8.5");
    let st = forged(x, KIND_LIQUIDATE, &tk, T0, pos.value as i64, xk(&w.q), None);
    let q = stated_and_disputed(&w, &pos, &st, &tk.said(), &w.p, 0, "the whole at 8.5");
    end_answered(&w, &q, &bound, &tk, false, "the whole at 8.5");
    let p = 7 * KAS;
    let s = x.liq_or_step(1, &[p, p], T0, pos.value as i64).expect("the tool").expect("a statement");
    assert!(!os::is_step(KIND_LIQUIDATE, &s.tk), "no step restores P at 7: the whole");
    let q = stated_and_disputed(&w, &pos, &s.st, &s.tk.said(), &w.p, 0, "the whole at 7");
    end_answered(&w, &q, &bound, &s.tk, true, "the whole at 7");

    // At the day: P closes at 12 (the futures at 12, the call ended at its day note's 12): RIGHT; its option row's price
    // by the day note.
    let pos = covered_call(&w, 10 * KAS);
    let x = &pos.s;
    let d = w.day();
    let p12 = 12 * KAS;
    assert!(x.close(1, &[p12, p12], T0, pos.value as i64).is_err(), "no close before the day: an exercise before it");
    let s = x.close(1, &[p12, p12], d, pos.value as i64).expect("P's close at the day");
    let paid: Vec<i64> = s.st.outs.list().iter().map(|o| o.value).collect();
    assert_eq!(paid, vec![25 * KAS + 20 * KAS - 10 * KAS, 1_020_000_000 - 20 * KAS + 10 * KAS], "P 35, Q 0.2: the futures' 20 less the call's 10");
    let bound = x.bound_by(KIND_CLOSE, 1, d, &xk(&w.p));
    let q = stated_and_disputed(&w, &pos, &s.st, &s.tk.said(), &w.q, 0, "P's close at the day");
    end_answered(&w, &q, &bound, &s.tk, true, "P's close at the day");
    let note = OLive { s: DayNote { committee: CID, market: w.market.id(), day: d, price: p12, spread: 10, lo: p12, hi: p12 }, value: KAS as u64, id: Some(Hash::from_bytes(CID)), op: op(w.k()), daa: d as u64 };
    let q = stated_and_disputed(&w, &pos, &s.st, &s.tk.said(), &w.q, 4, "P's close at the day, the call's price");
    let f = w.coin(d as u64);
    let (b, v) = ob::option_answer_price(&w.lib, &q, &bound, &s.tk, &w.script("KpfBiAnswerPriceOption"), OptionPriceSource::Day(&note), xk(&w.c), w.payer(&f), None).expect("the price");
    assert!(v);
    w.ok("P's close at the day: the call's price RIGHT by the day note", &b);
    // Its futures row, answered by the built row answer.
    let q = stated_and_disputed(&w, &pos, &s.st, &s.tk.said(), &w.q, 1, "P's close at the day, the futures row");
    let f = w.coin(d as u64);
    let (b, v) = ob::option_answer_row(&w.lib, &q, &bound, &s.tk, &w.script("KpfStmtAnswerRow"), xk(&w.c), w.payer(&f), None).expect("the row");
    assert!(v);
    w.ok("P's close at the day: the futures row RIGHT", &b);
}

/// Decision 364 of docs/DESIGN-STAKE-CAP.md on a covered call at its day: P lies at its futures leg's price, whose market
/// nobody priced at that time, disputes the ended call's price itself and answers it RIGHT by the day's note. Before, the
/// statement was then final; now the futures' price is disputed after it, and lapses. The same with the call's price the
/// lie and no day note.
#[test]
fn a24a_1_one_price_silent_beside_an_ended_option() {
    use kpf_protocol::thin_build as thb;
    let w = world();
    let pos = covered_call(&w, 10 * KAS);
    let d = w.day();
    let p12 = 12 * KAS;
    let s = pos.s.close(1, &[p12 + KAS, p12], d, pos.value as i64).expect("P's close at the lie");
    let bound = pos.s.bound_by(KIND_CLOSE, 1, d, &xk(&w.p));
    let q = stated_and_disputed(&w, &pos, &s.st, &s.tk.said(), &w.p, 4, "P disputes its own right price");
    let note = OLive { s: DayNote { committee: CID, market: w.market.id(), day: d, price: p12, spread: 10, lo: p12, hi: p12 }, value: KAS as u64, id: Some(Hash::from_bytes(CID)), op: op(w.k()), daa: d as u64 };
    let f = w.coin(d as u64);
    let (b, v) = ob::option_answer_price(&w.lib, &q, &bound, &s.tk, &w.script("KpfBiAnswerPriceOption"), OptionPriceSource::Day(&note), xk(&w.p), w.payer(&f), None).expect("the price");
    assert!(v);
    let again = nth(&w.ok("the call's price RIGHT", &b), 0, q.s.stood(), q.daa + 1_200);
    let f = w.coin(d as u64);
    let (b, _) = thb::point_dispute_as(&w.lib, &again, Some(&s.tk.said()), &w.script("KpfStmtDisputePoint"), xk(&w.q), 4, &[], w.payer(&f)).expect("the dispute");
    w.refused("the call's price disputed twice", &b);
    let f = w.coin(d as u64);
    let (b, q2) = thb::point_dispute_as(&w.lib, &again, Some(&s.tk.said()), &w.script("KpfStmtDisputePoint"), xk(&w.q), 2, &[], w.payer(&f)).expect("the dispute");
    let q2 = nth(&w.ok("the futures' price disputed after it", &b), 0, q2, again.daa + 100);
    let f = w.coin(d as u64);
    let sg = w.ok("and lapsed", &thb::point_lapse(&w.lib, &q2, &w.script("KpfStmtDisputePoint"), w.payer(&f)).expect("the lapse"));
    assert_eq!((sg.tx.outputs[0].script_public_key.clone(), sg.tx.outputs[0].value as i64), (thb::hash_spk(&w.lib, &s.st.position), s.st.held), "the position again");
}

/// 8.1, 5 (decision 59): the covered call at its day, its call settled by P's withdrawal of no amount at the day note's
/// price 10.4 (the call entered again at it, the futures' gain in the margins; RIGHT beside the companion of several legs), then
/// dropped by anyone beside its day note (`KpfBiMergeOption.drop`): the futures leg alone goes on, and P's withdrawal of
/// it is answered by the ends of one leg. Refused by the model: a call not entered again at its note's price, a futures
/// leg, the last leg.
#[test]
fn merge_drop_an_ended_option() {
    let w = world();
    let pos = covered_call(&w, 10 * KAS);
    let x = &pos.s;
    let d = w.day();
    let pd = 1_040_000_000;
    let note = OLive { s: DayNote { committee: CID, market: w.market.id(), day: d, price: pd, spread: 10, lo: pd, hi: pd }, value: KAS as u64, id: Some(Hash::from_bytes(CID)), op: op(w.k()), daa: d as u64 };
    assert!(kpf_protocol::option_legs::option_drop(x, 2, &note.s).is_err(), "the call entered at K, not at its note's price: settle it first");
    let s = x.take(1, 0, &[pd, pd], d, pos.value as i64, (0, 0), None).expect("the settlement");
    let after = s.after.clone().expect("the position after");
    assert_eq!((after.legs[1].entry, after.x.a_margin, after.x.b_margin), (pd, 29 * KAS, 620_000_000), "the call at 10.4 (out of the money: nothing), the futures' gain of 4 moved");
    let bound = x.bound_by(KIND_WITHDRAW, 1, d, &xk(&w.p));
    let q = stated_and_disputed(&w, &pos, &s.st, &s.tk.said(), &w.q, 0, "the settlement at the day");
    end_answered(&w, &q, &bound, &s.tk, true, "the settlement at the day");
    let settled = OLive { s: after.clone(), value: pos.value, id: Some(Hash::from_bytes(OID)), op: op(w.k()), daa: d as u64 + 1_000 };
    assert!(kpf_protocol::option_legs::option_drop(&after, 1, &note.s).is_err(), "a futures leg is not dropped");
    let coin = w.coin(d as u64 + 1_000);
    let (b, one) = ob::option_drop_tx(&w.lib, &settled, &w.script("KpfBiMergeOption"), 2, &note, w.payer(&coin)).expect("the drop");
    w.ok("the call dropped", &b);
    assert_eq!((one.legs.len(), one.x.count % 1_000, one.legs[0].is_option(), one.x.a_margin), (1, 1, false, after.x.a_margin));
    assert!(kpf_protocol::option_legs::option_drop(&one, 1, &note.s).is_err(), "the last leg stays");
    // The futures leg goes on: P's withdrawal of 1 KAS at 12, answered by the ends of one leg.
    let live = OLive { s: one.clone(), value: pos.value, id: Some(Hash::from_bytes(OID)), op: op(w.k()), daa: d as u64 + 2_650 };
    let t = d + 2_700;
    let s = one.take(1, KAS, &[pd], t, live.value as i64, (0, 0), None).expect("P's 1 KAS");
    let bound = one.bound_by(KIND_WITHDRAW, 1, t, &xk(&w.p));
    let q = stated_and_disputed(&w, &live, &s.st, &s.tk.said(), &w.q, 0, "P's 1 KAS after the drop");
    let f = w.coin(t as u64);
    let (b, v) = ob::option_answer_end(&w.lib, &q, &bound, &s.tk, &w.script("KpfBiAnswerWithdrawOption"), &w.script("KpfBiRiskOption"), xk(&w.c), w.payer(&f), None, None).expect("the answer");
    assert!(v);
    w.ok("P's 1 KAS after the drop: point 0 RIGHT", &b);
}

/// Decision 216 of docs/DESIGN-STAKE-CAP.md (review R2): a false day note at the strike drops no option. The protective
/// put at its day, the put in the money at 9 (P, its holder, owed 5 KAS): a day note at K = 9.5, which equals the
/// unsettled leg's entry, is refused by `drop` at the engine (the leg's line is not `ENTERED`), and so is the honest note
/// at 9 before a statement. A statement at the day writes the put entered again at 9, its line `ENTERED` (its option row
/// RIGHT; the same row with the line left worthless WRONG); then the drop beside the note at 9 is taken, and beside the
/// note at K refused.
#[test]
fn drop_only_after_a_statement_at_the_day() {
    let w = world();
    let (f, _) = futures(&w, &w.market, &w.p, 20 * KAS, &w.q, 10 * KAS, 10 * SC, 10 * KAS, (0, 0));
    let o = optioned(&w, PUT, 950_000_000, 30_000_000, 10 * SC, &w.p, 320_000_000, &w.q, 10 * KAS, 0);
    let pos = merged(&w, &f, false, &o, true, By::Nobody, "the protective put merged");
    let x = &pos.s;
    let d = w.day();
    let (k, p12) = (950_000_000, 9 * KAS);
    let note_at = |price: i64| OLive { s: DayNote { committee: CID, market: w.market.id(), day: d, price, spread: 10, lo: price, hi: price }, value: KAS as u64, id: Some(Hash::from_bytes(CID)), op: op(w.k()), daa: d as u64 };
    let (false_note, note) = (note_at(k), note_at(p12));
    assert_eq!((x.legs[1].entry, x.legs[1].line), (k, kpf_protocol::options::WORTHLESS), "the put unsettled: its entry K, its line worthless");
    let mut gone = x.clone();
    gone.legs.remove(1);
    gone.x.count -= 1;
    let live = OLive { s: x.clone(), value: pos.value, id: Some(Hash::from_bytes(OID)), op: op(w.k()), daa: d as u64 + 1_000 };
    assert!(kpf_protocol::option_legs::option_drop(x, 2, &false_note.s).is_err(), "the model refuses the false note at K");
    for (n, what) in [(&false_note, "a false day note at K"), (&note, "the day note at 9 before a statement")] {
        let coin = w.coin(d as u64 + 1_000);
        let b = ob::option_drop_as(&w.lib, &live, &w.script("KpfBiMergeOption"), 2, n, &gone, w.payer(&coin)).expect("the forged drop");
        w.refused(&format!("the put in the money dropped by {what}"), &b);
    }
    // The statement at the day: P's withdrawal of no amount at 9 settles the put (Q pays P 5, P loses 10 on the futures).
    let s = x.take(1, 0, &[p12, p12], d, pos.value as i64, (0, 0), None).expect("the settlement");
    let after = s.after.clone().expect("the position after");
    assert_eq!((after.legs[1].entry, after.legs[1].line, after.x.a_margin), (p12, kpf_protocol::options::ENTERED, 20 * KAS + 20_000_000 - 5 * KAS), "the put entered again at its day, P's margin less the futures' 10 and with the put's 5");
    let bound = x.bound_by(KIND_WITHDRAW, 1, d, &xk(&w.p));
    let q = stated_and_disputed(&w, &pos, &s.st, &s.tk.said(), &w.q, 3, "the settlement at the day, its option row");
    let f = w.coin(d as u64);
    let (b, v) = ob::option_answer_row(&w.lib, &q, &bound, &s.tk, &w.script("KpfBiAnswerRowOption"), xk(&w.c), w.payer(&f), None).expect("the row");
    assert!(v);
    w.ok("the settlement at the day: the option row RIGHT", &b);
    // The same row with the put's line left worthless: WRONG at the engine.
    let mut rows = s.tk.rows.clone();
    let r1 = rows[0];
    rows[1] = kpf_protocol::option_stmt::row_after(&r1, &x.legs[1], p12, d, false, 0, kpf_protocol::options::WORTHLESS);
    let tk = PosWithdraw { side: 1, amount: 0, rows, skip: 0, leave: None };
    let mut worthless = after.clone();
    worthless.legs[1].line = kpf_protocol::options::WORTHLESS;
    let mut outs: Vec<kpf_protocol::thin::Out> = s.st.outs.list().to_vec();
    outs[0].to = worthless.hash();
    let st = Statement { arg: tk.arg(), outs: kpf_protocol::thin::Outs::of(&outs).expect("the outputs"), ..s.st };
    let q = stated_and_disputed(&w, &pos, &st, &tk.said(), &w.q, 3, "the line left worthless at the day");
    let f = w.coin(d as u64);
    let (b, v) = ob::option_answer_row(&w.lib, &q, &bound, &tk, &w.script("KpfBiAnswerRowOption"), xk(&w.c), w.payer(&f), None).expect("the row");
    assert!(!v, "an ended option is written entered again at its day");
    w.ok("the line left worthless at the day: the option row WRONG", &b);
    let f = w.coin(d as u64);
    let (b, _) = ob::option_answer_row(&w.lib, &q, &bound, &tk, &w.script("KpfBiAnswerRowOption"), xk(&w.c), w.payer(&f), Some(true)).expect("the row");
    w.refused("the line left worthless at the day: RIGHT", &b);
    // Applied, the put is dropped beside the note at 9, and not beside the false note at K.
    let settled = OLive { s: after.clone(), value: pos.value, id: Some(Hash::from_bytes(OID)), op: op(w.k()), daa: d as u64 + 1_000 };
    let mut gone = after.clone();
    gone.legs.remove(1);
    gone.x.count -= 1;
    let coin = w.coin(d as u64 + 1_000);
    let b = ob::option_drop_as(&w.lib, &settled, &w.script("KpfBiMergeOption"), 2, &false_note, &gone, w.payer(&coin)).expect("the forged drop");
    w.refused("the settled put dropped by the note at K", &b);
    let coin = w.coin(d as u64 + 1_000);
    let (b, one) = ob::option_drop_tx(&w.lib, &settled, &w.script("KpfBiMergeOption"), 2, &note, w.payer(&coin)).expect("the drop");
    w.ok("the settled put dropped by the note at 9", &b);
    assert_eq!((one.legs.len(), one.x.a_margin), (1, after.x.a_margin));
}

/// The protective put (2.6's table): P long 10 futures at 10 holding Q's 10 puts at 9.5 (x 0.3). At 9 P's line is 9.50 on
/// the worthless line and nothing on the exercised one; P writes its line exercised by a withdrawal of no amount, RIGHT
/// at its end and its row; Q may not write it.
#[test]
fn merge_protective_put() {
    let w = world();
    let (f, _) = futures(&w, &w.market, &w.p, 20 * KAS, &w.q, 10 * KAS, 10 * SC, 10 * KAS, (0, 0));
    let o = optioned(&w, PUT, 950_000_000, 30_000_000, 10 * SC, &w.p, 320_000_000, &w.q, 10 * KAS, 0);
    let pos = merged(&w, &f, false, &o, true, By::Nobody, "the protective put merged");
    let x = &pos.s;
    assert_eq!((x.legs[0].dir, x.legs[1].code(), x.legs.len()), (1, 5, 2), "P long and holding the put (side A holds it)");
    let p9 = 9 * KAS;
    let m = x.position();
    let r0 = m.risk(1, &[p9, p9], T0, 500).unwrap().total();
    assert!((r0 - 950_000_000).abs() <= 2, "the worthless line at 9: {r0}");
    let s = x.take(1, 0, &[p9, p9], T0, pos.value as i64, (0, 0), Some(1)).expect("P's line exercised");
    let after = s.after.clone().expect("the position after");
    let r1 = after.position().risk(1, &[p9, p9], T0, 500).unwrap().total();
    assert!(r1 <= 2, "the exercised line at 9: {r1}");
    let bound = x.bound_by(KIND_WITHDRAW, 1, T0, &xk(&w.p));
    let q = stated_and_disputed(&w, &pos, &s.st, &s.tk.said(), &w.q, 0, "P's line exercised");
    end_answered(&w, &q, &bound, &s.tk, true, "P's line exercised");
    let q = stated_and_disputed(&w, &pos, &s.st, &s.tk.said(), &w.q, 3, "P's line exercised, its option row");
    let f = w.coin(T0 as u64);
    let (b, v) = ob::option_answer_row(&w.lib, &q, &bound, &s.tk, &w.script("KpfBiAnswerRowOption"), xk(&w.c), w.payer(&f), None).expect("the row");
    assert!(v);
    w.ok("P's line exercised: the option row RIGHT", &b);
    // Q writes P's line in its own withdrawal: the row is WRONG.
    let rows = x.trace(&[p9, p9], T0, 0, (0, 0), Some((1, 1)));
    let tk = PosWithdraw { side: 2, amount: KAS, rows, skip: 0, leave: None };
    let st = forged(x, KIND_WITHDRAW, &tk, T0, pos.value as i64, xk(&w.q), Some((1, 1)));
    let bound = x.bound_by(KIND_WITHDRAW, 2, T0, &xk(&w.q));
    let q = stated_and_disputed(&w, &pos, &st, &tk.said(), &w.p, 3, "Q writes P's line");
    let f = w.coin(T0 as u64);
    let (b, v) = ob::option_answer_row(&w.lib, &q, &bound, &tk, &w.script("KpfBiAnswerRowOption"), xk(&w.c), w.payer(&f), None).expect("the row");
    assert!(!v, "the line is the holder's to write");
    w.ok("Q writes P's line: the option row WRONG", &b);
}

/// 3.4: the counter margins summed by a merge of one key or of none, each the greater of the two by a merge both sign;
/// the bases summed. A merge forged the other way is refused, and so is each of the merge's refusals.
#[test]
fn merge_asks() {
    let w = world();
    let (f, fx) = futures(&w, &w.market, &w.p, 10 * KAS, &w.q, 10 * KAS, 10 * SC, 10 * KAS, (KAS, 2 * KAS));
    // An option of P's holding, so that the keys stand the same way: A P, B Q; each order asking 1,000 bp of N_s.
    let o = optioned(&w, PUT, 950_000_000, 30_000_000, 10 * SC, &w.p, 320_000_000, &w.q, 20 * KAS, 1_000);
    let (oa, obb) = (o.s.x.a_counter_margin, o.s.x.b_counter_margin);
    assert!(oa > 0 && obb > 0);
    for (by, what) in [(By::Nobody, "by nobody"), (By::A, "by P's key"), (By::Both, "by both")] {
        let one = merged(&w, &f, false, &o, true, by, &format!("the asks, {what}"));
        let want = if by == By::Both { (KAS.max(oa), (2 * KAS).max(obb)) } else { (KAS + oa, 2 * KAS + obb) };
        assert_eq!((one.s.x.a_counter_margin, one.s.x.b_counter_margin, one.s.base), (want.0, want.1, o.s.base), "{what}");
        // Forged the other way: refused.
        let mut wrong = one.s.clone();
        let other = if by == By::Both { (KAS + oa, 2 * KAS + obb) } else { (KAS.max(oa), (2 * KAS).max(obb)) };
        (wrong.x.a_counter_margin, wrong.x.b_counter_margin) = other;
        let coin = w.coin(LANDED + 1_000);
        let b = ob::option_merge_as(&w.lib, &Merged { live: &f, marked: false }, &Merged { live: &o, marked: true }, &w.script("KpfBiMergeOption"), &wrong, f.value + o.value, 3, by, w.payer(&coin)).expect("the forgery");
        w.refused(&format!("the asks {what}, forged"), &b);
    }
    // The bases not summed: refused.
    let mut wrong = option_merge(&MergeIn { pos: &f.s, marked: false, held: f.value as i64, landed: f.daa as i64 }, &MergeIn { pos: &o.s, marked: true, held: o.value as i64, landed: o.daa as i64 }, LANDED as i64 + 1_000, By::Nobody).expect("the merge");
    wrong.base += 1;
    let coin = w.coin(LANDED + 1_000);
    let b = ob::option_merge_as(&w.lib, &Merged { live: &f, marked: false }, &Merged { live: &o, marked: true }, &w.script("KpfBiMergeOption"), &wrong, f.value + o.value, 3, By::Nobody, w.payer(&coin)).expect("the forgery");
    w.refused("the bases not summed", &b);
    // The model's refusals: two futures positions; other keys; another market without the mark; beyond four legs; a
    // flag of a holding fee.
    let (g, _) = futures(&w, &w.market, &w.p, 10 * KAS, &w.q, 10 * KAS, SC, 10 * KAS, (0, 0));
    assert!(option_merge(&mi(&f.s, false), &mi(&g.s, false), LANDED as i64, By::Nobody).is_err(), "two futures positions: KpfBiMerge's");
    let (h, _) = futures(&w, &w.market, &w.p, 10 * KAS, &w.c, 10 * KAS, SC, 10 * KAS, (0, 0));
    assert!(option_merge(&mi(&h.s, false), &mi(&o.s, true), LANDED as i64, By::Nobody).is_err(), "other keys");
    let (z, _) = futures(&w, &w.other, &w.p, 10 * KAS, &w.q, 10 * KAS, SC, 10 * KAS, (0, 0));
    assert!(option_merge(&mi(&z.s, false), &mi(&o.s, true), LANDED as i64, By::Nobody).is_err(), "another market, no mark");
    let three = option_merge(&mi(&f.s, false), &mi(&o.s, true), LANDED as i64, By::Nobody).expect("two legs");
    let four = option_merge(&mi(&three, true), &mi(&three, true), LANDED as i64 + 1_000, By::Both).expect("four legs");
    let five = option_merge(&mi(&four, true), &mi(&o.s, true), LANDED as i64 + 2_000, By::Both).expect("five legs");
    assert!(option_merge(&mi(&five, true), &mi(&o.s, true), LANDED as i64 + 3_000, By::Both).is_err(), "six legs: beyond the cap");
    let mut flagged = fx.clone();
    flagged.count += 2_000;
    assert!(OptionBilateral::of_futures(&flagged).is_err(), "a position of a holding fee");
}

/// 3.4: a merge never puts a side below its line where it stood in both positions. 4,000 random pairs of a futures
/// position and a position of options (or two of options) of one market: each side standing in both at a random price
/// stands in the one.
#[test]
fn merge_never_below_line() {
    let w = world();
    let mut seed = 11u64;
    let mut next = |m: i64| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((seed >> 33) as i64) % m
    };
    let base = optioned(&w, CALL, 10 * KAS, KAS / 2, 10 * SC, &w.q, 520_000_000, &w.p, 10 * KAS, 0).s;
    let (fut, _) = futures(&w, &w.market, &w.p, 10 * KAS, &w.q, 10 * KAS, 10 * SC, 10 * KAS, (0, 0));
    let (mut pairs, mut stood) = (0, 0);
    while pairs < 4_000 {
        let mut a = if next(3) == 0 { base.clone() } else { fut.s.clone() };
        let mut b = base.clone();
        let a_opt = a.legs[0].is_option();
        for (x, opt) in [(&mut a, a_opt), (&mut b, true)] {
            let l = &mut x.legs[0];
            l.size = SC * (1 + next(20));
            if opt {
                let k = KAS * (5 + next(10));
                l.dir = [3, 4, 5, 6][next(4) as usize] + 8 * k;
                l.entry = k;
                l.line = next(2);
            } else {
                l.dir = 1 + next(2);
                l.entry = KAS * (5 + next(10));
            }
            x.x.a_margin = next(30) * KAS + next(KAS);
            x.x.b_margin = next(30) * KAS + next(KAS);
        }
        let p = KAS * (4 + next(14)) + next(KAS);
        let t0 = T0 + 100 * next(10);
        let (ma, mb) = (a.position(), b.position());
        let prices = |n: usize| vec![p; n];
        let stands = |m: &kpf_protocol::options::Position, side: i64| !m.liquidated(side, &prices(m.legs.len()), t0).unwrap();
        pairs += 1;
        let one = option_merge(&MergeIn { pos: &a, marked: a_opt, held: a.pot(), landed: LANDED as i64 }, &MergeIn { pos: &b, marked: true, held: b.pot(), landed: LANDED as i64 }, LANDED as i64, By::Both).expect("the merge");
        let mo = one.position();
        let turned = a.x.a_key != b.x.a_key;
        for side in [1, 2] {
            let in_b = if turned { 3 - side } else { side };
            if stands(&ma, side) && stands(&mb, in_b) {
                stood += 1;
                assert!(stands(&mo, side), "side {side} stood in both and not in the one: {a:?} {b:?} at {p}");
            }
        }
    }
    println!("{pairs} pairs, {stood} sides standing in both, all standing in the one");
    assert!(stood > 2_000);
}

/// The companion of several legs is the model: on random positions of two to four legs (futures and options of either
/// side, two markets, legs of one market apart), R of both sides at both rates, W and the lines are `options::Position`'s;
/// where the model finds a cut that restores a side below its line, the companion finds one.
/// A sample is answered at the engine, the companion run on the model's head.
#[test]
fn merge_companion_is_the_model() {
    let w = world();
    let mut seed = 23u64;
    let mut next = |m: i64| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((seed >> 33) as i64) % m
    };
    let base = optioned(&w, CALL, 10 * KAS, KAS / 2, 10 * SC, &w.q, 520_000_000, &w.p, 10 * KAS, 0).s;
    let ta = w.terms();
    let tb2 = w.terms_of(&w.other);
    let (mut checked, mut below, mut found, mut run) = (0, 0, 0, 0);
    for round in 0..1_200 {
        let n = 2 + next(4) as usize;
        let mut legs = vec![];
        let (pa, pb) = (KAS * (5 + next(10)) + next(KAS), KAS * (5 + next(10)) + next(KAS));
        for _ in 0..n {
            let other = next(3) == 0;
            let t = if other { tb2 } else { ta };
            let size = SC * (1 + next(12)) + next(SC);
            let l = if next(2) == 0 {
                Leg::futures(t.market, t.committee, SC, size, next(2) == 0, KAS * (5 + next(10)))
            } else {
                let k = KAS * (5 + next(10));
                let day = if next(4) == 0 { T0 - 100 } else { T0 + 20_000 };
                let mut l = Leg::option(t.market, t.committee, SC, size, next(2) == 0, next(2) == 0, k, day, next(KAS));
                l.line = next(2);
                l
            };
            legs.push(l.with_limit(t.price_max));
        }
        let mut x = base.clone();
        x.legs = legs;
        x.x.count = n as i64;
        x.x.a_margin = next(40) * KAS + next(KAS);
        x.x.b_margin = next(40) * KAS + next(KAS);
        let prices: Vec<i64> = x.legs.iter().map(|l| if l.market == ta.market { pa } else { pb }).collect();
        let prices: Vec<i64> = x.legs.iter().zip(&prices).map(|(l, p)| if l.ended(T0) { *p + 7 * KAS / 10 } else { *p }).collect();
        // (Ended options of one market and day at one price: their own, each the market's price moved alike.)
        let m = x.position();
        for side in [1, 2] {
            let rows = x.trace(&prices, T0, 0, (0, 0), None);
            let tk = PosWithdraw { side, amount: 0, rows, skip: 0, leave: None };
            let hd = risk_head_legs(&x, KIND_LIQUIDATE, T0, &tk.said()).expect("a head");
            assert_eq!(hd.fine, 1, "one price a market and a day");
            assert_eq!(hd.lsq, m.line(side, &prices, T0, m.t.liq_rate()).unwrap(), "round {round}: {side}'s line at the liquidation's rate");
            assert_eq!(hd.lsn, m.line(side, &prices, T0, m.t.line_rate()).unwrap(), "round {round}: {side}'s line at the line's rate");
            assert_eq!(hd.loq, m.line(3 - side, &prices, T0, m.t.liq_rate()).unwrap());
            assert_eq!(hd.lon, m.line(3 - side, &prices, T0, m.t.line_rate()).unwrap());
            assert_eq!(hd.ws, m.written(side, T0));
            checked += 1;
            if m.liquidated(side, &prices, T0).unwrap() {
                below += 1;
                let cuts = m.restoring_cuts(side, &prices, T0).unwrap();
                if !cuts.is_empty() {
                    found += 1;
                    assert_eq!(hd.found, 1, "round {round}: the model finds {cuts:?} and the companion none");
                }
            }
            // A cut of each leg: the head's numbers are the model's line of the position cut.
            let k = next(n as i64) as usize;
            if x.legs[k].size >= 2 && !x.legs[k].ended(T0) {
                let u = 1 + next(x.legs[k].size - 1);
                let rows = x.trace(&prices, T0, 0, (k as i64 + 1, u), None);
                let tk = PosWithdraw::of_cut(side, 0, rows, k as i64 + 1, SC, u);
                let hc = risk_head_legs(&x, KIND_LIQUIDATE, T0, &tk.said()).expect("a head");
                let unpaid = m.unpaid(side, &prices);
                assert_eq!(hc.csu, m.cut(k, u).line_with(side, &prices, T0, m.t.line_rate(), unpaid).unwrap(), "round {round}: the line after the cut");
                assert_eq!(hc.csv, m.cut(k, u - 1).line_with(side, &prices, T0, m.t.line_rate(), unpaid).unwrap(), "round {round}: the line after the cut less a unit");
                assert_eq!(hc.cou, m.cut(k, u).line_with(3 - side, &prices, T0, m.t.line_rate(), m.unpaid(3 - side, &prices)).unwrap(), "round {round}: the other's line after the cut");
            }
            // A sample at the engine: a withdrawal of nothing, forged where the tool would refuse it, its end answered
            // beside the companion, which runs on the model's head.
            if round % 60 == 0 && x.legs.iter().all(|l| !l.ended(T0)) {
                let live = OLive { s: x.clone(), value: x.pot() as u64, id: Some(Hash::from_bytes(OID)), op: op(w.k()), daa: LANDED };
                let key = if side == 1 { xk(&w.q) } else { xk(&w.p) };
                let rows = x.trace(&prices, T0, 0, (0, 0), None);
                let tk = PosWithdraw { side, amount: 0, rows, skip: 0, leave: None };
                let bound = x.bound_by(KIND_WITHDRAW, side, T0, &key);
                let lax = RiskHead { lsq: 0, lsn: 0, loq: 0, lon: 0, ws: 0, csu: 0, csv: 0, cou: 0, found: 0, fine: 1 };
                if withdraw_end(&bound, KIND_WITHDRAW, T0, &tk, &key, live.value as i64, &lax, None).is_none() {
                    continue;
                }
                let st = forged(&x, KIND_WITHDRAW, &tk, T0, live.value as i64, key, None);
                let right = os::end_right(&bound, KIND_WITHDRAW, T0, &tk, &key, &st.outs, live.value as i64, None);
                let who = if side == 1 { &w.p } else { &w.q };
                let q = stated_and_disputed(&w, &live, &st, &tk.said(), who, 0, &format!("round {round}, side {side}"));
                end_answered(&w, &q, &bound, &tk, right, &format!("round {round}, side {side}: a withdrawal of nothing"));
                run += 1;
            }
        }
    }
    println!("{checked} sides checked, {below} below their line, {found} of them with a cut the model finds; {run} answered at the engine");
    assert!(checked == 2_400 && run >= 5 && found > 50);
}

/// The companion `name` run on `args` beside an input of the library that names it, as its end does (its copy spent and
/// written again under the library's id; the other input's script is not run): whether it takes them.
fn companion_takes(name: &str, args: &[kpf_protocol::tx::Arg]) -> bool {
    use kaspa_consensus_core::tx::{CovenantBinding, Transaction, TransactionInput, TransactionOutput, UtxoEntry};
    let code = tb::code_of(name).expect("a script of the library").to_vec();
    let spk = kaspa_txscript::pay_to_script_hash_script(&code);
    let lib = Hash::from_bytes([0x6c; 32]);
    let abi = kpf_protocol::thin_artifacts::base(name).expect("its artifact");
    let vals: Vec<silverscript_abi::ArtifactValue> = args.iter().map(|a| if let kpf_protocol::tx::Arg::V(v) = a { v.clone() } else { panic!("a companion takes no signature") }).collect();
    let mut sig = silverscript_abi::encode_contract_entry_sig_script(abi, abi.contracts.keys().next().expect("one contract"), "risk", &vals).expect("encoded");
    sig.extend(kpf_protocol::tx::push_data(&code));
    let out = |i: u16| TransactionOutput { value: 9 * KAS as u64 + 200_000, script_public_key: spk.clone(), covenant: Some(CovenantBinding { authorizing_input: i, covenant_id: lib }) };
    let tx = Transaction::new(
        1,
        vec![TransactionInput::new_with_compute_budget(op(7), sig, 0, 0), TransactionInput::new_with_compute_budget(op(8), kpf_protocol::tx::push_data(&[0; 24]), 0, 0)],
        vec![out(0), out(1)],
        0,
        kaspa_consensus_core::subnets::SUBNETWORK_ID_NATIVE,
        0,
        vec![],
    );
    let entry = UtxoEntry::new(9 * KAS as u64, spk.clone(), LANDED, false, Some(lib));
    kpf_protocol::verify::run_inputs(&tx, &[entry.clone(), entry], kpf_protocol::verify::Meter::Unlimited)[0].is_ok()
}

/// The search shown (docs/DESIGN-SPLIT.md, 5) is the search tried: on random whole liquidations of positions of one to
/// five legs, near the line and far from it, where a proof is made the companion that checks it takes the model's
/// `found` and refuses the other, as the companion that tries every cut does on the same numbers; a proof that names any
/// cut at all where none restores is refused, and so are weights where one does. Where none is made, the companion that
/// tries every cut takes the model's.
#[test]
fn the_search_shown_is_the_search_tried() {
    use kpf_protocol::tx::Arg;
    let w = world();
    let mut seed = 91u64;
    let mut next = |m: i64| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((seed >> 33) as i64) % m
    };
    let base = optioned(&w, CALL, 10 * KAS, KAS / 2, 10 * SC, &w.q, 520_000_000, &w.p, 10 * KAS, 0).s;
    let (ta, tb2) = (w.terms(), w.terms_of(&w.other));
    let sm = |v: &[i64]| Arg::V(silverscript_abi::ArtifactValue::Bytes(v.iter().flat_map(|x| kpf_protocol::state::sm8(*x)).collect()));
    let (mut some, mut none, mut unshown, mut forged_cuts, mut forged_weights) = ([0; 5], [0; 5], 0, 0, 0);
    for round in 0..700i64 {
        let n = 1 + (round % 5) as usize;
        let (pa, pb) = (KAS * (5 + next(10)) + next(KAS), KAS * (5 + next(10)) + next(KAS));
        let mut legs = vec![];
        for k in 0..n {
            let t = if k > 0 && next(3) == 0 { tb2 } else { ta };
            let size = if next(9) == 0 { 1 + next(3) } else { SC * (1 + next(12)) + next(SC) };
            let l = if n > 1 && next(2) == 0 {
                Leg::futures(t.market, t.committee, SC, size, next(2) == 0, KAS * (5 + next(10)))
            } else {
                let day = if next(6) == 0 { T0 - 100 } else { T0 + 20_000 };
                let mut l = Leg::option(t.market, t.committee, SC, size, next(2) == 0, next(2) == 0, KAS * (5 + next(10)), day, next(KAS));
                l.line = next(2);
                l
            };
            legs.push(l.with_limit(t.price_max));
        }
        let mut x = base.clone();
        x.legs = legs;
        x.x.count = n as i64;
        let prices: Vec<i64> = x.legs.iter().map(|l| if l.market == ta.market { pa } else { pb }).collect();
        let prices: Vec<i64> = x.legs.iter().zip(&prices).map(|(l, p)| if l.ended(T0) { *p + 7 * KAS / 10 } else { *p }).collect();
        for side in [1i64, 2] {
            // (The side's margin moved to where its line is near, so that searches of both answers and of the edge come.)
            x.x.a_margin = 5 * KAS;
            x.x.b_margin = 5 * KAS;
            let head = |x: &OptionBilateral| {
                let tk = PosWithdraw { side, amount: 0, rows: x.trace(&prices, T0, 0, (0, 0), None), skip: 0, leave: None };
                (risk_head(x, KIND_LIQUIDATE, T0, &tk.said()), tk)
            };
            let Some(h0) = head(&x).0 else { continue };
            let near = (h0.lsn + [0, -1, 1, 40, -40, next(KAS), -next(KAS), next(9 * KAS), -next(9 * KAS)][next(9) as usize]).clamp(0, 400 * KAS);
            if side == 1 { x.x.a_margin = near } else { x.x.b_margin = near }
            let (Some(hd), tk) = head(&x) else { continue };
            let said = tk.said();
            let what = format!("round {round}, {n} leg(s), side {side}");
            let args = |hd: &RiskHead, proof: Option<Arg>| {
                let mut v = ob::risk_args(&x, KIND_LIQUIDATE, T0, &said, hd);
                if let Some(p) = proof {
                    *v.last_mut().expect("the proof is the last") = p;
                }
                v
            };
            let source = if n == 1 { "KpfBiRiskOption" } else { "KpfBiRiskOptionLegs" };
            let (search, all) = (format!("{source}Search"), format!("{source}All"));
            let other = RiskHead { found: 1 - hd.found, ..hd.clone() };
            assert!(companion_takes(&all, &args(&hd, Some(sm(&[])))), "{what}: the companion that tries every cut takes the model's {}", hd.found);
            assert!(!companion_takes(&all, &args(&other, Some(sm(&[])))), "{what}: and not the other");
            if os::search_proof(&x, KIND_LIQUIDATE, T0, &said).is_none() {
                assert_eq!(ob::risk_script(&x, KIND_LIQUIDATE, T0, &said), all, "{what}");
                unshown += 1;
                continue;
            }
            assert_eq!(ob::risk_script(&x, KIND_LIQUIDATE, T0, &said), search, "{what}");
            assert!(companion_takes(&search, &args(&hd, None)), "{what}: the proof made is taken, found {}", hd.found);
            assert!(!companion_takes(&search, &args(&other, None)), "{what}: the same proof shows nothing of the other");
            assert!(!companion_takes(&all, &args(&hd, None)) && !companion_takes(&search, &args(&hd, Some(sm(&[])))), "{what}: a proof where none is read, and none where one is");
            if hd.found == 1 {
                some[n - 1] += 1;
                for _ in 0..3 {
                    let ws: Vec<i64> = (0..n).flat_map(|_| { let a = next((1 << 30) + 1); [a, next((1 << 30) + 1 - a), next((1 << 30) + 1), next((1 << 30) + 1)] }).collect();
                    assert!(!companion_takes(&search, &args(&other, Some(sm(&ws)))), "{what}: weights {ws:?} show that no cut restores where one does");
                    forged_weights += 1;
                }
            } else {
                none[n - 1] += 1;
                let k = next(n as i64);
                for q in 0..=7i64 {
                    let d = next(4) - 1;
                    let p = if n == 1 { sm(&[q, d, 0, 0]) } else { sm(&[k, q, d, 0]) };
                    assert!(!companion_takes(&search, &args(&other, Some(p))), "{what}: a cut of leg {k} at corner {q} and {d} said to restore where none does");
                    forged_cuts += 1;
                }
            }
        }
    }
    println!("by legs: a cut shown {some:?}, none shown {none:?}; {unshown} left to the companion that tries every cut; {forged_cuts} forged cuts and {forged_weights} forged weights refused");
    assert!(some.iter().all(|n| *n >= 5) && none.iter().all(|n| *n >= 20), "both answers of every number of legs");
}

/// The scripts' bytes; the deepest stack each asked; an end of five legs (the most a position of options holds,
/// decision 58) answered beside the companion within a standard transaction's mass.
#[test]
fn merge_sizes_and_masses() {
    let names = tb::bilateral_lib_names();
    assert_eq!(names.len(), 132);
    assert!(kpf_protocol::option_artifacts::OPTION_LEGS.iter().all(|n| names.contains(n)), "a library of the live forms holds them");
    for n in kpf_protocol::option_artifacts::OPTION_LEGS {
        println!("{n}: {} bytes", kpf_protocol::option_artifacts::script(n).map(|c| c.len()).unwrap_or(0));
    }
    println!("a copy of the library holds {} KAS a script", tb::bilateral_lib_copy_least(1) as f64 / 1e8);
    let w = world();
    // A collar of four legs: the covered call merged with a protective put of the same two.
    let cc = covered_call(&w, 10 * KAS);
    let (f, _) = futures(&w, &w.market, &w.p, 10 * KAS, &w.q, 10 * KAS, 10 * SC, 10 * KAS, (0, 0));
    let o = optioned(&w, PUT, 950_000_000, 30_000_000, 10 * SC, &w.p, 320_000_000, &w.q, 10 * KAS, 0);
    let pp = merged(&w, &f, false, &o, true, By::Nobody, "the protective put merged");
    let four = merged(&w, &cc, true, &pp, true, By::Both, "the collar of four legs merged");
    assert_eq!(four.s.legs.len(), 4);
    // And a call P holds: five legs.
    let c = optioned(&w, CALL, 12 * KAS, 10_000_000, 5 * SC, &w.p, 120_000_000, &w.q, 10 * KAS, 0);
    let five = merged(&w, &four, true, &c, true, By::Both, "five legs merged");
    assert_eq!(five.s.legs.len(), 5);
    let p = 10 * KAS;
    let a = [p; 5];
    let s = five.s.take(1, KAS, &a, T0, five.value as i64, (0, 0), None).expect("P's 1 KAS of five legs");
    let bound = five.s.bound_by(KIND_WITHDRAW, 1, T0, &xk(&w.p));
    let q = stated_and_disputed(&w, &five, &s.st, &s.tk.said(), &w.q, 0, "five legs");
    end_answered(&w, &q, &bound, &s.tk, true, "five legs");
    // A whole liquidation of five legs, the search at its widest: forged at a price where P is not below its line, WRONG.
    let mut tk = PosWithdraw { side: 1, amount: 0, rows: five.s.trace(&a, T0, 0, (0, 0), None), skip: 0, leave: None };
    tk.amount = tk.rows[4].wa.max(tk.rows[4].wb) * 50 / 10_000;
    let st = forged(&five.s, KIND_LIQUIDATE, &tk, T0, five.value as i64, xk(&w.q), None);
    let bound = five.s.bound_by(KIND_LIQUIDATE, 1, T0, &xk(&w.q));
    let q = stated_and_disputed(&w, &five, &st, &tk.said(), &w.p, 0, "the whole of five legs");
    end_answered(&w, &q, &bound, &tk, false, "the whole of five legs");
    for (what, (size, compute, storage)) in w.sizes.borrow().iter().filter(|(k, _)| k.contains("point 0")) {
        println!("{what}: {size} bytes, compute mass {compute}, storage mass {storage}");
        assert!(*compute <= STANDARD_MASS && *storage <= STANDARD_MASS, "{what}: beyond a standard transaction's mass");
    }
}
