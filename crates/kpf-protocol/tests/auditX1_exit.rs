//! One exit, with stops anyone executes (docs/DESIGN-EXIT-ONE.md, second writing; its "As built" section), at the engine
//! (`kpf_protocol::verify`), each transaction from the tool's builders, or from the model's arithmetic where a test forges
//! what no builder writes.
//!
//! The ticket is the user's exit note (`exit::ExitNote`, an offer note of tag 31 to `EXIT_MARK` and a time), placed by
//! `KpfOfferPlaceBilateral.place`. Anyone executes it by stating the side's close through it (`KpfBiState`,
//! `KpfBiStateBehind`): at a price past a level by half the tolerance, or at or after its time. Its fee (the note's
//! gift) is the last entry of the close, paid to the stater out of the side's own share when the close is applied, and
//! on no other end; the execution writes the note again, its coins the user's (the corrections of review IR14).
//!
//! - `stops_executed_by_a_stranger_the_counterparty_and_the_users_own_key`: each executes a stop on 183 bytes; the time
//!   each writes (the user's own, the counterparty's own, none); applied, the fee paid to the stater with its bond.
//! - `a_trigger_not_met_is_answered_wrong`: a stranger's stop stated past the line where the committee's price is at the
//!   level is answered WRONG at its price; at the line it is RIGHT. The counterparty's shade beyond the spread in its own
//!   favour is WRONG on the 183 form (it was RIGHT, judged by the side said: IR12-4).
//! - `the_fee_is_paid_only_when_the_close_is_applied`: a late exit voided and a lie answered WRONG give back the
//!   position exactly as it was, nothing of the note in it, and the ticket stands and executes again; every bond is the
//!   rule's (IR12-2, IR14-1).
//! - `the_counterpartys_hand_over_leaves_the_ticket_alive` (IR12-6) and `each_operation_on_the_users_side_kills_it`: the
//!   user's hand-over, its statement that comes back, a merge it signs (one by nobody leaves the ticket standing), a
//!   withdrawal of either side.
//! - `a_dead_ticket_never_fires_again_even_when_bytes_recur` (IR12-9): the counterparty's withdrawals back at the old
//!   entry (D); a position of the same terms, legs and entries born later (E, at the engine's match).
//! - `every_line_a_sompi_off_is_refused`: the two levels, the time, the fee's entry, the note of another side.
//! - `ir12_1_no_hold_off_through_an_exit`: a stranger's exit dated ahead refused; the counterparty's exit before its own
//!   time refused; a stranger's failed exit writes no time, so the user's own close passes at once.
//! - `on_the_249_form`: a stranger's stop of the side in the position applied with its fee; another key's exit below the
//!   side's maintenance and the tolerance more answered WRONG, the side's own there RIGHT with the fee (IR12-5); the
//!   counterparty's mark raises the user's time (D).
//! - `replace_and_place_many`: three tickets replaced in one transaction, nine of 1 KAS placed through one anchor within
//!   a block's storage mass, each ticket transaction paying the masses the mempool ranks it by; a note of another key
//!   refused.
//! - `four_copies_by_library_copy`: the scripts of `EXIT_COPIES` (three, and since review IR22-6 the three applies) copied
//!   three more times each after the genesis.
//! - `point_zero_of_an_exit`, `the_raise_answered`: the close answers read the fee's entry; the 249 band; (D) at the two
//!   withdrawal answers.
//! - `sizes_and_stacks`: the sixteen scripts' bytes and the deepest stack each asked over every path of this file, on one
//!   world (of 244; the project's budget 230).

use std::cell::RefCell;
use std::collections::HashMap;

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_build::{self as tb, code_of};
use kpf_protocol::cite;
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::{blake2b, sign_price, Attestation, CommitteeParams, EpochTable, Member, SignedPrice, EMPTY_TABLE};
use kpf_protocol::cross::{XTerms, SIDE_A, SIDE_B};
use kpf_protocol::either::*;
use kpf_protocol::either_build::{self as eb, Behind};
use kpf_protocol::exit::{self, ExitNote};
use kpf_protocol::oracle_build::{OBuilt, OLive, OSigned};
use kpf_protocol::reserve::Reserve;
use kpf_protocol::thin_build::{self as thb, hash_spk, Anchor, Cited, LibScript, Payer};
use kpf_protocol::tx::{p2pk_spk, KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

mod stack;

const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
/// 10 KAS a unit: the entry of every position here.
const P10: i64 = 1_000_000_000;
/// A stop at 9.60, and its line at half the tolerance (g = 50 bp, q = 25 bp): 9.576.
const STOP: i64 = 960_000_000;
const STOP_LINE: i64 = 957_600_000;
/// A take-profit at 11, and its line: 11.0275.
const TAKE: i64 = 1_100_000_000;
const TAKE_LINE: i64 = 1_102_750_000;
const T0: i64 = 6_500;
/// Where a statement of `T0` lands, and its dispute.
const LANDED: u64 = 6_510;
const DISPUTED: u64 = 6_520;
const CID: [u8; 32] = [0x53; 32];
/// The fee of every note here: 0.2 KAS.
const FEE: i64 = 20_000_000;
/// What every note here holds: 1 KAS (`exit::TICKET_VALUE_DEFAULT`), the user's own coins.
const TICKET: i64 = exit::TICKET_VALUE_DEFAULT;

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x5e;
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

struct W {
    a: Keypair,
    b: Keypair,
    c: Keypair,
    f: Keypair,
    keys: KeySet,
    lib: [u8; 32],
    scripts: Vec<LibScript>,
    oid: Hash,
    market: CMarket,
    members: [Keypair; 3],
    table: OLive<EpochTable>,
    chain: RefCell<Vec<(Hash, Hash)>>,
    most: RefCell<HashMap<String, usize>>,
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
    fn who_of(&self, key: &[u8; 32]) -> &Keypair {
        [&self.a, &self.b, &self.c, &self.f].into_iter().find(|k| xk(k) == *key).expect("a key of the world")
    }
    /// The committee's price of the market for `T0`, written as a note and accepted by a chain block: its citation.
    fn cited(&self, price: i64) -> Cited {
        let market = self.market.id();
        let cid = Hash::from_bytes(CID);
        let signed: Vec<SignedPrice> = self.members.iter().map(|k| sign_price(k, &cid.as_bytes(), &market, T0, price)).collect();
        let att = Attestation::collect(&self.table.s, &cid.as_bytes(), &market, T0, &signed).expect("a quorum");
        let funds = vec![fund_at(xk(&self.f), 90 + self.chain.borrow().len() as u32, 6_000)];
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
    let funds = vec![KeyUtxo { amount: 2_000 * KAS as u64, ..fund_at(xk(&f), 1, 6_000) }];
    let (g, lib) = eb::either_lib_genesis(1, 13 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = eb::either_lib_scripts(&gs.tx, 6_000);
    W { a, b, c, f, keys, lib, scripts, oid: Hash::from_bytes([0x52; 32]), market, members, table, chain: RefCell::new(vec![]), most: RefCell::new(HashMap::new()) }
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

/// Built, signed and run: taken by every input, or the test fails. The deepest stack of each script input is kept.
fn ok(w: &W, what: &str, b: &OBuilt) -> OSigned {
    // (Every other part of its source refuses what this one takes: docs/DESIGN-SPLIT.md, decision 267.)
    b.refused_by_other_parts(&w.keys).unwrap_or_else(|e| panic!("{what}: {e}"));
    let sg = b.sign(&w.keys).unwrap_or_else(|e| panic!("{what}: the builder: {e}"));
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    assert!(v.is_ok(), "{what}: refused at {:?}: {:?}", (0..sg.tx.inputs.len()).filter(|i| !v.input_ok(*i)).collect::<Vec<_>>(), v.errors());
    for (i, l) in b.input_labels.iter().enumerate() {
        if l.starts_with("Kpf") && l != "KpfObject" {
            let (_, d) = stack::deepest_at(&sg, i);
            let mut m = w.most.borrow_mut();
            let e = m.entry(kpf_protocol::split::whole_label(l)).or_insert(0);
            *e = (*e).max(d);
        }
    }
    sg
}

/// The inputs that refuse `b`, signed.
fn refused(w: &W, b: &OBuilt) -> Vec<usize> {
    let sg = b.sign(&w.keys).unwrap_or_else(|e| panic!("the builder: {e}"));
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    (0..sg.tx.inputs.len()).filter(|i| !v.input_ok(*i)).collect()
}

fn copy_at(b: &OBuilt, name: &str) -> usize {
    b.input_labels.iter().position(|l| l == name || kpf_protocol::split::part(l).is_some_and(|p| p.source == name)).unwrap_or_else(|| panic!("no input runs {name}: {:?}", b.input_labels))
}

/// What the outputs of `sg` pay to `key`.
fn paid_to(sg: &OSigned, key: &[u8; 32]) -> i64 {
    let spk = p2pk_spk(key);
    sg.tx.outputs.iter().filter(|o| o.script_public_key == spk).map(|o| o.value as i64).sum()
}

// ---------------------------------------------------------------- the form of both margins (183 bytes)

/// A position of 183 bytes: A (`w.a`) long `units` at 10 KAS against B (`w.b`), 10 KAS each (R = 2 KAS), its orders
/// landed at `daa` (the match stamps both times with it, made even: E).
fn pos183(w: &W, units: i64, daa: u64, n: u32) -> OLive<Bilateral> {
    let t = w.tpl();
    let long = BilateralOrder { tpl: t.hash(), owner: xk(&w.a), direction: 1, left: units * SC, price: P10, margin: 10 * KAS, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
    let short = BilateralOrder { owner: xk(&w.b), direction: 2, ..long };
    let m = bilateral_match(&t, &long, long.value(), &short, short.value(), units * SC, P10).expect("the model's match");
    let x = m.position.stamped(match_stamp(daa, daa));
    OLive { s: x.clone(), value: x.pot() as u64, id: Some(w.oid), op: op(n), daa }
}

/// The side's exit note of `x` of the fee `fee`, placed by its key through an anchor and holding `TICKET`.
fn ticket(w: &W, x: &Bilateral, side: i64, lo: i64, hi: i64, after: i64, fee: i64, n: u32) -> OLive<ExitNote> {
    let note = ExitNote { hu: exit::hu_183(x, side).unwrap(), key: x.key_of(side).unwrap(), side, lo, hi, after, expiry: 0, fee, k: 1, keep_lo: 0, keep_hi: 0 };
    placed(w, note, TICKET, n)
}

fn placed(w: &W, note: ExitNote, value: i64, n: u32) -> OLive<ExitNote> {
    note.check(value).expect("an exit note place takes");
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let who = w.who_of(&note.key);
    let f = coin(who, n);
    let b = tb::bilateral_offer_place_as(&w.lib, &anchor, &w.script("KpfOfferPlaceBilateral"), &note.offer(), value as u64, w.payer(who, &f)).expect("a placement");
    let sg = ok(w, "a ticket placed", &b);
    find(w, &sg, &note.hash(), note, 6_000)
}

/// An exit's statement as the model's arithmetic writes it, with no refusal checked (a test's forgery): the close of
/// `side` at `a` of `t0` by `stater` through a note of the fee `fee`, the dues of the close (the side's less the fee),
/// or of nothing where no end is, and `entry_fee` the last entry.
#[allow(clippy::too_many_arguments)]
fn forged(x: &Bilateral, side: i64, a: i64, t0: i64, held: i64, stater: [u8; 32], fee: i64, entry_fee: i64) -> (Statement, PosWithdraw) {
    let named = x.end_named();
    let rows = x.trace_without_at(&[a], named, t0);
    let b = x.bound_by(KIND_POSITION_CLOSE, side, t0, &stater);
    let e = b.ended(KIND_POSITION_CLOSE, side, named, &rows, &stater).unwrap_or(BilateralEnd { pay_a: x.a_margin, pay_b: x.b_margin, fee: 0, to_applier: 0 });
    let e = b.exit_end(&e, side, &stater, fee).unwrap_or(e);
    let mut list = b.end_outs(&e, &stater).expect("an end's entries").list().to_vec();
    list.push(Out { key: true, to: stater, value: entry_fee });
    let outs = Outs::of(&list).expect("entries");
    let l = &x.legs[0];
    let leave = (named == 1).then(|| (kpf_protocol::reserve::Head::of(l), kpf_protocol::reserve::units_of(l)));
    let tk = PosWithdraw { side, amount: e.fee, rows, skip: named, leave };
    let st = Statement { position: b.hash(), dispute_period: x.dispute_period, max_delay: x.t.late_daa, kind: KIND_POSITION_CLOSE, t0, arg: tk.arg(), outs, bond: x.bond_of(side), stater_key: stater, held };
    (st, tk)
}

/// The exit of `side` of `pos` at `a` of `t0` by `by` through `note`: built by the tool.
fn exit183(w: &W, pos: &OLive<Bilateral>, note: &OLive<ExitNote>, side: i64, a: i64, t0: i64, by: &Keypair, n: u32) -> kpf_protocol::error::Result<(OBuilt, Statement, PosWithdraw, BilateralEnd)> {
    let f = coin(by, n);
    tb::bilateral_exit(&w.lib, pos, note, &w.script("KpfBiState"), side, &[a], t0, xk(by), w.payer(by, &f))
}

/// A forged exit run at the engine: the inputs that refuse it.
#[allow(clippy::too_many_arguments)]
fn forged_refused(w: &W, pos: &OLive<Bilateral>, note: &OLive<ExitNote>, side: i64, a: i64, t0: i64, by: &Keypair, entry_fee: i64, n: u32) -> Vec<usize> {
    let (st, tk) = forged(&pos.s, side, a, t0, pos.value as i64, xk(by), note.s.fee, entry_fee);
    let f = coin(by, n);
    let mut b = tb::bilateral_state_exit(&w.lib, pos, note, &w.script("KpfBiState"), &st, &tk.said(), w.payer(by, &f)).expect("built");
    b.tx.lock_time = t0 as u64;
    refused(w, &b)
}

#[test]
fn stops_executed_by_a_stranger_the_counterparty_and_the_users_own_key() {
    stops_executed_by_a_stranger_the_counterparty_and_the_users_own_key_in(&world());
}

fn stops_executed_by_a_stranger_the_counterparty_and_the_users_own_key_in(w: &W) {
    for (k, (who, what)) in [(&w.f, "a stranger"), (&w.b, "the counterparty"), (&w.a, "the user's own key")].into_iter().enumerate() {
        let n = 100 + 50 * k as u32;
        let pos = pos183(&w, 10, 6_000, n);
        let x = &pos.s;
        let note = ticket(&w, x, SIDE_A, STOP, TAKE, 0, FEE, n + 1);
        let (b, st, tk, e) = exit183(&w, &pos, &note, SIDE_A, STOP_LINE, T0, who, n + 2).unwrap_or_else(|e| panic!("{what}'s stop: {e}"));
        let sg = ok(&w, &format!("{what} executes A's stop at 9.576"), &b);
        assert_eq!(sg.tx.outputs[0].value, pos.value + st.bond as u64, "{what}: the statement holds the position and the bond, nothing of the note");
        assert_eq!(find(&w, &sg, &note.s.hash(), note.s, 6_510).value, note.value, "{what}: the note written again as it was");
        assert_eq!(st.bond, x.bond_of(SIDE_A), "{what}: the bond is the side's rule's, nothing of the fee");
        assert_eq!(st.outs.list().last().copied(), Some(Out { key: true, to: xk(who), value: FEE }), "{what}: the fee is the last entry, to the stater");
        // The time written: the user's own key writes A's; the counterparty's its own; a stranger none.
        let on = x.bound_by(KIND_POSITION_CLOSE, SIDE_A, T0, &xk(who));
        assert_eq!(st.position, on.hash());
        let next = x.next_time(T0).unwrap();
        match k {
            0 => assert_eq!((on.a_cooldown, on.b_cooldown), (x.a_cooldown, x.b_cooldown), "a stranger writes no time"),
            1 => assert_eq!((on.a_cooldown, on.b_cooldown), (x.a_cooldown, next), "the counterparty writes its own time"),
            _ => assert_eq!((on.a_cooldown, on.b_cooldown), (next, x.b_cooldown), "the user's own key writes its own time"),
        }
        // Applied after its dispute period: the dues, the fee and the bond to the stater.
        let live = nth(&sg, 0, st, LANDED);
        let fa = coin(&w.c, n + 3);
            let ab = tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.c, &fa)).expect("an apply");
        let mut live_old = live.clone();
        live_old.daa = LANDED;
        let sa = ok(&w, &format!("{what}'s stop applied"), &ab);
        let to_stater = paid_to(&sa, &xk(who));
        let due_stater = if k == 1 { e.pay_b } else if k == 2 { e.pay_a } else { 0 };
        assert!(to_stater >= live_old.s.bond + FEE + due_stater, "{what}: paid its bond and the fee at the apply ({to_stater})");
        assert_eq!(paid_to(&sa, &xk(&w.a)) - if k == 2 { live_old.s.bond + FEE } else { 0 }, e.pay_a, "{what}: A is paid its due less the fee");
        let _ = tk;
    }
}

#[test]
fn a_trigger_not_met_is_answered_wrong() {
    a_trigger_not_met_is_answered_wrong_in(&world());
}

fn a_trigger_not_met_is_answered_wrong_in(w: &W) {
    // (a) A stranger's stop at the line, the committee at the level: the price is 25 bp below it, beyond the spread
    // (10 bp) a stranger is held to on both sides: WRONG. At the committee's own price at the line: RIGHT.
    for (k, (c, want)) in [(STOP, false), (STOP_LINE, true)].into_iter().enumerate() {
        let n = 300 + 20 * k as u32;
        let pos = pos183(&w, 10, 6_000, n);
        let note = ticket(&w, &pos.s, SIDE_A, STOP, 0, 0, FEE, n + 1);
        let (b, st, tk, _) = exit183(&w, &pos, &note, SIDE_A, STOP_LINE, T0, &w.f, n + 2).expect("the stop");
        let live = nth(&ok(&w, "a stranger's stop", &b), 0, st, LANDED);
        let fd = coin(&w.a, n + 3);
        let (bp, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.a), 2, w.payer(&w.a, &fd)).unwrap();
        let q = nth(&ok(&w, "A disputes the price", &bp), 0, q, DISPUTED);
        let on = pos.s.bound_by(KIND_POSITION_CLOSE, SIDE_A, T0, &xk(&w.f));
        let cited = w.cited(c);
        let fc = coin(&w.c, n + 4);
        let (ba, right) = tb::bilateral_answer_price(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerPrice"), (&w.script("KpfPriceCite"), &cited), xk(&w.c), w.payer(&w.c, &fc), None).expect("an answer");
        assert_eq!(right, want, "the committee at {c}: the stop at the line");
        ok(&w, "the price answered", &ba);
        // The script holds the model's verdict: the other one is refused.
        let fc = coin(&w.c, n + 5);
        let (forced, _) = tb::bilateral_answer_price(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerPrice"), (&w.script("KpfPriceCite"), &cited), xk(&w.c), w.payer(&w.c, &fc), Some(!want)).unwrap();
        assert!(!refused(&w, &forced).is_empty(), "the other verdict is refused");
    }
    // (b) The counterparty's shade (IR12-4): B states A's stop at 9.576 with the committee at 9.60 + 12 bp: in B's favour
    // (B is short: a lower price) beyond the spread: WRONG. Judged by the side said (A's), it was RIGHT within g.
    let n = 400;
    let pos = pos183(&w, 10, 6_000, n);
    let note = ticket(&w, &pos.s, SIDE_A, STOP, 0, 0, FEE, n + 1);
    let (b, st, tk, _) = exit183(&w, &pos, &note, SIDE_A, STOP_LINE, T0, &w.b, n + 2).expect("B's execution of A's stop");
    let live = nth(&ok(&w, "B's execution", &b), 0, st, LANDED);
    let fd = coin(&w.a, n + 3);
    let (bp, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.a), 2, w.payer(&w.a, &fd)).unwrap();
    let q = nth(&ok(&w, "A disputes", &bp), 0, q, DISPUTED);
    let on = pos.s.bound_by(KIND_POSITION_CLOSE, SIDE_A, T0, &xk(&w.b));
    let c = STOP_LINE * 10_012 / 10_000;
    assert!(kpf_protocol::thin::price_right_sided(&pos.s.legs[0], STOP_LINE, c, 50, 10, kpf_protocol::thin::favours_up(KIND_POSITION_CLOSE, SIDE_A, &pos.s.legs[0])), "by the side said, A's, it was right");
    let cited = w.cited(c);
    let fc = coin(&w.c, n + 4);
    let (ba, right) = tb::bilateral_answer_price(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerPrice"), (&w.script("KpfPriceCite"), &cited), xk(&w.c), w.payer(&w.c, &fc), None).unwrap();
    assert!(!right, "the counterparty 12 bp in its own favour: WRONG");
    ok(&w, "the shade answered WRONG", &ba);
}

#[test]
fn the_fee_is_paid_only_when_the_close_is_applied() {
    the_fee_is_paid_only_when_the_close_is_applied_in(&world());
}

fn the_fee_is_paid_only_when_the_close_is_applied_in(w: &W) {
    // A late exit (landed beyond the max delay): voided, the position again exactly as it was, nothing of the note in it
    // (the execution wrote the note again); the stater's stake is the rule's bond alone, the cut burned (a stranger),
    // 0.1 KAS to the ender; the ticket stands and executes again (review IR14-1).
    let pos = pos183(&w, 10, 6_000, 500);
    let note = ticket(&w, &pos.s, SIDE_A, STOP, 0, 0, FEE, 501);
    let (b, st, _, _) = exit183(&w, &pos, &note, SIDE_A, STOP_LINE, T0, &w.f, 502).unwrap();
    let sg = ok(&w, "a stranger's stop", &b);
    let note = find(&w, &sg, &note.s.hash(), note.s, 6_800);
    let live = nth(&sg, 0, st, (T0 + 300) as u64);
    let on = pos.s.bound_by(KIND_POSITION_CLOSE, SIDE_A, T0, &xk(&w.f));
    assert_eq!(on.hash(), pos.s.hash(), "a stranger binds the position as it was");
    let fv = coin(&w.a, 503);
    let bv = tb::bilateral_void(&w.lib, &live, &on, &w.script("KpfStmtVoid"), xk(&w.c), w.payer(&w.a, &fv)).expect("a void");
    let sv = ok(&w, "the late stop voided", &bv);
    let again = find(&w, &sv, &pos.s.hash(), pos.s.clone(), 7_000);
    assert_eq!(again.value, pos.value, "the position again exactly as it was: nothing of the note in it");
    assert_eq!(paid_to(&sv, &xk(&w.c)), 10_000_000, "the ender has 0.1 KAS");
    let cut = (st.bond - 10_000_000) / 4;
    assert_eq!(paid_to(&sv, &xk(&w.f)), st.bond - 10_000_000 - cut, "the stater has its bond less the ender's pay and the cut: nothing of the fee");
    assert!(note.s.of_183(&again.s), "the ticket stands on the position again");
    let (b, ..) = exit183(&w, &again, &note, SIDE_A, STOP_LINE, T0 + 600, &w.f, 504).expect("the ticket executes again");
    ok(&w, "the ticket executed again after a late execution voided", &b);
    // A lie answered WRONG: the position again, holding the note's coins.
    let pos = pos183(&w, 10, 6_000, 520);
    let note = ticket(&w, &pos.s, SIDE_A, STOP, 0, 0, FEE, 521);
    let (b, st, tk, _) = exit183(&w, &pos, &note, SIDE_A, STOP_LINE, T0, &w.f, 522).unwrap();
    let sg = ok(&w, "a stranger's stop", &b);
    let note = find(&w, &sg, &note.s.hash(), note.s, LANDED);
    let live = nth(&sg, 0, st, LANDED);
    let fd = coin(&w.a, 523);
    let (bp, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.a), 2, w.payer(&w.a, &fd)).unwrap();
    let q = nth(&ok(&w, "A disputes", &bp), 0, q, DISPUTED);
    assert_eq!(q.value, live.value + st.bond as u64, "the dispute's bond is the rule's, nothing of the fee");
    let cited = w.cited(P10);
    let fc = coin(&w.c, 524);
    let on = pos.s.bound_by(KIND_POSITION_CLOSE, SIDE_A, T0, &xk(&w.f));
    let (ba, right) = tb::bilateral_answer_price(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerPrice"), (&w.script("KpfPriceCite"), &cited), xk(&w.c), w.payer(&w.c, &fc), None).unwrap();
    assert!(!right);
    let sa = ok(&w, "the lie answered WRONG", &ba);
    let again = find(&w, &sa, &pos.s.hash(), pos.s.clone(), 7_000);
    assert_eq!(again.value, pos.value, "the position again exactly as it was: nothing of the note in it");
    assert_eq!(paid_to(&sa, &xk(&w.f)), 0, "the liar is paid nothing, of the fee or its bond");
    assert!(note.s.of_183(&again.s), "the ticket stands on the position again");
    let (b, ..) = exit183(&w, &again, &note, SIDE_A, STOP_LINE, T0 + 600, &w.f, 525).expect("the ticket executes again");
    ok(&w, "the ticket executed again after a lie answered WRONG", &b);
}

#[test]
fn the_counterpartys_hand_over_leaves_the_ticket_alive() {
    the_counterpartys_hand_over_leaves_the_ticket_alive_in(&world());
}

fn the_counterpartys_hand_over_leaves_the_ticket_alive_in(w: &W) {
    let pos = pos183(&w, 10, 6_000, 600);
    let note = ticket(&w, &pos.s, SIDE_A, STOP, 0, 0, FEE, 601);
    // B hands its side to C; A does not sign.
    let f = vec![fund_at(xk(&w.b), 602, 6_100)];
    let (bh, next) = tb::bilateral_hand_over(&w.lib, &pos, &w.script("KpfBiHandOver"), SIDE_B, xk(&w.c), 0, w.payer(&w.b, &f)).expect("B's hand-over");
    let sh = ok(&w, "B hands its side to C", &bh);
    let moved = find(&w, &sh, &next.hash(), next.clone(), 6_100);
    assert!(note.s.of_183(&moved.s), "the ticket is A's: it still fits");
    let (b, ..) = exit183(&w, &moved, &note, SIDE_A, STOP_LINE, T0, &w.f, 603).expect("the stop after B's hand-over");
    ok(&w, "A's stop executed after B's hand-over", &b);
}

#[test]
fn each_operation_on_the_users_side_kills_it() {
    each_operation_on_the_users_side_kills_it_in(&world());
}

fn each_operation_on_the_users_side_kills_it_in(w: &W) {
    let pos = pos183(&w, 10, 6_000, 700);
    let x = &pos.s;
    let note = ticket(&w, x, SIDE_A, STOP, 0, 0, FEE, 701);
    let dead = |y: &Bilateral, what: &str, n: u32| {
        assert!(!note.s.of_183(y), "{what}: the ticket no longer fits");
        let p = OLive { s: y.clone(), value: y.pot() as u64, ..pos.clone() };
        assert!(exit183(&w, &p, &note, SIDE_A, STOP_LINE, 7_000, &w.f, n).is_err(), "{what}: the model refuses");
        let r = forged_refused(&w, &p, &note, SIDE_A, STOP_LINE, 7_000, &w.f, FEE, n + 1);
        assert!(!r.is_empty(), "{what}: the script refuses");
    };
    // A's hand-over: another key at A's place.
    let f = vec![fund_at(xk(&w.a), 702, 6_100)];
    let (_, handed) = tb::bilateral_hand_over(&w.lib, &pos, &w.script("KpfBiHandOver"), SIDE_A, xk(&w.c), 0, w.payer(&w.a, &f)).unwrap();
    dead(&handed, "A's hand-over", 710);
    // A's statement that comes back: A's time written (odd).
    dead(&x.bound(KIND_POSITION_CLOSE, SIDE_A, T0), "A's own close that came back", 720);
    // A's withdrawal applied (A's time written). B's applied withdrawal leaves A's ticket standing: EXIT-ONE's (D) is
    // retired and the ticket binds no entry (docs/DESIGN-LAYOUT-W3.md, 4.1).
    let (st, tk) = x.take(SIDE_A, KAS, &[P10], T0, pos.value as i64).unwrap();
    let after_a = x.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0).took_at(SIDE_A, KAS, &tk.rows, T0).unwrap();
    assert_eq!(st.outs.list()[0].to, after_a.hash());
    dead(&after_a, "A's withdrawal applied", 730);
    let (st, tk) = x.take(SIDE_B, KAS, &[P10], T0, pos.value as i64).unwrap();
    let after_b = x.bound(KIND_POSITION_WITHDRAW, SIDE_B, T0).took_at(SIDE_B, KAS, &tk.rows, T0).unwrap();
    assert_eq!(st.outs.list()[0].to, after_b.hash(), "the model's position after is the one the statement writes");
    assert_eq!(after_b.a_cooldown, x.a_cooldown, "B's withdrawal leaves A's time as it was");
    assert!(note.s.of_183(&after_b), "B's withdrawal applied: A's ticket stands");
    // A merge by nobody's signature leaves the ticket standing: A's birth and time are the first's on a tie, and the ticket
    // follows its leg (docs/DESIGN-LAYOUT-W3.md, "As built, build BIRTH"). A merge A signs is A's own act: A's time 2
    // more, the ticket dead.
    let pos2 = pos183(&w, 9, 6_000, 750);
    let (s1, s2) = (Shown { x, held: pos.value as i64, landed: 6_000 }, Shown { x: &pos2.s, held: pos2.value as i64, landed: 6_000 });
    let merged = Bilateral::merge(&s1, &s2, 6_400, By::Nobody).expect("a merge by nobody");
    assert!(note.s.on_183(&merged).is_some(), "a merge by nobody: A's ticket follows its position");
    let merged_a = Bilateral::merge(&s1, &s2, 6_400, By::A).expect("a merge A signs");
    assert_eq!(merged_a.a_cooldown, x.a_cooldown + 2, "A signs: A's time 2 more");
    dead(&merged_a, "a merge A signs", 760);
}

#[test]
fn a_dead_ticket_never_fires_again_even_when_bytes_recur() {
    a_dead_ticket_never_fires_again_even_when_bytes_recur_in(&world());
}

fn a_dead_ticket_never_fires_again_even_when_bytes_recur_in(w: &W) {
    let pos = pos183(&w, 10, 6_000, 800);
    let x = &pos.s;
    let note = ticket(&w, x, SIDE_A, STOP, 0, 0, FEE, 801);
    // B withdraws at 9.9, then back at 10: the legs and entries are A's old ones again. A's ticket stood through both (the
    // counterparty's acts end no ticket: docs/DESIGN-LAYOUT-W3.md, 4.1); A's own act ends it, and it never fits again.
    let (_, tk1) = x.take(SIDE_B, KAS / 2, &[990_000_000], T0, pos.value as i64).unwrap();
    let y = x.bound(KIND_POSITION_WITHDRAW, SIDE_B, T0).took_at(SIDE_B, KAS / 2, &tk1.rows, T0).unwrap();
    // (B's own time after its first withdrawal is T0 + 2,601: its next statement is of 9,200.)
    let t1 = 9_200;
    let (_, tk2) = y.take(SIDE_B, KAS / 2, &[P10], t1, y.pot()).unwrap();
    let z = y.bound(KIND_POSITION_WITHDRAW, SIDE_B, t1).took_at(SIDE_B, KAS / 2, &tk2.rows, t1).unwrap();
    assert_eq!(z.legs, x.legs, "the old legs and entries again");
    assert!(z.a_cooldown == x.a_cooldown && note.s.of_183(&y) && note.s.of_183(&z), "A's time as it was: the ticket stood through B's two withdrawals");
    // A's own withdrawal, applied, writes A's time: the ticket ends, and B's acts never bring it back.
    let (_, tk3) = z.take(SIDE_A, KAS / 2, &[P10], t1, z.pot()).unwrap();
    let z2 = z.bound(KIND_POSITION_WITHDRAW, SIDE_A, t1).took_at(SIDE_A, KAS / 2, &tk3.rows, t1).unwrap();
    assert!(z2.a_cooldown > z.a_cooldown && !note.s.of_183(&z2), "A's own act ends its ticket");
    let p = OLive { s: z2.clone(), value: z2.pot() as u64, ..pos.clone() };
    assert!(!forged_refused(&w, &p, &note, SIDE_A, STOP_LINE, 9_300.max(z2.a_cooldown / 100 * 100 + 100), &w.f, FEE, 810).is_empty(), "the script refuses it");
    // A position of the same terms, legs and entries, born later at the engine's match: another stamp.
    let t = w.tpl();
    let long = BilateralOrder { tpl: t.hash(), owner: xk(&w.a), direction: 1, left: 10 * SC, price: P10, margin: 10 * KAS, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] };
    let short = BilateralOrder { owner: xk(&w.b), direction: 2, ..long };
    let place = |o: &BilateralOrder, who: &Keypair, n: u32, daa: u64| {
        let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
        let f = coin(who, n);
        let b = tb::bilateral_place(&w.lib, &anchor, &w.script("KpfOrderPlace"), o, w.payer(who, &f)).expect("a placement");
        find(&w, &ok(&w, "an order placed", &b), &o.hash(), *o, daa)
    };
    let (l, s) = (place(&long, &w.a, 820, 8_001), place(&short, &w.b, 821, 7_990));
    let f = coin(&w.f, 822);
    let (bm, m) = tb::bilateral_match(&w.lib, &t, &l, &s, &w.script("KpfOrderMatch"), 10 * SC, P10, w.payer(&w.f, &f)).expect("a match");
    let sm = ok(&w, "the match stamps both times (E)", &bm);
    assert_eq!((m.position.a_cooldown, m.position.b_cooldown), (8_002, 8_002), "the later landing, made even");
    let born = find(&w, &sm, &m.position.hash(), m.position.clone(), 8_010);
    assert_eq!(born.s.legs, x.legs);
    assert!(!note.s.of_183(&born.s), "a position born later never takes the old ticket");
    assert!(!forged_refused(&w, &born, &note, SIDE_A, STOP_LINE, 8_100, &w.f, FEE, 830).is_empty());
    // Its first statement waits at most a grid time: at 8,100 A closes.
    let fa = coin(&w.a, 831);
    let (bc, ..) = tb::bilateral_close(&w.lib, &born, &w.script("KpfBiState"), SIDE_A, &[P10], 8_100, w.payer(&w.a, &fa)).expect("A's close at the next grid time");
    ok(&w, "A's first close after the stamp", &bc);
}

#[test]
fn every_line_a_sompi_off_is_refused() {
    every_line_a_sompi_off_is_refused_in(&world());
}

fn every_line_a_sompi_off_is_refused_in(w: &W) {
    let pos = pos183(&w, 10, 6_000, 900);
    let x = &pos.s;
    let both = ticket(&w, x, SIDE_A, STOP, TAKE, 0, FEE, 901);
    let after = ticket(&w, &pos183(&w, 10, 6_002, 902).s, SIDE_A, 0, 0, T0, FEE, 903);
    let by = &w.f;
    // The low line: at it taken, a sompi above refused (the model, and the script with a forged statement).
    assert!(exit183(&w, &pos, &both, SIDE_A, STOP_LINE, T0, by, 910).is_ok());
    assert!(exit183(&w, &pos, &both, SIDE_A, STOP_LINE + 1, T0, by, 911).is_err());
    assert_eq!(forged_refused(&w, &pos, &both, SIDE_A, STOP_LINE + 1, T0, by, FEE, 912), vec![1], "a sompi above the low line: refused at the copy");
    // The high line: at it taken (at 11.0275 A's close stands), a sompi below refused.
    assert!(exit183(&w, &pos, &both, SIDE_A, TAKE_LINE, T0, by, 913).is_ok());
    assert_eq!(forged_refused(&w, &pos, &both, SIDE_A, TAKE_LINE - 1, T0, by, FEE, 914), vec![1], "a sompi below the high line: refused");
    // The time: at it taken, a grid time before refused (any price).
    let pa = pos183(&w, 10, 6_002, 902);
    assert!(exit183(&w, &pa, &after, SIDE_A, P10, T0, by, 915).is_ok(), "at the note's time, at the market");
    assert_eq!(forged_refused(&w, &pa, &after, SIDE_A, P10, T0 - 100, by, FEE, 916), vec![1], "before the note's time: refused");
    // The fee's entry a sompi short of what the note holds, or a sompi more: refused.
    assert_eq!(forged_refused(&w, &pos, &both, SIDE_A, STOP_LINE, T0, by, FEE - 1, 917), vec![1], "the fee's entry a sompi short");
    assert_eq!(forged_refused(&w, &pos, &both, SIDE_A, STOP_LINE, T0, by, FEE + 1, 918), vec![1], "the fee's entry a sompi more");
    // A's note spent by a close of B's side: refused (the note binds A's side).
    assert!(exit183(&w, &pos, &both, SIDE_B, STOP_LINE, T0, by, 919).is_err());
    assert!(!forged_refused(&w, &pos, &both, SIDE_B, 1_030_000_000, T0, by, FEE, 920).is_empty(), "A's note on B's close");
    // A note one DAA off A's time (another hu): refused.
    let off = OLive { s: ExitNote { hu: blake2b(&[&[0x20u8][..], &x.fixed_hash()[..], &[0x08], &kpf_protocol::state::sm8(x.a_cooldown + 1)].concat()), ..both.s }, ..both.clone() };
    let off = placed(&w, off.s, TICKET, 921);
    assert!(!forged_refused(&w, &pos, &off, SIDE_A, STOP_LINE, T0, by, FEE, 922).is_empty(), "a note of A's time a DAA off");
    // The exit's own fields are those a placement takes: no take of a note to the mark passes (its `to` signs).
    assert!(exit::is_exit_to(&both.s.offer().to));
}

#[test]
fn ir12_1_no_hold_off_through_an_exit() {
    ir12_1_no_hold_off_through_an_exit_in(&world());
}

fn ir12_1_no_hold_off_through_an_exit_in(w: &W) {
    // A stranger's stop dated ahead and sent at the present: refused at the copy (the live t0 fix, through the note).
    let pos = pos183(&w, 10, 6_000, 1_000);
    let note = ticket(&w, &pos.s, SIDE_A, STOP, 0, 0, FEE, 1_001);
    let (b, ..) = exit183(&w, &pos, &note, SIDE_A, STOP_LINE, 499_999_999_900, &w.f, 1_002).expect("built, dated ahead");
    let mut c = b.clone();
    c.tx.lock_time = 6_520;
    assert_eq!(refused(&w, &c), vec![copy_at(&b, "KpfBiState")], "dated ahead: refused at the copy alone");
    // The counterparty whose own time is ahead (its own failed statement wrote it) states A's stop before it: refused.
    let y = pos.s.bound(KIND_POSITION_CLOSE, SIDE_B, T0);
    let p = OLive { s: y.clone(), value: y.pot() as u64, ..pos.clone() };
    let note2 = ticket(&w, &y, SIDE_A, STOP, 0, 0, FEE, 1_003);
    assert!(exit183(&w, &p, &note2, SIDE_A, STOP_LINE, 7_000, &w.b, 1_004).is_err(), "the model refuses B before its own time");
    assert_eq!(forged_refused(&w, &p, &note2, SIDE_A, STOP_LINE, 7_000, &w.b, FEE, 1_005), vec![1], "the script refuses it");
    assert!(exit183(&w, &p, &note2, SIDE_A, STOP_LINE, 9_200, &w.b, 1_006).is_ok(), "at its own time, taken");
    // A stranger's failed exit writes no time: A's own close at the next grid time passes on the position as it was.
    let fa = coin(&w.a, 1_007);
    let (bc, ..) = tb::bilateral_close(&w.lib, &pos, &w.script("KpfBiState"), SIDE_A, &[P10], T0 + 100, w.payer(&w.a, &fa)).expect("A's own close");
    ok(&w, "A's own close after a stranger's failed exit", &bc);
}

// ---------------------------------------------------------------- the form of 249 bytes

struct Opened {
    r: OLive<Reserve>,
    seed: [u8; 32],
}

fn open(w: &W, owner: &Keypair, held: i64, n: u32) -> Opened {
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let f = coin(owner, n);
    let (b, r) = eb::reserve_open_bilateral(&w.lib, &anchor, &w.script("KpfResOpenBilateral"), terms(), w.tpl().committee, xk(owner), held, 1_000, w.payer(owner, &f)).expect("an opening");
    let sg = ok(w, "a reserve opened", &b);
    Opened { r: find(w, &sg, &r.hash(), r, 6_000), seed: thb::reserve_seed(&anchor) }
}

thread_local! {
    static TERMS: RefCell<HashMap<[u8; 32], Vec<u8>>> = RefCell::new(Default::default());
}
fn known(b: Vec<u8>) -> [u8; 32] {
    let h = blake2b(&b);
    TERMS.with(|m| m.borrow_mut().insert(h, b));
    h
}
fn shown(h: &[u8; 32]) -> Vec<u8> {
    TERMS.with(|m| m.borrow().get(h).cloned()).unwrap_or_else(|| h.to_vec())
}

fn order(w: &W, owner: &Keypair, r: Option<&Opened>, way: i64, units: i64, margin: i64) -> EitherOrder {
    EitherOrder { tpl: known(w.tpl().bytes()), owner: xk(owner), sid: r.map(|o| o.r.s.sid).unwrap_or(NONE), direction: way + TAKES_BEHIND, left: units, price: P10, margin: if r.is_some() { margin.max(BEHIND_LEAST) } else { margin }, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0, seed: [0; 8] }
}

fn place_e(w: &W, o: &EitherOrder, n: u32) -> OLive<EitherOrder> {
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let who = w.who_of(&o.owner);
    let f = coin(who, n);
    let b = eb::place_behind(&w.lib, &anchor, &w.script("KpfOrderPlace"), o, &shown(&o.tpl), w.payer(who, &f)).expect("a placement");
    find(w, &ok(w, "an order placed", &b), &o.hash(), *o, 6_000)
}

/// P249-1: A (`w.a`) long 10 at 10 in the position with 10 KAS against B (`w.b`) short behind a reserve of 300 KAS.
fn p249(w: &W, n: u32) -> (OLive<Either>, OLive<Reserve>) {
    let units = 10 * SC;
    let r = open(w, &w.b, 300 * KAS, n);
    let long = place_e(w, &order(w, &w.a, None, 1, units, 10 * KAS), n + 1);
    let short = place_e(w, &order(w, &w.b, Some(&r), 2, units, 0), n + 2);
    let takes: Vec<LibScript> = w.scripts.iter().filter(|s| s.s == "KpfResTakeLeg").cloned().collect();
    let bb = Behind { reserve: &r.r, seed: r.seed, row: 0, take: &takes[0] };
    let f = coin(&w.f, n + 3);
    let (bt, mb) = eb::match_behind(&w.lib, &w.tpl(), &long, &short, None, Some(&bb), &w.script("KpfOrderMatchBehind"), units, P10, w.payer(&w.f, &f)).expect("a match");
    let sg = ok(w, "a match of one side behind", &bt);
    assert_eq!(mb.m.position.x.a_cooldown, match_stamp(6_000, 6_000), "the 249 match stamps the times (E)");
    let pos = find(w, &sg, &mb.m.position.hash(), mb.m.position.clone(), 6_000);
    let rb = find(w, &sg, &mb.b.as_ref().unwrap().hash(), mb.b.clone().unwrap(), 6_000);
    (pos, rb)
}

fn ticket249(w: &W, e: &Either, side: i64, lo: i64, hi: i64, fee: i64, n: u32) -> OLive<ExitNote> {
    let note = ExitNote { hu: exit::hu_249(e, side).unwrap(), key: e.x.key_of(side).unwrap(), side, lo, hi, after: 0, expiry: 0, fee, k: 1, keep_lo: 0, keep_hi: 0 };
    placed(w, note, TICKET, n)
}

#[test]
fn on_the_249_form() {
    on_the_249_form_in(&world());
}

fn on_the_249_form_in(w: &W) {
    let (pos, rb) = p249(&w, 1_100);
    let e = &pos.s;
    let note = ticket249(&w, e, SIDE_A, STOP, TAKE, FEE, 1_110);
    // A stranger's stop of A (in the position) at the line: stated, applied, the fee to the stater.
    let f = coin(&w.f, 1_111);
    let script = w.script("KpfBiStateBehind");
    let shows = e.end_shows(KIND_POSITION_CLOSE, SIDE_A, &[STOP_LINE], T0, pos.value as i64).is_some();
    let (b, st, _, _) = eb::exit_behind(&w.lib, &pos, &note, &script, SIDE_A, &[STOP_LINE], T0, xk(&w.f), shows.then_some(&rb), w.payer(&w.f, &f)).expect("a stranger's stop on 249");
    let sg = ok(&w, "a stranger's stop on the 249 form", &b);
    assert_eq!(st.position, e.hash(), "a stranger writes no time");
    assert_eq!(st.outs.list().last().copied(), Some(Out { key: true, to: xk(&w.f), value: FEE }));
    let live = nth(&sg, 0, st.clone(), LANDED);
    let fa = coin(&w.c, 1_112);
    let ab = tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.c, &fa)).expect("an apply");
    let sa = ok(&w, "the 249 stop applied", &ab);
    assert!(paid_to(&sa, &xk(&w.f)) >= st.bond + FEE, "the stater is paid its bond and the fee");
    // Below A's maintenance and the tolerance more (9.5238 on P249-1): the counterparty's execution of A's stop is
    // refused by the model and answered WRONG; A's own close there is RIGHT, paying the fee.
    let low = 950_000_000;
    let (pos2, rb2) = p249(&w, 1_200);
    let note2 = ticket249(&w, &pos2.s, SIDE_A, STOP, 0, FEE, 1_210);
    let fb = coin(&w.b, 1_211);
    assert!(eb::exit_behind(&w.lib, &pos2, &note2, &script, SIDE_A, &[low], T0, xk(&w.b), None, w.payer(&w.b, &fb)).is_err(), "the model refuses another key below the line");
    let (own, _, _) = pos2.s.ends_by(KIND_POSITION_CLOSE, SIDE_A, &[low], T0, pos2.value as i64).expect("A's own close below the line");
    assert!(own.outs.list().iter().map(|o| o.value).sum::<i64>() > 0);
    let bound_own = pos2.s.bound(KIND_POSITION_CLOSE, SIDE_A, T0);
    let rows = pos2.s.x.trace_without_at(&[low], 1, T0);
    let fee_end = bound_own.ended(KIND_POSITION_CLOSE, SIDE_A, 1, &rows, &xk(&w.a), pos2.value as i64).expect("its end").fee;
    assert!(fee_end > 0, "A's own close below the line pays the liquidation fee");
    let bound_b = pos2.s.bound_by(KIND_POSITION_CLOSE, SIDE_A, T0, &xk(&w.b));
    assert!(bound_b.ended(KIND_POSITION_CLOSE, SIDE_A, 1, &rows, &xk(&w.b), pos2.value as i64).is_none(), "another key's close there has no end: WRONG at point 0 (IR12-5)");
    let _ = rb2;
    // The counterparty's mark (B behind, kind 2) applied leaves A's time as it was (EXIT-ONE's (D) retired), so A's note
    // stands (docs/DESIGN-LAYOUT-W3.md, 4.1).
    let (pos3, rb3) = p249(&w, 1_300);
    let note3 = ticket249(&w, &pos3.s, SIDE_A, STOP, 0, FEE, 1_310);
    let fm = coin(&w.b, 1_311);
    let down = 970_000_000;
    let shows = pos3.s.mark_shows(SIDE_B, down, T0, pos3.value as i64).is_some();
    let (bm, stm, tkm, m) = eb::mark_behind(&w.lib, &pos3, &script, SIDE_B, 0, down, T0, shows.then_some(&rb3), w.payer(&w.b, &fm)).expect("B's mark");
    ok(&w, "B's mark", &bm);
    assert_eq!(m.next.x.a_cooldown, pos3.s.x.a_cooldown, "the mark leaves A's time as it was");
    assert!(note3.s.of_249(&m.next), "A's note still fits the marked position");
    assert!(pos3.s.bound(KIND_POSITION_WITHDRAW, SIDE_B, T0).mark_end_right(&tkm, &xk(&w.b), &stm.outs, stm.held), "the answer's model holds it");
}

#[test]
fn replace_and_place_many() {
    replace_and_place_many_in(&world());
}

fn replace_and_place_many_in(w: &W) {
    let script = w.script("KpfOfferPlaceBilateral");
    // Tickets placed through one anchor, one signature. A note is an output under a covenant: two storage units, so a
    // note of v sompi weighs 4 x 10^12 / v grams (KIP-9): 40,000 at 1 KAS, the tickets' default since review IR14-5, so
    // nine fit a block's 500,000 grams in one placeMany. Each ticket transaction pays every mass the mempool ranks it by
    // (`FeeMode::Priority`): its storage mass at the relay floor's rate.
    let xs: Vec<OLive<Bilateral>> = (0..9).map(|i| pos183(&w, 10 + i, 6_000, 1_400 + i as u32)).collect();
    let tickets = |v: u64| -> Vec<(BilateralOffer, u64)> { xs.iter().map(|p| (ExitNote { hu: exit::hu_183(&p.s, SIDE_A).unwrap(), key: xk(&w.a), side: SIDE_A, lo: STOP, hi: 0, after: 0, expiry: 0, fee: FEE, k: 1, keep_lo: 0, keep_hi: 0 }.offer(), v)).collect() };
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(1_420), daa: 6_000 };
    let f = coin(&w.a, 1_421);
    let small = tickets(40_000_000);
    assert!(tb::bilateral_offer_place_many(&w.lib, &anchor, &script, &small[..5], w.payer(&w.a, &f)).is_err(), "five of 0.4 KAS are above a block's storage mass");
    let news = tickets(TICKET as u64);
    let b = tb::bilateral_offer_place_many(&w.lib, &anchor, &script, &news, w.payer(&w.a, &f)).expect("placeMany of nine at 1 KAS");
    let sg = ok(&w, "nine tickets placed", &b);
    println!("placeMany of nine tickets at 1 KAS: {} bytes, storage mass {} (a block: 500,000), fee {} sompi", sg.mass.size, sg.mass.storage, sg.fee);
    assert!(sg.mass.storage < 500_000);
    assert!(sg.fee >= sg.mass.storage * MIN_FEE_RATE, "it pays its storage mass at the relay floor's rate");
    let notes: Vec<OLive<BilateralOffer>> = news.iter().map(|(o, _)| find(&w, &sg, &o.hash(), *o, 6_000)).collect();
    // Ten refused by the builder.
    let mut ten = news.clone();
    ten.push(news[0]);
    assert!(tb::bilateral_offer_place_many(&w.lib, &anchor, &script, &ten, w.payer(&w.a, &f)).is_err());
    // Three replaced by three, the coins moved, in one transaction the key signs.
    let moved: Vec<(BilateralOffer, u64)> = notes[..3].iter().map(|n| (BilateralOffer { base: 950_000_000, ..n.s }, n.value)).collect();
    let f = coin(&w.a, 1_422);
    let br = tb::bilateral_offer_replace(&w.lib, &notes[..3], &moved, &script, w.payer(&w.a, &f)).expect("a replace of three");
    let sr = ok(&w, "three tickets replaced in one transaction", &br);
    println!("replace of three tickets: {} bytes, storage mass {}", sr.mass.size, sr.mass.storage);
    for (o, _) in &moved {
        find(&w, &sr, &o.hash(), *o, 6_000);
    }
    // Two in, none out: the coins to the key.
    let f = coin(&w.a, 1_423);
    let bc = tb::bilateral_offer_replace(&w.lib, &notes[3..5], &[], &script, w.payer(&w.a, &f)).expect("two cancelled");
    let sc = ok(&w, "two tickets spent, none written", &bc);
    assert!(paid_to(&sc, &xk(&w.a)) >= 2 * TICKET);
    // A note of another key is refused by the builder (the script holds each note it spends to the hash of its fields
    // with the one key that signs, `noteOf(olds, i, key)`).
    let bnote = ticket(&w, &pos183(&w, 10, 6_000, 1_430).s, SIDE_B, 0, STOP, 0, FEE, 1_431);
    let mixed = vec![notes[5].clone(), OLive { s: bnote.s.offer(), value: bnote.value, id: bnote.id, op: bnote.op, daa: bnote.daa }];
    assert!(tb::bilateral_offer_replace(&w.lib, &mixed, &[], &script, w.payer(&w.a, &f)).is_err());
}

#[test]
fn four_copies_by_library_copy() {
    four_copies_by_library_copy_in(&world());
}

fn four_copies_by_library_copy_in(w: &W) {
    for (k, name) in tb::EXIT_COPIES.iter().enumerate() {
        let f = vec![KeyUtxo { amount: 100 * KAS as u64, ..fund_at(xk(&w.f), 1_500 + k as u32, 6_000) }];
        let b = tb::bilateral_lib_copy(&w.lib, &w.script("KpfLibCopy"), &w.script(name), 3, w.payer(&w.f, &f)).expect("a copy");
        let sg = ok(&w, &format!("three more copies of {name}"), &b);
        let spk = tb::bilateral_script_spk(name).unwrap();
        assert_eq!(sg.tx.outputs.iter().filter(|o| o.script_public_key == spk).count(), 4, "{name}: the copy and three more");
    }
}

#[test]
fn sizes_and_stacks() {
    let w = world();
    // Every path of this file on one world, so that the deepest stack each script asked is counted over all of them.
    stops_executed_by_a_stranger_the_counterparty_and_the_users_own_key_in(&w);
    a_trigger_not_met_is_answered_wrong_in(&w);
    the_fee_is_paid_only_when_the_close_is_applied_in(&w);
    the_counterpartys_hand_over_leaves_the_ticket_alive_in(&w);
    each_operation_on_the_users_side_kills_it_in(&w);
    a_dead_ticket_never_fires_again_even_when_bytes_recur_in(&w);
    every_line_a_sompi_off_is_refused_in(&w);
    ir12_1_no_hold_off_through_an_exit_in(&w);
    on_the_249_form_in(&w);
    replace_and_place_many_in(&w);
    four_copies_by_library_copy_in(&w);
    point_zero_of_an_exit_in(&w);
    the_raise_answered_in(&w);
    the_legs_form_exit_in(&w);
    let before: [(&str, usize); 14] = [("KpfBiState", 1_932), ("KpfBiStateBehind", 2_486), ("KpfBiStateLegsBehind", 2_183), ("KpfBiAnswerClose", 3_298), ("KpfBiAnswerCloseBehind", 2_871), ("KpfBiAnswerCloseLegsBehind", 2_961), ("KpfBiAnswerPrice", 1_686), ("KpfBiAnswerPriceHoldingFee", 1_687), ("KpfStmtVoid", 1_643), ("KpfBiAnswerWithdraw", 2_189), ("KpfBiAnswerWithdrawBehind", 2_504), ("KpfOrderMatch", 3_061), ("KpfOrderMatchBehind", 4_145), ("KpfOfferPlaceBilateral", 1_789)];
    for (name, was) in before {
        let now = kpf_protocol::split::most_len(name);
        println!("{name}: {was} -> {now} bytes ({:+}); deepest stack here {:?} of 244", now as i64 - was as i64, w.most.borrow().get(name));
    }
    for (name, d) in w.most.borrow().iter() {
        assert!(*d < 230, "{name}: the stack held {d} items (the project's budget is 230 of the engine's 244)");
    }
}

/// Point 0 of an exit, at the engine: a stranger's stop on 183 bytes disputed at its end is answered RIGHT by
/// `KpfBiAnswerClose`, which reads the fee's entry in the outputs shown (`ob`); on 249 bytes the counterparty's
/// execution of A's note below A's maintenance and the tolerance more (which the model refuses; forged here, the state
/// script takes it, it checks no band) is answered WRONG by `KpfBiAnswerCloseBehind` (IR12-5), and the other verdict
/// refused.
#[test]
fn point_zero_of_an_exit() {
    point_zero_of_an_exit_in(&world());
}

fn point_zero_of_an_exit_in(w: &W) {
    let pos = pos183(&w, 10, 6_000, 1_700);
    let note = ticket(&w, &pos.s, SIDE_A, STOP, 0, 0, FEE, 1_701);
    let (b, st, tk, _) = exit183(&w, &pos, &note, SIDE_A, STOP_LINE, T0, &w.f, 1_702).unwrap();
    let live = nth(&ok(&w, "a stranger's stop", &b), 0, st, LANDED);
    let fd = coin(&w.a, 1_703);
    let (bp, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.a), 0, w.payer(&w.a, &fd)).unwrap();
    let q = nth(&ok(&w, "A disputes its end", &bp), 0, q, DISPUTED);
    let on = pos.s.bound_by(KIND_POSITION_CLOSE, SIDE_A, T0, &xk(&w.f));
    let fc = coin(&w.c, 1_704);
    let (ba, right) = tb::bilateral_answer_withdraw(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerClose"), xk(&w.c), w.payer(&w.c, &fc), None).unwrap();
    assert!(right, "a stranger's stop, its fee's entry the last: its end is right");
    ok(&w, "point 0 of a stranger's stop answered RIGHT", &ba);
    let fc = coin(&w.c, 1_705);
    let (forced, _) = tb::bilateral_answer_withdraw(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerClose"), xk(&w.c), w.payer(&w.c, &fc), Some(false)).unwrap();
    assert!(!refused(&w, &forced).is_empty(), "WRONG of a right end is refused");

    // 249: B executes A's note at 9.50, below A's line 9.5238.
    let (pos2, _) = p249(&w, 1_710);
    let e = &pos2.s;
    let note2 = ticket249(&w, e, SIDE_A, STOP, 0, FEE, 1_720);
    let low = 950_000_000;
    let held = pos2.value as i64;
    let (own, tk2, en) = e.ends_by(KIND_POSITION_CLOSE, SIDE_A, &[low], T0, held).expect("A's own close below its line");
    assert!(en.fee > 0, "A's own close there pays the fee");
    let en = e.exit_end(&en, SIDE_A, FEE).expect("A's due pays the note's fee");
    let mut list = e.end_outs(&en).list().to_vec();
    list.push(Out { key: true, to: xk(&w.b), value: FEE });
    let outs = Outs::of(&list).unwrap();
    let bb = e.bound_by(KIND_POSITION_CLOSE, SIDE_A, T0, &xk(&w.b));
    let bond = e.bond_of_end_shown(KIND_POSITION_CLOSE, SIDE_A, en.note.side, en.note.asked, &xk(&w.b), None);
    let st2 = Statement { position: bb.hash(), stater_key: xk(&w.b), outs, held, bond, ..own };
    let fb = coin(&w.b, 1_721);
    let b2 = eb::state_behind_note(&w.lib, &pos2, &w.script("KpfBiStateBehind"), &st2, &tk2.said(), en.note.side, en.note.asked, None, Some(&note2), w.payer(&w.b, &fb)).unwrap();
    let live2 = nth(&ok(&w, "B's forged execution below A's line: the state script takes it", &b2), 0, st2, LANDED);
    let fd = coin(&w.a, 1_722);
    let (bp, q2) = tb::bilateral_point(&w.lib, &live2, &w.script("KpfStmtDisputePoint"), xk(&w.a), 0, w.payer(&w.a, &fd)).unwrap();
    let q2 = nth(&ok(&w, "A disputes its end", &bp), 0, q2, DISPUTED);
    let fc = coin(&w.c, 1_723);
    let (ba2, right2) = eb::answer_close_behind(&w.lib, &q2, &bb, &tk2, &w.script("KpfBiAnswerCloseBehind"), xk(&w.c), w.payer(&w.c, &fc), None).unwrap();
    assert!(!right2, "another key's exit below the line: WRONG");
    ok(&w, "point 0 answered WRONG (IR12-5)", &ba2);
    let fc = coin(&w.c, 1_724);
    let (forced2, _) = eb::answer_close_behind(&w.lib, &q2, &bb, &tk2, &w.script("KpfBiAnswerCloseBehind"), xk(&w.c), w.payer(&w.c, &fc), Some(true)).unwrap();
    assert!(!refused(&w, &forced2).is_empty(), "RIGHT of it is refused");
}

/// (D) at the answers: B's withdrawal on 183 bytes disputed at its end is answered RIGHT by `KpfBiAnswerWithdraw`,
/// which writes A's time raised as the state script did, and the other verdict is refused; B's mark (behind its reserve)
/// on 249 bytes the same by `KpfBiAnswerWithdrawBehind`.
#[test]
fn the_raise_answered() {
    the_raise_answered_in(&world());
}

fn the_raise_answered_in(w: &W) {
    let pos = pos183(w, 10, 6_000, 1_800);
    let f = coin(&w.b, 1_801);
    let (b, st, tk) = tb::bilateral_withdraw(&w.lib, &pos, &w.script("KpfBiState"), SIDE_B, KAS / 2, &[990_000_000], T0, w.payer(&w.b, &f)).unwrap();
    let live = nth(&ok(w, "B withdraws", &b), 0, st, LANDED);
    let fd = coin(&w.a, 1_802);
    let (bp, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.a), 0, w.payer(&w.a, &fd)).unwrap();
    let q = nth(&ok(w, "A disputes the withdrawal's end", &bp), 0, q, DISPUTED);
    let on = pos.s.bound(KIND_POSITION_WITHDRAW, SIDE_B, T0);
    let fc = coin(&w.c, 1_803);
    let (ba, right) = tb::bilateral_answer_withdraw(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerWithdraw"), xk(&w.c), w.payer(&w.c, &fc), None).unwrap();
    assert!(right, "B's withdrawal, A's time as it was (EXIT-ONE's (D) retired): right");
    ok(w, "the withdrawal's end answered RIGHT", &ba);
    let fc = coin(&w.c, 1_804);
    let (forced, _) = tb::bilateral_answer_withdraw(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerWithdraw"), xk(&w.c), w.payer(&w.c, &fc), Some(false)).unwrap();
    assert!(!refused(w, &forced).is_empty(), "WRONG of it refused");

    let (p2, rb) = p249(w, 1_810);
    let fm = coin(&w.b, 1_820);
    let down = 970_000_000;
    let shows = p2.s.mark_shows(SIDE_B, down, T0, p2.value as i64).is_some();
    let (bm, stm, tkm, _) = eb::mark_behind(&w.lib, &p2, &w.script("KpfBiStateBehind"), SIDE_B, 0, down, T0, shows.then_some(&rb), w.payer(&w.b, &fm)).unwrap();
    let live = nth(&ok(w, "B's mark", &bm), 0, stm, LANDED);
    let fd = coin(&w.a, 1_821);
    let (bp, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.a), 0, w.payer(&w.a, &fd)).unwrap();
    let q = nth(&ok(w, "A disputes the mark's end", &bp), 0, q, DISPUTED);
    let on = p2.s.bound(KIND_POSITION_WITHDRAW, SIDE_B, T0);
    let fc = coin(&w.c, 1_822);
    let (ba, right) = eb::answer_withdraw_behind(&w.lib, &q, &on, &tkm, &w.script("KpfBiAnswerWithdrawBehind"), xk(&w.c), w.payer(&w.c, &fc), None).unwrap();
    assert!(right, "B's mark, A's time as it was: right");
    ok(w, "the mark's end answered RIGHT", &ba);
    let fc = coin(&w.c, 1_823);
    let (forced, _) = eb::answer_withdraw_behind(&w.lib, &q, &on, &tkm, &w.script("KpfBiAnswerWithdrawBehind"), xk(&w.c), w.payer(&w.c, &fc), Some(false)).unwrap();
    assert!(!refused(w, &forced).is_empty(), "WRONG of it refused");
}

/// The legs form (`KpfBiStateLegsBehind`): two positions of A behind its reserve (long 10 at 10, short 5 at 11: two legs
/// of one market and one direction are not merged behind a reserve, docs/DESIGN-LAYOUT-W3.md "STEP-LEGS", SL.4) against
/// B in the position (30 and 20 KAS), merged; B's stop at 10.5 (B is short on the whole: its stop is the high level)
/// executed by a stranger at the line, every leg at that price, and applied with the fee to the stater.
#[test]
fn the_legs_form_exit() {
    the_legs_form_exit_in(&world());
}

fn the_legs_form_exit_in(w: &W) {
    let u = |k: i64| k * SC;
    let p11 = P10 * 11 / 10;
    let oa = open(w, &w.a, 300 * KAS, 1_900);
    let enter = |l: &OLive<EitherOrder>, s: &OLive<EitherOrder>, o: &Opened, n: i64, x: i64, k: u32, a_long: bool| {
        let takes: Vec<LibScript> = w.scripts.iter().filter(|s| s.s == "KpfResTakeLeg").cloned().collect();
        let ba = Behind { reserve: &o.r, seed: o.seed, row: 0, take: &takes[0] };
        let f = coin(&w.f, k);
        let (bl, bs) = if a_long { (Some(&ba), None) } else { (None, Some(&ba)) };
        let (bt, mb) = eb::match_behind(&w.lib, &w.tpl(), l, s, bl, bs, &w.script("KpfOrderMatchBehind"), n, x, w.payer(&w.f, &f)).expect("a match");
        let sg = ok(w, "a match of A behind", &bt);
        let ra = mb.a.clone().or(mb.b.clone()).unwrap();
        (find(w, &sg, &mb.m.position.hash(), mb.m.position.clone(), 6_000), find(w, &sg, &ra.hash(), ra, 6_000))
    };
    let l1 = place_e(w, &EitherOrder { price: P10, ..order(w, &w.a, Some(&oa), 1, u(10), 0) }, 1_901);
    let s1 = place_e(w, &EitherOrder { price: P10, ..order(w, &w.b, None, 2, u(10), 30 * KAS) }, 1_902);
    let (e1, ra) = enter(&l1, &s1, &oa, u(10), P10, 1_903, true);
    let o2 = Opened { r: ra, seed: oa.seed };
    let s2 = place_e(w, &EitherOrder { price: p11, ..order(w, &w.a, Some(&o2), 2, u(5), 0) }, 1_904);
    let l2 = place_e(w, &EitherOrder { price: p11, ..order(w, &w.b, None, 1, u(5), 20 * KAS) }, 1_905);
    let (e2, _) = enter(&l2, &s2, &o2, u(5), p11, 1_906, false);
    let f = coin(&w.f, 1_907);
    let (b, m12) = eb::merge_behind(&w.lib, &e1, &e2, &w.script("KpfBiMergeBehind"), By::Nobody, w.payer(&w.f, &f)).expect("a merge");
    let sg = ok(w, "two positions merged", &b);
    let pos = find(w, &sg, &m12.hash(), m12.clone(), 6_100);
    assert_eq!(pos.s.named("KpfBiStateBehind"), "KpfBiStateLegsBehind");
    let hi = 1_050_000_000;
    let line = (hi * 10_025 + 9_999) / 10_000;
    let note = ticket249(w, &pos.s, SIDE_B, 0, hi, FEE, 1_910);
    let ff = coin(&w.f, 1_911);
    let script = w.script("KpfBiStateLegsBehind");
    assert!(eb::exit_behind(&w.lib, &pos, &note, &script, SIDE_B, &[line - 1, line - 1], T0, xk(&w.f), None, w.payer(&w.f, &ff)).is_err(), "a sompi below the high line: refused");
    // (Build OUT, docs/DESIGN-LEG-OUT.md: on two legs with one side behind the stop takes its leg out, and no close goes
    // through the ticket; two legs of one market take no leg out at the apply (one leg a row), so a stranger's execution
    // waits for their net, and B's own close of the whole stands.)
    assert!(eb::exit_behind(&w.lib, &pos, &note, &script, SIDE_B, &[line, line], T0, xk(&w.f), None, w.payer(&w.f, &ff)).is_err(), "no close of two legs through a ticket");
    assert!(pos.s.legs_out_by(SIDE_B, &[line, line], T0, pos.value as i64, xk(&w.f), &note.s, None).is_err(), "nor a leg out the apply would not take");
    let fb = coin(&w.b, 1_913);
    let (bx, st, _, _) = eb::end_behind_at(&w.lib, &pos, &script, KIND_POSITION_CLOSE, SIDE_B, &[line, line], T0, w.payer(&w.b, &fb)).expect("B's own close on the legs form");
    let sx = ok(w, "B's own close on the legs form", &bx);
    let live = nth(&sx, 0, st.clone(), LANDED);
    let fa = coin(&w.c, 1_912);
    let ab = tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.c, &fa)).expect("an apply");
    ok(w, "the legs form's close applied", &ab);
}
