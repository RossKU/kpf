//! Review A24E, the fixes of the statement path (docs/audit/REVIEW-A24E-statement-fixes.md): a point nobody can answer
//! looked for in the statements on option positions, as `auditA24E_fixes.rs` does on the other forms: a call of both
//! margins, a covered call (a futures leg and a written one), and a call whose holder is behind its reserve. The harness
//! is `auditO2_merge.rs`'s, copied.

//!   transaction's mass.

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
use kpf_protocol::option_legs::MergeIn;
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


const MAX: i64 = i64::MAX;

fn put(said: &mut [u8], at: usize, v: i64) {
    said[at..at + 8].copy_from_slice(&kpf_protocol::state::sm8(v));
}
fn takes(w: &W, b: &OBuilt) -> bool {
    b.sign(&w.keys).is_ok_and(|sg| kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok())
}

/// `auditA24E_fixes.rs`'s sweep: every number of `said0` at its edges, beside each cut and two at a time. Dead: no point
/// is WRONG and one is answered neither way.
fn sweep(w: &W, what: &str, pos: &OLive<OptionBilateral>, on: &OptionBilateral, st0: Statement, said0: &[u8]) {
    // (Whether the state script takes it: asked of one no point of which is WRONG.)
    let stated = |st: &Statement, said: &[u8]| {
        let f = w.coin(st.t0 as u64);
        ob::option_state(&w.lib, pos, &w.script(if on.behind() { "KpfBiStateOptionBehind" } else { "KpfBiStateOption" }), st, said, w.payer(&f)).is_ok_and(|b| takes(w, &b))
    };
    assert!(stated(&st0, said0), "{what}: the true one is stated");
    if st0.kind != KIND_CLOSE {
        let tk = PosWithdraw::read(said0).expect("read");
        assert_eq!(forged(&pos.s, st0.kind, &tk, st0.t0, st0.held, st0.stater_key, None).outs, st0.outs, "{what}: the model's outputs are the state script's");
    }
    let rows = (said0.len() - 116) / 112;
    let edges = [0, 1, -1, SC, -SC, 10 * SC, 1 << 31, 1 << 62, -(1 << 62), MAX - 1, MAX, -MAX, -(MAX / 7)];
    let far = [1 << 62, MAX, -MAX];
    let mut fields = vec![0usize, 8, 16, 91, 100, 108];
    fields.extend((0..rows).flat_map(|r| [0, 8, 16, 24, 32, 40].map(|f| 116 + 112 * r + f)));
    let mut all: Vec<Vec<(usize, i64)>> = vec![vec![]];
    all.extend(fields.iter().flat_map(|a| edges.map(|v| vec![(*a, v)])));
    for (i, a) in fields.iter().enumerate() {
        for b in &fields[i + 1..] {
            all.extend(far.iter().flat_map(|v| far.map(|u| vec![(*a, *v), (*b, u)])));
        }
    }
    for cut in edges {
        for k in 1..=rows as i64 {
            all.push(vec![(16, 0), (100, k), (108, cut)]);
            all.extend(fields.iter().flat_map(|a| [MAX, -MAX].map(|v| vec![(16, 0), (100, k), (108, cut), (*a, v)])));
        }
    }
    let raid = kpf_protocol::thin::Outs::of(&[kpf_protocol::thin::Out { key: true, to: st0.stater_key, value: st0.held - 20_000_000 }]).expect("one payment");
    let (mut n, mut unstated, mut dead) = (0usize, 0, vec![]);
    for (x, set) in all.iter().enumerate() {
        for ch in 0..if set.len() <= 1 { rows + 1 } else { 1 } {
            let mut said = said0.to_vec();
            for (at, v) in set {
                put(&mut said, *at, *v);
            }
            if ch > 0 {
                let at = 116 + 112 * (ch - 1) + 48;
                said[at..at + 32].copy_from_slice(&[7; 32]);
            }
            let Some(tk) = PosWithdraw::read(&said) else { continue };
            n += 1;
            let st = Statement { arg: tk.arg(), outs: if x % 2 == 0 { raid } else { st0.outs }, ..st0 };
            let one = |pt: i64, right: bool| {
                let q = OLive { s: Pointed { st, disputer: xk(&w.c), point: if right { pt } else { 0 } }, value: (st.held + 2 * st.bond) as u64, id: Some(Hash::from_bytes(OID)), op: op(w.k()), daa: st.t0 as u64 + 20 };
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let f = w.coin(st.t0 as u64);
                    let b = if pt == 0 {
                        let (end, risk) = ob::end_names(st.kind, &tk, on);
                        ob::option_answer_end(&w.lib, &q, on, &tk, &w.script(end), &w.script(risk), xk(&w.f), w.payer(&f), Some(right), None)
                    } else {
                        let l = &on.legs[((pt - 1) / 2) as usize];
                        ob::option_answer_row_at(&w.lib, &q, on, &tk, pt, &w.script(if l.is_option() { "KpfBiAnswerRowOption" } else { "KpfStmtAnswerRow" }), xk(&w.f), w.payer(&f), Some(right))
                    };
                    b.is_ok_and(|(b, _)| takes(w, &b))
                }))
                .unwrap_or(false)
            };
            let points: Vec<i64> = (0..=rows as i64).map(|i| if i == 0 { 0 } else { 2 * i - 1 }).collect();
            if points.iter().any(|p| one(*p, false)) {
                continue;
            }
            let right: Vec<bool> = points.iter().map(|p| one(*p, true)).collect();
            if right.iter().all(|r| *r) {
                continue;
            }
            // (A withdrawal's outputs are what its state script computes; the model's are those: `forged`. It writes the
            // statement on the position as it stands, `on` being that with the stater's time.)
            let taken = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let st = if st.kind == KIND_CLOSE { st } else { Statement { outs: forged(&pos.s, st.kind, &tk, st.t0, st.held, st.stater_key, None).outs, ..st } };
                stated(&st, &said)
            }))
            .unwrap_or(false);
            if !taken {
                unstated += 1;
            } else {
                dead.push((set.clone(), ch, x % 2 == 0, right));
            }
        }
    }
    println!("{what}: {n} statements, {unstated} answered neither way and refused where stated, {} with no answer: {:?}", dead.len(), &dead[..dead.len().min(10)]);
    assert!(n > 1_000);
    assert!(dead.is_empty(), "{what}: a statement nobody can answer");
}

#[test]
fn a24e_sweep_options() {
    // (The model's panics on a number it does not count are caught; the test's own are said.)
    std::panic::set_hook(Box::new(|p| {
        if p.location().is_some_and(|l| l.file().contains("auditA24E") && !p.to_string().contains("forged")) {
            eprintln!("panicked: {p}");
        }
    }));
    let w = world();
    let p10 = 10 * KAS;
    let alone = optioned(&w, CALL, 11 * KAS, KAS / 2, 10 * SC, &w.p, 6 * KAS, &w.q, 10 * KAS, 0);
    let covered = covered_call(&w, 10 * KAS);
    let s = Series { terms: w.terms(), code: CALL, strike: 11 * KAS, day: w.day() };
    let l = kpf_protocol::either::EitherOrder { tpl: s.hash(), owner: xk(&w.p), sid: [0x33; 32], direction: 1, left: 10 * SC, price: KAS / 2, margin: 6 * KAS, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [1; 8] };
    let r = order(s.hash(), &w.q, 2, 10 * SC, KAS / 2, 10 * KAS, 1_500, 0, 2);
    let live = |v: i64| OLive { s: (), value: v as u64, id: Some(Hash::from_bytes(OID)), op: op(w.k()), daa: LANDED };
    let (a, b) = (live(6 * KAS), live(10 * KAS));
    let (lv, rv) = (OLive { s: l, value: a.value, id: a.id, op: a.op, daa: a.daa }, OLive { s: r, value: b.value, id: b.id, op: b.op, daa: b.daa });
    let f = w.coin(LANDED);
    let (_, m) = ob::option_match_behind_tx(&w.lib, &s, &lv, &rv, &w.script("KpfOrderMatchBehindOption"), 10 * SC, KAS / 2, w.payer(&f)).expect("the match");
    let behind = OLive { s: m.position.clone(), value: m.position.holds() as u64, id: a.id, op: op(w.k()), daa: LANDED };
    for (what, pos, side, t0) in [("a call of both margins", &alone, 1, w.day()), ("a covered call", &covered, 1, w.day()), ("a call, its holder behind", &behind, 1, w.day())] {
        let prices = vec![p10 + 2 * KAS; pos.s.legs.len()];
        let c = pos.s.close(side, &prices, t0, pos.value as i64).expect("a close");
        let key = c.st.stater_key;
        let on = pos.s.bound_by(KIND_CLOSE, side, t0, &key);
        assert_eq!(on.hash(), c.st.position);
        sweep(&w, &format!("{what}, a close"), pos, &on, c.st, &c.tk.said());
        if !on.behind() {
            let prices = vec![p10; pos.s.legs.len()];
            let (side, take) = [1, 2].map(|s| (s, pos.s.take_max(s, &prices, T0).min(KAS))).into_iter().find(|x| x.1 >= KAS / 5).expect("a side with something to take");
            let c = pos.s.take(side, take, &prices, T0, pos.value as i64, (0, 0), None).expect("a withdrawal");
            let on = pos.s.bound_by(KIND_WITHDRAW, side, T0, &c.st.stater_key);
            sweep(&w, &format!("{what}, a withdrawal"), pos, &on, c.st, &c.tk.said());
        }
    }
}
