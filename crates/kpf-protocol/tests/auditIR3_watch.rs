//! Review IR3 at the engine: what the watch's loop rests on, in the scripts. Every transaction is run in the
//! rusty-kaspa engine by the builders of `bilateral_build` and `thin_build`, as `bilateral_step2.rs` runs them (its
//! harness, copied: a library of one copy of each script, as `library create` writes it by default and as live runs 35
//! and 36 had it).
//!
//! A test `ir3_<n>_...` PASSES WHEN THE ATTACK OF FINDING IR3-n HOLDS AT THE ENGINE, and prints what it measured
//! (`cargo test ... -- --nocapture`). These are facts of the scripts, which the tool's corrections do not change: they
//! stay as they are. What the tool now does with them is shown in `crates/kpf-cli/tests/auditIR3_watch_cli.rs` (the
//! tests `ir3_<n>_..._refused`) and `bwatch::tests::ir3_6_bond_max_bounds_a_price_point_alone`
//! (docs/DESIGN-IR-CORRECTIONS.md, "As built, the tool").
//!
//! The position is at the testnet's terms: A long 10 units at 10 KAS against B, 20 KAS a side, a bond rate of 1,000
//! basis points (a statement's bond 4 KAS), a max delay of 100 DAA and a dispute period of 600.

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint, UtxoEntry};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_build::{self as tb, bilateral_lib_genesis, bilateral_lib_scripts};
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::cross::{XTerms, SIDE_A, SIDE_B};
use kpf_protocol::oracle_build::{OBuilt, OLive, OPlan, OSigned};
use kpf_protocol::state::{LONG, SHORT};
use kpf_protocol::thin::ORACLE_FEE;
use kpf_protocol::thin_build::{hash_spk, LibScript, Payer};
use kpf_protocol::tx::{p2pk_spk, KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
/// 10 KAS a unit: the market's price at `T0`.
const P10: i64 = 1_000_000_000;
/// 11 KAS a unit: a price 10 % off.
const P11: i64 = 1_100_000_000;
const T0: i64 = 6_500;
/// Where a statement lands (in time: within the max delay of 100), and a dispute of it.
const LANDED: u64 = 6_510;
const DISPUTED: u64 = 6_520;

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x93;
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

/// A, B: the two sides. W: a watch (a delegate's funder). C, N: two keys of one attacker. F: whoever pays a library.
struct W {
    a: Keypair,
    b: Keypair,
    c: Keypair,
    n: Keypair,
    w: Keypair,
    keys: KeySet,
    lib: [u8; 32],
    scripts: Vec<LibScript>,
    oid: Hash,
    market: CMarket,
}

impl W {
    fn script(&self, name: &str) -> LibScript {
        kpf_protocol::split::any(&self.scripts, name).unwrap_or_else(|| panic!("{name}"))
    }
    fn payer<'a>(&self, who: &Keypair, funds: &'a [KeyUtxo]) -> Payer<'a> {
        Payer { funds, change_to: xk(who), rate: MIN_FEE_RATE }
    }
    fn tpl(&self) -> BilateralTerms {
        BilateralTerms { t: terms(), market: self.market.id(), committee: self.market.committee_id, scale: SC, price_max: self.market.p.price_max, dispute_period: 600, bond_bps: 1_000 }
    }
    /// The position of `long` long `units` at `x` against `short`, 20 KAS a side, as a match writes it.
    fn two_of(&self, long: &Keypair, short: &Keypair) -> Bilateral {
        let t = self.tpl();
        let l = BilateralOrder { tpl: t.hash(), owner: xk(long), direction: LONG, left: 10 * SC, price: P10, margin: 20 * KAS, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
        let s = BilateralOrder { owner: xk(short), direction: SHORT, ..l };
        bilateral_match(&t, &l, 20 * KAS, &s, 20 * KAS, 10 * SC, P10).expect("the model's match").position
    }
    fn live_pos(&self, x: Bilateral, n: u32) -> OLive<Bilateral> {
        OLive { value: x.pot() as u64, s: x, id: Some(self.oid), op: op(n), daa: 6_000 }
    }
    fn who_of(&self, key: &[u8; 32]) -> &Keypair {
        [&self.a, &self.b, &self.c, &self.n, &self.w].into_iter().find(|k| xk(k) == *key).expect("a key of the world")
    }
    /// `st` stated on `position`, its stater funding: run, and live at `LANDED`.
    fn stated(&self, position: &OLive<Bilateral>, st: &Statement, said: &[u8], n: u32) -> (OSigned, OLive<Statement>) {
        let who = self.who_of(&st.stater_key);
        let f = coin(who, n);
        let b = tb::bilateral_state(&self.lib, position, &self.script("KpfBiState"), st, said, self.payer(who, &f)).expect("a statement");
        let s = ok("a statement", &b, &self.keys);
        let live = nth(&s, 0, *st, LANDED);
        (s, live)
    }
    /// `st` disputed at `point` by `by`: run, and live at `DISPUTED`.
    fn pointed(&self, st: &OLive<Statement>, point: i64, by: &Keypair, n: u32) -> (OSigned, OLive<Pointed>) {
        let f = coin(by, n);
        let (b, q) = tb::bilateral_point(&self.lib, st, &self.script("KpfStmtDisputePoint"), xk(by), point, self.payer(by, &f)).expect("a dispute");
        let s = ok("a dispute", &b, &self.keys);
        let live = nth(&s, 0, q, DISPUTED);
        (s, live)
    }
}

fn world() -> W {
    let (a, b, c, n, f, w) = (kp(1), kp(2), kp(3), kp(4), kp(9), kp(5));
    let mut keys = KeySet::new();
    for k in [&a, &b, &c, &n, &f, &w] {
        keys.add_keypair(*k);
    }
    let cid = Hash::from_bytes([0x53; 32]);
    let market = CMarket::testnet(cid.as_bytes(), [0xc0; 32]);
    let funds: Vec<KeyUtxo> = vec![KeyUtxo { amount: 2_000 * KAS as u64, ..fund_at(xk(&f), 1, 6_000) }];
    let (g, lib) = bilateral_lib_genesis(1, 13 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = bilateral_lib_scripts(&gs.tx, 6_000);
    W { a, b, c, n, w, keys, lib, scripts, oid: Hash::from_bytes([0x52; 32]), market }
}

fn nth<T>(sg: &OSigned, i: usize, s: T, daa: u64) -> OLive<T> {
    let o = &sg.tx.outputs[i];
    OLive { s, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: i as u32 }, daa }
}

#[derive(Debug)]
enum No {
    Builder(String),
    Engine(Vec<usize>, Vec<String>),
}

fn run(b: &OBuilt, keys: &KeySet) -> Result<OSigned, No> {
    let sg = b.sign(keys).map_err(|e| No::Builder(e.to_string()))?;
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    if v.is_ok() {
        Ok(sg)
    } else {
        Err(No::Engine((0..sg.tx.inputs.len()).filter(|i| !v.input_ok(*i)).collect(), v.tx_errors.clone()))
    }
}
fn ok(what: &str, b: &OBuilt, keys: &KeySet) -> OSigned {
    run(b, keys).unwrap_or_else(|e| panic!("{what}: {e:?}"))
}
/// The engine refuses it: an input's script fails, and no transaction-level rule.
fn refused(what: &str, b: &OBuilt, keys: &KeySet) -> Vec<usize> {
    match run(b, keys) {
        Err(No::Engine(inputs, tx)) => {
            let other: Vec<&String> = tx.iter().filter(|e| !e.starts_with("mass exceeds block limits")).collect();
            assert!(other.is_empty() && !inputs.is_empty(), "{what}: refused for a reason that is no script's: {inputs:?} {tx:?}");
            inputs
        }
        Err(No::Builder(m)) => panic!("{what}: the builder, not the engine, refused it: {m}"),
        Ok(_) => panic!("{what}: ACCEPTED"),
    }
}
/// Input `at`'s object shown as the state `h` landed at `daa` (its UTXO entry and the redeem script of its slot).
fn swap_in(w: &W, b: &OBuilt, at: usize, h: &[u8; 32], daa: u64) -> OBuilt {
    let mut b = b.clone();
    b.entries[at] = UtxoEntry::new(b.entries[at].amount, hash_spk(&w.lib, h), daa, false, b.entries[at].covenant_id);
    if let OPlan::Contract { redeem, .. } = &mut b.plans[at] {
        *redeem = kpf_protocol::thin_artifacts::kit().object(&w.lib, h);
    }
    b
}
/// What `key` is paid by the outputs of `sg`.
fn paid(sg: &OSigned, key: &[u8; 32]) -> i64 {
    sg.tx.outputs.iter().filter(|o| o.script_public_key == p2pk_spk(key)).map(|o| o.value as i64).sum()
}
fn burned(sg: &OSigned) -> i64 {
    sg.tx.outputs.iter().filter(|o| o.script_public_key == kpf_protocol::lock::burn_spk()).map(|o| o.value as i64).sum()
}
/// The copy of `name` a transaction spends: the input whose outpoint is that copy's.
fn copy_spent(sg: &OSigned, s: &LibScript) -> bool {
    sg.tx.inputs.iter().any(|i| i.previous_outpoint == s.op)
}

/// IR3-3 (medium), its engine half. A states a withdrawal of 10 KAS at 11 KAS a unit while the market is at 10 (a
/// lie); the watch W disputes its price (point 2), but its dispute lands one DAA after the last time to dispute
/// (`t0 + max delay + dispute period` = 7,200). A dismisses it (`KpfStmtDisputePoint.dismiss`, anyone's): the statement
/// stands again with two marks, the very object a price answered RIGHT by a note writes; an end answered RIGHT (by
/// `KpfBiAnswerWithdraw`: A's end is the rule's at its own price) writes another, of one mark, since decision 354 of
/// docs/DESIGN-STAKE-CAP.md. So nothing in the object tells a watch whose dispute of a price was dismissed from one whose
/// dispute was answered right. And the statement that stands again cannot be disputed by anyone: a dispute of it is
/// refused by the engine (it landed after the last time to dispute). Of W's bond of 4 KAS, A (stater and dismisser) is
/// paid half and half is burned.
#[test]
fn ir3_3_a_dismissal_writes_what_a_right_answer_writes_and_nothing_disputes_it_again() {
    let w = world();
    let pos = w.live_pos(w.two_of(&w.a, &w.b), 301);
    let x = &pos.s;
    let (st, tk) = x.take(SIDE_A, 10 * KAS, &[P11], T0, pos.value as i64).expect("a withdrawal");
    assert_eq!((st.bond, st.last_dispute()), (4 * KAS, 7_200), "the bond, and t0 + 100 + 600");
    let (_, s) = w.stated(&pos, &st, &tk.said(), 30);
    // W's dispute of the price, landed at 7,201.
    let (_, q) = w.pointed(&s, 2, &w.w, 31);
    let tardy = OLive { daa: (st.last_dispute() + 1) as u64, ..q.clone() };
    let fa = coin(&w.a, 32);
    let dm = ok("dismissed", &tb::bilateral_dismiss(&w.lib, &tardy, &w.script("KpfStmtDisputePoint"), xk(&w.a), w.payer(&w.a, &fa)).expect("a dismiss"), &w.keys);
    let again = st.marked(kpf_protocol::thin::MARKS_ALL);
    assert_eq!(dm.tx.outputs[0].script_public_key, hash_spk(&w.lib, &again.hash()), "the statement stands again with every mark of a dispute");
    // An end answered right writes another: one mark, its price open.
    let (_, q0) = w.pointed(&s, 0, &w.w, 33);
    let on = x.bound(st.kind, tk.side, st.t0);
    let fc = coin(&w.c, 34);
    let (b, right) = tb::bilateral_answer_withdraw(&w.lib, &q0, &on, &tk, &w.script("KpfBiAnswerWithdraw"), xk(&w.c), w.payer(&w.c, &fc), None).expect("an answer");
    assert!(right, "A's end is the rule's at its own price");
    let an = ok("answered right", &b, &w.keys);
    assert_eq!(an.tx.outputs[0].script_public_key, hash_spk(&w.lib, &st.marked(1).hash()), "one mark");
    assert_eq!(q.s.stood().marks(), 2, "a price answered right leaves the mark of its own dispute (decision 364)");
    // Nobody disputes the statement that stands again: built as if in time, shown as landed at the dismissal's DAA.
    let dismissed_at = (st.last_dispute() + 5) as u64;
    let stood = OLive { s: again, value: dm.tx.outputs[0].value, id: dm.tx.outputs[0].covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: dm.tx.id(), index: 0 }, daa: dismissed_at };
    assert!(tb::bilateral_point(&w.lib, &stood, &w.script("KpfStmtDisputePoint"), xk(&w.w), 2, w.payer(&w.w, &coin(&w.w, 35))).is_err(), "the builder refuses it");
    let fw = coin(&w.w, 36);
    let (b, _) = kpf_protocol::thin_build::point_dispute_as(&w.lib, &OLive { daa: LANDED, ..stood.clone() }, Some(&tk.said()), &w.script("KpfStmtDisputePoint"), xk(&w.w), 2, &[], w.payer(&w.w, &fw)).expect("built as if in time");
    let failed = refused("a dispute of the statement that stands again", &swap_in(&w, &b, 0, &again.hash(), dismissed_at), &w.keys);
    // What W's bond of 4 KAS became.
    // (A, who sent the dismiss, paid its fee and the copy's 0.002 KAS from its coin.)
    let to_a = paid(&dm, &xk(&w.a)) - (fa[0].amount as i64 - dm.fee as i64 - ORACLE_FEE as i64);
    println!("IR3-3: dismissal and right answer write {}; a dispute of it refused at input(s) {failed:?}; of W's bond of 4 KAS, A (stater and dismisser) is paid {} KAS, {} KAS burned", &kpf_protocol::error::to_hex(&again.hash())[..16], to_a as f64 / KAS as f64, burned(&dm) as f64 / KAS as f64);
    assert_eq!(to_a, 2 * KAS, "a quarter to the stater and a quarter to whoever dismissed it: both A");
    assert_eq!(burned(&dm), 2 * KAS, "half burned");
}

/// IR3-6 (medium). Two positions of A and B, each with a statement's bond of 4 KAS. Anyone merges them, by nobody's
/// signature (`KpfBiMerge`, the third key C paying): the one position's bond is 8 KAS, the sum. B's close of it states
/// a bond of 8 KAS: a watch run with `--bond-max 4` (each position's bond when it was entered) does not dispute it
/// (`bwatch.rs` 1006: "not disputed: its bond is above --bond-max"). The merge costs C a fee and the copy's 0.002 KAS.
#[test]
fn ir3_6_a_merge_nobody_signs_raises_the_bond_past_a_watchs_bond_max() {
    let w = world();
    let p1 = w.live_pos(w.two_of(&w.a, &w.b), 401);
    let p2 = w.live_pos(w.two_of(&w.a, &w.b), 402);
    let (b1, b2) = (p1.s.bond_of(SIDE_B), p2.s.bond_of(SIDE_B));
    assert_eq!((b1, b2), (4 * KAS, 4 * KAS));
    let fc = vec![fund_at(xk(&w.c), 40, 7_000)];
    let (b, one) = tb::bilateral_merge(&w.lib, &p1, &p2, &w.script("KpfBiMerge"), false, w.payer(&w.c, &fc)).expect("a merge by nobody's signature");
    let mg = ok("merged", &b, &w.keys);
    let merged = nth(&mg, 0, one.clone(), 7_100);
    assert_eq!(one.bond_of(SIDE_B), b1 + b2, "the merged position's bond is the sum");
    let fb = vec![fund_at(xk(&w.b), 41, 7_000)];
    let (b, st, _, _) = tb::bilateral_close(&w.lib, &merged, &w.script("KpfBiState"), SIDE_B, &vec![P11; one.legs.len()], 7_200, w.payer(&w.b, &fb)).expect("B's close of the merged position");
    ok("B's close stated", &b, &w.keys);
    println!("IR3-6: two positions of bond {} KAS each, merged by nobody's signature for a fee of {} sompi and the copy's {} sompi; B's statement on the one position states a bond of {} KAS", b1 / KAS, mg.fee, ORACLE_FEE, st.bond / KAS);
    assert_eq!(st.bond, 8 * KAS, "a statement's bond on the merged position: above a --bond-max of 4 KAS");
}

/// IR3-4 (medium), its engine half: the library's one copy of `KpfStmtDisputePoint` is one output, and the attacker
/// takes it with an operation of its own that touches nothing of the victim's. B's lie (a close at 11 KAS a unit, the
/// market at 10) is disputed by W on the copy; the attacker, holding a position of its own two keys C and N, states a
/// right withdrawal on it and disputes it itself on the same copy. Each transaction is valid alone; both spend the one
/// copy, so one block takes one of them, and a node holding the attacker's waiting refuses W's. The attacker's point
/// lapses with both bonds back (a kind below 5): holding the copy costs it its fees and the copy's 0.002 KAS an operation.
#[test]
fn ir3_4_the_one_copy_is_taken_by_an_attackers_own_dispute() {
    let w = world();
    let copy = w.script("KpfStmtDisputePoint");
    // The victim's side: B's lie on A's position, W's dispute of it.
    let pos = w.live_pos(w.two_of(&w.a, &w.b), 501);
    let fb = coin(&w.b, 50);
    let (b, lie, _, _) = tb::bilateral_close(&w.lib, &pos, &w.script("KpfBiState"), SIDE_B, &[P11], T0, w.payer(&w.b, &fb)).expect("B's close");
    let sl = ok("B's lie", &b, &w.keys);
    let lie_live = nth(&sl, 0, lie, LANDED);
    let (watch, _) = w.pointed(&lie_live, 2, &w.w, 51);
    // The attacker's side: its own position (C long, N short), C's right withdrawal, N's dispute of its price.
    let own = w.live_pos(w.two_of(&w.c, &w.n), 502);
    let (st, tk) = own.s.take(SIDE_A, 2 * KAS, &[P10], T0, own.value as i64).expect("C's withdrawal");
    let (_, s) = w.stated(&own, &st, &tk.said(), 52);
    let (hold, q) = w.pointed(&s, 2, &w.n, 53);
    assert!(copy_spent(&watch, &copy) && copy_spent(&hold, &copy), "both spend the one copy of KpfStmtDisputePoint");
    assert!(watch.tx.inputs.iter().all(|i| !hold.tx.inputs.iter().any(|j| j.previous_outpoint == i.previous_outpoint) || i.previous_outpoint == copy.op), "they share nothing but the copy");
    // The attacker's point lapses: both bonds back to its own keys.
    let lapsed = OLive { daa: DISPUTED, ..q.clone() };
    let fc = coin(&w.c, 54);
    let lp = ok("lapsed", &tb::bilateral_lapse(&w.lib, &lapsed, &copy, w.payer(&w.c, &fc)).expect("a lapse"), &w.keys);
    let m = lp.tx.outputs.len() - 1;
    let back = |k: usize| (lp.tx.outputs[k].script_public_key.clone(), lp.tx.outputs[k].value as i64);
    assert_eq!(back(m), (p2pk_spk(&xk(&w.n)), st.bond), "the disputer N's bond back");
    assert_eq!(back(m - 1), (p2pk_spk(&xk(&w.c)), st.bond), "the stater C's bond back");
    println!("IR3-4: W's dispute and the attacker's own dispute both spend copy {}:{}; the attacker's hold: its dispute's fee {} sompi, its lapse's {} sompi, {} sompi to the copy an operation; its bond of {} KAS back", copy.op.transaction_id, copy.op.index, hold.fee, lp.fee, ORACLE_FEE, st.bond / KAS);
    let _ = SIDE_B;
}
