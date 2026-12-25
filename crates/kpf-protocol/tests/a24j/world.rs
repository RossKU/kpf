// The world of `auditO2_merge.rs` and its helpers, and the two forgers of `auditO3_options_249.rs` (review A24J).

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

/// `b`'s input `i` with its argument `k` replaced.
fn set_arg(b: &OBuilt, i: usize, k: usize, v: Vec<u8>) -> OBuilt {
    let mut c = b.clone();
    match &mut c.plans[i] {
        kpf_protocol::oracle_build::OPlan::Contract { args, .. } => args[k] = kpf_protocol::tx::Arg::V(silverscript_abi::ArtifactValue::Bytes(v)),
        _ => panic!("input {i} is no script's"),
    }
    c
}
