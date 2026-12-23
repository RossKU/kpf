//! Review A24A, the life of a statement (docs/audit/REVIEW-A24A-statements.md), at the engine: the attacks, and what
//! closes them (decisions 352 to 356 of docs/DESIGN-STAKE-CAP.md).
//!
//! - A24A-1, a stater that shields its own lie: `a24a_1_*`. An answer RIGHT waits 1,200 DAA and one WRONG nothing, so
//!   others answer the lie WRONG first; where no price of its time is had (a silence, a time without a quorum, legs
//!   nobody published), its price is disputed once more after the shield, and lapses (both forms).
//! - A24A-2, a stater that freezes its own statement again and again: `a24a_2_*`. A statement is frozen once, F burned.
//! - `edges_*`: the times and the marks, a DAA before and at each.

#![allow(dead_code)]

use std::cell::RefCell;

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_build::{self as tb, bilateral_lib_genesis, bilateral_lib_scripts};
use kpf_protocol::cite;
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::*;
use kpf_protocol::cross::{XTerms, SIDE_A};
use kpf_protocol::either::*;
use kpf_protocol::either_build::{self as eb, Behind};
use kpf_protocol::hold::{self, Frozen, W_MAX};
use kpf_protocol::oracle_build::{OBuilt, OLive, OPlan, OSigned};
use kpf_protocol::reserve::Reserve;
use kpf_protocol::state::{LONG, SHORT};
use kpf_protocol::thin::{Pointed, PosWithdraw, Statement, AGAIN_POINT, KIND_POSITION_CLOSE, KIND_POSITION_LIQUIDATE, LATE_AGAIN, P_PRICE, RIGHT_AGE};
use kpf_protocol::thin_build::{self as thb, Anchor, Cited, LibScript, Payer, ANSWER_PAY};
use kpf_protocol::tx::{p2pk_spk, Arg, KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
const P10: i64 = 1_000_000_000;
const CID: [u8; 32] = [0x5c; 32];
const OID: [u8; 32] = [0x52; 32];
const T0: i64 = 6_500;

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x5c;
    TransactionOutpoint { transaction_id: TransactionId::from_bytes(b), index: 0 }
}
fn terms() -> XTerms {
    XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 }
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
    members: [Keypair; 3],
    table: OLive<EpochTable>,
    chain: RefCell<Vec<(Hash, Hash)>>,
    n: RefCell<u32>,
}

impl W {
    fn k(&self) -> u32 {
        let mut n = self.n.borrow_mut();
        *n += 3;
        *n
    }
    fn coin(&self, who: &Keypair) -> Vec<KeyUtxo> {
        vec![KeyUtxo { outpoint: op(10_000 + self.k()), amount: 1_000 * KAS as u64, daa: 3_000, key: xk(who) }]
    }
    fn payer<'a>(&self, who: &Keypair, funds: &'a [KeyUtxo]) -> Payer<'a> {
        Payer { funds, change_to: xk(who), rate: MIN_FEE_RATE }
    }
    fn script(&self, name: &str) -> LibScript {
        kpf_protocol::split::any(&self.scripts, name).unwrap_or_else(|| panic!("{name}"))
    }
    fn tpl(&self) -> BilateralTerms {
        BilateralTerms { t: terms(), market: self.market.id(), committee: self.market.committee_id, scale: SC, price_max: self.market.p.price_max, dispute_period: 600, bond_bps: 1_000 }
    }
    fn who_of(&self, key: &[u8; 32]) -> &Keypair {
        [&self.a, &self.b, &self.c, &self.f].into_iter().find(|k| xk(k) == *key).expect("a key of the world")
    }
    fn ok(&self, what: &str, b: &OBuilt) -> OSigned {
        let sg = b.sign(&self.keys).unwrap_or_else(|e| panic!("{what}: the builder: {e}"));
        let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
        assert!(v.is_ok(), "{what}: refused at {:?}: {:?}", (0..sg.tx.inputs.len()).filter(|i| !v.input_ok(*i)).collect::<Vec<_>>(), v.errors());
        sg
    }
    fn refused(&self, what: &str, b: &OBuilt) {
        let sg = b.sign(&self.keys).unwrap_or_else(|e| panic!("{what}: the builder: {e}"));
        assert!(!kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok(), "{what}: ACCEPTED");
    }
    /// The committee's price `price` of the market at `T0`, written as a note and accepted by a chain block: its citation.
    fn cited(&self, price: i64) -> Cited {
        let (cid, market) = (self.market.committee_id, self.market.id());
        let signed: Vec<SignedPrice> = self.members.iter().map(|k| sign_price(k, &cid, &market, T0, price)).collect();
        let att = Attestation::collect(&self.table.s, &cid, &market, T0, &signed).expect("a quorum");
        let funds = self.coin(&self.f);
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
    let (a, b, c, f) = (kp(1), kp(2), kp(3), kp(9));
    let mut keys = KeySet::new();
    for k in [&a, &b, &c, &f] {
        keys.add_keypair(*k);
    }
    let market = CMarket::testnet(CID, [0xc0; 32]);
    let funds = vec![KeyUtxo { outpoint: op(1), amount: 2_000 * KAS as u64, daa: 3_000, key: xk(&f) }];
    let (g, lib) = bilateral_lib_genesis(1, 13 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = bilateral_lib_scripts(&gs.tx, 3_000);
    let members = [kp(101), kp(102), kp(103)];
    let rp = CommitteeParams::testnet();
    let mut m = EMPTY_TABLE;
    for (i, wt) in [30i64, 22, 15].iter().enumerate() {
        m[i] = Member { key: xk(&members[i]), weight: wt * KAS };
    }
    let table = OLive { s: EpochTable { members: m, total: 67 * KAS, from: 6_000, until: 9_000, quorum_bps: rp.quorum_bps, spread_bps: rp.spread_bps, pay: [0; 32] }, value: KAS as u64, id: Some(Hash::from_bytes(CID)), op: op(20), daa: 6_000 };
    W { a, b, c, f, keys, lib, scripts, market, members, table, chain: RefCell::new(vec![]), n: RefCell::new(100) }
}

fn nth<T>(sg: &OSigned, i: usize, s: T, daa: u64) -> OLive<T> {
    let o = &sg.tx.outputs[i];
    OLive { s, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: i as u32 }, daa }
}
fn paid_to(sg: &OSigned, key: &[u8; 32]) -> i64 {
    let spk = p2pk_spk(key);
    sg.tx.outputs.iter().filter(|o| o.script_public_key == spk).map(|o| o.value as i64).sum()
}
fn p183(w: &W) -> OLive<Bilateral> {
    let t = w.tpl();
    let l = BilateralOrder { tpl: t.hash(), owner: xk(&w.a), direction: LONG, left: 10 * SC, price: P10, margin: 20 * KAS, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
    let s = BilateralOrder { owner: xk(&w.b), direction: SHORT, ..l };
    let x = bilateral_match(&t, &l, 20 * KAS, &s, 20 * KAS, 10 * SC, P10).expect("the match").position;
    OLive { value: x.pot() as u64, s: x, id: Some(Hash::from_bytes(OID)), op: op(w.k()), daa: 6_000 }
}
thread_local! {
    static TERMS: RefCell<std::collections::HashMap<[u8; 32], Vec<u8>>> = RefCell::new(Default::default());
}
fn known(b: Vec<u8>) -> [u8; 32] {
    let h = blake2b(&b);
    TERMS.with(|m| m.borrow_mut().insert(h, b));
    h
}
fn shown_terms(h: &[u8; 32]) -> Vec<u8> {
    TERMS.with(|m| m.borrow().get(h).cloned()).unwrap_or_else(|| h.to_vec())
}
fn anchor(n: u32) -> Anchor {
    OLive { s: (), value: KAS as u64, id: Some(Hash::from_bytes(OID)), op: op(n), daa: 6_000 }
}
fn find<T>(w: &W, sg: &OSigned, h: &[u8; 32], s: T, daa: u64) -> OLive<T> {
    let spk = thb::hash_spk(&w.lib, h);
    let i = sg.tx.outputs.iter().position(|o| o.script_public_key == spk).expect("the object is written");
    nth(sg, i, s, daa)
}
fn p249(w: &W) -> OLive<Either> {
    let n = 10 * SC;
    let k = w.k();
    let f = w.coin(&w.a);
    let (b, r) = eb::reserve_open_bilateral(&w.lib, &anchor(k), &w.script("KpfResOpenBilateral"), terms(), w.tpl().committee, xk(&w.a), 100 * KAS, 1_000, w.payer(&w.a, &f)).expect("an opening");
    let sg = w.ok("a reserve opened", &b);
    let ra = find(w, &sg, &r.hash(), r, 6_000);
    let seed = thb::reserve_seed(&anchor(k));
    let order = |owner: &Keypair, r: Option<&OLive<Reserve>>, way: i64, margin: i64| EitherOrder { tpl: known(w.tpl().bytes()), owner: xk(owner), sid: r.map(|o| o.s.sid).unwrap_or(NONE), direction: way + TAKES_BEHIND, left: n, price: P10, margin: if r.is_some() { margin.max(BEHIND_LEAST) } else { margin }, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
    let place = |o: &EitherOrder| {
        let who = w.who_of(&o.owner);
        let f = w.coin(who);
        let b = eb::place_behind(&w.lib, &anchor(w.k()), &w.script("KpfOrderPlace"), o, &shown_terms(&o.tpl), w.payer(who, &f)).expect("a placement");
        let sg = w.ok("an order placed", &b);
        find(w, &sg, &o.hash(), *o, 6_000)
    };
    let long = place(&order(&w.b, None, 1, 20 * KAS));
    let short = place(&order(&w.a, Some(&ra), 2, 0));
    let t1 = w.scripts.iter().find(|s| s.s == "KpfResTakeLeg").cloned().expect("the take");
    let bb = Behind { reserve: &ra, seed, row: 0, take: &t1 };
    let f = w.coin(&w.f);
    let (bt, mb) = eb::match_behind(&w.lib, &w.tpl(), &long, &short, None, Some(&bb), &w.script("KpfOrderMatchBehind"), n, P10, w.payer(&w.f, &f)).expect("a match");
    let sg = w.ok("a match behind", &bt);
    find(w, &sg, &mb.m.position.hash(), mb.m.position.clone(), 6_000)
}

/// `b`, its script at input 1 told that the object is `age` old (its `ageb`), the object spent at that age.
fn at_age(b: &OBuilt, age: i64) -> OBuilt {
    let mut c = b.clone();
    let OPlan::Contract { args, .. } = &mut c.plans[1] else { panic!("input 1 is a script") };
    args[1] = Arg::V(silverscript_abi::ArtifactValue::Bytes(kpf_protocol::state::sm8(age).to_vec()));
    c.tx.inputs[0].sequence = age as u64;
    c
}
/// `b` taken a DAA too young: told so, and told its age while spent younger (`KpfObject`).
fn too_young(w: &W, what: &str, b: &OBuilt, age: i64) {
    w.refused(what, &at_age(b, age - 1));
    let mut c = b.clone();
    assert_eq!(c.tx.inputs[0].sequence, age as u64, "{what}: the builder sends the least age");
    c.tx.inputs[0].sequence = age as u64 - 1;
    w.refused(what, &c);
}

/// The point `point` of `s` disputed by `who`, landed at `daa`.
fn dispute(w: &W, s: &OLive<Statement>, who: &Keypair, point: i64, daa: u64) -> OLive<Pointed> {
    let f = w.coin(who);
    let (b, q) = tb::bilateral_point(&w.lib, s, &w.script("KpfStmtDisputePoint"), xk(who), point, w.payer(who, &f)).expect("the dispute");
    nth(&w.ok("a dispute", &b), 0, q, daa)
}
/// A dispute of `s` at `point`, refused by the script.
fn no_dispute(w: &W, s: &OLive<Statement>, who: &Keypair, point: i64) {
    let f = w.coin(who);
    let (b, _) = thb::point_dispute_as(&w.lib, s, &w.script("KpfStmtDisputePoint"), xk(who), point, &[], w.payer(who, &f)).expect("the dispute");
    w.refused("a dispute refused", &b);
}
/// The answer of row 1 (point 1) of `q`, by `who`: the transaction and its verdict.
fn row_answer(w: &W, q: &OLive<Pointed>, tk: &PosWithdraw, leg: &kpf_protocol::cross::XLeg, who: &Keypair) -> (OBuilt, bool) {
    let f = w.coin(who);
    tb::bilateral_answer_row(&w.lib, q, tk, 1, &[0; 32], leg, &w.script("KpfStmtAnswerRow"), xk(who), w.payer(who, &f), None).expect("the row's answer")
}

/// The stater's shield: it disputes point 1 (its row, right by arithmetic whatever its price) two DAA after its statement
/// lands and answers it RIGHT. Two DAA later, as it was found, and at every age below 1,200, the script refuses it; at
/// 1,200 the statement stands again, one mark on it: no price note answered.
fn shield(w: &W, s: &OLive<Statement>, tk: &PosWithdraw, leg: &kpf_protocol::cross::XLeg, who: &Keypair) -> (OLive<Pointed>, OLive<Statement>) {
    let q = dispute(w, s, who, 1, s.daa + 2);
    let (b, right) = row_answer(w, &q, tk, leg, who);
    assert!(right, "the row is right at the price stated, whatever the price is");
    w.refused("the shield answered two DAA after it", &at_age(&b, 2));
    too_young(w, "the shield answered before RIGHT_AGE", &b, RIGHT_AGE);
    let daa = q.daa + RIGHT_AGE as u64;
    let again = nth(&w.ok("the shield answered at RIGHT_AGE", &b), 0, q.s.stood(false), daa);
    assert!(again.s.price_open() && !again.s.may_freeze());
    (q, again)
}

/// The lie `s` answered WRONG at its price (point 2) by the committee's note of 10, within the dispute `q` of another
/// point, a DAA old: the position again, `by` paid half the liar's bond.
fn wrong_at_once(w: &W, q: &OLive<Pointed>, by: &Keypair, b: OBuilt, right: bool, what: &str) {
    assert!(!right);
    let st = q.s.st;
    let sg = w.ok(what, &at_age(&b, 1));
    assert_eq!(sg.tx.outputs[0].script_public_key, thb::hash_spk(&w.lib, &st.position), "{what}: the position again");
    assert!(paid_to(&sg, &xk(by)) >= st.bond / 2, "{what}: half the liar's bond");
}

/// The silence: nobody has a price of the lie's time. The shield stands the lie again; its other side disputes its price
/// (point 2 alone), which nobody answers: at 1,800 it lapses, the position holding what it held, both bonds back, and
/// the shield's kept bond in the copy, not in the pot.
fn lapses_after_the_shield(w: &W, again: &OLive<Statement>, victim: &Keypair) {
    for point in [0, 1, 3, 4, 6] {
        no_dispute(w, again, victim, point);
    }
    let q = dispute(w, again, victim, AGAIN_POINT, again.daa + 500);
    let st = q.s.st;
    let kept = again.value as i64 - st.held - st.bond;
    assert_eq!(kept, st.bond - ANSWER_PAY);
    let f = w.coin(&w.f);
    let b = thb::point_lapse(&w.lib, &q, &w.script("KpfStmtDisputePoint"), w.payer(&w.f, &f)).expect("the lapse");
    too_young(w, "the lapse before P_PRICE", &b, P_PRICE);
    let sg = w.ok("the lie's price lapsed", &b);
    assert_eq!((sg.tx.outputs[0].script_public_key.clone(), sg.tx.outputs[0].value as i64), (thb::hash_spk(&w.lib, &st.position), st.held), "the position, holding what it held");
    assert_eq!(paid_to(&sg, &xk(victim)), st.bond, "the disputer's bond back");
    let copy = sg.entries[1].amount as i64;
    assert_eq!(sg.tx.outputs[1].value as i64, copy + kpf_protocol::thin::ORACLE_FEE + kept, "the kept bond in the copy");
    let mut forged = b.clone();
    forged.tx.outputs[1].value -= 1;
    w.refused("a sompi of the kept bond left out of the copy", &forged);
}

/// A24A-1, both margins in the position: A, long 10 at 10 with 20 KAS against B's 20, states a close at 11.95 while the
/// price is 10, and shields it. It took B's 19.5 KAS. Now B answers it WRONG at its price within the shield's own dispute;
/// or, with no note of that time, disputes its price once the shield is answered, and it lapses.
#[test]
fn a24a_1_a_lie_shielded_at_once_takes_nothing() {
    let w = world();
    let pos = p183(&w);
    let lie = 1_195_000_000;
    let (st, tk, end) = pos.s.leave(SIDE_A, &[lie], T0, pos.value as i64).expect("A's close at the lie");
    assert_eq!((end.pay_a, end.pay_b), (3_950_000_000, 50_000_000), "what the lie would take");
    let f = w.coin(&w.a);
    let b = tb::bilateral_state(&w.lib, &pos, &w.script("KpfBiState"), &st, &tk.said(), w.payer(&w.a, &f)).expect("a statement");
    let s = nth(&w.ok("A's close at the lie", &b), 0, st, T0 as u64 + 10);
    let (q, again) = shield(&w, &s, &tk, &pos.s.legs[0], &w.a);
    let on = pos.s.bound(KIND_POSITION_CLOSE, SIDE_A, T0);
    let cited = w.cited(P10);
    let f = w.coin(&w.b);
    let (b, right) = tb::bilateral_answer_price_at(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerPrice"), (&w.script("KpfPriceCite"), &cited), 2, xk(&w.b), w.payer(&w.b, &f), None).expect("B's answer");
    wrong_at_once(&w, &q, &w.b, b, right, "the lie answered WRONG within the shield");
    lapses_after_the_shield(&w, &again, &w.b);
    // And after the shield, by the note, within the second dispute.
    let q2 = dispute(&w, &again, &w.b, AGAIN_POINT, again.daa + 5);
    let f = w.coin(&w.b);
    let (b, right) = tb::bilateral_answer_price(&w.lib, &q2, &on, &tk, &w.script("KpfBiAnswerPrice"), (&w.script("KpfPriceCite"), &cited), xk(&w.b), w.payer(&w.b, &f), None).expect("B's answer");
    wrong_at_once(&w, &q2, &w.b, b, right, "the lie answered WRONG within the second dispute");
}

/// A24A-1, a liquidation of a side that stands: B states that A, with 20 KAS on 100 of notional, is below its line at a
/// price of 8, and shields it. It took A's whole margin.
#[test]
fn a24a_1_a_side_that_stands_is_not_liquidated_by_a_shielded_lie() {
    let w = world();
    let pos = p183(&w);
    let (st, tk, _) = pos.s.liq(SIDE_A, &[800_000_000], T0, pos.value as i64).expect("B's liquidation at the lie");
    assert_eq!(st.kind, KIND_POSITION_LIQUIDATE);
    let f = w.coin(&w.b);
    let b = tb::bilateral_state(&w.lib, &pos, &w.script("KpfBiState"), &st, &tk.said(), w.payer(&w.b, &f)).expect("a statement");
    let s = nth(&w.ok("B liquidates A at the lie", &b), 0, st, T0 as u64 + 10);
    let (q, again) = shield(&w, &s, &tk, &pos.s.legs[0], &w.b);
    let on = pos.s.bound(KIND_POSITION_LIQUIDATE, SIDE_A, T0);
    let cited = w.cited(P10);
    let f = w.coin(&w.a);
    let (b, right) = tb::bilateral_answer_price_at(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerPrice"), (&w.script("KpfPriceCite"), &cited), 2, xk(&w.a), w.payer(&w.a, &f), None).expect("A's answer");
    wrong_at_once(&w, &q, &w.a, b, right, "the liquidation answered WRONG within the shield");
    lapses_after_the_shield(&w, &again, &w.a);
}

/// A24A-1, a side behind a reserve: B in the position closes at the lie, whose note asked A's reserve 19 KAS for a bond of
/// 3.8.
#[test]
fn a24a_1_a_shielded_lie_asks_no_reserve() {
    let w = world();
    let pos = p249(&w);
    let lie = 1_190_000_000;
    let script = w.script(pos.s.named("KpfBiStateBehind"));
    let f = w.coin(&w.b);
    let (b, st, tk, end) = eb::end_behind_at(&w.lib, &pos, &script, KIND_POSITION_CLOSE, SIDE_A, &[lie], T0, w.payer(&w.b, &f)).expect("B's close at the lie");
    assert_eq!((end.note.asked, st.bond), (19 * KAS, 380_000_000), "what the lie would ask, and its bond");
    let s = nth(&w.ok("B's close at the lie", &b), 0, st, T0 as u64 + 10);
    let (q, again) = shield(&w, &s, &tk, &pos.s.x.legs[0], &w.b);
    let on = pos.s.bound(KIND_POSITION_CLOSE, SIDE_A, T0);
    let cited = w.cited(P10);
    let name = eb::price_twin_of(&on, 0);
    let f = w.coin(&w.a);
    let (b, right) = eb::answer_price_behind_at(&w.lib, &q, &on, &tk, &w.script(name), (&w.script("KpfPriceCite"), &cited), 2, xk(&w.a), w.payer(&w.a, &f), None).expect("A's answer");
    wrong_at_once(&w, &q, &w.a, b, right, "the lie answered WRONG within the shield");
    lapses_after_the_shield(&w, &again, &w.a);
}

/// A24A-2: A states a true withdrawal of 0.1 KAS, shields it, and freezes it with F of its own. After the shield alone the
/// freeze is refused: its price is open. B disputes the price, the committee's note answers it RIGHT, no sooner than 1,200
/// DAA; frozen then, it thaws once, thirty days later, F burned, and is frozen by nobody again: it is applied a dispute
/// period after.
#[test]
fn a24a_2_a_stater_holds_the_position_once_and_burns_its_bond() {
    let w = world();
    let pos = p183(&w);
    let (st, tk) = pos.s.take(SIDE_A, KAS / 10, &[P10], T0, pos.value as i64).expect("A's withdrawal");
    let f = w.coin(&w.a);
    let b = tb::bilateral_state(&w.lib, &pos, &w.script("KpfBiState"), &st, &tk.said(), w.payer(&w.a, &f)).expect("a statement");
    let s = nth(&w.ok("A withdraws 0.1 KAS", &b), 0, st, T0 as u64 + 10);
    let (_, again) = shield(&w, &s, &tk, &pos.s.legs[0], &w.a);
    let hold_script = w.script("KpfStmtHold");
    let freeze = |o: &OLive<Statement>| {
        let f = w.coin(&w.a);
        hold::freeze_as(&w.lib, o, &hold_script, xk(&w.a), st.bond, w.payer(&w.a, &f)).expect("the freeze")
    };
    let f = w.coin(&w.a);
    assert!(hold::freeze_tx(&w.lib, &again, &hold_script, xk(&w.a), st.bond, w.payer(&w.a, &f)).is_err());
    w.refused("frozen while its price is open", &freeze(&again).0);
    // Its price, answered RIGHT by the committee.
    let q = dispute(&w, &again, &w.b, AGAIN_POINT, again.daa + 100);
    let on = pos.s.bound(st.kind, SIDE_A, T0);
    let cited = w.cited(P10);
    let f = w.coin(&w.a);
    let (b, right) = tb::bilateral_answer_price(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerPrice"), (&w.script("KpfPriceCite"), &cited), xk(&w.a), w.payer(&w.a, &f), None).expect("the answer");
    assert!(right);
    too_young(&w, "the price answered RIGHT before RIGHT_AGE", &b, RIGHT_AGE);
    let stood = nth(&w.ok("the price answered RIGHT", &b), 0, q.s.stood(true), q.daa + RIGHT_AGE as u64);
    assert!(stood.s.may_freeze() && !stood.s.price_open());
    assert_eq!(stood.s.max_delay, 100 + 3 * LATE_AGAIN);
    for point in [0, 1, 2] {
        no_dispute(&w, &stood, &w.b, point);
    }
    // Frozen, thawed, applied.
    let (b, fr) = freeze(&stood);
    let sg = w.ok("A freezes its own statement", &b);
    let frozen: OLive<Frozen> = nth(&sg, 0, fr, stood.daa + 2);
    let f = w.coin(&w.f);
    let b = hold::thaw_tx(&w.lib, &frozen, &hold_script, w.payer(&w.f, &f)).expect("the thaw");
    too_young(&w, "thawed sooner than thirty days", &b, W_MAX);
    let sg = w.ok("thawed after thirty days", &b);
    let burnt: i64 = sg.tx.outputs.iter().filter(|o| o.script_public_key == kpf_protocol::lock::burn_spk()).map(|o| o.value as i64).sum();
    assert_eq!((paid_to(&sg, &xk(&w.a)), burnt), (0, st.bond), "F burned, nothing to A");
    let mut forged = b.clone();
    let last = forged.tx.outputs.len() - 1;
    assert!(forged.tx.outputs[last].script_public_key == kpf_protocol::lock::burn_spk());
    forged.tx.outputs[last].script_public_key = p2pk_spk(&xk(&w.a));
    w.refused("F paid to the stater", &forged);
    let mut forged = b.clone();
    forged.tx.outputs[last].value -= 1;
    w.refused("a sompi of F not burned", &forged);
    let thawed = nth(&sg, 0, stood.s.thawed(), frozen.daa + W_MAX as u64);
    let f = w.coin(&w.a);
    assert!(hold::freeze_tx(&w.lib, &thawed, &hold_script, xk(&w.a), st.bond, w.payer(&w.a, &f)).is_err());
    w.refused("frozen a second time", &freeze(&thawed).0);
    for point in [0, 1, 2] {
        no_dispute(&w, &thawed, &w.b, point);
    }
    let f = w.coin(&w.b);
    let b = thb::stated_apply(&w.lib, &thawed, &w.script("KpfStmtApply"), w.payer(&w.b, &f)).expect("the apply");
    too_young(&w, "applied before a dispute period", &b, 600);
    let sg = w.ok("applied", &b);
    // (Two disputes answered RIGHT kept two bonds less two payments; A has its bond, a quarter of one and its 0.1 KAS.)
    assert_eq!(thawed.value as i64 - st.held - st.bond, 2 * (st.bond - ANSWER_PAY));
    assert_eq!(paid_to(&sg, &xk(&w.a)), KAS / 10 + st.bond + st.bond / 4);
}

/// The lapse is one time for every point; an answer WRONG waits nothing; a RIGHT one waits at the end too.
#[test]
fn edges_every_point_waits_alike() {
    let w = world();
    let pos = p183(&w);
    let (st, tk) = pos.s.take(SIDE_A, KAS, &[P10], T0, pos.value as i64).expect("A's withdrawal");
    let on = pos.s.bound(st.kind, SIDE_A, T0);
    let f = w.coin(&w.a);
    let b = tb::bilateral_state(&w.lib, &pos, &w.script("KpfBiState"), &st, &tk.said(), w.payer(&w.a, &f)).expect("a statement");
    let s = nth(&w.ok("A withdraws", &b), 0, st, T0 as u64 + 10);
    // At the last time to dispute: the lapse still comes before the stater's own next time.
    for point in [0, 1, 2, 3, 40] {
        let q = dispute(&w, &s, &w.b, point, st.last_dispute() as u64);
        let f = w.coin(&w.f);
        let b = thb::point_lapse(&w.lib, &q, &w.script("KpfStmtDisputePoint"), w.payer(&w.f, &f)).expect("the lapse");
        too_young(&w, "a lapse before P_PRICE", &b, P_PRICE);
        w.ok("the lapse at P_PRICE", &b);
        assert!((q.daa as i64) + P_PRICE < pos.s.next_time(T0).unwrap());
        assert!(RIGHT_AGE + st.dispute_period <= P_PRICE, "an answer RIGHT has a dispute period to land");
    }
    // The end, RIGHT.
    let q = dispute(&w, &s, &w.b, 0, s.daa + 5);
    let f = w.coin(&w.a);
    let (b, right) = tb::bilateral_answer_withdraw(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerWithdraw"), xk(&w.a), w.payer(&w.a, &f), None).expect("the end's answer");
    assert!(right);
    too_young(&w, "the end answered RIGHT before RIGHT_AGE", &b, RIGHT_AGE);
    w.ok("the end answered RIGHT", &b);
    // A late dispute dismissed stands it again with two marks: nobody disputes it, anyone may freeze it once.
    let late = OLive { daa: st.last_dispute() as u64 + 1, ..q.clone() };
    let f = w.coin(&w.f);
    let b = thb::point_dismiss(&w.lib, &late, &w.script("KpfStmtDisputePoint"), xk(&w.f), w.payer(&w.f, &f)).expect("the dismiss");
    let stood = nth(&w.ok("dismissed", &b), 0, st.marked(2), late.daa + 1);
    no_dispute(&w, &stood, &w.b, 2);
    let f = w.coin(&w.b);
    let (b, _) = hold::freeze_tx(&w.lib, &stood, &w.script("KpfStmtHold"), xk(&w.b), st.bond, w.payer(&w.b, &f)).expect("the freeze");
    w.ok("frozen", &b);
}

/// Every answer that writes a statement standing again asks the age of the dispute, and none another number.
#[test]
fn edges_every_answer_waits() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../contracts");
    let mut n = 0;
    for f in std::fs::read_dir(dir).expect("contracts").flatten() {
        let name = f.file_name().to_string_lossy().to_string();
        let live = name == "KpfStmtAnswerRow.sil" || (name.starts_with("KpfBiAnswer") && name != "KpfBiAnswerNoPrice.sil" && name.ends_with(".sil"));
        if !live {
            continue;
        }
        n += 1;
        let s = std::fs::read_to_string(f.path()).expect("a script");
        assert!(s.contains(&format!("int constant RIGHT_AGE = {RIGHT_AGE};")), "{name}");
        assert_eq!(s.matches("int(ageb) >= ").count(), 1, "{name}");
        assert!(s.contains("require(int(ageb) >= verdict * RIGHT_AGE);"), "{name}");
        let price = name.starts_with("KpfBiAnswerPrice") && name != "KpfBiAnswerPriceToken.sil";
        assert_eq!(s.contains("maxDelay + LATE_AGAIN + LATE_AGAIN"), price, "{name}: two marks by a price note alone");
    }
    assert_eq!(n, 23);
}
