//! The committee's silence (docs/DESIGN-SILENCE.md, decisions 146 to 163 as amended by its review S1 to S9, and the
//! decisions of "As built"): the statement of no price of every family, its answer by a price, its fallback close and
//! its void, at the engine, in a library of the live forms that holds the four (`KpfBiStateNoPrice`,
//! `KpfBiStateNoPriceBehind`, `KpfBiStateNoPriceOptionBehind`, `KpfBiAnswerNoPrice`; 90 names). Every transaction is the
//! builders'; a forgery is the model's numbers with one thing broken, so that each refusal is of that one thing.
//!
//! - `state_183_futures`: a position of one leg, margins of 6 each: B's statement stakes 1.2 KAS, binds Q (a day, the
//!   terms saying 20) and B's time t0 + 2,601, its outputs A 6 and B 6, those of A's close at the entries; applied from
//!   Q (a DAA less refused), the bond back; `KpfStmtDisputePoint` refuses kind 6; voided late, most of the bond back.
//! - `state_183_fee_legs`: six legs, the third with a holding fee: its fee from its clock to t0 + Q moves to B; the same
//!   outputs as the close at the entries at t0 + Q.
//! - `state_183_token`: the vault note pays every unit back, the bond counts the token; the close's outputs at the entries.
//! - `state_183_options`: P183-O unwound (A 5.2, B 10, the close at K + x); a call and a put marked (review S3); O2 with an
//!   ended option: naming the futures leg refused, naming the option "no day note of D" taken, ended legs of two days
//!   refused (review S2).
//! - `state_249_futures`: A behind, B behind, both behind, several legs with a fee leg, and a token leg behind: the notes
//!   and dues of each family's close at the entries; the bond counting what a note asks of another's reserve.
//! - `state_249_options`: O3a's note of no legs, O3b's note asking the premium (a marked call less what its mark took),
//!   applied by `KpfResApplyLeftOptionBilateral` out of the writer's floor.
//! - `state_refused`: a stranger, before the cooldown, off the grid, leg k past the count, `said` not leg k, the day asked
//!   not the leg's, a leg not folded to the root, an output, a bond and a period a sompi or a DAA off.
//! - `answer_by_citation`: a citation of t0 and of t0 + 1,800 halves the bond, of t0 + 1,900 gives it back less 0.1 KAS;
//!   one before t0, of another market, a payment a sompi short or the wrong split refused; the token leg named and
//!   answered by its own market's citation (review S4).
//! - `answer_by_day_note`: a day note of a day at or after t0; "no day note of D" by D's note alone, its bond back less
//!   0.1 KAS; a citation or another day's note refused.
//! - `race_and_replay`: from Q the answer and the fallback close both stand, the first to land holds; an answer of one
//!   position's statement on another's refused.
//! - `sizes_and_masses`: the library of 90, the four's bytes, the deepest stack each asked, the transactions' sizes.

#![allow(dead_code)]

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
use kpf_protocol::option_build as ob;
use kpf_protocol::options::{next_day_of, option_match, Leg, OptionBilateral, Series, CALL, DAY_DAA, PUT};
use kpf_protocol::oracle_build::{OBuilt, OLive, OSigned};
use kpf_protocol::reserve::Reserve;
use kpf_protocol::thin::{Outs, Statement};
use kpf_protocol::thin_build::{self as thb, hash_spk, Anchor, Cited, LibScript, Payer};
use kpf_protocol::token::{TokenLeg, TokenPosition};
use kpf_protocol::tx::{p2pk_spk, KeySet, KeyUtxo, MIN_FEE_RATE};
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

#[test]
fn state_183_futures() {
    let w = world();
    let x = pos_m(&w, 10 * SC, 6 * KAS);
    let s = Silent::of_bilateral(&x);
    let held = x.pot();
    let (obj, st, said) = stated(&w, &s, held, 2, 1, T0, "B's statement of no price");
    assert_eq!((st.kind, st.dispute_period, st.bond), (6, Q, 120_000_000), "kind 6, Q a day (the terms say 20), twice 6 at 10 %");
    let bound = s.bound(2, T0);
    assert_eq!(at8(&bound.moving, 175), T0 + 2_601, "B's time written t0 + 2 (100 + 1,200) + 1");
    assert_eq!(st.position, bound.hash());
    assert_eq!(outs_of(&st.outs), vec![(1, xk(&w.a), 6 * KAS), (1, xk(&w.b), 6 * KAS)], "each its margin");
    let (close, _, _) = x.leave(1, &[P10], T0, held).expect("A's close at the entry");
    assert_eq!(close.outs, st.outs, "the outputs of A's close at the entry");
    assert_eq!(&said[24..90], &x.leg_bytes_at(0)[..66], "the leg's market and committee");
    assert_eq!(&said[90..122], &xk(&w.a), "the other side's key");

    // No dispute of it: KpfStmtDisputePoint refuses kind 6.
    let f = w.coin(T0 as u64);
    let (b, _) = tb::bilateral_point(&w.lib, &obj, &w.script("KpfStmtDisputePoint"), xk(&w.a), 0, w.payer(&f)).expect("built");
    w.refused("a dispute of a statement of no price", &b);

    // Applied from Q: A 6, B 6, B's bond back.
    let sg = applied(&w, &obj, "B's statement");
    assert_eq!((paid_to(&sg, &xk(&w.a)), paid_to(&sg, &xk(&w.b))), (6 * KAS, 6 * KAS + 120_000_000));

    // Landed past its max delay: voided, the position again with A's margin credited, most of the bond back.
    let late = OLive { daa: T0 as u64 + 200, ..obj.clone() };
    let shown = bound.shown();
    assert_eq!(st.void_rule_shown(late.daa, &shown), kpf_protocol::thin::VoidRule::LateBilateral, "its window the position's own dispute period, not Q");
    let (back, ender, credit) = st.void_split_shown(late.daa, &shown).expect("a split");
    assert_eq!((back, ender, credit), (82_500_000, 10_000_000, 27_500_000), "0.1 KAS to the ender, a quarter of 1.1 to A's margin");
    let f = w.coin(late.daa);
    let b = thb::stated_void_shown(&w.lib, &late, &shown, &w.script("KpfStmtVoid"), xk(&w.c), w.payer(&f)).expect("the void");
    w.ok("B's statement voided late", &b);
    let beyond = OLive { daa: T0 as u64 + 2 * (100 + 2 * Q as u64) , ..obj.clone() };
    assert_eq!(st.void_rule_shown(beyond.daa, &shown), kpf_protocol::thin::VoidRule::LateBeyond, "Q is not its window");
}

#[test]
fn state_183_fee_legs() {
    let w = world();
    let base = pos_m(&w, 10 * SC, 6 * KAS);
    let l = base.legs[0];
    let legs: Vec<XLeg> = (0..6).map(|i| XLeg { dir: 1 + (i % 2), ..l }).collect();
    let mut fees = vec![None; 6];
    fees[2] = Some(HoldingFee { fee: 1_000_000, from: 6_000 });
    let x = Bilateral { legs, fees, count: 6 + 2 * MARK, ..base.clone() };
    x.check().expect("six legs, the third with a fee");
    let s = Silent::of_bilateral(&x);
    assert_eq!(s.mask(), 0b100);
    // Ticks from 6,000 to t0 + Q, (870,500 - 6,000) / 864, 1,000: a day's fee of 10 units at 0.01, 0.1 KAS, A long pays.
    assert_eq!(s.gain(T0), Some(-10_000_000));
    let held = x.pot();
    let (obj, st, _) = stated(&w, &s, held, 1, 6, T0, "A's statement naming leg 6");
    assert_eq!(outs_of(&st.outs), vec![(1, xk(&w.a), 6 * KAS - 10_000_000), (1, xk(&w.b), 6 * KAS + 10_000_000)]);
    let a: Vec<i64> = x.legs.iter().map(|l| l.entry).collect();
    let (close, _, _) = x.leave(1, &a, T0 + Q, held).expect("A's close at the entries at t0 + Q");
    assert_eq!(close.outs, st.outs, "the close at the entries, its fee to t0 + Q");
    applied(&w, &obj, "A's statement on six legs");
}

fn token_leg(w: &W, side: i64) -> TokenLeg {
    TokenLeg { market: [0x71; 32], committee: w.market.committee_id, scale: SC, cap: 2 * KAS, amount: 5 * SC, side, h: 2_000, vault: [0x72; 32] }
}

#[test]
fn state_183_token() {
    let w = world();
    let x = pos_m(&w, 10 * SC, 6 * KAS);
    let t = TokenPosition::of(x, token_leg(&w, 1)).expect("a token position");
    let s = Silent::of_token(&t);
    let held = t.x.pot() + np::VAULT_VALUE;
    let (obj, st, _) = stated(&w, &s, held, 2, 1, T0, "B's statement on a token position");
    // The bond: 1.2 and a fifth of 5 units at the cap of 2 less 20 %: 8 x 0.2 = 1.6.
    assert_eq!(st.bond, 120_000_000 + 160_000_000);
    let o = outs_of(&st.outs);
    assert_eq!(&o[..2], &[(1, xk(&w.a), 6 * KAS), (1, xk(&w.b), 6 * KAS)]);
    assert_eq!((o[2].0, o[2].2), (2, np::VAULT_VALUE), "the vault note last");
    let (close, _, _) = t.close(1, &[P10], 2 * KAS, T0, held).expect("A's close at the entry");
    assert_eq!(close.outs, st.outs, "the close's outputs at the entry: every unit back");
    applied(&w, &obj, "B's statement on a token position");
}

fn p183o(w: &W, code: i64) -> OptionBilateral {
    let s = w.series(code);
    let (n, x) = (10 * SC, KAS / 2);
    let l = BilateralOrder { tpl: s.hash(), owner: xk(&w.a), direction: 1, left: n, price: x, margin: 520_000_000, tip: 0, counter_margin: 0, margin_cap: 1_500, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [1; 8] };
    let r = BilateralOrder { owner: xk(&w.b), direction: 2, margin: 10 * KAS, margin_cap: 0, seed: [2; 8], ..l };
    option_match(&s, &l, l.value(), &r, r.value(), n, x, [LANDED as i64; 2]).expect("the match").position
}

#[test]
fn state_183_options() {
    let w = world();
    let o = p183o(&w, CALL);
    assert_eq!((o.x.a_margin, o.x.b_margin, o.base), (20_000_000, 15 * KAS, 15 * KAS));
    let s = Silent::of_option(&o);
    let held = o.pot();
    let (obj, st, said) = stated(&w, &s, held, 1, 1, T0, "A's statement on P183-O");
    assert_eq!((st.bond, at8(&said, 16)), (300_000_000, 0), "the bond counts the base; no day asked before D");
    assert_eq!(outs_of(&st.outs), vec![(1, xk(&w.a), 520_000_000), (1, xk(&w.b), 10 * KAS)], "the premium of 5 back to A");
    let d = o.legs[0].day;
    let close = o.close(1, &[10 * KAS + KAS / 2], d, held).expect("A's close at K + x at D");
    assert_eq!(close.st.outs, st.outs, "the same as the close at K + x");
    applied(&w, &obj, "A's statement on P183-O");

    // Marked (review S3): entered again at 10.3, I = 3 below x n: A 0.2 + 2; at 10.8, I = 8 above it: nothing.
    for (e, a_paid) in [(1_030_000_000, 220_000_000), (1_080_000_000, 20_000_000)] {
        let m = OptionBilateral { legs: vec![Leg { entry: e, ..o.legs[0] }], ..o.clone() };
        let sm = Silent::of_option(&m);
        let (_, st, _) = stated(&w, &sm, held, 2, 1, T0, &format!("a call marked at {e}"));
        assert_eq!(st.outs.list()[0].value, a_paid, "a call marked at {e}");
    }
    // A put marked down to 9.6: I = 4, A has 1 of its premium back.
    let p = p183o(&w, PUT);
    let m = OptionBilateral { legs: vec![Leg { entry: 960_000_000, ..p.legs[0] }], ..p.clone() };
    let (_, st, _) = stated(&w, &Silent::of_option(&m), p.pot(), 1, 1, T0, "a put marked at 9.6");
    assert_eq!(st.outs.list()[0].value, 20_000_000 + KAS);

    // After D with no day note: "no day note of D", asked D; answered by D's note alone (below).
    let (_, st, said) = stated(&w, &s, held, 1, 1, d, "A's statement at D");
    assert_eq!(at8(&said, 16), d, "the day asked");
    assert_eq!(st.outs.list()[0].value, 520_000_000, "unwound at its day as before it");

    // O2 (review S2): a futures leg beside the call ended at D; naming the futures leg refused, naming the call taken.
    let fut = Leg::futures(o.legs[0].market, o.legs[0].committee, SC, 10 * SC, true, P10).with_limit(o.legs[0].price_max);
    let o2 = OptionBilateral { legs: vec![o.legs[0], fut], x: Bilateral { count: 2, ..o.x.clone() }, ..o.clone() };
    let s2 = Silent::of_option(&o2);
    assert!(s2.statement(1, 2, d, held).is_err(), "the futures leg named beside an ended option without its note");
    let said2 = [&said[..8], &2i64.to_le_bytes()[..], &0i64.to_le_bytes()[..], &s2.legs[1][..66], &said[90..]].concat();
    w.refused("the futures leg named beside an ended option, forged", &state_as(&w, &s2, held, &forge(&s2, 1, &said2, d, held), &said2));
    stated(&w, &s2, held, 1, 1, d, "O2: the ended call named");
    // Two ended calls of two days: refused naming either.
    let d2 = d + DAY_DAA;
    let o3 = OptionBilateral { legs: vec![o.legs[0], Leg { day: d2, ..o.legs[0] }], x: Bilateral { count: 2, ..o.x.clone() }, ..o.clone() };
    let s3 = Silent::of_option(&o3);
    assert!(s3.statement(1, 1, d2, held).is_err() && s3.statement(1, 2, d2, held).is_err());
    let said3 = s3.said(1, 1, d - 100).map(|v| [&v[..16], &d.to_le_bytes()[..], &v[24..]].concat()).expect("bytes");
    w.refused("ended legs of two days, forged", &state_as(&w, &s3, held, &forge(&s3, 1, &said3, d2, held), &said3));
}

// ---------------------------------------------------------------- the 249 form

/// `x` with side `side` (1, 2 or 3 for both) behind its reserve (ids 0x5a and 0x5b), its margin out of the position.
fn behind(x: &Bilateral, side: i64) -> (Either, i64) {
    let (sa, sb) = (if side & 1 == 1 { [0x5a; 32] } else { [0; 32] }, if side & 2 == 2 { [0x5b; 32] } else { [0; 32] });
    let e = Either { x: Bilateral { a_margin: if side & 1 == 1 { 0 } else { x.a_margin }, b_margin: if side & 2 == 2 { 0 } else { x.b_margin }, ..x.clone() }, sid_a: sa, sid_b: sb };
    e.check().expect("a position of 249 bytes");
    let held = e.x.a_margin + e.x.b_margin + BEHIND_LEAST * e.nb();
    (e, held)
}

#[test]
fn state_249_futures() {
    let w = world();
    let x = pos_m(&w, 10 * SC, 6 * KAS);
    for cell in [1, 2, 3] {
        let (e, held) = behind(&x, cell);
        let s = Silent::of_either(&e);
        assert_eq!(s.script(), "KpfBiStateNoPriceBehind");
        for side in [1, 2] {
            let (obj, st, _) = stated(&w, &s, held, side, 1, T0, &format!("cell {cell}, side {side}"));
            let (close, _, _) = e.ends_by(4, side, &[P10], T0, held).expect("the close at the entry");
            assert_eq!(close.outs, st.outs, "cell {cell}: the close's note and due at the entry");
            assert_eq!(st.bond, 100_000_000, "cell {cell}: twice the counter margin of 5 at 10 %, a margin behind being nothing");
            if cell == 3 && side == 1 {
                applied(&w, &obj, "both behind");
            }
        }
    }
    // Several legs behind, one with a fee B pays (short): B behind, A in the position paid its fee to t0 + Q, the
    // note of B's reserve asking it.
    let l = x.legs[0];
    let mut fees = vec![None; 2];
    fees[1] = Some(HoldingFee { fee: -1_000_000, from: 6_000 });
    let two = Bilateral { legs: vec![l, XLeg { dir: 1, ..l }], fees, count: 2 + 2 * MARK, ..x.clone() };
    let (e, held) = behind(&two, 2);
    let s = Silent::of_either(&e);
    assert_eq!((s.fam, s.mask()), (np::FAM_LEGS, 0b10));
    assert_eq!(s.gain(T0), Some(10_000_000), "a long with a fee below nothing is paid: A gains 0.1");
    let (obj, st, _) = stated(&w, &s, held, 2, 2, T0, "B's statement on two legs behind");
    let (close, _, _) = e.ends_by(4, 2, &[P10, P10], T0 + Q, held).expect("B's close at the entries at t0 + Q");
    assert_eq!(close.outs, st.outs, "the note asks A's gain of 0.1");
    // A's own statement: the note asks B's reserve, not A's own: its bond counts the ask where it is the greatest.
    let (_, sta, _) = stated(&w, &s, held, 1, 1, T0, "A's statement on two legs behind");
    assert_eq!(sta.outs, st.outs);
    applied(&w, &obj, "two legs behind");

    // A token leg of A, B behind.
    let (e, _) = behind(&x, 2);
    let t = TokenPosition::of_behind(e, token_leg(&w, 1)).expect("a token position of 249 bytes");
    let s = Silent::of_token(&t);
    let held = t.x.a_margin + BEHIND_LEAST + np::VAULT_VALUE;
    let (obj, st, _) = stated(&w, &s, held, 2, 2, T0, "B's statement on a token position behind, the token leg named");
    let (close, _, _) = t.close(2, &[P10], 2 * KAS, T0, held).expect("B's close at the entry");
    assert_eq!(close.outs, st.outs, "the note of the other legs' root, A's due, the vault note");
    applied(&w, &obj, "a token position behind");
}

/// A reserve of `owner`, opened under the registry's id with `held`, and the seed its id is of.
fn reserve_of(w: &W, owner: &Keypair, held: i64) -> (OLive<Reserve>, [u8; 32]) {
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(Hash::from_bytes(OID)), op: op(w.k()), daa: LANDED };
    let f = w.coin(LANDED);
    let (b, r) = eb::reserve_open_bilateral(&w.lib, &anchor, &w.script("KpfResOpenBilateral"), w.xterms(), w.market.committee_id, xk(owner), held, 1_000, w.payer(&f)).expect("an opening");
    let sg = w.ok("a reserve opened", &b);
    (find(w, &sg, &r.hash(), r, LANDED), kpf_protocol::thin_build::reserve_seed(&anchor))
}

#[test]
fn state_249_options() {
    let w = world();
    let s = w.series(CALL);
    let (n, x) = (10 * SC, KAS / 2);
    // O3a: A, the holder, behind its reserve; B the writer at 15.
    let (ra, _) = reserve_of(&w, &w.a, 50 * KAS);
    let l = EitherOrder { tpl: s.hash(), owner: xk(&w.a), sid: ra.s.sid, direction: 1, left: n, price: x, margin: 6 * KAS, tip: 0, counter_margin: 0, margin_cap: 1_500, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [1; 8] };
    let r = BilateralOrder { tpl: s.hash(), owner: xk(&w.b), direction: 2, left: n, price: x, margin: 10 * KAS, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [2; 8] };
    let f = w.coin(LANDED);
    let (b, m) = ob::option_match_behind_tx(&w.lib, &s, &live(&w, l, 6 * KAS), &live(&w, r, 10 * KAS), &w.script("KpfOrderMatchBehindOption"), n, x, w.payer(&f)).expect("the match");
    w.ok("P249-O matched", &b);
    let o = m.position.clone();
    let sp = Silent::of_option(&o);
    assert_eq!(sp.script(), "KpfBiStateNoPriceOptionBehind");
    let (obj, st, _) = stated(&w, &sp, o.holds(), 1, 1, T0, "A's statement on P249-O");
    let z = [0u8; 32];
    let note = blake2b(&[&[0x08][..], &12i64.to_le_bytes(), &[0x20], &o.sid_a, &[0x08], &33i64.to_le_bytes(), &[0x20], &z, &[0x08], &0i64.to_le_bytes(), &[0x20], &z, &[0x20], &z, &[0x08], &0i64.to_le_bytes()].concat());
    assert_eq!(outs_of(&st.outs), vec![(0, note, BEHIND_LEAST + 5 * KAS), (1, xk(&w.b), 10 * KAS)], "O3a: the note of no legs brings the premium into A's reserve");
    let d = o.legs[0].day;
    let close = o.close(1, &[10 * KAS + KAS / 2], d, o.holds()).expect("A's close at K + x");
    assert_eq!(close.st.outs, st.outs, "O3a: the close at K + x");
    applied(&w, &obj, "P249-O");

    // O3b: B, the writer, behind its reserve; A the holder at 0.2. The note asks the premium of 5 for A's key, and the
    // payer pays it out of the call's floor.
    let (rb0, seed) = reserve_of(&w, &w.b, 50 * KAS);
    let l = EitherOrder { tpl: s.hash(), owner: xk(&w.a), sid: [0; 32], direction: 21, left: n, price: x, margin: 52 * KAS / 10, tip: 0, counter_margin: 0, margin_cap: 1_500, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [1; 8] };
    let wo = EitherOrder { tpl: s.hash(), owner: xk(&w.b), sid: rb0.s.sid, direction: 2, left: n, price: x, margin: BEHIND_LEAST, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: LANDED as i64 + 1_200, fee: 0, first: 0, seed: [2; 8] };
    let f = w.coin(LANDED);
    let wr = ob::Writer { reserve: &rb0, seed, row: 0, take: &w.script("KpfResTakeOption") };
    let (b, m) = ob::option_match_written_tx(&w.lib, &s, &live(&w, l, 52 * KAS / 10), &live(&w, wo, BEHIND_LEAST), &w.script("KpfOrderMatchBehindOption"), &wr, n, x, w.payer(&f)).expect("the writer's match");
    let sg = w.ok("P249-W matched", &b);
    let rb = find(&w, &sg, &m.reserve.hash(), m.reserve, LANDED);
    let o = m.position.clone();
    let sp = Silent::of_option(&o);
    let held = o.holds();
    let (obj, st, _) = stated(&w, &sp, held, 1, 1, T0, "A's statement on P249-W");
    let note = obh::written_note(&o, 5 * KAS);
    assert_eq!(outs_of(&st.outs), vec![(0, note.hash(), BEHIND_LEAST), (1, xk(&w.a), KAS / 5)], "O3b: the note asks the premium, A paid its margin");
    assert_eq!(st.bond, 315_000_000, "twice the base of 15.75 at 10 %: the ask of 5 below it");
    let close = obh::close_by(&o, 1, 10 * KAS + KAS / 2, o.legs[0].day, held, xk(&w.a), Some(&rb.s)).expect("A's close at K + x");
    assert_eq!(close.st.outs, st.outs, "O3b: the close at K + x");
    // B's own statement: the note asks its own reserve, so its bond counts no ask.
    let (_, stb, _) = stated(&w, &sp, held, 2, 1, T0, "B's statement on P249-W");
    assert_eq!((stb.outs.clone(), stb.bond), (st.outs.clone(), 315_000_000));
    let sg = applied(&w, &obj, "P249-W");
    let nl = find(&w, &sg, &note.hash(), note, T0 as u64 + 20 + Q as u64);
    let f = w.coin(nl.daa + 10);
    let (b, a) = ob::apply_written_tx(&w.lib, &rb, &nl, &o.legs[0], &w.script("KpfResApplyLeftOptionBilateral"), w.payer(&f)).expect("the note applied");
    assert_eq!((a.paid, a.to_key, a.claim.is_none()), (5 * KAS, 5 * KAS, true), "the premium of 5 back to A out of B's reserve");
    let sg = w.ok("O3b's note applied to the writer's reserve", &b);
    assert_eq!(paid_to(&sg, &xk(&w.a)), 5 * KAS);
    // A marked call (entered again at 10.2, I = 2): the note asks 3.
    let mk = OptionBilateral { legs: vec![Leg { entry: 1_020_000_000, ..o.legs[0] }], ..o.clone() };
    let (_, stm, _) = stated(&w, &Silent::of_option(&mk), held, 1, 1, T0, "A's statement on a marked P249-W");
    assert_eq!(stm.outs.list()[0].to, obh::written_note(&mk, 3 * KAS).hash(), "the premium less what A's mark took");
}

// ---------------------------------------------------------------- refusals

#[test]
fn state_refused() {
    let w = world();
    let x = pos_m(&w, 10 * SC, 6 * KAS);
    let s = Silent::of_bilateral(&x);
    let held = x.pot();
    let said = s.said(2, 1, T0).expect("said");
    let honest = forge(&s, 2, &said, T0, held);
    w.ok("the honest forgery", &state_as(&w, &s, held, &honest, &said));
    // A stranger's key; A's key stating for B.
    let stranger = Statement { stater_key: xk(&w.c), ..honest };
    w.refused("a stranger states", &state_as(&w, &s, held, &stranger, &said));
    let mut sa = said.clone();
    sa[..8].copy_from_slice(&1i64.to_le_bytes());
    let wrong_side = Statement { arg: blake2b(&sa), ..honest };
    w.refused("B's key for side a", &state_as(&w, &s, held, &wrong_side, &sa));
    // Before B's cooldown.
    let cooled = Bilateral { b_cooldown: T0 + 101, ..x.clone() };
    let sc = Silent::of_bilateral(&cooled);
    assert!(sc.statement(2, 1, T0, held).is_err());
    w.refused("before the stater's cooldown", &state_as(&w, &sc, held, &forge(&sc, 2, &said, T0, held), &said));
    // Off the grid; a lock time before t0.
    let off = forge(&s, 2, &said, T0 + 50, held);
    w.refused("t0 off the grid", &state_as(&w, &s, held, &off, &said));
    let mut early = state_as(&w, &s, held, &honest, &said);
    early.tx.lock_time = T0 as u64 - 1;
    w.refused("a lock time before t0", &early);
    // Leg k past the count; said not leg k's market; the day asked not nothing.
    for (at, v, what) in [(8usize, 2i64, "leg 2 of one"), (16, T0, "a day asked of a futures leg")] {
        let mut sd = said.clone();
        sd[at..at + 8].copy_from_slice(&v.to_le_bytes());
        w.refused(what, &state_as(&w, &s, held, &forge(&s, 2, &sd, T0, held), &sd));
    }
    let mut sd = said.clone();
    sd[30] ^= 1;
    w.refused("said not leg k's market", &state_as(&w, &s, held, &forge(&s, 2, &sd, T0, held), &sd));
    sd = said.clone();
    sd[100] ^= 1;
    w.refused("said not the other side's key", &state_as(&w, &s, held, &forge(&s, 2, &sd, T0, held), &sd));
    // A leg not folded to the root; a family or a base not the position's: the object is the position's.
    let shown = [
        (Silent { legs: vec![{ let mut l = s.legs[0].clone(); l[110] ^= 1; l }], ..s.clone() }, "a leg not folded to the root"),
        (Silent { fam: np::FAM_OPTIONS, ..s.clone() }, "the family of options"),
        (Silent { base: 1, ..s.clone() }, "a base on futures"),
    ];
    for (o, what) in shown {
        let b = state_as(&w, &o, held, &honest, &said);
        w.refused(what, &set_object(&w, &b, 0, &s.hash()));
    }
    // An output, a bond, a period a sompi or a DAA off.
    let mut l = honest.outs.list().to_vec();
    l[0].value -= 1;
    let short = Statement { outs: Outs::of(&l).expect("entries"), ..honest };
    w.refused("an output a sompi short", &state_as(&w, &s, held, &short, &said));
    w.refused("a bond a sompi less", &state_as(&w, &s, held, &Statement { bond: honest.bond - 1, ..honest }, &said));
    w.refused("a period of the position's dispute period, not Q", &state_as(&w, &s, held, &Statement { dispute_period: 600, ..honest }, &said));
    w.refused("the position bound without the stater's time", &state_as(&w, &s, held, &Statement { position: s.hash(), ..honest }, &said));
}

// ---------------------------------------------------------------- answers

#[test]
fn answer_by_citation() {
    let w = world();
    let x = pos_m(&w, 10 * SC, 6 * KAS);
    let s = Silent::of_bilateral(&x);
    let held = x.pot();
    let mkt = w.market.id();
    for (t, how) in [(T0, Ending::False), (T0 + 1_800, Ending::False), (T0 + 1_900, Ending::Ended)] {
        let (obj, st, said) = stated(&w, &s, held, 2, 1, T0, &format!("B's statement answered at {t}"));
        let c = w.cited(mkt, t, P10);
        let f = w.coin(t as u64);
        let (b, h) = np::no_price_answer(&w.lib, &obj, &said, &w.script("KpfBiAnswerNoPrice"), NoPriceSource::Cite(&w.script("KpfPriceCite"), &c), xk(&w.c), w.payer(&f)).expect("the answer");
        assert_eq!(h, how, "a citation of {t}");
        let sg = w.ok(&format!("answered by a citation of {t}"), &b);
        // (Decision 185: a reader counts the committee's answers from the answer's own arguments.)
        assert_eq!(np::answered_in(&sg.tx).iter().map(|x| (x.t0, x.said.clone(), x.day, x.statement)).collect::<Vec<_>>(), vec![(T0, said.clone(), 0, obj.op)], "the answer read from its transaction: a citation");
        assert!(sg.tx.outputs.iter().any(|o| o.script_public_key == hash_spk(&w.lib, &st.position) && o.value as i64 == held), "the position again, its stater's time written");
        let (to_c, to_other) = if how == Ending::False { (st.bond / 2, st.bond - st.bond / 2) } else { (np::ENDER_PAY, st.bond - np::ENDER_PAY) };
        assert_eq!(paid_to(&sg, &xk(&w.c)), to_c);
        assert_eq!(paid_to(&sg, &if how == Ending::False { xk(&w.a) } else { xk(&w.b) }), to_other);
        // The other split, forged: refused.
        let other = if how == Ending::False { Ending::Ended } else { Ending::False };
        let f = w.coin(t as u64);
        let bad = np::no_price_answer_as(&w.lib, &obj, &said, &w.script("KpfBiAnswerNoPrice"), NoPriceSource::Cite(&w.script("KpfPriceCite"), &c), xk(&w.c), other, w.payer(&f)).expect("built");
        w.refused(&format!("a citation of {t} paid as the other ending"), &bad);
        // A sompi short to whoever answers.
        let mut short = b.clone();
        let i = short.tx.outputs.iter().rposition(|o| o.script_public_key == p2pk_spk(&xk(&w.c))).expect("the answerer's pay");
        short.tx.outputs[i].value -= 1;
        w.refused(&format!("a citation of {t}: the answerer's pay a sompi short"), &short);
    }
    // Answered by whoever funds it: its pay is the funder's change, the last output, no output of 0.1 KAS of its own.
    let (obj, st, said) = stated(&w, &s, held, 2, 1, T0, "B's statement answered by its funder");
    let c = w.cited(mkt, T0 + 1_900, P10);
    let f = w.coin(T0 as u64);
    let (b, _) = np::no_price_answer(&w.lib, &obj, &said, &w.script("KpfBiAnswerNoPrice"), NoPriceSource::Cite(&w.script("KpfPriceCite"), &c), xk(&w.f), w.payer(&f)).expect("the answer");
    let sg = w.ok("answered by its funder, its pay folded into its change", &b);
    let last = sg.tx.outputs.last().expect("outputs");
    assert!(last.script_public_key == p2pk_spk(&xk(&w.f)) && last.value as i64 >= np::ENDER_PAY, "the change last");
    assert_eq!(paid_to(&sg, &xk(&w.b)), st.bond - np::ENDER_PAY);
    assert!(sg.mass.storage < 100_000, "no output of 0.1 KAS");
    let (obj, _, said) = stated(&w, &s, held, 2, 1, T0, "B's statement, answered wrongly");
    let before = w.cited(mkt, T0 - 100, P10);
    let f = w.coin(T0 as u64);
    assert!(np::no_price_answer(&w.lib, &obj, &said, &w.script("KpfBiAnswerNoPrice"), NoPriceSource::Cite(&w.script("KpfPriceCite"), &before), xk(&w.c), w.payer(&f)).is_err());
    let b = np::no_price_answer_as(&w.lib, &obj, &said, &w.script("KpfBiAnswerNoPrice"), NoPriceSource::Cite(&w.script("KpfPriceCite"), &before), xk(&w.c), Ending::False, w.payer(&f)).expect("built");
    w.refused("a citation of a time before t0", &b);
    let elsewhere = w.cited([0x77; 32], T0, P10);
    let f = w.coin(T0 as u64);
    let b = np::no_price_answer_as(&w.lib, &obj, &said, &w.script("KpfBiAnswerNoPrice"), NoPriceSource::Cite(&w.script("KpfPriceCite"), &elsewhere), xk(&w.c), Ending::False, w.payer(&f)).expect("built");
    w.refused("a citation of another market", &b);

    // The token leg named (review S4): answered by its own market's citation, not by the futures market's.
    let t = TokenPosition::of(x.clone(), token_leg(&w, 1)).expect("a token position");
    let st_ = Silent::of_token(&t);
    let (obj, _, said) = stated(&w, &st_, t.x.pot() + np::VAULT_VALUE, 2, 2, T0, "B names the token leg");
    let futures = w.cited(mkt, T0, P10);
    let f = w.coin(T0 as u64);
    assert!(np::no_price_answer(&w.lib, &obj, &said, &w.script("KpfBiAnswerNoPrice"), NoPriceSource::Cite(&w.script("KpfPriceCite"), &futures), xk(&w.c), w.payer(&f)).is_err());
    let b = np::no_price_answer_as(&w.lib, &obj, &said, &w.script("KpfBiAnswerNoPrice"), NoPriceSource::Cite(&w.script("KpfPriceCite"), &futures), xk(&w.c), Ending::False, w.payer(&f)).expect("built");
    w.refused("the token leg answered by the futures market", &b);
    let own = w.cited([0x71; 32], T0, KAS);
    let f = w.coin(T0 as u64);
    let (b, h) = np::no_price_answer(&w.lib, &obj, &said, &w.script("KpfBiAnswerNoPrice"), NoPriceSource::Cite(&w.script("KpfPriceCite"), &own), xk(&w.c), w.payer(&f)).expect("the answer");
    assert_eq!(h, Ending::False);
    w.ok("the token leg answered by its own market's citation", &b);
}

#[test]
fn answer_by_day_note() {
    let w = world();
    let o = p183o(&w, CALL);
    let s = Silent::of_option(&o);
    let held = o.pot();
    let d = o.legs[0].day;
    let mkt = o.legs[0].market;
    // No price since t0 (before D): a day note of D, later than t0 + 1,800: the silence ended.
    let (obj, st, said) = stated(&w, &s, held, 2, 1, T0, "B's statement before D");
    let dn = w.day_note(mkt, d, 11 * KAS);
    let f = w.coin(d as u64);
    let (b, h) = np::no_price_answer(&w.lib, &obj, &said, &w.script("KpfBiAnswerNoPrice"), NoPriceSource::Day(&dn), xk(&w.c), w.payer(&f)).expect("the answer");
    assert_eq!(h, Ending::Ended);
    let sg = w.ok("answered by D's day note, later than t0 + 1,800", &b);
    assert_eq!((paid_to(&sg, &xk(&w.c)), paid_to(&sg, &xk(&w.b))), (np::ENDER_PAY, st.bond - np::ENDER_PAY));
    // "No day note of D", stated at D + 36,000: D's note alone answers it. The note landed after the statement: the bond
    // back less 0.1 KAS.
    let t1 = d + 36_000;
    let dn = OLive { daa: t1 as u64 + 700, ..dn };
    let (obj, st, said) = stated(&w, &s, held, 1, 1, t1, "A's no day note of D");
    let f = w.coin(t1 as u64);
    let (b, h) = np::no_price_answer(&w.lib, &obj, &said, &w.script("KpfBiAnswerNoPrice"), NoPriceSource::Day(&dn), xk(&w.c), w.payer(&f)).expect("the answer");
    assert_eq!(h, Ending::Ended);
    let sg = w.ok("no day note of D answered by D's note", &b);
    assert_eq!(paid_to(&sg, &xk(&w.a)), st.bond - np::ENDER_PAY);
    assert_eq!(np::answered_in(&sg.tx).iter().map(|x| (x.t0, x.said.clone(), x.day, x.statement)).collect::<Vec<_>>(), vec![(t1, said.clone(), d, obj.op)], "the answer read from its transaction: D's day note (decision 185)");
    assert_eq!(np::stated_in(&sg.tx), vec![], "an answer states nothing");
    let f = w.coin(t1 as u64);
    let b = np::no_price_answer_as(&w.lib, &obj, &said, &w.script("KpfBiAnswerNoPrice"), NoPriceSource::Day(&dn), xk(&w.c), Ending::False, w.payer(&f)).expect("built");
    w.refused("D's note paid as a false statement", &b);
    // Decision 367 of docs/DESIGN-STAKE-CAP.md: a note its stater could have seen, landed 600 DAA or more before t0, shows
    // the statement false; one 599 before, or in any DAA after, does not, however late the statement itself landed.
    for (landed, how) in [(d, Ending::False), (t1 - 601, Ending::False), (t1 - 600, Ending::False), (t1 - 599, Ending::Ended), (t1, Ending::Ended), (t1 + 5, Ending::Ended)] {
        for late in [0u64, 5_000] {
            let note = OLive { daa: landed as u64, ..dn.clone() };
            let o = OLive { daa: obj.daa + late, ..obj.clone() };
            let f = w.coin(t1 as u64);
            let (b, h) = np::no_price_answer(&w.lib, &o, &said, &w.script("KpfBiAnswerNoPrice"), NoPriceSource::Day(&note), xk(&w.c), w.payer(&f)).expect("the answer");
            assert_eq!(h, how, "a note landed at t0 {:+}", landed - t1);
            let sg = w.ok("the day note's answer", &b);
            let (pay, rest) = if how == Ending::False { (st.bond / 2, 0) } else { (np::ENDER_PAY, st.bond - np::ENDER_PAY) };
            assert_eq!((paid_to(&sg, &xk(&w.c)), paid_to(&sg, &xk(&w.a))), (pay, rest));
            let other = if how == Ending::False { Ending::Ended } else { Ending::False };
            let b = np::no_price_answer_as(&w.lib, &o, &said, &w.script("KpfBiAnswerNoPrice"), NoPriceSource::Day(&note), xk(&w.c), other, w.payer(&f)).expect("built");
            w.refused("the note paid the other way", &b);
        }
    }
    let later = w.day_note(mkt, t1 + 864_000 - 36_000, 11 * KAS);
    assert!(np::no_price_answer(&w.lib, &obj, &said, &w.script("KpfBiAnswerNoPrice"), NoPriceSource::Day(&later), xk(&w.c), w.payer(&f)).is_err());
    let b = np::no_price_answer_as(&w.lib, &obj, &said, &w.script("KpfBiAnswerNoPrice"), NoPriceSource::Day(&later), xk(&w.c), Ending::Ended, w.payer(&f)).expect("built");
    w.refused("no day note of D answered by another day's note", &b);
    let c = w.cited(mkt, T0, 11 * KAS);
    let b = np::no_price_answer_as(&w.lib, &obj, &said, &w.script("KpfBiAnswerNoPrice"), NoPriceSource::Cite(&w.script("KpfPriceCite"), &c), xk(&w.c), Ending::Ended, w.payer(&f)).expect("built");
    w.refused("no day note of D answered by a citation", &b);
    // A day note of a day before t0 answers no statement of no price since t0.
    let (obj, _, said) = stated(&w, &s, held, 2, 1, d - 36_000 + 100, "B's statement an hour before D");
    let early = w.day_note(mkt, d - 864_000, 11 * KAS);
    let f = w.coin(d as u64);
    let b = np::no_price_answer_as(&w.lib, &obj, &said, &w.script("KpfBiAnswerNoPrice"), NoPriceSource::Day(&early), xk(&w.c), Ending::Ended, w.payer(&f)).expect("built");
    w.refused("a day note of a day before t0", &b);
}

#[test]
fn race_and_replay() {
    let w = world();
    let x = pos_m(&w, 10 * SC, 6 * KAS);
    let s = Silent::of_bilateral(&x);
    let held = x.pot();
    let (obj, _, said) = stated(&w, &s, held, 2, 1, T0, "B's statement");
    // From Q both the answer and the fallback close stand: the first to land holds (both spend the one object).
    let c = w.cited(w.market.id(), T0 + 2_000, P10);
    let f = w.coin(T0 as u64 + Q as u64);
    let (b, _) = np::no_price_answer(&w.lib, &obj, &said, &w.script("KpfBiAnswerNoPrice"), NoPriceSource::Cite(&w.script("KpfPriceCite"), &c), xk(&w.c), w.payer(&f)).expect("the answer");
    let ans = w.ok("an answer after Q", &b);
    let app = applied(&w, &obj, "the fallback close after Q");
    assert_eq!(ans.tx.inputs[0].previous_outpoint, app.tx.inputs[0].previous_outpoint, "the two spend the one statement");
    // Another position's statement: what one says does not open the other's object.
    let y = pos_m(&w, 12 * SC, 7 * KAS);
    let sy = Silent::of_bilateral(&y);
    let (objy, _, _) = stated(&w, &sy, y.pot(), 2, 1, T0, "another position's statement");
    let c = w.cited(w.market.id(), T0, P10);
    let f = w.coin(T0 as u64);
    let b = np::no_price_answer_as(&w.lib, &obj, &said, &w.script("KpfBiAnswerNoPrice"), NoPriceSource::Cite(&w.script("KpfPriceCite"), &c), xk(&w.c), Ending::False, w.payer(&f)).expect("built");
    w.refused("an answer of one position's statement on another's object", &set_object(&w, &b, 0, &objy.s.hash()));
}

/// The time a member posts for a statement of no price (review S1, decision 158; review A24D-4, decision 443): t0 within
/// 1,800 DAA of now, else the newest multiple of 1,800 it keeps, which every member takes, past an hour of 9,000, else the
/// newest grid time it keeps; D for "no day note of D"; nothing where it keeps nothing. Sparing: one time for every
/// statement of the same 1,800 DAA.
#[test]
fn members_post_time() {
    let kept = |ts: &'static [i64]| move |t: i64| ts.contains(&t);
    let all = |_: i64| true;
    assert_eq!(np::post_time(6_500, 0, 7_000, false, &kept(&[6_500, 6_900])), Some(6_500), "t0 within 1,800: its own");
    assert_eq!(np::post_time(6_500, 0, 8_400, false, &kept(&[6_500, 8_300])), Some(8_300), "t0 past 1,800, no multiple kept: the newest kept");
    assert_eq!(np::post_time(6_500, 0, 9_000, false, &kept(&[6_000])), None, "none kept at or after t0");
    assert_eq!(np::post_time(900_000, 864_000, 900_100, false, &kept(&[864_000])), Some(864_000), "D's for no day note of D");
    assert_eq!(np::post_time(900_000, 864_000, 900_100, false, &kept(&[900_000])), None, "only D's for no day note of D");
    // Every member's round of the same three minutes gives one time, however many grid times pass.
    for now in [9_000, 9_150, 9_990, 10_799] {
        assert_eq!(np::post_time(6_500, 0, now, false, &all), Some(9_000), "at {now}");
    }
    assert_eq!(np::post_time(6_500, 0, 10_800, false, &all), Some(10_800));
    // Past an hour, one in fifteen minutes.
    assert_eq!(np::post_time(6_500, 0, 53_999, false, &all), Some(45_000));
    assert_eq!(np::post_time(6_500, 0, 54_000, false, &all), Some(54_000));
    // Over a day of a statement nobody can answer: about a hundred times, not 8,640.
    let times: std::collections::BTreeSet<i64> = (6_510..6_510 + 864_000).step_by(100).filter_map(|now| np::post_time(6_500, 0, now, false, &all)).collect();
    assert_eq!(times.len(), 113, "the times one statement asks in Q");
    // Sparing: the statements of one stretch of 1,800 DAA share one time, which is within P_PRICE of each.
    for t0 in (7_300..=9_000).step_by(100) {
        assert_eq!(np::post_time(t0, 0, 9_010, true, &kept(&[7_300, 8_000, 9_000])), Some(9_000), "t0 {t0}");
    }
    assert_eq!(np::post_time(7_300, 0, 8_990, true, &kept(&[7_300, 8_000])), None, "before that time, none");
}

#[test]
fn sizes_and_masses() {
    let w = world();
    let names = tb::bilateral_lib_names();
    assert_eq!(names.len(), 132);
    assert!(kpf_protocol::silence_artifacts::SILENCE.iter().all(|n| names.contains(n)), "a library of the live forms holds them");
    let len = |n: &str| kpf_protocol::split::most_len(n);
    let sizes: Vec<(&str, usize)> = ["KpfBiStateNoPriceOne", "KpfBiStateNoPriceLegs", "KpfBiStateNoPriceOneBehind", "KpfBiStateNoPriceLegsBehind", "KpfBiStateNoPriceOptionBehind", "KpfBiAnswerNoPrice"].iter().map(|n| (*n, len(n))).collect();
    println!("the four's bytes: {sizes:?}; KpfStmtVoid {}", len("KpfStmtVoid"));
    assert_eq!(sizes, vec![("KpfBiStateNoPriceOne", 1_699), ("KpfBiStateNoPriceLegs", 4_085), ("KpfBiStateNoPriceOneBehind", 1_833), ("KpfBiStateNoPriceLegsBehind", 3_244), ("KpfBiStateNoPriceOptionBehind", 1_264), ("KpfBiAnswerNoPrice", 1_058)]);
    assert_eq!(len("KpfStmtVoid"), 1_127);
    assert_eq!(tb::bilateral_lib_copy_least(1), 13 * KAS as u64);
    // The typical transactions, each within the standard compute mass (`ok` holds them to it).
    let x = pos_m(&w, 10 * SC, 6 * KAS);
    let s = Silent::of_bilateral(&x);
    let (obj, _, said) = stated(&w, &s, x.pot(), 2, 1, T0, "a statement of no price, 183, one leg");
    let c = w.cited(w.market.id(), T0, P10);
    let f = w.coin(T0 as u64);
    let (b, _) = np::no_price_answer(&w.lib, &obj, &said, &w.script("KpfBiAnswerNoPrice"), NoPriceSource::Cite(&w.script("KpfPriceCite"), &c), xk(&w.c), w.payer(&f)).expect("the answer");
    w.ok("its answer by a citation", &b);
    applied(&w, &obj, "its fallback close");
}
