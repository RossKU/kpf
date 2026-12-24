//! Review A24D (24 December 2026): the committee, the library and the rest, at the script engine
//! (`kpf_protocol::verify`). Findings: docs/audit/REVIEW-A24D-committee.md. A test named `a24d_N_...` holds finding
//! N closed: the readers read every operation of a transaction, each with its own object. What the loops do of the same transactions: crates/kpf-cli/tests/auditA24D_loops_cli.rs.

#![allow(dead_code, unused_imports)]

use std::cell::RefCell;
use std::collections::BTreeMap;

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_build as tb;
use kpf_protocol::cite;
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::{blake2b, sign_price, Attestation, CommitteeParams, DayNote, EpochTable, Member, SignedPrice, EMPTY_TABLE};
use kpf_protocol::cross::{XLeg, XTerms};
use kpf_protocol::either::{Either, EitherOrder, BEHIND_LEAST};
use kpf_protocol::either_build as eb;
use kpf_protocol::no_price::{self as np, Ending, NoPriceSource, Silent};
use kpf_protocol::option_behind as obh;
use kpf_protocol::post;
use kpf_protocol::option_build as ob;
use kpf_protocol::options::{next_day_of, option_match, Leg, OptionBilateral, Series, CALL, DAY_DAA, PUT};
use kpf_protocol::oracle_build::{OBuilt, OLive, OPlan, OSigned};
use kpf_protocol::state::sm8;
use kpf_protocol::reserve::Reserve;
use kpf_protocol::thin::{Outs, Statement};
use kpf_protocol::thin_build::{self as thb, hash_spk, Anchor, Cited, LibScript, Payer};
use kpf_protocol::token::{TokenLeg, TokenPosition};
use kpf_protocol::tx::{bv, iv, p2pk_spk, KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

mod stack;

const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
const P10: i64 = 1_000_000_000;
const CID: [u8; 32] = [0x53; 32];
const OID: [u8; 32] = [0x54; 32];
const LANDED: u64 = 6_000;
const T0: i64 = 6_500;
const Q: i64 = 864_000;
const BUDGET: usize = 230;
const MASS_MAX: u64 = 100_000;

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x6e;
    TransactionOutpoint { transaction_id: TransactionId::from_bytes(b), index: 0 }
}
fn at8(b: &[u8], at: usize) -> i64 {
    i64::from_le_bytes(b[at..at + 8].try_into().unwrap())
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
    fn xterms(&self) -> XTerms {
        XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: 100, quiet_daa: 20 }
    }
    fn terms(&self) -> BilateralTerms {
        BilateralTerms { t: self.xterms(), market: self.market.id(), committee: self.market.committee_id, scale: SC, price_max: self.market.p.price_max, dispute_period: 600, bond_bps: 1_000 }
    }
    fn series(&self, code: i64) -> Series {
        Series { terms: self.terms(), code, strike: 10 * KAS, day: next_day_of(&self.market.id(), 10_000, DAY_DAA) }
    }
    /// Signed and run: taken by every input, or the test fails. The deepest stack and the masses are kept.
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
        assert!(sg.mass.compute <= MASS_MAX, "{what}: a compute mass of {} beyond the standard {MASS_MAX}", sg.mass.compute);
        self.sizes.borrow_mut().insert(what.to_string(), (sg.mass.size, sg.mass.compute, sg.mass.storage));
        sg
    }
    fn refused(&self, what: &str, b: &OBuilt) {
        let sg = b.sign(&self.keys).unwrap_or_else(|e| panic!("{what}: the builder: {e}"));
        assert!(!kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok(), "{what}: ACCEPTED");
    }
    /// A price note of `market` for `t` whose members each signed `x`, accepted by a chain block: its citation.
    fn cited(&self, market: [u8; 32], t: i64, x: i64) -> Cited {
        let cid = Hash::from_bytes(CID);
        let signed: Vec<SignedPrice> = self.members.iter().map(|k| sign_price(k, &cid.as_bytes(), &market, t, x)).collect();
        let att = Attestation::collect(&self.table.s, &cid.as_bytes(), &market, t, &signed).expect("a quorum");
        let funds = self.coin(LANDED);
        let (b, note) = thb::price_write(&self.lib, &self.script("KpfPriceWrite"), (&self.table, &att), xk(&self.f), self.payer(&funds)).expect("a price note");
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
    fn day_note(&self, market: [u8; 32], day: i64, p: i64) -> OLive<DayNote> {
        OLive { s: DayNote { committee: CID, market, day, price: p, spread: 10, lo: p, hi: p }, value: KAS as u64, id: Some(Hash::from_bytes(CID)), op: op(self.k()), daa: day.max(0) as u64 }
    }
}

impl Drop for W {
    fn drop(&mut self) {
        println!("the deepest stack each script asked here, of 244: {:?}", self.most.borrow());
        println!("the transactions' size, compute mass and storage mass: {:?}", self.sizes.borrow());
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
    let funds = vec![KeyUtxo { outpoint: op(1), amount: 3_000 * KAS as u64, daa: LANDED, key: xk(&f) }];
    let (g, lib) = eb::either_lib_genesis(1, 13 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = eb::either_lib_scripts(&gs.tx, LANDED);
    W { a, b, c, f, keys, lib, scripts, market, members, table, chain: RefCell::new(vec![]), most: RefCell::new(BTreeMap::new()), sizes: RefCell::new(BTreeMap::new()), n: RefCell::new(100) }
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
fn paid_to(sg: &OSigned, key: &[u8; 32]) -> i64 {
    let spk = p2pk_spk(key);
    sg.tx.outputs.iter().filter(|o| o.script_public_key == spk).map(|o| o.value as i64).sum()
}
fn live<T>(w: &W, s: T, value: i64) -> OLive<T> {
    OLive { s, value: value as u64, id: Some(Hash::from_bytes(OID)), op: op(w.k()), daa: LANDED }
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
fn outs_of(o: &Outs) -> Vec<(u8, [u8; 32], i64)> {
    o.list().iter().enumerate().map(|(i, e)| (if o.is_note(i) { 2 } else { e.key as u8 }, e.to, e.value)).collect()
}

/// A position of 183 bytes from the model's match: A long `units` at 10 against B, `margin` each, landed at 6,000.
fn pos_m(w: &W, units: i64, margin: i64) -> Bilateral {
    let t = w.terms();
    let lo = BilateralOrder { tpl: t.hash(), owner: xk(&w.a), direction: 1, left: units, price: P10, margin, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
    let sh = BilateralOrder { owner: xk(&w.b), direction: 2, ..lo };
    let m = bilateral_match(&t, &lo, lo.value(), &sh, sh.value(), units, P10).expect("the model's match");
    m.position.stamped(match_stamp(LANDED, LANDED))
}

/// `side`'s statement of no price naming leg `k` at `t0` on `s` (holding `held`), stated at the engine: the statement's
/// object (landed at t0 + 10), the statement and what it says.
fn stated(w: &W, s: &Silent, held: i64, side: i64, k: usize, t0: i64, what: &str) -> (OLive<Statement>, Statement, Vec<u8>) {
    let pos = live(w, s.clone(), held);
    let f = w.coin(t0 as u64);
    let (b, st, said) = np::no_price_state(&w.lib, &pos, &w.script(s.script()), side, k, t0, w.payer(&f)).unwrap_or_else(|e| panic!("{what}: {e}"));
    let sg = w.ok(&format!("{what}: stated"), &b);
    // (A member reads the statement's time and words from its own transaction, as it reads a dispute: decision 158.)
    let read = np::stated_in(&sg.tx);
    assert_eq!(read.iter().map(|x| (x.script, x.t0, x.said.clone())).collect::<Vec<_>>(), vec![(s.script(), t0, said.clone())], "{what}: read from its transaction");
    // (Decision 187: the position it is shown read back from its transaction, a token position's whole.)
    assert_eq!((read[0].on.as_ref(), read[0].position, read[0].output, read[0].lib), (Some(s), pos.op, Some(0), w.lib), "{what}: the position shown, its output and the statement's, read from its transaction");
    assert_eq!(np::token_of(s).map(|t| Silent::of_token(&t)), (s.fam == np::FAM_TOKEN).then(|| s.clone()), "{what}: a token position rebuilt from what it shows");
    assert_eq!(np::answered_in(&sg.tx), vec![], "{what}: a statement answers nothing");
    assert_eq!((sg.tx.outputs[0].value as i64), held + st.bond, "{what}: the statement holds the position's coins and the bond");
    (nth(&sg, 0, st, t0 as u64 + 10), st, said)
}

/// A statement of `side` with what it says given and everything else as the model counts it (a forger's).
fn forge(s: &Silent, side: i64, said: &[u8], t0: i64, held: i64) -> Statement {
    let (outs, _, _) = s.fallback(t0, held).expect("a fallback close");
    Statement { position: s.bound(side, t0).hash(), dispute_period: s.quiet(), max_delay: at8(&s.moving, 94), kind: np::KIND_NO_PRICE, t0, arg: blake2b(said), outs, bond: s.bond(side, t0, held).expect("a bond"), stater_key: s.key_of(side), held }
}
fn state_as(w: &W, s: &Silent, held: i64, st: &Statement, said: &[u8]) -> OBuilt {
    let pos = live(w, s.clone(), held);
    let f = w.coin(st.t0.max(0) as u64);
    np::no_price_state_as(&w.lib, &pos, &w.script(s.script()), st, said, w.payer(&f)).expect("built")
}

/// The fallback close applied from Q (`KpfStmtApply`): a DAA younger refused.
fn applied(w: &W, obj: &OLive<Statement>, what: &str) -> OSigned {
    let f = w.coin(obj.daa + Q as u64);
    let b = tb::bilateral_apply(&w.lib, obj, &w.script("KpfStmtApply"), w.payer(&f)).expect("the apply");
    assert_eq!(b.tx.inputs[0].sequence, Q as u64, "{what}: the apply waits Q");
    let mut young = b.clone();
    young.tx.inputs[0].sequence = Q as u64 - 1;
    w.refused(&format!("{what}: applied a DAA before Q"), &young);
    w.ok(&format!("{what}: applied from Q"), &b)
}

// ---------------------------------------------------------------- the form of both margins


/// Two operations of a library in one transaction, each an object (input 0) and its copy (input 1) with their outputs
/// at the same places, then coins: `a`'s first, `b`'s objects named at their new places.
fn beside(a: &OBuilt, b: &OBuilt) -> OBuilt {
    let mut t = a.clone();
    let named = |p: &OPlan, i: usize| -> OPlan {
        let mut p = p.clone();
        if let OPlan::Contract { args, .. } = &mut p {
            // (The object names its copy, at 3 now; the copy names its object, at 2 now.)
            args[0] = if i == 0 { iv(3) } else { bv(&[sm8(2), sm8(2), sm8(2)].concat()) };
        }
        p
    };
    for i in 0..2 {
        t.tx.inputs.insert(2 + i, b.tx.inputs[i].clone());
        t.entries.insert(2 + i, b.entries[i].clone());
        t.plans.insert(2 + i, named(&b.plans[i], i));
        t.input_labels.insert(2 + i, b.input_labels[i].clone());
        let mut o = b.tx.outputs[i].clone();
        o.covenant.as_mut().expect("an output of an id").authorizing_input = 2 + i as u16;
        t.tx.outputs.insert(2 + i, o);
        t.output_labels.insert(2 + i, b.output_labels[i].clone());
    }
    for i in 2..b.tx.inputs.len() {
        t.tx.inputs.push(b.tx.inputs[i].clone());
        t.entries.push(b.entries[i].clone());
        t.plans.push(b.plans[i].clone());
        t.input_labels.push(b.input_labels[i].clone());
    }
    t.tx.lock_time = a.tx.lock_time.max(b.tx.lock_time);
    t.change = t.change.map(|c| c + 2);
    t.created.clear();
    t
}

/// A position as `pos_m` writes it, of the sides `x` and `y`.
fn pos_of(w: &W, x: &Keypair, y: &Keypair, margin: i64) -> Bilateral {
    let t = w.terms();
    let lo = BilateralOrder { tpl: t.hash(), owner: xk(x), direction: 1, left: 10 * SC, price: P10, margin, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
    let sh = BilateralOrder { owner: xk(y), direction: 2, ..lo };
    bilateral_match(&t, &lo, lo.value(), &sh, sh.value(), 10 * SC, P10).expect("a match").position.stamped(match_stamp(LANDED, LANDED))
}

/// Another copy of a script of the library (anybody writes one with KpfLibCopy).
fn another(w: &W, name: &str) -> LibScript {
    LibScript { op: op(w.k()), ..w.script(name) }
}

/// Several operations in one transaction, each put behind those before it (`beside`, of any count).
fn row(all: &[&OBuilt]) -> OBuilt {
    // (The last behind the first, then the one before it, so that they stand in the order given.)
    let mut t = all[0].clone();
    for b in all[1..].iter().rev() {
        t = beside(&shifted(&t), b);
    }
    t
}

/// `t` with every operation from its place 2 on named two places later (`beside` puts the next one at 2 and 3).
fn shifted(t: &OBuilt) -> OBuilt {
    let mut t = t.clone();
    let n = t.tx.inputs.len();
    for i in 2..n {
        if let OPlan::Contract { args, .. } = &mut t.plans[i] {
            let k = i as i64 + 2;
            args[0] = if i % 2 == 0 { iv(k + 1) } else { bv(&[sm8(k - 1), sm8(k - 1), sm8(k - 1)].concat()) };
        }
    }
    for o in t.tx.outputs.iter_mut().skip(2) {
        if let Some(c) = o.covenant.as_mut() {
            c.authorizing_input += 2;
        }
    }
    t
}

/// **A24D-2, closed.** B, short at 10 and losing at 11, states "no price since t0" on its position with A, and in the same
/// transaction, first, the same on a position between two keys of its own. The engine takes both. Every reader of a
/// statement of no price reads both, each with the position it is stated on, so the false one is seen and answered.
#[test]
fn a24d_2_two_statements_of_no_price_are_both_read() {
    let w = world();
    let x = pos_of(&w, &w.a, &w.b, 20 * KAS);
    let own = pos_of(&w, &w.c, &w.b, 6 * KAS);
    let (sx, so) = (Silent::of_bilateral(&x), Silent::of_bilateral(&own));
    let mut po = live(&w, so.clone(), own.pot());
    po.id = Some(Hash::from_bytes([0x77; 32]));
    let px = live(&w, sx.clone(), x.pot());
    let (f1, f2) = (w.coin(T0 as u64), w.coin(T0 as u64));
    // The decoy is of the time before, by the other side of B's own position (C's key is B's too).
    let (bo, sto, _) = np::no_price_state(&w.lib, &po, &another(&w, so.script()), 1, 1, T0 - 100, w.payer(&f1)).expect("the decoy");
    let (bx, stx, saidx) = np::no_price_state(&w.lib, &px, &w.script(sx.script()), 2, 1, T0, w.payer(&f2)).expect("the statement");
    for (what, b, k) in [("behind a decoy", beside(&bo, &bx), 1), ("before one", beside(&bx, &bo), 0)] {
        let sg = w.ok(&format!("two statements of no price in one transaction, {what}"), &b);
        let read = np::stated_in(&sg.tx);
        assert_eq!(read.len(), 2, "{what}");
        assert_eq!((read[k].t0, &read[k].said, read[k].on.as_ref(), read[k].position, read[k].output), (stx.t0, &saidx, Some(&sx), px.op, Some(2 * k)), "{what}: the statement on A's position, with its own object and output");
        assert_eq!((read[1 - k].t0, read[1 - k].on.as_ref(), read[1 - k].position), (sto.t0, Some(&so), po.op), "{what}: and the decoy");
    }
    // It is false: a price of its own time answers it.
    let sg = w.ok("the statement behind the decoy", &beside(&bo, &bx));
    let obj = nth(&sg, 2, stx, T0 as u64 + 10);
    let c = w.cited(w.market.id(), T0, 1_100_000_000);
    let f = w.coin(T0 as u64 + 600);
    let (b, how) = np::no_price_answer(&w.lib, &obj, &saidx, &w.script("KpfBiAnswerNoPrice"), NoPriceSource::Cite(&w.script("KpfPriceCite"), &c), xk(&w.a), w.payer(&f)).expect("the answer");
    assert_eq!(how, Ending::False);
    let an = w.ok("it is answered", &b);
    let a = np::answered_in(&an.tx);
    assert_eq!(a.iter().map(|x| (x.t0, x.statement, x.lib)).collect::<Vec<_>>(), vec![(T0, obj.op, w.lib)]);
}

/// A24D-2, more decoys: three statements in one transaction, the false one in the middle; the decoys by the stater's own
/// key at the same time, one of them on another market, so that nothing but the position tells them apart.
#[test]
fn a24d_2_the_middle_of_three_by_one_key_is_read() {
    let w = world();
    let x = pos_of(&w, &w.a, &w.b, 20 * KAS);
    let (own, mut far) = (pos_of(&w, &w.c, &w.b, 6 * KAS), pos_of(&w, &w.c, &w.b, 7 * KAS));
    far.legs[0].market = [0x99; 32];
    let on = |p: &Bilateral, id: u8| {
        let mut o = live(&w, Silent::of_bilateral(p), p.pot());
        o.id = Some(Hash::from_bytes([id; 32]));
        o
    };
    let (px, po, pf) = (on(&x, 0x54), on(&own, 0x77), on(&far, 0x78));
    let state = |p: &OLive<Silent>| {
        let f = w.coin(T0 as u64);
        np::no_price_state(&w.lib, p, &another(&w, p.s.script()), 2, 1, T0, w.payer(&f)).expect("a statement")
    };
    let ((bo, ..), (bx, _, saidx), (bf, ..)) = (state(&po), state(&px), state(&pf));
    let sg = w.ok("three statements of no price in one transaction", &row(&[&bo, &bx, &bf]));
    let read = np::stated_in(&sg.tx);
    assert_eq!(read.iter().map(|r| (r.position, r.output)).collect::<Vec<_>>(), vec![(po.op, Some(0)), (px.op, Some(2)), (pf.op, Some(4))]);
    assert_eq!((read[1].on.as_ref(), &read[1].said), (Some(&px.s), &saidx));
    let market = |k: usize| np::said_read(&read[k].said).expect("said").3;
    assert_eq!((market(1), market(2)), (w.market.id(), [0x99; 32]), "each names its own market");
}

/// **A24D-3, closed.** A closes at the price. B disputes the price with a bond, and in the same transaction, first, the end
/// of a statement between two keys of its own. The reader of disputes, which tells the members what to post for, reads
/// both, each with the statement its own copy names, wherever it stands in the transaction; and the position a statement
/// was stated on is read from the operation that wrote it, whatever is stated beside it.
#[test]
fn a24d_3_a_dispute_beside_another_asks_the_members() {
    let w = world();
    let x = pos_of(&w, &w.a, &w.b, 6 * KAS);
    let own = pos_of(&w, &w.c, &w.b, 6 * KAS);
    let px = live(&w, x.clone(), x.pot());
    let mut po = live(&w, own.clone(), own.pot());
    po.id = Some(Hash::from_bytes([0x77; 32]));
    let close = |p: &OLive<Bilateral>, side: i64| {
        let f = w.coin(T0 as u64);
        let (b, st, _, _) = tb::bilateral_close(&w.lib, p, &another(&w, "KpfBiState"), side, &[1_050_000_000], T0, w.payer(&f)).expect("a close");
        (b, st)
    };
    // Both closes are stated in one transaction too, the decoy first.
    let ((bc, stx), (bd, sto)) = (close(&px, 1), close(&po, 1));
    let cs = w.ok("two closes in one transaction", &beside(&bd, &bc));
    let (so, sx) = (nth(&cs, 0, sto, T0 as u64 + 10), nth(&cs, 2, stx, T0 as u64 + 10));
    assert_eq!(post::states_shown(&cs.tx).len(), 2);
    for (k, p) in [(0, &own), (2, &x)] {
        let by = post::state_written(&cs.tx, k);
        assert_eq!(by.iter().map(|s| (s.position, s.keys())).collect::<Vec<_>>(), vec![(p.hash(), Some((p.a_key, p.b_key)))], "the statement at output {k} is of its own position");
    }
    let (f1, f2) = (w.coin(T0 as u64), w.coin(T0 as u64));
    let (bo, _) = tb::bilateral_point(&w.lib, &so, &another(&w, "KpfStmtDisputePoint"), xk(&w.b), 0, w.payer(&f1)).expect("the decoy");
    let (bx, qx) = tb::bilateral_point(&w.lib, &sx, &w.script("KpfStmtDisputePoint"), xk(&w.b), 2, w.payer(&f2)).expect("the dispute");
    let alone = post::disputes_in(&w.ok("the dispute alone", &bx).tx);
    assert!(alone.len() == 1 && alone[0].asks_price() && alone[0].position == sx.s.position, "alone it asks the members");
    for (what, b, k) in [("behind a decoy", beside(&bo, &bx), 1), ("before one", beside(&bx, &bo), 0)] {
        let sg = w.ok(&format!("two disputes in one transaction, {what}"), &b);
        let read = post::disputes_in(&sg.tx);
        assert_eq!(read.len(), 2, "{what}");
        assert_eq!((read[k].point, read[k].position, read[k].statement, read[k].lib), (Some(2), sx.s.position, sx.op, w.lib), "{what}: with its own statement");
        assert!(read[k].asks_price(), "{what}: the members post");
        assert_eq!((read[1 - k].point, read[1 - k].statement), (Some(0), so.op), "{what}: the decoy");
    }
    // A lapse beside another statement: the output it wrote goes on from the dispute, never from what stands beside it.
    let sg = w.ok("the dispute behind the decoy", &beside(&bo, &bx));
    let q = nth(&sg, 2, qx, T0 as u64 + 40);
    let f = w.coin(T0 as u64 + 2_000);
    let lb = tb::bilateral_lapse(&w.lib, &q, &w.script("KpfStmtDisputePoint"), w.payer(&f)).expect("a lapse");
    let lp = w.ok("a lapse", &lb);
    assert_eq!(post::object_before(&lp.tx, 0, &w.lib), Some(q.op));
    assert!(post::state_written(&lp.tx, 0).is_empty(), "no statement of its own");
}
