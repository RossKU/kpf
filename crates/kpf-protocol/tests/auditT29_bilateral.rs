//! Review T29 at the engine: bilateral positions, step 2 (docs/DESIGN-BILATERAL-STEP2.md; its section 10 holds, section 11
//! is what was built). Independent of `bilateral_step2.rs`: its own generator (splitmix64) and seeds, its own forced
//! transactions. Each test says whether it shows the scripts sound or documents a defect as it stands (a test that
//! documents a defect PASSES while asserting the defective behaviour, and names the finding). Since the findings were
//! corrected (docs/DESIGN-BILATERAL-STEP2.md 13), every such test asserts the corrected behaviour against the same
//! attack: T29-1, T29-2 and T29-6 here; T29-3's test of two positions of one id is added.

use std::cell::RefCell;

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint, TransactionOutput, UtxoEntry};
use kaspa_consensus_core::Hash;
use kpf_protocol::cite;
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::{blake2b, sign_price, Attestation, CommitteeParams, EpochTable, Member, SignedPrice, EMPTY_TABLE};
use kpf_protocol::cross::{XTerms, SIDE_A, SIDE_B};
use kpf_protocol::oracle_build::{OBuilt, OLive, OPlan, OSigned};
use kpf_protocol::state::{sm8, LONG, SHORT};
use kpf_protocol::thin::{favours_up, price_right_sided};
use kpf_protocol::thin_build::{self as thb, hash_spk, Cited, LibScript, Payer};
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_build::{self as tb, bilateral_lib_genesis, bilateral_lib_scripts};
use kpf_protocol::tx::{bv, iv, Arg, KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

const KAS: i64 = 100_000_000;
/// The dispute period of the positions these tests state on (docs/DESIGN-STEP2-LEGS.md: a match asks 600 at the least
/// now; the positions are written by hand with the period of 50 these tests were written of).
const STATED_DAA: i64 = 50;
const SC: i64 = 100_000_000;
const P10: i64 = 1_000_000_000;
const T0: i64 = 6_500;
const LANDED: u64 = 6_510;
const DISPUTED: u64 = 6_520;
/// What every use of a copy leaves in it.
const ORACLE_FEE: i64 = 200_000;

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x29;
    TransactionOutpoint { transaction_id: TransactionId::from_bytes(b), index: 0 }
}
fn fund_at(key: [u8; 32], n: u32, daa: u64) -> KeyUtxo {
    KeyUtxo { outpoint: op(20_000 + n), amount: 2_000 * KAS as u64, daa, key }
}
fn coin(who: &Keypair, n: u32) -> Vec<KeyUtxo> {
    vec![fund_at(xk(who), n, 6_000)]
}

/// splitmix64: not `two_step2`'s xorshift.
struct Sm(u64);
impl Sm {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + (self.next() % ((hi - lo + 1) as u64)) as i64
    }
    fn pick<T: Copy>(&mut self, v: &[T]) -> T {
        v[(self.next() % v.len() as u64) as usize]
    }
    fn one_in(&mut self, n: u64) -> bool {
        self.next() % n == 0
    }
}

struct W {
    a: Keypair,
    b: Keypair,
    c: Keypair,
    n: Keypair,
    f: Keypair,
    w: Keypair,
    members: [Keypair; 3],
    keys: KeySet,
    lib: [u8; 32],
    scripts: Vec<LibScript>,
    oid: Hash,
    cid: Hash,
    market: CMarket,
    table: OLive<EpochTable>,
    chain: RefCell<Vec<(Hash, Hash)>>,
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
    fn two(&self, units: i64, x: i64, am: i64, bm: i64) -> Bilateral {
        let t = self.tpl();
        let l = BilateralOrder { tpl: t.hash(), owner: xk(&self.a), direction: LONG, left: units * SC, price: x, margin: am, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0 };
        let s = BilateralOrder { owner: xk(&self.b), direction: SHORT, margin: bm, ..l };
        // (docs/DESIGN-STEP2-LEGS.md: a template's dispute period is 600 at the least. The statements here keep the
        // period of 50 they were written of: a position written by hand, which no match writes now.)
        Bilateral { dispute_period: STATED_DAA, ..bilateral_match(&t, &l, am.max(NOTE_MIN), &s, bm.max(NOTE_MIN), units * SC, x).expect("the model's match").position }
    }
    /// A long 10 units at 10 KAS against B, 20 KAS of margin a side (bond 4 KAS at 1,000 basis points).
    fn base(&self) -> OLive<Bilateral> {
        at_daa(self, &self.two(10, P10, 20 * KAS, 20 * KAS), 40 * KAS, 6_000, 401)
    }
    fn who_of(&self, key: &[u8; 32]) -> &Keypair {
        [&self.a, &self.b, &self.c, &self.n, &self.f, &self.w].into_iter().find(|k| xk(k) == *key).expect("a key of the world")
    }
    fn stated(&self, position: &OLive<Bilateral>, st: &Statement, said: &[u8]) -> OLive<Statement> {
        let who = self.who_of(&st.stater_key);
        let f = coin(who, 30);
        let b = tb::bilateral_state(&self.lib, position, &self.script("KpfBiState"), st, said, self.payer(who, &f)).expect("a statement");
        let s = ok("a statement", &b, &self.keys);
        nth(&s, 0, *st, LANDED)
    }
    fn pointed(&self, st: &OLive<Statement>, point: i64, daa: u64) -> OLive<Pointed> {
        let f = coin(&self.w, 31);
        let (b, q) = tb::bilateral_point(&self.lib, st, &self.script("KpfStmtDisputePoint"), xk(&self.w), point, self.payer(&self.w, &f)).expect("a dispute");
        let s = ok("a dispute", &b, &self.keys);
        nth(&s, 0, q, daa)
    }
    fn cited(&self, price: i64) -> Cited {
        let market = self.market.id();
        let signed: Vec<SignedPrice> = self.members.iter().map(|k| sign_price(k, &self.cid.as_bytes(), &market, T0, price)).collect();
        let att = Attestation::collect(&self.table.s, &self.cid.as_bytes(), &market, T0, &signed).expect("a quorum");
        let funds = vec![fund_at(xk(&self.f), 90, 6_000)];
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
    let (a, b, c, n, f, w) = (kp(11), kp(12), kp(13), kp(14), kp(19), kp(15));
    let members = [kp(111), kp(112), kp(113)];
    let mut keys = KeySet::new();
    for k in [&a, &b, &c, &n, &f, &w] {
        keys.add_keypair(*k);
    }
    let cid = Hash::from_bytes([0x63; 32]);
    let market = CMarket::testnet(cid.as_bytes(), [0xd0; 32]);
    let rp = CommitteeParams::testnet();
    let mut table = EMPTY_TABLE;
    for (i, wt) in [30i64, 22, 15].iter().enumerate() {
        table[i] = Member { key: xk(&members[i]), weight: wt * KAS };
    }
    let table = OLive { s: EpochTable { members: table, total: 67 * KAS, from: 6_000, until: 9_000, quorum_bps: rp.quorum_bps, spread_bps: rp.spread_bps, pay: [0; 32] }, value: KAS as u64, id: Some(cid), op: op(20), daa: 6_000 };
    let funds = vec![fund_at(xk(&f), 1, 6_000)];
    // (A library of the twenty-eight of a reserve on either side too: 1,375 KAS at 11 KAS a copy.)
    let funds: Vec<kpf_protocol::tx::KeyUtxo> = funds.iter().map(|u| kpf_protocol::tx::KeyUtxo { amount: 2_000 * 100_000_000, ..u.clone() }).collect();
    let (g, lib) = bilateral_lib_genesis(1, 11 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = bilateral_lib_scripts(&gs.tx, 6_000);
    W { a, b, c, n, f, w, members, keys, lib, scripts, oid: Hash::from_bytes([0x62; 32]), cid, market, table, chain: RefCell::new(vec![]) }
}

fn terms() -> XTerms {
    XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 }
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
fn accepted(b: &OBuilt, keys: &KeySet) -> bool {
    run(b, keys).is_ok()
}
/// Refused by the script at input `i` (and by no transaction-level rule but mass).
fn refused_at(what: &str, b: &OBuilt, keys: &KeySet, i: usize) {
    match run(b, keys) {
        Err(No::Engine(inputs, tx)) => {
            let other: Vec<&String> = tx.iter().filter(|e| !e.starts_with("mass exceeds block limits")).collect();
            assert!(other.is_empty() && inputs.contains(&i), "{what}: refused, but not by input {i}: {inputs:?} {tx:?}");
        }
        Err(No::Builder(m)) => panic!("{what}: the builder, not the engine, refused it: {m}"),
        Ok(_) => panic!("{what}: ACCEPTED"),
    }
}
fn with_arg(b: &OBuilt, input: usize, i: usize, a: Arg) -> OBuilt {
    let mut c = b.clone();
    match &mut c.plans[input] {
        OPlan::Contract { args, .. } => args[i] = a,
        _ => panic!("input {input} is not a script"),
    }
    c
}
fn set_value(b: &OBuilt, i: usize, v: u64) -> OBuilt {
    let mut c = b.clone();
    c.tx.outputs[i].value = v;
    c
}
/// Input `i`'s UTXO landed at `node daa`.
fn with_daa(b: &OBuilt, i: usize, daa: u64) -> OBuilt {
    let mut c = b.clone();
    let e = &c.entries[i];
    c.entries[i] = UtxoEntry::new(e.amount, e.script_public_key.clone(), daa, false, e.covenant_id);
    c
}
fn swap_in(w: &W, b: &OBuilt, at: usize, h: &[u8; 32], daa: u64) -> OBuilt {
    let mut b = b.clone();
    b.entries[at] = UtxoEntry::new(b.entries[at].amount, hash_spk(&w.lib, h), daa, false, b.entries[at].covenant_id);
    if let OPlan::Contract { redeem, .. } = &mut b.plans[at] {
        *redeem = kpf_protocol::thin_artifacts::kit().object(&w.lib, h);
    }
    b
}
fn at(x: i64) -> Vec<i64> {
    vec![x]
}
fn at_daa(w: &W, x: &Bilateral, held: i64, daa: u64, n: u32) -> OLive<Bilateral> {
    OLive { s: x.clone(), value: held as u64, id: Some(w.oid), op: op(n), daa }
}
fn spk(k: &[u8; 32]) -> kaspa_consensus_core::tx::ScriptPublicKey {
    kpf_protocol::tx::p2pk_spk(k)
}
/// What output pays to `k` in all.
fn paid_to(sg: &OSigned, k: &[u8; 32]) -> i64 {
    sg.tx.outputs.iter().filter(|o| o.script_public_key == spk(k)).map(|o| o.value as i64).sum()
}

fn raw_stated(x: &Bilateral, kind: i64, tk: &PosWithdraw, outs: Outs, t0: i64, held: i64, stater_key: [u8; 32]) -> Statement {
    Statement { position: x.bound(kind, tk.side, t0).hash(), dispute_period: x.dispute_period, max_delay: x.t.late_daa, kind, t0, arg: tk.arg(), outs, bond: x.bond_of(stater_of(kind, tk.side)), stater_key, held }
}
fn take_outs(b: &Bilateral, side: i64, amount: i64, rows: &[Row], held: i64, stater_key: [u8; 32]) -> Outs {
    let after = b.took(side, amount, rows).unwrap_or_else(|| Bilateral { a_margin: 0, ..b.clone() });
    Outs::of(&[Out { key: false, to: after.hash(), value: held - amount }, Out { key: true, to: stater_key, value: amount }]).expect("the withdrawal's outputs")
}
fn raw_take(x: &Bilateral, side: i64, amount: i64, p: i64, t0: i64, held: i64) -> (Statement, PosWithdraw) {
    let tk = PosWithdraw { side, amount, rows: x.trace(&at(p)), skip: 0, leave: None };
    let key = x.key_of(side).expect("a side");
    let b = x.bound(KIND_POSITION_WITHDRAW, side, t0);
    let outs = take_outs(&b, side, amount, &tk.rows, held, key);
    (raw_stated(x, KIND_POSITION_WITHDRAW, &tk, outs, t0, held, key), tk)
}
#[allow(clippy::too_many_arguments)]
fn raw_end(x: &Bilateral, kind: i64, side: i64, p: i64, fee: i64, pays: &[([u8; 32], i64)], t0: i64, held: i64, stater_key: [u8; 32]) -> (Statement, PosWithdraw) {
    let l = &x.legs[0];
    let tk = PosWithdraw { side, amount: fee, rows: x.trace_without(&at(p), 1), skip: 1, leave: Some((kpf_protocol::reserve::Head::of(l), kpf_protocol::reserve::units_of(l))) };
    let outs = Outs::of(&pays.iter().map(|(k, v)| Out { key: true, to: *k, value: *v }).collect::<Vec<_>>()).expect("the end's outputs");
    (raw_stated(x, kind, &tk, outs, t0, held, stater_key), tk)
}
fn pointed_raw(w: &W, st: &Statement, point: i64, n: u32) -> OLive<Pointed> {
    let q = Pointed { st: *st, disputer: xk(&w.w), point };
    OLive { value: (st.held + 2 * st.bond) as u64, s: q, id: Some(w.oid), op: op(n), daa: DISPUTED }
}
/// The end twin run on a disputed point 0 of `st`, with the verdict `verdict`: accepted?
fn end_runs(w: &W, x: &Bilateral, st: &Statement, tk: &PosWithdraw, verdict: bool, n: u32) -> bool {
    let q = pointed_raw(w, st, 0, n);
    let on = x.bound(st.kind, tk.side, st.t0);
    let name = tb::end_answer_name(st.kind, tk);
    let (b, _) = tb::bilateral_answer_withdraw(&w.lib, &q, &on, tk, &w.script(name), xk(&w.c), w.payer(&w.c, &coin(&w.c, 33)), Some(verdict)).expect("an answer");
    accepted(&b, &w.keys)
}
fn end_is(w: &W, what: &str, x: &Bilateral, st: &Statement, tk: &PosWithdraw, right: bool) {
    assert!(end_runs(w, x, st, tk, right, 500), "{what}: the end twin refuses the verdict {right}");
    assert!(!end_runs(w, x, st, tk, !right, 501), "{what}: the end twin takes the verdict {}", !right);
}
fn state_build(w: &W, position: &OLive<Bilateral>, st: &Statement, said: &[u8]) -> OBuilt {
    let who = w.who_of(&st.stater_key);
    tb::bilateral_state(&w.lib, position, &w.script("KpfBiState"), st, said, w.payer(who, &coin(who, 34))).expect("built")
}
fn states(w: &W, position: &OLive<Bilateral>, st: &Statement, said: &[u8]) -> bool {
    accepted(&state_build(w, position, st, said), &w.keys)
}

// ======================================================================================== T29-1 (high)

/// T29-1 (corrected: docs/DESIGN-BILATERAL-STEP2.md 13): the bond of every statement and of every dispute is of twice
/// the lesser margin (`KpfBiState`; `KpfStmtDisputePoint` posts the statement's), not of the pot. The reviewer's attack: B adds
/// 900 KAS to its OWN margin (its coins stay its own), nobody signing. A's close alone still posts 4 KAS (the 94 KAS
/// the pot would ask is refused). B states a false close alone paying the whole position to itself, posting 4 KAS; A
/// disputes it posting 4 KAS (a sompi less is refused), it is answered wrong at its end, the position comes back with
/// B's time written, A has its bond back and whoever answered half of B's; A then closes alone, posting 4 KAS, for
/// its 20 KAS. Harmless: what B adds to itself moves no bond.
#[test]
fn t29_1_bond_follows_a_pot_either_side_raises() {
    let w = world();
    let pos = w.base();
    let x = &pos.s;
    assert_eq!((x.bond_of(SIDE_A), x.bond_of(SIDE_B)), (4 * KAS, 4 * KAS));
    let (ab, added) = tb::bilateral_deposit(&w.lib, &pos, &w.script("KpfBiDeposit"), SIDE_B, 900 * KAS, w.payer(&w.b, &coin(&w.b, 410))).expect("an addition");
    let sg = ok("B adds 900 KAS to its own margin, nobody signing", &ab, &w.keys);
    let big = nth(&sg, 0, added.clone(), 6_100);
    let held = big.value as i64;
    assert_eq!((added.a_margin, added.b_margin), (20 * KAS, 920 * KAS));
    // A's close alone at the entry's price: the bond is 4 KAS still, and the pot's 94 KAS is refused.
    let (lst, ltk, e) = added.leave(SIDE_A, &at(P10), T0, held).expect("A closes alone");
    assert_eq!((lst.bond, e.pay_a, e.pay_b), (4 * KAS, 20 * KAS, 920 * KAS));
    assert!(states(&w, &big, &lst, &ltk.said()), "A's close with a bond of 4 KAS");
    assert!(!states(&w, &big, &Statement { bond: 94 * KAS, ..lst }, &ltk.said()), "A's close with the pot's bond");
    // B's false close alone: the whole position to B.
    let (fst, ftk) = raw_end(&added, KIND_POSITION_CLOSE, SIDE_B, P10, 0, &[(x.b_key, held)], T0, held, x.b_key);
    assert_eq!(fst.bond, 4 * KAS);
    assert!(!states(&w, &big, &Statement { bond: 94 * KAS, ..fst }, &ftk.said()), "B's close with the pot's bond");
    let on = added.bound(KIND_POSITION_CLOSE, SIDE_B, T0);
    assert!(!on.end_right(KIND_POSITION_CLOSE, &ftk, &fst.stater_key, &fst.outs, held), "the model: wrong at its end");
    let s = w.stated(&big, &fst, &ftk.said());
    // A's dispute posts B's bond, 4 KAS: a sompi less is refused.
    let (db, q) = tb::bilateral_point(&w.lib, &s, &w.script("KpfStmtDisputePoint"), xk(&w.a), 0, w.payer(&w.a, &coin(&w.a, 411))).expect("a dispute");
    let dsg = ok("A's dispute posting 4 KAS", &db, &w.keys);
    assert_eq!(dsg.tx.outputs[0].value, s.value + 4 * KAS as u64);
    refused_at("A's dispute posting a sompi less than 4 KAS", &set_value(&db, 0, s.value + 4 * KAS as u64 - 1), &w.keys, 1);
    // Answered wrong at its end: the position again, B's time written; A's bond back, half of B's to who answered.
    let pq = nth(&dsg, 0, q, DISPUTED);
    let (b, right) = tb::bilateral_answer_withdraw(&w.lib, &pq, &on, &ftk, &w.script("KpfBiAnswerClose"), xk(&w.c), w.payer(&w.c, &coin(&w.c, 412)), None).expect("an answer");
    assert!(!right);
    let sg = ok("B's false close answered wrong", &b, &w.keys);
    assert_eq!(sg.tx.outputs[0].script_public_key, hash_spk(&w.lib, &on.hash()), "the position again, B's time written");
    assert_eq!(sg.tx.outputs[0].value as i64, held);
    assert_eq!(paid_to(&sg, &x.a_key), 4 * KAS, "A's bond back");
    assert!(paid_to(&sg, &xk(&w.c)) >= 2 * KAS, "half of B's bond to who answered");
    // A closes alone at once, posting 4 KAS, for its 20 KAS. (Review T31-9: a bilateral statement is of a time of the members' grid: of T0, where it was T0 + 1.)
    let back = nth(&sg, 0, on.clone(), 7_000);
    let (l2, lt2, e2) = on.leave(SIDE_A, &at(P10), T0, held).expect("A closes");
    assert_eq!((l2.bond, e2.pay_a), (4 * KAS, 20 * KAS));
    assert!(states(&w, &back, &l2, &lt2.said()), "A's close after B's false one");
    println!("T29-1 corrected: after B adds 900 KAS to itself, every statement and dispute posts {} KAS (A's margin: 20 KAS); B's false close cost it {} KAS", lst.bond as f64 / KAS as f64, fst.bond as f64 / KAS as f64);
}

/// T29-1, what the lesser margin leaves (measured; docs/DESIGN-BILATERAL-STEP2.md 13): a side lowers the bond only by
/// lowering its OWN margin, here by a right take down to its floor at the entry's price (5.5 KAS: the maintenance with
/// the tolerance, above the 5 KAS B asked of A). A's next statement then posts 1.1 KAS where the pot's rule asked 2.55,
/// and B's dispute of it the same: A's false close alone paying itself the whole position (B's 20 KAS among it) stakes
/// 1.1 KAS, is stated at A's time and not before, and is answered wrong; the pot's bond is refused. A watched B loses
/// nothing and pays less to dispute; against a B that does not watch no bond ever helped (an undisputed statement is
/// applied and its bond goes back).
#[test]
fn t29_1_small_bond_by_a_withdrawal() {
    let w = world();
    let pos = w.base();
    let x = &pos.s;
    let held = pos.value as i64;
    let max = x.take_max(SIDE_A, &at(P10));
    assert_eq!(max, 145 * KAS / 10);
    let (st, tk) = x.take(SIDE_A, max, &at(P10), T0, held).expect("A's right take down to its floor");
    let s = w.stated(&pos, &st, &tk.said());
    let sg = ok("applied", &tb::bilateral_apply(&w.lib, &s, &w.script("KpfStmtApply"), w.payer(&w.f, &coin(&w.f, 413))).expect("applied"), &w.keys);
    let after = x.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0).took(SIDE_A, max, &tk.rows).expect("taken");
    // (Since several legs a stater's time is written odd, the rule's and one DAA more: docs/DESIGN-STEP2-LEGS.md, L1. The
    // last grid time before it is the rule's own, and the first at or after it 100 DAA later.)
    assert_eq!((after.a_margin, after.b_margin, after.a_cooldown), (55 * KAS / 10, 20 * KAS, T0 + 401));
    let next = nth(&sg, 0, after.clone(), 7_000);
    let nh = next.value as i64;
    let pot = after.pot();
    let pot_rule = (pot / 10_000) * after.bond_bps + ((pot % 10_000) * after.bond_bps) / 10_000;
    assert_eq!((after.bond_of(SIDE_A), pot_rule), (11 * KAS / 10, 255 * KAS / 100));
    // A's false close alone: the whole position to A, before its time and at it. (Review T31-9: a bilateral statement is of a time of the members' grid: the last
    // time of the grid before A's, where it was a DAA before it.)
    for (t1, at_its_time) in [(T0 + 400, false), (T0 + 500, true)] {
        let (fst, ftk) = raw_end(&after, KIND_POSITION_CLOSE, SIDE_A, P10, 0, &[(x.a_key, nh)], t1, nh, x.a_key);
        assert_eq!(fst.bond, 11 * KAS / 10);
        assert_eq!(states(&w, &next, &fst, &ftk.said()), at_its_time, "A's false close at {t1}");
        if at_its_time {
            assert!(!states(&w, &next, &Statement { bond: pot_rule, ..fst }, &ftk.said()), "the pot's bond");
            end_is(&w, "A's false close after its withdrawal", &after, &fst, &ftk, false);
        }
    }
    println!("T29-1 residual: after a right take to its floor A states for {} KAS (the pot's rule: {} KAS) against B's {} KAS", 1.1, pot_rule as f64 / KAS as f64, after.b_margin / KAS);
}

// ======================================================================================== the committee-less path

/// Item 5 with T29-6 corrected (docs/DESIGN-BILATERAL-STEP2.md 13): a withdrawal's outputs are held when stated to those its
/// end holds it to. The reviewer's false takes are refused by `KpfBiState` and by the model: a first entry of flag 1
/// (the position ended, all to A); a bilateral anchor written where the position goes on (an order was placed through it);
/// the position with C for B's key (it was closed by A and C); and the position with B's time, a counter margin, the time at
/// will or A's key moved. What an undisputed false withdrawal still does, said in KAS: it lies of its amount and its last
/// row (here the price, 12 KAS where the committee says 10: B's 20 KAS moved to A and taken out), and writes this
/// position and nothing else, its keys, counter margins, prices and B's time as they were. Kinds 4 and 3 as designed: the side
/// that does not watch loses its whole margin, 20 KAS.
#[test]
fn t29_unwatched_false_statements() {
    let w = world();
    let pos = w.base();
    let x = &pos.s;
    let held = pos.value as i64;
    let settle = |st: &Statement, tk: &PosWithdraw, n: u32| -> OSigned {
        let s = w.stated(&pos, st, &tk.said());
        ok("applied", &tb::bilateral_apply(&w.lib, &s, &w.script("KpfStmtApply"), w.payer(&w.f, &coin(&w.f, n))).expect("applied"), &w.keys)
    };
    let p = P10;
    let tk = PosWithdraw { side: SIDE_A, amount: PAY_MIN, rows: x.trace(&at(p)), skip: 0, leave: None };
    let refused_take = |outs: Outs, what: &str| {
        let st = raw_stated(x, KIND_POSITION_WITHDRAW, &tk, outs, T0, held, x.a_key);
        assert!(change_refusal(x, KIND_POSITION_WITHDRAW, T0, &tk.said(), &st.outs.bytes(), &x.a_key, held).is_some(), "{what}: the model");
        assert!(!states(&w, &pos, &st, &tk.said()), "{what}: KpfBiState");
    };
    // Kind 2, first flag 1: the position would end, all to A.
    refused_take(Outs::of(&[Out { key: true, to: x.a_key, value: held }]).unwrap(), "a withdrawal of flag 1");
    // Kind 2, flag 0, a bilateral anchor in the position's place.
    refused_take(Outs::of(&[Out { key: false, to: anchor_bilateral_hash(), value: KAS }, Out { key: true, to: x.a_key, value: held - KAS }]).unwrap(), "a bilateral anchor written");
    // Kind 2, flag 0, the position with C for B's key, and the position with one field moved.
    let right = x.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0).took(SIDE_A, PAY_MIN, &tk.rows).expect("the withdrawal");
    refused_take(Outs::of(&[Out { key: false, to: Bilateral { b_key: xk(&w.c), ..x.clone() }.hash(), value: held }]).unwrap(), "the position with C for B's key, all of it");
    for (bad, what) in [(Bilateral { b_key: xk(&w.c), ..right.clone() }, "C for B's key"), (Bilateral { a_key: xk(&w.c), ..right.clone() }, "C for A's key"), (Bilateral { b_cooldown: 9_999, ..right.clone() }, "B's time moved"), (Bilateral { a_counter_margin: right.a_counter_margin + 1, ..right.clone() }, "a counter margin moved"), (Bilateral { cooldown: 7_777, ..right.clone() }, "the position cooldown moved"), (Bilateral { a_cooldown: right.a_cooldown - 1, ..right.clone() }, "A's time a DAA less")] {
        refused_take(Outs::of(&[Out { key: false, to: bad.hash(), value: held - PAY_MIN }, Out { key: true, to: x.a_key, value: PAY_MIN }]).unwrap(), what);
    }
    // The take as its end holds it: stated.
    let good = raw_stated(x, KIND_POSITION_WITHDRAW, &tk, Outs::of(&[Out { key: false, to: right.hash(), value: held - PAY_MIN }, Out { key: true, to: x.a_key, value: PAY_MIN }]).unwrap(), T0, held, x.a_key);
    assert!(states(&w, &pos, &good, &tk.said()), "the withdrawal as its end holds it");
    // What an undisputed false withdrawal still does: a false price. Right at its end at 11 KAS, wrong at its price.
    // (Since several legs, at 11 KAS where it was 12: at 12 B has nothing left, and a withdrawal that leaves the other side
    // to be liquidated is wrong at its end: docs/DESIGN-STEP2-LEGS.md 3.4, STEP2 16. At 11 B keeps 10 KAS of 110.)
    let p12 = P10 * 11 / 10;
    let (st, ftk) = x.take(SIDE_A, x.take_max(SIDE_A, &at(p12)), &at(p12), T0, held).expect("right at its end at 11 KAS");
    let wrong = x.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0).wrong_point(KIND_POSITION_WITHDRAW, &ftk, &st.stater_key, &st.outs, held, &at(p));
    assert!(wrong.is_some_and(|pt| pt > 0), "wrong at a row or a price, not at its end: {wrong:?}");
    let sg = settle(&st, &ftk, 420);
    let after = x.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0).took(SIDE_A, ftk.amount, &ftk.rows).expect("taken");
    assert_eq!(sg.tx.outputs[0].script_public_key, hash_spk(&w.lib, &after.hash()), "this position and nothing else");
    // (B's time raised by A's applied withdrawal: docs/DESIGN-EXIT-ONE.md, 2.2 (D).)
    assert_eq!((after.b_margin, after.a_key, after.b_key, after.b_cooldown, after.a_counter_margin, after.b_counter_margin, after.birth), (10 * KAS, x.a_key, x.b_key, raised_time(x.b_cooldown, T0), x.a_counter_margin, x.b_counter_margin, x.birth));
    assert_eq!(paid_to(&sg, &x.a_key) - st.bond, ftk.amount, "10 KAS of B's moved to A by the price, and taken out");
    // Kind 4 by A, kind 3 by B (on A, who stands well above its maintenance).
    let (st, tk) = raw_end(x, KIND_POSITION_CLOSE, SIDE_A, p, 0, &[(x.a_key, held)], T0, held, x.a_key);
    let sg = settle(&st, &tk, 425);
    assert_eq!(paid_to(&sg, &x.b_key), 0, "a close alone: B loses 20 KAS");
    let (st, tk) = raw_end(x, KIND_POSITION_LIQUIDATE, SIDE_A, p, 0, &[(x.b_key, held)], T0, held, x.b_key);
    let sg = settle(&st, &tk, 426);
    assert_eq!(paid_to(&sg, &x.a_key), 0, "a step: A loses 20 KAS");
}

// ======================================================================================== the time a side (U2, i)

/// Item 2 (sound): the time is written when stated and every way a statement ends keeps it: settled, answered wrong,
/// lapsed, late (landed a DAA before its time or a DAA past its max delay), dismissed and then applied at once, and
/// answered right twice (end, row) and then applied. A statement whose position has the time not written, written a
/// DAA lower, or written at the other side's place, is refused; a withdrawal whose outputs write the position with the
/// stater's time unwritten, the other side's time moved or the position cooldown moved is answered wrong (model and
/// engine).
#[test]
fn t29_time_a_side() {
    let w = world();
    let pos = w.base();
    let x = &pos.s;
    let held = pos.value as i64;
    let p = P10 * 11 / 10;
    let bound = x.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0);
    let (st, tk) = x.take(SIDE_A, KAS, &at(p), T0, held).expect("a withdrawal");
    assert!(states(&w, &pos, &st, &tk.said()));
    for (bad, what) in [(x.clone(), "not written"), (Bilateral { a_cooldown: bound.a_cooldown - 1, ..bound.clone() }, "a DAA lower"), (Bilateral { b_cooldown: bound.a_cooldown, ..x.clone() }, "at B's place")] {
        assert!(!states(&w, &pos, &Statement { position: bad.hash(), ..st }, &tk.said()), "the time {what}");
    }
    // The outputs of a withdrawal: the stater's time unwritten, B's moved, the position cooldown moved.
    let after = bound.took(SIDE_A, KAS, &tk.rows).unwrap();
    for (bad, what) in [(x.took(SIDE_A, KAS, &tk.rows).unwrap(), "A's time unwritten"), (Bilateral { b_cooldown: 1, ..after.clone() }, "B's time moved"), (Bilateral { cooldown: 7_777, ..after.clone() }, "the position cooldown moved"), (Bilateral { a_cooldown: after.a_cooldown + 1, ..after.clone() }, "A's time a DAA more")] {
        let outs = Outs::of(&[Out { key: false, to: bad.hash(), value: held - KAS }, Out { key: true, to: x.a_key, value: KAS }]).unwrap();
        let s2 = Statement { outs, ..st };
        assert!(!bound.end_right(KIND_POSITION_WITHDRAW, &tk, &s2.stater_key, &s2.outs, held), "{what}: the model");
        end_is(&w, what, x, &s2, &tk, false);
    }
    // Each end, and what A may state after it.
    let s = w.stated(&pos, &st, &tk.said());
    let a_after = |sg: &OSigned, want: &Bilateral, what: &str| {
        assert_eq!(sg.tx.outputs[0].script_public_key, hash_spk(&w.lib, &want.hash()), "{what}: the position with A's time");
        assert_eq!(want.a_cooldown, T0 + 401);
        let again = at_daa(&w, want, sg.tx.outputs[0].value as i64, 7_000, 430);
        // (Review T31-9: a bilateral statement is of a time of the members' grid: the last time of the grid before A's, where it was a DAA before it.)
        // (Since several legs a stater's time is written odd, the rule's and one DAA more: docs/DESIGN-STEP2-LEGS.md, L1. The
        // last grid time before it is the rule's own, and the first at or after it 100 DAA later.)
        let (r1, rt1) = raw_take(want, SIDE_A, PAY_MIN, p, T0 + 400, again.value as i64);
        assert!(!states(&w, &again, &r1, &rt1.said()), "{what}: A again before its time");
        let (r2, rt2) = raw_take(want, SIDE_A, PAY_MIN, p, T0 + 500, again.value as i64);
        assert!(states(&w, &again, &r2, &rt2.said()), "{what}: A at its time");
    };
    let sg = ok("settled", &tb::bilateral_apply(&w.lib, &s, &w.script("KpfStmtApply"), w.payer(&w.f, &coin(&w.f, 431))).expect("settled"), &w.keys);
    a_after(&sg, &after, "settled");
    // Late: built for a landing a DAA past its max delay; run at each landing about the two edges. (Since 3 December
    // 2026 a late one on a bilateral position has most of its bond back, 0.1 KAS to whoever ends it and a quarter of the
    // rest to the other side's margin, and one of a time ahead does not: the void of a landing a DAA before its time is
    // built for that landing, and the late one's split is refused there. Docs/DESIGN-STEP3-OFFERED.md, "A statement that
    // lands late on a bilateral position gives most of its bond back".)
    let late = tb::bilateral_void(&w.lib, &OLive { daa: (T0 + 101) as u64, ..s.clone() }, &bound, &w.script("KpfStmtVoid"), xk(&w.c), w.payer(&w.c, &coin(&w.c, 432))).expect("late");
    let ahead = tb::bilateral_void(&w.lib, &OLive { daa: (T0 - 1) as u64, ..s.clone() }, &bound, &w.script("KpfStmtVoid"), xk(&w.c), w.payer(&w.c, &coin(&w.c, 432))).expect("ahead");
    assert!(!accepted(&with_daa(&late, 0, (T0 - 1) as u64), &w.keys), "a time ahead ended with the late split");
    let settle = tb::bilateral_apply(&w.lib, &OLive { daa: (T0 + 50) as u64, ..s.clone() }, &w.script("KpfStmtApply"), w.payer(&w.f, &coin(&w.f, 433))).expect("in time");
    for (daa, in_time) in [(T0 - 1, false), (T0, true), (T0 + 100, true), (T0 + 101, false)] {
        let void = if daa < T0 { &ahead } else { &late };
        assert_eq!(accepted(&with_daa(void, 0, daa as u64), &w.keys), !in_time, "late at {daa}");
        assert_eq!(accepted(&with_daa(&settle, 0, daa as u64), &w.keys), in_time, "settled at {daa}");
        assert_eq!(st.in_time(daa as u64), in_time, "the model at {daa}");
    }
    let sg = ok("ended as late, landed before its time", &with_daa(&ahead, 0, (T0 - 1) as u64), &w.keys);
    a_after(&sg, &bound, "late");
    // Dismissed: the statement stands again and is applied at once.
    let q = w.pointed(&s, 2, DISPUTED);
    let tardy = OLive { daa: (st.last_dispute() + 1) as u64, ..q.clone() };
    ok("dismissed", &tb::bilateral_dismiss(&w.lib, &tardy, &w.script("KpfStmtDisputePoint"), xk(&w.c), w.payer(&w.c, &coin(&w.c, 434))).expect("dismissed"), &w.keys);
    let again = OLive { s: st.again(), value: s.value, id: s.id, op: op(435), daa: (st.last_dispute() + 1) as u64 };
    let sg = ok("applied at once", &tb::bilateral_apply(&w.lib, &again, &w.script("KpfStmtApply"), w.payer(&w.f, &coin(&w.f, 436))).expect("applied"), &w.keys);
    a_after(&sg, &after, "dismissed, then applied");
    // Answered right at its end, disputed again at its row, answered right, applied.
    let q0 = w.pointed(&s, 0, DISPUTED);
    let (b, right) = tb::bilateral_answer_withdraw(&w.lib, &q0, &bound, &tk, &w.script("KpfBiAnswerWithdraw"), xk(&w.c), w.payer(&w.c, &coin(&w.c, 437)), None).expect("an answer");
    assert!(right);
    let sg = ok("the end answered right", &b, &w.keys);
    let s1 = nth(&sg, 0, st.again(), DISPUTED + 1);
    let q1 = w.pointed(&s1, 1, DISPUTED + 2);
    let (b, right) = tb::bilateral_answer_row(&w.lib, &q1, &tk, 1, &[0; 32], &x.legs[0], &w.script("KpfStmtAnswerRow"), xk(&w.c), w.payer(&w.c, &coin(&w.c, 438)), None).expect("a row");
    assert!(right);
    let sg = ok("the row answered right", &b, &w.keys);
    let s2 = nth(&sg, 0, st.again(), DISPUTED + 3);
    let sg = ok("applied", &tb::bilateral_apply(&w.lib, &s2, &w.script("KpfStmtApply"), w.payer(&w.f, &coin(&w.f, 439))).expect("applied"), &w.keys);
    a_after(&sg, &after, "answered right twice, then applied");
}

/// Item 2, the longest hold (measured, sound to section 10's bound with an answering committee): B holds A's close
/// with a right take of 0.1 KAS out of its own surplus (nothing lost but fees), landed at the end of its max delay and
/// applied a dispute period later: 150 DAA of every 400 at this template (max delay 100, period 50), below the bound of
/// one life (200) in two. While B's take stands A states nothing; once it is applied A states at once; B states again
/// only 400 DAA after its time.
#[test]
fn t29_longest_hold() {
    let w = world();
    let pos = w.base();
    let x = &pos.s;
    let held = pos.value as i64;
    let p = P10;
    let (bst, btk) = x.take(SIDE_B, PAY_MIN, &at(p), T0, held).expect("B's right take of 0.1 KAS");
    let s = w.stated(&pos, &bst, &btk.said());
    // A's close on the position while B's take stands: the position is not there. (Review T31-9: a bilateral statement is of a time of the members' grid: of T0,
    // where it was T0 + 1.)
    let (lst, ltk, _) = x.leave(SIDE_A, &at(p), T0, held).expect("A's close");
    let b = state_build(&w, &pos, &lst, &ltk.said());
    refused_at("A's close while B's take stands", &swap_in(&w, &b, 0, &bst.hash(), LANDED), &w.keys, 1);
    // Applied; A at once, B only from its time.
    let sg = ok("B's take applied", &tb::bilateral_apply(&w.lib, &s, &w.script("KpfStmtApply"), w.payer(&w.f, &coin(&w.f, 440))).expect("applied"), &w.keys);
    let after = x.bound(KIND_POSITION_WITHDRAW, SIDE_B, T0).took(SIDE_B, PAY_MIN, &btk.rows).unwrap();
    let next = nth(&sg, 0, after.clone(), 6_600);
    let (l2, lt2, _) = after.leave(SIDE_A, &at(p), T0 + 100, next.value as i64).expect("A at once");
    assert!(states(&w, &next, &l2, &lt2.said()));
    // (Review T31-9: a bilateral statement is of a time of the members' grid: the last time of the grid before B's, where it was a DAA before it.)
    // (Since several legs a stater's time is written odd, the rule's and one DAA more: docs/DESIGN-STEP2-LEGS.md, L1. The
    // last grid time before it is the rule's own, and the first at or after it 100 DAA later.)
    let (b2, bt2) = raw_take(&after, SIDE_B, PAY_MIN, p, T0 + 400, next.value as i64);
    assert!(!states(&w, &next, &b2, &bt2.said()), "B before its time");
    let life = x.t.late_daa + 2 * x.dispute_period;
    let hold = x.t.late_daa + x.dispute_period;
    println!("the longest hold of a right take: {hold} DAA of every {} (a life is {life}); its price: fees and 0.002 KAS a use, the 0.1 KAS taken is B's own", 2 * life);
    assert!(hold <= life && after.b_cooldown - T0 == 2 * life + 1);
}

// ======================================================================================== a step (U2, iii)

/// Item 3 (sound): a step on A by A's key, a step on B by B's key, are refused; a step on B by A is stated; a step
/// (a liquidation of the whole, at prices where no step of the leg restores the side since build STEP,
/// docs/DESIGN-LAYOUT-W3.md 2.1: 8.02 and 11.98)
/// on A where A stands above its maintenance is answered wrong: the position comes back with B's (the liquidator's)
/// time written, B's bond lost (half to whoever answered), the disputer's back; A states at once, B only from its
/// time. A step and a withdrawal spend the same output (whichever lands first).
#[test]
fn t29_liquidation_by_the_other_side() {
    let w = world();
    let pos = w.base();
    let x = &pos.s;
    let held = pos.value as i64;
    let (sst, stk, _) = x.liq(SIDE_A, &at(P10 * 802 / 1_000), T0, held).expect("a step on A");
    assert!(states(&w, &pos, &sst, &stk.said()));
    assert!(!states(&w, &pos, &Statement { stater_key: x.a_key, position: Bilateral { a_cooldown: T0 + 401, ..x.clone() }.hash(), ..sst }, &stk.said()), "A steps itself");
    let (bs, bk, _) = x.liq(SIDE_B, &at(P10 * 1_198 / 1_000), T0, held).expect("a step on B by A");
    assert_eq!(bs.stater_key, x.a_key);
    assert!(states(&w, &pos, &bs, &bk.said()), "A steps B");
    assert!(!states(&w, &pos, &Statement { stater_key: x.b_key, position: Bilateral { b_cooldown: T0 + 401, ..x.clone() }.hash(), ..bs }, &bk.said()), "B steps itself");
    // A wrong step on A (A at 20 KAS of 100 KAS of worth).
    let fee = 50_000_000;
    let (st, tk) = raw_end(x, KIND_POSITION_LIQUIDATE, SIDE_A, P10, fee, &[(x.a_key, 20 * KAS - fee), (x.b_key, 20 * KAS), (x.b_key, fee)], T0, held, x.b_key);
    assert!(states(&w, &pos, &st, &tk.said()), "stated: KpfBiState reads no price");
    let s = w.stated(&pos, &st, &tk.said());
    let q = w.pointed(&s, 0, DISPUTED);
    let on = x.bound(KIND_POSITION_LIQUIDATE, SIDE_A, T0);
    let (b, right) = tb::bilateral_answer_withdraw(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerClose"), xk(&w.c), w.payer(&w.c, &coin(&w.c, 450)), None).expect("an answer");
    assert!(!right);
    let sg = ok("a wrong step answered wrong", &b, &w.keys);
    assert_eq!(sg.tx.outputs[0].script_public_key, hash_spk(&w.lib, &on.hash()));
    assert_eq!((on.a_cooldown, on.b_cooldown), (0, T0 + 401), "the liquidator's time written (odd: docs/DESIGN-STEP2-LEGS.md, L1)");
    assert_eq!((paid_to(&sg, &xk(&w.w)), paid_to(&sg, &xk(&w.c)) >= st.bond / 2), (st.bond, true), "the disputer's bond back, half B's to who answered");
    let back = nth(&sg, 0, on.clone(), 7_000);
    // (Review T31-9: a bilateral statement is of a time of the members' grid: A at T0 and B at the last time of the grid before its own, where they were T0 + 1
    // and a DAA before it.)
    let (a1, at1) = raw_take(&on, SIDE_A, PAY_MIN, P10 * 11 / 10, T0, back.value as i64);
    assert!(states(&w, &back, &a1, &at1.said()), "A at once");
    let (b1, bt1) = raw_end(&on, KIND_POSITION_LIQUIDATE, SIDE_A, P10 * 802 / 1_000, 0, &[(x.b_key, held)], T0 + 400, back.value as i64, x.b_key);
    assert!(!states(&w, &back, &b1, &bt1.said()), "B before its time");
    // A step and a withdrawal spend the same output.
    let tb_ = state_build(&w, &pos, &x.take(SIDE_A, KAS, &at(P10 * 11 / 10), T0, held).unwrap().0, &x.take(SIDE_A, KAS, &at(P10 * 11 / 10), T0, held).unwrap().1.said());
    let sb = state_build(&w, &pos, &sst, &stk.said());
    assert_eq!(tb_.tx.inputs[0].previous_outpoint, sb.tx.inputs[0].previous_outpoint);
}

// ======================================================================================== the twins against their patterns

/// Item 1 and item 9 (sound at the engine; checks `two_step2` does not exercise): `KpfBiAnswerWithdraw` answers wrong a withdrawal
/// that leaves its leg out (skip 1; its row is right by `KpfStmtAnswerRow`, so the end's check is the only one) and a withdrawal
/// on a position of count 2; `KpfBiAnswerClose` answers wrong an end that names leg 0 or leg 2; the generic scripts and
/// the twins shown a statement's kind as another are refused at their hash (`KpfBiAnswerClose` kind 4 for 3 and 2 for 3,
/// `KpfStmtAnswerRow`, `KpfStmtApply`, `KpfStmtVoid`, `KpfStmtDisputePoint`); `KpfBiAnswerPrice` shown kind 7 (its pattern's
/// covered branch) is refused; `KpfBiState` refuses outputs of five entries, outputs of 42 bytes, and a statement
/// holding a sompi less than the position and its bond.
#[test]
fn t29_twins_and_patterns() {
    let w = world();
    let pos = w.base();
    let x = &pos.s;
    let held = pos.value as i64;
    let p = P10 * 11 / 10;
    // A take that leaves its leg out: the position would go on with no leg.
    let rows = x.trace_without(&at(p), 1);
    let l0 = &x.legs[0];
    let tk = PosWithdraw { side: SIDE_A, amount: KAS, rows: rows.clone(), skip: 1, leave: Some((kpf_protocol::reserve::Head::of(l0), kpf_protocol::reserve::units_of(l0))) };
    let b0 = x.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0);
    let last = rows[0];
    let next = Bilateral { a_margin: x.a_margin + last.gain - KAS, b_margin: x.b_margin - last.gain, ..b0.clone() };
    let h = blake2b(&[[0x20u8].to_vec(), blake2b(&[x.terms(), [0x20u8].to_vec(), last.h.to_vec()].concat()).to_vec(), next.moving()].concat());
    let outs = Outs::of(&[Out { key: false, to: h, value: held - KAS }, Out { key: true, to: x.a_key, value: KAS }]).unwrap();
    let st = raw_stated(x, KIND_POSITION_WITHDRAW, &tk, outs, T0, held, x.a_key);
    // (Since several legs a withdrawal that names a leg is refused when stated: docs/DESIGN-STEP2-LEGS.md 3.4. Its end, by
    // hand, is still answered wrong.)
    assert!(!states(&w, &pos, &st, &tk.said()), "a withdrawal that names a leg, refused when stated");
    assert!(!b0.end_right(KIND_POSITION_WITHDRAW, &tk, &st.stater_key, &st.outs, held));
    end_is(&w, "a withdrawal that leaves its leg out", x, &st, &tk, false);
    let q = pointed_raw(&w, &st, 1, 460);
    let (b, right) = tb::bilateral_answer_row(&w.lib, &q, &tk, 1, &[0; 32], &x.legs[0], &w.script("KpfStmtAnswerRow"), xk(&w.c), w.payer(&w.c, &coin(&w.c, 461)), None).expect("a row");
    assert!(right, "its row is right: only the end's skip check refuses it");
    ok("the row answered right", &b, &w.keys);
    // Count 2.
    let x2 = Bilateral { count: 2, ..x.clone() };
    let (st, tk) = raw_take(&x2, SIDE_A, KAS, p, T0, held);
    assert!(!x2.bound(2, SIDE_A, T0).end_right(2, &tk, &st.stater_key, &st.outs, held));
    end_is(&w, "a withdrawal on a position of count 2", &x2, &st, &tk, false);
    assert!(x2.leave(SIDE_A, &at(P10 * 105 / 100), T0, held).is_err(), "the model refuses a close of count 2");
    let (st, tk) = raw_end(&x2, KIND_POSITION_CLOSE, SIDE_A, P10 * 105 / 100, 0, &[(x.a_key, 25 * KAS), (x.b_key, 15 * KAS)], T0, held, x.a_key);
    end_is(&w, "a close on a position of count 2", &x2, &st, &tk, false);
    // An end naming leg 0 or leg 2.
    let (lst, ltk, _) = x.leave(SIDE_A, &at(P10 * 105 / 100), T0, held).expect("a close");
    end_is(&w, "the close as it is", x, &lst, &ltk, true);
    for skip in [0i64, 2] {
        let tk2 = PosWithdraw { skip, ..ltk.clone() };
        let st2 = Statement { arg: tk2.arg(), ..lst };
        assert!(!x.bound(4, SIDE_A, T0).end_right(4, &tk2, &st2.stater_key, &st2.outs, held));
        if skip == 0 {
            // (Naming no leg with the leg's units at 108..116 says a cut: `KpfBiAnswerClose` answers it neither way,
            // docs/DESIGN-LAYOUT-W3.md 2.2; its row is wrong, and a dispute of its end lapses for the disputer.)
            assert!(!end_runs(&w, x, &st2, &tk2, true, 500) && !end_runs(&w, x, &st2, &tk2, false, 501), "a close naming leg 0 with a cut: neither verdict");
        } else {
            end_is(&w, &format!("a close naming leg {skip}"), x, &st2, &tk2, false);
        }
    }
    // Kinds shown as others.
    let s = w.stated(&pos, &lst, &ltk.said());
    let q = w.pointed(&s, 0, DISPUTED);
    let on = x.bound(KIND_POSITION_CLOSE, SIDE_A, T0);
    let (b, right) = tb::bilateral_answer_withdraw(&w.lib, &q, &on, &ltk, &w.script("KpfBiAnswerClose"), xk(&w.c), w.payer(&w.c, &coin(&w.c, 462)), None).expect("an answer");
    assert!(right);
    ok("the close's end answered", &b, &w.keys);
    for k in [2i64, 3] {
        refused_at(&format!("KpfBiAnswerClose shown kind {k} for 4"), &with_arg(&b, 1, 6, iv(k)), &w.keys, 1);
    }
    let q1 = w.pointed(&s, 1, DISPUTED);
    let (rb, right) = tb::bilateral_answer_row(&w.lib, &q1, &ltk, 1, &[0; 32], &x.legs[0], &w.script("KpfStmtAnswerRow"), xk(&w.c), w.payer(&w.c, &coin(&w.c, 463)), None).expect("a row");
    assert!(right);
    ok("the close's row answered", &rb, &w.keys);
    refused_at("KpfStmtAnswerRow shown kind 3 for 4", &with_arg(&rb, 1, 4, iv(3)), &w.keys, 1);
    let sb = tb::bilateral_apply(&w.lib, &s, &w.script("KpfStmtApply"), w.payer(&w.f, &coin(&w.f, 464))).expect("settle");
    ok("settled as 4", &sb, &w.keys);
    refused_at("KpfStmtApply shown kind 3 for 4", &with_arg(&sb, 1, 4, iv(3)), &w.keys, 1);
    let lb = tb::bilateral_void(&w.lib, &OLive { daa: (T0 + 101) as u64, ..s.clone() }, &on, &w.script("KpfStmtVoid"), xk(&w.c), w.payer(&w.c, &coin(&w.c, 465))).expect("late");
    ok("late as 4", &lb, &w.keys);
    refused_at("KpfStmtVoid shown kind 2 for 4", &with_arg(&lb, 1, 4, iv(2)), &w.keys, 1);
    let pb = tb::bilateral_lapse(&w.lib, &q, &w.script("KpfStmtDisputePoint"), w.payer(&w.f, &coin(&w.f, 466))).expect("lapse");
    ok("lapsed as 4", &pb, &w.keys);
    refused_at("KpfStmtDisputePoint.lapse shown kind 3 for 4", &with_arg(&pb, 1, 4, iv(3)), &w.keys, 1);
    // KpfBiAnswerPrice shown kind 7.
    let (tst, ttk) = x.take(SIDE_A, KAS, &at(p), T0, held).expect("a withdrawal");
    let ts = w.stated(&pos, &tst, &ttk.said());
    let tq = w.pointed(&ts, 2, DISPUTED);
    let cited = w.cited(p);
    let (pr, right) = tb::bilateral_answer_price(&w.lib, &tq, &x.bound(2, SIDE_A, T0), &ttk, &w.script("KpfBiAnswerPrice"), (&w.script("KpfPriceCite"), &cited), xk(&w.c), w.payer(&w.c, &coin(&w.c, 467)), None).expect("a price");
    assert!(right);
    ok("a price answered", &pr, &w.keys);
    refused_at("KpfBiAnswerPrice shown kind 7", &with_arg(&pr, 1, 6, iv(7)), &w.keys, 1);
    // KpfBiState: five entries, 42 bytes, a sompi less held.
    let five: Vec<u8> = (0..5).flat_map(|i| [&[1u8][..], &x.a_key, &sm8(if i == 0 { held - 4 * PAY_MIN } else { PAY_MIN })].concat()).collect();
    let b = state_build(&w, &pos, &tst, &ttk.said());
    // (The statement's state written for the outputs shown, so that the length alone is wrong.)
    let with_outs = |o: &[u8]| {
        let mut c = with_arg(&b, 1, 8, bv(o));
        c.tx.outputs[0].script_public_key = hash_spk(&w.lib, &tst.hash_with_outs(&blake2b(o)));
        c
    };
    ok("the withdrawal's outputs as they are, so written", &with_outs(&tst.outs.bytes()), &w.keys);
    refused_at("five entries", &with_outs(&five), &w.keys, 1);
    let mut odd = tst.outs.bytes();
    odd.push(0);
    refused_at("outputs of 83 bytes", &with_outs(&odd), &w.keys, 1);
    for flag in [0u8, 2] {
        let later: Vec<u8> = [tst.outs.bytes()[..41].to_vec(), [&[flag][..], &[7u8; 32], &sm8(PAY_MIN)].concat()].concat();
        assert!(change_refusal(x, 2, T0, &ttk.said(), &later, &x.a_key, held).is_some());
        refused_at(&format!("a later entry of flag {flag}"), &with_outs(&later), &w.keys, 1);
    }
    ok("the withdrawal as built", &b, &w.keys);
    refused_at("the statement holding a sompi less than the position and its bond", &set_value(&b, 0, pos.value + tst.bond as u64 - 1), &w.keys, 1);
    refused_at("the form a byte off", &with_arg(&b, 1, 10, bv(&[x.terms(), [1u8; 32].to_vec()].concat())), &w.keys, 1);
}

// ======================================================================================== the hand-over

/// Item 6: a hand-over both signed, an output changed after (the leaver's payment a sompi less, the position's value
/// a sompi more): refused (sound); the leaver paid nothing: taken (as designed: no script holds the price; the tool
/// does, `key sign --price`, T29-5); a bilateral anchor, an order and a statement shown in place of the position to
/// `KpfBiDeposit`, `KpfBiHandOver`, `KpfBiState`, `KpfBiCloseBoth`: refused (sound). The builder's hazard, corrected (T29-2):
/// B's two additions to its own margin move the position cooldown a max delay on, and the hand-over, held to A's own time,
/// lands at once over the position the second wrote, while B's third addition waits: the one that adds loses the race;
/// and what B adds to itself moves no bond (T29-1).
#[test]
fn t29_hand_over() {
    let w = world();
    let pos = w.base();
    let x = &pos.s;
    let (b, _) = tb::bilateral_hand_over(&w.lib, &pos, &w.script("KpfBiHandOver"), SIDE_A, xk(&w.n), 5 * KAS, w.payer(&w.n, &coin(&w.n, 470))).expect("a hand-over");
    let sg = ok("handed over", &b, &w.keys);
    assert_eq!(sg.tx.outputs[2].script_public_key, spk(&x.a_key));
    for (i, d) in [(2usize, -1i64), (0, 1)] {
        let mut tx = sg.tx.clone();
        tx.outputs[i].value = (tx.outputs[i].value as i64 + d) as u64;
        let v = kpf_protocol::verify::verify(&tx, &sg.entries);
        assert!(!v.is_ok() && !v.input_ok(1), "output {i} changed after both signed");
    }
    let (b0, _) = tb::bilateral_hand_over(&w.lib, &pos, &w.script("KpfBiHandOver"), SIDE_A, xk(&w.n), 0, w.payer(&w.n, &coin(&w.n, 471))).expect("for nothing");
    let sg0 = ok("handed over for nothing", &b0, &w.keys);
    assert_eq!(paid_to(&sg0, &x.a_key), 0, "the leaver's price is the tool's alone");
    // Other objects in the position's place.
    let (st, tk) = x.take(SIDE_A, KAS, &at(P10 * 11 / 10), T0, pos.value as i64).unwrap();
    let order = BilateralOrder { tpl: w.tpl().hash(), owner: x.a_key, direction: LONG, left: SC, price: P10, margin: 40 * KAS, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0 };
    let builds = [
        ("KpfBiDeposit", tb::bilateral_deposit(&w.lib, &pos, &w.script("KpfBiDeposit"), SIDE_B, KAS, w.payer(&w.b, &coin(&w.b, 472))).unwrap().0),
        ("KpfBiHandOver", b.clone()),
        ("KpfBiState", state_build(&w, &pos, &st, &tk.said())),
        ("KpfBiCloseBoth", tb::bilateral_close_both(&w.lib, &pos, &w.script("KpfBiCloseBoth"), 20 * KAS, 20 * KAS, w.payer(&w.f, &coin(&w.f, 473))).unwrap()),
    ];
    for (name, b) in builds.iter() {
        ok(name, b, &w.keys);
        for (h, what) in [(anchor_bilateral_hash(), "a bilateral anchor"), (order.hash(), "an order"), (st.hash(), "a statement")] {
            refused_at(&format!("{name} shown {what}"), &swap_in(&w, b, 0, &h, 6_000), &w.keys, 1);
        }
    }
    // The race: an addition to a position that landed a max delay ago keeps the position cooldown; a second moves it a
    // max delay on. The hand-over, held to A's own time, is not held to that one.
    let mut a = OLive { s: Bilateral { cooldown: 7_000, ..x.clone() }, ..pos.clone() };
    let now = 7_000u64;
    let mut fees = 0u64;
    for k in 0..2u32 {
        let (ab, next) = tb::bilateral_deposit(&w.lib, &a, &w.script("KpfBiDeposit"), SIDE_B, NOTE_MIN, w.payer(&w.b, &vec![fund_at(xk(&w.b), 480 + k, now)])).expect("an addition");
        let sg = ok("B adds to itself", &ab, &w.keys);
        fees += sg.fee + ORACLE_FEE as u64;
        a = nth(&sg, 0, next, now);
    }
    assert_eq!(a.s.cooldown, now as i64 + 100);
    // B's third addition a DAA before the position cooldown: refused by the builder and, its coin moved there, by the script.
    assert!(tb::bilateral_deposit(&w.lib, &a, &w.script("KpfBiDeposit"), SIDE_B, NOTE_MIN, w.payer(&w.b, &vec![fund_at(xk(&w.b), 482, now + 99)])).is_err());
    let (third, _) = tb::bilateral_deposit(&w.lib, &a, &w.script("KpfBiDeposit"), SIDE_B, NOTE_MIN, w.payer(&w.b, &vec![fund_at(xk(&w.b), 483, now + 100)])).expect("an addition at the time");
    let mut early = third.clone();
    early.entries[2] = UtxoEntry::new(early.entries[2].amount, early.entries[2].script_public_key.clone(), now + 99, false, None);
    refused_at("B's third addition a DAA before the position cooldown", &early, &w.keys, 1);
    // The hand-over signed again over the position B's second addition wrote, its coin of the same DAA: taken at once.
    let (pb, handed) = tb::bilateral_hand_over(&w.lib, &a, &w.script("KpfBiHandOver"), SIDE_A, xk(&w.n), KAS, w.payer(&w.n, &vec![fund_at(xk(&w.n), 490, now)])).expect("a hand-over at once");
    ok("the hand-over lands in the max delay in which nothing more is added", &pb, &w.keys);
    assert_eq!((handed.a_key, handed.cooldown, handed.a_cooldown), (xk(&w.n), now as i64 + 100, now as i64 + 100), "the position cooldown as B's additions wrote it; A's time written");
    assert_eq!(pb.tx.inputs[0].previous_outpoint, third.tx.inputs[0].previous_outpoint, "the hand-over and B's third addition spend the same output");
    let bond = a.s.bond_of(SIDE_A);
    println!("T29-2 corrected: B's two additions of 0.2 KAS ({} KAS of fees and copies) hold the hand-over off for no DAA; A's bond to state is {} KAS (4 before)", fees as f64 / KAS as f64, bond as f64 / KAS as f64);
    assert_eq!(bond, 4 * KAS, "what B adds to itself moves no bond");
}

/// T29-2, what the hand-over's time protected, kept (review 55's N1 of the reserve-backed form, and 15.10's F104): a hand-over
/// costs no bond, so a side handed on in every block (between two of its own keys) would keep the other side's
/// statements, a step among them, racing a new output in every block. Held to the side's own time and writing it, a
/// side is handed on twice in a row at the most, then a max delay between two: A to N, N back to A at once, then A to
/// N again a DAA before the time the second wrote is refused (by the builder and by the script), at it taken. A side
/// that stated waits for the time its statement wrote. The stayer is held by none of it: B liquidates the side at once.
#[test]
fn t29_2_hand_overs_in_a_row() {
    let w = world();
    let x = Bilateral { cooldown: 9_000, ..w.base().s };
    let pos = at_daa(&w, &x, x.pot(), 6_000, 700);
    let pass = |a: &OLive<Bilateral>, to: [u8; 32], who: &Keypair, n: u32, daa: u64| tb::bilateral_hand_over(&w.lib, a, &w.script("KpfBiHandOver"), SIDE_A, to, 0, w.payer(who, &vec![fund_at(xk(who), n, daa)]));
    // A to N: the position cooldown (9,000) holds no hand-over; the position landed at 6,000: A's time written 6,100.
    let (b1, n1) = pass(&pos, xk(&w.n), &w.n, 701, 7_000).expect("A to N");
    let s1 = ok("A to N, the position cooldown ahead", &b1, &w.keys);
    assert_eq!((n1.a_cooldown, n1.cooldown), (6_100, 9_000));
    // N back to A at once: the position landed at 7,000, A's time written 7,100.
    let a1 = nth(&s1, 0, n1.clone(), 7_000);
    let (b2, n2) = pass(&a1, x.a_key, &w.a, 702, 7_000).expect("N back to A");
    let s2 = ok("N back to A at once", &b2, &w.keys);
    assert_eq!(n2.a_cooldown, 7_100);
    // A to N again: a DAA before 7,100 refused, at it taken.
    let a2 = nth(&s2, 0, n2.clone(), 7_001);
    assert!(pass(&a2, xk(&w.n), &w.n, 703, 7_099).is_err(), "the builder: a third in a row waits");
    let (b3, _) = pass(&a2, xk(&w.n), &w.n, 704, 7_100).expect("a max delay on");
    ok("A to N a max delay on", &b3, &w.keys);
    let mut early = b3.clone();
    early.entries[2] = UtxoEntry::new(early.entries[2].amount, early.entries[2].script_public_key.clone(), 7_099, false, None);
    refused_at("a third hand-over a DAA before the time the second wrote", &early, &w.keys, 1);
    // B liquidates the side at once: B's time is B's, and no hand-over of A's moves it.
    let (sst, stk, _) = n2.liq(SIDE_A, &at(P10 * 802 / 1_000), 7_000, a2.value as i64).expect("B steps A");
    assert!(states(&w, &a2, &sst, &stk.said()), "the stayer's step, at once");
    // A side that stated waits for its own time: A's take applied wrote T0 + 401 (odd since several legs).
    let taken = at_daa(&w, &Bilateral { a_cooldown: T0 + 401, ..x.clone() }, x.pot(), 6_000, 705);
    assert!(pass(&taken, xk(&w.n), &w.n, 706, (T0 + 400) as u64).is_err());
    let (b4, _) = pass(&taken, xk(&w.n), &w.n, 707, (T0 + 401) as u64).expect("at A's time");
    ok("handed over at A's time", &b4, &w.keys);
    let mut early = b4.clone();
    early.entries[2] = UtxoEntry::new(early.entries[2].amount, early.entries[2].script_public_key.clone(), (T0 + 400) as u64, false, None);
    refused_at("handed over a DAA before A's time", &early, &w.keys, 1);
}

/// `b`'s inputs after `a`'s and its outputs from the index of its first input on (fillers of `a`'s change key between),
/// every index `b`'s plans and outputs name moved on: each operation as it was, beside the other, in one transaction.
fn merged(a: &OBuilt, b: &OBuilt, filler: &[u8; 32]) -> OBuilt {
    let n = a.tx.inputs.len();
    let mut m = a.clone();
    while m.tx.outputs.len() < n {
        m.tx.outputs.push(TransactionOutput { value: KAS as u64, script_public_key: spk(filler), covenant: None });
        m.output_labels.push("filler".into());
    }
    assert_eq!(m.tx.outputs.len(), n, "a's outputs fit before b's");
    let who = bv(&[sm8(n as i64), sm8(n as i64), sm8(n as i64)].concat());
    for (k, i) in b.tx.inputs.iter().enumerate() {
        m.tx.inputs.push(i.clone());
        m.entries.push(b.entries[k].clone());
        m.input_labels.push(b.input_labels[k].clone());
        let mut p = b.plans[k].clone();
        if let OPlan::Contract { args, entry, .. } = &mut p {
            match *entry {
                "go" => args[0] = iv(n as i64 + 1),
                "pass" => {
                    args[0] = who.clone();
                    args[7] = iv(n as i64 + 2);
                }
                _ => args[0] = who.clone(),
            }
        }
        m.plans.push(p);
    }
    for (k, o) in b.tx.outputs.iter().enumerate() {
        let mut o = o.clone();
        if let Some(c) = &mut o.covenant {
            c.authorizing_input += n as u16;
        }
        m.tx.outputs.push(o);
        m.output_labels.push(b.output_labels[k].clone());
    }
    m.tx.lock_time = m.tx.lock_time.max(b.tx.lock_time);
    m
}

/// T29-3 (the counts of inputs and outputs, `KpfBiState`'s `becomes` and `KpfBiHandOver`'s): two positions of one id,
/// each the same position (two equal matches between A and B write two), stated on, or handed over, in one
/// transaction. Each operation alone is taken; the two in one transaction are refused by both copies; and so where
/// the second object written is dropped and its coins paid to A, which every other check would take (each copy reads
/// the first output under the id, and both would find the same one). The same two positions under two ids, in one
/// transaction: taken.
#[test]
fn t29_3_two_positions_of_one_id() {
    let w = world();
    let x = w.base().s;
    let pot = x.pot();
    let other = Hash::from_bytes([0x61; 32]);
    let (st, tk) = x.take(SIDE_A, KAS, &at(P10 * 11 / 10), T0, pot).expect("a withdrawal");
    for name in ["KpfBiState", "KpfBiHandOver"] {
        let copy2 = LibScript { op: op(730), ..w.script(name) };
        let build = |pos: &OLive<Bilateral>, script: &LibScript, n: u32| -> OBuilt {
            if name == "KpfBiState" {
                tb::bilateral_state(&w.lib, pos, script, &st, &tk.said(), w.payer(&w.a, &coin(&w.a, n))).expect("a statement")
            } else {
                tb::bilateral_hand_over(&w.lib, pos, script, SIDE_A, xk(&w.n), 0, w.payer(&w.n, &coin(&w.n, n))).expect("a hand-over").0
            }
        };
        let (a1, a2) = (at_daa(&w, &x, pot, 6_000, 731), at_daa(&w, &x, pot, 6_000, 732));
        let (b1, b2) = (build(&a1, &w.script(name), 733), build(&a2, &copy2, 734));
        ok(&format!("{name}: the first alone"), &b1, &w.keys);
        ok(&format!("{name}: the second alone"), &b2, &w.keys);
        assert_eq!(b1.tx.outputs[0].script_public_key, b2.tx.outputs[0].script_public_key, "{name}: the two write the same object");
        let n = b1.tx.inputs.len();
        let both = merged(&b1, &b2, &xk(&w.f));
        for i in [1, n + 1] {
            refused_at(&format!("{name}: two positions of one id, copy at {i}"), &both, &w.keys, i);
        }
        let mut theft = both.clone();
        theft.tx.outputs[n] = TransactionOutput { value: theft.tx.outputs[n].value, script_public_key: spk(&x.a_key), covenant: None };
        for i in [1, n + 1] {
            refused_at(&format!("{name}: the second object dropped, its coins to A, copy at {i}"), &theft, &w.keys, i);
        }
        let b3 = build(&OLive { id: Some(other), ..a2.clone() }, &copy2, 735);
        ok(&format!("{name}: two bilateral positions ids in one transaction"), &merged(&b1, &b3, &xk(&w.f)), &w.keys);
    }
}

// ======================================================================================== the fold (U4)

/// Item 4 (sound, the model over 5,000 positions to the sompi; the engine on the first 120 of them, the end at the
/// model's payments answered right and its other verdict refused): an end pays the pot and no more (with what no entry
/// pays to whoever applies, under 0.2 KAS), a side is paid within 0.1 KAS of its due after the fee, and a payment
/// moves to the other side only where it is below 0.1 KAS.
#[test]
fn t29_fold_to_the_sompi() {
    let w = world();
    let mut r = Sm(0x7429_0004);
    let (mut seen, mut engine, mut folded) = (0, 0, 0);
    for i in 0..5_000u32 {
        let Some(x) = random_bilateral(&w, &mut r) else { continue };
        let kind = r.pick(&[KIND_POSITION_LIQUIDATE, KIND_POSITION_CLOSE]);
        let side = r.pick(&[SIDE_A, SIDE_B]);
        let e0 = x.legs[0].entry;
        let p = (e0 + r.range(-e0 / 3, e0 / 3)).max(1);
        let stater_key = x.key_of(stater_of(kind, side)).unwrap();
        let rows = x.trace_without(&at(p), 1);
        let Some(e) = x.bound(kind, side, T0).ended(kind, side, 1, &rows, &stater_key) else { continue };
        seen += 1;
        let pot = x.pot();
        let fee_paid = if e.fee >= PAY_MIN { e.fee } else { 0 };
        assert_eq!(e.pay_a + e.pay_b + fee_paid + e.to_applier, pot, "case {i}");
        assert!((0..2 * PAY_MIN).contains(&e.to_applier), "case {i}: {e:?}");
        let raw_a = (x.a_margin + rows.last().unwrap().gain).clamp(0, pot) - if side == SIDE_A { e.fee } else { 0 };
        let raw_b = pot - (x.a_margin + rows.last().unwrap().gain).clamp(0, pot) - if side == SIDE_B { e.fee } else { 0 };
        assert!((e.pay_a - raw_a).abs() < PAY_MIN && (e.pay_b - raw_b).abs() < PAY_MIN, "case {i}: {e:?} {raw_a} {raw_b}");
        if e.pay_a != raw_a || e.pay_b != raw_b {
            folded += 1;
            assert!(raw_a < PAY_MIN || raw_b < PAY_MIN, "case {i}: moved a due of 0.1 KAS or more");
        }
        if engine < 120 {
            let pays: Vec<([u8; 32], i64)> = [(x.a_key, e.pay_a), (x.b_key, e.pay_b), (stater_key, fee_paid)].into_iter().filter(|(_, v)| *v > 0).collect();
            if pays.is_empty() {
                continue;
            }
            let (st, tk) = raw_end(&x, kind, side, p, e.fee, &pays, T0, pot, stater_key);
            end_is(&w, &format!("fold case {i}"), &x, &st, &tk, true);
            engine += 1;
        }
    }
    println!("t29_fold: {seen} ends, {folded} with a due folded, {engine} at the engine");
    assert!(seen >= 1_000 && engine >= 120 && folded >= 1, "{seen} {engine} {folded}");
}

// ======================================================================================== model against engine

/// A random position the match makes (A long), its asks 0 to 30 %, each side its counter margin and up to 50 KAS more.
fn random_bilateral(w: &W, r: &mut Sm) -> Option<Bilateral> {
    let t = w.tpl();
    let units = r.range(1, 30);
    let x = r.range(P10 / 3, 3 * P10);
    let wth = worth(units * SC, x, SC);
    let (la, sa) = (r.pick(&[0, 0, 500, 1_234, 3_000]), r.pick(&[0, 0, 777, 3_000]));
    let (ea, eb) = (r.range(0, 50 * KAS), r.range(0, 50 * KAS));
    let am = counter_margin(wth, sa, 500) + r.pick(&[0, 1, ea]);
    let bm = counter_margin(wth, la, 500) + r.pick(&[0, 1, eb]);
    let mk = |owner: [u8; 32], way: i64, ask: i64, margin: i64| BilateralOrder { tpl: t.hash(), owner, direction: way, left: units * SC, price: x, margin, tip: 0, counter_margin: ask, margin_cap: 10_000, min_fill: 0, expiry: 0, fee: 0, first: 0 };
    bilateral_match(&t, &mk(xk(&w.a), LONG, la, am), am.max(NOTE_MIN), &mk(xk(&w.b), SHORT, sa, bm), bm.max(NOTE_MIN), units * SC, x).ok().map(|m| Bilateral { dispute_period: STATED_DAA, ..m.position })
}

/// The price in [1, limit] at which the model's end of `kind` on `side` turns (taken at it, refused a sompi to one
/// side), by bisection; `None` where it does not turn.
fn edge(x: &Bilateral, kind: i64, side: i64) -> Option<i64> {
    let stater_key = x.key_of(stater_of(kind, side))?;
    let b = x.bound(kind, side, T0);
    let f = |p: i64| b.ended(kind, side, 1, &x.trace_without(&at(p), 1), &stater_key).is_some();
    let (mut lo, mut hi) = (1i64, x.legs[0].price_max.min(10 * x.legs[0].entry));
    let (flo, fhi) = (f(lo), f(hi));
    if flo == fhi {
        return None;
    }
    while hi - lo > 1 {
        let mid = lo + (hi - lo) / 2;
        if f(mid) == flo {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    Some(hi)
}

/// Item 8, `KpfBiState` against `change_refusal` (800 cases and more): positions with one field off by one (a margin, a
/// counter margin, a time, the position cooldown), what it holds about its pot, kinds 1 to 5, both sides, three keys, `t0` about
/// the stater's time, amounts and entries about the least payment, a note's least and what the position holds.
#[test]
fn t29_random_state() {
    let w = world();
    let mut r = Sm(0x7429_0001);
    let (mut taken, mut refused) = (0, 0);
    for i in 0..1_400u32 {
        let Some(x0) = random_bilateral(&w, &mut r) else { continue };
        // Half the cases near a statement the rule takes (one thing off at the most), half withdrawn wide.
        let near = r.one_in(2);
        let mut x = Bilateral { a_cooldown: r.pick(&[0, T0 - 1, T0, T0 + 1, T0 + 2]), b_cooldown: r.pick(&[0, T0, T0 + 1]), ..x0 };
        match r.range(0, 5) {
            0 => x.a_margin += r.pick(&[-1, 1]),
            1 => x.b_margin += r.pick(&[-1, 1]),
            2 => x.a_counter_margin += 1,
            3 => x.b_counter_margin += 1,
            4 => x.cooldown = r.pick(&[0, T0, 9_999]),
            _ => {}
        }
        let held = x.pot() + r.pick(&[0, 0, 0, 1, -1, 2 * KAS]);
        let pos = at_daa(&w, &x, held, 6_000, 2_000 + i);
        let kind = if near { r.pick(&[2, 3, 4]) } else { r.pick(&[1, 2, 2, 2, 3, 3, 4, 4, 5]) };
        let side = if near { r.pick(&[SIDE_A, SIDE_B]) } else { r.pick(&[SIDE_A, SIDE_B, SIDE_A, SIDE_B, 0, 3]) };
        let stater = if kind == 3 { 3 - side } else { side };
        let stater_key = if !near && r.one_in(4) { r.pick(&[x.a_key, x.b_key, xk(&w.c)]) } else { x.key_of(stater).unwrap_or(x.a_key) };
        let st_time = x.time_of(stater).unwrap_or(0);
        // (Review T31-9: a bilateral statement is of a time of the members' grid. Near, the times of the grid about the
        // stater's: the first at or after it, the next, the one before, where they were the stater's time, a DAA
        // after it and a DAA before it; wide, the first and a DAA either side of it, refused off the grid, where they
        // were the stater's time and a DAA either side of it.)
        let g = (st_time + 99).div_euclid(100) * 100;
        let t0 = if near { r.pick(&[g, g + 100, g + 100, g - 100]) } else { r.pick(&[g - 1, g, g + 1, T0]) }.max(0);
        let amount = if near { r.pick(&[PAY_MIN, PAY_MIN, KAS, PAY_MIN - 1]) } else { r.pick(&[PAY_MIN - 1, PAY_MIN, PAY_MIN + 1, KAS, 0]) };
        let mut said = PosWithdraw { side, amount, rows: x.trace(&at(x.legs[0].entry)), skip: (kind != 2) as i64, leave: None }.said();
        if !near && r.one_in(6) {
            let k = r.pick(&[24usize, 57, 90, 99]);
            said[k] ^= 1;
        }
        let n = r.range(1, 4) as usize;
        let mut left = held + if near { r.pick(&[0, 0, 0, -KAS, 1]) } else { r.pick(&[0, 0, 0, 1, -1, -KAS]) };
        let mut v = vec![];
        for k in 0..n {
            // (A later entry is a payment: `Outs` holds no later object, so a later flag 0 is tested in
            // `t29_twins_and_patterns` by its bytes.)
            let flag = if k == 0 { r.pick(&[0u8, 1, 1]) } else { 1 };
            let val = if k + 1 == n { left } else if near { r.pick(&[PAY_MIN, NOTE_MIN, KAS, KAS, PAY_MIN - 1]) } else { r.pick(&[PAY_MIN - 1, PAY_MIN, NOTE_MIN - 1, NOTE_MIN, KAS]) };
            left -= val;
            v.push((flag, val));
        }
        let mut outs: Vec<u8> = v.iter().flat_map(|(f, val)| [&[*f][..], &[0x44; 32], &sm8(*val)].concat()).collect();
        // (T29-6: a withdrawal's outputs are held when stated. Half the near takes are given those its end holds it to, so
        // that takes are taken as well as refused.)
        if near && kind == 2 && r.one_in(2) {
            if let Some(o) = take_outs_of(&x, side, t0, &said, &stater_key, held) {
                outs = o;
            }
        }
        let Some(o) = Outs::read(&outs) else { continue };
        let pos_side = if side == 1 || side == 2 { side } else { 1 };
        let st = Statement { position: x.bound(kind, pos_side, t0).hash(), dispute_period: x.dispute_period, max_delay: x.t.late_daa, kind, t0, arg: blake2b(&said), outs: o, bond: x.bond_of(stater_of(kind, pos_side)), stater_key, held };
        let want = change_refusal(&x, kind, t0, &said, &outs, &stater_key, held);
        let got = states(&w, &pos, &st, &said);
        assert_eq!(got, want.is_none(), "case {i}: kind {kind} side {side} t0 {t0} amount {amount} outs {v:?} held {held} pot {}: the engine {got}, the model {want:?}", x.pot());
        if got {
            taken += 1;
        } else {
            refused += 1;
        }
    }
    println!("t29_random_state: {taken} taken, {refused} refused, by both");
    assert!(taken + refused >= 800 && taken >= 150 && refused >= 300, "{taken} {refused}");
}

/// Item 8, the end twins against `Bilateral::end_right` (550 cases): prices at the turn of each end found by bisection
/// and a sompi about it, takes at the most a side takes and a sompi more, entries a sompi off, what is held a sompi
/// below the pot, positions with a counter margin or a margin a sompi off. Each twin takes the model's verdict and refuses
/// the other; where the model is right that is equality to the sompi (the twin holds the hash of the outputs).
#[test]
fn t29_random_ends() {
    let w = world();
    let mut r = Sm(0x7429_0002);
    let (mut right, mut wrong, mut cases) = (0, 0, 0);
    for i in 0..1_200u32 {
        if cases >= 550 {
            break;
        }
        let Some(x0) = random_bilateral(&w, &mut r) else { continue };
        let mut x = x0.clone();
        match r.range(0, 7) {
            0 => x.a_counter_margin += r.pick(&[-1, 1]),
            1 => x.b_counter_margin += r.pick(&[-1, 1]),
            2 => x.a_margin += 1,
            3 => x.b_margin += 1,
            _ => {}
        }
        if x.a_counter_margin < 0 || x.b_counter_margin < 0 {
            continue;
        }
        let held = x.pot() + r.pick(&[0, 0, 0, 0, -1, KAS]);
        let side = r.pick(&[SIDE_A, SIDE_B]);
        let kind = r.pick(&[KIND_POSITION_WITHDRAW, KIND_POSITION_LIQUIDATE, KIND_POSITION_CLOSE]);
        let e0 = x.legs[0].entry;
        let p = match if kind == KIND_POSITION_WITHDRAW { None } else { edge(&x, kind, side) } {
            Some(t) if !r.one_in(4) => (t + r.pick(&[-1, 0, 0, 1])).max(1),
            _ => (e0 + r.range(-e0 / 4, e0 / 4)).max(1),
        };
        let stater_key = x.key_of(stater_of(kind, side)).unwrap();
        let (st, tk) = if kind == KIND_POSITION_WITHDRAW {
            let max = x.take_max(side, &at(p));
            raw_take(&x, side, (max + r.pick(&[-1, 0, 0, 1, -KAS])).max(0), p, T0, held)
        } else {
            let b = x.bound(kind, side, T0);
            match b.ended(kind, side, 1, &x.trace_without(&at(p), 1), &stater_key) {
                Some(e) => {
                    let mut pays: Vec<([u8; 32], i64)> = [(x.a_key, e.pay_a), (x.b_key, e.pay_b), (stater_key, if e.fee >= PAY_MIN { e.fee } else { 0 })].into_iter().filter(|(_, v)| *v > 0).collect();
                    if pays.is_empty() {
                        continue;
                    }
                    if r.one_in(4) {
                        let k = r.range(0, pays.len() as i64 - 1) as usize;
                        pays[k].1 += r.pick(&[-1, 1]);
                    }
                    let fee = if r.one_in(8) { e.fee + 1 } else { e.fee };
                    raw_end(&x, kind, side, p, fee, &pays, T0, held, stater_key)
                }
                None => raw_end(&x, kind, side, p, 0, &[(x.a_key, x.a_margin.max(PAY_MIN)), (x.b_key, x.b_margin.max(PAY_MIN))], T0, held, stater_key),
            }
        };
        let want = x.bound(kind, side, T0).end_right(kind, &tk, &st.stater_key, &st.outs, held);
        end_is(&w, &format!("case {i} kind {kind} side {side} p {p}"), &x, &st, &tk, want);
        cases += 1;
        if want {
            right += 1;
        } else {
            wrong += 1;
        }
    }
    println!("t29_random_ends: {cases} cases, {right} right, {wrong} wrong, each verdict taken and the other refused");
    assert!(cases >= 550 && right >= 100 && wrong >= 100, "{cases} {right} {wrong}");
}

/// Item 8, `KpfBiAnswerPrice` against `price_right_sided` (72 cases): four committee prices (one above the market's
/// limit, one at it), each with the prices about its tolerance, about its spread and about the limit. Since rebuild B the
/// check is one-sided (docs/DESIGN-IR-CORRECTIONS.md E5): within g against the stater, within the citation's spread in
/// its favour; side A withdraws, so a higher price favours it where it is long.
#[test]
fn t29_random_price() {
    let w = world();
    let pos = w.base();
    let x = &pos.s;
    let g = x.t.g_bps;
    let pm = x.legs[0].price_max;
    let mut cases = 0;
    for (k, c) in [P10 * 11 / 10, P10 / 3 + 7, pm, pm + 12_345].into_iter().enumerate() {
        let cited = w.cited(c);
        let cc = c.min(pm);
        let lo = cc * (10_000 - g) / 10_000;
        let hi = ((cc * (10_000 + g) + 9_999) / 10_000).min(pm);
        let s = cited.note.spread_bps;
        let (los, his) = (cc * (10_000 - s) / 10_000, ((cc * (10_000 + s) + 9_999) / 10_000).min(pm));
        for (j, p) in [lo - 1, lo, lo + 1, cc, hi - 1, hi, hi + 1, pm, pm + 1, 1, 0, -1, 2 * cc, cc / 2, 7, his, his + 1, los - 1].into_iter().enumerate() {
            let (st, tk) = raw_take(x, SIDE_A, PAY_MIN, p, T0, pos.value as i64);
            let q = pointed_raw(&w, &st, 2, 3_000 + (k * 20 + j) as u32);
            let b2 = x.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0);
            let want = price_right_sided(&x.legs[0], tk.rows[0].a, c, g, s, favours_up(KIND_POSITION_WITHDRAW, SIDE_A, &x.legs[0]));
            let run_ = |v: Option<bool>| tb::bilateral_answer_price(&w.lib, &q, &b2, &tk, &w.script("KpfBiAnswerPrice"), (&w.script("KpfPriceCite"), &cited), xk(&w.c), w.payer(&w.c, &coin(&w.c, 55)), v).expect("a price");
            assert_eq!(run_(None).1, want, "c {c} p {p}");
            assert!(accepted(&run_(Some(want)).0, &w.keys), "c {c} price {p}: the model's verdict {want} refused");
            assert!(!accepted(&run_(Some(!want)).0, &w.keys), "c {c} price {p}: the other verdict taken");
            cases += 1;
        }
    }
    assert_eq!(cases, 72);
}

/// Item 8, `KpfBiHandOver` against `Bilateral::passed` (320 cases and more), with T29-2 corrected: the side's time about the
/// landing and the coin a DAA about it, the other side's time and the position cooldown anywhere (neither holds a hand-over
/// now), what is held a sompi about the pot, both sides, the newcomer one of the position's keys or not, and the position
/// with one field off by one (which the hand-over must carry).
#[test]
fn t29_random_pass() {
    let w = world();
    let mut r = Sm(0x7429_0003);
    let (mut taken, mut refused) = (0, 0);
    for i in 0..500u32 {
        let Some(x0) = random_bilateral(&w, &mut r) else { continue };
        let side = r.pick(&[SIDE_A, SIDE_B]);
        let wt = r.pick(&[0i64, 6_500, 7_000, 7_001]);
        let (other, will) = (r.pick(&[0i64, 9_000]), r.pick(&[0i64, 9_000]));
        let mut x = Bilateral { cooldown: will, a_cooldown: if side == SIDE_A { wt } else { other }, b_cooldown: if side == SIDE_A { other } else { wt }, ..x0 };
        if r.one_in(3) {
            x.b_counter_margin += 1;
        }
        let held = x.pot() + r.pick(&[0, 0, 1, -1, KAS]);
        let landed = r.pick(&[6_000u64, 6_999, 7_000, 7_001]);
        let to = r.pick(&[xk(&w.n), xk(&w.n), xk(&w.n), x.a_key, x.b_key]);
        let coin_at = r.pick(&[wt.max(1) as u64 - 1, wt as u64, wt as u64 + 1]);
        let f_landed = if landed as i64 >= wt { landed as i64 } else { coin_at as i64 };
        let want = x.passed(side, to, landed as i64, f_landed, held).ok();
        let ok_x = Bilateral { cooldown: 0, a_cooldown: 0, b_cooldown: 0, ..x.clone() };
        let base = at_daa(&w, &ok_x, ok_x.pot(), landed, 4_000 + i);
        let (b, _) = tb::bilateral_hand_over(&w.lib, &base, &w.script("KpfBiHandOver"), side, xk(&w.n), 0, w.payer(&w.n, &vec![fund_at(xk(&w.n), 95, coin_at)])).expect("built");
        let mut c = b.clone();
        c.entries[0] = UtxoEntry::new(held as u64, hash_spk(&w.lib, &x.hash()), landed, false, Some(w.oid));
        if let OPlan::Contract { redeem, .. } = &mut c.plans[0] {
            *redeem = kpf_protocol::thin_artifacts::kit().object(&w.lib, &x.hash());
        }
        if let OPlan::Contract { args, .. } = &mut c.plans[1] {
            args[4] = bv(&x.moving());
            args[6] = bv(&to);
            args[7] = iv(if landed as i64 >= wt { 0 } else { 2 });
            args[9] = Arg::Sig(to);
        }
        let next = want.clone().unwrap_or_else(|| {
            let mut y = x.clone();
            if side == SIDE_A {
                (y.a_key, y.a_cooldown) = (to, wt.max(landed as i64 + 100));
            } else {
                (y.b_key, y.b_cooldown) = (to, wt.max(landed as i64 + 100));
            }
            y
        });
        c.tx.outputs[0] = kaspa_consensus_core::tx::TransactionOutput { value: held as u64, script_public_key: hash_spk(&w.lib, &next.hash()), covenant: c.tx.outputs[0].covenant };
        let got = accepted(&c, &w.keys);
        assert_eq!(got, want.is_some(), "case {i}: side {side} its time {wt} landed {landed} coin {coin_at} held {held} pot {}", x.pot());
        if got {
            taken += 1;
            let (mine, theirs) = if side == SIDE_A { ((next.a_cooldown, x.a_cooldown), (next.b_cooldown, x.b_cooldown)) } else { ((next.b_cooldown, x.b_cooldown), (next.a_cooldown, x.a_cooldown)) };
            // (Since several legs the time written keeps the parity of the side's: docs/DESIGN-STEP2-LEGS.md, L1.)
            let w2 = mine.1.max(landed as i64 + 100);
            assert_eq!(mine.0, w2 + (w2 - mine.1) % 2, "case {i}: the side's time written");
            assert_eq!((next.a_counter_margin, next.b_counter_margin, next.birth, theirs.0, next.cooldown, next.a_margin, next.b_margin), (x.a_counter_margin, x.b_counter_margin, x.birth, theirs.1, x.cooldown, x.a_margin, x.b_margin));
        } else {
            refused += 1;
        }
    }
    println!("t29_random_pass: {taken} taken, {refused} refused, by both");
    assert!(taken + refused >= 320 && taken >= 100 && refused >= 120, "{taken} {refused}");
}

// ======================================================================================== review T29, second round

/// The pot's rule, for comparison: the pot at the rate, 0.2 KAS at the least.
fn pot_bond(a: i64, b: i64, rate: i64) -> i64 {
    let p = a + b;
    ((p / 10_000) * rate + ((p % 10_000) * rate) / 10_000).max(NOTE_MIN)
}

/// T29-7 (documents a weakness as it stands): the lesser margin falls to nothing by the WINNER's own take. B wins at
/// 8.03 (A's loss 19.7 KAS of its 20) and takes 0.1 KAS: A's margin is written 0.3 KAS, every bond is the least,
/// 0.2 KAS (the pot's rule: 3.99), and B's take wrote B's time two lives on, so B cannot step A, who is below its
/// maintenance, before T0 + 400. Meanwhile A, with nothing left to lose, states a false close alone paying itself
/// the whole position (B's 39.6 KAS) for 0.2 KAS; undisputed, it is applied. Disputed by B and answered by B, B nets
/// half of 0.2 KAS less its fees (measured here, above nothing). Numbers of the two rules at 20/20, 5.5/20, 0.3/20;
/// and the floor a fixed base would give (twice the lesser counter margin the match wrote: 1 KAS here).
#[test]
fn t29_7_the_bond_after_a_winners_take() {
    let w = world();
    let pos = w.base();
    let x = &pos.s;
    let held = pos.value as i64;
    for (a, b, lesser, pot) in [(20 * KAS, 20 * KAS, 4 * KAS, 4 * KAS), (55 * KAS / 10, 20 * KAS, 11 * KAS / 10, 255 * KAS / 100), (3 * KAS / 10, 20 * KAS, NOTE_MIN, 203 * KAS / 100)] {
        assert_eq!((two_bond(a, b, 0, 1_000), two_bond(a, b, x.counter_margin_of(SIDE_A), 1_000), pot_bond(a, b, 1_000)), (lesser, lesser.max(KAS), pot));
        println!("margins {} / {} KAS: the lesser rule's bond {} KAS, the pot's {} KAS; a false close of the lesser side stakes {:.1} % of what it takes ({:.1} % by the pot's)", a as f64 / KAS as f64, b as f64 / KAS as f64, lesser as f64 / KAS as f64, pot as f64 / KAS as f64, 100.0 * lesser as f64 / b as f64, 100.0 * pot as f64 / b as f64);
    }
    // B's right take of 0.1 KAS at 8.03, applied.
    let p = P10 * 803 / 1_000;
    // (Since several legs, docs/DESIGN-STEP2-LEGS.md 3.4 and STEP2 16: a withdrawal that leaves the other side to be liquidated
    // is wrong. The tool refuses it; stated as it is, its end is answered wrong at the engine. Nobody disputing it, it
    // is applied, and what follows is as it was.)
    assert!(x.take(SIDE_B, PAY_MIN, &at(p), T0, held).is_err(), "the tool refuses B's take that leaves A to be liquidated");
    let (bst, btk) = raw_take(x, SIDE_B, PAY_MIN, p, T0, held);
    end_is(&w, "B's take that leaves A to be liquidated", x, &bst, &btk, false);
    let s = w.stated(&pos, &bst, &btk.said());
    let sg = ok("B's take applied", &tb::bilateral_apply(&w.lib, &s, &w.script("KpfStmtApply"), w.payer(&w.f, &coin(&w.f, 900))).expect("applied"), &w.keys);
    let after = x.bound(KIND_POSITION_WITHDRAW, SIDE_B, T0).took(SIDE_B, PAY_MIN, &btk.rows).expect("taken");
    assert_eq!((after.a_margin, after.b_margin, after.b_cooldown), (3 * KAS / 10, 396 * KAS / 10, T0 + 401));
    let next = nth(&sg, 0, after.clone(), 6_600);
    let nh = next.value as i64;
    assert_eq!((two_bond(after.a_margin, after.b_margin, 0, after.bond_bps), after.bond_of(SIDE_A), pot_bond(after.a_margin, after.b_margin, after.bond_bps)), (NOTE_MIN, KAS, 399 * KAS / 100));
    let lc = after.a_counter_margin.min(after.b_counter_margin);
    assert_eq!((lc, two_bond(lc, lc, 0, after.bond_bps)), (5 * KAS, KAS));
    // B's step on A: refused before B's time, taken at it.
    let rows = after.trace_without(&at(p), 1);
    let e = after.bound(KIND_POSITION_LIQUIDATE, SIDE_A, T0 + 500).ended(KIND_POSITION_LIQUIDATE, SIDE_A, 1, &rows, &x.b_key).expect("A is below its maintenance");
    let pays: Vec<([u8; 32], i64)> = [(x.a_key, e.pay_a), (x.b_key, e.pay_b), (x.b_key, if e.fee >= PAY_MIN { e.fee } else { 0 })].into_iter().filter(|(_, v)| *v > 0).collect();
    // (Review T31-9: a bilateral statement is of a time of the members' grid: of T0 + 100 and T0 + 300, where they were T0 + 1 and T0 + 399.)
    // (Since several legs a stater's time is written odd, the rule's and one DAA more: docs/DESIGN-STEP2-LEGS.md, L1. The
    // last grid time before it is the rule's own, and the first at or after it 100 DAA later.)
    for (t1, want) in [(T0 + 100, false), (T0 + 400, false), (T0 + 500, true)] {
        let (st, tk) = raw_end(&after, KIND_POSITION_LIQUIDATE, SIDE_A, p, e.fee, &pays, t1, nh, x.b_key);
        assert_eq!(states(&w, &next, &st, &tk.said()), want, "B's step at {t1}");
    }
    // A's false close alone, paying itself the whole position: it stakes twice the lesser counter margin at the rate (1 KAS),
    // not the least bond the lesser margin alone gave (T29-7, corrected).
    // (Review T31-9: a bilateral statement is of a time of the members' grid. A's time is raised by B's applied take, to
    // T0 + 2 (docs/DESIGN-EXIT-ONE.md, 2.2 (D)): it states at the next grid time.)
    let (fst, ftk) = raw_end(&after, KIND_POSITION_CLOSE, SIDE_A, p, 0, &[(x.a_key, nh)], T0 + 100, nh, x.a_key);
    assert_eq!(fst.bond, KAS);
    assert!(states(&w, &next, &fst, &ftk.said()), "A's false close for 1 KAS");
    assert!(!states(&w, &next, &Statement { bond: NOTE_MIN, ..fst }, &ftk.said()), "the least bond refused");
    assert!(!states(&w, &next, &Statement { bond: 399 * KAS / 100, ..fst }, &ftk.said()), "the pot's bond refused");
    let on = after.bound(KIND_POSITION_CLOSE, SIDE_A, T0 + 100);
    assert!(!on.end_right(KIND_POSITION_CLOSE, &ftk, &fst.stater_key, &fst.outs, nh));
    let fs = OLive { daa: (T0 + 111) as u64, ..w.stated(&next, &fst, &ftk.said()) };
    // Undisputed: applied, B has nothing of its 39.6 KAS.
    let sg = ok("A's false close applied", &tb::bilateral_apply(&w.lib, &fs, &w.script("KpfStmtApply"), w.payer(&w.f, &coin(&w.f, 901))).expect("applied"), &w.keys);
    assert_eq!((paid_to(&sg, &x.a_key), paid_to(&sg, &x.b_key)), (nh + KAS, 0));
    // Disputed and answered by B: what B nets.
    let (db, q) = tb::bilateral_point(&w.lib, &fs, &w.script("KpfStmtDisputePoint"), x.b_key, 0, w.payer(&w.b, &coin(&w.b, 902))).expect("B disputes");
    let dsg = ok("B disputes for 1 KAS", &db, &w.keys);
    let pq = nth(&dsg, 0, q, (T0 + 112) as u64);
    let (ab, right) = tb::bilateral_answer_withdraw(&w.lib, &pq, &on, &ftk, &w.script("KpfBiAnswerClose"), x.b_key, w.payer(&w.b, &coin(&w.b, 903)), None).expect("B answers");
    assert!(!right);
    let asg = ok("answered wrong by B", &ab, &w.keys);
    let net = KAS / 2 - (dsg.fee + asg.fee) as i64 - 2 * ORACLE_FEE;
    println!("T29-7: B's dispute and answer cost {} KAS of fees and {} KAS of copies; B nets {} KAS (half of A's bond of 1 KAS, twice the lesser counter margin at the rate). The lesser margin alone gave 0.2 KAS; the pot's rule 3.99", (dsg.fee + asg.fee) as f64 / KAS as f64, 2.0 * ORACLE_FEE as f64 / KAS as f64, net as f64 / KAS as f64);
    assert!(net > 0, "at the least bond a right dispute answered by its disputer still pays");
}

/// T29-8 (documents a residual hold as it stands): additions alone, spaced half a max delay, respend the position
/// without end: each writes the position cooldown a max delay after the position it spends landed, which is half a max delay
/// after the next addition's coin. The hand-over (held to A's time, which is past) is taken over each position written,
/// but spends the output the next addition spends half a max delay later: the leaver and the newcomer must sign again
/// and land within that half max delay, or B, for 0.2 KAS of its own parked and a fee each half max delay, holds the
/// side's hand-over for as long as it pays.
#[test]
fn t29_8_additions_every_half_lateness() {
    let w = world();
    let x0 = w.base().s;
    let mut a = at_daa(&w, &x0, x0.pot(), 6_000, 910);
    let late = x0.t.late_daa as u64;
    let mut now = 7_000u64;
    let mut fees = 0u64;
    for k in 0..8u32 {
        let (pb, _) = tb::bilateral_hand_over(&w.lib, &a, &w.script("KpfBiHandOver"), SIDE_A, xk(&w.n), KAS, w.payer(&w.n, &vec![fund_at(xk(&w.n), 940 + k, now)])).expect("a hand-over");
        ok("the hand-over, valid over this position", &pb, &w.keys);
        let (ab, next) = tb::bilateral_deposit(&w.lib, &a, &w.script("KpfBiDeposit"), SIDE_B, NOTE_MIN, w.payer(&w.b, &vec![fund_at(xk(&w.b), 920 + k, now)])).expect("an addition half a max delay on");
        let sg = ok("B's addition", &ab, &w.keys);
        assert_eq!(pb.tx.inputs[0].previous_outpoint, ab.tx.inputs[0].previous_outpoint, "the addition spends what the hand-over spends");
        assert_eq!(next.cooldown, a.s.cooldown.max(a.daa as i64 + late as i64));
        if k >= 2 {
            // A DAA earlier the addition's coin is refused by the script: half a max delay is the closest spacing.
            refused_at("an addition a DAA before the position cooldown", &with_daa(&ab, 2, now - 1), &w.keys, 1);
        }
        fees += sg.fee + ORACLE_FEE as u64;
        a = nth(&sg, 0, next, now);
        now += late / 2;
    }
    let per_late = 2.0 * fees as f64 / 8.0 / KAS as f64;
    println!("T29-8: B respends the position every {} DAA by additions alone: {:.4} KAS of fees and copies and 0.4 KAS parked of its own a max delay; at a max delay of {late} DAA and 10 DAA a second, {:.0} KAS of fees and {:.0} KAS parked a day", late / 2, per_late, per_late * 864_000.0 / late as f64, 0.4 * 864_000.0 / late as f64);
    assert_eq!(a.s.b_margin, x0.b_margin + 8 * NOTE_MIN);
}

/// Items 3 and 1(a) (sound as built, at the engine; 600 takes): `KpfBiState` against `change_refusal` (which holds a
/// take's outputs to `take_outs_of`) and against `Bilateral::take`. Positions as matched, after an addition to either side,
/// after a hand-over of A's side (N states), and holding more than the pot; prices both sides of the entry; amounts at
/// the least payment, at the most the side takes and a sompi past it. Each case one of: the model's take (never
/// refused by the engine); a withdrawal with outputs as its end holds them; its last row's gain or second chain changed
/// with the outputs written for it (an undisputed false withdrawal, stated); its outputs a byte off; a margin below zero
/// written as the script would write it without its checks (refused). And the bond: with anything added to either
/// side, no statement's bond is above twice the rate of either side's own margin (the least aside).
#[test]
fn t29_random_takes() {
    let w = world();
    let mut r = Sm(0x7429_0009);
    let (mut model_right, mut taken, mut refused, mut cases) = (0, 0, 0, 0);
    for i in 0..3_000u32 {
        if cases >= 700 {
            break;
        }
        let Some(x0) = random_bilateral(&w, &mut r) else { continue };
        let mut x = x0.clone();
        let mut held = x.pot();
        match r.range(0, 3) {
            0 => {
                let d = r.range(NOTE_MIN, 30 * KAS);
                if r.one_in(2) {
                    x.a_margin += d
                } else {
                    x.b_margin += d
                }
                held += d;
            }
            1 => x = x.passed(SIDE_A, xk(&w.n), 6_000, 6_000, held).expect("handed over"),
            2 => held += r.pick(&[0, 1, KAS]),
            _ => {}
        }
        // (Review T29-12: the floor is the counter margin the other side asked of the stater. A stater posts no more than
        // twice the rate of the greater of its own margin and what it agreed to bring; its disputer no more than twice
        // the rate of the greater of its own margin and its own ask.)
        for s in [SIDE_A, SIDE_B] {
            let bond = x.bond_of(s);
            let (own, other) = if s == SIDE_A { (x.a_margin, x.b_margin) } else { (x.b_margin, x.a_margin) };
            let ask = x.counter_margin_of(s);
            assert!(bond <= (2 * own.max(x.counter_margin_of(s)) * x.bond_bps / 10_000).max(NOTE_MIN) && bond <= (2 * other.max(ask) * x.bond_bps / 10_000).max(NOTE_MIN), "case {i}");
        }
        let side = r.pick(&[SIDE_A, SIDE_B]);
        let t0 = T0.max(x.time_of(side).unwrap());
        let e0 = x.legs[0].entry;
        let p = r.pick(&[e0, e0 + 1, e0 - 1, e0 + e0 / 10, e0 - e0 / 10, e0 + e0 / 4, (e0 - e0 / 4).max(1)]);
        let max = x.take_max(side, &at(p));
        let mid = r.range(PAY_MIN, max.max(PAY_MIN));
        let amount = r.pick(&[PAY_MIN, max, max, max + 1, max - 1, mid]).max(PAY_MIN);
        let stater_key = x.key_of(side).unwrap();
        let pos = at_daa(&w, &x, held, 6_000, 5_000 + i);
        let mode = if r.one_in(2) { 0 } else { r.range(1, 4) };
        let mut tk = PosWithdraw { side, amount, rows: x.trace(&at(p)), skip: 0, leave: None };
        let mut outs: Option<Vec<u8>> = None;
        match mode {
            0 => {
                if let Ok((st, tk2)) = x.take(side, amount, &at(p), t0, held) {
                    assert!(states(&w, &pos, &st, &tk2.said()), "case {i}: the model's take refused by KpfBiState");
                    model_right += 1;
                    cases += 1;
                    taken += 1;
                    continue;
                }
            }
            1 => {}
            2 => {
                if r.one_in(2) {
                    tk.rows[0].gain += r.pick(&[-1, 1, KAS, -KAS, 20 * KAS]);
                } else {
                    tk.rows[0].h = [r.pick(&[0u8, 7, 0x55]); 32];
                }
            }
            3 => {
                if let Some(mut o) = take_outs_of(&x, side, t0, &tk.said(), &stater_key, held) {
                    let k = r.pick(&[40usize, 81, 5]);
                    o[k] ^= 1;
                    outs = Some(o);
                }
            }
            _ => {
                // A margin below zero, written as the script would without its checks.
                let other_m = if side == SIDE_A { x.b_margin } else { x.a_margin };
                tk.rows[0].gain = if side == SIDE_A { other_m + r.range(1, KAS) } else { -(other_m + r.range(1, KAS)) };
                let g = tk.rows[0].gain;
                let (mut am, mut bm) = (x.a_margin + g, x.b_margin - g);
                if side == SIDE_A {
                    am -= amount
                } else {
                    bm -= amount
                }
                let b = Bilateral { a_margin: am, b_margin: bm, ..x.bound(KIND_POSITION_WITHDRAW, side, t0) };
                let h = tk.rows[0].h;
                let next = blake2b(&[[0x20u8].to_vec(), blake2b(&[x.terms(), [0x20u8].to_vec(), h.to_vec()].concat()).to_vec(), b.moving()].concat());
                outs = Some([vec![0u8], next.to_vec(), sm8(held - amount).to_vec(), vec![1u8], stater_key.to_vec(), sm8(amount).to_vec()].concat());
            }
        }
        let said = tk.said();
        let outs = outs.or_else(|| take_outs_of(&x, side, t0, &said, &stater_key, held)).unwrap_or_else(|| take_outs(&x.bound(2, side, t0), side, amount, &tk.rows, held, stater_key).bytes());
        let Some(o) = Outs::read(&outs) else { continue };
        let st = Statement { position: x.bound(KIND_POSITION_WITHDRAW, side, t0).hash(), dispute_period: x.dispute_period, max_delay: x.t.late_daa, kind: KIND_POSITION_WITHDRAW, t0, arg: blake2b(&said), outs: o, bond: x.bond_of(side), stater_key, held };
        let want = change_refusal(&x, KIND_POSITION_WITHDRAW, t0, &said, &outs, &stater_key, held);
        let got = states(&w, &pos, &st, &said);
        assert_eq!(got, want.is_none(), "case {i} mode {mode}: side {side} p {p} amount {amount} (max {max}) held {held}: the engine {got}, the model {want:?}");
        if mode == 4 {
            assert!(!got, "case {i}: a margin below zero written");
        }
        cases += 1;
        if got {
            taken += 1
        } else {
            refused += 1
        }
    }
    println!("t29_random_takes: {cases} takes, {model_right} the model's (all taken), {taken} taken and {refused} refused by both");
    assert!(cases >= 700 && model_right >= 100 && refused >= 150, "{cases} {model_right} {refused}");
}

// ======================================================================================== review T29, third round

/// T29-7 corrected, item (1) (sound): `KpfBiState`'s bond against `Bilateral::bond` over 600 forged positions, margins and
/// counter margins withdrawn on both sides of each other (counter margins of nothing among them), each side stating a close alone (the
/// bond is all that is read of it here): the model's bond taken, a sompi more and a sompi less refused.
#[test]
fn t29_12_bond_script_against_model() {
    let w = world();
    let mut r = Sm(0x7429_0012);
    let base = w.base().s;
    let (mut cases, mut floored, mut by_counter_margin, mut by_margin) = (0, 0, 0, 0);
    for i in 0..600u32 {
        let m = |r: &mut Sm| {
            let any = r.range(0, 60 * KAS);
            r.pick(&[0, 1, NOTE_MIN / 3, KAS / 2, 3 * KAS, 20 * KAS, any])
        };
        let (am, bm) = (m(&mut r), m(&mut r));
        let (ca, cb) = (m(&mut r), m(&mut r));
        let x = Bilateral { a_margin: am, b_margin: bm, a_counter_margin: ca, b_counter_margin: cb, bond_bps: r.pick(&[1, 1_000, 1_000, 10_000, 10_000]), ..base.clone() };
        let held = x.pot().max(NOTE_MIN) + r.pick(&[0, KAS]);
        let pos = at_daa(&w, &x, held, 6_000, 6_000 + i);
        let side = r.pick(&[SIDE_A, SIDE_B]);
        let key = x.key_of(side).unwrap();
        let (st, tk) = raw_end(&x, KIND_POSITION_CLOSE, side, P10, 0, &[(key, held)], T0, held, key);
        // (Review T29-12: the floor is the counter margin asked of the stater, here the side that closes alone.)
        let lesser = am.min(bm).max(if side == SIDE_A { cb } else { ca }) * 2;
        let want = ((lesser / 10_000) * x.bond_bps + ((lesser % 10_000) * x.bond_bps) / 10_000).max(NOTE_MIN);
        assert_eq!((st.bond, x.bond_of(side)), (want, want), "case {i}");
        assert!(states(&w, &pos, &st, &tk.said()), "case {i}: the model's bond refused ({am} {bm} {ca} {cb})");
        for d in [-1, 1] {
            assert!(!states(&w, &pos, &Statement { bond: st.bond + d, ..st }, &tk.said()), "case {i}: a sompi off taken");
        }
        cases += 1;
        if want == NOTE_MIN {
            floored += 1
        } else if ca.min(cb) > am.min(bm) {
            by_counter_margin += 1
        } else {
            by_margin += 1
        }
    }
    println!("t29_12: {cases} positions, the bond of the floor {floored}, of the counter margin {by_counter_margin}, of the margin {by_margin}; each taken and a sompi either way refused");
    assert!(cases == 600 && floored >= 50 && by_counter_margin >= 80 && by_margin >= 80, "{floored} {by_counter_margin} {by_margin}");
}

/// Item (2) (sound): no script moves a counter margin after the match. An addition, a hand-over and a withdrawal, each with the
/// counter margin asked of a side written a sompi more or less in what it writes, are refused; each as built carries both.
/// The loser left with 0.3 KAS against 20, under counter margins of 1.6 to 5 KAS: what it posts to close alone or to
/// dispute, and its exits that post nothing (a hand-over taken at the engine, a close by both).
#[test]
fn t29_12_counter_margins_fixed_and_the_losers_exits() {
    let w = world();
    let pos = w.base();
    let x = &pos.s;
    let moved = |y: &Bilateral, which: usize, d: i64| -> [u8; 32] {
        let mut z = y.clone();
        if which == 0 {
            z.a_counter_margin += d
        } else {
            z.b_counter_margin += d
        }
        z.hash()
    };
    let (ab, added) = tb::bilateral_deposit(&w.lib, &pos, &w.script("KpfBiDeposit"), SIDE_A, KAS, w.payer(&w.a, &coin(&w.a, 960))).unwrap();
    let (pb, passed) = tb::bilateral_hand_over(&w.lib, &pos, &w.script("KpfBiHandOver"), SIDE_A, xk(&w.n), 0, w.payer(&w.n, &coin(&w.n, 961))).unwrap();
    for (name, b, y) in [("KpfBiDeposit", &ab, &added), ("KpfBiHandOver", &pb, &passed)] {
        ok(name, b, &w.keys);
        assert_eq!((y.a_counter_margin, y.b_counter_margin), (x.a_counter_margin, x.b_counter_margin));
        for (which, d) in [(0, 1), (0, -1), (1, 1), (1, -1)] {
            let mut c = b.clone();
            c.tx.outputs[0].script_public_key = hash_spk(&w.lib, &moved(y, which, d));
            refused_at(&format!("{name} writing a counter margin moved"), &c, &w.keys, 1);
        }
    }
    let (st, tk) = x.take(SIDE_A, KAS, &at(P10 * 11 / 10), T0, pos.value as i64).unwrap();
    let after = x.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0).took(SIDE_A, KAS, &tk.rows).unwrap();
    assert_eq!((after.a_counter_margin, after.b_counter_margin), (x.a_counter_margin, x.b_counter_margin));
    for (which, d) in [(0, 1), (1, -1)] {
        let outs = Outs::of(&[Out { key: false, to: moved(&after, which, d), value: pos.value as i64 - KAS }, Out { key: true, to: x.a_key, value: KAS }]).unwrap();
        assert!(!states(&w, &pos, &Statement { outs, ..st }, &tk.said()), "a withdrawal writing a counter margin moved");
    }
    // The loser at 0.3 KAS against 20 (B's take wrote it), the lesser counter margin 1.6 to 5 KAS.
    let p = P10 * 803 / 1_000;
    let low = x.bound(KIND_POSITION_WITHDRAW, SIDE_B, T0).took(SIDE_B, PAY_MIN, &x.trace(&at(p))).unwrap();
    for c in [16 * KAS / 10, 25 * KAS / 10, 5 * KAS] {
        let y = Bilateral { a_counter_margin: c, b_counter_margin: c, ..low.clone() };
        println!("the loser at {} KAS against {} KAS, the lesser counter margin {} KAS: it posts {} KAS to close alone or to dispute ({}x what it has left); a hand-over or a close by both posts nothing", y.a_margin as f64 / KAS as f64, y.b_margin as f64 / KAS as f64, c as f64 / KAS as f64, y.bond_of(SIDE_A) as f64 / KAS as f64, y.bond_of(SIDE_A) as f64 / y.a_margin as f64);
        assert_eq!(y.bond_of(SIDE_A), 2 * c / 10);
        let live = at_daa(&w, &y, y.pot(), 6_000, 970 + (c / KAS) as u32);
        // (A coin that landed after A's time, which B's applied take raised to T0 + 2: docs/DESIGN-EXIT-ONE.md, 2.2 (D).)
        let (hb, _) = tb::bilateral_hand_over(&w.lib, &live, &w.script("KpfBiHandOver"), SIDE_A, xk(&w.n), 0, w.payer(&w.n, &[fund_at(xk(&w.n), 980 + (c / KAS) as u32, 6_600)])).unwrap();
        ok("the loser hands its side on, posting no bond", &hb, &w.keys);
    }
}

// ======================================================================================== a signature made apart (review T27, A9)

// Review T27's three tests of `sign_apart`, the signer of a transaction that two keys sign on two machines, were written
// over a position of the 171-byte family; that family moved to contracts/legacy/ on 7 December 2026, and they are here
// over a bilateral position, whose hand-over and close by both the tool signs apart (`position hand-over --partial`,
// `key sign`): the same doors, shown on the form of both margins in the position.

fn only_keys(ks: &[&Keypair]) -> KeySet {
    let mut s = KeySet::new();
    for k in ks {
        s.add_keypair(**k);
    }
    s
}

/// The pushes of a signature script, as ranges.
fn chunks(s: &[u8]) -> Vec<std::ops::Range<usize>> {
    let (mut v, mut i) = (vec![], 0);
    while i < s.len() {
        let n = match s[i] {
            op @ 0x01..=0x4b => 1 + op as usize,
            0x4c => 2 + s[i + 1] as usize,
            0x4d => 3 + u16::from_le_bytes([s[i + 1], s[i + 2]]) as usize,
            0x4e => 5 + u32::from_le_bytes([s[i + 1], s[i + 2], s[i + 3], s[i + 4]]) as usize,
            _ => 1,
        };
        v.push(i..i + n);
        i += n;
    }
    v
}

struct Apart<'a> {
    what: &'static str,
    mk: Box<dyn Fn(thb::Swap) -> kpf_protocol::Result<OBuilt> + 'a>,
    /// The key of the first machine, the key it waits for, and the keys of the machines after it.
    first: Keypair,
    second: Keypair,
    rest: Vec<Keypair>,
}

/// The transactions of a bilateral position that two keys sign, as `sign_apart` is given them: a hand-over
/// (`KpfBiHandOver`: the leaver and the newcomer sign; the newcomer pays), signed first by the newcomer and first by the
/// leaver (its coin then left to the newcomer), and a close by both (`KpfBiCloseBoth`: both sides sign; side A pays).
fn apart_cases(w: &W) -> Vec<Apart<'_>> {
    let lib = w.lib;
    // (Side A's time 6,400, after the position landed: the coin that shows it is an argument the hand-over holds to that
    // time. With the time nothing, any input shows it, and a changed argument is no refusal: review T27, A9.)
    let base = w.base();
    let pos = OLive { s: Bilateral { a_cooldown: 6_400, ..base.s.clone() }, ..base };
    let swapped = move |f: thb::Swap| -> OLive<Bilateral> { OLive { s: Bilateral { a_key: f(pos.s.a_key), b_key: f(pos.s.b_key), ..pos.s.clone() }, ..pos.clone() } };
    let (s_pass, s_both) = (w.script("KpfBiHandOver"), w.script("KpfBiCloseBoth"));
    let (fa, fnc) = (vec![fund_at(xk(&w.a), 0xA1, 6_400)], vec![fund_at(xk(&w.n), 0xE1, 6_400)]);
    let newcomer = xk(&w.n);
    let hand_over = {
        let (swapped, s_pass, fnc) = (swapped.clone(), s_pass.clone(), fnc.clone());
        move |f: thb::Swap| tb::bilateral_hand_over(&lib, &swapped(f), &s_pass, SIDE_A, f(newcomer), 5 * KAS, Payer { funds: &thb::swap_funds(&fnc, f), change_to: f(newcomer), rate: MIN_FEE_RATE }).map(|r| r.0)
    };
    let both = {
        let (swapped, s_both, fa, a) = (swapped.clone(), s_both.clone(), fa.clone(), xk(&w.a));
        move |f: thb::Swap| tb::bilateral_close_both(&lib, &swapped(f), &s_both, 15 * KAS, 25 * KAS, Payer { funds: &thb::swap_funds(&fa, f), change_to: f(a), rate: MIN_FEE_RATE })
    };
    vec![
        Apart { what: "a hand-over, the newcomer signing first and paying", mk: Box::new(hand_over.clone()), first: w.n, second: w.a, rest: vec![w.a] },
        Apart { what: "a hand-over, the leaver signing first", mk: Box::new(hand_over), first: w.a, second: w.n, rest: vec![w.n] },
        Apart { what: "a close by both, side A paying", mk: Box::new(both), first: w.a, second: w.b, rest: vec![w.b] },
    ]
}

/// Review T27's A9 (T22's list), `t1b_r14_a_signature_made_apart_serves_its_transaction_and_its_place_only`, over a
/// bilateral position: signed on two machines it is the transaction of one machine to the byte, and verify takes it;
/// the co-signer's signature written at another place, beyond the signature script, or into the object's own input, an
/// argument changed after the signatures, or a signature spoiled: refused; no twin key leaves the machine.
#[test]
fn a9_a_signature_made_apart_serves_its_transaction_and_its_place_only() {
    let w = world();
    let (mut moved, mut args, mut beyond, mut n) = (0, 0, 0, 0);
    for c in apart_cases(&w) {
        let what = c.what;
        let (part, size) = thb::sign_apart(c.mk.as_ref(), &only_keys(&[&c.first])).unwrap_or_else(|e| panic!("{what}: {e}"));
        let rest = only_keys(&c.rest.iter().collect::<Vec<_>>());
        let done = part.sign_more(&rest).unwrap().finished().unwrap();
        assert!(kpf_protocol::verify::verify(&done.tx, &done.entries).is_ok(), "{what}: signed on two machines: {:?}", kpf_protocol::verify::verify(&done.tx, &done.entries).errors());
        assert_eq!(size, done.mass.size, "{what}: the size the twin measured is the whole transaction's");
        let whole = (c.mk)(&|k| k).unwrap().sign(&only_keys(&[&w.a, &w.b, &w.n])).unwrap_or_else(|e| panic!("{what}: {e}"));
        assert_eq!(done.tx, whole.tx, "{what}: the transaction of one machine, to the byte");
        let (si, at, key) = *part.open_sigs.iter().find(|(_, _, k)| *k == xk(&c.second)).expect("the co-signer's signature is waited for");
        let len = part.tx.inputs[si].signature_script.len();
        for off in [0usize, at - 1, at + 1, len - 65] {
            let mut p = part.clone();
            for s in p.open_sigs.iter_mut().filter(|(_, _, k)| *k == key) {
                s.1 = off;
            }
            let t = p.sign_more(&rest).unwrap().finished().unwrap();
            assert!(!kpf_protocol::verify::verify(&t.tx, &t.entries).is_ok(), "{what}: the co-signer's signature written at {off} instead of {at}");
            moved += 1;
        }
        let mut p = part.clone();
        p.open_sigs.iter_mut().for_each(|s| s.1 = len - 64);
        assert!(p.sign_more(&rest).is_err(), "{what}: a place that ends beyond the signature script");
        beyond += 1;
        let mut p = part.clone();
        p.open_sigs.push((0, 0, key));
        let t = p.sign_more(&rest).unwrap().finished().unwrap();
        assert!(!kpf_protocol::verify::verify(&t.tx, &t.entries).is_ok(), "{what}: the co-signer's signature written into the object's own signature script");
        let ss = done.tx.inputs[si].signature_script.clone();
        let ch = chunks(&ss);
        for j in 0..ch.len() - 1 {
            let mut t = done.clone();
            let mut d = ss[ch[j].clone()].to_vec();
            if d.len() <= 1 {
                d = if d == vec![0x51] { vec![0x52] } else { vec![0x51] };
            } else {
                let m = d.len();
                d[m - 1] ^= 1;
            }
            t.tx.inputs[si].signature_script = [&ss[..ch[j].start], &d[..], &ss[ch[j].end..]].concat();
            assert!(!kpf_protocol::verify::verify(&t.tx, &t.entries).is_ok(), "{what}: argument {j} of the script changed after the signatures");
            args += 1;
        }
        let mut spoiled = part.sign_more(&rest).unwrap();
        spoiled.tx.inputs[si].signature_script[at + 3] ^= 1;
        let t = spoiled.finished().expect("finished returns it");
        assert!(!kpf_protocol::verify::verify(&t.tx, &t.entries).is_ok(), "{what}: and verify refuses it");
        let bytes = serde_json::to_vec(&part).unwrap();
        for k in [&w.a, &w.b, &w.n] {
            let secret = blake2b(&[&b"kpf twin key"[..], &xk(k)[..]].concat());
            let twin = KeySet::new().add_secret(&secret).expect("a hash is a secret key");
            assert!(!part.entries.iter().any(|e| e.script_public_key == spk(&twin)) && !part.tx.outputs.iter().any(|o| o.script_public_key == spk(&twin)), "{what}: a twin key in the file");
            assert!(!part.tx.inputs.iter().any(|i| i.signature_script.windows(32).any(|x| x == twin)), "{what}: a twin key in a signature script");
            assert!(!bytes.windows(32).any(|x| x == secret), "{what}: a twin secret in the file");
        }
        n += 1;
    }
    println!("A9 on the form of both margins: {n} transactions signed apart; the co-signer's signature at {moved} other places refused; {beyond} beyond the script not signed; {args} arguments changed after signing refused");
    assert_eq!(n, 3);
}

/// Review T27's A9, `t1b_r14_an_output_is_of_a_registry_only_if_the_transaction_gives_it_that_id`, over a bilateral
/// position's hand-over: an output under an id is of that id only where an input of the transaction holds it; an id
/// no input holds, or a plain coin (the first machine's or the one left open) as the authorizing input, is no id's.
#[test]
fn a9_an_output_is_of_a_registry_only_if_the_transaction_gives_it_that_id() {
    let w = world();
    let mut tried = 0;
    for c in apart_cases(&w).into_iter().take(2) {
        let what = c.what;
        let (part, _) = thb::sign_apart(c.mk.as_ref(), &only_keys(&[&c.first])).unwrap();
        let registry = part.tx.outputs.iter().find_map(|o| o.covenant.map(|c| c.covenant_id)).expect("an output under an id");
        let under: Vec<usize> = (0..part.tx.outputs.len()).filter(|i| part.tx.outputs[*i].covenant.map(|c| c.covenant_id) == Some(registry)).collect();
        assert!(!under.is_empty());
        for i in &under {
            assert_eq!(part.bound(*i), Some(registry), "{what}: output {i} is of the registry");
            let mut p = part.clone();
            p.tx.outputs[*i].covenant = Some(kaspa_consensus_core::tx::CovenantBinding { authorizing_input: 0, covenant_id: Hash::from_bytes([0x5A; 32]) });
            assert_eq!(p.bound(*i), None, "{what}: an id no input holds");
            for ci in (0..part.entries.len()).filter(|c| part.entries[*c].covenant_id.is_none()) {
                let mut p = part.clone();
                p.tx.outputs[*i].covenant = Some(kaspa_consensus_core::tx::CovenantBinding { authorizing_input: ci as u16, covenant_id: registry });
                assert_eq!(p.bound(*i), None, "{what}: authorized by the plain coin at input {ci}");
                if part.open.iter().any(|(j, _)| *j == ci) {
                    p.entries[ci].covenant_id = Some(registry);
                    assert_eq!(p.bound(*i), None, "{what}: authorized by the open coin at input {ci}, which the file puts under the id");
                }
                tried += 1;
            }
            tried += 1;
        }
    }
    println!("A9 bound, on the form of both margins: {tried} outputs under an id the transaction does not give: no object of the registry");
    assert!(tried >= 4);
}

/// Review T27's A9, `t1b_fixed_f19_a_coin_is_not_signed_as_a_signature_a_script_waits_for`, over a bilateral position's
/// hand-over signed first by the leaver, the newcomer's coin left to it: a file that lists that coin among the
/// signatures a script waits for is refused and nothing is signed; as the file should list it, the coin is signed and
/// the transaction is whole; an input left to a key that is not its coin's is refused.
#[test]
fn a9_a_coin_is_not_signed_as_a_signature_a_script_waits_for() {
    let w = world();
    let cases = apart_cases(&w);
    let c = &cases[1];
    let (part, _) = thb::sign_apart(c.mk.as_ref(), &only_keys(&[&c.first])).unwrap();
    assert_eq!(part.open.len(), 1, "{}: the newcomer's coin is left to it", c.what);
    let (ci, key) = part.open[0];
    assert_eq!(key, xk(&w.n));
    let mut p = part.clone();
    p.open.clear();
    p.tx.inputs[ci].signature_script = [vec![65u8], vec![0xEE; 65]].concat();
    p.open_sigs.push((ci, 1, key));
    let r = p.sign_more(&only_keys(&[&w.n]));
    assert!(r.as_ref().err().is_some_and(|e| e.to_string().contains("is a plain coin, which the file lists among the signatures a script waits for")), "{:?}", r.map(|x| x.open_sigs));
    let honest = part.sign_more(&only_keys(&[&w.n])).unwrap().finished().unwrap();
    assert!(kpf_protocol::verify::verify(&honest.tx, &honest.entries).is_ok());
    let mut q = part.clone();
    q.open[0].1 = xk(&w.b);
    assert!(q.sign_more(&only_keys(&[&w.b, &w.n])).is_err(), "an input left to a key that is not its coin's");
}
