//! Marks on the live forms, step 3, cell (c): both sides behind their own reserves (docs/DESIGN-MARK-LIVE.md, "As
//! built, step 3: both sides behind"), at the engine. A mark (kind 2) of one leg, with a holding fee or without, on a
//! position of 249 bytes whose both sides are behind: stated by a side behind (nothing taken out), applied by
//! `KpfBiApplyWithdrawBehind` with the paying reserve (its test as in cells a and b, IR15's rule among it) beside
//! `KpfResSettleBilateral` with the receiving reserve, in one transaction; the companion decides by the position the
//! apply writes (IR11-4), never by a value.
//!
//! - `each_direction_applied`: each side's gain, with and without a fee, either side paying it: the paying reserve's held
//!   by its whole gain and its basis by its gain by the price, the receiving one's the same the other way, both floors
//!   to the new entry, the position's leg at its new entry and clock, nothing else in the position.
//! - `marks_telescope_with_a_close`: marks by either side then a close against a close alone, to the sompi (futures),
//!   within a sompi a mark (a fee leg).
//! - `every_line_a_sompi_off_is_refused`: each output and each number of both reserves a sompi off.
//! - `the_companion_and_the_apply_never_disagree`: every output script an applier could write for the position and the
//!   two reserves, applied and given back; a gain stranded in the paying reserve's output.
//! - `a_lied_mark_is_answered_wrong`: a lied price answered WRONG with the committee's citation, a right end RIGHT, the
//!   end of a side that lost WRONG; the bond of a mark that asks the other's reserve.
//! - `the_give_back_paths`: the paying reserve short (given back by the apply), the receiving reserve called or short of
//!   its floors (the apply refused, given back by anyone after the grid step), a mark nobody applies.
//! - `both_reserves_keep_their_floors_at_random`: the model on random books of both reserves.
//! - `sizes_and_stacks`: the scripts' bytes and the deepest stack each asked (of 244; the budget is 230), pinned.

#![allow(dead_code)]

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
/// pinned: the apply (cell c, applied and given back) and the companion (applied and given back). (The statement layout,
/// build L, docs/DESIGN-LAYOUT-W3.md: 185 and 153 before it.)
const APPLY_STACK_C: usize = 59;
const SETTLE_STACK: usize = 34;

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
        kpf_protocol::split::any(&self.scripts, name).unwrap_or_else(|| panic!("{name}"))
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
        let d = (0..sg.tx.inputs.len()).filter(|i| sg.input_labels.get(*i).is_some_and(|l| kpf_protocol::split::whole_label(l) == kpf_protocol::split::whole_label(name))).map(|i| stack::deepest_at(sg, i).1).max().unwrap_or(0);
        assert!(d <= BUDGET, "{name}: the stack held {d} items, beyond the project's budget of {BUDGET} (the engine holds 244)");
        let mut m = self.most.borrow_mut();
        let e = m.entry(kpf_protocol::split::whole_label(name)).or_insert(0);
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
    let (g, lib) = eb::either_lib_genesis(1, 13 * KAS as u64, None, Payer { funds: &funds, change_to: xk(&f), rate: MIN_FEE_RATE }).expect("genesis");
    let gs = g.sign(&keys).expect("genesis signed");
    let scripts = eb::either_lib_scripts(&gs.tx, 6_000);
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
        seed: [0; 8],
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

// ---------------------------------------------------------------- each direction

/// A long 10 at 10 behind RA (200 KAS), B short behind RB (200 KAS). Without a fee: A marks at 12 (RB pays 20 into
/// RA) and B marks at 7 (RA pays 30 into RB). With a fee of 50 bp a day (half a KAS a day), its clock at 500, marked
/// ten days on (5 KAS owed): the short pays it (k -5,000) and A marks at 12 (A's gain 20 by the price and 5 by the fee,
/// RB pays 25); the long pays it (k 5,000) and B marks at 9 (B's gain 10 and 5, RA pays 15); the long pays it and A marks
/// at 12 (A's gain 20 less 5, RB pays 15).
///
/// In each: the paying reserve's held by its whole gain and its basis by its gain by the price, the receiving one's the
/// same the other way; each reserve's floors to 5 % of the new entry and its bound kept; each row's entries at the new
/// entry; each equity (held less basis) moved by the fee alone; the position's leg at the price with its clock moved,
/// nothing else in the position, which holds what it held.
#[test]
fn each_direction_applied() {
    let w = world();
    let n = 10 * SC;
    let t10 = CLOCK + 10 * DAY;
    // (the fee book or none, the stater, the price, the time, A's gain by the price, by the fee)
    let cases: [(Option<i64>, i64, i64, i64, i64, i64); 5] = [
        (None, SIDE_A, 12 * P10 / 10, T0, 20 * KAS, 0),
        (None, SIDE_B, 7 * P10 / 10, T0, -30 * KAS, 0),
        (Some(-5_000), SIDE_A, 12 * P10 / 10, t10, 20 * KAS, 5 * KAS),
        (Some(5_000), SIDE_B, 9 * P10 / 10, t10, -10 * KAS, -5 * KAS),
        (Some(5_000), SIDE_A, 12 * P10 / 10, t10, 20 * KAS, -5 * KAS),
    ];
    for (k, stater, x, t, ga_price, ga_fee) in cases {
        let (pos, ra, rb) = both(&w, k, 200 * KAS, 200 * KAS, n, P10);
        let bound_a = if k.is_some_and(|k| k > 0) { 15 * KAS } else { 0 };
        let bound_b = if k.is_some_and(|k| k < 0) { 15 * KAS } else { 0 };
        assert_eq!((ra.r.s.floors(), rb.r.s.floors()), (5 * KAS + bound_a, 5 * KAS + bound_b), "each reserve's floor: 5 % and the fee's bound where it pays the fee");
        let s = mark(&w, &pos, &ra.r, &rb.r, stater, x, t);
        assert_eq!(s.m.behind, 3 - stater, "the mark asks the stater's other side's reserve");
        let ga = ga_price + ga_fee;
        assert_eq!(s.tk.rows[0].gain, ga, "A's gain: the price's and the fee's");
        assert_eq!(s.m.value, pos.value as i64, "nothing moves in the position");
        let (a0, b0) = (s.ra.s, s.rb.s);
        let af = applied(&w, &s);
        assert!(af.mb.ma.whole, "applied ({k:?}, side {stater}): {:?}", af.mb.ma.why);
        let payer = if ga > 0 { SIDE_B } else { SIDE_A };
        assert_eq!(af.mb.ma.reserve.sid, pos.s.sid_of(payer), "the apply is shown the paying reserve");
        // The position: the leg at the price, its clock moved, the margins nothing, its value as it was.
        assert_eq!(af.pos.s.x.legs[0].entry, x);
        assert_eq!((af.pos.s.x.a_margin, af.pos.s.x.b_margin), (0, 0));
        if let Some(f) = pos.s.x.fee_of(0) {
            assert_eq!(af.pos.s.x.fee_of(0).unwrap().from, f.paid_to(&pos.s.x.legs[0], t).1.from, "the clock moved by the whole ticks");
        }
        // The reserves: A's by A's gain, B's by B's.
        assert_eq!((af.ra.s.held, af.ra.s.basis), (a0.held + ga, a0.basis + ga_price), "RA: held by A's whole gain, basis by its gain by the price");
        assert_eq!((af.rb.s.held, af.rb.s.basis), (b0.held - ga, b0.basis - ga_price), "RB: held by B's whole gain, basis by its gain by the price");
        assert_eq!(af.ra.value as i64, s.ra.value as i64 + ga, "RA's output by A's gain");
        assert_eq!(af.rb.value as i64, s.rb.value as i64 - ga, "RB's output by B's gain");
        assert_eq!((equity(&af.ra.s) - equity(&a0), equity(&af.rb.s) - equity(&b0)), (ga_fee, -ga_fee), "each equity by the fee alone");
        assert_eq!((af.ra.s.floors(), af.rb.s.floors()), (rate_up(worth(n, x, SC), 500) + bound_a, rate_up(worth(n, x, SC), 500) + bound_b), "both floors at the new entry, each bound kept");
        assert_eq!((af.ra.s.rows[0].entered, af.rb.s.rows[0].entered), (worth(n, x, SC), worth(n, x, SC)), "both rows' entries at the new entry");
        floors_kept(&af.ra.s);
        floors_kept(&af.rb.s);
    }
}

// ---------------------------------------------------------------- telescoping

/// Marks then a close against a close alone. Two positions alike, A long 10 at 10.0123 behind RA against B short behind
/// RB (each reserve 300 KAS). On the first, A marks at 12.0123, B at 11.0123, A at 13.0123 (each by the side that won
/// since the last), and B closes at 12.3123; on the second, A closes alone at 12.3123. Futures: each reserve ends where
/// the close alone leaves it, to the sompi. A fee leg (k -137: B pays 1.37168 KAS a day, rounded up at each
/// statement): the same, within a sompi a mark, the fee's payer never paying less.
#[test]
fn marks_telescope_with_a_close() {
    let w = world();
    let n = 10 * SC;
    let e = 1_001_230_000;
    for k in [None, Some(-137)] {
        let (p1, ra1, rb1) = both(&w, k, 300 * KAS, 300 * KAS, n, e);
        let (p2, ra2, rb2) = both(&w, k, 300 * KAS, 300 * KAS, n, e);
        let times: Vec<i64> = match k {
            Some(_) => [3 * DAY + 400 * 864 + 100, 9 * DAY + 77 * 864 + 300, 17 * DAY + 600, 26 * DAY + 900].iter().map(|d| (CLOCK + d + 99) / 100 * 100).collect(),
            None => vec![T0, T0 + 2_700, T0 + 5_400, T0 + 8_100],
        };
        let marks = [(SIDE_A, 1_201_230_000i64), (SIDE_B, 1_101_230_000), (SIDE_A, 1_301_230_000)];
        let (start_a, start_b) = (ra1.r.s, rb1.r.s);
        let (mut pos, mut ra, mut rb) = (p1.clone(), ra1.r.clone(), rb1.r.clone());
        for (i, (side, x)) in marks.iter().enumerate() {
            let s = mark(&w, &pos, &ra, &rb, *side, *x, times[i]);
            let af = applied(&w, &s);
            assert!(af.mb.ma.whole, "mark {i}: {:?}", af.mb.ma.why);
            floors_kept(&af.ra.s);
            floors_kept(&af.rb.s);
            (pos, ra, rb) = (af.pos, af.ra, af.rb);
        }
        let (xc, tc) = (1_231_230_000, times[3]);
        let (a1, b1) = closed(&w, &pos, &ra, &rb, SIDE_B, xc, tc);
        let (a2, b2) = closed(&w, &p2, &ra2.r, &rb2.r, SIDE_A, xc, tc);
        let (da1, db1) = (a1.s.held - start_a.held, b1.s.held - start_b.held);
        let (da2, db2) = (a2.s.held - ra2.r.s.held, b2.s.held - rb2.r.s.held);
        println!("{k:?}: RA {da1} against {da2}, RB {db1} against {db2}");
        match k {
            None => assert_eq!((da1, db1), (da2, db2), "three marks and a close pay what the close alone pays, to the sompi"),
            Some(_) => {
                assert!((0..=3).contains(&(da1 - da2)), "A, paid the fee, within a sompi a mark, never less: {da1} {da2}");
                assert_eq!(da1 - da2, db2 - db1, "what A has more, B paid more");
            }
        }
        for r in [&a1.s, &b1.s, &a2.s, &b2.s] {
            assert!(r.rows.iter().all(|x| x.net == 0 && x.gross == 0), "every row empty after the close");
            assert_eq!((r.floors(), r.basis), (0, 0), "no floor and no basis left");
        }
    }
}

// ---------------------------------------------------------------- the apply's lines

/// Every line of the apply of a mark with both behind a sompi off is refused: the position's, both reserves' and the
/// stater's outputs a sompi less; each reserve's held, basis, floors and row's entries a sompi off; the fee in either
/// basis; the receiving reserve written with its gain where the position is given back, and as it was where applied.
#[test]
fn every_line_a_sompi_off_is_refused() {
    let w = world();
    let n = 10 * SC;
    let t = CLOCK + 10 * DAY;
    let (pos, ra, rb) = both(&w, Some(-5_000), 200 * KAS, 200 * KAS, n, P10);
    let s = mark(&w, &pos, &ra.r, &rb.r, SIDE_A, 12 * P10 / 10, t);
    let (script, settle) = (w.script("KpfBiApplyWithdrawBehind"), w.script("KpfResSettleBilateral"));
    let f = coin(&w.f, w.k());
    let (b, mb) = eb::apply_mark_both(&w.lib, &s.st, &s.on, &s.tk, &s.ra, &s.rb, &script, &settle, w.payer(&w.f, &f)).expect("an apply");
    assert!(mb.ma.whole);
    ok("the apply as built", &b, &w.keys);
    for (i, what) in [(0usize, "the position"), (2, "the paying reserve"), (4, "the receiving reserve")] {
        refused(&format!("{what} a sompi less"), &output_moved(&b, i, -1), &w.keys);
    }
    refused("the stater a sompi less", &output_moved(&b, pay_of(&b, &s.st.s.stater_key), -1), &w.keys);
    let (r, wr) = (&s.rb, &s.ra);
    assert_eq!(mb.ma.reserve.sid, r.s.sid, "B's reserve pays");
    let forge = |m: MarkBoth, what: &str| {
        let f = coin(&w.f, w.k());
        refused(what, &eb::apply_mark_both_as(&w.lib, &s.st, &s.on, &s.tk, r, wr, &script, &settle, &m, w.payer(&w.f, &f)).expect("built"), &w.keys);
    };
    let off = |x: &Reserve, d: i64, which: usize| -> Reserve {
        let mut y = *x;
        match which {
            0 => y.held += d,
            1 => y.basis += d,
            2 => y = y.with_floors(y.floors() + d),
            _ => y.rows[0].entered += d,
        }
        y
    };
    let fee = owed_at(&pos.s, t).0;
    assert_eq!(fee, 5 * KAS);
    for (d, what) in [(1i64, "a sompi more"), (-1, "a sompi less")] {
        for (which, name) in ["held", "basis", "floors", "row's entries"].iter().enumerate() {
            forge(MarkBoth { ma: MarkApplied { reserve: off(&mb.ma.reserve, d, which), ..mb.ma.clone() }, ..mb.clone() }, &format!("the paying reserve's {name} {what}"));
            forge(MarkBoth { settled: off(&mb.settled, d, which), ..mb.clone() }, &format!("the receiving reserve's {name} {what}"));
        }
    }
    // The fee in either basis (the basis moved by the whole gain): refused.
    forge(MarkBoth { ma: MarkApplied { reserve: Reserve { basis: mb.ma.reserve.basis - fee, ..mb.ma.reserve }, ..mb.ma.clone() }, ..mb.clone() }, "the paying reserve's basis moved by the fee too");
    forge(MarkBoth { settled: Reserve { basis: mb.settled.basis + fee, ..mb.settled }, ..mb.clone() }, "the receiving reserve's basis moved by the fee too");
    // The bound taken off the paying reserve's floors: refused.
    forge(MarkBoth { ma: MarkApplied { reserve: mb.ma.reserve.with_floors(mb.ma.reserve.floors() - 15 * KAS), ..mb.ma.clone() }, ..mb.clone() }, "the paying reserve's floors without the fee's bound");
}

// ---------------------------------------------------------------- IR11-4: the two scripts never disagree

/// The companion decides by the state the apply writes (IR11-4). For a mark the paying reserve pays (A at 12, RB of 200
/// KAS) and one it does not (RB of 25 KAS: given back), every output script an applier could write is tried: the
/// position as the mark names it, given back, as the statement bound it (what a lapse writes), and as it was before the
/// statement; each reserve applied, as it was, and with a sompi more. Exactly one passes each time: the position the
/// mark names with both reserves applied where the paying reserve pays, the position given back with both as they were
/// where it does not. A gain stranded in the paying reserve's output (its output holding its input's value while its
/// state pays) with the receiving reserve's output left at its input's value is refused; an applier that brings the
/// gain from its own coins strands only its own.
#[test]
fn the_companion_and_the_apply_never_disagree() {
    let w = world();
    let n = 10 * SC;
    let (script, settle) = (w.script("KpfBiApplyWithdrawBehind"), w.script("KpfResSettleBilateral"));
    for (hb, whole) in [(200 * KAS, true), (25 * KAS, false)] {
        let (pos, ra, rb) = both(&w, None, 200 * KAS, hb, n, P10);
        let s = mark(&w, &pos, &ra.r, &rb.r, SIDE_A, 12 * P10 / 10, T0);
        let (r, wr) = (&s.rb, &s.ra);
        let mb = mark_applied_both(&s.on, &s.tk, &s.st.s, &s.ra.s, &s.rb.s).expect("the model");
        assert_eq!(mb.ma.whole, whole, "{:?}", mb.ma.why);
        // The applied path whatever the reserve holds (the model's numbers of RB of 200 KAS where it does not pay).
        let g = 20 * KAS;
        let r_applied = {
            let (after, gq) = mark_test(&Reserve { held: r.s.held + 1_000 * KAS, ..r.s }, SIDE_B, &pos.s.x.legs[0], 0, 12 * P10 / 10, g, &s.tk.rows[0].h).expect("the reserve's arithmetic");
            assert_eq!(gq, -g);
            Reserve { held: after.held - 1_000 * KAS, ..after }
        };
        let (w_applied, gw) = mark_settle_fee(&wr.s, SIDE_A, &pos.s.x.legs[0], None, T0, 0, 12 * P10 / 10).expect("the receiving reserve's arithmetic");
        assert_eq!(gw, g);
        let given = mark_given_back(&s.on, SIDE_A, T0);
        let before = pos.s.clone();
        // (The position written: 0 the mark's, 1 given back, 2 as bound, 3 as before the statement.)
        let positions: [(bool, Either, &str); 4] = [(true, s.m.next.clone(), "the position the mark names"), (false, given.clone(), "the position given back"), (false, s.on.clone(), "the position as the statement bound it"), (false, before, "the position as it was before")];
        let rs: [(Reserve, i64, &str); 3] = [(r_applied, -g, "RB applied"), (r.s, 0, "RB as it was"), (Reserve { held: r.s.held + 1, ..r.s }, 1, "RB a sompi more")];
        let ws: [(Reserve, i64, &str); 3] = [(w_applied, g, "RA applied"), (wr.s, 0, "RA as it was"), (Reserve { held: wr.s.held + 1, ..wr.s }, 1, "RA a sompi more")];
        let mut passed = vec![];
        for (pw, p, pn) in &positions {
            for (rr, rm, rn) in &rs {
                for (ww, wm, wn) in &ws {
                    let ma = MarkApplied { whole: *pw, why: None, position: p.clone(), value: s.st.s.held, reserve: *rr, row: 0, moved: *rm, to_stater: s.st.s.bond };
                    let m = MarkBoth { ma, settled: *ww, settled_row: 0, settled_moved: *wm };
                    let f = coin(&w.f, w.k());
                    let b = eb::apply_mark_both_as(&w.lib, &s.st, &s.on, &s.tk, r, wr, &script, &settle, &m, w.payer(&w.f, &f)).expect("built");
                    if passes(&b, &w.keys) {
                        passed.push(format!("{pn}, {rn}, {wn}"));
                    }
                }
            }
        }
        println!("{} KAS in RB: {} of 36 pass: {passed:?}", hb / KAS, passed.len());
        let want = if whole { "the position the mark names, RB applied, RA applied" } else { "the position given back, RB as it was, RA as it was" };
        assert_eq!(passed, vec![want.to_string()], "exactly the one the paying reserve's test says");
        if whole {
            // A gain stranded: RB's output keeps its value while its state pays 20, RA's output its value while its
            // state is paid 20: the companion refuses. The applier bringing the 20 from its own coins passes.
            let f = coin(&w.f, w.k());
            let b = eb::apply_mark_both_as(&w.lib, &s.st, &s.on, &s.tk, r, wr, &script, &settle, &mb, w.payer(&w.f, &f)).expect("built");
            refused("the gain left in RB's output, RA's output at its value", &output_moved(&output_moved(&b, 2, g), 4, -g), &w.keys);
            refused("RA's output at its value", &output_moved(&b, 4, -g), &w.keys);
            ok("RB's output at its value, the applier bringing the 20 from its own coins", &output_moved(&output_moved(&b, 2, g), pay_of(&b, &xk(&w.f)), -g), &w.keys);
        }
    }
}

// ---------------------------------------------------------------- disputes

/// A long 10 at 10 behind RA, B short behind RB. A right mark by A at 12, its end disputed and answered RIGHT; a lie by B
/// at 7 where the committee's price is 10 (its bond twice the 30 it asks of RA at the bond rate, 6 KAS, RA shown),
/// disputed and answered WRONG with the citation; a mark by B, which lost at 12 (stated, the statement holds it to its
/// rule: it asks nothing), its end answered WRONG: a side behind marks only a gain.
#[test]
fn a_lied_mark_is_answered_wrong() {
    let w = world();
    let n = 10 * SC;
    let (pos, ra, rb) = both(&w, None, 200 * KAS, 200 * KAS, n, P10);
    // A right mark, its end RIGHT.
    let s = mark(&w, &pos, &ra.r, &rb.r, SIDE_A, 12 * P10 / 10, T0);
    assert_eq!(s.st.s.bond, 4 * KAS, "twice the 20 it asks of RB at 1,000 basis points");
    let q = disputed(&w, &s, &w.c, 0);
    let f = coin(&w.d, w.k());
    let (b, right) = eb::answer_withdraw_behind(&w.lib, &q, &s.on, &s.tk, &w.script("KpfBiAnswerWithdrawBehind"), xk(&w.d), w.payer(&w.d, &f), None).expect("an answer");
    assert!(right, "the end of a right mark of both behind is RIGHT");
    let sg = ok("the end answered", &b, &w.keys);
    w.stack_of("KpfBiAnswerWithdrawBehind", &sg);
    // A lie by B at 7.
    let lie = 7 * P10 / 10;
    let s = mark(&w, &pos, &ra.r, &rb.r, SIDE_B, lie, T0);
    assert_eq!(s.st.s.bond, 6 * KAS, "twice the 30 it asks of RA at 1,000 basis points");
    assert_ne!(s.ra.op, ra.r.op, "RA shown: the ask is beyond what the position holds (review IR5-3)");
    let q = disputed(&w, &s, &w.a, 2);
    let cited = w.cited(P10);
    let f = coin(&w.c, w.k());
    let (b, right) = eb::answer_price_behind(&w.lib, &q, &s.on, &s.tk, &w.script(eb::price_twin_of(&s.on, 0)), (&w.script("KpfPriceCite"), &cited), xk(&w.c), w.payer(&w.c, &f), None).expect("an answer");
    assert!(!right, "a price 30 % in the stater's favour is WRONG");
    let sg = ok("the lie answered", &b, &w.keys);
    assert_eq!(sg.tx.outputs[0].script_public_key, hash_spk(&w.lib, &s.on.hash()), "the position again, as the statement bound it");
    assert!(paid_to(&sg, &xk(&w.a)) >= s.st.s.bond, "the disputer's bond back");
    assert!(paid_to(&sg, &xk(&w.c)) >= s.st.s.bond / 2, "half of the stater's to whoever answered");
    // B marks where it lost: the model refuses it; stated by hand, its end is WRONG.
    assert!(pos.s.marked_by(SIDE_B, 0, 12 * P10 / 10, T0, pos.value as i64, None).is_err(), "the model states no mark of a side that lost");
    let row = pos.s.x.trace_without_at(&[12 * P10 / 10], 0, T0)[0];
    let (b, s) = forged_rows(&w, &pos, &ra.r, &rb.r, SIDE_B, vec![row], T0, false);
    ok("a mark of a side that lost, stated (it asks nothing)", &b, &w.keys);
    assert!(!s.on.mark_end_right(&s.tk, &s.st.s.stater_key, &s.st.s.outs, s.st.s.held));
    let q = disputed(&w, &s, &w.a, 0);
    let f = coin(&w.c, w.k());
    let (b, right) = eb::answer_withdraw_behind(&w.lib, &q, &s.on, &s.tk, &w.script("KpfBiAnswerWithdrawBehind"), xk(&w.c), w.payer(&w.c, &f), None).expect("an answer");
    assert!(!right, "a side behind marks only a gain");
    let sg = ok("the loser's mark answered", &b, &w.keys);
    assert_eq!(sg.tx.outputs[0].script_public_key, hash_spk(&w.lib, &s.on.hash()), "the position again");
    let f = coin(&w.c, w.k());
    let (b, _) = eb::answer_withdraw_behind(&w.lib, &q, &s.on, &s.tk, &w.script("KpfBiAnswerWithdrawBehind"), xk(&w.c), w.payer(&w.c, &f), Some(true)).expect("built");
    refused("the loser's mark answered RIGHT", &b, &w.keys);
}

// ---------------------------------------------------------------- the give-back paths

/// The give-back paths of a mark with both behind (A long 10 at 10 behind RA, B short behind RB):
///
/// 1. RB (25 KAS) cannot pay A's 20 at 12 and keep its floor at the new entry: the apply gives the position back, the
///    stater's time `t0 + 701`, both reserves written again as they were, the bond to the stater; the whole path,
///    forged, refused.
/// 2. RA, the receiving reserve, is called (its other position, short against C, closed at 13 asks it more than it
///    holds): the model refuses the apply; both paths forged are refused (the apply does not give back what its
///    reserve pays; the companion takes nothing into a called reserve); one grid step after the mark could first be
///    applied a stranger gives it back for 0.1 KAS of the bond, a DAA sooner refused.
/// 3. RA short of its floors after the mark: A pays the fee (k 5,000, 396 days owed, 198 KAS) and the price trebled, so
///    A's whole gain is 2 KAS while its floor rises 10 KAS; RA holds 5 KAS beyond its floors: the apply is refused and
///    the grid step's give-back taken.
/// 4. A mark nobody applies: given back by a stranger at the grid step, paid 0.1 KAS, the rest of the bond to the stater.
#[test]
fn the_give_back_paths() {
    let w = world();
    let n = 10 * SC;
    let (script, settle) = (w.script("KpfBiApplyWithdrawBehind"), w.script("KpfResSettleBilateral"));
    let x = 12 * P10 / 10;
    // 1. The paying reserve short.
    let (pos, ra, rb) = both(&w, None, 200 * KAS, 25 * KAS, n, P10);
    let s = mark(&w, &pos, &ra.r, &rb.r, SIDE_A, x, T0);
    let af = applied(&w, &s);
    assert!(!af.mb.ma.whole && af.mb.ma.why.is_some_and(|y| y.contains("floors")), "{:?}", af.mb.ma.why);
    assert_eq!((af.ra.s, af.rb.s), (s.ra.s, s.rb.s), "both reserves written again as they were");
    assert_eq!(af.pos.s.x.a_cooldown, T0 + 701, "the stater's time t0 + 701 (review IR11-3)");
    assert_eq!(paid_to(&af.sg, &xk(&w.a)), s.st.s.bond, "the bond back to the stater");
    let mut whole = af.mb.clone();
    whole.ma = MarkApplied { whole: true, why: None, position: s.m.next.clone(), value: s.st.s.held, reserve: Reserve { held: s.rb.s.held - 20 * KAS, basis: s.rb.s.basis - 20 * KAS, ..s.rb.s }, row: 0, moved: -20 * KAS, to_stater: s.st.s.bond };
    whole.settled = mark_settle_fee(&s.ra.s, SIDE_A, &pos.s.x.legs[0], None, T0, 0, x).expect("RA's arithmetic").0;
    whole.settled_moved = 20 * KAS;
    let f = coin(&w.f, w.k());
    refused("the whole path where the paying reserve does not pay", &eb::apply_mark_both_as(&w.lib, &s.st, &s.on, &s.tk, &s.rb, &s.ra, &script, &settle, &whole, w.payer(&w.f, &f)).expect("built"), &w.keys);

    // 2. The receiving reserve called. RA (A's, 20 KAS) backs A long in the position with B and A short against C (in
    // the position, long): C's close at 13 asks RA 30 and calls it.
    let ra0 = open(&w, &w.a, 20 * KAS);
    let rb0 = open(&w, &w.b, 200 * KAS);
    let (pos, ra, rb) = both_at(&w, None, &ra0, &w.a, 0, &rb0, &w.b, 0, n, P10);
    let tpl = known(w.tpl().bytes());
    let mine = place(&w, &order(tpl, &w.c, None, 1, n, P10, 40 * KAS), 6_000);
    let theirs = place(&w, &order(tpl, &w.a, Some(&ra), 2, n, P10, 0), 6_000);
    let (t1, _) = w.takes(false);
    let behind = Behind { reserve: &ra.r, seed: ra.seed, row: 0, take: &t1 };
    let f = coin(&w.f, w.k());
    let (bt, m2) = eb::match_behind(&w.lib, &w.tpl(), &mine, &theirs, None, Some(&behind), &w.script("KpfOrderMatchBehind"), n, P10, w.payer(&w.f, &f)).expect("C against RA");
    let sg = ok("C against RA", &bt, &w.keys);
    let pc = find(&w, &sg, &m2.m.position.hash(), m2.m.position.clone(), 6_000);
    let ra_after = m2.b.expect("RA took C's leg");
    let ra = find(&w, &sg, &ra_after.hash(), ra_after, 6_000);
    let x13 = 13 * P10 / 10;
    let (rc, _) = closed_one(&w, &pc, &ra, x13, T0);
    assert!(rc.s.called != 0, "C's close calls RA");
    let s = mark(&w, &pos, &rc, &rb.r, SIDE_A, x13, T0);
    let e = mark_applied_both(&s.on, &s.tk, &s.st.s, &s.ra.s, &s.rb.s).expect_err("refused");
    assert!(e.to_string().contains("called") && e.to_string().contains("back"), "{e}");
    let (after_b, gq) = mark_test(&s.rb.s, SIDE_B, &pos.s.x.legs[0], 0, x13, 30 * KAS, &s.tk.rows[0].h).expect("RB pays");
    let w_after = Reserve { held: s.ra.s.held + 30 * KAS, basis: s.ra.s.basis + 30 * KAS, ..s.ra.s };
    let ap = MarkBoth { ma: MarkApplied { whole: true, why: None, position: s.m.next.clone(), value: s.st.s.held, reserve: after_b, row: 0, moved: gq, to_stater: s.st.s.bond }, settled: w_after, settled_row: 0, settled_moved: 30 * KAS };
    let f = coin(&w.f, w.k());
    refused("applied into a called reserve", &eb::apply_mark_both_as(&w.lib, &s.st, &s.on, &s.tk, &s.rb, &s.ra, &script, &settle, &ap, w.payer(&w.f, &f)).expect("built"), &w.keys);
    let gb = MarkBoth { ma: MarkApplied { whole: false, why: Some("forged"), position: mark_given_back(&s.on, SIDE_A, T0), value: s.st.s.held, reserve: s.rb.s, row: 0, moved: 0, to_stater: s.st.s.bond }, settled: s.ra.s, settled_row: 0, settled_moved: 0 };
    let f = coin(&w.f, w.k());
    refused("given back where the paying reserve pays", &eb::apply_mark_both_as(&w.lib, &s.st, &s.on, &s.tk, &s.rb, &s.ra, &script, &settle, &gb, w.payer(&w.f, &f)).expect("built"), &w.keys);
    let step = first_of(&s) + MARK_STANDS_DAA;
    let f = coin(&w.d, w.k());
    refused("a give-back a DAA before the grid step", &eb::give_back_mark_at(&w.lib, &s.st, &s.on, &s.tk, &w.script("KpfBiGiveBackBehind"), xk(&w.d), step - 1, w.payer(&w.d, &f)).expect("built"), &w.keys);
    let f = coin(&w.d, w.k());
    let sg = ok("the grid step's give-back", &eb::give_back_mark(&w.lib, &s.st, &s.on, &s.tk, &w.script("KpfBiGiveBackBehind"), xk(&w.d), w.payer(&w.d, &f)).expect("built"), &w.keys);
    w.stack_of("KpfBiApplyWithdrawBehind", &sg);
    assert_eq!(sg.tx.outputs[0].script_public_key, hash_spk(&w.lib, &mark_given_back(&s.on, SIDE_A, T0).hash()));

    // 3. The receiving reserve short of its floors: A pays the fee. RA holds 25 KAS, its floors 5 and the bound 15.
    let t = CLOCK + 396 * DAY;
    assert_eq!(t % 100, 0);
    let x = 3 * P10;
    let (pos, ra, rb) = both(&w, Some(5_000), 25 * KAS, 300 * KAS, n, P10);
    assert_eq!(ra.r.s.held - ra.r.s.floors(), 5 * KAS, "RA holds 5 KAS free");
    let owed = owed_at(&pos.s, t).0;
    assert_eq!(owed, 198 * KAS, "396 days of half a KAS");
    let s = mark(&w, &pos, &ra.r, &rb.r, SIDE_A, x, t);
    assert_eq!(s.m.gain, 2 * KAS, "A's whole gain: 200 by the price less 198 of fee");
    let e = mark_applied_both(&s.on, &s.tk, &s.st.s, &s.ra.s, &s.rb.s).expect_err("refused");
    assert!(e.to_string().contains("floors"), "{e}");
    let (after_b, gq) = mark_test_fee(&s.rb.s, SIDE_B, &pos.s.x.legs[0], pos.s.x.fee_of(0).as_ref(), t, 0, x, s.m.gain, &s.tk.rows[0].h).expect("RB pays");
    let mut w_after = s.ra.s;
    w_after.held += s.m.gain;
    w_after.basis += 200 * KAS;
    w_after.rows[0].entered = worth(n, x, SC);
    let w_after = w_after.with_floors(s.ra.s.floors() + 10 * KAS);
    let ap = MarkBoth { ma: MarkApplied { whole: true, why: None, position: s.m.next.clone(), value: s.st.s.held, reserve: after_b, row: 0, moved: gq, to_stater: s.st.s.bond }, settled: w_after, settled_row: 0, settled_moved: s.m.gain };
    let f = coin(&w.f, w.k());
    refused("applied below the receiving reserve's floors", &eb::apply_mark_both_as(&w.lib, &s.st, &s.on, &s.tk, &s.rb, &s.ra, &script, &settle, &ap, w.payer(&w.f, &f)).expect("built"), &w.keys);
    let f = coin(&w.d, w.k());
    ok("the grid step's give-back", &eb::give_back_mark(&w.lib, &s.st, &s.on, &s.tk, &w.script("KpfBiGiveBackBehind"), xk(&w.d), w.payer(&w.d, &f)).expect("built"), &w.keys);

    // 4. Nobody applies it.
    let (pos, ra, rb) = both(&w, None, 200 * KAS, 200 * KAS, n, P10);
    let s = mark(&w, &pos, &ra.r, &rb.r, SIDE_A, x, T0);
    let f = coin(&w.f, w.k());
    let sg = ok("given back by a stranger", &eb::give_back_mark(&w.lib, &s.st, &s.on, &s.tk, &w.script("KpfBiGiveBackBehind"), xk(&w.d), w.payer(&w.f, &f)).expect("built"), &w.keys);
    assert_eq!(paid_to(&sg, &xk(&w.d)), MARK_ENDER_PAY, "0.1 KAS to whoever gave it back");
    assert_eq!(paid_to(&sg, &xk(&w.a)), s.st.s.bond - MARK_ENDER_PAY, "the rest of the bond to the stater");
}

/// The side in the position of `pos` (one side behind `r`) closes at `x` at `t0`, applied, and its note applied to `r`:
/// `r` after, and what it paid.
fn closed_one(w: &W, pos: &OLive<Either>, r: &OLive<Reserve>, x: i64, t0: i64) -> (OLive<Reserve>, Applied) {
    let side = if pos.s.behind(SIDE_A) { SIDE_B } else { SIDE_A };
    let who = w.who_of(&pos.s.x.key_of(side).unwrap());
    let f = coin(who, w.k());
    let script = w.script("KpfBiStateBehind");
    let shows = pos.s.end_shows(KIND_POSITION_CLOSE, side, &[x], t0, pos.value as i64).is_some();
    let (b, st, _, e) = if shows { eb::end_behind_shown(&w.lib, pos, r, &script, KIND_POSITION_CLOSE, side, &[x], t0, w.payer(who, &f)) } else { eb::end_behind_at(&w.lib, pos, &script, KIND_POSITION_CLOSE, side, &[x], t0, w.payer(who, &f)) }.expect("a close");
    let sg = ok("a close stated", &b, &w.keys);
    let r = if shows { find(w, &sg, &r.s.hash(), r.s, t0 as u64) } else { r.clone() };
    let live = nth(&sg, 0, st, t0 as u64 + 10);
    let f = coin(&w.f, w.k());
    let sa = ok("a close applied", &tb::bilateral_apply(&w.lib, &live, &w.script("KpfStmtApply"), w.payer(&w.f, &f)).expect("applied"), &w.keys);
    let note = find(w, &sa, &e.note.hash(), e.note, t0 as u64 + 700);
    let f = coin(&w.f, w.k());
    let (b, a) = eb::apply_behind_fees(&w.lib, &r, &note, &pos.s.x.legs, &pos.s.x.fees, &w.script(eb::payer_of_fees(1, &pos.s.x.fees)), w.payer(&w.f, &f)).expect("a note applied");
    let sg = ok("a note applied", &b, &w.keys);
    (find(w, &sg, &a.reserve.hash(), a.reserve, t0 as u64 + 710), a)
}

// ---------------------------------------------------------------- at random

/// The model on random books of both reserves (6,000): a leg long or short of random size and entry, with a fee or
/// without (either side paying it, up to 200 days owed), each reserve with up to three other rows of other markets on
/// either side, marked at a random price; the side that won the mark's stater. Wherever the mark applies, both reserves
/// hold what they owe and their floors after it, the paying reserve's held falls by what the receiving one's rises, and
/// each equity moves by its fee alone; where the paying reserve's test fails the position is given back, and where the
/// receiving reserve cannot take it the apply is refused.
#[test]
fn both_reserves_keep_their_floors_at_random() {
    let w = world();
    let tpl = w.tpl();
    let mut seed: u64 = 0x5eed_3c3c_77aa;
    let mut next = |m: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % m
    };
    let (mut applied_n, mut back_n, mut refused_n) = (0, 0, 0);
    let side_of = |n: u64| if n == 0 { SIDE_A } else { SIDE_B };
    for _ in 0..6_000 {
        let size = (1 + next(20) as i64) * SC;
        let e = (5 + next(20) as i64) * P10 / 10;
        let l = XLeg { entry: e, ..tpl.leg(size, e) };
        let fee = match next(3) {
            0 => None,
            _ => Some(HoldingFee { fee: (next(2_000) as i64 - 1_000) * 1_000 + 1, from: CLOCK }),
        };
        let t0 = CLOCK + next(200) as i64 * DAY;
        let mut rs: Vec<Reserve> = vec![];
        let mut fine = true;
        for (i, s) in [SIDE_A, SIDE_B].into_iter().enumerate() {
            let mut r = reserve_opened(terms(), xk(if i == 0 { &w.a } else { &w.b }), (next(300) as i64 + 5) * KAS, 1_000);
            r = take_fee(&r, s, &l, fee.as_ref(), 0).unwrap_or(r);
            if r.rows[0].gross == 0 {
                fine = false;
            }
            for j in 1..=next(4) as usize {
                let mk = CMarket::testnet(w.cid.as_bytes(), [0xc0 + j as u8; 32]);
                let t = BilateralTerms { market: mk.id(), price_max: mk.p.price_max, ..tpl };
                let l2 = XLeg { dir: if next(2) == 0 { kpf_protocol::state::LONG } else { kpf_protocol::state::SHORT }, ..t.leg((1 + next(10) as i64) * SC, (5 + next(20) as i64) * P10 / 10) };
                r = take_adding(&r, side_of(next(2)), &l2, None, j, 0).unwrap_or(r);
            }
            rs.push(r);
        }
        if !fine {
            continue;
        }
        let e2 = (e as i128 * (50 + next(100) as i128) / 100) as i64;
        let (_, ga) = mark_gain(&l, fee.as_ref(), t0, e2);
        let qr = if ga > 0 { SIDE_B } else { SIDE_A };
        let qw = 3 - qr;
        let next_leg = match &fee {
            Some(f) => fee_leg_bytes(&XLeg { entry: e2, ..l }, Some(&f.paid_to(&l, t0).1)),
            None => kpf_protocol::thin::leg_bytes(&XLeg { entry: e2, ..l }),
        };
        let h = blake2b(&[&[0u8; 32][..], &next_leg].concat());
        let (r, wr) = (rs[(qr - 1) as usize], rs[(qw - 1) as usize]);
        match mark_test_fee(&r, qr, &l, fee.as_ref(), t0, 0, e2, ga, &h) {
            Ok((ra, gq)) => match mark_settle_fee(&wr, qw, &l, fee.as_ref(), t0, 0, e2) {
                Ok((wa, gw)) => {
                    applied_n += 1;
                    floors_kept(&ra);
                    floors_kept(&wa);
                    assert_eq!(gq + gw, 0, "what the one pays the other is paid");
                    assert_eq!(ra.held - r.held, gq);
                    let (fr, fw) = (gq - (ra.basis - r.basis), gw - (wa.basis - wr.basis));
                    assert_eq!(fr, -fw, "each equity moves by its fee alone, the one's the other's");
                    assert_eq!((ra.rows[0].net, ra.rows[0].gross, wa.rows[0].net, wa.rows[0].gross), (r.rows[0].net, r.rows[0].gross, wr.rows[0].net, wr.rows[0].gross));
                }
                Err(_) => refused_n += 1,
            },
            Err(_) => back_n += 1,
        }
    }
    println!("random books of both behind: {applied_n} applied, {back_n} given back, {refused_n} refused by the receiving reserve");
    assert!(applied_n > 1_000 && back_n > 100, "{applied_n} {back_n}");
}

// ---------------------------------------------------------------- sizes and stacks

/// The four scripts' bytes, as the manifest pins them; the deepest stack of the apply of both behind and of its
/// companion over this test's paths (applied with a fee beyond the floor and within it, with no fee, given back, the
/// grid step's give-back), pinned, each within the budget of 230; the mass of an apply of both reserves.
#[test]
fn sizes_and_stacks() {
    // (The corrections of review IR24: KpfBiStateBehind 4,531 to 4,546, the scale said and the cut held. Those of review
    // IR25: KpfBiAnswerWithdrawBehind 4,512 to 4,535, a trace not the position's read no further.)
    for (name, len) in [("KpfBiStateMarkBehind", 1_849), ("KpfBiStateCloseBehind", 1_515), ("KpfBiStateTicketMarkBehind", 2_375), ("KpfBiStateTicketCloseBehind", 2_084), ("KpfBiAnswerWithdrawBehind", 2_670), ("KpfBiApplyWithdrawBehind", 3_361), ("KpfResSettleBilateral", 1_708)] {
        let got = kpf_protocol::split::most_len(name);
        println!("{name}: {got} bytes");
        assert_eq!(got, len, "{name}'s size as pinned");
    }
    let w = world();
    let n = 10 * SC;
    // A fee beyond the floor: B pays 50 bp a day for 100 days (50 KAS); RB backs another short leg of the market in the
    // same row, so its test counts it.
    let (pos, ra, rb) = both(&w, Some(-5_000), 300 * KAS, 600 * KAS, n, P10);
    let rc = open(&w, &w.c, 300 * KAS);
    let (_, rc2, rb2) = both_at(&w, None, &rc, &w.c, 0, &rb, &w.b, 0, n, P10);
    let _ = rc2;
    let s = mark(&w, &pos, &ra.r, &rb2.r, SIDE_A, P10, CLOCK + 100 * DAY);
    let af = applied(&w, &s);
    assert!(af.mb.ma.whole, "{:?}", af.mb.ma.why);
    let m = &af.sg.mass;
    println!("an apply of both reserves: {} bytes, compute mass {}, transient mass {}, storage mass {}", m.size, m.compute, m.transient, m.storage);
    // Within the floor, a fee leg; no fee; given back.
    let (pos, ra, rb) = both(&w, Some(-5_000), 300 * KAS, 300 * KAS, n, P10);
    applied(&w, &mark(&w, &pos, &ra.r, &rb.r, SIDE_A, 12 * P10 / 10, CLOCK + 10 * DAY));
    let (pos, ra, rb) = both(&w, None, 300 * KAS, 300 * KAS, n, P10);
    applied(&w, &mark(&w, &pos, &ra.r, &rb.r, SIDE_B, 8 * P10 / 10, T0));
    let (pos, ra, rb) = both(&w, None, 300 * KAS, 25 * KAS, n, P10);
    let back = applied(&w, &mark(&w, &pos, &ra.r, &rb.r, SIDE_A, 12 * P10 / 10, T0));
    assert!(!back.mb.ma.whole);
    let most = w.most.borrow().clone();
    println!("deepest stacks, of 244 (budget {BUDGET}): {most:?}");
    assert_eq!(most["KpfBiApplyWithdrawBehind"], APPLY_STACK_C, "the apply's deepest stack with both behind, as pinned");
    assert_eq!(most["KpfResSettleBilateral"], SETTLE_STACK, "the companion's deepest stack, as pinned");
}
