//! Review IR16 (docs/audit/REVIEW-IR16-parts-183.md): parts on the 183 form (P1), at the engine (`kpf_protocol::verify`)
//! and in the model. The world and its helpers are `auditP1_part.rs`'s, copied. A test that shows a defect passes by
//! asserting the behaviour as built and says "AS BUILT" where it does.
//!
//! - `ir16_1_a_side_below_its_line_cuts_itself_out_of_its_liquidation` (IR16-1, AS BUILT): A below its line at 9.05,
//!   which B liquidates for the fee and A may not close alone, states a part of 9 units that takes nothing out: its end
//!   is answered RIGHT, and once applied B's liquidation at the same price is refused and A closes alone for its 0.5 KAS.
//! - `ir16_2_after_a_part_a_false_close_stakes_the_least_bond_against_the_other_sides_margin` (IR16-2, AS BUILT): an
//!   honest part of 9 units at the truth, all above A's floor taken out; A's next statement stakes 0.2 KAS (2 before the
//!   part, 1.1 after a plain withdrawal of all above its floor), and A's false close at 20 takes B's whole 10 KAS,
//!   applied where nobody disputes it.
//! - `ir16_3_the_most_a_lied_part_nets_is_with_one_base_unit_left` (IR16-3, AS BUILT): section 3.4's book; a lied part
//!   that leaves one base unit nets 5.26315779 KAS (break-even 0.725), more than the table's last row (one unit, 4.68).
//! - `ir16_5_the_tools_default_amount_below_the_least_is_refused_where_nothing_is_taken` (IR16-5, AS BUILT).
//! - `ir16_checked_a_part_by_side_b_at_its_floor`: B's part answered RIGHT at its floor on what stays, WRONG a sompi past
//!   it, the model agreeing (no P1 test states a part of side B).
//! - `ir16_checked_many_parts_keep_the_pot_and_the_asks_near_the_exact_share`: six parts of both sides in a row: the pot
//!   kept, each ask at or above the exact share of what is left and above it by a sompi a part at the most.

#![allow(dead_code)]

use std::cell::RefCell;
use std::collections::HashMap;

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_build as tb;
use kpf_protocol::cite;
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::{blake2b, sign_price, Attestation, CommitteeParams, EpochTable, Member, SignedPrice, EMPTY_TABLE};
use kpf_protocol::cross::{XTerms, SIDE_A, SIDE_B};
use kpf_protocol::either_build as eb;
use kpf_protocol::oracle_build::{OBuilt, OLive, OSigned};
use kpf_protocol::thin_build::{self as thb, hash_spk, Cited, LibScript, Payer};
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
const CID: [u8; 32] = [0x53; 32];
/// The bytes of the two scripts before parts (dcbf920).
const BEFORE: [(&str, usize); 2] = [("KpfBiState", 2_804), ("KpfBiAnswerWithdraw", 2_273)];

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x70;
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
/// A price of `hundredths` hundredths of a KAS a unit, in sompi.
fn px(hundredths: i64) -> i64 {
    hundredths * 1_000_000
}

struct W {
    a: Keypair,
    b: Keypair,
    c: Keypair,
    f: Keypair,
    keys: KeySet,
    lib: [u8; 32],
    scripts: Vec<LibScript>,
    oid: Hash,
    market: CMarket,
    members: [Keypair; 3],
    table: OLive<EpochTable>,
    chain: RefCell<Vec<(Hash, Hash)>>,
    /// The deepest stack each script input asked, over every transaction a test ran.
    most: RefCell<HashMap<String, usize>>,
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
    /// A price note of the market for `T0` whose members each signed `x`, written at `x`, accepted by a chain block: its
    /// citation.
    fn cited_at(&self, x: i64) -> Cited {
        let market = self.market.id();
        let cid = Hash::from_bytes(CID);
        let signed: Vec<SignedPrice> = self.members.iter().map(|k| sign_price(k, &cid.as_bytes(), &market, T0, x)).collect();
        let att = Attestation::collect(&self.table.s, &cid.as_bytes(), &market, T0, &signed).expect("a quorum");
        let funds = vec![fund_at(xk(&self.f), 90 + self.chain.borrow().len() as u32, 6_000)];
        let (b, note) = thb::price_write(&self.lib, &self.script("KpfPriceWrite"), (&self.table, &att), xk(&self.f), self.payer(&self.f, &funds)).expect("a price note");
        let s = b.sign(&self.keys).expect("the note's transaction");
        let v = kpf_protocol::verify::verify(&s.tx, &s.entries);
        assert!((0..s.tx.inputs.len()).all(|i| v.input_ok(i)), "the price note is written");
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
    let (a, b, c, f) = (kp(1), kp(2), kp(3), kp(9));
    let members = [kp(101), kp(102), kp(103)];
    let mut keys = KeySet::new();
    for k in [&a, &b, &c, &f] {
        keys.add_keypair(*k);
    }
    let cid = Hash::from_bytes(CID);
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
    W { a, b, c, f, keys, lib, scripts, oid: Hash::from_bytes([0x54; 32]), market, members, table, chain: RefCell::new(vec![]), most: RefCell::new(HashMap::new()) }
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

/// A position of 183 bytes from the model's match: A long `units` at 10 KAS against B, `margin` each, its orders landed
/// at 6,000 (both times stamped with it).
fn pos_m(w: &W, units: i64, margin: i64, n: u32) -> OLive<Bilateral> {
    let t = w.tpl();
    let lo = BilateralOrder { tpl: t.hash(), owner: xk(&w.a), direction: 1, left: units, price: P10, margin, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0 };
    let sh = BilateralOrder { owner: xk(&w.b), direction: 2, ..lo };
    let m = bilateral_match(&t, &lo, lo.value(), &sh, sh.value(), units, P10).expect("the model's match");
    let x = m.position.stamped(match_stamp(6_000, 6_000));
    OLive { s: x.clone(), value: x.pot() as u64, id: Some(w.oid), op: op(n), daa: 6_000 }
}

/// A part by `side` of `u` units at `p` and `t0`, taking out `amount`; stated (its stater's key signs), as the tool builds it.
#[allow(clippy::too_many_arguments)]
fn part(w: &W, pos: &OLive<Bilateral>, side: i64, amount: i64, u: i64, p: i64, t0: i64, n: u32) -> (OSigned, Statement, PosWithdraw) {
    let who = if side == SIDE_A { &w.a } else { &w.b };
    let f = coin(who, n);
    let (b, st, tk) = tb::bilateral_part(&w.lib, pos, &w.script("KpfBiState"), side, amount, u, &[p], t0, w.payer(who, &f)).unwrap_or_else(|e| panic!("a part of {u} at {p}: {e}"));
    (ok(w, "a part stated", &b), st, tk)
}

/// A statement applied once it stood (`KpfStmtApply`): what it paid.
fn apply(w: &W, live: &OLive<Statement>, n: u32) -> OSigned {
    let f = coin(&w.c, n);
    let b = tb::bilateral_apply(&w.lib, live, &w.script("KpfStmtApply"), w.payer(&w.c, &f)).expect("an apply");
    ok(w, "a statement applied", &b)
}

/// The outputs of a withdrawal by `side` that writes `after` and pays `amount` to the side's key (none where nothing).
fn outs_of(x: &Bilateral, side: i64, after: &Bilateral, value: i64, amount: i64) -> Outs {
    let mut l = vec![Out { key: false, to: after.hash(), value }];
    if amount != 0 {
        l.push(Out { key: true, to: x.key_of(side).unwrap(), value: amount });
    }
    Outs::of(&l).expect("entries")
}

/// `KpfBiState` given `st` (its outputs forged) and `said`: the inputs that refuse it.
fn state_refused(w: &W, pos: &OLive<Bilateral>, st: &Statement, said: &[u8], n: u32) -> Vec<usize> {
    let who = if st.stater_key == xk(&w.a) { &w.a } else { &w.b };
    let f = coin(who, n);
    let b = tb::bilateral_state(&w.lib, pos, &w.script("KpfBiState"), st, said, w.payer(who, &f)).expect("built");
    refused(w, &b)
}

/// The next grid time at or after `t`.
fn grid_after(t: i64) -> i64 {
    (t + 99) / 100 * 100
}

/// A's next grid time at which side `side` states: the later of its own time and `t`.
fn next_of(x: &Bilateral, side: i64, t: i64) -> i64 {
    grid_after(x.time_of(side).unwrap_or(0).max(t))
}

// ---------------------------------------------------------------- IR16-1

/// IR16-1 (AS BUILT). A long 10 at 10 against B, 10 KAS each. At 9.05 A's due is 0.5 KAS, below its line (4.5 % of 90.5
/// KAS, 4.0725): B may liquidate it, for the liquidation fee of 0.5 % of the notional, and A's own close is refused
/// (`KpfBiAnswerClose`: a side closes alone only at its maintenance and the tolerance). A states a part of 9 units that
/// takes nothing out. `KpfBiAnswerWithdraw` holds the floor to the side's due (`if (floor > due) floor = due`), so with
/// nothing taken out the floor is met whatever the margin: its end is answered RIGHT (B's dispute loses its bond), and B's
/// loop at the committee's 9.05 calls nothing wrong. Applied, A holds 0.5 KAS on one unit, above its line there
/// (0.40725) and at its floor (0.49775): B's liquidation at the same price is refused, and A closes alone at its next time
/// and is paid the 0.5 KAS that B's liquidation would have paid B.
#[test]
fn ir16_1_a_side_below_its_line_cuts_itself_out_of_its_liquidation() {
    let w = world();
    let (n, u, p) = (10 * SC, 9 * SC, px(905));
    let pos = pos_m(&w, n, 10 * KAS, 1_000);
    let held = pos.value as i64;
    // Before the part: B liquidates A at 9.05; A's own close there is refused.
    let (_, _, el) = pos.s.liq(SIDE_A, &[p], T0, held).expect("B's liquidation of A at 9.05");
    assert!(pos.s.leave(SIDE_A, &[p], T0, held).is_err(), "A's own close below its maintenance and the tolerance is refused");
    assert_eq!(el.pay_a, 0, "B's liquidation leaves A nothing");
    assert_eq!(el.fee, 45_250_000, "the liquidation fee: 0.5 % of 90.5 KAS, to B");
    println!("B's liquidation of A at 9.05: A {} sompi, B {} sompi and the fee {} sompi, to the applier {} sompi", el.pay_a, el.pay_b, el.fee, el.to_applier);
    // A's part: 9 of the 10 units, nothing taken out (there is nothing above its floor).
    assert_eq!(pos.s.take_max_cut_at(SIDE_A, &[p], T0, u), 0, "nothing above A's floor");
    let (sg, st, tk) = part(&w, &pos, SIDE_A, 0, u, p, T0, 1_001);
    let on = pos.s.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0);
    assert!(on.end_right(KIND_POSITION_WITHDRAW, &tk, &xk(&w.a), &st.outs, held), "AS BUILT: the model takes its end");
    assert_eq!(on.wrong_point_at(KIND_POSITION_WITHDRAW, &tk, &st.stater_key, &st.outs, st.held, &[p], T0), None, "AS BUILT: B's loop at the committee's 9.05 disputes nothing");
    let live = nth(&sg, 0, st.clone(), LANDED);
    // B disputes its end all the same: answered RIGHT, WRONG refused.
    let fd = coin(&w.b, 1_002);
    let (bp, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.b), 0, w.payer(&w.b, &fd)).expect("a dispute");
    let q = nth(&ok(&w, "B disputes the part's end", &bp), 0, q, DISPUTED);
    let fc = coin(&w.c, 1_003);
    let (ba, right) = tb::bilateral_answer_withdraw(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerWithdraw"), xk(&w.c), w.payer(&w.c, &fc), None).expect("an answer");
    assert!(right, "AS BUILT: the part of a side below its line is RIGHT");
    ok(&w, "the part's end answered RIGHT", &ba);
    let fc = coin(&w.c, 1_004);
    let (forced, _) = tb::bilateral_answer_withdraw(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerWithdraw"), xk(&w.c), w.payer(&w.c, &fc), Some(false)).expect("built");
    assert!(!refused(&w, &forced).is_empty(), "WRONG of it is refused");
    // Undisputed, applied.
    let sa = apply(&w, &live, 1_005);
    let after = on.after_of(&tk, T0).expect("the position after the part");
    let cut = find(&w, &sa, &after.hash(), after.clone(), (T0 + 700) as u64);
    assert_eq!((after.a_margin, after.b_margin, after.legs[0].size), (KAS / 2, 19 * KAS + KAS / 2, SC));
    // B's liquidation at the same price, at B's next time: refused (A stands above its line on one unit).
    let tb_ = next_of(&after, SIDE_B, T0 + 100);
    assert!(after.liq(SIDE_A, &[p], tb_, after.pot()).is_err(), "AS BUILT: B's liquidation of what stays at 9.05 is refused");
    // A closes alone at its next time and is paid its 0.5 KAS.
    let ta = next_of(&after, SIDE_A, T0);
    let fa = coin(&w.a, 1_006);
    let (bc, sc, _, e2) = tb::bilateral_close(&w.lib, &cut, &w.script("KpfBiState"), SIDE_A, &[p], ta, w.payer(&w.a, &fa)).expect("A's own close of what stays");
    let sg2 = ok(&w, "A closes what stays", &bc);
    let sa2 = apply(&w, &nth(&sg2, 0, sc.clone(), (ta + 10) as u64), 1_007);
    assert_eq!(e2.pay_a, KAS / 2, "A is paid 0.5 KAS");
    assert_eq!(paid_to(&sa2, &xk(&w.a)), KAS / 2 + sc.bond, "AS BUILT: A paid its 0.5 KAS and its bond");
    println!("IR16-1: liquidated at 9.05, A is paid {} and B {} + {}; after A's part of 9 units with nothing out, A closes alone at 9.05 for {} and B for {}", el.pay_a, el.pay_b, el.fee, e2.pay_a, e2.pay_b);
}

// ---------------------------------------------------------------- IR16-2

/// IR16-2 (AS BUILT). A long 10 at 10 against B, 10 KAS each, the bond rate 10 %. A's statements stake 2 KAS (twice
/// the lesser margin); after a plain withdrawal of all above A's floor at 10 (5.5 KAS kept), 1.1 KAS. A states an honest
/// part at 10 of 9 units and takes out all above its floor on what stays (0.55 KAS kept): both asks scale to 0.5 KAS and
/// A's next statement stakes 0.2 KAS, the least, while B's 10 KAS stay. A's false close of what stays at 20 (the
/// committee's 10) is right at its end and row, wrong at its price (point 2); where nobody disputes it, it is applied and
/// A is paid the whole pot, B nothing. Break-even catch probability of that lie: 10 / 10.2 = 0.980, against 0.833 for a
/// false close before the part and 0.901 after the plain withdrawal (review T32-5's hazard, which a net reaches and the
/// tool tells and withdraws for; here by the stater's own hand, told nowhere).
#[test]
fn ir16_2_after_a_part_a_false_close_stakes_the_least_bond_against_the_other_sides_margin() {
    let w = world();
    let (n, u, p1, lie) = (10 * SC, 9 * SC, P10, px(2_000));
    let pos = pos_m(&w, n, 10 * KAS, 1_100);
    let held = pos.value as i64;
    assert_eq!(pos.s.bond_of(SIDE_A), 2 * KAS, "before: twice the lesser margin at 10 %");
    // A plain withdrawal of all above A's floor at 10.
    let most_w = pos.s.take_max_at(SIDE_A, &[p1], T0);
    let (_, tkw) = pos.s.take(SIDE_A, most_w, &[p1], T0, held).expect("a plain withdrawal");
    let after_w = pos.s.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0).after_of(&tkw, T0).expect("after it");
    assert_eq!((after_w.a_margin, after_w.bond_of(SIDE_A)), (550_000_000, 110_000_000), "a plain withdrawal keeps 5.5 KAS and a bond of 1.1 KAS");
    // The honest part.
    let amount = pos.s.take_max_cut_at(SIDE_A, &[p1], T0, u);
    assert_eq!(amount, 10 * KAS - 55_000_000, "all above A's floor on one unit at 10 (0.55 KAS)");
    let (sg, st, tk) = part(&w, &pos, SIDE_A, amount, u, p1, T0, 1_101);
    let sa = apply(&w, &nth(&sg, 0, st.clone(), LANDED), 1_102);
    let on = pos.s.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0);
    let after = on.after_of(&tk, T0).expect("the position after the part");
    let cut = find(&w, &sa, &after.hash(), after.clone(), (T0 + 700) as u64);
    assert_eq!((after.a_margin, after.b_margin), (55_000_000, 10 * KAS));
    assert_eq!((after.a_counter_margin, after.b_counter_margin), (KAS / 2, KAS / 2), "both asks scaled to 1/10");
    assert_eq!(after.bond_of(SIDE_A), 20_000_000, "AS BUILT: A's next statement stakes the least bond, 0.2 KAS");
    // A's false close of what stays at 20, at its next time.
    let t2 = next_of(&after, SIDE_A, T0);
    let fa = coin(&w.a, 1_103);
    let (bc, scl, tkc, e) = tb::bilateral_close(&w.lib, &cut, &w.script("KpfBiState"), SIDE_A, &[lie], t2, w.payer(&w.a, &fa)).expect("A's false close");
    assert_eq!(scl.bond, 20_000_000, "it stakes 0.2 KAS");
    assert_eq!((e.pay_a, e.pay_b), (after.pot(), 0), "at 20 A's due is the whole pot");
    let sg2 = ok(&w, "A's false close stated", &bc);
    // A right loop of B's at the committee's 10 calls its price wrong (point 2)...
    let on2 = after.bound(KIND_POSITION_CLOSE, SIDE_A, t2);
    assert_eq!(on2.wrong_point_at(KIND_POSITION_CLOSE, &tkc, &scl.stater_key, &scl.outs, scl.held, &[p1], t2), Some(2), "its price is wrong");
    // ...and where nobody disputes it, it is applied: A is paid the pot.
    let sa2 = apply(&w, &nth(&sg2, 0, scl.clone(), (t2 + 10) as u64), 1_104);
    assert_eq!(paid_to(&sa2, &xk(&w.a)), after.pot() + scl.bond, "AS BUILT: A paid the whole pot and its bond back");
    assert_eq!(paid_to(&sa2, &xk(&w.b)), 0, "B paid nothing");
    let be = |gain: i64, bond: i64| gain as f64 / (gain + bond) as f64;
    println!("IR16-2: a false close taking B's 10 KAS stakes {} (break-even {:.3}) before the part, {} after a plain withdrawal ({:.3}), {} after the part ({:.3})", pos.s.bond_of(SIDE_A), be(10 * KAS, pos.s.bond_of(SIDE_A)), after_w.bond_of(SIDE_A), be(10 * KAS, after_w.bond_of(SIDE_A)), after.bond_of(SIDE_A), be(10 * KAS, after.bond_of(SIDE_A)));
}

// ---------------------------------------------------------------- IR16-3

/// IR16-3 (AS BUILT). Section 3.4's book on the 183 form (as `a_lied_part_nets_toward_a_lied_close_never_past_it`): A
/// states the highest price at which B is not below its line on the whole leg, cuts, takes out all above its floor on
/// what stays; undisputed, B liquidates what stays at the truth (or A closes it). With one unit left A nets 4.68421043
/// KAS (the table's last row); with one base unit left its floor is a sompi and it nets 5.26315779 KAS, the gain at B's
/// line itself (break-even 0.725). Still below a lied close's 10 KAS (0.833). The part leaving one base unit is stated
/// and applied at the engine.
#[test]
fn ir16_3_the_most_a_lied_part_nets_is_with_one_base_unit_left() {
    let w = world();
    let pos = pos_m(&w, 10 * SC, 10 * KAS, 1_200);
    let x = &pos.s;
    let held = pos.value as i64;
    let bond = x.bond_of(SIDE_A);
    let on = x.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0);
    let (mut lo, mut hi) = (P10, px(1_100));
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        let last = *x.trace_at(&[mid], T0).last().unwrap();
        if on.leaves_liquidated(SIDE_A, &last) {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    let lie = lo;
    let gain = x.legs[0].gain(lie);
    let mut nets = vec![];
    for left in [SC, 1] {
        let u = 10 * SC - left;
        let amount = x.take_max_cut_at(SIDE_A, &[lie], T0, u);
        let (_, tk) = x.take_cut(SIDE_A, amount, u, &[lie], T0, held).expect("the lied part is made");
        let after = on.after_of(&tk, T0).unwrap();
        let t1 = next_of(&after, SIDE_B, T0 + 100);
        let back = match after.liq(SIDE_A, &[P10], t1, after.pot()) {
            Ok((_, _, e)) => e.pay_a,
            Err(_) => after.leave(SIDE_A, &[P10], next_of(&after, SIDE_A, T0), after.pot()).map(|v| v.2.pay_a).unwrap_or(0),
        };
        let net = amount + back - 10 * KAS;
        println!("IR16-3: {left} base unit(s) left: A takes out {amount}, back {back}; nets {net} sompi; break-even {:.3} (A's gain at B's line {gain})", net as f64 / (net + bond) as f64);
        nets.push(net);
        if left == 1 {
            let (sg, st, _) = part(&w, &pos, SIDE_A, amount, u, lie, T0, 1_201);
            let sa = apply(&w, &nth(&sg, 0, st, LANDED), 1_202);
            find(&w, &sa, &after.hash(), after.clone(), 7_200);
        }
    }
    assert_eq!(nets[0], 468_421_043, "one unit left: the table's last row");
    assert_eq!(nets[1], 526_315_779, "AS BUILT: one base unit left nets the gain at B's line less a sompi");
    assert_eq!(nets[1], gain - 1);
    assert!(nets[1] < 10 * KAS, "below a lied close");
}

// ---------------------------------------------------------------- IR16-5

/// IR16-5 (AS BUILT). With no `--amount`, the tool asks the most above the side's floor on what stays
/// (`bilateral_cmds.rs`, `state_cmd`, the part's arm). Where that is between nothing and the least payment the model
/// refuses it, though a part may take nothing out: A cuts 4 of 10 at 9.31, its due 3.1 KAS, its floor on 6 units 3.0723.
#[test]
fn ir16_5_the_tools_default_amount_below_the_least_is_refused_where_nothing_is_taken() {
    let w = world();
    let (u, p) = (4 * SC, px(931));
    let pos = pos_m(&w, 10 * SC, 10 * KAS, 1_500);
    let held = pos.value as i64;
    let most = pos.s.take_max_cut_at(SIDE_A, &[p], T0, u);
    assert_eq!(most, 2_770_000, "0.0277 KAS above A's floor on what stays");
    let e = pos.s.take_cut(SIDE_A, most, u, &[p], T0, held).expect_err("AS BUILT: the tool's default amount is refused");
    assert!(e.to_string().contains("below the least payment"), "{e}");
    assert!(pos.s.take_cut(SIDE_A, 0, u, &[p], T0, held).is_ok(), "the same part taking nothing out is made");
}

// ---------------------------------------------------------------- checked

/// Checked: a part by side B (short): A long 10 at 10 against B, 10 KAS each; at 9.80 B's due is 12 KAS, its floor on
/// the 6 units a cut of 4 leaves 5.5 % of 58.8 KAS (3.234), above A's ask of 5 scaled to 3. All above it is answered
/// RIGHT at point 0, a sompi more WRONG; the model's verdict the same; the other verdict refused each time.
#[test]
fn ir16_checked_a_part_by_side_b_at_its_floor() {
    let w = world();
    let (n, u, p) = (10 * SC, 4 * SC, px(980));
    let pos = pos_m(&w, n, 10 * KAS, 1_300);
    let held = pos.value as i64;
    let on = pos.s.bound(KIND_POSITION_WITHDRAW, SIDE_B, T0);
    let most = pos.s.take_max_cut_at(SIDE_B, &[p], T0, u);
    assert_eq!(most, 12 * KAS - 323_400_000, "B's due less its floor on what stays");
    for (k, (amt, want)) in [(most, true), (most + 1, false)].into_iter().enumerate() {
        let k = 1_310 + 10 * k as u32;
        let tk = PosWithdraw::of_cut(SIDE_B, amt, pos.s.trace_at(&[p], T0), u);
        let outs = Outs::read(&take_outs_of(&pos.s, SIDE_B, T0, &tk.said(), &xk(&w.b), held).expect("KpfBiState's outputs")).expect("entries");
        let st = Statement { position: on.hash(), dispute_period: pos.s.dispute_period, max_delay: pos.s.t.late_daa, kind: KIND_POSITION_WITHDRAW, t0: T0, arg: tk.arg(), outs, bond: pos.s.bond_of(SIDE_B), stater_key: xk(&w.b), held };
        assert!(change_refusal(&pos.s, KIND_POSITION_WITHDRAW, T0, &tk.said(), &outs.bytes(), &xk(&w.b), held).is_none());
        assert_eq!(on.end_right(KIND_POSITION_WITHDRAW, &tk, &xk(&w.b), &outs, held), want, "the model's verdict of {amt}");
        let f = coin(&w.b, k);
        let b = tb::bilateral_state(&w.lib, &pos, &w.script("KpfBiState"), &st, &tk.said(), w.payer(&w.b, &f)).expect("built");
        let live = nth(&ok(&w, "B's part at its floor, or a sompi past it", &b), 0, st, LANDED);
        let fd = coin(&w.a, k + 1);
        let (bp, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.a), 0, w.payer(&w.a, &fd)).expect("a dispute");
        let q = nth(&ok(&w, "A disputes its end", &bp), 0, q, DISPUTED);
        let fc = coin(&w.c, k + 2);
        let (ba, right) = tb::bilateral_answer_withdraw(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerWithdraw"), xk(&w.c), w.payer(&w.c, &fc), None).expect("an answer");
        assert_eq!(right, want);
        ok(&w, "B's part's end answered", &ba);
        let fc = coin(&w.c, k + 3);
        let (forced, _) = tb::bilateral_answer_withdraw(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerWithdraw"), xk(&w.c), w.payer(&w.c, &fc), Some(!want)).expect("built");
        assert!(!refused(&w, &forced).is_empty(), "the other verdict is refused");
    }
}

/// Checked: six parts in a row, of both sides, at six prices, taking nothing out (the model's `after_of`, which the tool,
/// the loop and the Indexer read). The pot is kept; each ask is at or above the exact share `ceil(c0 (n_k) / n0)` of what
/// is left and above it by one sompi a part at the most.
#[test]
fn ir16_checked_many_parts_keep_the_pot_and_the_asks_near_the_exact_share() {
    let w = world();
    let pos = pos_m(&w, 10 * SC, 10 * KAS, 1_400);
    let mut x = pos.s.clone();
    let (c0, n0) = (x.b_counter_margin as i128, x.legs[0].size as i128);
    let mut t = T0;
    for (i, u) in [123_456_789i64, 1, 2 * SC + 7, 333_333_333, 17, SC / 3].into_iter().enumerate() {
        let side = if i % 2 == 0 { SIDE_A } else { SIDE_B };
        t = next_of(&x, side, t);
        let p = px(1_000 + 3 * i as i64);
        let (_, tk) = x.take_cut(side, 0, u, &[p], t, x.pot()).expect("a part");
        let y = x.bound(KIND_POSITION_WITHDRAW, side, t).after_of(&tk, t).expect("after it");
        assert_eq!(y.pot(), x.pot(), "the pot kept");
        let nk = y.legs[0].size as i128;
        let exact = ((c0 * nk + n0 - 1) / n0) as i64;
        for c in [y.a_counter_margin, y.b_counter_margin] {
            assert!(c >= exact && c <= exact + i as i64 + 1, "part {i}: {c} against the exact share {exact}");
        }
        x = y;
        t += 100;
    }
    println!("six parts: {} units left of {}, the asks {} and {}", x.legs[0].size, n0, x.a_counter_margin, x.b_counter_margin);
}
