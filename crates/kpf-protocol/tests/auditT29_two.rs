//! Review T29 at the engine: accounts of two, step 2 (docs/DESIGN-BILATERAL-STEP2.md; its section 10 holds, section 11
//! is what was built). Independent of `two_step2.rs`: its own generator (splitmix64) and seeds, its own forced
//! transactions. Each test says whether it shows the scripts sound or documents a defect as it stands (a test that
//! documents a defect PASSES while asserting the defective behaviour, and names the finding).

use std::cell::RefCell;

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint, UtxoEntry};
use kaspa_consensus_core::Hash;
use kpf_protocol::cite;
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::{blake2b, sign_price, Attestation, CommitteeParams, EpochTable, Member, SignedPrice, EMPTY_TABLE};
use kpf_protocol::cross::{XTerms, SIDE_A, SIDE_B};
use kpf_protocol::oracle_build::{OBuilt, OLive, OPlan, OSigned};
use kpf_protocol::state::{sm8, LONG, SHORT};
use kpf_protocol::thin::price_right;
use kpf_protocol::thin_build::{self as thb, hash_spk, Anchor, Cited, LibScript, Payer};
use kpf_protocol::two::*;
use kpf_protocol::two_build::{self as tb, two_lib_genesis, two_lib_scripts};
use kpf_protocol::tx::{bv, iv, Arg, KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

const KAS: i64 = 100_000_000;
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
    fn tpl(&self) -> TwoTemplate {
        TwoTemplate { t: terms(), market: self.market.id(), committee: self.market.committee_id, scale: SC, price_max: self.market.p.price_max, dispute_daa: 50, bond_bps: 1_000 }
    }
    fn two(&self, units: i64, x: i64, am: i64, bm: i64) -> Two {
        let t = self.tpl();
        let l = TwoOrder { tpl: t.hash(), owner: xk(&self.a), way: LONG, left: units * SC, limit: x, margin: am, tip: 0, ask: 0, keep: 0, least: 0, end: 0 };
        let s = TwoOrder { owner: xk(&self.b), way: SHORT, margin: bm, ..l };
        two_match(&t, &l, am.max(NOTE_MIN), &s, bm.max(NOTE_MIN), units * SC, x).expect("the model's match").account
    }
    /// A long 10 units at 10 KAS against B, 20 KAS of margin a side (bond 4 KAS at 1,000 basis points).
    fn base(&self) -> OLive<Two> {
        at_daa(self, &self.two(10, P10, 20 * KAS, 20 * KAS), 40 * KAS, 6_000, 401)
    }
    fn who_of(&self, key: &[u8; 32]) -> &Keypair {
        [&self.a, &self.b, &self.c, &self.n, &self.f, &self.w].into_iter().find(|k| xk(k) == *key).expect("a key of the world")
    }
    fn stated(&self, account: &OLive<Two>, st: &Stated, said: &[u8]) -> OLive<Stated> {
        let who = self.who_of(&st.claimer);
        let f = coin(who, 30);
        let b = tb::two_state(&self.lib, account, &self.script("KpfTChange2"), st, said, self.payer(who, &f)).expect("a statement");
        let s = ok("a statement", &b, &self.keys);
        nth(&s, 0, *st, LANDED)
    }
    fn pointed(&self, st: &OLive<Stated>, point: i64, daa: u64) -> OLive<Pointed> {
        let f = coin(&self.w, 31);
        let (b, q) = tb::two_point(&self.lib, st, &self.script("KpfTPoint"), xk(&self.w), point, self.payer(&self.w, &f)).expect("a dispute");
        let s = ok("a dispute", &b, &self.keys);
        nth(&s, 0, q, daa)
    }
    fn cited(&self, price: i64) -> Cited {
        let market = self.market.id();
        let signed: Vec<SignedPrice> = self.members.iter().map(|k| sign_price(k, &self.cid.as_bytes(), &market, T0, price)).collect();
        let att = Attestation::collect(&self.table.s, &self.cid.as_bytes(), &market, T0, &signed).expect("a quorum");
        let funds = vec![fund_at(xk(&self.f), 90, 6_000)];
        let (b, note) = thb::note_write(&self.lib, &self.script("KpfTNote"), (&self.table, &att), xk(&self.f), self.payer(&self.f, &funds)).expect("a note");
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
    let table = OLive { s: EpochTable { members: table, total: 67 * KAS, from: 6_000, until: 9_000, quorum_bps: rp.quorum_bps, spread_bps: rp.spread_bps }, value: KAS as u64, id: Some(cid), op: op(20), daa: 6_000 };
    let funds = vec![fund_at(xk(&f), 1, 6_000)];
    let (g, lib) = two_lib_genesis(1, 10 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = two_lib_scripts(&gs.tx, 6_000);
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
/// Input `i`'s UTXO landed at `daa`.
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
fn at_daa(w: &W, x: &Two, held: i64, daa: u64, n: u32) -> OLive<Two> {
    OLive { s: x.clone(), value: held as u64, id: Some(w.oid), op: op(n), daa }
}
fn spk(k: &[u8; 32]) -> kaspa_consensus_core::tx::ScriptPublicKey {
    kpf_protocol::tx::p2pk_spk(k)
}
/// What output pays to `k` in all.
fn paid_to(sg: &OSigned, k: &[u8; 32]) -> i64 {
    sg.tx.outputs.iter().filter(|o| o.script_public_key == spk(k)).map(|o| o.value as i64).sum()
}

fn raw_stated(x: &Two, kind: i64, tk: &ATake, outs: Outs, t0: i64, held: i64, claimer: [u8; 32]) -> Stated {
    Stated { position: x.bound(kind, tk.side, t0).hash(), window: x.dispute_daa, late: x.t.late_daa, kind, t0, arg: tk.arg(), outs, bond: two_bond(x.pot(), x.bond_bps), claimer, held }
}
fn take_outs(b: &Two, side: i64, amount: i64, rows: &[Row], held: i64, claimer: [u8; 32]) -> Outs {
    let after = b.took(side, amount, rows).unwrap_or_else(|| Two { a_margin: 0, ..b.clone() });
    Outs::of(&[Out { key: false, to: after.hash(), value: held - amount }, Out { key: true, to: claimer, value: amount }]).expect("the take's outputs")
}
fn raw_take(x: &Two, side: i64, amount: i64, p: i64, t0: i64, held: i64) -> (Stated, ATake) {
    let tk = ATake { side, amount, rows: x.trace(&at(p)), skip: 0, leave: None };
    let key = x.key_of(side).expect("a side");
    let b = x.bound(KIND_ACCOUNT_TAKE, side, t0);
    let outs = take_outs(&b, side, amount, &tk.rows, held, key);
    (raw_stated(x, KIND_ACCOUNT_TAKE, &tk, outs, t0, held, key), tk)
}
#[allow(clippy::too_many_arguments)]
fn raw_end(x: &Two, kind: i64, side: i64, p: i64, fee: i64, pays: &[([u8; 32], i64)], t0: i64, held: i64, claimer: [u8; 32]) -> (Stated, ATake) {
    let l = &x.legs[0];
    let tk = ATake { side, amount: fee, rows: x.trace_without(&at(p), 1), skip: 1, leave: Some((kpf_protocol::reserve::Head::of(l), kpf_protocol::reserve::units_of(l))) };
    let outs = Outs::of(&pays.iter().map(|(k, v)| Out { key: true, to: *k, value: *v }).collect::<Vec<_>>()).expect("the end's outputs");
    (raw_stated(x, kind, &tk, outs, t0, held, claimer), tk)
}
fn pointed_raw(w: &W, st: &Stated, point: i64, n: u32) -> OLive<Pointed> {
    let q = Pointed { st: *st, disputer: xk(&w.w), point };
    OLive { value: (st.held + 2 * st.bond) as u64, s: q, id: Some(w.oid), op: op(n), daa: DISPUTED }
}
/// The end twin run on a disputed point 0 of `st`, with the verdict `verdict`: accepted?
fn end_runs(w: &W, x: &Two, st: &Stated, tk: &ATake, verdict: bool, n: u32) -> bool {
    let q = pointed_raw(w, st, 0, n);
    let on = x.bound(st.kind, tk.side, st.t0);
    let name = if st.kind == KIND_ACCOUNT_TAKE { "KpfTStepEnd2" } else { "KpfTStepLiq2" };
    let (b, _) = tb::two_answer_end(&w.lib, &q, &on, tk, &w.script(name), xk(&w.c), w.payer(&w.c, &coin(&w.c, 33)), Some(verdict)).expect("an answer");
    accepted(&b, &w.keys)
}
fn end_is(w: &W, what: &str, x: &Two, st: &Stated, tk: &ATake, right: bool) {
    assert!(end_runs(w, x, st, tk, right, 500), "{what}: the end twin refuses the verdict {right}");
    assert!(!end_runs(w, x, st, tk, !right, 501), "{what}: the end twin takes the verdict {}", !right);
}
fn state_build(w: &W, account: &OLive<Two>, st: &Stated, said: &[u8]) -> OBuilt {
    let who = w.who_of(&st.claimer);
    tb::two_state(&w.lib, account, &w.script("KpfTChange2"), st, said, w.payer(who, &coin(who, 34))).expect("built")
}
fn states(w: &W, account: &OLive<Two>, st: &Stated, said: &[u8]) -> bool {
    accepted(&state_build(w, account, st, said), &w.keys)
}

// ======================================================================================== T29-1 (high)

/// T29-1 (documents a defect): the bond of every statement and of every dispute is the pot at the bond rate
/// (`KpfTChange2` lines 214-216), and the pot is raised by anyone, unsigned and without bound, through `KpfTAdd2`.
/// B adds 900 KAS to its OWN margin (its coins stay its own); from then A's close alone posts 94 KAS where it posted
/// 4, and so does A's dispute of anything B states. B states a false close alone paying the whole account to itself;
/// unless someone posts 94 KAS within the dispute period, it is applied and A, whose margin is 20 KAS, has nothing.
#[test]
fn t29_1_bond_follows_a_pot_either_side_raises() {
    let w = world();
    let acct = w.base();
    let x = &acct.s;
    assert_eq!(two_bond(x.pot(), x.bond_bps), 4 * KAS);
    let (ab, added) = tb::two_add(&w.lib, &acct, &w.script("KpfTAdd2"), SIDE_B, 900 * KAS, w.payer(&w.b, &coin(&w.b, 410))).expect("an addition");
    let sg = ok("B adds 900 KAS to its own margin, nobody signing", &ab, &w.keys);
    let big = nth(&sg, 0, added.clone(), 6_100);
    let held = big.value as i64;
    assert_eq!((added.a_margin, added.b_margin), (20 * KAS, 920 * KAS));
    // A's close alone at the entry's price: the bond is 94 KAS, and the 4 KAS bond of before is refused.
    let (lst, ltk, e) = added.leave(SIDE_A, &at(P10), T0, held).expect("A closes alone");
    assert_eq!((lst.bond, e.pay_a, e.pay_b), (94 * KAS, 20 * KAS, 920 * KAS));
    assert!(states(&w, &big, &lst, &ltk.said()), "A's close with a bond of 94 KAS");
    assert!(!states(&w, &big, &Stated { bond: 4 * KAS, ..lst }, &ltk.said()), "A's close with the bond of before");
    // B's false close alone: the whole account to B.
    let (fst, ftk) = raw_end(&added, KIND_ACCOUNT_LEAVE, SIDE_B, P10, 0, &[(x.b_key, held)], T0, held, x.b_key);
    assert!(!added.bound(KIND_ACCOUNT_LEAVE, SIDE_B, T0).end_right(KIND_ACCOUNT_LEAVE, &ftk, &fst.claimer, &fst.outs, held), "the model: wrong at its end");
    let s = w.stated(&big, &fst, &ftk.said());
    // A's dispute posts B's bond, 94 KAS: one posting 4 KAS is refused.
    let (db, _) = tb::two_point(&w.lib, &s, &w.script("KpfTPoint"), xk(&w.a), 0, w.payer(&w.a, &coin(&w.a, 411))).expect("a dispute");
    ok("A's dispute posting 94 KAS", &db, &w.keys);
    refused_at("A's dispute posting 4 KAS", &set_value(&db, 0, s.value + 4 * KAS as u64), &w.keys, 1);
    // Nobody posts it: applied after the dispute period.
    let sg = ok("B's false close applied", &tb::two_settle(&w.lib, &s, &w.script("KpfTChangeSettle"), w.payer(&w.f, &coin(&w.f, 412))).expect("applied"), &w.keys);
    assert_eq!(paid_to(&sg, &x.a_key), 0, "A, whose margin was 20 KAS, has nothing");
    assert_eq!(paid_to(&sg, &x.b_key), held + 94 * KAS, "B has the account and its bond");
    println!("T29-1: after B adds 900 KAS to itself, every statement and dispute posts {} KAS (A's margin: 20 KAS)", lst.bond as f64 / KAS as f64);
}

// ======================================================================================== the committee-less path

/// Item 5 (as designed, said in KAS): an undisputed false statement of each kind, applied by `KpfTChangeSettle` as it
/// is. On the base account (20 KAS a side) the side that does not watch loses its whole margin, 20 KAS, in every kind;
/// a take of flag 0 writes ANY state under the registry of two: here an anchor of two (tag 28), through which an
/// order is then placed, and an account whose B key is C's, closed by A and C alone.
#[test]
fn t29_unwatched_false_statements() {
    let w = world();
    let acct = w.base();
    let x = &acct.s;
    let held = acct.value as i64;
    let settle = |st: &Stated, tk: &ATake, n: u32| -> OSigned {
        let s = w.stated(&acct, st, &tk.said());
        ok("applied", &tb::two_settle(&w.lib, &s, &w.script("KpfTChangeSettle"), w.payer(&w.f, &coin(&w.f, n))).expect("applied"), &w.keys)
    };
    let p = P10;
    // Kind 2, first flag 1: the account ends, all to A.
    let tk = ATake { side: SIDE_A, amount: PAY_MIN, rows: x.trace(&at(p)), skip: 0, leave: None };
    let st = raw_stated(x, KIND_ACCOUNT_TAKE, &tk, Outs::of(&[Out { key: true, to: x.a_key, value: held }]).unwrap(), T0, held, x.a_key);
    let sg = settle(&st, &tk, 420);
    assert_eq!((paid_to(&sg, &x.a_key) - st.bond, paid_to(&sg, &x.b_key)), (held, 0), "a take of flag 1: B loses 20 KAS");
    // Kind 2, flag 0, an anchor of two: an order is placed through it.
    let st = raw_stated(x, KIND_ACCOUNT_TAKE, &tk, Outs::of(&[Out { key: false, to: anchor_two_hash(), value: KAS }, Out { key: true, to: x.a_key, value: held - KAS }]).unwrap(), T0, held, x.a_key);
    let sg = settle(&st, &tk, 421);
    assert_eq!(sg.tx.outputs[0].script_public_key, tb::anchor_two_spk(&w.lib));
    let anchor: Anchor = nth(&sg, 0, (), 6_700);
    let o = TwoOrder { tpl: w.tpl().hash(), owner: xk(&w.c), way: LONG, left: SC, limit: P10, margin: 5 * KAS, tip: 0, ask: 0, keep: 0, least: 0, end: 0 };
    ok("an order placed through the anchor a false take wrote", &tb::two_place(&w.lib, &anchor, &w.script("KpfTPlace2"), &o, w.payer(&w.c, &coin(&w.c, 422))).expect("placed"), &w.keys);
    // Kind 2, flag 0, the account with C for B's key: closed by A and C.
    let forged = Two { b_key: xk(&w.c), ..x.clone() };
    let st = raw_stated(x, KIND_ACCOUNT_TAKE, &tk, Outs::of(&[Out { key: false, to: forged.hash(), value: held }]).unwrap(), T0, held, x.a_key);
    let sg = settle(&st, &tk, 423);
    let f = nth(&sg, 0, forged, 6_700);
    let both = ok("the forged account closed by A and C", &tb::two_both(&w.lib, &f, &w.script("KpfTBoth2"), held, 0, w.payer(&w.f, &coin(&w.f, 424))).expect("built"), &w.keys);
    assert_eq!((paid_to(&both, &x.a_key), paid_to(&both, &x.b_key)), (held, 0));
    // Kind 4 by A, kind 3 by B (on A, who stands well above its maintenance).
    let (st, tk) = raw_end(x, KIND_ACCOUNT_LEAVE, SIDE_A, p, 0, &[(x.a_key, held)], T0, held, x.a_key);
    let sg = settle(&st, &tk, 425);
    assert_eq!(paid_to(&sg, &x.b_key), 0, "a close alone: B loses 20 KAS");
    let (st, tk) = raw_end(x, KIND_ACCOUNT_LIQ, SIDE_A, p, 0, &[(x.b_key, held)], T0, held, x.b_key);
    let sg = settle(&st, &tk, 426);
    assert_eq!(paid_to(&sg, &x.a_key), 0, "a step: A loses 20 KAS");
}

// ======================================================================================== the time a side (U2, i)

/// Item 2 (sound): the time is written when stated and every way a statement ends keeps it: settled, answered wrong,
/// lapsed, late (landed a DAA before its time or a DAA past its lateness), dismissed and then applied at once, and
/// answered right twice (end, row) and then applied. A statement whose account has the time not written, written a
/// DAA lower, or written at the other side's place, is refused; a take whose outputs write the account with the
/// stater's time unwritten, the other side's time moved or the time at will moved is answered wrong (model and
/// engine).
#[test]
fn t29_time_a_side() {
    let w = world();
    let acct = w.base();
    let x = &acct.s;
    let held = acct.value as i64;
    let p = P10 * 11 / 10;
    let bound = x.bound(KIND_ACCOUNT_TAKE, SIDE_A, T0);
    let (st, tk) = x.take(SIDE_A, KAS, &at(p), T0, held).expect("a take");
    assert!(states(&w, &acct, &st, &tk.said()));
    for (bad, what) in [(x.clone(), "not written"), (Two { a_time: bound.a_time - 1, ..bound.clone() }, "a DAA lower"), (Two { b_time: bound.a_time, ..x.clone() }, "at B's place")] {
        assert!(!states(&w, &acct, &Stated { position: bad.hash(), ..st }, &tk.said()), "the time {what}");
    }
    // The outputs of a take: the stater's time unwritten, B's moved, the time at will moved.
    let after = bound.took(SIDE_A, KAS, &tk.rows).unwrap();
    for (bad, what) in [(x.took(SIDE_A, KAS, &tk.rows).unwrap(), "A's time unwritten"), (Two { b_time: 1, ..after.clone() }, "B's time moved"), (Two { at_will: 7_777, ..after.clone() }, "the time at will moved"), (Two { a_time: after.a_time + 1, ..after.clone() }, "A's time a DAA more")] {
        let outs = Outs::of(&[Out { key: false, to: bad.hash(), value: held - KAS }, Out { key: true, to: x.a_key, value: KAS }]).unwrap();
        let s2 = Stated { outs, ..st };
        assert!(!bound.end_right(KIND_ACCOUNT_TAKE, &tk, &s2.claimer, &s2.outs, held), "{what}: the model");
        end_is(&w, what, x, &s2, &tk, false);
    }
    // Each end, and what A may state after it.
    let s = w.stated(&acct, &st, &tk.said());
    let a_after = |sg: &OSigned, want: &Two, what: &str| {
        assert_eq!(sg.tx.outputs[0].script_public_key, hash_spk(&w.lib, &want.hash()), "{what}: the account with A's time");
        assert_eq!(want.a_time, T0 + 400);
        let again = at_daa(&w, want, sg.tx.outputs[0].value as i64, 7_000, 430);
        let (r1, rt1) = raw_take(want, SIDE_A, PAY_MIN, p, T0 + 399, again.value as i64);
        assert!(!states(&w, &again, &r1, &rt1.said()), "{what}: A again before its time");
        let (r2, rt2) = raw_take(want, SIDE_A, PAY_MIN, p, T0 + 400, again.value as i64);
        assert!(states(&w, &again, &r2, &rt2.said()), "{what}: A at its time");
    };
    let sg = ok("settled", &tb::two_settle(&w.lib, &s, &w.script("KpfTChangeSettle"), w.payer(&w.f, &coin(&w.f, 431))).expect("settled"), &w.keys);
    a_after(&sg, &after, "settled");
    // Late: built for a landing a DAA past its lateness; run at each landing about the two edges.
    let late = tb::two_late(&w.lib, &OLive { daa: (T0 + 101) as u64, ..s.clone() }, &w.script("KpfTChangeLate"), xk(&w.c), w.payer(&w.c, &coin(&w.c, 432))).expect("late");
    let settle = tb::two_settle(&w.lib, &OLive { daa: (T0 + 50) as u64, ..s.clone() }, &w.script("KpfTChangeSettle"), w.payer(&w.f, &coin(&w.f, 433))).expect("in time");
    for (daa, in_time) in [(T0 - 1, false), (T0, true), (T0 + 100, true), (T0 + 101, false)] {
        assert_eq!(accepted(&with_daa(&late, 0, daa as u64), &w.keys), !in_time, "late at {daa}");
        assert_eq!(accepted(&with_daa(&settle, 0, daa as u64), &w.keys), in_time, "settled at {daa}");
        assert_eq!(st.in_time(daa as u64), in_time, "the model at {daa}");
    }
    let sg = ok("ended as late, landed before its time", &with_daa(&late, 0, (T0 - 1) as u64), &w.keys);
    a_after(&sg, &bound, "late");
    // Dismissed: the statement stands again and is applied at once.
    let q = w.pointed(&s, 2, DISPUTED);
    let tardy = OLive { daa: (st.last_dispute() + 1) as u64, ..q.clone() };
    ok("dismissed", &tb::two_dismiss(&w.lib, &tardy, &w.script("KpfTPoint"), xk(&w.c), w.payer(&w.c, &coin(&w.c, 434))).expect("dismissed"), &w.keys);
    let again = OLive { s: st.again(), value: s.value, id: s.id, op: op(435), daa: (st.last_dispute() + 1) as u64 };
    let sg = ok("applied at once", &tb::two_settle(&w.lib, &again, &w.script("KpfTChangeSettle"), w.payer(&w.f, &coin(&w.f, 436))).expect("applied"), &w.keys);
    a_after(&sg, &after, "dismissed, then applied");
    // Answered right at its end, disputed again at its row, answered right, applied.
    let q0 = w.pointed(&s, 0, DISPUTED);
    let (b, right) = tb::two_answer_end(&w.lib, &q0, &bound, &tk, &w.script("KpfTStepEnd2"), xk(&w.c), w.payer(&w.c, &coin(&w.c, 437)), None).expect("an answer");
    assert!(right);
    let sg = ok("the end answered right", &b, &w.keys);
    let s1 = nth(&sg, 0, st.again(), DISPUTED + 1);
    let q1 = w.pointed(&s1, 1, DISPUTED + 2);
    let (b, right) = tb::two_answer_row(&w.lib, &q1, &tk, 1, &[0; 32], &x.legs[0], &w.script("KpfTStepRow"), xk(&w.c), w.payer(&w.c, &coin(&w.c, 438)), None).expect("a row");
    assert!(right);
    let sg = ok("the row answered right", &b, &w.keys);
    let s2 = nth(&sg, 0, st.again(), DISPUTED + 3);
    let sg = ok("applied", &tb::two_settle(&w.lib, &s2, &w.script("KpfTChangeSettle"), w.payer(&w.f, &coin(&w.f, 439))).expect("applied"), &w.keys);
    a_after(&sg, &after, "answered right twice, then applied");
}

/// Item 2, the longest hold (measured, sound to section 10's bound with an answering committee): B holds A's close
/// with a right take of 0.1 KAS out of its own surplus (nothing lost but fees), landed at the end of its lateness and
/// applied a dispute period later: 150 DAA of every 400 at this template (lateness 100, period 50), below the bound of
/// one life (200) in two. While B's take stands A states nothing; once it is applied A states at once; B states again
/// only 400 DAA after its time.
#[test]
fn t29_longest_hold() {
    let w = world();
    let acct = w.base();
    let x = &acct.s;
    let held = acct.value as i64;
    let p = P10;
    let (bst, btk) = x.take(SIDE_B, PAY_MIN, &at(p), T0, held).expect("B's right take of 0.1 KAS");
    let s = w.stated(&acct, &bst, &btk.said());
    // A's close on the account while B's take stands: the account is not there.
    let (lst, ltk, _) = x.leave(SIDE_A, &at(p), T0 + 1, held).expect("A's close");
    let b = state_build(&w, &acct, &lst, &ltk.said());
    refused_at("A's close while B's take stands", &swap_in(&w, &b, 0, &bst.hash(), LANDED), &w.keys, 1);
    // Applied; A at once, B only from its time.
    let sg = ok("B's take applied", &tb::two_settle(&w.lib, &s, &w.script("KpfTChangeSettle"), w.payer(&w.f, &coin(&w.f, 440))).expect("applied"), &w.keys);
    let after = x.bound(KIND_ACCOUNT_TAKE, SIDE_B, T0).took(SIDE_B, PAY_MIN, &btk.rows).unwrap();
    let next = nth(&sg, 0, after.clone(), 6_600);
    let (l2, lt2, _) = after.leave(SIDE_A, &at(p), T0 + 100, next.value as i64).expect("A at once");
    assert!(states(&w, &next, &l2, &lt2.said()));
    let (b2, bt2) = raw_take(&after, SIDE_B, PAY_MIN, p, T0 + 399, next.value as i64);
    assert!(!states(&w, &next, &b2, &bt2.said()), "B before its time");
    let life = x.t.late_daa + 2 * x.dispute_daa;
    let hold = x.t.late_daa + x.dispute_daa;
    println!("the longest hold of a right take: {hold} DAA of every {} (a life is {life}); its price: fees and 0.002 KAS a use, the 0.1 KAS taken is B's own", 2 * life);
    assert!(hold <= life && after.b_time - T0 == 2 * life);
}

// ======================================================================================== a step (U2, iii)

/// Item 3 (sound): a step on A by A's key, a step on B by B's key, are refused; a step on B by A is stated; a step
/// on A where A stands above its maintenance is answered wrong: the account comes back with B's (the stepper's)
/// time written, B's bond lost (half to whoever answered), the disputer's back; A states at once, B only from its
/// time. A step and a take spend the same output (whichever lands first).
#[test]
fn t29_step_by_the_other_side() {
    let w = world();
    let acct = w.base();
    let x = &acct.s;
    let held = acct.value as i64;
    let (sst, stk, _) = x.liq(SIDE_A, &at(P10 * 82 / 100), T0, held).expect("a step on A");
    assert!(states(&w, &acct, &sst, &stk.said()));
    assert!(!states(&w, &acct, &Stated { claimer: x.a_key, position: Two { a_time: T0 + 400, ..x.clone() }.hash(), ..sst }, &stk.said()), "A steps itself");
    let (bs, bk, _) = x.liq(SIDE_B, &at(P10 * 118 / 100), T0, held).expect("a step on B by A");
    assert_eq!(bs.claimer, x.a_key);
    assert!(states(&w, &acct, &bs, &bk.said()), "A steps B");
    assert!(!states(&w, &acct, &Stated { claimer: x.b_key, position: Two { b_time: T0 + 400, ..x.clone() }.hash(), ..bs }, &bk.said()), "B steps itself");
    // A wrong step on A (A at 20 KAS of 100 KAS of worth).
    let fee = 50_000_000;
    let (st, tk) = raw_end(x, KIND_ACCOUNT_LIQ, SIDE_A, P10, fee, &[(x.a_key, 20 * KAS - fee), (x.b_key, 20 * KAS), (x.b_key, fee)], T0, held, x.b_key);
    assert!(states(&w, &acct, &st, &tk.said()), "stated: KpfTChange2 reads no price");
    let s = w.stated(&acct, &st, &tk.said());
    let q = w.pointed(&s, 0, DISPUTED);
    let on = x.bound(KIND_ACCOUNT_LIQ, SIDE_A, T0);
    let (b, right) = tb::two_answer_end(&w.lib, &q, &on, &tk, &w.script("KpfTStepLiq2"), xk(&w.c), w.payer(&w.c, &coin(&w.c, 450)), None).expect("an answer");
    assert!(!right);
    let sg = ok("a wrong step answered wrong", &b, &w.keys);
    assert_eq!(sg.tx.outputs[0].script_public_key, hash_spk(&w.lib, &on.hash()));
    assert_eq!((on.a_time, on.b_time), (0, T0 + 400), "the stepper's time written");
    assert_eq!((paid_to(&sg, &xk(&w.w)), paid_to(&sg, &xk(&w.c)) >= st.bond / 2), (st.bond, true), "the disputer's bond back, half B's to who answered");
    let back = nth(&sg, 0, on.clone(), 7_000);
    let (a1, at1) = raw_take(&on, SIDE_A, PAY_MIN, P10 * 11 / 10, T0 + 1, back.value as i64);
    assert!(states(&w, &back, &a1, &at1.said()), "A at once");
    let (b1, bt1) = raw_end(&on, KIND_ACCOUNT_LIQ, SIDE_A, P10 * 82 / 100, 0, &[(x.b_key, held)], T0 + 399, back.value as i64, x.b_key);
    assert!(!states(&w, &back, &b1, &bt1.said()), "B before its time");
    // A step and a take spend the same output.
    let tb_ = state_build(&w, &acct, &x.take(SIDE_A, KAS, &at(P10 * 11 / 10), T0, held).unwrap().0, &x.take(SIDE_A, KAS, &at(P10 * 11 / 10), T0, held).unwrap().1.said());
    let sb = state_build(&w, &acct, &sst, &stk.said());
    assert_eq!(tb_.tx.inputs[0].previous_outpoint, sb.tx.inputs[0].previous_outpoint);
}

// ======================================================================================== the twins against their patterns

/// Item 1 and item 9 (sound at the engine; checks `two_step2` does not exercise): `KpfTStepEnd2` answers wrong a take
/// that leaves its leg out (skip 1; its row is right by `KpfTStepRow`, so the end's check is the only one) and a take
/// on an account of count 2; `KpfTStepLiq2` answers wrong an end that names leg 0 or leg 2; the generic scripts and
/// the twins shown a statement's kind as another are refused at their hash (`KpfTStepLiq2` kind 4 for 3 and 2 for 3,
/// `KpfTStepRow`, `KpfTChangeSettle`, `KpfTChangeLate`, `KpfTPoint`); `KpfTStepPrice2` shown kind 7 (its pattern's
/// covered branch) is refused; `KpfTChange2` refuses outputs of five entries, outputs of 42 bytes, and a statement
/// holding a sompi less than the account and its bond.
#[test]
fn t29_twins_and_patterns() {
    let w = world();
    let acct = w.base();
    let x = &acct.s;
    let held = acct.value as i64;
    let p = P10 * 11 / 10;
    // A take that leaves its leg out: the account would go on with no leg.
    let rows = x.trace_without(&at(p), 1);
    let l0 = &x.legs[0];
    let tk = ATake { side: SIDE_A, amount: KAS, rows: rows.clone(), skip: 1, leave: Some((kpf_protocol::reserve::Head::of(l0), kpf_protocol::reserve::units_of(l0))) };
    let b0 = x.bound(KIND_ACCOUNT_TAKE, SIDE_A, T0);
    let last = rows[0];
    let next = Two { a_margin: x.a_margin + last.gain - KAS, b_margin: x.b_margin - last.gain, ..b0.clone() };
    let h = blake2b(&[[0x20u8].to_vec(), blake2b(&[x.terms(), [0x20u8].to_vec(), last.h.to_vec()].concat()).to_vec(), next.moving()].concat());
    let outs = Outs::of(&[Out { key: false, to: h, value: held - KAS }, Out { key: true, to: x.a_key, value: KAS }]).unwrap();
    let st = raw_stated(x, KIND_ACCOUNT_TAKE, &tk, outs, T0, held, x.a_key);
    assert!(states(&w, &acct, &st, &tk.said()));
    assert!(!b0.end_right(KIND_ACCOUNT_TAKE, &tk, &st.claimer, &st.outs, held));
    end_is(&w, "a take that leaves its leg out", x, &st, &tk, false);
    let q = pointed_raw(&w, &st, 1, 460);
    let (b, right) = tb::two_answer_row(&w.lib, &q, &tk, 1, &[0; 32], &x.legs[0], &w.script("KpfTStepRow"), xk(&w.c), w.payer(&w.c, &coin(&w.c, 461)), None).expect("a row");
    assert!(right, "its row is right: only the end's skip check refuses it");
    ok("the row answered right", &b, &w.keys);
    // Count 2.
    let x2 = Two { count: 2, ..x.clone() };
    let (st, tk) = raw_take(&x2, SIDE_A, KAS, p, T0, held);
    assert!(!x2.bound(2, SIDE_A, T0).end_right(2, &tk, &st.claimer, &st.outs, held));
    end_is(&w, "a take on an account of count 2", &x2, &st, &tk, false);
    assert!(x2.leave(SIDE_A, &at(P10 * 105 / 100), T0, held).is_err(), "the model refuses a close of count 2");
    let (st, tk) = raw_end(&x2, KIND_ACCOUNT_LEAVE, SIDE_A, P10 * 105 / 100, 0, &[(x.a_key, 25 * KAS), (x.b_key, 15 * KAS)], T0, held, x.a_key);
    end_is(&w, "a close on an account of count 2", &x2, &st, &tk, false);
    // An end naming leg 0 or leg 2.
    let (lst, ltk, _) = x.leave(SIDE_A, &at(P10 * 105 / 100), T0, held).expect("a close");
    end_is(&w, "the close as it is", x, &lst, &ltk, true);
    for skip in [0i64, 2] {
        let tk2 = ATake { skip, ..ltk.clone() };
        let st2 = Stated { arg: tk2.arg(), ..lst };
        assert!(!x.bound(4, SIDE_A, T0).end_right(4, &tk2, &st2.claimer, &st2.outs, held));
        end_is(&w, &format!("a close naming leg {skip}"), x, &st2, &tk2, false);
    }
    // Kinds shown as others.
    let s = w.stated(&acct, &lst, &ltk.said());
    let q = w.pointed(&s, 0, DISPUTED);
    let on = x.bound(KIND_ACCOUNT_LEAVE, SIDE_A, T0);
    let (b, right) = tb::two_answer_end(&w.lib, &q, &on, &ltk, &w.script("KpfTStepLiq2"), xk(&w.c), w.payer(&w.c, &coin(&w.c, 462)), None).expect("an answer");
    assert!(right);
    ok("the close's end answered", &b, &w.keys);
    for k in [2i64, 3] {
        refused_at(&format!("KpfTStepLiq2 shown kind {k} for 4"), &with_arg(&b, 1, 6, iv(k)), &w.keys, 1);
    }
    let q1 = w.pointed(&s, 1, DISPUTED);
    let (rb, right) = tb::two_answer_row(&w.lib, &q1, &ltk, 1, &[0; 32], &x.legs[0], &w.script("KpfTStepRow"), xk(&w.c), w.payer(&w.c, &coin(&w.c, 463)), None).expect("a row");
    assert!(right);
    ok("the close's row answered", &rb, &w.keys);
    refused_at("KpfTStepRow shown kind 3 for 4", &with_arg(&rb, 1, 4, iv(3)), &w.keys, 1);
    let sb = tb::two_settle(&w.lib, &s, &w.script("KpfTChangeSettle"), w.payer(&w.f, &coin(&w.f, 464))).expect("settle");
    ok("settled as 4", &sb, &w.keys);
    refused_at("KpfTChangeSettle shown kind 3 for 4", &with_arg(&sb, 1, 4, iv(3)), &w.keys, 1);
    let lb = tb::two_late(&w.lib, &OLive { daa: (T0 + 101) as u64, ..s.clone() }, &w.script("KpfTChangeLate"), xk(&w.c), w.payer(&w.c, &coin(&w.c, 465))).expect("late");
    ok("late as 4", &lb, &w.keys);
    refused_at("KpfTChangeLate shown kind 2 for 4", &with_arg(&lb, 1, 4, iv(2)), &w.keys, 1);
    let pb = tb::two_lapse(&w.lib, &q, &w.script("KpfTPoint"), w.payer(&w.f, &coin(&w.f, 466))).expect("lapse");
    ok("lapsed as 4", &pb, &w.keys);
    refused_at("KpfTPoint.lapse shown kind 3 for 4", &with_arg(&pb, 1, 4, iv(3)), &w.keys, 1);
    // KpfTStepPrice2 shown kind 7.
    let (tst, ttk) = x.take(SIDE_A, KAS, &at(p), T0, held).expect("a take");
    let ts = w.stated(&acct, &tst, &ttk.said());
    let tq = w.pointed(&ts, 2, DISPUTED);
    let cited = w.cited(p);
    let (pr, right) = tb::two_answer_price(&w.lib, &tq, &x.bound(2, SIDE_A, T0), &ttk, &w.script("KpfTStepPrice2"), (&w.script("KpfTCite"), &cited), xk(&w.c), w.payer(&w.c, &coin(&w.c, 467)), None).expect("a price");
    assert!(right);
    ok("a price answered", &pr, &w.keys);
    refused_at("KpfTStepPrice2 shown kind 7", &with_arg(&pr, 1, 6, iv(7)), &w.keys, 1);
    // KpfTChange2: five entries, 42 bytes, a sompi less held.
    let five: Vec<u8> = (0..5).flat_map(|i| [&[1u8][..], &x.a_key, &sm8(if i == 0 { held - 4 * PAY_MIN } else { PAY_MIN })].concat()).collect();
    let b = state_build(&w, &acct, &tst, &ttk.said());
    // (The statement's state written for the outputs shown, so that the length alone is wrong.)
    let with_outs = |o: &[u8]| {
        let mut c = with_arg(&b, 1, 8, bv(o));
        c.tx.outputs[0].script_public_key = hash_spk(&w.lib, &tst.hash_with_outs(&blake2b(o)));
        c
    };
    ok("the take's outputs as they are, so written", &with_outs(&tst.outs.bytes()), &w.keys);
    refused_at("five entries", &with_outs(&five), &w.keys, 1);
    let mut odd = tst.outs.bytes();
    odd.push(0);
    refused_at("outputs of 83 bytes", &with_outs(&odd), &w.keys, 1);
    for flag in [0u8, 2] {
        let later: Vec<u8> = [tst.outs.bytes()[..41].to_vec(), [&[flag][..], &[7u8; 32], &sm8(PAY_MIN)].concat()].concat();
        assert!(change_refusal(x, 2, T0, &ttk.said(), &later, &x.a_key, held).is_some());
        refused_at(&format!("a later entry of flag {flag}"), &with_outs(&later), &w.keys, 1);
    }
    ok("the take as built", &b, &w.keys);
    refused_at("the statement holding a sompi less than the account and its bond", &set_value(&b, 0, acct.value + tst.bond as u64 - 1), &w.keys, 1);
    refused_at("the form a byte off", &with_arg(&b, 1, 10, bv(&[x.terms(), [1u8; 32].to_vec()].concat())), &w.keys, 1);
}

// ======================================================================================== the hand-over

/// Item 6: a hand-over both signed, an output changed after (the leaver's payment a sompi less, the account's value
/// a sompi more): refused (sound); the leaver paid nothing: taken (as designed: no script holds the price); an anchor
/// of two, an order and a statement shown in place of the account to `KpfTAdd2`, `KpfTPass2`, `KpfTChange2`,
/// `KpfTBoth2`: refused (sound). The builder's hazard measured: per lateness B wins two races with two additions to
/// its own margin, and the hand-over waits; the bond of every statement grows by a tenth of what B adds (T29-1).
#[test]
fn t29_hand_over() {
    let w = world();
    let acct = w.base();
    let x = &acct.s;
    let (b, _) = tb::two_pass(&w.lib, &acct, &w.script("KpfTPass2"), SIDE_A, xk(&w.n), 5 * KAS, w.payer(&w.n, &coin(&w.n, 470))).expect("a hand-over");
    let sg = ok("handed over", &b, &w.keys);
    assert_eq!(sg.tx.outputs[2].script_public_key, spk(&x.a_key));
    for (i, d) in [(2usize, -1i64), (0, 1)] {
        let mut tx = sg.tx.clone();
        tx.outputs[i].value = (tx.outputs[i].value as i64 + d) as u64;
        let v = kpf_protocol::verify::verify(&tx, &sg.entries);
        assert!(!v.is_ok() && !v.input_ok(1), "output {i} changed after both signed");
    }
    let (b0, _) = tb::two_pass(&w.lib, &acct, &w.script("KpfTPass2"), SIDE_A, xk(&w.n), 0, w.payer(&w.n, &coin(&w.n, 471))).expect("for nothing");
    let sg0 = ok("handed over for nothing", &b0, &w.keys);
    assert_eq!(paid_to(&sg0, &x.a_key), 0, "the leaver's price is the tool's alone");
    // Other objects in the account's place.
    let (st, tk) = x.take(SIDE_A, KAS, &at(P10 * 11 / 10), T0, acct.value as i64).unwrap();
    let order = TwoOrder { tpl: w.tpl().hash(), owner: x.a_key, way: LONG, left: SC, limit: P10, margin: 40 * KAS, tip: 0, ask: 0, keep: 0, least: 0, end: 0 };
    let builds = [
        ("KpfTAdd2", tb::two_add(&w.lib, &acct, &w.script("KpfTAdd2"), SIDE_B, KAS, w.payer(&w.b, &coin(&w.b, 472))).unwrap().0),
        ("KpfTPass2", b.clone()),
        ("KpfTChange2", state_build(&w, &acct, &st, &tk.said())),
        ("KpfTBoth2", tb::two_both(&w.lib, &acct, &w.script("KpfTBoth2"), 20 * KAS, 20 * KAS, w.payer(&w.f, &coin(&w.f, 473))).unwrap()),
    ];
    for (name, b) in builds.iter() {
        ok(name, b, &w.keys);
        for (h, what) in [(anchor_two_hash(), "an anchor of two"), (order.hash(), "an order"), (st.hash(), "a statement")] {
            refused_at(&format!("{name} shown {what}"), &swap_in(&w, b, 0, &h, 6_000), &w.keys, 1);
        }
    }
    // The race, measured over five latenesses: an addition to an account that landed a lateness ago keeps the time
    // at will; a second moves it a lateness on; the hand-over is held to it.
    let mut a = OLive { s: Two { at_will: 7_000, ..x.clone() }, ..acct.clone() };
    let (mut adds, mut fees, mut now) = (0, 0u64, 7_000u64);
    for round in 0..5u32 {
        for k in 0..2u32 {
            let (ab, next) = tb::two_add(&w.lib, &a, &w.script("KpfTAdd2"), SIDE_B, NOTE_MIN, w.payer(&w.b, &vec![fund_at(xk(&w.b), 480 + 2 * round + k, now)])).expect("an addition");
            let sg = ok("B adds to itself", &ab, &w.keys);
            fees += sg.fee + ORACLE_FEE as u64;
            adds += 1;
            a = nth(&sg, 0, next, now);
        }
        assert!(tb::two_pass(&w.lib, &a, &w.script("KpfTPass2"), SIDE_A, xk(&w.n), KAS, w.payer(&w.n, &vec![fund_at(xk(&w.n), 490 + round, now + 99)])).is_err(), "round {round}: the hand-over waits");
        assert_eq!(a.s.at_will, now as i64 + 100);
        now += 100;
    }
    let bond = two_bond(a.s.pot(), a.s.bond_bps);
    println!("hand-over held 5 latenesses by {adds} additions of 0.2 KAS to B's own margin: B paid {} KAS of fees and copies and parked {} KAS of its own; A's bond to state is now {} KAS (4 before)", fees as f64 / KAS as f64, adds as f64 * 0.2, bond as f64 / KAS as f64);
    assert_eq!(bond, 4 * KAS + 10 * NOTE_MIN / 10);
}

// ======================================================================================== the fold (U4)

/// Item 4 (sound, the model over 5,000 accounts to the sompi; the engine on the first 120 of them, the end at the
/// model's payments answered right and its other verdict refused): an end pays the pot and no more (with what no entry
/// pays to whoever applies, under 0.2 KAS), a side is paid within 0.1 KAS of its due after the fee, and a payment
/// moves to the other side only where it is below 0.1 KAS.
#[test]
fn t29_fold_to_the_sompi() {
    let w = world();
    let mut r = Sm(0x7429_0004);
    let (mut seen, mut engine, mut folded) = (0, 0, 0);
    for i in 0..5_000u32 {
        let Some(x) = random_two(&w, &mut r) else { continue };
        let kind = r.pick(&[KIND_ACCOUNT_LIQ, KIND_ACCOUNT_LEAVE]);
        let side = r.pick(&[SIDE_A, SIDE_B]);
        let e0 = x.legs[0].entry;
        let p = (e0 + r.range(-e0 / 3, e0 / 3)).max(1);
        let claimer = x.key_of(stater_of(kind, side)).unwrap();
        let rows = x.trace_without(&at(p), 1);
        let Some(e) = x.bound(kind, side, T0).ended(kind, side, 1, &rows, &claimer) else { continue };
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
            let pays: Vec<([u8; 32], i64)> = [(x.a_key, e.pay_a), (x.b_key, e.pay_b), (claimer, fee_paid)].into_iter().filter(|(_, v)| *v > 0).collect();
            if pays.is_empty() {
                continue;
            }
            let (st, tk) = raw_end(&x, kind, side, p, e.fee, &pays, T0, pot, claimer);
            end_is(&w, &format!("fold case {i}"), &x, &st, &tk, true);
            engine += 1;
        }
    }
    println!("t29_fold: {seen} ends, {folded} with a due folded, {engine} at the engine");
    assert!(seen >= 1_000 && engine >= 120 && folded >= 1, "{seen} {engine} {folded}");
}

// ======================================================================================== model against engine

/// A random account the match makes (A long), its asks 0 to 30 %, each side its cushion and up to 50 KAS more.
fn random_two(w: &W, r: &mut Sm) -> Option<Two> {
    let t = w.tpl();
    let units = r.range(1, 30);
    let x = r.range(P10 / 3, 3 * P10);
    let wth = worth(units * SC, x, SC);
    let (la, sa) = (r.pick(&[0, 0, 500, 1_234, 3_000]), r.pick(&[0, 0, 777, 3_000]));
    let (ea, eb) = (r.range(0, 50 * KAS), r.range(0, 50 * KAS));
    let am = cushion(wth, sa, 500) + r.pick(&[0, 1, ea]);
    let bm = cushion(wth, la, 500) + r.pick(&[0, 1, eb]);
    let mk = |owner: [u8; 32], way: i64, ask: i64, margin: i64| TwoOrder { tpl: t.hash(), owner, way, left: units * SC, limit: x, margin, tip: 0, ask, keep: 10_000, least: 0, end: 0 };
    two_match(&t, &mk(xk(&w.a), LONG, la, am), am.max(NOTE_MIN), &mk(xk(&w.b), SHORT, sa, bm), bm.max(NOTE_MIN), units * SC, x).ok().map(|m| m.account)
}

/// The price in [1, limit] at which the model's end of `kind` on `side` turns (taken at it, refused a sompi to one
/// side), by bisection; `None` where it does not turn.
fn edge(x: &Two, kind: i64, side: i64) -> Option<i64> {
    let claimer = x.key_of(stater_of(kind, side))?;
    let b = x.bound(kind, side, T0);
    let f = |p: i64| b.ended(kind, side, 1, &x.trace_without(&at(p), 1), &claimer).is_some();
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

/// Item 8, `KpfTChange2` against `change_refusal` (800 cases and more): accounts with one field off by one (a margin, a
/// cushion, a time, the time at will), what it holds about its pot, kinds 1 to 5, both sides, three keys, `t0` about
/// the stater's time, amounts and entries about the least payment, a note's least and what the account holds.
#[test]
fn t29_random_state() {
    let w = world();
    let mut r = Sm(0x7429_0001);
    let (mut taken, mut refused) = (0, 0);
    for i in 0..1_400u32 {
        let Some(x0) = random_two(&w, &mut r) else { continue };
        // Half the cases near a statement the rule takes (one thing off at the most), half drawn wide.
        let near = r.one_in(2);
        let mut x = Two { a_time: r.pick(&[0, T0 - 1, T0, T0 + 1, T0 + 2]), b_time: r.pick(&[0, T0, T0 + 1]), ..x0 };
        match r.range(0, 5) {
            0 => x.a_margin += r.pick(&[-1, 1]),
            1 => x.b_margin += r.pick(&[-1, 1]),
            2 => x.a_cushion += 1,
            3 => x.b_cushion += 1,
            4 => x.at_will = r.pick(&[0, T0, 9_999]),
            _ => {}
        }
        let held = x.pot() + r.pick(&[0, 0, 0, 1, -1, 2 * KAS]);
        let acct = at_daa(&w, &x, held, 6_000, 2_000 + i);
        let kind = if near { r.pick(&[2, 3, 4]) } else { r.pick(&[1, 2, 2, 2, 3, 3, 4, 4, 5]) };
        let side = if near { r.pick(&[SIDE_A, SIDE_B]) } else { r.pick(&[SIDE_A, SIDE_B, SIDE_A, SIDE_B, 0, 3]) };
        let stater = if kind == 3 { 3 - side } else { side };
        let claimer = if !near && r.one_in(4) { r.pick(&[x.a_key, x.b_key, xk(&w.c)]) } else { x.key_of(stater).unwrap_or(x.a_key) };
        let st_time = x.time_of(stater).unwrap_or(0);
        let t0 = if near { r.pick(&[st_time, st_time + 1, st_time + 1, st_time - 1]) } else { r.pick(&[st_time - 1, st_time, st_time + 1, T0]) }.max(0);
        let amount = if near { r.pick(&[PAY_MIN, PAY_MIN, KAS, PAY_MIN - 1]) } else { r.pick(&[PAY_MIN - 1, PAY_MIN, PAY_MIN + 1, KAS, 0]) };
        let mut said = ATake { side, amount, rows: x.trace(&at(x.legs[0].entry)), skip: (kind != 2) as i64, leave: None }.said();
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
        let outs: Vec<u8> = v.iter().flat_map(|(f, val)| [&[*f][..], &[0x44; 32], &sm8(*val)].concat()).collect();
        let Some(o) = Outs::read(&outs) else { continue };
        let pos_side = if side == 1 || side == 2 { side } else { 1 };
        let st = Stated { position: x.bound(kind, pos_side, t0).hash(), window: x.dispute_daa, late: x.t.late_daa, kind, t0, arg: blake2b(&said), outs: o, bond: two_bond(x.pot(), x.bond_bps), claimer, held };
        let want = change_refusal(&x, kind, t0, &said, &outs, &claimer, held);
        let got = states(&w, &acct, &st, &said);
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

/// Item 8, the end twins against `Two::end_right` (550 cases): prices at the turn of each end found by bisection
/// and a sompi about it, takes at the most a side takes and a sompi more, entries a sompi off, what is held a sompi
/// below the pot, accounts with a cushion or a margin a sompi off. Each twin takes the model's verdict and refuses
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
        let Some(x0) = random_two(&w, &mut r) else { continue };
        let mut x = x0.clone();
        match r.range(0, 7) {
            0 => x.a_cushion += r.pick(&[-1, 1]),
            1 => x.b_cushion += r.pick(&[-1, 1]),
            2 => x.a_margin += 1,
            3 => x.b_margin += 1,
            _ => {}
        }
        if x.a_cushion < 0 || x.b_cushion < 0 {
            continue;
        }
        let held = x.pot() + r.pick(&[0, 0, 0, 0, -1, KAS]);
        let side = r.pick(&[SIDE_A, SIDE_B]);
        let kind = r.pick(&[KIND_ACCOUNT_TAKE, KIND_ACCOUNT_LIQ, KIND_ACCOUNT_LEAVE]);
        let e0 = x.legs[0].entry;
        let p = match if kind == KIND_ACCOUNT_TAKE { None } else { edge(&x, kind, side) } {
            Some(t) if !r.one_in(4) => (t + r.pick(&[-1, 0, 0, 1])).max(1),
            _ => (e0 + r.range(-e0 / 4, e0 / 4)).max(1),
        };
        let claimer = x.key_of(stater_of(kind, side)).unwrap();
        let (st, tk) = if kind == KIND_ACCOUNT_TAKE {
            let max = x.take_max(side, &at(p));
            raw_take(&x, side, (max + r.pick(&[-1, 0, 0, 1, -KAS])).max(0), p, T0, held)
        } else {
            let b = x.bound(kind, side, T0);
            match b.ended(kind, side, 1, &x.trace_without(&at(p), 1), &claimer) {
                Some(e) => {
                    let mut pays: Vec<([u8; 32], i64)> = [(x.a_key, e.pay_a), (x.b_key, e.pay_b), (claimer, if e.fee >= PAY_MIN { e.fee } else { 0 })].into_iter().filter(|(_, v)| *v > 0).collect();
                    if pays.is_empty() {
                        continue;
                    }
                    if r.one_in(4) {
                        let k = r.range(0, pays.len() as i64 - 1) as usize;
                        pays[k].1 += r.pick(&[-1, 1]);
                    }
                    let fee = if r.one_in(8) { e.fee + 1 } else { e.fee };
                    raw_end(&x, kind, side, p, fee, &pays, T0, held, claimer)
                }
                None => raw_end(&x, kind, side, p, 0, &[(x.a_key, x.a_margin.max(PAY_MIN)), (x.b_key, x.b_margin.max(PAY_MIN))], T0, held, claimer),
            }
        };
        let want = x.bound(kind, side, T0).end_right(kind, &tk, &st.claimer, &st.outs, held);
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

/// Item 8, `KpfTStepPrice2` against `price_right` (60 cases): four committee prices (one above the market's limit,
/// one at it), each with the prices about its tolerance and about the limit.
#[test]
fn t29_random_price() {
    let w = world();
    let acct = w.base();
    let x = &acct.s;
    let g = x.t.g_bps;
    let pm = x.legs[0].price_max;
    let mut cases = 0;
    for (k, c) in [P10 * 11 / 10, P10 / 3 + 7, pm, pm + 12_345].into_iter().enumerate() {
        let cited = w.cited(c);
        let cc = c.min(pm);
        let lo = cc * (10_000 - g) / 10_000;
        let hi = ((cc * (10_000 + g) + 9_999) / 10_000).min(pm);
        for (j, p) in [lo - 1, lo, lo + 1, cc, hi - 1, hi, hi + 1, pm, pm + 1, 1, 0, -1, 2 * cc, cc / 2, 7].into_iter().enumerate() {
            let (st, tk) = raw_take(x, SIDE_A, PAY_MIN, p, T0, acct.value as i64);
            let q = pointed_raw(&w, &st, 2, 3_000 + (k * 20 + j) as u32);
            let b2 = x.bound(KIND_ACCOUNT_TAKE, SIDE_A, T0);
            let want = price_right(&x.legs[0], &tk.rows[0], c, g);
            let run_ = |v: Option<bool>| tb::two_answer_price(&w.lib, &q, &b2, &tk, &w.script("KpfTStepPrice2"), (&w.script("KpfTCite"), &cited), xk(&w.c), w.payer(&w.c, &coin(&w.c, 55)), v).expect("a price");
            assert_eq!(run_(None).1, want, "c {c} p {p}");
            assert!(accepted(&run_(Some(want)).0, &w.keys), "c {c} price {p}: the model's verdict {want} refused");
            assert!(!accepted(&run_(Some(!want)).0, &w.keys), "c {c} price {p}: the other verdict taken");
            cases += 1;
        }
    }
    assert_eq!(cases, 60);
}

/// Item 8, `KpfTPass2` against `Two::passed` (320 cases and more): the time at will about the landing and the coin a DAA
/// about it, what is held a sompi about the pot, both sides, the newcomer one of the account's keys or not, and the
/// account with one field off by one (which the hand-over must carry).
#[test]
fn t29_random_pass() {
    let w = world();
    let mut r = Sm(0x7429_0003);
    let (mut taken, mut refused) = (0, 0);
    for i in 0..500u32 {
        let Some(x0) = random_two(&w, &mut r) else { continue };
        let wt = r.pick(&[0i64, 6_500, 7_000, 7_001]);
        let mut x = Two { at_will: wt, a_time: r.pick(&[0, 9_000]), ..x0 };
        if r.one_in(3) {
            x.b_cushion += 1;
        }
        let held = x.pot() + r.pick(&[0, 0, 1, -1, KAS]);
        let landed = r.pick(&[6_000u64, 6_999, 7_000, 7_001]);
        let side = r.pick(&[SIDE_A, SIDE_B]);
        let to = r.pick(&[xk(&w.n), xk(&w.n), xk(&w.n), x.a_key, x.b_key]);
        let coin_at = r.pick(&[wt.max(1) as u64 - 1, wt as u64, wt as u64 + 1]);
        let f_landed = if landed as i64 >= x.at_will { landed as i64 } else { coin_at as i64 };
        let want = x.passed(side, to, landed as i64, f_landed, held).ok();
        let ok_x = Two { at_will: 0, ..x.clone() };
        let base = at_daa(&w, &ok_x, ok_x.pot(), landed, 4_000 + i);
        let (b, _) = tb::two_pass(&w.lib, &base, &w.script("KpfTPass2"), side, xk(&w.n), 0, w.payer(&w.n, &vec![fund_at(xk(&w.n), 95, coin_at)])).expect("built");
        let mut c = b.clone();
        c.entries[0] = UtxoEntry::new(held as u64, hash_spk(&w.lib, &x.hash()), landed, false, Some(w.oid));
        if let OPlan::Contract { redeem, .. } = &mut c.plans[0] {
            *redeem = kpf_protocol::thin_artifacts::kit().object(&w.lib, &x.hash());
        }
        if let OPlan::Contract { args, .. } = &mut c.plans[1] {
            args[4] = bv(&x.moving());
            args[6] = bv(&to);
            args[7] = iv(if landed as i64 >= x.at_will { 0 } else { 2 });
            args[9] = Arg::Sig(to);
        }
        let next = want.clone().unwrap_or_else(|| {
            let mut y = x.clone();
            if side == SIDE_A {
                y.a_key = to
            } else {
                y.b_key = to
            }
            y.at_will = x.at_will.max(landed as i64 + 100);
            y
        });
        c.tx.outputs[0] = kaspa_consensus_core::tx::TransactionOutput { value: held as u64, script_public_key: hash_spk(&w.lib, &next.hash()), covenant: c.tx.outputs[0].covenant };
        let got = accepted(&c, &w.keys);
        assert_eq!(got, want.is_some(), "case {i}: side {side} at will {wt} landed {landed} coin {coin_at} held {held} pot {}", x.pot());
        if got {
            taken += 1;
            assert_eq!((next.a_cushion, next.b_cushion, next.a_price, next.b_price, next.a_time, next.b_time, next.a_margin, next.b_margin), (x.a_cushion, x.b_cushion, x.a_price, x.b_price, x.a_time, x.b_time, x.a_margin, x.b_margin));
        } else {
            refused += 1;
        }
    }
    println!("t29_random_pass: {taken} taken, {refused} refused, by both");
    assert!(taken + refused >= 320 && taken >= 100 && refused >= 120, "{taken} {refused}");
}
