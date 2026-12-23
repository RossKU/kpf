//! docs/DESIGN-STAKE-CAP.md, the committee's side, at the engine: the committee whose slash that empties a member
//! writes the committee's record of it (`KpfCommitteeStruck`, `KpfExitStruck`, its own `KpfCharge`: decisions 204,
//! 207, 226 to 228), and the record voiding what a lie decided (10.4 (1), (2), (6) and (7)). Every transaction is the
//! builders', signed and run in the rusty-kaspa engine; a forgery is the same with one rule broken.
//!
//! - `a_lie_is_frozen_struck_and_voided` (10.4 (1)): three of four members of the new committee sign a false price; a
//!   side of a position of 183 bytes and one of 249 (one side behind its reserve) state a close at it; the other sides
//!   dispute its price, answered RIGHT with the false note; both freeze; a charge of a liar refuted with NO at the
//!   member's stake; the slash empties it and writes the record; the voids give each position back, the stater its
//!   bond, the kept bond to the side the statement was against, F to who froze it; no reserve is touched.
//! - `the_shield_is_frozen_and_voided_the_same` (10.4 (2)): the statement stands again with no price answered (its
//!   stater disputes its own end and answers it RIGHT), is frozen and voided by the same record.
//! - `a_partial_slash_writes_no_record` (10.4 (6)): a slash that takes a part writes none, and one added is refused; a
//!   slash that empties and leaves the record out, or writes another window, less than 1 KAS or under no id, refused;
//!   an exit emptied writes it as the one output of the id, its window ending at the landing; the day committee's slash
//!   writes none.
//! - `decision_261_the_window_ends_where_the_members_signature_counts_no_more` (live run 59, finding 5): a member's
//!   record ends at the end of the epoch tables of its committee's last roll before the slash, the last time its
//!   signature counts: a roll between the verdict and the slash carries it an epoch on, and the window with it; the
//!   window of the decided charge's landing and an epoch, refused. Before: the landing and an epoch, whatever the rolls.
//! - `s8_no_reader_of_the_committees_id_takes_the_record` (10.4 (7)): `KpfCharge.settle` beside the record in place of
//!   the committee, the committee's roll and an exit's withdrawal beside a record, and a price note written from the
//!   record in place of an epoch table: refused. The record's copy.
//! - docs/DESIGN-PQ.md 2.3, the ways past the record on the scripts as built, each run: `a_liar_that_forfeits_itself_...`
//!   and `a_charged_liar_that_forfeits_itself_...` (the first way), `two_refuted_charges_...` (the second),
//!   `a_charge_of_the_liars_own_...` (the third, and nine charges that keep a slash from being shown),
//!   `a_liar_that_contests_first_...` (the fourth), `a_record_of_a_time_before_the_join_is_bought` (its price); and three
//!   found while its fix was attacked: `a_member_emptied_before_the_lie_...`, `a_stake_topped_up_after_the_lie_...`,
//!   `a_window_cut_to_thirty_days_misses_a_lie_of_an_old_day`.
//! - `the_struck_family_is_pinned`: the manifest and `SHA256SUMS`, and every object decoding to its family.

#![allow(dead_code)]

use std::cell::RefCell;

use kaspa_consensus_core::tx::{CovenantBinding, TransactionId, TransactionInput, TransactionOutpoint, TransactionOutput, UtxoEntry};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_build::{self as tb, bilateral_lib_genesis, bilateral_lib_scripts};
use kpf_protocol::cite;
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::*;
use kpf_protocol::committee_build::{self as cb, CObj, CWhich, Settled, Staked, COMMITTEE_CARRIER};
use kpf_protocol::cross::{XTerms, SIDE_A};
use kpf_protocol::either::*;
use kpf_protocol::either_build::{self as eb, Behind};
use kpf_protocol::hold::{self, Frozen, Struck, VoidShown, RECORD_VALUE, W_MAX};
use kpf_protocol::judge::{JudgeMarket, JudgeParams, Js};
use kpf_protocol::options::exit_daa;
use kpf_protocol::oracle_build::{OBuilt, OLive, OPlan, OSigned, OWhich};
use kpf_protocol::reserve::Reserve;
use kpf_protocol::state::{LONG, SHORT};
use kpf_protocol::thin::{Statement, KIND_POSITION_CLOSE};
use kpf_protocol::thin_build::{self as thb, Anchor, Cited, LibScript, Payer, ANSWER_PAY};
use kpf_protocol::tx::{p2pk_spk, p2sh_spk, KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

mod stack;

const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
const P10: i64 = 1_000_000_000;
/// The lie: 11.5 KAS where the feed says 10.
const LIE: i64 = 1_150_000_000;
const CID: [u8; 32] = [0x5c; 32];
const OID: [u8; 32] = [0x52; 32];
const E: i64 = 3_000;
const T0: i64 = 6_500;
const LANDED: u64 = 6_510;
const DISPUTED: u64 = 6_520;
const ANSWERED: u64 = 6_600;
const CHARGED: u64 = 6_700;
const DECIDED: u64 = 6_900;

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
fn judge() -> JudgeMarket {
    JudgeMarket { id: [0x6a; 32], p: JudgeParams { mu_bps: 12_500, age: 200, unbond: 200, round: 100, burn_bps: 1_000, min_stake: 20 * KAS } }
}
/// The new committee's parameters: the testnet's, its exit thirty days and two epochs, its charges of 5 KAS judged by
/// stakes of 20 KAS aged 200 DAA in rounds of 100.
fn struck_params() -> CommitteeParams {
    let t = CommitteeParams::testnet();
    CommitteeParams { exit: exit_daa(t.epoch), charge: ChargeParams { judge: judge(), bond: 5 * KAS, daa: 300, days: true, struck: true }, ..t }
}

struct W {
    a: Keypair,
    b: Keypair,
    c: Keypair,
    f: Keypair,
    j: Keypair,
    members: [Keypair; 4],
    keys: KeySet,
    lib: [u8; 32],
    scripts: Vec<LibScript>,
    market: CMarket,
    chain: RefCell<Vec<(Hash, Hash)>>,
    n: RefCell<u32>,
    sizes: RefCell<Vec<(String, u64, u64, u64)>>,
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
        self.scripts.iter().find(|s| s.s == name).cloned().unwrap_or_else(|| panic!("{name}"))
    }
    fn tpl(&self) -> BilateralTerms {
        BilateralTerms { t: terms(), market: self.market.id(), committee: self.market.committee_id, scale: SC, price_max: self.market.p.price_max, dispute_period: 600, bond_bps: 1_000 }
    }
    fn who_of(&self, key: &[u8; 32]) -> &Keypair {
        [&self.a, &self.b, &self.c, &self.f, &self.j].into_iter().find(|k| xk(k) == *key).expect("a key of the world")
    }
    fn ok(&self, what: &str, b: &OBuilt) -> OSigned {
        let sg = b.sign(&self.keys).unwrap_or_else(|e| panic!("{what}: the builder: {e}"));
        let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
        assert!(v.is_ok(), "{what}: refused at {:?}: {:?}", (0..sg.tx.inputs.len()).filter(|i| !v.input_ok(*i)).collect::<Vec<_>>(), v.errors());
        // (The deepest stack of the new committee's scripts and of the hold, of the engine's 244.)
        for (i, l) in sg.input_labels.iter().enumerate() {
            if ["committee", "exit", "charge", "the record"].contains(&l.as_str()) || l.starts_with("KpfStmtHold") {
                let (_, d) = stack::deepest_at(&sg, i);
                assert!(d <= 230, "{what}: {l} held {d} items of the stack");
                self.sizes.borrow_mut().push((format!("{what}, the stack of {l}"), d as u64, 0, 0));
            }
        }
        self.sizes.borrow_mut().push((what.to_string(), sg.mass.size, sg.mass.compute, sg.mass.storage));
        sg
    }
    fn refused(&self, what: &str, b: &OBuilt) {
        let sg = b.sign(&self.keys).unwrap_or_else(|e| panic!("{what}: the builder: {e}"));
        assert!(!kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok(), "{what}: ACCEPTED");
    }
    /// Refused by input `bad`'s script while input `good`'s holds.
    fn refused_by(&self, what: &str, b: &OBuilt, bad: usize, good: usize) {
        let sg = b.sign(&self.keys).unwrap_or_else(|e| panic!("{what}: the builder: {e}"));
        let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
        assert!(!v.input_ok(bad), "{what}: input {bad} ACCEPTED");
        assert!(v.input_ok(good), "{what}: input {good} refused too");
    }
    /// Refused by input `i`'s script.
    fn refused_at(&self, what: &str, b: &OBuilt, i: usize) {
        let sg = b.sign(&self.keys).unwrap_or_else(|e| panic!("{what}: the builder: {e}"));
        let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
        assert!(!v.is_ok(), "{what}: ACCEPTED");
        assert!(!v.input_ok(i), "{what}: refused, but not by input {i}");
    }
}

fn world() -> W {
    let (a, b, c, f, j) = (kp(1), kp(2), kp(3), kp(9), kp(78));
    let members = [kp(101), kp(102), kp(103), kp(104)];
    let mut keys = KeySet::new();
    for k in [&a, &b, &c, &f, &j].into_iter().chain(members.iter()) {
        keys.add_keypair(*k);
    }
    let market = CMarket::testnet(CID, [0xc0; 32]);
    let funds = vec![KeyUtxo { outpoint: op(1), amount: 2_000 * KAS as u64, daa: 3_000, key: xk(&f) }];
    let (g, lib) = bilateral_lib_genesis(1, 11 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = bilateral_lib_scripts(&gs.tx, 3_000);
    assert!(tb::lib_has_hold(&scripts), "the library holds the hold");
    W { a, b, c, f, j, members, keys, lib, scripts, market, chain: RefCell::new(vec![]), n: RefCell::new(100), sizes: RefCell::new(vec![]) }
}

impl Drop for W {
    fn drop(&mut self) {
        for (what, size, compute, storage) in self.sizes.borrow().iter() {
            println!("SIZE {what}: {size} bytes, compute mass {compute}, storage mass {storage}");
        }
    }
}

fn nth<T>(sg: &OSigned, i: usize, s: T, daa: u64) -> OLive<T> {
    let o = &sg.tx.outputs[i];
    OLive { s, value: o.value, id: o.covenant.map(|c| c.covenant_id), op: TransactionOutpoint { transaction_id: sg.tx.id(), index: i as u32 }, daa }
}
fn paid_to(sg: &OSigned, key: &[u8; 32]) -> i64 {
    let spk = p2pk_spk(key);
    sg.tx.outputs.iter().filter(|o| o.script_public_key == spk).map(|o| o.value as i64).sum()
}
fn burned(sg: &OSigned) -> i64 {
    let spk = p2sh_spk(&[0x6a]);
    sg.tx.outputs.iter().filter(|o| o.script_public_key == spk).map(|o| o.value as i64).sum()
}

// ---------------------------------------------------------------- the committee

/// The new committee of the four members of 12 KAS, its epoch from 3,000, never rolled.
fn committee(w: &W, weights: [i64; 4]) -> OLive<Committee> {
    let mut table = EMPTY_TABLE;
    for (i, wt) in weights.iter().enumerate() {
        table[i] = Member { key: xk(&w.members[i]), weight: wt * KAS };
    }
    let total: i64 = weights.iter().sum::<i64>() * KAS;
    OLive { s: Committee { p: struck_params(), from: 3_000, members: table, holds: NO_HOLDS, last: [0; 32] }, value: total as u64 + COMMITTEE_CARRIER, id: Some(Hash::from_bytes(CID)), op: op(400), daa: 3_000 }
}

/// Its roll to 6,000: the committee after it and its first epoch table, of [3,000, 9,000).
fn rolled(w: &W, c: &OLive<Committee>) -> (OLive<Committee>, OLive<EpochTable>) {
    let f = w.coin(&w.f);
    let (b, r, t, days) = cb::roll_days(c, 1, &f, &xk(&w.f), MIN_FEE_RATE).expect("a roll");
    assert!(days.is_empty(), "no hour in [3,000, 9,000)");
    let sg = w.ok("the new committee's roll", &b);
    assert_eq!((t.from, t.until), (3_000, 9_000));
    (nth(&sg, 0, r, 6_000), nth(&sg, 1, t, 6_000))
}

/// The members `who` sign `price` of the market at T0; the note written from `table` and cited at a chain block.
fn cited(w: &W, table: &OLive<EpochTable>, who: &[usize], price: i64) -> Cited {
    let market = w.market.id();
    let signed: Vec<SignedPrice> = who.iter().map(|i| sign_price(&w.members[*i], &CID, &market, T0, price)).collect();
    let att = Attestation::collect(&table.s, &CID, &market, T0, &signed).expect("a quorum");
    let funds = w.coin(&w.f);
    let (b, note) = thb::price_write(&w.lib, &w.script("KpfPriceWrite"), (table, &att), xk(&w.f), w.payer(&w.f, &funds)).expect("a note");
    let s = w.ok("the false note", &b);
    let h = |k: u64| Hash::from_bytes(blake2b(&[&s.tx.id().as_bytes()[..], &k.to_le_bytes()].concat()));
    let lane: Vec<(Hash, u16, u32)> = (0..5).map(|k| (if k == 3 { s.tx.id() } else { h(k) }, 1u16, k as u32 + 1)).collect();
    let (_, activity_path) = cite::merkle(&cite::activity_leaves(&lane), 3);
    let wit = cite::Witness { block: h(100), merge_idx: 4, activity_path, lane_key: cite::native_lane_key(), parent_ref: h(101), context: cite::context(1_700_000_000_000, 6_600, 6_500), blue_score: 6_500, lanes_path: vec![(h(102), false), (h(103), true)], inactivity_shortcut: h(104), payload_and_ctx: h(105), parent_commitment: h(106) };
    w.chain.borrow_mut().push((wit.block, wit.commitment(&s.tx.id(), 1)));
    kpf_protocol::verify::set_chain_view(w.chain.borrow().clone());
    Cited::of(&s.tx, &w.lib, note, wit).expect("a citation")
}

/// A judge stake of `kas` of the world's judge staker, accepted at 3,000.
fn stake(w: &W, kas: i64) -> OLive<Js> {
    let f = w.coin(&w.f);
    let b = cb::judge_stake(&judge(), xk(&w.j), (kas * KAS) as u64, &f, &xk(&w.f), MIN_FEE_RATE).expect("a judge stake");
    let sg = w.ok("a judge stake", &b);
    nth(&sg, 1, Js::free(xk(&w.j), judge()), 3_000)
}

/// The charge of `stake`'s signed price of the lie at T0 (B its author), contested with `no` KAS on NO and decided
/// refuted: the stake held for it, and the decided charge, landed at `DECIDED`.
fn refuted(w: &W, stake_of: &Staked, signer: usize, no: i64) -> (OLive<Charge>, Hash, OSigned) {
    let sp = sign_price(&w.members[signer], &CID, &w.market.id(), T0, LIE);
    let f = w.coin(&w.f);
    let (b, c, cid) = cb::charge(stake_of, &w.market.id(), &sp, xk(&w.b), &f, &xk(&w.f), MIN_FEE_RATE).expect("the charge");
    let sg = w.ok("the charge", &b);
    let ch = nth(&sg, 1, c, CHARGED);
    let opener = stake(w, no);
    let f = w.coin(&w.f);
    let (b, c2, dsp) = cb::charge_contest(&ch, &opener, 10_000_000, &f, &xk(&w.f), MIN_FEE_RATE).expect("the contest");
    let s2 = w.ok("the contest", &b);
    let (contested, dispute) = (nth(&s2, 0, c2, CHARGED + 50), nth(&s2, 2, dsp, CHARGED + 50));
    let f = w.coin(&w.f);
    let (b, c3, _) = cb::charge_decide(&dispute, &contested, &f, &xk(&w.f), MIN_FEE_RATE).expect("the verdict");
    let s3 = w.ok("the verdict", &b);
    assert_eq!(c3.status, CHARGE_REFUTED, "nobody answers: NO leads");
    (nth(&s3, 1, c3, DECIDED), cid, sg)
}

/// The record a slash of member 0 of the committee `c` (rolled) writes: the slash run, the record live.
fn struck(w: &W, c: &OLive<Committee>) -> (OLive<Struck>, OSigned) {
    let (decided, cid, sg) = refuted(w, &Staked::Member(c, 0), 0, 20);
    let held = nth(&sg, 0, c.s.charged(0, &cid.as_bytes()).expect("held"), CHARGED);
    let f = w.coin(&w.f);
    let (b, out, rec) = cb::charge_settle_record(&Staked::Member(&held, 0), &decided, &NO_HOLD, &NO_LATER, DECIDED + 50, &f, &xk(&w.f), MIN_FEE_RATE).expect("the slash");
    let rec = rec.expect("the slash empties the member: a record");
    assert_eq!(out, Settled::Slashed { stake: 12 * KAS, taken: 12 * KAS, reward: 12 * KAS / 10, burned: 12 * KAS - 12 * KAS / 10 - RECORD_VALUE });
    assert_eq!((rec.committee, rec.market, rec.first, rec.end), (CID, w.market.id(), T0, held.s.from + E - 1), "the charged market, its time, and the end of the tables of the committee's last roll (decision 261)");
    let sg = w.ok("the slash that writes the record", &b);
    assert_eq!(sg.tx.outputs[2].script_public_key, rec.spk(), "the record, the second output of the id");
    assert_eq!((sg.tx.outputs[2].value as i64, sg.tx.outputs[2].covenant.map(|x| x.covenant_id)), (RECORD_VALUE, Some(Hash::from_bytes(CID))));
    assert_eq!(burned(&sg), 12 * KAS - 12 * KAS / 10 - RECORD_VALUE, "1 KAS of the burn is the record");
    (nth(&sg, 2, rec, DECIDED + 60), sg)
}

// ---------------------------------------------------------------- the positions

/// A position of 183 bytes: A long 10 units at 10 KAS against B, 20 KAS a side.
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

/// P249-1: A behind its reserve of 100 KAS, short 10 at 10 (the position's side B), against B long in the position with
/// 20 KAS (its side A).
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

/// A statement that stands again, its position as it binds it, its words and the leg of its row 1.
struct Stood {
    again: OLive<Statement>,
    shown: Vec<u8>,
    said: Vec<u8>,
    leg: Vec<u8>,
}

/// On P183, A closes at the lie; B disputes its price; C answers it RIGHT with the false note.
fn lie_183(w: &W, cite: &Cited) -> Stood {
    close_183(w, cite, LIE)
}

/// The same at `price`, the committee's note `cite`'s.
fn close_183(w: &W, cite: &Cited, price: i64) -> Stood {
    let pos = p183(w);
    let x = &pos.s;
    let (st, tk, _) = x.leave(SIDE_A, &[price], T0, pos.value as i64).expect("A's close at the lie");
    let f = w.coin(&w.a);
    let b = tb::bilateral_state(&w.lib, &pos, &w.script("KpfBiState"), &st, &tk.said(), w.payer(&w.a, &f)).expect("a statement");
    let s = nth(&w.ok("A's close at the lie", &b), 0, st, LANDED);
    let f = w.coin(&w.b);
    let (b, q) = tb::bilateral_point(&w.lib, &s, &w.script("KpfStmtDisputePoint"), xk(&w.b), 2, w.payer(&w.b, &f)).expect("B disputes the price");
    let q = nth(&w.ok("B disputes the price", &b), 0, q, DISPUTED);
    let on = x.bound(KIND_POSITION_CLOSE, SIDE_A, T0);
    let f = w.coin(&w.c);
    let (b, right) = tb::bilateral_answer_price(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerPrice"), (&w.script("KpfPriceCite"), cite), xk(&w.c), w.payer(&w.c, &f), None).expect("the answer");
    assert!(right, "the lie is the committee's note");
    let sg = w.ok("the lie answered RIGHT", &b);
    Stood { again: nth(&sg, 0, st.again(), ANSWERED), shown: tb::bilateral_shown(&on), said: tk.said(), leg: on.leg_bytes_at(0) }
}

/// On P249-1, B (in the position) closes at the lie, asking A's reserve; A disputes its price; C answers it RIGHT.
fn lie_249(w: &W, cite: &Cited) -> Stood {
    let pos = p249(w);
    let script = w.script(pos.s.named("KpfBiStateBehind"));
    let f = w.coin(&w.b);
    let (b, st, tk, _) = eb::end_behind_at(&w.lib, &pos, &script, KIND_POSITION_CLOSE, SIDE_A, &[LIE], T0, w.payer(&w.b, &f)).expect("B's close at the lie");
    let s = nth(&w.ok("B's close at the lie", &b), 0, st, LANDED);
    let f = w.coin(&w.a);
    let (b, q) = tb::bilateral_point(&w.lib, &s, &w.script("KpfStmtDisputePoint"), xk(&w.a), 2, w.payer(&w.a, &f)).expect("A disputes the price");
    let q = nth(&w.ok("A disputes the price", &b), 0, q, DISPUTED);
    let on = pos.s.bound(KIND_POSITION_CLOSE, SIDE_A, T0);
    let f = w.coin(&w.c);
    let (b, right) = eb::answer_price_behind(&w.lib, &q, &on, &tk, &w.script(eb::price_twin_of(&on, 0)), (&w.script("KpfPriceCite"), cite), xk(&w.c), w.payer(&w.c, &f), None).expect("the answer");
    assert!(right, "the lie is the committee's note");
    let sg = w.ok("the lie answered RIGHT on the 249 form", &b);
    Stood { again: nth(&sg, 0, st.again(), ANSWERED), shown: on.shown(), said: tk.said(), leg: on.x.leg_bytes_at(0) }
}

/// `who` freezes it with F of its bond, F back to `who`.
fn freeze(w: &W, s: &Stood, who: &Keypair) -> OLive<Frozen> {
    let f = w.coin(who);
    let bond = s.again.s.bond;
    let (b, fr) = hold::freeze_tx(&w.lib, &s.again, &w.script("KpfStmtHold"), xk(who), bond, w.payer(who, &f)).expect("the freeze");
    nth(&w.ok("the freeze", &b), 0, fr, ANSWERED + 20)
}

/// The void of `fr` beside the record: run; the position as the statement bound it, the stater its bond, `against`
/// the kept bond, `back` F.
fn voided(w: &W, what: &str, s: &Stood, fr: &OLive<Frozen>, rec: &OLive<Struck>, against: &Keypair) -> OSigned {
    let v = VoidShown { shown: &s.shown, said: &s.said, i: 1, prev: [0; 32], leg: &s.leg };
    let f = w.coin(&w.c);
    let b = hold::void_tx(&w.lib, fr, &w.script("KpfStmtHold"), rec, &v, w.payer(&w.c, &f)).expect("the void");
    let sg = w.ok(what, &b);
    let st = &fr.s.st;
    let kept = st.bond - ANSWER_PAY;
    assert_eq!((sg.tx.outputs[0].script_public_key.clone(), sg.tx.outputs[0].value as i64), (thb::hash_spk(&w.lib, &st.position), st.held), "{what}: the position as the statement bound it");
    let back = if fr.s.back == xk(against) { fr.s.f } else { 0 };
    assert_eq!(paid_to(&sg, &xk(against)), kept + back, "{what}: the kept bond to the side the statement was against");
    assert_eq!(paid_to(&sg, &st.stater_key), st.bond + if fr.s.back == st.stater_key { fr.s.f } else { 0 }, "{what}: the stater its bond");
    assert_eq!(sg.tx.outputs[2].script_public_key, rec.s.spk(), "{what}: the record written again");
    sg
}

// ---------------------------------------------------------------- 10.4 (1)

#[test]
fn a_lie_is_frozen_struck_and_voided() {
    let w = world();
    let (c, table) = rolled(&w, &committee(&w, [12; 4]));
    // Three of four members sign 13 where the feed says 10: a quorum of 36 of 48.
    let cite = cited(&w, &table, &[0, 1, 2], LIE);
    let s183 = lie_183(&w, &cite);
    let s249 = lie_249(&w, &cite);
    assert!(s183.again.s.stands_again() && s249.again.s.stands_again());
    let f183 = freeze(&w, &s183, &w.b);
    let f249 = freeze(&w, &s249, &w.a);
    // The charge of member 0, refuted with NO of 20 KAS: the slash empties it and writes the record.
    let (rec, _) = struck(&w, &c);
    assert!(rec.s.voids(&s183.again.s, &s183.leg) && rec.s.voids(&s249.again.s, &s249.leg));
    // Each position back; no reserve is an input of either void.
    let sg = voided(&w, "the void of the lie on P183", &s183, &f183, &rec, &w.b);
    assert_eq!(sg.tx.inputs.len(), 4, "the hold, its copy, the record and the funding");
    let sg = voided(&w, "the void of the lie on P249-1", &s249, &f249, &rec, &w.a);
    assert_eq!(sg.tx.inputs.len(), 4, "the reserve behind A pays nothing");
    // Without a record the frozen statement thaws at W_MAX alone.
    let f = w.coin(&w.c);
    let b = hold::thaw_at(&w.lib, &f183, &w.script("KpfStmtHold"), W_MAX - 1, w.payer(&w.c, &f)).expect("the thaw");
    w.refused("thawed a DAA short of W_MAX", &b);
}

/// Decision 239 of docs/DESIGN-STAKE-CAP.md (live run 56): a transaction of the committee family pays its rate on the
/// mass a block counts, the largest of its masses. The new committee's roll and a contest weigh more in storage than in
/// compute; before, each paid on its compute mass alone (the run's roll 21 sompi a gram of its storage mass, waiting
/// 1,144 DAA for a block). A charge and a verdict, whose compute mass is the larger, pay as before.
#[test]
fn the_committee_family_pays_on_the_mass_a_block_counts() {
    let w = world();
    let c = committee(&w, [12; 4]);
    let f = w.coin(&w.f);
    let (b, _, _, _) = cb::roll_days(&c, 1, &f, &xk(&w.f), MIN_FEE_RATE).expect("a roll");
    let roll = w.ok("the roll, priced", &b);
    let sp = sign_price(&w.members[0], &CID, &w.market.id(), T0, LIE);
    let f = w.coin(&w.f);
    let (b, ch, _) = cb::charge(&Staked::Member(&c, 0), &w.market.id(), &sp, xk(&w.b), &f, &xk(&w.f), MIN_FEE_RATE).expect("the charge");
    let charge = w.ok("the charge, priced", &b);
    let opener = stake(&w, 20);
    let f = w.coin(&w.f);
    let (b, _, _) = cb::charge_contest(&nth(&charge, 1, ch, CHARGED), &opener, 10_000_000, &f, &xk(&w.f), MIN_FEE_RATE).expect("the contest");
    let contest = w.ok("the contest, priced", &b);
    for (what, sg) in [("the roll", &roll), ("the contest", &contest), ("the charge", &charge)] {
        let owed = kpf_protocol::tx::relay_fee_for_mass(sg.mass.priority_mass, MIN_FEE_RATE);
        assert!(sg.fee >= owed, "{what}: a fee of {} sompi on {} grams of the mass a block counts (compute {}, storage {}), owed {owed}", sg.fee, sg.mass.priority_mass, sg.mass.compute, sg.mass.storage);
    }
    assert!(roll.mass.storage > roll.mass.compute && contest.mass.storage > contest.mass.compute, "the roll and the contest weigh more in storage");
}

// ---------------------------------------------------------------- 10.4 (2)

#[test]
fn the_shield_is_frozen_and_voided_the_same() {
    let w = world();
    let (c, table) = rolled(&w, &committee(&w, [12; 4]));
    let _lie = cited(&w, &table, &[0, 1, 2], LIE);
    // A closes at the lie and disputes its own end at once; answered RIGHT by arithmetic, the statement stands again
    // with no price answered.
    let pos = p183(&w);
    let x = &pos.s;
    let (st, tk, _) = x.leave(SIDE_A, &[LIE], T0, pos.value as i64).expect("A's close at the lie");
    let f = w.coin(&w.a);
    let b = tb::bilateral_state(&w.lib, &pos, &w.script("KpfBiState"), &st, &tk.said(), w.payer(&w.a, &f)).expect("a statement");
    let s = nth(&w.ok("A's close at the lie", &b), 0, st, LANDED);
    let f = w.coin(&w.a);
    let (b, q) = tb::bilateral_point(&w.lib, &s, &w.script("KpfStmtDisputePoint"), xk(&w.a), 0, w.payer(&w.a, &f)).expect("A disputes its own end");
    let q = nth(&w.ok("the shield's dispute", &b), 0, q, DISPUTED);
    let on = x.bound(KIND_POSITION_CLOSE, SIDE_A, T0);
    let f = w.coin(&w.a);
    let (b, right) = tb::bilateral_answer_withdraw(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerClose"), xk(&w.a), w.payer(&w.a, &f), None).expect("the shield's answer");
    assert!(right, "the end is right by arithmetic");
    let sg = w.ok("the shield answered RIGHT", &b);
    let stood = Stood { again: nth(&sg, 0, st.again(), ANSWERED), shown: tb::bilateral_shown(&on), said: tk.said(), leg: on.leg_bytes_at(0) };
    assert!(stood.again.s.stands_again(), "it stands again, its price never answered");
    let fr = freeze(&w, &stood, &w.b);
    let (rec, _) = struck(&w, &c);
    voided(&w, "the void of the shield", &stood, &fr, &rec, &w.b);
}

// ---------------------------------------------------------------- 10.4 (6)

#[test]
fn a_partial_slash_writes_no_record() {
    let w = world();
    // Member 3 holds 30 KAS: NO of 20 takes 20 of it, a part.
    let (c, _) = rolled(&w, &committee(&w, [12, 12, 12, 30]));
    let (decided, cid, sg) = refuted(&w, &Staked::Member(&c, 3), 3, 20);
    let held = nth(&sg, 0, c.s.charged(3, &cid.as_bytes()).expect("held"), CHARGED);
    let f = w.coin(&w.f);
    let (b, out, rec) = cb::charge_settle_record(&Staked::Member(&held, 3), &decided, &NO_HOLD, &NO_LATER, DECIDED + 50, &f, &xk(&w.f), MIN_FEE_RATE).expect("the slash");
    assert!(rec.is_none(), "a slash that takes a part writes no record");
    assert_eq!(out, Settled::Slashed { stake: 30 * KAS, taken: 20 * KAS, reward: 2 * KAS, burned: 18 * KAS });
    let sg = w.ok("a partial slash", &b);
    assert!(sg.tx.outputs.iter().all(|o| o.covenant.map(|x| x.covenant_id) != Some(Hash::from_bytes(CID)) || o.script_public_key == sg.tx.outputs[0].script_public_key), "one output of the id: the committee");
    let rec = Struck::of_slash(CID, w.market.id(), T0, DECIDED as i64, E);
    let mut forged = b.clone();
    let mut o = forged.tx.outputs[0].clone();
    o.script_public_key = rec.spk();
    o.value = RECORD_VALUE as u64;
    forged.tx.outputs.insert(2, o);
    forged.output_labels.insert(2, "a record".into());
    forged.change = forged.change.map(|x| if x >= 2 { x + 1 } else { x });
    w.refused_at("a record written by a partial slash", &forged, 0);

    // The slash that empties member 0: each part of its record broken.
    let (c, _) = rolled(&w, &committee(&w, [12; 4]));
    let (decided, cid, sg) = refuted(&w, &Staked::Member(&c, 0), 0, 20);
    let held = nth(&sg, 0, c.s.charged(0, &cid.as_bytes()).expect("held"), CHARGED);
    let f = w.coin(&w.f);
    let (b, _, rec) = cb::charge_settle_record(&Staked::Member(&held, 0), &decided, &NO_HOLD, &NO_LATER, DECIDED + 50, &f, &xk(&w.f), MIN_FEE_RATE).expect("the slash");
    let rec = rec.expect("a record");
    let mut forged = b.clone();
    forged.tx.outputs.remove(2);
    forged.output_labels.remove(2);
    forged.change = forged.change.map(|x| if x > 2 { x - 1 } else { x });
    w.refused_at("the record left out", &forged, 0);
    for (what, other) in [("a window that begins later", Struck { first: rec.first + 1, ..rec }), ("a window that ends sooner", Struck { end: rec.end - 1, ..rec }), ("a window that ends later", Struck { end: rec.end + 1, ..rec }), ("the decided charge's landing and an epoch (before decision 261)", Struck { end: DECIDED as i64 + E, ..rec }), ("another market", Struck { market: [0xc1; 32], ..rec })] {
        let mut forged = b.clone();
        forged.tx.outputs[2].script_public_key = other.spk();
        w.refused_at(&format!("the record of {what}"), &forged, 0);
    }
    let mut forged = b.clone();
    forged.tx.outputs[2].value = RECORD_VALUE as u64 - 1;
    w.refused_at("the record a sompi below 1 KAS", &forged, 0);
    let mut forged = b.clone();
    forged.tx.outputs[2].covenant = None;
    w.refused("the record under no id", &forged);

    // An exit emptied: member 1 leaves, is charged and slashed whole; the record is the one output of the id, its window
    // ending at the decided charge's landing.
    let f = w.coin(&w.f);
    let c1 = OLive { daa: 0, ..c.clone() };
    let (bl, _, x) = cb::leave(&c1, 1, &f, &xk(&w.f), MIN_FEE_RATE).expect("member 1 leaves");
    assert_eq!(CWhich::exit(&x), CWhich::ExitStruck, "the new committee's exit");
    let sl = w.ok("a member of the new committee leaves", &bl);
    let xl = nth(&sl, 1, x, 6_100);
    let (decided, cid, sg) = refuted(&w, &Staked::Exit(&xl), 1, 20);
    let xh = nth(&sg, 0, xl.s.charged(&cid.as_bytes()).expect("held"), CHARGED);
    let f = w.coin(&w.f);
    let (b, out, rec) = cb::charge_settle_record(&Staked::Exit(&xh), &decided, &NO_HOLD, &NO_LATER, DECIDED + 50, &f, &xk(&w.f), MIN_FEE_RATE).expect("the exit's slash");
    let rec = rec.expect("the exit emptied writes a record");
    assert_eq!((rec.first, rec.end), (T0, DECIDED as i64), "the window ends at the landing: the key signs no more");
    assert!(matches!(out, Settled::Slashed { taken, .. } if taken == 12 * KAS));
    let sg = w.ok("the exit's slash that writes the record", &b);
    assert_eq!(sg.tx.outputs[2].script_public_key, rec.spk());
    let mut forged = b.clone();
    forged.tx.outputs.remove(2);
    forged.output_labels.remove(2);
    w.refused_at("the exit's record left out", &forged, 0);

    // The day committee's slash that empties writes none, as built.
    let mut day = committee(&w, [12; 4]);
    day.s.p.charge.struck = false;
    let (decided, cid, sg) = refuted(&w, &Staked::Member(&day, 0), 0, 20);
    let held = nth(&sg, 0, day.s.charged(0, &cid.as_bytes()).expect("held"), CHARGED);
    let f = w.coin(&w.f);
    let (b, _, rec) = cb::charge_settle_record(&Staked::Member(&held, 0), &decided, &NO_HOLD, &NO_LATER, DECIDED + 50, &f, &xk(&w.f), MIN_FEE_RATE).expect("the day committee's slash");
    assert!(rec.is_none(), "the day committee writes no record");
    w.ok("the day committee's slash, as built", &b);
}

/// Decision 261 of docs/DESIGN-STAKE-CAP.md (live run 59, finding 5). Member 0 of the committee rolled to 6,000 (its
/// tables [3,000, 9,000)) signs the lie of 6,500, is charged and refuted (the verdict landed at 6,900). Where the slash
/// comes before another roll, the record ends at 8,999, the last time the member's signature counts, where the landing
/// and an epoch made it 9,900. Where a roll to 9,000 comes between the verdict and the slash (the member still listed: a
/// charge does not suspend it), its tables of [6,000, 12,000) count the member's signature to 11,999: the record ends
/// there, and the window of the landing and an epoch, which left 9,901 to 11,999 open to the member's lies, is refused.
#[test]
fn decision_261_the_window_ends_where_the_members_signature_counts_no_more() {
    let w = world();
    let (c, _) = rolled(&w, &committee(&w, [12; 4]));
    assert_eq!(c.s.from, 6_000);
    let (decided, cid, sg) = refuted(&w, &Staked::Member(&c, 0), 0, 20);
    let held = nth(&sg, 0, c.s.charged(0, &cid.as_bytes()).expect("held"), CHARGED);
    let f = w.coin(&w.f);
    let (b, _, rec) = cb::charge_settle_record(&Staked::Member(&held, 0), &decided, &NO_HOLD, &NO_LATER, DECIDED + 50, &f, &xk(&w.f), MIN_FEE_RATE).expect("the slash");
    let rec = rec.expect("a record");
    assert_eq!((rec.first, rec.end), (T0, 8_999), "no roll since: the end of the tables of [3,000, 9,000)");
    w.ok("the slash, its window to 8,999", &b);
    // A roll to 9,000 between the verdict and the slash: the member listed in its tables, [6,000, 12,000).
    let f = w.coin(&w.f);
    let (bl, again, t, _) = cb::roll_days(&held, 1, &f, &xk(&w.f), MIN_FEE_RATE).expect("a roll of the held committee");
    assert_eq!((t.from, t.until), (6_000, 12_000), "its tables reach an epoch back: the members as at the last roll");
    assert!(t.members.iter().any(|m| m.key == xk(&w.members[0]) && m.weight == 12 * KAS), "the charged member listed, its whole stake");
    let sr = w.ok("a roll between the verdict and the slash", &bl);
    let held2 = nth(&sr, 0, again, 9_010);
    let f = w.coin(&w.f);
    let (b, _, rec) = cb::charge_settle_record(&Staked::Member(&held2, 0), &decided, &NO_HOLD, &NO_LATER, 9_050, &f, &xk(&w.f), MIN_FEE_RATE).expect("the slash after the roll");
    let rec = rec.expect("a record");
    assert_eq!((rec.first, rec.end), (T0, 11_999), "THE CORRECTION: to the end of the tables of the roll before it");
    w.ok("the slash after a roll, its window to 11,999", &b);
    let k = b.tx.outputs.iter().position(|o| o.script_public_key == rec.spk()).expect("the record's output");
    let mut forged = b.clone();
    forged.tx.outputs[k].script_public_key = Struck { end: DECIDED as i64 + E, ..rec }.spk();
    w.refused_at("the window of the decided charge's landing and an epoch, after a roll", &forged, 0);
}

// ---------------------------------------------------------------- 10.4 (7)

/// `b` with the input `at` and its output at the same index replaced by the record `rec` read by its own entry.
fn record_in_place(b: &OBuilt, at: usize, rec: &OLive<Struck>) -> OBuilt {
    let mut c = b.clone();
    c.tx.inputs[at] = TransactionInput::new_with_compute_budget(rec.op, vec![], 0, 0);
    c.entries[at] = UtxoEntry::new(rec.value, rec.s.spk(), rec.daa, false, rec.id);
    c.plans[at] = OPlan::Contract { which: OWhich::C(CWhich::Struck), redeem: rec.s.script(), entry: "read", args: vec![] };
    c.input_labels[at] = "the record".into();
    c.tx.outputs[at] = TransactionOutput { value: rec.value, script_public_key: rec.s.spk(), covenant: Some(CovenantBinding { authorizing_input: at as u16, covenant_id: rec.id.expect("an id") }) };
    c
}

/// `b` with the record read beside it: an input more, written again at an output at its index.
fn record_beside(b: &OBuilt, rec: &OLive<Struck>) -> OBuilt {
    let mut c = b.clone();
    let at = c.tx.inputs.len();
    c.tx.inputs.push(TransactionInput::new_with_compute_budget(rec.op, vec![], 0, 0));
    c.entries.push(UtxoEntry::new(rec.value, rec.s.spk(), rec.daa, false, rec.id));
    c.plans.push(OPlan::Contract { which: OWhich::C(CWhich::Struck), redeem: rec.s.script(), entry: "read", args: vec![] });
    c.input_labels.push("the record".into());
    let o = TransactionOutput { value: rec.value, script_public_key: rec.s.spk(), covenant: Some(CovenantBinding { authorizing_input: at as u16, covenant_id: rec.id.expect("an id") }) };
    while c.tx.outputs.len() < at {
        let filler = TransactionOutput { value: KAS as u64, script_public_key: p2pk_spk(&[7; 32]), covenant: None };
        c.tx.outputs.push(filler);
        c.output_labels.push("filler".into());
    }
    c.tx.outputs.insert(at, o);
    c.output_labels.insert(at, "the record".into());
    c.change = c.change.map(|x| if x >= at { x + 1 } else { x });
    c
}

#[test]
fn s8_no_reader_of_the_committees_id_takes_the_record() {
    let w = world();
    let (c, table) = rolled(&w, &committee(&w, [12; 4]));
    let (rec, _) = struck(&w, &c);
    // KpfCharge.settle with the record in place of the committee that holds the charge: refused by the charge.
    let (c2, _) = rolled(&w, &committee(&w, [12; 4]));
    let (decided, cid, sg) = refuted(&w, &Staked::Member(&c2, 1), 1, 20);
    let held = nth(&sg, 0, c2.s.charged(1, &cid.as_bytes()).expect("held"), CHARGED);
    let f = w.coin(&w.f);
    let (b, _, _) = cb::charge_settle_record(&Staked::Member(&held, 1), &decided, &NO_HOLD, &NO_LATER, DECIDED + 50, &f, &xk(&w.f), MIN_FEE_RATE).expect("the slash");
    let mut forged = record_in_place(&b, 0, &rec);
    forged.tx.outputs.remove(2);
    forged.output_labels.remove(2);
    forged.change = forged.change.map(|x| if x > 2 { x - 1 } else { x });
    w.refused_by("the charge settled beside the record in place of its committee", &forged, 1, 0);
    // The committee's slash beside a record read: refused (the committee is the only input of its id).
    w.refused_at("the committee's slash beside the record", &record_beside(&b, &rec), 0);
    // The committee's roll beside a record read: refused.
    let f = w.coin(&w.f);
    let (br, _, _, _) = cb::roll_days(&OLive { s: Committee { from: 6_000, ..c2.s }, ..c2.clone() }, 1, &f, &xk(&w.f), MIN_FEE_RATE).expect("a roll");
    w.ok("a roll", &br);
    w.refused_at("the committee's roll beside the record", &record_beside(&br, &rec), 0);
    // An exit's withdrawal beside a record read: refused.
    let f = w.coin(&w.f);
    let (bl, _, x) = cb::leave(&OLive { daa: 0, ..c2.clone() }, 2, &f, &xk(&w.f), MIN_FEE_RATE).expect("a leave");
    let sl = w.ok("a leave", &bl);
    let xl = nth(&sl, 1, x, 6_100);
    let f = w.coin(&w.f);
    let bw = cb::withdraw(&xl, &f, &xk(&w.f), MIN_FEE_RATE).expect("a withdrawal");
    w.ok("the exit's withdrawal", &bw);
    w.refused_at("the exit's withdrawal beside the record", &record_beside(&bw, &rec), 0);
    // A price note written from the record in place of an epoch table: refused by the writer.
    let market = w.market.id();
    let signed: Vec<SignedPrice> = (0..3).map(|i| sign_price(&w.members[i], &CID, &market, T0, P10)).collect();
    let att = Attestation::collect(&table.s, &CID, &market, T0, &signed).expect("a quorum");
    let f = w.coin(&w.f);
    let (bn, _) = thb::price_write(&w.lib, &w.script("KpfPriceWrite"), (&table, &att), xk(&w.f), w.payer(&w.f, &f)).expect("a note");
    w.ok("a note from the epoch table", &bn);
    assert_eq!(bn.input_labels[2], "epoch table");
    w.refused_by("a note written from the record in place of an epoch table", &record_in_place(&bn, 2, &rec), 1, 2);
    // The record's script is no day note's: another length (`KpfDayNote`'s readers hold its script to its parts).
    assert_ne!(rec.s.script().len(), CObj::DayNote(DayNote { committee: CID, market, day: T0, price: P10, spread: 10, lo: P10, hi: P10 }).redeem().len());
    // The record's copy: alone of the id, written twice.
    let f = w.coin(&w.f);
    let bc = cb::struck_copy(&rec, &f, &xk(&w.f), MIN_FEE_RATE).expect("a copy");
    let sg = w.ok("the record's copy", &bc);
    assert_eq!((sg.tx.outputs[0].script_public_key.clone(), sg.tx.outputs[1].script_public_key.clone()), (rec.s.spk(), rec.s.spk()));
    let mut forged = bc.clone();
    forged.tx.outputs[1].value = RECORD_VALUE as u64 - 1;
    w.refused_at("a copy below 1 KAS", &forged, 0);
}

// ---------------------------------------------------------------- docs/DESIGN-PQ.md 2.3: the ways past the record

/// The market of a lie nobody asks about: another of the committee's.
const OTHER: [u8; 32] = [0xc7; 32];

/// The charge of `stake_of` for `price` of `market` at `t0` signed by `signer`, its author `pay`, landed at `CHARGED`.
fn charged(w: &W, stake_of: &Staked, signer: &Keypair, market: &[u8; 32], t0: i64, price: i64, pay: &Keypair) -> (OLive<Charge>, [u8; 32], OSigned) {
    let sp = sign_price(signer, &CID, market, t0, price);
    let f = w.coin(&w.f);
    let (b, c, cid) = cb::charge(stake_of, market, &sp, xk(pay), &f, &xk(&w.f), MIN_FEE_RATE).expect("the charge");
    let sg = w.ok("a charge", &b);
    (nth(&sg, 1, c, CHARGED), cid.as_bytes(), sg)
}

/// The charge `ch` contested with a judge stake of `no` KAS on NO, nobody answering: refuted, landed at `DECIDED`.
fn refuted_with(w: &W, ch: &OLive<Charge>, no: i64) -> OLive<Charge> {
    let opener = stake(w, no);
    let f = w.coin(&w.f);
    let (b, c2, dsp) = cb::charge_contest(ch, &opener, 50_000_000, &f, &xk(&w.f), MIN_FEE_RATE).expect("the contest");
    let s = w.ok("a contest", &b);
    let (contested, dispute) = (nth(&s, 0, c2, CHARGED + 50), nth(&s, 2, dsp, CHARGED + 50));
    let f = w.coin(&w.f);
    let (b, c3, _) = cb::charge_decide(&dispute, &contested, &f, &xk(&w.f), MIN_FEE_RATE).expect("the verdict");
    let s = w.ok("a verdict", &b);
    assert_eq!(c3.status, CHARGE_REFUTED, "nobody answers: NO leads");
    nth(&s, 1, c3, DECIDED)
}

/// The settle of the decided charge `ch` against `stake_of`, its witness `a` and `later`: run.
fn settled(w: &W, stake_of: &Staked, ch: &OLive<Charge>, a: &[u8; 32], later: &Later) -> (Settled, Option<Struck>, OSigned) {
    let f = w.coin(&w.f);
    let (b, out, rec) = cb::charge_settle_record(stake_of, ch, a, later, DECIDED + 50, &f, &xk(&w.f), MIN_FEE_RATE).expect("the settle");
    (out, rec, w.ok("a settle", &b))
}

/// The committee the signed transaction `sg` wrote at its output 0, as `s`.
fn after(sg: &OSigned, s: Committee) -> OLive<Committee> {
    nth(sg, 0, s, CHARGED)
}

/// The frozen lie of P183 thirty days on with no record: thawed, and a period later applied: what A is paid.
fn thaws_and_pays(w: &W, fr: &OLive<Frozen>) -> i64 {
    let f = w.coin(&w.a);
    let b = hold::thaw_tx(&w.lib, fr, &w.script("KpfStmtHold"), w.payer(&w.f, &f)).expect("the thaw");
    let sg = w.ok("the lie thawed", &b);
    let again = nth(&sg, 0, fr.s.st, ANSWERED + 40 + W_MAX as u64);
    let f = w.coin(&w.f);
    let b = thb::stated_apply(&w.lib, &again, &w.script("KpfStmtApply"), w.payer(&w.f, &f)).expect("the apply");
    paid_to(&w.ok("the lie applied", &b), &xk(&w.a)) - fr.s.st.bond - fr.s.st.bond / 4
}

/// `b`, a charge built on a committee, run on the committee `c` in its place: refused by the committee.
fn charge_on(w: &W, what: &str, b: &OBuilt, c: &OLive<Committee>, i: usize, cid: &[u8; 32]) {
    let mut forged = b.clone();
    forged.tx.inputs[0].previous_outpoint = c.op;
    forged.entries[0] = UtxoEntry::new(c.value, CObj::Committee(c.s).spk(), 0, false, c.id);
    if let OPlan::Contract { redeem, .. } = &mut forged.plans[0] {
        *redeem = CObj::Committee(c.s).redeem();
    }
    let mut r = c.s;
    r.holds[i] = hold_add(&r.holds[i], cid);
    forged.tx.outputs[0].script_public_key = CObj::Committee(r).spk();
    forged.tx.outputs[0].value = c.value;
    w.refused_at(what, &forged, 0);
}

/// The first way (2.3, 1), with no charge on it: the liar sends its own proof of two prices for one time and its entry is
/// empty; no record is written, nobody can charge it, and the frozen lie thaws after thirty days and is paid.
#[test]
fn a_liar_that_forfeits_itself_leaves_no_record() {
    let w = world();
    let (c, table) = rolled(&w, &committee(&w, [12; 4]));
    let cite = cited(&w, &table, &[0, 1, 2], LIE);
    let lie = lie_183(&w, &cite);
    let fr = freeze(&w, &lie, &w.b);
    let m = w.market.id();
    let mut cur = c.clone();
    for i in 0..3 {
        let sp = sign_price(&w.members[i], &CID, &m, T0, LIE);
        let f = w.coin(&w.f);
        let (bc, _, cid) = cb::charge(&Staked::Member(&cur, i), &m, &sp, xk(&w.b), &f, &xk(&w.f), MIN_FEE_RATE).expect("a charge before it");
        let (p, q) = (sign_price(&w.members[i], &CID, &OTHER, 1, 1), sign_price(&w.members[i], &CID, &OTHER, 1, 2));
        let f = w.coin(&w.f);
        let (b, r) = cb::forfeit_member(&cur, i, &OTHER, &p, &q, &f, &xk(&w.f), MIN_FEE_RATE).expect("its own proof");
        let sg = w.ok("a liar forfeits itself", &b);
        assert_eq!(r.members[i], Member::EMPTY);
        assert!(sg.tx.outputs.iter().filter(|o| o.covenant.map(|x| x.covenant_id) == cur.id).count() == 1, "the committee alone: no record, no exit");
        cur = after(&sg, r);
        charge_on(&w, "a charge of the liar gone", &bc, &cur, i, &cid.as_bytes());
    }
    let gain = thaws_and_pays(&w, &fr);
    assert!(gain > 20 * KAS, "the lie is paid: A has {gain} sompi of the 40 KAS, more than its own 20");
}

/// The first way with a charge on it: a tenth stays under the charge and the reward takes it, so nothing is burned and no
/// record is written; where NO was smaller than the stake, it forfeits again, down to 1 KAS.
#[test]
fn a_charged_liar_that_forfeits_itself_leaves_no_record() {
    let w = world();
    let m = w.market.id();
    for (weight, times) in [(12i64, 1usize), (30, 2)] {
        let (c, _) = rolled(&w, &committee(&w, [weight, 12, 12, 12]));
        let (ch, cid, sg) = charged(&w, &Staked::Member(&c, 0), &w.members[0], &m, T0, LIE, &w.b);
        let mut cur = after(&sg, c.s.charged(0, &cid).expect("held"));
        for k in 0..times {
            let (p, q) = (sign_price(&w.members[0], &CID, &OTHER, 1, 1), sign_price(&w.members[0], &CID, &OTHER, 1, 2));
            let f = w.coin(&w.f);
            let (b, r) = cb::forfeit_member(&cur, 0, &OTHER, &p, &q, &f, &xk(&w.f), MIN_FEE_RATE).expect("its own proof");
            cur = after(&w.ok(&format!("a charged liar forfeits itself, {}", k + 1), &b), r);
        }
        let decided = refuted_with(&w, &ch, 20);
        let (out, rec, _) = settled(&w, &Staked::Member(&cur, 0), &decided, &NO_HOLD, &NO_LATER);
        let left = cur.s.members[0].weight;
        assert_eq!(out, Settled::Slashed { stake: left, taken: left, reward: left, burned: 0 }, "the reward takes all that is left of {weight} KAS");
        assert!(rec.is_none(), "no record");
    }
}

/// The second way (2.3, 2): two charges of one member refuted, each by an honest victim. The first slash leaves 1 KAS
/// under the other hold, a part; the second's reward takes that. Both victims' records are lost, and no liar helped.
#[test]
fn two_refuted_charges_leave_no_record() {
    let w = world();
    let m = w.market.id();
    let (c, _) = rolled(&w, &committee(&w, [12; 4]));
    let (ch1, id1, sg) = charged(&w, &Staked::Member(&c, 0), &w.members[0], &m, T0, LIE, &w.a);
    let c1 = after(&sg, c.s.charged(0, &id1).expect("held"));
    let (ch2, id2, sg) = charged(&w, &Staked::Member(&c1, 0), &w.members[0], &OTHER, T0, LIE, &w.b);
    let c2 = after(&sg, c1.s.charged(0, &id2).expect("held"));
    let (d1, d2) = (refuted_with(&w, &ch1, 20), refuted_with(&w, &ch2, 20));
    let (a, later) = hold_witness(&[id1, id2], &id1).expect("a witness");
    let (out, rec, sg) = settled(&w, &Staked::Member(&c2, 0), &d1, &a, &later);
    assert_eq!((rec, out), (None, Settled::Slashed { stake: 12 * KAS, taken: 11 * KAS, reward: 12 * KAS / 10, burned: 11 * KAS - 12 * KAS / 10 }), "the first: a part, no record");
    let (r, _, _) = c2.s.slash(0, &d1.s, &id1, &a, &later).expect("the model");
    let c3 = after(&sg, r);
    let (out, rec, _) = settled(&w, &Staked::Member(&c3, 0), &d2, &NO_HOLD, &NO_LATER);
    assert_eq!((rec, out), (None, Settled::Slashed { stake: KAS, taken: KAS, reward: KAS, burned: 0 }), "the second: its reward takes the last KAS, no record");
}

/// The third way (2.3, 3): the liar keeps a charge of its own pending; the victim's refuted charge is a part. And nine of
/// them, made after the victim's, keep its charge from being shown among the holds at all.
#[test]
fn a_charge_of_the_liars_own_leaves_no_record() {
    let w = world();
    let m = w.market.id();
    let (c, _) = rolled(&w, &committee(&w, [12; 4]));
    let (ch, cid, sg) = charged(&w, &Staked::Member(&c, 0), &w.members[0], &m, T0, LIE, &w.b);
    let c1 = after(&sg, c.s.charged(0, &cid).expect("held"));
    let (_, own, sg) = charged(&w, &Staked::Member(&c1, 0), &w.members[0], &OTHER, 1, 1, &w.members[0]);
    let c2 = after(&sg, c1.s.charged(0, &own).expect("held"));
    let decided = refuted_with(&w, &ch, 20);
    let (a, later) = hold_witness(&[cid, own], &cid).expect("a witness");
    let (out, rec, _) = settled(&w, &Staked::Member(&c2, 0), &decided, &a, &later);
    assert!(rec.is_none() && matches!(out, Settled::Slashed { taken, .. } if taken == 11 * KAS), "a part: no record");
    // Nine of its own: the victim's charge has no witness (eight ids after it at the most), and no slash of it runs.
    let mut ids = vec![cid];
    let mut cur = c1;
    let mut built = None;
    for k in 0..9 {
        if k == 8 {
            let (a, later) = hold_witness(&ids, &cid).expect("eight after it: a witness");
            let f = w.coin(&w.f);
            built = Some(cb::charge_settle_record(&Staked::Member(&cur, 0), &decided, &a, &later, DECIDED + 50, &f, &xk(&w.f), MIN_FEE_RATE).expect("the settle").0);
        }
        let (_, id, sg) = charged(&w, &Staked::Member(&cur, 0), &w.members[0], &OTHER, 1, 1 + k, &w.members[0]);
        ids.push(id);
        cur = after(&sg, cur.s.charged(0, &id).expect("held"));
    }
    assert!(hold_witness(&ids, &cid).is_none(), "nine after it: no witness");
    let mut b = built.expect("built");
    w.ok("the settle with eight charges after it", &b);
    b.tx.inputs[0].previous_outpoint = cur.op;
    b.entries[0] = UtxoEntry::new(cur.value, CObj::Committee(cur.s).spk(), 0, false, cur.id);
    if let OPlan::Contract { redeem, .. } = &mut b.plans[0] {
        *redeem = CObj::Committee(cur.s).redeem();
    }
    w.refused_at("the settle with nine charges after it", &b, 0);
}

/// The fourth way (2.3, 4): the liar contests the charge first with the judge's least stake on NO; NO leads, only YES may
/// join it, and the verdict takes that least stake: a part where the member holds more.
#[test]
fn a_liar_that_contests_first_leaves_no_record() {
    let w = world();
    let (c, _) = rolled(&w, &committee(&w, [30, 12, 12, 12]));
    let (ch, cid, sg) = charged(&w, &Staked::Member(&c, 0), &w.members[0], &w.market.id(), T0, LIE, &w.b);
    let held = after(&sg, c.s.charged(0, &cid).expect("held"));
    let decided = refuted_with(&w, &ch, 20);
    let (out, rec, _) = settled(&w, &Staked::Member(&held, 0), &decided, &NO_HOLD, &NO_LATER);
    assert!(rec.is_none() && matches!(out, Settled::Slashed { taken, .. } if taken == 20 * KAS), "a part of 30 KAS: no record");
}

/// The price of a record (2.3, P2): a stranger joins an empty place for the least stake after an honest statement was
/// frozen, signs a false price of the statement's time, before it was a member, charges and contests itself, and the
/// record it buys voids the honest statement.
#[test]
fn a_record_of_a_time_before_the_join_is_bought() {
    let w = world();
    let (c, table) = rolled(&w, &committee(&w, [12; 4]));
    let cite = cited(&w, &table, &[0, 1, 2, 3], P10);
    let honest = close_183(&w, &cite, P10);
    let fr = freeze(&w, &honest, &w.b);
    let stranger = kp(105);
    let least = struck_params().min_member_stake;
    let f = w.coin(&w.f);
    let (b, r, _) = cb::join(&OLive { daa: 0, ..c.clone() }, 4, xk(&stranger), least, &f, &xk(&w.f), MIN_FEE_RATE).expect("the join");
    let joined = after(&w.ok("a stranger joins for the least stake", &b), r);
    let (ch, cid, sg) = charged(&w, &Staked::Member(&joined, 4), &stranger, &w.market.id(), T0, LIE, &stranger);
    let held = after(&sg, joined.s.charged(4, &cid).expect("held"));
    let decided = refuted_with(&w, &ch, 20);
    let (out, rec, sg) = settled(&w, &Staked::Member(&held, 4), &decided, &NO_HOLD, &NO_LATER);
    assert!(matches!(out, Settled::Slashed { taken, reward, .. } if (taken, reward) == (least, least / 10)), "nine tenths of the least stake");
    let rec = rec.expect("a record of a time the stranger was no member at");
    assert!(rec.first == T0 && rec.voids(&honest.again.s, &honest.leg));
    voided(&w, "the void of an HONEST statement beside a bought record", &honest, &fr, &nth(&sg, 2, rec, DECIDED + 60), &w.b);
}

/// Found while 3.7 was attacked: a whole slash arranged before the lie. The liar charges and contests itself on a market
/// nobody asks about; emptied, it still signs in its epoch's tables, and nobody can charge it for the lie it signs then.
#[test]
fn a_member_emptied_before_the_lie_leaves_no_record_of_it() {
    let w = world();
    let (c, table) = rolled(&w, &committee(&w, [12; 4]));
    let (ch, cid, sg) = charged(&w, &Staked::Member(&c, 0), &w.members[0], &OTHER, 6_100, 1, &w.members[0]);
    let held = after(&sg, c.s.charged(0, &cid).expect("held"));
    let decided = refuted_with(&w, &ch, 20);
    let sp = sign_price(&w.members[0], &CID, &w.market.id(), T0, LIE);
    let f = w.coin(&w.f);
    let (bc, _, id) = cb::charge(&Staked::Member(&held, 0), &w.market.id(), &sp, xk(&w.b), &f, &xk(&w.f), MIN_FEE_RATE).expect("a charge before it");
    let (_, rec, sg) = settled(&w, &Staked::Member(&held, 0), &decided, &NO_HOLD, &NO_LATER);
    let rec = rec.expect("a record of the other market");
    let (r, _, _) = held.s.slash(0, &decided.s, &cid, &NO_HOLD, &NO_LATER).expect("the model");
    let gone = after(&sg, r);
    // The lie after it, by the table that still lists the member: the committee's note, and a statement stands on it.
    let cite = cited(&w, &table, &[0, 1, 2], LIE);
    let lie = lie_183(&w, &cite);
    assert!(!rec.voids(&lie.again.s, &lie.leg), "the record is of another market");
    charge_on(&w, "a charge of the member emptied", &bc, &gone, 0, &id.as_bytes());
}

/// Found while 3.7 was attacked: a stake topped up after the lie, beyond any judge stake there is. The verdict takes what
/// NO brought, a part, and no record is written; the coins come back with the exit.
#[test]
fn a_stake_topped_up_after_the_lie_leaves_no_record() {
    let w = world();
    let (c, _) = rolled(&w, &committee(&w, [12; 4]));
    let f = w.coin(&w.f);
    let (b, r) = cb::top_up(&OLive { daa: 0, ..c }, 0, 500 * KAS, &f, &xk(&w.f), MIN_FEE_RATE).expect("a top-up");
    let topped = after(&w.ok("the liar tops its stake up", &b), r);
    let (ch, cid, sg) = charged(&w, &Staked::Member(&topped, 0), &w.members[0], &w.market.id(), T0, LIE, &w.b);
    let held = after(&sg, topped.s.charged(0, &cid).expect("held"));
    let decided = refuted_with(&w, &ch, 100);
    let (out, rec, _) = settled(&w, &Staked::Member(&held, 0), &decided, &NO_HOLD, &NO_LATER);
    assert!(rec.is_none() && matches!(out, Settled::Slashed { taken, .. } if taken == 100 * KAS), "a part: no record");
}

/// Found while 3.7 was attacked: the window cut to thirty days before its end begins after a lie told late of an old time
/// (an option's day, whose table serves thirty days): the lie's own frozen statement is outside it.
#[test]
fn a_window_cut_to_thirty_days_misses_a_lie_of_an_old_day() {
    let w = world();
    let mut old = committee(&w, [12; 4]);
    old.s.from = (T0 + W_MAX) / E * E + E;
    old.s.last = table_hash(&old.s.members);
    let (ch, cid, sg) = charged(&w, &Staked::Member(&old, 0), &w.members[0], &w.market.id(), T0, LIE, &w.b);
    let held = after(&sg, old.s.charged(0, &cid).expect("held"));
    let decided = refuted_with(&w, &ch, 20);
    let (_, rec, _) = settled(&w, &Staked::Member(&held, 0), &decided, &NO_HOLD, &NO_LATER);
    let rec = rec.expect("a record");
    assert!(rec.first > T0 && rec.first == rec.end - W_MAX, "the record begins after the time it was written for");
}

// ---------------------------------------------------------------- the family

#[test]
fn the_struck_family_is_pinned() {
    use sha2::{Digest, Sha256};
    let sha = |b: &[u8]| Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect::<String>();
    let norm = |s: &str| s.replace("\r\n", "\n");
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../contracts");
    let m: serde_json::Value = serde_json::from_str(kpf_protocol::committee_artifacts::struck_manifest_text()).expect("manifest");
    for (name, text) in kpf_protocol::committee_artifacts::struck_artifact_texts() {
        assert_eq!(m["contracts"][name]["artifact_sha256"].as_str(), Some(sha(norm(text).as_bytes()).as_str()), "{name}");
    }
    let sums = std::fs::read_to_string(root.join("artifacts/committee-struck/SHA256SUMS")).expect("SHA256SUMS");
    let mut seen = 0;
    for line in sums.lines() {
        let (h, path) = line.split_once("  ").expect("a sum's line");
        let text = norm(&std::fs::read_to_string(root.join(path)).unwrap_or_else(|e| panic!("{path}: {e}")));
        assert_eq!(h, sha(text.as_bytes()), "{path}");
        seen += 1;
    }
    assert_eq!(seen, 2 + 3 + 1, "two sources, three artifacts and the manifest");
    let (pre, suf) = kpf_protocol::hold_artifacts::struck_parts();
    assert_eq!(m["struck"]["pre"].as_str(), Some(kpf_protocol::error::to_hex(pre).as_str()), "the record's script the hold reads");
    assert_eq!(m["struck"]["suf"].as_str(), Some(kpf_protocol::error::to_hex(suf).as_str()));
    // Each object decodes to its own family; the record to itself (its committee the id it is under).
    let w = world();
    let c = committee(&w, [12; 4]);
    for (what, p) in [("plain", CommitteeParams::testnet()), ("day", CommitteeParams { charge: Family::Day.of(struck_params().charge), ..struck_params() }), ("struck", struck_params())] {
        let r = Committee { p, ..c.s };
        match CObj::decode(&CObj::Committee(r).redeem()) {
            Ok(CObj::Committee(back)) => assert_eq!(back, r, "{what}"),
            x => panic!("{what}: {x:?}"),
        }
        let x = Exit::of([7; 32], KAS, 1, &p);
        match CObj::decode(&CObj::Exit(x).redeem()) {
            Ok(CObj::Exit(back)) => assert_eq!(back, x, "{what}"),
            x => panic!("{what}: {x:?}"),
        }
        let ch = Charge::new(CID, [7; 32], [8; 32], [2; 32], T0, P10, KAS, p.charge);
        match CObj::decode(&CObj::Charge(ch).redeem()) {
            Ok(CObj::Charge(back)) => assert_eq!(back, ch, "{what}"),
            x => panic!("{what}: {x:?}"),
        }
    }
    let r = Struck { committee: [0; 32], market: [0xc0; 32], first: T0, end: T0 + 3 * E };
    assert_eq!(CObj::decode(&r.script()).ok(), Some(CObj::Struck(r)));
    // A struck committee writes day tables, and its exit time is a day at the least.
    assert!(struck_params().writes_days());
    assert!(CommitteeParams { exit: STRUCK_EXIT_MIN - 1, ..struck_params() }.check().is_err());
    assert!(ChargeParams { days: false, ..struck_params().charge }.check().is_err());
    let _ = (RECORD_VALUE, W_MAX);
}
