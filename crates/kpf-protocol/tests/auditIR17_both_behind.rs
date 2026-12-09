//! Review IR17: marks with both sides behind (cell c), as built (docs/audit/REVIEW-IR17-marks-both-behind.md). At the
//! engine, on the world of `auditM3_both_behind.rs` (its helpers copied below, unchanged): what an applier controls
//! beside `KpfBiApplyWithdrawBehind.apply` and `KpfResSettleBilateral.settle`, and what a stater controls in
//! `KpfBiStateBehind`.
//!
//! - `ir17_checked_the_reserves_swapped_or_named_twice_are_refused`: the receiving reserve shown to the apply as the
//!   payer, whatever is written, and the paying reserve named by both scripts: refused, at the apply.
//! - `ir17_checked_orders_and_the_companions_place`: the reserves' inputs swapped write the same outputs; the outputs
//!   under the id in another order, the apply's `t` at any other input, the companion's `j` at another object: refused.
//! - `ir17_checked_a_whole_gain_of_nothing_either_reserve_may_be_shown`: the one case the apply's guard leaves open (a
//!   price gain the fee nets to nothing): either reserve shown to either script writes the same two states.
//! - `ir17_1_a_loss_mark_moves_the_staters_own_reserve_at_the_base_bond` (IR17-1, AS BUILT): a mark of a side that
//!   lost, its end WRONG and undisputed, is applied: the stater's own reserve pays the other side's 100 KAS at a bond of
//!   1 KAS, where the same move marked by the side that won stakes 20.
//! - `ir17_checked_ir15s_move_holds_in_cell_c_to_the_sompi`: review IR15's book with the fee's other side behind too:
//!   given back at 95 KAS, applied from IR15's least to the sompi, given back a sompi below.
//! - `ir17_checked_stacks_on_every_path_of_cell_c`: each stater, each fee sign, applied and given back, a fee beyond the
//!   floor with another row counted, the grid step's give-back: the deepest stacks against the pins of
//!   `auditM3_both_behind.rs`.
//! - `ir17_5_the_companion_and_the_apply_never_disagree_for_either_stater_each_fee_and_either_way_round` (IR17-5): the
//!   36 output scripts of `auditM3_both_behind.rs`'s disagreement test in six books (no fee with A marking up and B
//!   marking down, each side paying a fee, each stater) where the paying reserve pays and where it does not, shown as the
//!   builder shows them (one of 36 taken) and the other way round (none).
//! - `ir17_2_a_library_of_older_bytes_is_refused_and_the_refusal_says_why` (IR17-2): a library holding other bytes of
//!   one of the three changed scripts is refused, and the refusal says the library may be another version's.

#![allow(dead_code, unused_imports)]

use std::cell::RefCell;
use std::collections::BTreeMap;

use kaspa_consensus_core::tx::{TransactionId, TransactionOutpoint};
use kaspa_consensus_core::Hash;
use kpf_protocol::bilateral::*;
use kpf_protocol::bilateral_build::{self as tb};
use kpf_protocol::cite;
use kpf_protocol::cmarket::CMarket;
use kpf_protocol::committee::{blake2b, sign_price, Attestation, CommitteeParams, EpochTable, Member, SignedPrice, EMPTY_TABLE};
use kpf_protocol::cross::{XLeg, XTerms, SIDE_A, SIDE_B};
use kpf_protocol::either::*;
use kpf_protocol::either_build::{self as eb, Behind};
use kpf_protocol::oracle_build::{OBuilt, OLive, OSigned};
use kpf_protocol::reserve::Reserve;
use kpf_protocol::thin::Row;
use kpf_protocol::thin_build::{self as thb, hash_spk, Anchor, Cited, LibScript, Payer};
use kpf_protocol::tx::{p2pk_spk, KeySet, KeyUtxo, MIN_FEE_RATE};
use secp256k1::{Keypair, Secp256k1, SecretKey};

mod stack;

const KAS: i64 = 100_000_000;
const SC: i64 = 100_000_000;
/// 10 KAS a unit.
const P10: i64 = 1_000_000_000;
/// The time the committee's prices are of (its table's epoch holds it).
const T0: i64 = 6_500;
/// The fee's clock of the fee positions built here: their orders' landing.
const CLOCK: i64 = 500;
/// A day of DAA: a thousand ticks of 864.
const DAY: i64 = 1_000 * FEE_TICK;
/// The project's budget of the engine's 244 stack items.
const BUDGET: usize = 230;
/// The deepest stack each script of a mark with both sides behind asks over this file's runs (of 244; the budget 230),
/// pinned: the apply (cell c, applied and given back) and the companion (applied and given back).
// (193 since build L (docs/DESIGN-LAYOUT-W3.md: the kind as an argument, the cut read in the row's second chain, the give-back's time at either side; 185 before).)
const APPLY_STACK_C: usize = 193;
const SETTLE_STACK: usize = 153;

fn kp(seed: u8) -> Keypair {
    Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[seed; 32]).expect("a secret key"))
}
fn xk(k: &Keypair) -> [u8; 32] {
    k.x_only_public_key().0.serialize()
}
fn op(n: u32) -> TransactionOutpoint {
    let mut b = [0u8; 32];
    b[..4].copy_from_slice(&n.to_le_bytes());
    b[31] = 0x6f;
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
    d: Keypair,
    f: Keypair,
    members: [Keypair; 3],
    keys: KeySet,
    lib: [u8; 32],
    scripts: Vec<LibScript>,
    oid: Hash,
    cid: Hash,
    market: CMarket,
    table: OLive<EpochTable>,
    chain: RefCell<Vec<(Hash, Hash)>>,
    most: RefCell<BTreeMap<String, usize>>,
    n: RefCell<u32>,
}

impl W {
    fn script(&self, name: &str) -> LibScript {
        self.scripts.iter().find(|s| s.s == name).cloned().unwrap_or_else(|| panic!("{name}"))
    }
    /// The two copies of the take (one take of every order, one book a market: docs/DESIGN-ONE-BOOK.md).
    fn takes(&self, _fee: bool) -> (LibScript, LibScript) {
        let name = "KpfResTakeLeg";
        let v: Vec<&LibScript> = self.scripts.iter().filter(|s| s.s == name).collect();
        assert_eq!(v.len(), 2, "the library holds two copies of {name}");
        (v[0].clone(), v[1].clone())
    }
    fn payer<'a>(&self, who: &Keypair, funds: &'a [KeyUtxo]) -> Payer<'a> {
        Payer { funds, change_to: xk(who), rate: MIN_FEE_RATE }
    }
    fn tpl(&self) -> BilateralTerms {
        BilateralTerms { t: terms(), market: self.market.id(), committee: self.market.committee_id, scale: SC, price_max: self.market.p.price_max, dispute_period: 600, bond_bps: 1_000 }
    }
    fn who_of(&self, key: &[u8; 32]) -> &Keypair {
        [&self.a, &self.b, &self.c, &self.d, &self.f].into_iter().find(|k| xk(k) == *key).expect("a key of the world")
    }
    fn k(&self) -> u32 {
        let mut n = self.n.borrow_mut();
        *n += 7;
        *n
    }
    /// The deepest stack the inputs running `name` asked, kept over the test; never beyond the project's budget.
    fn stack_of(&self, name: &str, sg: &OSigned) -> usize {
        let d = (0..sg.tx.inputs.len()).filter(|i| sg.input_labels.get(*i).is_some_and(|l| l == name)).map(|i| stack::deepest_at(sg, i).1).max().unwrap_or(0);
        assert!(d <= BUDGET, "{name}: the stack held {d} items, beyond the project's budget of {BUDGET} (the engine holds 244)");
        let mut m = self.most.borrow_mut();
        let e = m.entry(name.to_string()).or_insert(0);
        *e = (*e).max(d);
        d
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

impl Drop for W {
    fn drop(&mut self) {
        println!("the deepest stack each script asked here, of 244: {:?}", self.most.borrow());
    }
}

fn world() -> W {
    let (a, b, c, d, f) = (kp(1), kp(2), kp(3), kp(4), kp(9));
    let members = [kp(101), kp(102), kp(103)];
    let mut keys = KeySet::new();
    for k in [&a, &b, &c, &d, &f] {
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
    let (g, lib) = eb::either_lib_genesis(1, 11 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = eb::either_lib_scripts(&gs.tx, 6_000);
    assert!(tb::lib_has_settle(&scripts), "the library holds the companion");
    W { a, b, c, d, f, members, keys, lib, scripts, oid: Hash::from_bytes([0x52; 32]), cid, market, table, chain: RefCell::new(vec![]), most: RefCell::new(BTreeMap::new()), n: RefCell::new(100) }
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
fn run(b: &OBuilt, keys: &KeySet) -> Result<OSigned, String> {
    let sg = b.sign(keys).map_err(|e| format!("the builder: {e}"))?;
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    if v.is_ok() {
        Ok(sg)
    } else {
        Err(format!("refused at {:?} {:?}", (0..sg.tx.inputs.len()).filter(|i| !v.input_ok(*i)).collect::<Vec<_>>(), v.tx_errors))
    }
}
fn ok(what: &str, b: &OBuilt, keys: &KeySet) -> OSigned {
    run(b, keys).unwrap_or_else(|e| panic!("{what}: {e}"))
}
fn refused(what: &str, b: &OBuilt, keys: &KeySet) {
    let sg = b.sign(keys).unwrap_or_else(|e| panic!("{what}: the builder: {e}"));
    assert!(!kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok(), "{what}: ACCEPTED");
}
/// Whether the transaction passes the engine (for the cases where either answer is counted).
fn passes(b: &OBuilt, keys: &KeySet) -> bool {
    let sg = b.sign(keys).expect("signed");
    kpf_protocol::verify::verify(&sg.tx, &sg.entries).is_ok()
}
fn paid_to(sg: &OSigned, key: &[u8; 32]) -> i64 {
    sg.tx.outputs.iter().filter(|o| o.script_public_key == p2pk_spk(key)).map(|o| o.value as i64).sum()
}
fn output_moved(b: &OBuilt, i: usize, d: i64) -> OBuilt {
    let mut c = b.clone();
    c.tx.outputs[i].value = (c.tx.outputs[i].value as i64 + d) as u64;
    c
}
fn pay_of(b: &OBuilt, key: &[u8; 32]) -> usize {
    b.tx.outputs.iter().enumerate().filter(|(_, o)| o.script_public_key == p2pk_spk(key)).max_by_key(|(_, o)| o.value).map(|(i, _)| i).expect("a payment to the key")
}

// ---------------------------------------------------------------- the steps

thread_local! {
    static TERMS: RefCell<std::collections::HashMap<[u8; 32], Vec<u8>>> = RefCell::new(Default::default());
}
fn known(b: Vec<u8>) -> [u8; 32] {
    let h = blake2b(&b);
    TERMS.with(|m| m.borrow_mut().insert(h, b));
    h
}
fn shown(h: &[u8; 32]) -> Vec<u8> {
    TERMS.with(|m| m.borrow().get(h).cloned()).unwrap_or_else(|| h.to_vec())
}

#[derive(Clone)]
struct Opened {
    r: OLive<Reserve>,
    seed: [u8; 32],
}

fn open(w: &W, owner: &Keypair, held: i64) -> Opened {
    let n = w.k();
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let f = coin(owner, n);
    let (b, r) = eb::reserve_open_bilateral(&w.lib, &anchor, &w.script("KpfResOpenBilateral"), terms(), w.tpl().committee, xk(owner), held, 1_000, w.payer(owner, &f)).expect("an opening");
    let sg = ok("a reserve opened", &b, &w.keys);
    Opened { r: find(w, &sg, &r.hash(), r, 6_000), seed: thb::reserve_seed(&anchor) }
}

fn order(tb: [u8; 32], owner: &Keypair, r: Option<&Opened>, way: i64, units: i64, limit: i64, margin: i64) -> EitherOrder {
    EitherOrder {
        tpl: tb,
        owner: xk(owner),
        sid: r.map(|o| o.r.s.sid).unwrap_or(NONE),
        direction: way + TAKES_BEHIND,
        left: units,
        price: limit,
        margin: if r.is_some() { margin.max(BEHIND_LEAST) } else { margin },
        tip: 0,
        counter_margin: 0,
        margin_cap: 0,
        min_fill: 0,
        expiry: 0,
        fee: 0,
        first: 0,
    }
}

/// An order placed, landed at `daa`.
fn place(w: &W, o: &EitherOrder, daa: u64) -> OLive<EitherOrder> {
    let n = w.k();
    let anchor: Anchor = OLive { s: (), value: KAS as u64, id: Some(w.oid), op: op(n), daa: 6_000 };
    let who = w.who_of(&o.owner);
    let f = coin(who, n);
    let b = eb::place_behind(&w.lib, &anchor, &w.script("KpfOrderPlace"), o, &shown(&o.tpl), w.payer(who, &f)).expect("a placement");
    let sg = ok("an order placed", &b, &w.keys);
    find(w, &sg, &o.hash(), *o, daa)
}

/// A position with both sides behind: `la` (long) behind `ra` in its row `rowa`, `lb` (short) behind `rb` in its row
/// `rowb`, of `n` units at `x`; of the fee book `k` (hundredths of a basis point of the price a unit a day, above nothing
/// the long pays; orders landed at `CLOCK`, the fee's clock) where given, else of the plain book. The position, and the
/// two reserves after their takes.
#[allow(clippy::too_many_arguments)]
fn both_at(w: &W, k: Option<i64>, ra: &Opened, la: &Keypair, rowa: usize, rb: &Opened, lb: &Keypair, rowb: usize, n: i64, x: i64) -> (OLive<Either>, Opened, Opened) {
    let (tb_, daa) = match k {
        Some(_) => (known(w.tpl().bytes()), CLOCK as u64),
        None => (known(w.tpl().bytes()), 6_000),
    };
    // (One book a market: the long says the leg's fee k and the short -k, so that whoever rests k is written.)
    let fk = k.unwrap_or(0);
    let long = place(w, &EitherOrder { fee: fk, ..order(tb_, la, Some(ra), 1, n, x, 0) }, daa);
    let short = place(w, &EitherOrder { fee: -fk, ..order(tb_, lb, Some(rb), 2, n, x, 0) }, daa);
    let (t1, t2) = w.takes(k.is_some());
    let ba = Behind { reserve: &ra.r, seed: ra.seed, row: rowa, take: &t1 };
    let bb = Behind { reserve: &rb.r, seed: rb.seed, row: rowb, take: &t2 };
    let f = coin(&w.f, w.k());
    let (bt, mb) = eb::match_behind(&w.lib, &w.tpl(), &long, &short, Some(&ba), Some(&bb), &w.script("KpfOrderMatchBehind"), n, x, w.payer(&w.f, &f))
    .expect("a match of two sides behind");
    let sg = ok("a match of two sides behind", &bt, &w.keys);
    let pos = find(w, &sg, &mb.m.position.hash(), mb.m.position.clone(), 6_000);
    assert!(pos.s.mark_both() && pos.s.markable(), "both sides behind, one leg: markable in step 3");
    let a = mb.a.expect("A's reserve took the leg");
    let b = mb.b.expect("B's reserve took the leg");
    (pos, Opened { r: find(w, &sg, &a.hash(), a, 6_000), seed: ra.seed }, Opened { r: find(w, &sg, &b.hash(), b, 6_000), seed: rb.seed })
}

/// The same, A behind a reserve of its own of `ha` and B of `hb`, each its row 0.
fn both(w: &W, k: Option<i64>, ha: i64, hb: i64, n: i64, x: i64) -> (OLive<Either>, Opened, Opened) {
    let ra = open(w, &w.a, ha);
    let rb = open(w, &w.b, hb);
    both_at(w, k, &ra, &w.a, 0, &rb, &w.b, 0, n, x)
}

/// A mark stated, landed 10 DAA after its time; the reserves as they stand after it (the one shown written again).
struct Stated {
    st: OLive<Statement>,
    tk: PosWithdraw,
    m: Marked,
    on: Either,
    ra: OLive<Reserve>,
    rb: OLive<Reserve>,
}

/// `side` (behind) marks `pos` at `x` at `t0`, showing the other side's reserve where the model says it must (review
/// IR5-3).
fn mark(w: &W, pos: &OLive<Either>, ra: &OLive<Reserve>, rb: &OLive<Reserve>, side: i64, x: i64, t0: i64) -> Stated {
    let who = w.who_of(&pos.s.x.key_of(side).unwrap());
    let f = coin(who, w.k());
    let shows = pos.s.mark_shows(side, x, t0, pos.value as i64);
    let r = |s: i64| if s == SIDE_A { ra } else { rb };
    let (b, st, tk, m) = eb::mark_behind(&w.lib, pos, &w.script("KpfBiStateBehind"), side, 0, x, t0, shows.map(r), w.payer(who, &f)).expect("a mark");
    let sg = ok("a mark stated", &b, &w.keys);
    w.stack_of("KpfBiStateBehind", &sg);
    let on = pos.s.bound(KIND_POSITION_WITHDRAW, side, t0);
    let again = |o: &OLive<Reserve>| if shows.is_some_and(|s| pos.s.sid_of(s) == o.s.sid) { find(w, &sg, &o.s.hash(), o.s, t0 as u64) } else { o.clone() };
    Stated { st: nth(&sg, 0, st, t0 as u64 + 10), tk, m, on, ra: again(ra), rb: again(rb) }
}

/// The first time a mark stated at `t0` and landed 10 DAA after could be applied.
fn first_of(s: &Stated) -> i64 {
    mark_first(&s.st.s, s.st.daa as i64)
}

/// What an apply of both reserves left: the position, A's reserve and B's.
struct After {
    sg: OSigned,
    mb: MarkBoth,
    pos: OLive<Either>,
    ra: OLive<Reserve>,
    rb: OLive<Reserve>,
}

/// The mark applied with both reserves (or given back), checked against the model.
fn applied(w: &W, s: &Stated) -> After {
    let f = coin(&w.f, w.k());
    let (b, mb) = eb::apply_mark_both(&w.lib, &s.st, &s.on, &s.tk, &s.ra, &s.rb, &w.script("KpfBiApplyWithdrawBehind"), &w.script("KpfResSettleBilateral"), w.payer(&w.f, &f)).expect("an apply");
    let sg = ok(if mb.ma.whole { "a mark of both behind applied" } else { "a mark of both behind given back" }, &b, &w.keys);
    w.stack_of("KpfBiApplyWithdrawBehind", &sg);
    w.stack_of("KpfResSettleBilateral", &sg);
    let ma = &mb.ma;
    let at = first_of(s) as u64 + 10;
    let pos = nth(&sg, 0, ma.position.clone(), at);
    let r = nth(&sg, 2, ma.reserve, at);
    let wv = nth(&sg, 4, mb.settled, at);
    assert_eq!(sg.tx.outputs[0].script_public_key, hash_spk(&w.lib, &if ma.whole { s.st.s.outs.list()[0].to } else { ma.position.hash() }), "the position is the one the mark names, or given back");
    assert_eq!(sg.tx.outputs[2].script_public_key, hash_spk(&w.lib, &ma.reserve.hash()), "the paying reserve is the model's");
    assert_eq!(sg.tx.outputs[4].script_public_key, hash_spk(&w.lib, &mb.settled.hash()), "the receiving reserve is the model's");
    assert_eq!(sg.tx.outputs[0].value as i64, s.st.s.held, "the position holds what it held: nothing moves in it");
    assert_eq!(ma.moved + mb.settled_moved, 0, "what the one pays the other is paid");
    assert_eq!(paid_to(&sg, &s.st.s.stater_key), ma.to_stater, "the stater is paid its bond");
    let (ra, rb) = if r.s.sid == s.ra.s.sid { (r, wv) } else { (wv, r) };
    After { sg, mb, pos, ra, rb }
}

/// `side` closes `pos` at `x` at `t0` by its own statement, applied; its note applied to the reserve it asks, and the
/// note of what that paid applied to the other: both reserves after.
fn closed(w: &W, pos: &OLive<Either>, ra: &OLive<Reserve>, rb: &OLive<Reserve>, side: i64, x: i64, t0: i64) -> (OLive<Reserve>, OLive<Reserve>) {
    let who = w.who_of(&pos.s.x.key_of(side).unwrap());
    let f = coin(who, w.k());
    let script = w.script("KpfBiStateBehind");
    let shows = pos.s.end_shows(KIND_POSITION_CLOSE, side, &[x], t0, pos.value as i64);
    let r_of = |s: i64| if s == SIDE_A { ra } else { rb };
    let (b, st, _, e) = match shows {
        Some(s) => eb::end_behind_shown(&w.lib, pos, r_of(s), &script, KIND_POSITION_CLOSE, side, &[x], t0, w.payer(who, &f)),
        None => eb::end_behind_at(&w.lib, pos, &script, KIND_POSITION_CLOSE, side, &[x], t0, w.payer(who, &f)),
    }
    .expect("a close");
    let sg = ok("a close stated", &b, &w.keys);
    let again = |o: &OLive<Reserve>| if shows.is_some_and(|s| pos.s.sid_of(s) == o.s.sid) { find(w, &sg, &o.s.hash(), o.s, t0 as u64) } else { o.clone() };
    let (ra, rb) = (again(ra), again(rb));
    let live = nth(&sg, 0, st, t0 as u64 + 10);
    let f = coin(&w.f, w.k());
    let sa = ok("a close applied", &tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.f, &f)).expect("applied"), &w.keys);
    let note = find(w, &sa, &e.note.hash(), e.note, t0 as u64 + 700);
    let fees = pos.s.x.fees.clone();
    let name = eb::payer_of_fees(1, &fees);
    let (r, o) = if e.note.side == SIDE_A { (&ra, &rb) } else { (&rb, &ra) };
    let f = coin(&w.f, w.k());
    let (b, a) = eb::apply_behind_fees(&w.lib, r, &note, &pos.s.x.legs, &fees, &w.script(name), w.payer(&w.f, &f)).expect("a note applied");
    let sg = ok("the note applied", &b, &w.keys);
    let r2 = find(w, &sg, &a.reserve.hash(), a.reserve, t0 as u64 + 710);
    let (pn, _) = a.payee_note.expect("with both behind, what the note paid is a note to the other reserve");
    let live = find(w, &sg, &pn.hash(), pn, t0 as u64 + 710);
    let f = coin(&w.f, w.k());
    let (b, a2) = eb::apply_behind_fees(&w.lib, o, &live, &pos.s.x.legs, &fees, &w.script(name), w.payer(&w.f, &f)).expect("the payee's note applied");
    let sg = ok("the payee's note applied", &b, &w.keys);
    let o2 = find(w, &sg, &a2.reserve.hash(), a2.reserve, t0 as u64 + 720);
    if e.note.side == SIDE_A {
        (r2, o2)
    } else {
        (o2, r2)
    }
}

/// `held - owed >= F` (rebuild D, 4.1).
fn floors_kept(r: &Reserve) {
    assert!(r.held - r.owed >= r.floors(), "the reserve holds what it owes and its floors: held {} owed {} F {}", r.held, r.owed, r.floors());
}

/// A dispute of `point` of the mark, landed.
fn disputed(w: &W, s: &Stated, by: &Keypair, point: i64) -> OLive<Pointed> {
    let f = coin(by, w.k());
    let (b, q) = tb::bilateral_point(&w.lib, &s.st, &w.script("KpfStmtDisputePoint"), xk(by), point, w.payer(by, &f)).expect("a dispute");
    let sg = ok("a dispute", &b, &w.keys);
    nth(&sg, 0, q, s.st.daa + 10)
}

/// A statement of kind 2 by `side` (behind) from the trace `rows` (a liar's, or one the end answers WRONG), at `t0`,
/// landed 10 DAA after; the other side's reserve shown where `show`.
#[allow(clippy::too_many_arguments)]
fn forged_rows(w: &W, pos: &OLive<Either>, ra: &OLive<Reserve>, rb: &OLive<Reserve>, side: i64, rows: Vec<Row>, t0: i64, show: bool) -> (OBuilt, Stated) {
    let p = &pos.s;
    let held = pos.value as i64;
    let tk = PosWithdraw { side, amount: 0, rows, skip: 0, leave: None };
    let on = p.bound(KIND_POSITION_WITHDRAW, side, t0);
    let m = on.mark_next(side, 0, &tk.rows, held).expect("a mark's position");
    let outs = on.mark_outs(&m, &tk.rows[0].h);
    let asked = m.gain.max(0);
    let stater_key = p.x.key_of(side).unwrap();
    let r = if m.behind == SIDE_A { ra } else { rb };
    let rh = show.then_some(r.s.held);
    let bond = p.bond_of_end_shown(KIND_POSITION_WITHDRAW, side, m.behind, asked, &stater_key, rh);
    let st = Statement { position: on.hash(), dispute_period: p.x.dispute_period, max_delay: p.x.t.late_daa, kind: KIND_POSITION_WITHDRAW, t0, arg: tk.arg(), outs, bond, stater_key, held };
    let who = w.who_of(&stater_key);
    let k = w.k();
    let f = coin(who, k);
    let b = eb::state_behind_shown(&w.lib, pos, &w.script("KpfBiStateBehind"), &st, &tk.said(), m.behind, asked, show.then_some(r), w.payer(who, &f)).expect("built");
    let live = OLive { s: st, value: pos.value + st.bond as u64, id: pos.id, op: op(k + 1), daa: (t0 + 10) as u64 };
    (b, Stated { st: live, tk, m, on, ra: ra.clone(), rb: rb.clone() })
}

/// The leg's fee owed at `t0` and the clock after (`HoldingFee::paid_to`).
fn owed_at(p: &Either, t0: i64) -> (i64, HoldingFee) {
    p.x.fee_of(0).expect("a fee leg").paid_to(&p.x.legs[0], t0)
}

/// A reserve's equity: what it holds less its basis.
fn equity(r: &Reserve) -> i64 {
    r.held - r.basis
}

// ---------------------------------------------------------------- IR17's own helpers

use kpf_protocol::oracle_build::OPlan;
use kpf_protocol::tx::Arg;

/// The inputs of the apply of both reserves (`either_build::apply_mark_both_as`): 0 the statement, 1 the apply's copy, 2
/// the paying reserve, 3 the companion's copy, 4 the receiving reserve. The apply's `who` is its argument 0 and `t` its
/// argument 18; the companion's `who` its argument 0 and `j` its argument 13.
const APPLY: usize = 1;
const SETTLE: usize = 3;
// (19 since build L: the kind is the apply's seventh argument.)
const T_AT: usize = 19;
const J_AT: usize = 13;

/// The inputs the engine refuses in the signed transaction of `b` (none where it is taken).
fn refused_at(b: &OBuilt, keys: &KeySet) -> Vec<usize> {
    let sg = b.sign(keys).expect("signed");
    let v = kpf_protocol::verify::verify(&sg.tx, &sg.entries);
    if v.is_ok() {
        vec![]
    } else {
        (0..sg.tx.inputs.len()).filter(|i| !v.input_ok(*i)).collect()
    }
}

/// The argument `at` of the script of input `input` set to `a`.
fn set_arg(b: &mut OBuilt, input: usize, at: usize, a: Arg) {
    match &mut b.plans[input] {
        OPlan::Contract { args, .. } => args[at] = a,
        OPlan::Key { .. } => panic!("input {input} runs no script"),
    }
}

/// The three places of a `who`.
fn who(p: [i64; 3]) -> Arg {
    kpf_protocol::tx::bv(&p.iter().flat_map(|x| kpf_protocol::state::sm8(*x)).collect::<Vec<u8>>())
}

/// Two inputs change places: their outpoints, entries, scripts and labels.
fn swap_inputs(b: &mut OBuilt, i: usize, j: usize) {
    b.tx.inputs.swap(i, j);
    b.entries.swap(i, j);
    b.plans.swap(i, j);
    b.input_labels.swap(i, j);
}

/// Two outputs change places.
fn swap_outputs(b: &mut OBuilt, i: usize, j: usize) {
    b.tx.outputs.swap(i, j);
    b.output_labels.swap(i, j);
}

// ---------------------------------------------------------------- the reserves swapped, or one named twice

/// A long 10 at 10 behind RA, B short behind RB; A marks at 12, so RB pays 20 into RA. With RB of 200 KAS (it pays) and
/// of 25 (its test fails, the mark is given back):
///
/// - as the model writes it: taken;
/// - RA, the receiving reserve, shown to the apply as the payer and RB to the companion, applied with each reserve's
///   arithmetic or everything given back: refused, and the apply's input is among those refused (its line "the reserve
///   shown is the one that pays", `require(gq <= 0)`, read before the test): an applier cannot dodge the paying
///   reserve's test, nor give back a mark it pays, by showing the other reserve;
/// - the companion naming the paying reserve at its three places (RB named twice, RA by nobody): refused at the apply
///   (`w != k`), at the companion and at RA's object.
#[test]
fn ir17_checked_the_reserves_swapped_or_named_twice_are_refused() {
    let w = world();
    let n = 10 * SC;
    let x = 12 * P10 / 10;
    let (script, settle) = (w.script("KpfBiApplyWithdrawBehind"), w.script("KpfResSettleBilateral"));
    for (hb, whole) in [(200 * KAS, true), (25 * KAS, false)] {
        let (pos, ra, rb) = both(&w, None, 200 * KAS, hb, n, P10);
        let s = mark(&w, &pos, &ra.r, &rb.r, SIDE_A, x, T0);
        let mb = mark_applied_both(&s.on, &s.tk, &s.st.s, &s.ra.s, &s.rb.s).expect("the model");
        assert_eq!((mb.ma.whole, mb.ma.reserve.sid), (whole, s.rb.s.sid), "RB is the paying reserve ({} KAS)", hb / KAS);
        let build = |r: &OLive<Reserve>, wr: &OLive<Reserve>, m: &MarkBoth| {
            let f = coin(&w.f, w.k());
            eb::apply_mark_both_as(&w.lib, &s.st, &s.on, &s.tk, r, wr, &script, &settle, m, w.payer(&w.f, &f)).expect("built")
        };
        assert!(refused_at(&build(&s.rb, &s.ra, &mb), &w.keys).is_empty(), "as the model writes it: taken");
        // RA shown to the apply as the payer, RB to the companion.
        let (ra_paid, g) = mark_settle_fee(&s.ra.s, SIDE_A, &pos.s.x.legs[0], None, T0, 0, x).expect("RA's arithmetic");
        assert_eq!(g, 20 * KAS);
        let rb_paying = Reserve { held: s.rb.s.held - g, basis: s.rb.s.basis - g, ..s.rb.s };
        let applied_swapped = MarkBoth { ma: MarkApplied { whole: true, why: None, position: s.m.next.clone(), value: s.st.s.held, reserve: ra_paid, row: 0, moved: g, to_stater: s.st.s.bond }, settled: rb_paying, settled_row: 0, settled_moved: -g };
        let back_swapped = MarkBoth { ma: MarkApplied { whole: false, why: Some("forged"), position: mark_given_back(&s.on, SIDE_A, T0), value: s.st.s.held, reserve: s.ra.s, row: 0, moved: 0, to_stater: s.st.s.bond }, settled: s.rb.s, settled_row: 0, settled_moved: 0 };
        for (m, what) in [(&applied_swapped, "applied"), (&back_swapped, "given back")] {
            let at = refused_at(&build(&s.ra, &s.rb, m), &w.keys);
            println!("{} KAS in RB, the receiving reserve shown as the payer, {what}: refused at {at:?}", hb / KAS);
            assert!(at.contains(&APPLY), "{what}, the receiving reserve shown as the payer ({} KAS): refused at the apply, {at:?}", hb / KAS);
        }
        // The paying reserve named by both scripts.
        let mut b = build(&s.rb, &s.ra, &mb);
        set_arg(&mut b, SETTLE, 0, who([2, 2, 2]));
        let at = refused_at(&b, &w.keys);
        println!("{} KAS in RB, the companion naming the paying reserve: refused at {at:?}", hb / KAS);
        assert!(at.contains(&APPLY) && at.contains(&SETTLE) && at.contains(&4), "the paying reserve named twice ({} KAS): {at:?}", hb / KAS);
    }
}

// ---------------------------------------------------------------- orders and places

/// The apply of A's mark at 12 on a fee leg (the short pays 50 bp a day, ten days owed: RB pays 25), as the model writes
/// it, then changed by an applier:
///
/// - the two reserves' inputs swapped (the paying one at input 4, the receiving one at 2, each script's `who` naming
///   them there): taken, every output under the id the same script and value; the scripts read each object at the
///   input their places name and the outputs by their order under the id, so the order of inputs chooses nothing;
/// - the outputs under the id in another order (the two reserves, the position and either reserve): refused;
/// - the apply's `t` at the statement, its own copy, the paying reserve, the receiving reserve or a coin: refused at
///   the apply;
/// - the companion's `j` at the paying reserve: refused at the companion alone (it reads the statement only where the
///   object holds the mark's state).
#[test]
fn ir17_checked_orders_and_the_companions_place() {
    let w = world();
    let n = 10 * SC;
    let (script, settle) = (w.script("KpfBiApplyWithdrawBehind"), w.script("KpfResSettleBilateral"));
    let (pos, ra, rb) = both(&w, Some(-5_000), 200 * KAS, 200 * KAS, n, P10);
    let s = mark(&w, &pos, &ra.r, &rb.r, SIDE_A, 12 * P10 / 10, CLOCK + 10 * DAY);
    let f = coin(&w.f, w.k());
    let (b, mb) = eb::apply_mark_both(&w.lib, &s.st, &s.on, &s.tk, &s.ra, &s.rb, &script, &settle, w.payer(&w.f, &f)).expect("an apply");
    assert!(mb.ma.whole && mb.ma.moved == -25 * KAS, "RB pays A's 20 and the 5 of fee");
    let sg = ok("as the model writes it", &b, &w.keys);
    // The reserves' inputs swapped.
    let mut b2 = b.clone();
    swap_inputs(&mut b2, 2, 4);
    set_arg(&mut b2, APPLY, 0, who([0, 4, 4]));
    set_arg(&mut b2, SETTLE, 0, who([2, 2, 2]));
    let sg2 = ok("the reserves' inputs swapped", &b2, &w.keys);
    for i in 0..5 {
        assert_eq!((&sg2.tx.outputs[i].script_public_key, sg2.tx.outputs[i].value), (&sg.tx.outputs[i].script_public_key, sg.tx.outputs[i].value), "output {i}: the same");
    }
    // The outputs under the id in another order.
    for (i, j, what) in [(2usize, 4usize, "the two reserves"), (0, 2, "the position and the paying reserve"), (0, 4, "the position and the receiving reserve")] {
        let mut c = b.clone();
        swap_outputs(&mut c, i, j);
        let at = refused_at(&c, &w.keys);
        println!("{what} written in each other's place: refused at {at:?}");
        assert!(!at.is_empty(), "{what} in each other's place: refused");
    }
    // The apply's t elsewhere.
    for t in [0i64, 1, 2, 4, 5] {
        let mut c = b.clone();
        set_arg(&mut c, APPLY, T_AT, kpf_protocol::tx::iv(t));
        let at = refused_at(&c, &w.keys);
        assert!(at.contains(&APPLY), "t at input {t}: refused at the apply, {at:?}");
    }
    // The companion's j at the paying reserve.
    let mut c = b.clone();
    set_arg(&mut c, SETTLE, J_AT, kpf_protocol::tx::iv(2));
    assert_eq!(refused_at(&c, &w.keys), vec![SETTLE], "the companion's j at the paying reserve: refused at the companion alone");
}

// ---------------------------------------------------------------- a whole gain of nothing

/// The one case the apply's line "the reserve shown is the one that pays" leaves open: a whole gain of nothing. A long
/// 10 at 10 paying 50 bp a day (k 5,000), ten days owed (5 KAS), marked by A at 10.5 (5 by the price): A's whole gain
/// nothing. The model states no such mark (the end is WRONG: below the least gain); stated by hand and undisputed, it is
/// applied with RB shown as the payer (the model's) and, swapped, with RA: both taken, and each reserve is written the
/// same state either way (its held as it was, its basis by its gain by the price, its floors to the new entry). No coin
/// moves, so the choice harms nobody.
#[test]
fn ir17_checked_a_whole_gain_of_nothing_either_reserve_may_be_shown() {
    let w = world();
    let n = 10 * SC;
    let (script, settle) = (w.script("KpfBiApplyWithdrawBehind"), w.script("KpfResSettleBilateral"));
    let t = CLOCK + 10 * DAY;
    let x = 105 * P10 / 100;
    let (pos, ra, rb) = both(&w, Some(5_000), 200 * KAS, 200 * KAS, n, P10);
    let row = pos.s.x.trace_without_at(&[x], 0, t)[0];
    assert_eq!(row.gain, 0, "A's whole gain: 5 by the price less 5 of fee");
    assert!(pos.s.marked_by(SIDE_A, 0, x, t, pos.value as i64, None).is_err(), "the model states no such mark");
    let (bs, s) = forged_rows(&w, &pos, &ra.r, &rb.r, SIDE_A, vec![row], t, false);
    ok("stated by hand", &bs, &w.keys);
    let mb = mark_applied_both(&s.on, &s.tk, &s.st.s, &s.ra.s, &s.rb.s).expect("the model");
    assert!(mb.ma.whole && mb.ma.reserve.sid == s.rb.s.sid && mb.ma.moved == 0 && mb.settled_moved == 0, "{:?}", mb.ma.why);
    let f = coin(&w.f, w.k());
    let s1 = ok("RB shown as the payer", &eb::apply_mark_both_as(&w.lib, &s.st, &s.on, &s.tk, &s.rb, &s.ra, &script, &settle, &mb, w.payer(&w.f, &f)).expect("built"), &w.keys);
    let swapped = MarkBoth { ma: MarkApplied { reserve: mb.settled, row: mb.settled_row, moved: 0, ..mb.ma.clone() }, settled: mb.ma.reserve, settled_row: mb.ma.row, settled_moved: 0 };
    let f = coin(&w.f, w.k());
    let s2 = ok("RA shown as the payer", &eb::apply_mark_both_as(&w.lib, &s.st, &s.on, &s.tk, &s.ra, &s.rb, &script, &settle, &swapped, w.payer(&w.f, &f)).expect("built"), &w.keys);
    assert_eq!(s1.tx.outputs[0].script_public_key, s2.tx.outputs[0].script_public_key, "the position the same");
    assert_eq!((&s1.tx.outputs[2].script_public_key, &s1.tx.outputs[4].script_public_key), (&s2.tx.outputs[4].script_public_key, &s2.tx.outputs[2].script_public_key), "each reserve the same state either way");
    assert_eq!((mb.ma.reserve.held, mb.settled.held), (s.rb.s.held, s.ra.s.held), "no coin moves");
}

// ---------------------------------------------------------------- IR17-1

/// IR17-1 (AS BUILT). A long 10 at 10 behind RA (200 KAS), B short behind RB (200 KAS), the market at 10. B states a
/// mark at 20: by its own statement B lost 100 KAS. `KpfBiStateBehind` takes it (a side behind's mark asks nothing where
/// it lost: `asked` is the stater's gain where it won), its bond the position's own bound alone (twice the counter
/// margin asked of the stater, 5 KAS, at the bond rate: 1 KAS): the ask of the stater's own reserve is not staked. The
/// model states no such mark, and its end is WRONG (a side behind marks only a gain) and its price too; nobody disputes
/// it (the other side is the stater's colluder, or its own second key). Applied: RB, the stater's
/// own reserve, pays 100 KAS into RA, bounded by its mark's test (its floors kept, the same move free for its other
/// rows), not by what its owner's withdrawal keeps (a short's units at the market's limit). The class of a false close
/// between two reserves of one holder (docs/DESIGN-RESERVE-EITHER-SIDE.md, 5.4), which closes already have; the page's
/// table of lies (4.1) and its row M2 name only a side behind lying into its own reserve.
#[test]
fn ir17_1_a_loss_mark_moves_the_staters_own_reserve_at_the_base_bond() {
    let w = world();
    let n = 10 * SC;
    let lie = 2 * P10;
    let (pos, ra, rb) = both(&w, None, 200 * KAS, 200 * KAS, n, P10);
    assert!(pos.s.marked_by(SIDE_B, 0, lie, T0, pos.value as i64, None).is_err(), "the model states no mark of a side that lost");
    let row = pos.s.x.trace_without_at(&[lie], 0, T0)[0];
    assert_eq!(row.gain, 100 * KAS, "A's gain at 20: B lost 100");
    let (b, s) = forged_rows(&w, &pos, &ra.r, &rb.r, SIDE_B, vec![row], T0, false);
    let sg = ok("B's mark of its own loss, stated (AS BUILT)", &b, &w.keys);
    w.stack_of("KpfBiStateBehind", &sg);
    println!("B's mark at 20 of its own loss of 100 KAS: its bond {} sompi", s.st.s.bond);
    assert_eq!(s.st.s.bond, KAS, "AS BUILT: a bond of 1 KAS (the position's own bound) against 100 KAS moved");
    assert!(!s.on.mark_end_right(&s.tk, &s.st.s.stater_key, &s.st.s.outs, s.st.s.held), "its end is WRONG");
    // Undisputed, it stood: applied, RB pays.
    let af = applied(&w, &s);
    assert!(af.mb.ma.whole, "applied (AS BUILT): {:?}", af.mb.ma.why);
    assert_eq!(af.mb.ma.reserve.sid, s.rb.s.sid, "the stater's own reserve is the one that pays");
    assert_eq!((af.ra.s.held - s.ra.s.held, af.rb.s.held - s.rb.s.held), (100 * KAS, -100 * KAS), "AS BUILT: 100 KAS from B's reserve into A's at a bond of 1");
    floors_kept(&af.rb.s);
    // A's honest mark of the same move (A at 20) stakes the ask: 20 KAS, RB shown.
    let honest = mark(&w, &pos, &ra.r, &rb.r, SIDE_A, lie, T0);
    assert_eq!(honest.st.s.bond, 20 * KAS, "A's own mark of A's gain of 100 stakes twice it at the bond rate");
    // B's close at the same lie, its note asking B's own reserve, stakes the same 1 KAS: the class closes already have.
    let script = w.script("KpfBiStateBehind");
    let f = coin(&w.b, w.k());
    let (bc, stc, _, _) = match pos.s.end_shows(KIND_POSITION_CLOSE, SIDE_B, &[lie], T0, pos.value as i64) {
        Some(sd) => eb::end_behind_shown(&w.lib, &pos, if sd == SIDE_A { &ra.r } else { &rb.r }, &script, KIND_POSITION_CLOSE, SIDE_B, &[lie], T0, w.payer(&w.b, &f)),
        None => eb::end_behind_at(&w.lib, &pos, &script, KIND_POSITION_CLOSE, SIDE_B, &[lie], T0, w.payer(&w.b, &f)),
    }
    .expect("B's close at 20");
    ok("B's close at 20, stated", &bc, &w.keys);
    println!("B's close at 20: its bond {} sompi", stc.bond);
    assert_eq!(stc.bond, KAS, "a close lied by B in A's favour stakes the same 1 KAS");
}

// ---------------------------------------------------------------- stacks

/// The deepest stack of the apply with both behind and of its companion over the paths of cell (c): each stater (so the
/// companion's side 1 and 2), no fee and each side paying the fee, applied and given back (the paying reserve short), a
/// fee beyond the leg's floor with another row of the paying reserve's market counted (by B, so the companion is of side
/// 2 with a fee), and the grid step's give-back. Against `auditM3_both_behind.rs`'s pins (`APPLY_STACK_C` 185,
/// `SETTLE_STACK` 153), each within the budget of 230.
#[test]
fn ir17_checked_stacks_on_every_path_of_cell_c() {
    let w = world();
    let n = 10 * SC;
    let t10 = CLOCK + 10 * DAY;
    let (up, down) = (12 * P10 / 10, 8 * P10 / 10);
    // (the fee book, the stater, the price, the time, RA's KAS, RB's KAS)
    let cases: [(Option<i64>, i64, i64, i64, i64, i64); 10] = [
        (None, SIDE_A, up, T0, 300, 300),
        (None, SIDE_B, down, T0, 300, 300),
        (Some(-5_000), SIDE_A, up, t10, 300, 300),
        (Some(5_000), SIDE_A, up, t10, 300, 300),
        (Some(-5_000), SIDE_B, down, t10, 300, 300),
        (Some(5_000), SIDE_B, down, t10, 300, 300),
        (None, SIDE_A, up, T0, 300, 22),
        (Some(5_000), SIDE_B, down, t10, 40, 300),
        (Some(-5_000), SIDE_A, up, t10, 300, 40),
        (None, SIDE_B, down, T0, 21, 300),
    ];
    let (mut applied_n, mut back_n) = (0, 0);
    for (k, stater, x, t, ha, hb) in cases {
        let (pos, ra, rb) = both(&w, k, ha * KAS, hb * KAS, n, P10);
        let af = applied(&w, &mark(&w, &pos, &ra.r, &rb.r, stater, x, t));
        if af.mb.ma.whole {
            applied_n += 1;
        } else {
            back_n += 1;
        }
    }
    // A fee beyond the floor, B the stater: A pays 50 bp a day for 100 days (50 KAS); RA backs another long leg of the
    // market in the same row, so its test counts it.
    let (pos, ra, rb) = both(&w, Some(5_000), 600 * KAS, 300 * KAS, n, P10);
    let rc = open(&w, &w.c, 300 * KAS);
    let (_, ra2, _) = both_at(&w, None, &ra, &w.a, 0, &rc, &w.c, 0, n, P10);
    let s = mark(&w, &pos, &ra2.r, &rb.r, SIDE_B, P10, CLOCK + 100 * DAY);
    let af = applied(&w, &s);
    assert!(af.mb.ma.whole && af.mb.ma.moved == -50 * KAS, "RA pays B's 50 of fee: {:?}", af.mb.ma.why);
    // The grid step's give-back.
    let (pos, ra, rb) = both(&w, None, 300 * KAS, 300 * KAS, n, P10);
    let s = mark(&w, &pos, &ra.r, &rb.r, SIDE_B, down, T0);
    let f = coin(&w.d, w.k());
    let sg = ok("the grid step's give-back", &eb::give_back_mark(&w.lib, &s.st, &s.on, &s.tk, &w.script("KpfBiApplyWithdrawBehind"), xk(&w.d), w.payer(&w.d, &f)).expect("built"), &w.keys);
    w.stack_of("KpfBiApplyWithdrawBehind", &sg);
    let most = w.most.borrow().clone();
    println!("{applied_n} applied, {back_n} given back; the deepest stacks, of 244 (budget {BUDGET}): {most:?}");
    assert!(applied_n >= 6 && back_n >= 3, "{applied_n} {back_n}");
    assert!(most["KpfBiApplyWithdrawBehind"] <= APPLY_STACK_C, "the apply: {} against the pin {APPLY_STACK_C}", most["KpfBiApplyWithdrawBehind"]);
    assert!(most["KpfResSettleBilateral"] <= SETTLE_STACK, "the companion: {} against the pin {SETTLE_STACK}", most["KpfResSettleBilateral"]);
}

// ---------------------------------------------------------------- IR15's move in cell (c)

/// The least RB of the book below with which the mark of the fee alone is applied: review IR15's `LEAST_100_DAYS`
/// (`auditIR15_fee_mark.rs`), the same reserve's arithmetic.
const LEAST_100_DAYS: i64 = 31_999_999_961;

/// RB (B's, `held`) short 10 at 10 behind, paying 50 bp a day (k -5,000: its bound 15, the leg's floor 20), against A
/// behind RA (300 KAS); and short 10 at 50 in a second market against D in the position (500 KAS, floor 25): review
/// IR15's book with the fee's other side behind too. The fee position, RA, and RB after both takes.
fn book_c(w: &W, held: i64) -> (OLive<Either>, Opened, Opened) {
    let n = 10 * SC;
    let ra0 = open(w, &w.a, 300 * KAS);
    let rb0 = open(w, &w.b, held);
    let (pos, ra, rb) = both_at(w, Some(-5_000), &ra0, &w.a, 0, &rb0, &w.b, 0, n, P10);
    let m2 = CMarket::testnet(w.cid.as_bytes(), [0xc1; 32]);
    let tpl = BilateralTerms { market: m2.id(), price_max: m2.p.price_max, ..w.tpl() };
    let fb = known(tpl.bytes());
    let mine = place(w, &order(fb, &w.d, None, 1, n, 5 * P10, 60 * KAS), 6_000);
    let theirs = place(w, &order(fb, &w.b, Some(&rb), 2, n, 5 * P10, 0), 6_000);
    let (t1, _) = w.takes(false);
    let behind = Behind { reserve: &rb.r, seed: rb.seed, row: 1, take: &t1 };
    let f = coin(&w.f, w.k());
    let (bt, mb) = eb::match_behind(&w.lib, &tpl, &mine, &theirs, None, Some(&behind), &w.script("KpfOrderMatchBehind"), n, 5 * P10, w.payer(&w.f, &f)).expect("a match in the second market");
    let sg = ok("a match in the second market", &bt, &w.keys);
    let after = mb.b.or(mb.a).expect("RB took the leg");
    (pos, ra, Opened { r: find(w, &sg, &after.hash(), after, 6_000), seed: rb.seed })
}

/// Checked: review IR15's rule (a fee beyond the leg's floor counted as a move of the other rows) in cell (c), to the
/// sompi. On IR15's book with A behind RA instead of in the position, A marks at 10 after 100 days: its gain the 50 KAS
/// of fee RB owes, beyond the leg's floor (20), so the move asked of RB's other row (500 at 50) is 45. RB of 95 KAS:
/// given back, both reserves as they were (the model and the engine). From IR15's least, 319.99999961 KAS, applied (RB
/// pays the 50, RA is paid it); a sompi less, given back: the apply's test is cell (a)'s, unchanged.
#[test]
fn ir17_checked_ir15s_move_holds_in_cell_c_to_the_sompi() {
    let w = world();
    let t = CLOCK + 100 * DAY;
    for (held, whole) in [(95 * KAS, false), (LEAST_100_DAYS, true), (LEAST_100_DAYS - 1, false)] {
        let (pos, ra, rb) = book_c(&w, held);
        assert_eq!(rb.r.s.floors(), 45 * KAS, "RB's floors: 20 and 25");
        assert_eq!(owed_at(&pos.s, t).0, 50 * KAS, "100 days of fee owed");
        let s = mark(&w, &pos, &ra.r, &rb.r, SIDE_A, P10, t);
        let af = applied(&w, &s);
        println!("RB of {held}: {}", if af.mb.ma.whole { "applied".to_string() } else { format!("given back ({:?})", af.mb.ma.why) });
        assert_eq!(af.mb.ma.whole, whole, "RB of {held}: {:?}", af.mb.ma.why);
        if whole {
            assert_eq!((af.rb.s.held - s.rb.s.held, af.ra.s.held - s.ra.s.held), (-50 * KAS, 50 * KAS), "RB pays the 50 whole into RA");
            floors_kept(&af.rb.s);
        } else {
            assert!(af.mb.ma.why.is_some_and(|y| y.contains("every other row")), "the other row's move is asked: {:?}", af.mb.ma.why);
            assert_eq!((af.ra.s, af.rb.s), (s.ra.s, s.rb.s), "both reserves as they were");
        }
    }
}

// ---------------------------------------------------------------- IR17-5: the two scripts never disagree, in every cell

/// Of the 36 outputs an applier could write for the mark `s` (the position as the mark names it, given back, as the
/// statement bound it, as it was before the statement; each of the two reserves applied, as it was, a sompi more), the
/// ones the engine takes, named. `swapped` shows the receiving reserve to the apply as the payer and the paying reserve
/// to the companion (the way round the builder never writes). Whether the model says the mark is applied is the first
/// answer.
fn taken_of_36(w: &W, pos: &OLive<Either>, s: &Stated, swapped: bool) -> (bool, Vec<String>) {
    let (script, settle) = (w.script("KpfBiApplyWithdrawBehind"), w.script("KpfResSettleBilateral"));
    let t0 = s.st.s.t0;
    let qr = mark_payer(&s.on, &s.tk, t0);
    let (r, wr) = if qr == SIDE_A { (&s.ra, &s.rb) } else { (&s.rb, &s.ra) };
    let mb = mark_applied_both(&s.on, &s.tk, &s.st.s, &s.ra.s, &s.rb.s).expect("the model");
    assert_eq!(mb.ma.reserve.sid, r.s.sid, "the model's paying reserve is the side whose whole gain is below nothing");
    let (l, f, row) = (s.on.x.legs[0], s.on.x.fee_of(0), s.tk.rows[0]);
    // (The paying reserve's arithmetic where it holds more, so that it is the applied state even where it would give back.)
    let rich = Reserve { held: r.s.held + 1_000 * KAS, ..r.s };
    let (after, gq) = mark_test_fee(&rich, qr, &l, f.as_ref(), t0, mb.ma.row, row.a, row.gain, &row.h).expect("the paying reserve's arithmetic");
    let r_applied = Reserve { held: after.held - 1_000 * KAS, ..after };
    let (w_applied, gw) = mark_settle_fee(&wr.s, 3 - qr, &l, f.as_ref(), t0, mb.settled_row, row.a).expect("the receiving reserve's arithmetic");
    assert_eq!(gq + gw, 0, "what the one pays the other is paid");
    let given = mark_given_back(&s.on, s.tk.side, t0);
    let positions: [(bool, Either, &str); 4] = [(true, s.m.next.clone(), "the position the mark names"), (false, given, "the position given back"), (false, s.on.clone(), "the position as the statement bound it"), (false, pos.s.clone(), "the position as it was before")];
    let states = |x: &Reserve, applied: Reserve, moved: i64| [(applied, moved, "applied"), (*x, 0, "as it was"), (Reserve { held: x.held + 1, ..*x }, 1, "a sompi more")];
    let (paying, receiving) = (states(&r.s, r_applied, gq), states(&wr.s, w_applied, gw));
    // (Input 2, the apply's reserve, and input 4, the companion's: the builder's order, or the other way round.)
    let (shown, shown_row, shown_set, other, other_row, other_set) = if swapped { (wr, mb.settled_row, &receiving, r, mb.ma.row, &paying) } else { (r, mb.ma.row, &paying, wr, mb.settled_row, &receiving) };
    let mut taken = vec![];
    for (pw, p, pn) in &positions {
        for (rr, rm, rn) in shown_set {
            for (ww, wm, wn) in other_set {
                let ma = MarkApplied { whole: *pw, why: None, position: p.clone(), value: s.st.s.held, reserve: *rr, row: shown_row, moved: *rm, to_stater: s.st.s.bond };
                let m = MarkBoth { ma, settled: *ww, settled_row: other_row, settled_moved: *wm };
                let fc = coin(&w.f, w.k());
                let b = eb::apply_mark_both_as(&w.lib, &s.st, &s.on, &s.tk, shown, other, &script, &settle, &m, w.payer(&w.f, &fc)).expect("built");
                if passes(&b, &w.keys) {
                    taken.push(format!("{pn}, the apply's reserve {rn}, the companion's {wn}"));
                }
            }
        }
    }
    (mb.ma.whole, taken)
}

/// IR17-5: `the_companion_and_the_apply_never_disagree` (`auditM3_both_behind.rs`) builds 36 outputs for one mark, by A
/// on a leg with no fee, the paying reserve (RB) always shown to the apply and the receiving one (RA) to the companion.
/// Here the same 36, in six books: no fee with A marking up and B marking down, each side paying a holding fee, A and B
/// each marking (the fee netting against the price where the stater pays it), and where the paying reserve holds enough
/// to pay and where it does not (given back); each shown as the builder shows them and the other way round. As built:
/// exactly one of the 36 is taken as the builder shows them (the position the mark names with both reserves applied
/// where the paying reserve pays, the position given back with both as they were where it does not), and none is taken
/// with the receiving reserve shown to the apply as the payer.
#[test]
fn ir17_5_the_companion_and_the_apply_never_disagree_for_either_stater_each_fee_and_either_way_round() {
    let w = world();
    let n = 10 * SC;
    let t10 = CLOCK + 10 * DAY;
    let (up, down) = (12 * P10 / 10, 8 * P10 / 10);
    // (the book, the fee book, the stater, its price, its time, the side whose reserve pays, what that reserve holds
    // where it does not pay: KAS)
    let books: [(&str, Option<i64>, i64, i64, i64, i64, i64); 6] = [
        ("no fee, A marks up", None, SIDE_A, up, T0, SIDE_B, 25),
        ("no fee, B marks down", None, SIDE_B, down, T0, SIDE_A, 21),
        ("the short pays 50 bp a day, A marks up", Some(-5_000), SIDE_A, up, t10, SIDE_B, 25),
        ("the long pays 50 bp a day, A marks up (its gain 20 less 5)", Some(5_000), SIDE_A, up, t10, SIDE_B, 17),
        ("the long pays 50 bp a day, B marks down (its gain 20 and 5)", Some(5_000), SIDE_B, down, t10, SIDE_A, 25),
        ("the short pays 50 bp a day, B marks down (its gain 20 less 5)", Some(-5_000), SIDE_B, down, t10, SIDE_A, 17),
    ];
    let mut counted = 0;
    for (what, k, stater, x, t, payer, low) in books {
        for pays in [true, false] {
            let held = if pays { 200 } else { low };
            let (ha, hb) = if payer == SIDE_A { (held, 200) } else { (200, held) };
            let (pos, ra, rb) = both(&w, k, ha * KAS, hb * KAS, n, P10);
            let s = mark(&w, &pos, &ra.r, &rb.r, stater, x, t);
            for swapped in [false, true] {
                let (whole, taken) = taken_of_36(&w, &pos, &s, swapped);
                println!("{what}, {} KAS in the paying reserve ({}), {}: {} of 36 taken {taken:?}", held, if whole { "pays" } else { "given back" }, if swapped { "the receiving reserve shown as the payer" } else { "as the builder shows them" }, taken.len());
                assert_eq!(whole, pays, "{what}, {held} KAS: the model's verdict");
                if swapped {
                    assert!(taken.is_empty(), "{what}, {held} KAS: the receiving reserve shown as the payer, none of the 36 is taken: {taken:?}");
                } else {
                    let want = if whole { "the position the mark names, the apply's reserve applied, the companion's applied" } else { "the position given back, the apply's reserve as it was, the companion's as it was" };
                    assert_eq!(taken, vec![want.to_string()], "{what}, {held} KAS: exactly the one the paying reserve's test says");
                }
                counted += 1;
            }
        }
    }
    assert_eq!(counted, 24, "six books, two holdings, two ways round");
}

// ---------------------------------------------------------------- IR17-2

/// IR17-2: a library is read only by the tool of its own scripts' bytes. A genesis of today's 60 is read; the same with
/// one script's address that of other bytes (what the 59 written on 8 December 2026 holds of `KpfBiStateBehind`,
/// `KpfBiAnswerWithdrawBehind` and `KpfBiApplyWithdrawBehind`: older bytes) is refused at that output, and the refusal
/// says that the library may have been written by another version of the tool and what to do (operate and close its
/// positions with that version; enter new ones in a library this tool wrote).
#[test]
fn ir17_2_a_library_of_older_bytes_is_refused_and_the_refusal_says_why() {
    let w = world();
    let funds = vec![KeyUtxo { amount: 2_000 * KAS as u64, ..fund_at(xk(&w.f), 2, 6_000) }];
    let (g, _) = eb::either_lib_genesis(1, 11 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&w.f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&w.keys).expect("genesis signed");
    assert!(tb::bilateral_lib_check(&gs.tx).is_ok(), "today's library is read");
    for name in ["KpfBiStateBehind", "KpfBiAnswerWithdrawBehind", "KpfBiApplyWithdrawBehind"] {
        let today = tb::bilateral_script_spk(name).expect("today's address");
        let mut older = today.script().to_vec();
        let at = older.len() / 2;
        older[at] ^= 0x01;
        let mut tx = gs.tx.clone();
        let i = tx.outputs.iter().position(|o| o.script_public_key == today).expect("a copy of the script");
        tx.outputs[i].script_public_key = kaspa_consensus_core::tx::ScriptPublicKey::new(today.version(), older.into());
        let err = tb::bilateral_lib_check(&tx).expect_err("a library holding older bytes of a script is refused").to_string();
        println!("{name} of other bytes: {err}");
        assert!(err.contains(&format!("REFUSED: output {i} under the library's id is not one of the family's scripts")), "{err}");
        assert!(err.contains("written by another version of this tool") && err.contains("read only by the tool of its own scripts' bytes"), "{err}");
        assert!(err.contains("its positions are operated and closed with that version of the tool") && err.contains("library create"), "{err}");
    }
}
