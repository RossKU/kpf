//! Bilateral positions, step 2, at the engine (docs/DESIGN-BILATERAL-STEP2.md 6.4; its section 10, U1 to U6, holds over
//! the sections above it: no `KpfTOver2` and none of its four tests; a withdrawal below the least payment refused; a side's
//! time written when it states; a step by the other side's key alone; kinds 3 and 4 of a first flag of 1 and entries
//! that sum to no more than the position holds; a side's due below the least added to the other side's entry; the
//! tests of U5). Every script of step 2 is run in the rusty-kaspa engine by the builders of `bilateral_build`, against the
//! model of `two`; a refusal is a transaction a builder made and then a test changed. The generic scripts of the
//! default library (`KpfStmtDisputePoint`, `KpfStmtAnswerRow`, `KpfStmtApply`, `KpfStmtVoid`) serve a statement on 183 bytes
//! as they are, by their own builders in `thin_build`.

use std::cell::RefCell;

use kaspa_consensus_core::hashing::sighash::{calc_schnorr_signature_hash, SigHashReusedValuesUnsync};
use kaspa_consensus_core::hashing::sighash_type::{SigHashType, SIG_HASH_ALL, SIG_HASH_ANY_ONE_CAN_PAY, SIG_HASH_NONE, SIG_HASH_SINGLE};
use kaspa_consensus_core::tx::{MutableTransaction, TransactionId, TransactionOutpoint, UtxoEntry};
use kaspa_consensus_core::Hash;
use kpf_protocol::cite;
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::{blake2b, sign_price, Attestation, CommitteeParams, EpochTable, Member, SignedPrice, EMPTY_TABLE};
use kpf_protocol::cross::{XTerms, SIDE_A, SIDE_B};
use kpf_protocol::error::to_hex;
use kpf_protocol::oracle_build::{OBuilt, OLive, OPlan, OSigned};
use kpf_protocol::state::{sm8, LONG, SHORT};
use kpf_protocol::thin::{favours_up, price_right_sided, VoidRule};
use kpf_protocol::thin_build::{self as thb, hash_spk, Anchor, Cited, LibScript, Payer};
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_artifacts::BILATERAL;
use kpf_protocol::bilateral_build::{self as tb, code_of, bilateral_lib_check, bilateral_lib_copy, bilateral_lib_names, bilateral_lib_scripts};
use kpf_protocol::tx::{bv, iv, Arg, KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Message, Secp256k1, SecretKey};

const KAS: i64 = 100_000_000;
/// The dispute period of the positions these tests state on (docs/DESIGN-STEP2-LEGS.md: a match asks 600 at the least
/// now; the positions are written by hand with the period of 50 these tests were written of).
const STATED_DAA: i64 = 50;
const SC: i64 = 100_000_000;
/// 10 KAS a unit.
const P10: i64 = 1_000_000_000;
/// The time the statements price at (the price notes' time).
const T0: i64 = 6_500;
/// Where a statement lands, and a dispute of it.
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
    b[31] = 0x78;
    TransactionOutpoint { transaction_id: TransactionId::from_bytes(b), index: 0 }
}
fn fund_at(key: [u8; 32], n: u32, daa: u64) -> KeyUtxo {
    KeyUtxo { outpoint: op(10_000 + n), amount: 1_000 * KAS as u64, daa, key }
}
fn coin(who: &Keypair, n: u32) -> Vec<KeyUtxo> {
    vec![fund_at(xk(who), n, 6_000)]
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
    genesis: kaspa_consensus_core::tx::Transaction,
    scripts: Vec<LibScript>,
    /// The covenant id the objects are under (a registry's).
    oid: Hash,
    /// The committee's id (its epoch table's covenant id).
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
    /// The position of A long `units` units at `x` against B, A bringing `am` and B `bm` (asks and keeps: the
    /// maintenance), as a match writes it.
    fn two(&self, units: i64, x: i64, am: i64, bm: i64) -> Bilateral {
        let t = self.tpl();
        let l = BilateralOrder { tpl: t.hash(), owner: xk(&self.a), direction: LONG, left: units * SC, price: x, margin: am, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
        let s = BilateralOrder { owner: xk(&self.b), direction: SHORT, margin: bm, ..l };
        // (docs/DESIGN-STEP2-LEGS.md: a template's dispute period is 600 at the least. The statements here keep the
        // period of 50 they were written of: a position written by hand, which no match writes now.)
        Bilateral { dispute_period: STATED_DAA, ..bilateral_match(&t, &l, am.max(NOTE_MIN), &s, bm.max(NOTE_MIN), units * SC, x).expect("the model's match").position }
    }
    /// The base position: A long 10 units at 10 KAS, 20 KAS of margin a side, live under the registry's id.
    fn base(&self) -> OLive<Bilateral> {
        self.live(self.two(10, P10, 20 * KAS, 20 * KAS), 0, 301)
    }
    /// `a` live, holding its pot and `more`.
    fn live<T: Clone>(&self, a: T, more: i64, n: u32) -> OLive<T>
    where
        T: Pot,
    {
        OLive { value: (a.pot_of() + more) as u64, s: a, id: Some(self.oid), op: op(n), daa: 6_000 }
    }
    fn who_of(&self, key: &[u8; 32]) -> &Keypair {
        [&self.a, &self.b, &self.c, &self.n, &self.f, &self.w].into_iter().find(|k| xk(k) == *key).expect("a key of the world")
    }
    /// The statement `st` made on `account`, its stater funding: built, run, and live at `LANDED`.
    fn stated(&self, position: &OLive<Bilateral>, st: &Statement, said: &[u8]) -> OLive<Statement> {
        let who = self.who_of(&st.stater_key);
        let f = coin(who, 30);
        let b = tb::bilateral_state(&self.lib, position, &self.script("KpfBiState"), st, said, self.payer(who, &f)).expect("a statement");
        let s = ok("a statement", &b, &self.keys);
        assert_eq!(s.tx.outputs[0].value, position.value + st.bond as u64);
        nth(&s, 0, *st, LANDED)
    }
    fn pointed(&self, st: &OLive<Statement>, point: i64) -> OLive<Pointed> {
        let f = coin(&self.w, 31);
        let (b, q) = tb::bilateral_point(&self.lib, st, &self.script("KpfStmtDisputePoint"), xk(&self.w), point, self.payer(&self.w, &f)).expect("a dispute");
        let s = ok("a dispute", &b, &self.keys);
        nth(&s, 0, q, DISPUTED)
    }
    /// The committee's price of the market for `T0`, written as a note and accepted by a chain block: its citation.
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

/// What an object holds at the least, for `W::live`.
trait Pot {
    fn pot_of(&self) -> i64;
}
impl Pot for Bilateral {
    fn pot_of(&self) -> i64 {
        self.pot()
    }
}
impl Pot for Statement {
    fn pot_of(&self) -> i64 {
        self.held + self.bond
    }
}
impl Pot for Pointed {
    fn pot_of(&self) -> i64 {
        self.st.held + 2 * self.st.bond
    }
}

fn world() -> W {
    world_of(&tb::bilateral_lib_names())
}

/// The world on a library of the live forms written before 8 December 2026 (`bilateral_lib_names_before`: with the 171
/// family's fifty-seven and the eight shared scripts no live object reaches).
fn world_before() -> W {
    world_of(&tb::bilateral_lib_names_before())
}

fn world_of(names: &[&'static str]) -> W {
    let (a, b, c, n, f, w) = (kp(1), kp(2), kp(3), kp(4), kp(9), kp(5));
    let members = [kp(101), kp(102), kp(103)];
    let mut keys = KeySet::new();
    for k in [&a, &b, &c, &n, &f, &w] {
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
    let funds = vec![fund_at(xk(&f), 1, 6_000)];
    // (A library of the twenty-eight of a reserve on either side too: 1,375 KAS at 11 KAS a copy.)
    let funds: Vec<kpf_protocol::tx::KeyUtxo> = funds.iter().map(|u| kpf_protocol::tx::KeyUtxo { amount: 2_000 * 100_000_000, ..u.clone() }).collect();
    let (g, lib) = tb::bilateral_lib_genesis_of(names, 1, 11 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = bilateral_lib_scripts(&gs.tx, 6_000);
    W { a, b, c, n, f, w, members, keys, lib, genesis: gs.tx, scripts, oid: Hash::from_bytes([0x52; 32]), cid, market, table, chain: RefCell::new(vec![]) }
}

fn terms() -> XTerms {
    XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 }
}

fn nth<T>(sg: &OSigned, i: usize, s: T, daa: u64) -> OLive<T> {
    let o = &sg.tx.outputs[i];
    OLive { s, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: i as u32 }, daa }
}

/// Why a transaction is refused: the builder, or the engine (the inputs that fail, the transaction-level errors).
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
/// The engine refuses it: an input's script fails, and no transaction-level rule but the mass of failing inputs.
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
/// The engine refuses it at input `i` (the script of the operation).
fn refused_at(what: &str, b: &OBuilt, keys: &KeySet, i: usize) {
    let f = refused(what, b, keys);
    assert!(f.contains(&i), "{what}: refused, but not by input {i}: {f:?}");
}
fn with_arg(b: &OBuilt, input: usize, i: usize, a: Arg) -> OBuilt {
    let mut c = b.clone();
    match &mut c.plans[input] {
        OPlan::Contract { args, .. } => args[i] = a,
        _ => panic!("input {input} is not a script"),
    }
    c
}
/// The verdict of input `i`'s script on the signed `sg` changed by `f` (a void's script inputs are signed by nobody, so
/// no signature of theirs covers the outputs; the change, which signing sets again, is changed here and not re-signed).
fn script_ok(sg: &OSigned, i: usize, f: impl Fn(&mut kaspa_consensus_core::tx::Transaction)) -> bool {
    let mut t = sg.tx.clone();
    f(&mut t);
    kpf_protocol::verify::run_inputs(&t, &sg.entries, kpf_protocol::verify::Meter::Unlimited)[i].is_ok()
}
fn set_value(b: &OBuilt, i: usize, v: u64) -> OBuilt {
    let mut c = b.clone();
    c.tx.outputs[i].value = v;
    c
}
fn set_spk(b: &OBuilt, i: usize, spk: kaspa_consensus_core::tx::ScriptPublicKey) -> OBuilt {
    let mut c = b.clone();
    c.tx.outputs[i].script_public_key = spk;
    c
}
/// Input `at`'s object shown as the state `h` (its UTXO entry and the redeem script of its slot).
fn swap_in(w: &W, b: &OBuilt, at: usize, h: &[u8; 32], daa: u64) -> OBuilt {
    let mut b = b.clone();
    b.entries[at] = UtxoEntry::new(b.entries[at].amount, hash_spk(&w.lib, h), daa, false, b.entries[at].covenant_id);
    if let OPlan::Contract { redeem, .. } = &mut b.plans[at] {
        *redeem = kpf_protocol::thin_artifacts::kit().object(&w.lib, h);
    }
    b
}

/// `tx` with the signature of the whole by `k` in the signature script of input `i` replaced by a valid signature
/// of `k` of the kind `ty` (review T28-2).
fn resign(tx: &kaspa_consensus_core::tx::Transaction, entries: &[UtxoEntry], i: usize, k: &Keypair, ty: SigHashType) -> kaspa_consensus_core::tx::Transaction {
    let secp = Secp256k1::new();
    let all = kpf_protocol::tx::sighash(tx, entries, i);
    let mut old = secp.sign_schnorr_no_aux_rand(&Message::from_digest(all), k).as_ref().to_vec();
    old.push(0x01);
    let pat = [vec![0x41], old].concat();
    let ss = &tx.inputs[i].signature_script;
    let at = ss.windows(pat.len()).position(|x| x == pat.as_slice()).expect("the signature in the script");
    let mt = MutableTransaction::with_entries(tx.clone(), entries.to_vec());
    let reused = SigHashReusedValuesUnsync::new();
    let h = calc_schnorr_signature_hash(&mt.as_verifiable(), i, ty, &reused).as_bytes();
    let sig = secp.sign_schnorr_no_aux_rand(&Message::from_digest(h), k);
    let mut new = sig.as_ref().to_vec();
    new.push(ty.to_u8());
    let mut tx2 = tx.clone();
    tx2.inputs[i].signature_script.splice(at + 1..at + 66, new);
    tx2
}

/// Review U5 (as T28-2): valid signatures of `k` of every other kind in place of its signature of the whole at input
/// `i` of `sg`: each refused by that input's script alone; the signature of the whole put back the same way is taken.
fn not_of_the_whole(what: &str, sg: &OSigned, i: usize, k: &Keypair) {
    let verdict = |tx: &kaspa_consensus_core::tx::Transaction| {
        let v = kpf_protocol::verify::verify(tx, &sg.entries);
        (v.is_ok(), (0..tx.inputs.len()).filter(|j| !v.input_ok(*j)).collect::<Vec<_>>(), v.tx_errors.clone())
    };
    assert!(verdict(&resign(&sg.tx, &sg.entries, i, k, SIG_HASH_ALL)).0, "{what}: the signature of the whole put back is taken");
    for ty in [SIG_HASH_NONE, SIG_HASH_SINGLE, SIG_HASH_ALL | SIG_HASH_ANY_ONE_CAN_PAY, SIG_HASH_NONE | SIG_HASH_ANY_ONE_CAN_PAY, SIG_HASH_SINGLE | SIG_HASH_ANY_ONE_CAN_PAY] {
        let (ok, failed, tx_errors) = verdict(&resign(&sg.tx, &sg.entries, i, k, ty));
        assert!(!ok && failed == vec![i] && tx_errors.is_empty(), "{what}: a valid signature of the kind {} is not refused by its script alone: {failed:?} {tx_errors:?}", ty.to_u8());
    }
}

/// The committee's prices: one a leg.
fn at(x: i64) -> Vec<i64> {
    vec![x]
}

/// A statement made, then disputed at `point` and answered at its end by the end twin: the verdict and the signed
/// answer.
fn end_answer(w: &W, position: &OLive<Bilateral>, st: &Statement, tk: &PosWithdraw, force: Option<bool>) -> (OBuilt, bool) {
    let s = w.stated(position, st, &tk.said());
    let q = w.pointed(&s, 0);
    let on = position.s.bound(st.kind, tk.side, st.t0);
    let name = if st.kind == KIND_POSITION_WITHDRAW || is_step(st.kind, tk) { "KpfBiAnswerWithdraw" } else { "KpfBiAnswerClose" };
    tb::bilateral_answer_withdraw(&w.lib, &q, &on, tk, &w.script(name), xk(&w.c), w.payer(&w.c, &coin(&w.c, 32)), force).expect("an answer")
}

// ----------------------------------------------------------------------------------------------- the core paths

/// A take by A, stated, disputed at its end and answered right by `KpfBiAnswerWithdraw`, then applied by `KpfStmtApply`
/// as it is: the position goes on with A's time written, the amount to A.
#[test]
fn two2_take() {
    let w = world();
    let pos = w.base();
    let x = &pos.s;
    let p = P10 * 11 / 10;
    let max = x.take_max(SIDE_A, &at(p));
    assert!(max > PAY_MIN);
    let (b, st, tk) = tb::bilateral_withdraw(&w.lib, &pos, &w.script("KpfBiState"), SIDE_A, max, &at(p), T0, w.payer(&w.a, &coin(&w.a, 40))).expect("a withdrawal");
    let sg = ok("a withdrawal stated", &b, &w.keys);
    println!("a withdrawal stated: {} bytes, storage mass {}", sg.mass.size, sg.mass.storage);
    let bound = x.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0);
    assert_eq!(st.position, bound.hash(), "the statement binds the position with A's time written");
    // (docs/DESIGN-STEP2-LEGS.md, the review's L1: a stater's time is written odd, the rule's and one DAA more.)
    assert_eq!((bound.a_cooldown, bound.b_cooldown), (T0 + 2 * (100 + 2 * 50) + 1, 0));
    assert_eq!(st.bond, 4 * KAS, "twice the lesser margin at the bond rate (review T29-1): the pot's on a balanced position");
    assert_eq!(bound.wrong_point(KIND_POSITION_WITHDRAW, &tk, &st.stater_key, &st.outs, st.held, &at(p)), None, "the statement is the rule's");
    // Applied, nobody disputing it.
    let live = nth(&sg, 0, st, LANDED);
    let sb = tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.f, &coin(&w.f, 41))).expect("applied");
    let applied = ok("a withdrawal applied", &sb, &w.keys);
    println!("a withdrawal applied: {} bytes, storage mass {}", applied.mass.size, applied.mass.storage);
    let after = bound.took(SIDE_A, max, &tk.rows).expect("taken");
    assert_eq!((applied.tx.outputs[0].value, &applied.tx.outputs[0].script_public_key), (pos.value - max as u64, &hash_spk(&w.lib, &after.hash())));
    assert_eq!((after.a_margin, after.b_margin), (20 * KAS + 10 * KAS - max, 10 * KAS));
    assert_eq!(after.legs[0].entry, p);
    assert_eq!((after.a_counter_margin, after.b_counter_margin, after.birth), (x.a_counter_margin, x.b_counter_margin, x.birth), "counter margins and the births carried unchanged");
    // (B's time as it was after A's applied withdrawal: EXIT-ONE's (D) retired, docs/DESIGN-LAYOUT-W3.md 4.1; it was
    // raised to the later of it and t0, its parity kept, and 2.)
    assert_eq!((after.a_cooldown, after.b_cooldown), (T0 + 401, x.b_cooldown));
    // Disputed at its end: answered right.
    let (ab, right) = end_answer(&w, &pos, &st, &tk, None);
    assert!(right);
    let sg = ok("a right take's end answered", &ab, &w.keys);
    println!("a withdrawal's end answered: {} bytes, storage mass {}", sg.mass.size, sg.mass.storage);
    refused_at("the same answered wrong", &end_answer(&w, &pos, &st, &tk, Some(false)).0, &w.keys, 1);
}

/// A step on A, stated by B, and a close alone by A: each answered right at its end by `KpfBiAnswerClose` and applied:
/// the position ends, each paid its due.
#[test]
fn two2_ends_core() {
    let w = world();
    let pos = w.base();
    let x = &pos.s;
    // At 8.03 KAS A has 0.3 KAS left of 80.3 KAS of worth: below 4.5 % (the maintenance less the tolerance), and below
    // the fee of the whole, so that no step restores it (docs/DESIGN-LAYOUT-W3.md 2.1: at 8.2 a step restores, and the
    // whole is answered WRONG).
    let low = P10 * 803 / 1000;
    let (b, st, tk, e) = tb::bilateral_liquidate(&w.lib, &pos, &w.script("KpfBiState"), SIDE_A, &at(low), T0, w.payer(&w.b, &coin(&w.b, 40))).expect("a step");
    assert_eq!(st.stater_key, xk(&w.b), "a step on A is B's");
    ok("a step stated", &b, &w.keys);
    let bound = x.bound(KIND_POSITION_LIQUIDATE, SIDE_A, T0);
    assert_eq!((bound.a_cooldown, bound.b_cooldown), (0, T0 + 401), "the stater's time is B's (odd: docs/DESIGN-STEP2-LEGS.md, L1)");
    println!("a step: {e:?}");
    let live = w.stated(&pos, &st, &tk.said());
    let sg = ok("a step applied", &tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.f, &coin(&w.f, 41))).expect("applied"), &w.keys);
    println!("a step applied: {} bytes, storage mass {}", sg.mass.size, sg.mass.storage);
    let (ab, right) = end_answer(&w, &pos, &st, &tk, None);
    assert!(right);
    ok("a step's end answered", &ab, &w.keys);
    // A close alone by A at 10.5 KAS.
    let (b, st, tk, e) = tb::bilateral_close(&w.lib, &pos, &w.script("KpfBiState"), SIDE_A, &at(P10 * 105 / 100), T0, w.payer(&w.a, &coin(&w.a, 42))).expect("a close alone");
    ok("a close stated", &b, &w.keys);
    assert_eq!((e.pay_a, e.pay_b, e.fee), (25 * KAS, 15 * KAS, 0));
    let live = w.stated(&pos, &st, &tk.said());
    let sg = ok("a close applied", &tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.f, &coin(&w.f, 43))).expect("applied"), &w.keys);
    println!("a close applied: {} bytes, storage mass {}", sg.mass.size, sg.mass.storage);
    let (ab, right) = end_answer(&w, &pos, &st, &tk, None);
    assert!(right);
    ok("a close's end answered", &ab, &w.keys);
}

// ----------------------------------------------------------------------------------------------- helpers of step 2

/// A small generator (xorshift), so that a failing case is found again.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + (self.next() % ((hi - lo + 1) as u64)) as i64
    }
    fn pick<T: Copy>(&mut self, v: &[T]) -> T {
        v[(self.next() % v.len() as u64) as usize]
    }
}

/// A withdrawal's outputs on the bound position `b`: the position as it goes on, holding `held - amount`, and the amount to
/// the stater.
fn take_outs(b: &Bilateral, side: i64, amount: i64, rows: &[Row], held: i64, stater_key: [u8; 32]) -> Outs {
    let after = b.took(side, amount, rows).unwrap_or_else(|| Bilateral { a_margin: 0, ..b.clone() });
    Outs::of(&[Out { key: false, to: after.hash(), value: held - amount }, Out { key: true, to: stater_key, value: amount }]).expect("the withdrawal's outputs")
}

/// A statement as it is given (what `KpfBiState` writes for it: the position bound with the stater's time), whatever
/// the rule says of it.
#[allow(clippy::too_many_arguments)]
fn raw_stated(x: &Bilateral, kind: i64, tk: &PosWithdraw, outs: Outs, t0: i64, held: i64, stater_key: [u8; 32]) -> Statement {
    Statement { position: x.bound(kind, tk.side, t0).hash(), dispute_period: x.dispute_period, max_delay: x.t.late_daa, kind, t0, arg: tk.arg(), outs, bond: x.bond_of(stater_of(kind, tk.side)), stater_key, held }
}

/// The take of `amount` by `side` at `p` as it is given.
fn raw_take(x: &Bilateral, side: i64, amount: i64, p: i64, t0: i64, held: i64) -> (Statement, PosWithdraw) {
    let tk = PosWithdraw { side, amount, rows: x.trace(&at(p)), skip: 0, leave: None };
    let key = x.key_of(side).expect("a side");
    let b = x.bound(KIND_POSITION_WITHDRAW, side, t0);
    let outs = take_outs(&b, side, amount, &tk.rows, held, key);
    (raw_stated(x, KIND_POSITION_WITHDRAW, &tk, outs, t0, held, key), tk)
}

/// An end (kind 3 or 4) on `side` at `p` with the entries `pays` (key, value) and the fee stated, as it is given.
#[allow(clippy::too_many_arguments)]
fn raw_end(x: &Bilateral, kind: i64, side: i64, p: i64, fee: i64, pays: &[([u8; 32], i64)], t0: i64, held: i64, stater_key: [u8; 32]) -> (Statement, PosWithdraw) {
    let l = &x.legs[0];
    let tk = PosWithdraw { side, amount: fee, rows: x.trace_without(&at(p), 1), skip: 1, leave: Some((kpf_protocol::reserve::Head::of(l), kpf_protocol::reserve::units_of(l))) };
    let outs = Outs::of(&pays.iter().map(|(k, v)| Out { key: true, to: *k, value: *v }).collect::<Vec<_>>()).expect("the end's outputs");
    (raw_stated(x, kind, &tk, outs, t0, held, stater_key), tk)
}

/// A disputed point of `st` as it stands under the registry's id (built by hand: the test holds the UTXO).
fn pointed_raw(w: &W, st: &Statement, point: i64, n: u32) -> OLive<Pointed> {
    let q = Pointed { st: *st, disputer: xk(&w.w), point };
    OLive { value: (st.held + 2 * st.bond) as u64, s: q, id: Some(w.oid), op: op(n), daa: DISPUTED }
}

/// The end twin run on a disputed point 0 of `st` (built by hand), with the verdict `verdict`: accepted?
fn end_runs(w: &W, x: &Bilateral, st: &Statement, tk: &PosWithdraw, verdict: bool, n: u32) -> bool {
    let q = pointed_raw(w, st, 0, n);
    let on = x.bound(st.kind, tk.side, st.t0);
    let name = if st.kind == KIND_POSITION_WITHDRAW || is_step(st.kind, tk) { "KpfBiAnswerWithdraw" } else { "KpfBiAnswerClose" };
    let (b, _) = tb::bilateral_answer_withdraw(&w.lib, &q, &on, tk, &w.script(name), xk(&w.c), w.payer(&w.c, &coin(&w.c, 33)), Some(verdict)).expect("an answer");
    accepted(&b, &w.keys)
}

/// The end twin takes the verdict `right` of `st` and refuses the other.
fn end_is(w: &W, what: &str, x: &Bilateral, st: &Statement, tk: &PosWithdraw, right: bool) {
    assert!(end_runs(w, x, st, tk, right, 500), "{what}: the end twin refuses the verdict {right}");
    assert!(!end_runs(w, x, st, tk, !right, 501), "{what}: the end twin takes the verdict {}", !right);
}

/// `KpfBiState` run on `st`, built as it is given: accepted?
fn states(w: &W, position: &OLive<Bilateral>, st: &Statement, said: &[u8]) -> bool {
    let who = w.who_of(&st.stater_key);
    let b = tb::bilateral_state(&w.lib, position, &w.script("KpfBiState"), st, said, w.payer(who, &coin(who, 34))).expect("built");
    accepted(&b, &w.keys)
}

/// The position `x` live, holding `held`, landed at `node daa`.
fn at_daa(w: &W, x: &Bilateral, held: i64, daa: u64, n: u32) -> OLive<Bilateral> {
    OLive { s: x.clone(), value: held as u64, id: Some(w.oid), op: op(n), daa }
}

// ----------------------------------------------------------------------------------------------- a bilateral registry

/// What the engine's log says of each opcode it ran: its name, and the two top items of the data stack before it.
type Ops = Vec<(String, [String; 2])>;

#[derive(Default)]
struct Log {
    part: Vec<u8>,
    ops: Ops,
    deepest: usize,
}

impl std::io::Write for Log {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.part.extend_from_slice(b);
        while let Some(i) = self.part.iter().position(|c| *c == b'\n') {
            let line: Vec<u8> = self.part.drain(..=i).collect();
            let line = String::from_utf8_lossy(&line);
            self.deepest = self.deepest.max(line.matches("\"0x").count());
            let op = line.trim_start_matches("Executing opcode: ").split([' ', ',']).next().unwrap_or_default().to_string();
            let stack = line.rsplit_once("dstack: [").map(|(_, s)| s.trim_end().trim_end_matches(']')).unwrap_or_default();
            let items: Vec<&str> = if stack.is_empty() { vec![] } else { stack.split(", ").map(|x| x.trim_matches('"')).collect() };
            let top = |d: usize| items.len().checked_sub(d).map(|j| items[j].to_string()).unwrap_or_default();
            self.ops.push((op, [top(2), top(1)]));
        }
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Input `i` of `tx` run in the engine with its log: the opcodes it ran, whether it failed, and the most items the
/// main and the alt stack held together before an opcode (the engine holds 244).
fn traced(tx: &kaspa_consensus_core::tx::Transaction, entries: &[UtxoEntry], i: usize) -> (Ops, bool, usize) {
    use kaspa_txscript::{caches::Cache, covenants::CovenantsContext, EngineCtx, EngineFlags, TxScriptEngine};
    let populated = kaspa_consensus_core::tx::PopulatedTransaction::new(tx, entries.to_vec());
    let cov = CovenantsContext::from_tx(&populated).expect("the covenant context");
    let reused = SigHashReusedValuesUnsync::new();
    let cache = Cache::new(10_000);
    let mut log = Log::default();
    let failed = {
        let mut vm = TxScriptEngine::from_transaction_input_with_script_units_limit(&populated, &tx.inputs[i], i, &entries[i], EngineCtx::new(&cache).with_reused(&reused).with_covenants_ctx(&cov), EngineFlags { sigop_script_units: 0u64.into() }, u64::MAX.into())
            .with_opcode_execution_log_buffer(&mut log);
        vm.execute().is_err()
    };
    (log.ops, failed, log.deepest)
}

fn hx(h: &[u8; 32]) -> String {
    format!("0x{}", to_hex(h))
}

/// The engine fails input `i` of `sg` at the check that an anchor's state is `want`, shown `shown`: the last opcode is
/// an equality's check of the two hashes, the anchor's state beside the one the script asks.
fn fails_at_anchor(what: &str, b: &OBuilt, keys: &KeySet, i: usize, shown: &[u8; 32], want: &[u8; 32]) {
    let sg = b.sign(keys).unwrap_or_else(|e| panic!("{what}: {e}"));
    let (ops, failed, _) = traced(&sg.tx, &sg.entries, i);
    assert!(failed, "{what}: TAKEN");
    // (An equality's check is `OpEqualVerify`, or `OpEqual` and then `OpVerify`: the two hashes are the top items
    // before the equality.)
    let (mut op, mut top) = ops.last().expect("an opcode").clone();
    if op == "OpVerify" && ops.len() >= 2 && ops[ops.len() - 2].0 == "OpEqual" {
        (op, top) = ("OpEqualVerify".to_string(), ops[ops.len() - 2].1.clone());
    }
    assert_eq!(op, "OpEqualVerify", "{what}: it failed at {op}, not at an equality's check");
    let mut got = top.to_vec();
    got.sort();
    let mut exp = vec![hx(shown), hx(want)];
    exp.sort();
    assert_eq!(got, exp, "{what}: it failed at a check of something else than the anchor's state");
}

/// 1.1: an order is placed through an anchor of 28; `KpfBackedOpen`, `KpfResOpen` and `KpfBidPlace` (in a library written
/// before 8 December 2026, which holds them) shown one, and
/// `KpfOrderPlace` shown an anchor of 7, each fail at its anchor's line; `bilateral_registry_check` refuses a genesis with
/// any other output, and the default build's registry check refuses a bilateral registry.
#[test]
fn two2_registry() {
    // (A library written before 8 December 2026: a new one holds no copy of the scripts of the 171 family or of the eight.)
    let w = world_before();
    let t = w.tpl();
    let funds = coin(&w.f, 1);
    let (rg, rid) = tb::bilateral_registry_genesis(&w.lib, 3, KAS as u64, w.payer(&w.f, &funds)).expect("a bilateral registry");
    let rgs = ok("a bilateral registry", &rg, &w.keys);
    assert_eq!(tb::bilateral_registry_check(&rgs.tx, &w.lib).expect("checked"), rid);
    assert!(thb::registry_check(&rgs.tx, &w.lib).is_err(), "a registry of the reserve-backed form is not one of two");
    let anchors = tb::bilateral_registry_anchors(&rgs.tx, &w.lib, 6_000);
    assert_eq!(anchors.len(), 3);
    let (seven, eight) = (blake2b(&[&[0x08u8][..], &sm8(7)].concat()), anchor_bilateral_hash());
    // A registry of the reserve-backed form is no bilateral registry, and one with an output more is refused.
    let (cg, _) = thb::registry_genesis(&w.lib, 2, KAS as u64, w.payer(&w.f, &coin(&w.f, 2))).expect("a covered registry");
    assert!(tb::bilateral_registry_check(&cg.tx, &w.lib).is_err(), "anchors of 7 are no bilateral registry");
    let mut more = rg.clone();
    more.tx.outputs.push(kaspa_consensus_core::tx::TransactionOutput { value: KAS as u64, script_public_key: hash_spk(&w.lib, &[0x11; 32]), covenant: more.tx.outputs[1].covenant });
    assert!(tb::bilateral_registry_check(&more.tx, &w.lib).is_err(), "a genesis with another output under the id");
    // An order through an anchor of 28.
    let o = BilateralOrder { tpl: t.hash(), owner: xk(&w.a), direction: LONG, left: 10 * SC, price: P10, margin: 20 * KAS, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
    let pb = tb::bilateral_place(&w.lib, &anchors[0], &w.script("KpfOrderPlace"), &o, w.payer(&w.a, &coin(&w.a, 3))).expect("placed");
    let sg = ok("an order through a bilateral anchor", &pb, &w.keys);
    assert_eq!(sg.tx.outputs[2].script_public_key, tb::anchor_bilateral_spk(&w.lib), "the bilateral anchor goes on");
    // KpfOrderPlace shown an anchor of 7.
    fails_at_anchor("KpfOrderPlace through an anchor of 7", &swap_in(&w, &pb, 0, &seven, 6_000), &w.keys, 1, &seven, &eight);
    // The three that spend an anchor of 7, shown an anchor of 28.
    let anchor7: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(70), daa: 6_000 };
    // (Step 1: `KpfResOpen`, shared with the default library, opens no reserve of a dispute period below 600.)
    let (sb, _) = thb::reserve_open(&w.lib, &anchor7, &w.script("KpfResOpen"), terms(), w.market.committee_id, xk(&w.b), 50 * KAS, 0, 600, 100, w.payer(&w.b, &coin(&w.b, 4))).expect("a reserve");
    ok("a reserve through an anchor of 7", &sb, &w.keys);
    fails_at_anchor("KpfResOpen through an anchor of 28", &swap_in(&w, &sb, 0, &eight, 6_000), &w.keys, 1, &eight, &seven);
    let cov = kpf_protocol::thin::Position { t: terms(), legs: vec![], a_key: xk(&w.a), b_key: xk(&w.b), a_margin: 20 * KAS, b_margin: 0, cooldown: 0, dispute_period: 50, bond_bps: 100, a_counter_margin: 0, b_counter_margin: 0, reserve: Some(thb::reserve_id(&anchor7, &w.market.committee_id, &kpf_protocol::reserve::Reserve::opened(terms(), xk(&w.b), 50 * KAS, 0, 50, 100, [0; 32]))) };
    let ob = thb::position_open(&w.lib, &anchor7, &w.script("KpfBackedOpen"), &cov, thb::reserve_seed(&anchor7), w.market.committee_id, w.payer(&w.a, &coin(&w.a, 5))).expect("a reserve-backed position");
    ok("a reserve-backed position through an anchor of 7", &ob, &w.keys);
    fails_at_anchor("KpfBackedOpen through an anchor of 28", &swap_in(&w, &ob, 0, &eight, 6_000), &w.keys, 1, &eight, &seven);
    let leg = w.tpl().leg(SC, P10);
    let bid = kpf_protocol::backed::Bid { sid: [0x5d; 32], key: xk(&w.f), tpl: kpf_protocol::backed::Bid::template(&terms_bytes(&terms()), &leg), direction: LONG, price: P10, left: 12 * SC, cmax: 3 * KAS, floor: KAS, fmax: 0, upto: 0 };
    let bb = thb::bid_place(&w.lib, &anchor7, &w.script("KpfBidPlace"), &bid, 100 * KAS as u64, w.payer(&w.f, &coin(&w.f, 6))).expect("a bid");
    ok("a bid through an anchor of 7", &bb, &w.keys);
    fails_at_anchor("KpfBidPlace through an anchor of 28", &swap_in(&w, &bb, 0, &eight, 6_000), &w.keys, 1, &eight, &seven);
}

// ----------------------------------------------------------------------------------------------- the statement

/// `KpfBiState` states kinds 2, 3 and 4, the bond at the pot's rate and at 0.2 KAS at the least; refuses kind 1 and
/// 5 to 15, a note, an entry a sompi below 0.1 KAS, a `said` of another length or form, a stater that is not the
/// stater's, a first flag not the kind's, entries above what the position holds, a bond a sompi off, an unsigned one
/// and a signature of the stater of another kind than the whole (review U5).
#[test]
fn two2_state() {
    let w = world();
    let pos = w.base();
    let x = &pos.s;
    let held = pos.value as i64;
    let (st, tk) = x.take(SIDE_A, 10 * KAS, &at(P10 * 11 / 10), T0, held).expect("a withdrawal");
    assert!(states(&w, &pos, &st, &tk.said()), "a withdrawal");
    let (lst, ltk, _) = x.leave(SIDE_A, &at(P10 * 105 / 100), T0, held).expect("a close");
    assert!(states(&w, &pos, &lst, &ltk.said()), "a close alone");
    let (sst, stk, _) = x.liq_or_step(SIDE_A, &at(P10 * 82 / 100), T0, held).expect("a step").expect("below its line");
    assert!(is_step(sst.kind, &stk), "a step of the leg, docs/DESIGN-LAYOUT-W3.md 2");
    assert!(states(&w, &pos, &sst, &stk.said()), "a step");
    assert_eq!(st.bond, 4 * KAS);
    // The bond at the least: a position of 1 KAS (its rate's bond 0.1 KAS).
    // (At 1.2 KAS, where it was 1.5: at 1.5 B has nothing left, and a withdrawal that leaves the other side to be liquidated is
    // wrong since several legs: docs/DESIGN-STEP2-LEGS.md 3.4, STEP2 16.)
    let small = w.live(w.two(1, P10 / 10, KAS / 2, KAS / 2), 0, 302);
    let (s2, t2) = small.s.take(SIDE_A, KAS / 5, &at(P10 * 12 / 100), T0, small.value as i64).expect("a small take");
    assert_eq!(s2.bond, NOTE_MIN, "a note's least at the least");
    assert!(states(&w, &small, &s2, &t2.said()));
    assert!(!states(&w, &small, &Statement { bond: s2.bond - 1, ..s2 }, &t2.said()), "a bond a sompi below the least");
    assert!(!states(&w, &pos, &Statement { bond: st.bond + 1, ..st }, &tk.said()), "a bond a sompi above the rate's");
    // Other kinds.
    for k in [0, 1, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16] {
        assert!(!states(&w, &pos, &Statement { kind: k, position: x.bound(k, SIDE_A, T0).hash(), ..st }, &tk.said()), "kind {k}");
    }
    // A note after the first entry, and entries a sompi below 0.1 KAS.
    let note = Outs::with_notes(&[(Out { key: false, to: [1; 32], value: held - KAS }, false), (Out { key: false, to: [2; 32], value: KAS }, true)]).expect("a note");
    assert!(!states(&w, &pos, &Statement { outs: note, ..st }, &tk.said()), "a note");
    let pays = |v: i64| raw_end(x, KIND_POSITION_CLOSE, SIDE_A, P10 * 105 / 100, 0, &[(x.a_key, v), (x.b_key, 15 * KAS)], T0, held, x.a_key);
    let (e1, et) = pays(PAY_MIN);
    assert!(states(&w, &pos, &e1, &et.said()), "an entry of 0.1 KAS is stated (wrong at its end, which is the answer's)");
    let (e2, et2) = pays(PAY_MIN - 1);
    assert!(!states(&w, &pos, &e2, &et2.said()), "an entry a sompi below 0.1 KAS");
    // The position as it goes on holds a note's least.
    let (t3, tk3) = raw_take(x, SIDE_A, held - NOTE_MIN + 1, P10 * 11 / 10, T0, held);
    assert!(!states(&w, &pos, &t3, &tk3.said()), "the position going on with a sompi less than a note's least");
    // A take of nothing, and a sompi below the least payment (review U1).
    for amount in [0, PAY_MIN - 1] {
        let (t4, tk4) = raw_take(x, SIDE_A, amount, P10 * 11 / 10, T0, held);
        let t4 = Statement { outs: Outs::of(&[Out { key: false, to: [7; 32], value: held - amount }, Out { key: true, to: x.a_key, value: PAY_MIN }]).unwrap(), ..t4 };
        assert!(!states(&w, &pos, &t4, &tk4.said()), "a withdrawal of {amount}");
    }
    // Kinds 3 and 4 take a first flag of 1, and no entries above what the position holds (review U3).
    let flag0 = Outs::of(&[Out { key: false, to: [3; 32], value: 25 * KAS }, Out { key: true, to: x.b_key, value: 15 * KAS }]).unwrap();
    assert!(!states(&w, &pos, &Statement { outs: flag0, ..lst }, &ltk.said()), "a close whose first entry is the position going on");
    let (e5, et5) = raw_end(x, KIND_POSITION_CLOSE, SIDE_A, P10 * 105 / 100, 0, &[(x.a_key, 25 * KAS), (x.b_key, 15 * KAS + 1)], T0, held, x.a_key);
    assert!(!states(&w, &pos, &e5, &et5.said()), "entries a sompi above what the position holds");
    // What is said: another length or form.
    let said = tk.said();
    for (bad, what) in [([said.clone(), vec![0]].concat(), "a byte more"), (said[..said.len() - 1].to_vec(), "a byte less"), (said[..116].to_vec(), "no row")] {
        let s = Statement { arg: blake2b(&bad), ..st };
        // (No row is of the form, and a withdrawal with no row is refused since review T29-6: its outputs are held to its
        // last row when stated. Kinds 3 and 4 with no row are of the form, and answered wrong at their end.)
        assert!(!states(&w, &pos, &s, &bad), "{what}");
    }
    for at_ in [24usize, 57, 90, 99] {
        let mut bad = said.clone();
        bad[at_] ^= 0x01;
        assert!(!states(&w, &pos, &Statement { arg: blake2b(&bad), ..st }, &bad), "a push byte at {at_}");
    }
    for side in [0i64, 3] {
        let mut bad = said.clone();
        bad[..8].copy_from_slice(&sm8(side));
        assert!(!states(&w, &pos, &Statement { arg: blake2b(&bad), ..st }, &bad), "a side {side}");
    }
    // The stater: a withdrawal or a close of A by B's key, a step on A by A's or by a third key (review U2, iii).
    assert!(!states(&w, &pos, &Statement { stater_key: x.b_key, ..st }, &tk.said()), "A's take claimed by B");
    assert!(!states(&w, &pos, &Statement { stater_key: x.b_key, position: x.bound(KIND_POSITION_CLOSE, SIDE_B, T0).hash(), ..lst }, &ltk.said()), "A's close claimed by B");
    for k in [x.a_key, xk(&w.c)] {
        assert!(!states(&w, &pos, &Statement { stater_key: k, ..sst }, &stk.said()), "a step on A by another key than B's");
    }
    // Unsigned, and signed of another kind than the whole.
    let b = tb::bilateral_state(&w.lib, &pos, &w.script("KpfBiState"), &st, &tk.said(), w.payer(&w.a, &coin(&w.a, 35))).expect("built");
    refused_at("signed by another key", &with_arg(&b, 1, 12, Arg::Sig(xk(&w.c))), &w.keys, 1);
    let sg = ok("a withdrawal", &b, &w.keys);
    not_of_the_whole("the stater of KpfBiState", &sg, 1, &w.a);
}

/// 2.3 with review U2: a withdrawal of A applied writes A's time and leaves B's; A's take or close before it is refused when
/// stated, at it taken; B states at once; B steps A at once.
#[test]
fn two2_time() {
    let w = world();
    let pos = w.base();
    let x = &pos.s;
    let p = P10 * 11 / 10;
    let (st, tk) = x.take(SIDE_A, 10 * KAS, &at(p), T0, pos.value as i64).expect("a withdrawal");
    let live = w.stated(&pos, &st, &tk.said());
    let sg = ok("applied", &tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.f, &coin(&w.f, 40))).expect("applied"), &w.keys);
    let after = x.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0).took(SIDE_A, 10 * KAS, &tk.rows).expect("taken");
    assert_eq!(sg.tx.outputs[0].script_public_key, hash_spk(&w.lib, &after.hash()));
    // (B's time as it was after A's applied withdrawal: EXIT-ONE's (D) retired, docs/DESIGN-LAYOUT-W3.md 4.1; it was
    // raised to the later of it and t0, its parity kept, and 2.)
    assert_eq!((after.a_cooldown, after.b_cooldown), (T0 + 401, x.b_cooldown));
    let next = at_daa(&w, &after, sg.tx.outputs[0].value as i64, 7_000, 303);
    let held = next.value as i64;
    // A, before its time: refused by the model and by KpfBiState. (Review T31-9: a bilateral statement is of a time of the members' grid: the last time of the
    // grid before A's, T0 + 300, and A's own, T0 + 400, where they were a DAA before it and it. Since several legs A's
    // time is odd, T0 + 401 (docs/DESIGN-STEP2-LEGS.md, L1): the last time of the grid before it is T0 + 400, and the
    // first at or after it T0 + 500.)
    let t1 = T0 + 400;
    assert!(after.take(SIDE_A, KAS, &at(p), t1, held).is_err());
    let (r1, rt1) = raw_take(&after, SIDE_A, KAS, p, t1, held);
    assert!(!states(&w, &next, &r1, &rt1.said()), "A's take before its time");
    let ends = after.ended(KIND_POSITION_CLOSE, SIDE_A, 1, &after.trace_without(&at(p), 1), &after.a_key).expect("A closes at its price");
    let pays: Vec<([u8; 32], i64)> = [(after.a_key, ends.pay_a), (after.b_key, ends.pay_b)].into_iter().filter(|(_, v)| *v > 0).collect();
    let (r2, rt2) = raw_end(&after, KIND_POSITION_CLOSE, SIDE_A, p, 0, &pays, t1, held, after.a_key);
    assert!(!states(&w, &next, &r2, &rt2.said()), "A's close before its time");
    let (r3, rt3) = raw_end(&after, KIND_POSITION_CLOSE, SIDE_A, p, 0, &pays, t1 + 100, held, after.a_key);
    assert!(states(&w, &next, &r3, &rt3.said()), "A's close at its time");
    let (ok1, okt) = after.take(SIDE_A, KAS, &at(p), T0 + 500, held).expect("A at its time");
    assert!(states(&w, &next, &ok1, &okt.said()), "A's take at its time");
    // B at once, a withdrawal; and a step of A by B at once. (Review T31-9: a bilateral statement is of a time of the members' grid: of T0, where they were of T0 + 1.)
    // (At 9.9 KAS, where it was 9: at 9 A has nothing left, and since several legs a withdrawal that leaves the other side
    // to be liquidated is wrong: B steps A instead, below. docs/DESIGN-STEP2-LEGS.md 3.4.)
    // (The exit's rebuild had A's applied withdrawal raise B's time to T0 + 2 (docs/DESIGN-EXIT-ONE.md 2.2 (D)); the
    // statement layout retired (D), docs/DESIGN-LAYOUT-W3.md 4.1: B's time is as it was, and B states of T0.)
    let (b0, bt0) = after.take(SIDE_B, KAS, &at(P10 * 99 / 100), T0, held).expect("B takes at once, of T0");
    assert!(states(&w, &next, &b0, &bt0.said()), "B states of T0");
    let (b1, bt) = after.take(SIDE_B, KAS, &at(P10 * 99 / 100), T0 + 100, held).expect("B takes at the next grid time");
    assert!(states(&w, &next, &b1, &bt.said()), "B states at the next grid time");
    // (After the withdrawal A holds 20 KAS from 11; at 9.2 it has 2 KAS of 92 KAS of worth.)
    let low = P10 * 92 / 100;
    let (s1, stk, _) = after.liq_or_step(SIDE_A, &at(low), T0 + 100, held).expect("B steps A at the next grid time").expect("below its line");
    assert!(states(&w, &next, &s1, &stk.said()), "a step on A by B at the next grid time");
    assert_eq!(x.bound(KIND_POSITION_LIQUIDATE, SIDE_A, T0).b_cooldown, T0 + 401, "the step writes B's time");
}

/// 2.6: A takes down to the larger of its maintenance with the tolerance and the counter margin B asked, and not a sompi
/// more; B the mirror (review T28-4: both sides varied).
#[test]
fn two2_take_floor() {
    let w = world();
    let t = w.tpl();
    for (side, ask) in [(SIDE_A, 0i64), (SIDE_A, 1_000), (SIDE_B, 0), (SIDE_B, 1_000)] {
        // The other side asked `ask` basis points of the side (and the side keeps all).
        let mk = |owner: [u8; 32], way: i64, ask: i64| BilateralOrder { tpl: t.hash(), owner, direction: way, left: 10 * SC, price: P10, margin: 20 * KAS, tip: 0, counter_margin: ask, margin_cap: 10_000, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
        let (la, sa) = if side == SIDE_A { (0, ask) } else { (ask, 0) };
        let m = bilateral_match(&t, &mk(xk(&w.a), LONG, la), 20 * KAS, &mk(xk(&w.b), SHORT, sa), 20 * KAS, 10 * SC, P10).expect("matched");
        let pos = w.live(m.position, 0, 310);
        let x = &pos.s;
        let p = if side == SIDE_A { P10 * 11 / 10 } else { P10 * 9 / 10 };
        let rows = x.trace(&at(p));
        let floor = x.floor(side, rows.last().unwrap());
        let mm = (rows.last().unwrap().wa * 550 + 9_999) / 10_000;
        assert_eq!(floor, mm.max(if side == SIDE_A { x.b_counter_margin } else { x.a_counter_margin }));
        let max = x.take_max(side, &at(p));
        assert_eq!(max, 30 * KAS - floor, "side {side}, ask {ask}");
        let (st, tk) = x.take(side, max, &at(p), T0, pos.value as i64).expect("at the floor");
        end_is(&w, &format!("side {side} ask {ask} at its floor"), x, &st, &tk, true);
        assert!(x.take(side, max + 1, &at(p), T0, pos.value as i64).is_err());
        let (st, tk) = raw_take(x, side, max + 1, p, T0, pos.value as i64);
        end_is(&w, &format!("side {side} ask {ask} a sompi past its floor"), x, &st, &tk, false);
    }
}

/// The end of a right take disputed is answered right (the disputer's bond out, a quarter each at their places); a
/// take a sompi over is answered wrong (the position as bound back, the stater's bond out).
#[test]
fn two2_take_answers() {
    let w = world();
    let pos = w.base();
    let x = &pos.s;
    let p = P10 * 11 / 10;
    let max = x.take_max(SIDE_A, &at(p));
    let (st, tk) = x.take(SIDE_A, max, &at(p), T0, pos.value as i64).expect("a withdrawal");
    let (b, right) = end_answer(&w, &pos, &st, &tk, None);
    assert!(right);
    let sg = ok("right", &b, &w.keys);
    let v = pos.value + 2 * st.bond as u64;
    // (Decision 206 of docs/DESIGN-STAKE-CAP.md: 0.1 KAS to who answered, the rest of the disputer's bond kept; the
    // stater has its quarter at the apply.)
    assert_eq!((sg.tx.outputs[0].value, &sg.tx.outputs[0].script_public_key), (v - kpf_protocol::thin_build::ANSWER_PAY as u64, &hash_spk(&w.lib, &st.again().hash())), "the statement again, holding its bond and the disputer's less 0.1 KAS");
    assert!(sg.tx.outputs.iter().all(|o| o.script_public_key != kpf_protocol::tx::p2pk_spk(&x.a_key)), "nothing to the stater at the answer");
    // A sompi over: wrong.
    let (st2, tk2) = raw_take(x, SIDE_A, max + 1, p, T0, pos.value as i64);
    let s = w.stated(&pos, &st2, &tk2.said());
    let qd = w.pointed(&s, 0);
    let on = x.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0);
    let (b, right) = tb::bilateral_answer_withdraw(&w.lib, &qd, &on, &tk2, &w.script("KpfBiAnswerWithdraw"), xk(&w.c), w.payer(&w.c, &coin(&w.c, 36)), None).expect("an answer");
    assert!(!right);
    let sg = ok("wrong", &b, &w.keys);
    let m = sg.tx.outputs.len() - 1;
    assert_eq!((sg.tx.outputs[0].value, &sg.tx.outputs[0].script_public_key), (pos.value, &hash_spk(&w.lib, &on.hash())), "the position as bound, A's time written");
    assert_eq!((sg.tx.outputs[m - 1].value as i64, &sg.tx.outputs[m - 1].script_public_key), (st2.bond, &kpf_protocol::tx::p2pk_spk(&xk(&w.w))), "the disputer's bond back");
    assert_eq!((sg.tx.outputs[m].value as i64, &sg.tx.outputs[m].script_public_key), (st2.bond / 2, &kpf_protocol::tx::p2pk_spk(&xk(&w.c))), "half the stater's to who answered");
}

/// A closes alone at 10.5: applied, A is paid at the object's index, B from the end, the bond back. A close by A where
/// A is below its maintenance with the tolerance and B is not is answered wrong.
#[test]
fn two2_leave() {
    let w = world();
    let pos = w.base();
    let x = &pos.s;
    let (st, tk, e) = x.leave(SIDE_A, &at(P10 * 105 / 100), T0, pos.value as i64).expect("a close");
    assert_eq!((e.pay_a, e.pay_b, e.fee, e.to_applier), (25 * KAS, 15 * KAS, 0, 0));
    let live = w.stated(&pos, &st, &tk.said());
    let sg = ok("applied", &tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.f, &coin(&w.f, 40))).expect("applied"), &w.keys);
    let m = sg.tx.outputs.len() - 1;
    let spk = kpf_protocol::tx::p2pk_spk;
    assert_eq!((sg.tx.outputs[0].value as i64, &sg.tx.outputs[0].script_public_key), (25 * KAS, &spk(&x.a_key)), "A at the object's index");
    assert_eq!((sg.tx.outputs[m].value as i64, &sg.tx.outputs[m].script_public_key), (15 * KAS, &spk(&x.b_key)), "B from the end");
    assert_eq!((sg.tx.outputs[m - 1].value as i64, &sg.tx.outputs[m - 1].script_public_key), (st.bond, &spk(&x.a_key)), "the bond back");
    assert!(sg.tx.outputs.iter().all(|o| o.covenant.is_none() || o.script_public_key == tb::bilateral_script_spk("KpfStmtApply").unwrap()), "nothing stays under the registry's id");
    // At 8.4 A has 4 KAS of 84 KAS of worth: below 5.5 %; B has 36, not below 4.5 %.
    let p = P10 * 84 / 100;
    assert!(x.leave(SIDE_A, &at(p), T0, pos.value as i64).is_err());
    let (st, tk) = raw_end(x, KIND_POSITION_CLOSE, SIDE_A, p, 0, &[(x.a_key, 4 * KAS), (x.b_key, 36 * KAS)], T0, pos.value as i64, x.a_key);
    end_is(&w, "A closes below its maintenance with the tolerance", x, &st, &tk, false);
    // And B closes there: B stands above.
    let (st, tk, e) = x.leave(SIDE_B, &at(p), T0, pos.value as i64).expect("B closes alone");
    assert_eq!((e.pay_a, e.pay_b), (4 * KAS, 36 * KAS));
    end_is(&w, "B closes at 8.4", x, &st, &tk, true);
}

/// A step on A below its maintenance less the tolerance ends the position: A its rest less the fee, B its due, the
/// liquidator (B) the fee. One where A stands at its maintenance less the tolerance is answered wrong.
#[test]
fn two2_liq() {
    let w = world();
    let pos = w.base();
    let x = &pos.s;
    // (Build STEP, docs/DESIGN-LAYOUT-W3.md 2.1: at 8.2 A's 2 KAS are above the fee of the whole, and a step of the leg
    // restores it: the whole is refused there, and answered WRONG. At 8.03 no step restores: the whole, its fee all A's
    // 0.3 KAS, below 0.5 % of 80.3 KAS.)
    assert!(x.liq(SIDE_A, &at(P10 * 82 / 100), T0, pos.value as i64).is_err(), "no whole where a step restores");
    let fee82 = 41_000_000;
    let (st, tk) = raw_end(x, KIND_POSITION_LIQUIDATE, SIDE_A, P10 * 82 / 100, fee82, &[(x.a_key, 2 * KAS - fee82), (x.b_key, 38 * KAS), (x.b_key, fee82)], T0, pos.value as i64, x.b_key);
    end_is(&w, "a whole at 8.2, where a step restores", x, &st, &tk, false);
    let (st, tk, e) = x.liq(SIDE_A, &at(P10 * 803 / 1000), T0, pos.value as i64).expect("the whole");
    assert_eq!((e.pay_a, e.pay_b, e.fee), (0, 3_970_000_000, 30_000_000), "the fee is all of A's 0.3 KAS");
    let live = w.stated(&pos, &st, &tk.said());
    let sg = ok("applied", &tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.f, &coin(&w.f, 40))).expect("applied"), &w.keys);
    let spk = kpf_protocol::tx::p2pk_spk;
    let to_b: i64 = sg.tx.outputs.iter().filter(|o| o.script_public_key == spk(&x.b_key)).map(|o| o.value as i64).sum();
    assert_eq!(to_b, e.pay_b + e.fee + st.bond, "B's due, the fee to the liquidator and B's bond back");
    assert!(sg.tx.outputs.iter().all(|o| o.script_public_key != spk(&x.a_key)), "nothing to A");
    println!("a whole applied: storage mass {}", sg.mass.storage);
    // At 8.4: A has 4 KAS, 4.5 % of 84 is 3.78: not below.
    let p = P10 * 84 / 100;
    assert!(x.liq(SIDE_A, &at(p), T0, pos.value as i64).is_err());
    let fee = 42_000_000;
    let (st, tk) = raw_end(x, KIND_POSITION_LIQUIDATE, SIDE_A, p, fee, &[(x.a_key, 4 * KAS - fee), (x.b_key, 36 * KAS), (x.b_key, fee)], T0, pos.value as i64, x.b_key);
    end_is(&w, "a step on A at its maintenance", x, &st, &tk, false);
}

/// Review U4: a side's due below 0.1 KAS is added to the other side's entry; a statement with an entry below it is
/// refused; an end with no entry of 0.1 KAS cannot be stated.
#[test]
fn two2_small() {
    let w = world();
    let pos = w.base();
    let x = &pos.s;
    // At 8.005 A is due 0.05 KAS: B closes alone and is paid it with its own.
    let p = P10 * 8_005 / 10_000;
    let (st, tk, e) = x.leave(SIDE_B, &at(p), T0, pos.value as i64).expect("B closes");
    assert_eq!((e.pay_a, e.pay_b, e.to_applier), (0, 40 * KAS, 0), "A's 0.05 KAS is B's entry's");
    assert_eq!(st.outs.list().len(), 1);
    end_is(&w, "A's small due in B's entry", x, &st, &tk, true);
    let (bad, bt) = raw_end(x, KIND_POSITION_CLOSE, SIDE_B, p, 0, &[(x.a_key, 5_000_000), (x.b_key, 40 * KAS - 5_000_000)], T0, pos.value as i64, x.b_key);
    assert!(!states(&w, &pos, &bad, &bt.said()), "an entry of 0.05 KAS");
    let (bad, bt) = raw_end(x, KIND_POSITION_CLOSE, SIDE_B, p, 0, &[(x.b_key, 40 * KAS - 5_000_000)], T0, pos.value as i64, x.b_key);
    end_is(&w, "A's small due given to whoever applies", x, &bad, &bt, false);
    // A step at 8.0049: A's rest is its fee, below 0.1 KAS: no entry, whoever applies has it.
    let (st, tk, e) = x.liq(SIDE_A, &at(P10 * 80_049 / 100_000), T0, pos.value as i64).expect("a step");
    assert_eq!((e.pay_a, e.pay_b, e.fee, e.to_applier), (0, 39_951_000_000 / 10, 4_900_000, 4_900_000));
    end_is(&w, "a fee below the least", x, &st, &tk, true);
    // A position of 0.08 KAS (no script writes one): no end of it is stated.
    let tiny = Bilateral { a_margin: 4_000_000, b_margin: 4_000_000, ..x.clone() };
    assert!(tiny.leave(SIDE_A, &at(P10), T0, 8_000_000).is_err() && tiny.leave(SIDE_B, &at(P10), T0, 8_000_000).is_err());
    let b = tb::bilateral_state(&w.lib, &pos, &w.script("KpfBiState"), &st, &tk.said(), w.payer(&w.b, &coin(&w.b, 37))).expect("built");
    refused_at("no entry", &with_arg(&b, 1, 8, bv(&[])), &w.keys, 1);
}

/// The loser past its margin: the winner closes alone for the pot; a step pays no fee.
#[test]
fn two2_bust() {
    let w = world();
    let pos = w.base();
    let x = &pos.s;
    let p = P10 * 75 / 100;
    let (st, tk, e) = x.leave(SIDE_B, &at(p), T0, pos.value as i64).expect("B closes");
    assert_eq!((e.pay_a, e.pay_b), (0, 40 * KAS));
    end_is(&w, "the winner for the pot", x, &st, &tk, true);
    let (st, tk, e) = x.liq(SIDE_A, &at(p), T0, pos.value as i64).expect("a step");
    assert_eq!((e.pay_a, e.pay_b, e.fee), (0, 40 * KAS, 0), "nothing left of A: no fee");
    end_is(&w, "a step of a bust side", x, &st, &tk, true);
}

// ----------------------------------------------------------------------------------------------- the points

/// A row point answered by `KpfStmtAnswerRow` as it is; a price point by `KpfBiAnswerPrice` with a citation, right and
/// wrong; `KpfStmtAnswerPrice` (of 138, 171 and 180 bytes) refuses it.
#[test]
fn two2_points() {
    // (A library written before 8 December 2026: a new one holds no copy of the scripts of the 171 family or of the eight.)
    let w = world_before();
    let pos = w.base();
    let x = &pos.s;
    let p = P10 * 11 / 10;
    let (st, tk) = x.take(SIDE_A, 10 * KAS, &at(p), T0, pos.value as i64).expect("a withdrawal");
    let s = w.stated(&pos, &st, &tk.said());
    // Row 1, answered right; and a trace whose row is off by a sompi of gain, answered wrong.
    let q = w.pointed(&s, 1);
    let (b, right) = tb::bilateral_answer_row(&w.lib, &q, &tk, 1, &[0; 32], &x.legs[0], &w.script("KpfStmtAnswerRow"), xk(&w.c), w.payer(&w.c, &coin(&w.c, 50)), None).expect("a row");
    assert!(right);
    ok("a row answered right by KpfStmtAnswerRow", &b, &w.keys);
    let mut bad = tk.clone();
    bad.rows[0].gain += 1;
    let b2 = x.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0);
    let st2 = raw_stated(x, KIND_POSITION_WITHDRAW, &bad, take_outs(&b2, SIDE_A, 10 * KAS, &bad.rows, pos.value as i64, x.a_key), T0, pos.value as i64, x.a_key);
    assert_eq!(b2.wrong_point(KIND_POSITION_WITHDRAW, &bad, &st2.stater_key, &st2.outs, st2.held, &at(p)), Some(1));
    let q2 = pointed_raw(&w, &st2, 1, 51);
    let (b, right) = tb::bilateral_answer_row(&w.lib, &q2, &bad, 1, &[0; 32], &x.legs[0], &w.script("KpfStmtAnswerRow"), xk(&w.c), w.payer(&w.c, &coin(&w.c, 51)), None).expect("a row");
    assert!(!right);
    ok("a row answered wrong by KpfStmtAnswerRow", &b, &w.keys);
    // The price, row 1's: the committee says 11 KAS (right), then 12 KAS (wrong: 11 is beyond 0.5 % of it).
    let qp = w.pointed(&s, 2);
    for (c, want) in [(p, true), (P10 * 12 / 10, false)] {
        let cited = w.cited(c);
        let (b, right) = tb::bilateral_answer_price(&w.lib, &qp, &b2, &tk, &w.script("KpfBiAnswerPrice"), (&w.script("KpfPriceCite"), &cited), xk(&w.c), w.payer(&w.c, &coin(&w.c, 52)), None).expect("a price");
        assert_eq!(right, want);
        let sg = ok("a price answered by KpfBiAnswerPrice", &b, &w.keys);
        println!("a price answered: {} bytes, storage mass {}", sg.mass.size, sg.mass.storage);
        refused_at("the other verdict", &tb::bilateral_answer_price(&w.lib, &qp, &b2, &tk, &w.script("KpfBiAnswerPrice"), (&w.script("KpfPriceCite"), &cited), xk(&w.c), w.payer(&w.c, &coin(&w.c, 53)), Some(!want)).expect("forced").0, &w.keys, 1);
        // KpfStmtAnswerPrice in its place (with the seed it reads of a reserve-backed position): refused at its lengths.
        let mut k = b.clone();
        let code = code_of("KpfStmtAnswerPrice").expect("pinned").to_vec();
        let spk = kaspa_txscript::pay_to_script_hash_script(&code);
        let old = w.script("KpfStmtAnswerPrice");
        k.tx.inputs[1].previous_outpoint = old.op;
        k.entries[1] = UtxoEntry::new(old.value, spk.clone(), old.daa, false, old.id);
        if let OPlan::Contract { which, redeem, args, .. } = &mut k.plans[1] {
            *which = kpf_protocol::oracle_build::OWhich::T("KpfStmtAnswerPrice");
            *redeem = code;
            args.push(bv(&[0u8; 32]));
        }
        k.tx.outputs[1].script_public_key = spk;
        k.tx.outputs[1].value = old.value + 200_000 + (st.bond - 2 * (st.bond / 4)) as u64;
        if !want {
            k.tx.outputs[1].value = old.value + 200_000 + (st.bond - st.bond / 2) as u64;
        }
        refused_at("KpfStmtAnswerPrice shown a bilateral position", &k, &w.keys, 1);
    }
}

/// On 183 bytes as on 138: a point nobody answers lapses with both bonds back and the position as bound; a late
/// statement is ended (since 3 December 2026, one landed late on a bilateral position for 0.1 KAS to whoever ends it and
/// a quarter of the rest to the other side's margin); a dispute after the last time to dispute is dismissed.
#[test]
fn two2_lapse_late_dismiss() {
    let w = world();
    let pos = w.base();
    let x = &pos.s;
    let (st, tk) = x.take(SIDE_A, 10 * KAS, &at(P10 * 11 / 10), T0, pos.value as i64).expect("a withdrawal");
    let s = w.stated(&pos, &st, &tk.said());
    let bound = x.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0);
    let q = w.pointed(&s, 2);
    let sg = ok("lapsed", &tb::bilateral_lapse(&w.lib, &q, &w.script("KpfStmtDisputePoint"), w.payer(&w.f, &coin(&w.f, 60))).expect("lapse"), &w.keys);
    let m = sg.tx.outputs.len() - 1;
    assert_eq!((sg.tx.outputs[0].value, &sg.tx.outputs[0].script_public_key), (pos.value, &hash_spk(&w.lib, &bound.hash())), "the position as bound");
    assert_eq!((sg.tx.outputs[m].value as i64, sg.tx.outputs[m - 1].value as i64), (st.bond, st.bond), "both bonds back");
    // Late: landed 101 DAA after its time.
    let late = OLive { daa: (T0 + 101) as u64, ..s.clone() };
    let sg = ok("late", &tb::bilateral_void(&w.lib, &late, &bound, &w.script("KpfStmtVoid"), xk(&w.c), w.payer(&w.c, &coin(&w.c, 61))).expect("late"), &w.keys);
    let m = sg.tx.outputs.len() - 1;
    // (Since review T35: 0.1 KAS to who ended it, a quarter of the rest to B's margin, the rest to the stater:
    // `two2_void_late_ahead_and_beyond`. It was half the bond, then a twentieth each.)
    let (_, to_ender, credit) = st.void_split(late.daa, true);
    let after = bound.voided(&st, late.daa);
    assert_eq!((after.b_margin - bound.b_margin, after.a_margin), (credit, bound.a_margin), "B's margin raised by its quarter");
    assert_eq!((sg.tx.outputs[0].value, &sg.tx.outputs[0].script_public_key), (pos.value + credit as u64, &hash_spk(&w.lib, &after.hash())));
    assert!(sg.tx.outputs[m].value as i64 >= to_ender, "0.1 KAS to who ended it, in its change");
    assert_eq!(to_ender, 10_000_000);
    assert!(tb::bilateral_void(&w.lib, &s, &bound, &w.script("KpfStmtVoid"), xk(&w.c), w.payer(&w.c, &coin(&w.c, 62))).is_err(), "in time: not late");
    // A dispute that landed after T0 + 100 + 50: dismissed, the statement standing again.
    let tardy = OLive { daa: (st.last_dispute() + 1) as u64, ..q.clone() };
    let sg = ok("dismissed", &tb::bilateral_dismiss(&w.lib, &tardy, &w.script("KpfStmtDisputePoint"), xk(&w.c), w.payer(&w.c, &coin(&w.c, 63))).expect("dismissed"), &w.keys);
    assert_eq!(sg.tx.outputs[0].script_public_key, hash_spk(&w.lib, &st.again().hash()));
}

/// A bilateral position at the testnet's terms (a max delay of 100, a dispute period of 600): A long 10 units at 10 KAS
/// against B, 20 KAS a side. A statement's bond is 4 KAS, and its stater's time is written 2,601 DAA after its own.
fn at_testnet_terms(w: &W, n: u32) -> OLive<Bilateral> {
    w.live(Bilateral { dispute_period: 600, ..w.two(10, P10, 20 * KAS, 20 * KAS) }, 0, n)
}

/// What the key has of the outputs of `sg` beside the 1,000 KAS of its one coin.
fn nets(sg: &OSigned, k: &Keypair) -> i64 {
    sg.tx.outputs.iter().filter(|o| o.script_public_key == kpf_protocol::tx::p2pk_spk(&xk(k))).map(|o| o.value as i64).sum::<i64>() - 1_000 * KAS
}

/// `on` stated on by A (`st`), signed and run, live as landed at `landed`.
fn stated_at(w: &W, on: &OLive<Bilateral>, st: &Statement, said: &[u8], landed: u64, n: u32) -> (OSigned, OLive<Statement>) {
    let b = tb::bilateral_state(&w.lib, on, &w.script("KpfBiState"), st, said, w.payer(&w.a, &coin(&w.a, n))).expect("a statement");
    let sg = ok("stated", &b, &w.keys);
    let live = nth(&sg, 0, *st, landed);
    (sg, live)
}

/// A statement on a bilateral position that lands late, before its stater may state again, has most of its bond back
/// (docs/DESIGN-STEP3-OFFERED.md, "A statement that lands late on a bilateral position gives most of its bond back", as
/// review T35 left it); one of a time ahead, or later than that, pays as it did. A's withdrawal of a bond of 4 KAS,
/// stated by `KpfBiState`, at the testnet's terms:
///  - landed a block past its max delay and ended by a third key: the position as bound with B's margin raised by 0.975
///    KAS and holding that much more, A 2.925 KAS before the last, the third key 0.1 KAS last, to the sompi; nothing
///    burned and no output of B's; the position as bound (B not credited), the quarter in A's margin, the position a
///    sompi short, each payment a sompi short, A's to the ender's key, A's and the ender's swapped: refused; the inputs'
///    value is the outputs' and the fee. Ended by A's own key: A has the bond back less B's quarter, the copy's fee and
///    its own;
///  - landed at the edge of the window, 2,600 DAA after its time, the same; a DAA later, at A's time written, its stake
///    is lost: 2 KAS to whoever ends it and 2 burned, nothing to A;
///  - of a time ahead (T0 + 1,000, landed at 6,510): 2 KAS to whoever ends it and 2 burned, nothing to A, as before;
///  - whoever ends it cannot hide the form: the position shown left out, or bytes that are not it: refused; the split
///    of a time ahead sent for a late one, and the late split for one ahead: refused;
///  - in its time: not ended.
#[test]
fn two2_void_late_ahead_and_beyond() {
    let w = world();
    let pos = at_testnet_terms(&w, 360);
    let x = &pos.s;
    let p = P10 * 11 / 10;
    let p2pk = |k: &Keypair| kpf_protocol::tx::p2pk_spk(&xk(k));
    let burn = kpf_protocol::lock::burn_spk();
    let void = w.script("KpfStmtVoid");
    let (st, tk) = x.take(SIDE_A, KAS, &at(p), T0, pos.value as i64).expect("a withdrawal");
    let bound = x.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0);
    assert_eq!((st.bond, bound.a_cooldown, 2 * (st.max_delay + 2 * st.dispute_period)), (4 * KAS, T0 + 2_601, 2_600), "a bond of 4 KAS; A's time written 2,601 DAA on");
    let (_, s) = stated_at(&w, &pos, &st, &tk.said(), LANDED, 361);
    let at_daa_of = |daa: i64| OLive { daa: daa as u64, ..s.clone() };
    // The model, each landing.
    for (daa, rule, split) in [
        (T0 + 101, VoidRule::LateBilateral, (292_500_000, 10_000_000, 97_500_000)),
        (T0 + 2_600, VoidRule::LateBilateral, (292_500_000, 10_000_000, 97_500_000)),
        (T0 + 2_601, VoidRule::LateBeyond, (0, 200_000_000, 200_000_000)),
        (T0 - 1, VoidRule::Ahead, (0, 200_000_000, 200_000_000)),
    ] {
        assert_eq!((st.void_rule(daa as u64, true), st.void_split(daa as u64, true)), (rule, split), "landed at {daa}");
        assert_eq!((st.void_rule(daa as u64, false), st.void_split(daa as u64, false).0), (if daa < T0 { VoidRule::Ahead } else { VoidRule::Late }, 0), "landed at {daa}, not shown as bilateral");
    }
    // Late, ended by a third key.
    let b = tb::bilateral_void(&w.lib, &at_daa_of(T0 + 101), &bound, &void, xk(&w.c), w.payer(&w.c, &coin(&w.c, 362))).expect("late");
    let sg = ok("late, ended by a third key", &b, &w.keys);
    let m = sg.tx.outputs.len() - 1;
    let pay = |sg: &OSigned, k: usize| (sg.tx.outputs[k].script_public_key.clone(), sg.tx.outputs[k].value as i64);
    let after = bound.voided(&st, (T0 + 101) as u64);
    assert_eq!(after, Bilateral { b_margin: bound.b_margin + 97_500_000, ..bound.clone() }, "B's margin raised by its quarter, nothing else");
    assert_eq!(pay(&sg, 0), (hash_spk(&w.lib, &after.hash()), pos.value as i64 + 97_500_000), "the position as bound, A's time written, B's quarter in its margin");
    assert_eq!((pay(&sg, m).0, pay(&sg, m - 1)), (p2pk(&w.c), (p2pk(&w.a), 292_500_000)));
    assert!(pay(&sg, m).1 >= 10_000_000 && b.output_labels[m].starts_with("change"), "the ender's 0.1 KAS in its change, last");
    assert!(!sg.tx.outputs.iter().any(|o| o.script_public_key == burn || o.script_public_key == p2pk(&w.b)), "late on a bilateral position: nothing burned, no output of B's");
    refused_at("the position as bound, B not credited", &set_spk(&b, 0, hash_spk(&w.lib, &bound.hash())), &w.keys, 1);
    let to_a = Bilateral { a_margin: bound.a_margin + 97_500_000, ..bound.clone() };
    refused_at("the quarter in A's margin", &set_spk(&b, 0, hash_spk(&w.lib, &to_a.hash())), &w.keys, 1);
    for (k, what) in [(0, "the position"), (m - 1, "A's")] {
        refused_at(&format!("{what} a sompi short"), &set_value(&b, k, sg.tx.outputs[k].value - 1), &w.keys, 1);
    }
    assert!(script_ok(&sg, 1, |t| t.outputs[m].value = 10_000_000) && !script_ok(&sg, 1, |t| t.outputs[m].value = 9_999_999), "the ender's a sompi short");
    refused_at("A's 2.925 KAS to the ender's key", &set_spk(&b, m - 1, p2pk(&w.c)), &w.keys, 1);
    assert!(!script_ok(&sg, 1, |t| t.outputs.swap(m - 1, m)), "A's and the ender's swapped");
    let (ins, outs) = (sg.entries.iter().map(|e| e.amount).sum::<u64>(), sg.tx.outputs.iter().map(|o| o.value).sum::<u64>());
    assert_eq!(ins, outs + sg.fee, "value conserved");
    assert_eq!(nets(&sg, &w.c), 10_000_000 - 200_000 - sg.fee as i64, "the third key: the ender's 0.1 KAS less the copy's fee and its own");
    // The form cannot be hidden: the position shown left out, or other bytes.
    refused_at("the position shown left out", &with_arg(&b, 1, 14, bv(&[])), &w.keys, 1);
    refused_at("216 bytes that are not the position", &with_arg(&b, 1, 14, bv(&[0x20; 216])), &w.keys, 1);
    // Ended by A's own key.
    let sg2 = ok("late, ended by A's own key", &tb::bilateral_void(&w.lib, &at_daa_of(T0 + 101), &bound, &void, xk(&w.a), w.payer(&w.a, &coin(&w.a, 363))).expect("late, by A"), &w.keys);
    assert_eq!(nets(&sg2, &w.a), st.bond - 97_500_000 - 200_000 - sg2.fee as i64, "A has the bond back less B's quarter, the copy's fee and the network's");
    // The edge of the window, and a DAA beyond it.
    let edge = ok("landed 2,600 DAA after its time", &tb::bilateral_void(&w.lib, &at_daa_of(T0 + 2_600), &bound, &void, xk(&w.c), w.payer(&w.c, &coin(&w.c, 364))).expect("edge"), &w.keys);
    assert_eq!(pay(&edge, edge.tx.outputs.len() - 2), (p2pk(&w.a), 292_500_000), "at the edge: the bond less 0.1 KAS and B's quarter back");
    let bb = tb::bilateral_void(&w.lib, &at_daa_of(T0 + 2_601), &bound, &void, xk(&w.c), w.payer(&w.c, &coin(&w.c, 365))).expect("beyond");
    let beyond = ok("landed 2,601 DAA after its time", &bb, &w.keys);
    let n = beyond.tx.outputs.len() - 1;
    assert_eq!((pay(&beyond, n), pay(&beyond, n - 1)), ((p2pk(&w.c), 200_000_000), (burn.clone(), 200_000_000)), "beyond: half to the ender, half burned");
    assert!(!beyond.tx.outputs.iter().any(|o| o.script_public_key == p2pk(&w.a)), "beyond: nothing back to A");
    let mut t = b.clone();
    t.entries[0].block_daa_score = (T0 + 2_601) as u64;
    refused_at("the late split sent for one landed beyond the window", &t, &w.keys, 1);
    // A time ahead: as before.
    let ahead = T0 + 1_000;
    let (sa, tka) = x.take(SIDE_A, KAS, &at(p), ahead, pos.value as i64).expect("a withdrawal of a time ahead");
    let (_, s_ahead) = stated_at(&w, &pos, &sa, &tka.said(), LANDED, 366);
    let bound_ahead = x.bound(KIND_POSITION_WITHDRAW, SIDE_A, ahead);
    assert_eq!((sa.void_rule(LANDED, true), sa.void_split(LANDED, true)), (VoidRule::Ahead, (0, 200_000_000, 200_000_000)));
    let ab = tb::bilateral_void(&w.lib, &s_ahead, &bound_ahead, &void, xk(&w.c), w.payer(&w.c, &coin(&w.c, 367))).expect("ahead");
    let sa_g = ok("a time ahead, ended by a third key", &ab, &w.keys);
    let n = sa_g.tx.outputs.len() - 1;
    assert_eq!((pay(&sa_g, 0), pay(&sa_g, n), pay(&sa_g, n - 1)), ((hash_spk(&w.lib, &bound_ahead.hash()), pos.value as i64), (p2pk(&w.c), 200_000_000), (burn.clone(), 200_000_000)), "ahead: half to the ender, half burned, as before");
    assert!(!sa_g.tx.outputs.iter().any(|o| o.script_public_key == p2pk(&w.a)), "ahead: nothing back to A");
    for (k, what) in [(n, "the ender's half"), (n - 1, "the burned half")] {
        refused_at(&format!("ahead: {what} a sompi short"), &set_value(&ab, k, sa_g.tx.outputs[k].value - 1), &w.keys, 1);
    }
    // The late split for one ahead; the split of a time ahead for a late one (a third key ends both).
    let late_a = tb::bilateral_void(&w.lib, &OLive { daa: (ahead + 101) as u64, ..s_ahead.clone() }, &bound_ahead, &void, xk(&w.c), w.payer(&w.c, &coin(&w.c, 368))).expect("built as late");
    let mut t = late_a.clone();
    t.entries[0].block_daa_score = LANDED;
    refused_at("the late split sent for one of a time ahead", &t, &w.keys, 1);
    let mut t = ab.clone();
    t.entries[0].block_daa_score = (ahead + 101) as u64;
    refused_at("the split of a time ahead sent for a late one", &t, &w.keys, 1);
    // In its time.
    assert!(tb::bilateral_void(&w.lib, &s, &bound, &void, xk(&w.c), w.payer(&w.c, &coin(&w.c, 369))).is_err(), "in time: the builder");
    for daa in [T0, T0 + 100] {
        let mut t = b.clone();
        t.entries[0].block_daa_score = daa as u64;
        refused_at(&format!("landed at {daa}, in its time"), &t, &w.keys, 1);
    }
    println!("two2 void: late, a third key nets {} sompi, A by its own key {}; ahead, a third key nets {}; fees {} {} {}", nets(&sg, &w.c), nets(&sg2, &w.a), nets(&sa_g, &w.c), sg.fee, sg2.fee, sa_g.fee);
}

/// Since 3 December 2026, what a side's deliberate statements out of their time cost on a bilateral position at the
/// testnet's terms, a round each, stated by A's key and ended by it (docs/DESIGN-STEP3-OFFERED.md, the section of the late rule):
///  - a time ahead, ended at once, then the next of a time 2,700 DAA further ahead, stated and ended at once: each round
///    loses half the bond (2 KAS), two copies' fees and two network fees, the price it paid at `5b26ad3`;
///  - a time past, landed late, ended at once: B's quarter (0.975 KAS, in B's margin) and the same fees. A's next statement
///    of a time before its time written (t0 + 2,601), of the grid's t0 + 2,600, is refused by `KpfBiState`
///    (`require(t0 >= iAt(mv, timeAt))`, line 184), and of t0 + 2,700 taken: a side is late on purpose and paid back at
///    most once in 2,700 DAA, beside a second where the first landed at the edge of its window;
///  - a time far behind the chain (the side's time banked): landed more than 2,600 DAA after it, it pays as before.
#[test]
fn two2_void_deliberate_rounds() {
    let w = world();
    let pos = at_testnet_terms(&w, 370);
    let x = &pos.s;
    let p = P10 * 11 / 10;
    let void = w.script("KpfStmtVoid");
    // A time ahead, three rounds in a row.
    let (mut on, mut t0, mut n) = (pos.clone(), T0 + 1_000, 371u32);
    let mut ahead_rounds = vec![];
    for round in 0..3u64 {
        let (st, tk) = on.s.take(SIDE_A, KAS, &at(p), t0, on.value as i64).expect("a withdrawal of a time ahead");
        let (s1, live) = stated_at(&w, &on, &st, &tk.said(), LANDED + round, n);
        let bound = on.s.bound(KIND_POSITION_WITHDRAW, SIDE_A, t0);
        let v1 = ok("ahead, ended at once by A", &tb::bilateral_void(&w.lib, &live, &bound, &void, xk(&w.a), w.payer(&w.a, &coin(&w.a, n + 1))).expect("ahead"), &w.keys);
        let cost = -(nets(&s1, &w.a) + nets(&v1, &w.a));
        assert_eq!(cost, 2 * KAS + 2 * 200_000 + s1.fee as i64 + v1.fee as i64, "round {round}: half the bond, the copies' fees, the network's");
        ahead_rounds.push((cost, s1.fee, v1.fee));
        on = at_daa(&w, &bound, v1.tx.outputs[0].value as i64, LANDED + round + 1, n + 2);
        t0 += 2_700;
        n += 3;
    }
    // A time past, landed late, ended at once.
    let (st, tk) = x.take(SIDE_A, KAS, &at(p), T0, pos.value as i64).expect("a withdrawal");
    let (s1, live) = stated_at(&w, &pos, &st, &tk.said(), (T0 + 101) as u64, 380);
    let bound = x.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0);
    let v1 = ok("late, ended at once by A", &tb::bilateral_void(&w.lib, &live, &bound, &void, xk(&w.a), w.payer(&w.a, &coin(&w.a, 381))).expect("late"), &w.keys);
    let late_cost = -(nets(&s1, &w.a) + nets(&v1, &w.a));
    assert_eq!(late_cost, 97_500_000 + 2 * 200_000 + s1.fee as i64 + v1.fee as i64, "a late round: B's quarter and the fees");
    let credited = bound.voided(&st, (T0 + 101) as u64);
    assert_eq!((credited.b_margin - bound.b_margin, nets(&v1, &w.b) + 1_000 * KAS), (97_500_000, 0), "B's quarter is in its margin: no output of B's");
    let after = at_daa(&w, &credited, v1.tx.outputs[0].value as i64, (T0 + 102) as u64, 382);
    let (r1, rt1) = raw_take(&credited, SIDE_A, KAS, p, T0 + 2_600, after.value as i64);
    assert!(!states(&w, &after, &r1, &rt1.said()), "A's next statement of t0 + 2,600, before its time written");
    let (r2, rt2) = credited.take(SIDE_A, KAS, &at(p), T0 + 2_700, after.value as i64).expect("at its time");
    assert!(states(&w, &after, &r2, &rt2.said()), "A's next statement of t0 + 2,700");
    // The model: at most two late rounds paid back in quick succession, then one in 2,601 DAA.
    let w2 = 2 * (st.max_delay + 2 * st.dispute_period);
    assert_eq!(w2, 2_600);
    // A time far behind the chain: landed 2,601 DAA after it, it pays as before.
    let (sb, tkb) = x.take(SIDE_A, KAS, &at(p), T0, pos.value as i64).expect("a withdrawal");
    let (s2, live2) = stated_at(&w, &pos, &sb, &tkb.said(), (T0 + 2_601) as u64, 383);
    let v2 = ok("banked, landed beyond the window, ended by A", &tb::bilateral_void(&w.lib, &live2, &bound, &void, xk(&w.a), w.payer(&w.a, &coin(&w.a, 384))).expect("beyond"), &w.keys);
    let banked_cost = -(nets(&s2, &w.a) + nets(&v2, &w.a));
    assert_eq!(banked_cost, 2 * KAS + 2 * 200_000 + s2.fee as i64 + v2.fee as i64, "beyond the window: half the bond and the fees");
    println!("two2 deliberate rounds (sompi: cost, statement fee, void fee): of a time ahead {ahead_rounds:?}; late {late_cost} ({} {}); banked, beyond the window {banked_cost}", s1.fee, v1.fee);
    // Pinned, at the relay floor: a round of a time ahead 2.016357 KAS (2 KAS lost, 0.004 to the copies, 0.006968 and
    // 0.005389 of fees: the price of `5b26ad3`, the void's fee about 0.00065 KAS more for the 218 bytes of the position
    // shown and the script's 290); a late round 0.991346 (B's quarter, 0.975, in its margin, 0.004 to the copies, 0.006968
    // and 0.005378 of fees); banked, beyond the window, as a time ahead. (Review T35's rule; it was 2.016212 and
    // 0.216613 at `9ddee78`. Branch par/script: the void's script 498 bytes longer, its relay fee about 0.0005 KAS
    // more: 2.016882 and 0.991880. The live t0 fix: the statement's script 13 bytes longer, 0.000026 KAS more: 2.016908 and 0.991906.
    // Review IR13: the statement carries the position's legs in its payload, 0.00031 KAS more: 2.017218 and 0.992216.
    // The exit's rebuild, docs/DESIGN-EXIT-ONE.md: the statement's script 890 bytes longer, 0.00183 KAS more: 2.019048 and
    // 0.994046. The corrections of review IR14: the statement's script 18 bytes shorter, 0.00002 KAS less: 2.019028 and
    // 0.994026. Parts on the 183 form, docs/DESIGN-PORTS-LIVE.md: the statement's script 343 bytes longer, 0.000686 KAS
    // more: 2.019714 and 0.994712. The corrections of review IR19: the statement's script 271 bytes longer, 0.000542 KAS
    // more: 2.020256 and 0.995254. The statement layout, build L, docs/DESIGN-LAYOUT-W3.md: the statement's script 268
    // bytes longer and its `xn` 40 bytes shorter (empty where no note is shown), 0.000456 KAS more: 2.020712 and 0.995710;
    // the ticket bound to the side's own birth, 12 bytes more, 0.000024 KAS: 2.020736 and 0.995734. Build STEP,
    // docs/DESIGN-LAYOUT-W3.md 2: the statement's script 160 bytes longer, 0.00032 KAS more: 2.021056 and 0.996054.
    // Build OUT, docs/DESIGN-LEG-OUT.md: the statement's script 191 bytes longer, 0.000382 KAS more: 2.021438 and
    // 0.996436. The corrections of review IR23: 3 bytes longer, 0.000006 KAS more: 2.021444 and 0.996442. The corrections
    // of review IR24, the scale said and the cut held: 16 bytes longer, 0.000032 KAS more: 2.021476 and 0.996474. The
    // corrections of review IR26, what is said held to six rows: 13 bytes longer, 0.000026 KAS more: 2.021502 and 0.9965.)
    // (The committee's silence, docs/DESIGN-SILENCE.md decision 156: the void's script 24 bytes longer, 0.000024 KAS more.)
    const AHEAD_ROUND: i64 = 201_819_800;
    const LATE_ROUND: i64 = 99_328_700;
    assert_eq!((ahead_rounds[0].0, late_cost, banked_cost), (AHEAD_ROUND, LATE_ROUND, AHEAD_ROUND));
}

/// The other side of a late statement on a bilateral position has a quarter of the stake left after the ender's 0.1
/// KAS, in its margin: the side the fault held up and that cannot cause it (docs/DESIGN-STEP3-OFFERED.md, "A statement
/// that lands late on a bilateral position gives most of its bond back"; review T35-10). At the testnet's terms, A's
/// withdrawal of a bond of 4 KAS landed late:
///  - (a) ended by B, the other side: B has the ender's 0.1 KAS in an output and its quarter, 0.975 KAS, in its margin
///    (pinned);
///  - (b) ended by A's own key: A's deliberate late round costs it B's quarter and the fees (pinned in
///    `two2_void_deliberate_rounds`);
///  - (c) A and B one holder: over the round the pair loses the copies' fees and the network's, nothing else;
///  - (d) B cannot make A late: B's own statement and A's spend the position's same output, so whichever lands first
///    makes the other fail to land at all, which costs it nothing (no fee, no bond); a statement's landing is no
///    script's and no other key's to move;
///  - (e) at the least bond (0.2 KAS): 0.1 KAS to whoever ends it, B's quarter 0.025 KAS in its margin, A 0.075 KAS: no
///    output below 0.075 KAS and nothing topped up; a third key that ends it nets its 0.1 less its fees.
///  - the stater neither side of the position shown: the builder refuses (the script: `stmt_void_refund.rs` v3).
#[test]
fn two2_void_the_other_side() {
    // (Pinned at the relay floor: B's net of outputs where it ends A's late statement; A's own late round at the least
    // bond. The exit's rebuild, docs/DESIGN-EXIT-ONE.md: the void's script 8 bytes shorter, B's net 1,600 sompi more; it
    // was 9,208,800.)
    // (The committee's silence, docs/DESIGN-SILENCE.md decision 156: the void 24 bytes longer, 2,400 sompi less.)
    const B_ENDS: i64 = 9_258_900;
    // (The live t0 fix: 2,600 sompi more; review IR13: the statement's legs in its payload, 31,000 sompi more; the
    // corrections of review IR14: the statement's script 18 bytes shorter, 2,000 sompi less; parts on the 183 form,
    // docs/DESIGN-PORTS-LIVE.md: 343 bytes longer, 68,600 sompi more; the corrections of review IR19: 271 bytes longer,
    // 54,200 sompi more; the statement layout, build L: 268 bytes longer and `xn` 40 shorter, 45,600 sompi more; the
    // ticket bound to the side's own birth, 12 bytes more, 2,400 sompi more; build STEP, docs/DESIGN-LAYOUT-W3.md 2: 160
    // bytes longer, 32,000 sompi more; build OUT, docs/DESIGN-LEG-OUT.md: 191 bytes longer, 38,200 sompi more; the
    // corrections of review IR23: 3 bytes longer, 600 sompi more; the corrections of review IR24: 16 bytes longer, 3,200
    // sompi more; the corrections of review IR26: 13 bytes longer, 2,600 sompi more.)
    // (The committee's silence, docs/DESIGN-SILENCE.md decision 156: the void 24 bytes longer, 2,400 sompi more.)
    const SMALL_LATE_ROUND: i64 = 4_328_600;
    let w = world();
    let pos = at_testnet_terms(&w, 390);
    let x = &pos.s;
    let p = P10 * 11 / 10;
    let p2pk = |k: &Keypair| kpf_protocol::tx::p2pk_spk(&xk(k));
    let void = w.script("KpfStmtVoid");
    let (st, tk) = x.take(SIDE_A, KAS, &at(p), T0, pos.value as i64).expect("a withdrawal");
    let bound = x.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0);
    let (s1, s) = stated_at(&w, &pos, &st, &tk.said(), (T0 + 101) as u64, 391);
    let credit = bound.voided(&st, s.daa).b_margin - bound.b_margin;
    assert_eq!(credit, 97_500_000);
    // (a) Ended by B.
    let vb = ok("late, ended by B", &tb::bilateral_void(&w.lib, &s, &bound, &void, xk(&w.b), w.payer(&w.b, &coin(&w.b, 392))).expect("by B"), &w.keys);
    let m = vb.tx.outputs.len() - 1;
    assert_eq!((&vb.tx.outputs[m].script_public_key, &vb.tx.outputs[m - 1].script_public_key), (&p2pk(&w.b), &p2pk(&w.a)), "B ends it: its 0.1 KAS last (in its change), A's rest before it");
    assert_eq!(nets(&vb, &w.b), 10_000_000 - 200_000 - vb.fee as i64, "B has the ender's 0.1 KAS less the copy's fee and its own, and its quarter in its margin");
    // (c) A and B one holder: A stated, B ended (or A ended): the pair loses the fees alone.
    let pair = nets(&s1, &w.a) + nets(&vb, &w.a) + 1_000 * KAS + nets(&vb, &w.b) + credit;
    assert_eq!(pair, -(2 * 200_000 + s1.fee as i64 + vb.fee as i64), "the pair loses the copies' fees and the network's");
    let va = ok("late, ended by A", &tb::bilateral_void(&w.lib, &s, &bound, &void, xk(&w.a), w.payer(&w.a, &coin(&w.a, 393))).expect("by A"), &w.keys);
    let pair_a = nets(&s1, &w.a) + nets(&va, &w.a) + (nets(&va, &w.b) + 1_000 * KAS) + credit;
    assert_eq!(pair_a, -(2 * 200_000 + s1.fee as i64 + va.fee as i64), "ended by A: the pair loses the fees alone too");
    // (d) B's own statement on the same position spends the same output as A's.
    let (sb, tkb) = x.take(SIDE_B, KAS, &at(p), T0, pos.value as i64).expect("B's withdrawal");
    let a_tx = tb::bilateral_state(&w.lib, &pos, &w.script("KpfBiState"), &st, &tk.said(), w.payer(&w.a, &coin(&w.a, 394))).expect("A's");
    let b_tx = tb::bilateral_state(&w.lib, &pos, &w.script("KpfBiState"), &sb, &tkb.said(), w.payer(&w.b, &coin(&w.b, 395))).expect("B's");
    assert_eq!(a_tx.tx.inputs[0].previous_outpoint, b_tx.tx.inputs[0].previous_outpoint, "the two spend the position's one output: one lands, the other never does");
    assert_eq!(a_tx.tx.inputs[0].previous_outpoint, pos.op);
    // (e) The least bond: margins of 1 KAS a side, a bond of 0.2 KAS.
    let small = w.live(Bilateral { dispute_period: 600, ..w.two(1, P10, KAS, KAS) }, 0, 396);
    let (ss, stk) = small.s.take(SIDE_A, KAS / 10, &at(P10), T0, small.value as i64).expect("a withdrawal of the least");
    assert_eq!(ss.bond, NOTE_MIN, "the least bond");
    let sbound = small.s.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0);
    let (s2, l2) = stated_at(&w, &small, &ss, &stk.said(), (T0 + 101) as u64, 397);
    let vc = ok("the least bond, late, ended by a third key", &tb::bilateral_void(&w.lib, &l2, &sbound, &void, xk(&w.c), w.payer(&w.c, &coin(&w.c, 398))).expect("small"), &w.keys);
    let n = vc.tx.outputs.len() - 1;
    assert_eq!((vc.tx.outputs[n].value >= 10_000_000, vc.tx.outputs[n - 1].value, vc.tx.outputs[0].value), (true, 7_500_000, small.value + 2_500_000), "0.1 KAS to the ender (in its change), 0.075 to A, B's 0.025 in the position");
    assert_eq!(sbound.voided(&ss, l2.daa).b_margin - sbound.b_margin, 2_500_000);
    assert_eq!(nets(&vc, &w.c), 10_000_000 - 200_000 - vc.fee as i64, "the third key nets its 0.1 KAS less its fees");
    let va2 = ok("the least bond, late, ended by A", &tb::bilateral_void(&w.lib, &l2, &sbound, &void, xk(&w.a), w.payer(&w.a, &coin(&w.a, 399))).expect("small, by A"), &w.keys);
    let small_round = -(nets(&s2, &w.a) + nets(&va2, &w.a));
    assert_eq!(small_round, 2_500_000 + 2 * 200_000 + s2.fee as i64 + va2.fee as i64, "A's own late round at the least bond: B's 0.025 and the fees");
    // The stater neither side of the position shown: since the exit's rebuild a key that is neither side's states on
    // this form too (anyone's exit through a side's note, docs/DESIGN-EXIT-ONE.md 2.3), and its late statement is voided,
    // its whole stake counted and its cut burned: the builder takes it (`stmt_void_refund.rs` v3, `auditX1_exit.rs`).
    let stranger = Statement { stater_key: xk(&w.c), ..st };
    let ls = OLive { s: stranger, value: s.value, id: s.id, op: s.op, daa: s.daa };
    assert!(tb::bilateral_void(&w.lib, &ls, &bound, &void, xk(&w.f), w.payer(&w.f, &coin(&w.f, 400))).is_ok(), "the builder: a stater of neither side is voided");
    println!("two2 the other side: (a) B nets {} of outputs and {credit} in its margin; (c) the pair {} / {}; (e) the third key {}, A's own round {}", nets(&vb, &w.b), pair, pair_a, nets(&vc, &w.c), small_round);
    assert_eq!(small_round, SMALL_LATE_ROUND);
    assert_eq!(nets(&vb, &w.b), B_ENDS);
}

/// Review T35's rule at the engine, at the testnet's terms:
///  - the position a late void writes again is the one the statement binds but for the other side's margin, raised by
///    its quarter, and its value, that much more: the fixed part and every other byte of the moving part as they were,
///    so that its pot is what it holds;
///  - on it, B's withdrawal of the most it may (0.975 KAS more than before), B's close and B's liquidation of A are each
///    stated, disputed at their end and answered right, with the new margin; the end pays B its margin with the quarter;
///  - the margin's cap: B's margin `MARGIN_MAX` less 1,000 sompi is credited 1,000 and A has the rest; at `MARGIN_MAX`
///    nothing, the position as bound; each taken, A's a sompi short refused;
///  - a deliberate late round at bonds of 0.2, 2.17 (live run 35's) and 4 KAS, A's statement of a time past landed late:
///    what A loses where it ends its own (B's quarter and the fees), where B ends it (0.1 KAS more), and what a third
///    key nets of ending it (its 0.1 KAS less its fees), pinned.
#[test]
fn two2_void_the_quarter_in_the_margin() {
    let w = world();
    let void = w.script("KpfStmtVoid");
    let p = P10;
    // The position written again.
    let pos = at_testnet_terms(&w, 420);
    let x = &pos.s;
    let (st, tk) = x.take(SIDE_A, KAS, &at(p * 11 / 10), T0, pos.value as i64).expect("a withdrawal");
    let bound = x.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0);
    let (_, s) = stated_at(&w, &pos, &st, &tk.said(), (T0 + 101) as u64, 421);
    let v = ok("late, ended by a third key", &tb::bilateral_void(&w.lib, &s, &bound, &void, xk(&w.c), w.payer(&w.c, &coin(&w.c, 422))).expect("void"), &w.keys);
    let after = bound.voided(&st, s.daa);
    let (m0, m1) = (bound.moving(), after.moving());
    let differ: Vec<usize> = (0..m0.len()).filter(|i| m0[*i] != m1[*i]).collect();
    assert!(!differ.is_empty() && differ.iter().all(|i| (76..84).contains(i)), "B's margin alone differs: {differ:?}");
    assert_eq!((after.fixed_hash(), after.b_margin), (bound.fixed_hash(), bound.b_margin + 97_500_000));
    assert_eq!((v.tx.outputs[0].value, after.pot()), (pos.value + 97_500_000, pos.value as i64 + 97_500_000), "it holds its pot, the quarter in both");
    let on = nth(&v, 0, after.clone(), (T0 + 102) as u64);
    // B's steps on it, each answered right at its end with the new margin.
    let more = after.take_max(SIDE_B, &at(p));
    assert!(more > bound.take_max(SIDE_B, &at(p)), "B may withdraw more: {more}");
    let (sw, tw) = after.take(SIDE_B, more, &at(p), T0, on.value as i64).expect("B's withdrawal of the most");
    let (ab, right) = end_answer(&w, &on, &sw, &tw, None);
    assert!(right, "B's withdrawal of {more} on the credited position, answered right");
    ok("B's withdrawal's end answered", &ab, &w.keys);
    let (sc, tc, ec) = after.leave(SIDE_B, &at(p), T0, on.value as i64).expect("B's close");
    assert_eq!(ec.pay_b, after.b_margin, "B's close at the entry pays B its margin with the quarter");
    let (ab, right) = end_answer(&w, &on, &sc, &tc, None);
    assert!(right, "B's close answered right");
    ok("B's close's end answered", &ab, &w.keys);
    let (sl, tl, el) = after.liq(SIDE_A, &at(P10 * 803 / 1000), T0, on.value as i64).expect("B liquidates A where no step restores");
    assert_eq!(el.pay_a + el.pay_b + el.fee, after.pot(), "the liquidation pays the pot with the quarter");
    let (ab, right) = end_answer(&w, &on, &sl, &tl, None);
    assert!(right, "B's liquidation of A answered right");
    ok("B's liquidation's end answered", &ab, &w.keys);
    // The margin's cap.
    for (bm, credit) in [(kpf_protocol::cross::MARGIN_MAX - 1_000, 1_000i64), (kpf_protocol::cross::MARGIN_MAX, 0)] {
        let big = w.live(Bilateral { b_margin: bm, ..x.clone() }, 0, 430 + credit as u32 % 7);
        let (sg_, tg) = big.s.take(SIDE_A, KAS, &at(p * 11 / 10), T0, big.value as i64).expect("a withdrawal beside a margin near the cap");
        let gb = big.s.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0);
        let (_, gs) = stated_at(&w, &big, &sg_, &tg.said(), (T0 + 101) as u64, 432 + credit as u32 % 7);
        assert_eq!(sg_.void_split_shown(gs.daa, &tb::bilateral_shown(&gb)), Some((4 * KAS - 10_000_000 - credit, 10_000_000, credit)), "B's margin of {bm}");
        let ga = gb.voided(&sg_, gs.daa);
        assert_eq!(ga.b_margin, bm + credit);
        let b = tb::bilateral_void(&w.lib, &gs, &gb, &void, xk(&w.c), w.payer(&w.c, &coin(&w.c, 434 + credit as u32 % 7))).expect("a void at the cap");
        let sg2 = ok("a void at the cap", &b, &w.keys);
        let k = sg2.tx.outputs.len() - 1;
        assert_eq!((sg2.tx.outputs[0].value, &sg2.tx.outputs[0].script_public_key, sg2.tx.outputs[k - 1].value as i64), (big.value + credit as u64, &hash_spk(&w.lib, &ga.hash()), 4 * KAS - 10_000_000 - credit), "B's margin of {bm}: credited {credit}, the rest A's");
        refused_at("A's a sompi short at the cap", &set_value(&b, k - 1, sg2.tx.outputs[k - 1].value - 1), &w.keys, 1);
        refused_at("the whole quarter past the cap", &set_spk(&b, 0, hash_spk(&w.lib, &Bilateral { b_margin: bm + 97_500_000, ..gb.clone() }.hash())), &w.keys, 1);
    }
    // A deliberate late round at three bonds.
    let mut rows = vec![];
    for (i, margin) in [KAS, 1_085_000_000, 20 * KAS].into_iter().enumerate() {
        let n = 440 + 10 * i as u32;
        let units = if margin == 20 * KAS { 10 } else { 1 };
        let on = w.live(Bilateral { dispute_period: 600, ..w.two(units, P10, margin, margin) }, 0, n);
        let (st, tk) = on.s.take(SIDE_A, KAS / 10, &at(P10), T0, on.value as i64).expect("a withdrawal");
        let bound = on.s.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0);
        let (s1, live) = stated_at(&w, &on, &st, &tk.said(), (T0 + 101) as u64, n + 1);
        let (_, _, credit) = st.void_split(live.daa, true);
        let by_a = ok("ended by A", &tb::bilateral_void(&w.lib, &live, &bound, &void, xk(&w.a), w.payer(&w.a, &coin(&w.a, n + 2))).unwrap(), &w.keys);
        let by_b = ok("ended by B", &tb::bilateral_void(&w.lib, &live, &bound, &void, xk(&w.b), w.payer(&w.b, &coin(&w.b, n + 3))).unwrap(), &w.keys);
        let by_c = ok("ended by a third key", &tb::bilateral_void(&w.lib, &live, &bound, &void, xk(&w.c), w.payer(&w.c, &coin(&w.c, n + 4))).unwrap(), &w.keys);
        let a_own = -(nets(&s1, &w.a) + nets(&by_a, &w.a));
        let a_by_b = -(nets(&s1, &w.a) + nets(&by_b, &w.a) + 1_000 * KAS);
        assert_eq!(a_own, credit + 2 * 200_000 + s1.fee as i64 + by_a.fee as i64, "bond {}: A's own round", st.bond);
        assert_eq!(a_by_b, credit + 10_000_000 + 200_000 + s1.fee as i64, "bond {}: ended by B", st.bond);
        assert_eq!(nets(&by_c, &w.c), 10_000_000 - 200_000 - by_c.fee as i64, "bond {}: the third key", st.bond);
        rows.push((st.bond, credit, a_own, a_by_b, nets(&by_b, &w.b), nets(&by_c, &w.c), by_c.mass.priority_mass, by_c.mass.compute, by_c.fee));
    }
    println!("two2 the quarter (bond, B's quarter, A's own round, A's round ended by B, B's net of outputs, a third key's net, the third key.s void: block mass, compute mass, relay fee), sompi:");
    for r in &rows {
        println!("  {r:?}");
    }
    assert_eq!(rows.iter().map(|r| (r.0, r.1)).collect::<Vec<_>>(), vec![(NOTE_MIN, 2_500_000), (217_000_000, 51_750_000), (4 * KAS, 97_500_000)]);
    // (The live t0 fix: 2,600 sompi more each; review IR13: the statement's legs in its payload, 31,000 sompi more each; the
    // exit's rebuild, docs/DESIGN-EXIT-ONE.md: the statement's script 890 bytes longer, 183,000 sompi more each; the
    // corrections of review IR14: 18 bytes shorter, 2,000 sompi less each; parts on the 183 form,
    // docs/DESIGN-PORTS-LIVE.md: 343 bytes longer, 68,600 sompi more each; the corrections of review IR19: 271 bytes
    // longer, 54,200 sompi more each; the statement layout, build L: 240 bytes more, 48,000 sompi more each; build STEP,
    // docs/DESIGN-LAYOUT-W3.md 2: 160 bytes longer, 32,000 sompi more each; build OUT, docs/DESIGN-LEG-OUT.md: 191 bytes
    // longer, 38,200 sompi more each; the corrections of review IR23: 3 bytes longer, 600 sompi more each; the corrections
    // of review IR24: 16 bytes longer, 3,200 sompi more each; the corrections of review IR26: 13 bytes longer, 2,600 sompi
    // more each; the library compiled for size, docs/SIZE-V23.md: 323,600 sompi less each.)
    // (The committee's silence, docs/DESIGN-SILENCE.md decision 156: the void 24 bytes longer, 2,400 sompi more each.)
    const OWN_ROUNDS: [i64; 3] = [4_328_600, 53_578_700, 99_328_700];
    assert_eq!(rows.iter().map(|r| r.2).collect::<Vec<_>>(), OWN_ROUNDS.to_vec());
}

/// A position holding a sompi less than its pot (a state no script builds) is answered wrong at every end and handed
/// to nobody (2.7).
#[test]
fn two2_held() {
    let w = world();
    let full = w.base();
    let x = &full.s;
    let held = x.pot() - 1;
    let pos = at_daa(&w, x, held, 6_000, 320);
    let p = P10 * 11 / 10;
    let (st, tk) = raw_take(x, SIDE_A, 10 * KAS, p, T0, held);
    assert!(states(&w, &pos, &st, &tk.said()), "KpfBiState states it (its entries sum to what it holds)");
    end_is(&w, "a withdrawal of a position short of its pot", x, &st, &tk, false);
    let (_, _, e) = x.leave(SIDE_A, &at(P10 * 105 / 100), T0, x.pot()).expect("a close of the pot");
    let (st, tk) = raw_end(x, KIND_POSITION_CLOSE, SIDE_A, P10 * 105 / 100, 0, &[(x.a_key, e.pay_a - 1), (x.b_key, e.pay_b)], T0, held, x.a_key);
    end_is(&w, "a close of a position short of its pot", x, &st, &tk, false);
    // (The whole at 8.03, where no step restores: docs/DESIGN-LAYOUT-W3.md 2.1.)
    let (_, _, e) = x.liq(SIDE_A, &at(P10 * 803 / 1000), T0, x.pot()).expect("a whole of the pot");
    let (st, tk) = raw_end(x, KIND_POSITION_LIQUIDATE, SIDE_A, P10 * 803 / 1000, e.fee, &[(x.b_key, e.pay_b - 1), (x.b_key, e.fee)], T0, held, x.b_key);
    end_is(&w, "a step of a position short of its pot", x, &st, &tk, false);
    // The same at its pot: right.
    let (st, tk) = raw_end(x, KIND_POSITION_LIQUIDATE, SIDE_A, P10 * 803 / 1000, e.fee, &[(x.b_key, e.pay_b), (x.b_key, e.fee)], T0, x.pot(), x.b_key);
    end_is(&w, "the whole at its pot", x, &st, &tk, true);
    // Handed to nobody.
    assert!(tb::bilateral_hand_over(&w.lib, &pos, &w.script("KpfBiHandOver"), SIDE_A, xk(&w.n), 0, w.payer(&w.n, &coin(&w.n, 64))).is_err());
    let b = tb::bilateral_hand_over(&w.lib, &full, &w.script("KpfBiHandOver"), SIDE_A, xk(&w.n), 0, w.payer(&w.n, &coin(&w.n, 65))).expect("a hand-over").0;
    ok("handed over at its pot", &b, &w.keys);
    let mut short = b.clone();
    short.entries[0] = UtxoEntry::new(held as u64, short.entries[0].script_public_key.clone(), 6_000, false, short.entries[0].covenant_id);
    short.tx.outputs[0].value = held as u64;
    refused_at("handed over a sompi short of its pot", &short, &w.keys, 1);
}

/// Review U5: an end where the position holds more than its pot. In a withdrawal the surplus goes on with the position; in an
/// end it is whoever applies's.
#[test]
fn two2_more_than_pot() {
    let w = world();
    let pos = w.live(w.two(10, P10, 20 * KAS, 20 * KAS), 3 * KAS, 330);
    let x = &pos.s;
    let (st, tk) = x.take(SIDE_A, 10 * KAS, &at(P10 * 11 / 10), T0, pos.value as i64).expect("a withdrawal");
    assert_eq!(st.outs.list()[0].value, 33 * KAS, "the position goes on with the surplus");
    let s = w.stated(&pos, &st, &tk.said());
    let sg = ok("applied", &tb::bilateral_apply(&w.lib, &s, &w.script("KpfStmtApply"), w.payer(&w.f, &coin(&w.f, 70))).expect("applied"), &w.keys);
    assert_eq!(sg.tx.outputs[0].value as i64, 33 * KAS);
    let (st, tk, e) = x.leave(SIDE_A, &at(P10 * 105 / 100), T0, pos.value as i64).expect("a close");
    assert_eq!((e.pay_a, e.pay_b, e.to_applier), (25 * KAS, 15 * KAS, 0));
    let s = w.stated(&pos, &st, &tk.said());
    let funds = coin(&w.f, 71);
    let sg = ok("applied", &tb::bilateral_apply(&w.lib, &s, &w.script("KpfStmtApply"), w.payer(&w.f, &funds)).expect("applied"), &w.keys);
    let change = sg.tx.outputs.iter().find(|o| o.script_public_key == kpf_protocol::tx::p2pk_spk(&xk(&w.f))).expect("the applier's change").value;
    assert_eq!(change + sg.fee + 200_000, funds[0].amount + 3 * KAS as u64, "the surplus is the applier's");
}

// ----------------------------------------------------------------------------------------------- a hand-over

/// A's side handed to N: A and N sign, B does not; the key alone changes and A's time is written (review T29-2: the
/// side's own, not the position cooldown); the leaver is paid in the same transaction.
#[test]
fn two2_pass() {
    let w = world();
    let pos = w.base();
    let x = &pos.s;
    let (b, next) = tb::bilateral_hand_over(&w.lib, &pos, &w.script("KpfBiHandOver"), SIDE_A, xk(&w.n), 5 * KAS, w.payer(&w.n, &coin(&w.n, 80))).expect("a hand-over");
    let mut keys = KeySet::new();
    for k in [&w.a, &w.n] {
        keys.add_keypair(*k);
    }
    let sg = ok("handed over, B not asked", &b, &keys);
    println!("a hand-over: {} bytes, storage mass {}", sg.mass.size, sg.mass.storage);
    assert_eq!(next, Bilateral { a_key: xk(&w.n), a_cooldown: 6_000 + 100, ..x.clone() }, "the key and A's time alone change");
    assert_eq!((sg.tx.outputs[0].value, &sg.tx.outputs[0].script_public_key), (pos.value, &hash_spk(&w.lib, &next.hash())));
    assert_eq!((sg.tx.outputs[2].value as i64, &sg.tx.outputs[2].script_public_key), (5 * KAS, &kpf_protocol::tx::p2pk_spk(&x.a_key)), "the leaver paid");
    // B's side to N.
    let (b, next) = tb::bilateral_hand_over(&w.lib, &pos, &w.script("KpfBiHandOver"), SIDE_B, xk(&w.n), 0, w.payer(&w.n, &coin(&w.n, 81))).expect("B's side");
    ok("B's side handed over", &b, &w.keys);
    assert_eq!(next.b_key, xk(&w.n));
}

/// A hand-over is refused without A's or N's signature (or one of another kind: review U5), to B's key or A's own,
/// under a statement, with an input landed a block before A's time (review T29-2: the side's own, not the time at
/// will, which is ahead here and holds nothing), with any other byte changed, and holding a sompi less.
#[test]
fn two2_pass_refused() {
    let w = world();
    let x = Bilateral { a_cooldown: 7_000, cooldown: 9_000, ..w.base().s };
    let pos = at_daa(&w, &x, x.pot(), 6_000, 340);
    let f = vec![fund_at(xk(&w.n), 82, 7_000)];
    let (b, next) = tb::bilateral_hand_over(&w.lib, &pos, &w.script("KpfBiHandOver"), SIDE_A, xk(&w.n), KAS, w.payer(&w.n, &f)).expect("a hand-over");
    assert_eq!((next.a_cooldown, next.cooldown), (7_000, 9_000), "the later of A's time and the landing and the max delay; the position cooldown as it was");
    let sg = ok("handed over", &b, &w.keys);
    // The signatures: index 8 the side's, 9 the newcomer's.
    refused_at("without A's signature", &with_arg(&b, 1, 8, Arg::Sig(xk(&w.c))), &w.keys, 1);
    refused_at("without N's signature", &with_arg(&b, 1, 9, Arg::Sig(xk(&w.c))), &w.keys, 1);
    not_of_the_whole("the leaver's signature", &sg, 1, &w.a);
    // (The newcomer's is the second signature in the script: put back and replaced the same way.)
    not_of_the_whole("the newcomer's signature", &sg, 1, &w.n);
    // To B's key, or A's own: the output written as the script would write it, so that only the key is wrong.
    for (to, who) in [(x.b_key, &w.b), (x.a_key, &w.a)] {
        let mut c = with_arg(&with_arg(&b, 1, 6, bv(&to)), 1, 9, Arg::Sig(xk(who)));
        c.tx.outputs[0].script_public_key = hash_spk(&w.lib, &Bilateral { a_key: to, ..next.clone() }.hash());
        refused_at("to a key of the position", &c, &w.keys, 1);
    }
    // Under a statement.
    let (st, _) = x.take(SIDE_A, KAS, &at(P10 * 11 / 10), 7_000, x.pot()).expect("a withdrawal");
    refused_at("under a statement", &swap_in(&w, &b, 0, &st.hash(), 6_000), &w.keys, 1);
    // An input landed a block before A's time.
    let mut early = b.clone();
    early.entries[2] = UtxoEntry::new(early.entries[2].amount, early.entries[2].script_public_key.clone(), 6_999, false, None);
    refused_at("a coin of 6,999", &early, &w.keys, 1);
    // Any other byte of the position written: each of the moving part's but the side's key and the side's time.
    let mv = next.moving();
    let mut n = 0;
    for i in (0..183).filter(|i| !(1..33).contains(i) && !(166..174).contains(i)) {
        let mut m = mv.clone();
        m[i] ^= 0x01;
        let h = blake2b(&[&[0x20u8][..], &next.fixed_hash(), &m].concat());
        refused_at(&format!("byte {i} written changed"), &set_spk(&b, 0, hash_spk(&w.lib, &h)), &w.keys, 1);
        n += 1;
    }
    assert_eq!(n, 183 - 32 - 8);
    refused_at("a sompi less held", &set_value(&b, 0, pos.value - 1), &w.keys, 1);
}

/// At 2,000 random prices B's due, counter margin and price are the same before and after A's side is handed on.
#[test]
fn two2_pass_stayer() {
    let w = world();
    let mut r = Rng(0x2b2b_0001);
    for i in 0..2_000 {
        let (units, px) = (r.range(1, 20), r.range(P10 / 2, 2 * P10));
        let c = counter_margin(worth(units * SC, px, SC), 0, 500);
        let x = w.two(units, px, c + r.range(0, 80) * KAS, c + r.range(0, 80) * KAS);
        let next = x.passed(SIDE_A, xk(&w.n), 6_000, 6_000, x.pot()).expect("handed on");
        let p = r.range(1, 3 * P10);
        let due_b = |y: &Bilateral| y.pot() - y.due_a(p);
        assert_eq!((due_b(&x), x.a_counter_margin, x.b_counter_margin, x.birth, x.b_cooldown, x.cooldown), (due_b(&next), next.a_counter_margin, next.b_counter_margin, next.birth, next.b_cooldown, next.cooldown), "case {i}");
        assert_eq!(next.a_cooldown, x.a_cooldown.max(6_100), "the newcomer inherits the side's time, written at the least a max delay after the position landed (review T29-2)");
    }
}

/// N, A's newcomer, states only from A's time on (review T29-2: the hand-over writes it, the later of A's time and a
/// max delay after the position landed: 7,100 here, past the withdrawal's T0 + 401, and 7,101 since several legs: the
/// hand-over keeps the parity of the side's time, odd as its statement wrote it); A's key states and signs a close no
/// more.
#[test]
fn two2_pass_then() {
    let w = world();
    let pos = w.base();
    let x = &pos.s;
    let p = P10 * 11 / 10;
    // A takes; applied: A's time is T0 + 400.
    let (st, tk) = x.take(SIDE_A, 10 * KAS, &at(p), T0, pos.value as i64).expect("a withdrawal");
    let s = w.stated(&pos, &st, &tk.said());
    let sg = ok("applied", &tb::bilateral_apply(&w.lib, &s, &w.script("KpfStmtApply"), w.payer(&w.f, &coin(&w.f, 90))).expect("applied"), &w.keys);
    let after = x.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0).took(SIDE_A, 10 * KAS, &tk.rows).expect("taken");
    let live = nth(&sg, 0, after.clone(), 7_000);
    let (b, next) = tb::bilateral_hand_over(&w.lib, &live, &w.script("KpfBiHandOver"), SIDE_A, xk(&w.n), 0, w.payer(&w.n, &coin(&w.n, 91))).expect("handed over");
    let sg = ok("handed over", &b, &w.keys);
    assert_eq!(next.a_cooldown, 7_101);
    let held = sg.tx.outputs[0].value as i64;
    let nl = nth(&sg, 0, next.clone(), 7_100);
    // (Of the grid: 7,100, the last grid time before A's 7,101, refused; 7,200 taken.)
    assert!(next.take(SIDE_A, KAS, &at(p), 7_100, held).is_err());
    let (r1, rt1) = raw_take(&next, SIDE_A, KAS, p, 7_100, held);
    assert!(!states(&w, &nl, &r1, &rt1.said()), "N before A's time");
    let (ok1, okt) = next.take(SIDE_A, KAS, &at(p), 7_200, held).expect("N at A's time");
    assert!(states(&w, &nl, &ok1, &okt.said()), "N at A's time");
    assert!(!states(&w, &nl, &Statement { stater_key: x.a_key, ..ok1 }, &okt.said()), "A's key states no more");
    let both = tb::bilateral_close_both(&w.lib, &nl, &w.script("KpfBiCloseBoth"), held / 2, held - held / 2, w.payer(&w.f, &coin(&w.f, 92))).expect("built");
    refused_at("a close signed by A's old key", &with_arg(&both, 1, 5, Arg::Sig(x.a_key)), &w.keys, 1);
    ok("a close signed by N and B", &both, &w.keys);
}

// ----------------------------------------------------------------------------------------------- the model and the engine

/// A random position the match makes: A long `units` at `x`, each side bringing its counter margin (the maintenance of the
/// worth) and up to `more` KAS beyond, the asks between nothing and 20 %.
fn random_bilateral(w: &W, r: &mut Rng, more: i64) -> Option<Bilateral> {
    let t = w.tpl();
    let units = r.range(1, 20);
    let x = r.range(P10 / 2, 2 * P10);
    let wth = worth(units * SC, x, SC);
    let (la, sa) = (r.pick(&[0, 0, 700, 2_000]), r.pick(&[0, 0, 900, 2_000]));
    let am = counter_margin(wth, sa, 500) + r.range(0, more * KAS);
    let bm = counter_margin(wth, la, 500) + r.range(0, more * KAS);
    let mk = |owner: [u8; 32], way: i64, ask: i64, margin: i64| BilateralOrder { tpl: t.hash(), owner, direction: way, left: units * SC, price: x, margin, tip: 0, counter_margin: ask, margin_cap: 10_000, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
    bilateral_match(&t, &mk(xk(&w.a), LONG, la, am), am.max(NOTE_MIN), &mk(xk(&w.b), SHORT, sa, bm), bm.max(NOTE_MIN), units * SC, x).ok().map(|m| Bilateral { dispute_period: STATED_DAA, ..m.position })
}

/// Review U5 and 6.4's `two2_random`: 1,000 random positions and prices, each kind. The model's statement is right at
/// every point at its own price; and each with one number off by one has a wrong point that its script finds (the
/// end by the end twin, a row by `KpfStmtAnswerRow`), taking that verdict and refusing the other.
#[test]
fn two2_random() {
    let w = world();
    let mut r = Rng(0x2b2b_0002);
    let (mut made, mut ends, mut rows) = (0, 0, 0);
    // (1,100 where it was 1,000: since several legs a withdrawal that leaves the other side to be liquidated is refused, and
    // fewer random takes are made.)
    for i in 0..1_100u32 {
        let Some(x) = random_bilateral(&w, &mut r, 40) else { continue };
        let entry = x.legs[0].entry;
        let p = (entry + r.range(-entry / 5, entry / 5)).max(1);
        let held = x.pot() + r.pick(&[0, 0, 0, 7 * KAS]);
        let kind = [KIND_POSITION_WITHDRAW, KIND_POSITION_LIQUIDATE, KIND_POSITION_CLOSE][(i % 3) as usize];
        let side = r.pick(&[SIDE_A, SIDE_B]);
        let made_one = match kind {
            KIND_POSITION_WITHDRAW => {
                let max = x.take_max(side, &at(p));
                let amount = if max > PAY_MIN { r.range(PAY_MIN, max) } else { max };
                x.take(side, amount, &at(p), T0, held).ok().map(|(s, t)| (s, t))
            }
            KIND_POSITION_LIQUIDATE => x.liq(side, &at(p), T0, held).ok().map(|(s, t, _)| (s, t)),
            _ => x.leave(side, &at(p), T0, held).ok().map(|(s, t, _)| (s, t)),
        };
        let Some((st, tk)) = made_one else { continue };
        made += 1;
        let b = x.bound(kind, side, T0);
        assert_eq!(b.wrong_point(kind, &tk, &st.stater_key, &st.outs, held, &at(p)), None, "case {i}: the model's statement is the rule's");
        assert!(change_refusal(&x, kind, T0, &tk.said(), &st.outs.bytes(), &st.stater_key, held).is_none(), "case {i}");
        // One number off by one: an entry's value, the amount, or the row's gain.
        let what = r.range(0, 2);
        let (st2, tk2) = match what {
            0 => {
                let mut v: Vec<Out> = st.outs.list().to_vec();
                let k = r.range(0, v.len() as i64 - 1) as usize;
                v[k].value += r.pick(&[-1, 1]);
                (Statement { outs: Outs::of(&v).expect("outs"), ..st }, tk.clone())
            }
            1 => {
                let tk2 = PosWithdraw { amount: tk.amount + r.pick(&[-1, 1]), ..tk.clone() };
                (Statement { arg: tk2.arg(), ..st }, tk2)
            }
            _ => {
                // (The row's price: the end does not read it, its row does.)
                let mut tk2 = tk.clone();
                tk2.rows[0].a += r.pick(&[-1, 1]);
                (Statement { arg: tk2.arg(), ..st }, tk2)
            }
        };
        let Some(pt) = b.wrong_point(kind, &tk2, &st2.stater_key, &st2.outs, held, &at(p)) else { panic!("case {i}: {what} off by one is right") };
        if pt == 0 {
            end_is(&w, &format!("case {i}"), &x, &st2, &tk2, false);
            ends += 1;
        } else {
            assert_eq!(pt, 1, "case {i}: the first wrong point");
            let q = pointed_raw(&w, &st2, 1, 600 + i);
            let row = |v: Option<bool>| tb::bilateral_answer_row(&w.lib, &q, &tk2, 1, &[0; 32], &x.legs[0], &w.script("KpfStmtAnswerRow"), xk(&w.c), w.payer(&w.c, &coin(&w.c, 54)), v).expect("a row");
            assert!(!row(None).1);
            assert!(accepted(&row(None).0, &w.keys), "case {i}: the row answered wrong");
            assert!(!accepted(&row(Some(true)).0, &w.keys), "case {i}: the row answered right");
            rows += 1;
        }
    }
    println!("two2_random: {made} statements made and right; one number off: {ends} found wrong at the end, {rows} at the row");
    assert!(made >= 600 && ends >= 300 && rows >= 100, "{made} {ends} {rows}");
}

/// `KpfBiState` against `change_refusal` (and its signature) over random statements: taken and refused alike.
#[test]
fn two2_random_state() {
    let w = world();
    let mut r = Rng(0x2b2b_0003);
    let (mut taken, mut refused_n) = (0, 0);
    for i in 0..400u32 {
        let Some(x0) = random_bilateral(&w, &mut r, 30) else { continue };
        let x = Bilateral { a_cooldown: r.pick(&[0, T0 - 1, T0, T0 + 1]), b_cooldown: r.pick(&[0, T0, T0 + 1]), ..x0 };
        let held = x.pot() + r.pick(&[0, 0, 3 * KAS]) - r.pick(&[0, 0, 0, 1]);
        let pos = at_daa(&w, &x, held, 6_000, 700 + i);
        // Half the cases a statement the rule takes, then one field of it changed or not; the others withdrawn wide.
        let near = r.range(0, 1) == 0;
        let kind = if near { r.pick(&[2, 3, 4]) } else { r.pick(&[1, 2, 2, 3, 3, 4, 4, 5]) };
        let side = if near { r.pick(&[SIDE_A, SIDE_B]) } else { r.pick(&[SIDE_A, SIDE_B, SIDE_A, SIDE_B, 0]) };
        let stater = if kind == 3 { 3 - side } else { side };
        let stater_key = if near && r.range(0, 3) > 0 { x.key_of(stater).unwrap_or([0; 32]) } else { r.pick(&[x.a_key, x.b_key, xk(&w.c)]) };
        // (Review T31-9: a bilateral statement is of a time of the members' grid: near, T0 + 100 where it was T0 + 1; wide, T0 - 100 where it was T0 - 1, and T0 + 1,
        // refused off the grid.)
        let t0 = if near { r.pick(&[T0 + 100, T0 + 100, T0 + 100, T0]) } else { r.pick(&[T0 - 100, T0, T0 + 1]) };
        let p = x.legs[0].entry;
        // What is said: a withdrawal's or an end's, the amount near the least payment.
        let amount = if near { r.pick(&[PAY_MIN, KAS, KAS, PAY_MIN - 1]) } else { r.pick(&[0, PAY_MIN - 1, PAY_MIN, KAS]) };
        let mut said = PosWithdraw { side, amount, rows: x.trace(&at(p)), skip: (kind != 2) as i64, leave: None }.said();
        if r.range(0, 9) == 0 {
            said[24] = 0x21;
        }
        // The outputs: one to three entries, flags and values near the bounds.
        let n = r.range(1, 3) as usize;
        let mut v = vec![];
        let mut left = held - if near { r.pick(&[0, 0, KAS, -1]) } else { r.pick(&[0, 0, -1, KAS]) };
        for k in 0..n {
            let flag = if k == 0 { if near && kind != 2 { r.pick(&[1u8, 1, 1, 0]) } else { r.pick(&[0u8, 1, 1]) } } else if near { r.pick(&[1u8, 1, 1, 1, 2]) } else { r.pick(&[1u8, 1, 1, 2]) };
            let val = if k + 1 == n { left } else if near { r.pick(&[PAY_MIN, NOTE_MIN, KAS, PAY_MIN - 1]) } else { r.pick(&[PAY_MIN - 1, PAY_MIN, NOTE_MIN - 1, NOTE_MIN, KAS]) };
            left -= val;
            v.push((flag, val));
        }
        let mut outs: Vec<u8> = v.iter().flat_map(|(f, val)| [&[*f][..], &[0x33; 32], &sm8(*val)].concat()).collect();
        // (Review T29-6: a withdrawal's outputs are held when stated. Half the near takes are given those its end holds it
        // to, so that takes are taken as well as refused.)
        if near && kind == 2 && r.range(0, 1) == 0 {
            if let Some(o) = take_outs_of(&x, side, t0, &said, &stater_key, held) {
                outs = o;
            }
        }
        let Some(o) = Outs::read(&outs) else { continue };
        let st = Statement { position: x.bound(kind, side.max(1), t0).hash(), dispute_period: x.dispute_period, max_delay: x.t.late_daa, kind, t0, arg: blake2b(&said), outs: o, bond: x.bond_of(stater_of(kind, side.clamp(1, 2))), stater_key, held };
        let want = change_refusal(&x, kind, t0, &said, &outs, &stater_key, held).is_none();
        // (A step's time is its stater's: the position bound is the model's for kinds 2 to 4.)
        let st = if (2..=4).contains(&kind) && (side == 1 || side == 2) { Statement { position: x.bound(kind, side, t0).hash(), ..st } } else { st };
        let got = states(&w, &pos, &st, &said);
        assert_eq!(got, want, "case {i}: kind {kind} side {side} t0 {t0} amount {amount} outs {v:?} held {held}: the engine {got}, the model {want} ({:?})", change_refusal(&x, kind, t0, &said, &outs, &stater_key, held));
        if got {
            taken += 1;
        } else {
            refused_n += 1;
        }
    }
    println!("two2_random_state: {taken} taken, {refused_n} refused by both");
    assert!(taken >= 40 && refused_n >= 150, "{taken} {refused_n}");
}

/// The end twins against the model over random statements near their bounds (amounts about the floor, prices about
/// the maintenance, entries off by a sompi): each takes the model's verdict and refuses the other.
#[test]
fn two2_random_ends() {
    let w = world();
    let mut r = Rng(0x2b2b_0004);
    let (mut right, mut wrong) = (0, 0);
    for i in 0..300u32 {
        let Some(x) = random_bilateral(&w, &mut r, 20) else { continue };
        let held = x.pot() + r.pick(&[0, 0, 0, 2 * KAS, -1]);
        let side = r.pick(&[SIDE_A, SIDE_B]);
        let entry = x.legs[0].entry;
        let kind = [KIND_POSITION_WITHDRAW, KIND_POSITION_LIQUIDATE, KIND_POSITION_CLOSE][(i % 3) as usize];
        let p = (entry + r.range(-entry / 4, entry / 4)).max(1);
        let (st, tk) = if kind == KIND_POSITION_WITHDRAW {
            let max = x.take_max(side, &at(p));
            raw_take(&x, side, (max + r.pick(&[-1, 0, 0, 1])).max(0), p, T0, held)
        } else {
            let stater_key = x.key_of(stater_of(kind, side)).unwrap();
            let b = x.bound(kind, side, T0);
            let rows = x.trace_without(&at(p), 1);
            match b.ended(kind, side, 1, &rows, &stater_key) {
                Some(e) => {
                    let mut pays = vec![];
                    if e.pay_a > 0 {
                        pays.push((x.a_key, e.pay_a + r.pick(&[0, 0, 0, 1])));
                    }
                    if e.pay_b > 0 {
                        pays.push((x.b_key, e.pay_b));
                    }
                    if e.fee >= PAY_MIN {
                        pays.push((stater_key, e.fee));
                    }
                    if pays.is_empty() {
                        continue;
                    }
                    raw_end(&x, kind, side, p, e.fee, &pays, T0, held, stater_key)
                }
                None => raw_end(&x, kind, side, p, 0, &[(x.a_key, x.a_margin.max(PAY_MIN)), (x.b_key, x.b_margin.max(PAY_MIN))], T0, held, stater_key),
            }
        };
        let b = x.bound(kind, side, T0);
        let want = b.end_right(kind, &tk, &st.stater_key, &st.outs, held);
        end_is(&w, &format!("case {i} kind {kind}"), &x, &st, &tk, want);
        if want {
            right += 1;
        } else {
            wrong += 1;
        }
    }
    println!("two2_random_ends: {right} right, {wrong} wrong, each taken and the other refused");
    assert!(right >= 60 && wrong >= 60, "{right} {wrong}");
}

/// `KpfBiAnswerPrice` against `price_right_sided` at prices about the committee's, its tolerance and the citation's
/// spread. One-sided since rebuild B (docs/DESIGN-IR-CORRECTIONS.md E5): side A, long, withdraws; a higher price favours
/// it, so above the committee's it is held to the spread and below to the tolerance.
#[test]
fn two2_random_price() {
    let w = world();
    let pos = w.base();
    let x = &pos.s;
    let c = P10 * 11 / 10;
    let cited = w.cited(c);
    let g = x.t.g_bps;
    let lo = c * (10_000 - g) / 10_000;
    let hi = (c * (10_000 + g) + 9_999) / 10_000;
    let s = cited.note.spread_bps;
    let his = (c * (10_000 + s) + 9_999) / 10_000;
    assert!(favours_up(KIND_POSITION_WITHDRAW, SIDE_A, &x.legs[0]), "side A is long: a higher price favours it");
    let (mut right, mut wrong) = (0, 0);
    for (i, p) in [lo - 1, lo, lo + 1, c, his - 1, his, his + 1, hi - 1, hi, hi + 1, 1, c / 2, 2 * c].into_iter().enumerate() {
        let (st, tk) = raw_take(x, SIDE_A, PAY_MIN, p, T0, pos.value as i64);
        let q = pointed_raw(&w, &st, 2, 800 + i as u32);
        let b2 = x.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0);
        let want = price_right_sided(&x.legs[0], tk.rows[0].a, c, g, s, true);
        let run = |v: Option<bool>| tb::bilateral_answer_price(&w.lib, &q, &b2, &tk, &w.script("KpfBiAnswerPrice"), (&w.script("KpfPriceCite"), &cited), xk(&w.c), w.payer(&w.c, &coin(&w.c, 55)), v).expect("a price");
        assert_eq!(run(None).1, want);
        assert!(accepted(&run(Some(want)).0, &w.keys), "price {p}: the model's verdict {want} refused");
        assert!(!accepted(&run(Some(!want)).0, &w.keys), "price {p}: the other verdict taken");
        if want {
            right += 1;
        } else {
            wrong += 1;
        }
    }
    assert_eq!((right, wrong), (5, 8), "right: lo, lo + 1, c and up to the spread above (his - 1, his); wrong: the rest (hi - 1 and hi were right before E5)");
}

/// `KpfBiHandOver` against `Bilateral::passed` over random hand-overs: the side, the newcomer, what is held, when the coin
/// landed against the side's own time (review T29-2), the other side's time and the position cooldown anywhere.
#[test]
fn two2_random_pass() {
    let w = world();
    let mut r = Rng(0x2b2b_0005);
    let (mut taken, mut refused_n) = (0, 0);
    for i in 0..200u32 {
        let Some(x0) = random_bilateral(&w, &mut r, 20) else { continue };
        let side = r.pick(&[SIDE_A, SIDE_B]);
        let t = r.pick(&[0, 6_500, 7_000]);
        let (other, will) = (r.pick(&[0, 9_000]), r.pick(&[0, 6_500, 9_000]));
        let x = Bilateral { cooldown: will, a_cooldown: if side == SIDE_A { t } else { other }, b_cooldown: if side == SIDE_A { other } else { t }, ..x0 };
        let held = x.pot() + r.pick(&[0, 0, KAS, -1]);
        let landed = r.pick(&[6_000u64, 6_900, 7_000]);
        let to = r.pick(&[xk(&w.n), xk(&w.n), x.a_key, x.b_key]);
        let coin_at = r.pick(&[6_999u64, 7_000, 7_500]);
        let f_landed = if landed as i64 >= t { landed as i64 } else { coin_at as i64 };
        let want = x.passed(side, to, landed as i64, f_landed, held).ok();
        // (Built for the newcomer, whatever the rule: then the key, the coin and the output given as the case says.)
        let ok_x = Bilateral { cooldown: 0, a_cooldown: 0, b_cooldown: 0, ..x.clone() };
        let base = at_daa(&w, &ok_x, ok_x.pot(), landed, 900 + i);
        let (b, _) = tb::bilateral_hand_over(&w.lib, &base, &w.script("KpfBiHandOver"), side, xk(&w.n), 0, w.payer(&w.n, &vec![fund_at(xk(&w.n), 95, coin_at)])).expect("built");
        let mut c = b.clone();
        c.entries[0] = UtxoEntry::new(held as u64, hash_spk(&w.lib, &x.hash()), landed, false, Some(w.oid));
        if let OPlan::Contract { redeem, .. } = &mut c.plans[0] {
            *redeem = kpf_protocol::thin_artifacts::kit().object(&w.lib, &x.hash());
        }
        if let OPlan::Contract { args, .. } = &mut c.plans[1] {
            args[4] = bv(&x.moving());
            args[6] = bv(&to);
            args[7] = iv(if landed as i64 >= t { 0 } else { 2 });
            args[9] = Arg::Sig(to);
        }
        let next = want.clone().unwrap_or_else(|| {
            let mut y = x.clone();
            if side == SIDE_A {
                (y.a_key, y.a_cooldown) = (to, t.max(landed as i64 + 100));
            } else {
                (y.b_key, y.b_cooldown) = (to, t.max(landed as i64 + 100));
            }
            y
        });
        c.tx.outputs[0] = kaspa_consensus_core::tx::TransactionOutput { value: held as u64, script_public_key: hash_spk(&w.lib, &next.hash()), covenant: c.tx.outputs[0].covenant };
        let got = accepted(&c, &w.keys);
        assert_eq!(got, want.is_some(), "case {i}: side {side} its time {t} landed {landed} coin {coin_at} held {} of {}: the engine {got}", held, x.pot());
        if got {
            taken += 1;
        } else {
            refused_n += 1;
        }
    }
    println!("two2_random_pass: {taken} taken, {refused_n} refused by both");
    assert!(taken >= 30 && refused_n >= 60, "{taken} {refused_n}");
}

// ----------------------------------------------------------------------------------------------- review U2, U5

/// Each of review U2's three holds, refused or bounded: a side's own wrong statement answered wrong, its own price
/// point nobody answers, its statement ended as late: the position comes back with its time written, and it states
/// again only from that time; a step by a fresh key at a false price is refused.
#[test]
fn two2_holds() {
    let w = world();
    let pos = w.base();
    let x = &pos.s;
    let p = P10 * 11 / 10;
    let bound = x.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0);
    // (`on`: the position as bound, or of a late void, as bound with B's quarter in its margin: review T35's rule.)
    let back = |sg: &OSigned, what: &str, on: &Bilateral| {
        assert_eq!(sg.tx.outputs[0].script_public_key, hash_spk(&w.lib, &on.hash()), "{what}: the position as bound, A's time written");
        assert_eq!(on.a_cooldown, bound.a_cooldown);
        let again = at_daa(&w, on, sg.tx.outputs[0].value as i64, 7_000, 350);
        // (Review T31-9: a bilateral statement is of a time of the members' grid: the last time of the grid before A's, where it was a DAA before it.)
        // (Since several legs A's time is T0 + 401, odd: the grid's T0 + 400 is before it, T0 + 500 the first at or after.)
        let (r1, rt1) = raw_take(on, SIDE_A, KAS, p, T0 + 400, again.value as i64);
        assert!(!states(&w, &again, &r1, &rt1.said()), "{what}: A states again before its time");
        let (r2, rt2) = on.take(SIDE_A, KAS, &at(p), T0 + 500, again.value as i64).expect("at its time");
        assert!(states(&w, &again, &r2, &rt2.said()), "{what}: A at its time");
    };
    // A's wrong withdrawal, answered wrong (A's second key disputed it: whoever it is, the time stays).
    let (st, tk) = raw_take(x, SIDE_A, 30 * KAS, p, T0, pos.value as i64);
    let s = w.stated(&pos, &st, &tk.said());
    let q = w.pointed(&s, 0);
    let (b, right) = tb::bilateral_answer_withdraw(&w.lib, &q, &bound, &tk, &w.script("KpfBiAnswerWithdraw"), xk(&w.c), w.payer(&w.c, &coin(&w.c, 56)), None).expect("an answer");
    assert!(!right);
    back(&ok("answered wrong", &b, &w.keys), "answered wrong", &bound);
    // A's price point nobody answers: lapsed, both bonds back.
    let (st, tk) = x.take(SIDE_A, KAS, &at(p), T0, pos.value as i64).expect("a withdrawal");
    let s = w.stated(&pos, &st, &tk.said());
    let q = w.pointed(&s, 2);
    back(&ok("lapsed", &tb::bilateral_lapse(&w.lib, &q, &w.script("KpfStmtDisputePoint"), w.payer(&w.f, &coin(&w.f, 57))).expect("lapse"), &w.keys), "lapsed", &bound);
    // Late.
    let late = OLive { daa: (T0 + 101) as u64, ..s.clone() };
    back(&ok("late", &tb::bilateral_void(&w.lib, &late, &bound, &w.script("KpfStmtVoid"), xk(&w.c), w.payer(&w.c, &coin(&w.c, 58))).expect("late"), &w.keys), "late", &bound.voided(&st, late.daa));
    // A step stated by a fresh key at a false price: refused (only B steps A).
    let (sst, stk, _) = x.liq_or_step(SIDE_A, &at(P10 * 82 / 100), T0, pos.value as i64).expect("a step").expect("below its line");
    assert!(!states(&w, &pos, &Statement { stater_key: xk(&w.c), ..sst }, &stk.said()), "a step by a third key");
    let false_step = raw_end(x, KIND_POSITION_LIQUIDATE, SIDE_A, P10 * 99 / 100, 0, &[(x.b_key, 40 * KAS)], T0, pos.value as i64, xk(&w.c));
    assert!(!states(&w, &pos, &false_step.0, &false_step.1.said()), "a step by a fresh key at a false price");
}

/// Review U5: each byte of 121 to 183 of the position a withdrawal writes, changed in its outputs, is answered wrong at its
/// end; and a withdrawal of nothing (built by hand: `KpfBiState` states none) is answered wrong where one of the least
/// payment is right.
#[test]
fn two2_outs_bytes() {
    let w = world();
    let pos = w.base();
    let x = &pos.s;
    let p = P10 * 11 / 10;
    let (st, tk) = x.take(SIDE_A, 10 * KAS, &at(p), T0, pos.value as i64).expect("a withdrawal");
    let after = x.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0).took(SIDE_A, 10 * KAS, &tk.rows).expect("taken");
    let mv = after.moving();
    for i in 120..183usize {
        let mut m = mv.clone();
        m[i] ^= 0x01;
        let h = blake2b(&[&[0x20u8][..], &after.fixed_hash(), &m].concat());
        let outs = Outs::of(&[Out { key: false, to: h, value: pos.value as i64 - 10 * KAS }, Out { key: true, to: x.a_key, value: 10 * KAS }]).unwrap();
        let s2 = Statement { outs, ..st };
        assert!(!end_runs(&w, x, &s2, &tk, true, 1_000 + i as u32), "byte {i} changed: answered right");
        assert!(end_runs(&w, x, &s2, &tk, false, 1_100 + i as u32), "byte {i} changed: not answered wrong");
    }
    for (amount, right) in [(0, false), (PAY_MIN - 1, false), (PAY_MIN, true)] {
        let (s2, t2) = raw_take(x, SIDE_A, amount, p, T0, pos.value as i64);
        let s2 = if amount == 0 { Statement { outs: Outs::of(&[Out { key: false, to: x.bound(2, SIDE_A, T0).took(SIDE_A, 0, &t2.rows).unwrap().hash(), value: pos.value as i64 }]).unwrap(), ..s2 } } else { s2 };
        end_is(&w, &format!("a withdrawal of {amount}"), x, &s2, &t2, right);
    }
}

/// A price point nobody answers lapses (both bonds back) and A states again from its time on: the committee's limit
/// (section 8), asserted as it is: a silent committee ends a right statement for nothing.
#[test]
fn two2_silence() {
    let w = world();
    let pos = w.base();
    let x = &pos.s;
    let p = P10 * 11 / 10;
    let (st, tk) = x.take(SIDE_A, 10 * KAS, &at(p), T0, pos.value as i64).expect("a right take");
    let s = w.stated(&pos, &st, &tk.said());
    let q = w.pointed(&s, 2);
    let sg = ok("lapsed", &tb::bilateral_lapse(&w.lib, &q, &w.script("KpfStmtDisputePoint"), w.payer(&w.f, &coin(&w.f, 59))).expect("lapse"), &w.keys);
    let m = sg.tx.outputs.len() - 1;
    assert_eq!((sg.tx.outputs[m - 1].value as i64, sg.tx.outputs[m].value as i64), (st.bond, st.bond), "the right stater has its bond back and nothing more");
    let bound = x.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0);
    let again = at_daa(&w, &bound, pos.value as i64, 7_000, 360);
    let (r, rt) = bound.take(SIDE_A, 10 * KAS, &at(p), T0 + 500, pos.value as i64).expect("again, at its time");
    assert!(states(&w, &again, &r, &rt.said()), "A states again from its time");
}

/// Placed, matched, added, a withdrawal applied, a hand-over, a close alone applied: coins in are coins out less the fees
/// and 0.002 KAS a use of a copy; under the registry's id only its anchors stay.
#[test]
fn two2_story() {
    let w = world();
    let t = w.tpl();
    let (mut coins_in, mut coins_out, mut fees, mut uses) = (0u64, 0u64, 0u64, 0u64);
    let mut book = |sg: &OSigned, used: u64, coins: &[KeyUtxo]| {
        coins_in += coins.iter().map(|c| c.amount).sum::<u64>();
        coins_out += sg.tx.outputs.iter().filter(|o| o.covenant.is_none()).map(|o| o.value).sum::<u64>();
        fees += sg.fee;
        uses += used;
    };
    let out = |sg: &OSigned, i: usize, daa: u64| -> OLive<()> { nth(sg, i, (), daa) };
    let rc = coin(&w.f, 100);
    let (rg, _) = tb::bilateral_registry_genesis(&w.lib, 2, KAS as u64, w.payer(&w.f, &rc)).expect("a registry");
    let rgs = ok("the registry", &rg, &w.keys);
    book(&rgs, 0, &rc);
    let anchors = tb::bilateral_registry_anchors(&rgs.tx, &w.lib, 6_100);
    let anchored: u64 = anchors.iter().map(|a| a.value).sum();
    let lo = BilateralOrder { tpl: t.hash(), owner: xk(&w.a), direction: LONG, left: 10 * SC, price: P10, margin: 20 * KAS, tip: KAS / 10, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
    let so = BilateralOrder { owner: xk(&w.b), direction: SHORT, ..lo };
    let mut placed = vec![];
    let mut place = w.script("KpfOrderPlace");
    for (i, (o, who)) in [(lo, &w.a), (so, &w.b)].into_iter().enumerate() {
        let c = coin(who, 101 + i as u32);
        let sg = ok("placed", &tb::bilateral_place(&w.lib, &anchors[i], &place, &o, w.payer(who, &c)).expect("placed"), &w.keys);
        book(&sg, 1, &c);
        let l = out(&sg, 0, 6_200);
        placed.push(OLive { s: o, value: l.value, id: l.id, op: l.op, daa: l.daa });
        let s = out(&sg, 1, 6_200);
        place = OLive { s: place.s, value: s.value, id: s.id, op: s.op, daa: s.daa };
    }
    let c = coin(&w.f, 103);
    let (mb, m) = tb::bilateral_match(&w.lib, &t, &placed[0], &placed[1], &w.script("KpfOrderMatch"), 10 * SC, P10, w.payer(&w.f, &c)).expect("matched");
    let sg = ok("matched", &mb, &w.keys);
    book(&sg, 1, &c);
    let i = sg.tx.outputs.iter().position(|o| o.script_public_key == hash_spk(&w.lib, &m.position.hash())).expect("the position");
    let mut pos = { let o = out(&sg, i, 6_300); OLive { s: m.position.clone(), value: o.value, id: o.id, op: o.op, daa: o.daa } };
    // C adds 1 KAS to B.
    let c = coin(&w.c, 104);
    let (ab, added) = tb::bilateral_deposit(&w.lib, &pos, &w.script("KpfBiDeposit"), SIDE_B, KAS, w.payer(&w.c, &c)).expect("added");
    let sg = ok("added", &ab, &w.keys);
    book(&sg, 1, &c);
    pos = { let o = out(&sg, 0, 6_400); OLive { s: added, value: o.value, id: o.id, op: o.op, daa: o.daa } };
    // A takes 10 KAS at 11; applied.
    let p = P10 * 11 / 10;
    let c = coin(&w.a, 105);
    let (tb_, st, tk) = tb::bilateral_withdraw(&w.lib, &pos, &w.script("KpfBiState"), SIDE_A, 10 * KAS, &at(p), T0, w.payer(&w.a, &c)).expect("a withdrawal");
    let sg = ok("a withdrawal", &tb_, &w.keys);
    book(&sg, 1, &c);
    let s = { let o = out(&sg, 0, LANDED); OLive { s: st, value: o.value, id: o.id, op: o.op, daa: o.daa } };
    let c = coin(&w.f, 106);
    let sg = ok("applied", &tb::bilateral_apply(&w.lib, &s, &w.script("KpfStmtApply"), w.payer(&w.f, &c)).expect("applied"), &w.keys);
    book(&sg, 1, &c);
    let after = pos.s.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0).took(SIDE_A, 10 * KAS, &tk.rows).expect("taken");
    pos = { let o = out(&sg, 0, 6_700); OLive { s: after, value: o.value, id: o.id, op: o.op, daa: o.daa } };
    // B hands its side to N, for 2 KAS.
    let c = coin(&w.n, 107);
    let (pb, next) = tb::bilateral_hand_over(&w.lib, &pos, &w.script("KpfBiHandOver"), SIDE_B, xk(&w.n), 2 * KAS, w.payer(&w.n, &c)).expect("handed over");
    let sg = ok("handed over", &pb, &w.keys);
    book(&sg, 1, &c);
    pos = { let o = out(&sg, 0, 6_800); OLive { s: next, value: o.value, id: o.id, op: o.op, daa: o.daa } };
    // N closes alone at 11: applied.
    let c = coin(&w.n, 108);
    let (lb, st, _, e) = tb::bilateral_close(&w.lib, &pos, &w.script("KpfBiState"), SIDE_B, &at(p), 6_800, w.payer(&w.n, &c)).expect("N closes");
    assert_eq!((e.pay_a, e.pay_b), (20 * KAS, 11 * KAS));
    let sg = ok("N closes", &lb, &w.keys);
    book(&sg, 1, &c);
    let s = { let o = out(&sg, 0, 6_810); OLive { s: st, value: o.value, id: o.id, op: o.op, daa: o.daa } };
    let c = coin(&w.f, 109);
    let sg = ok("the close applied", &tb::bilateral_apply(&w.lib, &s, &w.script("KpfStmtApply"), w.payer(&w.f, &c)).expect("applied"), &w.keys);
    book(&sg, 1, &c);
    assert!(sg.tx.outputs.iter().all(|o| o.covenant.map(|c| c.covenant_id) != pos.id), "nothing of the users stays under the registry's id");
    assert_eq!(coins_in, coins_out + fees + uses * 200_000 + anchored, "coins in are coins out less the fees and 0.002 KAS a copy");
}

/// The library of 85 passes its check; `KpfLibCopy` copies each of step 2's scripts; each entry's count of arguments
/// and compiled size are held to what is pinned; each begins as `KpfLibCopy` asks.
#[test]
fn two2_library() {
    let w = world();
    // (Several legs: 87, docs/DESIGN-STEP2-LEGS.md 7.2 and its review's L4; the offered side: 89,
    // docs/DESIGN-STEP3-OFFERED.md 2.6.)
    assert_eq!(bilateral_lib_names().len(), 91, "the hold last (docs/DESIGN-STAKE-CAP.md, \"As built\"), the four of the silence before it (docs/DESIGN-SILENCE.md, \"As built\"); before them: the seven of options (O1), the four of O2, the four of O3a and the three of O3b after 67, and the sort's out of the review line joined: the ten shared, the nineteen (the out the last) and the twenty-eight of a reserve on either side, the apply of a mark of several legs among them, the five of token collateral, the three of the 249 form, the two of a withdrawal of a token position and its hand-over on the 249 form (78 before the review line was joined, 66 before the hand-over, 64 before T3, 61 before T2, 56 before T1, 55 before build LEGS, 60 before one book a market, 59 before marks with both sides behind, 124 before 8 December 2026)");
    assert_eq!(bilateral_lib_check(&w.genesis).expect("the library of 113"), w.lib);
    let five = &BILATERAL[5..10];
    assert_eq!(five, ["KpfBiState", "KpfBiAnswerWithdraw", "KpfBiAnswerClose", "KpfBiAnswerPrice", "KpfBiHandOver"]);
    let sizes: Vec<usize> = five.iter().map(|n| code_of(n).expect("pinned").len()).collect();
    // (Several legs: KpfBiState 1,919, KpfBiAnswerWithdraw 2,189, KpfBiAnswerClose 3,298, KpfBiHandOver 701: docs/DESIGN-STEP2-LEGS.md.)
    // (The exit's rebuild, docs/DESIGN-EXIT-ONE.md: KpfBiState 1,932 to 2,822 and one argument more, `xn`; KpfBiAnswerWithdraw
    // 2,189 to 2,273, the other side's time raised; KpfBiAnswerClose 3,298 to 3,307 and one argument more, `ob`;
    // KpfBiAnswerPrice 1,686 to 1,703, judged by the stater's key. The corrections of review IR14: KpfBiState 2,822 to
    // 2,804, the exit note written again and its fee its gift; KpfBiAnswerClose 3,307 to 3,505, the fee out of the side's due.)
    assert_eq!(sizes, [2_743, 2_666, 2_979, 1_418, 561], "the compiled sizes (KpfBiAnswerPrice 1,686 with the one-sided price check of docs/DESIGN-IR-CORRECTIONS.md E5; review T29: KpfBiState and KpfBiHandOver; review T31: KpfBiState holds the members' grid, 1,960 from 1,952; parts on the 183 form, docs/DESIGN-PORTS-LIVE.md: KpfBiState 2,804 to 3,147, KpfBiAnswerWithdraw 2,273 to 2,820; the corrections of review IR16: KpfBiAnswerWithdraw 2,820 to 2,894); the statement layout, build L, docs/DESIGN-LAYOUT-W3.md: KpfBiState 3,418 to 3,698, KpfBiAnswerWithdraw 3,094 to 2,861; build STEP, docs/DESIGN-LAYOUT-W3.md 2: KpfBiState 3,698 to 3,858, KpfBiAnswerWithdraw 2,861 to 3,858 and one argument more, `kind`, KpfBiAnswerClose 3,505 to 3,901 and one argument more, `lk`; build BAND, docs/DESIGN-PRICE-BAND.md: KpfBiAnswerPrice 1,703 to 1,764, the band of the note judged; build STEP-LEGS: KpfBiAnswerClose 3,901 to 4,077 and one argument more, `mk`, every leg shown; build OUT, docs/DESIGN-LEG-OUT.md: KpfBiState 3,858 to 4,049, KpfBiAnswerWithdraw 3,858 to 3,948, a leg out; the corrections of review IR23: KpfBiState 4,049 to 4,052, KpfBiAnswerWithdraw 3,948 to 3,964; the corrections of review IR24: KpfBiState 4,052 to 4,068, the scale said and the cut held; the corrections of review IR25: KpfBiAnswerWithdraw 3,964 to 3,972 and KpfBiAnswerClose 4,077 to 4,088, a trace not the position's read no further; the corrections of review IR26: KpfBiState 4,068 to 4,081, what is said held to six rows)");
    let args = [("KpfBiState", "state", 13), ("KpfBiAnswerWithdraw", "answer", 20), ("KpfBiAnswerClose", "answer", 23), ("KpfBiAnswerPrice", "answer", 22), ("KpfBiHandOver", "handOver", 10)];
    for (n, entry, count) in args {
        let base = kpf_protocol::bilateral_artifacts::base(n).expect("pinned");
        let c = base.contracts.values().next().expect("one contract");
        assert_eq!(c.entries[entry].params.len(), count, "{n}.{entry}");
        assert_eq!(c.entries["release"].params.len(), 2, "{n}.release");
        assert_eq!(c.entries.len(), 2, "{n}: two entries");
        assert_eq!(kpf_protocol::bilateral_artifacts::manifest().contracts[n].script_len, code_of(n).unwrap().len());
        assert_eq!(&code_of(n).unwrap()[..10], &[0x6b, 0x08, 1, 0, 0, 0, 0, 0, 0, 0], "{n} begins as KpfLibCopy asks");
    }
    let mut copy = w.script("KpfLibCopy");
    for (i, n) in five.iter().enumerate() {
        let b = bilateral_lib_copy(&w.lib, &copy, &w.script(n), 2, w.payer(&w.f, &coin(&w.f, 120 + i as u32))).expect("copies");
        let sg = ok(&format!("copies of {n}"), &b, &w.keys);
        let made = bilateral_lib_scripts(&sg.tx, 6_200);
        assert_eq!(made.iter().filter(|s| s.s == *n).count(), 3, "{n}: the copy and two more");
        copy = made.into_iter().find(|s| s.s == "KpfLibCopy").expect("the copy of KpfLibCopy");
    }
}

/// The sizes of each kind of transaction (bytes as the mass calculator counts them) and their storage mass; the most
/// items each script of step 2 held on its stack (of the engine's 244); and an end at the least (review U4).
#[test]
fn two2_sizes() {
    let w = world();
    let pos = w.base();
    let x = &pos.s;
    let p = P10 * 11 / 10;
    let mut rows: Vec<(String, u64, u64, usize)> = vec![];
    let mut note = |what: &str, b: &OBuilt, i: usize| {
        let sg = ok(what, b, &w.keys);
        let (_, failed, deepest) = traced(&sg.tx, &sg.entries, i);
        assert!(!failed);
        assert!(deepest < 244);
        rows.push((what.to_string(), sg.mass.size, sg.mass.storage, deepest));
        sg
    };
    let (b, st, tk) = tb::bilateral_withdraw(&w.lib, &pos, &w.script("KpfBiState"), SIDE_A, 10 * KAS, &at(p), T0, w.payer(&w.a, &coin(&w.a, 130))).unwrap();
    note("a withdrawal stated (KpfBiState)", &b, 1);
    let s = w.stated(&pos, &st, &tk.said());
    note("a withdrawal applied (KpfStmtApply)", &tb::bilateral_apply(&w.lib, &s, &w.script("KpfStmtApply"), w.payer(&w.f, &coin(&w.f, 131))).unwrap(), 1);
    let q = w.pointed(&s, 0);
    let on = x.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0);
    note("a withdrawal's end answered (KpfBiAnswerWithdraw)", &tb::bilateral_answer_withdraw(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerWithdraw"), xk(&w.c), w.payer(&w.c, &coin(&w.c, 132)), None).unwrap().0, 1);
    let q1 = w.pointed(&s, 1);
    note("a row answered (KpfStmtAnswerRow)", &tb::bilateral_answer_row(&w.lib, &q1, &tk, 1, &[0; 32], &x.legs[0], &w.script("KpfStmtAnswerRow"), xk(&w.c), w.payer(&w.c, &coin(&w.c, 133)), None).unwrap().0, 1);
    let q2 = w.pointed(&s, 2);
    let cited = w.cited(p);
    note("a price answered (KpfBiAnswerPrice and KpfPriceCite)", &tb::bilateral_answer_price(&w.lib, &q2, &on, &tk, &w.script("KpfBiAnswerPrice"), (&w.script("KpfPriceCite"), &cited), xk(&w.c), w.payer(&w.c, &coin(&w.c, 134)), None).unwrap().0, 1);
    let (b, st, tk, _) = tb::bilateral_liquidate(&w.lib, &pos, &w.script("KpfBiState"), SIDE_A, &at(P10 * 803 / 1000), T0, w.payer(&w.b, &coin(&w.b, 135))).unwrap();
    note("a step stated (KpfBiState)", &b, 1);
    let s = w.stated(&pos, &st, &tk.said());
    note("a step applied, three payments and a bond", &tb::bilateral_apply(&w.lib, &s, &w.script("KpfStmtApply"), w.payer(&w.f, &coin(&w.f, 136))).unwrap(), 1);
    let q = w.pointed(&s, 0);
    let on = x.bound(KIND_POSITION_LIQUIDATE, SIDE_A, T0);
    note("a step's end answered (KpfBiAnswerClose)", &tb::bilateral_answer_withdraw(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerClose"), xk(&w.c), w.payer(&w.c, &coin(&w.c, 137)), None).unwrap().0, 1);
    let (b, st, tk, _) = tb::bilateral_close(&w.lib, &pos, &w.script("KpfBiState"), SIDE_A, &at(P10 * 105 / 100), T0, w.payer(&w.a, &coin(&w.a, 138))).unwrap();
    note("a close alone stated (KpfBiState)", &b, 1);
    let s = w.stated(&pos, &st, &tk.said());
    note("a close alone applied", &tb::bilateral_apply(&w.lib, &s, &w.script("KpfStmtApply"), w.payer(&w.f, &coin(&w.f, 139))).unwrap(), 1);
    let q = w.pointed(&s, 0);
    let on = x.bound(KIND_POSITION_CLOSE, SIDE_A, T0);
    note("a close's end answered (KpfBiAnswerClose)", &tb::bilateral_answer_withdraw(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerClose"), xk(&w.c), w.payer(&w.c, &coin(&w.c, 140)), None).unwrap().0, 1);
    note("a point disputed (KpfStmtDisputePoint)", &tb::bilateral_point(&w.lib, &s, &w.script("KpfStmtDisputePoint"), xk(&w.w), 0, w.payer(&w.w, &coin(&w.w, 141))).unwrap().0, 1);
    note("a point lapsed (KpfStmtDisputePoint)", &tb::bilateral_lapse(&w.lib, &q, &w.script("KpfStmtDisputePoint"), w.payer(&w.f, &coin(&w.f, 142))).unwrap(), 1);
    let late = OLive { daa: (T0 + 101) as u64, ..s.clone() };
    note("a statement ended as late (KpfStmtVoid)", &tb::bilateral_void(&w.lib, &late, &on, &w.script("KpfStmtVoid"), xk(&w.c), w.payer(&w.c, &coin(&w.c, 143))).unwrap(), 1);
    note("a hand-over (KpfBiHandOver)", &tb::bilateral_hand_over(&w.lib, &pos, &w.script("KpfBiHandOver"), SIDE_A, xk(&w.n), KAS, w.payer(&w.n, &coin(&w.n, 144))).unwrap().0, 1);
    for (what, size, storage, deepest) in &rows {
        println!("{what}: {size} bytes, storage mass {storage}, stack {deepest} of 244");
    }
    // An end at the least (review U4): three payments of 0.1 KAS and a bond of 0.2 KAS, of a position of 0.5 KAS.
    let small = w.live(Bilateral { a_margin: 30_000_000, b_margin: 20_000_000, ..w.two(1, P10 / 100, KAS / 2, KAS / 2) }, 0, 370);
    let outs = Outs::of(&[Out { key: true, to: small.s.a_key, value: PAY_MIN }, Out { key: true, to: small.s.b_key, value: PAY_MIN }, Out { key: true, to: small.s.b_key, value: PAY_MIN }]).unwrap();
    let st = Statement { position: small.s.bound(KIND_POSITION_LIQUIDATE, SIDE_A, T0).hash(), dispute_period: 50, max_delay: 100, kind: KIND_POSITION_LIQUIDATE, t0: T0, arg: [9; 32], outs, bond: NOTE_MIN, stater_key: small.s.b_key, held: small.value as i64 };
    let s = OLive { s: st, value: (small.value as i64 + st.bond) as u64, id: Some(w.oid), op: op(371), daa: LANDED };
    let sg = ok("an end at the least applied", &tb::bilateral_apply(&w.lib, &s, &w.script("KpfStmtApply"), w.payer(&w.f, &coin(&w.f, 145))).unwrap(), &w.keys);
    println!("an end at the least applied (three payments of 0.1 KAS and a bond of {} KAS): {} bytes, storage mass {} of a block's 500,000", st.bond as f64 / KAS as f64, sg.mass.size, sg.mass.storage);
}

/// A hazard the paper names as not confirmed (review U2: "additions racing a partly signed hand-over, for fees"),
/// confirmed at the engine and corrected (review T29-2): a hand-over of A's side and an addition by B to B's own
/// margin are both taken against the same output; whichever lands first spends it, and the hand-over is signed
/// again by both. An addition to a position that landed a max delay ago keeps the position cooldown; a second one, to the
/// position the first wrote, moves it a max delay on. The hand-over waits for A's own time, which no addition moves: it
/// lands at once over the position B's second addition wrote, while B's third addition waits for the position cooldown.
/// What B adds stays B's margin, and moves no bond.
#[test]
fn two2_pass_raced() {
    let w = world();
    let x = Bilateral { cooldown: 7_000, ..w.base().s };
    let pos = at_daa(&w, &x, x.pot(), 6_000, 380);
    let pass_at = |a: &OLive<Bilateral>, n: u32, daa: u64| tb::bilateral_hand_over(&w.lib, a, &w.script("KpfBiHandOver"), SIDE_A, xk(&w.n), KAS, w.payer(&w.n, &vec![fund_at(xk(&w.n), n, daa)]));
    let add_at = |a: &OLive<Bilateral>, n: u32, daa: u64| tb::bilateral_deposit(&w.lib, a, &w.script("KpfBiDeposit"), SIDE_B, NOTE_MIN, w.payer(&w.b, &vec![fund_at(xk(&w.b), n, daa)]));
    let (pass, _) = pass_at(&pos, 150, 7_000).expect("a hand-over");
    ok("the hand-over", &pass, &w.keys);
    let (add, added) = add_at(&pos, 151, 7_000).expect("an addition");
    ok("B's addition to its own margin, at the same time", &add, &w.keys);
    assert_eq!(pass.tx.inputs[0].previous_outpoint, add.tx.inputs[0].previous_outpoint, "both spend the position's output");
    assert_eq!((added.b_margin, added.cooldown), (x.b_margin + NOTE_MIN, 7_000), "B's coins stay B's; the position landed a max delay ago: the time stays");
    // The addition landed at 7,000: the hand-over is signed again over the position it wrote, and races a second
    // addition, which moves the position cooldown to 7,100.
    let next = at_daa(&w, &added, added.pot(), 7_000, 381);
    let (again, _) = pass_at(&next, 152, 7_000).expect("signed again");
    ok("the hand-over signed again", &again, &w.keys);
    let (add2, added2) = add_at(&next, 153, 7_000).expect("a second addition");
    ok("B's second addition", &add2, &w.keys);
    assert_eq!((again.tx.inputs[0].previous_outpoint, added2.cooldown), (add2.tx.inputs[0].previous_outpoint, 7_100));
    // Over the position the second wrote: the hand-over at once, the third addition only at 7,100.
    let third = at_daa(&w, &added2, added2.pot(), 7_000, 382);
    let (now, handed) = pass_at(&third, 154, 7_000).expect("at once");
    ok("the hand-over at once, in the max delay in which nothing more is added", &now, &w.keys);
    assert_eq!((handed.cooldown, handed.a_cooldown), (7_100, 7_100));
    assert!(add_at(&third, 155, 7_099).is_err(), "B's third addition waits a max delay");
    let (add3, _) = add_at(&third, 156, 7_100).expect("at the new time");
    let mut early = add3.clone();
    early.entries[2] = UtxoEntry::new(early.entries[2].amount, early.entries[2].script_public_key.clone(), 7_099, false, None);
    refused_at("B's third addition a DAA before the new time", &early, &w.keys, 1);
    assert_eq!((added2.bond_of(SIDE_A), added2.bond_of(SIDE_B)), (x.bond_of(SIDE_A), x.bond_of(SIDE_B)), "what B adds to itself moves no bond");
}
