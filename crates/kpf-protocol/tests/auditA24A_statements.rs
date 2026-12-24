//! Review A24A, the life of a statement (docs/audit/REVIEW-A24A-statements.md), at the engine: the attacks, and what
//! closes them (decisions 352 to 356 of docs/DESIGN-STAKE-CAP.md).
//!
//! - A24A-1, a stater that shields its own lie: `a24a_1_*`. An answer RIGHT waits 1,200 DAA and one WRONG nothing, so
//!   others answer the lie WRONG first; where no price of its time is had (a silence, a time without a quorum, legs
//!   nobody published), its price is disputed once more after the shield, and lapses (both forms).
//! - A24A-2, a stater that freezes its own statement again and again: `a24a_2_*`. A statement is frozen once, F burned.
//! - `a24a_1_one_price_silent_*`: a price whose source is silent stays open whatever other price is answered, on every
//!   form that has two (decision 364).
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
use kpf_protocol::thin::{Pointed, PosWithdraw, Statement, KIND_POSITION_CLOSE, KIND_POSITION_LIQUIDATE, LATE_AGAIN, P_PRICE, RIGHT_AGE};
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
        // (A24C-F5: whatever pays at an output counted from the last refuses a stranger's input, the second disputes' too.)
        b.refused_beside_a_stranger(&self.keys).unwrap_or_else(|e| panic!("{what}: {e}"));
        sg
    }
    fn refused(&self, what: &str, b: &OBuilt) {
        let sg = b.sign(&self.keys).unwrap_or_else(|e| panic!("{what}: the builder: {e}"));
        assert!(!kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok(), "{what}: ACCEPTED");
    }
    /// The committee's price `price` of the market at `T0`, written as a note and accepted by a chain block: its citation.
    fn cited(&self, price: i64) -> Cited {
        self.cited_of(self.market.id(), price)
    }
    /// The same of the market `market`.
    fn cited_of(&self, market: [u8; 32], price: i64) -> Cited {
        let cid = self.market.committee_id;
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

thread_local! {
    static WORDS: RefCell<std::collections::HashMap<[u8; 32], Vec<u8>>> = RefCell::new(Default::default());
}
/// The words of a statement kept, so that a dispute of it once it stands again shows them.
fn keep_words(tk: &PosWithdraw) {
    WORDS.with(|m| m.borrow_mut().insert(blake2b(&tk.said()), tk.said()));
}
fn words_of(st: &Statement) -> Option<Vec<u8>> {
    WORDS.with(|m| m.borrow().get(&st.arg).cloned())
}

/// The point `point` of `s` disputed by `who`, landed at `daa`.
fn dispute(w: &W, s: &OLive<Statement>, who: &Keypair, point: i64, daa: u64) -> OLive<Pointed> {
    let f = w.coin(who);
    let (b, q) = thb::point_dispute_said(&w.lib, s, words_of(&s.s).as_deref(), &w.script("KpfStmtDisputePoint"), xk(who), point, &[], w.payer(who, &f)).expect("the dispute");
    nth(&w.ok("a dispute", &b), 0, q, daa)
}
/// A dispute of `s` at `point`, refused by the script.
fn no_dispute(w: &W, s: &OLive<Statement>, who: &Keypair, point: i64) {
    let f = w.coin(who);
    let (b, _) = thb::point_dispute_as(&w.lib, s, words_of(&s.s).as_deref(), &w.script("KpfStmtDisputePoint"), xk(who), point, &[], w.payer(who, &f)).expect("the dispute");
    w.refused("a dispute refused", &b);
}
/// The answer of row 1 (point 1) of `q`, by `who`: the transaction and its verdict.
fn row_answer(w: &W, q: &OLive<Pointed>, tk: &PosWithdraw, leg: &kpf_protocol::cross::XLeg, who: &Keypair) -> (OBuilt, bool) {
    let f = w.coin(who);
    tb::bilateral_answer_row(&w.lib, q, tk, 1, &[0; 32], leg, &w.script("KpfStmtAnswerRow"), xk(who), w.payer(who, &f), None).expect("the row's answer")
}

/// The stater's shield: it disputes point 1 (its row, right by arithmetic whatever its price) two DAA after its statement
/// lands and answers it RIGHT. Two DAA later, as it was found, and at every age below 1,200, the script refuses it; at
/// 1,200 the statement stands again, the mark of no price on it.
fn shield(w: &W, s: &OLive<Statement>, tk: &PosWithdraw, leg: &kpf_protocol::cross::XLeg, who: &Keypair) -> (OLive<Pointed>, OLive<Statement>) {
    keep_words(tk);
    let q = dispute(w, s, who, 1, s.daa + 2);
    let (b, right) = row_answer(w, &q, tk, leg, who);
    assert!(right, "the row is right at the price stated, whatever the price is");
    w.refused("the shield answered two DAA after it", &at_age(&b, 2));
    too_young(w, "the shield answered before RIGHT_AGE", &b, RIGHT_AGE);
    let daa = q.daa + RIGHT_AGE as u64;
    let again = nth(&w.ok("the shield answered at RIGHT_AGE", &b), 0, q.s.stood(), daa);
    assert_eq!(again.s.marks(), 1);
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
/// (point 2; no row or end), which nobody answers: at 1,800 it lapses, the position holding what it held, both bonds back, and
/// the shield's kept bond in the copy, not in the pot.
fn lapses_after_the_shield(w: &W, again: &OLive<Statement>, victim: &Keypair) {
    for point in [0, 1, 3, 4, 5, 12, 14, 40] {
        no_dispute(w, again, victim, point);
    }
    // (Its words not shown, or others': refused.)
    let f = w.coin(victim);
    let (b, _) = thb::point_dispute_as(&w.lib, again, None, &w.script("KpfStmtDisputePoint"), xk(victim), 2, &[], w.payer(victim, &f)).expect("the dispute");
    w.refused("the words not shown", &b);
    let mut longer = words_of(&again.s).expect("its words");
    longer.extend([0; 112]);
    let (b, _) = thb::point_dispute_as(&w.lib, again, Some(&longer), &w.script("KpfStmtDisputePoint"), xk(victim), 4, &[], w.payer(victim, &f)).expect("the dispute");
    w.refused("other words", &b);
    let q = dispute(w, again, victim, 2, again.daa + 500);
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
    let q2 = dispute(&w, &again, &w.b, 2, again.daa + 5);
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

/// A24A-2: A states a true withdrawal of 0.1 KAS, shields it, and freezes it with F of its own. No freeze lands before
/// half a dispute period (decision 365). B disputes the price, the committee's note answers it RIGHT, no sooner than 1,200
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
    let b = freeze(&again).0;
    too_young(&w, "frozen before half a dispute period", &b, 300);
    w.ok("frozen after it", &b);
    let fresh = freeze(&s).0;
    w.refused("a fresh statement frozen", &fresh);
    // Its price, answered RIGHT by the committee.
    let q = dispute(&w, &again, &w.b, 2, again.daa + 100);
    let on = pos.s.bound(st.kind, SIDE_A, T0);
    let cited = w.cited(P10);
    let f = w.coin(&w.a);
    let (b, right) = tb::bilateral_answer_price(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerPrice"), (&w.script("KpfPriceCite"), &cited), xk(&w.a), w.payer(&w.a, &f), None).expect("the answer");
    assert!(right);
    too_young(&w, "the price answered RIGHT before RIGHT_AGE", &b, RIGHT_AGE);
    let stood = nth(&w.ok("the price answered RIGHT", &b), 0, q.s.stood(), q.daa + RIGHT_AGE as u64);
    assert!(stood.s.may_freeze());
    assert_eq!(stood.s.max_delay, 100 + 3 * LATE_AGAIN);
    for point in [0, 1, 2] {
        no_dispute(&w, &stood, &w.b, point);
    }
    // Frozen, thawed, applied.
    let (b, fr) = freeze(&stood);
    let sg = w.ok("A freezes its own statement", &b);
    let frozen: OLive<Frozen> = nth(&sg, 0, fr, stood.daa + 300);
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
    // A late dispute dismissed stands it again with every mark of a dispute: nobody disputes it, anyone may freeze it once.
    // (Of a point and of a price, whose own marks differ.)
    let late = OLive { daa: st.last_dispute() as u64 + 1, ..q.clone() };
    let f = w.coin(&w.f);
    let b = thb::point_dismiss(&w.lib, &late, &w.script("KpfStmtDisputePoint"), xk(&w.f), w.payer(&w.f, &f)).expect("the dismiss");
    let stood = nth(&w.ok("dismissed", &b), 0, late.s.dismissed(), late.daa + 1);
    assert_eq!(stood.s.marks(), 127);
    for point in [0, 1, 2, 4, 12, 14] {
        no_dispute(&w, &stood, &w.b, point);
    }
    let q2 = dispute(&w, &s, &w.b, 2, st.last_dispute() as u64);
    let f = w.coin(&w.f);
    let b = thb::point_dismiss(&w.lib, &OLive { daa: q2.daa + 1, ..q2.clone() }, &w.script("KpfStmtDisputePoint"), xk(&w.f), w.payer(&w.f, &f)).expect("the dismiss");
    let sg = w.ok("a late dispute of a price dismissed", &b);
    assert_eq!(sg.tx.outputs[0].script_public_key, thb::hash_spk(&w.lib, &stood.s.hash()), "the same statement");
    let f = w.coin(&w.f);
    let mut soon = thb::point_dismiss(&w.lib, &OLive { daa: q2.daa + 1, ..q2.clone() }, &w.script("KpfStmtDisputePoint"), xk(&w.f), w.payer(&w.f, &f)).expect("the dismiss");
    soon.entries[0].block_daa_score = q2.daa;
    w.refused("a dispute in time dismissed", &soon);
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
        assert!(!s.contains("499999999999"), "{name}: the dispute sets the mark, and no answer another (decision 364)");
    }
    assert_eq!(n, 23);
}

// ---------------------------------------------------------------- one price spoken of, one not (decision 364)

/// A second market of the same committee.
const M2: [u8; 32] = [0xd2; 32];
const M3: [u8; 32] = [0xd3; 32];

/// The attack: `s` lies at the price point `silent`, whose market nobody priced at its time, and is right at each of
/// `spoken`, which the committee priced. Its stater disputes each of those itself and answers it RIGHT by the note
/// (`answer`), each as the one before is answered. Before decision 364 the statement was then final. Now, after each, the
/// silent price is disputed by the other side; nobody answers it, and at 1,800 DAA it lapses: the position holding what it
/// held, both bonds back.
fn one_price_silent(w: &W, what: &str, s: &OLive<Statement>, (liar, victim): (&Keypair, &Keypair), spoken: &[i64], silent: i64, answer: &dyn Fn(&OLive<Pointed>, i64) -> (OBuilt, bool)) {
    let mut at = s.clone();
    for (i, point) in spoken.iter().enumerate() {
        let q = dispute(w, &at, liar, *point, at.daa + 2);
        let (b, right) = answer(&q, *point);
        assert!(right, "{what}: the price spoken of is right");
        too_young(w, what, &b, RIGHT_AGE);
        at = nth(&w.ok(&format!("{what}: point {point} answered RIGHT"), &b), 0, q.s.stood(), q.daa + RIGHT_AGE as u64);
        // No point answered twice, no row, no end, and nobody closes the price by a freeze first.
        for p in spoken[..=i].iter().copied().chain([0, 1, silent - 1]) {
            no_dispute(w, &at, liar, p);
        }
        let f = w.coin(liar);
        let (b, _) = hold::freeze_as(&w.lib, &at, &w.script("KpfStmtHold"), xk(liar), s.s.bond, w.payer(liar, &f)).expect("the freeze");
        too_young(w, &format!("{what}: frozen before half a dispute period"), &b, 300);
        let q = dispute(w, &at, victim, silent, at.daa + 299);
        let f = w.coin(&w.f);
        let b = thb::point_lapse(&w.lib, &q, &w.script("KpfStmtDisputePoint"), w.payer(&w.f, &f)).expect("the lapse");
        too_young(w, what, &b, P_PRICE);
        let sg = w.ok(&format!("{what}: the silent price lapses"), &b);
        assert_eq!((sg.tx.outputs[0].script_public_key.clone(), sg.tx.outputs[0].value as i64), (thb::hash_spk(&w.lib, &s.s.position), s.s.held), "{what}: the position again");
        assert_eq!(paid_to(&sg, &xk(victim)), s.s.bond, "{what}: the disputer's bond back");
    }
}
/// A statement of the model's as it stands on chain, 10 DAA after its time.
fn on_chain(w: &W, st: Statement) -> OLive<Statement> {
    OLive { value: (st.held + st.bond) as u64, s: st, id: Some(Hash::from_bytes(OID)), op: op(w.k()), daa: T0 as u64 + 10 }
}
/// `x` with a leg of `units` at 10 more for each market given, its fee (sompi a unit a day) where not nothing.
fn with_legs(x: &Bilateral, more: &[([u8; 32], i64)]) -> Bilateral {
    let mut x = x.clone();
    for (market, fee) in more {
        x.legs.push(kpf_protocol::cross::XLeg { market: *market, ..x.legs[0] });
        x.count += 1;
        if *fee != 0 {
            x.fees.resize(x.legs.len(), None);
            *x.fees.last_mut().expect("a leg") = Some(HoldingFee { fee: *fee, from: 6_000 });
        }
    }
    if x.count % (2 * MARK) < MARK {
        x.count += MARK;
    }
    if !x.fees.is_empty() {
        x.fees.resize(x.legs.len(), None);
        x.count += 2 * MARK;
    }
    x
}

/// Both margins in the position: two markets, the second silent, then the first; three, two of them spoken of; and the
/// silent one a leg with a holding fee, or the spoken one.
#[test]
fn a24a_1_one_price_silent_of_both_margins() {
    let w = world();
    let lie = 1_150_000_000;
    let m1 = w.market.id();
    let one = p183(&w).s;
    let note = |m: [u8; 32]| w.cited_of(m, P10);
    let cases: [(&str, Vec<([u8; 32], i64)>, i64); 5] = [("the second silent", vec![(M2, 0)], 2), ("the first silent", vec![(M2, 0)], 1), ("three markets, the third silent", vec![(M2, 0), (M3, 0)], 3), ("a fee leg silent", vec![(M2, 10_000)], 2), ("a fee leg spoken of", vec![(M2, 10_000)], 1)];
    for (what, more, silent) in cases {
        let x = with_legs(&one, &more);
        x.check().expect("a position of these legs");
        let pos = OLive { value: x.pot() as u64, s: x, id: Some(Hash::from_bytes(OID)), op: op(w.k()), daa: 6_000 };
        let prices: Vec<i64> = (1..=pos.s.legs.len() as i64).map(|i| if i == silent { lie } else { P10 }).collect();
        let (st, tk, _) = pos.s.leave(SIDE_A, &prices, T0, pos.value as i64).expect("A's close at the lie");
        let f = w.coin(&w.a);
        let b = tb::bilateral_state(&w.lib, &pos, &w.script("KpfBiState"), &st, &tk.said(), w.payer(&w.a, &f)).expect("a statement");
        let s = nth(&w.ok(what, &b), 0, st, T0 as u64 + 10);
        keep_words(&tk);
        let on = pos.s.bound(KIND_POSITION_CLOSE, SIDE_A, T0);
        let spoken: Vec<i64> = (1..=prices.len() as i64).filter(|i| *i != silent).map(|i| 2 * i).collect();
        one_price_silent(&w, what, &s, (&w.a, &w.b), &spoken, 2 * silent, &|q, at| {
            let i = (at / 2 - 1) as usize;
            let c = note(if i == 0 { m1 } else { more[i - 1].0 });
            let name = if on.fee_of(i).is_some() { "KpfBiAnswerPriceHoldingFee" } else { "KpfBiAnswerPrice" };
            let f = w.coin(&w.a);
            tb::bilateral_answer_price_at(&w.lib, q, &on, &tk, &w.script(name), (&w.script("KpfPriceCite"), &c), at, xk(&w.a), w.payer(&w.a, &f), None).expect("the answer")
        });
    }
}

/// A side behind a reserve: two markets, and a leg with a holding fee.
#[test]
fn a24a_1_one_price_silent_behind_a_reserve() {
    let w = world();
    let lie = 1_150_000_000;
    let m1 = w.market.id();
    let one = p249(&w);
    for (what, fee, silent) in [("the second silent", 0, 2), ("the first silent", 0, 1), ("a fee leg silent", 10_000, 2), ("a fee leg spoken of", 10_000, 1)] {
        let mut p = one.s.clone();
        p.x = with_legs(&p.x, &[(M2, fee)]);
        p.check().expect("a position of these legs");
        let prices: Vec<i64> = (1..=2).map(|i| if i == silent { lie } else { P10 }).collect();
        let (st, tk, _) = p.ends_by(KIND_POSITION_CLOSE, SIDE_A, &prices, T0, one.value as i64).expect("B's close at the lie");
        let on = p.bound_by(KIND_POSITION_CLOSE, SIDE_A, T0, &st.stater_key);
        keep_words(&tk);
        one_price_silent(&w, what, &on_chain(&w, st), (&w.b, &w.a), &[2 * (3 - silent)], 2 * silent, &|q, at| {
            let i = (at / 2 - 1) as usize;
            let c = w.cited_of(if i == 0 { m1 } else { M2 }, P10);
            let f = w.coin(&w.b);
            eb::answer_price_behind_at(&w.lib, q, &on, &tk, &w.script(eb::price_twin_of(&on, i)), (&w.script("KpfPriceCite"), &c), at, xk(&w.b), w.payer(&w.b, &f), None).expect("the answer")
        });
    }
}

/// A token position has two sources always: the token's market silent, and the futures'; both margins in the position, and
/// one side behind a reserve.
#[test]
fn a24a_1_one_price_silent_of_a_token_position() {
    use kpf_protocol::token::{TokenLeg, TokenPosition, NO_SIDS};
    let w = world();
    let m1 = w.market.id();
    let cap = 2 * KAS;
    let tl = |side: i64| TokenLeg { market: M2, committee: CID, scale: KAS, cap, amount: 100 * KAS, side, h: 2_000, vault: [0x77; 32] };
    let two = p183(&w);
    let one = p249(&w);
    let p = &one.s;
    let inside = if p.sid_a == NONE { SIDE_A } else { 3 - SIDE_A };
    let forms = [("both margins in the position", TokenPosition { x: two.s.clone(), tl: tl(SIDE_A), sids: NO_SIDS }, two.value as i64), ("a side behind", TokenPosition { x: p.x.clone(), tl: tl(inside), sids: [p.sid_a, p.sid_b] }, one.value as i64)];
    for (form, t, held) in forms {
        for silent in [1i64, 2] {
            let what = format!("{form}, the {} silent", if silent == 1 { "futures" } else { "token" });
            let side = t.tl.side;
            let up = t.x.legs[0].dir == LONG && side == SIDE_A || t.x.legs[0].dir != LONG && side != SIDE_A;
            let fx = if silent == 1 { if up { 1_050_000_000 } else { 950_000_000 } } else { P10 };
            let tp = if silent == 2 { KAS / 10 } else { KAS };
            let (st, tk, _) = t.close(side, &[fx], tp, T0, held + kpf_protocol::token::VAULT_VALUE).expect("the token side's close at the lie");
            let on = t.bound_by(st.kind, side, T0, &st.stater_key);
            keep_words(&tk);
            let liar = w.who_of(&st.stater_key);
            let victim = if xk(liar) == xk(&w.a) { &w.b } else { &w.a };
            one_price_silent(&w, &what, &on_chain(&w, st), (liar, victim), &[2 * (3 - silent)], 2 * silent, &|q, at| {
                let f = w.coin(liar);
                if at == 2 {
                    let c = w.cited_of(m1, P10);
                    kpf_protocol::token_build::token_answer_point_at(&w.lib, q, &on, &tk, &w.script("KpfBiAnswerPriceToken"), Some((&w.script("KpfPriceCite"), &c)), at, xk(liar), w.payer(liar, &f), None).expect("the answer")
                } else {
                    let c = w.cited_of(M2, KAS);
                    kpf_protocol::token_build::token_answer_point_at(&w.lib, q, &on, &tk, &w.script("KpfBiAnswerPriceToken"), Some((&w.script("KpfPriceCite"), &c)), at, xk(liar), w.payer(liar, &f), None).expect("the answer")
                }
            });
        }
    }
}

/// The point the loops name (`Statement::named`) for a wrong point of a statement of two rows, by what was disputed before.
#[test]
fn a24a_1_the_point_a_second_dispute_names() {
    let w = world();
    let x = with_legs(&p183(&w).s, &[(M2, 0)]);
    let (st, _, _) = x.leave(SIDE_A, &[P10, P10], T0, x.pot()).expect("A's close");
    let after = |points: &[i64]| points.iter().fold(st, |s, p| Pointed { st: s, disputer: xk(&w.b), point: *p }.stood());
    let named = |s: Statement| [0, 1, 2, 3, 4].map(|pt| s.named(pt, 2));
    assert_eq!(named(st), [0, 1, 2, 3, 4].map(Some), "a fresh one, at the point itself");
    assert_eq!(named(after(&[1])), [Some(2), Some(2), Some(2), Some(2), Some(4)], "a row or the end within the first price");
    assert_eq!(named(after(&[2])), [Some(4), Some(4), None, Some(4), Some(4)], "the first price answered: the second is open");
    assert_eq!(named(after(&[4])), [Some(2), Some(2), Some(2), Some(2), None]);
    assert_eq!(named(after(&[4, 2])), [None; 5], "both answered: the freeze");
    assert_eq!(named(st.thawed()), [None; 5]);
    assert!(after(&[4, 2]).may_freeze() && !st.may_freeze() && !after(&[2]).thawed().may_freeze());
}

/// What a griefer buys (decision 366): of a true close of two markets the end is disputed once and each price once, three
/// bonds; each answered RIGHT, the statement is disputed no more, at no point beyond its rows either, and is applied.
#[test]
fn a24a_1_each_price_is_disputed_once() {
    let w = world();
    let x = with_legs(&p183(&w).s, &[(M2, 0)]);
    let (st, tk, _) = x.leave(SIDE_A, &[P10, P10], T0, x.pot()).expect("A's close");
    let on = x.bound(KIND_POSITION_CLOSE, SIDE_A, T0);
    keep_words(&tk);
    let mut at = on_chain(&w, st);
    for point in [0i64, 2, 4] {
        let q = dispute(&w, &at, &w.b, point, at.daa + 590);
        let f = w.coin(&w.a);
        let p = w.payer(&w.a, &f);
        let (b, right) = match point {
            0 => tb::bilateral_answer_by(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerClose"), true, xk(&w.a), p, true).map(|b| (b, true)),
            _ => {
                let c = w.cited_of(if point == 2 { w.market.id() } else { M2 }, P10);
                tb::bilateral_answer_price_at(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerPrice"), (&w.script("KpfPriceCite"), &c), point, xk(&w.a), p, None)
            }
        }
        .expect("the answer");
        assert!(right);
        at = nth(&w.ok(&format!("point {point} answered RIGHT"), &b), 0, q.s.stood(), q.daa + RIGHT_AGE as u64);
        no_dispute(&w, &at, &w.b, point);
    }
    assert_eq!(at.s.marks(), 7);
    for point in 0..=16 {
        no_dispute(&w, &at, &w.b, point);
    }
    let f = w.coin(&w.f);
    let b = thb::stated_apply(&w.lib, &at, &w.script("KpfStmtApply"), w.payer(&w.f, &f)).expect("the apply");
    too_young(&w, "applied before a dispute period", &b, 600);
    w.ok("applied", &b);
}

// ---------------------------------------------------------------- a point nobody can answer

const MAX: i64 = i64::MAX;

/// The number `v` written at `at` of what a statement says.
fn put(said: &mut [u8], at: usize, v: i64) {
    said[at..at + 8].copy_from_slice(&kpf_protocol::state::sm8(v));
}
/// `st` saying `said` and paying `outs`.
fn restated(st: &Statement, said: &[u8], outs: Outs) -> Statement {
    Statement { arg: blake2b(said), outs, ..*st }
}
/// Whether the engine takes `b`.
fn takes(w: &W, b: &OBuilt) -> bool {
    b.sign(&w.keys).is_ok_and(|sg| kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok())
}

/// How the point `at` (0 or 1) of the statement `s` of both margins on `on` is answered: (WRONG taken, RIGHT taken).
fn answered(w: &W, s: &OLive<Statement>, on: &Bilateral, tk: &PosWithdraw, at: i64) -> (bool, bool) {
    let q = OLive { s: Pointed { st: s.s, disputer: xk(&w.b), point: at }, value: s.value + s.s.bond as u64, id: s.id, op: op(w.k()), daa: s.daa + 5 };
    let f = w.coin(&w.f);
    let one = |right: bool| {
        let b = if at == 0 {
            let cut = s.s.kind == kpf_protocol::bilateral::KIND_POSITION_WITHDRAW || kpf_protocol::bilateral::is_step(s.s.kind, tk);
            tb::bilateral_answer_by(&w.lib, &q, on, tk, &w.script(if cut { "KpfBiAnswerWithdraw" } else { "KpfBiAnswerClose" }), !cut, xk(&w.f), w.payer(&w.f, &f), right)
        } else {
            tb::bilateral_answer_row(&w.lib, &q, tk, at, &[0; 32], &on.legs[0], &w.script("KpfStmtAnswerRow"), xk(&w.f), w.payer(&w.f, &f), Some(right)).map(|(b, _)| b)
        };
        b.is_ok_and(|b| takes(w, &b))
    };
    (one(false), one(true))
}

/// A24A-3. A, long 10 at 10, closes at the true price of 10 and says a cut of -(2^63 - 1) of its one leg, a gain past
/// every margin in its row, and 39.5 of the 40 KAS for itself. As the scripts were, `KpfBiState` took it (a close may say
/// a cut: "one that does is wrong"), the row's answer failed at `size - cut` and the end's at the margin and the gain,
/// each for both verdicts; the price, true, was answered RIGHT, and the statement was final. Now it is not stated; and
/// stated all the same, its row is answered WRONG.
#[test]
fn a24a_3_a_close_that_says_a_cut_is_not_stated_and_its_row_is_answered() {
    let w = world();
    let pos = p183(&w);
    let (st, tk, _) = pos.s.leave(SIDE_A, &[P10], T0, pos.value as i64).expect("A's close");
    let mut said = tk.said();
    put(&mut said, 16, 0);
    put(&mut said, 100, 1);
    put(&mut said, 108, -MAX);
    put(&mut said, 124, MAX);
    let outs = Outs::of(&[Out { key: true, to: xk(&w.a), value: 3_950_000_000 }, Out { key: true, to: xk(&w.b), value: 50_000_000 }]).unwrap();
    let st = restated(&st, &said, outs);
    let f = w.coin(&w.a);
    let b = tb::bilateral_state(&w.lib, &pos, &w.script("KpfBiState"), &st, &said, w.payer(&w.a, &f)).expect("built");
    let stated = takes(&w, &b);
    let tk = PosWithdraw::read(&said).expect("read");
    let on = pos.s.bound(KIND_POSITION_CLOSE, SIDE_A, T0);
    let s = OLive { s: st, value: (st.held + st.bond) as u64, id: pos.id, op: op(w.k()), daa: T0 as u64 + 10 };
    let (end, row) = (answered(&w, &s, &on, &tk, 0), answered(&w, &s, &on, &tk, 1));
    println!("stated {stated}, the end (WRONG, RIGHT) {end:?}, the row {row:?}");
    assert!(!stated, "stated");
    assert_eq!(row, (true, false), "its row is WRONG");
}

/// The same on a position facing a reserve (`KpfBiStateBehind`): a close that names no leg says no cut.
#[test]
fn a24a_3_a_close_behind_says_no_cut() {
    let w = world();
    let pos = p249(&w);
    let f = w.coin(&w.b);
    let (b, st, tk, end) = eb::end_behind_at(&w.lib, &pos, &w.script(pos.s.named("KpfBiStateBehind")), KIND_POSITION_CLOSE, SIDE_A, &[P10], T0, w.payer(&w.b, &f)).expect("B's close");
    w.ok("B's close", &b);
    for u in [1, SC, MAX, -1, -SC, -MAX] {
        let mut said = tk.said();
        put(&mut said, 16, 0);
        put(&mut said, 100, 1);
        put(&mut said, 108, u);
        let f = w.coin(&w.b);
        let b = eb::state_behind(&w.lib, &pos, &w.script("KpfBiStateBehind"), &restated(&st, &said, st.outs), &said, end.note.side, end.note.asked, w.payer(&w.b, &f)).expect("built");
        assert!(!takes(&w, &b), "a close that says a cut of {u}");
    }
}

/// The same looked for in a row only its stater opens (held before this review: IR26-3). A's close writes in its one row a
/// chain of a leg of its own and a gain past 64 bits. Nobody else answers the row; the end reads a last row only where
/// its chain is the legs' root, so no number of this one, and is WRONG.
#[test]
fn a24a_3_a_row_only_its_stater_opens_leaves_the_end_answered() {
    let w = world();
    let pos = p183(&w);
    let (st, tk, _) = pos.s.leave(SIDE_A, &[P10], T0, pos.value as i64).expect("A's close");
    let mut own = pos.s.legs[0];
    own.size = 1;
    let mut said = tk.said();
    said[164..196].copy_from_slice(&blake2b(&[&[0u8; 32][..], &kpf_protocol::thin::leg_bytes(&own)].concat()));
    put(&mut said, 124, MAX);
    let outs = Outs::of(&[Out { key: true, to: xk(&w.a), value: 3_950_000_000 }, Out { key: true, to: xk(&w.b), value: 50_000_000 }]).unwrap();
    let st = restated(&st, &said, outs);
    let f = w.coin(&w.a);
    let stated = takes(&w, &tb::bilateral_state(&w.lib, &pos, &w.script("KpfBiState"), &st, &said, w.payer(&w.a, &f)).expect("built"));
    let tk = PosWithdraw::read(&said).expect("read");
    let on = pos.s.bound(KIND_POSITION_CLOSE, SIDE_A, T0);
    let s = OLive { s: st, value: (st.held + st.bond) as u64, id: pos.id, op: op(w.k()), daa: T0 as u64 + 10 };
    assert!(stated, "stated");
    assert_eq!(answered(&w, &s, &on, &tk, 0), (true, false), "the end is WRONG");
}

/// Every number a statement of both margins says, at its edges and two at a time with the cut: where the state script
/// takes it, some point of it is answered WRONG, or both points RIGHT. A close, a part and a step.
#[test]
fn a24a_3_whatever_is_stated_is_answered() {
    let w = world();
    let pos = p183(&w);
    let held = pos.value as i64;
    let edges = [0, 1, -1, 2, SC, -SC, 7 * SC, 10 * SC, 1 << 31, -(1 << 31), 1 << 62, -(1 << 62), MAX - 1, MAX, -MAX, -(MAX / 7)];
    let fields = [0usize, 8, 16, 91, 100, 108, 116, 124, 132, 140, 148, 156];
    let close = pos.s.leave(SIDE_A, &[P10], T0, held).map(|(s, t, _)| (s, t)).expect("a close");
    let part = pos.s.take_cut(SIDE_A, 0, 1, 5 * SC, &[P10], T0, held).expect("a part");
    let step = pos.s.liq_or_step(SIDE_A, &[820_000_000], T0, held).expect("a step").map(|(s, t, _)| (s, t)).expect("below its line");
    // (The outputs the script asks of a withdrawal are the model's.)
    assert_eq!(kpf_protocol::bilateral::take_outs_of(&pos.s, SIDE_A, T0, &part.1.said(), &part.0.stater_key, held), Some(part.0.outs.bytes()));
    let raid = Outs::of(&[Out { key: true, to: xk(&w.a), value: 3_950_000_000 }, Out { key: true, to: xk(&w.b), value: 50_000_000 }]).unwrap();
    let (mut n, mut stood, mut dead) = (0, 0, vec![]);
    for (what, (st0, tk0)) in [("a close", close), ("a part", part), ("a step", step)] {
        let on = pos.s.bound(st0.kind, tk0.side, T0);
        // (With every cut on the row's own chain, and with no cut on a chain nobody opens.)
        for (cut, foreign) in [(None, false), (None, true)].into_iter().chain(edges.iter().map(|x| (Some(*x), false))) {
            for at in fields {
                for v in edges {
                    let mut said = tk0.said();
                    if let Some(c) = cut {
                        put(&mut said, 16, 0);
                        put(&mut said, 100, 1);
                        put(&mut said, 108, c);
                    }
                    put(&mut said, at, v);
                    if foreign {
                        said[164..196].copy_from_slice(&[7; 32]);
                    }
                    let outs = if st0.kind == KIND_POSITION_CLOSE {
                        raid
                    } else {
                        let of = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| kpf_protocol::bilateral::take_outs_of(&pos.s, i64::from(said[0]), T0, &said, &st0.stater_key, held)));
                        match of.ok().flatten().and_then(|b| outs_read(&b)) {
                            Some(o) => o,
                            None => continue,
                        }
                    };
                    n += 1;
                    let st = restated(&st0, &said, outs);
                    let who = if st0.stater_key == xk(&w.a) { &w.a } else { &w.b };
                    let f = w.coin(who);
                    let Ok(b) = tb::bilateral_state(&w.lib, &pos, &w.script("KpfBiState"), &st, &said, w.payer(who, &f)) else { continue };
                    if !takes(&w, &b) {
                        continue;
                    }
                    stood += 1;
                    let Some(tk) = PosWithdraw::read(&said) else { continue };
                    let s = OLive { s: st, value: (st.held + st.bond) as u64, id: pos.id, op: op(w.k()), daa: T0 as u64 + 10 };
                    let (end, row) = (answered(&w, &s, &on, &tk, 0), answered(&w, &s, &on, &tk, 1));
                    if !(end.0 || row.0 || (end.1 && row.1)) {
                        dead.push((what, foreign, cut, at, v, end, row));
                    }
                }
            }
        }
    }
    println!("{n} statements, {stood} taken, {} with no answer: {:?}", dead.len(), &dead[..dead.len().min(12)]);
    assert!(stood > 100, "{stood}");
    assert!(dead.is_empty(), "a statement nobody can answer");
}

/// Outputs read from their bytes (41 an entry).
fn outs_read(b: &[u8]) -> Option<Outs> {
    let list: Vec<Out> = b.chunks(41).map(|e| Out { key: e[0] == 1, to: e[1..33].try_into().expect("32 bytes"), value: kpf_protocol::state::int8(&e[33..41]) }).collect();
    Outs::of(&list).filter(|o| o.bytes() == b)
}
