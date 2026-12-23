//! Review A24A, the life of a statement (docs/audit/REVIEW-A24A-statements.md), at the engine. Each test passes while it
//! shows a finding as it is today.
//!
//! - A24A-1: `a24a_1_*`: a stater disputes a right point of its own lie, answers it RIGHT at once, and nobody can dispute
//!   the lie any more: it is applied a dispute period later (both forms).
//! - A24A-2: `a24a_2_*`: a stater does the same with a true statement and freezes it with its own coin, which the thaw
//!   gives back to it: the position is held for thirty days, and again.

#![allow(dead_code)]

use std::cell::RefCell;

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_build::{self as tb, bilateral_lib_genesis, bilateral_lib_scripts};
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::*;
use kpf_protocol::cross::{XTerms, SIDE_A};
use kpf_protocol::either::*;
use kpf_protocol::either_build::{self as eb, Behind};
use kpf_protocol::hold::{self, Frozen, W_MAX};
use kpf_protocol::oracle_build::{OBuilt, OLive, OSigned};
use kpf_protocol::reserve::Reserve;
use kpf_protocol::state::{LONG, SHORT};
use kpf_protocol::thin::{Statement, KIND_POSITION_CLOSE, KIND_POSITION_LIQUIDATE};
use kpf_protocol::thin_build::{self as thb, Anchor, LibScript, Payer, ANSWER_PAY};
use kpf_protocol::tx::{p2pk_spk, KeySet, KeyUtxo, MIN_FEE_RATE};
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
    W { a, b, c, f, keys, lib, scripts, market, n: RefCell::new(100) }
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

/// The stater's shield: it disputes point 1 (its row, right by arithmetic whatever its price) two DAA after its statement
/// lands and answers it RIGHT two DAA later. The statement stands again.
fn shield(w: &W, s: &OLive<Statement>, tk: &kpf_protocol::thin::PosWithdraw, leg: &kpf_protocol::cross::XLeg, who: &Keypair) -> OLive<Statement> {
    let at = s.daa;
    let f = w.coin(who);
    let (b, q) = tb::bilateral_point(&w.lib, s, &w.script("KpfStmtDisputePoint"), xk(who), 1, w.payer(who, &f)).expect("the stater disputes its own row");
    let q = nth(&w.ok("the stater disputes its own row", &b), 0, q, at + 2);
    let f = w.coin(who);
    let (b, right) = tb::bilateral_answer_row(&w.lib, &q, tk, 1, &[0; 32], leg, &w.script("KpfStmtAnswerRow"), xk(who), w.payer(who, &f), None).expect("the stater answers it");
    assert!(right, "the row is right at the price stated, whatever the price is");
    let again = nth(&w.ok("the stater answers its own row RIGHT", &b), 0, s.s.again(), at + 4);
    assert!(again.s.stands_again());
    again
}

/// The other side's dispute of the price (point 2), of a statement that stands again: refused.
fn no_dispute(w: &W, s: &OLive<Statement>, who: &Keypair) {
    let f = w.coin(who);
    let (b, _) = thb::point_dispute_as(&w.lib, s, &w.script("KpfStmtDisputePoint"), xk(who), 2, &[], w.payer(who, &f)).expect("the dispute");
    w.refused("the other side disputes the price", &b);
}

/// A24A-1, both margins in the position: A, long 10 at 10 with 20 KAS against B's 20, states a close at 11.95 while the
/// price is 10. Four DAA after its statement landed nobody can dispute it, and A takes B's 19.5 KAS for three quarters of
/// one bond.
#[test]
fn a24a_1_a_lie_shielded_at_once_takes_the_other_sides_margin() {
    let w = world();
    let pos = p183(&w);
    let lie = 1_195_000_000;
    let (st, tk, end) = pos.s.leave(SIDE_A, &[lie], T0, pos.value as i64).expect("A's close at the lie");
    let f = w.coin(&w.a);
    let b = tb::bilateral_state(&w.lib, &pos, &w.script("KpfBiState"), &st, &tk.said(), w.payer(&w.a, &f)).expect("a statement");
    let s = nth(&w.ok("A's close at the lie", &b), 0, st, T0 as u64 + 10);
    let again = shield(&w, &s, &tk, &pos.s.legs[0], &w.a);
    no_dispute(&w, &again, &w.b);
    let f = w.coin(&w.f);
    let b = thb::stated_apply(&w.lib, &again, &w.script("KpfStmtApply"), w.payer(&w.f, &f)).expect("the apply");
    let sg = w.ok("the lie applied", &b);
    let bond = st.bond;
    let a = paid_to(&sg, &xk(&w.a));
    println!("bond {bond}, A paid {a}, B paid {}, end {} / {}", paid_to(&sg, &xk(&w.b)), end.pay_a, end.pay_b);
    assert_eq!((end.pay_a, end.pay_b), (3_950_000_000, 50_000_000));
    assert_eq!(paid_to(&sg, &xk(&w.b)), 50_000_000, "B keeps 0.5 of its 20 KAS");
    assert_eq!(a, end.pay_a + bond + bond / 4);
    // What the lie cost A: the bond of its dispute, less the 0.1 KAS its own answer was paid and the quarter back.
    assert_eq!(bond - ANSWER_PAY - bond / 4, 290_000_000);
}

/// A24A-1, a liquidation of a side that stands: B states that A, with 20 KAS on 100 of notional, is below its line at a
/// price of 8, and takes its whole margin.
#[test]
fn a24a_1_a_side_that_stands_is_liquidated_by_a_shielded_lie() {
    let w = world();
    let pos = p183(&w);
    let (st, tk, end) = pos.s.liq(SIDE_A, &[800_000_000], T0, pos.value as i64).expect("B's liquidation at the lie");
    assert_eq!(st.kind, KIND_POSITION_LIQUIDATE);
    let f = w.coin(&w.b);
    let b = tb::bilateral_state(&w.lib, &pos, &w.script("KpfBiState"), &st, &tk.said(), w.payer(&w.b, &f)).expect("a statement");
    let s = nth(&w.ok("B liquidates A at the lie", &b), 0, st, T0 as u64 + 10);
    let again = shield(&w, &s, &tk, &pos.s.legs[0], &w.b);
    no_dispute(&w, &again, &w.a);
    let f = w.coin(&w.f);
    let b = thb::stated_apply(&w.lib, &again, &w.script("KpfStmtApply"), w.payer(&w.f, &f)).expect("the apply");
    let sg = w.ok("the lie applied", &b);
    println!("A paid {}, B's end {} fee {}", paid_to(&sg, &xk(&w.a)), end.pay_b, end.fee);
    assert_eq!((paid_to(&sg, &xk(&w.a)), end.pay_b + end.fee), (0, 40 * KAS), "A keeps nothing of its 20 KAS");
}

/// A24A-1, a side behind a reserve: B in the position closes at the lie, and its note asks A's reserve.
#[test]
fn a24a_1_a_shielded_lie_asks_the_reserve() {
    let w = world();
    let pos = p249(&w);
    let lie = 1_190_000_000;
    let script = w.script(pos.s.named("KpfBiStateBehind"));
    let f = w.coin(&w.b);
    let (b, st, tk, end) = eb::end_behind_at(&w.lib, &pos, &script, KIND_POSITION_CLOSE, SIDE_A, &[lie], T0, w.payer(&w.b, &f)).expect("B's close at the lie");
    let s = nth(&w.ok("B's close at the lie", &b), 0, st, T0 as u64 + 10);
    let again = shield(&w, &s, &tk, &pos.s.x.legs[0], &w.b);
    no_dispute(&w, &again, &w.a);
    let f = w.coin(&w.f);
    let b = thb::stated_apply(&w.lib, &again, &w.script("KpfStmtApply"), w.payer(&w.f, &f)).expect("the apply");
    w.ok("the lie applied, its note written", &b);
    assert_eq!((end.note.asked, st.bond), (19 * KAS, 380_000_000), "19 KAS asked of the reserve for a bond of 3.8");
}

/// A24A-2: A states a true withdrawal of 0.1 KAS, shields it, and freezes it with F of its own. The thaw thirty days later
/// gives F back to A, which freezes it again at once, before the apply may land. B cannot close, liquidate or end the
/// position all the while.
#[test]
fn a24a_2_a_stater_holds_the_position_with_a_freeze_that_comes_back() {
    let w = world();
    let pos = p183(&w);
    let (st, tk) = pos.s.take(SIDE_A, KAS / 10, &[P10], T0, pos.value as i64).expect("A's withdrawal");
    let f = w.coin(&w.a);
    let b = tb::bilateral_state(&w.lib, &pos, &w.script("KpfBiState"), &st, &tk.said(), w.payer(&w.a, &f)).expect("a statement");
    let s = nth(&w.ok("A withdraws 0.1 KAS", &b), 0, st, T0 as u64 + 10);
    let mut again = shield(&w, &s, &tk, &pos.s.legs[0], &w.a);
    let hold_script = w.script("KpfStmtHold");
    for round in 0..3 {
        // The apply waits a dispute period of the object's age; the freeze waits nothing.
        let f = w.coin(&w.b);
        let b = thb::stated_apply_at(&w.lib, &again, &w.script("KpfStmtApply"), 599, w.payer(&w.b, &f)).expect("the apply");
        w.refused("applied before a dispute period", &b);
        let f = w.coin(&w.a);
        let (b, fr) = hold::freeze_tx(&w.lib, &again, &hold_script, xk(&w.a), st.bond, w.payer(&w.a, &f)).expect("the freeze");
        let sg = w.ok("A freezes its own statement", &b);
        let frozen: OLive<Frozen> = nth(&sg, 0, fr, again.daa + 2);
        assert_ne!(sg.tx.outputs[0].script_public_key, thb::hash_spk(&w.lib, &st.position), "no position to state on");
        let f = w.coin(&w.b);
        let b = hold::thaw_at(&w.lib, &frozen, &hold_script, W_MAX - 1, w.payer(&w.b, &f)).expect("the thaw");
        w.refused("thawed sooner than thirty days", &b);
        let f = w.coin(&w.f);
        let b = hold::thaw_tx(&w.lib, &frozen, &hold_script, w.payer(&w.f, &f)).expect("the thaw");
        let sg = w.ok("thawed after thirty days", &b);
        assert_eq!(paid_to(&sg, &xk(&w.a)), st.bond, "round {round}: F comes back to A whole");
        again = nth(&sg, 0, st.again(), frozen.daa + W_MAX as u64);
    }
    assert!(again.daa > T0 as u64 + 3 * W_MAX as u64, "ninety days");
}
