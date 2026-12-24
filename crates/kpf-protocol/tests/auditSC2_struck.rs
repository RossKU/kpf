//! Review SC2 of the record on the verdict (docs/DESIGN-PQ.md 3.7, decisions 330 to 340; the findings are in
//! docs/DESIGN-STAKE-CAP.md, "Review SC2"). The harness is `auditSC_struck.rs`'s, copied; every transaction is signed and
//! run in the rusty-kaspa engine.
//!
//! Each test below runs the attack of a finding and holds what closes it (decisions 341 to 351 there; a test that fails
//! here says that a finding is open again):
//! - SC2-1: `a_contest_of_dust_is_refused`, `an_honest_member_answers_whoever_contests`,
//!   `an_ordinary_dispute_of_dust_is_answered_decided_and_paid`.
//! - SC2-4: `a_day_table_retired_at_its_time_is_nobodys_word_after` (the loops' part: `crates/kpf-cli/tests/`).
//! - SC2-5: `a_record_on_anothers_emptied_exit_asks_what_the_member_joined_with`,
//!   `a_charge_of_an_emptied_exit_settles_and_costs_its_author_the_record_alone`.
//! - SC2-6: `an_exit_is_held_past_its_release_at_the_price_said` (the papers' number).
//! - SC2-7: `a_join_after_the_roll_buys_nothing_of_the_time_before_it` (the papers' sentence, and the roll at the
//!   boundary).
//!
//! What was attacked and held:
//! - `every_order_of_acts_leaves_every_signature_a_stake_and_every_refuted_charge_a_record`: a random walk.
//! - `the_edge_of_a_contests_window`, `a_charge_is_settled_beside_the_slash_or_the_clear_of_its_stake_alone`,
//!   `the_slash_of_a_full_table_with_charges_open`.

#![allow(dead_code)]

use std::cell::RefCell;

use kaspa_consensus_core::tx::{TransactionId, TransactionInput, TransactionOutpoint, TransactionOutput, UtxoEntry};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_build::{self as tb, bilateral_lib_genesis, bilateral_lib_scripts};
use kpf_protocol::cite;
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::*;
use kpf_protocol::committee_build::{self as cb, CObj, CWhich, Ended, Staked, COMMITTEE_CARRIER};
use kpf_protocol::cross::{XTerms, SIDE_A};
use kpf_protocol::either::*;
use kpf_protocol::either_build::{self as eb, Behind};
use kpf_protocol::hold::{self, Frozen, Struck, VoidShown, RECORD_VALUE};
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
    cited_at(w, table, who, T0, price)
}

/// The same for the time `t0`.
fn cited_at(w: &W, table: &OLive<EpochTable>, who: &[usize], t0: i64, price: i64) -> Cited {
    let market = w.market.id();
    let signed: Vec<SignedPrice> = who.iter().map(|i| sign_price(&w.members[*i], &CID, &market, t0, price)).collect();
    let att = Attestation::collect(&table.s, &CID, &market, t0, &signed).expect("a quorum");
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
    // (Read back from the transaction alone, as a loop finds a charge on its key: decision 347.)
    let read = match stake_of {
        Staked::Member(..) => kpf_protocol::committee_read::step(&sg.tx, &CID, &[]).expect("the step read").filed,
        Staked::Exit(x) => {
            // (The same behind the withdrawal of an exit of another committee: the reader took the withdrawal for the step
            // of this id, and the charge was seen by nobody, the member it is on among them. The pattern of review A24D-2.)
            let tag = kpf_protocol::committee_artifacts::struck_exit_base().contracts.values().next().unwrap().entries["withdraw"].dispatch_tag.as_bytes().to_vec();
            let sig = [kpf_protocol::tx::push_data(&tag), kpf_protocol::tx::push_data(&CObj::Exit(x.s).redeem())].concat();
            let mut tx = sg.tx.clone();
            tx.inputs.insert(0, TransactionInput::new_with_compute_budget(TransactionOutpoint { transaction_id: TransactionId::from_bytes([0x5e; 32]), index: 0 }, sig, 0, 0));
            let behind = kpf_protocol::committee_read::exit_step(&tx, &CID).expect("read behind another's withdrawal");
            assert_eq!((behind.entry.as_str(), behind.filed.map(|f| f.charge)), ("charge", Some(c)));
            kpf_protocol::committee_read::exit_step(&sg.tx, &CID).expect("the exit's step read").filed
        }
    };
    assert_eq!(read, Some(kpf_protocol::committee_read::Filed { charge: c, at: 1, seal, seal_at: 2 }));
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
    close_183_at(w, cite, price, T0)
}

/// The same at the time `t0`: stated 10 DAA after it, disputed 10 later, answered 80 later.
fn close_183_at(w: &W, cite: &Cited, price: i64, t0: i64) -> Stood {
    let pos = p183(w);
    let x = &pos.s;
    let (st, tk, _) = x.leave(SIDE_A, &[price], t0, pos.value as i64).expect("A's close at the lie");
    let f = w.coin(&w.a);
    let b = tb::bilateral_state(&w.lib, &pos, &w.script("KpfBiState"), &st, &tk.said(), w.payer(&w.a, &f)).expect("a statement");
    let s = nth(&w.ok("A's close at the lie", &b), 0, st, t0 as u64 + 10);
    let f = w.coin(&w.b);
    let (b, q) = tb::bilateral_point(&w.lib, &s, &w.script("KpfStmtDisputePoint"), xk(&w.b), 2, w.payer(&w.b, &f)).expect("B disputes the price");
    let q = nth(&w.ok("B disputes the price", &b), 0, q, t0 as u64 + 20);
    let on = x.bound(KIND_POSITION_CLOSE, SIDE_A, t0);
    let f = w.coin(&w.c);
    let (b, right) = tb::bilateral_answer_price(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerPrice"), (&w.script("KpfPriceCite"), cite), xk(&w.c), w.payer(&w.c, &f), None).expect("the answer");
    assert!(right, "the lie is the committee's note");
    let sg = w.ok("the lie answered RIGHT", &b);
    Stood { again: nth(&sg, 0, st.marked(2), t0 as u64 + 100), shown: tb::bilateral_shown(&on), said: tk.said(), leg: on.leg_bytes_at(0) }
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
    let kept = st.bond - ANSWER_PAY;
    assert_eq!((sg.tx.outputs[0].script_public_key.clone(), sg.tx.outputs[0].value as i64), (thb::hash_spk(&w.lib, &st.position), st.held), "{what}: the position as the statement bound it");
    let back = if fr.s.back == xk(against) { fr.s.f } else { 0 };
    assert_eq!(paid_to(&sg, &xk(against)), kept + back, "{what}: the kept bond to the side the statement was against");
    assert_eq!(paid_to(&sg, &st.stater_key), st.bond + if fr.s.back == st.stater_key { fr.s.f } else { 0 }, "{what}: the stater its bond");
    assert_eq!(sg.tx.outputs[2].script_public_key, rec.s.spk(), "{what}: the record written again");
    sg
}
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

// ---------------------------------------------------------------- the review's own helpers

use kpf_protocol::judge::{NO, YES};
use kpf_protocol::oracle_build::{self as ob, OObj, Trust};

/// Signed and run: the transaction, or what refused it (the builder's words, the engine's).
fn tried(w: &W, b: &OBuilt) -> Result<OSigned, String> {
    let sg = b.sign(&w.keys).map_err(|e| e.to_string())?;
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    if v.is_ok() {
        Ok(sg)
    } else {
        Err(v.errors().join("; "))
    }
}
fn ran(w: &W, what: &str, b: &OBuilt) -> OSigned {
    tried(w, b).unwrap_or_else(|e| panic!("{what}: {e}"))
}

/// A stake of `kas` KAS of the world's judge staker under the judge `jm`, landed at `daa`.
fn stake_under(w: &W, jm: JudgeMarket, kas: i64, daa: u64) -> OLive<Js> {
    let f = w.coin(&w.f);
    let b = cb::judge_stake(&jm, xk(&w.j), (kas * KAS) as u64, &f, &xk(&w.f), MIN_FEE_RATE).expect("a judge stake");
    nth(&ran(w, "a judge stake", &b), 1, Js::free(xk(&w.j), jm), daa)
}

/// A charge filed at `now`.
fn filed_at(w: &W, stake_of: &Staked, signer: &Keypair, market: &[u8; 32], t0: i64, price: i64, pay: &Keypair, now: u64) -> Filed {
    let sp = sign_price(signer, &CID, market, t0, price);
    let f = w.coin(&w.f);
    let (b, c, cid) = cb::charge(stake_of, market, &sp, xk(pay), &f, &xk(&w.f), MIN_FEE_RATE).expect("the charge");
    let sg = ran(w, "a charge", &b);
    Filed { ch: nth(&sg, 1, c, now), seal: nth(&sg, 2, stake_of.seal(cid.as_bytes()).expect("a seal"), now), sg }
}

/// The contest of `ch` as anybody may write it, its dispute holding `dust` sompi, paid by forty coins of 0.05 KAS (their
/// number is what lets a block take so small an output, KIP-9): run, within a block's masses. The contested charge, the
/// dispute and the opener's receipt, landed at `now`.
fn contest_of_dust(w: &W, ch: &OLive<Charge>, opener: &OLive<Js>, dust: u64, now: u64) -> (OLive<Charge>, OLive<Js>, OLive<Js>) {
    let coins: Vec<KeyUtxo> = (0..40).map(|_| KeyUtxo { outpoint: op(20_000 + w.k()), amount: 5_000_000, daa: 3_000, key: xk(&w.c) }).collect();
    let (mut b, c2, dsp) = cb::charge_contest(ch, opener, 50_000_000, &coins, &xk(&w.c), MIN_FEE_RATE).expect("the contest");
    b.tx.outputs[2].value = dust;
    let sg = ran(w, "a contest of an ordinary claim whose dispute is dust", &b);
    println!("the contest of dust: {} sompi in the dispute, storage mass {}, compute mass {}, fee {} sompi", dust, sg.mass.storage, sg.mass.compute, sg.fee);
    assert!(sg.mass.storage <= 500_000 && sg.mass.compute <= 500_000, "a block takes it");
    let r = Js::receipt(xk(&w.j), ch.s.p.judge, NO, opener.value as i64, 0, ch.daa as i64);
    (nth(&sg, 0, c2, now), nth(&sg, 2, dsp, now), nth(&sg, 1, r, now))
}

// ---------------------------------------------------------------- SC2-1: a contest whose dispute is dust

/// SC2-1, a liar's, closed by the script (decision 341). `KpfStake.open` binds the dispute's script and id and not its
/// value, and every later act writes what the dispute held again. The liar contests the charge of its lie first, with
/// 0.037 KAS in the dispute, so that no block takes a verdict: the charge refuses it, and one sompi below 0.5 KAS. With
/// 0.5 KAS its contest is as any: the tool's verdict lands in a block, the record is written and the lie voided.
#[test]
fn a_contest_of_dust_is_refused() {
    let w = world();
    let (c, table) = rolled(&w, &committee(&w, [12; 4]));
    let cite = cited(&w, &table, &[0, 1, 2], LIE);
    let lie = lie_183(&w, &cite);
    let fr = freeze(&w, &lie, &w.b);
    let (x, held) = lie_charged(&w, &c, 0);
    let opener = stake(&w, 20);
    let coins: Vec<KeyUtxo> = (0..40).map(|_| KeyUtxo { outpoint: op(20_000 + w.k()), amount: 5_000_000, daa: 3_000, key: xk(&w.c) }).collect();
    let (b, c2, dsp) = cb::charge_contest(&x.ch, &opener, 0, &coins, &xk(&w.c), MIN_FEE_RATE).expect("the contest");
    assert_eq!(b.tx.outputs[2].value, 50_000_000, "the tool writes 0.5 KAS whatever base it is asked");
    for dust in [3_700_000, 49_999_999] {
        let mut forged = b.clone();
        forged.tx.outputs[2].value = dust;
        w.refused_by(&format!("a contest whose dispute holds {dust} sompi"), &forged, 0, 1);
    }
    let sg = w.ok("the liar's contest, 0.5 KAS in its dispute", &b);
    let (contested, dispute) = (nth(&sg, 0, c2, CHARGED + 10), nth(&sg, 2, dsp, CHARGED + 10));
    let f = w.coin(&w.f);
    let (b, c3, _) = cb::charge_decide(&dispute, &contested, &f, &xk(&w.f), MIN_FEE_RATE).expect("the tool's verdict");
    let sg = w.ok("the tool's verdict", &b);
    assert!(sg.mass.storage <= 500_000);
    let fell = fallen(&w, "the slash after a liar's own contest", &Staked::Member(&held, 0), &nth(&sg, 1, c3, DECIDED), &x.seal);
    undone(&w, "the lie", &lie, &fr, &fell.rec);
}

/// SC2-1, a griefer's, closed. It charges an honest member with the true price it signed and contests that itself on NO:
/// the dispute holds 0.5 KAS or the contest is refused, so an honest stake answers with the tool, and the member stands.
#[test]
fn an_honest_member_answers_whoever_contests() {
    let w = world();
    let (c, _) = rolled(&w, &committee(&w, [12; 4]));
    let x = filed(&w, &Staked::Member(&c, 1), &w.members[1], &w.market.id(), T0, P10, &w.c);
    let held = member_charged(&c, 1, &x);
    let decided = judged(&w, &x.ch, 20, 25);
    let (b, out) = end_built(&w, &Staked::Member(&held, 1), &decided, &x.seal);
    let sg = w.ok("the clear of an honest member", &b);
    assert!(matches!(out, Ended::Cleared { bond_to_key: true }));
    assert_eq!(paid_to(&sg, &xk(&w.members[1])), x.ch.value as i64 + KAS, "the griefer's bond and coin to the member");
}

/// SC2-1 of an ordinary dispute: the scripts of the plain and the day family (and every other claim `KpfStake.open`
/// disputes) still take a contest whose dispute is dust, and stand on chain, so the builders bound it (decision 341). The
/// answer, the verdict and the pool's payments each write 0.5 KAS at the least, the sender's; what it adds is burned at
/// the pool's close. Before, each of the three was refused for its storage mass.
#[test]
fn an_ordinary_dispute_of_dust_is_answered_decided_and_paid() {
    let w = world();
    let mut c = committee(&w, [12; 4]);
    c.s.p.charge = Family::Plain.of(c.s.p.charge);
    c.s.holds = NO_HOLDS;
    for yes in [0, 25] {
        let sp = sign_price(&w.members[0], &CID, &w.market.id(), 3_500, LIE);
        let f = w.coin(&w.f);
        let (b, ch, _) = cb::charge(&Staked::Member(&c, 0), &w.market.id(), &sp, xk(&w.b), &f, &xk(&w.f), MIN_FEE_RATE).expect("a charge of the plain family");
        let ch = nth(&ran(&w, "a charge of the plain family", &b), 1, ch, CHARGED);
        let (contested, mut dispute, no) = contest_of_dust(&w, &ch, &stake(&w, 20), 3_700_000, CHARGED + 10);
        let mut receipts = vec![no];
        if yes > 0 {
            let f = w.coin(&w.f);
            let (b, d2) = ob::deposit(&dispute, YES, &[stake(&w, yes)], &f, &xk(&w.f), MIN_FEE_RATE, &Trust::Untraced).expect("the tool's answer");
            let sg = ran(&w, "the tool's answer to a dispute of dust", &b);
            assert!(sg.tx.outputs[0].value == 50_000_000 && sg.mass.storage <= 500_000);
            receipts.insert(0, nth(&sg, 1, Js::receipt(xk(&w.j), judge(), YES, yes * KAS, 0, CHARGED as i64), CHARGED + 60));
            dispute = nth(&sg, 0, d2, CHARGED + 60);
        }
        let f = w.coin(&w.f);
        let (b, c3, pool) = cb::charge_decide(&dispute, &contested, &f, &xk(&w.f), MIN_FEE_RATE).expect("the tool's verdict");
        let sg = ran(&w, "the tool's verdict of a dispute of dust", &b);
        assert!(sg.tx.outputs[0].value == 50_000_000 && sg.mass.storage <= 500_000, "{}", sg.mass.storage);
        assert_eq!(c3.status, if yes > 0 { CHARGE_UPHELD } else { CHARGE_REFUTED });
        let f = w.coin(&w.f);
        // (The pool as an older verdict left it: of dust too.)
        let mut left = nth(&sg, 0, pool, DECIDED);
        if yes == 0 {
            left.value = 3_700_000;
        }
        let (b, p2) = ob::pool_settle(&left, &receipts, &f, &xk(&w.f), MIN_FEE_RATE).expect("the pool pays");
        let sg = ran(&w, "the pool pays", &b);
        assert!(sg.tx.outputs[0].value >= 50_000_000 && sg.mass.storage <= 500_000);
        let f = w.coin(&w.f);
        let b = ob::pool_close_funded(&nth(&sg, 0, p2, DECIDED + 1), &f, &xk(&w.f), MIN_FEE_RATE).expect("the pool closes");
        assert!(burned(&ran(&w, "the pool closes", &b)) >= if yes > 0 { 2 * KAS } else { 46_300_000 });
    }
}

// ---------------------------------------------------------------- SC2-4: a day table past its thirty days

/// SC2-4. No script retires a day table by itself and its attest has no upper time, so a quorum that left and withdrew
/// every exit whole at its release could sign any price of the old day into a day note of the committee's, with nothing
/// of theirs left to charge. Every loop that knows the table retires it from its thirty days on, whoever rolled it
/// (decision 345), an epoch and two before the first of those exits is released: the note's output is gone then, and the
/// value went to the key its roll named. (Where no loop did, the note is still taken: shown last, the papers' limit.)
#[test]
fn a_day_table_retired_at_its_time_is_nobodys_word_after() {
    let w = world();
    let mut c = committee(&w, [12; 4]);
    (c.s.from, c.s.last, c.daa) = (33_000, table_hash(&c.s.members), 33_000);
    let f = w.coin(&w.f);
    let (b, r, _, days) = cb::roll_days(&c, 1, &f, &xk(&w.members[0]), MIN_FEE_RATE).expect("a roll");
    assert_eq!(days.iter().map(|d| d.day).collect::<Vec<_>>(), vec![36_000]);
    let sg = ran(&w, "the roll of a member that lies", &b);
    // (A reader of the roll knows the table, whoever sent it.)
    let step = kpf_protocol::committee_read::step(&sg.tx, &CID, &[]).expect("the roll read");
    assert_eq!(step.days, vec![(days[0], 1 + c.s.p.epoch_tables as u32)]);
    let mut cur = nth(&sg, 0, r, 36_010);
    let day = nth(&sg, 1 + c.s.p.epoch_tables as usize, step.days[0].0, 36_010);
    let mut gone = vec![];
    for i in 0..3 {
        let f = w.coin(&w.f);
        let (b, r, x) = cb::leave(&cur, i, &f, &xk(&w.f), MIN_FEE_RATE).expect("a leave");
        let sg = ran(&w, "a leave", &b);
        let now = cur.daa + 30;
        gone.push(nth(&sg, 1, x, now));
        cur = nth(&sg, 0, r, now);
    }
    let release = gone[0].s.release;
    assert_eq!(release - day.s.retire_from(), 3_000 + 6_000, "an epoch and two after the table may be retired");
    let f = w.coin(&w.f);
    let b = cb::day_retire(&day, &f, &xk(&w.f), MIN_FEE_RATE).expect("a stranger's retire");
    assert_eq!(b.tx.lock_time as i64, day.s.retire_from(), "before any of those stakes is released");
    let sg = ran(&w, "the table retired by a stranger", &b);
    assert_eq!(paid_to(&sg, &xk(&w.members[0])), day.value as i64, "its value to the roller");
    println!("a stranger's retire of another's table costs {} sompi", sg.fee);
    // The limit: a table that nobody retired.
    let signed: Vec<SignedPrice> = (0..3).map(|i| sign_price(&w.members[i], &CID, &w.market.id(), 36_000, LIE)).collect();
    let att = Attestation::collect(&day.s.as_epoch_table(), &CID, &w.market.id(), 36_000, &signed).expect("a quorum of the old table");
    let f = w.coin(&w.f);
    let (mut b, _) = cb::day_write(&day, &att, &f, &xk(&w.f), MIN_FEE_RATE).expect("a day note");
    b.tx.lock_time = (release + 864_000) as u64;
    ran(&w, "a day note on a table that nobody retired", &b);
}

// ---------------------------------------------------------------- SC2-5: a record on another's exit

/// SC2-5, closed (decision 342). A member that joined with 30 KAS is emptied for a lie on another market; its exit of 1
/// KAS stays chargeable for every time of its membership. A stranger that was never a member charges it with a true price
/// it signed: the contest is refused below 30 KAS, what the member joined with (1 KAS before, so that the judge's least
/// stake of 20 did). What unanswered it still buys it buys at the risk of those 30: the answer the loops give (decision
/// 349) takes them, and the honest statement stands.
#[test]
fn a_record_on_anothers_emptied_exit_asks_what_the_member_joined_with() {
    let w = world();
    let (c, _) = rolled(&w, &committee(&w, [30, 12, 12, 12]));
    let y = filed(&w, &Staked::Member(&c, 0), &w.members[0], &OTHER, 6_100, 1, &w.a);
    let held = member_charged(&c, 0, &y);
    let fell = fallen(&w, "the slash of a lie elsewhere", &Staked::Member(&held, 0), &judged(&w, &y.ch, 30, 0), &y.seal);
    assert_eq!(fell.exit.s.amount, KAS);
    let x = filed(&w, &Staked::Exit(&fell.exit), &w.members[0], &w.market.id(), T0, P10, &w.c);
    assert_eq!((fell.exit.s.terms().base, x.ch.s.at_stake, x.ch.s.contest_least()), (30 * KAS, 30 * KAS, 30 * KAS), "joined with 30, the bar 30");
    // The charge says 30 or the exit refuses it: one of what is left is no charge of this family.
    let f = w.coin(&w.f);
    let sp = sign_price(&w.members[0], &CID, &w.market.id(), T0, P10);
    let (mut b, ch, _) = cb::charge(&Staked::Exit(&fell.exit), &w.market.id(), &sp, xk(&w.c), &f, &xk(&w.f), MIN_FEE_RATE).expect("the charge");
    b.tx.outputs[1].script_public_key = CObj::Charge(Charge { at_stake: KAS, ..ch }).spk();
    w.refused_at("a charge of what is left", &b, 0);
    // The judge's least stake opens no contest: the builder says so, and the script.
    let f = w.coin(&w.f);
    assert!(cb::charge_contest(&x.ch, &stake(&w, 20), 50_000_000, &f, &xk(&w.f), MIN_FEE_RATE).is_err());
    let small = stake(&w, 20);
    let (mut b, _, _) = cb::charge_contest(&x.ch, &OLive { value: 30 * KAS as u64, ..small.clone() }, 50_000_000, &f, &xk(&w.f), MIN_FEE_RATE).expect("as of 30");
    b.entries[1] = UtxoEntry::new(small.value, OObj::Stake(small.s.clone()).spk(), small.daa, false, small.id);
    w.refused_at("a contest of 20 KAS", &b, 0);
    // Answered, the price is upheld: no record, and the buyer's bond and coin to the key it charged.
    let exit = nth(&x.sg, 0, fell.exit.s.charged(&[0; 32]).expect("held"), CHARGED);
    let (b, out) = end_built(&w, &Staked::Exit(&exit), &judged(&w, &x.ch, 30, 40), &x.seal);
    let sg = w.ok("an answered charge of an emptied exit", &b);
    assert!(matches!(out, Ended::Cleared { bond_to_key: true }));
    assert_eq!(paid_to(&sg, &xk(&w.members[0])), x.ch.value as i64 + KAS);
}

/// What decision 342 leaves as it was: a liar that forfeited itself is charged in the exit of 1 KAS it left, with a
/// contest of what it joined with. The verdict settles, the record is written and voids its frozen lie, and the author has
/// its bond back and is short of the record's 1 KAS alone (the slash of a stake that is there pays that back too); the judge
/// stake comes back whole. So the stake's being gone costs a victim 1 KAS and the time, and never a record.
#[test]
fn a_charge_of_an_emptied_exit_settles_and_costs_its_author_the_record_alone() {
    let w = world();
    let (c, table) = rolled(&w, &committee(&w, [30, 12, 12, 12]));
    let cite = cited(&w, &table, &[0, 1, 2], LIE);
    let lie = lie_183(&w, &cite);
    let fr = freeze(&w, &lie, &w.b);
    let (_, exit, b) = self_forfeit(&w, &c, 0);
    ran(&w, "the liar's own forfeit", &b);
    assert_eq!((exit.s.amount, exit.s.terms().base), (KAS, 30 * KAS));
    let x = filed(&w, &Staked::Exit(&exit), &w.members[0], &w.market.id(), T0, LIE, &w.b);
    let held = nth(&x.sg, 0, exit.s.charged(&[0; 32]).expect("held"), CHARGED);
    let f = w.coin(&w.f);
    let opener = stake(&w, 30);
    let (b, c2, dsp) = cb::charge_contest(&x.ch, &opener, 0, &f, &xk(&w.f), MIN_FEE_RATE).expect("the contest");
    let sg = w.ok("the contest of an emptied exit's charge", &b);
    let receipt = nth(&sg, 1, Js::receipt(xk(&w.j), judge(), NO, 30 * KAS, 0, CHARGED as i64), CHARGED + 50);
    let f = w.coin(&w.f);
    let (b, c3, pool) = cb::charge_decide(&nth(&sg, 2, dsp, CHARGED + 50), &nth(&sg, 0, c2, CHARGED + 50), &f, &xk(&w.f), MIN_FEE_RATE).expect("the verdict");
    let sg = w.ok("the verdict of an emptied exit's charge", &b);
    let fell = fallen(&w, "the slash of an emptied exit", &Staked::Exit(&held), &nth(&sg, 1, c3, DECIDED), &x.seal);
    assert_eq!((fell.taken, fell.exit.s.amount), (Taken { taken: 0, back: 0, reward: 0, burned: 0 }, KAS));
    assert_eq!(paid_to(&fell.sg, &xk(&w.b)), x.ch.value as i64, "the author's bond, whole");
    let f = w.coin(&w.f);
    let (b, _) = ob::pool_settle(&nth(&sg, 0, pool, DECIDED), &[receipt], &f, &xk(&w.f), MIN_FEE_RATE).expect("the pool pays");
    assert_eq!(ran(&w, "the pool pays", &b).tx.outputs[1].value, 30 * KAS as u64, "the judge stake, whole");
    undone(&w, "the lie", &lie, &fr, &fell.rec);
}

// ---------------------------------------------------------------- SC2-6: the price of holding an exit

/// SC2-6. The papers priced an exit held past its release at 11 KAS an hour (a charge an hour, lapsed); they say 1.3 now
/// (`docs/DESIGN-PQ.md` 3.7, `docs/THREAT_MODEL-WHOLE.md` CJ22), and this is where the number is from. A griefer that
/// contests its own charge and answers it itself holds it for a round a lead: with the testnet's judge (stakes of 100
/// KAS, rounds of 12 hours, a tenth of the losers burned) one charge holds an exit of 12 KAS a day for 31 KAS, 1.3 an
/// hour. The owner cannot shorten it: only the trailing side may join.
#[test]
fn an_exit_is_held_past_its_release_at_the_price_said() {
    let w = world();
    let t = CommitteeParams::testnet();
    let p = CommitteeParams { exit: exit_daa(t.epoch), charge: Family::Struck.of(t.charge), ..t };
    let jm = p.charge.judge;
    let terms = StakeTerms { first: 3_000, born: 100, base: 12 * KAS, open: 0 };
    let x = Exit { until: 8_999, hold: terms.bytes(), ..Exit::of(xk(&w.members[0]), 12 * KAS, 9_000 + p.exit, &p) };
    let exit = OLive { s: x, value: 12 * KAS as u64, id: Some(Hash::from_bytes(CID)), op: op(w.k()), daa: 6_100 };
    // The charge, of a true price, landed 100 DAA before the release.
    let at = (x.release - 100) as u64;
    let c = filed_at(&w, &Staked::Exit(&exit), &w.members[0], &w.market.id(), T0, P10, &w.c, at);
    let held = nth(&c.sg, 0, x.charged(&[0; 32]).expect("held"), at);
    let mut receipts = vec![];
    let opener = stake_under(&w, jm, 100, 3_000);
    let f = w.coin(&w.f);
    let (b, c2, dsp) = cb::charge_contest(&c.ch, &opener, 50_000_000, &f, &xk(&w.f), MIN_FEE_RATE).expect("its own contest");
    let sg = ran(&w, "its own contest", &b);
    let contested = nth(&sg, 0, c2, at + 1);
    receipts.push(nth(&sg, 1, Js::receipt(xk(&w.j), jm, NO, 100 * KAS, 0, at as i64), at + 1));
    let mut dispute = nth(&sg, 2, dsp, at + 1);
    let mut add = |dispute: &OLive<Js>, side: i64, kas: i64, now: u64| -> OLive<Js> {
        let s = stake_under(&w, jm, kas, 3_000);
        let round = dispute.s.round;
        let f = w.coin(&w.f);
        let (b, d2) = ob::deposit(dispute, side, &[s], &f, &xk(&w.f), MIN_FEE_RATE, &Trust::Untraced).expect("a deposit");
        let sg = ran(&w, "a deposit", &b);
        receipts.push(nth(&sg, 1, Js::receipt(xk(&w.j), jm, side, kas * KAS, round, at as i64), now));
        nth(&sg, 0, d2, now)
    };
    // YES at once, a round; then NO and YES again in its last DAA, another.
    dispute = add(&dispute, YES, 125, at + 2);
    let close = ob::resolve_from(&dispute);
    dispute = add(&dispute, NO, 100, close - 1);
    dispute = add(&dispute, YES, 125, close);
    assert_eq!((dispute.s.side, dispute.s.no, dispute.s.yes), (YES, 200 * KAS, 250 * KAS));
    let f = w.coin(&w.f);
    let (b, c3, pool) = cb::charge_decide(&dispute, &contested, &f, &xk(&w.f), MIN_FEE_RATE).expect("the verdict");
    let sg = ran(&w, "the verdict", &b);
    let freed = sg.tx.lock_time;
    let hours = (freed - at) as f64 / 36_000.0;
    let decided = nth(&sg, 1, c3, freed + 1);
    assert_eq!(decided.s.status, CHARGE_UPHELD);
    // Held all that time: the withdrawal is refused while the charge is open.
    assert!(held.s.withdraw(x.release).is_err() && held.s.withdraw(freed as i64).is_err());
    // What it cost: the pool pays every stake back but a tenth of NO's 200, and the bond and the coin go to the owner.
    let f = w.coin(&w.f);
    let (b, p2) = ob::pool_settle(&nth(&sg, 0, pool, freed + 1), &receipts, &f, &xk(&w.f), MIN_FEE_RATE).expect("the pool pays");
    let sg = ran(&w, "the pool pays", &b);
    let b = ob::pool_close(&nth(&sg, 0, p2, freed + 2), &xk(&w.f), MIN_FEE_RATE).expect("the pool closes");
    let lost = burned(&ran(&w, "the pool closes", &b)) + c.ch.value as i64 + KAS;
    println!("an exit of 12 KAS held {hours:.1} h past its release for {:.2} KAS: {:.2} an hour", lost as f64 / KAS as f64, lost as f64 / KAS as f64 / hours);
    assert!(hours > 24.0 && lost <= 32 * KAS, "{hours} h, {lost} sompi");
    let an_hour = lost as f64 / KAS as f64 / hours;
    assert!((1.2..1.4).contains(&an_hour), "1.3 KAS an hour, as the papers say: {an_hour}");
}

// ---------------------------------------------------------------- SC2-7: a record bought after the fact

/// SC2-7. The papers' sentence is "none of a time before the epoch that begins next at the join, as the committee was
/// last rolled" now, and a roll at the boundary (decision 351: a member's loop) leaves no such time: after it a join
/// counts from the next epoch on, past every statement made. Without it, as before:
/// "None of a time before the join" (3.7, decision 335; STAKE-CAP 9, 3). `first` is the committee's `from` and an
/// epoch, which has passed already where the epoch began and nobody rolled yet. A stranger that sees an honest statement
/// of such a time joins after it, is in the table the roll then writes, and buys a record that holds it.
#[test]
fn a_join_after_the_roll_buys_nothing_of_the_time_before_it() {
    let w = world();
    let (c, _) = rolled(&w, &committee(&w, [12; 4]));
    // Rolled as the epoch of 9,000 began: a stranger's join after that is of 12,000 on.
    let f = w.coin(&w.f);
    let (b, r, _, _) = cb::roll_days(&c, 1, &f, &xk(&w.f), MIN_FEE_RATE).expect("the roll at the boundary");
    assert_eq!(b.tx.lock_time, 9_000);
    let at_once = nth(&ran(&w, "the roll at the boundary", &b), 0, r, 9_001);
    let f = w.coin(&w.f);
    let (b, r, _) = cb::join(&at_once, 4, xk(&kp(105)), 10 * KAS, &f, &xk(&w.f), MIN_FEE_RATE).expect("the join");
    let sg = ran(&w, "a join after the roll", &b);
    assert_eq!(r.terms(4).first, 12_000);
    let sp = sign_price(&kp(105), &CID, &w.market.id(), 9_100, LIE);
    let f = w.coin(&w.f);
    assert!(cb::charge(&Staked::Member(&nth(&sg, 0, r, 9_160), 4), &w.market.id(), &sp, xk(&w.f), &f, &xk(&w.f), MIN_FEE_RATE).is_err(), "no charge of a time before its first");
    // The epoch of 9,000 has begun; a statement of 9,100 is made and nobody rolled. The join asks a present of 9,150.
    let t0 = 9_100;
    let stranger = kp(105);
    let f = w.coin(&w.f);
    let (mut b, r, _) = cb::join(&c, 4, xk(&stranger), 10 * KAS, &f, &xk(&w.f), MIN_FEE_RATE).expect("the join");
    b.tx.lock_time = 9_150;
    let sg = ran(&w, "a join after the statement", &b);
    assert_eq!(r.terms(4).first, 9_000, "its signature counts from before its join");
    let joined = nth(&sg, 0, r, 9_160);
    let f = w.coin(&w.f);
    let (b, r2, t, _) = cb::roll_days(&joined, 1, &f, &xk(&w.f), MIN_FEE_RATE).expect("the roll");
    let sg = ran(&w, "the roll", &b);
    assert_eq!((t.from, t.until), (9_000, 12_000));
    let (next, table) = (nth(&sg, 0, r2, 9_170), nth(&sg, 1, t, 9_170));
    let cite = cited_at(&w, &table, &[0, 1, 2, 3], t0, P10);
    let honest = close_183_at(&w, &cite, P10, t0);
    let fr = freeze(&w, &honest, &w.b);
    let x = filed_at(&w, &Staked::Member(&next, 4), &stranger, &w.market.id(), t0, LIE, &stranger, 9_300);
    let held = member_charged(&next, 4, &x);
    let fell = fallen(&w, "the record of a time before its buyer's join", &Staked::Member(&held, 4), &judged(&w, &x.ch, 20, 0), &x.seal);
    assert_eq!((fell.rec.s.first, fell.taken.burned), (t0, 7 * KAS));
    undone(&w, "an honest statement undone after the fact", &honest, &fr, &fell.rec);
}

// ---------------------------------------------------------------- what held

/// The last DAA a contest is in time, and the first it is late: refuted, and lapsed whatever NO brought.
#[test]
fn the_edge_of_a_contests_window() {
    let w = world();
    let (c, _) = rolled(&w, &committee(&w, [12; 4]));
    for (late, status) in [(299, CHARGE_REFUTED), (300, CHARGE_LAPSED)] {
        let (x, held) = lie_charged(&w, &c, 0);
        let f = w.coin(&w.f);
        let (b, c2, dsp) = cb::charge_contest(&x.ch, &stake(&w, 20), 50_000_000, &f, &xk(&w.f), MIN_FEE_RATE).expect("the contest");
        let sg = ran(&w, "the contest", &b);
        let now = CHARGED + late;
        let f = w.coin(&w.f);
        let (b, c3, _) = cb::charge_decide(&nth(&sg, 2, dsp, now), &nth(&sg, 0, c2, now), &f, &xk(&w.f), MIN_FEE_RATE).expect("the verdict");
        assert_eq!(c3.status, status, "{late} DAA after the charge");
        let decided = nth(&ran(&w, "the verdict", &b), 1, c3, now + 110);
        // (Delivered as the other verdict: refused.)
        let mut forged = b.clone();
        forged.tx.outputs[1].script_public_key = CObj::Charge(Charge { status: if status == CHARGE_LAPSED { CHARGE_REFUTED } else { CHARGE_LAPSED }, ..c3 }).spk();
        w.refused_at("the other verdict", &forged, 1);
        let (b, out) = end_built(&w, &Staked::Member(&held, 0), &decided, &x.seal);
        ran(&w, "its settle", &b);
        assert_eq!(matches!(out, Ended::Struck { .. }), status == CHARGE_REFUTED);
    }
}

/// `KpfChargeStruck.settle` names the stake by a signature script's length and tag. A refuted charge is put beside every
/// other act of the committee's id that pays its sender or spends an exit (a clear of another charge, a slash of another,
/// a withdrawal, a forfeit, a leave, a top-up, a roll, an epoch table's attest and retire, a day table's, a record read):
/// refused by the charge or by that act, so the charge and its bond never leave without its own record.
#[test]
fn a_charge_is_settled_beside_the_slash_or_the_clear_of_its_stake_alone() {
    let w = world();
    let (c, table) = rolled(&w, &committee(&w, [12; 4]));
    let rec = struck(&w, &c);
    let (x, h1) = lie_charged(&w, &c, 0);
    let y = filed(&w, &Staked::Member(&h1, 1), &w.members[1], &OTHER, 6_200, 1, &w.a);
    let h2 = member_charged(&h1, 1, &y);
    let (dx, dy) = (judged(&w, &x.ch, 20, 0), judged(&w, &y.ch, 20, 30));
    let f = w.coin(&w.f);
    let (bl, _, e) = cb::leave(&OLive { daa: 0, ..c.clone() }, 2, &f, &xk(&w.f), MIN_FEE_RATE).expect("a leave");
    let exit = nth(&ran(&w, "a leave", &bl), 1, e, 6_100);
    let mut acts: Vec<(&str, OBuilt)> = vec![("a leave", bl)];
    let f = || w.coin(&w.f);
    let me = xk(&w.f);
    acts.push(("a top-up", cb::top_up(&OLive { daa: 0, ..c.clone() }, 0, KAS, &f(), &me, MIN_FEE_RATE).expect("a top-up").0));
    acts.push(("a roll", cb::roll_days(&c, 1, &f(), &me, MIN_FEE_RATE).expect("a roll").0));
    acts.push(("a withdrawal", cb::withdraw(&exit, &f(), &me, MIN_FEE_RATE).expect("a withdrawal")));
    let (p, q) = own_proof(&w, 2);
    acts.push(("a forfeit", cb::forfeit_member(&c, 2, &OTHER, &p, &q, &f(), &me, MIN_FEE_RATE).expect("a forfeit").0));
    acts.push(("an exit's forfeit", cb::forfeit_exit(&exit, &OTHER, &p, &q, &f(), &me, MIN_FEE_RATE).expect("a forfeit")));
    acts.push(("a table's retire", cb::retire(&table, &f(), &me, MIN_FEE_RATE).expect("a retire")));
    acts.push(("a record's copy", cb::struck_copy(&rec, &f(), &me, MIN_FEE_RATE).expect("a copy")));
    acts.push(("the clear of another charge", end_built(&w, &Staked::Member(&h2, 1), &dy, &y.seal).0));
    let (own, _) = end_built(&w, &Staked::Member(&h2, 0), &dx, &x.seal);
    acts.push(("its own slash", own));
    for (what, b) in &acts {
        ran(&w, what, b);
        for with_seal in [false, true] {
            let mut n = b.clone();
            let k = n.tx.inputs.len();
            let mut put = |op: TransactionOutpoint, en: UtxoEntry, which: CWhich, redeem: Vec<u8>, arg: i64| {
                n.tx.inputs.push(TransactionInput::new_with_compute_budget(op, vec![], 0, 0));
                n.entries.push(en);
                n.plans.push(OPlan::Contract { which: OWhich::C(which), redeem, entry: "settle", args: vec![b8(arg)] });
                n.input_labels.push("put in".into());
            };
            if *what == "its own slash" {
                // (A second refuted charge beside the slash of the first.)
                let (z, _) = lie_charged(&w, &c, 0);
                let dz = judged(&w, &z.ch, 20, 0);
                put(dz.op, UtxoEntry::new(dz.value, CObj::Charge(dz.s).spk(), dz.daa, false, dz.id), CWhich::ChargeStruck, CObj::Charge(dz.s).redeem(), 0);
            } else {
                put(dx.op, UtxoEntry::new(dx.value, CObj::Charge(dx.s).spk(), dx.daa, false, dx.id), CWhich::ChargeStruck, CObj::Charge(dx.s).redeem(), 0);
            }
            if with_seal {
                put(x.seal.op, UtxoEntry::new(x.seal.value, CObj::Seal(x.seal.s).spk(), x.seal.daa, false, x.seal.id), CWhich::Seal, CObj::Seal(x.seal.s).redeem(), k as i64);
            }
            w.refused(&format!("a refuted charge beside {what}, seal {with_seal}"), &n);
        }
    }
}

/// A full table of fifteen, two of its places of one key, five charges open on the one slashed: the slash runs in the
/// stack and in a block, and the key's other place stays its own stake with its own seal.
#[test]
fn the_slash_of_a_full_table_with_charges_open() {
    let w = world();
    let (mut members, mut holds) = (EMPTY_TABLE, NO_HOLDS);
    for i in 0..15usize {
        let key = if i == 9 { xk(&w.members[0]) } else if i == 0 { xk(&w.members[0]) } else { xk(&kp(120 + i as u8)) };
        let weight = (100 + i as i64) * KAS;
        members[i] = Member { key, weight };
        holds[i] = StakeTerms { first: 3_000, born: 100 + i as i64, base: weight, open: 0 }.bytes();
    }
    let total = total_of(&members);
    let s = Committee { p: struck_params(), from: 6_000, members, holds, last: table_hash(&members) };
    let mut c = OLive { s, value: total as u64 + COMMITTEE_CARRIER, id: Some(Hash::from_bytes(CID)), op: op(400), daa: 6_000 };
    let mut all = vec![];
    for k in 0..6 {
        let x = filed(&w, &Staked::Member(&c, 9), &w.members[0], &OTHER, 6_100 + k, 1 + k, &w.b);
        c = member_charged(&c, 9, &x);
        all.push(x);
    }
    let decided = judged(&w, &all[2].ch, 109, 0);
    // The key's other place: its seal is another's.
    let f = w.coin(&w.f);
    assert!(cb::charge_end(&Staked::Member(&c, 0), &decided, &all[2].seal, DECIDED + 50, &f, &xk(&w.f), MIN_FEE_RATE).is_err());
    let (b, _) = end_built(&w, &Staked::Member(&c, 9), &decided, &all[2].seal);
    let mut forged = b.clone();
    if let OPlan::Contract { args, .. } = &mut forged.plans[0] {
        args[1] = b8(0);
    }
    w.refused_at("the slash of the key's other place", &forged, 0);
    let fell = fallen(&w, "the slash of a full table's member", &Staked::Member(&c, 9), &decided, &all[2].seal);
    assert_eq!((fell.taken.taken, fell.exit.s.terms().open), (108 * KAS, 5));
}

/// A small generator (xorshift), so that a walk is the same each run.
struct Rng(u64);
impl Rng {
    fn n(&mut self, k: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % k
    }
}

/// A charge of the walk, not settled yet.
struct Open {
    ch: OLive<Charge>,
    seal: OLive<Seal>,
}

/// Every order of joins (of the same four keys, in two places at once too), top-ups, leaves, forfeits, charges, contests
/// won, answered and late, settles, rolls and withdrawals, at random, every transaction run in the engine. After each act:
/// every key at every time a table of a roll lists it has a stake to charge, a place or an exit, unless that exit was
/// withdrawn from its release on; the charges open are the counts of the stakes, each under one stake alone; the
/// committee's coins back its table. At the end every charge is settled, each refuted one with its record, from its time
/// to the last table that lists the stake.
#[test]
fn every_order_of_acts_leaves_every_signature_a_stake_and_every_refuted_charge_a_record() {
    let (mut records, mut acts) = (0, std::collections::BTreeMap::<&str, u32>::new());
    for seed in 1..=8u64 {
        let w = world();
        let mut rng = Rng(0x9e37_79b9_7f4a_7c15u64.wrapping_mul(seed));
        let mut c = committee(&w, [12, 30, 12, 24]);
        c.s.p.exit = STRUCK_EXIT_MIN;
        let mut now = 3_100u64;
        let (mut exits, mut open): (Vec<OLive<Exit>>, Vec<Open>) = (vec![], vec![]);
        // (The tables written: the keys listed and the window; the exits withdrawn: the key and its times.)
        let (mut tables, mut out): (Vec<(Vec<[u8; 32]>, i64, i64)>, Vec<([u8; 32], i64, i64)>) = (vec![], vec![]);
        // (The last place left, its key and weight: joined again as it was, the table is the last roll's once more.)
        let mut left: Option<(usize, [u8; 32], i64)> = None;
        let kp_of = |w: &W, key: &[u8; 32]| (0..4).find(|i| xk(&w.members[*i]) == *key).expect("a member's key");
        for _ in 0..110 {
            now += 25 + rng.n(900);
            let me = xk(&w.f);
            let taken: Vec<usize> = (0..MEMBERS).filter(|i| c.s.members[*i].taken()).collect();
            let act = rng.n(16);
            let what = match act {
                0 | 1 => {
                    let Some(&i) = taken.get(rng.n(taken.len().max(1) as u64) as usize) else { continue };
                    let (a, z) = (c.s.terms(i).first, c.s.until());
                    if a > z {
                        continue;
                    }
                    let t0 = a + rng.n((z - a + 1) as u64) as i64;
                    let k = kp_of(&w, &c.s.members[i].key);
                    let x = filed_at(&w, &Staked::Member(&c, i), &w.members[k], &OTHER, t0, 1 + rng.n(9) as i64, &w.b, now);
                    c = nth(&x.sg, 0, c.s.charged(i, &[0; 32]).expect("one more"), now);
                    open.push(Open { ch: x.ch, seal: x.seal });
                    "a member charged"
                }
                2 => {
                    if exits.is_empty() {
                        continue;
                    }
                    let j = rng.n(exits.len() as u64) as usize;
                    let (a, z) = (exits[j].s.terms().first, exits[j].s.until);
                    if a > z {
                        continue;
                    }
                    let t0 = a + rng.n((z - a + 1) as u64) as i64;
                    let k = kp_of(&w, &exits[j].s.key);
                    let x = filed_at(&w, &Staked::Exit(&exits[j]), &w.members[k], &OTHER, t0, 1 + rng.n(9) as i64, &w.b, now);
                    exits[j] = nth(&x.sg, 0, exits[j].s.charged(&[0; 32]).expect("one more"), now);
                    open.push(Open { ch: x.ch, seal: x.seal });
                    "an exit charged"
                }
                3 | 4 => {
                    // A pending charge judged: refuted, upheld, or contested too late.
                    let pend: Vec<usize> = (0..open.len()).filter(|j| open[*j].ch.s.status == CHARGE_PENDING).collect();
                    let Some(&j) = pend.get(rng.n(pend.len().max(1) as u64) as usize) else { continue };
                    let ch = open[j].ch.clone();
                    let (yes, land) = (rng.n(4) == 0, if rng.n(5) == 0 { 300 + rng.n(50) } else { 1 + rng.n(299) });
                    let no = (ch.s.at_stake / KAS + 1).max(20);
                    let f = w.coin(&w.f);
                    let (b, c2, dsp) = cb::charge_contest(&ch, &stake_under(&w, judge(), no, 2_000), 50_000_000, &f, &me, MIN_FEE_RATE).expect("a contest");
                    let sg = ran(&w, "a contest", &b);
                    let at = ch.daa + land;
                    let (contested, mut dispute) = (nth(&sg, 0, c2, at), nth(&sg, 2, dsp, at));
                    if yes {
                        let f = w.coin(&w.f);
                        let (b, d2) = ob::deposit(&dispute, YES, &[stake_under(&w, judge(), no * 5 / 4 + 1, 2_000)], &f, &me, MIN_FEE_RATE, &Trust::Untraced).expect("an answer");
                        dispute = nth(&ran(&w, "an answer", &b), 0, d2, at + 5);
                    }
                    let f = w.coin(&w.f);
                    let (b, c3, _) = cb::charge_decide(&dispute, &contested, &f, &me, MIN_FEE_RATE).expect("a verdict");
                    let sg = ran(&w, "a verdict", &b);
                    now = now.max(at + 110);
                    open[j].ch = nth(&sg, 1, c3, now);
                    assert_eq!(c3.status, if land >= 300 { CHARGE_LAPSED } else if yes { CHARGE_UPHELD } else { CHARGE_REFUTED });
                    match c3.status {
                        CHARGE_REFUTED => "refuted",
                        CHARGE_UPHELD => "upheld",
                        _ => "lapsed",
                    }
                }
                5 | 6 => {
                    let ready: Vec<usize> = (0..open.len()).filter(|j| open[*j].ch.s.status != CHARGE_PENDING || now > open[*j].ch.daa + 300).collect();
                    let Some(&j) = ready.get(rng.n(ready.len().max(1) as u64) as usize) else { continue };
                    let o = open.remove(j);
                    records += settled(&w, &mut c, &mut exits, &o, now);
                    "settled"
                }
                7 => {
                    if rng.n(3) > 0 {
                        continue;
                    }
                    let Some(&i) = taken.get(rng.n(taken.len().max(1) as u64) as usize) else { continue };
                    let k = kp_of(&w, &c.s.members[i].key);
                    let (p, q) = own_proof(&w, k);
                    let f = w.coin(&w.f);
                    let (b, r) = cb::forfeit_member(&c, i, &OTHER, &p, &q, &f, &me, MIN_FEE_RATE).expect("a proof");
                    let sg = ran(&w, "a forfeit", &b);
                    exits.push(nth(&sg, 1, c.s.forfeit_exit(i).expect("its exit"), now));
                    c = nth(&sg, 0, r, now);
                    "a member forfeited"
                }
                8 => {
                    if rng.n(2) > 0 {
                        continue;
                    }
                    let heavy: Vec<usize> = (0..exits.len()).filter(|j| exits[*j].s.amount > KAS).collect();
                    let Some(&j) = heavy.get(rng.n(heavy.len().max(1) as u64) as usize) else { continue };
                    let k = kp_of(&w, &exits[j].s.key);
                    let (p, q) = own_proof(&w, k);
                    let f = w.coin(&w.f);
                    let b = cb::forfeit_exit(&exits[j], &OTHER, &p, &q, &f, &me, MIN_FEE_RATE).expect("a proof");
                    exits[j] = nth(&ran(&w, "an exit's forfeit", &b), 0, exits[j].s.forfeit_rest().expect("rest").expect("an exit"), now);
                    "an exit forfeited"
                }
                9 => {
                    let f = w.coin(&w.f);
                    if rng.n(2) == 0 {
                        let Some(&i) = taken.get(rng.n(taken.len().max(1) as u64) as usize) else { continue };
                        let (b, r, x) = cb::leave(&c, i, &f, &me, MIN_FEE_RATE).expect("a leave");
                        let sg = ran(&w, "a leave", &b);
                        exits.push(nth(&sg, 1, x, now));
                        left = Some((i, x.key, x.amount));
                        c = nth(&sg, 0, r, now);
                        "left"
                    } else {
                        let Some(&i) = taken.get(rng.n(taken.len().max(1) as u64) as usize) else { continue };
                        let room = 2 * c.s.terms(i).base - c.s.members[i].weight;
                        if room < KAS {
                            continue;
                        }
                        let (b, r) = cb::top_up(&c, i, KAS + rng.n((room - KAS + 1) as u64) as i64, &f, &me, MIN_FEE_RATE).expect("a top-up");
                        c = nth(&ran(&w, "a top-up", &b), 0, r, now);
                        "topped up"
                    }
                }
                10..=12 => {
                    // The same four keys again, a key in two places too.
                    let again = left.filter(|(i, ..)| rng.n(3) > 0 && !c.s.members[*i].taken());
                    let (i, key, kas) = again.unwrap_or((rng.n(6) as usize, xk(&w.members[rng.n(4) as usize]), (10 + rng.n(20) as i64) * KAS));
                    if c.s.members[i].taken() || kas < c.s.p.min_member_stake {
                        continue;
                    }
                    let f = w.coin(&w.f);
                    let (b, r, _) = cb::join(&c, i, key, kas, &f, &me, MIN_FEE_RATE).expect("a join");
                    c = nth(&ran(&w, "a join", &b), 0, r, now);
                    if !c.s.changed() && c.s.last != [0; 32] {
                        "joined again as it was"
                    } else {
                        "joined"
                    }
                }
                13 | 14 => {
                    let Some(most) = c.s.roll_steps(now as i64) else { continue };
                    if c.s.total() < c.s.p.min_total {
                        continue;
                    }
                    let f = w.coin(&w.f);
                    let m = 1 + rng.n(most.min(3) as u64) as i64;
                    let (b, r, t, _) = cb::roll_days(&c, m, &f, &me, MIN_FEE_RATE).expect("a roll");
                    c = nth(&ran(&w, "a roll", &b), 0, r, now);
                    tables.push((t.members.iter().filter(|m| m.taken()).map(|m| m.key).collect(), t.from, t.until));
                    "rolled"
                }
                _ => {
                    if rng.n(8) == 0 {
                        now += STRUCK_EXIT_MIN as u64;
                    }
                    let Some(j) = (0..exits.len()).find(|j| exits[*j].s.withdraw(now as i64).is_ok()) else { continue };
                    let x = exits.remove(j);
                    let f = w.coin(&w.f);
                    let b = cb::withdraw(&x, &f, &me, MIN_FEE_RATE).expect("a withdrawal");
                    assert_eq!(paid_to(&ran(&w, "a withdrawal", &b), &x.s.key), x.s.amount);
                    out.push((x.s.key, x.s.terms().first, x.s.until));
                    "withdrawn"
                }
            };
            *acts.entry(what).or_default() += 1;
            // Every signature that counts has a stake.
            for (keys, from, until) in &tables {
                for key in keys {
                    for t in [*from, (*from + *until) / 2, *until - 1] {
                        let at = (0..MEMBERS).any(|i| c.s.members[i].key == *key && c.s.members[i].taken() && c.s.charged_at(i, t).is_ok()) || exits.iter().any(|x| x.s.key == *key && x.s.charged_at(t).is_ok());
                        let gone = out.iter().any(|(k, a, z)| k == key && (*a..=*z).contains(&t));
                        assert!(at || gone, "seed {seed}, after {what}: a signature of {t} counts in [{from}, {until}) and no stake is there");
                    }
                }
            }
            // The counts are the charges, each under one stake.
            let counted: i64 = (0..MEMBERS).filter(|i| c.s.members[*i].taken()).map(|i| c.s.terms(i).open).sum::<i64>() + exits.iter().map(|x| x.s.terms().open).sum::<i64>();
            assert_eq!(counted, open.len() as i64, "seed {seed}, after {what}");
            for o in &open {
                let n = (0..MEMBERS).filter(|i| c.s.members[*i].taken() && c.s.terms(*i).born == o.seal.s.born).count() + exits.iter().filter(|x| x.s.terms().born == o.seal.s.born).count();
                assert_eq!(n, 1, "seed {seed}, after {what}: a charge under one stake");
            }
            assert!(c.value as i64 >= c.s.total() + COMMITTEE_CARRIER as i64, "seed {seed}, after {what}: the coins back the table");
            assert!(exits.iter().all(|x| x.s.amount >= KAS && x.value as i64 >= x.s.amount));
        }
        now += 1_000;
        while let Some(o) = open.pop() {
            records += settled(&w, &mut c, &mut exits, &o, now);
        }
        assert!(exits.iter().all(|x| !x.s.held()), "nothing held at the end");
    }
    println!("the walk: {acts:?}, {records} records");
    assert!(records >= 20 && acts.contains_key("joined again as it was"), "{records}");
}

/// The charge `o` settled against its stake: 1 where it wrote a record.
fn settled(w: &W, c: &mut OLive<Committee>, exits: &mut Vec<OLive<Exit>>, o: &Open, now: u64) -> u32 {
    let me = xk(&w.f);
    let place = (0..MEMBERS).find(|i| c.s.members[*i].taken() && c.s.terms(*i).born == o.seal.s.born);
    let j = exits.iter().position(|x| x.s.terms().born == o.seal.s.born);
    let f = w.coin(&w.f);
    let stake_of = match (place, j) {
        (Some(i), None) => Staked::Member(c, i),
        (None, Some(j)) => Staked::Exit(&exits[j]),
        x => panic!("one stake: {x:?}"),
    };
    let last = match &stake_of {
        Staked::Member(c, _) => c.s.until(),
        Staked::Exit(x) => x.s.until,
    };
    let (b, out) = cb::charge_end(&stake_of, &o.ch, &o.seal, now, &f, &me, MIN_FEE_RATE).expect("the settle");
    let sg = ran(w, "a settle", &b);
    match out {
        Ended::Struck { exit, record, .. } => {
            assert_eq!(o.ch.s.status, CHARGE_REFUTED);
            assert_eq!((record.first, record.end, record.market), (o.ch.s.t0, last, o.ch.s.market));
            assert!(sg.tx.outputs.iter().any(|x| x.script_public_key == record.spk() && x.covenant.map(|c| c.covenant_id) == Some(Hash::from_bytes(CID))));
            match (place, j) {
                (Some(i), _) => {
                    let (r, _, _) = c.s.slash_struck(i, &o.ch.s).expect("the slash");
                    *c = nth(&sg, 0, r, now);
                    exits.push(nth(&sg, 2, exit, now));
                }
                (_, Some(j)) => exits[j] = nth(&sg, 0, exit, now),
                _ => {}
            }
            1
        }
        Ended::Cleared { .. } => {
            assert_ne!(o.ch.s.status, CHARGE_REFUTED);
            match (place, j) {
                (Some(i), _) => *c = nth(&sg, 0, c.s.clear_struck(i).expect("one less"), now),
                (_, Some(j)) => exits[j] = nth(&sg, 0, exits[j].s.clear_struck().expect("one less"), now),
                _ => {}
            }
            0
        }
    }
}
