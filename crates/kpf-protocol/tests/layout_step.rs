//! Build STEP of docs/DESIGN-LAYOUT-W3.md (item 1, a default in steps; section 2): a liquidation (kind 3) that names no leg
//! and cuts one, stated by the other side's key, by the least units that bring the side to its floor on what stays after
//! the fee. Its tests at the engine (`kpf_protocol::verify`), section 9.2's list, each transaction from the tool's builders,
//! or from the model's arithmetic where a test forges what no builder writes.
//!
//! - `the_table_of_section_2_1`: P183 stepped at 9.42 to 9.05, each step stated and applied at the engine, its cut, fee,
//!   what A keeps, what B is paid and keeps those of section 2.1's table; at 9.045 no step restores and the whole is
//!   liquidated.
//! - `the_least_cut_and_its_neighbours`: at 9.40 the least u answered RIGHT and applied; u + 1 (not the least), u - 1 (not
//!   restoring) and the fee a sompi off answered WRONG; each other verdict refused.
//! - `a_whole_liquidation_where_a_step_restores_is_wrong`: at 9.40 the whole answered WRONG, at 9.045 RIGHT; of several
//!   legs a whole naming a leg that is not the largest answered WRONG, and one naming no leg refused by `KpfBiState`.
//! - `the_close_answers_refuse_to_answer_a_step`: `KpfBiAnswerClose` and `KpfBiAnswerCloseBehind` take no step, either
//!   verdict; `KpfBiAnswerWithdraw` and `KpfBiAnswerWithdrawBehind` take no whole liquidation; on the 249 form the whole at
//!   9.40 answered WRONG by `KpfBiAnswerCloseBehind`, at 9.045 RIGHT.
//! - `steps_on_249_either_way_round`: cells b (B behind) and a (A behind): the step applied with the reserve behind (the
//!   piece out of its row, its floors down, the side's loss in, the fee and the bond to its key); given back where the
//!   reserve is called.
//! - `lied_steps_are_wrong_and_net_toward_a_lied_whole`: section 2.5's lied steps, one answered WRONG with the
//!   committee's citation, each one's net at the engine.
//! - `the_staters_time_after_a_step`: `t0 + 701`; a second step at `t0 + 800` taken, at `t0 + 700` refused.
//! - `a_step_then_a_close_telescopes`: against a close alone, to the sompi.
//! - `a_step_of_leg_k_of_several_legs`: a step of leg 2 of 3 on the 183 form, its row and end RIGHT, applied.
//! - `random_books`: 4,000 books of each form at the model: every step is the least, the whole is refused exactly where
//!   a step of the largest leg restores, and every reserve holds `F` after a step; six of the 183 form at the engine.
//! - `sizes_and_stacks_step`: the bytes and the deepest stacks at the engine of the six scripts of build STEP and the
//!   apply, pinned.

#![allow(dead_code)]

use std::cell::RefCell;
use std::collections::BTreeMap;

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_build as tb;
use kpf_protocol::cite;
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::{blake2b, sign_price, Attestation, CommitteeParams, EpochTable, Member, SignedPrice, EMPTY_TABLE};
use kpf_protocol::cross::{XLeg, XTerms, SIDE_A, SIDE_B};
use kpf_protocol::either::*;
use kpf_protocol::either_build::{self as eb, Behind};
use kpf_protocol::oracle_build::{OBuilt, OLive, OSigned};
use kpf_protocol::reserve::{Head, Reserve};
use kpf_protocol::state::{LONG, SHORT};
use kpf_protocol::thin_build::{self as thb, hash_spk, Anchor, Cited, LibScript, Payer};
use kpf_protocol::tx::{p2pk_spk, KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

mod stack;

const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
/// 10 KAS a unit: the entry of every position here.
const P10: i64 = 1_000_000_000;
const T0: i64 = 6_500;
const LANDED: u64 = 6_510;
const DISPUTED: u64 = 6_520;
/// The first time a mark that landed at `LANDED` could be applied: its landing and a dispute period.
const FIRST: i64 = 7_110;

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x5e;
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
/// A price of `thousandths` thousandths of a KAS a unit, in sompi.
fn px(thousandths: i64) -> i64 {
    thousandths * 100_000
}
/// Equal within half a unit of the fourth decimal (5,000 sompi, or base units of a scale of 10^8): a table's figure.
fn near(x: i64, table: f64) -> bool {
    (x as f64 - table * 1e8).abs() <= 5_000.0
}

struct W {
    a: Keypair,
    b: Keypair,
    c: Keypair,
    d: Keypair,
    f: Keypair,
    members: [Keypair; 3],
    keys: KeySet,
    lib: [u8; 32],
    scripts: Vec<LibScript>,
    oid: Hash,
    cid: Hash,
    market: CMarket,
    table: OLive<EpochTable>,
    chain: RefCell<Vec<(Hash, Hash)>>,
    /// The deepest stack each script input asked, over every transaction a test ran.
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
    fn tpl(&self) -> BilateralTerms {
        BilateralTerms { t: terms(), market: self.market.id(), committee: self.market.committee_id, scale: SC, price_max: self.market.p.price_max, dispute_period: 600, bond_bps: 1_000 }
    }
    fn who_of(&self, key: &[u8; 32]) -> &Keypair {
        [&self.a, &self.b, &self.c, &self.d, &self.f].into_iter().find(|k| xk(k) == *key).expect("a key of the world")
    }
    /// A fresh number for outpoints and coins.
    fn k(&self) -> u32 {
        let mut n = self.n.borrow_mut();
        *n += 7;
        *n
    }
    /// The committee's price of the market for `T0`, written as a note and accepted by a chain block: its citation.
    fn cited(&self, price: i64) -> Cited {
        let market = self.market.id();
        let signed: Vec<SignedPrice> = self.members.iter().map(|k| sign_price(k, &self.cid.as_bytes(), &market, T0, price)).collect();
        let att = Attestation::collect(&self.table.s, &self.cid.as_bytes(), &market, T0, &signed).expect("a quorum");
        let funds = vec![fund_at(xk(&self.f), 90 + self.chain.borrow().len() as u32, 6_000)];
        let (b, note) = thb::price_write(&self.lib, &self.script("KpfPriceWrite"), (&self.table, &att), xk(&self.f), self.payer(&self.f, &funds)).expect("a note");
        let s = b.sign(&self.keys).expect("the note's transaction");
        let h = |k: u64| Hash::from_bytes(blake2b(&[&s.tx.id().as_bytes()[..], &k.to_le_bytes()].concat()));
        let lane: Vec<(Hash, u16, u32)> = (0..5).map(|k| (if k == 3 { s.tx.id() } else { h(k) }, 1u16, k as u32 + 1)).collect();
        let (_, activity_path) = cite::merkle(&cite::activity_leaves(&lane), 3);
        let wit = cite::Witness { block: h(100), merge_idx: 4, activity_path, lane_key: cite::native_lane_key(), parent_ref: h(101), context: cite::context(1_700_000_000_000, 6_600, 6_500), blue_score: 6_500, lanes_path: vec![(h(102), false), (h(103), true)], inactivity_shortcut: h(104), payload_and_ctx: h(105), parent_commitment: h(106) };
        self.chain.borrow_mut().push((wit.block, wit.commitment(&s.tx.id(), 1)));
        kpf_protocol::verify::set_chain_view(self.chain.borrow().clone());
        Cited::of(&s.tx, &self.lib, note, wit).expect("a citation")
    }
}

fn world() -> W {
    let (a, b, c, d, f) = (kp(1), kp(2), kp(3), kp(4), kp(9));
    let members = [kp(101), kp(102), kp(103)];
    let mut keys = KeySet::new();
    for k in [&a, &b, &c, &d, &f] {
        keys.add_keypair(*k);
    }
    let cid = Hash::from_bytes([0x53; 32]);
    let market = CMarket::testnet(cid.as_bytes(), [0xc0; 32]);
    let rp = CommitteeParams::testnet();
    let mut table = EMPTY_TABLE;
    for (i, wt) in [30i64, 22, 15].iter().enumerate() {
        table[i] = Member { key: xk(&members[i]), weight: wt * KAS };
    }
    let table = OLive { s: EpochTable { members: table, total: 67 * KAS, from: 6_000, until: 9_000, quorum_bps: rp.quorum_bps, spread_bps: rp.spread_bps, pay: [0; 32] }, value: KAS as u64, id: Some(cid), op: op(20), daa: 6_000 };
    let funds = vec![KeyUtxo { amount: 2_000 * KAS as u64, ..fund_at(xk(&f), 1, 6_000) }];
    let (g, lib) = eb::either_lib_genesis(1, 11 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = eb::either_lib_scripts(&gs.tx, 6_000);
    W { a, b, c, d, f, members, keys, lib, scripts, oid: Hash::from_bytes([0x5e; 32]), cid, market, table, chain: RefCell::new(vec![]), most: RefCell::new(BTreeMap::new()), n: RefCell::new(100) }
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

/// Built, signed and run: taken by every input, or the test fails. The deepest stack of each script input is kept.
fn ok(w: &W, what: &str, b: &OBuilt) -> OSigned {
    let sg = b.sign(&w.keys).unwrap_or_else(|e| panic!("{what}: the builder: {e}"));
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    assert!(v.is_ok(), "{what}: refused at {:?}: {:?}", (0..sg.tx.inputs.len()).filter(|i| !v.input_ok(*i)).collect::<Vec<_>>(), v.errors());
    for (i, l) in b.input_labels.iter().enumerate() {
        if l.starts_with("Kpf") && l != "KpfObject" {
            let (_, d) = stack::deepest_at(&sg, i);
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

/// What the outputs of `sg` pay to `key`.
fn paid_to(sg: &OSigned, key: &[u8; 32]) -> i64 {
    let spk = p2pk_spk(key);
    sg.tx.outputs.iter().filter(|o| o.script_public_key == spk).map(|o| o.value as i64).sum()
}

// ---------------------------------------------------------------- the 183 form

/// A position of 183 bytes from the model's match: A long `units` at 10 KAS against B, `margin` each, its orders landed
/// at 6,000.
fn pos_m(w: &W, units: i64, margin: i64) -> OLive<Bilateral> {
    let t = w.tpl();
    let lo = BilateralOrder { tpl: t.hash(), owner: xk(&w.a), direction: 1, left: units, price: P10, margin, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0 };
    let sh = BilateralOrder { owner: xk(&w.b), direction: 2, ..lo };
    let m = bilateral_match(&t, &lo, lo.value(), &sh, sh.value(), units, P10).expect("the model's match");
    let x = m.position.stamped(match_stamp(6_000, 6_000));
    OLive { s: x.clone(), value: x.pot() as u64, id: Some(w.oid), op: op(w.k()), daa: 6_000 }
}

/// A position of 183 bytes of the legs `legs` (units, direction, entry), one market, A's margin `am` and B's `bm`.
fn pos_legs(w: &W, legs: &[(i64, i64, i64)], am: i64, bm: i64) -> OLive<Bilateral> {
    let mut x = pos_m(w, legs[0].0, 10 * KAS).s;
    let first = x.legs[0];
    x.legs = legs.iter().map(|(u, d, e)| XLeg { size: *u, dir: *d, entry: *e, ..first }).collect();
    x.count = legs.len() as i64;
    x.a_margin = am;
    x.b_margin = bm;
    x.check().expect("a position of these legs");
    OLive { s: x.clone(), value: x.pot() as u64, id: Some(w.oid), op: op(w.k()), daa: 6_000 }
}

/// A statement on `pos` stated by its stater as `KpfBiState` takes it, landed at `LANDED`: the live statement and the
/// transaction.
fn state(w: &W, what: &str, pos: &OLive<Bilateral>, st: &Statement, said: &[u8]) -> (OLive<Statement>, OSigned) {
    let who = w.who_of(&st.stater_key);
    let f = coin(who, w.k());
    let sg = ok(w, what, &tb::bilateral_state(&w.lib, pos, &w.script("KpfBiState"), st, said, w.payer(who, &f)).expect("built"));
    (nth(&sg, 0, *st, LANDED), sg)
}

/// The step of `side` of `pos` at the prices `a` of `t0`, by the other side's key, cutting leg `k` (0: the largest): as
/// the tool builds it, stated.
fn step183(w: &W, pos: &OLive<Bilateral>, side: i64, k: i64, a: &[i64], t0: i64) -> (OLive<Statement>, Statement, PosWithdraw) {
    let who = w.who_of(&pos.s.key_of(3 - side).unwrap());
    let f = coin(who, w.k());
    let (b, st, tk) = tb::bilateral_step(&w.lib, pos, &w.script("KpfBiState"), side, k, a, t0, w.payer(who, &f)).unwrap_or_else(|e| panic!("a step at {a:?}: {e}"));
    let sg = ok(w, "a step stated", &b);
    (nth(&sg, 0, st, (t0 + 10) as u64), st, tk)
}

/// A step of `side` of `pos` by `u` units of leg `k` at the prices `a`, its amount `amount`, forged as `KpfBiState` takes
/// it (its outputs the script's, whatever its end says): the statement and what it says.
fn forged_step(pos: &OLive<Bilateral>, side: i64, k: i64, u: i64, amount: i64, a: &[i64]) -> (Statement, PosWithdraw) {
    let x = &pos.s;
    let held = pos.value as i64;
    let cut = x.cut_k(k, u);
    let tk = PosWithdraw::of_cut(side, amount, x.trace_cut_at(a, T0, Some(cut)), Some(cut));
    let stater_key = x.key_of(3 - side).unwrap();
    let outs = Outs::read(&step_outs_of(x, side, T0, &tk.said(), &stater_key, held).expect("KpfBiState's outputs")).expect("entries");
    let on = x.bound(KIND_POSITION_LIQUIDATE, side, T0);
    (Statement { position: on.hash(), dispute_period: x.dispute_period, max_delay: x.t.late_daa, kind: KIND_POSITION_LIQUIDATE, t0: T0, arg: tk.arg(), outs, bond: x.bond_of(3 - side), stater_key, held }, tk)
}

/// The whole liquidation of `side` of `pos` at the prices `a`, naming leg `named` (its head and units), its fee the
/// liquidation rate of the notional, forged whatever its end says: the statement and what it says.
fn forged_whole(pos: &OLive<Bilateral>, side: i64, named: i64, a: &[i64]) -> (Statement, PosWithdraw) {
    let x = &pos.s;
    let held = pos.value as i64;
    let rows = x.trace_without_at(a, named, T0);
    let last = *rows.last().unwrap();
    let wk = last.wa.max(last.wb);
    let raw = x.a_margin + last.gain;
    let (mut am, mut bm) = (raw.clamp(0, x.pot()), x.pot() - raw.clamp(0, x.pot()));
    let mine = if side == SIDE_A { am } else { bm };
    let fee = liq_of(wk, x.t.liq_fee_bps).min(mine);
    if side == SIDE_A {
        am -= fee;
    } else {
        bm -= fee;
    }
    let stater_key = x.key_of(3 - side).unwrap();
    let e = BilateralEnd { pay_a: am, pay_b: bm, fee, to_applier: 0 };
    let outs = x.end_outs(&e, &stater_key).expect("entries");
    let leave = usize::try_from(named - 1).ok().map(|i| (Head::of(&x.legs[i]), kpf_protocol::reserve::units_of(&x.legs[i])));
    let tk = PosWithdraw { side, amount: fee, rows, skip: named, leave };
    let on = x.bound(KIND_POSITION_LIQUIDATE, side, T0);
    (Statement { position: on.hash(), dispute_period: x.dispute_period, max_delay: x.t.late_daa, kind: KIND_POSITION_LIQUIDATE, t0: T0, arg: tk.arg(), outs, bond: x.bond_of(3 - side), stater_key, held }, tk)
}

/// Point 0 of `live` (on `on`, the position as bound) disputed by `by` and answered by C with the answer `name`: the
/// verdict found (the model's), taken; the other refused.
fn point_zero(w: &W, live: &OLive<Statement>, on: &Bilateral, tk: &PosWithdraw, by: &Keypair) -> bool {
    let q = disputed183(w, live, by, 0);
    let name = tb::end_answer_name(live.s.kind, tk);
    let fc = coin(&w.c, w.k());
    let (ba, right) = tb::bilateral_answer_withdraw(&w.lib, &q, on, tk, &w.script(name), xk(&w.c), w.payer(&w.c, &fc), None).expect("an answer");
    ok(w, "point 0 answered", &ba);
    let fc = coin(&w.c, w.k());
    let (forced, _) = tb::bilateral_answer_withdraw(&w.lib, &q, on, tk, &w.script(name), xk(&w.c), w.payer(&w.c, &fc), Some(!right)).expect("built");
    assert!(!refused(w, &forced).is_empty(), "point 0: the other verdict is refused");
    right
}

/// `point` of `live` disputed by `by`, landed at `DISPUTED`.
fn disputed183(w: &W, live: &OLive<Statement>, by: &Keypair, point: i64) -> OLive<Pointed> {
    let fd = coin(by, w.k());
    let (bp, q) = tb::bilateral_point(&w.lib, live, &w.script("KpfStmtDisputePoint"), xk(by), point, w.payer(by, &fd)).expect("a dispute");
    nth(&ok(w, "a point disputed", &bp), 0, q, DISPUTED)
}

/// A statement applied once it stood (`KpfStmtApply`).
fn apply183(w: &W, live: &OLive<Statement>) -> OSigned {
    let f = coin(&w.c, w.k());
    ok(w, "a statement applied", &tb::bilateral_apply(&w.lib, live, &w.script("KpfStmtApply"), w.payer(&w.c, &f)).expect("an apply"))
}

/// Section 2.1's table at the engine (P183: A long 10 at 10, 10 KAS each): at each price B's step of A, stated as the tool
/// builds it and applied, its cut, its fee, what A keeps (its margin, on its units), what B is paid (the fee and its margin
/// on the cut units, one entry) and what B keeps, each the table's to the fourth decimal; the units and the margins the
/// model's to the sompi. At 9.045 no step restores: the step refused, the whole stated and applied, A paid nothing, the
/// fee 0.45 KAS.
#[test]
fn the_table_of_section_2_1() {
    the_table_of_section_2_1_in(&world());
}

fn the_table_of_section_2_1_in(w: &W) {
    // (price; cut; fee; A keeps; A's units; B is paid; B keeps)
    let table: [(i64, f64, f64, f64, f64, f64, f64); 6] = [
        (px(9_420), 2.0828, 0.0981, 4.1019, 7.9172, 3.3889, 12.5092),
        (px(9_400), 2.4894, 0.1170, 3.8830, 7.5106, 4.1000, 12.0170),
        (px(9_300), 4.5484, 0.2115, 2.7885, 5.4516, 7.9438, 9.2677),
        (px(9_200), 6.6522, 0.3060, 1.6940, 3.3478, 12.2799, 6.0261),
        (px(9_100), 8.8022, 0.4005, 0.5995, 1.1978, 17.1247, 2.2758),
        (px(9_050), 9.8950, 0.4477, 0.0523, 0.1050, 19.7431, 0.2047),
    ];
    for (x, cut, fee, a_keeps, a_units, b_paid, b_keeps) in table {
        let pos = pos_m(w, 10 * SC, 10 * KAS);
        let (live, st, tk) = step183(w, &pos, SIDE_A, 0, &[x], T0);
        let u = tk.cut();
        let sa = apply183(w, &live);
        let on = pos.s.bound(KIND_POSITION_LIQUIDATE, SIDE_A, T0);
        let after = on.step_after(&tk, T0).expect("after the step");
        find(w, &sa, &after.hash(), after.clone(), 7_200);
        let b_got = paid_to(&sa, &xk(&w.b)) - st.bond;
        println!("step at {x}: cut {u}, fee {}, A keeps {} on {}, B is paid {}, B keeps {}", tk.amount, after.a_margin, after.legs[0].size, b_got, after.b_margin);
        assert!(near(u, cut) && near(tk.amount, fee) && near(after.a_margin, a_keeps) && near(after.legs[0].size, a_units) && near(b_got, b_paid) && near(after.b_margin, b_keeps), "the table at {x}");
        assert_eq!(after.a_margin, pos.s.a_margin + tk.rows[0].gain - tk.amount, "A keeps its whole margin less the fee");
        assert_eq!(after.legs[0].entry, x, "the leg entered again at its price");
    }
    let x = 904_500_000;
    let pos = pos_m(w, 10 * SC, 10 * KAS);
    assert!(pos.s.step_at(SIDE_A, &[x], T0, pos.value as i64).is_err(), "at 9.045 no step restores");
    let f = coin(&w.b, w.k());
    let (b, st, _, e) = tb::bilateral_liquidate(&w.lib, &pos, &w.script("KpfBiState"), SIDE_A, &[x], T0, w.payer(&w.b, &f)).expect("the whole");
    assert_eq!((e.pay_a, e.fee), (0, 45_000_000), "the whole at 9.045: A paid nothing, the fee 0.45 KAS");
    let sg = ok(w, "the whole at 9.045", &b);
    apply183(w, &nth(&sg, 0, st, LANDED));
}

/// The least (docs/DESIGN-LAYOUT-W3.md, 2.3): at 9.40 the step of u units answered RIGHT at point 0 and applied; of u + 1
/// (not the least), u - 1 (it does not restore) and of u with the fee a sompi off, each stated as `KpfBiState` takes it
/// and its point 0 answered WRONG. Each other verdict refused.
#[test]
fn the_least_cut_and_its_neighbours() {
    the_least_cut_and_its_neighbours_in(&world());
}

fn the_least_cut_and_its_neighbours_in(w: &W) {
    let x = px(9_400);
    let pos = pos_m(w, 10 * SC, 10 * KAS);
    let (live, st, tk) = step183(w, &pos, SIDE_A, 0, &[x], T0);
    let on = pos.s.bound(KIND_POSITION_LIQUIDATE, SIDE_A, T0);
    assert!(point_zero(w, &live, &on, &tk, &w.a), "the least: RIGHT");
    let u = tk.cut();
    let fee = |u: i64| liq_of(worth(u, x, SC), 50);
    for (what, u2, amount) in [("u + 1, not the least", u + 1, fee(u + 1)), ("u - 1, not restoring", u - 1, fee(u - 1)), ("the fee a sompi off", u, fee(u) + 1)] {
        let (st2, tk2) = forged_step(&pos, SIDE_A, 1, u2, amount, &[x]);
        let (live2, _) = state(w, what, &pos, &st2, &tk2.said());
        assert!(!point_zero(w, &live2, &on, &tk2, &w.a), "{what}: WRONG");
    }
    let sa = apply183(w, &live);
    let after = on.step_after(&tk, T0).unwrap();
    find(w, &sa, &after.hash(), after, 7_200);
    let _ = st;
}

/// The whole where a step restores (docs/DESIGN-LAYOUT-W3.md, 2.1): P183 at 9.40, the whole (naming the one leg, the fee
/// 0.47 KAS) stated and answered WRONG; at 9.045 the whole answered RIGHT. Several legs (A long 10 at 10 and 4 at 10, 30
/// KAS each): the largest leg is 1; at 7.87 a whole naming leg 2 answered WRONG, one naming leg 1 RIGHT where no step of
/// it restores; at 8.10 a whole naming leg 1 answered WRONG, a step restoring; a liquidation that names no leg and cuts
/// nothing refused by `KpfBiState` (a step cuts).
#[test]
fn a_whole_liquidation_where_a_step_restores_is_wrong() {
    a_whole_liquidation_where_a_step_restores_is_wrong_in(&world());
}

fn a_whole_liquidation_where_a_step_restores_is_wrong_in(w: &W) {
    let pos = pos_m(w, 10 * SC, 10 * KAS);
    let on = pos.s.bound(KIND_POSITION_LIQUIDATE, SIDE_A, T0);
    let x = px(9_400);
    assert!(pos.s.liq(SIDE_A, &[x], T0, pos.value as i64).is_err(), "the model refuses the whole at 9.40");
    let (st, tk) = forged_whole(&pos, SIDE_A, 1, &[x]);
    assert_eq!(st.outs.list()[2].value, 47_000_000, "the fee of the whole: 0.47 KAS");
    let (live, _) = state(w, "the whole at 9.40", &pos, &st, &tk.said());
    assert!(!point_zero(w, &live, &on, &tk, &w.a), "the whole at 9.40: WRONG");
    let x = 904_500_000;
    let (st, tk) = forged_whole(&pos, SIDE_A, 1, &[x]);
    assert_eq!(pos.s.liq(SIDE_A, &[x], T0, pos.value as i64).map(|r| r.0).ok(), Some(st), "the model's whole is the one forged");
    let (live, _) = state(w, "the whole at 9.045", &pos, &st, &tk.said());
    assert!(point_zero(w, &live, &on, &tk, &w.a), "the whole at 9.045: RIGHT");
    // Several legs.
    let two = pos_legs(w, &[(10 * SC, LONG, P10), (4 * SC, LONG, P10)], 30 * KAS, 30 * KAS);
    let on2 = two.s.bound(KIND_POSITION_LIQUIDATE, SIDE_A, T0);
    let deep = px(7_870);
    assert!(two.s.step_at(SIDE_A, &[deep; 2], T0, two.value as i64).is_err(), "at 7.87 no step of leg 1 restores");
    let (st, tk) = forged_whole(&two, SIDE_A, 2, &[deep; 2]);
    let (live, _) = state(w, "a whole naming leg 2", &two, &st, &tk.said());
    assert!(!point_zero(w, &live, &on2, &tk, &w.a), "a whole naming the smaller leg: WRONG");
    let (st, tk) = forged_whole(&two, SIDE_A, 1, &[deep; 2]);
    assert_eq!(two.s.liq(SIDE_A, &[deep; 2], T0, two.value as i64).map(|r| r.0).ok(), Some(st), "the model names the largest leg");
    let (live, _) = state(w, "a whole naming leg 1", &two, &st, &tk.said());
    assert!(point_zero(w, &live, &on2, &tk, &w.a), "a whole naming the largest leg where no step restores: RIGHT");
    let mid = px(8_100);
    let (st, tk) = forged_whole(&two, SIDE_A, 1, &[mid; 2]);
    assert!(two.s.step_at(SIDE_A, &[mid; 2], T0, two.value as i64).is_ok(), "at 8.10 a step of leg 1 restores");
    let (live, _) = state(w, "a whole naming leg 1 where a step restores", &two, &st, &tk.said());
    assert!(!point_zero(w, &live, &on2, &tk, &w.a), "the whole where a step restores: WRONG");
    let (st, tk) = forged_whole(&two, SIDE_A, 0, &[deep; 2]);
    let f = coin(&w.b, w.k());
    assert_eq!(refused(w, &tb::bilateral_state(&w.lib, &two, &w.script("KpfBiState"), &st, &tk.said(), w.payer(&w.b, &f)).expect("built")), vec![1], "a liquidation that names no leg cuts: refused");
}

/// The close answers refuse to answer a step (docs/DESIGN-LAYOUT-W3.md, 2.2), either verdict, on both forms; the step
/// answers refuse to answer a whole liquidation, either verdict. On the 249 form (A long 10 at 10 with 10 KAS, B behind
/// R), the whole at 9.40, where the step restores, answered WRONG by `KpfBiAnswerCloseBehind`, and at 9.045 RIGHT.
#[test]
fn the_close_answers_refuse_to_answer_a_step() {
    the_close_answers_refuse_to_answer_a_step_in(&world());
}

fn the_close_answers_refuse_to_answer_a_step_in(w: &W) {
    let pos = pos_m(w, 10 * SC, 10 * KAS);
    let on = pos.s.bound(KIND_POSITION_LIQUIDATE, SIDE_A, T0);
    let (live, _, tk) = step183(w, &pos, SIDE_A, 0, &[px(9_400)], T0);
    let q = disputed183(w, &live, &w.a, 0);
    for v in [true, false] {
        let fc = coin(&w.c, w.k());
        let (b, _) = tb::bilateral_answer_end_by(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerClose"), "KpfBiAnswerClose", xk(&w.c), w.payer(&w.c, &fc), Some(v)).expect("built");
        assert_eq!(refused(w, &b), vec![1], "KpfBiAnswerClose answers no step ({v})");
    }
    let x = 904_500_000;
    let (live, st, tk) = {
        let f = coin(&w.b, w.k());
        let (b, st, tk, _) = tb::bilateral_liquidate(&w.lib, &pos, &w.script("KpfBiState"), SIDE_A, &[x], T0, w.payer(&w.b, &f)).expect("the whole");
        (nth(&ok(w, "the whole", &b), 0, st, LANDED), st, tk)
    };
    let q = disputed183(w, &live, &w.a, 0);
    for v in [true, false] {
        let fc = coin(&w.c, w.k());
        let (b, _) = tb::bilateral_answer_end_by(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerWithdraw"), "KpfBiAnswerWithdraw", xk(&w.c), w.payer(&w.c, &fc), Some(v)).expect("built");
        assert_eq!(refused(w, &b), vec![1], "KpfBiAnswerWithdraw answers no whole liquidation ({v})");
    }
    let _ = st;
    // The 249 form.
    let r0 = open(w, &w.b, 100 * KAS);
    let (p, _) = facing(w, &w.tpl(), &r0, &w.b, 0, &w.a, 1, 10 * KAS, 10 * SC, P10);
    let s = step249(w, &p, SIDE_A, px(9_400), T0);
    let q = disputed(w, &s.st, &w.a, 0);
    for v in [true, false] {
        let fc = coin(&w.c, w.k());
        let (b, _) = eb::answer_close_behind(&w.lib, &q, &s.on, &s.tk, &w.script("KpfBiAnswerCloseBehind"), xk(&w.c), w.payer(&w.c, &fc), Some(v)).expect("built");
        assert_eq!(refused(w, &b), vec![1], "KpfBiAnswerCloseBehind answers no step ({v})");
    }
    let fc = coin(&w.c, w.k());
    let (b, right) = eb::answer_withdraw_behind(&w.lib, &q, &s.on, &s.tk, &w.script("KpfBiAnswerWithdrawBehind"), xk(&w.c), w.payer(&w.c, &fc), None).expect("an answer");
    assert!(right, "the step on 249: RIGHT");
    ok(w, "the step on 249 answered by KpfBiAnswerWithdrawBehind", &b);
    // The whole on 249: at 9.40 forged as the rule of the whole writes it (the note of B's reserve, A's due less its loss
    // and the fee to A), WRONG; at 9.045 the model's, RIGHT.
    let held = p.value as i64;
    for (x, right) in [(px(9_400), false), (904_500_000, true)] {
        let x249 = &p.s;
        let (st, tk) = if right {
            let (st, tk, _) = x249.ends_by(KIND_POSITION_LIQUIDATE, SIDE_A, &[x], T0, held).expect("the whole at 9.045");
            (st, tk)
        } else {
            assert!(x249.ends_by(KIND_POSITION_LIQUIDATE, SIDE_A, &[x], T0, held).is_err(), "the model refuses the whole at 9.40");
            let rows = x249.x.trace_without_at(&[x], 1, T0);
            let l = x249.x.legs[0];
            let (gain, ma) = (rows[0].gain, x249.margin_of(SIDE_A));
            let fee = liq_of(rows[0].wa.max(rows[0].wb), x249.x.t.liq_fee_bps).min((ma + gain.min(0)).max(0));
            let mut c = (-gain).max(0).min(ma) + fee;
            let mut due = ma - c;
            if due < PAY_MIN {
                (c, due) = (c + due, 0);
            }
            let note = EitherNote { sid: x249.sid_of(SIDE_B), root: x249.x.legs_root(), side: SIDE_B, payee: NONE, key: x249.x.a_key, asked: 0 };
            let e = EitherEnd { note, note_value: BEHIND_LEAST + c, due: (due >= PAY_MIN).then_some((x249.x.a_key, due)), fee };
            let tk = PosWithdraw { side: SIDE_A, amount: fee, rows, skip: 1, leave: Some((Head::of(&l), kpf_protocol::reserve::units_of(&l))) };
            let on = x249.bound(KIND_POSITION_LIQUIDATE, SIDE_A, T0);
            let bond = x249.bond_of_end_shown(KIND_POSITION_LIQUIDATE, SIDE_A, SIDE_B, 0, &x249.x.b_key, None);
            (Statement { position: on.hash(), dispute_period: x249.x.dispute_period, max_delay: x249.x.t.late_daa, kind: KIND_POSITION_LIQUIDATE, t0: T0, arg: tk.arg(), outs: x249.end_outs(&e), bond, stater_key: x249.x.b_key, held }, tk)
        };
        let f = coin(&w.b, w.k());
        let sg = ok(w, "a whole on 249 stated", &eb::state_behind(&w.lib, &p, &w.script("KpfBiStateBehind"), &st, &tk.said(), SIDE_B, 0, w.payer(&w.b, &f)).expect("built"));
        let q = disputed(w, &nth(&sg, 0, st, LANDED), &w.a, 0);
        let on = x249.bound(KIND_POSITION_LIQUIDATE, SIDE_A, T0);
        let fc = coin(&w.c, w.k());
        let (b, verdict) = eb::answer_close_behind(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerCloseBehind"), xk(&w.c), w.payer(&w.c, &fc), None).expect("an answer");
        assert_eq!(verdict, right, "the whole on 249 at {x}");
        ok(w, "the whole on 249 answered", &b);
        let fc = coin(&w.c, w.k());
        let (b, _) = eb::answer_close_behind(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerCloseBehind"), xk(&w.c), w.payer(&w.c, &fc), Some(!right)).expect("built");
        assert!(!refused(w, &b).is_empty(), "the whole on 249 at {x}: the other verdict refused");
    }
}

// ---------------------------------------------------------------- the 249 form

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
    let (b, r) = eb::reserve_open_bilateral(&w.lib, &anchor, &w.script("KpfResOpenBilateral"), terms(), w.tpl().committee, xk(owner), held, 1_000, w.payer(owner, &f)).expect("an opening");
    let sg = ok(w, "a reserve opened", &b);
    Opened { r: find(w, &sg, &r.hash(), r, 6_000), seed: thb::reserve_seed(&anchor) }
}

fn order(tpl: &BilateralTerms, owner: &Keypair, r: Option<&Opened>, way: i64, units: i64, limit: i64, margin: i64) -> EitherOrder {
    EitherOrder { tpl: known(tpl.bytes()), owner: xk(owner), sid: r.map(|o| o.r.s.sid).unwrap_or(NONE), direction: way + TAKES_BEHIND, left: units, price: limit, margin: if r.is_some() { margin.max(BEHIND_LEAST) } else { margin }, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0 }
}

fn place(w: &W, o: &EitherOrder) -> OLive<EitherOrder> {
    let n = w.k();
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let who = w.who_of(&o.owner);
    let f = coin(who, n);
    let b = eb::place_behind(&w.lib, &anchor, &w.script("KpfOrderPlace"), o, &shown(&o.tpl), w.payer(who, &f)).expect("a placement");
    find(w, &ok(w, "an order placed", &b), &o.hash(), *o, 6_000)
}

/// `who` in the position on side `way` (1 long) of `tpl` with `margin`, against R's owner behind R, of `n` units at `x`,
/// R taking the leg in its row `row`: the position, and R after its take.
#[allow(clippy::too_many_arguments)]
fn facing(w: &W, tpl: &BilateralTerms, r: &Opened, owner: &Keypair, row: usize, who: &Keypair, way: i64, margin: i64, n: i64, x: i64) -> (OLive<Either>, Opened) {
    let mine = place(w, &order(tpl, who, None, way, n, x, margin));
    let theirs = place(w, &order(tpl, owner, Some(r), 3 - way, n, x, 0));
    let (long, short) = if way == 1 { (&mine, &theirs) } else { (&theirs, &mine) };
    let takes: Vec<LibScript> = w.scripts.iter().filter(|s| s.s == "KpfResTakeLeg").cloned().collect();
    let behind = Behind { reserve: &r.r, seed: r.seed, row, take: &takes[0] };
    let (ba, bb) = if way == 1 { (None, Some(&behind)) } else { (Some(&behind), None) };
    let f = coin(&w.f, w.k());
    let (bt, mb) = eb::match_behind(&w.lib, tpl, long, short, ba, bb, &w.script("KpfOrderMatchBehind"), n, x, w.payer(&w.f, &f)).expect("a match");
    let sg = ok(w, "a match", &bt);
    let pos = find(w, &sg, &mb.m.position.hash(), mb.m.position.clone(), 6_000);
    let after = mb.a.or(mb.b).expect("R took the leg");
    (pos, Opened { r: find(w, &sg, &after.hash(), after, 6_000), seed: r.seed })
}

/// A step on the 249 form stated, landed: the statement, its trace, what it writes, the position as it binds it.
struct Stated {
    st: OLive<Statement>,
    tk: PosWithdraw,
    m: Marked,
    on: Either,
}

/// The side behind steps `side`, in `pos`, at `x` of `t0`, as the tool builds it.
fn step249(w: &W, pos: &OLive<Either>, side: i64, x: i64, t0: i64) -> Stated {
    let who = w.who_of(&pos.s.x.key_of(3 - side).unwrap());
    let f = coin(who, w.k());
    let (b, st, tk, m) = eb::step_behind(&w.lib, pos, &w.script("KpfBiStateBehind"), side, x, t0, w.payer(who, &f)).unwrap_or_else(|e| panic!("a step on 249 at {x}: {e}"));
    let sg = ok(w, "a step on 249 stated", &b);
    Stated { st: nth(&sg, 0, st, (t0 + 10) as u64), tk, m, on: pos.s.bound(KIND_POSITION_LIQUIDATE, side, t0) }
}

/// The step applied with R (or given back): what it wrote, the position and R after.
fn applied(w: &W, s: &Stated, r: &OLive<Reserve>) -> (OSigned, MarkApplied, OLive<Either>, OLive<Reserve>) {
    let f = coin(&w.f, w.k());
    let (b, ma) = eb::apply_mark_behind(&w.lib, &s.st, &s.on, &s.tk, r, &w.script("KpfBiApplyWithdrawBehind"), w.payer(&w.f, &f)).expect("an apply");
    let sg = ok(w, if ma.whole { "a step applied" } else { "a step given back" }, &b);
    let pos = nth(&sg, 0, ma.position.clone(), FIRST as u64 + 10);
    let ra = nth(&sg, 2, ma.reserve, FIRST as u64 + 10);
    assert_eq!(sg.tx.outputs[2].script_public_key, hash_spk(&w.lib, &ma.reserve.hash()), "the reserve's output is the model's");
    assert_eq!(sg.tx.outputs[0].value as i64, ma.value, "the position holds what the model says");
    assert_eq!(sg.tx.outputs[2].value as i64, r.value as i64 + ma.moved, "the reserve's output moves by its side's gain");
    assert_eq!(paid_to(&sg, &s.st.s.stater_key), ma.to_stater, "the stater is paid its amount and its bond");
    if ma.whole {
        assert_eq!(sg.tx.outputs[0].script_public_key, hash_spk(&w.lib, &ma.position.hash()), "the position written is the model's");
    }
    (sg, ma, pos, ra)
}

/// A dispute of `point` of the step, landed.
fn disputed(w: &W, st: &OLive<Statement>, by: &Keypair, point: i64) -> OLive<Pointed> {
    let f = coin(by, w.k());
    let (b, q) = tb::bilateral_point(&w.lib, st, &w.script("KpfStmtDisputePoint"), xk(by), point, w.payer(by, &f)).expect("a dispute");
    nth(&ok(w, "a dispute", &b), 0, q, LANDED + 10)
}

/// The side in the position closes `pos` at `x` (`t0`) by its own statement, applied, and its note applied to R: what R
/// paid, and R after.
fn closed(w: &W, pos: &OLive<Either>, r: &OLive<Reserve>, x: i64, t0: i64) -> (Applied, OLive<Reserve>) {
    let side = if pos.s.behind(SIDE_A) { SIDE_B } else { SIDE_A };
    let who = w.who_of(&pos.s.x.key_of(side).unwrap());
    let f = coin(who, w.k());
    let script = w.script("KpfBiStateBehind");
    let shows = pos.s.end_shows(kpf_protocol::thin::KIND_POSITION_CLOSE, side, &[x], t0, pos.value as i64);
    let (b, st, _, e) = match shows {
        Some(_) => eb::end_behind_shown(&w.lib, pos, r, &script, kpf_protocol::thin::KIND_POSITION_CLOSE, side, &[x], t0, w.payer(who, &f)),
        None => eb::end_behind_at(&w.lib, pos, &script, kpf_protocol::thin::KIND_POSITION_CLOSE, side, &[x], t0, w.payer(who, &f)),
    }
    .expect("a close");
    let sg = ok(w, "a close stated", &b);
    let r = if shows.is_some() { find(w, &sg, &r.s.hash(), r.s, 6_000) } else { r.clone() };
    let live = nth(&sg, 0, st, t0 as u64 + 10);
    let f = coin(&w.f, w.k());
    let sa = ok(w, "a close applied", &tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.f, &f)).expect("applied"));
    let note = find(w, &sa, &e.note.hash(), e.note, t0 as u64 + 700);
    let f = coin(&w.f, w.k());
    let (b, a) = eb::apply_behind(&w.lib, &r, &note, &pos.s.x.legs, &w.script("KpfResApplyLeftBilateral"), w.payer(&w.f, &f)).expect("a note applied");
    let sg = ok(w, "a note applied", &b);
    let after = find(w, &sg, &a.reserve.hash(), a.reserve, t0 as u64 + 710);
    (a, after)
}

/// R holds what it owes and its floors: `held - owed >= F`.
fn floors_kept(r: &Reserve) {
    assert!(r.held - r.owed >= r.floors(), "the reserve holds what it owes and its floors: held {} owed {} F {}", r.held, r.owed, r.floors());
}

/// Cells b and a (docs/DESIGN-LAYOUT-W3.md, 2.3, "The 249 apply"). Cell b: A long 10 at 10 in the position with 10 KAS, B
/// short behind R (100 KAS); at 9.40 A stands below its line and B's key steps it: point 0 answered RIGHT; applied with R,
/// the piece out of R's row (its units and gross down by u, its floors by the piece's), A's loss of 6 KAS into R's held,
/// the fee and the bond to B's key, A goes on with its margin less its loss and the fee, B's time `t0 + 701`, A's raised.
/// Cell a: B short 10 at 10 in the position, A long behind R; at 10.64 A's key steps B, applied the same way round. Given
/// back where R is called: R (B's, 20 KAS) backs A long 10 in market 1 and C short 10 in market 2; C's close at 7.00 asks
/// 30 KAS and calls R; B's step of A at 9.40 is then given back, R as it was, B's time `t0 + 701`.
#[test]
fn steps_on_249_either_way_round() {
    steps_on_249_either_way_round_in(&world());
}

fn steps_on_249_either_way_round_in(w: &W) {
    let n = 10 * SC;
    for (cell, owner, who, way, x) in [("b", &w.b, &w.a, 1, px(9_400)), ("a", &w.a, &w.b, 2, px(10_640))] {
        let r0 = open(w, owner, 100 * KAS);
        let (pos, r) = facing(w, &w.tpl(), &r0, owner, 0, who, way, 10 * KAS, n, P10);
        let side = if way == 1 { SIDE_A } else { SIDE_B };
        let s = step249(w, &pos, side, x, T0);
        let u = s.tk.cut();
        assert!(u > 0 && u < n, "cell {cell}: a step");
        let q = disputed(w, &s.st, who, 0);
        let fc = coin(&w.c, w.k());
        let (b, right) = eb::answer_withdraw_behind(&w.lib, &q, &s.on, &s.tk, &w.script("KpfBiAnswerWithdrawBehind"), xk(&w.c), w.payer(&w.c, &fc), None).expect("an answer");
        assert!(right, "cell {cell}: point 0 RIGHT");
        ok(w, "the step's point 0 answered", &b);
        let fc = coin(&w.c, w.k());
        let (b, _) = eb::answer_withdraw_behind(&w.lib, &q, &s.on, &s.tk, &w.script("KpfBiAnswerWithdrawBehind"), xk(&w.c), w.payer(&w.c, &fc), Some(false)).expect("built");
        assert!(!refused(w, &b).is_empty(), "cell {cell}: WRONG refused");
        let (_, ma, after, ra) = applied(w, &s, &r.r);
        assert!(ma.whole, "cell {cell}: applied ({:?})", ma.why);
        let loss = -(if side == SIDE_A { s.tk.rows[0].gain } else { -s.tk.rows[0].gain });
        assert_eq!(ma.moved, loss, "cell {cell}: the side's loss into R");
        assert_eq!((r.r.s.rows[0].gross - ra.s.rows[0].gross, r.r.s.rows[0].net.abs() - ra.s.rows[0].net.abs()), (u, u), "cell {cell}: the piece out of R's row");
        assert!(ra.s.floors() < r.r.s.floors(), "cell {cell}: R's floors down by the piece's");
        floors_kept(&ra.s);
        assert_eq!(ma.to_stater, s.tk.amount + s.st.s.bond, "cell {cell}: the fee and the bond to the stater");
        assert_eq!(after.s.margin_of(side), pos.s.margin_of(side) - loss - s.tk.amount, "cell {cell}: the side keeps its margin less its loss and the fee");
        assert_eq!(after.s.x.legs[0].size, n - u);
        assert_eq!(after.s.x.time_of(3 - side), Some(T0 + 701), "cell {cell}: the stater's time t0 + 701");
        assert_eq!(after.s.x.time_of(side), Some(raised_time(pos.s.x.time_of(side).unwrap(), T0)), "cell {cell}: the side's time raised");
        println!("cell {cell}: a step of {u} at {x}, the fee {}, R's floors {} to {}", s.tk.amount, r.r.s.floors(), ra.s.floors());
    }
    // Given back while R is called.
    let m2 = CMarket::testnet(w.cid.as_bytes(), [0xc1; 32]);
    let t2 = BilateralTerms { market: m2.id(), price_max: m2.p.price_max, ..w.tpl() };
    let r0 = open(w, &w.b, 20 * KAS);
    let (pa, r) = facing(w, &w.tpl(), &r0, &w.b, 0, &w.a, 1, 10 * KAS, n, P10);
    let (pc, r) = facing(w, &t2, &r, &w.b, 1, &w.c, 2, 10 * KAS, n, P10);
    let (a, rc) = closed(w, &pc, &r.r, px(7_000), T0);
    assert!(a.claim.is_some() && rc.s.called != 0, "C's close calls R");
    let s = step249(w, &pa, SIDE_A, px(9_400), T0);
    let (_, ma, back, r2) = applied(w, &s, &rc);
    assert!(!ma.whole && ma.why.is_some_and(|y| y.contains("called")), "{:?}", ma.why);
    assert_eq!(r2.s, rc.s, "R written again as it was");
    assert_eq!(back.s.x.b_cooldown, T0 + 701, "given back, B's time t0 + 701");
    assert_eq!(back.s.x.a_cooldown, pa.s.x.a_cooldown, "A's as it was");
}

/// Section 2.5's lied steps (P183, the truth 9.50: A is not below its line). B states a step at a lied 9.42: A disputes
/// its price and the committee's citation of 9.50 answers it WRONG, the position again. Each lie of the table stated and
/// applied, then B closes at 9.50 (A, between its line and its floor there, closes nothing), against B's close alone at
/// 9.50: B's net is the lie on the cut units and the fee, the table's to the third decimal, and never past a lied whole's
/// 5 KAS.
#[test]
fn lied_steps_are_wrong_and_net_toward_a_lied_whole() {
    lied_steps_are_wrong_and_net_toward_a_lied_whole_in(&world());
}

fn lied_steps_are_wrong_and_net_toward_a_lied_whole_in(w: &W) {
    let truth = px(9_500);
    let pos = pos_m(w, 10 * SC, 10 * KAS);
    assert!(pos.s.step_at(SIDE_A, &[truth], T0, pos.value as i64).is_err() && pos.s.liq(SIDE_A, &[truth], T0, pos.value as i64).is_err(), "at the truth A is not below its line");
    let (live, _, tk) = step183(w, &pos, SIDE_A, 0, &[px(9_420)], T0);
    let on = pos.s.bound(KIND_POSITION_LIQUIDATE, SIDE_A, T0);
    let q = disputed183(w, &live, &w.a, 2);
    let cited = w.cited(truth);
    let fc = coin(&w.c, w.k());
    let (ba, right) = tb::bilateral_answer_price(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerPrice"), (&w.script("KpfPriceCite"), &cited), xk(&w.c), w.payer(&w.c, &fc), None).expect("an answer");
    assert!(!right, "the lie: WRONG");
    let sa = ok(w, "a lied step answered by the committee's price", &ba);
    find(w, &sa, &on.hash(), on.clone(), 7_000);
    let t1 = 9_200;
    let close = |x: &OLive<Bilateral>| -> i64 {
        let f = coin(&w.b, w.k());
        let (b, st, _, _) = tb::bilateral_close(&w.lib, x, &w.script("KpfBiState"), SIDE_B, &[truth], t1, w.payer(&w.b, &f)).expect("a close at the truth");
        let sa = apply183(w, &nth(&ok(w, "a close", &b), 0, st, (t1 + 10) as u64));
        paid_to(&sa, &xk(&w.b)) - st.bond
    };
    let alone = close(&pos_m(w, 10 * SC, 10 * KAS));
    for (lie, gains) in [(px(9_420), 0.265), (px(9_300), 1.121), (px(9_200), 2.302), (px(9_100), 3.921), (px(9_060), 4.696)] {
        let pos = pos_m(w, 10 * SC, 10 * KAS);
        let (live, st, tk) = step183(w, &pos, SIDE_A, 0, &[lie], T0);
        let sa = apply183(w, &live);
        let after = pos.s.bound(KIND_POSITION_LIQUIDATE, SIDE_A, T0).step_after(&tk, T0).unwrap();
        let b1 = paid_to(&sa, &xk(&w.b)) - st.bond;
        let b2 = close(&find(w, &sa, &after.hash(), after, 7_200));
        let net = b1 + b2 - alone;
        println!("a lied step at {lie}: cut {}, B gains {net} (break-even {:.3})", tk.cut(), net as f64 / (net + st.bond) as f64);
        assert!((net as f64 - gains * 1e8).abs() <= 50_000.0, "the net at {lie}: {net}");
        assert!(net < 5 * KAS, "below a lied whole's");
    }
}

/// The stater's time after a step (docs/DESIGN-LAYOUT-W3.md, 2.1): B's step at 9.40 applied writes B's time `t0 + 701`;
/// A, at its floor at 9.40, is below its line at 9.30: B's second step at `t0 + 800` taken and applied, at `t0 + 700`
/// refused by the model and by `KpfBiState`.
#[test]
fn the_staters_time_after_a_step() {
    the_staters_time_after_a_step_in(&world());
}

fn the_staters_time_after_a_step_in(w: &W) {
    let pos = pos_m(w, 10 * SC, 10 * KAS);
    let (live, _, tk) = step183(w, &pos, SIDE_A, 0, &[px(9_400)], T0);
    let sa = apply183(w, &live);
    let after = pos.s.bound(KIND_POSITION_LIQUIDATE, SIDE_A, T0).step_after(&tk, T0).unwrap();
    assert_eq!(after.b_cooldown, T0 + 701, "B's time t0 + 701");
    let next = find(w, &sa, &after.hash(), after.clone(), 7_200);
    let x = px(9_300);
    assert!(after.step_at(SIDE_A, &[x], T0 + 700, next.value as i64).is_err(), "before B's time: refused");
    let held = next.value as i64;
    let cut = after.cut_k(1, after.step_least(SIDE_A, 1, &after.trace_at(&[x], T0 + 700)).expect("a step"));
    let tk2 = PosWithdraw::of_cut(SIDE_A, liq_of(cut.worth_at(x).unwrap(), 50), after.trace_cut_at(&[x], T0 + 700, Some(cut)), Some(cut));
    let outs = Outs::read(&step_outs_of(&after, SIDE_A, T0 + 700, &tk2.said(), &xk(&w.b), held).unwrap()).unwrap();
    let st2 = Statement { position: after.bound(KIND_POSITION_LIQUIDATE, SIDE_A, T0 + 700).hash(), dispute_period: 600, max_delay: 100, kind: KIND_POSITION_LIQUIDATE, t0: T0 + 700, arg: tk2.arg(), outs, bond: after.bond_of(SIDE_B), stater_key: xk(&w.b), held };
    let f = coin(&w.b, w.k());
    assert_eq!(refused(w, &tb::bilateral_state(&w.lib, &next, &w.script("KpfBiState"), &st2, &tk2.said(), w.payer(&w.b, &f)).expect("built")), vec![1], "a step at t0 + 700: refused");
    let (live2, _, tk3) = step183(w, &next, SIDE_A, 0, &[x], T0 + 800);
    let on2 = after.bound(KIND_POSITION_LIQUIDATE, SIDE_A, T0 + 800);
    assert!(point_zero(w, &OLive { daa: (T0 + 810) as u64, ..live2 }, &on2, &tk3, &w.a), "the second step: RIGHT");
}

/// A step then a close telescopes (docs/DESIGN-LAYOUT-W3.md, 9.2): B steps A at 9.40, applied; A closes at 9.70 what
/// stays. On a twin, A closes all at 9.70. Over the step and the close each side is paid what the close alone pays, A
/// less by the cut units' move from 9.40 to 9.70 and the fee, B more by as much, to the sompi; nothing is left over.
#[test]
fn a_step_then_a_close_telescopes() {
    a_step_then_a_close_telescopes_in(&world());
}

fn a_step_then_a_close_telescopes_in(w: &W) {
    let (p1, p2) = (px(9_400), px(9_700));
    let pos = pos_m(w, 10 * SC, 10 * KAS);
    let twin = pos_m(w, 10 * SC, 10 * KAS);
    let (live, st, tk) = step183(w, &pos, SIDE_A, 0, &[p1], T0);
    let sa = apply183(w, &live);
    let after = pos.s.bound(KIND_POSITION_LIQUIDATE, SIDE_A, T0).step_after(&tk, T0).unwrap();
    let (a1, b1) = (paid_to(&sa, &xk(&w.a)), paid_to(&sa, &xk(&w.b)) - st.bond);
    let t1 = 9_200;
    let close = |x: &OLive<Bilateral>| -> (i64, i64) {
        let f = coin(&w.a, w.k());
        let (b, st, _, _) = tb::bilateral_close(&w.lib, x, &w.script("KpfBiState"), SIDE_A, &[p2], t1, w.payer(&w.a, &f)).expect("a close");
        let sa = apply183(w, &nth(&ok(w, "a close", &b), 0, st, (t1 + 10) as u64));
        (paid_to(&sa, &xk(&w.a)) - st.bond, paid_to(&sa, &xk(&w.b)))
    };
    let (a2, b2) = close(&find(w, &sa, &after.hash(), after, 7_200));
    let (a0, b0) = close(&twin);
    assert_eq!(a1 + a2 + b1 + b2, a0 + b0, "nothing left over");
    let (n, u) = (10 * SC, tk.cut());
    let moved = (worth(n, p2, SC) - worth(n - u, p2, SC)) - (worth(n, p1, SC) - worth(n - u, p1, SC));
    assert_eq!((a0 - (a1 + a2), (b1 + b2) - b0), (moved + tk.amount, moved + tk.amount), "apart by the cut units' move and the fee");
}

/// A step of leg k of several legs on the 183 form (docs/DESIGN-LAYOUT-W3.md, 9.1): A long 10 at 10, short 4 at 10.10 and
/// long 6 at 9.90 against B, A with 11.10 KAS and B 8, at 9.70 A below its line (its due 8.50 KAS, its line 8.73); B
/// steps leg 3 (any leg): its rows RIGHT, its point 0
/// RIGHT, applied, leg 3 cut and every leg entered again at its price. The largest leg is 1, and its step is the least of
/// its own.
#[test]
fn a_step_of_leg_k_of_several_legs() {
    a_step_of_leg_k_of_several_legs_in(&world());
}

fn a_step_of_leg_k_of_several_legs_in(w: &W) {
    let legs = [(10 * SC, LONG, P10), (4 * SC, SHORT, px(10_100)), (6 * SC, LONG, px(9_900))];
    let pos = pos_legs(w, &legs, 1_110 * KAS / 100, 8 * KAS);
    let a = [px(9_700); 3];
    let last = *pos.s.trace_at(&a, T0).last().unwrap();
    assert!(pos.s.below_line(SIDE_A, &last), "A below its line at 9.70");
    assert_eq!(Bilateral::largest_leg_k(&pos.s.trace_at(&a, T0)), 1);
    let (live, _, tk) = step183(w, &pos, SIDE_A, 3, &a, T0);
    assert_eq!(tk.cut_of().map(|c| c.k), Some(3), "leg 3 cut");
    let on = pos.s.bound(KIND_POSITION_LIQUIDATE, SIDE_A, T0);
    for i in 1..=3 {
        let at = 2 * i as i64 - 1;
        let q = disputed183(w, &live, &w.a, at);
        let prev = if i == 1 { [0u8; 32] } else { tk.rows[i - 2].g };
        let fc = coin(&w.c, w.k());
        let (ba, right) = tb::bilateral_answer_row(&w.lib, &q, &tk, at, &prev, &pos.s.legs[i - 1], &w.script("KpfStmtAnswerRow"), xk(&w.c), w.payer(&w.c, &fc), None).expect("an answer");
        assert!(right, "row {i}: RIGHT");
        ok(w, "a row of a step answered", &ba);
    }
    assert!(point_zero(w, &live, &on, &tk, &w.a), "point 0 RIGHT");
    let sa = apply183(w, &live);
    let after = on.step_after(&tk, T0).unwrap();
    assert_eq!(after.legs.iter().map(|l| l.size).collect::<Vec<_>>(), vec![10 * SC, 4 * SC, 6 * SC - tk.cut()], "leg 3 cut");
    assert!(after.legs.iter().all(|l| l.entry == a[0]), "every leg entered again at its price");
    find(w, &sa, &after.hash(), after, 7_200);
    let (_, _, t1) = step_of(&pos.s, &a);
    assert!(t1.is_some(), "a step of the largest leg too");
}

/// The step of the largest leg of `x` at `a`, by the model: its statement and what it says, where one restores.
fn step_of(x: &Bilateral, a: &[i64]) -> (Option<Statement>, Option<PosWithdraw>, Option<i64>) {
    match x.step_at(SIDE_A, a, T0, x.pot()) {
        Ok((st, tk)) => (Some(st), Some(tk.clone()), Some(tk.cut())),
        Err(_) => (None, None, None),
    }
}

/// Random books, 4,000 of each form at the model (docs/DESIGN-LAYOUT-W3.md, 9.2): wherever a side stands below its
/// line, a step of the largest leg is found exactly where its rule holds at all its units but one, and is then the
/// least (it holds at u and not at u - 1), and the whole is refused there and taken elsewhere; on the 249 form every
/// step applied with the reserve behind (the model's apply, `mark_applied`) leaves it holding what it owes and its
/// floors. Six books of the 183 form at the engine, each step's point 0 answered RIGHT and its whole WRONG.
#[test]
fn random_books() {
    random_books_in(&world(), 4_000, 6);
}

fn random_books_in(w: &W, books: usize, at_engine: usize) {
    let mut seed: u64 = 0x5e7e_0001_cafe;
    let mut next = |m: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % m
    };
    let (mut steps, mut wholes, mut engine) = (0, 0, 0);
    for i in 0..books {
        let size = (2 + next(17) as i64) * SC + next(SC as u64) as i64;
        let margin = worth(size, P10, SC) * (6 + next(8) as i64) / 100;
        let pos = pos_m(w, size, margin);
        let drop = 30 + next(1_500) as i64;
        let x = P10 - P10 * drop / 10_000;
        let rows = pos.s.trace_at(&[x], T0);
        let last = *rows.last().unwrap();
        if !pos.s.below_line(SIDE_A, &last) {
            continue;
        }
        let held = pos.value as i64;
        let l = pos.s.legs[0];
        let restores = l.size >= 2 && pos.s.step_holds(SIDE_A, &last, worth(l.size - 1, x, l.scale));
        match pos.s.step_at(SIDE_A, &[x], T0, held) {
            Ok((st, tk)) => {
                steps += 1;
                assert!(restores, "book {i}: a step only where one restores");
                let u = tk.cut();
                assert!(pos.s.step_holds(SIDE_A, &last, worth(u, x, l.scale)) && !pos.s.step_holds(SIDE_A, &last, worth(u - 1, x, l.scale)), "book {i}: the least");
                assert!(pos.s.liq(SIDE_A, &[x], T0, held).is_err(), "book {i}: the whole refused where a step restores");
                if engine < at_engine && i % 3 == 0 {
                    engine += 1;
                    let (live, _) = state(w, "a random step", &pos, &st, &tk.said());
                    let on = pos.s.bound(KIND_POSITION_LIQUIDATE, SIDE_A, T0);
                    assert!(point_zero(w, &live, &on, &tk, &w.a), "book {i}: the step RIGHT at the engine");
                    let (stw, tkw) = forged_whole(&pos, SIDE_A, 1, &[x]);
                    let (livew, _) = state(w, "a random whole", &pos, &stw, &tkw.said());
                    assert!(!point_zero(w, &livew, &on, &tkw, &w.a), "book {i}: the whole WRONG at the engine");
                }
            }
            Err(_) => {
                assert!(!restores || pos.s.step_holds(SIDE_A, &last, 0), "book {i}: no step where one restores");
                if pos.s.liq(SIDE_A, &[x], T0, held).is_ok() {
                    wholes += 1;
                }
            }
        }
    }
    println!("183 books: {steps} steps, {wholes} wholes, {engine} at the engine");
    assert!(steps * 40 > books && wholes * 40 > books, "both kinds met");
    // The 249 form: the model's apply.
    let tpl = w.tpl();
    let mut applied_n = 0;
    for i in 0..books {
        let size = (2 + next(18) as i64) * SC;
        let e = P10;
        let l = XLeg { dir: LONG, entry: e, ..tpl.leg(size, e) };
        let held = (next(200) as i64 + 5) * KAS;
        let mut r = Reserve { sid: [0x77; 32], ..reserve_opened(terms(), xk(&w.b), held, 1_000) };
        r = match take(&r, SIDE_B, &l, 0) {
            Ok(r) => r,
            Err(_) => continue,
        };
        let margin = worth(size, e, SC) * (6 + next(8) as i64) / 100;
        let pos = Either {
            x: Bilateral { legs: vec![l], a_margin: margin, b_margin: 0, ..pos_m(w, size, margin).s },
            sid_a: NONE,
            sid_b: r.sid,
        };
        if pos.check().is_err() {
            continue;
        }
        let drop = 30 + next(1_500) as i64;
        let x = e - e * drop / 10_000;
        let Ok((st, tk, _)) = pos.stepped_by(SIDE_A, x, T0, pos.pot()) else { continue };
        let on = pos.bound(KIND_POSITION_LIQUIDATE, SIDE_A, T0);
        let ma = mark_applied(&on, &tk, &st, &r).expect("the apply's verdict");
        assert!(ma.whole, "book {i}: R receives, so the step is applied ({:?})", ma.why);
        floors_kept(&ma.reserve);
        applied_n += 1;
    }
    println!("249 books: {applied_n} steps applied");
    assert!(applied_n * 40 > books);
}

/// The bytes and the deepest stacks of build STEP's six scripts over this file's paths, every test of it run on one
/// world (of the engine's 244; the project's budget 230), pinned exactly.
#[test]
fn sizes_and_stacks_step() {
    let w = world();
    the_table_of_section_2_1_in(&w);
    the_least_cut_and_its_neighbours_in(&w);
    a_whole_liquidation_where_a_step_restores_is_wrong_in(&w);
    the_close_answers_refuse_to_answer_a_step_in(&w);
    steps_on_249_either_way_round_in(&w);
    lied_steps_are_wrong_and_net_toward_a_lied_whole_in(&w);
    the_staters_time_after_a_step_in(&w);
    a_step_then_a_close_telescopes_in(&w);
    a_step_of_leg_k_of_several_legs_in(&w);
    random_books_in(&w, 300, 2);
    let most = w.most.borrow();
    let mut got = vec![];
    for n in ["KpfBiState", "KpfBiAnswerWithdraw", "KpfBiAnswerClose", "KpfBiStateBehind", "KpfBiAnswerWithdrawBehind", "KpfBiAnswerCloseBehind", "KpfBiApplyWithdrawBehind"] {
        let bytes = tb::code_of(n).map(|c| c.len()).unwrap_or(0);
        println!("{n}: {bytes} bytes; deepest stack here {:?} of 244", most.get(n));
        got.push((n, bytes, most.get(n).copied().unwrap_or(0)));
    }
    for (name, d) in most.iter() {
        assert!(*d < 230, "{name}: the stack held {d} items (the project's budget is 230 of the engine's 244)");
    }
    assert_eq!(got, SIZES_AND_STACKS.to_vec(), "the bytes and the deepest stacks at the engine, as pinned");
}

/// Build STEP's scripts: their bytes (3,713, 2,946, 3,505, 4,420, 3,159 and 3,438 before it; the apply unchanged) and
/// the deepest stack each asked over this file's paths at the engine (the compiler's analysis, every path: 128, 124,
/// 121, 123, 117, 121 and 193).
const SIZES_AND_STACKS: [(&str, usize, usize); 7] = [
    ("KpfBiState", 3_934, 127),
    ("KpfBiAnswerWithdraw", 3_872, 124),
    ("KpfBiAnswerClose", 3_872, 121),
    ("KpfBiStateBehind", 4_603, 121),
    ("KpfBiAnswerWithdrawBehind", 4_101, 117),
    ("KpfBiAnswerCloseBehind", 3_789, 121),
    ("KpfBiApplyWithdrawBehind", 6_517, 193),
];
