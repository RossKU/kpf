//! The committee's side of the hold at the engine (docs/DESIGN-STAKE-CAP.md 5.3, docs/DESIGN-PQ.md 3.7, decisions 330 to
//! 340): the committee whose every slash writes the committee's record of the refuted price (`KpfCommitteeStruck`,
//! `KpfExitStruck`, `KpfChargeStruck`, `KpfChargeSeal`), and the record voiding what a lie decided. Every transaction is
//! the builders', signed and run in the rusty-kaspa engine; a forgery is the same with one rule broken.
//!
//! - The hold with this committee (DESIGN-STAKE-CAP 10.4): `a_lie_is_frozen_struck_and_voided`,
//!   `the_shield_is_frozen_and_voided_the_same`.
//! - The ways past the record of docs/DESIGN-PQ.md 2.3, each run on the scripts before decision 330 in the commit
//!   `e0e3eea8`, where every one of them left the lie paid, and here refused or a record: `a_liar_that_forfeits_itself_...`
//!   (the first way), `a_charged_liar_that_forfeits_itself_...`, `two_refuted_charges_...` (the second),
//!   `charges_of_the_liars_own_...` (the third, and nine of them), `a_liar_that_contests_first_...` (the fourth),
//!   `no_record_of_a_time_before_the_join` (its price); and of 3.7: `a_member_emptied_before_the_lie_...` (A1),
//!   `a_top_up_does_not_raise_the_bar` (A2), `a_lie_of_an_old_day_is_in_its_record` (A3), `an_exits_window_...` (A4),
//!   `a_charge_is_settled_against_its_own_stake` (331).
//! - The scripts line by line: `a_slash_holds_every_output`, `a_forfeit_holds_every_output`, `a_seal_is_the_committees`,
//!   `the_seal_leaves_only_with_its_charge`, `s8_no_reader_of_the_committees_id_takes_the_record`,
//!   `decision_261_the_window_ends_where_the_members_signature_counts_no_more`.
//! - The honest paths: `an_upheld_and_a_lapsed_charge_leave_the_stake`, `a_join_and_an_outbid_write_the_terms`,
//!   `no_stake_makes_a_slash_no_block_takes`, `the_committee_family_pays_on_the_mass_a_block_counts`.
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
use kpf_protocol::committee_build::{self as cb, CObj, CWhich, Ended, Settled, Staked, COMMITTEE_CARRIER};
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
use kpf_protocol::tx::{p2pk_spk, Arg, KeySet, KeyUtxo, MIN_FEE_RATE};

/// A number as an argument of eight bytes.
fn b8(v: i64) -> Arg {
    Arg::V(silverscript_abi::ArtifactValue::Bytes(kpf_protocol::state::sm8(v).to_vec()))
}

/// The address of a redeem script.
fn p2sh_spk(redeem: &[u8]) -> kaspa_consensus_core::tx::ScriptPublicKey {
    kpf_protocol::tx::p2sh_spk(redeem)
}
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
        kpf_protocol::split::any(&self.scripts, name).unwrap_or_else(|| panic!("{name}"))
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
    let (g, lib) = bilateral_lib_genesis(1, 13 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = bilateral_lib_scripts(&gs.tx, 3_000);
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
    let mut holds = NO_HOLDS;
    for (i, wt) in weights.iter().enumerate().filter(|(_, wt)| **wt > 0) {
        table[i] = Member { key: xk(&w.members[i]), weight: wt * KAS };
        holds[i] = StakeTerms { first: 3_000, born: 100 + i as i64, base: wt * KAS, open: 0 }.bytes();
    }
    let total: i64 = weights.iter().sum::<i64>() * KAS;
    OLive { s: Committee { p: struck_params(), from: 3_000, members: table, holds, last: [0; 32] }, value: total as u64 + COMMITTEE_CARRIER, id: Some(Hash::from_bytes(CID)), op: op(400), daa: 3_000 }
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

/// The market of a lie nobody asks about: another of the committee's.
const OTHER: [u8; 32] = [0xc7; 32];

/// A charge filed: the charge, its seal, and the transaction that wrote them.
struct Filed {
    ch: OLive<Charge>,
    seal: OLive<Seal>,
    sg: OSigned,
}

/// The charge of `stake_of` for `price` of `market` at `t0` signed by `signer`, its author `pay`, landed at `CHARGED`.
fn filed(w: &W, stake_of: &Staked, signer: &Keypair, market: &[u8; 32], t0: i64, price: i64, pay: &Keypair) -> Filed {
    let sp = sign_price(signer, &CID, market, t0, price);
    let f = w.coin(&w.f);
    let (b, c, cid) = cb::charge(stake_of, market, &sp, xk(pay), &f, &xk(&w.f), MIN_FEE_RATE).expect("the charge");
    let sg = w.ok("a charge", &b);
    let seal = stake_of.seal(cid.as_bytes()).expect("the struck family's charge has a seal");
    assert_eq!((sg.tx.outputs[2].script_public_key.clone(), sg.tx.outputs[2].covenant.map(|x| x.covenant_id)), (CObj::Seal(seal).spk(), Some(Hash::from_bytes(CID))), "the seal, under the committee's id");
    Filed { ch: nth(&sg, 1, c, CHARGED), seal: nth(&sg, 2, seal, CHARGED), sg }
}

/// The charge of member `i` of `c` for the lie at T0, B its author, and the committee after it.
fn lie_charged(w: &W, c: &OLive<Committee>, i: usize) -> (Filed, OLive<Committee>) {
    let x = filed(w, &Staked::Member(c, i), &w.members[i], &w.market.id(), T0, LIE, &w.b);
    let c2 = member_charged(c, i, &x);
    (x, c2)
}

/// The committee after the charge `x` of its member `i`.
fn member_charged(c: &OLive<Committee>, i: usize, x: &Filed) -> OLive<Committee> {
    nth(&x.sg, 0, c.s.charged(i, &[0; 32]).expect("one charge more"), CHARGED)
}

/// The charge `ch` contested with a judge stake of `no` KAS on NO, and answered with `yes` on YES where that is not 0:
/// decided, landed at `DECIDED`.
fn judged(w: &W, ch: &OLive<Charge>, no: i64, yes: i64) -> OLive<Charge> {
    let opener = stake(w, no);
    let f = w.coin(&w.f);
    let (b, c2, dsp) = cb::charge_contest(ch, &opener, 50_000_000, &f, &xk(&w.f), MIN_FEE_RATE).expect("the contest");
    let sg = w.ok("the contest", &b);
    let contested = nth(&sg, 0, c2, CHARGED + 50);
    let mut dispute = nth(&sg, 2, dsp, CHARGED + 50);
    if yes > 0 {
        let answer = stake(w, yes);
        let f = w.coin(&w.f);
        let (b, d2) = kpf_protocol::oracle_build::deposit(&dispute, kpf_protocol::judge::YES, &[answer], &f, &xk(&w.f), MIN_FEE_RATE, &kpf_protocol::oracle_build::Trust::Untraced).expect("the answer");
        dispute = nth(&w.ok("the answer on YES", &b), 0, d2, CHARGED + 60);
    }
    let f = w.coin(&w.f);
    let (b, c3, _) = cb::charge_decide(&dispute, &contested, &f, &xk(&w.f), MIN_FEE_RATE).expect("the verdict");
    let sg = w.ok("the verdict", &b);
    assert_eq!(c3.status, if yes > 0 { CHARGE_UPHELD } else { CHARGE_REFUTED });
    nth(&sg, 1, c3, DECIDED)
}

/// The settle of the charge `ch` with its seal against `stake_of`, built.
fn end_built(w: &W, stake_of: &Staked, ch: &OLive<Charge>, seal: &OLive<Seal>) -> (OBuilt, Ended) {
    let f = w.coin(&w.f);
    cb::charge_end(stake_of, ch, seal, DECIDED + 50, &f, &xk(&w.f), MIN_FEE_RATE).expect("the settle")
}

/// What a refuted charge did: run, its record live.
struct Fell {
    taken: Taken,
    exit: OLive<Exit>,
    rec: OLive<Struck>,
    sg: OSigned,
}

/// The slash of the refuted charge `ch` against `stake_of`: run, a standard transaction, its record the committee's.
fn fallen(w: &W, what: &str, stake_of: &Staked, ch: &OLive<Charge>, seal: &OLive<Seal>) -> Fell {
    let (b, out) = end_built(w, stake_of, ch, seal);
    let sg = w.ok(what, &b);
    let Ended::Struck { stake, taken, exit, record } = out else { panic!("{what}: not refuted") };
    let (kx, kr) = if matches!(stake_of, Staked::Member(..)) { (2, 3) } else { (0, 2) };
    assert_eq!(sg.tx.outputs[kr].script_public_key, record.spk(), "{what}: the record");
    assert_eq!((sg.tx.outputs[kr].value as i64, sg.tx.outputs[kr].covenant.map(|x| x.covenant_id)), (RECORD_VALUE, Some(Hash::from_bytes(CID))), "{what}: 1 KAS under the committee's id");
    assert_eq!((record.committee, record.market, record.first), (CID, ch.s.market, ch.s.t0), "{what}: the charged market from the charged time");
    assert_eq!(exit.amount, stake - taken.taken, "{what}: the rest in the exit");
    assert!(exit.amount >= KAS, "{what}: never the last KAS");
    assert_eq!(burned(&sg), if taken.burned >= BURN_DUST { taken.burned.max(KAS / 10) } else { 0 }, "{what}: burned");
    // (A node of v2.3.0 relays what a block takes: 500,000 grams of storage mass. The heaviest here is that of a burn of
    // 0.1 KAS, 100,000 of its own.)
    assert!(sg.mass.storage <= 200_000 && sg.mass.compute <= 100_000, "{what}: {} of storage, {} of compute", sg.mass.storage, sg.mass.compute);
    Fell { taken, exit: nth(&sg, kx, exit, DECIDED + 60), rec: nth(&sg, kr, record, DECIDED + 60), sg }
}

/// The record a slash of member 0 of the committee `c` (rolled) writes: the slash run, the record live.
fn struck(w: &W, c: &OLive<Committee>) -> OLive<Struck> {
    let (x, held) = lie_charged(w, c, 0);
    let decided = judged(w, &x.ch, 20, 0);
    let fell = fallen(w, "the slash of a member of 12 KAS", &Staked::Member(&held, 0), &decided, &x.seal);
    assert_eq!(fell.taken, Taken { taken: 11 * KAS, back: KAS, reward: 12 * KAS / 10, burned: 10 * KAS - 12 * KAS / 10 });
    assert_eq!(fell.rec.s.end, held.s.from + E - 1, "the end of the tables of the committee's last roll (decision 261)");
    fell.rec
}

/// Refused with one output of the transaction `b` changed by `edit`, by its input `i`.
fn edited(w: &W, what: &str, b: &OBuilt, i: usize, edit: impl FnOnce(&mut OBuilt)) {
    let mut forged = b.clone();
    edit(&mut forged);
    w.refused_at(what, &forged, i);
}

/// `b` with its input `at` spending `o`, the object `obj` with the entry `entry` and `args`.
#[allow(clippy::too_many_arguments)]
fn swapped<T>(b: &OBuilt, at: usize, o: &OLive<T>, which: CWhich, redeem: Vec<u8>, entry: &'static str, args: Vec<Arg>) -> OBuilt {
    let mut c = b.clone();
    c.tx.inputs[at].previous_outpoint = o.op;
    c.entries[at] = UtxoEntry::new(o.value, p2sh_spk(&redeem), o.daa, false, o.id);
    c.plans[at] = OPlan::Contract { which: OWhich::C(which), redeem, entry, args };
    c
}

/// An output of `b` taken out.
fn without(b: &mut OBuilt, k: usize) {
    b.tx.outputs.remove(k);
    b.output_labels.remove(k);
    b.change = b.change.map(|x| if x > k { x - 1 } else { x });
}

/// An output put into `b` at `k`.
fn with_output(b: &mut OBuilt, k: usize, o: TransactionOutput) {
    b.tx.outputs.insert(k, o);
    b.output_labels.insert(k, "put in".into());
    b.change = b.change.map(|x| if x >= k { x + 1 } else { x });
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
    Stood { again: nth(&sg, 0, st.marked(2), ANSWERED), shown: tb::bilateral_shown(&on), said: tk.said(), leg: on.leg_bytes_at(0) }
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
    Stood { again: nth(&sg, 0, st.marked(2), ANSWERED), shown: on.shown(), said: tk.said(), leg: on.x.leg_bytes_at(0) }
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
    // (What each answer RIGHT kept of a dispute's bond: one, or two where the price was disputed after a shield.)
    let kept = s.again.value as i64 - st.held - st.bond;
    assert!(kept == st.bond - ANSWER_PAY || kept == 2 * (st.bond - ANSWER_PAY));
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
    let rec = struck(&w, &c);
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
/// 1,144 DAA for a block).
#[test]
fn the_committee_family_pays_on_the_mass_a_block_counts() {
    let w = world();
    let (c, _) = rolled(&w, &committee(&w, [12; 4]));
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
    let lie = cited(&w, &table, &[0, 1, 2], LIE);
    // A closes at the lie and disputes its own end at once; answered RIGHT by arithmetic, the statement stands again
    // with no price answered: it is not frozen (decision 354), B disputes its price, and the lying committee's note answers
    // that RIGHT.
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
    let open = nth(&sg, 0, st.marked(1), ANSWERED);
    let f = w.coin(&w.b);
    assert!(hold::freeze_tx(&w.lib, &open, &w.script("KpfStmtHold"), xk(&w.b), st.bond, w.payer(&w.b, &f)).is_err(), "its price never answered");
    let (b, q) = tb::bilateral_point(&w.lib, &open, &w.script("KpfStmtDisputePoint"), xk(&w.b), 2, w.payer(&w.b, &f)).expect("B disputes its price");
    let q = nth(&w.ok("the price disputed after the shield", &b), 0, q, ANSWERED + 10);
    let f = w.coin(&w.c);
    let (b, right) = tb::bilateral_answer_price(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerPrice"), (&w.script("KpfPriceCite"), &lie), xk(&w.c), w.payer(&w.c, &f), None).expect("the answer");
    assert!(right, "the lie is the committee's note");
    let sg = w.ok("the lie answered RIGHT", &b);
    let stood = Stood { again: nth(&sg, 0, st.marked(3), ANSWERED + 15), shown: tb::bilateral_shown(&on), said: tk.said(), leg: on.leg_bytes_at(0) };
    let fr = freeze(&w, &stood, &w.b);
    let rec = struck(&w, &c);
    voided(&w, "the void of the shield", &stood, &fr, &rec, &w.b);
}

// ---------------------------------------------------------------- the slash, line by line

/// Every output of a slash of a member and of an exit held: the committee without the member, the author's coins, the exit
/// of what is left with its other charges, the record, the burn. A member that joined with 12 KAS and topped up to 24:
/// NO's 20 KAS are taken and 4 stay in the exit. The day committee's slash writes no record, as built.
#[test]
fn a_slash_holds_every_output() {
    let w = world();
    let (c, _) = rolled(&w, &committee(&w, [12; 4]));
    let f = w.coin(&w.f);
    let (b, r) = cb::top_up(&OLive { daa: 0, ..c }, 0, 12 * KAS, &f, &xk(&w.f), MIN_FEE_RATE).expect("a top-up");
    let c = nth(&w.ok("a top-up to twice", &b), 0, r, 6_100);
    let (x, held) = lie_charged(&w, &c, 0);
    let (_, held) = {
        // (A second charge open on it: the exit carries it.)
        let y = filed(&w, &Staked::Member(&held, 0), &w.members[0], &OTHER, 6_200, 1, &w.a);
        let h2 = member_charged(&held, 0, &y);
        (y, h2)
    };
    assert_eq!(x.ch.s.at_stake, 12 * KAS, "charged at what it joined with");
    let decided = judged(&w, &x.ch, 20, 0);
    let (b, out) = end_built(&w, &Staked::Member(&held, 0), &decided, &x.seal);
    let Ended::Struck { taken, exit, record, .. } = out else { panic!("refuted") };
    assert_eq!((taken.taken, exit.amount, exit.terms().open, exit.until), (20 * KAS, 4 * KAS, 1, 8_999));
    w.ok("the slash of a member with another charge", &b);
    let after = b.created.iter().find_map(|(_, o, _)| if let kpf_protocol::oracle_build::OObj::C(CObj::Committee(r)) = o { Some(*r) } else { None }).expect("the committee");
    assert_eq!((after.members[0], after.holds[0]), (Member::EMPTY, NO_HOLD), "the membership ends");
    for (what, r) in [("the member left in its place", Committee { members: held.s.members, holds: held.s.holds, ..after }), ("the charges left in its place", Committee { holds: held.s.holds, ..after })] {
        edited(&w, what, &b, 0, |b| b.tx.outputs[0].script_public_key = CObj::Committee(r).spk());
    }
    edited(&w, "the committee a sompi short", &b, 0, |b| b.tx.outputs[0].value -= 1);
    edited(&w, "the author a sompi short", &b, 0, |b| b.tx.outputs[1].value -= 1);
    edited(&w, "the author another", &b, 0, |b| b.tx.outputs[1].script_public_key = p2pk_spk(&xk(&w.members[0])));
    let t = exit.terms();
    for (what, x) in [
        ("an exit of less", Exit { amount: exit.amount - 1, ..exit }),
        ("an exit released sooner", Exit { release: exit.release - 1, ..exit }),
        ("an exit whose tables end sooner", Exit { until: exit.until - 1, ..exit }),
        ("an exit whose tables end later", Exit { until: exit.until + 1, ..exit }),
        ("an exit with no charge open", Exit { hold: StakeTerms { open: 0, ..t }.bytes(), ..exit }),
        ("an exit with the settled charge still open", Exit { hold: StakeTerms { open: 2, ..t }.bytes(), ..exit }),
        ("an exit of another first time", Exit { hold: StakeTerms { first: t.first + 1, ..t }.bytes(), ..exit }),
        ("an exit of another birth", Exit { hold: StakeTerms { born: t.born + 1, ..t }.bytes(), ..exit }),
        ("an exit of a lower bar", Exit { hold: StakeTerms { base: t.base - 1, ..t }.bytes(), ..exit }),
        ("an exit of another key", Exit { key: xk(&w.a), ..exit }),
    ] {
        edited(&w, what, &b, 0, |b| b.tx.outputs[2].script_public_key = CObj::Exit(x).spk());
    }
    edited(&w, "the exit a sompi short", &b, 0, |b| b.tx.outputs[2].value -= 1);
    edited(&w, "the exit left out", &b, 0, |b| without(b, 2));
    edited(&w, "the record left out", &b, 0, |b| without(b, 3));
    for (what, r) in records_off(&record) {
        edited(&w, &format!("the record of {what}"), &b, 0, |b| b.tx.outputs[3].script_public_key = r.spk());
    }
    edited(&w, "the record a sompi below 1 KAS", &b, 0, |b| b.tx.outputs[3].value -= 1);
    edited(&w, "the record under no id", &b, 0, |b| b.tx.outputs[3].covenant = None);
    edited(&w, "a second record", &b, 0, |b| {
        let o = b.tx.outputs[3].clone();
        with_output(b, 4, o);
    });
    edited(&w, "a sompi of the burn kept", &b, 0, |b| b.tx.outputs.last_mut().expect("the burn").value -= 1);

    // The exit's: it goes on with 1 KAS, and every output is held too.
    let f = w.coin(&w.f);
    let (bl, _, x) = cb::leave(&OLive { daa: 0, ..c.clone() }, 1, &f, &xk(&w.f), MIN_FEE_RATE).expect("member 1 leaves");
    assert_eq!(CWhich::exit(&x), CWhich::ExitStruck, "the struck committee's exit");
    let xl = nth(&w.ok("a member leaves", &bl), 1, x, 6_100);
    let y = filed(&w, &Staked::Exit(&xl), &w.members[1], &w.market.id(), T0, LIE, &w.b);
    let xh = nth(&y.sg, 0, xl.s.charged(&[0; 32]).expect("held"), CHARGED);
    let decided = judged(&w, &y.ch, 20, 0);
    let (b, out) = end_built(&w, &Staked::Exit(&xh), &decided, &y.seal);
    let Ended::Struck { taken, exit, record, .. } = out else { panic!("refuted") };
    assert_eq!((taken.taken, exit.amount, exit.terms().open, record.end), (11 * KAS, KAS, 0, 8_999));
    w.ok("the exit's slash that writes the record", &b);
    edited(&w, "the exit left out of its slash", &b, 0, |b| without(b, 0));
    edited(&w, "the exit a sompi short of its KAS", &b, 0, |b| b.tx.outputs[0].value -= 1);
    edited(&w, "the exit's author a sompi short", &b, 0, |b| b.tx.outputs[1].value -= 1);
    for (what, x) in [("still charged", xh.s), ("of another end", Exit { until: exit.until + 1, ..exit }), ("of less", Exit { amount: KAS - 1, ..exit })] {
        edited(&w, &format!("the exit after its slash {what}"), &b, 0, |b| b.tx.outputs[0].script_public_key = CObj::Exit(x).spk());
    }
    for (what, r) in records_off(&record) {
        edited(&w, &format!("the exit's record of {what}"), &b, 0, |b| b.tx.outputs[2].script_public_key = r.spk());
    }
    edited(&w, "the exit's record left out", &b, 0, |b| without(b, 2));

    // The day committee's slash that empties writes none, as built.
    let mut day = committee(&w, [12; 4]);
    day.s.p.charge.struck = false;
    day.s.holds = NO_HOLDS;
    let sp = sign_price(&w.members[0], &CID, &w.market.id(), T0, LIE);
    let f = w.coin(&w.f);
    let (b, ch, cid) = cb::charge(&Staked::Member(&day, 0), &w.market.id(), &sp, xk(&w.b), &f, &xk(&w.f), MIN_FEE_RATE).expect("the charge");
    let sg = w.ok("the day committee's charge, as built", &b);
    let held = nth(&sg, 0, day.s.charged(0, &cid.as_bytes()).expect("held"), CHARGED);
    let decided = judged(&w, &nth(&sg, 1, ch, CHARGED), 20, 0);
    let f = w.coin(&w.f);
    let (b, out) = cb::charge_settle(&Staked::Member(&held, 0), &decided, &NO_HOLD, &NO_LATER, DECIDED + 50, &f, &xk(&w.f), MIN_FEE_RATE).expect("the day committee's slash");
    assert_eq!(out, Settled::Slashed { stake: 12 * KAS, taken: 12 * KAS, reward: 12 * KAS / 10, burned: 12 * KAS - 12 * KAS / 10 });
    w.ok("the day committee's slash, as built", &b);
}

/// A record with one thing off.
fn records_off(r: &Struck) -> Vec<(&'static str, Struck)> {
    vec![
        ("a window that begins later", Struck { first: r.first + 1, ..*r }),
        ("a window that begins sooner", Struck { first: r.first - 1, ..*r }),
        ("a window that ends sooner", Struck { end: r.end - 1, ..*r }),
        ("a window that ends later", Struck { end: r.end + 1, ..*r }),
        ("another market", Struck { market: [0xc1; 32], ..*r }),
    ]
}

/// Decision 261 of docs/DESIGN-STAKE-CAP.md (live run 59, finding 5): a member's record ends at the end of the epoch
/// tables of its committee's last roll before the slash, the last time its signature counts. A roll between the verdict
/// and the slash (a charge does not suspend a member) carries it an epoch on, and the window with it.
#[test]
fn decision_261_the_window_ends_where_the_members_signature_counts_no_more() {
    let w = world();
    let (c, _) = rolled(&w, &committee(&w, [12; 4]));
    assert_eq!(c.s.from, 6_000);
    let (x, held) = lie_charged(&w, &c, 0);
    let decided = judged(&w, &x.ch, 20, 0);
    let fell = fallen(&w, "the slash, its window to 8,999", &Staked::Member(&held, 0), &decided, &x.seal);
    assert_eq!((fell.rec.s.first, fell.rec.s.end), (T0, 8_999), "no roll since: the end of the tables of [3,000, 9,000)");
    let f = w.coin(&w.f);
    let (bl, again, t, _) = cb::roll_days(&held, 1, &f, &xk(&w.f), MIN_FEE_RATE).expect("a roll of the held committee");
    assert_eq!((t.from, t.until), (6_000, 12_000), "its tables reach an epoch back: the members as at the last roll");
    assert!(t.members.iter().any(|m| m.key == xk(&w.members[0]) && m.weight == 12 * KAS), "the charged member listed, its whole stake");
    let held2 = nth(&w.ok("a roll between the verdict and the slash", &bl), 0, again, 9_010);
    let (b, out) = end_built(&w, &Staked::Member(&held2, 0), &decided, &x.seal);
    let Ended::Struck { record, exit, .. } = out else { panic!("refuted") };
    assert_eq!((record.first, record.end, exit.until), (T0, 11_999, 11_999), "to the end of the tables of the roll before it");
    w.ok("the slash after a roll, its window to 11,999", &b);
    edited(&w, "the window of the tables before, after a roll", &b, 0, |b| b.tx.outputs[3].script_public_key = Struck { end: 8_999, ..record }.spk());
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
    let rec = struck(&w, &c);
    // KpfChargeStruck.settle with the record in place of the committee that holds the charge: refused by the charge.
    let (x, held) = lie_charged(&w, &c, 1);
    let decided = judged(&w, &x.ch, 20, 0);
    let (b, _) = end_built(&w, &Staked::Member(&held, 1), &decided, &x.seal);
    w.refused_at("the charge settled beside the record in place of its committee", &record_in_place(&b, 0, &rec), 1);
    // The committee's slash beside a record read: refused (the committee and the seal are the only inputs of the id).
    w.refused_at("the committee's slash beside the record", &record_beside(&b, &rec), 0);
    let c2 = c.clone();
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

// ---------------------------------------------------------------- the seal (decision 330)

/// A charge is the committee's own by its seal alone: a charge a stranger wrote by a genesis, whatever it says, is
/// settled beside no seal; the seal of another charge, of another stake, or an output of the seal's script under
/// another id, is refused.
#[test]
fn a_seal_is_the_committees() {
    let w = world();
    let (c, _) = rolled(&w, &committee(&w, [12; 4]));
    let (x, held) = lie_charged(&w, &c, 0);
    let y = filed(&w, &Staked::Member(&held, 1), &w.members[1], &OTHER, 6_200, 1, &w.a);
    let held = member_charged(&held, 1, &y);
    let decided = judged(&w, &x.ch, 20, 0);
    let (b, _) = end_built(&w, &Staked::Member(&held, 0), &decided, &x.seal);
    w.ok("the slash beside its own seal", &b);
    // The model refuses another charge's seal; so does the committee.
    let f = w.coin(&w.f);
    assert!(cb::charge_end(&Staked::Member(&held, 0), &decided, &y.seal, DECIDED + 50, &f, &xk(&w.f), MIN_FEE_RATE).is_err());
    let settle = vec![b8(1)];
    w.refused_at("the slash beside the seal of another charge", &swapped(&b, 2, &y.seal, CWhich::Seal, CObj::Seal(y.seal.s).redeem(), "settle", settle.clone()), 0);
    let other = OLive { s: Seal { born: x.seal.s.born + 1, ..x.seal.s }, op: op(w.k()), ..x.seal.clone() };
    w.refused_at("the slash beside a seal of another stake", &swapped(&b, 2, &other, CWhich::Seal, CObj::Seal(other.s).redeem(), "settle", settle.clone()), 0);
    let strange = OLive { id: Some(Hash::from_bytes([0x77; 32])), op: op(w.k()), ..x.seal.clone() };
    w.refused_at("the slash beside a seal under another id", &swapped(&b, 2, &strange, CWhich::Seal, CObj::Seal(strange.s).redeem(), "settle", settle.clone()), 0);
    let none = OLive { id: None, op: op(w.k()), ..x.seal.clone() };
    w.refused_at("the slash beside a seal under no id", &swapped(&b, 2, &none, CWhich::Seal, CObj::Seal(none.s).redeem(), "settle", settle), 0);
    // A charge of a stranger's own writing, refuted by its own word, under an id of its own: no seal names it.
    let made = OLive { id: Some(Hash::from_bytes([0x78; 32])), op: op(w.k()), ..decided.clone() };
    w.refused_at("a made-up charge beside another's seal", &swapped(&b, 1, &made, CWhich::ChargeStruck, CObj::Charge(made.s).redeem(), "settle", vec![b8(0)]), 0);
    // The charge that writes no seal, another's, or a second one: refused by the committee.
    let sp = sign_price(&w.members[2], &CID, &w.market.id(), T0, LIE);
    let f = w.coin(&w.f);
    let (b, _, _) = cb::charge(&Staked::Member(&held, 2), &w.market.id(), &sp, xk(&w.b), &f, &xk(&w.f), MIN_FEE_RATE).expect("the charge");
    w.ok("a third charge", &b);
    edited(&w, "a charge without its seal", &b, 0, |b| without(b, 2));
    edited(&w, "a charge with the seal of another", &b, 0, |b| b.tx.outputs[2].script_public_key = CObj::Seal(x.seal.s).spk());
    edited(&w, "a seal a sompi below 1 KAS", &b, 0, |b| b.tx.outputs[2].value -= 1);
    edited(&w, "a charge with two seals", &b, 0, |b| {
        let o = b.tx.outputs[2].clone();
        with_output(b, 3, o);
    });
    edited(&w, "a charge not counted", &b, 0, |b| b.tx.outputs[0].script_public_key = CObj::Committee(held.s).spk());
    let low = Charge { at_stake: 1, ..b.created.iter().find_map(|(_, o, _)| if let kpf_protocol::oracle_build::OObj::C(CObj::Charge(c)) = o { Some(*c) } else { None }).expect("the charge") };
    edited(&w, "a charge of a lower stake", &b, 0, |b| b.tx.outputs[1].script_public_key = CObj::Charge(low).spk());
}

/// The seal is spent only where its charge leaves for good: not alone, not beside the charge's contest or its verdict, not
/// beside the judge's pool of the same id (which closes with no output of it), nor beside a record read, where an output
/// under the committee's id would be anyone's.
#[test]
fn the_seal_leaves_only_with_its_charge() {
    let w = world();
    let (c, _) = rolled(&w, &committee(&w, [12; 4]));
    let rec = struck(&w, &c);
    let (x, held) = lie_charged(&w, &c, 1);
    let beside = |b: &OBuilt, cb: i64| -> OBuilt {
        let mut n = b.clone();
        n.tx.inputs.push(TransactionInput::new_with_compute_budget(x.seal.op, vec![], 0, 0));
        n.entries.push(UtxoEntry::new(x.seal.value, CObj::Seal(x.seal.s).spk(), x.seal.daa, false, x.seal.id));
        n.plans.push(OPlan::Contract { which: OWhich::C(CWhich::Seal), redeem: CObj::Seal(x.seal.s).redeem(), entry: "settle", args: vec![b8(cb)] });
        n.input_labels.push("the seal".into());
        n
    };
    let opener = stake(&w, 20);
    let f = w.coin(&w.f);
    let (b, c2, dsp) = cb::charge_contest(&x.ch, &opener, 50_000_000, &f, &xk(&w.f), MIN_FEE_RATE).expect("the contest");
    let sg = w.ok("the contest", &b);
    let k = b.tx.inputs.len();
    w.refused_at("the seal beside the contest", &beside(&b, 0), k);
    let (contested, dispute, receipt) = (nth(&sg, 0, c2, CHARGED + 50), nth(&sg, 2, dsp, CHARGED + 50), nth(&sg, 1, Js::receipt(xk(&w.j), judge(), kpf_protocol::judge::NO, 20 * KAS, 0, CHARGED as i64), CHARGED + 50));
    let f = w.coin(&w.f);
    let (b, c3, pool) = cb::charge_decide(&dispute, &contested, &f, &xk(&w.f), MIN_FEE_RATE).expect("the verdict");
    let sg = w.ok("the verdict", &b);
    let k = b.tx.inputs.len();
    w.refused_at("the seal beside the verdict", &beside(&b, 1), k);
    let decided = nth(&sg, 1, c3, DECIDED);
    let f = w.coin(&w.f);
    let (b, paid) = kpf_protocol::oracle_build::pool_settle(&nth(&sg, 0, pool, DECIDED), &[receipt], &f, &xk(&w.f), MIN_FEE_RATE).expect("the pool pays");
    let sg = w.ok("the pool pays its receipt", &b);
    let b = kpf_protocol::oracle_build::pool_close(&nth(&sg, 0, paid, DECIDED + 10), &xk(&w.f), MIN_FEE_RATE).expect("the pool closes");
    w.ok("the pool closes", &b);
    let k = b.tx.inputs.len();
    w.refused_at("the seal beside the judge's pool closing", &beside(&b, 0), k);
    // Beside a record read, the charge not there, one output of the committee's id anyone's: a second record.
    let f = w.coin(&w.f);
    let mut b = cb::struck_copy(&rec, &f, &xk(&w.f), MIN_FEE_RATE).expect("a copy");
    if let OPlan::Contract { entry, .. } = &mut b.plans[0] {
        *entry = "read";
    }
    b.tx.outputs[1].script_public_key = Struck { first: 0, end: i64::MAX / 4, ..rec.s }.spk();
    let k = b.tx.inputs.len();
    w.refused_at("a record of anyone's writing beside the seal and a record read", &beside(&b, 1), k);
    // And it settles with its charge.
    fallen(&w, "the slash, the seal with its charge", &Staked::Member(&held, 1), &decided, &x.seal);
}

// ---------------------------------------------------------------- docs/DESIGN-PQ.md 2.3 and 3.7: the ways past the record

/// The frozen lie of P183 with a record that holds its time: voided, the position back.
fn undone(w: &W, what: &str, lie: &Stood, fr: &OLive<Frozen>, rec: &OLive<Struck>) {
    assert!(rec.s.voids(&lie.again.s, &lie.leg), "{what}: the record holds the lie");
    voided(w, what, lie, fr, rec, &w.b);
}

/// The proof of two prices of one time a liar signs against itself.
fn own_proof(w: &W, i: usize) -> (SignedPrice, SignedPrice) {
    (sign_price(&w.members[i], &CID, &OTHER, 1, 1), sign_price(&w.members[i], &CID, &OTHER, 1, 2))
}

/// Member `i` of `c` forfeits itself: the committee after it and its exit.
fn self_forfeit(w: &W, c: &OLive<Committee>, i: usize) -> (OLive<Committee>, OLive<Exit>, OBuilt) {
    let (p, q) = own_proof(w, i);
    let f = w.coin(&w.f);
    let (b, r) = cb::forfeit_member(c, i, &OTHER, &p, &q, &f, &xk(&w.f), MIN_FEE_RATE).expect("its own proof");
    let sg = w.ok("a liar forfeits itself", &b);
    (nth(&sg, 0, r, CHARGED), nth(&sg, 1, c.s.forfeit_exit(i).expect("the exit"), CHARGED), b)
}

/// The first way (2.3, 1): the liar sends its own proof of two prices. Its place is empty, nine tenths are burned, and 1
/// KAS stays in its exit: charged there, its record voids the lie.
#[test]
fn a_liar_that_forfeits_itself_is_still_struck() {
    let w = world();
    let (c, table) = rolled(&w, &committee(&w, [12; 4]));
    let cite = cited(&w, &table, &[0, 1, 2], LIE);
    let lie = lie_183(&w, &cite);
    let fr = freeze(&w, &lie, &w.b);
    let (after, exit, _) = self_forfeit(&w, &c, 0);
    assert_eq!((after.s.members[0], exit.s.amount, exit.s.until, exit.s.release), (Member::EMPTY, KAS, 8_999, 9_000 + struck_params().exit));
    // Nobody ends it before its release, nor takes its last KAS.
    assert!(exit.s.withdraw(exit.s.release - 1).is_err() && exit.s.forfeit().is_err());
    let y = filed(&w, &Staked::Exit(&exit), &w.members[0], &w.market.id(), T0, LIE, &w.b);
    assert_eq!(y.ch.s.at_stake, 12 * KAS, "what it joined with, whatever is left (decision 342 of docs/DESIGN-STAKE-CAP.md)");
    let held = nth(&y.sg, 0, exit.s.charged(&[0; 32]).expect("held"), CHARGED);
    let decided = judged(&w, &y.ch, 20, 0);
    let fell = fallen(&w, "the slash of a liar that forfeited itself", &Staked::Exit(&held), &decided, &y.seal);
    assert_eq!((fell.taken, fell.exit.s.amount), (Taken { taken: 0, back: 0, reward: 0, burned: 0 }, KAS), "nothing left to take: the author's coin is the record's");
    undone(&w, "the lie of a liar that forfeited itself", &lie, &fr, &fell.rec);
}

/// The first way with a charge on it: the tenth stays under the charge in the exit, which it is settled against; forfeited
/// again and again down to 1 KAS, the record is written all the same.
#[test]
fn a_charged_liar_that_forfeits_itself_is_still_struck() {
    let w = world();
    for (weight, left) in [(12i64, 12 * KAS / 10), (30, 3 * KAS)] {
        let (c, _) = rolled(&w, &committee(&w, [weight, 12, 12, 12]));
        let (x, held) = lie_charged(&w, &c, 0);
        let (_, mut exit, _) = self_forfeit(&w, &held, 0);
        assert_eq!((exit.s.amount, exit.s.terms().open), (left, 1), "the tenth under its charge");
        if weight == 30 {
            let (p, q) = own_proof(&w, 0);
            let f = w.coin(&w.f);
            let b = cb::forfeit_exit(&exit, &OTHER, &p, &q, &f, &xk(&w.f), MIN_FEE_RATE).expect("again");
            exit = nth(&w.ok("again, of the exit", &b), 0, exit.s.forfeit_rest().expect("rest").expect("an exit"), CHARGED);
            assert_eq!(exit.s.amount, KAS);
        }
        let decided = judged(&w, &x.ch, weight.max(20), 0);
        let fell = fallen(&w, "the slash of a charged liar that forfeited itself", &Staked::Exit(&exit), &decided, &x.seal);
        assert_eq!((fell.rec.s.first, fell.rec.s.end, fell.exit.s.amount), (T0, 8_999, KAS));
    }
}

/// Every output of a forfeit held: the place emptied, the exit with 1 KAS (the tenth under open charges), the burn.
#[test]
fn a_forfeit_holds_every_output() {
    let w = world();
    let (c, _) = rolled(&w, &committee(&w, [30, 12, 12, 12]));
    let (_, exit, b) = self_forfeit(&w, &c, 0);
    let sg = b.sign(&w.keys).expect("signed");
    assert_eq!((exit.s.amount, burned(&sg)), (KAS, 27 * KAS), "of 30: 27 burned, 1 in the exit, 2 the sender's");
    edited(&w, "the exit left out of a forfeit", &b, 0, |b| without(b, 1));
    edited(&w, "the exit a sompi short", &b, 0, |b| b.tx.outputs[1].value -= 1);
    edited(&w, "a sompi of the burn kept", &b, 0, |b| b.tx.outputs.last_mut().expect("the burn").value -= 1);
    for (what, x) in [("released at once", Exit { release: 0, ..exit.s }), ("that no table listed", Exit { until: 0, ..exit.s }), ("of another key", Exit { key: xk(&w.a), ..exit.s })] {
        edited(&w, &format!("an exit {what}"), &b, 0, |b| b.tx.outputs[1].script_public_key = CObj::Exit(x).spk());
    }
    edited(&w, "the liar left in its place", &b, 0, |b| b.tx.outputs[0].script_public_key = CObj::Committee(c.s).spk());
    // Under an open charge the tenth stays, and nobody is paid.
    let (_, held) = lie_charged(&w, &c, 0);
    let (_, exit, b) = self_forfeit(&w, &held, 0);
    assert_eq!(exit.s.amount, 3 * KAS);
    edited(&w, "1 KAS under an open charge in the place of the tenth", &b, 0, |b| {
        b.tx.outputs[1].script_public_key = CObj::Exit(Exit { amount: KAS, ..exit.s }).spk();
        b.tx.outputs[1].value = KAS as u64;
    });
}

/// The second way (2.3, 2): two charges of one member refuted, each by an honest victim. Settled in either order, each
/// writes its record: the first against the member, the second against its exit. The first author has its coin and its
/// tenth, the second its bond.
#[test]
fn two_refuted_charges_write_two_records() {
    let w = world();
    let (c, _) = rolled(&w, &committee(&w, [12; 4]));
    let (x, c1) = lie_charged(&w, &c, 0);
    let y = filed(&w, &Staked::Member(&c1, 0), &w.members[0], &OTHER, 6_200, LIE, &w.a);
    let c2 = member_charged(&c1, 0, &y);
    assert_eq!(c2.s.terms(0).open, 2);
    let (dx, dy) = (judged(&w, &x.ch, 20, 0), judged(&w, &y.ch, 20, 0));
    for (first, fs, second, ss) in [(&dx, &x.seal, &dy, &y.seal), (&dy, &y.seal, &dx, &x.seal)] {
        let one = fallen(&w, "the first of two refuted charges", &Staked::Member(&c2, 0), first, fs);
        assert_eq!((one.taken.taken, one.taken.back, one.taken.reward, one.exit.s.terms().open), (11 * KAS, KAS, 12 * KAS / 10, 1));
        assert_eq!(paid_to(&one.sg, &first.s.pay_key), first.value as i64 + KAS + 12 * KAS / 10);
        let two = fallen(&w, "the second of two refuted charges", &Staked::Exit(&one.exit), second, ss);
        assert_eq!((two.taken.taken, two.exit.s.terms().open), (0, 0));
        assert_eq!(paid_to(&two.sg, &second.s.pay_key), second.value as i64, "its bond back");
        assert_ne!(one.rec.s.market, two.rec.s.market, "a record of each market");
    }
}

/// The third way (2.3, 3): the liar keeps charges of its own pending, one or nine of them, filed after the victim's. The
/// victim's is settled whatever was filed after it, and writes its record; the liar's lapse against its exit.
#[test]
fn charges_of_the_liars_own_hold_nothing_off() {
    let w = world();
    let (c, _) = rolled(&w, &committee(&w, [12; 4]));
    let (x, mut cur) = lie_charged(&w, &c, 0);
    let mut own = vec![];
    for k in 0..9 {
        let y = filed(&w, &Staked::Member(&cur, 0), &w.members[0], &OTHER, 6_200, 1 + k, &w.members[0]);
        cur = member_charged(&cur, 0, &y);
        own.push(y);
    }
    let decided = judged(&w, &x.ch, 20, 0);
    let fell = fallen(&w, "the slash with nine charges filed after it", &Staked::Member(&cur, 0), &decided, &x.seal);
    assert_eq!((fell.taken.taken, fell.exit.s.terms().open), (11 * KAS, 9));
    // Its own lapse, in any order, each bond and coin burned; the exit is free at the last.
    let mut exit = fell.exit;
    for y in own.iter().rev().step_by(2).chain(own.iter().rev().skip(1).step_by(2)) {
        let f = w.coin(&w.f);
        let (b, out) = cb::charge_end(&Staked::Exit(&exit), &y.ch, &y.seal, y.ch.daa + 300, &f, &xk(&w.f), MIN_FEE_RATE).expect("lapsed");
        assert_eq!(out, Ended::Cleared { bond_to_key: false });
        let sg = w.ok("a charge of its own lapsed", &b);
        assert_eq!(burned(&sg), 6 * KAS, "the bond of 5 and the seal's coin");
        exit = nth(&sg, 0, exit.s.clear_struck().expect("one less"), DECIDED + 400);
    }
    assert!(!exit.s.held());
}

/// The fourth way (2.3, 4): the liar contests the charge first with the judge's least stake. Refused where it is below
/// what the member joined with; with that much it is the honest side's contest.
#[test]
fn a_liar_that_contests_first_brings_the_whole_bar() {
    let w = world();
    let (c, _) = rolled(&w, &committee(&w, [30, 12, 12, 12]));
    let (x, held) = lie_charged(&w, &c, 0);
    assert_eq!(x.ch.s.contest_least(), 30 * KAS);
    let f = w.coin(&w.f);
    let low = stake(&w, 20);
    assert!(cb::charge_contest(&x.ch, &low, 50_000_000, &f, &xk(&w.f), MIN_FEE_RATE).is_err(), "the model refuses it");
    // The same contest as if the charge were of 20 KAS, run on the charge of 30.
    let light = OLive { s: Charge { at_stake: 20 * KAS, ..x.ch.s }, ..x.ch.clone() };
    let (b, c2, _) = cb::charge_contest(&light, &low, 50_000_000, &f, &xk(&w.f), MIN_FEE_RATE).expect("the contest of a lighter stake");
    let mut forged = swapped(&b, 0, &x.ch, CWhich::ChargeStruck, CObj::Charge(x.ch.s).redeem(), "contest", vec![b8(1), b8(2)]);
    forged.tx.outputs[0].script_public_key = CObj::Charge(Charge { at_stake: 30 * KAS, ..c2 }).spk();
    w.refused_at("a contest below the bar", &forged, 0);
    let decided = judged(&w, &x.ch, 30, 0);
    let fell = fallen(&w, "the slash after a contest of the liar's own", &Staked::Member(&held, 0), &decided, &x.seal);
    assert_eq!(fell.taken.taken, 29 * KAS, "all but 1 KAS");
}

/// The price of a record (2.3, P2): a stranger joins after an honest statement was frozen. No charge of it names a time
/// before the next epoch, so no record it buys holds the statement; from that epoch on it can be charged.
#[test]
fn no_record_of_a_time_before_the_join() {
    let w = world();
    let (c, table) = rolled(&w, &committee(&w, [12; 4]));
    let cite = cited(&w, &table, &[0, 1, 2, 3], P10);
    let honest = close_183(&w, &cite, P10);
    let stranger = kp(105);
    let least = struck_params().min_member_stake;
    let f = w.coin(&w.f);
    let (b, r, _) = cb::join(&c, 4, xk(&stranger), least, &f, &xk(&w.f), MIN_FEE_RATE).expect("the join");
    let sg = w.ok("a stranger joins for the least stake", &b);
    assert_eq!(r.terms(4), StakeTerms { first: 9_000, born: c.daa as i64, base: least, open: 0 });
    for (what, t) in [("a first time already begun", StakeTerms { first: 6_000, ..r.terms(4) }), ("another birth", StakeTerms { born: 1, ..r.terms(4) }), ("a lower bar", StakeTerms { base: 1, ..r.terms(4) }), ("a charge open", StakeTerms { open: 1, ..r.terms(4) })] {
        let mut r2 = r;
        r2.holds[4] = t.bytes();
        edited(&w, &format!("a join with {what}"), &b, 0, |b| b.tx.outputs[0].script_public_key = CObj::Committee(r2).spk());
    }
    let joined = nth(&sg, 0, r, 6_700);
    let m = w.market.id();
    let charge_at = |c: &OLive<Committee>, t0: i64| {
        let f = w.coin(&w.f);
        cb::charge(&Staked::Member(c, 4), &m, &sign_price(&stranger, &CID, &m, t0, LIE), xk(&stranger), &f, &xk(&w.f), MIN_FEE_RATE).map(|(b, _, _)| b)
    };
    assert!(charge_at(&joined, T0).is_err() && charge_at(&joined, 9_000).is_err(), "neither a time before it, nor one no table serves yet");
    // The engine: the charge built as if the stake had been there from 3,000, run on the committee as it is.
    let mut old = joined.clone();
    old.s.holds[4] = StakeTerms { first: 3_000, ..r.terms(4) }.bytes();
    let forged = |b: &OBuilt, to: &OLive<Committee>| {
        let mut n = b.clone();
        n.entries[0] = UtxoEntry::new(to.value, CObj::Committee(to.s).spk(), to.daa, false, to.id);
        if let OPlan::Contract { redeem, .. } = &mut n.plans[0] {
            *redeem = CObj::Committee(to.s).redeem();
        }
        n.tx.outputs[0].script_public_key = CObj::Committee(to.s.charged(4, &[0; 32]).expect("one more")).spk();
        n
    };
    let b = charge_at(&old, T0).expect("the charge of a stake that was there");
    w.ok("the charge of a stake that was there", &b);
    w.refused_at("a charge of a time before the join", &forged(&b, &joined), 0);
    // The committee rolled: its signature counts from 9,000, and the record holds nothing before.
    let f = w.coin(&w.f);
    let (bl, r2, t, _) = cb::roll_days(&joined, 1, &f, &xk(&w.f), MIN_FEE_RATE).expect("a roll");
    assert_eq!((t.from, t.until), (9_000, 12_000), "the table changed: its window is the new epoch alone");
    let next = nth(&w.ok("the roll that lists it", &bl), 0, r2, 9_010);
    for (what, t0) in [("the DAA before its first", 8_999), ("the DAA after the last table", 12_000)] {
        assert!(charge_at(&next, t0).is_err(), "{what}");
    }
    let mut wide = next.clone();
    wide.s.holds[4] = StakeTerms { first: 3_000, ..r.terms(4) }.bytes();
    w.refused_at("a charge a DAA before its first", &forged(&charge_at(&wide, 8_999).expect("built"), &next), 0);
    let mut later = next.clone();
    later.s.from += E;
    w.refused_at("a charge a DAA after the last table", &forged(&charge_at(&later, 12_000).expect("built"), &next), 0);
    let y = filed(&w, &Staked::Member(&next, 4), &stranger, &m, 9_000, LIE, &stranger);
    let held = member_charged(&next, 4, &y);
    let fell = fallen(&w, "the record a standing member buys", &Staked::Member(&held, 4), &judged(&w, &y.ch, 20, 0), &y.seal);
    assert!(!fell.rec.s.voids(&honest.again.s, &honest.leg), "it holds no statement of a time before");
    assert_eq!((fell.taken.burned, fell.exit.s.amount), (7 * KAS, KAS), "its price: 7 burned and 1 in the record of a least stake of 10");
}

/// A1 (3.7): emptied on another market before the lie, the member still signs in its epoch's tables; its exit is there to
/// be charged for the lie, and its record voids it.
#[test]
fn a_member_emptied_before_the_lie_is_charged_in_its_exit() {
    let w = world();
    let (c, table) = rolled(&w, &committee(&w, [12; 4]));
    let y = filed(&w, &Staked::Member(&c, 0), &w.members[0], &OTHER, 6_100, 1, &w.members[0]);
    let held = member_charged(&c, 0, &y);
    let fell = fallen(&w, "the slash the liar arranged", &Staked::Member(&held, 0), &judged(&w, &y.ch, 20, 0), &y.seal);
    let cite = cited(&w, &table, &[0, 1, 2], LIE);
    let lie = lie_183(&w, &cite);
    let fr = freeze(&w, &lie, &w.b);
    assert!(!fell.rec.s.voids(&lie.again.s, &lie.leg), "its own record is of another market");
    let x = filed(&w, &Staked::Exit(&fell.exit), &w.members[0], &w.market.id(), T0, LIE, &w.b);
    let exit = nth(&x.sg, 0, fell.exit.s.charged(&[0; 32]).expect("held"), CHARGED);
    let again = fallen(&w, "the slash of the emptied member's exit", &Staked::Exit(&exit), &judged(&w, &x.ch, 20, 0), &x.seal);
    undone(&w, "the lie of a member emptied before it", &lie, &fr, &again.rec);
}

/// A2 (3.7): a stake topped up after the lie. The bar stays what the member joined with, so the judge stake that was enough
/// is enough; the top-up is refused beyond twice.
#[test]
fn a_top_up_does_not_raise_the_bar() {
    let w = world();
    let (c, _) = rolled(&w, &committee(&w, [12; 4]));
    let rested = OLive { daa: 0, ..c };
    let f = w.coin(&w.f);
    assert!(cb::top_up(&rested, 0, 12 * KAS + 1, &f, &xk(&w.f), MIN_FEE_RATE).is_err(), "a sompi beyond twice");
    let (b, r) = cb::top_up(&rested, 0, 12 * KAS, &f, &xk(&w.f), MIN_FEE_RATE).expect("a top-up");
    let topped = nth(&w.ok("a top-up to twice", &b), 0, r, 6_100);
    let mut over = b.clone();
    if let OPlan::Contract { args, .. } = &mut over.plans[0] {
        args[1] = Arg::V(silverscript_abi::ArtifactValue::Int(12 * KAS + 1));
    }
    let mut r2 = r;
    r2.members[0].weight += 1;
    over.tx.outputs[0].script_public_key = CObj::Committee(r2).spk();
    over.tx.outputs[0].value += 1;
    w.refused_at("a top-up a sompi beyond twice", &over, 0);
    let (x, held) = lie_charged(&w, &topped, 0);
    let fell = fallen(&w, "the slash of a stake topped up after the lie", &Staked::Member(&held, 0), &judged(&w, &x.ch, 20, 0), &x.seal);
    assert_eq!((fell.taken.taken, fell.exit.s.amount), (20 * KAS, 4 * KAS), "NO's 20 taken, the rest in the exit");
}

/// A3 (3.7): a lie of an old day, told near the end of the thirty days its table serves: the record begins at that day.
#[test]
fn a_lie_of_an_old_day_is_in_its_record() {
    let w = world();
    let mut old = committee(&w, [12; 4]);
    old.s.from = (T0 + W_MAX) / E * E + E;
    old.s.last = table_hash(&old.s.members);
    let (x, held) = lie_charged(&w, &old, 0);
    let fell = fallen(&w, "the slash of a lie of an old day", &Staked::Member(&held, 0), &judged(&w, &x.ch, 20, 0), &x.seal);
    assert!(fell.rec.s.first == T0 && fell.rec.s.end - T0 > W_MAX, "thirty days and more");
}

/// A4 (3.7): an exit's record ends with the last table that listed it, whenever the verdict lands: before that end (a judge
/// faster than an epoch) or long after.
#[test]
fn an_exits_window_ends_with_its_last_table() {
    let w = world();
    let (c, _) = rolled(&w, &committee(&w, [12; 4]));
    let f = w.coin(&w.f);
    let (b, _, x) = cb::leave(&OLive { daa: 0, ..c }, 0, &f, &xk(&w.f), MIN_FEE_RATE).expect("a leave");
    let exit = nth(&w.ok("a leave", &b), 1, x, 6_100);
    for t0 in [9_000, 2_999] {
        let f = w.coin(&w.f);
        assert!(cb::charge(&Staked::Exit(&exit), &OTHER, &sign_price(&w.members[0], &CID, &OTHER, t0, 1), xk(&w.b), &f, &xk(&w.f), MIN_FEE_RATE).is_err(), "no table listed it at {t0}");
        // The engine: the charge of an exit that was listed at that time, run on this one.
        let wide = OLive { s: Exit { until: 9_000, hold: StakeTerms { first: 0, ..exit.s.terms() }.bytes(), ..exit.s }, ..exit.clone() };
        let (mut b, _, _) = cb::charge(&Staked::Exit(&wide), &OTHER, &sign_price(&w.members[0], &CID, &OTHER, t0, 1), xk(&w.b), &f, &xk(&w.f), MIN_FEE_RATE).expect("built");
        b.entries[0] = UtxoEntry::new(exit.value, CObj::Exit(exit.s).spk(), exit.daa, false, exit.id);
        if let OPlan::Contract { redeem, .. } = &mut b.plans[0] {
            *redeem = CObj::Exit(exit.s).redeem();
        }
        b.tx.outputs[0].script_public_key = CObj::Exit(exit.s.charged(&[0; 32]).expect("one more")).spk();
        w.refused_at("a charge of an exit at a time no table listed it", &b, 0);
    }
    let y = filed(&w, &Staked::Exit(&exit), &w.members[0], &w.market.id(), 8_999, LIE, &w.b);
    let held = nth(&y.sg, 0, exit.s.charged(&[0; 32]).expect("held"), CHARGED);
    let decided = judged(&w, &y.ch, 20, 0);
    assert!((decided.daa as i64) < 8_999, "the verdict landed before the tables end");
    let fell = fallen(&w, "the slash of an exit before its tables end", &Staked::Exit(&held), &decided, &y.seal);
    assert_eq!((fell.rec.s.first, fell.rec.s.end), (8_999, 8_999));
}

/// Decision 331: a liar that left once and joined again under the same key. The charge of its new stake is settled against
/// the new stake alone, not against the old exit, whose window ended before the lie.
#[test]
fn a_charge_is_settled_against_its_own_stake() {
    let w = world();
    let m = w.market.id();
    let (c, _) = rolled(&w, &committee(&w, [12; 4]));
    let f = w.coin(&w.f);
    let (b, r, x) = cb::leave(&OLive { daa: 0, ..c.clone() }, 0, &f, &xk(&w.f), MIN_FEE_RATE).expect("a leave");
    let sg = w.ok("the liar leaves", &b);
    let (left, exit) = (nth(&sg, 0, r, 6_100), nth(&sg, 1, x, 6_100));
    let f = w.coin(&w.f);
    let (b, r, _) = cb::join(&left, 0, xk(&w.members[0]), 12 * KAS, &f, &xk(&w.f), MIN_FEE_RATE).expect("a join");
    let joined = nth(&w.ok("and joins again", &b), 0, r, 6_200);
    assert_eq!((joined.s.terms(0).born, exit.s.terms().born, joined.s.terms(0).first), (6_100, 100, 9_000));
    let f = w.coin(&w.f);
    let (b, r, _, _) = cb::roll_days(&joined, 1, &f, &xk(&w.f), MIN_FEE_RATE).expect("a roll");
    let next = nth(&w.ok("a roll", &b), 0, r, 9_010);
    let x = filed(&w, &Staked::Member(&next, 0), &w.members[0], &m, 9_500, LIE, &w.b);
    let held = member_charged(&next, 0, &x);
    let own = filed(&w, &Staked::Exit(&exit), &w.members[0], &OTHER, 6_200, 1, &w.members[0]);
    let old = nth(&own.sg, 0, exit.s.charged(&[0; 32]).expect("held"), CHARGED);
    let (dx, down) = (judged(&w, &x.ch, 20, 0), judged(&w, &own.ch, 20, 0));
    // Against the old exit: the model refuses, and so does the exit.
    let f = w.coin(&w.f);
    assert!(cb::charge_end(&Staked::Exit(&old), &dx, &x.seal, DECIDED + 50, &f, &xk(&w.f), MIN_FEE_RATE).is_err());
    let (b, _) = end_built(&w, &Staked::Exit(&old), &down, &own.seal);
    let b = swapped(&b, 1, &dx, CWhich::ChargeStruck, CObj::Charge(dx.s).redeem(), "settle", vec![b8(0)]);
    let b = swapped(&b, 2, &x.seal, CWhich::Seal, CObj::Seal(x.seal.s).redeem(), "settle", vec![b8(1)]);
    w.refused_at("the charge of the new stake settled against the old exit", &b, 0);
    let fell = fallen(&w, "the charge of the new stake against it", &Staked::Member(&held, 0), &dx, &x.seal);
    assert_eq!((fell.rec.s.first, fell.rec.s.end), (9_500, 11_999));
}

// ---------------------------------------------------------------- the honest paths

/// An upheld charge leaves the stake as it was, the bond and the seal's coin to the charged key; a charge nobody contested
/// lapses, both burned; of a member and of an exit, in any order.
#[test]
fn an_upheld_and_a_lapsed_charge_leave_the_stake() {
    let w = world();
    let (c, _) = rolled(&w, &committee(&w, [12; 4]));
    let m = w.market.id();
    let a = filed(&w, &Staked::Member(&c, 0), &w.members[0], &m, T0, P10, &w.b);
    let c1 = member_charged(&c, 0, &a);
    let z = filed(&w, &Staked::Member(&c1, 0), &w.members[0], &m, T0, P10, &w.b);
    let c2 = member_charged(&c1, 0, &z);
    let upheld = judged(&w, &a.ch, 20, 30);
    let (b, out) = end_built(&w, &Staked::Member(&c2, 0), &upheld, &a.seal);
    assert_eq!(out, Ended::Cleared { bond_to_key: true });
    let sg = w.ok("an upheld charge cleared", &b);
    assert_eq!(paid_to(&sg, &xk(&w.members[0])), 6 * KAS, "the bond and the seal's coin");
    edited(&w, "the seal's coin kept", &b, 0, |b| b.tx.outputs[1].value -= 1);
    edited(&w, "the stake left charged", &b, 0, |b| b.tx.outputs[0].script_public_key = CObj::Committee(c2.s).spk());
    // Before the window passes a pending charge is not cleared; after it, it is, against the exit too.
    let f = w.coin(&w.f);
    assert!(cb::charge_end(&Staked::Member(&c2, 0), &z.ch, &z.seal, z.ch.daa + 299, &f, &xk(&w.f), MIN_FEE_RATE).is_err());
    let c3 = nth(&sg, 0, c2.s.clear_struck(0).expect("one less"), DECIDED);
    assert_eq!((c3.s.terms(0), c3.s.members[0]), (StakeTerms { open: 1, ..c.s.terms(0) }, c.s.members[0]));
    let f = w.coin(&w.f);
    let (b, _, x) = cb::leave(&OLive { daa: 0, ..c3 }, 0, &f, &xk(&w.f), MIN_FEE_RATE).expect("a charged member leaves");
    let exit = nth(&w.ok("a charged member leaves", &b), 1, x, DECIDED);
    assert!(exit.s.held() && exit.s.withdraw(exit.s.release).is_err(), "not withdrawn while a charge is open");
    let f = w.coin(&w.f);
    let (b, out) = cb::charge_end(&Staked::Exit(&exit), &z.ch, &z.seal, z.ch.daa + 300, &f, &xk(&w.f), MIN_FEE_RATE).expect("lapsed");
    assert_eq!(out, Ended::Cleared { bond_to_key: false });
    let sg = w.ok("a lapsed charge of an exit cleared", &b);
    let free = nth(&sg, 0, exit.s.clear_struck().expect("free"), DECIDED);
    let f = w.coin(&w.f);
    let b = cb::withdraw(&free, &f, &xk(&w.f), MIN_FEE_RATE).expect("the withdrawal");
    assert_eq!(paid_to(&w.ok("the exit withdrawn at its release", &b), &xk(&w.members[0])), 12 * KAS, "all of it");
    let mut early = b.clone();
    early.tx.lock_time -= 1;
    w.refused_at("a DAA before its release", &early, 0);
    // The held exit's withdrawal, forged: refused.
    let mut held = b.clone();
    held.entries[0] = UtxoEntry::new(exit.value, CObj::Exit(exit.s).spk(), exit.daa, false, exit.id);
    if let OPlan::Contract { redeem, .. } = &mut held.plans[0] {
        *redeem = CObj::Exit(exit.s).redeem();
    }
    w.refused_at("a withdrawal with a charge open", &held, 0);
}

/// A new committee from its genesis: a first member's signature counts from the epoch that runs (its tables are still to
/// come), a later one's from the next; a full table is outbid at its lightest place, whose stake goes to an exit with its
/// terms.
#[test]
fn a_join_and_an_outbid_write_the_terms() {
    let w = world();
    let mut c = OLive { s: Committee::empty(struck_params(), 3_000), value: COMMITTEE_CARRIER, id: Some(Hash::from_bytes(CID)), op: op(400), daa: 3_000 };
    for i in 0..15usize {
        let f = w.coin(&w.f);
        let who = kp(120 + i as u8);
        let (b, r, x) = cb::join(&c, i, xk(&who), (20 + i as i64) * KAS, &f, &xk(&w.f), MIN_FEE_RATE).expect("a join");
        assert!(x.is_none());
        assert_eq!(r.terms(i), StakeTerms { first: 3_000, born: c.daa as i64, base: (20 + i as i64) * KAS, open: 0 }, "before the first roll: the epoch that runs");
        c = nth(&w.ok("a join of a new committee", &b), 0, r, c.daa + 20);
    }
    let f = w.coin(&w.f);
    let (b, r, t, _) = cb::roll_days(&c, 1, &f, &xk(&w.f), MIN_FEE_RATE).expect("the first roll");
    assert_eq!(t.from, 3_000);
    let c = nth(&w.ok("the first roll", &b), 0, r, 6_000);
    let f = w.coin(&w.f);
    let (b, r, x) = cb::join(&c, 0, xk(&w.a), 21 * KAS, &f, &xk(&w.f), MIN_FEE_RATE).expect("the lightest outbid");
    let x = x.expect("its exit");
    assert_eq!((x.amount, x.until, x.terms()), (20 * KAS, 8_999, c.s.terms(0)));
    assert_eq!(r.terms(0), StakeTerms { first: 9_000, born: 6_000, base: 21 * KAS, open: 0 }, "after a roll: the next epoch");
    let sg = w.ok("the lightest outbid", &b);
    edited(&w, "the outbid stake kept", &b, 0, |b| b.tx.outputs[1].value -= 1);
    // (The mass of a transaction that spends and writes a committee of fifteen.)
    assert!(sg.mass.storage <= 100_000 && sg.mass.compute <= 100_000);
}

/// The heaviest slashes a liar can arrange, in blocks all the same (500,000 grams of storage mass): of the last member, the
/// committee left with its carrier alone, three outputs of 1 KAS under the id; and of a stake whose burn comes to three
/// hundredths of a KAS, which the sender makes a tenth.
#[test]
fn no_stake_makes_a_slash_no_block_takes() {
    let w = world();
    let (c, _) = rolled(&w, &committee(&w, [36, 0, 0, 0]));
    let (x, held) = lie_charged(&w, &c, 0);
    let decided = judged(&w, &x.ch, 36, 0);
    let fell = fallen(&w, "the slash of the last member", &Staked::Member(&held, 0), &decided, &x.seal);
    assert_eq!(fell.sg.tx.outputs[0].value, COMMITTEE_CARRIER);
    // An exit of 3.23000001 KAS (what a slash its NO bounded left of a stake), charged at the 12 its member joined with:
    // 0.03 KAS burn.
    let (c, _) = rolled(&w, &committee(&w, [12; 4]));
    let f = w.coin(&w.f);
    let (b, _, x) = cb::leave(&OLive { daa: 0, ..c }, 0, &f, &xk(&w.f), MIN_FEE_RATE).expect("a leave");
    let exit = nth(&w.ok("a leave", &b), 1, x, 6_100);
    let small = OLive { s: Exit { amount: 323_000_001, ..exit.s }, value: 323_000_001, ..exit };
    let y = filed(&w, &Staked::Exit(&small), &w.members[0], &w.market.id(), T0, LIE, &w.b);
    let held = nth(&y.sg, 0, small.s.charged(&[0; 32]).expect("held"), CHARGED);
    let fell = fallen(&w, "the slash of an exit tuned to burn 0.03 KAS", &Staked::Exit(&held), &judged(&w, &y.ch, 20, 0), &y.seal);
    assert_eq!((fell.taken.burned, burned(&fell.sg)), (3_000_001, KAS / 10));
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
    assert_eq!(seen, 4 + 4 + 1, "four sources, four artifacts and the manifest");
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
        let x = Exit { until: if p.struck() { 8_999 } else { 0 }, hold: if p.struck() { StakeTerms { first: 1, born: 2, base: KAS, open: 3 }.bytes() } else { NO_HOLD }, ..Exit::of([7; 32], KAS, 1, &p) };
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
    let seal = Seal { charge: [9; 32], born: 6_100 };
    assert_eq!(CObj::decode(&CObj::Seal(seal).redeem()).ok(), Some(CObj::Seal(seal)));
    let (pre, suf) = { let t = &kpf_protocol::committee_artifacts::struck_kit().seal; (&t.prefix, &t.suffix) };
    assert_eq!(m["seal"]["pre"].as_str(), Some(kpf_protocol::error::to_hex(pre).as_str()), "the seal's script the committee and its exit write");
    assert_eq!(m["seal"]["suf"].as_str(), Some(kpf_protocol::error::to_hex(suf).as_str()));
    // A struck committee writes day tables, and its exit time is a day at the least.
    assert!(struck_params().writes_days());
    assert!(CommitteeParams { exit: STRUCK_EXIT_MIN - 1, ..struck_params() }.check().is_err());
    assert!(ChargeParams { days: false, ..struck_params().charge }.check().is_err());
    let _ = (RECORD_VALUE, W_MAX);
}
