//! `P_PRICE` and the committee's roll one epoch back, at the engine (docs/RESEARCH-COMMITTEE-ONCHAIN.md, section 7.1,
//! and its "As built, P_PRICE and the roll one epoch back"). Every transaction is built by the library's builders,
//! signed and run in the rusty-kaspa engine (`verify::verify`); a refusal is a built transaction a test changed.
//!
//! A. `KpfStmtDisputePoint.lapse`: a disputed price point (kinds 2 to 4, an even point above 0) lapses once the dispute
//!    is `max(disputePeriod, P_PRICE)` old; a row point, an end and the kinds 5 and up at the period, as before. What
//!    counts a statement's life from the period still holds: an undisputed statement applies at the period, and the
//!    stater's next statement waits for the time its statement wrote, which every lapse comes before.
//! B. `KpfCommittee.roll`: the epoch tables it writes serve `[nf - E, nf + E)`, so a roll that jumps past a time's
//!    epoch still serves that time; a time two epochs back is refused; the tables retire at `nf + 3E`. A member that
//!    joined between the two epochs signs the earlier one, and its stake answers for it; two prices of one time across
//!    the two tables are a member's forfeit.

use std::cell::RefCell;

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint, UtxoEntry};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_build::{self as tb, bilateral_lib_genesis, bilateral_lib_scripts};
use kpf_protocol::cite;
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::{blake2b, sign_price, Attestation, Committee, CommitteeParams, EpochTable, Member, SignedPrice, EMPTY_TABLE, NO_HOLDS};
use kpf_protocol::committee_build::{self as cb, CObj, Staked, COMMITTEE_CARRIER};
use kpf_protocol::cross::{XTerms, SIDE_A};
use kpf_protocol::either::*;
use kpf_protocol::either_build::{self as eb, Behind};
use kpf_protocol::oracle_build::{OBuilt, OLive, OPlan, OSigned};
use kpf_protocol::reserve::Reserve;
use kpf_protocol::state::{sm8, LONG, SHORT};
use kpf_protocol::thin::{is_price_point, P_PRICE};
use kpf_protocol::thin_build::{self as thb, hash_spk, Anchor, Cited, LibScript, Payer};
use kpf_protocol::tx::{bv, Arg, KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
/// 10 KAS a unit.
const P10: i64 = 1_000_000_000;
/// The time the statements price at (the price notes' time).
const T0: i64 = 6_500;
/// Where a statement lands, and a dispute of it.
const LANDED: u64 = 6_510;
const DISPUTED: u64 = 6_520;
/// The period and the max delay of every position a match writes at the tool's terms (`DISPUTE_MIN` of the matches,
/// the terms' `late_daa`).
const PERIOD: i64 = 600;
const LATE: i64 = 100;

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x7a;
    TransactionOutpoint { transaction_id: TransactionId::from_bytes(b), index: 0 }
}
fn fund_at(key: [u8; 32], n: u32, daa: u64) -> KeyUtxo {
    KeyUtxo { outpoint: op(10_000 + n), amount: 1_000 * KAS as u64, daa, key }
}
fn coin(who: &Keypair, n: u32) -> Vec<KeyUtxo> {
    vec![fund_at(xk(who), n, 6_000)]
}
fn terms() -> XTerms {
    XTerms { term: 6_048_000, mmr_bps: 500, g_bps: 50, liq_fee_bps: 50, keeper_fee_min: 10_000_000, carrier: 20_000_000, idle_daa: 864_000, grace_daa: 100, late_daa: LATE, quiet_daa: 20 }
}

struct W {
    a: Keypair,
    b: Keypair,
    c: Keypair,
    d: Keypair,
    f: Keypair,
    w: Keypair,
    members: [Keypair; 3],
    keys: KeySet,
    lib: [u8; 32],
    scripts: Vec<LibScript>,
    /// The covenant id the objects are under (a registry's).
    oid: Hash,
    /// The committee's id of the hand-made epoch table that prices the statements.
    cid: Hash,
    market: CMarket,
    table: OLive<EpochTable>,
    chain: RefCell<Vec<(Hash, Hash)>>,
}

impl W {
    fn script(&self, name: &str) -> LibScript {
        self.scripts.iter().find(|s| s.s == name).cloned().unwrap_or_else(|| panic!("{name}"))
    }
    fn takes(&self) -> (LibScript, LibScript) {
        let v: Vec<&LibScript> = self.scripts.iter().filter(|s| s.s == "KpfResTakeLeg").collect();
        (v[0].clone(), v[1].clone())
    }
    fn payer<'a>(&self, who: &Keypair, funds: &'a [KeyUtxo]) -> Payer<'a> {
        Payer { funds, change_to: xk(who), rate: MIN_FEE_RATE }
    }
    fn tpl(&self) -> BilateralTerms {
        BilateralTerms { t: terms(), market: self.market.id(), committee: self.market.committee_id, scale: SC, price_max: self.market.p.price_max, dispute_period: PERIOD, bond_bps: 1_000 }
    }
    fn who_of(&self, key: &[u8; 32]) -> &Keypair {
        [&self.a, &self.b, &self.c, &self.d, &self.f, &self.w].into_iter().find(|k| xk(k) == *key).expect("a key of the world")
    }
    /// A position of 183 bytes as a match writes it at the tool's terms (a dispute period of 600, a max delay of 100):
    /// A long 10 units at 10 KAS against B, 20 KAS of margin a side, live under the registry's id.
    fn base(&self) -> OLive<Bilateral> {
        let t = self.tpl();
        let l = BilateralOrder { tpl: t.hash(), owner: xk(&self.a), direction: LONG, left: 10 * SC, price: P10, margin: 20 * KAS, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0 };
        let s = BilateralOrder { owner: xk(&self.b), direction: SHORT, ..l };
        let x = bilateral_match(&t, &l, 20 * KAS, &s, 20 * KAS, 10 * SC, P10).expect("the model's match").position;
        assert_eq!((x.dispute_period, x.t.late_daa), (PERIOD, LATE), "the position of the tool's terms");
        OLive { value: x.pot() as u64, s: x, id: Some(self.oid), op: op(301), daa: 6_000 }
    }
    /// The statement `st` made on `position`, its stater funding: built, run, and live at `LANDED`.
    fn stated(&self, position: &OLive<Bilateral>, st: &Statement, said: &[u8]) -> OLive<Statement> {
        let who = self.who_of(&st.stater_key);
        let f = coin(who, 30);
        let b = tb::bilateral_state(&self.lib, position, &self.script("KpfBiState"), st, said, self.payer(who, &f)).expect("a statement");
        let s = ok("a statement", &b, &self.keys);
        nth(&s, 0, *st, LANDED)
    }
    /// The point `point` of `st` disputed by W's key: built, run, and live at `DISPUTED`.
    fn pointed(&self, st: &OLive<Statement>, point: i64) -> OLive<Pointed> {
        let f = coin(&self.w, 31);
        let (b, q) = tb::bilateral_point(&self.lib, st, &self.script("KpfStmtDisputePoint"), xk(&self.w), point, self.payer(&self.w, &f)).expect("a dispute");
        let s = ok("a dispute", &b, &self.keys);
        nth(&s, 0, q, DISPUTED)
    }
    /// The lapse of `q` as the builder makes it (its age `Pointed::lapse_age`).
    fn lapse(&self, q: &OLive<Pointed>, n: u32) -> OBuilt {
        thb::point_lapse(&self.lib, q, &self.script("KpfStmtDisputePoint"), self.payer(&self.f, &coin(&self.f, n))).expect("a lapse")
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

fn world() -> W {
    let (a, b, c, d, f, w) = (kp(1), kp(2), kp(3), kp(4), kp(9), kp(5));
    let members = [kp(101), kp(102), kp(103)];
    let mut keys = KeySet::new();
    for k in [&a, &b, &c, &d, &f, &w] {
        keys.add_keypair(*k);
    }
    for k in &members {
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
    let funds = vec![KeyUtxo { amount: 2_000 * KAS as u64, ..fund_at(xk(&f), 1, 6_000) }];
    let (g, lib) = bilateral_lib_genesis(1, 11 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = bilateral_lib_scripts(&gs.tx, 6_000);
    W { a, b, c, d, f, w, members, keys, lib, scripts, oid: Hash::from_bytes([0x52; 32]), cid, market, table, chain: RefCell::new(vec![]) }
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
fn writes(w: &W, sg: &OSigned, h: &[u8; 32]) -> bool {
    let spk = hash_spk(&w.lib, h);
    sg.tx.outputs.iter().any(|o| o.script_public_key == spk)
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
/// The engine refuses it at input `i` (by its script), and for no transaction-level rule.
fn refused_at(what: &str, b: &OBuilt, keys: &KeySet, i: usize) {
    match run(b, keys) {
        Err(No::Engine(inputs, tx)) => {
            assert!(tx.is_empty(), "{what}: refused for a reason that is no script's: {tx:?}");
            assert!(inputs.contains(&i), "{what}: refused, but not by input {i}: {inputs:?}");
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
/// The operation at input 1 told that the object is `age` old (its `ageb`, the second argument).
fn told_age(b: &OBuilt, age: i64) -> OBuilt {
    with_arg(b, 1, 1, bv(&sm8(age)))
}
/// Input `i` spent with the sequence `s` (the age `this.ageDaa` reads).
fn with_sequence(b: &OBuilt, i: usize, s: u64) -> OBuilt {
    let mut c = b.clone();
    c.tx.inputs[i].sequence = s;
    c
}

/// The committee's prices: one a leg.
fn at(x: i64) -> Vec<i64> {
    vec![x]
}

/// The withdrawal, the liquidation and the close of the base position, each the rule's at its price: (what, statement,
/// its trace).
fn three_kinds(pos: &OLive<Bilateral>) -> Vec<(&'static str, Statement, PosWithdraw)> {
    let x = &pos.s;
    let held = pos.value as i64;
    let (s2, t2) = x.take(SIDE_A, 10 * KAS, &at(P10 * 11 / 10), T0, held).expect("A's withdrawal");
    // (At 8.02 KAS A has 0.2 KAS left of 80.2 KAS of worth: below its maintenance less the tolerance, and no step of its
    // leg restores it, so its liquidation is of the whole: docs/DESIGN-LAYOUT-W3.md, 2.1. B states it.)
    let (s3, t3, _) = x.liq(SIDE_A, &at(P10 * 802 / 1_000), T0, held).expect("B's liquidation of A");
    let (s4, t4, _) = x.leave(SIDE_A, &at(P10 * 105 / 100), T0, held).expect("A's close");
    vec![("a withdrawal (kind 2)", s2, t2), ("a liquidation (kind 3)", s3, t3), ("a close (kind 4)", s4, t4)]
}

// ---------------------------------------------------------------- A. P_PRICE

/// A price point of each kind of the 183 form (a withdrawal, a liquidation, a close), disputed: its lapse asks the
/// dispute to be `P_PRICE` (1,800 DAA) old, not the period (600). The lapse the builder makes is taken; told an age of
/// the period, or of a DAA less than `P_PRICE`, the script refuses it (input 1); told `P_PRICE` but spent younger, the
/// object refuses it (input 0, `KpfObject`'s age). The position comes back as the statement bound it, both bonds back.
#[test]
fn pp1_a_price_point_lapses_only_at_p_price() {
    let w = world();
    let pos = w.base();
    assert_eq!(P_PRICE, 1_800);
    for (k, (what, st, tk)) in three_kinds(&pos).into_iter().enumerate() {
        let s = w.stated(&pos, &st, &tk.said());
        let q = w.pointed(&s, 2);
        assert!(is_price_point(st.kind, 2));
        assert_eq!(q.s.lapse_age(), P_PRICE, "{what}: the price point waits P_PRICE");
        let b = w.lapse(&q, 60 + k as u32);
        let sg = ok(&format!("{what}: its price point lapsed at P_PRICE"), &b, &w.keys);
        let m = sg.tx.outputs.len() - 1;
        assert_eq!((sg.tx.outputs[0].value, &sg.tx.outputs[0].script_public_key), (pos.value, &hash_spk(&w.lib, &st.position)), "{what}: the position as the statement bound it");
        assert_eq!((sg.tx.outputs[m].value as i64, sg.tx.outputs[m - 1].value as i64), (st.bond, st.bond), "{what}: both bonds back");
        refused_at(&format!("{what}: its price point lapsed at the period"), &told_age(&b, PERIOD), &w.keys, 1);
        refused_at(&format!("{what}: its price point lapsed a DAA before P_PRICE"), &told_age(&b, P_PRICE - 1), &w.keys, 1);
        refused_at(&format!("{what}: told P_PRICE, spent a DAA younger"), &with_sequence(&b, 0, (P_PRICE - 1) as u64), &w.keys, 0);
    }
}

/// A row point and the end of the same statements lapse at the period, as before: taken at 600, refused at 599. And
/// every kind the dispute takes (2 to 15 but 6) at every point from 0 to 5, built by hand at a period of 600 and of
/// 2,000: the wait is the greater of the period and `P_PRICE` for an even point above 0 of kinds 2 to 4 alone, and the
/// period for every other (the kinds 5 and up at their period, their stater's bond half burned, as before).
#[test]
fn pp2_a_row_an_end_and_the_kinds_five_and_up_lapse_at_the_period() {
    let w = world();
    let pos = w.base();
    for (k, (what, st, tk)) in three_kinds(&pos).into_iter().enumerate() {
        let s = w.stated(&pos, &st, &tk.said());
        for point in [0, 1] {
            let q = w.pointed(&s, point);
            assert_eq!(q.s.lapse_age(), PERIOD, "{what}: point {point} waits the period");
            let b = w.lapse(&q, 70 + 2 * k as u32 + point as u32);
            ok(&format!("{what}: point {point} lapsed at the period"), &b, &w.keys);
            refused_at(&format!("{what}: point {point} lapsed a DAA before the period"), &told_age(&b, PERIOD - 1), &w.keys, 1);
        }
    }
    let outs = Outs::of(&[Out { key: true, to: xk(&w.a), value: 10 * KAS }]).expect("an entry");
    let mut n = 100u32;
    for period in [PERIOD, 2_000] {
        for kind in (2..=15).filter(|k| *k != 6) {
            for point in 0..=5i64 {
                let st = Statement { position: [0x61; 32], dispute_period: period, max_delay: LATE, kind, t0: T0, arg: [0x62; 32], outs, bond: 2 * KAS, stater_key: xk(&w.a), held: 30 * KAS };
                let q = OLive { s: Pointed { st, disputer: xk(&w.w), point }, value: (30 * KAS + 4 * KAS) as u64, id: Some(w.oid), op: op(n), daa: DISPUTED };
                let price = (2..=4).contains(&kind) && point > 0 && point % 2 == 0;
                let wait = if price { period.max(P_PRICE) } else { period };
                assert_eq!((is_price_point(kind, point), q.s.lapse_age()), (price, wait), "kind {kind}, point {point}, period {period}");
                let b = w.lapse(&q, n);
                n += 1;
                ok(&format!("kind {kind}, point {point}, period {period}: lapsed at {wait}"), &b, &w.keys);
                refused_at(&format!("kind {kind}, point {point}, period {period}: lapsed at {}", wait - 1), &told_age(&b, wait - 1), &w.keys, 1);
                if wait > period {
                    refused_at(&format!("kind {kind}, point {point}, period {period}: lapsed at the period"), &told_age(&b, period), &w.keys, 1);
                }
            }
        }
    }
}

/// An undisputed statement applies exactly as fast as before: at an age of the period (600), not a DAA sooner, and
/// `KpfStmtApply` is not of the scripts that changed.
#[test]
fn pp3_an_undisputed_statement_applies_at_the_period() {
    let w = world();
    let pos = w.base();
    for (k, (what, st, tk)) in three_kinds(&pos).into_iter().enumerate() {
        let s = w.stated(&pos, &st, &tk.said());
        let b = tb::bilateral_apply(&w.lib, &s, &w.script("KpfStmtApply"), w.payer(&w.f, &coin(&w.f, 80 + k as u32))).expect("applied");
        ok(&format!("{what}: applied at the period"), &b, &w.keys);
        refused_at(&format!("{what}: applied a DAA before the period"), &told_age(&b, PERIOD - 1), &w.keys, 1);
        refused_at(&format!("{what}: told the period, spent a DAA younger"), &with_sequence(&b, 0, (PERIOD - 1) as u64), &w.keys, 0);
    }
    let before = include_str!("../../../contracts/KpfStmtApply.sil");
    assert!(!before.contains("P_PRICE"), "KpfStmtApply waits the period alone");
}

/// The stater's next statement (`KpfBiState` writes its time, `t0 + 2 (maxDelay + 2 disputePeriod) + 1`, into the
/// position the statement binds) still comes when it did. A's withdrawal at the tool's terms, its price disputed at the
/// last time to dispute (`t0 + 700`), lapses no sooner than `t0 + 2,500`, a hundred DAA before A's time (`t0 + 2,601`):
/// the position comes back first, carrying the time. A's statement of `t0 + 2,600` is refused there (the script reads
/// the time), of `t0 + 2,700`, the first grid time at or after it, taken. Then the same for every pair a match writes:
/// a dispute period of 600 or more and any max delay, the latest lapse `t0 + maxDelay + P + max(P, P_PRICE)` is before
/// the stater's time; tight at 600 and 0 (`t0 + 2,400` and `t0 + 2,401`); a position of a period of 50 (written by
/// hand, which no match writes) would come back after it.
#[test]
fn pp4_the_next_statement_comes_when_it_did() {
    let w = world();
    let pos = w.base();
    let x = &pos.s;
    let p = P10 * 11 / 10;
    let (st, tk) = x.take(SIDE_A, 10 * KAS, &at(p), T0, pos.value as i64).expect("a withdrawal");
    let s = w.stated(&pos, &st, &tk.said());
    assert_eq!(st.last_dispute(), T0 + LATE + PERIOD);
    let q = OLive { daa: st.last_dispute() as u64, ..w.pointed(&s, 2) };
    let sg = ok("the price point disputed at the last time to dispute, lapsed", &w.lapse(&q, 90), &w.keys);
    let bound = x.bound(KIND_POSITION_WITHDRAW, SIDE_A, T0);
    assert_eq!(sg.tx.outputs[0].script_public_key, hash_spk(&w.lib, &bound.hash()), "the position comes back with A's time");
    let latest = st.last_dispute() + q.s.lapse_age();
    assert_eq!((latest, bound.a_cooldown), (T0 + 2_500, T0 + 2_601));
    assert!(latest < bound.a_cooldown, "every lapse comes before the stater's time");
    let again = OLive { s: bound.clone(), value: sg.tx.outputs[0].value, id: Some(w.oid), op: op(91), daa: latest as u64 };
    let raw = |t0: i64| -> (Statement, PosWithdraw) {
        let tk = PosWithdraw { side: SIDE_A, amount: KAS, rows: bound.trace(&at(p)), skip: 0, leave: None };
        let b2 = bound.bound(KIND_POSITION_WITHDRAW, SIDE_A, t0);
        let after = b2.took(SIDE_A, KAS, &tk.rows).expect("taken");
        let outs = Outs::of(&[Out { key: false, to: after.hash(), value: again.value as i64 - KAS }, Out { key: true, to: bound.a_key, value: KAS }]).expect("the outputs");
        (Statement { position: b2.hash(), dispute_period: PERIOD, max_delay: LATE, kind: KIND_POSITION_WITHDRAW, t0, arg: tk.arg(), outs, bond: bound.bond_of(SIDE_A), stater_key: bound.a_key, held: again.value as i64 }, tk)
    };
    let states = |st: &Statement, tk: &PosWithdraw, n: u32| accepted(&tb::bilateral_state(&w.lib, &again, &w.script("KpfBiState"), st, &tk.said(), w.payer(&w.a, &coin(&w.a, n))).expect("built"), &w.keys);
    let (r1, t1) = raw(T0 + 2_600);
    assert!(!states(&r1, &t1, 92), "A states again before its time");
    let (r2, t2) = bound.take(SIDE_A, KAS, &at(p), T0 + 2_700, again.value as i64).expect("at its time");
    assert!(states(&r2, &t2, 93), "A states again at its time");
    // Every pair a match writes (a dispute period from DISPUTE_MIN, 600, to 864,000; a max delay from 0).
    let mut tightest = i64::MAX;
    for period in [600, 601, 650, 700, 900, 1_000, 1_200, 1_799, 1_800, 1_801, 3_000, 86_400, 864_000] {
        for late in [0, 1, 20, 100, 500, 1_000, 100_000] {
            let x2 = Bilateral { dispute_period: period, t: XTerms { late_daa: late, ..x.t }, ..x.clone() };
            let st2 = Statement { dispute_period: period, max_delay: late, ..st };
            for point in [0, 1, 2] {
                let q2 = Pointed { st: st2, disputer: xk(&w.w), point };
                let latest = st2.last_dispute() + q2.lapse_age();
                let next = x2.next_time(T0).expect("a time");
                assert!(latest < next, "period {period}, max delay {late}, point {point}: a lapse at {latest} after the stater's time {next}");
                tightest = tightest.min(next - latest);
            }
        }
    }
    assert_eq!(tightest, 1, "tight at a period of 600 and a max delay of 0");
    let by_hand = Statement { dispute_period: 50, max_delay: LATE, ..st };
    let late_lapse = by_hand.last_dispute() + Pointed { st: by_hand, disputer: xk(&w.w), point: 2 }.lapse_age();
    assert!(late_lapse > Bilateral { dispute_period: 50, ..x.clone() }.next_time(T0).unwrap(), "a period of 50, by hand: the position would come back after the stater's time");
}

/// A griefer holds a right liquidation no longer where members answer. B's right liquidation of A at 8.02 KAS (of the
/// whole: no step of its leg restores A there, docs/DESIGN-LAYOUT-W3.md, 2.1), its
/// price disputed by a key of A's: the lapse at the period, which the griefer could send itself where the answer came
/// later than 60 s, is refused; the members' note answers it RIGHT on arrival, and the statement, standing again, is
/// applied a period after the answer (`t0 + 690` where the answer lands 80 DAA after the dispute). Where it was
/// lapsed at the period, B stated again no sooner than its time, `t0 + 2,601`. A second dispute, of an even point beyond
/// the trace (it waits `P_PRICE` too), is answered RIGHT at once by anyone (`KpfStmtAnswerRow`), no member asked.
#[test]
fn pp5_a_griefer_holds_a_right_liquidation_no_longer_where_members_answer() {
    let w = world();
    let pos = w.base();
    let x = &pos.s;
    let low = P10 * 802 / 1_000;
    let (st, tk, _) = x.liq(SIDE_A, &at(low), T0, pos.value as i64).expect("B's right liquidation of A");
    assert_eq!(st.stater_key, xk(&w.b));
    let s = w.stated(&pos, &st, &tk.said());
    let q = w.pointed(&s, 2);
    let lapse = w.lapse(&q, 110);
    refused_at("the griefer's lapse at the period", &told_age(&lapse, PERIOD), &w.keys, 1);
    refused_at("the griefer's lapse a DAA before P_PRICE", &told_age(&lapse, P_PRICE - 1), &w.keys, 1);
    // The members' price note answers it: RIGHT.
    let cited = w.cited(low);
    let on = x.bound(KIND_POSITION_LIQUIDATE, SIDE_A, T0);
    let (b, right) = tb::bilateral_answer_price(&w.lib, &q, &on, &tk, &w.script("KpfBiAnswerPrice"), (&w.script("KpfPriceCite"), &cited), xk(&w.c), w.payer(&w.c, &coin(&w.c, 111)), None).expect("the answer");
    assert!(right, "the liquidation's price is the committee's");
    let sg = ok("the price answered RIGHT", &b, &w.keys);
    assert_eq!(sg.tx.outputs[0].script_public_key, hash_spk(&w.lib, &st.again().hash()), "the statement stands again");
    let answered = DISPUTED + 80;
    let again = nth(&sg, 0, st.again(), answered);
    // It is applied a period after the answer, as any statement that stands again in time.
    let ab = tb::bilateral_apply(&w.lib, &again, &w.script("KpfStmtApply"), w.payer(&w.f, &coin(&w.f, 112))).expect("applied");
    ok("the liquidation applied a period after the answer", &ab, &w.keys);
    refused_at("applied a DAA sooner", &told_age(&ab, PERIOD - 1), &w.keys, 1);
    let applied = answered as i64 + PERIOD;
    let restated = on.b_cooldown;
    assert_eq!((applied, restated), (T0 + 20 + 80 + 600, T0 + 2_601));
    assert!(applied < restated, "answered, the liquidation applies sooner than a lapse and a new statement");
    // A second dispute: an even point beyond the trace. It waits P_PRICE, and anyone answers it RIGHT at once.
    let beyond = 2 * tk.rows.len() as i64 + 2;
    let (bp, q2) = tb::bilateral_point(&w.lib, &again, &w.script("KpfStmtDisputePoint"), xk(&w.w), beyond, w.payer(&w.w, &coin(&w.w, 113))).expect("a second dispute");
    let q2 = nth(&ok("the griefer's second dispute", &bp, &w.keys), 0, q2, answered + 10);
    assert_eq!(q2.s.lapse_age(), P_PRICE);
    let (rb, right) = tb::bilateral_answer_row(&w.lib, &q2, &tk, beyond, &[0; 32], &x.legs[0], &w.script("KpfStmtAnswerRow"), xk(&w.c), w.payer(&w.c, &coin(&w.c, 114)), None).expect("the answer of a point beyond the trace");
    assert!(right);
    let sg = ok("a point beyond the trace answered RIGHT by anyone", &rb, &w.keys);
    assert_eq!(sg.tx.outputs[0].script_public_key, hash_spk(&w.lib, &st.again().hash()), "standing again");
}

// ---------------------------------------------------------------- A, on the 249 form

fn open(w: &W, owner: &Keypair, held: i64, n: u32) -> (OLive<Reserve>, [u8; 32]) {
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let f = coin(owner, n);
    let (b, r) = eb::reserve_open_bilateral(&w.lib, &anchor, &w.script("KpfResOpenBilateral"), terms(), w.tpl().committee, xk(owner), held, 1_000, w.payer(owner, &f)).expect("an opening");
    let sg = ok("a reserve opened", &b, &w.keys);
    (find(w, &sg, &r.hash(), r, 6_000), thb::reserve_seed(&anchor))
}

thread_local! {
    static TERMS: RefCell<std::collections::HashMap<[u8; 32], Vec<u8>>> = RefCell::new(Default::default());
}
/// The hash of the terms `b`, kept so that a placement shows them (the exposure rule).
fn known(b: Vec<u8>) -> [u8; 32] {
    let h = blake2b(&b);
    TERMS.with(|m| m.borrow_mut().insert(h, b));
    h
}
fn shown(h: &[u8; 32]) -> Vec<u8> {
    TERMS.with(|m| m.borrow().get(h).cloned()).unwrap_or_else(|| h.to_vec())
}

fn order(w: &W, owner: &Keypair, r: Option<&OLive<Reserve>>, way: i64, units: i64, limit: i64, margin: i64) -> EitherOrder {
    EitherOrder { tpl: known(w.tpl().bytes()), owner: xk(owner), sid: r.map(|o| o.s.sid).unwrap_or(NONE), direction: way + TAKES_BEHIND, left: units, price: limit, margin: if r.is_some() { margin.max(BEHIND_LEAST) } else { margin }, tip: 0, counter_margin: 0, margin_cap: 0, min_fill: 0, expiry: 0, fee: 0, first: 0 }
}

fn place(w: &W, o: &EitherOrder, n: u32) -> OLive<EitherOrder> {
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let who = w.who_of(&o.owner);
    let f = coin(who, n);
    let b = eb::place_behind(&w.lib, &anchor, &w.script("KpfOrderPlace"), o, &shown(&o.tpl), w.payer(who, &f)).expect("a placement");
    let sg = ok("an order placed", &b, &w.keys);
    find(w, &sg, &o.hash(), *o, 6_000)
}

/// A behind its reserve of 300 KAS, short 10 at 10 (the position's side B), against B long in the position with 20 KAS
/// (its side A).
fn a_behind(w: &W, k: u32) -> OLive<Either> {
    let n = 10 * SC;
    let (ra, seed) = open(w, &w.a, 300 * KAS, k);
    let long = place(w, &order(w, &w.b, None, 1, n, P10, 20 * KAS), k + 1);
    let short = place(w, &order(w, &w.a, Some(&ra), 2, n, P10, 0), k + 2);
    let (t1, _) = w.takes();
    let bb = Behind { reserve: &ra, seed, row: 0, take: &t1 };
    let f = coin(&w.f, k + 3);
    let (bt, mb) = eb::match_behind(&w.lib, &w.tpl(), &long, &short, None, Some(&bb), &w.script("KpfOrderMatchBehind"), n, P10, w.payer(&w.f, &f)).expect("a match");
    let sg = ok("a match", &bt, &w.keys);
    find(w, &sg, &mb.m.position.hash(), mb.m.position.clone(), 6_000)
}

/// On the 249 form (`KpfBiStateBehind`): B's close of its side (the position's side A, in the position) at the entry
/// price, which asks A's reserve nothing, its price disputed by A's key, lapses at `P_PRICE` and not at the period; its
/// row at the period. The position comes back with B's time written, `t0 + 2,601`, after the latest lapse; B states
/// again at `t0 + 2,700` on it, and not at `t0 + 2,600`.
#[test]
fn pp6_on_the_249_form_a_price_point_lapses_at_p_price() {
    let w = world();
    let pos = a_behind(&w, 5_600);
    assert_eq!((pos.s.x.dispute_period, pos.s.x.t.late_daa), (PERIOD, LATE));
    let script = w.script(pos.s.named("KpfBiStateBehind"));
    let (b, st, _, _) = eb::end_behind_at(&w.lib, &pos, &script, KIND_POSITION_CLOSE, SIDE_A, &[P10], T0, w.payer(&w.b, &coin(&w.b, 5_610))).expect("B's close");
    let live = nth(&ok("B's close", &b, &w.keys), 0, st, LANDED);
    let bound = pos.s.bound(KIND_POSITION_CLOSE, SIDE_A, T0);
    for (point, wait, n) in [(2, P_PRICE, 5_611u32), (1, PERIOD, 5_613)] {
        let (bp, q) = tb::bilateral_point(&w.lib, &live, &w.script("KpfStmtDisputePoint"), xk(&w.a), point, w.payer(&w.a, &coin(&w.a, n))).expect("A disputes");
        let q = OLive { daa: st.last_dispute() as u64, ..nth(&ok("A disputes", &bp, &w.keys), 0, q, DISPUTED) };
        assert_eq!(q.s.lapse_age(), wait);
        let l = w.lapse(&q, n + 1);
        let sl = ok(&format!("point {point} lapsed at {wait}"), &l, &w.keys);
        assert!(writes(&w, &sl, &bound.hash()), "the position again, B's time written");
        refused_at(&format!("point {point} lapsed a DAA before {wait}"), &told_age(&l, wait - 1), &w.keys, 1);
        if wait > PERIOD {
            refused_at("the price point lapsed at the period", &told_age(&l, PERIOD), &w.keys, 1);
        }
    }
    let latest = st.last_dispute() + P_PRICE;
    assert_eq!((latest, bound.x.a_cooldown), (T0 + 2_500, T0 + 2_601));
    let back = OLive { s: bound.clone(), value: pos.value, id: Some(w.oid), op: op(5_620), daa: latest as u64 };
    let (b2, _, _, _) = eb::end_behind_at(&w.lib, &back, &script, KIND_POSITION_CLOSE, SIDE_A, &[P10], T0 + 2_700, w.payer(&w.b, &coin(&w.b, 5_621))).expect("B's close at its time");
    ok("B states again at its time", &b2, &w.keys);
    match eb::end_behind_at(&w.lib, &back, &script, KIND_POSITION_CLOSE, SIDE_A, &[P10], T0 + 2_600, w.payer(&w.b, &coin(&w.b, 5_622))) {
        Ok((b3, ..)) => refused_at("B states again before its time", &b3, &w.keys, 1),
        Err(_) => {}
    }
}

// ---------------------------------------------------------------- B. the roll one epoch back

const E: i64 = 3_000;

/// A committee of the three members of the world (30, 22 and 15 KAS) at the testnet's parameters (an epoch of 3,000
/// DAA, four epoch tables), whose current epoch begins at 6,000.
fn committee(w: &W) -> OLive<Committee> {
    let p = CommitteeParams::testnet();
    assert_eq!(p.epoch, E);
    let mut table = EMPTY_TABLE;
    for (i, wt) in [30i64, 22, 15].iter().enumerate() {
        table[i] = Member { key: xk(&w.members[i]), weight: wt * KAS };
    }
    OLive { s: Committee { p, from: 6_000, members: table, holds: NO_HOLDS, last: [0; 32] }, value: (67 * KAS) as u64 + COMMITTEE_CARRIER, id: Some(Hash::from_bytes([0x54; 32])), op: op(400), daa: 6_000 }
}

/// A roll of `m` epochs: the committee after it and its first epoch table, live at the new epoch's start.
fn rolled(w: &W, c: &OLive<Committee>, m: i64, n: u32) -> (OLive<Committee>, OLive<EpochTable>, OBuilt) {
    let (b, r, t) = cb::roll(c, m, &[fund_at(xk(&w.f), n, 6_000)], &xk(&w.f), MIN_FEE_RATE).expect("a roll");
    let sg = ok("a roll", &b, &w.keys);
    let nf = c.s.from + m * E;
    for k in 1..=c.s.p.epoch_tables as usize {
        assert_eq!(sg.tx.outputs[k].script_public_key, CObj::EpochTable(t).spk(), "every epoch table of the roll");
    }
    (nth(&sg, 0, r, nf as u64), nth(&sg, 1, t, nf as u64), b)
}

/// A price note of `t0` written beside `table` from the signed prices `signed`: run.
fn note(w: &W, table: &OLive<EpochTable>, t0: i64, signed: &[SignedPrice], n: u32) -> Result<OSigned, No> {
    let rid = table.id.expect("an id").as_bytes();
    let att = Attestation::collect(&table.s, &rid, &w.market.id(), t0, signed).map_err(|e| No::Builder(format!("{e:?}")))?;
    let funds = vec![fund_at(xk(&w.f), n, 6_000)];
    let (b, _) = thb::price_write(&w.lib, &w.script("KpfPriceWrite"), (table, &att), xk(&w.f), w.payer(&w.f, &funds)).map_err(|e| No::Builder(e.to_string()))?;
    run(&b, &w.keys)
}

/// The members' signed prices of `t0` at `price`, of the committee `c`.
fn signed_by(keys: &[&Keypair], c: &OLive<Committee>, w: &W, t0: i64, price: i64) -> Vec<SignedPrice> {
    keys.iter().map(|k| sign_price(k, &c.id.unwrap().as_bytes(), &w.market.id(), t0, price)).collect()
}

/// A roll writes epoch tables whose window begins one epoch earlier: `[nf - E, nf + E)`. A roll of one epoch, from
/// 6,000 to 9,000, serves 6,000 to 11,999; a roll that jumps an epoch nobody rolled (from 6,000 to 12,000) still serves
/// that epoch (9,000 to 11,999), where the window of the new epoch alone left it without a table for good; a time two
/// epochs back (8,900) is refused by the model and by the epoch table's script, and so is the first time after the
/// window. A roll that writes the window of the new epoch alone is refused by the committee's script.
#[test]
fn pp7_a_roll_past_a_times_epoch_serves_it_and_two_epochs_back_is_refused() {
    let w = world();
    let c = committee(&w);
    let ms: Vec<&Keypair> = w.members.iter().collect();
    // One epoch: the window [6,000, 12,000).
    let (_, t1, b1) = rolled(&w, &c, 1, 401);
    assert_eq!((t1.s.from, t1.s.until), (6_000, 12_000));
    for t0 in [6_000, 8_900, 9_000, 11_900] {
        assert!(note(&w, &t1, t0, &signed_by(&ms, &c, &w, t0, P10), 402).is_ok(), "the roll to 9,000 serves {t0}");
    }
    // The window of the new epoch alone, [9,000, 12,000), as the roll wrote it before: refused by the committee.
    let mut old = b1.clone();
    for k in 1..=4 {
        old.tx.outputs[k].script_public_key = CObj::EpochTable(EpochTable { from: 9_000, ..t1.s }).spk();
    }
    refused_at("a roll that writes the window of the new epoch alone", &old, &w.keys, 0);
    // A jump: nobody rolled to 9,000; the roll from 6,000 goes to 12,000 and serves [9,000, 15,000).
    let (_, t2, _) = rolled(&w, &c, 2, 403);
    assert_eq!((t2.s.from, t2.s.until), (9_000, 15_000));
    for t0 in [9_000, 9_500, 11_900, 12_000, 14_900] {
        assert!(note(&w, &t2, t0, &signed_by(&ms, &c, &w, t0, P10), 404).is_ok(), "the roll past 9,000's epoch serves {t0}");
    }
    // Two epochs back, and after the window: the model refuses them.
    for t0 in [8_900, 6_000, 15_000] {
        assert!(!t2.s.covers(t0) && note(&w, &t2, t0, &signed_by(&ms, &c, &w, t0, P10), 405).is_err(), "{t0} is not served by the roll to 12,000");
    }
    // And the epoch table's script: a note of 8,900 built beside a table told it begins at 6,000, the table spent being
    // the roll's (its redeem script, its address and its output), is refused at the table (input 2).
    let fake = OLive { s: EpochTable { from: 6_000, ..t2.s }, ..t2.clone() };
    let t0 = 8_900;
    let att = Attestation::collect(&fake.s, &c.id.unwrap().as_bytes(), &w.market.id(), t0, &signed_by(&ms, &c, &w, t0, P10)).expect("a quorum");
    let (mut b, _) = thb::price_write(&w.lib, &w.script("KpfPriceWrite"), (&fake, &att), xk(&w.f), w.payer(&w.f, &[fund_at(xk(&w.f), 406, 6_000)])).expect("built");
    let real = CObj::EpochTable(t2.s);
    b.entries[2] = UtxoEntry::new(b.entries[2].amount, real.spk(), b.entries[2].block_daa_score, false, b.entries[2].covenant_id);
    if let OPlan::Contract { redeem, .. } = &mut b.plans[2] {
        *redeem = real.redeem();
    }
    b.tx.outputs[2].script_public_key = real.spk();
    refused_at("a note of a time two epochs back", &b, &w.keys, 2);
}

/// The tables retire a whole window after `until`, by `KpfEpochTable`'s own rule: at `nf + 3E`. The roll to 12,000's
/// tables retire at 21,000, not a DAA sooner; their last time served is 14,999, and its last answer at the tool's
/// terms 2,500 DAA after it.
#[test]
fn pp8_the_tables_retire_at_nf_plus_three_epochs() {
    let w = world();
    let c = committee(&w);
    let (_, t, _) = rolled(&w, &c, 2, 410);
    let nf = 12_000;
    assert_eq!(t.s.retire_from(), nf + 3 * E);
    let b = cb::retire(&t, &[fund_at(xk(&w.f), 411, 6_000)], &xk(&w.f), MIN_FEE_RATE).expect("a retire");
    assert_eq!(b.tx.lock_time, (nf + 3 * E) as u64);
    ok("retired at nf + 3E", &b, &w.keys);
    let mut early = b.clone();
    early.tx.lock_time = (nf + 3 * E - 1) as u64;
    refused_at("retired a DAA sooner", &early, &w.keys, 0);
    assert!(t.s.until - 1 + LATE + PERIOD + P_PRICE < t.s.retire_from(), "the last time served is answered before the tables retire");
}

/// A member that joined between the two epochs: D joins (100 KAS, at 10,000) after the roll to 9,000 and is in the
/// roll to 12,000's tables. The table changed since the last roll, so those tables serve [12,000, 15,000) alone (review
/// IR13, IR13-5; they served [9,000, 15,000) before, and D signed 9,500, a time before it joined): a note of 9,500 from D
/// and one other member is refused beside the new table and beside the old (D is none of its members). Its stake still
/// answers for whatever it signs: D's two prices of 9,500 empty it (`KpfCommittee.forfeit`), and a charge of its one
/// price of 9,500 is written (`KpfCommittee.charge`).
#[test]
fn pp9_a_member_that_joined_between_the_epochs_signs_no_time_of_the_earlier_and_its_stake_answers() {
    let w = world();
    let c = committee(&w);
    let (c1, t1, _) = rolled(&w, &c, 1, 420);
    let c1 = OLive { daa: 9_000, ..c1 };
    let (bj, c2, _) = cb::join(&c1, 3, xk(&w.d), 100 * KAS, &[fund_at(xk(&w.f), 421, 6_000)], &xk(&w.f), MIN_FEE_RATE).expect("D joins");
    let c2 = nth(&ok("D joins", &bj, &w.keys), 0, c2, 10_000);
    let (c3, t2, _) = rolled(&w, &c2, 1, 422);
    assert!(!t1.s.members.iter().any(|m| m.key == xk(&w.d)) && t2.s.members[3].key == xk(&w.d));
    let t0 = 9_500;
    assert!(t1.s.covers(t0) && !t2.s.covers(t0), "the new tables serve the new epoch alone: {:?}", (t2.s.from, t2.s.until));
    let dm = [&w.d, &w.members[0]];
    let sg = signed_by(&dm, &c, &w, t0, P10);
    assert!(note(&w, &t2, t0, &sg, 423).is_err(), "D and one member do not price 9,500 beside the new table");
    assert!(note(&w, &t1, t0, &sg, 424).is_err(), "nor beside the old");
    // Its stake answers: two prices of 9,500 forfeit it.
    let p1 = sign_price(&w.d, &c.id.unwrap().as_bytes(), &w.market.id(), t0, P10);
    let p2 = sign_price(&w.d, &c.id.unwrap().as_bytes(), &w.market.id(), t0, P10 + P10 / 10);
    let (bf, after) = cb::forfeit_member(&c3, 3, &w.market.id(), &p1, &p2, &[fund_at(xk(&w.f), 425, 6_000)], &xk(&w.f), MIN_FEE_RATE).expect("the forfeit");
    ok("D's two prices of a time before it joined forfeit it", &bf, &w.keys);
    assert_eq!(after.members[3].weight, 0, "D is emptied");
    // And one price of it is charged.
    let (bc, _, _) = cb::charge(&Staked::Member(&c3, 3), &w.market.id(), &p1, xk(&w.c), &[fund_at(xk(&w.c), 426, 6_000)], &xk(&w.c), MIN_FEE_RATE).expect("a charge");
    ok("D's price of 9,500 charged", &bc, &w.keys);
}

/// Two prices of one time across the two tables: the time 9,500 is served by the roll to 9,000's tables and by the
/// roll to 12,000's (the table did not change between them). A member in both that signs it at 10 KAS (the three
/// members' note, beside the old table) and at 11 KAS (the three again, beside the new) has two notes of one time taken,
/// and is forfeited by the two signatures, which name the committee and not a table. A price signed once is no proof.
#[test]
fn pp10_two_prices_of_one_time_across_two_tables_are_a_forfeit() {
    let w = world();
    let c = committee(&w);
    let (c1, t1, _) = rolled(&w, &c, 1, 430);
    let c1 = OLive { daa: 9_000, ..c1 };
    let (c3, t2, _) = rolled(&w, &c1, 1, 432);
    let t0 = 9_500;
    assert!(t1.s.covers(t0) && t2.s.covers(t0));
    let (p1, p2) = (P10, P10 + P10 / 10);
    let all: Vec<&Keypair> = w.members.iter().collect();
    assert!(note(&w, &t1, t0, &signed_by(&all, &c, &w, t0, p1), 433).is_ok(), "the three members' note at 10 KAS, beside the old table");
    assert!(note(&w, &t2, t0, &signed_by(&all, &c, &w, t0, p2), 434).is_ok(), "their note at 11 KAS, beside the new");
    let s1 = sign_price(&w.members[0], &c.id.unwrap().as_bytes(), &w.market.id(), t0, p1);
    let s2 = sign_price(&w.members[0], &c.id.unwrap().as_bytes(), &w.market.id(), t0, p2);
    assert!(kpf_protocol::committee::price_verifies(&s1, &c3.id.unwrap().as_bytes(), &w.market.id()), "a signature names the committee, not a table");
    let (bf, after) = cb::forfeit_member(&c3, 0, &w.market.id(), &s1, &s2, &[fund_at(xk(&w.f), 436, 6_000)], &xk(&w.f), MIN_FEE_RATE).expect("the forfeit");
    ok("member 0's two prices of 9,500 across the two tables forfeit it", &bf, &w.keys);
    assert_eq!(after.members[0].weight, 0);
    assert!(cb::forfeit_member(&c3, 0, &w.market.id(), &s1, &s1, &[fund_at(xk(&w.f), 437, 6_000)], &xk(&w.f), MIN_FEE_RATE).is_err(), "one price twice is no proof");
}

/// The bound (model): at the tool's terms (a max delay of 100, a dispute period of 600) and the testnet's committee
/// (an epoch of 3,000), a time's last answer is `t0 + 100 + 600 + max(600, P_PRICE)`, 2,500 DAA after it, less than an
/// epoch. A roll needs `tx.daa >= nf`, so every roll before that last answer, whatever the committee's epoch was, goes
/// to `t0`'s epoch or the one after (never past it), and each of those serves `t0`; the tables of either retire after
/// the last answer. With the window of the new epoch alone, the roll to the epoch after left `t0` without a table.
#[test]
fn pp11_the_bound_of_an_epoch() {
    let p = CommitteeParams::testnet();
    let last = LATE + PERIOD + PERIOD.max(P_PRICE);
    assert_eq!(last, 2_500);
    assert!(last < p.epoch, "the last answer is less than an epoch after its time");
    let mut gaps_before = 0;
    for k in 0..3 {
        let e = 6_000 + k * E;
        for t0 in (e..e + E).step_by(100) {
            for stale in 1..=3 {
                // The committee's current epoch began `stale` epochs before t0's.
                let c = Committee { p, from: e - stale * E, members: [Member { key: [7; 32], weight: 100 * KAS }; 15], holds: NO_HOLDS, last: [0; 32] };
                for daa in [t0, t0 + 1, t0 + last / 2, t0 + last] {
                    let most = (daa - c.from) / E;
                    for m in 1..=most {
                        let (_, t) = c.roll(m, daa, i64::MAX).expect("a roll the script takes");
                        let nf = c.from + m * E;
                        assert!(nf <= e + E, "t0 {t0}: a roll at {daa} went past the epoch after t0's");
                        if nf >= e {
                            assert!(t.covers(t0), "t0 {t0}: the roll to {nf} at {daa} does not serve it");
                            assert!(t.retire_from() > t0 + last, "t0 {t0}: the roll to {nf}'s tables retire before its last answer");
                            if !(nf <= t0 && t0 < nf + E) {
                                gaps_before += 1;
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(gaps_before > 0, "the window of the new epoch alone left times of the epoch before without a table");
}
